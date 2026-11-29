<script lang="ts">
  import { SECTION_LETTERS } from "./listView";

  // The A-Z strip beside All Songs: slide a finger (or the mouse) along it to jump between sections,
  // with the letter shown big while sliding. A phone's own scrollbar can't be dragged, so this stands in for it.
  let { present, onjump }: { present: Set<string>; onjump: (letter: string) => void } = $props();

  let rail: HTMLDivElement;
  let showing = $state<string | null>(null);

  function pick(y: number) {
    const box = rail.getBoundingClientRect();
    const i = Math.max(0, Math.min(SECTION_LETTERS.length - 1, Math.floor(((y - box.top) / box.height) * SECTION_LETTERS.length)));
    // A letter with no songs jumps to the next one that has some (or the last one before it).
    const target = SECTION_LETTERS.slice(i).find((l) => present.has(l)) ?? SECTION_LETTERS.slice(0, i).findLast((l) => present.has(l));
    if (!target) return;
    if (target !== showing) onjump(target);
    showing = target;
  }

  function down(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    rail.setPointerCapture(e.pointerId);
    pick(e.clientY);
  }
</script>

<div
  class="relative flex w-6 flex-none touch-none flex-col justify-between py-0.5 select-none"
  bind:this={rail}
  role="scrollbar"
  aria-controls="songlist"
  aria-valuenow={0}
  aria-label="Jump to a letter"
  tabindex="-1"
  onpointerdown={down}
  onpointermove={(e) => showing !== null && pick(e.clientY)}
  onpointerup={() => (showing = null)}
  onpointercancel={() => (showing = null)}
>
  {#each SECTION_LETTERS as l}
    <span class={["text-center text-[9px] leading-none", l === showing ? "text-lime" : present.has(l) ? "text-cyan" : "text-dim opacity-40"]}>{l}</span>
  {/each}
  {#if showing}
    <div class="bevel pointer-events-none absolute top-1/2 right-8 -mt-7 flex h-14 w-14 items-center justify-center bg-title text-[28px] text-white">{showing}</div>
  {/if}
</div>
