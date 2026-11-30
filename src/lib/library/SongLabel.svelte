<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import Icon from "$lib/ui/Icon.svelte";
  import { isMobile } from "$lib/core/platform";
  import { formatLength, showsArtist, showsLength, showsPicture, type ListView } from "./listView";
  import { songInfo, whenVisible } from "./songInfo.svelte";
  import { withoutArtist } from "$lib/player/media";

  // The inside of a song row in Browse, All Songs and Playlists: picture, title, artist and length, as the
  // list view asks. Anything the caller doesn't know yet is read from the file once the row is on screen.
  let {
    title,
    view,
    path,
    thumb,
    artist,
    duration,
    videoId,
    icon = "audio_music_file",
    iconSrc,
  }: {
    title: string;
    view: ListView;
    /** The song file. Without one (a YouTube song) nothing can be read from disk. */
    path?: string;
    /** A picture already known, such as the .jpg next to the file. */
    thumb?: string | null;
    artist?: string | null;
    duration?: number;
    videoId?: string;
    icon?: string;
    /** A custom icon picked with "Change icon...", shown when there is no picture. */
    iconSrc?: string;
  } = $props();

  // Rows stay mounted when the view changes, so "on screen" is remembered and the details are fetched
  // whenever the view starts needing them, not only the first time the row appears.
  let onScreen = $state(false);

  const info = $derived(path ? songInfo.get(path) : undefined);
  const picture = $derived.by(() => {
    if (videoId) return `https://i.ytimg.com/vi/${videoId}/default.jpg`;
    const file = thumb ?? info?.art;
    return file ? convertFileSrc(file) : null;
  });
  const who = $derived(artist !== undefined ? artist : info?.artist);
  const length = $derived(duration !== undefined ? duration : info?.duration);
  const needsFile = $derived(
    !!path && ((showsPicture(view) && !thumb) || (showsArtist(view) && artist === undefined) || (showsLength(view) && duration === undefined)),
  );
  $effect(() => {
    if (onScreen && needsFile && path) songInfo.want(path);
  });
  // With the artist on its own line, the title doesn't repeat it ("Sam Smith - Lay Me Down" shows as "Lay Me Down").
  const shownTitle = $derived(showsArtist(view) ? withoutArtist(title, who) : title);
  const sub = $derived(
    [showsArtist(view) ? (who ?? (artist === undefined && !info ? "" : "Unknown artist")) : "", showsLength(view) && length ? formatLength(length) : ""].filter(Boolean).join(" · "),
  );
</script>

<span class="flex min-w-0 flex-1 items-center gap-2" use:whenVisible={() => (onScreen = true)}>
  {#if showsPicture(view)}
    <span class={["sunken flex flex-none items-center justify-center overflow-hidden p-0", isMobile ? "h-10 w-10" : "h-8 w-8"]}>
      {#if picture}
        <img class="h-full w-full object-cover [image-rendering:auto]" src={picture} alt="" loading="lazy" draggable="false" />
      {:else}
        <Icon name={icon} src={iconSrc} size={isMobile ? 24 : 20} />
      {/if}
    </span>
  {/if}
  <span class="flex min-w-0 flex-1 flex-col">
    <span class="truncate" title={title}>{shownTitle}</span>
    {#if sub}<span class="truncate text-sm opacity-70">{sub}</span>{/if}
  </span>
</span>
