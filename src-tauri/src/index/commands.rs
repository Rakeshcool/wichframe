use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use tauri::AppHandle;

use super::{
    cache_dirs, clear_cached_index, count_thumbnails, decode, load_index, reset_thumbnails,
    summary, write_index, FrameIndex, FrameIndexSummary, FrameRecord,
};
use crate::error::AppError;
use crate::events::{self, IndexingProgressEvent};
use crate::project::model::{now_rfc3339, IndexingStatus, MediaAsset, Project};
use crate::project::session;
use crate::project::store::ProjectStore;
use crate::settings;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexMediaResult {
    pub project: Project,
    pub index: FrameIndexSummary,
}

struct OpenMedia {
    path: PathBuf,
    project: Project,
    media: MediaAsset,
}

#[tauri::command]
pub async fn index_media(
    app: AppHandle,
    media_id: String,
    force: bool,
) -> Result<IndexMediaResult, AppError> {
    tauri::async_runtime::spawn_blocking(move || run_index(&app, &media_id, force))
        .await
        .map_err(|error| AppError::IndexFailed(error.to_string()))?
}

#[tauri::command]
pub fn frame_index(
    app: AppHandle,
    media_id: String,
) -> Result<Option<FrameIndexSummary>, AppError> {
    let open = open_media(&app, &media_id)?;

    let Some(index) = load_index(&app, &open.media) else {
        return Ok(None);
    };

    Ok(Some(summary(&app, &open.media, &index)?))
}

fn run_index(app: &AppHandle, media_id: &str, force: bool) -> Result<IndexMediaResult, AppError> {
    let store = ProjectStore::new(app)?;
    let mut open = open_media(app, media_id)?;

    let existing = if force {
        None
    } else {
        load_index(app, &open.media)
    };
    let (index, partial) = match existing {
        Some(index) => {
            let partial = index.partial;

            (index, partial)
        }
        None => decode_index(app, &store, &mut open)?,
    };

    let indexed = index.frame_count() as u64;

    open.media.indexed_frame_count = Some(indexed);
    open.media.indexing_status = if partial {
        IndexingStatus::PartiallyIndexed
    } else {
        IndexingStatus::FullyIndexed
    };
    open.media.warnings = indexing_warnings(&open.media, indexed, partial);

    persist(app, &store, &open.path, &mut open.project, &open.media)?;

    emit_progress(
        app,
        &open.media,
        open.media.indexing_status,
        indexed,
        indexed,
        None,
    );

    Ok(IndexMediaResult {
        project: open.project,
        index: summary(app, &open.media, &index)?,
    })
}

fn decode_index(
    app: &AppHandle,
    store: &ProjectStore,
    open: &mut OpenMedia,
) -> Result<(Arc<FrameIndex>, bool), AppError> {
    let estimate = estimate_frames(&open.media);

    emit_progress(
        app,
        &open.media,
        IndexingStatus::Indexing,
        estimate,
        0,
        None,
    );

    let quality = settings::preview_quality(app)?;
    let dirs = cache_dirs(app, &open.media, quality)?;

    clear_cached_index(app, &open.media.id);
    reset_thumbnails(&dirs.thumbnails)?;

    let progress_app = app.clone();
    let progress_media = open.media.id.clone();

    let decoded = match decode::decode_frames(
        Path::new(&open.media.source_path),
        &dirs.thumbnails,
        quality.thumbnail_height(),
        |done| {
            events::emit_indexing_progress(
                &progress_app,
                IndexingProgressEvent {
                    media_id: progress_media.clone(),
                    status: IndexingStatus::Indexing,
                    frames_total: estimate,
                    frames_done: done,
                    message: None,
                },
            );
        },
    ) {
        Ok(decoded) => decoded,
        Err(error) => {
            record_failure(app, store, open, &error.to_string())?;
            return Err(error);
        }
    };

    let thumbnails = count_thumbnails(&dirs.thumbnails);
    let mut frames = decoded.frames;
    let missing_thumbnails = thumbnails < frames.len() as u64;

    frames.truncate(thumbnails as usize);
    fill_durations(&mut frames, &open.media);

    if frames.is_empty() {
        record_failure(app, store, open, &decoded.diagnostics)?;

        return Err(AppError::IndexFailed(decoded.diagnostics));
    }

    let partial = !decoded.succeeded || decoded.holes || missing_thumbnails;
    let index = write_index(app, &open.media, frames, partial, quality)?;

    Ok((index, partial))
}

fn record_failure(
    app: &AppHandle,
    store: &ProjectStore,
    open: &mut OpenMedia,
    diagnostics: &str,
) -> Result<(), AppError> {
    open.media.indexed_frame_count = None;
    open.media.indexing_status = IndexingStatus::Failed;
    open.media.warnings = failed_warnings(&open.media, diagnostics);

    persist(app, store, &open.path, &mut open.project, &open.media)?;

    emit_progress(
        app,
        &open.media,
        IndexingStatus::Failed,
        0,
        0,
        Some(failure_detail(diagnostics).to_string()),
    );

    Ok(())
}

fn open_media(app: &AppHandle, media_id: &str) -> Result<OpenMedia, AppError> {
    let snapshot = session::snapshot(app)?;
    let media = snapshot
        .project
        .media
        .clone()
        .filter(|media| media.id == media_id)
        .ok_or_else(|| AppError::MediaNotFound(media_id.to_string()))?;

    Ok(OpenMedia {
        path: snapshot.path,
        project: snapshot.project,
        media,
    })
}

fn persist(
    app: &AppHandle,
    store: &ProjectStore,
    project_path: &Path,
    project: &mut Project,
    media: &MediaAsset,
) -> Result<(), AppError> {
    project.media = Some(media.clone());
    project.updated_at = now_rfc3339();

    session::save_open(app, store, project_path, project)
}

fn emit_progress(
    app: &AppHandle,
    media: &MediaAsset,
    status: IndexingStatus,
    total: u64,
    done: u64,
    message: Option<String>,
) {
    events::emit_indexing_progress(
        app,
        IndexingProgressEvent {
            media_id: media.id.clone(),
            status,
            frames_total: total,
            frames_done: done,
            message,
        },
    );
}

fn estimate_frames(media: &MediaAsset) -> u64 {
    let rate = media.average_frame_rate.or(media.nominal_frame_rate);

    if let (Some(duration), Some(rate)) = (media.duration_seconds, rate) {
        if rate.is_valid() && duration > 0.0 {
            return (duration * rate.as_f64()).round().max(1.0) as u64;
        }
    }

    media.declared_frame_count.unwrap_or(0)
}

fn fill_durations(frames: &mut [FrameRecord], media: &MediaAsset) {
    let fallback = media
        .nominal_frame_rate
        .filter(|rate| rate.is_valid())
        .and_then(|rate| media.time_base.map(|time_base| (rate, time_base)))
        .map(|(rate, time_base)| {
            (time_base.den as f64 / (time_base.num as f64 * rate.as_f64())).round() as i64
        })
        .unwrap_or(0);

    for index in 0..frames.len() {
        if frames[index].duration > 0 {
            continue;
        }

        let next = frames
            .get(index + 1)
            .map(|frame| frame.pts)
            .unwrap_or(frames[index].pts + fallback);

        frames[index].duration = (next - frames[index].pts).max(0);
    }
}

fn source_warnings(media: &MediaAsset) -> Vec<String> {
    media
        .warnings
        .iter()
        .filter(|warning| {
            !warning.starts_with("Declared frame count")
                && !warning.starts_with("Variable frame rate detected")
                && !warning.starts_with("The video stream did not report a frame rate")
                && !warning.starts_with("Index decoded ")
                && !warning.starts_with("Indexing stopped early")
                && !warning.starts_with("Frame indexing failed")
        })
        .cloned()
        .collect()
}

fn indexing_warnings(media: &MediaAsset, indexed: u64, partial: bool) -> Vec<String> {
    let mut warnings = source_warnings(media);

    if media.is_variable_frame_rate == Some(true) {
        warnings.push(
            "Variable frame rate detected. Frame timing comes from decoded presentation timestamps."
                .to_string(),
        );
    }

    if let Some(declared) = media.declared_frame_count {
        if declared != indexed {
            warnings.push(format!(
                "Index decoded {indexed} frames; the container header declared {declared}."
            ));
        }
    }

    if partial {
        warnings.push(
            "Indexing stopped early; frames without a decoded thumbnail stay unindexed.".to_string(),
        );
    }

    warnings
}

fn failed_warnings(media: &MediaAsset, diagnostics: &str) -> Vec<String> {
    let mut warnings = source_warnings(media);

    warnings.push(format!("Frame indexing failed: {}", failure_detail(diagnostics)));

    warnings
}

fn failure_detail(diagnostics: &str) -> &str {
    diagnostics
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("no diagnostics")
}
