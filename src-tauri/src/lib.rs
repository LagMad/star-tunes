mod download;
mod files;
mod icons;
mod names;
mod paths;
mod session;
mod shell;
mod tools;
#[cfg(test)]
mod test_util;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .manage(shell::RunInBackground::default())
        .on_window_event(shell::on_window_event)
        .invoke_handler(tauri::generate_handler![
            files::list_drives,
            files::list_places,
            files::list_dir,
            download::download,
            tools::update_ytdlp,
            download::playlist_info,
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
            shell::close_app,
            shell::set_run_in_background,
            shell::set_open_on_startup
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
