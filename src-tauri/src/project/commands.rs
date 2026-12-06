use std::path::PathBuf;

use tauri::{AppHandle, State};

use super::model::{
    now_rfc3339, AppInfo, OpenProjectResult, Project, PROJECT_EXTENSION, PROJECT_SCHEMA_VERSION,
};
use super::state::{AppState, OpenProject};
use super::store::ProjectStore;
use crate::error::AppError;
use crate::events::{self, ProjectClosedEvent, ProjectOpenedEvent, SaveStatusEvent};

#[tauri::command]
pub fn app_info(app: AppHandle) -> Result<AppInfo, AppError> {
    let store = ProjectStore::new(&app)?;
    let package = app.package_info();

    Ok(AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        schema_version: PROJECT_SCHEMA_VERSION,
        project_file_extension: PROJECT_EXTENSION.to_string(),
        app_data_dir: store.root().to_string_lossy().to_string(),
    })
}

#[tauri::command]
pub fn create_project(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<OpenProjectResult, AppError> {
    let store = ProjectStore::new(&app)?;
    let project = store.create(&name)?;
    let path = store.project_file(&project.id);
    let summary = store.remember(&project, &path)?;

    events::emit_project_opened(
        &app,
        ProjectOpenedEvent {
            project_id: project.id.clone(),
            name: project.name.clone(),
            path: summary.path.clone(),
        },
    );

    let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;

    if let Some(previous) = open.as_ref() {
        crate::annotation::commands::discard_pending_deletes(
            &state,
            &store,
            &previous.project.id,
            &previous.project.annotations,
        );
    }

    *open = Some(OpenProject {
        project: project.clone(),
        path,
    });

    Ok(OpenProjectResult { project, summary })
}

#[tauri::command]
pub fn open_project(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> Result<OpenProjectResult, AppError> {
    let store = ProjectStore::new(&app)?;
    let resolved = PathBuf::from(&path);
    let project = store.load(&resolved)?;

    if let Some(directory) = resolved.parent() {
        let _ = crate::annotation::prune_orphaned_screenshots(
            &directory.join("screenshots"),
            &project.annotations,
        );
    }

    let summary = store.remember(&project, &resolved)?;

    events::emit_project_opened(
        &app,
        ProjectOpenedEvent {
            project_id: project.id.clone(),
            name: project.name.clone(),
            path: summary.path.clone(),
        },
    );

    let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;

    if let Some(previous) = open.as_ref() {
        crate::annotation::commands::discard_pending_deletes(
            &state,
            &store,
            &previous.project.id,
            &previous.project.annotations,
        );
    }

    *open = Some(OpenProject {
        project: project.clone(),
        path: resolved,
    });

    Ok(OpenProjectResult { project, summary })
}

#[tauri::command]
pub fn save_project(
    app: AppHandle,
    state: State<'_, AppState>,
    mut project: Project,
) -> Result<Project, AppError> {
    let store = ProjectStore::new(&app)?;
    let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
    let current = open.as_mut().ok_or(AppError::NoOpenProject)?;

    if current.project.id != project.id {
        return Err(AppError::ProjectNotOpen(project.id));
    }

    project.schema_version = PROJECT_SCHEMA_VERSION;
    project.updated_at = now_rfc3339();

    store.save(&current.path, &project)?;
    current.project = project.clone();

    let saved_at = project.updated_at.clone();
    drop(open);

    events::emit_save_status(&app, SaveStatusEvent::saved(saved_at));

    Ok(project)
}

#[tauri::command]
pub fn close_project(app: AppHandle, state: State<'_, AppState>) -> Result<(), AppError> {
    let store = ProjectStore::new(&app)?;
    let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;

    if let Some(project) = open.as_ref() {
        crate::annotation::commands::discard_pending_deletes(
            &state,
            &store,
            &project.project.id,
            &project.project.annotations,
        );
    }

    if let Some(project) = open.take() {
        drop(open);

        events::emit_project_closed(
            &app,
            ProjectClosedEvent {
                project_id: project.project.id,
            },
        );
    }

    Ok(())
}

#[tauri::command]
pub fn list_recent_projects(app: AppHandle) -> Result<Vec<super::model::ProjectSummary>, AppError> {
    let store = ProjectStore::new(&app)?;

    store.recents()
}
