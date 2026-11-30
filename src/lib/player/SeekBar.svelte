<script lang="ts">
  import { formatTime, player } from "./playback.svelte";

  let barEl: HTMLDivElement;

  // While the knob is held: where it is, in seconds. The song follows it as it moves (like YouTube), and the bar and
  // the time show this instead of the player's own clock, which lags behind each jump.
  let dragTime = $state<number | null>(null);
  const shownTime = $derived(dragTime ?? player.time);
  const progress = $derived(player.duration ? Math.min(100, (shownTime / player.duration) * 100) : 0);

  const timeAt = (clientX: number) => {
    const rect = barEl.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - rect.left) / rect.width)) * player.duration;
  };

  // Seeking on every pointer move would flood the player; a few times a second keeps up with the finger.
  let lastSeek = 0;
  function follow(seconds: number, final: boolean) {
    dragTime = seconds;
    const now = performance.now();
    if (final || now - lastSeek > 120) {
      lastSeek = now;
      player.seek(seconds, final);
    }
  }

  // A finger moves the knob from where the song is, by as much as the finger moves, so it never covers the knob;
  // a tap without moving jumps to the tapped spot. The mouse grabs the knob at the pointer.
  let touch: { startX: number; startTime: number; moved: boolean } | null = null;
  const touchTime = (clientX: number) => {
    if (!touch) return timeAt(clientX);
    const shift = ((clientX - touch.startX) / barEl.getBoundingClientRect().width) * player.duration;
    return Math.min(player.duration, Math.max(0, touch.startTime + shift));
  };

  function press(e: PointerEvent) {
    if (!player.duration || (e.pointerType === "mouse" && e.button !== 0)) return;
    e.preventDefault();
    barEl.setPointerCapture(e.pointerId);
    if (e.pointerType === "touch") {
      touch = { startX: e.clientX, startTime: player.time, moved: false };
      dragTime = player.time; // the knob grows to show it's held, but stays put
    } else {
      touch = null;
      follow(timeAt(e.clientX), false);
    }
  }
  function move(e: PointerEvent) {
    if (dragTime === null) return;
    if (touch && !touch.moved) {
      if (Math.abs(e.clientX - touch.startX) < 6) return; // still a tap
      touch.moved = true;
    }
    follow(touchTime(e.clientX), false);
  }
  function release(e: PointerEvent) {
    if (dragTime === null) return;
    const tapped = touch && !touch.moved;
    player.seek(tapped ? timeAt(e.clientX) : touchTime(e.clientX), true); // where it was let go, or the tapped spot
    dragTime = null;
    touch = null;
  }
</script>

<div class="flex items-center gap-2 text-sm">
  <span class="tabular-nums">{formatTime(shownTime)}</span>
  <!-- The touch area is taller than the bar it draws, so it's easy to grab on a phone; dragging doesn't scroll the page. -->
  <div
    class="flex flex-1 cursor-pointer touch-none items-center py-1.5"
    bind:this={barEl}
    onpointerdown={press}
    onpointermove={move}
    onpointerup={release}
    onpointercancel={release}
    role="slider"
    tabindex="0"
    aria-label="Seek"
    aria-valuemin={0}
    aria-valuemax={Math.round(player.duration)}
    aria-valuenow={Math.round(shownTime)}
    aria-valuetext={formatTime(shownTime)}
    onkeydown={(e) => {
      // Handled here, so the window-wide shortcut doesn't seek a second time.
      if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
      e.stopPropagation();
      e.preventDefault();
      player.seekBy(e.key === "ArrowRight" ? 5 : -5);
    }}
  >
    <div class="sunken relative h-3.5 flex-1">
      <div class="h-full bg-magenta" style="width:{progress}%"></div>
      {#if player.duration}
        <!-- The knob: a square pixel, bigger while held. -->
        <div
          class={["pointer-events-none absolute top-1/2 -translate-x-1/2 -translate-y-1/2 border-2 border-space bg-fg", dragTime !== null ? "h-5 w-5" : "h-4 w-3"]}
          style="left:{progress}%"
        ></div>
      {/if}
    </div>
  </div>
  <span class="tabular-nums">{formatTime(player.duration)}</span>
</div>
