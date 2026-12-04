pub mod commands;
pub mod decode;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::error::AppError;
use crate::project::model::{IndexingStatus, MediaAsset, Rational};
use crate::settings::{self, PreviewQuality};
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

fn default_thumbnail_height() -> u32 {
    THUMBNAIL_HEIGHT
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
    #[serde(default = "default_thumbnail_height")]
    thumbnail_height: u32,
    frames: Vec<FrameRecord>,
}

#[derive(Debug)]
pub struct FrameIndex {
    pub media_id: String,
    pub source_fingerprint: String,
    pub time_base: Rational,
    pub frames: Vec<FrameRecord>,
    pub partial: bool,
    pub thumbnail_height: u32,
    seconds: Vec<f64>,
}

impl FrameIndex {
    pub fn new(
        media_id: String,
        source_fingerprint: String,
        time_base: Rational,
        frames: Vec<FrameRecord>,
        partial: bool,
        thumbnail_height: u32,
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
            thumbnail_height,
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
    pub quality_root: PathBuf,
    pub index_file: PathBuf,
    pub thumbnails: PathBuf,
}

pub fn cache_dirs(
    app: &AppHandle,
    media: &MediaAsset,
    quality: PreviewQuality,
) -> Result<CacheDirs, AppError> {
    let root = settings::cache_root(app)?.join(&media.id);
    let quality_root = root.join(quality.as_str());

    Ok(CacheDirs {
        index_file: quality_root.join(INDEX_FILE_NAME),
        thumbnails: quality_root.join(THUMBNAIL_DIR_NAME),
        quality_root,
        root,
    })
}

fn cache_key(media_id: &str, quality: PreviewQuality) -> String {
    format!("{media_id}:{}", quality.as_str())
}

fn migrate_legacy_cache(app: &AppHandle, media: &MediaAsset) -> Result<(), AppError> {
    let root = settings::cache_root(app)?.join(&media.id);

    migrate_legacy_cache_at(&root)
}

fn migrate_legacy_cache_at(root: &Path) -> Result<(), AppError> {
    let legacy_index = root.join(INDEX_FILE_NAME);
    let legacy_frames = root.join(THUMBNAIL_DIR_NAME);
    let full = root.join(PreviewQuality::Full.as_str());

    if !legacy_index.exists() || full.exists() {
        return Ok(());
    }

    storage::ensure_dir(&full)?;
    std::fs::rename(&legacy_index, full.join(INDEX_FILE_NAME))?;

    if legacy_frames.is_dir() {
        std::fs::rename(&legacy_frames, full.join(THUMBNAIL_DIR_NAME))?;
    }

    Ok(())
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
    let quality = settings::preview_quality(app).ok()?;
    let thumbnail_height = quality.thumbnail_height();
    let key = cache_key(&media.id, quality);

    if let Ok(cache) = state.cache.lock() {
        if let Some(index) = cache.get(&key) {
            if index.source_fingerprint == fingerprint
                && index.thumbnail_height == thumbnail_height
            {
                return Some(index.clone());
            }
        }
    }

    migrate_legacy_cache(app, media).ok()?;

    let dirs = cache_dirs(app, media, quality).ok()?;
    let contents = std::fs::read_to_string(&dirs.index_file).ok()?;
    let file: FrameIndexFile = serde_json::from_str(&contents).ok()?;

    if file.version != INDEX_VERSION
        || file.media_id != media.id
        || file.source_fingerprint != fingerprint
        || file.thumbnail_height != thumbnail_height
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
        file.thumbnail_height,
    ));

    if let Ok(mut cache) = state.cache.lock() {
        cache.insert(key, index.clone());
    }

    Some(index)
}

pub fn write_index(
    app: &AppHandle,
    media: &MediaAsset,
    frames: Vec<FrameRecord>,
    partial: bool,
    quality: PreviewQuality,
) -> Result<Arc<FrameIndex>, AppError> {
    let time_base = time_base_of(media)?;
    let dirs = cache_dirs(app, media, quality)?;
    let thumbnail_height = quality.thumbnail_height();
    let file = FrameIndexFile {
        version: INDEX_VERSION,
        media_id: media.id.clone(),
        source_fingerprint: fingerprint_of(media),
        time_base,
        partial,
        thumbnail_height,
        frames,
    };

    storage::write_json(&dirs.index_file, &file)?;

    let index = Arc::new(FrameIndex::new(
        file.media_id,
        file.source_fingerprint,
        time_base,
        file.frames,
        partial,
        thumbnail_height,
    ));

    if let Ok(mut cache) = app.state::<IndexState>().cache.lock() {
        cache.insert(cache_key(&media.id, quality), index.clone());
    }

    Ok(index)
}

pub fn summary(
    app: &AppHandle,
    media: &MediaAsset,
    index: &FrameIndex,
) -> Result<FrameIndexSummary, AppError> {
    let quality = settings::preview_quality(app)?;
    let dirs = cache_dirs(app, media, quality)?;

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
        let prefix = format!("{media_id}:");

        cache.retain(|key, _| !key.starts_with(&prefix));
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
    use uuid::Uuid;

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
            THUMBNAIL_HEIGHT,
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

    fn temp_media_root() -> PathBuf {
        std::env::temp_dir().join(format!("wichframe-migrate-{}", Uuid::new_v4()))
    }

    fn write_legacy_cache(root: &Path) {
        storage::ensure_dir(&root.join(THUMBNAIL_DIR_NAME)).expect("legacy frames dir");
        std::fs::write(root.join(INDEX_FILE_NAME), b"{\"version\":1}").expect("legacy index");
        std::fs::write(
            root.join(THUMBNAIL_DIR_NAME).join(format!("000001.{THUMBNAIL_EXTENSION}")),
            b"frame-one",
        )
        .expect("legacy thumbnail");
    }

    #[test]
    fn migrates_a_legacy_cache_into_the_full_quality_folder() {
        let root = temp_media_root();
        write_legacy_cache(&root);

        migrate_legacy_cache_at(&root).expect("migration should succeed");

        let full = root.join(PreviewQuality::Full.as_str());
        assert!(full.join(INDEX_FILE_NAME).is_file());
        assert!(full
            .join(THUMBNAIL_DIR_NAME)
            .join(format!("000001.{THUMBNAIL_EXTENSION}"))
            .is_file());
        assert_eq!(
            std::fs::read(full.join(INDEX_FILE_NAME)).expect("migrated index"),
            b"{\"version\":1}"
        );
        assert!(!root.join(INDEX_FILE_NAME).exists());
        assert!(!root.join(THUMBNAIL_DIR_NAME).exists());

        migrate_legacy_cache_at(&root).expect("second migration is a no-op");
        assert!(full.join(INDEX_FILE_NAME).is_file());

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn keeps_a_legacy_cache_when_the_full_folder_already_exists() {
        let root = temp_media_root();
        write_legacy_cache(&root);
        storage::ensure_dir(&root.join(PreviewQuality::Full.as_str())).expect("full dir");
        std::fs::write(
            root.join(PreviewQuality::Full.as_str()).join(INDEX_FILE_NAME),
            b"current",
        )
        .expect("current index");

        migrate_legacy_cache_at(&root).expect("migration should be skipped");

        assert!(root.join(INDEX_FILE_NAME).is_file());
        assert!(root.join(THUMBNAIL_DIR_NAME).is_dir());
        assert_eq!(
            std::fs::read(
                root.join(PreviewQuality::Full.as_str())
                    .join(INDEX_FILE_NAME)
            )
            .expect("current index kept"),
            b"current"
        );

        std::fs::remove_dir_all(&root).ok();
    }
}
