use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use super::model::Project;
use super::state::AppState;
use super::store::ProjectStore;
use crate::error::AppError;
use crate::events::{self, SaveStatusEvent};

pub struct Snapshot {
    pub project: Project,
    pub path: PathBuf,
}

pub fn snapshot(app: &AppHandle) -> Result<Snapshot, AppError> {
    let state = app.state::<AppState>();
    let open = state.open.lock().map_err(|_| AppError::StateLock)?;
    let open_project = open.as_ref().ok_or(AppError::NoOpenProject)?;

    Ok(Snapshot {
        project: open_project.project.clone(),
        path: open_project.path.clone(),
    })
}

pub fn save_open(
    app: &AppHandle,
    store: &ProjectStore,
    path: &Path,
    project: &Project,
) -> Result<(), AppError> {
    store.save(path, project)?;

    let state = app.state::<AppState>();

    if let Ok(mut open) = state.open.lock() {
        if let Some(open_project) = open.as_mut() {
            if open_project.project.id == project.id {
                open_project.project = project.clone();
            }
        }
    }

    events::emit_save_status(app, SaveStatusEvent::saved(project.updated_at.clone()));

    Ok(())
}
