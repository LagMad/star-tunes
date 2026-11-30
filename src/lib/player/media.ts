/** A queue entry: a local file (`path`) or a YouTube video (`videoId`). */
export interface Track {
  title: string;
  path?: string;
  videoId?: string;
  /** A local file that has a picture track (mp4, webm). */
  video?: boolean;
  /** Path of a thumbnail image saved next to a local file. */
  thumb?: string;
}

/**
 * A song's display title from its file name. Older downloads were saved as "Title [videoId].mp3";
 * the ID is dropped here (only an exact 11-character tag, so a title like "Song [Live]" is left alone).
 */
export function titleFromFile(fileName: string): string {
  return fileName.replace(/\.[^.]+$/, "").replace(/ \[[\w-]{11}\]$/, "");
}

/**
 * A title without the artist it already names: songs are saved as "Artist - Title", and the artist has its own line.
 * "Sam Smith - Lay Me Down" by Sam Smith shows as "Lay Me Down" (so does "Lay Me Down - Sam Smith").
 */
export function withoutArtist(title: string, artist: string | null | undefined): string {
  if (!artist) return title;
  const a = artist.toLowerCase();
  const lower = title.toLowerCase();
  if (lower.startsWith(`${a} - `) && title.length > a.length + 3) return title.slice(a.length + 3);
  if (lower.endsWith(` - ${a}`) && title.length > a.length + 3) return title.slice(0, -(a.length + 3));
  return title;
}

const AUDIO_EXTS = new Set(["mp3", "flac", "ogg", "opus", "m4a", "aac", "wav", "weba"]);
const VIDEO_EXTS = new Set(["mp4", "webm", "m4v"]);

export function isAudio(ext: string): boolean {
  return AUDIO_EXTS.has(ext);
}

export function isVideo(ext: string): boolean {
  return VIDEO_EXTS.has(ext);
}

/** Anything the player can open. */
export function isMedia(ext: string): boolean {
  return isAudio(ext) || isVideo(ext);
}
