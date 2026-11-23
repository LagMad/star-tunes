<script lang="ts">
  import { player } from "./playback.svelte";

  let bar: HTMLDivElement;
  let dragging = false;

  /** Set the volume from where the pointer is along the bar. */
  function setFrom(e: PointerEvent) {
    const box = bar.getBoundingClientRect();
    player.setVolume((e.clientX - box.left) / box.width);
  }

  function down(e: PointerEvent) {
    dragging = true;
    bar.setPointerCapture(e.pointerId); // keep following the pointer even if it leaves the bar
    setFrom(e);
  }

  function key(e: KeyboardEvent) {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    // Handled here, so the window-wide shortcut doesn't seek the song instead.
    e.stopPropagation();
    e.preventDefault();
    player.nudgeVolume(e.key === "ArrowRight" ? 0.05 : -0.05);
  }
</script>

<div class="vol">
  <span>VOL</span>
  <div
    class="bar sunken"
    bind:this={bar}
    role="slider"
    tabindex="0"
    aria-label="Volume"
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={Math.round(player.volume * 100)}
    onpointerdown={down}
    onpointermove={(e) => dragging && setFrom(e)}
    onpointerup={() => (dragging = false)}
    onpointercancel={() => (dragging = false)}
    onkeydown={key}
  >
    <div class="fill" style="width:{player.volume * 100}%"></div>
  </div>
  <span class="pct">{Math.round(player.volume * 100)}</span>
</div>

<style>
  .vol {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    color: var(--dim);
  }
  .bar {
    flex: 1;
    height: 14px;
    cursor: pointer;
    touch-action: none;
  }
  .fill {
    height: 100%;
    background: var(--cyan);
  }
  .pct {
    width: 3ch;
    text-align: right;
  }
</style>
