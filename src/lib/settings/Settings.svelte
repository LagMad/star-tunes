<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { hub } from "$lib/core/hub.svelte";
  import { isMobile } from "$lib/core/platform";
  import { colorOf, PALETTE, type ColorKey, type SettingsData, type StartMode } from "$lib/core/theme";

  const s = $derived(hub.settings);

  // Everything goes through the hub, so this works the same inside a pop-out window.
  const change = (patch: Partial<SettingsData>) => void hub.run("setSettings", patch);
  const setColor = (key: ColorKey, value: string) => change({ colors: { ...s.colors, [key]: value } });
  const fileName = (path: string) => path.split(/[\\/]/).pop() ?? path;

  let picking = $state(false);
  let pickError = $state("");

  /**
   * A picture picked with the system's own picker (the gallery on a phone, the file explorer on Windows).
   * The picker never says where the file is, so its bytes go to the app, which keeps a copy as the background.
   */
  async function usePicked(e: Event & { currentTarget: HTMLInputElement }) {
    const file = e.currentTarget.files?.[0];
    e.currentTarget.value = ""; // picking the same picture again still counts as a change
    if (!file) return;
    picking = true;
    pickError = "";
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const ext = file.name.includes(".") ? file.name.split(".").pop()! : (file.type.split("/")[1] ?? "jpg");
      const saved = await invoke<string>("save_background", bytes, { headers: { "x-ext": ext } });
      change({ background: saved });
    } catch (err) {
      pickError = String(err);
    } finally {
      picking = false;
    }
  }

  const heading = "mb-1.5 text-sm text-magenta";
  const row = "flex items-center gap-2";
  const hint = "text-sm leading-[1.4] text-dim";
  const toggle = "flex w-full items-center justify-between gap-3 border-none bg-transparent p-1 text-left hover:bg-cyan hover:text-space";

  const START: { mode: StartMode; label: string }[] = [
    { mode: "last", label: "LAST USED" },
    { mode: "full", label: "FULL" },
    { mode: "mini", label: "MINI" },
  ];
</script>

<div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto pr-1">
  <section>
    <div class="{heading} flex items-center justify-between">
      <span>COLORS</span>
      <button class="btn py-0 text-sm disabled:cursor-default disabled:opacity-40" disabled={Object.keys(s.colors).length === 0} onclick={() => change({ colors: {} })}>RESET</button>
    </div>
    <div class="flex flex-col gap-1">
      {#each PALETTE as p (p.key)}
        <label class="{row} cursor-pointer">
          <input
            type="color"
            class="sunken h-5 w-9 flex-none cursor-pointer p-0.5"
            value={colorOf(s, p.key)}
            oninput={(e) => setColor(p.key, e.currentTarget.value)}
            aria-label="{p.label} color"
          />
          <span class="w-[92px] flex-none">{p.label}</span>
          <span class="{hint} min-w-0 flex-1 truncate">{p.hint}</span>
        </label>
      {/each}
    </div>
  </section>

  <section>
    <div class={heading}>BACKGROUND</div>
    <div class="{row} mb-1">
      <!-- The whole field is the picker's button. -->
      <label class="sunken min-w-0 flex-1 cursor-pointer truncate px-1.5 py-0.5 hover:text-cyan" title={s.background ?? "Pick a picture"}>
        {picking ? "SAVING..." : s.background ? fileName(s.background) : "NONE - CLICK TO PICK"}
        <input class="hidden" type="file" accept="image/*" onchange={usePicked} disabled={picking} />
      </label>
      <button class="btn py-0 text-sm disabled:cursor-default disabled:opacity-40" disabled={!s.background} onclick={() => change({ background: null })}>CLEAR</button>
    </div>
    {#if pickError}<div class="mb-1 text-sm text-magenta">{pickError}</div>{/if}
    <div class="{hint} mb-2">Click the field to pick a picture, or in Browse open a picture's menu and choose "Set as background".</div>
    <label class="{row} mb-1">
      <span class="w-[92px] flex-none">DIMMING</span>
      <input
        type="range"
        class="min-w-0 flex-1 accent-cyan"
        min="0"
        max="0.9"
        step="0.05"
        value={s.dim}
        disabled={!s.background}
        oninput={(e) => change({ dim: Number(e.currentTarget.value) })}
      />
    </label>
    <button class={toggle} role="checkbox" aria-checked={s.stars} onclick={() => change({ stars: !s.stars })}>
      <span>TWINKLING STARS</span>
      <span>{s.stars ? "[X]" : "[ ]"}</span>
    </button>
  </section>

  <!-- Windows-only options: a phone has no tray, no start-with-Windows and no window modes. -->
  {#if !isMobile}
  <section>
    <div class={heading}>STARTUP</div>
    <button class={toggle} role="checkbox" aria-checked={s.openOnStartup} onclick={() => change({ openOnStartup: !s.openOnStartup })}>
      <span>OPEN WHEN WINDOWS STARTS</span>
      <span>{s.openOnStartup ? "[X]" : "[ ]"}</span>
    </button>
    <button class={toggle} role="checkbox" aria-checked={s.runInBackground} onclick={() => change({ runInBackground: !s.runInBackground })}>
      <span>RUN IN BACKGROUND</span>
      <span>{s.runInBackground ? "[X]" : "[ ]"}</span>
    </button>
    <div class="{hint} mb-2 px-1">Closing the window hides it to the tray and the music keeps playing. Quit from the tray icon.</div>
    <div class="{row} px-1">
      <span class="w-[92px] flex-none">START IN</span>
      {#each START as o (o.mode)}
        <button class={["btn flex-1 px-1 py-0.5 text-sm", s.startMode === o.mode && "on text-lime"]} aria-pressed={s.startMode === o.mode} onclick={() => change({ startMode: o.mode })}>
          {o.label}
        </button>
      {/each}
    </div>
  </section>
  {/if}
</div>
