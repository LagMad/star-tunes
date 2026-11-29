# Architecture

Star Tunes is a Tauri 2 app: a Rust backend (`src-tauri`) and a SvelteKit + Svelte 5 frontend (`src`).

## Where things are

```
src/
  routes/               +page.svelte picks the main window or a pop-out from the window's label
  app.css               Tailwind setup, palette, and the .bevel / .sunken / .btn looks
  lib/
    ui/                 generic pieces: Panel, Modal, ContextMenu, TitleBar, Icon, Sky, MenuDots (a row's "..." menu button)
                          reorder.svelte.ts (drag a row by its handle; pointer events, so it works by touch)
    player/             playing music
                          Player, MiniPlayer, Queue, Artwork, Vinyl, Spectrum, SeekBar, VolumeBar, RepeatIcon
                          playback.svelte.ts (the Player store), youtube.ts, media.ts, shortcuts.ts
                          phoneBridge.svelte.ts (phone only: background playback)
    browse/             Explorer: the self-designed file explorer
    library/            getting music in: LinkPanel = Dropper (links) + DownloadList (below it, once there are downloads)
                          downloads.svelte.ts, providers.ts (link parsing)
                          Songs (phone only: every song from Android's index, with quick and full scan, A-Z sections and LetterRail)
                          Playlists + playlistStore.svelte.ts, PlaylistPicker ("Add to playlist...")
                          SongLabel (a song row's picture/title/artist/length), ViewPicker (the VIEW button), listView.ts
                          songInfo.svelte.ts (tags read lazily, per visible row, through read_tags)
    settings/           Settings: colors, background, startup options
    windows/            layout, modes and pop-out windows
                          MainWindow, FullLayout, ModuleWindow, MobileSheet (a module full-screen on a phone)
                          dock.svelte.ts + dockRules.ts, fullLayout.ts, modules.ts, mode.ts
    core/               plumbing everything uses
                          hub.svelte.ts, hostCommands.ts, session.svelte.ts
                          settings.svelte.ts (the store), theme.ts (palette, defaults, CSS variables)
                          platform.ts (isMobile)
src-tauri/
  src/
    lib.rs              app setup and the list of commands, nothing else
    files.rs            drives, folders, rename, delete, new folder, thumbnails
    icons.rs            custom icons for files and folders
    download.rs         yt-dlp downloads, clean file names, playlist reading
    tools.rs            the bundled yt-dlp and ffmpeg, update_ytdlp
    tags.rs             read_tags (artist, length, cover art via lofty, cached in app data/art), save_background
    names.rs            rules for file and folder names
    paths.rs            the library folder and the app data folder
    session.rs          saved session
    shell.rs            tray icon and "run in background", start with Windows
    shell_mobile.rs     the phone's stand-in for shell.rs (does almost nothing)
    native.rs           phone only: commands that call the Kotlin NativePlugin (storage permission, song list,
                          background playback, running yt-dlp)
    test_util.rs        helpers for unit tests
  gen/android/          the Android project (committed). app/src/main/java/com/startunes/app/:
                          MainActivity.kt (status bar insets), NativePlugin.kt, PlaybackService.kt
  tauri.android.conf.json  Android overrides (no yt-dlp/ffmpeg sidecars)
  binaries/             yt-dlp and ffmpeg sidecars (not in git)
  capabilities/         what the windows may do
  icons/                app icons; icons/source/app-icon.png is the 1024x1024 original
                          (regenerate with `npx tauri icon icons/source/app-icon.png` from src-tauri,
                          then delete the android and ios folders it makes)
static/icons/           the Windows 95 style icon pack used by Icon.svelte
docs/                   this file and STYLE.md
```

New code goes in the folder named for what it does. A file that two folders both need belongs in `core/` (frontend) or `paths.rs`/`tools.rs`/`names.rs` (Rust). Import across folders with the `$lib/<folder>/<file>` alias; within a folder use `./`.

## Rust

Commands are small `#[tauri::command]` functions in `files.rs`, `icons.rs`, `download.rs`, `tools.rs` and `session.rs`, all registered in `lib.rs`. Sidecars are found next to the app's own exe (`current_exe().parent()`). The session and the icon list are saved atomically (temp file + rename) in the app data folder.

**Downloads:** yt-dlp writes into a hidden `.downloading-<nanos>` staging folder. On success `publish()` moves the media and its jpg into the Library with a clean name (`free_stem` gives `Title (2)` on a clash and never overwrites). Never put the video ID in a file name. Playlist info uses `--flat-playlist`, drops private and deleted entries, and rejects mixes (`RD...`).

## Frontend

- **One owner:** the main window owns the singletons `player`, `downloads` and `session`. Every panel talks to `hub` (`core/hub.svelte.ts`). In the main window the hub calls the stores directly; in pop-out windows it uses Tauri events (`hub:cmd`, `hub:reply:<id>`, `hub:state`, `hub:request-state`). State is mirrored at most 10 times a second and de-duplicated. To give panels a new ability, add a command to the hub and to `core/hostCommands.ts`.
- **Full-mode layout** (`windows/fullLayout.ts` is pure; `windows/FullLayout.svelte` draws it): two columns of panels, rearranged by dragging a panel's title bar, with a dashed "DROP HERE" preview and the other panels sliding aside. Panels are absolutely positioned from the layout and their order in the page never changes, because reparenting the Player would reload the YouTube iframe. Saved as `session.fullLayout`. Panels can be closed and reopened from the PANELS menu. A panel added in a later version (see `ADDED_LATER` in `fullLayout.ts`) is appended to old saved layouts, closed.
- **Settings** (`core/settings.svelte.ts`, `core/theme.ts`, `settings/Settings.svelte`): saved inside the session file. Every window applies the colors itself by setting the `--space`, `--panel`, ... CSS variables on the page (`applyTheme`); pop-outs get the values through the hub mirror, and change them with the `setSettings` command. The default colors exist twice, in `theme.ts` (`PALETTE`) and in `:root` of `app.css`, and must match. The background picture is a file path (set from Browse's right-click menu) drawn by `Sky.svelte`. "Run in background" and "open on startup" are carried out in Rust (`shell.rs`): closing hides every window and a tray icon (created only while the option is on) shows or quits the app; startup uses `tauri-plugin-autostart`. "Start in" overrides the saved mode at launch (`MainWindow.svelte`).
- **Playlists** (`library/playlistStore.svelte.ts`): owned by the main window like the queue, saved in the session as `playlists`, mirrored to pop-outs through the hub, and changed only through hub commands (`createPlaylist`, `addToPlaylist`, ...). Renames and deletes in Browse update playlists as well as the queue.
- **List views** (`library/listView.ts`, setting `listView`): one choice for Browse, All Songs and Playlists. Artist, length and cover art come from `read_tags`, asked for only when a row that needs them scrolls into view. A picture next to the song (`.jpg`) wins over the cover inside it.
- **Background picker:** the Settings field is a file input (the gallery on a phone, the file dialog on Windows). It sends the bytes as a raw `invoke` body to `save_background`, which keeps one copy, `background-<nanos>.<ext>`, in the app data folder.
- **Modules** (`windows/modules.ts`): browse, songs (phone only), playlists, dropper (shown as "Links & Downloads"), queue, settings. Pop-outs are windows labeled `mod-<module>` and are owned by `main` (they minimize and close with it).
- **Docking** (`windows/dockRules.ts` is pure; `windows/dock.svelte.ts` manages windows): snap 18 px, minimum overlap 24, the last window can't minimize, and new windows take an empty edge that fits fully on screen. Moves we make ourselves are ignored for 250 ms (their echo). While the user drags a window, attached windows are placed from fixed offsets taken at the start of the drag (never "old position + delta", which drifted), and moves for one window are sent one at a time, newest wins. The `live` flag stops the layout being saved until startup restore has finished.
- **Playback** (`player/playback.svelte.ts`): one `<video>` element plays local audio and video; YouTube uses the IFrame API (`player/youtube.ts`). The iframe and the media element live in one persistent host element: never move or remove the YouTube iframe (the Full layout stays mounted off-screen in Mini mode). The spectrum and the vinyl work only for local files (the asset protocol sends CORS headers, so Web Audio is allowed).
- **Views:** the picture area cycles picture, video, vinyl on click (`player.cycleView`). Mini mode has no video, only picture and vinyl.

## Android

Same code, different shell. `core/platform.ts` (`isMobile`) switches the layout: only the Mini player (the Full layout stays mounted off-screen, since the player's audio lives in it), and MENU opens each module as a full-screen `MobileSheet` that takes a history entry so the phone's Back button closes it. Window modes, docking, the tray and "open on startup" don't exist there. The Mini player shows the queue in the room below the volume, and every MobileSheet has a now-playing bar at the bottom (tap it to go back to the player).

- **Native bridge:** the Kotlin class `NativePlugin` is registered from `native.rs` (`register_android_plugin`) and reached only through ordinary Rust commands, never through `addJavascriptInterface` (which every frame, including the YouTube iframe, could call). Kotlin sends events back through a Tauri `Channel`.
- **Storage:** `READ_MEDIA_*` (and `READ_EXTERNAL_STORAGE` up to Android 12). Browse's top level on a phone is `list_places` (Library, Music, Download, Movies, Pictures, Documents), with an ALLOW ACCESS banner until music access is granted. The Library is in the app's private folder (`paths::user_folder`, set once from Tauri's path API).
- **Background playback:** the music still plays in the web page. `PlaybackService` is a foreground service (`mediaPlayback`) with a media notification; `player/phoneBridge.svelte.ts` reports the player's state to it and handles its buttons. Nothing starts until something has played.
- **All songs** (`library/Songs.svelte`, phone only): reads Android's own media index through `NativePlugin.listSongs` (music only: `IS_MUSIC`, so notification sounds are left out). QUICK SCAN re-reads the index; FULL SCAN first walks the storage for audio files the index doesn't know and asks `MediaScannerConnection` to add them. Browse's top level on a phone also has a `Phone` place (the whole storage), because apps like SHAREit keep music in folders of their own.
- **Downloads:** `download.rs` builds the same yt-dlp command line on both platforms (`download_args`) and parses the same output lines; only `run_ytdlp` differs. On Windows it runs the bundled `yt-dlp.exe` (with `--js-runtimes node`); on the phone `NativePlugin.runYtdlp` runs the `youtubedl-android` library (Python, QuickJS and ffmpeg inside the app; the library adds the JavaScript-runtime and ffmpeg options itself) and streams each output line back through a Rust-created `Channel`. The Library is in the app's private folder.
- **Testing without taps:** the phone blocks injected input, but a debug build's WebView can be driven from the PC: `adb forward tcp:9222 localabstract:webview_devtools_remote_<pid>`, then send `Runtime.evaluate` over the websocket from `http://localhost:9222/json`. Wireless debugging works without a USB driver.
- **Build:** needs JDK 17, the Android SDK and NDK, and the Rust target `aarch64-linux-android`; `npx tauri android build --debug --target aarch64 --apk`. `cargo check --lib --target aarch64-linux-android` is the quick compile check.
