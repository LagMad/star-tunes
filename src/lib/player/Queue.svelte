<script lang="ts">
  import { tick } from "svelte";
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import { Reorder } from "$lib/ui/reorder.svelte";

  const total = $derived(hub.queue.length);

  let listEl = $state<HTMLDivElement>();
  // Dragging a song by its "::" handle (mouse or finger) moves it.
  const reorder = new Reorder(
    () => listEl,
    (from, to) => void hub.run("moveInQueue", from, to),
  );
  // After moving a song with the keyboard, focus follows it to its new place.
  let focusAfter: number | null = null;

  $effect(() => {
    hub.queue.map((t) => t.title); // reading the songs makes this run again when they move, not only when the list is replaced
    if (focusAfter === null) return;
    const i = focusAfter;
    focusAfter = null;
    void tick().then(() => listEl?.querySelectorAll<HTMLElement>(".main")[i]?.focus());
  });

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
  <span>{total} song{total === 1 ? "" : "s"} in the queue</span>
  <button class="btn px-2 py-0 text-sm disabled:cursor-default disabled:opacity-40" onclick={() => hub.run("clearQueue")} disabled={total === 0}>CLEAR</button>
</div>

<div class={["sunken min-h-0 flex-1 overflow-y-auto", reorder.from !== null && "select-none"]} bind:this={listEl} role="list">
  {#each hub.queue as t, i (i)}
    <!-- "row" and "main" are hooks for the scripts (reordering and focus), not styles. -->
    <div
      class={[
        "row flex items-center",
        i === hub.index ? "bg-cyan text-space" : "hover:bg-panel",
        reorder.from === i && "opacity-40",
        reorder.from !== null && reorder.at === i && "shadow-[inset_0_3px_0_var(--color-lime)]",
        reorder.from !== null && reorder.at === total && i === total - 1 && "shadow-[inset_0_-3px_0_var(--color-lime)]",
      ]}
      role="listitem"
    >
      <span
        class={["cursor-grab touch-none px-1.5", isMobile ? "py-2" : "py-[3px]", i === hub.index ? "text-space" : "text-dim"]}
        onpointerdown={(e) => reorder.start(e, i)}
        title="Drag to reorder"
        role="presentation">::</span
      >
      <button
        class={["main flex min-w-0 flex-1 gap-2 border-none bg-transparent px-1 text-left text-inherit", isMobile ? "py-2" : "py-[3px]"]}
        onclick={() => hub.run("playAt", i)}
        onkeydown={(e) => onkey(e, i)}
      >
        <span class="opacity-70">{t.videoId ? "YT" : String(i + 1).padStart(2, "0")}</span>
        <span class="truncate">{t.title}</span>
      </button>
      <button
        class={["border-none bg-transparent px-2", isMobile ? "py-2" : "py-[3px]", i === hub.index ? "text-space" : "text-dim hover:text-magenta"]}
        aria-label="Remove {t.title} from the queue"
        title="Remove"
        onclick={() => hub.run("removeFromQueue", i)}>X</button
      >
    </div>
  {:else}
    <p class="m-0 p-3 text-dim">Open a song in Browse or drop a link in Links &amp; Downloads.</p>
  {/each}
</div>
