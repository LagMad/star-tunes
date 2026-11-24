<script lang="ts">
  import LinkPanel from "$lib/library/LinkPanel.svelte";
  import Songs from "$lib/library/Songs.svelte";
  import Explorer from "$lib/browse/Explorer.svelte";
  import Icon from "$lib/ui/Icon.svelte";
  import { MODULES, type ModuleName } from "./modules";
  import Queue from "$lib/player/Queue.svelte";
  import Settings from "$lib/settings/Settings.svelte";

  // On a phone a module is not a window but a full-screen page on top of the player.
  let { name, onclose }: { name: ModuleName; onclose: () => void } = $props();

  const info = $derived(MODULES[name]);
</script>

<div class="fixed inset-0 z-50 flex flex-col bg-space">
  <header class="flex h-12 flex-none items-center gap-2 bg-title pr-1.5 pl-2.5 text-white">
    <Icon name={info.icon} size={20} />
    <span class="min-w-0 flex-1 truncate">{info.title}</span>
    <button class="btn px-3 py-1.5" onclick={onclose}>BACK</button>
  </header>

  <div class="bevel m-1 flex min-h-0 flex-1 flex-col bg-panel p-1.5">
    {#if name === "browse"}
      <Explorer />
    {:else if name === "songs"}
      <Songs />
    {:else if name === "dropper"}
      <LinkPanel />
    {:else if name === "queue"}
      <Queue />
    {:else}
      <Settings />
    {/if}
  </div>
</div>
