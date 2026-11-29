import { invoke } from "@tauri-apps/api/core";

/** What a song file says about itself: from its tags, plus a picture (the .jpg next to it, or the cover inside it). */
export interface SongInfo {
  artist: string | null;
  /** Length in seconds (0 if unknown). */
  duration: number;
  /** Path of a picture file, or null. */
  art: string | null;
}

const BATCH = 40;

/**
 * Song details, read from the files only when a row that needs them scrolls into view, and remembered
 * by path. Each window keeps its own copy (reading tags needs no player, so it doesn't go through the hub).
 */
class SongInfoCache {
  #info = $state<Record<string, SongInfo>>({});
  #asked = new Set<string>();
  #waiting = new Set<string>();
  #timer: ReturnType<typeof setTimeout> | null = null;

  get(path: string): SongInfo | undefined {
    return this.#info[path];
  }

  /** Read this song's details soon, along with any others asked for at about the same time. */
  want(path: string) {
    if (this.#asked.has(path)) return;
    this.#asked.add(path);
    this.#waiting.add(path);
    this.#timer ??= setTimeout(() => void this.#read(), 40);
  }

  async #read() {
    this.#timer = null;
    const paths = [...this.#waiting];
    this.#waiting.clear();
    for (let i = 0; i < paths.length; i += BATCH) {
      const chunk = paths.slice(i, i + BATCH);
      try {
        const found = await invoke<SongInfo[]>("read_tags", { paths: chunk });
        chunk.forEach((p, k) => (this.#info[p] = found[k] ?? { artist: null, duration: 0, art: null }));
      } catch {
        chunk.forEach((p) => this.#asked.delete(p)); // let a later scroll try again
      }
    }
  }
}

export const songInfo = new SongInfoCache();

// One observer for every row: it calls a row's callback the first time the row comes near the screen.
const seen = new WeakMap<Element, () => void>();
let observer: IntersectionObserver | null = null;

/** Svelte action: run `callback` once, when the element first scrolls into (or near) view. */
export function whenVisible(node: Element, callback: () => void) {
  observer ??= new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        seen.get(e.target)?.();
        seen.delete(e.target);
        observer?.unobserve(e.target);
      }
    },
    { rootMargin: "200px 0px" },
  );
  seen.set(node, callback);
  observer.observe(node);
  return {
    destroy() {
      seen.delete(node);
      observer?.unobserve(node);
    },
  };
}
