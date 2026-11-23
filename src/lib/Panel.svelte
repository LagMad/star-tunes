<script lang="ts">
  import type { Snippet } from "svelte";

  // `onheader` makes the title bar a handle: pressing it starts moving the panel.
  let {
    title,
    grow = false,
    onheader,
    onclose,
    children,
  }: { title: string; grow?: boolean; onheader?: (e: PointerEvent) => void; onclose?: () => void; children: Snippet } = $props();
</script>

<section class="panel bevel" class:grow>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <h2 class:handle={!!onheader} onpointerdown={onheader}>
    <span>{title}</span>
    {#if onclose}
      <!-- Pressing X must not start moving the panel, so it keeps the press to itself. -->
      <button class="x" aria-label="Close {title}" onpointerdown={(e) => e.stopPropagation()} onclick={onclose}>X</button>
    {/if}
  </h2>
  <div class="inner">
    {@render children()}
  </div>
</section>

<style>
  .panel {
    background: var(--panel-glass);
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 2px;
  }
  .panel.grow {
    flex: 1;
  }
  h2 {
    margin: 0;
    padding: 3px 8px;
    font-size: 11px;
    font-weight: 400;
    background: var(--title);
    color: #fff;
  }
  h2 {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .x {
    background: none;
    border: none;
    padding: 0 4px;
    font-size: 11px;
    color: #fff;
    cursor: pointer;
  }
  .x:hover {
    color: var(--magenta);
  }
  h2.handle {
    cursor: grab;
    user-select: none;
    touch-action: none;
  }
  .inner {
    flex: 1;
    min-height: 0;
    margin-top: 2px;
    padding: 4px;
    display: flex;
    flex-direction: column;
  }
</style>
