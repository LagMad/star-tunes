<script lang="ts">
  import { onMount } from "svelte";
  import Artwork from "./Artwork.svelte";
  import { player } from "./playback.svelte";
  import RepeatIcon from "./RepeatIcon.svelte";
  import SeekBar from "./SeekBar.svelte";
  import Spectrum from "./Spectrum.svelte";

  let videoEl: HTMLDivElement;

  // The YouTube iframe lives here for the whole session, even while the window shows the mini player.
  onMount(() => player.attachVideoHost(videoEl));

  // The buttons share the whole width evenly, with no gap left at the end of the row.
  const control = "btn flex min-w-0 flex-1 items-center justify-center px-1";
</script>

<div class="flex flex-col gap-1.5">
  <div class="sunken p-2">
    <div class="text-sm text-magenta">{player.current ? (player.isYouTube ? "YOUTUBE" : "LOCAL FILE") : "NOTHING PLAYING"}</div>
    <div class="mt-1 truncate text-cyan">{player.current?.title ?? "Pick a song or drop a link"}</div>
    {#if player.loading}<div class="mt-1 text-sm text-dim">Loading from YouTube...</div>{/if}
    {#if player.error}<div class="mt-1 text-magenta">{player.error}</div>{/if}
  </div>

  <!-- In a wide column the picture stays a sensible size instead of filling it. Audio-only: the frame must stay rendered (it keeps playing) but is collapsed. -->
  <div
    class={["sunken relative mx-auto w-full max-w-[calc(45vh*16/9)] flex-none overflow-hidden", player.videoVisible ? "aspect-video" : "h-0 border-0"]}
    bind:this={videoEl}
  >
    <!-- A YouTube frame keeps every click for itself, so an invisible button sits over the video to switch the view. -->
    {#if player.videoVisible && player.viewChoices().length > 1}
      <button
        class="absolute inset-0 z-2 cursor-pointer border-none bg-transparent p-0 focus-visible:-outline-offset-2 focus-visible:outline-2 focus-visible:outline-cyan"
        title="Switch the view"
        aria-label="Switch the picture to the next view"
        onclick={() => player.cycleView()}
      ></button>
    {/if}
  </div>
  <Artwork src={player.thumbnailUrl} placeholder={!!player.current} />

  <Spectrum />

  <SeekBar />

  <div class="flex items-stretch gap-1.5">
    <button class={control} onclick={() => player.prev()} aria-label="Previous">|&lt;</button>
    <button class={[control, "text-lime"]} onclick={() => player.toggle()} aria-label={player.playing ? "Pause" : "Play"}>
      {player.playing ? "||" : "PLAY"}
    </button>
    <button class={control} onclick={() => player.next()} aria-label="Next">&gt;|</button>
    <button class={[control, player.shuffle && "on text-lime"]} onclick={() => player.toggleShuffle()} aria-pressed={player.shuffle}>SHUF</button>
    <button
      class={[control, player.repeat !== "off" && "on text-lime"]}
      onclick={() => player.cycleRepeat()}
      aria-label="Repeat: {player.repeat}"
      title={player.repeat === "all" ? "Repeating the whole queue" : player.repeat === "one" ? "Repeating this song" : "Repeat is off"}
    >
      <RepeatIcon mode={player.repeat} />
    </button>
  </div>

  <label class="flex items-center gap-1.5 text-sm">
    VOL
    <input class="min-w-0 flex-1 accent-cyan" type="range" min="0" max="1" step="0.01" value={player.volume} oninput={(e) => player.setVolume(+e.currentTarget.value)} />
  </label>
</div>
