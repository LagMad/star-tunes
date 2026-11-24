<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { hub } from "$lib/core/hub.svelte";

  // Fixed pseudo-random star positions so the sky doesn't reshuffle on every render.
  const stars = Array.from({ length: 90 }, (_, i) => ({
    x: (i * 37.7) % 100,
    y: (i * 61.3 + (i % 7) * 11) % 100,
    big: i % 9 === 0,
    delay: (i % 5) * 0.7,
  }));

  const settings = $derived(hub.settings);
</script>

<div class="fixed inset-0 bg-space" aria-hidden="true">
  {#if settings.background}
    <div class="absolute inset-0 bg-cover bg-center" style:background-image={`url("${convertFileSrc(settings.background)}")`}></div>
    <div class="absolute inset-0" style="background:rgba(0,0,0,{settings.dim})"></div>
  {/if}
  {#if settings.stars}
    {#each stars as s}
      <i class={["absolute animate-twinkle", s.big ? "h-1 w-1 bg-cyan" : "h-0.5 w-0.5 bg-fg"]} style="left:{s.x}%;top:{s.y}%;animation-delay:{s.delay}s"></i>
    {/each}
  {/if}
</div>
