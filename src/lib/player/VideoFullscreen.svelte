<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { player } from "./playback.svelte";
  import VideoControls from "./VideoControls.svelte";

  // Phone only: the video over the whole screen. The video itself stays where it is in the page (moving the
  // YouTube frame restarts it); Player lays it over this black backdrop instead, as it does over the iPod screen.
  let { onclose }: { onclose: () => void } = $props();

  // The controls show for a few seconds after a tap, then get out of the way.
  let controls = $state(true);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function show() {
    controls = true;
    clearTimeout(timer);
    timer = setTimeout(() => (controls = false), 3000);
  }

  onMount(() => {
    show();
    // Turn sideways for a wide video (YouTube's always are); an upright video stays upright.
    const v = player.audio;
    const landscape = player.isYouTube || v.videoWidth >= v.videoHeight;
    void invoke("set_fullscreen", { on: true, landscape }).catch(() => {});
    return () => {
      clearTimeout(timer);
      void invoke("set_fullscreen", { on: false, landscape: false }).catch(() => {});
    };
  });

  // A song with no video has nothing to show here.
  $effect(() => {
    if (!player.videoVisible) onclose();
  });
</script>

<!-- Taps go through the video to this backdrop. -->
<div
  class="fixed inset-0 z-30 bg-black"
  role="presentation"
  onclick={() => (controls ? (controls = false) : show())}
  {@attach (node) => ((player.fullSlot = node), () => (player.fullSlot = null))}
></div>
<!-- Above the video (which sits at z-40), unlike the backdrop. -->
{#if controls}<VideoControls class="fixed inset-x-0 bottom-0 z-50" onexit={onclose} onuse={show} />{/if}
