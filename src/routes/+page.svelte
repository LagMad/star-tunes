<script lang="ts">
  import { isHost, label } from "$lib/hub.svelte";
  import MainWindow from "$lib/MainWindow.svelte";
  import ModuleWindow from "$lib/ModuleWindow.svelte";
  import { isModuleName } from "$lib/modules";

  // A pop-out window is named "mod-<module>", which is more dependable than the ?m= in its address.
  // The main window must never be built twice: two players would both answer every request.
  const fromLabel = label.startsWith("mod-") ? label.slice(4) : null;
  const module = fromLabel ?? new URLSearchParams(location.search).get("m");
</script>

{#if isModuleName(module)}
  <ModuleWindow name={module} />
{:else if isHost}
  <MainWindow />
{/if}
