<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";

  // Shown next to an error that "All files access" would fix (see allFiles.ts). It opens Android's page for it;
  // once it's on, `onallowed` runs (to try again), or the button just says so.
  let { onallowed }: { onallowed?: () => void } = $props();

  let answer = $state<"ask" | "on" | "off">("ask");

  async function ask() {
    const granted = await invoke<boolean>("request_all_files").catch(() => false);
    answer = granted ? "on" : "off";
    if (granted) onallowed?.();
  }
</script>

<div class="mt-1.5 flex flex-col gap-1 text-sm">
  {#if answer === "on"}
    <span class="text-lime">All files access is on.{onallowed ? "" : " Try again."}</span>
  {:else}
    <span class="text-dim">Turn on "All files access" for Star Tunes in the page that opens, then come back.</span>
    <button class="btn self-start py-1.5" onclick={ask}>ALLOW ACCESS</button>
    {#if answer === "off"}<span class="text-magenta">It's still off.</span>{/if}
  {/if}
</div>
