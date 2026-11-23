# CLAUDE.md

Context for working on Star Tunes. Read this first; see `STYLE.md` for look and code style.

## What this is

Personal-use Windows desktop music player (Tauri 2 + Svelte 5 + Rust). Not for distribution or commercial use, so skip multi-platform and licensing hardening. The owner is learning Rust from this codebase: keep Rust readable and commented where the "why" isn't obvious.

## Commands

```powershell
npm install
npm run tauri dev        # run the app (first Rust build takes minutes)
npm run check            # svelte-check; must stay at 0 errors, 0 warnings
cd src-tauri; cargo check
cd src-tauri; cargo test # Rust unit tests (6)
```

- `cargo`/`rustup` may be missing from PATH in a fresh terminal: `$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"`.
- If D: runs low on space, `target/` is the culprit. Ask before deleting anything; tests can run on C: with `CARGO_TARGET_DIR` set elsewhere.
- yt-dlp and ffmpeg sidecars live in `src-tauri/binaries/` (git-ignored, ~240 MB). Don't commit them.

## Architecture

**Rust (`src-tauri/src/lib.rs`)**: commands for `list_drives`, `list_places`, `list_dir`, `download`, `update_ytdlp`, `playlist_info`, `load_session`, `save_session`, `rename_path`, `delete_paths` (Recycle Bin via `trash`), `make_dir`, `reveal_in_explorer`, `set_thumbnail`, custom icon get/set/clear, `quit_app`. Sidecars resolve via `current_exe().parent()`. Session and icons are saved atomically (tmp + rename) in `app_data_dir`.

**Downloads**: yt-dlp writes into a hidden `.downloading-<nanos>` staging dir; on success `publish()` moves media + jpg into the Library with a clean name (`free_stem` gives `Title (2)` on a clash, never overwrites). Never put the video ID in file names. Playlist info uses `--flat-playlist`, drops private/deleted entries, rejects mixes (`RD...`).

**Frontend (`src/lib`)**:
- The **main window owns** the singletons `player` (`playback.svelte.ts`), `downloads`, `session`. Every panel talks to `hub` (`hub.svelte.ts`). In the main window hub calls the stores directly; in pop-out windows it uses Tauri events (`hub:cmd`, `hub:reply:<id>`, `hub:state`, `hub:request-state`). State is mirrored at <= 10 Hz and deduped. To add a feature panels can use, add a command to `hub` and `hostCommands.ts`.
- **Full-mode layout** (`fullLayout.ts` pure, `FullLayout.svelte`): two columns of panels, rearranged by dragging a panel's title bar, with a dashed "DROP HERE" preview and the other panels sliding to their new places. Panels are absolutely positioned from the layout and their DOM order never changes (reparenting the Player would reload the YouTube iframe). Saved as `session.fullLayout`.
- **Modules** (`modules.ts`): browse, dropper, downloads, queue. Pop-outs are windows labeled `mod-<module>`; `src/routes/+page.svelte` picks the view from the window label. Pop-outs are owned by `main` (minimize/close together).
- **Docking** (`dockRules.ts` is pure and unit-testable; `dock.svelte.ts` manages windows): snap 18 px, min overlap 24, last window can't minimize, new windows take an empty edge that fits fully on screen. Own moves are ignored for 250 ms (echo). While the user drags a window, attached windows are placed from fixed offsets taken at the start of the drag (never "old position + delta", which drifted), and moves per window are sent one at a time, newest wins. The `live` flag stops saving the layout until startup restore finishes.
- **Playback**: one `<video>` element plays local audio and video; YouTube uses the IFrame API (`youtube.ts`). The iframe and media element live in a persistent host element: never move or remove the YouTube iframe (Full layout stays mounted off-screen in Mini mode). The spectrum and vinyl work only for local files (the asset protocol sends CORS headers, so Web Audio is allowed).
- Svelte 5 runes only (`$state`, `$derived`, `$effect`); stores are classes in `.svelte.ts`.
- Styling is Tailwind v4 (`@tailwindcss/vite`, no preflight); see `STYLE.md` for the rules. There are no component `<style>` blocks. To check a styling change for regressions, snapshot `getComputedStyle` of every element before and after in the browser preview, keyed by DOM path (the Tailwind migration was verified this way); remember the preview tab only runs layout (ResizeObserver) while the Browser pane is visible.

## Rules and gotchas

- Case-insensitive file system: don't create files whose names differ only by case (`Player.svelte` vs `player.svelte.ts` clashed; store files use `*.svelte.ts` with a different base name).
- Pop-out windows must be routed by window label, not `?m=` alone (a second `MainWindow` would take over the singletons).
- Frameless windows (`decorations:false`) with custom `TitleBar`; `dragDropEnabled:false` so HTML5 drag and drop works.
- The Tauri `capabilities/default.json` covers windows `main` and `mod-*`; new window APIs need a permission added there.
- After Rust, capability or config changes, the user must restart `npm run tauri dev`.
- When testing in the browser preview (localhost:1420), mock `window.__TAURI_INTERNALS__`, and close the preview tab afterwards (it keeps playing music otherwise).
- Not yet verified in a real Tauri window: multi-window docking/snapping/minimize chips, pop-out Browse/Dropper, real drag-and-drop in Queue, vinyl with real audio, release build. Release build: YouTube embed error 153 with origin `http://tauri.localhost` is untested.

## Working style

Follow `~/.claude/CLAUDE.md` (think first, simplest solution, surgical changes, verify). For this project in particular: run `npm run check` and `cargo check` after changes, add a Rust or pure-TS test when logic is non-trivial, and don't commit unless asked. Commits use conventional prefixes (`feat:`, `fix:`, `chore:`, `docs:`), one commit per feature.

## Known ideas, not requested

Android port (Tauri 2 supports it, but yt-dlp/ffmpeg sidecars and the multi-window docking would need a rethink). Release build: `npm run tauri build -- --no-bundle` for a plain exe; an installer needs NSIS/WiX downloads (ask first).
