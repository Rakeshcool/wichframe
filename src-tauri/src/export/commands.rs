use std::path::PathBuf;

use serde::Serialize;
use tauri::AppHandle;

use super::{render, ExportFormat, ExportOptions};
use crate::error::AppError;
use crate::project::session;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub path: String,
    pub format: ExportFormat,
    pub annotation_count: usize,
    pub byte_size: usize,
}

#[tauri::command]
pub fn export_project(
    app: AppHandle,
    format: ExportFormat,
    options: ExportOptions,
    path: String,
) -> Result<ExportResult, AppError> {
    let snapshot = session::snapshot(&app)?;
    let output = render(format, &snapshot.project, &options)?;
    let target = PathBuf::from(&path);

    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            crate::storage::ensure_dir(parent)?;
        }
    }

    std::fs::write(&target, &output.bytes)
        .map_err(|error| AppError::ExportFailed(error.to_string()))?;

    Ok(ExportResult {
        path,
        format,
        annotation_count: output.annotation_count,
        byte_size: output.bytes.len(),
    })
}
