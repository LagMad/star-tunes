// Phone only: lets the music keep playing in the background. The player's state goes to Android (a
// notification and a service that keeps the app alive), and the notification's, lock screen's and
// headset's buttons come back as player actions. See PlaybackService.kt.

import { Channel, invoke } from "@tauri-apps/api/core";
import { isMobile } from "$lib/core/platform";
import { player } from "./playback.svelte";

/** Start the bridge. Returns a function that stops it. Does nothing on Windows. */
export function startPhoneBridge(): () => void {
  if (!isMobile) return () => {};

  const buttons = new Channel<{ action: string }>();
  buttons.onmessage = ({ action }) => {
    if (action === "play" && !player.playing) player.toggle();
    else if (action === "pause" && player.playing) player.toggle();
    else if (action === "next") player.next();
    else if (action === "previous") player.prev();
  };
  void invoke("set_playback_handler", { onEvent: buttons }).catch((e) => console.error(e));

  // Nothing is shown until something has played, so opening the app never starts the service by itself.
  let started = false;
  return $effect.root(() => {
    $effect(() => {
      const playing = player.playing;
      const title = player.current?.title ?? null;
      if (!started) {
        if (!playing) return;
        started = true;
        void invoke("request_notifications").catch((e) => console.error(e));
      }
      void invoke("playback_state", { playing, title }).catch((e) => console.error(e));
    });
  });
}
