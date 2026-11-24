//! The phone's own abilities (storage permission, later downloads and background playback), provided by
//! the Kotlin class NativePlugin in the Android project. On Windows none of this is needed.

use tauri::plugin::{Builder, TauriPlugin};
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
struct Native(tauri::plugin::PluginHandle<tauri::Wry>);

/// Registers NativePlugin on Android. A plugin with no commands of its own: the commands below call it.
pub fn init() -> TauriPlugin<tauri::Wry> {
    Builder::new("native")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                let handle = api.register_android_plugin("com.startunes.app", "NativePlugin")?;
                app.manage(Native(handle));
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);
            Ok(())
        })
        .build()
}

#[cfg(target_os = "android")]
#[derive(serde::Deserialize)]
struct Granted {
    granted: bool,
}

#[cfg(target_os = "android")]
async fn ask(app: &tauri::AppHandle, command: &str) -> Result<bool, String> {
    let native = app.state::<Native>();
    let answer: Granted = native.0.run_mobile_plugin_async(command, ()).await.map_err(|e| e.to_string())?;
    Ok(answer.granted)
}

#[cfg(target_os = "android")]
#[derive(serde::Deserialize)]
struct YtdlpResult {
    ok: bool,
    out: Option<String>,
    error: Option<String>,
}

/// Run yt-dlp on the phone (the Kotlin side owns the program), with the command line built here.
/// `on_line` gets each line yt-dlp prints, as it prints it; the result is everything it printed.
#[cfg(target_os = "android")]
pub(crate) fn run_ytdlp(app: &tauri::AppHandle, args: Vec<String>, on_line: impl Fn(&str) + Send + Sync + 'static) -> Result<String, String> {
    use tauri::ipc::{Channel, InvokeResponseBody};

    // Kotlin sends one {"line": "..."} message per line through this channel.
    let lines = Channel::<serde_json::Value>::new(move |body| {
        if let InvokeResponseBody::Json(json) = body {
            if let Some(line) = serde_json::from_str::<serde_json::Value>(&json).ok().and_then(|v| v["line"].as_str().map(str::to_owned)) {
                on_line(&line);
            }
        }
        Ok(())
    });
    let native = app.state::<Native>();
    let result: YtdlpResult = native
        .0
        .run_mobile_plugin("runYtdlp", serde_json::json!({ "args": args, "lines": lines }))
        .map_err(|e| e.to_string())?;
    if result.ok {
        Ok(result.out.unwrap_or_default())
    } else {
        Err(crate::tools::last_error(&result.error.unwrap_or_default()))
    }
}

/// Update yt-dlp on the phone. Returns a sentence to show.
#[cfg(target_os = "android")]
pub(crate) async fn update_ytdlp(app: &tauri::AppHandle) -> Result<String, String> {
    #[derive(serde::Deserialize)]
    struct Updated {
        message: String,
    }
    let native = app.state::<Native>();
    let updated: Updated = native.0.run_mobile_plugin_async("updateYtdlp", ()).await.map_err(|e| e.to_string())?;
    Ok(updated.message)
}

/// One song from Android's media index.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Song {
    path: String,
    title: String,
    artist: Option<String>,
    /// Length in seconds.
    duration: u64,
}

/// Every song on the phone. `asked` is how many unindexed files a full scan asked Android to add.
#[derive(serde::Serialize, serde::Deserialize, Default)]
pub struct Songs {
    songs: Vec<Song>,
    asked: u32,
}

/// All the songs on the phone, from Android's own index. A full scan first looks through the whole
/// storage for audio files Android hasn't indexed yet and asks it to add them. Empty on Windows.
#[tauri::command]
pub async fn list_songs(app: tauri::AppHandle, full_scan: bool) -> Result<Songs, String> {
    #[cfg(target_os = "android")]
    {
        let native = app.state::<Native>();
        native
            .0
            .run_mobile_plugin_async("listSongs", serde_json::json!({ "fullScan": full_scan }))
            .await
            .map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (app, full_scan);
        Ok(Songs::default())
    }
}

/// Android 13+ only shows the playback notification if allowed. Asks once; does nothing elsewhere.
#[tauri::command]
pub async fn request_notifications(app: tauri::AppHandle) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let native = app.state::<Native>();
        native.0.run_mobile_plugin_async::<serde_json::Value>("requestNotifications", ()).await.map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "android"))]
    let _ = app;
    Ok(())
}

/// Where the notification's, lock screen's and headset's buttons send their presses (play, pause, next, previous).
#[tauri::command]
pub async fn set_playback_handler(app: tauri::AppHandle, on_event: tauri::ipc::Channel<serde_json::Value>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let native = app.state::<Native>();
        native
            .0
            .run_mobile_plugin_async::<serde_json::Value>("setPlaybackHandler", serde_json::json!({ "handler": on_event }))
            .await
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "android"))]
    let _ = (app, on_event);
    Ok(())
}

/// Tell the phone what is playing, so the notification and the keep-alive service follow it. No title means nothing is.
#[tauri::command]
pub async fn playback_state(app: tauri::AppHandle, playing: bool, title: Option<String>) -> Result<(), String> {
    #[cfg(target_os = "android")]
    {
        let native = app.state::<Native>();
        native
            .0
            .run_mobile_plugin_async::<serde_json::Value>("playbackState", serde_json::json!({ "playing": playing, "title": title }))
            .await
            .map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_os = "android"))]
    let _ = (app, playing, title);
    Ok(())
}

/// Can the app see the music on the phone? Always true on Windows.
#[tauri::command]
pub async fn storage_status(app: tauri::AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    return ask(&app, "storageStatus").await;
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(true)
    }
}

/// Show Android's permission prompt for music, videos and pictures. Returns whether music is now allowed.
#[tauri::command]
pub async fn request_storage(app: tauri::AppHandle) -> Result<bool, String> {
    #[cfg(target_os = "android")]
    return ask(&app, "requestStorage").await;
    #[cfg(not(target_os = "android"))]
    {
        let _ = app;
        Ok(true)
    }
}
