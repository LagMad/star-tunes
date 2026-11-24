<script lang="ts">
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import DownloadList from "./DownloadList.svelte";
  import Dropper from "./Dropper.svelte";

  // Getting music in: paste or drop a link, and below it the downloads that link started (shown once there are any).
</script>

<div class="flex min-h-0 flex-1 flex-col gap-1.5">
  <Dropper />
  {#if hub.jobs.length > 0}
    <!-- Capped so a long playlist scrolls instead of growing the panel; on a phone the page itself is the limit. -->
    <div class={["flex min-h-0 flex-col", !isMobile && "max-h-[220px]"]}>
      <DownloadList />
    </div>
  {/if}
</div>
