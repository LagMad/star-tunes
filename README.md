# Star Tunes

A personal-use Windows music player with a dark neon space look and Windows 95 style pixel UI.
Built with Tauri 2 (Rust) and SvelteKit (Svelte 5, TypeScript).

## Features

- **Browse**: a self-designed file explorer (no OS dialogs). Right-click to play, queue, rename, delete (Recycle Bin), change icon or thumbnail, new folder, copy path, show in Windows Explorer.
- **Link Dropper**: paste or drop a YouTube / YouTube Music link (single video or playlist). Play as audio only or with video.
- **Downloader**: saves MP3 or MP4 (plus a thumbnail jpg) into the offline library, 2 at a time, playlists into their own folder.
- **Queue**: remove, clear, reorder (drag or Alt+Up/Down). Shuffle and repeat.
- **Spectrum visualizer** (local files) and **vinyl mode**: click the artwork of an offline song, then drag the record to scrub.
- **Two modes**: Full (one window) and Mini (iPod-style player with a pixel click-wheel). In Mini mode, modules pop out as their own windows that snap to each other, minimize to an icon, and detach.
- **Settings**: pick every UI color, set a background picture, run in the background (tray), open with Windows, and choose the mode to start in.
- Session memory: queue, volume, mode, window layout and more come back next launch (nothing auto-plays).

Keyboard shortcuts are listed in `src/lib/player/shortcuts.ts`.

## Setup

Requirements: Windows, Node.js (also used by yt-dlp as its JS runtime), Rust (`winget install Rustlang.Rustup`), and the Tauri prerequisites (WebView2 and MSVC build tools).

The yt-dlp and ffmpeg sidecars are **not in git** (too large). Put these two files in `src-tauri/binaries/`:

- `yt-dlp-x86_64-pc-windows-msvc.exe`
- `ffmpeg-x86_64-pc-windows-msvc.exe`

```powershell
npm install
npm run tauri dev
```

Checks:

```powershell
npm run check
cd src-tauri; cargo test
```

## Where things are

- Library (downloads): `%USERPROFILE%\Music\Star Tunes`
- Session and custom icons: `%APPDATA%\com.startunes.app\`

See `docs/ARCHITECTURE.md` for where things are, `docs/STYLE.md` for the look and code style, and `CLAUDE.md` for working rules.

## Credits

Icons by [aconfuseddragon](https://aconfuseddragon.itch.io/) (Windows 95 Plus 1 and 2), licensed CC BY 4.0. Credit is shown in the app's About dialog; keep it if you share the project. Font: Silkscreen.
