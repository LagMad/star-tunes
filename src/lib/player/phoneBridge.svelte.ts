// Phone only: lets the music keep playing in the background. The player's state goes to Android (a
// notification and a service that keeps the app alive), and the notification's, lock screen's and
// headset's buttons come back as player actions. See PlaybackService.kt.

import { Channel, invoke } from "@tauri-apps/api/core";
import { untrack } from "svelte";
import { isMobile } from "$lib/core/platform";
import { settings } from "$lib/core/settings.svelte";
import { colorOf } from "$lib/core/theme";
import { songInfo } from "$lib/library/songInfo.svelte";
import { player } from "./playback.svelte";

/** Everything the notification shows. `title` null means nothing is open: the notification goes away. */
interface NowPlaying {
  playing: boolean;
  title: string | null;
  artist: string | null;
  /** A picture file on the phone, or a web address (YouTube's thumbnail). */
  art: string | null;
  /** Seconds. */
  position: number;
  duration: number;
  /** The theme's title-bar color, "#rrggbb": the card's accent where the phone allows one. */
  color: string;
}

/** Everything but the position, which changes constantly and is added when sending. */
function nowPlaying(): Omit<NowPlaying, "position"> {
  const t = player.current;
  const info = t?.path ? songInfo.get(t.path) : undefined;
  if (t?.path && !info) songInfo.want(t.path); // its artist and cover, read once
  return {
    playing: player.playing,
    title: t?.title ?? null,
    artist: info?.artist ?? null,
    art: t?.videoId ? `https://i.ytimg.com/vi/${t.videoId}/hqdefault.jpg` : (t?.thumb ?? info?.art ?? null),
    duration: player.duration,
    color: colorOf(settings.data, "title"),
  };
}

/** Start the bridge. Returns a function that stops it. Does nothing on Windows. */
export function startPhoneBridge(): () => void {
  if (!isMobile) return () => {};

  const buttons = new Channel<{ action: string; position?: number }>();
  buttons.onmessage = ({ action, position }) => {
    if (action === "play" && !player.playing) player.toggle();
    else if (action === "pause" && player.playing) player.toggle();
    else if (action === "next") player.next();
    else if (action === "previous") player.prev();
    else if (action === "seek" && position !== undefined) player.seek(position); // dragged the notification's progress bar
  };
  void invoke("set_playback_handler", { onEvent: buttons }).catch((e) => console.error(e));

  // Nothing is shown until something has played, so opening the app never starts the service by itself.
  let started = false;
  // Where the song was when Android was last told, and when: Android moves the progress bar on by itself,
  // so it only needs telling again when the song jumps (a seek), not every second.
  let sentAt = 0;
  let sentPosition = 0;

  function send(shown: Omit<NowPlaying, "position">) {
    const state: NowPlaying = { ...shown, position: player.time };
    if (!started) {
      if (!state.playing) return;
      started = true;
      void invoke("request_notifications").catch((e) => console.error(e));
    }
    sentAt = performance.now();
    sentPosition = state.position;
    void invoke("playback_state", { state }).catch((e) => console.error(e));
  }

  return $effect.root(() => {
    // Song, play/pause, length, artist, cover or color changed.
    $effect(() => {
      const shown = nowPlaying(); // reads every field, so any change re-sends
      untrack(() => send(shown));
    });
    // The position jumped (a seek or a restart) more than playing on would explain.
    $effect(() => {
      const time = player.time;
      untrack(() => {
        if (!started) return;
        const expected = sentPosition + (player.playing ? (performance.now() - sentAt) / 1000 : 0);
        if (Math.abs(time - expected) > 2) send(nowPlaying());
      });
    });
  });
}
