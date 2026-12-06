use std::path::Path;
use std::process::{Command, Stdio};

use serde::Serialize;
use tauri::{AppHandle, State};

use super::{build_annotation, build_category, AnnotationInput, CategoryInput};
use crate::error::AppError;
use crate::index::load_index;
use crate::project::model::{now_rfc3339, Annotation, Project};
use crate::project::session;
use crate::project::state::{AppState, PendingDelete};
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

    let (project, path, expired) = {
        let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;
        let project_id = open_project.project.id.clone();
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
        let expired = match removed {
            Some(annotation) => {
                let mut pending = state
                    .pending_deletes
                    .lock()
                    .map_err(|_| AppError::StateLock)?;

                stage_delete(
                    &mut pending,
                    &project_id,
                    &open_project.project.annotations,
                    annotation,
                )
            }
            None => Vec::new(),
        };
        open_project.project.updated_at = now_rfc3339();

        (
            open_project.project.clone(),
            open_project.path.clone(),
            expired,
        )
    };

    session::save_open(&app, &store, &path, &project)?;
    discard_screenshots(&store, &project.id, &expired);

    Ok(project)
}

#[tauri::command]
pub fn restore_annotation(
    app: AppHandle,
    state: State<'_, AppState>,
    annotation_id: String,
) -> Result<AnnotationResult, AppError> {
    let store = ProjectStore::new(&app)?;

    let (project, path, annotation) = {
        let mut open = state.open.lock().map_err(|_| AppError::StateLock)?;
        let open_project = open.as_mut().ok_or(AppError::NoOpenProject)?;
        let project_id = open_project.project.id.clone();
        let entry = {
            let mut pending = state
                .pending_deletes
                .lock()
                .map_err(|_| AppError::StateLock)?;

            take_pending(&mut pending, &project_id, &annotation_id)
        }
        .ok_or_else(|| {
            AppError::InvalidAnnotation("that feedback can no longer be restored".to_string())
        })?;
        let mut annotation = restore_entry(entry);

        annotation.updated_at = now_rfc3339();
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

pub fn discard_pending_deletes(
    state: &AppState,
    store: &ProjectStore,
    project_id: &str,
    annotations: &[Annotation],
) {
    let expired = {
        let Ok(mut pending) = state.pending_deletes.lock() else {
            return;
        };
        let expired = expired_screenshots(&pending, project_id, annotations);

        pending.retain(|entry| entry.project_id != project_id);

        expired
    };

    discard_screenshots(store, project_id, &expired);
}

fn stage_delete(
    pending: &mut Vec<PendingDelete>,
    project_id: &str,
    annotations: &[Annotation],
    removed: Annotation,
) -> Vec<String> {
    let owned_screenshot = orphaned_screenshot(annotations, Some(&removed));
    let expired = expired_screenshots(pending, project_id, annotations);

    pending.retain(|entry| entry.project_id != project_id);
    pending.push(PendingDelete {
        project_id: project_id.to_string(),
        annotation: removed,
        owned_screenshot,
    });

    expired
}

fn expired_screenshots(
    pending: &[PendingDelete],
    project_id: &str,
    annotations: &[Annotation],
) -> Vec<String> {
    pending
        .iter()
        .filter(|entry| entry.project_id == project_id)
        .filter_map(|entry| entry.owned_screenshot.as_deref())
        .filter(|path| !path_in_use(annotations, path))
        .map(str::to_string)
        .collect()
}

fn take_pending(
    pending: &mut Vec<PendingDelete>,
    project_id: &str,
    annotation_id: &str,
) -> Option<PendingDelete> {
    let position = pending
        .iter()
        .position(|entry| entry.project_id == project_id && entry.annotation.id == annotation_id)?;

    Some(pending.remove(position))
}

fn restore_entry(entry: PendingDelete) -> Annotation {
    let mut annotation = entry.annotation;

    if let Some(path) = annotation.screenshot_path.clone() {
        if !Path::new(&path).is_file() {
            annotation.screenshot_path = None;
            annotation.screenshot_frame_index = None;
        }
    }

    annotation
}

fn path_in_use(annotations: &[Annotation], path: &str) -> bool {
    annotations
        .iter()
        .any(|annotation| annotation.screenshot_path.as_deref() == Some(path))
}

fn discard_screenshots(store: &ProjectStore, project_id: &str, paths: &[String]) {
    let directory = store.project_dir(project_id).join("screenshots");

    for path in paths {
        let _ = storage::remove_within(&directory, Path::new(path));
    }
}

fn orphaned_screenshot(annotations: &[Annotation], removed: Option<&Annotation>) -> Option<String> {
    let path = removed?.screenshot_path.clone()?;

    if path_in_use(annotations, &path) {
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

    #[test]
    fn deleting_keeps_the_screenshot_until_undo_is_taken() {
        let root = std::env::temp_dir().join(format!("wichframe-undo-{}", uuid::Uuid::new_v4()));
        let screenshots = root.join("screenshots");
        std::fs::create_dir_all(&screenshots).unwrap();
        let shot = screenshots.join("media-000010.png");
        std::fs::write(&shot, b"png").unwrap();
        let shot_text = shot.to_string_lossy().to_string();
        let removed = annotation("gone", Some(&shot_text));
        let mut pending = Vec::new();

        let expired = stage_delete(&mut pending, "project", &[], removed);

        assert!(expired.is_empty());
        assert_eq!(pending.len(), 1);
        assert_eq!(
            pending[0].owned_screenshot.as_deref(),
            Some(shot_text.as_str())
        );
        assert!(
            shot.is_file(),
            "the screenshot must survive until undo expires"
        );

        let restored =
            take_pending(&mut pending, "project", "gone").expect("undo should be available");
        let restored = restore_entry(restored);

        assert_eq!(restored.id, "gone");
        assert_eq!(
            restored.screenshot_path.as_deref(),
            Some(shot_text.as_str())
        );
        assert_eq!(restored.screenshot_frame_index, Some(0));
        assert!(shot.is_file());
        assert!(pending.is_empty());

        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_newer_delete_expires_the_previous_undo() {
        let first = annotation("first", Some("C:/project/screenshots/a.png"));
        let second = annotation("second", Some("C:/project/screenshots/b.png"));
        let mut pending = Vec::new();

        assert!(stage_delete(&mut pending, "project", &[], first).is_empty());
        let expired = stage_delete(&mut pending, "project", &[], second);

        assert_eq!(expired, vec!["C:/project/screenshots/a.png".to_string()]);
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].annotation.id, "second");
        assert!(take_pending(&mut pending, "project", "first").is_none());
    }

    #[test]
    fn a_shared_screenshot_is_not_owned_by_the_undo() {
        let shared = "C:/project/screenshots/a.png";
        let kept = annotation("kept", Some(shared));
        let removed = annotation("gone", Some(shared));
        let mut pending = Vec::new();

        stage_delete(&mut pending, "project", &[kept], removed);

        assert_eq!(pending[0].owned_screenshot, None);
    }

    #[test]
    fn restoring_clears_a_screenshot_that_no_longer_exists() {
        let missing = std::env::temp_dir()
            .join(format!("wichframe-missing-{}", uuid::Uuid::new_v4()))
            .join("shot.png");
        let missing_text = missing.to_string_lossy().to_string();
        let removed = annotation("gone", Some(&missing_text));
        let mut pending = Vec::new();

        stage_delete(&mut pending, "project", &[], removed);
        let restored = restore_entry(pending.remove(0));

        assert_eq!(restored.screenshot_path, None);
        assert_eq!(restored.screenshot_frame_index, None);
    }
}
