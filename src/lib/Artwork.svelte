<script lang="ts">
  import Icon from "./Icon.svelte";
  import { player } from "./playback.svelte";
  import Vinyl from "./Vinyl.svelte";

  // The song's picture. For an offline song, clicking it turns it into a spinning vinyl record.
  let { src, placeholder = false }: { src: string | null; placeholder?: boolean } = $props();

  const vinylOn = $derived(player.vinyl && player.canVinyl);
</script>

{#if vinylOn}
  <div class="art sunken"><Vinyl {src} /></div>
{:else if src || placeholder}
  <div class="art sunken">
    {#if src}
      {#key src}
        <img {src} alt="Thumbnail" draggable="false" onerror={(e) => ((e.currentTarget as HTMLImageElement).hidden = true)} />
      {/key}
    {:else}
      <div class="none"><Icon name="audio_music_file" size={48} /><span>NO ART</span></div>
    {/if}
    {#if player.canVinyl}
      <button class="hit" title="Turn it into a vinyl record" aria-label="Turn the picture into a spinning vinyl record" onclick={() => player.toggleVinyl()}></button>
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
