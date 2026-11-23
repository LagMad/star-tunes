<script lang="ts">
  import DownloadList from "./DownloadList.svelte";
  import Dropper from "./Dropper.svelte";
  import Explorer from "./Explorer.svelte";
  import { hub } from "./hub.svelte";
  import Panel from "./Panel.svelte";
  import Player from "./Player.svelte";
  import Queue from "./Queue.svelte";
  import TitleBar from "./TitleBar.svelte";

  // While the mini player is showing, this stays alive but off-screen: the player's audio and the
  // YouTube video live inside it, and moving them would interrupt playback.
  let { hidden, onabout, onmini }: { hidden: boolean; onabout: () => void; onmini: () => void } = $props();
</script>

<div class="app" class:away={hidden} inert={hidden}>
  <TitleBar {onabout} onmode={onmini} modeLabel="MINI" />
  <main>
    <Panel title="BROWSE"><Explorer /></Panel>
    <div class="side">
      <Panel title="NOW PLAYING"><Player /></Panel>
      <Panel title="LINK DROPPER"><Dropper /></Panel>
      {#if hub.jobs.length > 0}
        <Panel title="DOWNLOADS"><DownloadList /></Panel>
      {/if}
      <Panel title="QUEUE" grow><Queue /></Panel>
    </div>
  </main>
</div>

<style>
  .app {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
  }
  .app.away {
    inset: auto;
    left: -10000px;
    top: 0;
    width: 1280px;
    height: 820px;
    visibility: hidden;
  }
  main {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 420px;
    gap: 8px;
    padding: 8px;
  }
  .side {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
    overflow-y: auto;
  }
</style>
