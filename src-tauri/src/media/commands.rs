use std::path::{Path, PathBuf};

use serde::Serialize;
use tauri::{AppHandle, State};

use super::probe;
use crate::error::AppError;
use crate::events::{self, SaveStatusEvent};
use crate::project::model::{now_rfc3339, MediaAsset, Project};
use crate::project::state::AppState;
use crate::project::store::ProjectStore;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportMediaResult {
    pub project: Project,
    pub media: MediaAsset,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaSourceStatus {
    pub available: bool,
    pub path: String,
    pub size_bytes: Option<u64>,
}

#[tauri::command]
pub fn import_media(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportMediaResult, AppError> {
    attach_media(&app, &state, Path::new(&path), false)
}

#[tauri::command]
pub fn relink_media(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<ImportMediaResult, AppError> {
    attach_media(&app, &state, Path::new(&path), true)
}

#[tauri::command]
pub fn media_source_status(path: String) -> MediaSourceStatus {
    let resolved = PathBuf::from(&path);

    MediaSourceStatus {
        available: resolved.is_file(),
        size_bytes: std::fs::metadata(&resolved)
            .ok()
            .map(|metadata| metadata.len()),
        path,
    }
}

fn attach_media(
    app: &AppHandle,
    state: &State<'_, AppState>,
    path: &Path,
    keep_media_id: bool,
) -> Result<ImportMediaResult, AppError> {
    let store = ProjectStore::new(app)?;
    let metadata = probe(path)?;

    let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
    let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;

    let mut asset = metadata.into_asset(&open_project.project.id, path);

    if keep_media_id {
        if let Some(existing) = open_project.project.media.as_ref() {
            asset.id = existing.id.clone();
        }
    }

    open_project.project.media = Some(asset.clone());
    open_project.project.updated_at = now_rfc3339();

    store.save(&open_project.path, &open_project.project)?;

    let saved = open_project.project.clone();
    let saved_at = saved.updated_at.clone();

    drop(open);

    events::emit_save_status(app, SaveStatusEvent::saved(saved_at));

    Ok(ImportMediaResult {
        project: saved,
        media: asset,
    })
}
