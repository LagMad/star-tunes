<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import type { JobKind } from "./downloads.svelte";
  import { hub } from "./hub.svelte";
  import Modal from "./Modal.svelte";
  import { parseLink, playlistUrl } from "./providers";

  type Playlist = { title: string; entries: { id: string; title: string }[] };

  let hot = $state(false);
  let text = $state("");
  let busy = $state(false);
  let status = $state<{ ok: boolean; msg: string } | null>(null);
  let confirm = $state<{ playlist: Playlist; kind: JobKind } | null>(null);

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
    succeed(`Saving ${playlist.entries.length} songs into Library\\${playlist.title}. See Downloads.`);
  }

  function ondrop(e: DragEvent) {
    e.preventDefault();
    hot = false;
    const dt = e.dataTransfer;
    void play(dt?.getData("text/uri-list") || dt?.getData("text/plain") || "");
  }

  async function onsubmit(e: SubmitEvent) {
    e.preventDefault();
    if (text.trim() && (await play(text))) text = "";
  }
</script>

<div class="dropper">
  <div
    class="zone sunken"
    class:hot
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
    <div class="big">{hot ? "RELEASE!" : "DROP A LINK HERE"}</div>
    <div class="hint">A YouTube or YouTube Music song or playlist link</div>
  </div>

  <form class="paste" {onsubmit}>
    <input class="sunken" bind:value={text} placeholder="...or paste a link" aria-label="Paste a link" />
    <button class="btn" type="submit" disabled={busy}>PLAY</button>
  </form>

  <div class="save">
    <button class="btn" onclick={() => save("audio")} disabled={busy}>SAVE AUDIO (MP3)</button>
    <button class="btn" onclick={() => save("video")} disabled={busy}>SAVE VIDEO (MP4)</button>
  </div>

  {#if status}
    <div class="status" class:err={!status.ok}>{status.msg}</div>
  {/if}
</div>

{#if confirm}
  {@const { playlist, kind } = confirm}
  <Modal title="Save playlist" onclose={() => (confirm = null)}>
    <p>Save {playlist.entries.length} songs from "{playlist.title}" as {kind === "audio" ? "MP3" : "MP4"}?</p>
    <p class="note">They go into Library\{playlist.title}, two at a time. You can cancel the ones still waiting in Downloads.</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (confirm = null)}>CANCEL</button>
      <button class="btn" onclick={saveAll}>SAVE ALL</button>
    {/snippet}
  </Modal>
{/if}

<style>
  .dropper {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .zone {
    height: 72px;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 6px;
    border: 4px dashed var(--cyan);
    text-align: center;
  }
  .zone.hot {
    border-color: var(--magenta);
    background: var(--panel);
  }
  .big {
    font-size: 14px;
    color: var(--lime);
  }
  .hint {
    font-size: 11px;
    color: var(--dim);
  }
  .paste,
  .save {
    display: flex;
    gap: 4px;
  }
  input {
    flex: 1;
    min-width: 0;
    padding: 4px 6px;
    font: inherit;
    color: var(--text);
    outline: none;
    user-select: text;
  }
  input:focus {
    border-color: var(--edge-dark) var(--cyan) var(--cyan) var(--edge-dark);
  }
  button:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .status {
    font-size: 11px;
    color: var(--lime);
    word-break: break-word;
  }
  .status.err {
    color: var(--magenta);
  }
  p {
    margin: 0 0 6px;
  }
  .note {
    font-size: 11px;
    color: var(--dim);
  }
</style>
