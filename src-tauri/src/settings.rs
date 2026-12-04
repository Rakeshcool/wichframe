use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::error::AppError;
use crate::export::{PdfImageFormat, PdfQuality};
use crate::index::IndexState;
use crate::storage;

pub const CACHE_DIR_NAME: &str = "cache";
pub const PROJECTS_DIR_NAME: &str = "projects";
pub const SETTINGS_FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewQuality {
    Full,
    Half,
    Third,
    Quarter,
}

impl PreviewQuality {
    pub const ALL: [PreviewQuality; 4] = [
        PreviewQuality::Full,
        PreviewQuality::Half,
        PreviewQuality::Third,
        PreviewQuality::Quarter,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            PreviewQuality::Full => "full",
            PreviewQuality::Half => "half",
            PreviewQuality::Third => "third",
            PreviewQuality::Quarter => "quarter",
        }
    }

    pub fn thumbnail_height(self) -> u32 {
        match self {
            PreviewQuality::Full => crate::index::THUMBNAIL_HEIGHT,
            PreviewQuality::Half => crate::index::THUMBNAIL_HEIGHT / 2,
            PreviewQuality::Third => crate::index::THUMBNAIL_HEIGHT / 3,
            PreviewQuality::Quarter => crate::index::THUMBNAIL_HEIGHT / 4,
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "full" => Some(PreviewQuality::Full),
            "half" => Some(PreviewQuality::Half),
            "third" => Some(PreviewQuality::Third),
            "quarter" => Some(PreviewQuality::Quarter),
            _ => None,
        }
    }

    pub fn info(self) -> PreviewQualityInfo {
        PreviewQualityInfo {
            quality: self,
            height: self.thumbnail_height(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewQualityInfo {
    pub quality: PreviewQuality,
    pub height: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub cache_dir: String,
    pub default_cache_dir: String,
    pub project_dir: String,
    pub default_project_dir: String,
    pub cache_dir_available: bool,
    pub project_dir_available: bool,
    pub preview_quality: String,
    pub preview_qualities: Vec<PreviewQualityInfo>,
    pub pdf_quality: PdfQuality,
    pub pdf_image_format: PdfImageFormat,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile {
    #[serde(default)]
    cache_dir: Option<String>,
    #[serde(default)]
    project_dir: Option<String>,
    #[serde(default)]
    preview_quality: Option<String>,
    #[serde(default)]
    pdf_quality: PdfQuality,
    #[serde(default)]
    pdf_image_format: PdfImageFormat,
}

fn preview_quality_of(file: &SettingsFile) -> PreviewQuality {
    file.preview_quality
        .as_deref()
        .and_then(PreviewQuality::parse)
        .unwrap_or(PreviewQuality::Full)
}

fn app_data_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path()
        .app_data_dir()
        .map_err(|error| AppError::Io(error.to_string()))
}

fn settings_file(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_data_dir(app)?.join(SETTINGS_FILE_NAME))
}

pub fn default_cache_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_data_dir(app)?.join(CACHE_DIR_NAME))
}

pub fn default_project_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(app_data_dir(app)?.join(PROJECTS_DIR_NAME))
}

fn read_file(app: &AppHandle) -> Result<SettingsFile, AppError> {
    let path = settings_file(app)?;

    if !path.exists() {
        return Ok(SettingsFile::default());
    }

    let contents = fs::read_to_string(path)?;

    Ok(serde_json::from_str(&contents).unwrap_or_default())
}

fn normalize_dir(value: Option<String>) -> Option<PathBuf> {
    value.and_then(|raw| {
        let trimmed = raw.trim();

        if trimmed.is_empty() {
            None
        } else {
            Some(PathBuf::from(trimmed))
        }
    })
}

fn same_path(left: &Path, right: &Path) -> bool {
    if cfg!(windows) {
        left.to_string_lossy()
            .eq_ignore_ascii_case(&right.to_string_lossy())
    } else {
        left == right
    }
}

fn available(path: &Path, default: &Path) -> bool {
    same_path(path, default) || path.is_dir()
}

pub fn load(app: &AppHandle) -> Result<AppSettings, AppError> {
    let file = read_file(app)?;
    let default_cache = default_cache_dir(app)?;
    let default_project = default_project_dir(app)?;
    let quality = preview_quality_of(&file);
    let cache = normalize_dir(file.cache_dir).unwrap_or(default_cache.clone());
    let project = normalize_dir(file.project_dir).unwrap_or(default_project.clone());

    Ok(AppSettings {
        cache_dir: cache.to_string_lossy().to_string(),
        default_cache_dir: default_cache.to_string_lossy().to_string(),
        project_dir: project.to_string_lossy().to_string(),
        default_project_dir: default_project.to_string_lossy().to_string(),
        cache_dir_available: available(&cache, &default_cache),
        project_dir_available: available(&project, &default_project),
        preview_quality: quality.as_str().to_string(),
        preview_qualities: PreviewQuality::ALL
            .into_iter()
            .map(PreviewQuality::info)
            .collect(),
        pdf_quality: file.pdf_quality,
        pdf_image_format: file.pdf_image_format,
    })
}

pub fn preview_quality(app: &AppHandle) -> Result<PreviewQuality, AppError> {
    Ok(preview_quality_of(&read_file(app)?))
}

fn is_quality_dir_name(name: &str) -> bool {
    PreviewQuality::parse(name).is_some()
}

fn remove_media_cache_entry(entry: &fs::DirEntry) -> Result<bool, AppError> {
    let path = entry.path();
    let name = entry.file_name().to_string_lossy().to_string();
    let mut touched = false;

    if name.eq_ignore_ascii_case(crate::index::INDEX_FILE_NAME) && path.is_file() {
        fs::remove_file(&path)?;
        touched = true;
    } else if name.eq_ignore_ascii_case(crate::index::THUMBNAIL_DIR_NAME) && path.is_dir() {
        fs::remove_dir_all(&path)?;
        touched = true;
    } else if is_quality_dir_name(&name) && path.is_dir() {
        let frames = path.join(crate::index::THUMBNAIL_DIR_NAME);
        let index = path.join(crate::index::INDEX_FILE_NAME);

        if frames.is_dir() {
            fs::remove_dir_all(&frames)?;
            touched = true;
        }

        if index.is_file() {
            fs::remove_file(&index)?;
            touched = true;
        }

        if touched && fs::read_dir(&path)?.next().is_none() {
            fs::remove_dir(&path)?;
        }
    }

    Ok(touched)
}

fn clear_media_cache(media_dir: &Path) -> Result<(), AppError> {
    let entries = fs::read_dir(media_dir)?.filter_map(|entry| entry.ok()).collect::<Vec<_>>();

    for entry in &entries {
        remove_media_cache_entry(entry)?;
    }

    if fs::read_dir(media_dir)?.next().is_none() {
        fs::remove_dir(media_dir)?;
    }

    Ok(())
}

fn clear_cache_root_at(root: &Path) -> Result<(), AppError> {
    let entries = fs::read_dir(root)?.filter_map(|entry| entry.ok()).collect::<Vec<_>>();

    for entry in entries {
        let name = entry.file_name();
        let path = entry.path();

        if !path.is_dir() || Uuid::parse_str(&name.to_string_lossy()).is_err() {
            continue;
        }

        clear_media_cache(&path)?;
    }

    Ok(())
}

fn clear_cache_root(app: &AppHandle) -> Result<(), AppError> {
    let root = cache_root(app)?;

    clear_cache_root_at(&root)?;

    if let Ok(mut cache) = app.state::<IndexState>().cache.lock() {
        cache.clear();
    }

    Ok(())
}

pub fn update_preview_quality(
    app: &AppHandle,
    quality: PreviewQuality,
) -> Result<AppSettings, AppError> {
    let mut file = read_file(app)?;

    file.preview_quality = Some(quality.as_str().to_string());
    storage::write_json(&settings_file(app)?, &file)?;

    if let Ok(mut cache) = app.state::<IndexState>().cache.lock() {
        cache.clear();
    }

    load(app)
}

pub fn update_pdf_preferences(
    app: &AppHandle,
    quality: PdfQuality,
    image_format: PdfImageFormat,
) -> Result<AppSettings, AppError> {
    let mut file = read_file(app)?;

    file.pdf_quality = quality;
    file.pdf_image_format = image_format;
    storage::write_json(&settings_file(app)?, &file)?;

    load(app)
}

pub fn cache_root(app: &AppHandle) -> Result<PathBuf, AppError> {
    let root = normalize_dir(read_file(app)?.cache_dir)
        .unwrap_or(default_cache_dir(app)?);

    storage::ensure_dir(&root)?;

    Ok(root)
}

pub fn project_root(app: &AppHandle) -> Result<PathBuf, AppError> {
    Ok(normalize_dir(read_file(app)?.project_dir)
        .unwrap_or(default_project_dir(app)?))
}

fn validate_dir(path: &Path) -> Result<(), AppError> {
    if !path.is_absolute() {
        return Err(AppError::InvalidSettings(
            "folder location must be an absolute path".to_string(),
        ));
    }

    storage::ensure_dir(path)?;

    let probe = path.join(format!(".wichframe-write-{}.tmp", Uuid::new_v4()));
    fs::write(&probe, b"")?;
    fs::remove_file(probe)?;

    Ok(())
}

fn stored_dir(value: Option<String>, default: &Path) -> Result<Option<String>, AppError> {
    let effective = normalize_dir(value).unwrap_or_else(|| default.to_path_buf());

    validate_dir(&effective)?;

    if same_path(&effective, default) {
        Ok(None)
    } else {
        Ok(Some(effective.to_string_lossy().to_string()))
    }
}

pub fn update_cache_dir(
    app: &AppHandle,
    cache_dir: Option<String>,
) -> Result<AppSettings, AppError> {
    let default = default_cache_dir(app)?;
    let mut file = read_file(app)?;
    let previous = normalize_dir(file.cache_dir.clone()).unwrap_or(default.clone());

    file.cache_dir = stored_dir(cache_dir, &default)?;
    storage::write_json(&settings_file(app)?, &file)?;

    let effective = normalize_dir(file.cache_dir).unwrap_or(default);

    if !same_path(&previous, &effective) {
        if let Ok(mut cache) = app.state::<IndexState>().cache.lock() {
            cache.clear();
        }
    }

    load(app)
}

pub fn update_project_dir(
    app: &AppHandle,
    project_dir: Option<String>,
) -> Result<AppSettings, AppError> {
    let default = default_project_dir(app)?;
    let mut file = read_file(app)?;

    file.project_dir = stored_dir(project_dir, &default)?;
    storage::write_json(&settings_file(app)?, &file)?;

    load(app)
}

#[tauri::command]
pub fn get_settings(app: AppHandle) -> Result<AppSettings, AppError> {
    load(&app)
}

#[tauri::command]
pub fn set_cache_dir(
    app: AppHandle,
    cache_dir: Option<String>,
) -> Result<AppSettings, AppError> {
    update_cache_dir(&app, cache_dir)
}

#[tauri::command]
pub fn set_project_dir(
    app: AppHandle,
    project_dir: Option<String>,
) -> Result<AppSettings, AppError> {
    update_project_dir(&app, project_dir)
}

#[tauri::command]
pub fn set_preview_quality(
    app: AppHandle,
    quality: String,
) -> Result<AppSettings, AppError> {
    let parsed = PreviewQuality::parse(&quality).ok_or_else(|| {
        AppError::InvalidSettings(format!("unknown preview quality: {quality}"))
    })?;

    update_preview_quality(&app, parsed)
}

#[tauri::command]
pub fn set_pdf_preferences(
    app: AppHandle,
    quality: PdfQuality,
    image_format: PdfImageFormat,
) -> Result<AppSettings, AppError> {
    update_pdf_preferences(&app, quality, image_format)
}

#[tauri::command]
pub fn purge_cache(app: AppHandle) -> Result<AppSettings, AppError> {
    clear_cache_root(&app)?;

    load(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blank_cache_dir_uses_default() {
        assert_eq!(normalize_dir(Some("   ".to_string())), None);
    }

    #[test]
    fn custom_cache_dir_is_preserved() {
        let path = normalize_dir(Some(" D:\\Wichframe cache ".to_string())).expect("path");

        assert_eq!(path, PathBuf::from("D:\\Wichframe cache"));
    }

    #[test]
    fn default_dir_is_available_even_before_it_exists() {
        let missing = std::env::temp_dir().join(format!("wichframe-default-{}", Uuid::new_v4()));

        assert!(available(&missing, &missing));
        assert!(!missing.exists());
    }

    #[test]
    fn preview_quality_maps_to_thumbnail_heights() {
        assert_eq!(PreviewQuality::Full.thumbnail_height(), 120);
        assert_eq!(PreviewQuality::Half.thumbnail_height(), 60);
        assert_eq!(PreviewQuality::Third.thumbnail_height(), 40);
        assert_eq!(PreviewQuality::Quarter.thumbnail_height(), 30);
        assert_eq!(
            PreviewQuality::ALL.map(PreviewQuality::thumbnail_height),
            [120, 60, 40, 30]
        );
        assert_eq!(
            PreviewQuality::ALL.map(|quality| quality.info().height),
            [120, 60, 40, 30]
        );
    }

    #[test]
    fn preview_quality_info_serializes_heights_for_the_frontend() {
        let info = serde_json::to_string(&PreviewQuality::Half.info()).expect("info json");
        let all = serde_json::to_string(&PreviewQuality::ALL.map(PreviewQuality::info))
            .expect("all json");

        assert_eq!(info, "{\"quality\":\"half\",\"height\":60}");
        assert!(all.contains("{\"quality\":\"full\",\"height\":120}"));
        assert!(all.contains("{\"quality\":\"quarter\",\"height\":30}"));
    }

    #[test]
    fn preview_quality_parses_stored_names() {
        assert_eq!(PreviewQuality::parse(" Half "), Some(PreviewQuality::Half));
        assert_eq!(
            PreviewQuality::parse("QUARTER"),
            Some(PreviewQuality::Quarter)
        );
        assert_eq!(PreviewQuality::parse("ultra"), None);
    }

    #[test]
    fn pdf_preferences_default_and_parse_from_settings() {
        let blank: SettingsFile =
            serde_json::from_str("{}").expect("blank settings should parse");

        assert_eq!(blank.pdf_quality, PdfQuality::High);
        assert_eq!(blank.pdf_image_format, PdfImageFormat::Jpeg);

        let stored: SettingsFile = serde_json::from_str(
            r#"{"pdfQuality":"low","pdfImageFormat":"png"}"#,
        )
        .expect("stored preferences should parse");

        assert_eq!(stored.pdf_quality, PdfQuality::Low);
        assert_eq!(stored.pdf_image_format, PdfImageFormat::Png);
        assert_eq!(
            serde_json::to_string(&stored).expect("settings json"),
            r#"{"cacheDir":null,"projectDir":null,"previewQuality":null,"pdfQuality":"low","pdfImageFormat":"png"}"#
        );
    }

    #[test]
    fn missing_preview_quality_defaults_to_full() {
        assert_eq!(preview_quality_of(&SettingsFile::default()), PreviewQuality::Full);
    }

    fn write_file(path: &Path, contents: &str) {
        fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        fs::write(path, contents).expect("file written");
    }

    fn temp_cache_root() -> PathBuf {
        std::env::temp_dir().join(format!("wichframe-purge-{}", Uuid::new_v4()))
    }

    #[test]
    fn purge_removes_only_wichframe_cache_entries() {
        let root = temp_cache_root();
        let media = root.join(Uuid::new_v4().to_string());

        write_file(&media.join("full/frames/000001.jpg"), "full frame");
        write_file(&media.join("full/index.json"), "{}");
        write_file(&media.join("half/frames/000001.jpg"), "half frame");
        write_file(&media.join("frames/000001.jpg"), "legacy frame");
        write_file(&media.join("index.json"), "{}");

        let shared = root.join(Uuid::new_v4().to_string());

        write_file(&shared.join("full/frames/000001.jpg"), "frame");
        write_file(&shared.join("notes.txt"), "keep me");

        let unrelated = root.join("my-cache");

        write_file(&unrelated.join("data.bin"), "keep me too");

        clear_cache_root_at(&root).expect("purge should succeed");

        assert!(!media.exists(), "a pure cache folder is removed");
        assert!(shared.join("notes.txt").is_file());
        assert!(!shared.join("full").exists());
        assert!(unrelated.join("data.bin").is_file());
        assert!(!unrelated.join("full").exists());

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn purge_keeps_unknown_files_inside_a_quality_folder() {
        let root = temp_cache_root();
        let media = root.join(Uuid::new_v4().to_string());

        write_file(&media.join("full/frames/000001.jpg"), "frame");
        write_file(&media.join("full/index.json"), "{}");
        write_file(&media.join("full/keep.txt"), "user file");

        clear_cache_root_at(&root).expect("purge should succeed");

        assert!(media.join("full/keep.txt").is_file());
        assert!(!media.join("full/frames").exists());
        assert!(!media.join("full/index.json").exists());

        fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn missing_custom_dir_is_unavailable() {
        let missing = std::env::temp_dir().join(format!("wichframe-missing-{}", Uuid::new_v4()));
        let default = std::env::temp_dir().join(format!("wichframe-default-{}", Uuid::new_v4()));

        assert!(!available(&missing, &default));
    }
}
