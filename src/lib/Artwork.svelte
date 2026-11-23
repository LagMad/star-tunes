<script lang="ts">
  import Icon from "./Icon.svelte";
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

{#if showing === "vinyl"}
  <div class="art sunken"><Vinyl {src} allowVideo={!mini} /></div>
{:else if showing === "picture" && (src || placeholder)}
  <div class="art sunken">
    {#if src}
      {#key src}
        <img {src} alt="Thumbnail" draggable="false" onerror={(e) => ((e.currentTarget as HTMLImageElement).hidden = true)} />
      {/key}
    {:else}
      <div class="none"><Icon name="audio_music_file" size={48} /><span>NO ART</span></div>
    {/if}
    {#if choices.length > 1}
      <button class="hit" title="Switch to {nextName}" aria-label="Switch the picture to {nextName}" onclick={() => player.cycleView(!mini)}></button>
    {/if}
  </div>
{/if}

<style>
  .art {
    position: relative;
    width: 100%;
    aspect-ratio: 16 / 9;
    flex: none;
    display: flex;
    align-items: center;
    justify-content: center;
    overflow: hidden;
  }
  img {
    width: 100%;
    height: 100%;
    object-fit: cover;
    image-rendering: auto;
  }
  .none {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    font-size: 11px;
    color: var(--dim);
  }
  /* An invisible button over the whole picture. */
  .hit {
    position: absolute;
    inset: 0;
    background: none;
    border: none;
    padding: 0;
    cursor: pointer;
  }
  .hit:focus-visible {
    outline: 2px solid var(--cyan);
    outline-offset: -2px;
  }
</style>
