<script lang="ts">
  import type { Snippet } from "svelte";

  // `onheader` makes the title bar a handle: pressing it starts moving the panel.
  let { title, grow = false, onheader, children }: { title: string; grow?: boolean; onheader?: (e: PointerEvent) => void; children: Snippet } = $props();
</script>

<section class="panel bevel" class:grow>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <h2 class:handle={!!onheader} onpointerdown={onheader}>{title}</h2>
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
