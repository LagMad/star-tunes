// Keyboard shortcuts. `keyToAction` only decides what a key means; the main window carries it out.

export type Action = "toggle" | "next" | "prev" | "seekBack" | "seekFwd" | "volUp" | "volDown" | "mute" | "shuffle" | "repeat";

export const SHORTCUTS: { keys: string; does: string }[] = [
  { keys: "Space", does: "Play / pause" },
  { keys: "Left / Right", does: "Seek 5 seconds" },
  { keys: "Up / Down", does: "Volume (Shift+Up/Down inside Browse)" },
  { keys: "N / P", does: "Next / previous" },
  { keys: "M", does: "Mute" },
  { keys: "S / R", does: "Shuffle / repeat" },
  { keys: "F2 / Delete", does: "Rename / delete in Browse" },
  { keys: "Alt+Up/Down, Delete", does: "Move / remove the focused queue song" },
];

export function keyToAction(e: KeyboardEvent): Action | null {
  if (e.ctrlKey || e.altKey || e.metaKey) return null;
  const target = e.target instanceof Element ? e.target : null;
  // Typing in a box, or answering a dialog, must never trigger the player.
  if (target?.closest('input, textarea, select, [contenteditable="true"]')) return null;
  if (document.querySelector('[aria-modal="true"]')) return null;
  const inList = !!target?.closest('[role="listbox"]');
  const onButton = !!target?.closest("button");

  switch (e.key) {
    case " ":
      return onButton ? null : "toggle"; // on a button, Space already presses it
    case "ArrowLeft":
      return "seekBack";
    case "ArrowRight":
      return "seekFwd";
    case "ArrowUp":
      return inList && !e.shiftKey ? null : "volUp"; // plain arrows move through the file list
    case "ArrowDown":
      return inList && !e.shiftKey ? null : "volDown";
    case "n":
    case "N":
      return "next";
    case "p":
    case "P":
      return "prev";
    case "m":
    case "M":
      return "mute";
    case "s":
    case "S":
      return "shuffle";
    case "r":
    case "R":
      return "repeat";
    default:
      return null;
  }
}
