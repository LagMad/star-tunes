<script lang="ts">
  import { onMount } from "svelte";
  import { dock, registerDock } from "./dock.svelte";
  import FullLayout from "./FullLayout.svelte";
  import { hub, startHost } from "./hub.svelte";
  import { registerHostCommands } from "./hostCommands";
  import MiniPlayer from "./MiniPlayer.svelte";
  import Modal from "./Modal.svelte";
  import { applyMode } from "./mode";
  import { session } from "./session.svelte";
  import { keyToAction, SHORTCUTS } from "./shortcuts";
  import Sky from "./Sky.svelte";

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
    <p>A tiny space-themed music player. FULL shows everything in one window; MINI is an iPod-style player that opens the rest as snap-together windows.</p>
    <table>
      <tbody>
        {#each SHORTCUTS as s}
          <tr><th>{s.keys}</th><td>{s.does}</td></tr>
        {/each}
      </tbody>
    </table>
    <p class="credit">Icons: Windows 95 Plus icon packs by aconfuseddragon (CC BY 4.0).</p>
    {#snippet buttons()}
      <button class="btn" onclick={() => (aboutOpen = false)}>OK</button>
    {/snippet}
  </Modal>
{/if}

<style>
  p {
    margin: 0 0 8px;
  }
  table {
    width: 100%;
    margin-bottom: 8px;
    border-collapse: collapse;
    font-size: 11px;
  }
  th {
    width: 110px;
    padding: 2px 8px 2px 0;
    text-align: left;
    font-weight: 400;
    color: var(--cyan);
    vertical-align: top;
  }
  td {
    padding: 2px 0;
  }
  .credit {
    font-size: 11px;
    color: var(--dim);
  }
</style>
