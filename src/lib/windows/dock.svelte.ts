// Pop-out module windows beside the mini player: they open on a free edge of the player (or of another
// window), stick to each other like magnets, move together as a group, shrink to just their icon when
// minimized, and can be detached.
//
// Lives in the main window. All positions are physical pixels (what the OS reports).
// The decisions (where to open, which windows may minimize) are in dockRules.ts.

import { getCurrentWindow, availableMonitors, LogicalSize, PhysicalPosition, PhysicalSize, type Window } from "@tauri-apps/api/window";
import { WebviewWindow } from "@tauri-apps/api/webviewWindow";
import { chipFor, clampOnScreen, findSpot, lockedLabels } from "./dockRules";
import { handlers } from "$lib/core/hub.svelte";
import { MODULES, type ModuleName } from "./modules";
import { session, type Rect } from "$lib/core/session.svelte";

/** Height of a module's title bar in logical pixels. */
export const TITLE_HEIGHT = 30;
/** A minimized window is a square of this many logical pixels, showing only its icon. */
export const CHIP = TITLE_HEIGHT;
const MIN_WIDTH = 240;
/** How close (logical px) two edges must get to stick together. */
const SNAP = 18;
/** How much of two edges must face each other (logical px) for them to stick. */
const MIN_OVERLAP = 24;
const MAIN = "main";

const labelOf = (name: ModuleName) => `mod-${name}`;
const nameOf = (label: string) => label.replace(/^mod-/, "") as ModuleName;
const linkKey = (a: string, b: string) => (a < b ? `${a}|${b}` : `${b}|${a}`);

interface Tracked {
  win: Window;
  stop: () => void;
}

const tracked = new Map<string, Tracked>();
const rects = new Map<string, Rect>(); // last known position and size of every window
const links = new Set<string>(); // pairs of windows that are snapped together
/** Minimized windows -> how to get their full size back: offset from the icon square, and the full size. */
const minimized = new Map<string, { dx: number; dy: number; w: number; h: number }>();
/** While a window shrinks or grows, the window it is attached to must stay put instead of following. */
const suppressFollow = new Map<string, string>();
const lastResize = new Map<string, number>(); // when each window last changed size
const ownMoveAt = new Map<string, number>(); // when we last moved each window ourselves
const snapTimers = new Map<string, ReturnType<typeof setTimeout>>();
const wanted = new Map<string, { x: number; y: number }>(); // the newest position asked for, per window
const flights = new Map<string, Promise<void>>(); // windows currently being moved
/**
 * A window being dragged by the user, and where its attached windows are relative to it. Every move places
 * them from these fixed offsets, so a late or repeated report can never make them lag a little more each time.
 */
let gesture: { leader: string; offsets: Map<string, { dx: number; dy: number }>; timer: ReturnType<typeof setTimeout> | undefined } | null = null;
const GESTURE_IDLE_MS = 300;
let scale = 1;
/**
 * False while the saved layout is still being restored at startup. Until then nothing may write the
 * session, or the half-built layout would overwrite the saved one before it has been read.
 */
let live = false;

/** A move event within this long of us moving the window is just its echo, not the user dragging it. */
const ECHO_WINDOW_MS = 250;

// ---- Small helpers ----

function winOf(label: string): Window | undefined {
  return label === MAIN ? getCurrentWindow() : tracked.get(label)?.win;
}

/** Every window snapped to `start`, directly or through others. `blocked` windows are not passed through. */
function connected(start: string, blocked = new Set<string>()): string[] {
  const seen = new Set([start]);
  const queue = [start];
  while (queue.length > 0) {
    const current = queue.shift()!;
    for (const key of links) {
      const [a, b] = key.split("|");
      const other = a === current ? b : b === current ? a : null;
      if (other && !seen.has(other) && !blocked.has(other)) {
        seen.add(other);
        queue.push(other);
      }
    }
  }
  seen.delete(start);
  return [...seen];
}

/**
 * Move a window. Requests for the same window are sent one at a time, newest wins, so a slow request
 * can never land after a newer one and leave the window behind. Resolves once the window has stopped moving.
 */
function moveTo(label: string, x: number, y: number): Promise<void> {
  const rect = rects.get(label);
  if (!rect || (rect.x === x && rect.y === y)) return flights.get(label) ?? Promise.resolve();
  rect.x = x;
  rect.y = y;
  ownMoveAt.set(label, Date.now());
  wanted.set(label, { x, y });
  let flight = flights.get(label);
  if (!flight) {
    flight = pump(label).finally(() => flights.delete(label));
    flights.set(label, flight);
  }
  return flight;
}

async function pump(label: string) {
  for (let next = wanted.get(label); next; next = wanted.get(label)) {
    wanted.delete(label);
    try {
      await winOf(label)?.setPosition(new PhysicalPosition(next.x, next.y));
    } catch {
      wanted.delete(label); // the window was closed while we were moving it
      return;
    }
    ownMoveAt.set(label, Date.now());
  }
}

async function moveGroup(labels: Iterable<string>, dx: number, dy: number) {
  if (!dx && !dy) return;
  await Promise.all(
    [...labels].map((label) => {
      const r = rects.get(label);
      return r ? moveTo(label, r.x + dx, r.y + dy) : undefined;
    }),
  );
}

/** Start a drag: remember where every attached window sits relative to the one being dragged. */
function startGesture(leader: string) {
  const lead = rects.get(leader)!;
  const offsets = new Map<string, { dx: number; dy: number }>();
  for (const label of connected(leader)) {
    const r = rects.get(label);
    if (r) offsets.set(label, { dx: r.x - lead.x, dy: r.y - lead.y });
  }
  gesture = { leader, offsets, timer: undefined };
}

/** The windows snapped directly to this one. */
function neighbours(label: string): string[] {
  const result: string[] = [];
  for (const key of links) {
    const [a, b] = key.split("|");
    if (a === label) result.push(b);
    else if (b === label) result.push(a);
  }
  return result;
}

/** Write the arrangement into the session, with positions relative to the mini player. */
function syncSession() {
  if (!live) return;
  const main = rects.get(MAIN);
  if (main && session.mode === "mini") session.miniPos = { x: main.x, y: main.y };
  const origin = main ?? { x: 0, y: 0, w: 0, h: 0 };
  session.dock = {
    modules: [...rects]
      .filter(([label]) => label !== MAIN)
      .map(([label, r]) => {
        // A minimized window is saved at its full size and position, so it comes back the way it was.
        const m = minimized.get(label);
        return {
          name: nameOf(label),
          rect: { x: r.x + (m?.dx ?? 0) - origin.x, y: r.y + (m?.dy ?? 0) - origin.y, w: m?.w ?? r.w, h: m?.h ?? r.h },
          minimized: !!m,
        };
      }),
    links: [...links].map((key) => key.split("|") as [string, string]),
  };
}

// ---- Reacting to windows being dragged or resized ----

function onMoved(label: string, x: number, y: number) {
  const rect = rects.get(label);
  if (!rect) return;
  // An attached window reporting a move we asked for while its neighbour is being dragged: nothing to do.
  if (gesture?.offsets.has(label)) return;
  if (Date.now() - (ownMoveAt.get(label) ?? 0) < ECHO_WINDOW_MS) {
    // Our own move coming back. Trust the position the OS reports, so rounding can't pile up.
    rect.x = x;
    rect.y = y;
    return;
  }
  if (rect.x === x && rect.y === y) return;
  // Dragging the top or left edge of a window to resize it also moves it; that shouldn't drag the others along.
  const dragging = Date.now() - (lastResize.get(label) ?? 0) > 120;
  if (dragging && gesture?.leader !== label) startGesture(label); // offsets are taken before this window's new position is stored
  rect.x = x;
  rect.y = y;
  if (dragging && gesture) {
    for (const [other, o] of gesture.offsets) void moveTo(other, x + o.dx, y + o.dy);
    clearTimeout(gesture.timer);
    gesture.timer = setTimeout(() => (gesture = null), GESTURE_IDLE_MS);
    scheduleSnap(label);
  }
  syncSession();
}

function onResized(label: string, w: number, h: number) {
  const rect = rects.get(label);
  if (!rect) return;
  lastResize.set(label, Date.now());
  const dw = w - rect.w;
  const dh = h - rect.h;
  if (!dw && !dh) return;
  const before = { ...rect };
  rect.w = w;
  rect.h = h;

  // Windows attached to the edge that moved keep touching it.
  const tol = SNAP * scale;
  for (const neighbour of neighbours(label)) {
    const n = rects.get(neighbour);
    if (!n || suppressFollow.get(label) === neighbour) continue;
    const below = Math.abs(n.y - (before.y + before.h)) <= tol && n.x < before.x + before.w && n.x + n.w > before.x;
    const right = Math.abs(n.x - (before.x + before.w)) <= tol && n.y < before.y + before.h && n.y + n.h > before.y;
    const shift = [...connected(neighbour, new Set([label])), neighbour];
    if (below && dh) void moveGroup(shift, 0, dh);
    else if (right && dw) void moveGroup(shift, dw, 0);
  }
  syncSession();
}

function scheduleSnap(label: string) {
  clearTimeout(snapTimers.get(label));
  snapTimers.set(label, setTimeout(() => void trySnap(label), 200)); // wait until the drag is over
}

/** After a drag, stick the dragged window (and its group) to any window it was dropped next to. */
async function trySnap(label: string) {
  const me = rects.get(label);
  if (!me) return;
  const group = new Set([label, ...connected(label)]);
  const snap = SNAP * scale;
  const minOverlap = MIN_OVERLAP * scale;
  let best: { dx: number; dy: number; other: string; dist: number } | null = null;

  const nearest = (options: number[]) => options.filter((v) => Math.abs(v) <= snap).sort((a, b) => Math.abs(a) - Math.abs(b))[0] ?? 0;

  for (const [other, o] of rects) {
    if (group.has(other)) continue;
    const overlapY = Math.min(me.y + me.h, o.y + o.h) - Math.max(me.y, o.y);
    const overlapX = Math.min(me.x + me.w, o.x + o.w) - Math.max(me.x, o.x);
    const candidates: { dx: number; dy: number }[] = [];
    if (overlapY >= minOverlap) {
      // Side by side. Tops or bottoms line up too, if they're close.
      for (const dx of [o.x - (me.x + me.w), o.x + o.w - me.x]) {
        if (Math.abs(dx) <= snap) candidates.push({ dx, dy: nearest([o.y - me.y, o.y + o.h - (me.y + me.h)]) });
      }
    }
    if (overlapX >= minOverlap) {
      // Stacked. Left or right edges line up too, if they're close.
      for (const dy of [o.y - (me.y + me.h), o.y + o.h - me.y]) {
        if (Math.abs(dy) <= snap) candidates.push({ dx: nearest([o.x - me.x, o.x + o.w - (me.x + me.w)]), dy });
      }
    }
    for (const c of candidates) {
      const dist = Math.hypot(c.dx, c.dy);
      if (!best || dist < best.dist) best = { ...c, other, dist };
    }
  }
  if (!best) return;
  await moveGroup(group, best.dx, best.dy);
  if (gesture?.leader === label) {
    clearTimeout(gesture.timer);
    gesture = null; // snapping changed the spacing; the next drag measures it afresh
  }
  links.add(linkKey(label, best.other));
  syncSession();
}

// ---- Windows ----

/** Start following a window's position and size. */
async function track(label: string, win: Window) {
  // The size comes from innerSize because that is what resize events report; mixing the two
  // would make the very first resize look like a change and shove the neighbours.
  const [pos, size] = await Promise.all([win.outerPosition(), win.innerSize()]);
  rects.set(label, { x: pos.x, y: pos.y, w: size.width, h: size.height });
  const offMoved = await win.onMoved((e) => onMoved(label, e.payload.x, e.payload.y));
  const offResized = await win.onResized((e) => onResized(label, e.payload.width, e.payload.height));
  const offDestroyed = await win.listen("tauri://destroyed", () => forget(label));
  tracked.set(label, {
    win,
    stop: () => {
      offMoved();
      offResized();
      offDestroyed();
    },
  });
}

function forget(label: string) {
  tracked.get(label)?.stop();
  tracked.delete(label);
  rects.delete(label);
  minimized.delete(label);
  suppressFollow.delete(label);
  ownMoveAt.delete(label);
  wanted.delete(label);
  if (gesture?.leader === label) {
    clearTimeout(gesture.timer);
    gesture = null;
  } else gesture?.offsets.delete(label);
  lastResize.delete(label);
  clearTimeout(snapTimers.get(label));
  for (const key of [...links]) if (key.split("|").includes(label)) links.delete(key);
  syncSession();
}

/** The window `label` hangs off: the one it is attached to on the way to the player. */
function parentOf(label: string): string | undefined {
  const parent = new Map<string, string>();
  const seen = new Set([MAIN]);
  const queue = [MAIN];
  while (queue.length > 0) {
    const current = queue.shift()!;
    for (const next of neighbours(current)) {
      if (seen.has(next)) continue;
      seen.add(next);
      parent.set(next, current);
      queue.push(next);
    }
  }
  return parent.get(label) ?? neighbours(label)[0]; // not connected to the player: any neighbour will do
}

/** The usable area of every screen (without the taskbar). */
async function screens(): Promise<Rect[]> {
  try {
    const monitors = await availableMonitors();
    if (monitors.length > 0) {
      return monitors.map((m) => {
        const area = m.workArea ?? { position: m.position, size: m.size };
        return { x: area.position.x, y: area.position.y, w: area.size.width, h: area.size.height };
      });
    }
  } catch {
    // fall back to the browser's idea of the screen
  }
  return [{ x: 0, y: 0, w: Math.round(window.screen.availWidth * scale), h: Math.round(window.screen.availHeight * scale) }];
}

/**
 * Where a window of this size should go: against a free edge of the player first, then of the windows
 * attached to it, then of any other window, as long as all of it fits on screen without covering anything.
 * If there is truly no such spot, it goes beside the player, pulled fully on screen, and is not attached.
 */
async function placeFor(size: { w: number; h: number }, ignore?: string): Promise<{ x: number; y: number; w: number; h: number; anchor: string | null }> {
  const areas = await screens();
  const group = connected(MAIN);
  const rest = [...rects.keys()].filter((l) => l !== MAIN && !group.includes(l));
  const order = [MAIN, ...group, ...rest].filter((l) => l !== ignore);
  const spot = findSpot(size, rects, order, areas, 2 * scale, ignore);
  if (spot) return { x: spot.x, y: spot.y, ...size, anchor: spot.anchor };

  const main = rects.get(MAIN) ?? { x: 0, y: 0, w: 0, h: 0 };
  const fitted = clampOnScreen({ x: main.x, y: main.y + main.h, ...size }, areas);
  return { ...fitted, anchor: null };
}

/** Shrink a window to just its icon, tucked against the window it is attached to. */
async function minimizeWindow(label: string, win: Window, full: Rect) {
  const side = Math.round(CHIP * scale);
  const parent = parentOf(label);
  const box = chipFor(full, parent ? rects.get(parent) : undefined, side, SNAP * scale);
  minimized.set(label, { dx: full.x - box.x, dy: full.y - box.y, w: full.w, h: full.h });
  if (parent) suppressFollow.set(label, parent);
  await win.setMinSize(new PhysicalSize(side, side));
  await win.setResizable(false);
  await win.setSize(new PhysicalSize(side, side));
  await moveTo(label, box.x, box.y);
  setTimeout(() => suppressFollow.delete(label), 500); // the resize events arrive a moment later
}

/** Bring a minimized window back to its full size and place. */
async function restoreWindow(label: string, win: Window, back: { dx: number; dy: number; w: number; h: number }) {
  const rect = rects.get(label);
  if (!rect) return;
  const parent = parentOf(label);
  if (parent) suppressFollow.set(label, parent);
  minimized.delete(label);
  await win.setResizable(true);
  await win.setMinSize(new LogicalSize(MIN_WIDTH, TITLE_HEIGHT));
  await moveTo(label, rect.x + back.dx, rect.y + back.dy);
  await win.setSize(new PhysicalSize(back.w, back.h));
  setTimeout(() => suppressFollow.delete(label), 500);
}

class Dock {
  /** Start following the mini player's own window. Call once at startup. */
  async init() {
    scale = await getCurrentWindow().scaleFactor();
    await track(MAIN, getCurrentWindow());
  }

  /** Startup is finished (any saved layout is restored): from now on, changes are written to the session. */
  activate() {
    live = true;
    syncSession();
  }

  isOpen(name: ModuleName): boolean {
    return session.dock.modules.some((m) => m.name === name);
  }

  async toggle(name: ModuleName) {
    if (this.isOpen(name)) await this.perform(labelOf(name), "close");
    else await this.open(name);
  }

  /**
   * Open a module as its own window on a free edge of the player, or of another window if the player's
   * edges are taken. `at` is a saved position (relative to the player) when restoring a layout.
   */
  async open(name: ModuleName, at?: { rect: Rect }) {
    const label = labelOf(name);
    const existing = await WebviewWindow.getByLabel(label);
    if (existing) {
      await existing.unminimize();
      await existing.setFocus();
      return;
    }
    const main = rects.get(MAIN);
    if (!main) return;
    const info = MODULES[name];

    let x: number, y: number, width: number, height: number;
    let anchor: string | null = null;
    if (at) {
      x = main.x + at.rect.x;
      y = main.y + at.rect.y;
      width = at.rect.w;
      height = at.rect.h;
    } else {
      const spot = await placeFor({ w: Math.round(info.width * scale), h: Math.round(info.height * scale) });
      ({ x, y, w: width, h: height, anchor } = spot);
    }

    const win = new WebviewWindow(label, {
      url: `/?m=${name}`,
      title: info.title,
      parent: MAIN, // owned by the player: they minimize and close together, and it gets no taskbar button
      x: Math.round(x / scale),
      y: Math.round(y / scale),
      width: Math.round(width / scale),
      height: Math.round(height / scale),
      minWidth: MIN_WIDTH,
      minHeight: TITLE_HEIGHT,
      decorations: false,
      resizable: true,
      dragDropEnabled: false, // lets links dragged in from a browser reach the page
      skipTaskbar: true,
      focus: true,
    });
    await new Promise<void>((resolve, reject) => {
      void win.once("tauri://created", () => resolve());
      void win.once("tauri://error", (e) => reject(new Error(String(e.payload))));
    });
    await track(label, win);
    if (anchor) links.add(linkKey(label, anchor));
    syncSession();
  }

  /** Open every module that was open last time, back in their old arrangement. */
  async restore() {
    const saved = $state.snapshot(session.dock);
    for (const m of saved.modules) {
      if (m.name in MODULES) await this.open(m.name as ModuleName, { rect: m.rect });
    }
    for (const [a, b] of saved.links) if (rects.has(a) && rects.has(b)) links.add(linkKey(a, b));
    // Minimize last, once the links say which window each one is tucked against.
    for (const m of saved.modules) {
      const label = labelOf(m.name as ModuleName);
      if (m.minimized && rects.has(label)) await this.perform(label, "minimize");
    }
    syncSession();
  }

  async closeAll() {
    await Promise.all([...tracked.keys()].filter((l) => l !== MAIN).map((l) => this.perform(l, "close")));
  }

  /** Do what a module window's title-bar buttons ask. */
  async perform(label: string, action: "minimize" | "detach" | "attach" | "close") {
    const win = winOf(label);
    const rect = rects.get(label);
    if (!win || !rect) return;

    if (action === "close") {
      try {
        await win.destroy();
      } catch {
        // already gone
      }
      forget(label);
    } else if (action === "minimize") {
      const back = minimized.get(label);
      if (back) {
        await restoreWindow(label, win, back);
      } else {
        // The last open window of a group stays: it is the body the others attach to.
        // (While restoring a saved layout the lock doesn't apply; the layout is already valid.)
        if (live && lockedLabels($state.snapshot(session.dock)).includes(label)) return;
        await minimizeWindow(label, win, { ...rect });
      }
      syncSession();
    } else if (action === "detach") {
      for (const key of [...links]) if (key.split("|").includes(label)) links.delete(key);
      await moveTo(label, rect.x + Math.round(40 * scale), rect.y + Math.round(40 * scale)); // step away so it's clearly loose
      syncSession();
    } else if (action === "attach") {
      if (connected(MAIN).includes(label)) return; // already part of the player's group
      for (const key of [...links]) if (key.split("|").includes(label)) links.delete(key);
      const spot = await placeFor({ w: rect.w, h: rect.h }, label);
      await moveTo(label, spot.x, spot.y);
      if (spot.anchor) links.add(linkKey(label, spot.anchor));
      syncSession();
    }
  }
}

export const dock = new Dock();

/** Let pop-out windows' title-bar buttons reach the dock. */
export function registerDock() {
  handlers.dock = (label, action) => dock.perform(label, action);
}
