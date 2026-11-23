<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, onclose, children, buttons }: { title: string; onclose: () => void; children: Snippet; buttons?: Snippet } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="overlay" role="presentation" onclick={onclose}>
  <div class="box bevel" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={null}>
    <h3>{title}</h3>
    <div class="content">{@render children()}</div>
    {#if buttons}<div class="buttons">{@render buttons()}</div>{/if}
  </div>
</div>

<style>
  .overlay {
    position: fixed;
    inset: 0;
    z-index: 20000;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(5, 5, 26, 0.7);
  }
  .box {
    width: 380px;
    max-width: calc(100vw - 32px);
    padding: 14px;
  }
  h3 {
    margin: 0 0 10px;
    font-size: 14px;
    font-weight: 400;
    color: var(--magenta);
  }
  .content {
    line-height: 1.6;
    word-break: break-word;
  }
  .buttons {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 14px;
  }
</style>
