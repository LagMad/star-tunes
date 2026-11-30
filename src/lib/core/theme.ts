// The user's choices (colors, background, startup behaviour) and how colors become CSS variables.
// Pure functions, no window needed.

import { isListView, type ListView } from "$lib/library/listView";

export type StartMode = "last" | "full" | "mini";

/** The colors that can be changed. Each is the CSS variable `--<key>` (see :root in app.css). */
export type ColorKey = "space" | "panel" | "panel-2" | "edge-light" | "edge-dark" | "title" | "text" | "dim" | "cyan" | "magenta" | "lime" | "yellow";

/** What each color is used for, in the order the Settings window lists them. `fallback` must match :root in app.css. */
export const PALETTE: { key: ColorKey; label: string; hint: string; fallback: string }[] = [
  { key: "space", label: "BACKGROUND", hint: "behind everything", fallback: "#07071a" },
  { key: "panel", label: "WINDOW", hint: "panels and buttons", fallback: "#14143a" },
  { key: "panel-2", label: "WELL", hint: "lists and screens", fallback: "#0c0c28" },
  { key: "title", label: "TITLE BARS", hint: "primary", fallback: "#6a1bff" },
  { key: "cyan", label: "ACCENT", hint: "titles, hover, active", fallback: "#00e5ff" },
  { key: "magenta", label: "ACCENT 2", hint: "labels and errors", fallback: "#ff3df2" },
  { key: "lime", label: "ON STATE", hint: "shuffle, repeat, checked", fallback: "#b6ff3d" },
  { key: "yellow", label: "WARNING", hint: "warnings", fallback: "#ffe14d" },
  { key: "text", label: "TEXT", hint: "normal text", fallback: "#cfd8ff" },
  { key: "dim", label: "DIM TEXT", hint: "secondary text", fallback: "#6c74a8" },
  { key: "edge-light", label: "BEVEL LIGHT", hint: "raised edge", fallback: "#7b7bff" },
  { key: "edge-dark", label: "BEVEL DARK", hint: "shadow edge", fallback: "#05051a" },
];

export interface SettingsData {
  /** Only the colors the user changed; anything missing uses the default. */
  colors: Partial<Record<ColorKey, string>>;
  /** Path of the background picture, or null for none. */
  background: string | null;
  /** How much the picture is darkened, 0 to 0.9, so text stays readable. */
  dim: number;
  stars: boolean;
  startMode: StartMode;
  /** Closing the window hides it to the tray instead of quitting. */
  runInBackground: boolean;
  openOnStartup: boolean;
  /** What song rows in Browse, All Songs and Playlists show. */
  listView: ListView;
  /** Width of Browse's preview pane, in pixels (dragged by its edge). */
  previewWidth: number;
}

/** The narrowest the Browse preview can be dragged. */
export const PREVIEW_MIN = 150;

export const defaultSettings = (): SettingsData => ({
  colors: {},
  background: null,
  dim: 0.35,
  stars: true,
  startMode: "last",
  runInBackground: false,
  openOnStartup: false,
  listView: "full",
  previewWidth: 190,
});

const HEX = /^#[0-9a-f]{6}$/i;
export const isHex = (value: unknown): value is string => typeof value === "string" && HEX.test(value);

/** Accepts anything read from the saved session; unknown or damaged fields fall back to the defaults. */
export function normalizeSettings(value: unknown): SettingsData {
  const out = defaultSettings();
  const v = value as Partial<SettingsData> | null;
  if (!v || typeof v !== "object") return out;
  if (v.colors && typeof v.colors === "object") {
    for (const { key } of PALETTE) if (isHex(v.colors[key])) out.colors[key] = v.colors[key];
  }
  if (typeof v.background === "string" && v.background) out.background = v.background;
  if (typeof v.dim === "number" && v.dim >= 0 && v.dim <= 0.9) out.dim = v.dim;
  if (typeof v.stars === "boolean") out.stars = v.stars;
  if (v.startMode === "last" || v.startMode === "full" || v.startMode === "mini") out.startMode = v.startMode;
  if (typeof v.runInBackground === "boolean") out.runInBackground = v.runInBackground;
  if (typeof v.openOnStartup === "boolean") out.openOnStartup = v.openOnStartup;
  if (isListView(v.listView)) out.listView = v.listView;
  if (typeof v.previewWidth === "number" && v.previewWidth >= PREVIEW_MIN && v.previewWidth <= 2000) out.previewWidth = Math.round(v.previewWidth);
  return out;
}

/** "#rrggbb" and an opacity as a CSS color. */
function withAlpha(hex: string, alpha: number): string {
  const n = parseInt(hex.slice(1), 16);
  return `rgba(${(n >> 16) & 255}, ${(n >> 8) & 255}, ${n & 255}, ${alpha})`;
}

/** The current value of every color, with the user's changes on top of the defaults. */
export function colorOf(settings: SettingsData, key: ColorKey): string {
  return settings.colors[key] ?? PALETTE.find((p) => p.key === key)!.fallback;
}

/** Every CSS variable the theme sets on the page. The see-through versions follow their solid colors. */
export function themeVars(settings: SettingsData): Record<string, string> {
  const vars: Record<string, string> = {};
  for (const { key } of PALETTE) vars[`--${key}`] = colorOf(settings, key);
  vars["--panel-glass"] = withAlpha(colorOf(settings, "panel"), 0.5);
  vars["--panel-2-glass"] = withAlpha(colorOf(settings, "panel-2"), 0.38);
  return vars;
}

/** Put the theme on the page. Call from every window: each one is its own web page. */
export function applyTheme(settings: SettingsData) {
  const style = document.documentElement.style;
  for (const [name, value] of Object.entries(themeVars(settings))) style.setProperty(name, value);
}
