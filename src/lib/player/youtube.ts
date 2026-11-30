// Thin wrapper around the official YouTube IFrame Player API.
// Docs: https://developers.google.com/youtube/iframe_api_reference

interface YTPlayer {
  loadVideoById(videoId: string): void;
  playVideo(): void;
  pauseVideo(): void;
  stopVideo(): void;
  seekTo(seconds: number, allowSeekAhead: boolean): void;
  setVolume(volume: number): void;
  getCurrentTime(): number;
  getDuration(): number;
  /** `author` is the channel's name (not in the documented API, so it may be missing). */
  getVideoData(): { title: string; author?: string };
}

interface YTNamespace {
  Player: new (
    el: HTMLElement,
    opts: {
      width: string;
      height: string;
      playerVars: Record<string, number>;
      events: {
        onReady: () => void;
        onStateChange: (e: { data: number }) => void;
        onError: (e: { data: number }) => void;
      };
    },
  ) => YTPlayer;
}

declare global {
  interface Window {
    YT?: YTNamespace;
    onYouTubeIframeAPIReady?: () => void;
  }
}

/** YT.PlayerState values we care about. */
export const YT_ENDED = 0;
export const YT_PLAYING = 1;
export const YT_PAUSED = 2;

let apiPromise: Promise<void> | null = null;

function loadApi(): Promise<void> {
  if (!apiPromise) {
    apiPromise = new Promise<void>((resolve, reject) => {
      if (window.YT?.Player) return resolve();
      window.onYouTubeIframeAPIReady = () => resolve();
      const script = document.createElement("script");
      script.src = "https://www.youtube.com/iframe_api";
      script.onerror = () => reject(new Error("Couldn't reach YouTube. Check your connection."));
      document.head.append(script);
    });
    apiPromise.catch(() => (apiPromise = null)); // allow a retry after a failure
  }
  return apiPromise;
}

export interface YouTubeEvents {
  onState(state: number): void;
  onError(code: number): void;
}

export class YouTubeEngine {
  #player: YTPlayer | null = null;
  #ready: Promise<YTPlayer> | null = null;
  #host: HTMLElement;
  #events: YouTubeEvents;

  constructor(host: HTMLElement, events: YouTubeEvents) {
    this.#host = host;
    this.#events = events;
  }

  #getPlayer(): Promise<YTPlayer> {
    if (!this.#ready) {
      this.#ready = loadApi().then(
        () =>
          new Promise<YTPlayer>((resolve) => {
            const mount = document.createElement("div");
            this.#host.append(mount);
            const p: YTPlayer = new window.YT!.Player(mount, {
              width: "100%",
              height: "100%",
              playerVars: { playsinline: 1, rel: 0, controls: 0 }, // our own controls run it; clicking the picture switches the view
              events: {
                onReady: () => {
                  this.#player = p;
                  resolve(p);
                },
                onStateChange: (e) => this.#events.onState(e.data),
                onError: (e) => this.#events.onError(e.data),
              },
            });
          }),
      );
      this.#ready.catch(() => (this.#ready = null));
    }
    return this.#ready;
  }

  /** Load and start a video. `stillWanted` lets a newer request cancel this one while the API loads. */
  async load(videoId: string, stillWanted: () => boolean) {
    const p = await this.#getPlayer();
    if (stillWanted()) p.loadVideoById(videoId);
  }

  play() {
    this.#player?.playVideo();
  }
  pause() {
    this.#player?.pauseVideo();
  }
  stop() {
    this.#player?.stopVideo();
  }
  /** `allowSeekAhead` false (mid-drag) jumps within what's loaded, without asking YouTube for more yet. */
  seek(seconds: number, allowSeekAhead = true) {
    this.#player?.seekTo(seconds, allowSeekAhead);
  }
  /** `volume` is 0..1. */
  setVolume(volume: number) {
    this.#player?.setVolume(Math.round(volume * 100));
  }

  snapshot(): { time: number; duration: number; title: string; author: string } | null {
    const p = this.#player;
    if (!p) return null;
    const data = p.getVideoData();
    return { time: p.getCurrentTime() || 0, duration: p.getDuration() || 0, title: data?.title ?? "", author: data?.author ?? "" };
  }
}
