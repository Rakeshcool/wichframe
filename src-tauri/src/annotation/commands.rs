use std::process::{Command, Stdio};

use serde::Serialize;
use tauri::{AppHandle, State};

use super::{build_annotation, build_category, AnnotationInput, CategoryInput};
use crate::error::AppError;
use crate::index::load_index;
use crate::project::model::{now_rfc3339, Annotation, Project};
use crate::project::session;
use crate::project::state::AppState;
use crate::project::store::ProjectStore;
use crate::storage;
use crate::tools;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationResult {
    pub project: Project,
    pub annotation: Annotation,
}

#[tauri::command]
pub fn save_annotation(
    app: AppHandle,
    state: State<'_, AppState>,
    input: AnnotationInput,
) -> Result<AnnotationResult, AppError> {
    let store = ProjectStore::new(&app)?;

    let (project, path, annotation) = {
        let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;
        let media = open_project
            .project
            .media
            .clone()
            .ok_or_else(|| AppError::MediaNotFound("no media is attached".to_string()))?;
        let index = load_index(&app, &media).ok_or_else(|| {
            AppError::IndexUnavailable(
                "index the video before adding feedback so frames resolve exactly".to_string(),
            )
        })?;
        let existing = input.id.as_ref().and_then(|id| {
            open_project
                .project
                .annotations
                .iter()
                .find(|annotation| &annotation.id == id)
        });

        if input.id.is_some() && existing.is_none() {
            return Err(AppError::InvalidAnnotation(
                "that annotation no longer exists".to_string(),
            ));
        }

        let annotation = build_annotation(
            &input,
            &open_project.project,
            &media,
            &index,
            existing,
        )?;

        open_project
            .project
            .annotations
            .retain(|entry| entry.id != annotation.id);
        open_project.project.annotations.push(annotation.clone());
        open_project.project.updated_at = now_rfc3339();

        (
            open_project.project.clone(),
            open_project.path.clone(),
            annotation,
        )
    };

    session::save_open(&app, &store, &path, &project)?;

    Ok(AnnotationResult {
        project,
        annotation,
    })
}

#[tauri::command]
pub fn delete_annotation(
    app: AppHandle,
    state: State<'_, AppState>,
    annotation_id: String,
) -> Result<Project, AppError> {
    let store = ProjectStore::new(&app)?;

    let (project, path) = {
        let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;

        open_project
            .project
            .annotations
            .retain(|annotation| annotation.id != annotation_id);
        open_project.project.updated_at = now_rfc3339();

        (open_project.project.clone(), open_project.path.clone())
    };

    session::save_open(&app, &store, &path, &project)?;

    Ok(project)
}

#[tauri::command]
pub fn save_category(
    app: AppHandle,
    state: State<'_, AppState>,
    input: CategoryInput,
) -> Result<Project, AppError> {
    let store = ProjectStore::new(&app)?;

    let (project, path) = {
        let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;
        let category = build_category(&input, &open_project.project)?;

        open_project
            .project
            .categories
            .retain(|entry| entry.id != category.id);
        open_project.project.categories.push(category);
        open_project
            .project
            .categories
            .sort_by_key(|entry| entry.sort_order);
        open_project.project.updated_at = now_rfc3339();

        (
            open_project.project.clone(),
            open_project.path.clone(),
        )
    };

    session::save_open(&app, &store, &path, &project)?;

    Ok(project)
}

#[tauri::command]
pub fn capture_frame(
    app: AppHandle,
    state: State<'_, AppState>,
    frame_index: i64,
) -> Result<String, AppError> {
    let store = ProjectStore::new(&app)?;

    let (project_id, media, index) = {
        let open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_ref().ok_or(AppError::NoOpenProject)?;
        let media = open_project
            .project
            .media
            .clone()
            .ok_or_else(|| AppError::MediaNotFound("no media is attached".to_string()))?;
        let index = load_index(&app, &media).ok_or_else(|| {
            AppError::IndexUnavailable("index the video before capturing a frame".to_string())
        })?;

        (open_project.project.id.clone(), media, index)
    };

    let frame = usize::try_from(frame_index)
        .ok()
        .and_then(|position| index.frames.get(position))
        .ok_or_else(|| {
            AppError::ScreenshotFailed(format!("frame {frame_index} is outside the index"))
        })?;
    let seconds = frame.pts as f64 * index.time_base.num as f64 / index.time_base.den as f64;
    let seconds_text = format!("{seconds:.6}");

    let directory = store.project_dir(&project_id).join("screenshots");
    storage::ensure_dir(&directory)?;

    let path = directory.join(format!("{}-{:06}.png", media.id, frame_index));
    let output = path.to_string_lossy().to_string();

    let status = Command::new(tools::ffmpeg())
        .args([
            "-hide_banner",
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &seconds_text,
            "-i",
            &media.source_path,
            "-frames:v",
            "1",
            "-y",
            &output,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => AppError::FfmpegMissing,
            _ => AppError::Io(error.to_string()),
        })?;

    if !status.success() || !path.is_file() {
        return Err(AppError::ScreenshotFailed(
            "ffmpeg could not export that frame".to_string(),
        ));
    }

    Ok(output)
}
