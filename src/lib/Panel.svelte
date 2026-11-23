<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, grow = false, children }: { title: string; grow?: boolean; children: Snippet } = $props();
</script>

<section class="panel bevel" class:grow>
  <h2>{title}</h2>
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
  .inner {
    flex: 1;
    min-height: 0;
    margin-top: 2px;
    padding: 4px;
    display: flex;
    flex-direction: column;
  }
</style>
