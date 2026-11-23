<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import type { Snippet } from "svelte";
  import Icon from "./Icon.svelte";

  let {
    onabout,
    onmode,
    modeLabel,
    compact = false,
    children,
  }: { onabout: () => void; onmode: () => void; modeLabel: string; compact?: boolean; children?: Snippet } = $props();
</script>

<!-- The native frame is turned off in tauri.conf.json; this bar replaces it. -->
<header data-tauri-drag-region class:compact>
  <span class="logo"><Icon name="audio_music_file" size={compact ? 16 : 20} /></span>
  <span class="name">STAR PLAYER</span>
  <span class="spacer"></span>
  {@render children?.()}
  <button class="btn" aria-label="About and shortcuts" onclick={onabout}>?</button>
  <button class="btn" aria-label="Switch to {modeLabel.toLowerCase()} mode" onclick={onmode}>{modeLabel}</button>
  <button class="btn" aria-label="Minimize" onclick={() => getCurrentWindow().minimize()}>_</button>
  {#if !compact}
    <button class="btn" aria-label="Maximize" onclick={() => getCurrentWindow().toggleMaximize()}>[ ]</button>
  {/if}
  <button class="btn close" aria-label="Close" onclick={() => invoke("quit_app")}>X</button>
</header>

<style>
  header {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 34px;
    padding: 0 6px 0 8px;
    background: var(--title);
    color: #fff;
    border-bottom: 2px solid var(--edge-dark);
  }
  header.compact {
    height: 28px;
    gap: 4px;
    padding: 0 4px 0 6px;
  }
  /* Let clicks fall through to the header so the whole bar drags the window. */
  .logo,
  .name {
    pointer-events: none;
  }
  .logo {
    display: flex;
  }
  .name {
    letter-spacing: 1px;
  }
  .compact .name {
    font-size: 11px;
    letter-spacing: 0;
  }
  .spacer {
    flex: 1;
    pointer-events: none;
  }
  .btn {
    padding: 1px 8px;
    line-height: 16px;
  }
  .compact .btn {
    padding: 0 5px;
    font-size: 11px;
    line-height: 14px;
  }
  .close:hover {
    color: var(--magenta);
  }
</style>
