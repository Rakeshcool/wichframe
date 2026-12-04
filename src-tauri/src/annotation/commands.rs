use std::path::Path;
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

    let (project, path, project_id, orphaned) = {
        let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;
        let removed = open_project
            .project
            .annotations
            .iter()
            .find(|annotation| annotation.id == annotation_id)
            .cloned();

        open_project
            .project
            .annotations
            .retain(|annotation| annotation.id != annotation_id);
        let orphaned = orphaned_screenshot(&open_project.project.annotations, removed.as_ref());
        open_project.project.updated_at = now_rfc3339();

        (
            open_project.project.clone(),
            open_project.path.clone(),
            open_project.project.id.clone(),
            orphaned,
        )
    };

    session::save_open(&app, &store, &path, &project)?;

    if let Some(screenshot) = orphaned {
        let directory = store.project_dir(&project_id).join("screenshots");
        let _ = storage::remove_within(&directory, Path::new(&screenshot));
    }

    Ok(project)
}

fn orphaned_screenshot(annotations: &[Annotation], removed: Option<&Annotation>) -> Option<String> {
    let path = removed?.screenshot_path.clone()?;
    let still_used = annotations
        .iter()
        .any(|annotation| annotation.screenshot_path.as_deref() == Some(path.as_str()));

    if still_used {
        None
    } else {
        Some(path)
    }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::{AnnotationKind, AnnotationStatus};

    fn annotation(id: &str, screenshot: Option<&str>) -> Annotation {
        Annotation {
            id: id.to_string(),
            project_id: "project".to_string(),
            media_id: "media".to_string(),
            kind: AnnotationKind::Point,
            start_frame_index: 0,
            end_frame_index: 0,
            start_pts: "0".to_string(),
            end_pts: "0".to_string(),
            category_id: "general-feedback".to_string(),
            comment: "note".to_string(),
            status: AnnotationStatus::Open,
            priority: None,
            screenshot_path: screenshot.map(str::to_string),
            screenshot_frame_index: screenshot.map(|_| 0),
            created_at: "2026-01-01T00:00:00Z".to_string(),
            updated_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn orphaned_screenshot_returns_the_removed_file() {
        let removed = annotation("gone", Some("C:/project/screenshots/a.png"));

        assert_eq!(
            orphaned_screenshot(&[], Some(&removed)),
            Some("C:/project/screenshots/a.png".to_string())
        );
    }

    #[test]
    fn orphaned_screenshot_keeps_files_another_entry_still_uses() {
        let removed = annotation("gone", Some("C:/project/screenshots/a.png"));
        let kept = annotation("kept", Some("C:/project/screenshots/a.png"));

        assert_eq!(orphaned_screenshot(&[kept], Some(&removed)), None);
    }

    #[test]
    fn orphaned_screenshot_ignores_entries_without_a_screenshot() {
        let removed = annotation("gone", None);

        assert_eq!(orphaned_screenshot(&[], Some(&removed)), None);
        assert_eq!(orphaned_screenshot(&[], None), None);
    }
}
