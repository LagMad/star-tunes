// How song lists look, and the A-Z sections of All Songs. Pure functions, no window needed.

/** What each song row shows. Picked from the VIEW button in Browse and All Songs; saved in the settings. */
export type ListView = "title" | "title-artist" | "picture" | "picture-artist" | "full";

export const LIST_VIEWS: { view: ListView; label: string }[] = [
  { view: "title", label: "TITLE ONLY" },
  { view: "title-artist", label: "TITLE + ARTIST" },
  { view: "picture", label: "PICTURE + TITLE" },
  { view: "picture-artist", label: "PICTURE + TITLE + ARTIST" },
  { view: "full", label: "PICTURE + TITLE + ARTIST + LENGTH" },
];

export const isListView = (value: unknown): value is ListView => LIST_VIEWS.some((v) => v.view === value);
export const showsPicture = (v: ListView) => v === "picture" || v === "picture-artist" || v === "full";
export const showsArtist = (v: ListView) => v === "title-artist" || v === "picture-artist" || v === "full";
export const showsLength = (v: ListView) => v === "full";

/** 245 -> "4:05". */
export const formatLength = (seconds: number) => `${Math.floor(seconds / 60)}:${String(Math.floor(seconds % 60)).padStart(2, "0")}`;

/** The section a title belongs to: its first letter A to Z (accents dropped, so "Élan" is under E), or "#" for anything else. */
export function sectionOf(title: string): string {
  const first = title.trim().normalize("NFD").replace(/[̀-ͯ]/g, "").charAt(0).toUpperCase();
  return first >= "A" && first <= "Z" ? first : "#";
}

/** Every section letter in the order the index shows them. */
export const SECTION_LETTERS = ["#", ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"];

/** Songs grouped by first letter, "#" first, each group sorted by title. Empty groups are left out. */
export function groupByLetter<T>(items: T[], titleOf: (item: T) => string): { letter: string; items: T[] }[] {
  const groups = new Map<string, T[]>(SECTION_LETTERS.map((l) => [l, []]));
  for (const item of items) groups.get(sectionOf(titleOf(item)))!.push(item);
  const byTitle = (a: T, b: T) => titleOf(a).localeCompare(titleOf(b), undefined, { sensitivity: "base", numeric: true });
  return SECTION_LETTERS.map((letter) => ({ letter, items: groups.get(letter)!.sort(byTitle) })).filter((g) => g.items.length > 0);
}
