<script lang="ts">
  import { onMount } from "svelte";
  import LinkPanel from "$lib/library/LinkPanel.svelte";
  import Explorer from "$lib/browse/Explorer.svelte";
  import Playlists from "$lib/library/Playlists.svelte";
  import { computeRects, dropTarget, GROWS, moveTo, PANEL_IDS, toggleClosed, type Column, type PanelId } from "./fullLayout";
  import { hub } from "$lib/core/hub.svelte";
  import Panel from "$lib/ui/Panel.svelte";
  import Player from "$lib/player/Player.svelte";
  import { player } from "$lib/player/playback.svelte";
  import Queue from "$lib/player/Queue.svelte";
  import { session } from "$lib/core/session.svelte";
  import Settings from "$lib/settings/Settings.svelte";
  import TitleBar from "$lib/ui/TitleBar.svelte";

  // While the mini player is showing, this stays alive but off-screen: the player's audio and the
  // YouTube video live inside it, and moving them would interrupt playback.
  let { hidden, onabout, onmini }: { hidden: boolean; onabout: () => void; onmini: () => void } = $props();

  // Panels and the preview slide to their new places.
  const slide = "transition-[left,top,width,height] duration-160 ease-[ease]";

  const PAD = 8; // matches the padding of <main>
  const TITLES: Record<PanelId, string> = { browse: "BROWSE", player: "NOW PLAYING", dropper: "LINKS & DOWNLOADS", queue: "QUEUE", playlists: "PLAYLISTS", settings: "SETTINGS" };

  // Panels never change place in the page itself (moving the video player's element would stop its
  // playback). Each one is positioned from the layout instead, so rearranging is only a change of numbers.
  let areaW = $state(0);
  let areaH = $state(0);
  const box = $derived({ w: Math.max(0, areaW - 2 * PAD), h: Math.max(0, areaH - 2 * PAD) });
  let heights = $state<Partial<Record<PanelId, number>>>({});
  // Closed panels stay in the page (the player keeps playing) but are invisible and take no room.
  const present = new Set<PanelId>(PANEL_IDS);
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

<div
  class={[
    "fixed flex flex-col",
    hidden ? "top-0 left-[-10000px] invisible h-[820px] w-[1280px]" : "inset-0",
    drag && "select-none",
    hidden && (player.videoSlot || player.fullSlot) && "z-40",
    // Video full screen on Windows: only the video shows (it sets itself visible), above VideoFullscreen's backdrop.
    !hidden && player.fullSlot && "invisible z-40",
  ]}
  inert={hidden}
>
  <TitleBar {onabout} onmode={onmini} modeLabel="MINI">
    <!-- "panelmenu" is a hook: a press outside it closes the menu. -->
    <span class="panelmenu relative">
      <button class="btn" aria-expanded={menuOpen} onclick={() => (menuOpen = !menuOpen)}>PANELS</button>
      {#if menuOpen}
        <div class="bevel absolute top-full right-0 z-60 mt-1 flex min-w-[170px] flex-col gap-0.5 bg-panel p-1">
          {#each PANEL_IDS as id}
            <button class="flex justify-between gap-3 border-none bg-transparent p-1 text-left text-sm hover:bg-cyan hover:text-space" onclick={() => toggle(id)}>
              <span>{TITLES[id]}</span>
              <span>{isOpen(id) ? "[X]" : "[ ]"}</span>
            </button>
          {/each}
        </div>
      {/if}
    </span>
  </TitleBar>
  <main class="min-h-0 flex-1 overflow-x-hidden overflow-y-auto p-2" bind:clientWidth={areaW} bind:clientHeight={areaH}>
    <div class="relative" style="height:{contentH}px" bind:this={stage}>
      {#if landing}
        <!-- The preview: an outline where the panel will land. -->
        <div
          class={["absolute box-border flex items-center justify-center border-2 border-dashed border-cyan bg-[rgba(0,229,255,0.1)] text-sm text-cyan", animate && slide]}
          style="left:{landing.x}px;top:{landing.y}px;width:{landing.w}px;height:{landing.h}px"
        >
          <span>DROP HERE</span>
        </div>
      {/if}
      {#each PANEL_IDS.filter((id) => present.has(id)) as id (id)}
        <div
          class={[
            "absolute",
            animate && drag?.id !== id && slide,
            (GROWS[id] || drag?.id === id) && "*:h-full",
            drag?.id === id && "pointer-events-none z-40 opacity-85 drop-shadow-[0_0_10px_var(--color-cyan)]",
            !shown.has(id) && "pointer-events-none invisible -z-1",
          ]}
          inert={!shown.has(id)}
          style={slotStyle(id)}
          bind:clientHeight={heights[id]}
        >
          <Panel title={TITLES[id]} onheader={(e) => begin(id, e)} onclose={() => toggle(id)}>
            {#if id === "browse"}<Explorer />
            {:else if id === "player"}<Player />
            {:else if id === "dropper"}<LinkPanel />
            {:else if id === "queue"}<Queue />
            {:else if id === "playlists"}<Playlists />
            {:else}<Settings />{/if}
          </Panel>
        </div>
      {/each}
    </div>
  </main>
  <!-- Keeps the pointer away from the video while a panel is being carried over it. -->
  {#if drag}<div class="fixed inset-0 z-30 cursor-grabbing"></div>{/if}
</div>
