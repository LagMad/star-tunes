<script lang="ts">
  // Icons live in static/icons/<name>.png (Windows 95 Plus pack, 32x32).
  // `src` overrides that with a custom image (used for icons you changed yourself).
  // If a file is missing we draw a small neon square so the UI still works.
  let { name, size = 32, src }: { name: string; size?: number; src?: string } = $props();
  let missing = $state(false);

  $effect(() => {
    name;
    src;
    missing = false;
  });
</script>

{#if missing}
  <span class="ph" style="width:{size}px;height:{size}px"></span>
{:else}
  <img src={src ?? `/icons/${name}.png`} alt="" width={size} height={size} draggable="false" onerror={() => (missing = true)} />
{/if}

<style>
  .ph {
    display: inline-block;
    background: var(--magenta);
    border: 2px solid var(--cyan);
    opacity: 0.7;
  }
  img {
    display: block;
  }
</style>
