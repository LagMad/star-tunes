<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { hub } from "$lib/core/hub.svelte";
  import LinkText from "$lib/ui/LinkText.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import AllFilesButton from "$lib/library/AllFilesButton.svelte";
  import { needsAllFiles } from "$lib/library/allFiles";

  // Edit a song's details by hand: they're written into the file's tags (edit_song in titles.rs), and the file is
  // renamed to "Artist - Title" to match. `onclose` gets the song's new path when it was saved.
  let { path, onclose }: { path: string; onclose: (saved: string | null) => void } = $props();

  type Details = { title: string | null; artist: string | null; album: string | null; album_artist: string | null; genre: string | null; year: number | null; track: number | null };

  let form = $state({ title: "", artist: "", album: "", album_artist: "", genre: "", year: "", track: "" });
  let status = $state<"reading" | "ready" | "saving">("reading");
  let error = $state("");

  const fileName = $derived(path.slice(Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\")) + 1));

  onMount(async () => {
    try {
      const d = await invoke<Details>("song_details", { path });
      form = {
        title: d.title ?? fileName.replace(/\.[^.]+$/, ""),
        artist: d.artist ?? "",
        album: d.album ?? "",
        album_artist: d.album_artist ?? "",
        genre: d.genre ?? "",
        year: d.year ? String(d.year) : "",
        track: d.track ? String(d.track) : "",
      };
    } catch (e) {
      error = String(e);
    }
    status = "ready";
  });

  // A number field left empty (or not a number) is removed from the file.
  const number = (text: string, max: number) => {
    const n = Number.parseInt(text.trim(), 10);
    return Number.isFinite(n) && n > 0 && n <= max ? n : null;
  };

  async function save() {
    if (!form.title.trim()) return void (error = "The song needs a title.");
    status = "saving";
    error = "";
    try {
      const details = {
        title: form.title,
        artist: form.artist,
        album: form.album,
        album_artist: form.album_artist,
        genre: form.genre,
        year: number(form.year, 9999),
        track: number(form.track, 9999),
      };
      const to = await invoke<string>("edit_song", { path, details });
      if (to !== path) await hub.run("renamePath", path, to); // the queue and playlists follow the file
      onclose(to);
    } catch (e) {
      error = String(e);
      status = "ready";
    }
  }

  const fields: [keyof typeof form, string, string][] = [
    ["title", "TITLE", "Title"],
    ["artist", "ARTIST", "Unknown artist"],
    ["album", "ALBUM", ""],
    ["album_artist", "ALBUM ARTIST", ""],
    ["genre", "GENRE", ""],
    ["year", "YEAR", ""],
    ["track", "TRACK", ""],
  ];
  const input = "sunken min-w-0 flex-1 [font:inherit] px-1.5 py-1 text-fg outline-none select-text";
</script>

<Modal title="Edit details" onclose={() => onclose(null)}>
  <p class="m-0 mb-1.5 truncate text-sm text-dim" title={path}>{fileName}</p>
  {#if status === "reading"}
    <p class="m-0 mb-1.5">Reading the song...</p>
  {:else}
    <form
      id="song-editor"
      class="flex flex-col gap-1"
      onsubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      {#each fields as [key, label, placeholder] (key)}
        <label class="flex items-center gap-1.5">
          <span class="w-[92px] flex-none text-sm text-dim">{label}</span>
          <input class={input} bind:value={form[key]} {placeholder} inputmode={key === "year" || key === "track" ? "numeric" : undefined} />
        </label>
      {/each}
    </form>
    <p class="m-0 mt-1.5 text-sm text-dim">The file is renamed to "Artist - Title" to match.</p>
  {/if}
  {#if error}<p class="m-0 mt-1.5 text-sm text-magenta"><LinkText text={error} /></p>{/if}
  {#if needsAllFiles(error)}<AllFilesButton onallowed={save} />{/if}
  {#snippet buttons()}
    <button class="btn" onclick={() => onclose(null)}>CANCEL</button>
    <button class="btn" type="submit" form="song-editor" disabled={status !== "ready"}>{status === "saving" ? "SAVING..." : "SAVE"}</button>
  {/snippet}
</Modal>
