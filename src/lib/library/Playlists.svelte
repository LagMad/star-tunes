<script lang="ts">
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import type { Track } from "$lib/player/media";
  import ContextMenu, { type MenuItem } from "$lib/ui/ContextMenu.svelte";
  import MenuDots from "$lib/ui/MenuDots.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import { Reorder } from "$lib/ui/reorder.svelte";
  import PlaylistPicker from "./PlaylistPicker.svelte";
  import SongLabel from "./SongLabel.svelte";

  // The list of playlists, or one playlist's songs. Everything goes through the hub, so it works in a pop-out too.
  let openId = $state<string | null>(null);
  const open = $derived(hub.playlists.find((p) => p.id === openId) ?? null);

  let dialog = $state<{ kind: "new" } | { kind: "rename"; id: string } | { kind: "delete"; id: string; name: string } | null>(null);
  let nameValue = $state("");
  let menu = $state<{ x: number; y: number; items: MenuItem[] } | null>(null);
  let adding = $state<Track[] | null>(null);

  let listEl = $state<HTMLDivElement>();
  const reorder = new Reorder(
    () => listEl,
    (from, to) => openId && void hub.run("moveInPlaylist", openId, from, to),
  );

  const bigRow = isMobile ? "py-2" : "py-1";
  const tool = ["btn disabled:cursor-default disabled:opacity-40", isMobile && "px-3 py-1.5"];

  function startNew() {
    nameValue = "";
    dialog = { kind: "new" };
  }

  function startRename(id: string, name: string) {
    nameValue = name;
    dialog = { kind: "rename", id };
  }

  async function submitName(e: SubmitEvent) {
    e.preventDefault();
    const d = dialog;
    const name = nameValue.trim();
    if (!d || !name) return;
    dialog = null;
    if (d.kind === "new") openId = String(await hub.run("createPlaylist", name));
    else if (d.kind === "rename") void hub.run("renamePlaylist", d.id, name);
  }

  function confirmDelete(id: string) {
    dialog = null;
    if (openId === id) openId = null;
    void hub.run("deletePlaylist", id);
  }

  async function saveQueue() {
    const id = await hub.run("createPlaylist", `Queue ${new Date().toLocaleDateString()}`, $state.snapshot(hub.queue));
    openId = String(id);
  }

  /** Play the playlist from song `i`, replacing the queue. */
  const play = (tracks: Track[], i = 0) => tracks.length > 0 && void hub.run("play", $state.snapshot(tracks), i);

  function songMenu(i: number, t: Track): MenuItem[] {
    const id = openId!;
    return [
      { label: "Play from here", action: () => open && play(open.tracks, i) },
      { label: "Add to queue", action: () => void hub.run("enqueue", [$state.snapshot(t)]) },
      { label: "Add to playlist...", action: () => (adding = [$state.snapshot(t)]) },
      { separator: true },
      { label: "Remove from playlist", danger: true, action: () => void hub.run("removeFromPlaylist", id, i) },
    ];
  }

  function listMenu(id: string, name: string, tracks: Track[]): MenuItem[] {
    return [
      { label: "Open", action: () => (openId = id) },
      { label: "Play", action: () => play(tracks) },
      { label: "Add to queue", action: () => void hub.run("enqueue", $state.snapshot(tracks)) },
      { separator: true },
      { label: "Rename", action: () => startRename(id, name) },
      { label: "Delete", danger: true, action: () => (dialog = { kind: "delete", id, name }) },
    ];
  }

  function showMenu(e: MouseEvent, items: MenuItem[]) {
    e.preventDefault();
    e.stopPropagation();
    menu = { x: e.clientX, y: e.clientY, items };
  }
</script>

{#if open}
  <div class="mb-1 flex items-center gap-1">
    <button class={tool} onclick={() => (openId = null)} aria-label="Back to all playlists">&lt;</button>
    <span class="sunken min-w-0 flex-1 truncate px-1.5 py-0.5" title={open.name}>{open.name}</span>
    <button class={tool} onclick={() => startRename(open.id, open.name)}>RENAME</button>
    <button class={[tool, "text-magenta"]} onclick={() => (dialog = { kind: "delete", id: open.id, name: open.name })}>DELETE</button>
  </div>
  <div class="mb-1 flex gap-1">
    <button class={[tool, "flex-1"]} disabled={open.tracks.length === 0} onclick={() => play(open.tracks)}>PLAY</button>
    <button class={[tool, "flex-1"]} disabled={open.tracks.length === 0} onclick={() => hub.run("enqueue", $state.snapshot(open.tracks))}>ADD TO QUEUE</button>
  </div>
  <div class={["sunken min-h-0 flex-1 overflow-y-auto", reorder.from !== null && "select-none"]} bind:this={listEl} role="list">
    {#each open.tracks as t, i (i)}
      <!-- "row" is the hook the reordering looks for. -->
      <div
        class={[
          "row flex items-center hover:bg-panel",
          reorder.from === i && "opacity-40",
          reorder.from !== null && reorder.at === i && "shadow-[inset_0_3px_0_var(--color-lime)]",
          reorder.from !== null && reorder.at === open.tracks.length && i === open.tracks.length - 1 && "shadow-[inset_0_-3px_0_var(--color-lime)]",
        ]}
        role="listitem"
        oncontextmenu={(e) => showMenu(e, songMenu(i, t))}
      >
        <span class={["flex cursor-grab touch-none items-center self-stretch px-1.5 text-dim", bigRow]} onpointerdown={(e) => reorder.start(e, i)} title="Drag to reorder" role="presentation">::</span>
        <button class={["flex min-w-0 flex-1 border-none bg-transparent px-1 text-left text-inherit", bigRow]} onclick={() => play(open.tracks, i)}>
          <SongLabel title={t.title} view={hub.settings.listView} path={t.path} thumb={t.thumb} videoId={t.videoId} />
        </button>
        <MenuDots label={t.title} onmenu={(x, y) => (menu = { x, y, items: songMenu(i, t) })} />
      </div>
    {:else}
      <p class="m-0 p-3 text-dim">This playlist is empty. In Browse or All Songs, open a song's menu and choose "Add to playlist...".</p>
    {/each}
  </div>
  <div class="sunken mt-1 px-1.5 py-0.5 text-sm text-dim">{open.tracks.length} song{open.tracks.length === 1 ? "" : "s"} &middot; drag :: to reorder</div>
{:else}
  <div class="mb-1 flex gap-1">
    <button class={[tool, "flex-1"]} onclick={startNew}>NEW PLAYLIST</button>
    <button class={[tool, "flex-1"]} disabled={hub.queue.length === 0} onclick={saveQueue}>SAVE QUEUE</button>
  </div>
  <div class="sunken min-h-0 flex-1 overflow-y-auto" role="list">
    {#each hub.playlists as p (p.id)}
      <div class="flex items-center hover:bg-cyan hover:text-space" role="listitem" oncontextmenu={(e) => showMenu(e, listMenu(p.id, p.name, p.tracks))}>
        <button class={["flex min-w-0 flex-1 justify-between gap-2 border-none bg-transparent px-1.5 text-left text-inherit", isMobile ? "py-2.5" : "py-1"]} onclick={() => (openId = p.id)}>
          <span class="truncate">{p.name}</span>
          <span class="flex-none text-sm opacity-70">{p.tracks.length} song{p.tracks.length === 1 ? "" : "s"}</span>
        </button>
        <MenuDots label={p.name} onmenu={(x, y) => (menu = { x, y, items: listMenu(p.id, p.name, p.tracks) })} />
      </div>
    {:else}
      <p class="m-0 p-3 text-dim">No playlists yet. Make one with NEW PLAYLIST, or save what's in the queue.</p>
    {/each}
  </div>
{/if}

{#if menu}
  <ContextMenu x={menu.x} y={menu.y} items={menu.items} onclose={() => (menu = null)} />
{/if}

{#if adding}
  <PlaylistPicker tracks={adding} onclose={() => (adding = null)} />
{/if}

{#if dialog?.kind === "new" || dialog?.kind === "rename"}
  <Modal title={dialog.kind === "new" ? "NEW PLAYLIST" : "RENAME PLAYLIST"} onclose={() => (dialog = null)}>
    <form id="playlistname" onsubmit={submitName}>
      <!-- svelte-ignore a11y_autofocus -->
      <input class="sunken w-full [font:inherit] px-1.5 py-1 text-fg outline-none select-text" bind:value={nameValue} placeholder="Playlist name" aria-label="Playlist name" autofocus />
    </form>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>CANCEL</button>
      <button class="btn disabled:cursor-default disabled:opacity-40" type="submit" form="playlistname" disabled={!nameValue.trim()}>OK</button>
    {/snippet}
  </Modal>
{:else if dialog?.kind === "delete"}
  {@const d = dialog}
  <Modal title="DELETE PLAYLIST" onclose={() => (dialog = null)}>
    <p class="m-0">Delete the playlist "{d.name}"? The songs themselves stay where they are.</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (dialog = null)}>CANCEL</button>
      <button class="btn text-magenta" onclick={() => confirmDelete(d.id)}>DELETE</button>
    {/snippet}
  </Modal>
{/if}
