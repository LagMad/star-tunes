<script lang="ts">
  import { onMount } from "svelte";
  import { dock, registerDock } from "./dock.svelte";
  import FullLayout from "./FullLayout.svelte";
  import { hub, startHost } from "$lib/core/hub.svelte";
  import { registerHostCommands } from "$lib/core/hostCommands";
  import MiniPlayer from "$lib/player/MiniPlayer.svelte";
  import VideoFullscreen from "$lib/player/VideoFullscreen.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { isMobile } from "$lib/core/platform";
  import MobileSheet from "./MobileSheet.svelte";
  import { startPhoneBridge } from "$lib/player/phoneBridge.svelte";
  import { linkFromShare, sharedLink } from "$lib/library/shared.svelte";
  import type { ModuleName } from "./modules";
  import { applyMode } from "./mode";
  import { session } from "$lib/core/session.svelte";
  import { settings } from "$lib/core/settings.svelte";
  import { applyTheme } from "$lib/core/theme";
  import { keyToAction, SHORTCUTS } from "$lib/player/shortcuts";
  import Sky from "$lib/ui/Sky.svelte";

  let aboutOpen = $state(false);

  // Phone only: the module shown full-screen over the player. It takes a history entry, so the
  // phone's Back button closes it instead of leaving the app.
  let sheet = $state<ModuleName | null>(null);
  function openSheet(name: ModuleName) {
    history.pushState({ sheet: name }, "");
    sheet = name;
  }
  const closeSheet = () => history.back();

  // Phone only: the video over the whole screen. Like a sheet, Back closes it.
  let fullVideo = $state(false);
  function openFullVideo() {
    history.pushState({ fullVideo: true }, "");
    fullVideo = true;
  }

  /** Phone only: pick up a link shared to the app (YouTube's Share) and show it in Links & Downloads. */
  async function checkShared() {
    const text = await invoke<string | null>("take_shared_text").catch(() => null);
    if (!text) return;
    sharedLink.text = linkFromShare(text);
    if (sheet === null) openSheet("dropper");
    else sheet = "dropper"; // already on a page: swap it, keeping the one Back entry
  }

  onMount(() => {
    let stopHost: (() => void) | undefined;
    const stopPhone = startPhoneBridge();
    void (async () => {
      registerHostCommands();
      if (!isMobile) registerDock();
      try {
        stopHost = await startHost();
      } catch (e) {
        console.error("Pop-out windows won't be able to reach the player", e);
      }
      await session.load();
      if (isMobile) return void checkShared(); // no window modes or pop-outs to set up; maybe opened by a share
      // "Start in" overrides the mode the app was closed in.
      if (settings.data.startMode !== "last") session.mode = settings.data.startMode;
      try {
        await dock.init();
        if (session.mode === "mini") {
          await applyMode("mini", true);
          await new Promise((resolve) => setTimeout(resolve, 250)); // let the window settle so pop-outs line up with it
          await dock.restore();
        }
      } catch (e) {
        console.error("Couldn't set up the window layout", e);
      } finally {
        dock.activate(); // only now may window changes overwrite the saved layout
      }
    })();
    return () => {
      stopHost?.();
      stopPhone();
    };
  });

  // Remember everything shortly after it changes.
  $effect(() => {
    if (!session.ready) return; // never overwrite the saved session with the empty startup state
    JSON.stringify(session.snapshot()); // reading it all is what makes this re-run on any change
    const timer = setTimeout(() => void session.save().catch(() => {}), 600);
    return () => clearTimeout(timer);
  });

  $effect(() => applyTheme(settings.data));

  // The tray and the startup entry belong to Windows, so the Rust side carries these two out.
  // Waiting for the saved session avoids switching them off just because nothing was loaded yet.
  // (Derived values only notify when they really change, so dragging a color doesn't call Rust.)
  const inBackground = $derived(settings.data.runInBackground);
  const onStartup = $derived(settings.data.openOnStartup);
  $effect(() => {
    if (!session.ready) return;
    void invoke("set_run_in_background", { enabled: inBackground }).catch((e) => console.error(e));
  });
  $effect(() => {
    if (!session.ready) return;
    void invoke("set_open_on_startup", { enabled: onStartup }).catch((e) => console.error(e));
  });

  const toMini = () => applyMode("mini").catch((e) => console.error(e));
  const toFull = () => applyMode("full").catch((e) => console.error(e));

  function onkeydown(e: KeyboardEvent) {
    const action = keyToAction(e);
    if (!action) return;
    e.preventDefault();
    void hub.run("shortcut", action);
  }
</script>

<svelte:window {onkeydown} onpopstate={() => ((sheet = null), (fullVideo = false))} />
<!-- A share from another app brings this app to the front. -->
<svelte:document onvisibilitychange={() => isMobile && document.visibilityState === "visible" && void checkShared()} />

<Sky />
<!-- Hidden on a phone too: the player's audio and video live inside it. -->
<FullLayout hidden={session.mode === "mini" || isMobile} onabout={() => (aboutOpen = true)} onmini={toMini} />
{#if isMobile}
  <MiniPlayer onabout={() => (aboutOpen = true)} onmodule={openSheet} onfullscreen={openFullVideo} />
  {#if sheet}<MobileSheet name={sheet} onclose={closeSheet} />{/if}
  {#if fullVideo}<VideoFullscreen onclose={() => history.back()} />{/if}
{:else if session.mode === "mini"}
  <MiniPlayer onabout={() => (aboutOpen = true)} onfull={toFull} />
{/if}

{#if aboutOpen}
  <Modal title="STAR PLAYER" onclose={() => (aboutOpen = false)}>
    <p class="m-0 mb-2">A tiny space-themed music player. FULL shows everything in one window; MINI is an iPod-style player that opens the rest as snap-together windows.</p>
    <table class="mb-2 w-full border-collapse text-sm">
      <tbody>
        {#each SHORTCUTS as s}
          <tr><th class="w-[110px] py-0.5 pr-2 pl-0 text-left align-top font-normal text-cyan">{s.keys}</th><td class="px-0 py-0.5">{s.does}</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="m-0 mb-2 text-sm text-dim">Icons: Windows 95 Plus icon packs by aconfuseddragon (CC BY 4.0).</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (aboutOpen = false)}>OK</button>
    {/snippet}
  </Modal>
{/if}
