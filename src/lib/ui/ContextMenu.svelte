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

<div class="bevel fixed z-[30000] flex min-w-[200px] flex-col p-[3px]" bind:this={el} role="menu" tabindex="-1" style="left:{left}px;top:{top}px" oncontextmenu={(e) => e.preventDefault()}>
  {#each items as item}
    {#if item.separator}
      <hr class="my-[3px] w-full border-x-0 border-t-2 border-b-2 border-solid border-t-edge-dark border-b-edge-light opacity-60" />
    {:else}
      <button
        role="menuitem"
        class={[
          "border-none bg-transparent px-2.5 py-1 text-left whitespace-nowrap hover:text-space focus-visible:bg-cyan focus-visible:text-space focus-visible:outline-none",
          item.danger ? "text-magenta hover:bg-magenta" : "hover:bg-cyan",
        ]}
        onclick={() => run(item)}>{item.label}</button
      >
    {/if}
  {/each}
</div>
