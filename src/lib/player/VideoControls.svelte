<script lang="ts">
  import { player } from "./playback.svelte";
  import SeekBar from "./SeekBar.svelte";

  // The bar shown over a full-screen video: play/pause, the seek bar and EXIT. Where it sits is the caller's
  // `class`; `onuse` tells the caller it was used, so it can keep the bar showing a little longer.
  let { onexit, onuse, class: cls = "" }: { onexit: () => void; onuse?: () => void; class?: string } = $props();
</script>

<div class={["flex items-center gap-2 bg-space/80 p-2", cls]}>
  <button class="btn w-12 py-2 text-lime" onclick={() => (player.toggle(), onuse?.())} aria-label={player.playing ? "Pause" : "Play"}>{player.playing ? "||" : ">"}</button>
  <div class="min-w-0 flex-1" role="presentation" onpointerdown={() => onuse?.()}><SeekBar /></div>
  <button class="btn py-2" onclick={onexit}>EXIT</button>
</div>
