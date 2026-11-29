<script lang="ts">
  import ContextMenu from "$lib/ui/ContextMenu.svelte";
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import { LIST_VIEWS } from "./listView";

  // The VIEW button: how song rows look (title only, with picture, artist, length). One choice for every list.
  let menu = $state<{ x: number; y: number } | null>(null);

  function open(e: MouseEvent) {
    const box = (e.currentTarget as HTMLElement).getBoundingClientRect();
    menu = { x: box.left, y: box.bottom + 2 };
  }

  const items = $derived(
    LIST_VIEWS.map((v) => ({
      label: `${hub.settings.listView === v.view ? "[X]" : "[ ]"} ${v.label}`,
      action: () => void hub.run("setSettings", { listView: v.view }),
    })),
  );
</script>

<button class={["btn", isMobile && "px-3 py-1.5"]} aria-haspopup="menu" onclick={open}>VIEW</button>
{#if menu}
  <ContextMenu x={menu.x} y={menu.y} {items} onclose={() => (menu = null)} />
{/if}
