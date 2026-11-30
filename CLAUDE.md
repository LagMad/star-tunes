# CLAUDE.md

Context for working on Star Tunes. Read this first; see `docs/ARCHITECTURE.md` and `docs/STYLE.md`.

## What this is

Personal-use Windows desktop music player (Tauri 2 + Svelte 5 + Rust). Not for distribution or commercial use, so skip multi-platform and licensing hardening. The owner is learning Rust from this codebase: keep Rust readable and commented where the "why" isn't obvious.

## Commands

```powershell
npm install
npm run tauri dev        # run the app (first Rust build takes minutes)
npm run check            # svelte-check; must stay at 0 errors, 0 warnings
cd src-tauri; cargo check
cd src-tauri; cargo test # Rust unit tests (28; two more are --ignored: a live Jev call and a tag round-trip on sample files)
```

- `cargo`/`rustup` may be missing from PATH in a fresh terminal: `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`.
- If D: runs low on space, `target/` is the culprit. Ask before deleting anything; tests can run on C: with `CARGO_TARGET_DIR` set elsewhere.
- yt-dlp and ffmpeg sidecars live in `src-tauri/binaries/` (git-ignored, ~240 MB). Don't commit them.

## Architecture

See `docs/ARCHITECTURE.md` for the folder map and how the pieces work (the hub, docking, playback, downloads); `docs/STYLE.md` has the look and the Tailwind rules. Short version:

- Frontend: `src/lib/{ui,player,browse,library,windows,core}`, imported as `$lib/<folder>/<file>`. Put new code in the folder named for what it does.
- Backend: `src-tauri/src` has one small file per job (`files`, `icons`, `download`, `tools`, `names`, `paths`, `session`); `lib.rs` only lists the commands.
- The main window owns the player, downloads and session; every panel talks to `hub`.
- Svelte 5 runes only (`$state`, `$derived`, `$effect`); stores are classes in `.svelte.ts`.
- Styling is Tailwind v4 with no component `<style>` blocks. To check a styling change for regressions, snapshot `getComputedStyle` of every element before and after in the browser preview, keyed by DOM path (the Tailwind migration was verified this way); the preview tab only runs layout (ResizeObserver) while the Browser pane is visible.

## Rules and gotchas

- Runes (`$state`, `$effect`, `$derived`) only work in `.svelte` and `.svelte.ts` files. In a plain `.ts` file they fail at run time ("$effect is not defined") and `npm run check` does not notice; a crash like that at startup stops the whole app from registering its commands.
- When a script builds and then installs the Android APK, check the build really succeeded first: Gradle errors don't stop the next command, and the old APK gets installed.
- Case-insensitive file system: don't create files whose names differ only by case (`Player.svelte` vs `player.svelte.ts` clashed; store files use `*.svelte.ts` with a different base name).
- Pop-out windows must be routed by window label, not `?m=` alone (a second `MainWindow` would take over the singletons).
- Frameless windows (`decorations:false`) with custom `TitleBar`; `dragDropEnabled:false` so HTML5 drag and drop works.
- The Tauri `capabilities/default.json` covers windows `main` and `mod-*`; new window APIs need a permission added there.
- After Rust, capability or config changes, the user must restart `npm run tauri dev`.
- When testing in the browser preview (localhost:1420), mock `window.__TAURI_INTERNALS__`, and close the preview tab afterwards (it keeps playing music otherwise).
- Not yet verified in a real Tauri window: the tray icon, run-in-background (does audio keep playing while hidden?), open on startup, the Settings pop-out and background picture, multi-window docking/snapping/minimize chips, pop-out Browse/Dropper, real drag-and-drop in Queue, vinyl with real audio, release build, tag and cover reading (`read_tags`) on real files and its art cache, the Settings background picker (desktop dialog, phone gallery and the JSON-bytes path on Android), touch reordering, the A-Z rail and the ... menus on a phone, the YouTube channel name (`getVideoData().author`, undocumented) on the iPod screen, and full-screen YouTube video, desktop full-screen video ([FULL] in Now Playing: the browser full-screen request plus the window going full screen) and links opening in the browser. Deleting on a phone is permanent (no Recycle Bin). Changing files outside the Library on a phone needs "All files access", asked for with ALLOW ACCESS; the grant-and-retry round trip through Android's settings page is untested. Release build: YouTube embed error 153 with origin `http://tauri.localhost` is untested.

## Working style

Follow `~/.claude/CLAUDE.md` (think first, simplest solution, surgical changes, verify). For this project in particular: run `npm run check` and `cargo check` after changes, add a Rust or pure-TS test when logic is non-trivial, and don't commit unless asked. Commits use conventional prefixes (`feat:`, `fix:`, `chore:`, `docs:`), one commit per feature.

## Known ideas, not requested

Android port (Tauri 2 supports it, but yt-dlp/ffmpeg sidecars and the multi-window docking would need a rethink). Release build: `npm run tauri build -- --no-bundle` for a plain exe; an installer needs NSIS/WiX downloads (ask first).
