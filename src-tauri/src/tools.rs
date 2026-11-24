//! The bundled yt-dlp and ffmpeg programs.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Stops a console window from flashing up every time we start yt-dlp.
pub(crate) const CREATE_NO_WINDOW: u32 = 0x0800_0000;

/// yt-dlp and ffmpeg are bundled as sidecars and end up next to the app's own exe.
pub(crate) fn tool_dir() -> Result<PathBuf, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    exe.parent().map(Path::to_path_buf).ok_or_else(|| "Can't find the app folder.".to_string())
}

pub(crate) fn tool(name: &str) -> Result<PathBuf, String> {
    let path = tool_dir()?.join(format!("{name}.exe"));
    if path.exists() {
        Ok(path)
    } else {
        Err(format!("{name}.exe is missing from {}.", path.parent().unwrap_or(&path).display()))
    }
}

/// The last meaningful line of yt-dlp's error output, without the "ERROR:" prefix.
pub(crate) fn last_error(stderr: &str) -> String {
    let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let line = lines.iter().rev().find(|l| l.starts_with("ERROR:")).or(lines.last());
    line.map_or("The download failed for an unknown reason.".to_string(), |l| {
        l.trim_start_matches("ERROR:").trim().to_string()
    })
}

/// Run ffmpeg on an image. Its own error output is long and cryptic, so failures get a plain message.
pub(crate) fn ffmpeg_image(input: &str, output: &Path, extra: &[&str]) -> Result<(), String> {
    let out = Command::new(tool("ffmpeg")?)
        .args(["-y", "-v", "error", "-i"])
        .arg(input)
        .args(["-frames:v", "1"])
        .args(extra)
        .arg(output)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("That file couldn't be read as an image. Try a different picture.".to_string())
    }
}

/// Sites change often and break yt-dlp; this updates it in place. Returns yt-dlp's last status line.
#[tauri::command]
pub async fn update_ytdlp() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let out = Command::new(tool("yt-dlp")?)
            .arg("-U")
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| e.to_string())?;
        let text = String::from_utf8_lossy(&out.stdout);
        let last = text.lines().map(str::trim).filter(|l| !l.is_empty()).last().unwrap_or("No update information.");
        if out.status.success() { Ok(last.to_string()) } else { Err(last_error(&String::from_utf8_lossy(&out.stderr))) }
    })
    .await
    .map_err(|e| e.to_string())?
}
