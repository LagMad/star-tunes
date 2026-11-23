<script lang="ts">
  import { tick } from "svelte";
  import { hub } from "./hub.svelte";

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

<div class="head">
  <span class="count">{total} song{total === 1 ? "" : "s"}</span>
  <button class="btn" onclick={() => hub.run("clearQueue")} disabled={total === 0}>CLEAR</button>
</div>

<div class="queue sunken" bind:this={listEl} role="list" ondragover={overBlank} ondrop={drop}>
  {#each hub.queue as t, i (i)}
    <div
      class="row"
      class:cur={i === hub.index}
      class:dragging={dragFrom === i}
      class:lineabove={dragFrom !== null && insertAt === i}
      class:linebelow={dragFrom !== null && insertAt === total && i === total - 1}
      role="listitem"
      ondragover={(e) => overRow(e, i)}
      ondrop={drop}
    >
      <span class="grip" draggable="true" ondragstart={(e) => dragStart(e, i)} ondragend={endDrag} title="Drag to reorder" role="presentation">::</span>
      <button class="main" onclick={() => hub.run("playAt", i)} onkeydown={(e) => onkey(e, i)}>
        <span class="num">{t.videoId ? "YT" : String(i + 1).padStart(2, "0")}</span>
        <span class="t">{t.title}</span>
      </button>
      <button class="x" aria-label="Remove {t.title} from the queue" title="Remove" onclick={() => hub.run("removeFromQueue", i)}>X</button>
    </div>
  {:else}
    <p class="empty">Open a song in Browse or drop a link in Link Dropper.</p>
  {/each}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 4px;
    font-size: 11px;
    color: var(--dim);
  }
  .head .btn {
    padding: 0 8px;
    font-size: 11px;
  }
  .head .btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .queue {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .row {
    display: flex;
    align-items: center;
  }
  .row:hover {
    background: var(--panel);
  }
  .row.cur {
    background: var(--cyan);
    color: var(--space);
  }
  .row.dragging {
    opacity: 0.4;
  }
  .row.lineabove {
    box-shadow: inset 0 3px 0 var(--lime);
  }
  .row.linebelow {
    box-shadow: inset 0 -3px 0 var(--lime);
  }
  .grip {
    padding: 3px 6px;
    color: var(--dim);
    cursor: grab;
    touch-action: none;
  }
  .row.cur .grip {
    color: var(--space);
  }
  .main {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 8px;
    background: none;
    border: none;
    text-align: left;
    padding: 3px 4px;
    color: inherit;
  }
  .x {
    background: none;
    border: none;
    padding: 3px 8px;
    color: var(--dim);
  }
  .x:hover {
    color: var(--magenta);
  }
  .row.cur .x {
    color: var(--space);
  }
  .t {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .num {
    opacity: 0.7;
  }
  .empty {
    margin: 0;
    padding: 12px;
    color: var(--dim);
  }
</style>
