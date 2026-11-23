<script lang="ts" module>
  export interface MenuItem {
    label?: string;
    action?: () => void;
    danger?: boolean;
    separator?: boolean;
  }
</script>

<script lang="ts">
  let { x, y, items, onclose }: { x: number; y: number; items: MenuItem[]; onclose: () => void } = $props();

  let el: HTMLDivElement;
  let left = $state(0);
  let top = $state(0);

  // Open at the cursor, but slide back inside the window if it would run off the edge.
  $effect(() => {
    if (!el) return;
    const r = el.getBoundingClientRect();
    left = Math.max(4, Math.min(x, window.innerWidth - r.width - 4));
    top = Math.max(4, Math.min(y, window.innerHeight - r.height - 4));
  });

  function run(item: MenuItem) {
    onclose();
    item.action?.();
  }
</script>

<svelte:window
  onpointerdown={(e) => !el?.contains(e.target as Node) && onclose()}
  onkeydown={(e) => e.key === "Escape" && onclose()}
  onblur={onclose}
  onresize={onclose}
/>

<div class="menu bevel" bind:this={el} role="menu" tabindex="-1" style="left:{left}px;top:{top}px" oncontextmenu={(e) => e.preventDefault()}>
  {#each items as item}
    {#if item.separator}
      <hr />
    {:else}
      <button role="menuitem" class:danger={item.danger} onclick={() => run(item)}>{item.label}</button>
    {/if}
  {/each}
</div>

<style>
  .menu {
    position: fixed;
    z-index: 30000;
    min-width: 200px;
    padding: 3px;
    display: flex;
    flex-direction: column;
  }
  button {
    background: none;
    border: none;
    text-align: left;
    padding: 4px 10px;
    white-space: nowrap;
  }
  button:hover,
  button:focus-visible {
    background: var(--cyan);
    color: var(--space);
    outline: none;
  }
  button.danger {
    color: var(--magenta);
  }
  button.danger:hover {
    background: var(--magenta);
    color: var(--space);
  }
  hr {
    width: 100%;
    margin: 3px 0;
    border: none;
    border-top: 2px solid var(--edge-dark);
    border-bottom: 2px solid var(--edge-light);
    opacity: 0.6;
  }
</style>
