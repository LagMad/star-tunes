// The features that can live as panels in the full app, or as their own windows next to the mini player.

export type ModuleName = "browse" | "songs" | "playlists" | "dropper" | "queue" | "settings";

export interface ModuleInfo {
  title: string;
  icon: string;
  /** Opening size of the pop-out window, in logical pixels. */
  width: number;
  height: number;
  /** Only offered on a phone (it reads Android's own song index). */
  phoneOnly?: boolean;
}

export const MODULES: Record<ModuleName, ModuleInfo> = {
  browse: { title: "BROWSE", icon: "folder_open", width: 780, height: 520 },
  songs: { title: "ALL SONGS", icon: "audio_music_file", width: 380, height: 520, phoneOnly: true },
  playlists: { title: "PLAYLISTS", icon: "music", width: 380, height: 520 },
  dropper: { title: "LINKS & DOWNLOADS", icon: "world", width: 380, height: 460 },
  queue: { title: "QUEUE", icon: "audio_music_file", width: 380, height: 320 },
  settings: { title: "SETTINGS", icon: "tools", width: 400, height: 560 },
};

export const MODULE_NAMES = Object.keys(MODULES) as ModuleName[];

/** The modules this device can show: the phone-only ones are left out of the desktop menus. */
export const availableModules = (phone: boolean): ModuleName[] => MODULE_NAMES.filter((name) => phone || !MODULES[name].phoneOnly);

export const isModuleName = (value: string | null): value is ModuleName => !!value && value in MODULES;
