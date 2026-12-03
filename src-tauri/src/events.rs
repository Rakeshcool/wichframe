use serde::Serialize;
use tauri::{AppHandle, Emitter};

use crate::project::model::IndexingStatus;

pub const SAVE_STATUS: &str = "project:save-status";
pub const PROJECT_OPENED: &str = "project:opened";
pub const PROJECT_CLOSED: &str = "project:closed";
pub const INDEXING_PROGRESS: &str = "media:indexing-progress";

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SaveState {
    Idle,
    Saving,
    Saved,
    Failed,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveStatusEvent {
    pub state: SaveState,
    pub message: Option<String>,
    pub saved_at: Option<String>,
}

impl SaveStatusEvent {
    pub fn saved(saved_at: String) -> Self {
        Self {
            state: SaveState::Saved,
            message: None,
            saved_at: Some(saved_at),
        }
    }

    pub fn failed(message: String) -> Self {
        Self {
            state: SaveState::Failed,
            message: Some(message),
            saved_at: None,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectOpenedEvent {
    pub project_id: String,
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectClosedEvent {
    pub project_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexingProgressEvent {
    pub media_id: String,
    pub status: IndexingStatus,
    pub frames_total: u64,
    pub frames_done: u64,
    pub message: Option<String>,
}

pub fn emit_save_status(app: &AppHandle, payload: SaveStatusEvent) {
    let _ = app.emit(SAVE_STATUS, payload);
}

pub fn emit_project_opened(app: &AppHandle, payload: ProjectOpenedEvent) {
    let _ = app.emit(PROJECT_OPENED, payload);
}

pub fn emit_project_closed(app: &AppHandle, payload: ProjectClosedEvent) {
    let _ = app.emit(PROJECT_CLOSED, payload);
}

pub fn emit_indexing_progress(app: &AppHandle, payload: IndexingProgressEvent) {
    let _ = app.emit(INDEXING_PROGRESS, payload);
}
