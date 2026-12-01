import { titleFromFile, type Track } from "$lib/player/media";

/** A named list of songs the user keeps. Entries are queue tracks, so YouTube songs can be saved too. */
export interface Playlist {
  id: string;
  name: string;
  tracks: Track[];
}

const norm = (p: string) => p.toLowerCase();
/** True if `path` is `root` itself or something inside it (a folder's contents). */
const isSameOrUnder = (path: string, root: string) => {
  const p = norm(path);
  const r = norm(root);
  return p === r || p.startsWith(r + "\\") || p.startsWith(r + "/");
};

/** Accepts anything read from the saved session; damaged entries are dropped. */
export function normalizePlaylists(value: unknown): Playlist[] {
  if (!Array.isArray(value)) return [];
  return value
    .filter((p): p is Playlist => !!p && typeof p.id === "string" && typeof p.name === "string" && Array.isArray(p.tracks))
    .map((p) => ({ id: p.id, name: p.name, tracks: p.tracks.filter((t) => t && typeof t.title === "string" && (t.path || t.videoId)) }));
}

/** Every playlist. Lives in the main window; pop-outs read a mirror through `hub`. Saved with the session. */
class Playlists {
  lists = $state<Playlist[]>([]);

  restore(saved: unknown) {
    this.lists = normalizePlaylists(saved);
  }

  snapshot(): Playlist[] {
    return $state.snapshot(this.lists);
  }

  #find(id: string): Playlist | undefined {
    return this.lists.find((p) => p.id === id);
  }

  /** Make a new playlist and return its id. */
  create(name: string, tracks: Track[] = []): string {
    const id = crypto.randomUUID();
    this.lists.push({ id, name: name.trim() || "New playlist", tracks: $state.snapshot(tracks) as Track[] });
    return id;
  }

  rename(id: string, name: string) {
    const p = this.#find(id);
    if (p && name.trim()) p.name = name.trim();
  }

  remove(id: string) {
    this.lists = this.lists.filter((p) => p.id !== id);
  }

  add(id: string, tracks: Track[]) {
    this.#find(id)?.tracks.push(...($state.snapshot(tracks) as Track[]));
  }

  removeAt(id: string, index: number) {
    this.#find(id)?.tracks.splice(index, 1);
  }

  move(id: string, from: number, to: number) {
    const list = this.#find(id)?.tracks;
    if (!list || from === to || from < 0 || to < 0 || from >= list.length || to >= list.length) return;
    const [t] = list.splice(from, 1);
    list.splice(to, 0, t);
  }

  /** A file or folder was renamed: keep playlist entries pointing at it. */
  renamePath(oldPath: string, newPath: string) {
    for (const p of this.lists) {
      for (const t of p.tracks) {
        if (!t.path || !isSameOrUnder(t.path, oldPath)) continue;
        const wasFile = norm(t.path) === norm(oldPath);
        t.path = newPath + t.path.slice(oldPath.length);
        // The song itself was renamed: its name in the playlist follows.
        if (wasFile) t.title = titleFromFile(t.path.slice(Math.max(t.path.lastIndexOf("/"), t.path.lastIndexOf("\\")) + 1));
        if (t.thumb) t.thumb = wasFile ? newPath.replace(/\.[^.\\/]+$/, "") + ".jpg" : isSameOrUnder(t.thumb, oldPath) ? newPath + t.thumb.slice(oldPath.length) : t.thumb;
      }
    }
  }

  /** Files or folders were deleted: drop them from every playlist. */
  removePaths(paths: string[]) {
    for (const p of this.lists) p.tracks = p.tracks.filter((t) => !t.path || !paths.some((d) => isSameOrUnder(t.path!, d)));
  }
}

export const playlists = new Playlists();
