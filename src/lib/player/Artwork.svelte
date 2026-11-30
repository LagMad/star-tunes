<script lang="ts">
  import Icon from "$lib/ui/Icon.svelte";
  import { player } from "./playback.svelte";
  import Vinyl from "./Vinyl.svelte";

  // The song's picture. Clicking it moves on to the next view: video (if the song has one), then a
  // vinyl record (offline songs), then back to the picture. The mini player has no video, so `mini` skips it.
  let { src, placeholder = false, mini = false }: { src: string | null; placeholder?: boolean; mini?: boolean } = $props();

  const showing = $derived(mini ? (player.view === "vinyl" ? "vinyl" : "picture") : player.view);
  const choices = $derived(player.viewChoices(!mini));
  const nextName = $derived.by(() => {
    const next = choices[(Math.max(choices.indexOf(showing), 0) + 1) % choices.length];
    return next === "vinyl" ? "a vinyl record" : next === "video" ? "the video" : "the picture";
  });
</script>

{#if showing === "video" && !mini}
  <!-- Phone only: the video is drawn over this spot (see Player.svelte); taps fall through it to this button. -->
  <div class="sunken relative aspect-video w-full flex-none overflow-hidden" {@attach (node) => ((player.videoSlot = node), () => (player.videoSlot = null))}>
    <button
      class="absolute inset-0 cursor-pointer border-none bg-transparent p-0"
      title="Switch to {nextName}"
      aria-label="Switch the picture to {nextName}"
      onclick={() => player.cycleView()}
    ></button>
  </div>
{:else if showing === "vinyl"}
  <div class="sunken relative flex aspect-video w-full flex-none items-center justify-center overflow-hidden"><Vinyl {src} allowVideo={!mini} /></div>
{:else if showing === "picture" && (src || placeholder)}
  <div class="sunken relative flex aspect-video w-full flex-none items-center justify-center overflow-hidden">
    {#if src}
      {#key src}
        <img class="h-full w-full object-cover [image-rendering:auto]" {src} alt="Thumbnail" draggable="false" onerror={(e) => ((e.currentTarget as HTMLImageElement).hidden = true)} />
      {/key}
    {:else}
      <div class="flex flex-col items-center gap-1.5 text-sm text-dim"><Icon name="audio_music_file" size={48} /><span>NO ART</span></div>
    {/if}
    {#if choices.length > 1}
      <!-- An invisible button over the whole picture. -->
      <button
        class="absolute inset-0 cursor-pointer border-none bg-transparent p-0 focus-visible:-outline-offset-2 focus-visible:outline-2 focus-visible:outline-cyan"
        title="Switch to {nextName}"
        aria-label="Switch the picture to {nextName}"
        onclick={() => player.cycleView(!mini)}
      ></button>
    {/if}
  </div>
{/if}
