<script lang="ts">
  import { onMount } from "svelte";
  import DownloadList from "./DownloadList.svelte";
  import Dropper from "./Dropper.svelte";
  import Explorer from "./Explorer.svelte";
  import { computeRects, dropTarget, GROWS, moveTo, PANEL_IDS, toggleClosed, type Column, type PanelId } from "./fullLayout";
  import { hub } from "./hub.svelte";
  import Panel from "./Panel.svelte";
  import Player from "./Player.svelte";
  import Queue from "./Queue.svelte";
  import { session } from "./session.svelte";
  import TitleBar from "./TitleBar.svelte";

  // While the mini player is showing, this stays alive but off-screen: the player's audio and the
  // YouTube video live inside it, and moving them would interrupt playback.
  let { hidden, onabout, onmini }: { hidden: boolean; onabout: () => void; onmini: () => void } = $props();

  const PAD = 8; // matches the padding of <main>
  const TITLES: Record<PanelId, string> = { browse: "BROWSE", player: "NOW PLAYING", dropper: "LINK DROPPER", downloads: "DOWNLOADS", queue: "QUEUE" };

  // Panels never change place in the page itself (moving the video player's element would stop its
  // playback). Each one is positioned from the layout instead, so rearranging is only a change of numbers.
  let areaW = $state(0);
  let areaH = $state(0);
  const box = $derived({ w: Math.max(0, areaW - 2 * PAD), h: Math.max(0, areaH - 2 * PAD) });
  let heights = $state<Partial<Record<PanelId, number>>>({});
  // Closed panels stay in the page (the player keeps playing) but are invisible and take no room.
  const present = $derived(new Set<PanelId>(PANEL_IDS.filter((id) => id !== "downloads" || hub.jobs.length > 0)));
  const shown = $derived(new Set<PanelId>([...present].filter((id) => !session.fullLayout.closed.includes(id))));
  let menuOpen = $state(false);

  // The panel being carried, and where it would land if let go now.
  let drag = $state<{ id: PanelId; w: number; h: number; column: Column; before: PanelId | null } | null>(null);
  let dragPos = $state({ x: 0, y: 0 });
  let press: { id: PanelId; sx: number; sy: number } | null = null;
  let grab = { dx: 0, dy: 0 };
  let stage: HTMLDivElement;
  let animate = $state(false); // no sliding while the first layout settles

  // While dragging, every other panel already shows its place as if the panel had been dropped.
  const layout = $derived(drag ? moveTo(session.fullLayout, drag.id, drag.column, drag.before) : session.fullLayout);
  const rects = $derived(computeRects(layout, shown, heights, box));
  // Where each panel would sit if everything were open: a closed panel waits there, so reopening needs no slide.
  const homes = $derived(computeRects(layout, present, heights, box));
  const contentH = $derived(Math.max(box.h, ...PANEL_IDS.map((id) => (rects[id] ? rects[id].y + rects[id].h : 0))));
  const landing = $derived(drag ? rects[drag.id] : undefined);

  onMount(() => {
    const t = setTimeout(() => (animate = true), 400);
    return () => clearTimeout(t);
  });

  function begin(id: PanelId, e: PointerEvent) {
    if (e.button !== 0) return;
    press = { id, sx: e.clientX, sy: e.clientY };
  }

  function move(e: PointerEvent) {
    if (!press) return;
    const s = stage.getBoundingClientRect();
    const px = e.clientX - s.left;
    const py = e.clientY - s.top;
    if (!drag) {
      if (Math.hypot(e.clientX - press.sx, e.clientY - press.sy) < 5) return; // a click on the title is not a drag
      const r = rects[press.id];
      if (!r) return;
      grab = { dx: press.sx - s.left - r.x, dy: press.sy - s.top - r.y };
      const here = dropTarget(session.fullLayout, shown, heights, box, press.id, px, py);
      drag = { id: press.id, w: r.w, h: r.h, ...here };
    }
    dragPos = { x: px - grab.dx, y: py - grab.dy };
    const target = dropTarget(session.fullLayout, shown, heights, box, drag.id, px, py);
    if (target.column !== drag.column || target.before !== drag.before) drag = { ...drag, ...target };
  }

  function end(commit: boolean) {
    if (drag && commit) session.fullLayout = moveTo(session.fullLayout, drag.id, drag.column, drag.before);
    drag = null;
    press = null;
  }

  function slotStyle(id: PanelId): string {
    if (drag?.id === id) return `left:${dragPos.x}px;top:${dragPos.y}px;width:${drag.w}px;height:${drag.h}px`;
    const r = rects[id] ?? homes[id];
    if (!r) return "visibility:hidden";
    return `left:${r.x}px;top:${r.y}px;width:${r.w}px;` + (GROWS[id] ? `height:${r.h}px` : "");
  }

  const toggle = (id: PanelId) => (session.fullLayout = toggleClosed(session.fullLayout, id));
  const isOpen = (id: PanelId) => !session.fullLayout.closed.includes(id);

  function outside(e: PointerEvent) {
    if (menuOpen && !(e.target as Element | null)?.closest(".panelmenu")) menuOpen = false;
  }
</script>

<svelte:window
  onpointerdown={outside}
  onpointermove={move}
  onpointerup={() => end(true)}
  onpointercancel={() => end(false)}
  onblur={() => end(false)}
  onkeydown={(e) => e.key === "Escape" && end(false)}
/>

<div class="app" class:away={hidden} class:carrying={!!drag} inert={hidden}>
  <TitleBar {onabout} onmode={onmini} modeLabel="MINI">
    <span class="panelmenu">
      <button class="btn" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>PANELS</button>
      {#if menuOpen}
        <div class="menu bevel">
          {#each PANEL_IDS as id}
            <button class="item" onclick={() => toggle(id)}>
              <span class="label">{TITLES[id]}</span>
              <span class="check">{isOpen(id) ? "[X]" : "[ ]"}</span>
            </button>
          {/each}
          <div class="note">Downloads shows up when something is downloading.</div>
        </div>
      {/if}
    </span>
  </TitleBar>
  <main bind:clientWidth={areaW} bind:clientHeight={areaH}>
    <div class="stage" style="height:{contentH}px" bind:this={stage}>
      {#if landing}
        <div class="landing" class:animate style="left:{landing.x}px;top:{landing.y}px;width:{landing.w}px;height:{landing.h}px"><span>DROP HERE</span></div>
      {/if}
      {#each PANEL_IDS.filter((id) => present.has(id)) as id (id)}
        <div
          class="slot"
          class:animate
          class:grow={GROWS[id]}
          class:carried={drag?.id === id}
          class:closed={!shown.has(id)}
          inert={!shown.has(id)}
          style={slotStyle(id)}
          bind:clientHeight={heights[id]}
        >
          <Panel title={TITLES[id]} onheader={(e) => begin(id, e)} onclose={() => toggle(id)}>
            {#if id === "browse"}<Explorer />
            {:else if id === "player"}<Player />
            {:else if id === "dropper"}<Dropper />
            {:else if id === "downloads"}<DownloadList />
            {:else}<Queue />{/if}
          </Panel>
        </div>
      {/each}
    </div>
  </main>
  {#if drag}<div class="cover"></div>{/if}
</div>

<style>
  .app {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .app.away {
    inset: auto;
    left: -10000px;
    top: 0;
    width: 1280px;
    height: 820px;
    visibility: hidden;
  }
  .app.carrying {
    user-select: none;
  }
  main {
    flex: 1;
    min-height: 0;
    padding: 8px;
    overflow-x: hidden;
    overflow-y: auto;
  }
  .stage {
    position: relative;
  }
  .slot {
    position: absolute;
  }
  .slot.animate {
    transition:
      left 0.16s ease,
      top 0.16s ease,
      width 0.16s ease,
      height 0.16s ease;
  }
  .slot.grow > :global(.panel),
  .slot.carried > :global(.panel) {
    height: 100%;
  }
  .slot.closed {
    visibility: hidden;
    pointer-events: none;
    z-index: -1;
  }
  .panelmenu {
    position: relative;
  }
  .menu {
    position: absolute;
    top: 100%;
    right: 0;
    margin-top: 4px;
    z-index: 60;
    min-width: 170px;
    padding: 4px;
    background: var(--panel);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .item {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    background: none;
    border: none;
    text-align: left;
    padding: 4px;
    font-size: 11px;
  }
  .item:hover {
    background: var(--cyan);
    color: var(--space);
  }
  .note {
    margin-top: 4px;
    padding: 0 4px;
    font-size: 11px;
    color: var(--dim);
    line-height: 1.4;
  }
  .slot.carried {
    z-index: 40;
    opacity: 0.85;
    pointer-events: none;
    transition: none;
    filter: drop-shadow(0 0 10px var(--cyan));
  }
  /* The preview: an outline where the panel will land. */
  .landing {
    position: absolute;
    box-sizing: border-box;
    border: 2px dashed var(--cyan);
    background: rgba(0, 229, 255, 0.1);
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--cyan);
    font-size: 11px;
  }
  .landing.animate {
    transition:
      left 0.16s ease,
      top 0.16s ease,
      width 0.16s ease,
      height 0.16s ease;
  }
  /* Keeps the pointer away from the video while a panel is being carried over it. */
  .cover {
    position: fixed;
    inset: 0;
    z-index: 30;
    cursor: grabbing;
  }
</style>
