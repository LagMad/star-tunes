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

<div class="flex items-center gap-2 text-sm">
  <span>{formatTime(player.time)}</span>
  <div
    class="sunken h-3.5 flex-1 cursor-pointer"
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
    <div class="h-full bg-magenta" style="width:{progress}%"></div>
  </div>
  <span>{formatTime(player.duration)}</span>
</div>
