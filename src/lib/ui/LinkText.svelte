<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";

  // Text in which every web address is a link that opens in the browser (a song's comment, an error message, ...).
  let { text }: { text: string } = $props();

  // Addresses end at a space or a closing bracket or quote; a full stop or comma right after one isn't part of it.
  const URL = /https?:\/\/[^\s<>"'()[\]{}]+/g;

  const parts = $derived.by(() => {
    const out: { text: string; url?: string }[] = [];
    let at = 0;
    for (const m of text.matchAll(URL)) {
      const url = m[0].replace(/[.,;:!?]+$/, "");
      if (m.index > at) out.push({ text: text.slice(at, m.index) });
      out.push({ text: url, url });
      at = m.index + url.length;
    }
    if (at < text.length) out.push({ text: text.slice(at) });
    return out;
  });

  function open(e: MouseEvent, url: string) {
    e.preventDefault();
    e.stopPropagation(); // a link inside a row shouldn't also pick the row
    void openUrl(url).catch((err: unknown) => console.error("Couldn't open the link", err));
  }
</script>

{#each parts as part}{#if part.url}<a class="text-cyan underline [word-break:break-all] hover:text-lime" href={part.url} title={part.url} onclick={(e) => open(e, part.url!)}>{part.text}</a>{:else}{part.text}{/if}{/each}
