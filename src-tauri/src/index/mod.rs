pub mod commands;
pub mod decode;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::project::model::{IndexingStatus, MediaAsset, Rational};
use crate::project::store::ProjectStore;
use crate::storage;

pub const INDEX_FILE_NAME: &str = "index.json";
pub const THUMBNAIL_DIR_NAME: &str = "frames";
pub const INDEX_VERSION: u32 = 1;
pub const THUMBNAIL_HEIGHT: u32 = 120;
pub const THUMBNAIL_DIGITS: u32 = 6;
pub const THUMBNAIL_EXTENSION: &str = "jpg";

#[derive(Debug, Default)]
pub struct IndexState {
    pub cache: Mutex<HashMap<String, Arc<FrameIndex>>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameRecord {
    pub pts: i64,
    pub duration: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct FrameIndexFile {
    version: u32,
    media_id: String,
    source_fingerprint: String,
    time_base: Rational,
    #[serde(default)]
    partial: bool,
    frames: Vec<FrameRecord>,
}

#[derive(Debug)]
pub struct FrameIndex {
    pub media_id: String,
    pub source_fingerprint: String,
    pub time_base: Rational,
    pub frames: Vec<FrameRecord>,
    pub partial: bool,
    seconds: Vec<f64>,
}

impl FrameIndex {
    pub fn new(
        media_id: String,
        source_fingerprint: String,
        time_base: Rational,
        frames: Vec<FrameRecord>,
        partial: bool,
    ) -> Self {
        let seconds = frames
            .iter()
            .map(|frame| frame.pts as f64 * time_base.num as f64 / time_base.den as f64)
            .collect();

        Self {
            media_id,
            source_fingerprint,
            time_base,
            frames,
            partial,
            seconds,
        }
    }

    pub fn frame_count(&self) -> usize {
        self.frames.len()
    }

    pub fn seconds(&self) -> &[f64] {
        &self.seconds
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameIndexSummary {
    pub media_id: String,
    pub frame_count: u64,
    pub seconds: Vec<f64>,
    pub thumbnail_dir: String,
    pub thumbnail_extension: String,
    pub thumbnail_digits: u32,
    pub indexing_status: IndexingStatus,
}

pub struct CacheDirs {
    pub root: PathBuf,
    pub thumbnails: PathBuf,
}

pub fn cache_dirs(app: &AppHandle, media: &MediaAsset) -> Result<CacheDirs, AppError> {
    let root = ProjectStore::new(app)?.root().join("cache").join(&media.id);

    Ok(CacheDirs {
        thumbnails: root.join(THUMBNAIL_DIR_NAME),
        root,
    })
}

fn fingerprint_of(media: &MediaAsset) -> String {
    media.media_fingerprint.clone().unwrap_or_default()
}

fn time_base_of(media: &MediaAsset) -> Result<Rational, AppError> {
    media.time_base.ok_or_else(|| {
        AppError::IndexUnavailable(
            "the video stream reported no time base, so frame timestamps cannot be trusted"
                .to_string(),
        )
    })
}

pub fn load_index(app: &AppHandle, media: &MediaAsset) -> Option<Arc<FrameIndex>> {
    let fingerprint = fingerprint_of(media);
    let state = app.state::<IndexState>();

    if let Ok(cache) = state.cache.lock() {
        if let Some(index) = cache.get(&media.id) {
            if index.source_fingerprint == fingerprint {
                return Some(index.clone());
            }
        }
    }

    let dirs = cache_dirs(app, media).ok()?;
    let contents = std::fs::read_to_string(dirs.root.join(INDEX_FILE_NAME)).ok()?;
    let file: FrameIndexFile = serde_json::from_str(&contents).ok()?;

    if file.version != INDEX_VERSION
        || file.media_id != media.id
        || file.source_fingerprint != fingerprint
        || file.frames.is_empty()
        || count_thumbnails(&dirs.thumbnails) != file.frames.len() as u64
    {
        return None;
    }

    let index = Arc::new(FrameIndex::new(
        file.media_id,
        file.source_fingerprint,
        file.time_base,
        file.frames,
        file.partial,
    ));

    if let Ok(mut cache) = state.cache.lock() {
        cache.insert(media.id.clone(), index.clone());
    }

    Some(index)
}

pub fn write_index(
    app: &AppHandle,
    media: &MediaAsset,
    frames: Vec<FrameRecord>,
    partial: bool,
) -> Result<Arc<FrameIndex>, AppError> {
    let time_base = time_base_of(media)?;
    let dirs = cache_dirs(app, media)?;
    let file = FrameIndexFile {
        version: INDEX_VERSION,
        media_id: media.id.clone(),
        source_fingerprint: fingerprint_of(media),
        time_base,
        partial,
        frames,
    };

    storage::write_json(&dirs.root.join(INDEX_FILE_NAME), &file)?;

    let index = Arc::new(FrameIndex::new(
        file.media_id,
        file.source_fingerprint,
        time_base,
        file.frames,
        partial,
    ));

    if let Ok(mut cache) = app.state::<IndexState>().cache.lock() {
        cache.insert(media.id.clone(), index.clone());
    }

    Ok(index)
}

pub fn summary(
    app: &AppHandle,
    media: &MediaAsset,
    index: &FrameIndex,
) -> Result<FrameIndexSummary, AppError> {
    let dirs = cache_dirs(app, media)?;

    Ok(FrameIndexSummary {
        media_id: index.media_id.clone(),
        frame_count: index.frame_count() as u64,
        seconds: index.seconds().to_vec(),
        thumbnail_dir: dirs.thumbnails.to_string_lossy().to_string(),
        thumbnail_extension: THUMBNAIL_EXTENSION.to_string(),
        thumbnail_digits: THUMBNAIL_DIGITS,
        indexing_status: media.indexing_status,
    })
}

pub fn clear_cached_index(app: &AppHandle, media_id: &str) {
    if let Ok(mut cache) = app.state::<IndexState>().cache.lock() {
        cache.remove(media_id);
    }
}

pub fn count_thumbnails(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };

    entries
        .filter_map(|entry| entry.ok())
        .filter(|entry| {
            entry
                .path()
                .extension()
                .map(|extension| extension.to_string_lossy().eq_ignore_ascii_case("jpg"))
                .unwrap_or(false)
        })
        .count() as u64
}

pub fn reset_thumbnails(dir: &Path) -> Result<(), AppError> {
    if dir.exists() {
        std::fs::remove_dir_all(dir)?;
    }

    storage::ensure_dir(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_index() -> FrameIndex {
        let frames = vec![
            FrameRecord {
                pts: 0,
                duration: 256,
            },
            FrameRecord {
                pts: 256,
                duration: 256,
            },
            FrameRecord {
                pts: 512,
                duration: 512,
            },
        ];

        FrameIndex::new(
            "media".to_string(),
            "1-1".to_string(),
            Rational::new(1, 15360),
            frames,
            false,
        )
    }

    #[test]
    fn derives_exact_seconds_from_rational_timestamps() {
        let index = sample_index();

        assert_eq!(index.frame_count(), 3);
        assert_eq!(index.seconds()[0], 0.0);
        assert!((index.seconds()[1] - 1.0 / 60.0).abs() < 1e-12);
        assert!((index.seconds()[2] - 1.0 / 30.0).abs() < 1e-12);
    }
}
