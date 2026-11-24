<script lang="ts">
  import { onMount } from "svelte";
  import { dock, registerDock } from "./dock.svelte";
  import FullLayout from "./FullLayout.svelte";
  import { hub, startHost } from "$lib/core/hub.svelte";
  import { registerHostCommands } from "$lib/core/hostCommands";
  import MiniPlayer from "$lib/player/MiniPlayer.svelte";
  import Modal from "$lib/ui/Modal.svelte";
  import { invoke } from "@tauri-apps/api/core";
  import { applyMode } from "./mode";
  import { session } from "$lib/core/session.svelte";
  import { settings } from "$lib/core/settings.svelte";
  import { applyTheme } from "$lib/core/theme";
  import { keyToAction, SHORTCUTS } from "$lib/player/shortcuts";
  import Sky from "$lib/ui/Sky.svelte";

  let aboutOpen = $state(false);

  onMount(() => {
    let stopHost: (() => void) | undefined;
    void (async () => {
      registerHostCommands();
      registerDock();
      try {
        stopHost = await startHost();
      } catch (e) {
        console.error("Pop-out windows won't be able to reach the player", e);
      }
      await session.load();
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
    return () => stopHost?.();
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

<svelte:window {onkeydown} />

<Sky />
<FullLayout hidden={session.mode === "mini"} onabout={() => (aboutOpen = true)} onmini={toMini} />
{#if session.mode === "mini"}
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
