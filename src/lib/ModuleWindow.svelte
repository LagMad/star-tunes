<script lang="ts">
  import { onMount } from "svelte";
  import DownloadList from "./DownloadList.svelte";
  import Dropper from "./Dropper.svelte";
  import Explorer from "./Explorer.svelte";
  import { hub, label } from "./hub.svelte";
  import Icon from "./Icon.svelte";
  import { MODULES, type ModuleName } from "./modules";
  import Queue from "./Queue.svelte";
  import { keyToAction } from "./shortcuts";
  import Sky from "./Sky.svelte";

  let { name }: { name: ModuleName } = $props();

  const info = $derived(MODULES[name]);
  const attached = $derived(hub.links.some((pair) => pair.includes(label)));
  const minimized = $derived(hub.minimized.includes(label));
  // The last open window of a group is what the others attach to, so it has to stay.
  const locked = $derived(hub.locked.includes(label));

  onMount(() => {
    void hub.ready;
  });

  /** Shortcuts work here too; the main window does the actual work. */
  function onkeydown(e: KeyboardEvent) {
    const action = keyToAction(e);
    if (!action) return;
    e.preventDefault();
    void hub.run("shortcut", action);
  }
</script>

<svelte:window {onkeydown} />

<Sky />
{#if minimized}
  <!-- Minimized: just the icon. Click to bring the window back. -->
  <button class="chip bevel" title="{info.title} - click to open" aria-label="Open {info.title}" onclick={() => hub.run("dock", label, "minimize")}>
    <Icon name={info.icon} size={18} />
  </button>
{/if}

<div class="frame" hidden={minimized}>
  <header data-tauri-drag-region>
    <span class="logo"><Icon name={info.icon} size={16} /></span>
    <span class="title">{info.title}</span>
    <span class="spacer"></span>
    <button class="btn" onclick={() => hub.run("dock", label, attached ? "detach" : "attach")}>
      {attached ? "DETACH" : "ATTACH"}
    </button>
    <button
      class="btn"
      disabled={locked}
      title={locked ? "The last window in a group stays open, so others can attach to it" : "Minimize to an icon"}
      aria-label="Minimize"
      onclick={() => hub.run("dock", label, "minimize")}
    >
      _
    </button>
    <button class="btn close" aria-label="Close" onclick={() => hub.run("dock", label, "close")}>X</button>
  </header>

  <!-- Hidden rather than removed when minimized, so Browse keeps its place. -->
  <div class="content bevel">
    {#if name === "browse"}
      <Explorer />
    {:else if name === "dropper"}
      <Dropper />
    {:else if name === "downloads"}
      <DownloadList />
    {:else}
      <Queue />
    {/if}
  </div>
</div>

<style>
  .chip {
    position: fixed;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 0;
    cursor: pointer;
  }
  .chip:hover {
    background: var(--title);
  }
  .frame {
    position: fixed;
    inset: 0;
    display: flex;
    flex-direction: column;
    background: var(--panel-glass);
    border: 2px solid;
    border-color: var(--edge-light) var(--edge-dark) var(--edge-dark) var(--edge-light);
  }
  .frame[hidden] {
    display: none;
  }
  header {
    flex: none;
    display: flex;
    align-items: center;
    gap: 4px;
    height: 26px;
    padding: 0 4px 0 6px;
    background: var(--title);
    color: #fff;
    font-size: 11px;
  }
  .logo,
  .title,
  .spacer {
    pointer-events: none; /* clicks fall through, so the whole bar drags the window */
  }
  .logo {
    display: flex;
  }
  .spacer {
    flex: 1;
  }
  .btn {
    padding: 0 6px;
    font-size: 11px;
    line-height: 14px;
  }
  .btn:disabled {
    opacity: 0.4;
    cursor: default;
  }
  .close:hover {
    color: var(--magenta);
  }
  .content {
    flex: 1;
    min-height: 0;
    margin: 2px;
    padding: 6px;
    display: flex;
    flex-direction: column;
    background: transparent;
  }
</style>
