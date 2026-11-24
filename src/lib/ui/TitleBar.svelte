<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";
  import { isMobile } from "$lib/core/platform";

  let {
    onabout,
    onmode,
    modeLabel = "",
    compact = false,
    children,
  }: { onabout: () => void; onmode?: () => void; modeLabel?: string; compact?: boolean; children?: Snippet } = $props();

  const btn = $derived(compact ? "px-[5px] py-0 text-sm leading-[14px]" : "px-2 py-px leading-4");
</script>

<!-- The native frame is turned off in tauri.conf.json; this bar replaces it. -->
<!-- Clicks fall through the logo, name and spacer to the header, so the whole bar drags the window. -->
<header
  data-tauri-drag-region
  class={["flex items-center border-b-2 border-edge-dark bg-title text-white", compact ? "h-7 gap-1 pr-1 pl-1.5" : "h-[34px] gap-1.5 pr-1.5 pl-2"]}
>
  <span class="pointer-events-none flex"><Icon name="audio_music_file" size={compact ? 16 : 20} /></span>
  <span class={["pointer-events-none", compact ? "text-sm tracking-[0px]" : "tracking-[1px]"]}>STAR PLAYER</span>
  <span class="pointer-events-none flex-1"></span>
  {@render children?.()}
  <button class={["btn", btn]} aria-label="About and shortcuts" onclick={onabout}>?</button>
  <!-- A phone has one full-screen window: no mode switch, minimize, maximize or close. -->
  {#if !isMobile}
    <button class={["btn", btn]} aria-label="Switch to {modeLabel.toLowerCase()} mode" onclick={onmode}>{modeLabel}</button>
    <button class={["btn", btn]} aria-label="Minimize" onclick={() => getCurrentWindow().minimize()}>_</button>
    {#if !compact}
      <button class={["btn", btn]} aria-label="Maximize" onclick={() => getCurrentWindow().toggleMaximize()}>[ ]</button>
    {/if}
    <button class={["btn hover:text-magenta", btn]} aria-label="Close" onclick={() => invoke("close_app")}>X</button>
  {/if}
</header>
