import { Channel, invoke } from "@tauri-apps/api/core";
import { videoUrl } from "./providers";

// Mirrors `DownloadEvent` in src-tauri/src/lib.rs.
type DownloadEvent =
  | { event: "title"; data: { title: string } }
  | { event: "progress"; data: { percent: number } }
  | { event: "processing" }
  | { event: "done"; data: { path: string; thumbnail: string | null } };

export type JobKind = "audio" | "video";
export type JobStage = "queued" | "starting" | "downloading" | "processing" | "done" | "failed";

export interface Job {
  id: number;
  videoId: string;
  title: string;
  kind: JobKind;
  /** Playlist downloads are saved into a folder of this name inside the library. */
  folder?: string;
  percent: number;
  stage: JobStage;
  /** Where the finished file was saved. */
  path?: string;
  /** The saved .jpg thumbnail, if any. */
  thumb?: string;
  error?: string;
}

/** How many downloads run at once. More would just slow each other down. */
const MAX_RUNNING = 2;
const RUNNING: JobStage[] = ["starting", "downloading", "processing"];

class Downloads {
  jobs = $state<Job[]>([]);
  /** Goes up each time a download finishes, so the file explorer knows to refresh. */
  doneCount = $state(0);
  updateStatus = $state("");

  #nextId = 1;

  /** Add downloads to the waiting line; they start as soon as there is room. */
  add(items: { videoId: string; title: string }[], kind: JobKind, folder?: string) {
    const created: Job[] = items.map((item) => ({
      id: this.#nextId++,
      videoId: item.videoId,
      title: item.title,
      kind,
      folder,
      percent: 0,
      stage: "queued",
    }));
    // Newest batch on top, but a batch keeps its own order.
    this.jobs.splice(0, 0, ...created);
    this.#pump();
  }

  #pump() {
    const running = this.jobs.filter((j) => RUNNING.includes(j.stage)).length;
    const waiting = this.jobs.filter((j) => j.stage === "queued").sort((a, b) => a.id - b.id);
    for (const job of waiting.slice(0, Math.max(0, MAX_RUNNING - running))) this.#run(job.id);
  }

  #run(id: number) {
    const job = this.jobs.find((j) => j.id === id);
    if (!job) return;
    job.stage = "starting";

    const channel = new Channel<DownloadEvent>();
    channel.onmessage = (msg) => {
      if (msg.event === "title") {
        job.title = msg.data.title;
        job.stage = "downloading";
      } else if (msg.event === "progress") {
        job.percent = msg.data.percent;
        if (job.stage === "starting") job.stage = "downloading";
      } else if (msg.event === "processing") {
        job.stage = "processing";
      } else if (msg.event === "done") {
        job.stage = "done";
        job.percent = 100;
        job.path = msg.data.path;
        job.thumb = msg.data.thumbnail ?? undefined;
        this.doneCount++;
      }
    };

    invoke("download", { url: videoUrl(job.videoId), kind: job.kind, folder: job.folder ?? null, onEvent: channel })
      .catch((e: unknown) => {
        job.stage = "failed";
        job.error = String(e);
      })
      .finally(() => this.#pump());
  }

  /** Remove a download that hasn't started yet. */
  cancel(id: number) {
    this.jobs = this.jobs.filter((j) => !(j.id === id && j.stage === "queued"));
  }

  clearFinished() {
    this.jobs = this.jobs.filter((j) => j.stage !== "done" && j.stage !== "failed");
  }

  async updateYtdlp() {
    this.updateStatus = "Updating yt-dlp...";
    try {
      this.updateStatus = await invoke<string>("update_ytdlp");
    } catch (e) {
      this.updateStatus = String(e);
    }
  }
}

export const downloads = new Downloads();
