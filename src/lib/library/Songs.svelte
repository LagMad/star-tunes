<script lang="ts">
  import LinkText from "$lib/ui/LinkText.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, untrack } from "svelte";
  import { hub } from "$lib/core/hub.svelte";
  import { isVideo, type Track } from "$lib/player/media";
  import ContextMenu, { type MenuItem } from "$lib/ui/ContextMenu.svelte";
  import MenuDots from "$lib/ui/MenuDots.svelte";
  import LetterRail from "./LetterRail.svelte";
  import { groupByLetter } from "./listView";
  import PlaylistPicker from "./PlaylistPicker.svelte";
  import FixNames from "./FixNames.svelte";
  import SongEditor from "./SongEditor.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import AllFilesButton from "$lib/library/AllFilesButton.svelte";
  import { needsAllFiles } from "$lib/library/allFiles";
  import SongLabel from "./SongLabel.svelte";
  import ViewPicker from "./ViewPicker.svelte";

  // Phone only: every song on the phone, from Android's own index, wherever the file is.
  // `thumb` (the .jpg next to it) only comes with songs from the Library.
  type Song = { path: string; title: string; artist: string | null; duration: number; thumb?: string | null };
  type Songs = { songs: Song[]; asked: number };

  let songs = $state<Song[]>([]);
  let query = $state("");
  let busy = $state(false);
  let allowed = $state(true);
  let message = $state("");

  const shown = $derived.by(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean);
    if (words.length === 0) return songs;
    return songs.filter((s) => {
      const text = `${s.title} ${s.artist ?? ""}`.toLowerCase();
      return words.every((w) => text.includes(w));
    });
  });

  // Sections by first letter, in the order the A-Z strip jumps through (Android's own order can split a letter).
  const groups = $derived(groupByLetter(shown, (s) => s.title));
  const ordered = $derived(groups.flatMap((g) => g.items));
  const present = $derived(new Set(groups.map((g) => g.letter)));

  let listEl: HTMLDivElement;
  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  let adding = $state<Track[] | null>(null);
  // The song being edited, fixed or deleted from its menu.
  let editingSong = $state<string | null>(null);
  let fixing = $state<string[] | null>(null);
  let deleting = $state<Song | null>(null);
  let failure = $state("");

  const extOf = (path: string) => path.slice(path.lastIndexOf(".") + 1).toLowerCase();
  // A video file must say so: on a phone its sound is then played apart from the picture, so it keeps going in the background.
  const toTrack = (s: Song): Track => ({
    title: s.artist ? `${s.title} - ${s.artist}` : s.title,
    path: s.path,
    video: isVideo(extOf(s.path)),
    thumb: s.thumb ?? undefined,
  });

  function jump(letter: string) {
    listEl.querySelector(`[data-letter="${letter}"]`)?.scrollIntoView({ block: "start" });
  }

  /** The same choices as a song's menu in Browse, for what All Songs can do. */
  function menuFor(s: Song): MenuItem[] {
    return [
      { label: "Play", action: () => play(s) },
      { label: "Add to queue", action: () => void hub.run("enqueue", [toTrack(s)]) },
      { label: "Add to playlist...", action: () => (adding = [toTrack(s)]) },
      { separator: true },
      { label: "Edit details...", action: () => (editingSong = s.path) },
      { label: "Fix name...", action: () => (fixing = [s.path]) },
      { label: "Delete", danger: true, action: () => (deleting = s) },
      { separator: true },
      { label: "Copy path", action: () => void navigator.clipboard.writeText(s.path).catch(() => {}) },
    ];
  }

  /** Delete a song for good (a phone has no Recycle Bin), with its thumbnail. */
  async function confirmDelete(s: Song) {
    deleting = null;
    const paths = s.thumb ? [s.path, s.thumb] : [s.path];
    try {
      await invoke("delete_paths", { paths });
      await hub.run("removePaths", paths); // out of the queue and playlists too
      songs = songs.filter((x) => x.path !== s.path);
    } catch (e) {
      failure = String(e);
    }
  }

  /** Read the list. A full scan first asks Android to index files it hasn't seen, which takes longer. */
  async function load(fullScan: boolean) {
    busy = true;
    message = fullScan ? "Scanning the whole phone..." : "";
    const before = songs.length;
    try {
      allowed = await invoke<boolean>("storage_status");
      if (!allowed) return;
      const [result, library] = await Promise.all([invoke<Songs>("list_songs", { fullScan }), invoke<Song[]>("library_songs").catch(() => [] as Song[])]);
      // Downloads live in the app's own Library folder, which Android's song index never sees.
      const indexed = new Set(result.songs.map((s) => s.path));
      songs = [...result.songs, ...library.filter((s) => !indexed.has(s.path))];
      const added = songs.length - before;
      if (fullScan) message = `Full scan done: ${songs.length} songs, ${result.asked} file${result.asked === 1 ? "" : "s"} newly found.`;
      else if (before > 0) message = added > 0 ? `${added} new song${added === 1 ? "" : "s"} found.` : "No new songs.";
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }

  async function allow() {
    allowed = await invoke<boolean>("request_storage").catch(() => false);
    if (allowed) await load(false);
  }

  /** Play just this song, like tapping it in Browse. */
  function play(s: Song) {
    const queued = hub.queue.findIndex((t) => t.path === s.path);
    if (queued >= 0) void hub.run("playAt", queued);
    else void hub.run("enqueue", [toTrack(s)], true);
  }

  const playAll = () => void hub.run("play", ordered.map(toTrack), 0);

  onMount(() => void load(false));

  // A download that finishes while this page is open shows up without a rescan.
  let seenDownloads = hub.doneCount;
  $effect(() => {
    const count = hub.doneCount;
    if (count === seenDownloads) return;
    seenDownloads = count;
    untrack(() => void load(false));
  });
</script>

<div class="flex min-h-0 flex-1 flex-col gap-1">
  <div class="flex gap-1">
    <input
      class="sunken min-w-0 flex-1 [font:inherit] px-1.5 py-2 text-fg outline-none select-text focus:[border-color:var(--edge-dark)_var(--cyan)_var(--cyan)_var(--edge-dark)]"
      bind:value={query}
      placeholder="Search songs"
      aria-label="Search songs"
    />
    <ViewPicker />
  </div>
  <div class="flex gap-1">
    <button class="btn flex-1 py-2 disabled:cursor-default disabled:opacity-50" onclick={() => load(false)} disabled={busy}>QUICK SCAN</button>
    <button class="btn flex-1 py-2 disabled:cursor-default disabled:opacity-50" onclick={() => load(true)} disabled={busy}>FULL SCAN</button>
    <button class="btn flex-1 py-2 disabled:cursor-default disabled:opacity-50" onclick={playAll} disabled={busy || shown.length === 0}>PLAY ALL</button>
  </div>
  {#if message}<div class="text-sm leading-[1.4] text-lime [word-break:break-word]"><LinkText text={message} /></div>{/if}

  <div class="flex min-h-0 flex-1 gap-0.5">
    <div class="sunken min-h-0 flex-1 overflow-y-auto" id="songlist" bind:this={listEl}>
      {#if !allowed}
        <div class="m-1.5 flex flex-col gap-1.5 bg-panel p-2">
          <span class="text-sm leading-[1.4]">Star Tunes needs permission to see the music on your phone.</span>
          <button class="btn py-2" onclick={allow}>ALLOW ACCESS</button>
        </div>
      {:else if busy && songs.length === 0}
        <p class="m-0 p-3 text-dim">Loading...</p>
      {:else if shown.length === 0}
        <p class="m-0 p-3 text-dim">{songs.length === 0 ? "No songs found. Try FULL SCAN." : "No song matches."}</p>
      {/if}
      {#each groups as g (g.letter)}
        <!-- Each letter is its own section: its heading sticks only while its songs are on screen, and the A-Z strip
             jumps to the section (a heading that is stuck at the top looks already visible, so jumping up to it did nothing). -->
        <section data-letter={g.letter}>
          <div class="sticky top-0 z-1 border-b border-edge-dark bg-panel-2 px-1.5 py-0.5 text-sm text-magenta">{g.letter}</div>
          {#each g.items as s (s.path)}
            <div class="flex items-center border-b border-edge-dark hover:bg-cyan hover:text-space" role="listitem" oncontextmenu={(e) => (e.preventDefault(), (menu = { x: e.clientX, y: e.clientY, items: menuFor(s) }))}>
              <button class="flex min-w-0 flex-1 border-none bg-transparent px-1.5 py-2 text-left text-inherit" onclick={() => play(s)}>
                <SongLabel title={s.title} view={hub.settings.listView} path={s.path} artist={s.artist} duration={s.duration} />
              </button>
              <MenuDots label={s.title} onmenu={(x, y) => (menu = { x, y, items: menuFor(s) })} />
            </div>
          {/each}
        </section>
      {/each}
    </div>
    {#if groups.length > 1}<LetterRail {present} onjump={jump} />{/if}
  </div>
  <div class="sunken px-1.5 py-0.5 text-sm text-dim">{shown.length} of {songs.length} songs &middot; tap one to play</div>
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
      if (saved) void load(false);
    }}
  />
{/if}

{#if fixing}
  <FixNames
    paths={fixing}
    onclose={(changed) => {
      fixing = null;
      if (changed) void load(false);
    }}
  />
{/if}

{#if deleting}
  {@const song = deleting}
  <Modal title="Delete" onclose={() => (deleting = null)}>
    <p class="m-0 mb-1.5">Delete "{song.title}"?{song.thumb ? " Its thumbnail goes with it." : ""}</p>
    <p class="m-0 mb-1.5 text-sm text-magenta">A phone has no Recycle Bin: this can't be undone.</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (deleting = null)}>CANCEL</button>
      <button class="btn text-magenta" onclick={() => confirmDelete(song)}>DELETE</button>
    {/snippet}
  </Modal>
{/if}

{#if failure}
  <Modal title="Something went wrong" onclose={() => (failure = "")}>
    <p class="m-0 mb-1.5 text-magenta"><LinkText text={failure} /></p>
    {#if needsAllFiles(failure)}<AllFilesButton />{/if}
    {#snippet buttons()}
      <button class="btn" onclick={() => (failure = "")}>OK</button>
    {/snippet}
  </Modal>
{/if}
