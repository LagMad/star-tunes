// The rules for where pop-out windows go and which ones may be minimized.
// Pure functions with no window calls, so they can be tested on their own. All sizes are physical pixels.

import type { SavedDock } from "$lib/core/session.svelte";

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

const MAIN = "main";

/** The module windows that can't be minimized because each is the last open window of its group. */
export function lockedLabels(dock: SavedDock): string[] {
  const labels = [MAIN, ...dock.modules.map((m) => `mod-${m.name}`)];
  const minimized = new Set(dock.modules.filter((m) => m.minimized).map((m) => `mod-${m.name}`));
  const seen = new Set<string>();
  const locked: string[] = [];

  for (const start of labels) {
    if (seen.has(start)) continue;
    // Gather everything snapped to `start`, directly or through others.
    const group = [start];
    seen.add(start);
    for (let i = 0; i < group.length; i++) {
      for (const [a, b] of dock.links) {
        const other = a === group[i] ? b : b === group[i] ? a : null;
        if (other && labels.includes(other) && !seen.has(other)) {
          seen.add(other);
          group.push(other);
        }
      }
    }
    // The player itself is always the body that others attach to, so its group is never locked.
    if (group.includes(MAIN)) continue;
    const open = group.filter((l) => !minimized.has(l));
    if (open.length === 1) locked.push(open[0]);
  }
  return locked;
}

export const fitsOnScreen = (box: Box, areas: Box[]) =>
  areas.some((a) => box.x >= a.x && box.y >= a.y && box.x + box.w <= a.x + a.w && box.y + box.h <= a.y + a.h);

/** True if the boxes share any area, ignoring slivers up to `tol` (windows that merely touch don't count). */
export const overlaps = (a: Box, b: Box, tol: number) =>
  a.x < b.x + b.w - tol && a.x + a.w > b.x + tol && a.y < b.y + b.h - tol && a.y + a.h > b.y + tol;

/**
 * Pick a free spot for a new window, snapped against an existing one.
 *
 * `order` lists the windows to try, in priority order (the player first). For each, its edges are
 * tried below, right, left, then above. A spot only counts if the whole window fits on a screen and
 * covers no other window, so nothing ever opens half off-screen or on top of something.
 */
export function findSpot(
  size: { w: number; h: number },
  windows: ReadonlyMap<string, Box>,
  order: string[],
  areas: Box[],
  tol: number,
  ignore?: string,
): { x: number; y: number; anchor: string } | null {
  const others = [...windows].filter(([label]) => label !== ignore).map(([, box]) => box);
  for (const anchor of order) {
    const a = windows.get(anchor);
    if (!a || anchor === ignore) continue;
    const spots = [
      { x: a.x, y: a.y + a.h }, // below, left edges lined up
      { x: a.x + a.w - size.w, y: a.y + a.h }, // below, right edges lined up
      { x: a.x + a.w, y: a.y }, // to the right, tops lined up
      { x: a.x + a.w, y: a.y + a.h - size.h }, // to the right, bottoms lined up
      { x: a.x - size.w, y: a.y }, // to the left
      { x: a.x - size.w, y: a.y + a.h - size.h },
      { x: a.x, y: a.y - size.h }, // above
      { x: a.x + a.w - size.w, y: a.y - size.h },
    ];
    for (const s of spots) {
      const box = { ...s, w: size.w, h: size.h };
      if (fitsOnScreen(box, areas) && !others.some((o) => overlaps(box, o, tol))) return { ...s, anchor };
    }
  }
  return null;
}

/** Nudge a box so it lies fully inside the screen area it overlaps most (or the first one). */
export function clampOnScreen(box: Box, areas: Box[]): Box {
  const area =
    areas.find((a) => box.x + box.w / 2 >= a.x && box.x + box.w / 2 <= a.x + a.w && box.y + box.h / 2 >= a.y && box.y + box.h / 2 <= a.y + a.h) ??
    areas[0];
  if (!area) return box;
  const w = Math.min(box.w, area.w);
  const h = Math.min(box.h, area.h);
  return {
    x: Math.min(Math.max(box.x, area.x), area.x + area.w - w),
    y: Math.min(Math.max(box.y, area.y), area.y + area.h - h),
    w,
    h,
  };
}

/**
 * Where a minimized window's icon square sits. It hugs the window it is attached to
 * (`parent`, the one nearer the player), so it stays attached after shrinking.
 */
export function chipFor(full: Box, parent: Box | undefined, chip: number, tol: number): Box {
  let x = full.x;
  let y = full.y;
  if (parent) {
    const parentAbove = Math.abs(parent.y + parent.h - full.y) <= tol;
    const parentBelow = Math.abs(full.y + full.h - parent.y) <= tol;
    const parentLeft = Math.abs(parent.x + parent.w - full.x) <= tol;
    const parentRight = Math.abs(full.x + full.w - parent.x) <= tol;
    if (parentBelow && !parentAbove) y = parent.y - chip;
    if (parentRight && !parentLeft) x = parent.x - chip;
  }
  return { x, y, w: chip, h: chip };
}
