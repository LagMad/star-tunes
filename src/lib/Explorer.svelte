<script lang="ts">
  import { convertFileSrc, invoke } from "@tauri-apps/api/core";
  import { onMount, tick, untrack } from "svelte";
  import ContextMenu, { type MenuItem } from "./ContextMenu.svelte";
  import { hub } from "./hub.svelte";
  import Icon from "./Icon.svelte";
  import { isAudio, isMedia, isVideo, titleFromFile, type Track } from "./media";
  import Modal from "./Modal.svelte";

  type Entry = { name: string; path: string; is_dir: boolean; size: number; ext: string; modified: number };
  type Row = Entry & { thumb?: string };
  type Place = { name: string; path: string };
  type Pick = { kind: "thumbnail" | "icon"; target: Row; returnTo: string };
  type Dialog = { kind: "delete"; row: Row } | { kind: "newfolder" } | { kind: "props"; row: Row } | { kind: "error"; message: string };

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
  let renameValue = $state("");
  let newFolderName = $state("");
  let customIcons = $state<Record<string, string>>({}); // item path (lowercase) -> icon image
  let thumbVersion = $state(0); // bumped when a thumbnail changes, so the old picture isn't cached

  // A song's thumbnail is the .jpg with the same name next to it. Those .jpg files are
  // hidden from the list (they show up as previews instead) so the library stays tidy.
  // While picking an image they must stay visible, since they're exactly what you may want.
  const rows = $derived.by<Row[]>(() => {
    if (path === "") return drives.map((d) => ({ name: d, path: d, is_dir: true, size: 0, ext: "drive", modified: 0 }));
    if (pick) return entries.filter((e) => e.is_dir || isImage(e.ext));
    const files = entries.filter((e) => !e.is_dir);
    const mediaNames = new Set(files.filter((e) => isMedia(e.ext)).map((e) => baseName(e.name)));
    const jpgs = new Map(files.filter((e) => e.ext === "jpg").map((e) => [baseName(e.name), e.path]));
    return entries
      .filter((e) => e.is_dir || e.ext !== "jpg" || !mediaNames.has(baseName(e.name)))
      .map((e) => ({ ...e, thumb: !e.is_dir && isMedia(e.ext) ? jpgs.get(baseName(e.name)) : undefined }));
  });

  const sel = $derived(rows[selected]);
  const previewPath = $derived(sel && !sel.is_dir ? (isImage(sel.ext) ? sel.path : sel.thumb) : undefined);

  // "C:\Users\me" -> [{label:"C:", path:"C:\"}, {label:"Users", path:"C:\Users"}, ...]
  const crumbs = $derived.by(() => {
    const parts = path.split("\\").filter(Boolean);
    return parts.map((label, i) => {
      const p = parts.slice(0, i + 1).join("\\");
      return { label, path: i === 0 ? p + "\\" : p };
    });
  });

  onMount(async () => {
    [drives, places, customIcons] = await Promise.all([
      invoke<string[]>("list_drives"),
      invoke<Place[]>("list_places"),
      invoke<Record<string, string>>("get_custom_icons"),
    ]);
    const home = places.find((p) => p.name === "Library") ?? places.find((p) => p.name === "Music");
    // Pick up where you left off, falling back to the Library if that folder is gone.
    await hub.ready;
    if (hub.folder) await go(hub.folder);
    if (path === "") await go(home?.path ?? "");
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
      ...(media || r.is_dir ? [{ label: "Add to queue", action: () => addToQueue(r) }] : []),
      { separator: true },
      { label: "Rename", action: () => startRename(r) },
      { label: "Delete", danger: true, action: () => (dialog = { kind: "delete", row: r }) },
      { separator: true },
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
    if (index >= 0) selected = index;
    const items = menuFor(r);
    menu = items.length > 0 ? { x: e.clientX, y: e.clientY, items } : null;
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

<div class="explorer">
  {#if pick}
    <div class="pickbar">
      <span class="msg-pick">PICK AN IMAGE FOR THE {pick.kind.toUpperCase()} OF "{pick.target.name}"</span>
      <button class="btn" onclick={() => sel && finishPick(sel)} disabled={!sel || sel.is_dir || !isImage(sel.ext)}>USE THIS</button>
      <button class="btn" onclick={cancelPick}>CANCEL</button>
    </div>
  {/if}

  <div class="bar">
    <button class="btn" onclick={up} disabled={path === ""} aria-label="Up one folder">&lt;</button>
    <button class="btn" onclick={() => go(path)} disabled={path === ""} aria-label="Refresh">R</button>
    <div class="path sunken">
      <button class="crumb" onclick={() => go("")}>This PC</button>
      {#each crumbs as c}
        <span class="sep">\</span>
        <button class="crumb" onclick={() => go(c.path)}>{c.label}</button>
      {/each}
    </div>
  </div>

  <div class="main">
    <nav class="places sunken">
      <button class="place" onclick={() => go("")}><Icon name="this_computer" size={16} /> This PC</button>
      {#each places as p}
        <button class="place" onclick={() => go(p.path)}><Icon name="folder_closed" size={16} /> {p.name}</button>
      {/each}
    </nav>

    <div
      class="list sunken"
      bind:this={listEl}
      tabindex="0"
      onkeydown={onkey}
      oncontextmenu={(e) => showMenu(e, null)}
      role="listbox"
      aria-label="Files"
    >
      {#if error}
        <p class="msg err">Can't open this folder.<br />{error}</p>
      {:else if loading}
        <p class="msg">Loading...</p>
      {:else if rows.length === 0}
        <p class="msg">This folder is empty.</p>
      {/if}

      {#each rows as r, i (r.path)}
        <div
          class="row"
          class:sel={i === selected}
          class:dim={!r.is_dir && !isMedia(r.ext) && !(pick && isImage(r.ext))}
          role="option"
          aria-selected={i === selected}
          onclick={() => (selected = i)}
          ondblclick={() => open(r)}
          oncontextmenu={(e) => showMenu(e, r, i)}
          onkeydown={null}
          tabindex="-1"
        >
          <Icon name={iconFor(r)} src={iconSrc(r)} size={20} />
          {#if renamingPath === r.path}
            <input
              class="rename"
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
          {:else}
            <span class="name">{r.name}</span>
          {/if}
          <span class="size">{r.is_dir ? "" : formatSize(r.size)}</span>
        </div>
      {/each}
    </div>

    <aside class="preview sunken" aria-label="Preview">
      {#if previewPath}
        {#key `${previewPath}${thumbVersion}`}
          <img src="{convertFileSrc(previewPath)}?v={thumbVersion}" alt="Preview of {sel?.name}" draggable="false" />
        {/key}
      {:else}
        <p class="none">NO PREVIEW</p>
      {/if}
      {#if sel && sel.ext !== "drive"}
        <div class="pname">{sel.name}</div>
        {#if !sel.is_dir}<div class="psize">{formatSize(sel.size)}</div>{/if}
      {/if}
    </aside>
  </div>

  <div class="status sunken">{rows.length} item{rows.length === 1 ? "" : "s"} &middot; double-click a song to play &middot; right-click for more</div>
</div>

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onclose={() => (menu = null)} />
{/if}

{#if dialog?.kind === "delete"}
  {@const row = dialog.row}
  <Modal title="Delete" onclose={() => (dialog = null)}>
    <p>Move "{row.name}" to the Recycle Bin?{row.is_dir ? " Everything inside it goes too." : ""}{row.thumb ? " Its thumbnail goes with it." : ""}</p>
    <p class="hint">You can restore it from the Recycle Bin.</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>CANCEL</button>
      <button class="btn danger" onclick={() => confirmDelete(row)}>DELETE</button>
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
      <input class="field sunken" bind:value={newFolderName} placeholder="Folder name" aria-label="Folder name" autofocus />
    </form>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>CANCEL</button>
      <button class="btn" type="submit" form="newfolder">CREATE</button>
    {/snippet}
  </Modal>
{:else if dialog?.kind === "props"}
  {@const row = dialog.row}
  <Modal title="Properties" onclose={() => (dialog = null)}>
    <table>
      <tbody>
        <tr><th>Name</th><td>{row.name}</td></tr>
        <tr><th>Type</th><td>{kindLabel(row)}</td></tr>
        {#if !row.is_dir}<tr><th>Size</th><td>{formatSize(row.size)}</td></tr>{/if}
        {#if row.modified}<tr><th>Modified</th><td>{new Date(row.modified * 1000).toLocaleString()}</td></tr>{/if}
        <tr><th>Location</th><td>{row.path}</td></tr>
        {#if row.thumb}<tr><th>Thumbnail</th><td>{row.thumb}</td></tr>{/if}
      </tbody>
    </table>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>OK</button>
    {/snippet}
  </Modal>
{:else if dialog?.kind === "error"}
  <Modal title="Something went wrong" onclose={() => (dialog = null)}>
    <p class="errtext">{dialog.message}</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>OK</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .explorer {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .pickbar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 4px 6px;
    background: var(--magenta);
    color: var(--space);
  }
  .msg-pick {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-size: 11px;
  }
  .bar {
    display: flex;
    gap: 4px;
  }
  .path {
    flex: 1;
    display: flex;
    align-items: center;
    padding: 2px 4px;
    overflow: hidden;
    white-space: nowrap;
  }
  .crumb {
    background: none;
    border: none;
    padding: 0 2px;
  }
  .crumb:hover {
    color: var(--cyan);
    text-decoration: underline;
  }
  .sep {
    color: var(--dim);
  }
  .main {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 4px;
  }
  .places {
    width: 130px;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: auto;
  }
  .place {
    display: flex;
    align-items: center;
    gap: 6px;
    background: none;
    border: none;
    text-align: left;
    padding: 3px;
  }
  .place:hover {
    background: var(--panel);
    color: var(--cyan);
  }
  .list {
    flex: 1;
    overflow-y: auto;
    outline: none;
  }
  .list:focus-visible {
    border-color: var(--edge-dark) var(--cyan) var(--cyan) var(--edge-dark);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 2px 6px;
    cursor: default;
  }
  .row.sel {
    background: var(--cyan);
    color: var(--space);
  }
  .row.dim {
    color: var(--dim);
  }
  .row.dim.sel {
    color: var(--space);
  }
  .name {
    flex: 1;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .rename {
    flex: 1;
    min-width: 0;
    font: inherit;
    padding: 1px 4px;
    color: var(--text);
    background: var(--space);
    border: 2px solid var(--magenta);
    outline: none;
    user-select: text;
  }
  .size {
    font-size: 11px;
    opacity: 0.8;
  }
  .preview {
    width: 190px;
    flex: none;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    overflow-y: auto;
  }
  .preview img {
    display: block;
    width: 100%;
    aspect-ratio: 16 / 9;
    object-fit: cover;
    image-rendering: auto;
  }
  .none {
    margin: 0;
    padding: 24px 0;
    text-align: center;
    font-size: 11px;
    color: var(--dim);
  }
  .pname {
    font-size: 11px;
    word-break: break-word;
  }
  .psize {
    font-size: 11px;
    color: var(--dim);
  }
  .msg {
    padding: 12px;
    color: var(--dim);
  }
  .msg.err {
    color: var(--magenta);
  }
  .status {
    padding: 2px 6px;
    font-size: 11px;
    color: var(--dim);
  }
  button:disabled {
    opacity: 0.4;
    cursor: default;
  }
  /* Dialog contents */
  p {
    margin: 0 0 6px;
  }
  .hint {
    font-size: 11px;
    color: var(--dim);
  }
  .errtext {
    color: var(--magenta);
  }
  .btn.danger {
    color: var(--magenta);
  }
  .field {
    width: 100%;
    padding: 4px 6px;
    font: inherit;
    color: var(--text);
    outline: none;
    user-select: text;
  }
  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 11px;
  }
  th {
    width: 74px;
    padding: 2px 8px 2px 0;
    text-align: left;
    font-weight: 400;
    color: var(--dim);
    vertical-align: top;
  }
  td {
    padding: 2px 0;
    word-break: break-all;
  }
</style>
