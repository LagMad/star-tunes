<script lang="ts">
  // Pixel "loop" arrows; in "one" mode a 1 sits in the middle. Takes its color from the button.
  let { mode, size = 16 }: { mode: "off" | "all" | "one"; size?: number } = $props();
</script>

<svg width={size} height={size} viewBox="0 0 16 16" shape-rendering="crispEdges" fill="currentColor" aria-hidden="true">
  <!-- top: left side up, then right, arrow pointing right -->
  <rect x="2" y="2" width="2" height="4" />
  <rect x="2" y="2" width="9" height="2" />
  <polygon points="11,0 15,3 11,6" />
  <!-- bottom: right side down, then left, arrow pointing left -->
  <rect x="12" y="10" width="2" height="4" />
  <rect x="5" y="12" width="9" height="2" />
  <polygon points="5,10 1,13 5,16" />
  {#if mode === "one"}
    <rect x="8" y="6" width="2" height="5" />
    <rect x="6" y="7" width="2" height="2" />
  {/if}
</svg>
