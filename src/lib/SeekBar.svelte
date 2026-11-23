<script lang="ts">
  import { formatTime, player } from "./playback.svelte";

  let barEl: HTMLDivElement;

  const progress = $derived(player.duration ? (player.time / player.duration) * 100 : 0);

  function seekFromClick(e: MouseEvent) {
    if (!player.duration) return;
    const rect = barEl.getBoundingClientRect();
    player.seek(((e.clientX - rect.left) / rect.width) * player.duration);
  }
</script>

<div class="seek">
  <span>{formatTime(player.time)}</span>
  <div
    class="bar sunken"
    bind:this={barEl}
    onclick={seekFromClick}
    role="slider"
    tabindex="0"
    aria-label="Seek"
    aria-valuenow={Math.round(progress)}
    onkeydown={(e) => {
      // Handled here, so the window-wide shortcut doesn't seek a second time.
      if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
      e.stopPropagation();
      e.preventDefault();
      player.seekBy(e.key === "ArrowRight" ? 5 : -5);
    }}
  >
    <div class="fill" style="width:{progress}%"></div>
  </div>
  <span>{formatTime(player.duration)}</span>
</div>

<style>
  .seek {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
  }
  .bar {
    flex: 1;
    height: 14px;
    cursor: pointer;
  }
  .fill {
    height: 100%;
    background: var(--magenta);
  }
</style>
