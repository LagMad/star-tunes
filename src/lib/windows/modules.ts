// The features that can live as panels in the full app, or as their own windows next to the mini player.

export type ModuleName = "browse" | "dropper" | "downloads" | "queue" | "settings";

export interface ModuleInfo {
  title: string;
  icon: string;
  /** Opening size of the pop-out window, in logical pixels. */
  width: number;
  height: number;
}

export const MODULES: Record<ModuleName, ModuleInfo> = {
  browse: { title: "BROWSE", icon: "folder_open", width: 780, height: 520 },
  dropper: { title: "LINK DROPPER", icon: "world", width: 380, height: 300 },
  downloads: { title: "DOWNLOADS", icon: "clock", width: 380, height: 260 },
  queue: { title: "QUEUE", icon: "audio_music_file", width: 380, height: 320 },
  settings: { title: "SETTINGS", icon: "tools", width: 400, height: 560 },
};

export const MODULE_NAMES = Object.keys(MODULES) as ModuleName[];

export const isModuleName = (value: string | null): value is ModuleName => !!value && value in MODULES;
