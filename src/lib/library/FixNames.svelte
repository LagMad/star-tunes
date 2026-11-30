<script lang="ts">
  import LinkText from "$lib/ui/LinkText.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { hub } from "$lib/core/hub.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import AllFilesButton from "$lib/library/AllFilesButton.svelte";
  import { needsAllFiles } from "$lib/library/allFiles";
  import type { SongName } from "./downloads.svelte";

  // Clean names for the songs in a folder, worked out the same way as for new downloads (src-tauri/src/titles.rs),
  // from what each file's tags hold. Nothing is renamed until APPLY, and each one can be edited or skipped first.
  let { paths, onclose }: { paths: string[]; onclose: (changed: boolean) => void } = $props();

  type Row = { path: string; file: string; title: string; artist: string; sure: boolean; use: boolean; error: string };
  let rows = $state<Row[]>([]);
  let status = $state<"reading" | "ready" | "saving">("reading");
  let error = $state("");

  const fileName = (p: string) => p.slice(Math.max(p.lastIndexOf("/"), p.lastIndexOf("\\")) + 1).replace(/\.[^.]+$/, "");

  onMount(async () => {
    try {
      const found = await invoke<{ path: string; name: SongName }[]>("suggest_names", { paths });
      rows = found.map((s) => ({ path: s.path, file: fileName(s.path), title: s.name.title, artist: s.name.artist ?? "", sure: s.name.sure, use: true, error: "" }));
    } catch (e) {
      error = String(e);
    }
    status = "ready";
  });

  async function apply() {
    status = "saving";
    let changed = false;
    for (const row of rows.filter((r) => r.use)) {
      try {
        const to = await invoke<string>("retitle_song", { path: row.path, title: row.title, artist: row.artist || null });
        await hub.run("renamePath", row.path, to); // the queue and playlists follow the file
        changed = true;
        row.use = false;
        row.path = to;
      } catch (e) {
        row.error = String(e);
      }
    }
    status = "ready";
    if (!rows.some((r) => r.error)) onclose(changed);
  }

  const field = "sunken min-w-0 flex-1 [font:inherit] px-1.5 py-1 text-fg outline-none select-text";
</script>

<Modal title="Fix song names" onclose={() => onclose(false)}>
  {#if status === "reading"}
    <p class="m-0 mb-1.5">Working out clean names for {paths.length} song{paths.length === 1 ? "" : "s"}...</p>
  {:else if error}
    <p class="m-0 mb-1.5 text-magenta"><LinkText text={error} /></p>
  {:else if rows.length === 0}
    <p class="m-0 mb-1.5">Every song here already has a clean name.</p>
  {:else}
    <p class="m-0 mb-1.5 text-sm text-dim">Untick a song to leave it as it is. CHECK marks a name that was partly a guess.</p>
    {#if rows.some((r) => needsAllFiles(r.error))}
      <AllFilesButton
        onallowed={() => {
          rows.forEach((r) => (r.error = ""));
          void apply();
        }}
      />
    {/if}
    <div class="flex max-h-[55vh] flex-col gap-1.5 overflow-y-auto">
      {#each rows as row (row.path)}
        <div class="border-b border-edge-dark pb-1.5">
          <label class="flex items-center gap-1.5 text-sm">
            <input type="checkbox" class="accent-cyan" bind:checked={row.use} />
            <span class="min-w-0 flex-1 truncate text-dim" title={row.file}>{row.file}</span>
            {#if !row.sure}<span class="text-magenta">CHECK</span>{/if}
          </label>
          <div class="mt-1 flex gap-1">
            <input class={field} bind:value={row.title} aria-label="Title for {row.file}" placeholder="Title" />
            <input class={field} bind:value={row.artist} aria-label="Artist for {row.file}" placeholder="Unknown artist" />
          </div>
          {#if row.error}<div class="mt-0.5 text-sm text-magenta"><LinkText text={row.error} /></div>{/if}
        </div>
      {/each}
    </div>
  {/if}
  {#snippet buttons()}
    <button class="btn" onclick={() => onclose(false)}>CLOSE</button>
    {#if rows.length > 0}
      <button class="btn" onclick={apply} disabled={status !== "ready" || !rows.some((r) => r.use)}>{status === "saving" ? "SAVING..." : "APPLY"}</button>
    {/if}
  {/snippet}
</Modal>
