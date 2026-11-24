<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { hub } from "$lib/core/hub.svelte";
  import type { Track } from "$lib/player/media";

  // Phone only: every song on the phone, from Android's own index, wherever the file is.
  type Song = { path: string; title: string; artist: string | null; duration: number };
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

  const toTrack = (s: Song): Track => ({ title: s.artist ? `${s.title} - ${s.artist}` : s.title, path: s.path, video: false });
  const length = (seconds: number) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, "0")}`;

  /** Read the list. A full scan first asks Android to index files it hasn't seen, which takes longer. */
  async function load(fullScan: boolean) {
    busy = true;
    message = fullScan ? "Scanning the whole phone..." : "";
    const before = songs.length;
    try {
      allowed = await invoke<boolean>("storage_status");
      if (!allowed) return;
      const result = await invoke<Songs>("list_songs", { fullScan });
      songs = result.songs;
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

  const playAll = () => void hub.run("play", shown.map(toTrack), 0);

  onMount(() => void load(false));
</script>

<div class="flex min-h-0 flex-1 flex-col gap-1">
  <input
    class="sunken min-w-0 [font:inherit] px-1.5 py-2 text-fg outline-none select-text focus:[border-color:var(--edge-dark)_var(--cyan)_var(--cyan)_var(--edge-dark)]"
    bind:value={query}
    placeholder="Search songs"
    aria-label="Search songs"
  />
  <div class="flex gap-1">
    <button class="btn flex-1 py-2 disabled:cursor-default disabled:opacity-50" onclick={() => load(false)} disabled={busy}>QUICK SCAN</button>
    <button class="btn flex-1 py-2 disabled:cursor-default disabled:opacity-50" onclick={() => load(true)} disabled={busy}>FULL SCAN</button>
    <button class="btn flex-1 py-2 disabled:cursor-default disabled:opacity-50" onclick={playAll} disabled={busy || shown.length === 0}>PLAY ALL</button>
  </div>
  {#if message}<div class="text-sm leading-[1.4] text-lime [word-break:break-word]">{message}</div>{/if}

  <div class="sunken min-h-0 flex-1 overflow-y-auto">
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
    {#each shown as s (s.path)}
      <div class="border-b border-edge-dark">
        <button class="block w-full border-none bg-transparent px-1.5 py-2.5 text-left hover:bg-cyan hover:text-space" onclick={() => play(s)}>
          <span class="block truncate">{s.title}</span>
          <span class="block truncate text-sm opacity-70">{s.artist ?? "Unknown artist"} &middot; {length(s.duration)}</span>
        </button>
      </div>
    {/each}
  </div>
  <div class="sunken px-1.5 py-0.5 text-sm text-dim">{shown.length} of {songs.length} songs &middot; tap one to play</div>
</div>
