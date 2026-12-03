use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use uuid::Uuid;

use crate::error::AppError;
use crate::index::IndexState;
use crate::storage;

pub const CACHE_DIR_NAME: &str = "cache";
pub const PROJECTS_DIR_NAME: &str = "projects";
pub const SETTINGS_FILE_NAME: &str = "settings.json";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub cache_dir: String,
    pub default_cache_dir: String,
    pub project_dir: String,
    pub default_project_dir: String,
    pub cache_dir_available: bool,
    pub project_dir_available: bool,
}

#[derive(Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct SettingsFile {
    #[serde(default)]
    cache_dir: Option<String>,
    #[serde(default)]
    project_dir: Option<String>,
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
    let cache = normalize_dir(file.cache_dir).unwrap_or(default_cache.clone());
    let project = normalize_dir(file.project_dir).unwrap_or(default_project.clone());

    Ok(AppSettings {
        cache_dir: cache.to_string_lossy().to_string(),
        default_cache_dir: default_cache.to_string_lossy().to_string(),
        project_dir: project.to_string_lossy().to_string(),
        default_project_dir: default_project.to_string_lossy().to_string(),
        cache_dir_available: available(&cache, &default_cache),
        project_dir_available: available(&project, &default_project),
    })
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
    fn missing_custom_dir_is_unavailable() {
        let missing = std::env::temp_dir().join(format!("wichframe-missing-{}", Uuid::new_v4()));
        let default = std::env::temp_dir().join(format!("wichframe-default-{}", Uuid::new_v4()));

        assert!(!available(&missing, &default));
    }
}
