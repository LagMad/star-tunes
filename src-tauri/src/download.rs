//! Downloading songs and videos with yt-dlp, and reading playlists.

use serde::{Deserialize, Serialize};
#[cfg(windows)]
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::ipc::Channel;
use tauri::AppHandle;

use crate::names::{free_stem, sanitize_name};
use crate::paths::library_path;
use crate::titles::{name_song, SongName, VideoInfo};
#[cfg(target_os = "android")]
use crate::native::run_ytdlp;
#[cfg(windows)]
use crate::tools::{last_error, tool, tool_dir, NoWindow};

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Audio,
    Video,
}

/// Progress messages streamed to the UI while a download runs.
/// Failures are returned as the command's `Err` instead.
#[derive(Clone, Serialize)]
#[serde(tag = "event", content = "data", rename_all = "camelCase")]
pub enum DownloadEvent {
    Title { title: String },
    /// The clean name it will be saved under, as soon as it's known (see titles.rs).
    Named { name: SongName },
    Progress { percent: f32 },
    Processing,
    /// `thumbnail` is the .jpg saved next to the file, when there is one.
    Done { path: String, thumbnail: Option<String>, name: Option<SongName> },
}

/// A scratch folder for one download, inside the library so moving out of it is instant.
/// It is hidden while the download runs and deleted when dropped, whether the download worked or not.
struct Staging(PathBuf);

impl Staging {
    fn create(parent: &Path) -> Result<Self, String> {
        let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let dir = parent.join(format!(".downloading-{nanos}"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        // Hidden, so Browse never shows it while the download runs. (Elsewhere the leading dot hides it.)
        #[cfg(windows)]
        let _ = Command::new("attrib").arg("+h").arg(&dir).no_window().status();
        Ok(Staging(dir))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn move_file(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::rename(from, to)
        .or_else(|_| std::fs::copy(from, to).and_then(|_| std::fs::remove_file(from)))
        .map_err(|e| e.to_string())
}

/// Move a finished download, and its thumbnail, into `dir` under a clean name (`stem`, else the file's own).
/// Returns the new path. A clash with an existing song gets a number ("Song (2)"), so nothing is ever overwritten.
fn publish(media: &Path, dir: &Path, stem: Option<&str>) -> Result<PathBuf, String> {
    let stem = match stem {
        Some(stem) => sanitize_name(stem),
        None => media.file_stem().map(|s| s.to_string_lossy().into_owned()).ok_or("The downloaded file has no name.")?,
    };
    let ext = media.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
    let thumb = media.with_extension("jpg");
    let has_thumb = ext != "jpg" && thumb.exists();

    let mut exts = vec![ext.as_str()];
    if has_thumb {
        exts.push("jpg"); // song and thumbnail must share one name
    }
    let name = free_stem(dir, &stem, &exts);
    let target = dir.join(if ext.is_empty() { name.clone() } else { format!("{name}.{ext}") });
    move_file(media, &target)?;
    if has_thumb {
        move_file(&thumb, &dir.join(format!("{name}.jpg")))?;
    }
    Ok(target)
}

/// Run yt-dlp with `args`, calling `on_line` for each line it prints as it prints it. Returns everything
/// it printed. Windows runs the bundled program; the phone asks the yt-dlp library (see native.rs).
#[cfg(windows)]
fn run_ytdlp(_app: &AppHandle, args: Vec<String>, on_line: impl Fn(&str) + Send + Sync + 'static) -> Result<String, String> {
    let ytdlp = tool("yt-dlp")?;
    tool("ffmpeg")?;
    let mut cmd = Command::new(ytdlp);
    cmd
        // YouTube extraction needs a JavaScript runtime; yt-dlp doesn't pick Node by default.
        .args(["--js-runtimes", "node", "--ffmpeg-location"])
        .arg(tool_dir()?)
        .args(&args)
        .env("PYTHONUTF8", "1")
        .env("PYTHONIOENCODING", "utf-8")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .no_window();

    let mut child = cmd.spawn().map_err(|e| format!("Couldn't start yt-dlp: {e}"))?;

    // Drain stderr on its own thread so a full pipe can never stall yt-dlp.
    let stderr = child.stderr.take();
    let stderr_thread = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(mut s) = stderr {
            let mut bytes = Vec::new();
            let _ = s.read_to_end(&mut bytes);
            text = String::from_utf8_lossy(&bytes).into_owned();
        }
        text
    });

    let mut printed = String::new();
    if let Some(stdout) = child.stdout.take() {
        let mut reader = BufReader::new(stdout);
        let mut buf = Vec::new();
        while reader.read_until(b'\n', &mut buf).map_or(false, |n| n > 0) {
            let text = String::from_utf8_lossy(&buf).into_owned();
            buf.clear();
            on_line(text.trim());
            printed.push_str(&text);
        }
    }

    let status = child.wait().map_err(|e| e.to_string())?;
    let stderr_text = stderr_thread.join().unwrap_or_default();
    if !status.success() {
        return Err(last_error(&stderr_text));
    }
    Ok(printed)
}

/// The yt-dlp options for one download, the same on every platform.
fn download_args(kind: Kind, staging: &Path, url: &str) -> Vec<String> {
    let mut args: Vec<String> = [
        "--no-playlist",
        "--no-colors",
        "--newline",
        "--progress",
        "--no-simulate",
        "--progress-template",
        "download:PROG|%(progress._percent_str)s",
        "--print",
        "before_dl:TITLE|%(title)s",
        // What the name is made from: the title and channel, and YouTube's own song data when it has some.
        "--print",
        "before_dl:INFO|%(.{title,channel,uploader,track,artist,creator,album,release_year})j",
        "--print",
        "after_move:DONE|%(filepath)s",
        "--embed-metadata",
        // Always keep the thumbnail as a .jpg next to the file (and embed it as cover art too).
        "--write-thumbnail",
        "--embed-thumbnail",
        "--convert-thumbnails",
        "jpg",
        "--windows-filenames",
        "-o",
        "%(title).150B.%(ext)s",
        "-P",
    ]
    .map(String::from)
    .to_vec();
    args.push(staging.to_string_lossy().into_owned());
    let kind_args: &[&str] = match kind {
        Kind::Audio => &["-x", "--audio-format", "mp3", "--audio-quality", "0"],
        Kind::Video => &[
            "-f",
            // Prefer H.264 + AAC: it plays everywhere, unlike AV1 which needs a Windows codec add-on.
            "bv*[vcodec^=avc1]+ba[ext=m4a]/b[ext=mp4][vcodec^=avc1]/bv*+ba/b",
            "--merge-output-format",
            "mp4",
        ],
    };
    args.extend(kind_args.iter().map(|a| a.to_string()));
    // "--" ends option parsing, so the URL can never be read as a yt-dlp flag.
    args.push("--".to_string());
    args.push(url.to_string());
    args
}

/// What yt-dlp's output lines have told us so far.
#[derive(Default)]
struct Reported {
    done_path: Option<String>,
    processing_sent: bool,
    /// Working out the clean name, alongside the download (asking Jev takes a moment).
    naming: Option<std::thread::JoinHandle<SongName>>,
}

fn run_download(app: &AppHandle, url: &str, kind: Kind, folder: Option<&str>, on_event: &Channel<DownloadEvent>) -> Result<(), String> {
    let mut library = library_path()?;
    // Playlists are saved into their own folder inside the library.
    if let Some(folder) = folder {
        library = library.join(sanitize_name(folder));
        std::fs::create_dir_all(&library).map_err(|e| e.to_string())?;
    }
    // Download into a scratch folder first: the file only gets its final, clean name when it is moved into place.
    let staging = Staging::create(&library)?;

    let reported = Arc::new(Mutex::new(Reported::default()));
    let on_line = {
        let reported = Arc::clone(&reported);
        let on_event = on_event.clone();
        move |line: &str| {
            if let Some(title) = line.strip_prefix("TITLE|") {
                let _ = on_event.send(DownloadEvent::Title { title: title.to_string() });
            } else if let Some(p) = line.strip_prefix("PROG|") {
                if let Ok(percent) = p.trim().trim_end_matches('%').trim().parse::<f32>() {
                    let _ = on_event.send(DownloadEvent::Progress { percent });
                    let mut state = reported.lock().unwrap();
                    if percent >= 100.0 && !state.processing_sent {
                        state.processing_sent = true;
                        let _ = on_event.send(DownloadEvent::Processing);
                    }
                }
            } else if let Some(json) = line.strip_prefix("INFO|") {
                let info: VideoInfo = serde_json::from_str(json).unwrap_or_default();
                let on_event = on_event.clone();
                reported.lock().unwrap().naming = Some(std::thread::spawn(move || {
                    let name = name_song(&info, crate::jev::ask);
                    let _ = on_event.send(DownloadEvent::Named { name: name.clone() });
                    name
                }));
            } else if let Some(path) = line.strip_prefix("DONE|") {
                reported.lock().unwrap().done_path = Some(path.to_string());
            }
        }
    };
    run_ytdlp(app, download_args(kind, &staging.0, url), on_line)?;

    let (downloaded, naming) = {
        let mut state = reported.lock().unwrap();
        (state.done_path.take(), state.naming.take())
    };
    let downloaded = downloaded.ok_or("The download finished, but yt-dlp didn't report the saved file.")?;
    // Without a name (yt-dlp didn't say what the video is) the file keeps the video's title.
    let name = naming.and_then(|n| n.join().ok()).filter(|n| !n.title.trim().is_empty());
    let published = publish(Path::new(&downloaded), &library, name.as_ref().map(SongName::file_stem).as_deref())?;
    if let Some(name) = &name {
        // The tags hold the clean name too, so lists that read tags agree with the file name.
        if let Err(e) = crate::tags::write_name(&published, name) {
            eprintln!("Couldn't tag {}: {e}", published.display());
        }
    }
    let path = published.to_string_lossy().into_owned();
    let thumb = published.with_extension("jpg");
    let thumbnail = thumb.exists().then(|| thumb.to_string_lossy().into_owned());
    let _ = on_event.send(DownloadEvent::Done { path, thumbnail, name });
    Ok(())
}

/// Download a video's audio (mp3) or video (mp4) into the library, streaming progress to the UI.
#[tauri::command]
pub async fn download(app: AppHandle, url: String, kind: Kind, folder: Option<String>, on_event: Channel<DownloadEvent>) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("Only https links can be downloaded.".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || run_download(&app, &url, kind, folder.as_deref(), &on_event))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PlaylistEntry {
    id: String,
    title: String,
}

#[derive(Serialize, Debug, PartialEq)]
pub struct PlaylistInfo {
    title: String,
    entries: Vec<PlaylistEntry>,
}

/// Read the JSON that `yt-dlp --flat-playlist -J` prints. Private and deleted videos are dropped.
fn parse_playlist(json: &str) -> Result<PlaylistInfo, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Couldn't read the playlist: {e}"))?;
    let title = v["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("Playlist").to_string();
    let items = v["entries"].as_array().ok_or("That link isn't a playlist.")?;
    let entries: Vec<PlaylistEntry> = items
        .iter()
        .filter_map(|e| {
            let id = e["id"].as_str().filter(|id| id.len() == 11)?;
            let title = e["title"].as_str().unwrap_or("");
            if title.starts_with("[Private video]") || title.starts_with("[Deleted video]") {
                return None;
            }
            let title = if title.is_empty() { "YouTube video" } else { title };
            Some(PlaylistEntry { id: id.to_string(), title: title.to_string() })
        })
        .collect();
    if entries.is_empty() {
        return Err("That playlist has no playable videos.".to_string());
    }
    Ok(PlaylistInfo { title, entries })
}

/// List a playlist's videos (the first 300) without downloading anything.
#[tauri::command]
pub async fn playlist_info(app: AppHandle, url: String) -> Result<PlaylistInfo, String> {
    if !url.starts_with("https://") {
        return Err("Only https links are supported.".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let args = ["--flat-playlist", "--playlist-end", "300", "--no-warnings", "-J", "--"]
            .iter()
            .map(|a| a.to_string())
            .chain([url])
            .collect();
        let printed = run_ytdlp(&app, args, |_| {})?;
        parse_playlist(&printed)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// One video found by a YouTube search.
#[derive(Serialize, Debug, PartialEq)]
pub struct SearchResult {
    id: String,
    title: String,
    channel: Option<String>,
    /// Length in seconds; none for a live stream.
    duration: Option<u64>,
}

/// Read the JSON that `yt-dlp --flat-playlist -J ytsearchN:...` prints. Anything that isn't a video is dropped.
fn parse_search(json: &str) -> Result<Vec<SearchResult>, String> {
    let v: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("Couldn't read the search results: {e}"))?;
    let items = v["entries"].as_array().ok_or("YouTube didn't send any results.")?;
    Ok(items
        .iter()
        .filter_map(|e| {
            let id = e["id"].as_str().filter(|id| id.len() == 11)?;
            let title = e["title"].as_str().filter(|t| !t.is_empty())?;
            let channel = e["channel"].as_str().or(e["uploader"].as_str()).map(str::to_string);
            Some(SearchResult { id: id.to_string(), title: title.to_string(), channel, duration: e["duration"].as_f64().map(|d| d as u64) })
        })
        .collect())
}

/// Search YouTube (through yt-dlp, so no key is needed) and return the top results. Nothing is downloaded.
#[tauri::command]
pub async fn search_youtube(app: AppHandle, query: String) -> Result<Vec<SearchResult>, String> {
    let query: String = query.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
    if query.is_empty() {
        return Err("Type something to search for.".to_string());
    }
    tauri::async_runtime::spawn_blocking(move || {
        // After "--" the search can never be read as a yt-dlp option.
        let args = ["--flat-playlist", "--no-warnings", "-J", "--"].iter().map(|a| a.to_string()).chain([format!("ytsearch10:{query}")]).collect();
        let printed = run_ytdlp(&app, args, |_| {})?;
        parse_search(&printed)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parses a real search saved by `yt-dlp --flat-playlist -J "ytsearch10:..." > file`; `SEARCH_JSON` is its path.
    #[test]
    #[ignore = "needs a saved search"]
    fn real_search_output_parses() {
        let json = std::fs::read_to_string(std::env::var("SEARCH_JSON").unwrap()).unwrap();
        let found = parse_search(&json).unwrap();
        for r in &found {
            println!("{} | {} | {:?} | {:?}", r.id, r.title, r.channel, r.duration);
        }
        assert_eq!(found.len(), 10);
    }

    #[test]
    fn search_results_keep_videos_only() {
        let json = r#"{"entries":[
            {"id":"HaMq2nn5ac0","title":"Sam Smith - Lay Me Down","channel":"SAM SMITH","duration":250.0},
            {"id":"UCabcdefghijklmnop","title":"A channel, not a video"},
            {"id":"wx15yVsoZDc","title":"Lay Me Down (Lyrics)","uploader":"Taj Tracks","duration":null}
        ]}"#;
        let found = parse_search(json).unwrap();
        assert_eq!(found.len(), 2);
        assert_eq!(found[0], SearchResult { id: "HaMq2nn5ac0".into(), title: "Sam Smith - Lay Me Down".into(), channel: Some("SAM SMITH".into()), duration: Some(250) });
        assert_eq!((found[1].channel.as_deref(), found[1].duration), (Some("Taj Tracks"), None));
        assert!(parse_search("{}").is_err());
    }
    use crate::test_util::TempDir;

    #[test]
    fn playlist_keeps_playable_videos_only() {
        let json = r#"{"title":"My mix","entries":[
            {"id":"dQw4w9WgXcQ","title":"Song A"},
            {"id":"aaaaaaaaaaa","title":"[Private video]"},
            {"id":"bbbbbbbbbbb","title":"[Deleted video]"},
            {"id":"short","title":"Bad id"},
            {"id":"jNQXAC9IVRw","title":null}
        ]}"#;
        let info = parse_playlist(json).unwrap();
        assert_eq!(info.title, "My mix");
        let titles: Vec<&str> = info.entries.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, ["Song A", "YouTube video"]);
    }

    #[test]
    fn playlist_errors_are_readable() {
        assert!(parse_playlist("not json").unwrap_err().contains("Couldn't read"));
        assert_eq!(parse_playlist(r#"{"title":"x"}"#).unwrap_err(), "That link isn't a playlist.");
        assert_eq!(parse_playlist(r#"{"entries":[]}"#).unwrap_err(), "That playlist has no playable videos.");
    }

    #[test]
    fn download_options_end_with_the_url_after_a_double_dash() {
        let args = download_args(Kind::Audio, Path::new("stage"), "https://example.com/v");
        assert_eq!(&args[args.len() - 2..], ["--", "https://example.com/v"]);
        assert!(args.windows(2).any(|w| w == ["-P", "stage"]));
        assert!(args.contains(&"mp3".to_string()));
        let video = download_args(Kind::Video, Path::new("stage"), "https://example.com/v");
        assert!(video.contains(&"mp4".to_string()) && !video.contains(&"mp3".to_string()));
    }

    #[test]
    fn publish_uses_clean_names_and_never_overwrites() {
        let library = TempDir::new("lib");
        let stage = |tag: &str, body: &[u8], thumb: bool| {
            let s = TempDir::new(tag);
            std::fs::write(s.0.join("Mr. Brightside.mp3"), body).unwrap();
            if thumb {
                std::fs::write(s.0.join("Mr. Brightside.jpg"), b"img").unwrap();
            }
            s
        };
        let first = stage("a", b"one", true);
        let p1 = publish(&first.0.join("Mr. Brightside.mp3"), &library.0, None).unwrap();
        assert_eq!(p1.file_name().unwrap(), "Mr. Brightside.mp3"); // no ID in the name
        assert!(library.0.join("Mr. Brightside.jpg").exists());
        assert!(!first.0.join("Mr. Brightside.mp3").exists()); // it was moved, not copied

        // a different song with the same title: both kept, the new one numbered, thumbnails paired
        let second = stage("b", b"two", true);
        let p2 = publish(&second.0.join("Mr. Brightside.mp3"), &library.0, None).unwrap();
        assert_eq!(p2.file_name().unwrap(), "Mr. Brightside (2).mp3");
        assert!(library.0.join("Mr. Brightside (2).jpg").exists());
        assert_eq!(std::fs::read(&p1).unwrap(), b"one"); // the first one is untouched

        // no thumbnail is fine too
        let third = stage("c", b"three", false);
        let p3 = publish(&third.0.join("Mr. Brightside.mp3"), &library.0, Some("Mr. Brightside")).unwrap();
        assert_eq!(p3.file_name().unwrap(), "Mr. Brightside (3).mp3");
        assert!(!library.0.join("Mr. Brightside (3).jpg").exists());
    }
}
