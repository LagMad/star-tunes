import { invoke } from "@tauri-apps/api/core";
import { defaultLayout, normalizeLayout, type FullLayout } from "$lib/windows/fullLayout";
import { player, type SavedPlayer } from "$lib/player/playback.svelte";
import { playlists } from "$lib/library/playlistStore.svelte";
import type { Playlist } from "$lib/library/playlistStore.svelte";
import { settings } from "./settings.svelte";
import type { SettingsData } from "./theme";

export type Mode = "full" | "mini";

/** A window's position and size in physical pixels. */
export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/**
 * Which module windows were open next to the mini player, and how they were snapped together.
 * Positions are relative to the mini player, so the whole arrangement comes back together
 * wherever the player opens.
 */
export interface SavedDock {
  modules: { name: string; rect: Rect; minimized: boolean }[];
  links: [string, string][];
}

interface Saved {
  player?: Partial<SavedPlayer>;
  folder?: string;
  mode?: Mode;
  fullRect?: Rect | null;
  miniPos?: { x: number; y: number } | null;
  dock?: SavedDock;
  fullLayout?: FullLayout;
  settings?: SettingsData;
  playlists?: Playlist[];
}

/** Everything that is remembered between launches. Lives in the main window only. */
class Session {
  /** The folder Browse was showing. */
  folder = $state("");
  mode = $state<Mode>("full");
  /** Where the full-size window was, so switching back from mini puts it back. */
  fullRect = $state<Rect | null>(null);
  /** Where the mini player was on screen. */
  miniPos = $state<{ x: number; y: number } | null>(null);
  dock = $state<SavedDock>({ modules: [], links: [] });
  /** Which column and order the panels have in Full mode. */
  fullLayout = $state<FullLayout>(defaultLayout());
  ready = $state(false);

  #loading: Promise<void> | null = null;

  /** Read the saved session once. Safe to call from several places. */
  load(): Promise<void> {
    this.#loading ??= this.#read();
    return this.#loading;
  }

  async #read() {
    try {
      const text = await invoke<string | null>("load_session");
      if (text) {
        const saved = JSON.parse(text) as Saved;
        if (saved.player) player.restore(saved.player);
        this.folder = typeof saved.folder === "string" ? saved.folder : "";
        if (saved.mode === "full" || saved.mode === "mini") this.mode = saved.mode;
        this.fullRect = saved.fullRect ?? null;
        this.miniPos = saved.miniPos ?? null;
        if (saved.dock && Array.isArray(saved.dock.modules) && Array.isArray(saved.dock.links)) this.dock = saved.dock;
        this.fullLayout = normalizeLayout(saved.fullLayout);
        settings.restore(saved.settings);
        playlists.restore(saved.playlists);
      }
    } catch {
      // A missing or damaged session file just means starting fresh.
    } finally {
      this.ready = true;
    }
  }

  snapshot(): Saved {
    return {
      player: player.snapshot(),
      folder: this.folder,
      mode: this.mode,
      fullRect: $state.snapshot(this.fullRect),
      miniPos: $state.snapshot(this.miniPos),
      dock: $state.snapshot(this.dock),
      fullLayout: $state.snapshot(this.fullLayout),
      settings: settings.snapshot(),
      playlists: playlists.snapshot(),
    };
  }

  save() {
    return invoke("save_session", { json: JSON.stringify(this.snapshot()) });
  }
}

export const session = new Session();
