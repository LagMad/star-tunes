// Recognizes which music platform a pasted or dropped link belongs to.
// To support another platform later, add a branch in `parseLink` that returns its own provider.

export type Provider = "youtube" | "youtube-music";

interface LinkBase {
  provider: Provider;
  /** Human-readable platform name, e.g. "YouTube Music". */
  label: string;
}

export type ParsedLink =
  | (LinkBase & { kind: "video"; videoId: string })
  | (LinkBase & { kind: "playlist"; listId: string });

export type ParseResult = { ok: true; link: ParsedLink } | { ok: false; reason: string };

const VIDEO_ID = /^[\w-]{11}$/;
const LIST_ID = /^[\w-]{13,}$/;
const LABELS: Record<Provider, string> = { youtube: "YouTube", "youtube-music": "YouTube Music" };

function isHost(host: string, domain: string): boolean {
  return host === domain || host.endsWith("." + domain);
}

/** The link YouTube needs to list a playlist's videos. */
export function playlistUrl(listId: string): string {
  return `https://www.youtube.com/playlist?list=${listId}`;
}

export function videoUrl(videoId: string): string {
  return `https://www.youtube.com/watch?v=${videoId}`;
}

export function parseLink(raw: string): ParseResult {
  // Dropped links can arrive as a "text/uri-list" (comment lines start with #) or plain text.
  const first = raw
    .split(/\r?\n/)
    .map((l) => l.trim())
    .find((l) => l && !l.startsWith("#"));
  if (!first) return { ok: false, reason: "That drop didn't contain a link." };

  let url: URL;
  try {
    url = new URL(/^[a-z][a-z0-9+.-]*:\/\//i.test(first) ? first : "https://" + first);
  } catch {
    return { ok: false, reason: "That doesn't look like a link." };
  }
  if (url.protocol !== "https:" && url.protocol !== "http:") {
    return { ok: false, reason: "Only web links are supported." };
  }

  const host = url.hostname.toLowerCase();
  let provider: Provider;
  let id: string | null = null;

  if (host === "youtu.be") {
    provider = "youtube";
    id = url.pathname.split("/")[1] ?? null;
  } else if (isHost(host, "youtube.com") || isHost(host, "youtube-nocookie.com")) {
    provider = host === "music.youtube.com" ? "youtube-music" : "youtube";
    const [, kind, segment] = url.pathname.split("/");
    if (kind === "playlist") return parsePlaylist(provider, url.searchParams.get("list"));
    if (kind === "watch") id = url.searchParams.get("v");
    else if (kind === "shorts" || kind === "embed" || kind === "live" || kind === "v") id = segment ?? null;
  } else {
    return { ok: false, reason: "Unsupported link. Only YouTube and YouTube Music work for now." };
  }

  if (!id || !VIDEO_ID.test(id)) return { ok: false, reason: "Couldn't find a video in that link." };
  return { ok: true, link: { provider, label: LABELS[provider], kind: "video", videoId: id } };
}

function parsePlaylist(provider: Provider, listId: string | null): ParseResult {
  if (!listId || !LIST_ID.test(listId)) return { ok: false, reason: "Couldn't find a playlist in that link." };
  // "RD..." lists are auto-generated mixes that never end; "WL" and "LL" are private to your account.
  if (listId.startsWith("RD")) return { ok: false, reason: "YouTube mixes aren't supported. Drop a playlist or a single song." };
  return { ok: true, link: { provider, label: LABELS[provider], kind: "playlist", listId } };
}
