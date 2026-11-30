<script lang="ts">
  import LinkText from "$lib/ui/LinkText.svelte";
  import { onMount } from "svelte";
  import Artwork from "./Artwork.svelte";
  import { player } from "./playback.svelte";
  import RepeatIcon from "./RepeatIcon.svelte";
  import SeekBar from "./SeekBar.svelte";
  import Spectrum from "./Spectrum.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { isMobile } from "$lib/core/platform";
  import { nowInfo } from "./nowInfo.svelte";
  import VideoControls from "./VideoControls.svelte";

  let videoEl: HTMLDivElement;

  // The YouTube iframe lives here for the whole session, even while the window shows the mini player.
  onMount(() => player.attachVideoHost(videoEl));

  // Phone only: this panel is hidden off-screen, so the video is laid over the iPod screen's spot instead,
  // fixed to the screen, without moving it in the page. Taps go through it to the spot's own button.
  // Shown full screen, the whole-screen spot takes over.
  let overlay = $state("");
  $effect(() => {
    const slot = player.fullSlot ?? player.videoSlot;
    if (!slot || !player.videoVisible) return void (overlay = "");
    const place = () => {
      const r = slot.getBoundingClientRect();
      overlay = `position:fixed;left:${r.left}px;top:${r.top}px;width:${r.width}px;height:${r.height}px;max-width:none;visibility:visible;pointer-events:none;z-index:1`;
    };
    // Turning the phone moves the spot, and Android can report the new size a moment before the page has its
    // final layout: place it again on the next frame and once things have settled.
    let frame = 0;
    let settle: ReturnType<typeof setTimeout> | undefined;
    const replace = () => {
      place();
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(place);
      clearTimeout(settle);
      settle = setTimeout(place, 300);
    };
    place();
    const watch = new ResizeObserver(replace);
    watch.observe(slot);
    window.addEventListener("resize", replace);
    screen.orientation?.addEventListener("change", replace);
    return () => {
      watch.disconnect();
      window.removeEventListener("resize", replace);
      screen.orientation?.removeEventListener("change", replace);
      cancelAnimationFrame(frame);
      clearTimeout(settle);
    };
  });

  // Title, artist, album and the source line, shared with the iPod screen.
  const info = nowInfo();

  // Desktop full screen: the video's own box fills the screen (the browser's full-screen mode) and the window
  // goes full screen with it. Esc or EXIT comes back. (The phone has its own, see VideoFullscreen.)
  let fullscreen = $state(false);
  let controls = $state(true);
  let hideTimer: ReturnType<typeof setTimeout> | undefined;
  function showControls() {
    controls = true;
    clearTimeout(hideTimer);
    hideTimer = setTimeout(() => (controls = false), 2500);
  }
  async function enterFullscreen() {
    try {
      await videoEl.requestFullscreen();
    } catch (e) {
      console.error("Couldn't show the video full screen", e);
    }
  }
  $effect(() => {
    const changed = () => {
      fullscreen = document.fullscreenElement === videoEl;
      if (fullscreen) showControls();
      void invoke("set_fullscreen", { on: fullscreen, landscape: false }).catch(() => {});
    };
    document.addEventListener("fullscreenchange", changed);
    return () => document.removeEventListener("fullscreenchange", changed);
  });
  // A song with no video has nothing to show full screen.
  $effect(() => {
    if (fullscreen && !player.videoVisible) void document.exitFullscreen().catch(() => {});
  });

  // The buttons share the whole width evenly, with no gap left at the end of the row.
  const control = "btn flex min-w-0 flex-1 items-center justify-center px-1";
</script>

<div class="flex flex-col gap-1.5">
  <div class="sunken p-2">
    <div class="flex gap-2 text-sm text-magenta">
      <span class="min-w-0 flex-1 truncate">{info.source}</span>
      {#if player.queue.length > 1}<span class="text-dim">{player.index + 1}/{player.queue.length}</span>{/if}
      {#if !isMobile && player.videoVisible}
        <button class="border-none bg-transparent p-0 text-sm text-lime hover:text-cyan" onclick={enterFullscreen} title="Full screen (Esc to leave)">[FULL]</button>
      {/if}
    </div>
    <!-- The title is the biggest line; the artist and album follow, smaller. -->
    <div class="mt-1 truncate text-[20px] leading-[1.25] text-cyan" title={info.title ?? undefined}>{info.title ?? "Pick a song or drop a link"}</div>
    {#if player.current}
      <div class="mt-0.5 truncate text-fg">{info.artist ?? "Unknown artist"}</div>
      {#if info.album}<div class="truncate text-sm text-dim">{info.album}</div>{/if}
    {/if}
    {#if player.loading}<div class="mt-1 text-sm text-dim">Loading from YouTube...</div>{/if}
    {#if player.error}<div class="mt-1 text-magenta"><LinkText text={player.error} /></div>{/if}
  </div>

  <!-- In a wide column the picture stays a sensible size instead of filling it. Audio-only: the frame must stay rendered (it keeps playing) but is collapsed. -->
  <div
    class={["sunken relative mx-auto w-full max-w-[calc(45vh*16/9)] flex-none overflow-hidden [&:fullscreen]:bg-black", player.videoVisible ? "aspect-video" : "h-0 border-0"]}
    bind:this={videoEl}
    style={overlay}
  >
    <!-- A YouTube frame keeps every click for itself, so an invisible button sits over the video to switch the view. -->
    {#if fullscreen}
      <!-- Moving the mouse or clicking shows the controls; they fade after a moment. -->
      <div class="absolute inset-0 z-2" role="presentation" onpointermove={showControls} onclick={() => (controls ? (controls = false) : showControls())}></div>
      {#if controls}<VideoControls class="absolute inset-x-0 bottom-0 z-3" onexit={() => void document.exitFullscreen()} onuse={showControls} />{/if}
    {:else if player.videoVisible && player.viewChoices().length > 1}
      <button
        class="absolute inset-0 z-2 cursor-pointer border-none bg-transparent p-0 focus-visible:-outline-offset-2 focus-visible:outline-2 focus-visible:outline-cyan"
        title="Switch the view"
        aria-label="Switch the picture to the next view"
        onclick={() => player.cycleView()}
      ></button>
    {/if}
  </div>
  <Artwork src={player.thumbnailUrl} placeholder={!!player.current} />

  <Spectrum />

  <SeekBar />

  <div class="flex items-stretch gap-1.5">
    <button class={control} onclick={() => player.prev()} aria-label="Previous">|&lt;</button>
    <button class={[control, "text-lime"]} onclick={() => player.toggle()} aria-label={player.playing ? "Pause" : "Play"}>
      {player.playing ? "||" : "PLAY"}
    </button>
    <button class={control} onclick={() => player.next()} aria-label="Next">&gt;|</button>
    <button class={[control, player.shuffle && "on text-lime"]} onclick={() => player.toggleShuffle()} aria-pressed={player.shuffle}>SHUF</button>
    <button
      class={[control, player.repeat !== "off" && "on text-lime"]}
      onclick={() => player.cycleRepeat()}
      aria-label="Repeat: {player.repeat}"
      title={player.repeat === "all" ? "Repeating the whole queue" : player.repeat === "one" ? "Repeating this song" : "Repeat is off"}
    >
      <RepeatIcon mode={player.repeat} />
    </button>
  </div>

  <label class="flex items-center gap-1.5 text-sm">
    VOL
    <input class="min-w-0 flex-1 accent-cyan" type="range" min="0" max="1" step="0.01" value={player.volume} oninput={(e) => player.setVolume(+e.currentTarget.value)} />
  </label>
</div>
