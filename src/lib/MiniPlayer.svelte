<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import Artwork from "./Artwork.svelte";
  import { dock } from "./dock.svelte";
  import Icon from "./Icon.svelte";
  import { MODULE_NAMES, MODULES } from "./modules";
  import { player } from "./playback.svelte";
  import RepeatIcon from "./RepeatIcon.svelte";
  import SeekBar from "./SeekBar.svelte";
  import Spectrum from "./Spectrum.svelte";
  import TitleBar from "./TitleBar.svelte";
  import VolumeBar from "./VolumeBar.svelte";

  let { onabout, onfull }: { onabout: () => void; onfull: () => void } = $props();

  let menuOpen = $state(false);

  // The mini player always shows a picture of the song, never the video itself.
  const art = $derived.by(() => {
    const t = player.current;
    if (!t) return null;
    if (t.videoId) return `https://i.ytimg.com/vi/${t.videoId}/mqdefault.jpg`;
    return t.thumb ? convertFileSrc(t.thumb) : null;
  });

  // The wheel is a disc of square "pixels": a ring with a round button in the middle.
  const R = 20;
  const HUB = 8;
  const size = 2 * R + 1;
  const cells: { x: number; y: number; fill: string }[] = [];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const d = Math.hypot(x - R, y - R);
      if (d > R + 0.4) continue;
      if (d > HUB + 2.4) cells.push({ x, y, fill: d > R - 1.2 ? "#7b7bff" : "#22226a" });
      else if (d <= HUB + 0.4) cells.push({ x, y, fill: d > HUB - 1.2 ? "#00e5ff" : "#2e2e8c" });
    }
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    player.nudgeVolume(e.deltaY < 0 ? 0.05 : -0.05); // spin the wheel to change the volume
  }
</script>

<div class="mini">
  <TitleBar compact modeLabel="FULL" {onabout} onmode={onfull} />

  <div class="body">
    <div class="screen sunken">
      {#if menuOpen}
        <div class="menu">
          <div class="menutitle">MODULES</div>
          {#each MODULE_NAMES as name}
            <button class="item" onclick={() => dock.toggle(name)}>
              <Icon name={MODULES[name].icon} size={16} />
              <span class="label">{MODULES[name].title}</span>
              <span class="check">{dock.isOpen(name) ? "[X]" : "[ ]"}</span>
            </button>
          {/each}
          <div class="menunote">Each module opens on a free edge of the player. Drag one against a window edge to attach it. Minimize shrinks it to an icon.</div>
        </div>
      {:else}
        <Artwork src={art} placeholder mini />
        <!-- Problems and loading show on the label line, so the screen never grows taller. -->
        {#if player.error}
          <div class="src err" title={player.error}>{player.error}</div>
        {:else if player.loading}
          <div class="src hint">Loading...</div>
        {:else}
          <div class="src">{player.current ? (player.isYouTube ? "YOUTUBE" : "LOCAL FILE") : "NOTHING PLAYING"}</div>
        {/if}
        <div class="song">{player.current?.title ?? "Open Browse to pick a song"}</div>
        <SeekBar />
        <Spectrum compact />
        <div class="status">
          <button
            class="chip"
            class:on={player.repeat !== "off"}
            onclick={() => player.cycleRepeat()}
            aria-label="Repeat: {player.repeat}"
            title={player.repeat === "all" ? "Repeating the whole queue" : player.repeat === "one" ? "Repeating this song" : "Repeat is off"}
          >
            <RepeatIcon mode={player.repeat} size={18} />
          </button>
          <VolumeBar />
        </div>
      {/if}
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="wheelbox" onwheel={wheel}>
      <svg viewBox="0 0 {size} {size}" shape-rendering="crispEdges" aria-hidden="true">
        {#each cells as c}<rect x={c.x} y={c.y} width="1" height="1" fill={c.fill} />{/each}
      </svg>
      <button class="w top" class:on={menuOpen} onclick={() => (menuOpen = !menuOpen)}>MENU</button>
      <button class="w left" aria-label="Previous song" onclick={() => player.prev()}>|&lt;</button>
      <button class="w right" aria-label="Next song" onclick={() => player.next()}>&gt;|</button>
      <button class="w bottom" class:on={player.shuffle} aria-pressed={player.shuffle} onclick={() => player.toggleShuffle()}>SHUF</button>
      <button class="w center" aria-label={player.playing ? "Pause" : "Play"} onclick={() => player.toggle()}>
        {player.playing ? "||" : ">"}
      </button>
    </div>
  </div>
</div>

<style>
  .mini {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .body {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 8px;
  }
  .screen {
    flex: 1;
    min-height: 0;
    padding: 6px;
    display: flex;
    flex-direction: column;
    gap: 5px;
    overflow: hidden;
  }
  .screen > :global(*) {
    flex-shrink: 0; /* keep each line its full height; the screen clips instead of squashing */
  }
  .src {
    font-size: 11px;
    color: var(--magenta);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .song {
    color: var(--cyan);
    line-height: 1.3;
    min-height: 2.6em; /* always two lines tall, so the layout doesn't jump between short and long titles */
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    word-break: break-word;
  }
  .err {
    font-size: 11px;
    color: var(--magenta);
  }
  .hint {
    font-size: 11px;
    color: var(--dim);
  }
  /* Repeat and volume share one line, the volume bar taking the rest of it. */
  .status {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--dim);
  }
  .status > :global(.vol) {
    flex: 1;
    min-width: 0;
  }
  .chip {
    display: flex;
    background: none;
    border: none;
    padding: 0;
    font-size: 11px;
    color: var(--dim);
  }
  .chip.on {
    color: var(--lime);
  }
  .menu {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .menutitle {
    color: var(--magenta);
    font-size: 11px;
    margin-bottom: 4px;
  }
  .item {
    display: flex;
    align-items: center;
    gap: 8px;
    background: none;
    border: none;
    text-align: left;
    padding: 5px 4px;
  }
  .item:hover {
    background: var(--cyan);
    color: var(--space);
  }
  .item .label {
    flex: 1;
  }
  .menunote {
    margin-top: 8px;
    font-size: 11px;
    color: var(--dim);
    line-height: 1.5;
  }
  .wheelbox {
    position: relative;
    width: 196px;
    height: 196px;
    flex: none;
    align-self: center;
  }
  svg {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .w {
    position: absolute;
    background: none;
    border: none;
    font-size: 12px;
    color: var(--text);
    padding: 0;
  }
  .w:hover,
  .w.on {
    color: var(--lime);
  }
  .w.top,
  .w.bottom {
    left: 50%;
    width: 60px;
    height: 30px;
    margin-left: -30px;
  }
  .w.top {
    top: 10px;
  }
  .w.bottom {
    bottom: 10px;
  }
  .w.left,
  .w.right {
    top: 50%;
    width: 36px;
    height: 56px;
    margin-top: -28px;
  }
  .w.left {
    left: 8px;
  }
  .w.right {
    right: 8px;
  }
  .w.center {
    left: 50%;
    top: 50%;
    width: 66px;
    height: 66px;
    margin: -33px 0 0 -33px;
    border-radius: 50%;
    font-size: 16px;
    color: var(--cyan);
  }
</style>
