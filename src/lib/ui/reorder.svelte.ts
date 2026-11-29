/**
 * Drag a list row by its handle to a new place. Built on pointer events rather than HTML5 drag and drop,
 * because a phone's WebView never starts an HTML5 drag from a touch. Rows are the list's `.row` elements.
 *
 * Give the handle `touch-none` (so the phone doesn't scroll instead) and `onpointerdown={(e) => reorder.start(e, i)}`.
 */
export class Reorder {
  /** The row being moved, while dragging. */
  from = $state<number | null>(null);
  /** The line it would drop at: 0 = above the first row, the row count = below the last. */
  at = $state<number | null>(null);

  #list: () => HTMLElement | undefined;
  #onmove: (from: number, to: number) => void;
  #y = 0;
  #frame = 0;

  constructor(list: () => HTMLElement | undefined, onmove: (from: number, to: number) => void) {
    this.#list = list;
    this.#onmove = onmove;
  }

  start(e: PointerEvent, index: number) {
    if (e.button !== 0) return;
    e.preventDefault();
    const handle = e.currentTarget as HTMLElement;
    handle.setPointerCapture(e.pointerId); // keep getting the moves even when the finger leaves the handle
    this.from = index;
    this.#y = e.clientY;
    this.#place();

    const move = (ev: PointerEvent) => {
      this.#y = ev.clientY;
      this.#place();
    };
    const end = (ev: PointerEvent) => {
      handle.removeEventListener("pointermove", move);
      handle.removeEventListener("pointerup", end);
      handle.removeEventListener("pointercancel", end);
      cancelAnimationFrame(this.#frame);
      const from = this.from;
      const at = this.at;
      this.from = null;
      this.at = null;
      if (ev.type === "pointercancel" || from === null || at === null) return;
      const to = at > from ? at - 1 : at; // positions after the row itself has been lifted out
      if (to !== from) this.#onmove(from, to);
    };
    handle.addEventListener("pointermove", move);
    handle.addEventListener("pointerup", end);
    handle.addEventListener("pointercancel", end);
    this.#frame = requestAnimationFrame(this.#scroll);
  }

  /** Which gap between rows the pointer is closest to. */
  #place() {
    const list = this.#list();
    if (!list) return;
    const rows = list.querySelectorAll<HTMLElement>(".row");
    let at = rows.length;
    for (let i = 0; i < rows.length; i++) {
      const box = rows[i].getBoundingClientRect();
      if (this.#y < box.top + box.height / 2) {
        at = i;
        break;
      }
    }
    this.at = at;
  }

  /** Holding the row near the top or bottom edge scrolls the list, faster the closer it gets. */
  #scroll = () => {
    const list = this.#list();
    if (!list || this.from === null) return;
    const box = list.getBoundingClientRect();
    const edge = 36;
    const over = this.#y < box.top + edge ? this.#y - (box.top + edge) : this.#y > box.bottom - edge ? this.#y - (box.bottom - edge) : 0;
    if (over !== 0) {
      list.scrollTop += Math.max(-16, Math.min(16, over / 2));
      this.#place();
    }
    this.#frame = requestAnimationFrame(this.#scroll);
  };
}
