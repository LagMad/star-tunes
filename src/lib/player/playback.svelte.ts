import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { isMobile } from "$lib/core/platform";
import { titleFromFile, type Track } from "./media";
import { YouTubeEngine, YT_ENDED, YT_PAUSED, YT_PLAYING } from "./youtube";

export type Repeat = "off" | "all" | "one";
/** What the picture area shows: the still picture, the video, or a spinning vinyl record. */
export type View = "picture" | "video" | "vinyl";

/** The part of the player that is remembered between launches. */
export interface SavedPlayer {
  queue: Track[];
  index: number;
  volume: number;
  showVideo: boolean;
  shuffle: boolean;
  repeat: Repeat;
}

const YT_ERRORS: Record<number, string> = {
  2: "That link has an invalid video ID.",
  5: "YouTube couldn't play this video in the player.",
  100: "That video was removed or is private.",
  101: "The owner doesn't allow playing this video outside YouTube.",
  150: "The owner doesn't allow playing this video outside YouTube.",
  153: "YouTube refused to load the player (error 153).",
};

const norm = (p: string) => p.toLowerCase();
/** True if `path` is `root` itself or something inside it (a folder's contents). */
const isSameOrUnder = (path: string, root: string) => norm(path) === norm(root) || norm(path).startsWith(norm(root) + "\\");
const HISTORY_LIMIT = 200;
const QUEUE_SAVE_LIMIT = 500;

class Player {
  queue = $state<Track[]>([]);
  index = $state(-1);
  playing = $state(false);
  loading = $state(false);
  time = $state(0);
  duration = $state(0);
  volume = $state(0.7);
  error = $state("");
  /** For YouTube tracks: show the video, or keep it hidden and just listen. */
  showVideo = $state(true);
  shuffle = $state(false);
  repeat = $state<Repeat>("off");
  /** Show the song's picture as a spinning vinyl record that can be scrubbed by hand (offline songs only). */
  vinyl = $state(false);
  /**
   * Phone only: the spot on the iPod screen where the video should appear. The video itself never moves
   * (moving the YouTube frame restarts it); Player lays it over this spot instead.
   */
  videoSlot = $state<HTMLElement | null>(null);
  /** The whole-screen spot the video moves to while it is shown full screen (see VideoFullscreen). */
  fullSlot = $state<HTMLElement | null>(null);
  /** The video is shown full screen (MainWindow shows VideoFullscreen while this is on). */
  fullVideo = $state(false);

  /** Show the video full screen. It takes a history entry, so the phone's Back button (or Esc) closes it. */
  openFullVideo() {
    if (this.fullVideo) return;
    history.pushState({ fullVideo: true }, "");
    this.fullVideo = true;
  }
  /** The YouTube channel of the song playing, when it is a YouTube video. */
  channel = $state<string | null>(null);

  // A <video> element plays audio files too, so one element serves every local file.
  #audio: HTMLVideoElement | null = null;
  #host: HTMLElement | null = null;
  #ytWrap: HTMLElement | null = null;
  #yt: YouTubeEngine | null = null;
  /**
   * Phone only. Android pauses anything that has a picture the moment the app is hidden (screen off, another
   * app in front), even a video file played only for its sound, and lets only files with no picture carry on.
   * So on a phone a video file's sound track is copied once into a file of its own (`audio_only`), this
   * element plays that copy, and the <video> element only shows the picture, muted and kept in step. Leaving
   * the app then pauses just the silent picture: the music never stops.
   */
  #bg: HTMLAudioElement | null = null;
  #split = false;
  #poll: ReturnType<typeof setInterval> | null = null;

  /** False until the current track has actually been handed to a player (true after a restore). */
  #loaded = false;
  /** Shuffle bookkeeping: songs already played this round, and where we've been (for Previous). */
  #played = new Set<number>();
  #history: number[] = [];
  #premute = 0.7;

  // The spectrum needs the browser to let us read the audio, which only works if the file
  // is served with permission (CORS). "unknown" until the first file proves it either way.
  #cors: "unknown" | "ok" | "blocked" = "unknown";
  #retryingPlain = false;
  #ctx: AudioContext | null = null;
  #analyser: AnalyserNode | null = null;
  #bins = new Uint8Array(0);

  get current(): Track | null {
    return this.queue[this.index] ?? null;
  }

  get isYouTube(): boolean {
    return !!this.current?.videoId;
  }

  /** Whether the song has a picture track to show: any YouTube video, or a local video file. */
  get hasVideo(): boolean {
    return this.isYouTube || !!this.current?.video;
  }

  /** What the picture area shows right now. */
  get view(): View {
    if (this.vinyl && this.canVinyl) return "vinyl";
    return this.hasVideo && this.showVideo ? "video" : "picture";
  }

  /** Whether the video area should be open. */
  get videoVisible(): boolean {
    return this.view === "video";
  }

  /** The song's still picture (shown on its own, and on the vinyl's label). */
  get thumbnailUrl(): string | null {
    const t = this.current;
    if (!t) return null;
    if (t.videoId) return `https://i.ytimg.com/vi/${t.videoId}/mqdefault.jpg`;
    return t.thumb ? convertFileSrc(t.thumb) : null;
  }

  /** The vinyl needs a song that is a file on this computer: scrubbing a stream would stutter and buffer. */
  get canVinyl(): boolean {
    return !!this.current?.path;
  }

  /** The views that can be switched between for this song, in the order they come round. */
  viewChoices(allowVideo = true): View[] {
    const order: View[] = ["picture"];
    if (allowVideo && this.hasVideo) order.push("video");
    if (this.canVinyl) order.push("vinyl");
    return order;
  }

  /**
   * Go to the next view: picture, then video (when there is one), then vinyl (offline songs), then round again.
   * The mini player passes `allowVideo = false`: its video can't be shown there, so it only swaps picture and vinyl
   * and leaves the full window's video setting alone.
   */
  cycleView(allowVideo = true) {
    const order = this.viewChoices(allowVideo);
    const here = allowVideo ? this.view : this.view === "vinyl" ? "vinyl" : "picture";
    const next = order[(Math.max(order.indexOf(here), 0) + 1) % order.length];
    this.vinyl = next === "vinyl";
    if (next !== "vinyl" && allowVideo && this.hasVideo) this.showVideo = next === "video";
  }

  /** The spectrum is only available for local files (YouTube's player doesn't let us listen in). */
  get canVisualize(): boolean {
    return !this.isYouTube && this.#cors !== "blocked";
  }

  get audio(): HTMLVideoElement {
    if (!this.#audio) {
      const a = document.createElement("video");
      a.playsInline = true;
      a.hidden = true;
      a.style.cssText = "width:100%;height:100%;background:#000;object-fit:contain";
      a.volume = this.volume;
      // Ignore events from the local element while a YouTube track is the current one, or while it only
      // shows the picture of a video whose sound comes from the sound-only element (see `#bg`).
      const mine = () => !this.isYouTube && !this.#split;
      a.addEventListener("timeupdate", () => mine() && (this.time = a.currentTime));
      a.addEventListener("durationchange", () => !this.isYouTube && (this.duration = Number.isFinite(a.duration) ? a.duration : 0));
      a.addEventListener("play", () => {
        if (!mine()) return;
        this.playing = true;
        void this.#ctx?.resume();
      });
      a.addEventListener("pause", () => mine() && (this.playing = false));
      a.addEventListener("ended", () => mine() && this.#onEnded());
      // Hidden: the silent picture stops (Android would stop it anyway). Back on screen: it catches up with the sound.
      document.addEventListener("visibilitychange", () => this.#syncPicture());
      a.addEventListener("loadeddata", () => {
        if (this.isYouTube) return;
        if (a.crossOrigin) this.#cors = "ok";
        else if (this.#retryingPlain) this.#cors = "blocked"; // loads fine, but only without CORS
        this.#retryingPlain = false;
      });
      a.addEventListener("playing", () => !this.isYouTube && this.#buildGraph());
      a.addEventListener("error", () => {
        if (this.isYouTube) return;
        // A failure may just mean CORS isn't available: retry once without it (no spectrum then).
        if (a.crossOrigin && this.#cors === "unknown") {
          this.#retryingPlain = true;
          a.removeAttribute("crossorigin");
          a.src = a.src;
          void a.play().catch(() => {});
          return;
        }
        if (this.#retryingPlain) {
          this.#retryingPlain = false; // it really is broken; allow CORS again for the next file
          a.crossOrigin = "anonymous";
        }
        this.error = `Can't play ${this.current?.title ?? "this file"}`;
      });
      this.#audio = a;
    }
    return this.#audio;
  }

  /** The sound-only element that plays a video file's sound on a phone (see `#bg`). */
  get #sound(): HTMLAudioElement {
    if (!this.#bg) {
      const b = new Audio();
      b.addEventListener("timeupdate", () => {
        if (!this.#split) return;
        this.time = b.currentTime;
        this.#syncPicture();
      });
      b.addEventListener("play", () => {
        if (!this.#split) return;
        this.playing = true;
        void this.#ctx?.resume();
        this.#syncPicture();
      });
      b.addEventListener("pause", () => {
        if (!this.#split) return;
        this.playing = false;
        this.#syncPicture();
      });
      b.addEventListener("playing", () => this.#connectSound());
      b.addEventListener("ended", () => this.#split && this.#onEnded());
      b.addEventListener("error", () => this.#split && (this.error = `Can't play ${this.current?.title ?? "this file"}`));
      this.#bg = b;
    }
    return this.#bg;
  }

  /** The element whose sound is heard, and whose clock counts, for the local song. */
  get #local(): HTMLMediaElement {
    return this.#split ? this.#sound : this.audio;
  }

  /**
   * Keep the silent picture with the sound: playing while the sound plays and the app is on screen (Android
   * pauses it when hidden anyway), and moved back in line whenever the two drift apart.
   */
  #syncPicture() {
    if (!this.#split) return;
    const sound = this.#sound;
    const picture = this.audio;
    if (sound.paused || document.visibilityState === "hidden") {
      if (!picture.paused) picture.pause();
      return;
    }
    if (Math.abs(picture.currentTime - sound.currentTime) > 0.3) picture.currentTime = sound.currentTime;
    if (picture.paused) void picture.play().catch(() => {});
  }

  /**
   * Phone only: once the video's sound-only copy is ready, hand the sound over to it. The copy starts at the
   * video's spot, and only once it is really playing does the video go quiet, so there is no gap to hear.
   */
  #startSplit(copy: string, videoPath: string) {
    if (this.#split || this.current?.path !== videoPath) return;
    const sound = this.#sound;
    const picture = this.audio;
    const url = convertFileSrc(copy);
    // With CORS the spectrum can listen to it, as for the video itself. Should the copy fail to load that way, the
    // sound never moves over and the video just carries on as it is.
    if (this.#soundSource || this.#cors !== "blocked") sound.crossOrigin = "anonymous";
    else sound.removeAttribute("crossorigin");
    sound.src = url;
    sound.volume = this.volume;
    sound.addEventListener(
      "canplay",
      () => {
        // A different song may have started meanwhile.
        if (this.#split || this.current?.path !== videoPath || sound.src !== url) return;
        sound.currentTime = picture.currentTime;
        if (picture.paused) {
          this.#split = true;
          picture.muted = true;
          return;
        }
        sound.addEventListener(
          "playing",
          () => {
            if (this.current?.path !== videoPath || sound.src !== url) return;
            this.#split = true;
            picture.muted = true;
            this.#syncPicture();
          },
          { once: true },
        );
        void sound.play().catch(() => {});
      },
      { once: true },
    );
  }

  /** Back to one element for everything: the sound-only one lets go of its song. */
  #endSplit() {
    if (!this.#split) return;
    this.#split = false;
    const sound = this.#sound;
    sound.pause();
    sound.removeAttribute("src");
    sound.load();
    this.audio.muted = false;
  }

  /** The Player window gives us the element the YouTube iframe lives in. */
  attachVideoHost(el: HTMLElement) {
    this.#host = el;
    // Two stacked layers share the picture area; only the active source's layer is shown.
    this.#ytWrap = document.createElement("div");
    this.#ytWrap.style.cssText = "width:100%;height:100%";
    this.#ytWrap.hidden = true;
    el.append(this.#ytWrap, this.audio);
  }

  get #youtube(): YouTubeEngine {
    if (!this.#yt) {
      if (!this.#ytWrap) throw new Error("The video area isn't ready yet.");
      this.#yt = new YouTubeEngine(this.#ytWrap, {
        onState: (state) => {
          if (!this.isYouTube) return;
          this.loading = false;
          if (state === YT_PLAYING) this.playing = true;
          else if (state === YT_PAUSED) this.playing = false;
          else if (state === YT_ENDED) this.#onEnded();
        },
        onError: (code) => {
          this.loading = false;
          this.playing = false;
          this.error = YT_ERRORS[code] ?? `YouTube error ${code}.`;
        },
      });
    }
    return this.#yt;
  }

  // ---- Audio analysis (spectrum) ----

  #buildGraph() {
    if (this.#ctx || !this.audio.crossOrigin) return;
    try {
      const ctx = new AudioContext();
      const source = ctx.createMediaElementSource(this.audio);
      const analyser = ctx.createAnalyser();
      analyser.fftSize = 128;
      analyser.smoothingTimeConstant = 0.7;
      source.connect(analyser);
      analyser.connect(ctx.destination);
      void ctx.resume();
      this.#ctx = ctx;
      this.#analyser = analyser;
      this.#bins = new Uint8Array(analyser.frequencyBinCount);
      this.#connectSound(); // a video's sound-only copy may already be playing
    } catch {
      // The spectrum is a bonus; playback must never depend on it.
    }
  }

  #soundSource: MediaElementAudioSourceNode | null = null;
  /** Phone only: the sound-only element (see `#bg`) feeds the spectrum too, so a video's bars move. */
  #connectSound() {
    const b = this.#bg;
    if (this.#soundSource || !this.#ctx || !this.#analyser || !b?.crossOrigin) return;
    try {
      // From now on its sound goes through the audio graph, like the main element's (an element can only join once).
      this.#soundSource = this.#ctx.createMediaElementSource(b);
      this.#soundSource.connect(this.#analyser);
    } catch {
      // No bars for it then; the sound itself is unaffected.
    }
  }

  /** Current frequency levels (0-255), or null when there is nothing to analyze. */
  readSpectrum(): Uint8Array | null {
    if (!this.#analyser || this.isYouTube) return null;
    this.#analyser.getByteFrequencyData(this.#bins);
    return this.#bins;
  }

  // ---- Queue ----

  play(tracks: Track[], index: number) {
    this.queue = tracks;
    this.#history = [];
    this.#played.clear();
    this.#load(index, false);
  }

  /** Add songs to the end of the queue. They start playing now if asked, or if nothing has played yet. */
  enqueue(tracks: Track[], startNow = false) {
    if (tracks.length === 0) return;
    const first = this.queue.length;
    this.queue.push(...tracks);
    if (startNow || this.index === -1) this.#load(first);
  }

  playAt(index: number) {
    this.#load(index);
  }

  /** A file or folder was renamed: keep matching queue entries pointing at it. */
  renamePath(oldPath: string, newPath: string) {
    const swap = (p: string) => newPath + p.slice(oldPath.length);
    const playingNow = this.current?.path && isSameOrUnder(this.current.path, oldPath);
    for (const t of this.queue) {
      if (t.path && isSameOrUnder(t.path, oldPath)) {
        const wasFile = norm(t.path) === norm(oldPath);
        t.path = swap(t.path);
        // The song itself was renamed (Fix name, Edit details, Rename): its name in the queue follows.
        if (wasFile) t.title = titleFromFile(t.path.slice(Math.max(t.path.lastIndexOf("/"), t.path.lastIndexOf("\\")) + 1));
        // A song's thumbnail is renamed along with it (see rename_path in Rust).
        if (t.thumb) t.thumb = wasFile ? newPath.replace(/\.[^.\\]+$/, "") + ".jpg" : isSameOrUnder(t.thumb, oldPath) ? swap(t.thumb) : t.thumb;
      }
    }
    // The playing file's old address no longer works for seeking, so reopen it at the same spot.
    if (playingNow && this.#loaded && this.current?.path) {
      const at = this.audio.currentTime;
      const wasPlaying = !this.audio.paused;
      this.audio.addEventListener(
        "loadedmetadata",
        () => {
          this.audio.currentTime = at;
          if (wasPlaying) void this.audio.play().catch(() => {});
        },
        { once: true },
      );
      this.audio.src = convertFileSrc(this.current.path);
      if (this.#split) {
        // The video's sound comes back from the video until the renamed file's sound-only copy is ready.
        const videoPath = this.current.path;
        this.#endSplit();
        void invoke<string>("audio_only", { path: videoPath })
          .then((copy) => this.#startSplit(copy, videoPath))
          .catch(() => {});
      }
    }
  }

  /** Files or folders were deleted: drop them from the queue (and stop if one was playing). */
  removePaths(paths: string[]) {
    let newIndex = -1;
    const kept: Track[] = [];
    this.queue.forEach((t, i) => {
      if (t.path && paths.some((p) => isSameOrUnder(t.path!, p))) return;
      if (i === this.index) newIndex = kept.length;
      kept.push(t);
    });
    if (kept.length === this.queue.length) return;
    const lostCurrent = this.index >= 0 && newIndex === -1;
    this.queue = kept;
    this.index = newIndex;
    this.#history = [];
    this.#played.clear();
    if (lostCurrent) this.#stopAll();
  }

  /** Take one song out of the queue. Removing the playing song stops playback. */
  removeAt(index: number) {
    if (index < 0 || index >= this.queue.length) return;
    this.queue.splice(index, 1);
    this.#remap((i) => (i === index ? null : i > index ? i - 1 : i));
  }

  /** Empty the queue and stop. */
  clear() {
    if (this.queue.length === 0) return;
    this.queue = [];
    this.index = -1;
    this.#history = [];
    this.#played.clear();
    this.#stopAll();
  }

  /** Move a song to a new place in the queue. The playing song keeps playing, wherever it ends up. */
  move(from: number, to: number) {
    const n = this.queue.length;
    if (from === to || from < 0 || to < 0 || from >= n || to >= n) return;
    const [track] = this.queue.splice(from, 1);
    this.queue.splice(to, 0, track);
    this.#remap((i) => (i === from ? to : from < to ? (i > from && i <= to ? i - 1 : i) : i >= to && i < from ? i + 1 : i));
  }

  /**
   * After songs were removed or moved, point the current song and the shuffle bookkeeping at the
   * same songs as before. `map` says where each old position went (null = it was removed).
   */
  #remap(map: (old: number) => number | null) {
    const keep = (list: number[]) => list.map(map).filter((i): i is number => i !== null);
    this.#history = keep(this.#history);
    this.#played = new Set(keep([...this.#played]));
    if (this.index >= 0) {
      const moved = map(this.index);
      this.index = moved ?? -1;
      if (moved === null) this.#stopAll(); // the playing song was removed
    }
  }

  // ---- Loading and transport ----

  #load(index: number, record = true) {
    const track = this.queue[index];
    if (!track) return;
    if (record && this.index >= 0 && index !== this.index) {
      this.#history.push(this.index);
      if (this.#history.length > HISTORY_LIMIT) this.#history.shift();
    }
    this.#played.add(index);
    this.index = index;
    this.#loaded = true;
    this.error = "";
    this.channel = null;
    this.time = 0;
    this.duration = 0;

    if (this.#ytWrap) this.#ytWrap.hidden = !track.videoId;
    this.audio.hidden = !track.video;
    this.#endSplit();

    if (track.videoId) {
      const id = track.videoId;
      this.audio.pause();
      this.loading = true;
      this.#startPolling();
      this.#youtube.setVolume(this.volume);
      this.#youtube
        .load(id, () => this.current?.videoId === id)
        .catch((e: unknown) => {
          this.loading = false;
          this.error = e instanceof Error ? e.message : String(e);
        });
    } else if (track.path) {
      this.#stopYouTube();
      if (this.#cors !== "blocked") this.audio.crossOrigin = "anonymous";
      // For local video, the thumbnail is the poster frame shown before playback starts.
      this.audio.poster = track.video && track.thumb ? convertFileSrc(track.thumb) : "";
      this.audio.src = convertFileSrc(track.path);
      this.#playLocal();
      if (isMobile && track.video) {
        // Starts as a normal video; the sound moves to its sound-only copy as soon as that is ready (see `#bg`).
        const videoPath = track.path;
        void invoke<string>("audio_only", { path: videoPath })
          .then((copy) => this.#startSplit(copy, videoPath))
          .catch((e: unknown) => console.warn("No background sound for this video:", e));
      }
    }
  }

  /** Start the local file. Browsers can refuse to start sound nobody clicked for; say so instead of staying silent. */
  #playLocal() {
    this.#local.play().catch((e: unknown) => {
      if (e instanceof DOMException && e.name === "NotAllowedError") this.error = "Press play to start.";
    });
    this.#syncPicture();
  }

  #startPolling() {
    if (this.#poll) return;
    this.#poll = setInterval(() => {
      const snap = this.#yt?.snapshot();
      const track = this.current;
      if (!snap || !track?.videoId) return;
      this.time = snap.time;
      this.duration = snap.duration;
      if (snap.title && track.title !== snap.title) track.title = snap.title;
      this.channel = snap.author || null;
    }, 250);
  }

  #stopYouTube() {
    if (this.#poll) clearInterval(this.#poll);
    this.#poll = null;
    this.loading = false;
    this.#yt?.stop();
  }

  /** Stop everything and forget the loaded media (used when the playing file is deleted). */
  #stopAll() {
    this.#endSplit();
    this.audio.pause();
    this.audio.removeAttribute("src");
    this.audio.load();
    this.#stopYouTube();
    this.playing = false;
    this.time = 0;
    this.duration = 0;
    this.#loaded = false;
  }

  toggle() {
    if (!this.current) return;
    if (!this.#loaded) {
      this.#load(this.index); // restored from last time, nothing is open yet
      return;
    }
    if (this.isYouTube) {
      if (this.playing) this.#yt?.pause();
      else this.#yt?.play();
    } else if (this.#local.paused) {
      this.#playLocal();
    } else {
      this.#local.pause();
    }
  }

  /** Pick the next song by the shuffle/repeat rules and start it. Returns false at the end of the queue. */
  #advance(): boolean {
    const n = this.queue.length;
    if (n === 0) return false;
    let next = -1;
    if (this.shuffle) {
      const all = Array.from({ length: n }, (_, i) => i);
      let pool = all.filter((i) => i !== this.index && !this.#played.has(i));
      if (pool.length === 0 && this.repeat === "all") {
        this.#played.clear();
        pool = n === 1 ? [0] : all.filter((i) => i !== this.index);
      }
      if (pool.length > 0) next = pool[Math.floor(Math.random() * pool.length)];
    } else if (this.index + 1 < n) {
      next = this.index + 1;
    } else if (this.repeat === "all") {
      next = 0;
    }
    if (next === -1) return false;
    this.#load(next);
    return true;
  }

  next() {
    this.#advance();
  }

  /** A song finished by itself. */
  #onEnded() {
    if (this.repeat === "one") {
      this.seek(0);
      if (this.isYouTube) this.#yt?.play();
      else this.#playLocal();
      return;
    }
    if (!this.#advance()) this.playing = false;
  }

  prev() {
    // Past the first few seconds, Previous restarts the song, like most players.
    if (this.time > 3 || this.queue.length === 0) return this.seek(0);
    if (this.shuffle) {
      const back = this.#history.pop();
      if (back === undefined) return this.seek(0);
      return this.#load(back, false);
    }
    if (this.index > 0) this.#load(this.index - 1, false);
    else if (this.repeat === "all") this.#load(this.queue.length - 1, false);
    else this.seek(0);
  }

  /** Jump to `seconds`. `final` is false while the seek bar is still being dragged (YouTube then skips buffering). */
  seek(seconds: number, final = true) {
    if (!this.current) return;
    this.time = seconds;
    if (this.isYouTube) this.#yt?.seek(seconds, final);
    else {
      this.#local.currentTime = seconds;
      if (this.#split) this.audio.currentTime = seconds; // the picture too, even while paused
    }
  }

  seekBy(delta: number) {
    this.seek(Math.min(Math.max(this.time + delta, 0), this.duration || Infinity));
  }

  setVolume(v: number) {
    this.volume = Math.min(Math.max(v, 0), 1);
    this.audio.volume = this.volume;
    if (this.#bg) this.#bg.volume = this.volume;
    this.#yt?.setVolume(this.volume);
  }

  nudgeVolume(delta: number) {
    this.setVolume(Math.round((this.volume + delta) * 100) / 100);
  }

  toggleMute() {
    if (this.volume > 0) {
      this.#premute = this.volume;
      this.setVolume(0);
    } else {
      this.setVolume(this.#premute || 0.7);
    }
  }

  toggleShuffle() {
    this.shuffle = !this.shuffle;
    this.#played.clear();
    if (this.index >= 0) this.#played.add(this.index);
  }

  cycleRepeat() {
    this.repeat = this.repeat === "off" ? "all" : this.repeat === "all" ? "one" : "off";
  }

  // ---- Remembering the session ----

  snapshot(): SavedPlayer {
    return {
      queue: $state.snapshot(this.queue).slice(0, QUEUE_SAVE_LIMIT),
      index: this.index,
      volume: this.volume,
      showVideo: this.showVideo,
      shuffle: this.shuffle,
      repeat: this.repeat,
    };
  }

  /** Bring back the queue from last time. Nothing is loaded until you press play. */
  restore(saved: Partial<SavedPlayer>) {
    const tracks = (saved.queue ?? []).filter(
      (t): t is Track => !!t && typeof t.title === "string" && (typeof t.path === "string" || typeof t.videoId === "string"),
    );
    this.queue = tracks;
    this.index = typeof saved.index === "number" && saved.index >= 0 && saved.index < tracks.length ? saved.index : -1;
    if (typeof saved.volume === "number") this.setVolume(saved.volume);
    if (typeof saved.showVideo === "boolean") this.showVideo = saved.showVideo;
    if (typeof saved.shuffle === "boolean") this.shuffle = saved.shuffle;
    if (saved.repeat === "off" || saved.repeat === "all" || saved.repeat === "one") this.repeat = saved.repeat;
    this.#loaded = false;
    this.#history = [];
    this.#played.clear();
  }
}

export const player = new Player();

export function formatTime(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}
