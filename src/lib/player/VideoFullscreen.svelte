<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { player } from "./playback.svelte";
  import VideoControls from "./VideoControls.svelte";

  // The video over the whole screen, on the phone and on Windows. The video itself stays where it is in the page
  // (moving the YouTube frame restarts it); Player lays it over this black backdrop instead. The page's own layer is
  // used rather than the browser's full-screen mode, which stopped passing the mouse to the page on Windows.
  let { onclose }: { onclose: () => void } = $props();

  // The controls show after a tap or a mouse move and fade after a few seconds, except while the pointer is near
  // the bottom of the screen (where they are).
  const BOTTOM = 96;
  let controls = $state(true);
  let timer: ReturnType<typeof setTimeout> | undefined;
  function show(e?: PointerEvent) {
    controls = true;
    clearTimeout(timer);
    if (e && e.pointerType === "mouse" && e.clientY > window.innerHeight - BOTTOM) return; // stays while it's there
    timer = setTimeout(() => (controls = false), 3000);
  }

  onMount(() => {
    show();
    // On a phone, turn sideways for a wide video (YouTube's always are); an upright video stays upright.
    // On Windows the window goes full screen.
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

<svelte:window onkeydown={(e) => e.key === "Escape" && (e.preventDefault(), onclose())} onpointermove={show} />

<!-- Taps and clicks go through the video to this backdrop. -->
<div
  class="fixed inset-0 z-30 bg-black"
  role="presentation"
  onclick={() => (controls ? (controls = false) : show())}
  {@attach (node) => ((player.fullSlot = node), () => (player.fullSlot = null))}
></div>
<!-- Above the video, unlike the backdrop. -->
{#if controls}<VideoControls class="fixed inset-x-0 bottom-0 z-50" onexit={onclose} onuse={show} />{/if}
