<script lang="ts">
  import LinkText from "$lib/ui/LinkText.svelte";
  import { fullName, type Job } from "./downloads.svelte";
  import { hub } from "$lib/core/hub.svelte";

  const hasFailed = $derived(hub.jobs.some((j) => j.stage === "failed"));
  const hasFinished = $derived(hub.jobs.some((j) => j.stage === "done" || j.stage === "failed"));

  function play(j: Job) {
    hub.run("play", [{ title: fullName(j), path: j.path, video: j.kind === "video", thumb: j.thumb }], 0);
  }

  // The download whose name is being edited.
  let editing = $state<{ id: number; title: string; artist: string; error: string } | null>(null);
  async function saveName() {
    const form = editing;
    if (!form) return;
    try {
      await hub.run("retitleJob", form.id, form.title, form.artist || null);
      editing = null;
    } catch (e) {
      form.error = e instanceof Error ? e.message : String(e);
    }
  }
  const field = "sunken min-w-0 flex-1 [font:inherit] px-1.5 py-1 text-fg outline-none select-text";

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
        <span class="min-w-0 flex-1 truncate" title={fullName(j)}>{fullName(j)}</span>
        {#if j.sure === false}
          <!-- Part of the name was a guess (see titles.rs): worth a glance. -->
          <span class="text-sm text-magenta" title="Part of this name was a guess. Check it with EDIT.">CHECK</span>
        {/if}
        {#if j.stage === "done" && j.path}
          <button class="btn" onclick={() => (editing = { id: j.id, title: j.title, artist: j.artist ?? "", error: "" })}>EDIT</button>
          <button class="btn" onclick={() => play(j)}>PLAY</button>
        {:else if j.stage === "queued"}
          <button class="btn" aria-label="Cancel this download" onclick={() => hub.run("cancelJob", j.id)}>X</button>
        {/if}
      </div>
      {#if editing?.id === j.id}
        <form
          class="mt-1 flex flex-col gap-1"
          onsubmit={(e) => {
            e.preventDefault();
            void saveName();
          }}
        >
          <div class="flex items-center gap-1"><span class="w-12 text-sm text-dim">TITLE</span><input class={field} bind:value={editing.title} aria-label="Song title" /></div>
          <div class="flex items-center gap-1"><span class="w-12 text-sm text-dim">ARTIST</span><input class={field} bind:value={editing.artist} placeholder="Unknown" aria-label="Artist" /></div>
          {#if editing.error}<div class="text-sm text-magenta"><LinkText text={editing.error} /></div>{/if}
          <div class="flex justify-end gap-1">
            <button class="btn" type="button" onclick={() => (editing = null)}>CANCEL</button>
            <button class="btn" type="submit">SAVE</button>
          </div>
        </form>
      {/if}
      {#if j.stage === "failed"}
        <div class="mt-[3px] text-sm text-magenta [word-break:break-word]"><LinkText text={j.error ?? ""} /></div>
      {:else}
        <div class="mt-[3px] flex items-center gap-2">
          <div class="sunken h-2.5 flex-1"><div class={["h-full", j.stage === "done" ? "bg-lime" : "bg-cyan"]} style="width:{j.percent}%"></div></div>
          <span class="text-sm whitespace-nowrap text-dim">{STAGE_LABEL[j.stage]}{j.stage === "downloading" ? ` ${Math.round(j.percent)}%` : ""}</span>
        </div>
      {/if}
    </div>
  {/each}
</div>

<div class="mt-1 flex items-center gap-1.5 empty:hidden">
  {#if hasFinished}<button class="btn" onclick={() => hub.run("clearFinished")}>CLEAR DONE</button>{/if}
  {#if hasFailed || hub.updateStatus}
    <button class="btn" onclick={() => hub.run("updateYtdlp")}>UPDATE YT-DLP</button>
  {/if}
  {#if hub.updateStatus}<span class="text-sm text-dim"><LinkText text={hub.updateStatus} /></span>{/if}
</div>
