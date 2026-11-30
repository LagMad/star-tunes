// One door to the player, the downloads and the saved session.
//
// The player lives in the main window. Panels (Browse, Link Dropper, ...) can also run in their own
// pop-out windows, which are separate web pages with no direct access to it. So every panel talks
// to `hub`: in the main window it calls the real thing, in a pop-out it sends the request to the
// main window and shows a mirror of the state that the main window keeps broadcasting.

import { emit, emitTo, listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { lockedLabels } from "$lib/windows/dockRules";
import { downloads, type Job, type JobKind } from "$lib/library/downloads.svelte";
import type { Track } from "$lib/player/media";
import { player } from "$lib/player/playback.svelte";
import { playlists, type Playlist } from "$lib/library/playlistStore.svelte";
import { session } from "./session.svelte";
import { settings } from "./settings.svelte";
import { defaultSettings, type SettingsData } from "./theme";
import type { Action } from "$lib/player/shortcuts";

function windowLabel(): string {
  try {
    return getCurrentWindow().label;
  } catch {
    return "main"; // plain browser preview, outside the app
  }
}

export const label = windowLabel();
/** True in the main window, which owns the player. */
export const isHost = label === "main";

/** Every request a panel can make of the main window. */
export interface Commands {
  play: [tracks: Track[], index: number];
  enqueue: [tracks: Track[], startNow?: boolean];
  playAt: [index: number];
  removeFromQueue: [index: number];
  clearQueue: [];
  moveInQueue: [from: number, to: number];
  renamePath: [oldPath: string, newPath: string];
  removePaths: [paths: string[]];
  queueDownloads: [items: { videoId: string; title: string }[], kind: JobKind, folder?: string];
  clearFinished: [];
  cancelJob: [id: number];
  /** Rename a finished download (its file and tags). */
  retitleJob: [id: number, title: string, artist: string | null];
  updateYtdlp: [];
  setFolder: [path: string];
  shortcut: [action: Action];
  /** Change some settings; fields left out stay as they are. */
  setSettings: [patch: Partial<SettingsData>];
  /** Make a playlist (optionally with songs already in it); replies with its id. */
  createPlaylist: [name: string, tracks?: Track[]];
  renamePlaylist: [id: string, name: string];
  deletePlaylist: [id: string];
  addToPlaylist: [id: string, tracks: Track[]];
  removeFromPlaylist: [id: string, index: number];
  moveInPlaylist: [id: string, from: number, to: number];
  /** A pop-out window asking the dock to move, shade or close it. */
  dock: [windowLabel: string, action: "minimize" | "detach" | "attach" | "close"];
}

type Handlers = { [K in keyof Commands]: (...args: Commands[K]) => unknown };

/** Filled in by the main window (see hostCommands.ts). */
export const handlers: Partial<Handlers> = {};

/** What pop-out windows get to see. The playback position is left out on purpose: it changes constantly. */
interface HubState {
  queue: Track[];
  index: number;
  jobs: Job[];
  doneCount: number;
  updateStatus: string;
  folder: string;
  /** Pairs of pop-out windows (by label) that are snapped together. */
  links: [string, string][];
  /** Labels of pop-out windows that are minimized to just their icon. */
  minimized: string[];
  /** Labels of pop-out windows that can't be minimized: each is the last open window of its group. */
  locked: string[];
  settings: SettingsData;
  playlists: Playlist[];
}

const emptyState = (): HubState => ({
  queue: [],
  index: -1,
  jobs: [],
  doneCount: 0,
  updateStatus: "",
  folder: "",
  links: [],
  minimized: [],
  locked: [],
  settings: defaultSettings(),
  playlists: [],
});

const minimizedLabels = () => session.dock.modules.filter((m) => m.minimized).map((m) => `mod-${m.name}`);

interface Reply {
  ok: boolean;
  value?: unknown;
  error?: string;
}

class Hub {
  #mirror = $state<HubState>(emptyState());
  #ready: Promise<void> | null = null;

  /** Resolves when it's safe to read state (the saved session is loaded / the first mirror arrived). */
  get ready(): Promise<void> {
    this.#ready ??= isHost ? session.load() : this.#startRemote();
    return this.#ready;
  }

  get queue(): Track[] {
    return isHost ? player.queue : this.#mirror.queue;
  }
  get index(): number {
    return isHost ? player.index : this.#mirror.index;
  }
  get current(): Track | null {
    return this.queue[this.index] ?? null;
  }
  get jobs(): Job[] {
    return isHost ? downloads.jobs : this.#mirror.jobs;
  }
  get doneCount(): number {
    return isHost ? downloads.doneCount : this.#mirror.doneCount;
  }
  get updateStatus(): string {
    return isHost ? downloads.updateStatus : this.#mirror.updateStatus;
  }
  get folder(): string {
    return isHost ? session.folder : this.#mirror.folder;
  }
  get links(): [string, string][] {
    return isHost ? session.dock.links : this.#mirror.links;
  }
  get minimized(): string[] {
    return isHost ? minimizedLabels() : this.#mirror.minimized;
  }
  get locked(): string[] {
    return isHost ? lockedLabels(session.dock) : this.#mirror.locked;
  }
  get settings(): SettingsData {
    return isHost ? settings.data : this.#mirror.settings;
  }
  get playlists(): Playlist[] {
    return isHost ? playlists.lists : this.#mirror.playlists;
  }

  /** Ask the main window to do something. In the main window it just happens. */
  run<K extends keyof Commands>(name: K, ...args: Commands[K]): Promise<unknown> {
    if (isHost) return Promise.resolve((handlers[name] as ((...a: Commands[K]) => unknown) | undefined)?.(...args));
    const id = crypto.randomUUID();
    return new Promise((resolve, reject) => {
      let stop: (() => void) | undefined;
      void listen<Reply>(`hub:reply:${id}`, (event) => {
        stop?.();
        if (event.payload.ok) resolve(event.payload.value);
        else reject(new Error(event.payload.error));
      }).then((unlisten) => {
        stop = unlisten;
        // Only ask once we're listening for the answer.
        void emitTo("main", "hub:cmd", { id, name, args });
      });
    });
  }

  async #startRemote() {
    const first = new Promise<void>((resolve) => {
      void listen<HubState>("hub:state", (event) => {
        this.#mirror = event.payload;
        resolve();
      }).then(() => emit("hub:request-state"));
    });
    await first;
  }
}

export const hub = new Hub();

// ---- Main window only: answer requests and keep the pop-outs' mirror up to date ----

function snapshot(): HubState {
  return {
    queue: $state.snapshot(player.queue),
    index: player.index,
    jobs: $state.snapshot(downloads.jobs),
    doneCount: downloads.doneCount,
    updateStatus: downloads.updateStatus,
    folder: session.folder,
    links: $state.snapshot(session.dock.links),
    minimized: minimizedLabels(),
    locked: lockedLabels($state.snapshot(session.dock)),
    settings: settings.snapshot(),
    playlists: playlists.snapshot(),
  };
}

/** Start serving pop-out windows. Call once, in the main window. Returns a function that stops it. */
export async function startHost(): Promise<() => void> {
  const stops: (() => void)[] = [];

  stops.push(
    await listen<{ id: string; name: keyof Commands; args: unknown[] }>("hub:cmd", async (event) => {
      const { id, name, args } = event.payload;
      let reply: Reply;
      try {
        const handler = handlers[name] as ((...a: unknown[]) => unknown) | undefined;
        reply = { ok: true, value: await handler?.(...args) };
      } catch (e) {
        reply = { ok: false, error: e instanceof Error ? e.message : String(e) };
      }
      await emit(`hub:reply:${id}`, reply);
    }),
  );

  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastSent = "";
  const broadcast = (force = false) => {
    timer = null;
    const json = JSON.stringify(snapshot());
    // Dragging windows around changes the session constantly; only send what pop-outs can see change.
    if (!force && json === lastSent) return;
    lastSent = json;
    void emit("hub:state", JSON.parse(json));
  };
  stops.push(await listen("hub:request-state", () => broadcast(true)));

  // Send the state again whenever it changes, at most ten times a second.
  const stopEffect = $effect.root(() => {
    $effect(() => {
      snapshot();
      timer ??= setTimeout(() => broadcast(), 100);
    });
  });
  stops.push(stopEffect);

  return () => stops.forEach((stop) => stop());
}
