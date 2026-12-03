mod annotation;
mod error;
pub mod export;
pub mod events;
pub mod index;
pub mod media;
mod project;
mod storage;
mod tools;

use project::state::AppState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .manage(index::IndexState::default())
        .invoke_handler(tauri::generate_handler![
            project::commands::app_info,
            project::commands::create_project,
            project::commands::open_project,
            project::commands::save_project,
            project::commands::close_project,
            project::commands::list_recent_projects,
            media::commands::import_media,
            media::commands::relink_media,
            media::commands::media_source_status,
            index::commands::index_media,
            index::commands::frame_index,
            annotation::commands::save_annotation,
            annotation::commands::delete_annotation,
            annotation::commands::save_category,
            annotation::commands::capture_frame,
            export::commands::export_project,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Wichframe");
}
