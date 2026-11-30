// What the main window does when a panel asks for something (see `Commands` in hub.svelte.ts).

import { downloads } from "$lib/library/downloads.svelte";
import { handlers } from "./hub.svelte";
import { player } from "$lib/player/playback.svelte";
import { playlists } from "$lib/library/playlistStore.svelte";
import { session } from "./session.svelte";
import { settings } from "./settings.svelte";
import type { Action } from "$lib/player/shortcuts";

/** Carry out a keyboard shortcut. */
function doAction(action: Action) {
  switch (action) {
    case "toggle":
      return player.toggle();
    case "next":
      return player.next();
    case "prev":
      return player.prev();
    case "seekBack":
      return player.seekBy(-5);
    case "seekFwd":
      return player.seekBy(5);
    case "volUp":
      return player.nudgeVolume(0.05);
    case "volDown":
      return player.nudgeVolume(-0.05);
    case "mute":
      return player.toggleMute();
    case "shuffle":
      return player.toggleShuffle();
    case "repeat":
      return player.cycleRepeat();
  }
}

/** Register the player-related requests. The dock registers its own (`dock`) separately. */
export function registerHostCommands() {
  handlers.play = (tracks, index) => player.play(tracks, index);
  handlers.enqueue = (tracks, startNow) => player.enqueue(tracks, startNow);
  handlers.playAt = (index) => player.playAt(index);
  handlers.removeFromQueue = (index) => player.removeAt(index);
  handlers.clearQueue = () => player.clear();
  handlers.moveInQueue = (from, to) => player.move(from, to);
  handlers.renamePath = (oldPath, newPath) => {
    player.renamePath(oldPath, newPath);
    playlists.renamePath(oldPath, newPath);
  };
  handlers.removePaths = (paths) => {
    player.removePaths(paths);
    playlists.removePaths(paths);
  };
  handlers.queueDownloads = (items, kind, folder) => downloads.add(items, kind, folder);
  handlers.clearFinished = () => downloads.clearFinished();
  handlers.cancelJob = (id) => downloads.cancel(id);
  handlers.retitleJob = async (id, title, artist) => {
    const { from, to } = await downloads.retitle(id, title, artist);
    player.renamePath(from, to);
    playlists.renamePath(from, to);
  };
  handlers.updateYtdlp = () => downloads.updateYtdlp();
  handlers.setFolder = (path) => {
    session.folder = path;
  };
  handlers.shortcut = doAction;
  handlers.setSettings = (patch) => settings.update(patch);
  handlers.createPlaylist = (name, tracks) => playlists.create(name, tracks);
  handlers.renamePlaylist = (id, name) => playlists.rename(id, name);
  handlers.deletePlaylist = (id) => playlists.remove(id);
  handlers.addToPlaylist = (id, tracks) => playlists.add(id, tracks);
  handlers.removeFromPlaylist = (id, index) => playlists.removeAt(id, index);
  handlers.moveInPlaylist = (id, from, to) => playlists.move(id, from, to);
}
