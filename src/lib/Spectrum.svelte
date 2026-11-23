<script lang="ts">
  import { onDestroy } from "svelte";
  import { player } from "./playback.svelte";

  // A tiny canvas, scaled up without smoothing, so every bar is chunky pixel art.
  const BARS = 32;
  const BAR_W = 3;
  const GAP = 1;
  const W = BARS * (BAR_W + GAP) - GAP;
  const H = 24;

  const levels = new Float32Array(BARS);
  // Cyan on the left blending to magenta on the right.
  const colors = Array.from({ length: BARS }, (_, i) => {
    const t = i / (BARS - 1);
    return `rgb(${Math.round(0 + 255 * t)}, ${Math.round(229 - 168 * t)}, ${Math.round(255 - 13 * t)})`;
  });

  let canvas: HTMLCanvasElement;
  let raf = 0;

  /** Draw one frame. Returns true while any bar is still moving. */
  function draw(): boolean {
    const ctx = canvas?.getContext("2d");
    if (!ctx) return false;
    const bins = player.playing ? player.readSpectrum() : null;
    let moving = false;
    ctx.clearRect(0, 0, W, H);
    for (let i = 0; i < BARS; i++) {
      let target = 0;
      if (bins) {
        const from = 1 + Math.floor(i * 1.5); // skip the DC bin; the top of the range holds little music
        const level = Math.max(bins[from] ?? 0, bins[from + 1] ?? 0) / 255;
        target = Math.min(1, Math.pow(level, 1.3) * (0.8 + (i / BARS) * 0.9)); // lift the quiet high end a little
      }
      levels[i] = Math.max(target, levels[i] - 0.06); // fall smoothly instead of flickering
      if (levels[i] > 0.01) moving = true;
      const h = Math.max(1, Math.round((levels[i] * H) / 2) * 2); // whole 2px steps look more "pixel"
      ctx.fillStyle = colors[i];
      ctx.fillRect(i * (BAR_W + GAP), H - h, BAR_W, h);
    }
    return moving;
  }

  function run() {
    if (raf) return;
    const tick = () => {
      const moving = draw();
      raf = player.playing || moving ? requestAnimationFrame(tick) : 0;
    };
    raf = requestAnimationFrame(tick);
  }

  // Start drawing whenever playback starts, and let the bars settle after it stops.
  $effect(() => {
    void player.playing;
    void player.index;
    run();
  });

  onDestroy(() => cancelAnimationFrame(raf));

  let { compact = false }: { compact?: boolean } = $props();

  const note = $derived(
    !player.current ? "" : player.isYouTube ? "NO SPECTRUM FOR YOUTUBE" : !player.canVisualize ? "SPECTRUM UNAVAILABLE" : "",
  );
</script>

<div class="spectrum sunken" class:compact>
  <canvas bind:this={canvas} width={W} height={H} aria-label="Spectrum"></canvas>
  {#if note}<span class="note">{note}</span>{/if}
</div>

<style>
  .spectrum {
    position: relative;
    padding: 4px;
  }
  canvas {
    display: block;
    width: 100%;
    height: 40px;
    image-rendering: pixelated;
  }
  .compact canvas {
    height: 28px;
  }
  .note {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    font-size: 11px;
    color: var(--dim);
  }
</style>
