<script lang="ts">
  // The "..." button at the end of a row: opens the same menu a right-click would, under the button.
  // It keeps its taps to itself, so tapping it never also plays or selects the row.
  let { label, onmenu }: { label: string; onmenu: (x: number, y: number) => void } = $props();

  const stop = (e: Event) => e.stopPropagation();

  function open(e: MouseEvent) {
    e.stopPropagation();
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    onmenu(box.right, box.bottom);
  }
</script>

<button
  class="flex flex-none flex-col items-center justify-center gap-[3px] self-stretch border-none bg-transparent px-3 text-inherit opacity-70 hover:opacity-100"
  aria-label="More for {label}"
  title="More"
  onclick={open}
  ondblclick={stop}
  oncontextmenu={stop}
  onpointerdown={stop}
>
  <!-- Three square pixels: the pixel font has no vertical ellipsis. -->
  <i class="block h-[3px] w-[3px] bg-current"></i><i class="block h-[3px] w-[3px] bg-current"></i><i class="block h-[3px] w-[3px] bg-current"></i>
</button>
