<script lang="ts">
  // Fixed pseudo-random star positions so the sky doesn't reshuffle on every render.
  const stars = Array.from({ length: 90 }, (_, i) => ({
    x: (i * 37.7) % 100,
    y: (i * 61.3 + (i % 7) * 11) % 100,
    big: i % 9 === 0,
    delay: (i % 5) * 0.7,
  }));
</script>

<div class="sky" aria-hidden="true">
  {#each stars as s}
    <i class:big={s.big} style="left:{s.x}%;top:{s.y}%;animation-delay:{s.delay}s"></i>
  {/each}
</div>

<style>
  .sky {
    position: fixed;
    inset: 0;
    background: var(--space);
  }
  i {
    position: absolute;
    width: 2px;
    height: 2px;
    background: #cfd8ff;
    animation: twinkle 3.5s steps(2, end) infinite;
  }
  i.big {
    width: 4px;
    height: 4px;
    background: var(--cyan);
  }
  @keyframes twinkle {
    50% {
      opacity: 0.25;
    }
  }
</style>
