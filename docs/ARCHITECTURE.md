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
    titles.rs           clean song names from a video's title and channel (rules + Jev); FIX and EDIT commands
    jev.rs              the questions put to Jev (TypeSafe's typed-question model) to settle a name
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
                          then copy android/mipmap-*/*.png into gen/android/app/src/main/res/mipmap-* (the phone uses the plain icons,
                          not the adaptive one, which would crop the edges) and delete the android and ios folders it makes)
static/icons/           the Windows 95 style icon pack used by Icon.svelte
docs/                   this file and STYLE.md
```

New code goes in the folder named for what it does. A file that two folders both need belongs in `core/` (frontend) or `paths.rs`/`tools.rs`/`names.rs` (Rust). Import across folders with the `$lib/<folder>/<file>` alias; within a folder use `./`.

## Rust

Commands are small `#[tauri::command]` functions in `files.rs`, `icons.rs`, `download.rs`, `tools.rs` and `session.rs`, all registered in `lib.rs`. Sidecars are found next to the app's own exe (`current_exe().parent()`). The session and the icon list are saved atomically (temp file + rename) in the app data folder.

**Downloads:** yt-dlp writes into a hidden `.downloading-<nanos>` staging folder. On success `publish()` moves the media and its jpg into the Library with a clean name (`free_stem` gives `Title (2)` on a clash and never overwrites). Never put the video ID in a file name. Playlist info uses `--flat-playlist`, drops private and deleted entries, and rejects mixes (`RD...`).

**YouTube search** (Links & Downloads): text in the link box that isn't a link is a search (Enter or SEARCH). `search_youtube` in download.rs runs `yt-dlp --flat-playlist -J "ytsearch10:<query>"` (no API key, same on both platforms; a few seconds, mostly yt-dlp starting up) and `library/SearchResults.svelte` lists the results: tapping one plays it as a YouTube song, MP3 / MP4 save it like a pasted link, + adds it to the queue.

**Song names** (`titles.rs`, `jev.rs`): yt-dlp prints the video's title, channel and YouTube's own song data (`INFO|` line). While the file downloads, `name_song` works out "Artist - Title": YouTube's track and artist if it has them; else rules (drop "(Official Video)"-type notes, emoji and `| VEVO` parts, split at " - " / " | " / " by ", tidy the channel name, compare it with each piece); else, when the rules can't settle it, one request to Jev (https://api.typesafe.ai, model `jev-latest`) asks which piece is the song, which is the performer, whether the title names a performer at all, whether the channel is the performer's, and whether each unclear note belongs to the name. Jev only picks among the real pieces; the decision table is `titles::decide` (yes above 0.7, no below 0.3, anything between keeps the rules' guess and marks the name `sure: false`, shown as CHECK). A failed Jev call never counts as an answer. Names worked out from a title or channel get tidy capitals (`tidy_case`: "lay me Down" and "LAY ME DOWN" become "Lay Me Down"; words styled on purpose like "iPhone" or "DNA" stay); YouTube's own song data is kept as it is. The file is saved as "Artist - Title" and the tags get title, artist (and album and year from YouTube) via lofty (`tags::write_name`). EDIT on a finished download and FIX in Browse (a folder's songs, from their tags) use `retitle_song` / `suggest_names`. The key is `TYPESAFE_API_KEY` from the git-ignored `.env`, built into the app by `build.rs` (or the environment variable at run time); without it names come from the rules alone. `cargo test live -- --ignored --nocapture` calls the real API.

## Frontend

- **One owner:** the main window owns the singletons `player`, `downloads` and `session`. Every panel talks to `hub` (`core/hub.svelte.ts`). In the main window the hub calls the stores directly; in pop-out windows it uses Tauri events (`hub:cmd`, `hub:reply:<id>`, `hub:state`, `hub:request-state`). State is mirrored at most 10 times a second and de-duplicated. To give panels a new ability, add a command to the hub and to `core/hostCommands.ts`.
- **Full-mode layout** (`windows/fullLayout.ts` is pure; `windows/FullLayout.svelte` draws it): two columns of panels, rearranged by dragging a panel's title bar, with a dashed "DROP HERE" preview and the other panels sliding aside. Panels are absolutely positioned from the layout and their order in the page never changes, because reparenting the Player would reload the YouTube iframe. Saved as `session.fullLayout`. Panels can be closed and reopened from the PANELS menu. A panel added in a later version (see `ADDED_LATER` in `fullLayout.ts`) is appended to old saved layouts, closed.
- **Settings** (`core/settings.svelte.ts`, `core/theme.ts`, `settings/Settings.svelte`): saved inside the session file. Every window applies the colors itself by setting the `--space`, `--panel`, ... CSS variables on the page (`applyTheme`); pop-outs get the values through the hub mirror, and change them with the `setSettings` command. The default colors exist twice, in `theme.ts` (`PALETTE`) and in `:root` of `app.css`, and must match. The background picture is a file path (set from Browse's right-click menu) drawn by `Sky.svelte`. "Run in background" and "open on startup" are carried out in Rust (`shell.rs`): closing hides every window and a tray icon (created only while the option is on) shows or quits the app; startup uses `tauri-plugin-autostart`. "Start in" overrides the saved mode at launch (`MainWindow.svelte`).
- **Playlists** (`library/playlistStore.svelte.ts`): owned by the main window like the queue, saved in the session as `playlists`, mirrored to pop-outs through the hub, and changed only through hub commands (`createPlaylist`, `addToPlaylist`, ...). Renames and deletes in Browse update playlists as well as the queue.
- **Song details by hand:** `library/SongEditor.svelte` (Edit details... in Browse's and All Songs' song menus) edits title, artist, album, album artist, genre, year and track (`edit_song` in titles.rs, `tags::write_edit`; an empty field is removed) and renames the file to "Artist - Title". Song lists and Now Playing show the title without the artist when the artist has its own line (`withoutArtist` in player/media.ts), so "Sam Smith - Lay Me Down" by Sam Smith reads "Lay Me Down". Fix name suggests a change when the file name *or* the tags differ from the clean name. On a phone, renaming, editing and deleting ask Android to re-read the files (`native::rescan`, `NativePlugin.scanPaths`), since All songs shows Android's index and not the files; FULL SCAN also re-reads indexed songs that are gone or changed since Android read them. A rename also renames the song in the queue and playlists, and the phone's now-playing bar reads the file's own title and artist (`nowInfo`). All Songs' ... menu also has Fix name and Delete.
- **Changing songs outside the Library (phone):** Android only lets the app change its own files. Editing tags, renaming or deleting anything else fails with `tags::NO_ACCESS` (checked before lofty writes, so the error is clear); the app recognizes it (`library/allFiles.ts`) and shows **ALLOW ACCESS** (`AllFilesButton.svelte`), which opens Android's "All files access" page (`request_all_files` / `NativePlugin.requestAllFiles`, `MANAGE_EXTERNAL_STORAGE` in the manifest) and retries the save once it's on.
- **Browse preview:** its width is the `previewWidth` setting, changed by dragging its left edge (`resizePreview` in Explorer.svelte). A song's right-click / ... menu has **Fix name...** (FixNames for that one song) besides the folder-wide FIX button.
- **Seek bar** (`player/SeekBar.svelte`, used by Now Playing, the iPod screen and full-screen video): drag to seek, and the song follows the knob while it moves (seeks at most every 120 ms; YouTube skips buffering until release). With a finger the knob moves from where the song is by as much as the finger moves, so the finger never covers it; a tap without moving jumps to the tapped spot. The mouse grabs the knob at the pointer.
- **Links:** `ui/LinkText.svelte` turns web addresses in any text (song comments and details, errors, status lines) into links that open in the default browser through `tauri-plugin-opener` (`opener:allow-open-url` plus `opener:allow-default-urls`, the http/https/mailto/tel scope, in capabilities; without the scope every link is refused). Use it wherever outside text is shown.
- **Now Playing info:** `player/nowInfo.svelte.ts` reads the playing song's tags (`song_details`) and gives the title (with the artist dropped from it), artist (or YouTube channel), album and year, and the source line; the iPod screen and Now Playing both use it. Now Playing's **[FULL]** opens the same `VideoFullscreen` layer as the phone (`player.openFullVideo()`): a black backdrop that takes over as the video's spot, with `set_fullscreen` making the window full screen. While it's open on Windows the Full layout is made invisible and lifted above the backdrop, so only the video (which sets itself visible) shows. The browser's own full-screen mode is not used: in WebView2 it stopped passing the mouse to the page, so the controls could never come back. Moving the mouse shows the bar, which stays while the cursor is near the bottom; Esc, Back or EXIT leaves (`player/VideoControls.svelte` is the control bar).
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
- **Background playback:** the music still plays in the web page. `PlaybackService` is a foreground service (`mediaPlayback`) with a media notification; `player/phoneBridge.svelte.ts` reports the player's state to it (title, artist, picture, position, length, the theme's title color) and handles its buttons, including seeking from the progress bar. Nothing starts until something has played. Android pauses media with a picture the moment the app is hidden, even a video file played only for its sound (Chromium sees the video track in the file). So on a phone a local video file's sound track is copied once, with Android's MediaExtractor/MediaMuxer and no re-encoding, into `app data/audio-only/<hash>.m4a` (`audio_only` in native.rs, `extractAudio` in NativePlugin.kt). A separate `Audio` element plays that copy and the `<video>` only shows the picture, muted and kept in step (`#split` in playback.svelte.ts). Until the copy is ready (a few seconds the first time) the video plays normally. Leaving the app pauses just the picture, with no gap in the sound. The copy is loaded with CORS and joins the spectrum's audio graph too (`#connectSound`), so a video's bars move; background playback was re-checked with that in place. YouTube songs can't do this and stop in the background. Android 13+ and HyperOS draw the music card themselves from the session, so only its picture, icons, colors and text are ours: the pixel icons are `res/drawable/ic_notification.xml` and `ic_pixel_*.xml`, and a song without a picture gets a star card drawn from the app icon.
- **Sharing:** MainActivity accepts `ACTION_SEND` text (YouTube's Share). `NativePlugin` keeps the text and `take_shared_text` hands it over once, at startup and whenever the page becomes visible; it opens Links & Downloads with the link filled in.
- **Video on the phone:** the player panel stays hidden off-screen, so in the video view the iPod screen leaves an empty spot (`player.videoSlot`) and `Player.svelte` lays the video over it with fixed positioning. The video never moves in the page (that would restart YouTube). It is placed again on resize and orientation changes (and a frame later, as Android reports the new size before the final layout). **[FULL]** on the iPod screen opens `player/VideoFullscreen.svelte`: a black whole-screen spot (`player.fullSlot`, which takes over from `videoSlot`) with controls that fade after 3 s; Back or EXIT closes it. `set_fullscreen` (native.rs, `setFullscreen` in NativePlugin.kt) hides the system bars, keeps the screen on, and turns the screen sideways for a wide video.
- **iPod screen on the phone:** held sideways (`MediaQuery("orientation: landscape")`), the screen and the wheel sit side by side and the screen splits into the player column and the queue. The phone also shows the artist (the file's tags via `song_details`, or the YouTube channel from `getVideoData().author`) and album and year; the source line adds the file type, bitrate and queue position. A title that already contains "Artist - " or " - Artist" drops it.
- **All songs** (`library/Songs.svelte`, phone only): adds the Library's own songs and videos (`library_songs` in tags.rs; Android never indexes the app's private folder, where downloads go) to Android's own media index, which it reads through `NativePlugin.listSongs` (music only: `IS_MUSIC`, so notification sounds are left out). QUICK SCAN re-reads the index; FULL SCAN first walks the storage for audio files the index doesn't know and asks `MediaScannerConnection` to add them. Browse's top level on a phone also has a `Phone` place (the whole storage), because apps like SHAREit keep music in folders of their own.
- **Downloads:** `download.rs` builds the same yt-dlp command line on both platforms (`download_args`) and parses the same output lines; only `run_ytdlp` differs. On Windows it runs the bundled `yt-dlp.exe` (with `--js-runtimes node`); on the phone `NativePlugin.runYtdlp` runs the `youtubedl-android` library (Python, QuickJS and ffmpeg inside the app; the library adds the JavaScript-runtime and ffmpeg options itself) and streams each output line back through a Rust-created `Channel`. The Library is in the app's private folder.
- **Testing without taps:** the phone blocks injected input, but a debug build's WebView can be driven from the PC: `adb forward tcp:9222 localabstract:webview_devtools_remote_<pid>`, then send `Runtime.evaluate` over the websocket from `http://localhost:9222/json`. Wireless debugging works without a USB driver.
- **Build:** needs JDK 17, the Android SDK and NDK, and the Rust target `aarch64-linux-android`; `npx tauri android build --debug --target aarch64 --apk`. `cargo check --lib --target aarch64-linux-android` is the quick compile check.
