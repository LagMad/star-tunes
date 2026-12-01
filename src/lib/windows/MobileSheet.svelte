<script lang="ts">
  import LinkPanel from "$lib/library/LinkPanel.svelte";
  import Songs from "$lib/library/Songs.svelte";
  import Playlists from "$lib/library/Playlists.svelte";
  import Explorer from "$lib/browse/Explorer.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { MODULES, type ModuleName } from "./modules";
  import Queue from "$lib/player/Queue.svelte";
  import Settings from "$lib/settings/Settings.svelte";
  import { player } from "$lib/player/playback.svelte";
  import { nowInfo } from "$lib/player/nowInfo.svelte";

  // On a phone a module is not a window but a full-screen page on top of the player.
  let { name, onclose }: { name: ModuleName; onclose: () => void } = $props();

  const info = $derived(MODULES[name]);
  // On a phone this page is the main window, which owns the player, so it can read it directly.
  const current = $derived(player.current ?? player.queue[0] ?? null);
  // The playing song's name as its file says (like the iPod screen), so a rename shows here at once.
  const song = nowInfo();
</script>

<div class="fixed inset-0 z-50 flex flex-col bg-space">
  <header class="flex h-12 flex-none items-center gap-2 bg-title pr-1.5 pl-2.5 text-white">
    <Icon name={info.icon} size={20} />
    <span class="min-w-0 flex-1 truncate">{info.title}</span>
    <button class="btn px-3 py-1.5" onclick={onclose}>BACK</button>
  </header>

  <div class="bevel m-1 flex min-h-0 flex-1 flex-col bg-panel p-1.5">
    {#if name === "browse"}
      <Explorer />
    {:else if name === "songs"}
      <Songs />
    {:else if name === "playlists"}
      <Playlists />
    {:else if name === "dropper"}
      <LinkPanel />
    {:else if name === "queue"}
      <Queue />
    {:else}
      <Settings />
    {/if}
  </div>

  {#if current}
    <!-- What's playing, on every page. Tapping it goes back to the player (through Back, so history stays right). -->
    <div class="bevel m-1 mt-0 flex h-14 flex-none items-center gap-2 bg-panel p-1">
      <button class="flex h-full min-w-0 flex-1 items-center gap-2 border-none bg-transparent p-0 text-left" onclick={onclose} aria-label="Open the player">
        <span class="sunken flex aspect-square h-full flex-none items-center justify-center overflow-hidden p-0">
          {#if player.thumbnailUrl && player.current}
            <img class="h-full w-full object-cover [image-rendering:auto]" src={player.thumbnailUrl} alt="" draggable="false" />
          {:else}
            <Icon name="audio_music_file" size={24} />
          {/if}
        </span>
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-cyan">{player.current ? (song.title ?? current.title) : current.title}</span>
          <span class="truncate text-sm text-dim"
            >{player.error ? player.error : player.loading ? "Loading..." : player.playing ? "PLAYING" : player.current ? "PAUSED" : "IN THE QUEUE"}{player.current && song.artist
              ? ` · ${song.artist}`
              : ""}</span
          >
        </span>
      </button>
      <button class="btn h-full w-12 flex-none p-0 text-[16px] text-cyan" aria-label={player.playing ? "Pause" : "Play"} onclick={() => (player.current ? player.toggle() : player.playAt(0))}>
        {player.playing ? "||" : ">"}
      </button>
    </div>
  {/if}
</div>
