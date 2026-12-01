<script lang="ts">
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import { formatLength } from "./listView";

  // YouTube search results (search_youtube in download.rs). Tapping one plays it as a YouTube song; the buttons save
  // it, the same as a pasted link would, or add it to the queue.
  export type Found = { id: string; title: string; channel: string | null; duration: number | null };
  let { results, onsaved }: { results: Found[]; onsaved: (message: string) => void } = $props();

  const track = (r: Found) => ({ title: r.title, videoId: r.id });
  const small = "btn px-1.5 py-1 text-sm";

  async function save(r: Found, kind: "audio" | "video") {
    await hub.run("queueDownloads", [{ videoId: r.id, title: r.title }], kind);
    onsaved(`Saving "${r.title}" as ${kind === "audio" ? "MP3" : "MP4"}. Progress shows below.`);
  }
  async function addToQueue(r: Found) {
    await hub.run("enqueue", [track(r)]);
    onsaved(`Added "${r.title}" to the queue.`);
  }
</script>

<div class={["sunken min-h-0 overflow-y-auto", isMobile ? "max-h-[45vh]" : "max-h-[320px]"]} role="list" aria-label="Search results">
  {#each results as r (r.id)}
    <div class="flex items-center gap-2 border-b border-edge-dark p-1 hover:bg-panel" role="listitem">
      <button class="flex min-w-0 flex-1 items-center gap-2 border-none bg-transparent p-0 text-left" onclick={() => void hub.run("enqueue", [track(r)], true)} title="Play {r.title}">
        <img class={["flex-none object-cover [image-rendering:auto]", isMobile ? "h-12 w-[85px]" : "h-10 w-[71px]"]} src="https://i.ytimg.com/vi/{r.id}/mqdefault.jpg" alt="" loading="lazy" draggable="false" />
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="line-clamp-2 leading-[1.25] [word-break:break-word]">{r.title}</span>
          <span class="truncate text-sm text-dim">{[r.channel, r.duration ? formatLength(r.duration) : "LIVE"].filter(Boolean).join(" · ")}</span>
        </span>
      </button>
      <span class="flex flex-none gap-0.5">
        <button class={small} onclick={() => save(r, "audio")} title="Save the audio (MP3)">MP3</button>
        <button class={small} onclick={() => save(r, "video")} title="Save the video (MP4)">MP4</button>
        <button class={small} onclick={() => addToQueue(r)} title="Add to the queue" aria-label="Add {r.title} to the queue">+</button>
      </span>
    </div>
  {/each}
</div>
