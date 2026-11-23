<script lang="ts">
  import type { Snippet } from "svelte";

  let { title, onclose, children, buttons }: { title: string; onclose: () => void; children: Snippet; buttons?: Snippet } = $props();
</script>

<svelte:window onkeydown={(e) => e.key === "Escape" && onclose()} />

<div class="fixed inset-0 z-[20000] flex items-center justify-center bg-[rgba(5,5,26,0.7)]" role="presentation" onclick={onclose}>
  <div class="bevel w-[380px] max-w-[calc(100vw-32px)] p-3.5" role="dialog" aria-modal="true" aria-label={title} tabindex="-1" onclick={(e) => e.stopPropagation()} onkeydown={null}>
    <h3 class="m-0 mb-2.5 text-[14px] font-normal text-magenta">{title}</h3>
    <div class="leading-[1.6] [word-break:break-word]">{@render children()}</div>
    {#if buttons}<div class="mt-3.5 flex justify-end gap-2">{@render buttons()}</div>{/if}
  </div>
</div>
