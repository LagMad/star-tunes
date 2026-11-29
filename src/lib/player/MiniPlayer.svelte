<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import Artwork from "./Artwork.svelte";
  import { dock } from "$lib/windows/dock.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { availableModules, MODULES, type ModuleName } from "$lib/windows/modules";
  import { isMobile } from "$lib/core/platform";
  import { player } from "./playback.svelte";
  import Queue from "./Queue.svelte";
  import RepeatIcon from "./RepeatIcon.svelte";
  import SeekBar from "./SeekBar.svelte";
  import Spectrum from "./Spectrum.svelte";
  import TitleBar from "$lib/ui/TitleBar.svelte";
  import VolumeBar from "./VolumeBar.svelte";

  // On a phone there are no pop-out windows: `onmodule` opens the module full-screen instead, and there is no Full mode.
  let { onabout, onfull, onmodule }: { onabout: () => void; onfull?: () => void; onmodule?: (name: ModuleName) => void } = $props();

  let menuOpen = $state(false);

  // The look every click-wheel button shares; each one adds its own place on the wheel.
  const key = "absolute cursor-pointer border-none bg-transparent p-0 text-[12px] hover:text-lime";

  // The mini player always shows a picture of the song, never the video itself.
  const art = $derived.by(() => {
    const t = player.current;
    if (!t) return null;
    if (t.videoId) return `https://i.ytimg.com/vi/${t.videoId}/mqdefault.jpg`;
    return t.thumb ? convertFileSrc(t.thumb) : null;
  });

  // The wheel is a disc of square "pixels": a ring with a round button in the middle.
  const R = 20;
  const HUB = 8;
  const size = 2 * R + 1;
  const cells: { x: number; y: number; fill: string }[] = [];
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const d = Math.hypot(x - R, y - R);
      if (d > R + 0.4) continue;
      if (d > HUB + 2.4) cells.push({ x, y, fill: d > R - 1.2 ? "#7b7bff" : "#22226a" });
      else if (d <= HUB + 0.4) cells.push({ x, y, fill: d > HUB - 1.2 ? "#00e5ff" : "#2e2e8c" });
    }
  }

  function wheel(e: WheelEvent) {
    e.preventDefault();
    player.nudgeVolume(e.deltaY < 0 ? 0.05 : -0.05); // spin the wheel to change the volume
  }
</script>

<div class="fixed inset-0 flex flex-col">
  <TitleBar compact modeLabel="FULL" {onabout} onmode={onfull} />

  <div class="flex min-h-0 flex-1 flex-col gap-2 p-2">
    <!-- Each line keeps its full height; the screen clips instead of squashing. -->
    <div class="sunken flex min-h-0 flex-1 flex-col gap-[5px] overflow-hidden p-1.5 *:shrink-0">
      {#if menuOpen}
        <div class="flex flex-col gap-[3px]">
          <div class="mb-1 text-sm text-magenta">MODULES</div>
          {#each availableModules(isMobile) as name}
            <button
              class={["flex items-center gap-2 border-none bg-transparent px-1 text-left hover:bg-cyan hover:text-space", onmodule ? "py-2.5" : "py-[5px]"]}
              onclick={() => (onmodule ? onmodule(name) : dock.toggle(name))}
            >
              <Icon name={MODULES[name].icon} size={16} />
              <span class="flex-1">{MODULES[name].title}</span>
              {#if !onmodule}<span>{dock.isOpen(name) ? "[X]" : "[ ]"}</span>{/if}
            </button>
          {/each}
          {#if !onmodule}
            <div class="mt-2 text-sm leading-[1.5] text-dim">Each module opens on a free edge of the player. Drag one against a window edge to attach it. Minimize shrinks it to an icon.</div>
          {/if}
        </div>
      {:else}
        <Artwork src={art} placeholder mini />
        <!-- Problems and loading show on the label line, so the screen never grows taller. -->
        {#if player.error}
          <div class="truncate text-sm text-magenta" title={player.error}>{player.error}</div>
        {:else if player.loading}
          <div class="truncate text-sm text-dim">Loading...</div>
        {:else}
          <div class="truncate text-sm text-magenta">{player.current ? (player.isYouTube ? "YOUTUBE" : "LOCAL FILE") : "NOTHING PLAYING"}</div>
        {/if}
        <!-- Always two lines tall, so the layout doesn't jump between short and long titles. -->
        <div class="line-clamp-2 min-h-[2.6em] leading-[1.3] text-cyan [word-break:break-word]">{player.current?.title ?? "Open Browse to pick a song"}</div>
        <SeekBar />
        <Spectrum compact />
        <!-- Repeat and volume share one line, the volume bar taking the rest of it. -->
        <div class="flex items-center gap-2 text-sm text-dim">
          <button
            class={["flex border-none bg-transparent p-0 text-sm", player.repeat !== "off" ? "text-lime" : "text-dim"]}
            onclick={() => player.cycleRepeat()}
            aria-label="Repeat: {player.repeat}"
            title={player.repeat === "all" ? "Repeating the whole queue" : player.repeat === "one" ? "Repeating this song" : "Repeat is off"}
          >
            <RepeatIcon mode={player.repeat} size={18} />
          </button>
          <VolumeBar class="min-w-0 flex-1" />
        </div>
        {#if isMobile}
          <!-- A phone's screen is taller than the iPod's, so the queue fills the room below the volume. -->
          <div class="mt-1 flex min-h-0 flex-1 flex-col">
            <Queue />
          </div>
        {/if}
      {/if}
    </div>

    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div class="relative h-[196px] w-[196px] flex-none self-center" onwheel={wheel}>
      <svg class="absolute inset-0 h-full w-full" viewBox="0 0 {size} {size}" shape-rendering="crispEdges" aria-hidden="true">
        {#each cells as c}<rect x={c.x} y={c.y} width="1" height="1" fill={c.fill} />{/each}
      </svg>
      <button class={[key, "top-2.5 left-1/2 -ml-[30px] h-[30px] w-[60px]", menuOpen ? "text-lime" : "text-fg"]} onclick={() => (menuOpen = !menuOpen)}>MENU</button>
      <button class={[key, "top-1/2 left-2 -mt-7 h-14 w-9 text-fg"]} aria-label="Previous song" onclick={() => player.prev()}>|&lt;</button>
      <button class={[key, "top-1/2 right-2 -mt-7 h-14 w-9 text-fg"]} aria-label="Next song" onclick={() => player.next()}>&gt;|</button>
      <button class={[key, "bottom-2.5 left-1/2 -ml-[30px] h-[30px] w-[60px]", player.shuffle ? "text-lime" : "text-fg"]} aria-pressed={player.shuffle} onclick={() => player.toggleShuffle()}>SHUF</button>
      <button
        class="absolute top-1/2 left-1/2 -mt-[33px] -ml-[33px] h-[66px] w-[66px] cursor-pointer rounded-[50%] border-none bg-transparent p-0 text-[16px] text-cyan"
        aria-label={player.playing ? "Pause" : "Play"}
        onclick={() => player.toggle()}
      >
        {player.playing ? "||" : ">"}
      </button>
    </div>
  </div>
</div>
