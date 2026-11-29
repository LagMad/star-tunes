// Where the panels sit in Full mode: two columns, each a stack. Pure functions, no window needed.

export type PanelId = "browse" | "player" | "dropper" | "queue" | "playlists" | "settings";

export interface FullLayout {
  left: PanelId[];
  right: PanelId[];
  /** Panels the user closed. They keep their place in the columns so reopening puts them back. */
  closed: PanelId[];
}

export type Column = "left" | "right";

export interface PanelRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export const PANEL_IDS: PanelId[] = ["browse", "player", "dropper", "queue", "playlists", "settings"];

/** Panels that no longer exist (Downloads now lives inside the dropper panel). Saved layouts just drop them. */
const REMOVED = ["downloads"];

/** Panels added after layouts were first saved. A saved layout without them gets them, closed, at the end of the right column. */
const ADDED_LATER: PanelId[] = ["settings", "playlists"];

/** Panels that stretch to fill what is left of their column; the others keep their natural height. */
export const GROWS: Record<PanelId, boolean> = { browse: true, player: false, dropper: false, queue: true, playlists: true, settings: true };

export const SIDE_W = 420;
export const GAP = 8;
const MIN_GROW = 140;
const GUESS_H = 200; // until a panel has been measured

export const defaultLayout = (): FullLayout => ({ left: ["browse"], right: ["player", "dropper", "queue", "playlists", "settings"], closed: ["playlists", "settings"] });

/** Accepts a saved layout only if it lists every panel exactly once; otherwise the default. */
export function normalizeLayout(value: unknown): FullLayout {
  const v = value as Partial<FullLayout> | null;
  if (!v || !Array.isArray(v.left) || !Array.isArray(v.right)) return defaultLayout();
  const left = (v.left as string[]).filter((id) => !REMOVED.includes(id)) as PanelId[];
  const right = (v.right as string[]).filter((id) => !REMOVED.includes(id)) as PanelId[];
  const closed = Array.isArray(v.closed) ? PANEL_IDS.filter((id) => v.closed!.includes(id)) : [];
  for (const id of ADDED_LATER) {
    if (!left.includes(id) && !right.includes(id)) {
      right.push(id);
      closed.push(id);
    }
  }
  const all = [...left, ...right];
  const ok = all.length === PANEL_IDS.length && PANEL_IDS.every((id) => all.filter((x) => x === id).length === 1);
  if (!ok) return defaultLayout();
  return { left, right, closed };
}

function without(layout: FullLayout, id: PanelId): FullLayout {
  return { left: layout.left.filter((x) => x !== id), right: layout.right.filter((x) => x !== id), closed: layout.closed };
}

/** Close a panel, or open it again when it is closed. */
export function toggleClosed(layout: FullLayout, id: PanelId): FullLayout {
  const closed = layout.closed.includes(id) ? layout.closed.filter((x) => x !== id) : [...layout.closed, id];
  return { ...layout, closed };
}

/** Put `id` in `column`, just before `before` (or at the end when `before` is null). */
export function moveTo(layout: FullLayout, id: PanelId, column: Column, before: PanelId | null): FullLayout {
  const out = without(layout, id);
  const list = out[column];
  const at = before ? list.indexOf(before) : -1;
  list.splice(at < 0 ? list.length : at, 0, id);
  return out;
}

/** Sizes for every shown panel. `heights` holds the natural height of each panel as last measured. */
export function computeRects(
  layout: FullLayout,
  shown: ReadonlySet<PanelId>,
  heights: Partial<Record<PanelId, number>>,
  box: { w: number; h: number },
): Partial<Record<PanelId, PanelRect>> {
  const leftW = Math.max(200, box.w - SIDE_W - GAP);
  const cols: [Column, number, number][] = [
    ["left", 0, leftW],
    ["right", leftW + GAP, SIDE_W],
  ];
  const rects: Partial<Record<PanelId, PanelRect>> = {};
  for (const [name, x, w] of cols) {
    const ids = layout[name].filter((id) => shown.has(id));
    const natural = ids.filter((id) => !GROWS[id]).reduce((sum, id) => sum + (heights[id] ?? GUESS_H), 0);
    const growers = ids.filter((id) => GROWS[id]).length;
    const free = box.h - natural - GAP * Math.max(0, ids.length - 1);
    const growH = growers ? Math.max(MIN_GROW, free / growers) : 0;
    let y = 0;
    for (const id of ids) {
      const h = GROWS[id] ? growH : (heights[id] ?? GUESS_H);
      rects[id] = { x, y, w, h };
      y += h + GAP;
    }
  }
  return rects;
}

/** Where a panel dragged to (px, py), measured in the layout area, would land. */
export function dropTarget(
  layout: FullLayout,
  shown: ReadonlySet<PanelId>,
  heights: Partial<Record<PanelId, number>>,
  box: { w: number; h: number },
  dragged: PanelId,
  px: number,
  py: number,
): { column: Column; before: PanelId | null } {
  const rest = without(layout, dragged);
  const rects = computeRects(rest, shown, heights, box);
  const leftW = Math.max(200, box.w - SIDE_W - GAP);
  const column: Column = px < leftW + GAP / 2 ? "left" : "right";
  const others = rest[column].filter((id) => shown.has(id));
  const before = others.find((id) => {
    const r = rects[id]!;
    return py < r.y + r.h / 2;
  });
  return { column, before: before ?? null };
}
