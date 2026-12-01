mod download;
mod files;
mod icons;
mod jev;
mod names;
mod native;
mod paths;
mod session;
#[cfg(desktop)]
mod shell;
#[cfg(mobile)]
#[path = "shell_mobile.rs"]
mod shell;
mod tags;
mod titles;
mod tools;
#[cfg(test)]
mod test_util;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None));

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(native::init())
        .setup(|app| {
            #[cfg(not(windows))]
            paths::init(app.handle());
            let _ = app;
            Ok(())
        })
        .manage(shell::RunInBackground::default())
        .on_window_event(shell::on_window_event)
        .invoke_handler(tauri::generate_handler![
            files::list_drives,
            files::list_places,
            files::list_dir,
            download::download,
            tools::update_ytdlp,
            download::playlist_info,
            download::search_youtube,
            session::load_session,
            session::save_session,
            files::rename_path,
            files::delete_paths,
            files::make_dir,
            files::reveal_in_explorer,
            files::set_thumbnail,
            icons::get_custom_icons,
            icons::set_custom_icon,
            icons::clear_custom_icon,
            tags::read_tags,
            tags::library_songs,
            tags::song_details,
            tags::save_background,
            native::storage_status,
            native::request_storage,
            native::list_songs,
            native::request_notifications,
            native::set_playback_handler,
            native::playback_state,
            native::take_shared_text,
            native::audio_only,
            native::set_fullscreen,
            native::request_all_files,
            titles::suggest_names,
            titles::retitle_song,
            titles::edit_song,
            shell::close_app,
            shell::set_run_in_background,
            shell::set_open_on_startup
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
