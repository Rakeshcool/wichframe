pub mod sqlite;

use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::error::AppError;

pub fn ensure_dir(path: &Path) -> Result<(), AppError> {
    fs::create_dir_all(path)?;
    Ok(())
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T, AppError> {
    if !path.exists() {
        return Err(AppError::ProjectNotFound(
            path.to_string_lossy().to_string(),
        ));
    }

    let contents = fs::read_to_string(path)?;
    Ok(serde_json::from_str(&contents)?)
}

pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), AppError> {
    if let Some(parent) = path.parent() {
        ensure_dir(parent)?;
    }

    let serialized = serde_json::to_string_pretty(value)?;
    let temporary = path.with_extension("tmp");

    fs::write(&temporary, serialized)?;
    replace_file(&temporary, path)?;

    Ok(())
}

pub fn copy_file(source: &Path, target: &Path) -> Result<(), AppError> {
    if let Some(parent) = target.parent() {
        ensure_dir(parent)?;
    }

    fs::copy(source, target)?;

    Ok(())
}

fn replace_file(temporary: &Path, target: &Path) -> Result<(), AppError> {
    if target.exists() {
        fs::remove_file(target)?;
    }

    fs::rename(temporary, target)?;

    Ok(())
}
