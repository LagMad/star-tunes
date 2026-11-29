<script lang="ts">
  import { onMount } from "svelte";
  import LinkPanel from "$lib/library/LinkPanel.svelte";
  import Songs from "$lib/library/Songs.svelte";
  import Playlists from "$lib/library/Playlists.svelte";
  import Explorer from "$lib/browse/Explorer.svelte";
  import { hub, label } from "$lib/core/hub.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { MODULES, type ModuleName } from "./modules";
  import Queue from "$lib/player/Queue.svelte";
  import { keyToAction } from "$lib/player/shortcuts";
  import Settings from "$lib/settings/Settings.svelte";
  import Sky from "$lib/ui/Sky.svelte";
  import { applyTheme } from "$lib/core/theme";

  let { name }: { name: ModuleName } = $props();

  // This window is its own web page, so it applies the theme itself, from the main window's settings.
  $effect(() => applyTheme(hub.settings));

  const bar = "btn px-1.5 py-0 text-sm leading-[14px] disabled:cursor-default disabled:opacity-40";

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
  <button
    class="bevel fixed inset-0 flex cursor-pointer items-center justify-center p-0 hover:bg-title"
    title="{info.title} - click to open"
    aria-label="Open {info.title}"
    onclick={() => hub.run("dock", label, "minimize")}
  >
    <Icon name={info.icon} size={18} />
  </button>
{/if}

<div
  class={[
    "fixed inset-0 flex-col border-2 border-solid border-t-edge-light border-r-edge-dark border-b-edge-dark border-l-edge-light bg-panel-glass",
    minimized ? "hidden" : "flex",
  ]}
>
  <header class="flex h-[26px] flex-none items-center gap-1 bg-title pr-1 pl-1.5 text-sm text-white" data-tauri-drag-region>
    <!-- Clicks fall through the logo, title and spacer, so the whole bar drags the window. -->
    <span class="pointer-events-none flex"><Icon name={info.icon} size={16} /></span>
    <span class="pointer-events-none">{info.title}</span>
    <span class="pointer-events-none flex-1"></span>
    <button class={[bar]} onclick={() => hub.run("dock", label, attached ? "detach" : "attach")}>
      {attached ? "DETACH" : "ATTACH"}
    </button>
    <button
      class={[bar]}
      disabled={locked}
      title={locked ? "The last window in a group stays open, so others can attach to it" : "Minimize to an icon"}
      aria-label="Minimize"
      onclick={() => hub.run("dock", label, "minimize")}
    >
      _
    </button>
    <button class={[bar, "hover:text-magenta"]} aria-label="Close" onclick={() => hub.run("dock", label, "close")}>X</button>
  </header>

  <!-- Hidden rather than removed when minimized, so Browse keeps its place. -->
  <div class="bevel m-0.5 flex min-h-0 flex-1 flex-col bg-transparent p-1.5">
    {#if name === "browse"}
      <Explorer />
    {:else if name === "songs"}
      <Songs />
    {:else if name === "playlists"}
      <Playlists />
    {:else if name === "dropper"}
      <LinkPanel />
    {:else if name === "queue"}
      <Queue />
    {:else}
      <Settings />
    {/if}
  </div>
</div>
