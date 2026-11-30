import { invoke } from "@tauri-apps/api/core";
import { withoutArtist } from "./media";
import { player } from "./playback.svelte";

// What the song file says about itself (local files only), for the artist and album lines.
type Details = { title: string | null; artist: string | null; album: string | null; year: number | null; bitrate: number | null };

/**
 * The playing song's title, artist, album and source line, for the iPod screen and Now Playing. Call it while a
 * component is being set up: it reads the file's tags whenever the song changes, for as long as that component lives.
 */
export function nowInfo() {
  let details = $state<Details | null>(null);
  $effect(() => {
    const path = player.current?.path;
    details = null;
    if (!path) return;
    let live = true;
    invoke<Details>("song_details", { path })
      .then((d) => live && (details = d))
      .catch(() => {});
    return () => (live = false);
  });

  const artist = $derived(player.isYouTube ? player.channel : (details?.artist ?? null));
  // A title that already names the artist ("Song - Artist", or a download's "Artist - Song") drops it: it has its own line.
  const title = $derived(player.current ? withoutArtist(details?.title || player.current.title, artist) : null);
  const album = $derived([details?.album, details?.year].filter(Boolean).join(" · "));
  // "LOCAL FILE · MP3 · 320 KBPS": what kind of file it is, on the line that says where it comes from.
  const source = $derived.by(() => {
    const t = player.current;
    if (!t) return "NOTHING PLAYING";
    if (player.isYouTube) return "YOUTUBE";
    const ext = t.path?.slice(t.path.lastIndexOf(".") + 1).toUpperCase();
    return ["LOCAL FILE", ext, details?.bitrate ? `${details.bitrate} KBPS` : null].filter(Boolean).join(" · ");
  });

  return {
    get title() {
      return title;
    },
    get artist() {
      return artist;
    },
    get album() {
      return album;
    },
    get source() {
      return source;
    },
  };
}
