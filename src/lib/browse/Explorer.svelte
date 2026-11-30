<script lang="ts">
  import LinkText from "$lib/ui/LinkText.svelte";
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import ContextMenu, { type MenuItem } from "$lib/ui/ContextMenu.svelte";
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import Icon from "$lib/ui/Icon.svelte";
  import { isAudio, isMedia, isVideo, titleFromFile, type Track } from "$lib/player/media";
  import Modal from "$lib/ui/Modal.svelte";
  import MenuDots from "$lib/ui/MenuDots.svelte";
  import PlaylistPicker from "$lib/library/PlaylistPicker.svelte";
  import SongLabel from "$lib/library/SongLabel.svelte";
  import ViewPicker from "$lib/library/ViewPicker.svelte";
  import FixNames from "$lib/library/FixNames.svelte";
  import AllFilesButton from "$lib/library/AllFilesButton.svelte";
  import { needsAllFiles } from "$lib/library/allFiles";
  import SongEditor from "$lib/library/SongEditor.svelte";
  import { PREVIEW_MIN } from "$lib/core/theme";
  import { formatLength, showsPicture } from "$lib/library/listView";

  type Entry = { name: string; path: string; is_dir: boolean; size: number; ext: string; modified: number };
  type Row = Entry & { thumb?: string };
  type Place = { name: string; path: string };
  type Pick = { kind: "thumbnail" | "icon"; target: Row; returnTo: string };
  type Dialog = { kind: "delete"; row: Row } | { kind: "newfolder" } | { kind: "props"; row: Row } | { kind: "error"; message: string };

  // Looks shared by several buttons and table cells below.
  const tool = "disabled:cursor-default disabled:opacity-40";
  const crumb = "border-none bg-transparent px-0.5 py-0 hover:text-cyan hover:underline";
  const place = "flex items-center gap-1.5 border-none bg-transparent p-[3px] text-left hover:bg-panel hover:text-cyan";
  const label = "w-[74px] py-0.5 pr-2 pl-0 text-left align-top font-normal text-dim";
  const value = "px-0 py-0.5 [word-break:break-all]";

  const IMAGE_EXTS = new Set(["jpg", "jpeg", "png", "webp", "bmp", "gif"]);
  const isImage = (ext: string) => IMAGE_EXTS.has(ext);
  const baseName = (name: string) => name.replace(/\.[^.]+$/, "").toLowerCase();

  let path = $state(""); // "" means "This PC" (the drive list)
  let entries = $state<Entry[]>([]);
  let drives = $state<string[]>([]);
  let places = $state<Place[]>([]);
  let selected = $state(-1);
  let error = $state("");
  let loading = $state(false);
  let listEl: HTMLDivElement;

  let pick = $state<Pick | null>(null);
  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  let dialog = $state<Dialog | null>(null);
  let renamingPath = $state<string | null>(null);
  // The preview's width: the saved setting, or the edge being dragged right now.
  let dragWidth = $state<number | null>(null);
  const previewWidth = $derived(dragWidth ?? hub.settings.previewWidth);
  let bodyEl: HTMLDivElement;
  function resizePreview(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId);
    const startX = e.clientX;
    const startW = previewWidth;
    // The list keeps at least 220px; the places column is 130px.
    const max = Math.max(PREVIEW_MIN, bodyEl.getBoundingClientRect().width - 130 - 220);
    const move = (ev: PointerEvent) => (dragWidth = Math.round(Math.min(max, Math.max(PREVIEW_MIN, startW + startX - ev.clientX))));
    const done = () => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", done);
      handle.removeEventListener("pointercancel", done);
      if (dragWidth !== null) void hub.run("setSettings", { previewWidth: dragWidth }).finally(() => (dragWidth = null));
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", done);
    handle.addEventListener("pointercancel", done);
  }

  // The songs in this folder, while their names are being fixed (see FixNames).
  let fixing = $state<string[] | null>(null);
  let editingSong = $state<string | null>(null); // the song whose details are open in SongEditor
  const songPaths = $derived(entries.filter((e) => !e.is_dir && isMedia(e.ext)).map((e) => e.path));
  let renameValue = $state("");
  let newFolderName = $state("");
  let customIcons = $state<Record<string, string>>({}); // item path (lowercase) -> icon image
  let thumbVersion = $state(0); // bumped when a thumbnail changes, so the old picture isn't cached
  let adding = $state<Track[] | null>(null); // songs waiting for "Add to playlist..." to pick a playlist

  // A song's thumbnail is the .jpg with the same name next to it. Those .jpg files are
  // hidden from the list (they show up as previews instead) so the library stays tidy.
  // While picking an image they must stay visible, since they're exactly what you may want.
  const rows = $derived.by<Row[]>(() => {
    if (path === "") {
      // The top level: drives on Windows, the phone's shared folders (and the Library) on a phone.
      const roots = isMobile ? places : drives.map((d) => ({ name: d, path: d }));
      return roots.map((r) => ({ name: r.name, path: r.path, is_dir: true, size: 0, ext: "drive", modified: 0 }));
    }
    if (pick) return entries.filter((e) => e.is_dir || isImage(e.ext));
    const files = entries.filter((e) => !e.is_dir);
    const mediaNames = new Set(files.filter((e) => isMedia(e.ext)).map((e) => baseName(e.name)));
    const jpgs = new Map(files.filter((e) => e.ext === "jpg").map((e) => [baseName(e.name), e.path]));
    return entries
      .filter((e) => e.is_dir || e.ext !== "jpg" || !mediaNames.has(baseName(e.name)))
      .map((e) => ({ ...e, thumb: !e.is_dir && isMedia(e.ext) ? jpgs.get(baseName(e.name)) : undefined }));
  });

  const sel = $derived(rows[selected]);

  // Everything the selected song's file says about itself, for the preview pane (Windows only: a phone has none).
  type Details = {
    title: string | null;
    artist: string | null;
    album: string | null;
    album_artist: string | null;
    genre: string | null;
    year: number | null;
    track: number | null;
    track_total: number | null;
    disc: number | null;
    disc_total: number | null;
    comment: string | null;
    duration: number;
    bitrate: number | null;
    sample_rate: number | null;
    bit_depth: number | null;
    channels: number | null;
    art: string | null;
  };
  let details = $state<Details | null>(null);
  // A path, not the row itself, so reloading the folder doesn't read the same song again.
  const songPath = $derived(sel && !sel.is_dir && isMedia(sel.ext) ? sel.path : null);
  $effect(() => {
    const p = songPath;
    details = null;
    if (!p || isMobile) return;
    let stale = false;
    invoke<Details>("song_details", { path: p })
      .then((d) => !stale && (details = d))
      .catch(() => {});
    return () => (stale = true);
  });

  const previewPath = $derived(sel && !sel.is_dir ? (isImage(sel.ext) ? sel.path : (sel.thumb ?? details?.art ?? undefined)) : undefined);

  /** The preview's lines, as label and value; anything the file doesn't say is left out. */
  const facts = $derived.by<[string, string][]>(() => {
    if (!sel || sel.ext === "drive") return [];
    const d = details;
    const of = (n: number | null, total: number | null) => (n ? (total ? `${n} of ${total}` : String(n)) : "");
    const channels = d?.channels === 1 ? "Mono" : d?.channels === 2 ? "Stereo" : d?.channels ? `${d.channels}` : "";
    const lines: [string, string][] = [
      ["Title", d?.title ?? ""],
      ["Artist", d?.artist ?? ""],
      ["Album", d?.album ?? ""],
      ["Album artist", d?.album_artist ?? ""],
      ["Genre", d?.genre ?? ""],
      ["Year", d?.year ? String(d.year) : ""],
      ["Track", of(d?.track ?? null, d?.track_total ?? null)],
      ["Disc", of(d?.disc ?? null, d?.disc_total ?? null)],
      ["Length", d?.duration ? formatLength(d.duration) : ""],
      ["Type", kindLabel(sel)],
      ["Bitrate", d?.bitrate ? `${d.bitrate} kbps` : ""],
      ["Sample rate", d?.sample_rate ? `${(d.sample_rate / 1000).toFixed(1)} kHz` : ""],
      ["Bit depth", d?.bit_depth ? `${d.bit_depth}-bit` : ""],
      ["Channels", channels],
      ["Size", sel.is_dir ? "" : formatSize(sel.size)],
      ["Modified", sel.modified ? new Date(sel.modified * 1000).toLocaleString() : ""],
      ["Comment", d?.comment ?? ""],
    ];
    return lines.filter(([, v]) => v);
  });

  // "C:\Users\me" -> [{label:"C:", path:"C:\"}, {label:"Users", path:"C:\Users"}, ...]
  const crumbs = $derived.by(() => {
    const parts = path.split("\\").filter(Boolean);
    return parts.map((label, i) => {
      const p = parts.slice(0, i + 1).join("\\");
      return { label, path: i === 0 ? p + "\\" : p };
    });
  });

  // On a phone the top level is the list of places, and only the current folder's name is shown.
  const atRoot = $derived(isMobile && places.some((p) => p.path === path));
  const folderName = $derived(
    path === "" ? "STORAGE" : atRoot ? (places.find((p) => p.path === path)?.name ?? "").toUpperCase() : (path.split("/").filter(Boolean).at(-1) ?? ""),
  );

  // Phone only: whether Android lets the app see the music, videos and pictures.
  let storage = $state<"unknown" | "granted" | "denied">("unknown");

  async function allowStorage() {
    storage = (await invoke<boolean>("request_storage").catch(() => false)) ? "granted" : "denied";
    if (storage === "granted" && path) await go(path);
  }

  onMount(async () => {
    [drives, places, customIcons] = await Promise.all([
      invoke<string[]>("list_drives"),
      invoke<Place[]>("list_places"),
      invoke<Record<string, string>>("get_custom_icons"),
    ]);
    if (isMobile) storage = (await invoke<boolean>("storage_status").catch(() => false)) ? "granted" : "denied";
    const home = places.find((p) => p.name === "Library") ?? places.find((p) => p.name === "Music");
    // Pick up where you left off, falling back to the Library if that folder is gone. (A phone starts at its list of places.)
    await hub.ready;
    if (hub.folder) await go(hub.folder);
    if (path === "" && !isMobile) await go(home?.path ?? "");
  });

  // Reload the current folder when a download finishes, so the new file shows up.
  let seenDownloads = hub.doneCount;
  $effect(() => {
    const count = hub.doneCount;
    if (count === seenDownloads) return;
    seenDownloads = count;
    untrack(() => path && go(path));
  });

  /** Open a folder. `select` is a path to highlight afterwards (e.g. the item you just renamed). */
  async function go(target: string, select?: string) {
    error = "";
    loading = true;
    try {
      entries = target === "" ? [] : await invoke<Entry[]>("list_dir", { path: target });
      path = target;
      void hub.run("setFolder", target);
      const found = select ? rows.findIndex((r) => r.path === select) : -1;
      selected = found >= 0 ? found : rows.length > 0 ? 0 : -1;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
    if (select) await tick();
    if (select) listEl?.querySelector(".row.sel")?.scrollIntoView({ block: "nearest" });
    else listEl?.scrollTo(0, 0);
  }

  function up() {
    if (path === "") return;
    if (isMobile) return go(atRoot ? "" : path.slice(0, path.lastIndexOf("/")));
    const trimmed = path.replace(/\\$/, ""); // "C:\" -> "C:"
    const cut = trimmed.lastIndexOf("\\");
    // A drive root has no parent folder, so go back to the drive list.
    if (cut === -1) return go("");
    const parent = trimmed.slice(0, cut);
    go(parent.length === 2 ? parent + "\\" : parent); // "C:" -> "C:\"
  }

  /** Songs and videos from a folder listing, each with its thumbnail if one sits next to it. */
  function toTracks(list: Entry[]): Track[] {
    const jpgs = new Map(list.filter((e) => !e.is_dir && e.ext === "jpg").map((e) => [baseName(e.name), e.path]));
    return list
      .filter((e) => !e.is_dir && isMedia(e.ext))
      .map((e) => ({ title: titleFromFile(e.name), path: e.path, video: isVideo(e.ext), thumb: jpgs.get(baseName(e.name)) }));
  }

  function open(entry: Row) {
    if (pick) {
      if (entry.is_dir) go(entry.path);
      else if (isImage(entry.ext)) finishPick(entry);
      return;
    }
    if (entry.is_dir) {
      go(entry.path);
    } else if (isMedia(entry.ext)) {
      // Only this song: jump to it if it's already queued, otherwise add it to the end and play it.
      // The rest of the folder stays out of the queue (right-click a folder to add all of it).
      const queued = hub.queue.findIndex((t) => t.path === entry.path);
      if (queued >= 0) void hub.run("playAt", queued);
      else void hub.run("enqueue", toTracks(entries).filter((t) => t.path === entry.path), true);
    }
  }

  // ---- Actions behind the right-click menu ----

  /** Run something that may fail, and show the problem in a dialog instead of throwing. */
  async function attempt(work: () => Promise<unknown>): Promise<boolean> {
    try {
      await work();
      return true;
    } catch (e) {
      dialog = { kind: "error", message: String(e) };
      return false;
    }
  }

  function startRename(r: Row) {
    renamingPath = r.path;
    renameValue = r.name;
  }

  async function commitRename(r: Row) {
    if (renamingPath !== r.path) return; // already committed or cancelled
    renamingPath = null;
    const name = renameValue.trim();
    if (!name || name === r.name) return;
    let newPath = r.path;
    const ok = await attempt(async () => {
      newPath = await invoke<string>("rename_path", { path: r.path, newName: name, sibling: r.thumb ?? null });
    });
    if (ok) await hub.run("renamePath", r.path, newPath); // keep the queue pointing at the renamed file
    await go(path, ok ? newPath : r.path);
  }

  async function confirmDelete(r: Row) {
    dialog = null;
    const paths = r.thumb ? [r.path, r.thumb] : [r.path];
    const ok = await attempt(() => invoke("delete_paths", { paths }));
    if (ok) {
      delete customIcons[r.path.toLowerCase()];
      await hub.run("removePaths", paths); // take the deleted songs out of the queue
    }
    await go(path);
  }

  async function createFolder() {
    const name = newFolderName;
    dialog = null;
    let created = "";
    const ok = await attempt(async () => {
      created = await invoke<string>("make_dir", { parent: path, name });
    });
    if (ok) await go(path, created);
  }

  function startPick(kind: Pick["kind"], target: Row) {
    pick = { kind, target, returnTo: path };
    selected = rows.length > 0 ? 0 : -1;
  }

  async function finishPick(image: Row) {
    const p = pick;
    if (!p) return;
    pick = null;
    await attempt(async () => {
      if (p.kind === "thumbnail") {
        await invoke("set_thumbnail", { mediaPath: p.target.path, imagePath: image.path });
        thumbVersion++;
      } else {
        const icon = await invoke<string>("set_custom_icon", { path: p.target.path, imagePath: image.path });
        customIcons[p.target.path.toLowerCase()] = icon;
      }
    });
    await go(p.returnTo, p.target.path);
  }

  function cancelPick() {
    const p = pick;
    pick = null;
    if (p) go(p.returnTo, p.target.path);
  }

  async function resetIcon(r: Row) {
    await attempt(() => invoke("clear_custom_icon", { path: r.path }));
    delete customIcons[r.path.toLowerCase()];
  }

  async function addToQueue(r: Row) {
    await attempt(async () => {
      const list = r.is_dir ? await invoke<Entry[]>("list_dir", { path: r.path }) : entries;
      const tracks = toTracks(list);
      await hub.run("enqueue", r.is_dir ? tracks : tracks.filter((t) => t.path === r.path));
    });
  }

  async function addToPlaylist(r: Row) {
    await attempt(async () => {
      const list = r.is_dir ? await invoke<Entry[]>("list_dir", { path: r.path }) : entries;
      const tracks = toTracks(list);
      adding = r.is_dir ? tracks : tracks.filter((t) => t.path === r.path);
    });
  }

  const copyPath = (r: Row) => attempt(() => navigator.clipboard.writeText(r.path));
  const reveal = (r: Row) => attempt(() => invoke("reveal_in_explorer", { path: r.path }));

  function menuFor(r: Row | null): MenuItem[] {
    if (pick) return [];
    if (!r) {
      return path === "" ? [] : [{ label: "New folder", action: () => ((newFolderName = ""), (dialog = { kind: "newfolder" })) }, { label: "Refresh", action: () => go(path) }];
    }
    const properties = { label: "Properties", action: () => (dialog = { kind: "props", row: r }) };
    if (r.ext === "drive") {
      return [{ label: "Open", action: () => open(r) }, { separator: true }, { label: "Show in Windows Explorer", action: () => reveal(r) }, properties];
    }
    const media = !r.is_dir && isMedia(r.ext);
    const items: MenuItem[] = [
      { label: media ? "Play" : "Open", action: () => open(r) },
      ...(media || r.is_dir
        ? [
            { label: "Add to queue", action: () => addToQueue(r) },
            { label: "Add to playlist...", action: () => addToPlaylist(r) },
          ]
        : []),
      { separator: true },
      { label: "Rename", action: () => startRename(r) },
      ...(media
        ? [
            { label: "Edit details...", action: () => (editingSong = r.path) },
            { label: "Fix name...", action: () => (fixing = [r.path]) },
          ]
        : []),
      { label: "Delete", danger: true, action: () => (dialog = { kind: "delete", row: r }) },
      { separator: true },
      ...(!r.is_dir && isImage(r.ext) ? [{ label: "Set as background", action: () => hub.run("setSettings", { background: r.path }) }] : []),
      { label: "Change icon...", action: () => startPick("icon", r) },
      ...(customIcons[r.path.toLowerCase()] ? [{ label: "Reset icon", action: () => resetIcon(r) }] : []),
      ...(media ? [{ label: "Change thumbnail...", action: () => startPick("thumbnail", r) }] : []),
      { separator: true },
      { label: "Copy path", action: () => copyPath(r) },
      { label: "Show in Windows Explorer", action: () => reveal(r) },
      properties,
    ];
    return items;
  }

  function showMenu(e: MouseEvent, r: Row | null, index = -1) {
    e.preventDefault();
    e.stopPropagation();
    menuAt(e.clientX, e.clientY, r, index);
  }

  /** Open a row's menu at a point (the right-click, or under its "..." button). */
  function menuAt(x: number, y: number, r: Row | null, index = -1) {
    if (index >= 0) selected = index;
    const items = menuFor(r);
    menu = items.length > 0 ? { x, y, items } : null;
  }

  async function onkey(e: KeyboardEvent) {
    if (renamingPath) return; // typing a new name
    if (e.key === "ArrowDown") selected = Math.min(selected + 1, rows.length - 1);
    else if (e.key === "ArrowUp") selected = Math.max(selected - 1, 0);
    else if (e.key === "Enter" && rows[selected]) open(rows[selected]);
    else if (e.key === "Backspace") up();
    else if (e.key === "F2" && sel && !pick && sel.ext !== "drive") startRename(sel);
    else if (e.key === "Delete" && sel && !pick && sel.ext !== "drive") dialog = { kind: "delete", row: sel };
    else return;
    e.preventDefault();
    await tick();
    listEl.querySelector(".row.sel")?.scrollIntoView({ block: "nearest" });
  }

  /** Select the name (without its extension) as soon as the rename box appears. */
  function focusName(node: HTMLInputElement, name: string) {
    node.focus();
    const dot = name.lastIndexOf(".");
    node.setSelectionRange(0, dot > 0 ? dot : name.length);
  }

  function formatSize(bytes: number): string {
    if (bytes < 1024) return `${bytes} B`;
    if (bytes < 1024 ** 2) return `${(bytes / 1024).toFixed(0)} KB`;
    if (bytes < 1024 ** 3) return `${(bytes / 1024 ** 2).toFixed(1)} MB`;
    return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  }

  function iconFor(e: Entry): string {
    if (e.ext === "drive") return "drive";
    if (e.is_dir) return "folder_closed";
    if (isAudio(e.ext)) return "audio_music_file";
    if (isVideo(e.ext)) return "video_file";
    return "text_file";
  }

  const iconSrc = (r: Row) => {
    const custom = customIcons[r.path.toLowerCase()];
    return custom ? convertFileSrc(custom) : undefined;
  };

  const kindLabel = (r: Row) => (r.ext === "drive" ? "Drive" : r.is_dir ? "Folder" : r.ext ? `${r.ext.toUpperCase()} file` : "File");
</script>

<div class="flex min-h-0 flex-1 flex-col gap-1">
  {#if pick}
    <div class="flex items-center gap-1.5 bg-magenta px-1.5 py-1 text-space">
      <span class="min-w-0 flex-1 truncate text-sm">PICK AN IMAGE FOR THE {pick.kind.toUpperCase()} OF "{pick.target.name}"</span>
      <button class={["btn", tool]} onclick={() => sel && finishPick(sel)} disabled={!sel || sel.is_dir || !isImage(sel.ext)}>USE THIS</button>
      <button class="btn" onclick={cancelPick}>CANCEL</button>
    </div>
  {/if}

  <div class="flex gap-1">
    <button class={["btn", tool, isMobile && "px-3 py-1.5"]} onclick={up} disabled={path === ""} aria-label="Up one folder">&lt;</button>
    <button class={["btn", tool, isMobile && "px-3 py-1.5"]} onclick={() => go(path)} disabled={path === ""} aria-label="Refresh">R</button>
    <ViewPicker />
    {#if !pick && songPaths.length > 0}
      <button class={["btn", tool, isMobile && "px-3 py-1.5"]} onclick={() => (fixing = songPaths)} title="Clean up the song names in this folder">FIX</button>
    {/if}
    <div class="sunken flex flex-1 items-center overflow-hidden px-1 py-0.5 whitespace-nowrap">
      {#if isMobile}
        <span class="min-w-0 flex-1 truncate px-0.5">{folderName}</span>
      {:else}
        <button class={crumb} onclick={() => go("")}>This PC</button>
        {#each crumbs as c}
          <span class="text-dim">\</span>
          <button class={crumb} onclick={() => go(c.path)}>{c.label}</button>
        {/each}
      {/if}
    </div>
  </div>

  <div class="flex min-h-0 flex-1 gap-1" bind:this={bodyEl}>
    {#if !isMobile}
      <nav class="sunken flex w-[130px] flex-col gap-0.5 overflow-auto p-1">
        <button class={place} onclick={() => go("")}><Icon name="this_computer" size={16} /> This PC</button>
        {#each places as p}
          <button class={place} onclick={() => go(p.path)}><Icon name="folder_closed" size={16} /> {p.name}</button>
        {/each}
      </nav>
    {/if}

    <div
      class="sunken flex-1 overflow-y-auto outline-none focus-visible:[border-color:var(--edge-dark)_var(--cyan)_var(--cyan)_var(--edge-dark)]"
      bind:this={listEl}
      tabindex="0"
      onkeydown={onkey}
      oncontextmenu={(e) => showMenu(e, null)}
      role="listbox"
      aria-label="Files"
    >
      {#if isMobile && storage === "denied"}
        <div class="m-1.5 flex flex-col gap-1.5 bg-panel p-2">
          <span class="text-sm leading-[1.4]">Star Tunes needs permission to see the music, videos and pictures on your phone.</span>
          <button class="btn py-2" onclick={allowStorage}>ALLOW ACCESS</button>
          <span class="text-sm leading-[1.4] text-dim">If nothing happens, turn it on in Android Settings, Apps, Star Tunes, Permissions.</span>
        </div>
      {/if}
      {#if error}
        <p class="m-0 mb-1.5 p-3 text-magenta">Can't open this folder.<br /><LinkText text={error} /></p>
      {:else if loading}
        <p class="m-0 mb-1.5 p-3 text-dim">Loading...</p>
      {:else if rows.length === 0}
        <p class="m-0 mb-1.5 p-3 text-dim">This folder is empty.</p>
      {/if}

      {#each rows as r, i (r.path)}
        <!-- "row" and "sel" are hooks for the scroll-into-view code above, besides the styles. -->
        <div
          class={[
            "row flex cursor-default items-center gap-2 px-1.5",
            isMobile ? "py-2.5" : "py-0.5",
            i === selected ? "sel bg-cyan text-space" : !r.is_dir && !isMedia(r.ext) && !(pick && isImage(r.ext)) && "text-dim",
          ]}
          role="option"
          aria-selected={i === selected}
          onclick={() => (isMobile ? ((selected = i), open(r)) : (selected = i))}
          ondblclick={() => open(r)}
          oncontextmenu={(e) => showMenu(e, r, i)}
          onkeydown={null}
          tabindex="-1"
        >
          {#if !isMedia(r.ext) || renamingPath === r.path || (!showsPicture(hub.settings.listView) && iconSrc(r))}<Icon name={iconFor(r)} src={iconSrc(r)} size={20} />{/if}
          {#if renamingPath === r.path}
            <input
              class="min-w-0 flex-1 [font:inherit] border-2 border-solid border-magenta bg-space px-1 py-px text-fg outline-none select-text"
              bind:value={renameValue}
              use:focusName={r.name}
              onkeydown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter") commitRename(r);
                else if (e.key === "Escape") renamingPath = null;
              }}
              onblur={() => commitRename(r)}
              onclick={(e) => e.stopPropagation()}
              ondblclick={(e) => e.stopPropagation()}
              aria-label="New name"
            />
          {:else if isMedia(r.ext)}
            <!-- A song or video shows what the VIEW button asks for. -->
            <SongLabel title={titleFromFile(r.name)} view={hub.settings.listView} path={r.path} thumb={r.thumb ?? null} icon={iconFor(r)} iconSrc={iconSrc(r)} />
          {:else}
            <span class="flex-1 truncate">{r.name}</span>
          {/if}
          <span class="text-sm opacity-80">{r.is_dir ? "" : formatSize(r.size)}</span>
          {#if isMobile && !pick && r.ext !== "drive" && (r.is_dir || isMedia(r.ext))}
            <MenuDots label={r.name} onmenu={(x, y) => menuAt(x, y, r, i)} />
          {/if}
        </div>
      {/each}
    </div>

    {#if !isMobile}
      <!-- Drag the preview's edge to make it wider or narrower. -->
      <div
        class="group -mx-1 flex w-2 flex-none cursor-col-resize justify-center"
        role="separator"
        aria-orientation="vertical"
        aria-label="Resize the preview"
        title="Drag to resize the preview"
        onpointerdown={resizePreview}
      >
        <div class={["w-0.5", dragWidth !== null ? "bg-cyan" : "group-hover:bg-cyan"]}></div>
      </div>
    {/if}
    <aside class={["sunken flex-none flex-col gap-1.5 overflow-y-auto p-1.5", isMobile ? "hidden" : "flex"]} style="width:{previewWidth}px" aria-label="Preview">
      {#if previewPath}
        {#key `${previewPath}${thumbVersion}`}
          <img class="block aspect-video w-full object-cover [image-rendering:auto]" src="{convertFileSrc(previewPath)}?v={thumbVersion}" alt="Preview of {sel?.name}" draggable="false" />
        {/key}
      {:else}
        <p class="m-0 py-6 text-center text-sm text-dim">NO PREVIEW</p>
      {/if}
      {#if sel && sel.ext !== "drive"}
        <div class="text-sm [word-break:break-word]">{sel.name}</div>
        <table class="w-full border-collapse text-sm">
          <tbody>
            {#each facts as [name, text] (name)}
              <tr><th class={label}>{name}</th><td class="px-0 py-0.5 [word-break:break-word]"><LinkText {text} /></td></tr>
            {/each}
          </tbody>
        </table>
      {/if}
    </aside>
  </div>

  <div class="sunken px-1.5 py-0.5 text-sm text-dim">{rows.length} item{rows.length === 1 ? "" : "s"} &middot; {#if isMobile}tap a song to play &middot; hold for more{:else}double-click a song to play &middot; right-click for more{/if}</div>
</div>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onclose={() => (menu = null)} />
{/if}

{#if adding}
  <PlaylistPicker tracks={adding} onclose={() => (adding = null)} />
{/if}

{#if editingSong}
  <SongEditor
    path={editingSong}
    onclose={(saved) => {
      editingSong = null;
      if (saved) void go(path, saved);
    }}
  />
{/if}

{#if fixing}
  <FixNames
    paths={fixing}
    onclose={(changed) => {
      fixing = null;
      if (changed) void go(path);
    }}
  />
{/if}

{#if dialog?.kind === "delete"}
  {@const row = dialog.row}
  <Modal title="Delete" onclose={() => (dialog = null)}>
    <p class="m-0 mb-1.5">{isMobile ? `Delete "${row.name}"?` : `Move "${row.name}" to the Recycle Bin?`}{row.is_dir ? " Everything inside it goes too." : ""}{row.thumb ? " Its thumbnail goes with it." : ""}</p>
    {#if isMobile}
      <p class="m-0 mb-1.5 text-sm text-magenta">A phone has no Recycle Bin: this can't be undone.</p>
    {:else}
      <p class="m-0 mb-1.5 text-sm text-dim">You can restore it from the Recycle Bin.</p>
    {/if}
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>CANCEL</button>
      <button class="btn text-magenta" onclick={() => confirmDelete(row)}>DELETE</button>
    {/snippet}
  </Modal>
{:else if dialog?.kind === "newfolder"}
  <Modal title="New folder" onclose={() => (dialog = null)}>
    <form
      id="newfolder"
      onsubmit={(e) => {
        e.preventDefault();
        createFolder();
      }}
    >
      <!-- svelte-ignore a11y_autofocus -->
      <input class="sunken w-full [font:inherit] px-1.5 py-1 text-fg outline-none select-text" bind:value={newFolderName} placeholder="Folder name" aria-label="Folder name" autofocus />
    </form>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>CANCEL</button>
      <button class="btn" type="submit" form="newfolder">CREATE</button>
    {/snippet}
  </Modal>
{:else if dialog?.kind === "props"}
  {@const row = dialog.row}
  <Modal title="Properties" onclose={() => (dialog = null)}>
    <table class="w-full border-collapse text-sm">
      <tbody>
        <tr><th class={label}>Name</th><td class={value}>{row.name}</td></tr>
        <tr><th class={label}>Type</th><td class={value}>{kindLabel(row)}</td></tr>
        {#if !row.is_dir}<tr><th class={label}>Size</th><td class={value}>{formatSize(row.size)}</td></tr>{/if}
        {#if row.modified}<tr><th class={label}>Modified</th><td class={value}>{new Date(row.modified * 1000).toLocaleString()}</td></tr>{/if}
        <tr><th class={label}>Location</th><td class={value}>{row.path}</td></tr>
        {#if row.thumb}<tr><th class={label}>Thumbnail</th><td class={value}>{row.thumb}</td></tr>{/if}
      </tbody>
    </table>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>OK</button>
    {/snippet}
  </Modal>
{:else if dialog?.kind === "error"}
  <Modal title="Something went wrong" onclose={() => (dialog = null)}>
    <p class="m-0 mb-1.5 text-magenta"><LinkText text={dialog.message} /></p>
    {#if needsAllFiles(dialog.message)}<AllFilesButton />{/if}
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>OK</button>
    {/snippet}
  </Modal>
{/if}
