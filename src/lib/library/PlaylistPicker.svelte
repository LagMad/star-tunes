<script lang="ts">
  import { hub } from "$lib/core/hub.svelte";
  import type { Track } from "$lib/player/media";
  import Modal from "$lib/ui/Modal.svelte";

  // "Add to playlist...": pick a playlist for these songs, or name a new one for them.
  let { tracks, onclose }: { tracks: Track[]; onclose: () => void } = $props();

  let name = $state("");

  function addTo(id: string) {
    void hub.run("addToPlaylist", id, tracks);
    onclose();
  }

  function create(e: SubmitEvent) {
    e.preventDefault();
    if (!name.trim()) return;
    void hub.run("createPlaylist", name, tracks);
    onclose();
  }
</script>

<Modal title={tracks.length === 1 ? "ADD TO PLAYLIST" : `ADD ${tracks.length} SONGS TO PLAYLIST`} {onclose}>
  {#if tracks.length === 0}
    <p class="m-0 text-dim">There are no songs here to add.</p>
  {:else}
    <div class="sunken mb-2 flex max-h-[40vh] flex-col overflow-y-auto">
      {#each hub.playlists as p (p.id)}
        <button class="flex justify-between gap-2 border-none bg-transparent px-1.5 py-2 text-left hover:bg-cyan hover:text-space" onclick={() => addTo(p.id)}>
          <span class="truncate">{p.name}</span>
          <span class="flex-none text-sm opacity-70">{p.tracks.length}</span>
        </button>
      {:else}
        <p class="m-0 p-2 text-sm text-dim">No playlists yet. Name one below.</p>
      {/each}
    </div>
    <form class="flex gap-1" onsubmit={create}>
      <input class="sunken min-w-0 flex-1 [font:inherit] px-1.5 py-1 text-fg outline-none select-text" bind:value={name} placeholder="New playlist name" aria-label="New playlist name" />
      <button class="btn disabled:cursor-default disabled:opacity-40" type="submit" disabled={!name.trim()}>NEW</button>
    </form>
  {/if}
  {#snippet buttons()}
    <button class="btn" onclick={onclose}>CANCEL</button>
  {/snippet}
</Modal>
