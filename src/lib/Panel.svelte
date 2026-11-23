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

<section class={["bevel flex min-h-0 flex-col bg-panel-glass p-0.5", grow && "flex-1"]}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <h2
    class={["m-0 flex items-center justify-between bg-title px-2 py-[3px] text-sm font-normal text-white", onheader && "cursor-grab touch-none select-none"]}
    onpointerdown={onheader}
  >
    <span>{title}</span>
    {#if onclose}
      <!-- Pressing X must not start moving the panel, so it keeps the press to itself. -->
      <button
        class="cursor-pointer border-none bg-transparent px-1 py-0 text-sm text-white hover:text-magenta"
        aria-label="Close {title}"
        onpointerdown={(e) => e.stopPropagation()}
        onclick={onclose}>X</button
      >
    {/if}
  </h2>
  <div class="mt-0.5 flex min-h-0 flex-1 flex-col p-1">
    {@render children()}
  </div>
</section>
