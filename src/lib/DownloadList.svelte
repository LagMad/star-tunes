<script lang="ts">
  import type { Job } from "./downloads.svelte";
  import { hub } from "./hub.svelte";

  const hasFailed = $derived(hub.jobs.some((j) => j.stage === "failed"));
  const hasFinished = $derived(hub.jobs.some((j) => j.stage === "done" || j.stage === "failed"));

  function play(j: Job) {
    hub.run("play", [{ title: j.title, path: j.path, video: j.kind === "video", thumb: j.thumb }], 0);
  }

  const STAGE_LABEL = {
    queued: "Waiting...",
    starting: "Starting...",
    downloading: "Downloading",
    processing: "Converting...",
    done: "Saved to Library",
    failed: "Failed",
  };
</script>

<div class="list sunken">
  {#each hub.jobs as j (j.id)}
    <div class="job">
      <div class="top">
        <span class="tag">{j.kind === "audio" ? "MP3" : "MP4"}</span>
        <span class="title">{j.title}</span>
        {#if j.stage === "done" && j.path}
          <button class="btn" onclick={() => play(j)}>PLAY</button>
        {:else if j.stage === "queued"}
          <button class="btn" aria-label="Cancel this download" onclick={() => hub.run("cancelJob", j.id)}>X</button>
        {/if}
      </div>
      {#if j.stage === "failed"}
        <div class="err">{j.error}</div>
      {:else}
        <div class="line">
          <div class="bar sunken"><div class="fill" class:done={j.stage === "done"} style="width:{j.percent}%"></div></div>
          <span class="stage">{STAGE_LABEL[j.stage]}{j.stage === "downloading" ? ` ${Math.round(j.percent)}%` : ""}</span>
        </div>
      {/if}
    </div>
  {:else}
    <p class="empty">Nothing downloading. Use SAVE in Link Dropper.</p>
  {/each}
</div>

<div class="foot">
  {#if hasFinished}<button class="btn" onclick={() => hub.run("clearFinished")}>CLEAR DONE</button>{/if}
  {#if hasFailed || hub.updateStatus}
    <button class="btn" onclick={() => hub.run("updateYtdlp")}>UPDATE YT-DLP</button>
  {/if}
  {#if hub.updateStatus}<span class="upd">{hub.updateStatus}</span>{/if}
</div>

<style>
  .list {
    flex: 1;
    min-height: 0;
    max-height: 100%;
    overflow-y: auto;
  }
  .job {
    padding: 4px 6px;
    border-bottom: 1px solid var(--edge-dark);
  }
  .top {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .tag {
    color: var(--magenta);
    font-size: 11px;
  }
  .title {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .line {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 3px;
  }
  .bar {
    flex: 1;
    height: 10px;
  }
  .fill {
    height: 100%;
    background: var(--cyan);
  }
  .fill.done {
    background: var(--lime);
  }
  .stage {
    font-size: 11px;
    color: var(--dim);
    white-space: nowrap;
  }
  .err {
    margin-top: 3px;
    font-size: 11px;
    color: var(--magenta);
    word-break: break-word;
  }
  .empty {
    margin: 0;
    padding: 12px;
    color: var(--dim);
  }
  .foot {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }
  .foot:empty {
    display: none;
  }
  .upd {
    font-size: 11px;
    color: var(--dim);
  }
</style>
