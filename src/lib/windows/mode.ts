// Switching the main window between the full app and the small iPod-style player.

import { getCurrentWindow, LogicalSize, PhysicalPosition, PhysicalSize } from "@tauri-apps/api/window";
import { dock } from "./dock.svelte";
import { session, type Mode, type Rect } from "$lib/core/session.svelte";

/** Size of the mini player in logical pixels. */
const MINI = { w: 300, h: 555 };
const FULL_MIN = { w: 960, h: 640 };
const FULL_DEFAULT = { w: 1280, h: 820 };

async function currentRect(): Promise<Rect> {
  const win = getCurrentWindow();
  const [pos, size] = await Promise.all([win.outerPosition(), win.outerSize()]);
  return { x: pos.x, y: pos.y, w: size.width, h: size.height };
}

/**
 * Resize and reposition the main window for a mode.
 * `initial` is true when starting up straight into a mode, rather than switching to it.
 */
export async function applyMode(mode: Mode, initial = false) {
  const win = getCurrentWindow();
  if (await win.isMaximized()) await win.unmaximize();

  if (mode === "mini") {
    // Remember the full-size window so switching back can put it where it was.
    if (session.mode === "full" || initial) session.fullRect ??= await currentRect();
    if (session.mode === "full" && !initial) session.fullRect = await currentRect();
    session.mode = "mini";
    await win.setMinSize(null);
    await win.setResizable(false);
    await win.setSize(new LogicalSize(MINI.w, MINI.h));
    if (session.miniPos) await win.setPosition(new PhysicalPosition(session.miniPos.x, session.miniPos.y));
  } else {
    await dock.closeAll(); // in full mode the modules are panels inside the window
    session.mode = "full";
    await win.setResizable(true);
    await win.setMinSize(new LogicalSize(FULL_MIN.w, FULL_MIN.h));
    const rect = session.fullRect;
    if (rect) {
      await win.setSize(new PhysicalSize(rect.w, rect.h));
      await win.setPosition(new PhysicalPosition(rect.x, rect.y));
    } else {
      await win.setSize(new LogicalSize(FULL_DEFAULT.w, FULL_DEFAULT.h));
      await win.center();
    }
  }
}
