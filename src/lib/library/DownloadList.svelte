<script lang="ts">
  import type { Job } from "./downloads.svelte";
  import { hub } from "$lib/core/hub.svelte";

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

<div class="sunken max-h-full min-h-0 flex-1 overflow-y-auto">
  {#each hub.jobs as j (j.id)}
    <div class="border-b border-edge-dark px-1.5 py-1">
      <div class="flex items-center gap-2">
        <span class="text-sm text-magenta">{j.kind === "audio" ? "MP3" : "MP4"}</span>
        <span class="min-w-0 flex-1 truncate">{j.title}</span>
        {#if j.stage === "done" && j.path}
          <button class="btn" onclick={() => play(j)}>PLAY</button>
        {:else if j.stage === "queued"}
          <button class="btn" aria-label="Cancel this download" onclick={() => hub.run("cancelJob", j.id)}>X</button>
        {/if}
      </div>
      {#if j.stage === "failed"}
        <div class="mt-[3px] text-sm text-magenta [word-break:break-word]">{j.error}</div>
      {:else}
        <div class="mt-[3px] flex items-center gap-2">
          <div class="sunken h-2.5 flex-1"><div class={["h-full", j.stage === "done" ? "bg-lime" : "bg-cyan"]} style="width:{j.percent}%"></div></div>
          <span class="text-sm whitespace-nowrap text-dim">{STAGE_LABEL[j.stage]}{j.stage === "downloading" ? ` ${Math.round(j.percent)}%` : ""}</span>
        </div>
      {/if}
    </div>
  {:else}
    <p class="m-0 p-3 text-dim">Nothing downloading. Use SAVE in Link Dropper.</p>
  {/each}
</div>

<div class="mt-1 flex items-center gap-1.5 empty:hidden">
  {#if hasFinished}<button class="btn" onclick={() => hub.run("clearFinished")}>CLEAR DONE</button>{/if}
  {#if hasFailed || hub.updateStatus}
    <button class="btn" onclick={() => hub.run("updateYtdlp")}>UPDATE YT-DLP</button>
  {/if}
  {#if hub.updateStatus}<span class="text-sm text-dim">{hub.updateStatus}</span>{/if}
</div>
