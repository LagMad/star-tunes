<script lang="ts">
  import { onMount } from "svelte";
  import { player } from "./playback.svelte";

  let { src, allowVideo = true }: { src: string | null; allowVideo?: boolean } = $props();

  /** Turning the record one full turn moves the song this many seconds. */
  const SECONDS_PER_TURN = 3;
  /** How fast the record turns while the song plays (33 1/3 rpm), in degrees per second. */
  const PLAY_SPEED = 200;
  /** Fastest a flick can spin the record, in degrees per second. */
  const MAX_FLICK = 900;
  /** Letting go within this long without moving counts as a click, not a hold. */
  const CLICK_MS = 350;
  /** Seeking this often is smooth enough, and gentle on the audio. */
  const SEEK_EVERY_MS = 40;

  let box: HTMLDivElement;
  let angle = $state(0); // how far the record has turned, in degrees (clockwise is positive)
  let grabbing = $state(false);

  // Working state for the hand on the record; none of it needs to trigger a redraw.
  let held = false; // true once the hand has actually moved, as opposed to a plain click
  let wasPlaying = false;
  let lastPointerAngle = 0;
  let startX = 0;
  let startY = 0;
  let slack = 4; // how far the pointer may wander and still count as a click: more for a finger than a mouse
  let downAt = 0;
  let lastMoveAt = 0;
  let velocity = 0; // how fast the hand is turning the record, in degrees per second
  let spin = 0; // leftover speed from a flick, on top of the normal speed; it fades away
  let pendingSeek = 0; // seconds of scrubbing not yet applied to the song
  let lastSeekAt = 0;

  /** Where the pointer is around the record's centre, in degrees. Clockwise grows, as on screen. */
  function pointerAngle(e: PointerEvent): number {
    const r = box.getBoundingClientRect();
    return (Math.atan2(e.clientY - (r.top + r.height / 2), e.clientX - (r.left + r.width / 2)) * 180) / Math.PI;
  }

  function down(e: PointerEvent) {
    box.setPointerCapture(e.pointerId);
    grabbing = true;
    held = false;
    downAt = lastMoveAt = performance.now();
    startX = e.clientX;
    startY = e.clientY;
    slack = e.pointerType === "touch" ? 14 : 4;
    lastPointerAngle = pointerAngle(e);
    wasPlaying = player.playing;
    velocity = 0;
    spin = 0;
    pendingSeek = 0;
  }

  function move(e: PointerEvent) {
    if (!grabbing) return;
    if (!held) {
      if (Math.hypot(e.clientX - startX, e.clientY - startY) < slack) return; // still just a click
      held = true;
      if (wasPlaying) player.toggle(); // holding the record stops the song while you scrub
    }
    const now = performance.now();
    const a = pointerAngle(e);
    let turned = a - lastPointerAngle;
    if (turned > 180) turned -= 360; // crossed the 180 degree seam: take the short way round
    else if (turned < -180) turned += 360;
    lastPointerAngle = a;

    angle += turned;
    pendingSeek += (turned / 360) * SECONDS_PER_TURN;
    velocity = velocity * 0.6 + (turned / (Math.max(1, now - lastMoveAt) / 1000)) * 0.4;
    lastMoveAt = now;
  }

  function up() {
    if (!grabbing) return;
    grabbing = false;
    if (!held) {
      if (performance.now() - downAt < CLICK_MS) player.cycleView(allowVideo); // a click moves on to the next view
      return;
    }
    applySeek();
    if (wasPlaying) player.toggle(); // let go: the song carries on
    // A flick keeps the record spinning for a moment, scrubbing as it slows. A hand that stopped first doesn't.
    if (performance.now() - lastMoveAt > 80) return;
    spin = Math.max(-MAX_FLICK, Math.min(MAX_FLICK, velocity)) - (wasPlaying ? PLAY_SPEED : 0);
  }

  /** Move the song by the scrubbing done so far. Stops just short of the end, which would skip to the next song. */
  function applySeek() {
    const now = performance.now();
    const latest = Math.max(0, (player.duration || Infinity) - 0.25);
    const target = Math.min(Math.max(player.time + pendingSeek, 0), latest);
    pendingSeek = 0;
    lastSeekAt = now;
    player.seek(target);
  }

  onMount(() => {
    let frame = 0;
    let before = performance.now();
    const tick = (now: number) => {
      const dt = Math.min(0.05, (now - before) / 1000);
      before = now;
      if (!grabbing) {
        if (spin) {
          spin *= Math.exp(-3 * dt); // friction
          if (Math.abs(spin) < 8) spin = 0;
          pendingSeek += (spin / 360) * SECONDS_PER_TURN * dt; // only the extra: normal playback already moves the song
        }
        const speed = (player.playing ? PLAY_SPEED : 0) + spin;
        if (speed) angle = (angle + speed * dt) % 360;
      }
      if (pendingSeek && now - lastSeekAt > SEEK_EVERY_MS) applySeek();
      frame = requestAnimationFrame(tick);
    };
    frame = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(frame);
  });
</script>

<div
  class={[
    "relative mx-auto aspect-square h-full touch-none rounded-[50%] outline-none focus-visible:shadow-[0_0_0_2px_var(--color-cyan)]",
    grabbing ? "cursor-grabbing" : "cursor-grab",
  ]}
  bind:this={box}
  role="button"
  tabindex="0"
  aria-label="Spinning record. Drag it to move through the song, or click it to switch the view."
  title="Drag to scrub, click to switch view"
  onpointerdown={down}
  onpointermove={move}
  onpointerup={up}
  onpointercancel={up}
  onkeydown={(e) => (e.key === "Enter" || e.key === "Escape") && player.cycleView(allowVideo)}
>
  <!-- Fine rings, like the grooves of a record. -->
  <div
    class="absolute inset-0 rounded-[50%] bg-[repeating-radial-gradient(circle_at_50%_50%,#0b0b16_0_2px,#1b1b30_2px_3px)] shadow-[0_0_0_2px_var(--color-edge-dark)]"
    style="transform: rotate({angle}deg)"
  >
    <div class="absolute inset-[31%] rounded-[50%] border-2 border-edge-dark bg-title bg-cover bg-center" style={src ? `background-image: url("${src}")` : ""}></div>
    <div class="absolute top-[47%] left-[47%] h-[6%] w-[6%] rounded-[50%] border border-edge-light bg-space"></div>
  </div>
  <!-- A fixed shine: the record turns underneath it, which sells the spin. -->
  <div
    class="pointer-events-none absolute inset-0 rounded-[50%] bg-[conic-gradient(from_30deg,transparent_0_40deg,rgba(255,255,255,0.14)_50deg_62deg,transparent_72deg_210deg,rgba(255,255,255,0.1)_220deg_232deg,transparent_242deg)]"
  ></div>
</div>
