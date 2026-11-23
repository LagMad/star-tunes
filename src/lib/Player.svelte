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
</script>

<div class="player">
  <div class="now sunken">
    <div class="label">{player.current ? (player.isYouTube ? "YOUTUBE" : "LOCAL FILE") : "NOTHING PLAYING"}</div>
    <div class="song">{player.current?.title ?? "Pick a song or drop a link"}</div>
    {#if player.loading}<div class="hintline">Loading from YouTube...</div>{/if}
    {#if player.error}<div class="err">{player.error}</div>{/if}
  </div>

  <div class="video sunken" class:shut={!player.videoVisible} bind:this={videoEl}>
    <!-- A YouTube frame keeps every click for itself, so an invisible button sits over the video to switch the view. -->
    {#if player.videoVisible && player.viewChoices().length > 1}
      <button class="cover" title="Switch the view" aria-label="Switch the picture to the next view" onclick={() => player.cycleView()}></button>
    {/if}
  </div>
  <Artwork src={player.thumbnailUrl} placeholder={!!player.current} />

  <Spectrum />

  <SeekBar />

  <div class="controls">
    <button class="btn" onclick={() => player.prev()} aria-label="Previous">|&lt;</button>
    <button class="btn play" onclick={() => player.toggle()} aria-label={player.playing ? "Pause" : "Play"}>
      {player.playing ? "||" : "PLAY"}
    </button>
    <button class="btn" onclick={() => player.next()} aria-label="Next">&gt;|</button>
    <button class="btn opt" class:on={player.shuffle} onclick={() => player.toggleShuffle()} aria-pressed={player.shuffle}>SHUF</button>
    <button
      class="btn opt"
      class:on={player.repeat !== "off"}
      onclick={() => player.cycleRepeat()}
      aria-label="Repeat: {player.repeat}"
      title={player.repeat === "all" ? "Repeating the whole queue" : player.repeat === "one" ? "Repeating this song" : "Repeat is off"}
    >
      <RepeatIcon mode={player.repeat} />
    </button>
  </div>

  <label class="vol">
    VOL
    <input type="range" min="0" max="1" step="0.01" value={player.volume} oninput={(e) => player.setVolume(+e.currentTarget.value)} />
  </label>
</div>

<style>
  .player {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .now {
    padding: 8px;
  }
  .label {
    font-size: 11px;
    color: var(--magenta);
  }
  .song {
    margin-top: 4px;
    color: var(--cyan);
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .err {
    margin-top: 4px;
    color: var(--magenta);
  }
  .hintline {
    margin-top: 4px;
    font-size: 11px;
    color: var(--dim);
  }
  .video {
    width: 100%;
    aspect-ratio: 16 / 9;
    flex: none;
    overflow: hidden;
    /* In a wide column the picture stays a sensible size instead of filling it. */
    max-width: calc(45vh * 16 / 9);
    margin-inline: auto;
  }
  /* Audio-only: keep the iframe alive (it must stay rendered to keep playing) but collapse it. */
  .video.shut {
    height: 0;
    aspect-ratio: auto;
    border-width: 0;
  }
  .video {
    position: relative;
  }
  .cover {
    position: absolute;
    inset: 0;
    z-index: 2;
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
  }
  .cover:focus-visible {
    outline: 2px solid var(--cyan);
    outline-offset: -2px;
  }
  /* The buttons share the whole width evenly, with no gap left at the end of the row. */
  .controls {
    display: flex;
    align-items: stretch;
    gap: 6px;
  }
  .controls .btn {
    flex: 1;
    min-width: 0;
    padding-inline: 4px;
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .opt.on {
    color: var(--lime);
  }
  .play {
    min-width: 56px;
    color: var(--lime);
  }
  .vol {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
  }
  .vol input {
    flex: 1;
    min-width: 0;
    accent-color: var(--cyan);
  }
</style>
