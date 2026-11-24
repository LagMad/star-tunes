mod download;
mod files;
mod icons;
mod names;
mod paths;
mod session;
mod tools;
#[cfg(test)]
mod test_util;

use tauri::AppHandle;

/// Quit the whole app, including any pop-out windows.
#[tauri::command]
fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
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
            quit_app
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
