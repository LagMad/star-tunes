<script lang="ts">
  import { tick } from "svelte";
  import { hub } from "$lib/core/hub.svelte";

  const total = $derived(hub.queue.length);

  let listEl: HTMLDivElement;
  // While dragging: which song is being moved, and the line it would drop at (0 = above the first
  // song, `total` = below the last).
  let dragFrom = $state<number | null>(null);
  let insertAt = $state<number | null>(null);
  // After moving a song with the keyboard, focus follows it to its new place.
  let focusAfter: number | null = null;

  $effect(() => {
    hub.queue.map((t) => t.title); // reading the songs makes this run again when they move, not only when the list is replaced
    if (focusAfter === null) return;
    const i = focusAfter;
    focusAfter = null;
    void tick().then(() => listEl?.querySelectorAll<HTMLElement>(".main")[i]?.focus());
  });

  function dragStart(e: DragEvent, i: number) {
    if (!e.dataTransfer) return;
    dragFrom = i;
    e.dataTransfer.effectAllowed = "move";
    // A private type, so the Link Dropper never mistakes a dragged song for a link.
    e.dataTransfer.setData("application/x-star-queue", String(i));
    const row = (e.currentTarget as HTMLElement).closest(".row");
    if (row) e.dataTransfer.setDragImage(row, 12, 12);
  }

  function overRow(e: DragEvent, i: number) {
    if (dragFrom === null) return; // something else is being dragged
    e.preventDefault();
    e.stopPropagation();
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    insertAt = e.clientY < box.top + box.height / 2 ? i : i + 1;
  }

  function overBlank(e: DragEvent) {
    if (dragFrom === null) return;
    e.preventDefault();
    insertAt = total; // below the last song
  }

  function drop(e: DragEvent) {
    e.preventDefault();
    e.stopPropagation();
    const from = dragFrom;
    const at = insertAt;
    endDrag();
    if (from === null || at === null) return;
    const to = at > from ? at - 1 : at; // positions after the song itself has been lifted out
    if (to !== from) void hub.run("moveInQueue", from, to);
  }

  function endDrag() {
    dragFrom = null;
    insertAt = null;
  }

  function onkey(e: KeyboardEvent, i: number) {
    if (e.key === "Delete") {
      e.preventDefault();
      focusAfter = Math.min(i, total - 2); // stay near where the song was
      void hub.run("removeFromQueue", i);
    } else if (e.altKey && (e.key === "ArrowUp" || e.key === "ArrowDown")) {
      e.preventDefault();
      const to = i + (e.key === "ArrowUp" ? -1 : 1);
      if (to < 0 || to >= total) return;
      focusAfter = to;
      void hub.run("moveInQueue", i, to);
    }
  }
</script>

<div class="mb-1 flex items-center justify-between text-sm text-dim">
  <span>{total} song{total === 1 ? "" : "s"}</span>
  <button class="btn px-2 py-0 text-sm disabled:cursor-default disabled:opacity-40" onclick={() => hub.run("clearQueue")} disabled={total === 0}>CLEAR</button>
</div>

<div class="sunken min-h-0 flex-1 overflow-y-auto" bind:this={listEl} role="list" ondragover={overBlank} ondrop={drop}>
  {#each hub.queue as t, i (i)}
    <!-- "row" and "main" are only hooks for the scripts above, not styles. -->
    <div
      class={[
        "row flex items-center",
        i === hub.index ? "bg-cyan text-space" : "hover:bg-panel",
        dragFrom === i && "opacity-40",
        dragFrom !== null && insertAt === i && "shadow-[inset_0_3px_0_var(--color-lime)]",
        dragFrom !== null && insertAt === total && i === total - 1 && "shadow-[inset_0_-3px_0_var(--color-lime)]",
      ]}
      role="listitem"
      ondragover={(e) => overRow(e, i)}
      ondrop={drop}
    >
      <span
        class={["cursor-grab touch-none px-1.5 py-[3px]", i === hub.index ? "text-space" : "text-dim"]}
        draggable="true"
        ondragstart={(e) => dragStart(e, i)}
        ondragend={endDrag}
        title="Drag to reorder"
        role="presentation">::</span
      >
      <button class="main flex min-w-0 flex-1 gap-2 border-none bg-transparent px-1 py-[3px] text-left text-inherit" onclick={() => hub.run("playAt", i)} onkeydown={(e) => onkey(e, i)}>
        <span class="opacity-70">{t.videoId ? "YT" : String(i + 1).padStart(2, "0")}</span>
        <span class="truncate">{t.title}</span>
      </button>
      <button
        class={["border-none bg-transparent px-2 py-[3px]", i === hub.index ? "text-space" : "text-dim hover:text-magenta"]}
        aria-label="Remove {t.title} from the queue"
        title="Remove"
        onclick={() => hub.run("removeFromQueue", i)}>X</button
      >
    </div>
  {:else}
    <p class="m-0 p-3 text-dim">Open a song in Browse or drop a link in Links &amp; Downloads.</p>
  {/each}
</div>
