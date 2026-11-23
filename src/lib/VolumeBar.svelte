<script lang="ts">
  import { player } from "./playback.svelte";

  // `class` lets the place that uses the bar decide how it sits in its row.
  let { class: className = "" }: { class?: string } = $props();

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

<div class={["flex items-center gap-2 text-sm text-dim", className]}>
  <span>VOL</span>
  <div
    class="sunken h-3.5 flex-1 cursor-pointer touch-none"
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
    <div class="h-full bg-cyan" style="width:{player.volume * 100}%"></div>
  </div>
  <span class="w-[3ch] text-right">{Math.round(player.volume * 100)}</span>
</div>
