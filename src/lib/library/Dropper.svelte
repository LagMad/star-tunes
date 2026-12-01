<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { JobKind } from "./downloads.svelte";
  import { hub } from "$lib/core/hub.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import { parseLink, playlistUrl } from "./providers";
  import { sharedLink } from "./shared.svelte";
  import SearchResults, { type Found } from "./SearchResults.svelte";

  type Playlist = { title: string; entries: { id: string; title: string }[] };

  let hot = $state(false);
  let text = $state("");
  let busy = $state(false);
  let status = $state<{ ok: boolean; msg: string } | null>(null);
  let confirm = $state<{ playlist: Playlist; kind: JobKind } | null>(null);
  let results = $state<Found[]>([]);

  /** Search YouTube for what's typed (anything that isn't a link). */
  async function search() {
    const query = text.trim();
    if (!query) return fail("Type something to search for.");
    busy = true;
    succeed(`Searching YouTube for "${query}"...`);
    try {
      results = await invoke<Found[]>("search_youtube", { query });
      if (results.length === 0) fail("Nothing found. Try other words.");
      else succeed(`Top ${results.length} results. Tap one to play it.`);
    } catch (e) {
      fail(String(e));
    } finally {
      busy = false;
    }
  }

  const action = "btn disabled:cursor-default disabled:opacity-50";

  let root: HTMLDivElement;

  // A link shared from YouTube's Share menu lands in the link box, ready for PLAY or SAVE. On a phone the
  // Full layout stays mounted but hidden (it holds the player), with a link box of its own that must not take it.
  $effect(() => {
    if (!sharedLink.text || root.closest("[inert]")) return;
    text = sharedLink.text;
    sharedLink.text = "";
    succeed("Link received. Tap PLAY, SAVE AUDIO or SAVE VIDEO.");
  });

  const fail = (msg: string) => (status = { ok: false, msg });
  const succeed = (msg: string) => (status = { ok: true, msg });

  /** Ask YouTube which videos are in a playlist (nothing is downloaded). */
  async function readPlaylist(listId: string): Promise<Playlist | null> {
    busy = true;
    succeed("Reading the playlist...");
    try {
      return await invoke<Playlist>("playlist_info", { url: playlistUrl(listId) });
    } catch (e) {
      fail(String(e));
      return null;
    } finally {
      busy = false;
    }
  }

  /** Returns true if the link was recognized and started playing. */
  async function play(raw: string): Promise<boolean> {
    const result = parseLink(raw);
    if (!result.ok) {
      fail(result.reason);
      return false;
    }
    const { link } = result;
    if (link.kind === "video") {
      succeed(`Detected ${link.label}. Playing it now.`);
      await hub.run("enqueue", [{ title: `${link.label} video`, videoId: link.videoId }], true);
      return true;
    }
    const playlist = await readPlaylist(link.listId);
    if (!playlist) return false;
    await hub.run("enqueue", playlist.entries.map((e) => ({ title: e.title, videoId: e.id })), true);
    succeed(`Detected a ${link.label} playlist: ${playlist.entries.length} songs from "${playlist.title}". Playing now.`);
    return true;
  }

  /** Save to the library: the pasted link if there is one, otherwise what's playing now. */
  async function save(kind: JobKind) {
    const source = text.trim();
    if (source) {
      const result = parseLink(source);
      if (!result.ok) return fail(result.reason);
      text = "";
      if (result.link.kind === "playlist") {
        const playlist = await readPlaylist(result.link.listId);
        if (playlist) confirm = { playlist, kind }; // saving many songs deserves a second look
        return;
      }
      await hub.run("queueDownloads", [{ videoId: result.link.videoId, title: `${result.link.label} video` }], kind);
    } else if (hub.current?.videoId) {
      await hub.run("queueDownloads", [{ videoId: hub.current.videoId, title: hub.current.title }], kind);
    } else {
      return fail("Paste a link or play a YouTube song first.");
    }
    succeed(`Saving the ${kind} to your Library...`);
  }

  async function saveAll() {
    if (!confirm) return;
    const { playlist, kind } = confirm;
    confirm = null;
    await hub.run("queueDownloads", playlist.entries.map((e) => ({ videoId: e.id, title: e.title })), kind, playlist.title);
    succeed(`Saving ${playlist.entries.length} songs into Library\\${playlist.title}. Progress shows below.`);
  }

  function ondrop(e: DragEvent) {
    e.preventDefault();
    hot = false;
    const dt = e.dataTransfer;
    void play(dt?.getData("text/uri-list") || dt?.getData("text/plain") || "");
  }

  // Enter plays a link, and searches for anything else.
  async function onsubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!text.trim()) return;
    if (!parseLink(text).ok) return void search();
    if (await play(text)) text = "";
  }
</script>

<div class="flex min-h-0 flex-col gap-1.5" bind:this={root}>
  <div
    class={["sunken flex h-[72px] flex-col items-center justify-center gap-1.5 border-4 border-dashed text-center", hot ? "border-magenta bg-panel" : "border-cyan"]}
    role="region"
    aria-label="Drop a link here"
    ondragenter={(e) => {
      e.preventDefault();
      hot = true;
    }}
    ondragover={(e) => e.preventDefault()}
    ondragleave={() => (hot = false)}
    {ondrop}
  >
    <div class="text-[14px] text-lime">{hot ? "RELEASE!" : "DROP A LINK HERE"}</div>
    <div class="text-sm text-dim">A YouTube or YouTube Music song or playlist link</div>
  </div>

  <form class="flex gap-1" {onsubmit}>
    <input
      class="sunken min-w-0 flex-1 [font:inherit] px-1.5 py-1 text-fg outline-none select-text focus:[border-color:var(--edge-dark)_var(--cyan)_var(--cyan)_var(--edge-dark)]"
      bind:value={text}
      placeholder="...or paste a link, or search YouTube"
      aria-label="Paste a link or search YouTube"
    />
    <button class={action} type="button" onclick={search} disabled={busy}>SEARCH</button>
    <button class={action} type="submit" disabled={busy}>PLAY</button>
  </form>

  <div class="flex gap-1">
    <button class={action} onclick={() => save("audio")} disabled={busy}>SAVE AUDIO (MP3)</button>
    <button class={action} onclick={() => save("video")} disabled={busy}>SAVE VIDEO (MP4)</button>
  </div>

  {#if status}
    <div class={["text-sm [word-break:break-word]", status.ok ? "text-lime" : "text-magenta"]}>{status.msg}</div>
  {/if}

  {#if results.length > 0}
    <SearchResults {results} onsaved={succeed} />
  {/if}
</div>

{#if confirm}
  {@const { playlist, kind } = confirm}
  <Modal title="Save playlist" onclose={() => (confirm = null)}>
    <p class="m-0 mb-1.5">Save {playlist.entries.length} songs from "{playlist.title}" as {kind === "audio" ? "MP3" : "MP4"}?</p>
    <p class="m-0 mb-1.5 text-sm text-dim">They go into Library\{playlist.title}, two at a time. You can cancel the ones still waiting in the list below.</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (confirm = null)}>CANCEL</button>
      <button class="btn" onclick={saveAll}>SAVE ALL</button>
    {/snippet}
  </Modal>
{/if}
