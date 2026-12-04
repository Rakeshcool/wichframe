pub mod sqlite;

use std::fs;
use std::io::ErrorKind;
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

pub fn remove_within(root: &Path, path: &Path) -> Result<bool, AppError> {
    if !path.starts_with(root) {
        return Ok(false);
    }

    match fs::remove_file(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error.into()),
    }
}

pub fn copy_file(source: &Path, target: &Path) -> Result<(), AppError> {
    if let Some(parent) = target.parent() {
        ensure_dir(parent)?;
    }

    fs::copy(source, target)?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    fn temporary_root() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("wichframe-storage-{}", Uuid::new_v4()))
    }

    #[test]
    fn remove_within_deletes_files_inside_the_root() {
        let root = temporary_root();
        let screenshots = root.join("screenshots");
        ensure_dir(&screenshots).unwrap();
        let file = screenshots.join("shot.png");
        fs::write(&file, b"png").unwrap();

        assert!(remove_within(&screenshots, &file).unwrap());
        assert!(!file.exists());
        assert!(screenshots.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn remove_within_ignores_missing_files_and_outside_paths() {
        let root = temporary_root();
        let screenshots = root.join("screenshots");
        ensure_dir(&screenshots).unwrap();
        let outside = root.join("outside.png");
        fs::write(&outside, b"png").unwrap();

        assert!(!remove_within(&screenshots, &screenshots.join("missing.png")).unwrap());
        assert!(!remove_within(&screenshots, &outside).unwrap());
        assert!(outside.exists());

        fs::remove_dir_all(&root).unwrap();
    }
}

fn replace_file(temporary: &Path, target: &Path) -> Result<(), AppError> {
    if target.exists() {
        fs::remove_file(target)?;
    }

    fs::rename(temporary, target)?;

    Ok(())
}
