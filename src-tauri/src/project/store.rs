use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use super::model::{Project, ProjectSummary, PROJECT_FILE_NAME, PROJECT_SCHEMA_VERSION};
use crate::error::AppError;
use crate::storage;
use crate::storage::sqlite;

const MAX_RECENT_PROJECTS: usize = 20;
const MAX_NAME_LENGTH: usize = 120;
const RECENTS_FILE_NAME: &str = "recent-projects.json";

pub struct ProjectStore {
    root: PathBuf,
    projects: PathBuf,
}

impl ProjectStore {
    pub fn new(app: &AppHandle) -> Result<Self, AppError> {
        let root = app
            .path()
            .app_data_dir()
            .map_err(|error| AppError::Io(error.to_string()))?;
        let projects = crate::settings::project_root(app)?;

        Self::with_dirs(root, projects)
    }

    #[cfg(test)]
    pub fn with_root(root: PathBuf) -> Result<Self, AppError> {
        let projects = root.join("projects");

        Self::with_dirs(root, projects)
    }

    fn with_dirs(root: PathBuf, projects: PathBuf) -> Result<Self, AppError> {
        Ok(Self { root, projects })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn projects_dir(&self) -> PathBuf {
        self.projects.clone()
    }

    pub fn project_dir(&self, id: &str) -> PathBuf {
        self.projects_dir().join(id)
    }

    pub fn project_file(&self, id: &str) -> PathBuf {
        self.project_dir(id).join(PROJECT_FILE_NAME)
    }

    pub fn recents_file(&self) -> PathBuf {
        self.root.join(RECENTS_FILE_NAME)
    }

    pub fn create(&self, name: &str) -> Result<Project, AppError> {
        let project = Project::new(validated_name(name)?);
        let path = self.project_file(&project.id);

        storage::ensure_dir(&self.projects_dir())?;
        sqlite::save(&path, &project)?;

        Ok(project)
    }

    pub fn load(&self, path: &Path) -> Result<Project, AppError> {
        if sqlite::looks_like_json(path) {
            return self.import_legacy(path);
        }

        match sqlite::load(path) {
            Ok(project) => Ok(project),
            Err(error) => match self.recover(path) {
                Some(project) => Ok(project),
                None => Err(error),
            },
        }
    }

    pub fn save(&self, path: &Path, project: &Project) -> Result<(), AppError> {
        sqlite::save(path, project)?;
        self.write_backup(path);

        Ok(())
    }

    fn import_legacy(&self, path: &Path) -> Result<Project, AppError> {
        let project: Project = storage::read_json(path)?;
        let project = migrate(project)?;
        let legacy = path.with_extension("wichframe.legacy.json");

        storage::copy_file(path, &legacy)?;
        self.save(path, &project)?;

        Ok(project)
    }

    fn recover(&self, path: &Path) -> Option<Project> {
        let backup = backup_path(path);

        if !backup.exists() {
            return None;
        }

        let project = sqlite::load(&backup).ok()?;
        sqlite::save(path, &project).ok()?;

        Some(project)
    }

    fn write_backup(&self, path: &Path) {
        let _ = sqlite::backup(path, &backup_path(path));
    }

    pub fn recents(&self) -> Result<Vec<ProjectSummary>, AppError> {
        let path = self.recents_file();

        if !path.exists() {
            return Ok(Vec::new());
        }

        let summaries: Vec<ProjectSummary> = storage::read_json(&path)?;

        Ok(summaries
            .into_iter()
            .filter(|summary| Path::new(&summary.path).exists())
            .collect())
    }

    pub fn remember(&self, project: &Project, path: &Path) -> Result<ProjectSummary, AppError> {
        let summary = project.summary(path);
        let mut summaries = self.recents()?;

        summaries.retain(|item| item.id != summary.id);
        summaries.insert(0, summary.clone());
        summaries.truncate(MAX_RECENT_PROJECTS);

        storage::write_json(&self.recents_file(), &summaries)?;

        Ok(summary)
    }
}

pub fn backup_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".bak");

    path.with_file_name(name)
}

fn validated_name(raw: &str) -> Result<String, AppError> {
    let name = raw.trim();

    if name.is_empty() {
        return Err(AppError::InvalidName(
            "a project name is required".to_string(),
        ));
    }

    if name.chars().count() > MAX_NAME_LENGTH {
        return Err(AppError::InvalidName(format!(
            "project names are limited to {MAX_NAME_LENGTH} characters"
        )));
    }

    Ok(name.to_string())
}

fn migrate(project: Project) -> Result<Project, AppError> {
    if project.schema_version > PROJECT_SCHEMA_VERSION {
        return Err(AppError::UnsupportedSchemaVersion {
            found: project.schema_version,
            supported: PROJECT_SCHEMA_VERSION,
        });
    }

    Ok(project)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::{PROJECT_EXTENSION, PROJECT_FILE_NAME};
    use uuid::Uuid;

    fn temporary_store() -> (ProjectStore, PathBuf) {
        let root = std::env::temp_dir().join(format!("wichframe-store-{}", Uuid::new_v4()));
        let store = ProjectStore::with_root(root.clone()).expect("store should open");

        (store, root)
    }

    #[test]
    fn store_opens_without_creating_its_project_directory() {
        let root = std::env::temp_dir().join(format!("wichframe-missing-store-{}", Uuid::new_v4()));
        let store = ProjectStore::with_root(root.clone()).expect("store should open");

        assert!(!root.exists());
        assert!(store.recents().expect("recents should load").is_empty());
    }

    #[test]
    fn created_project_uses_the_picker_extension() {
        let (store, root) = temporary_store();
        let project = store
            .create("Client review")
            .expect("project should be created");
        let path = store.project_file(&project.id);

        assert!(
            path.exists(),
            "project file must exist right after creation"
        );
        assert_eq!(
            path.file_name().unwrap().to_string_lossy(),
            PROJECT_FILE_NAME
        );
        assert_eq!(
            path.extension().unwrap().to_string_lossy(),
            PROJECT_EXTENSION
        );

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn project_file_name_ends_with_the_picker_extension() {
        assert_eq!(PROJECT_EXTENSION, "wichframe");
        assert!(PROJECT_FILE_NAME.ends_with(&format!(".{PROJECT_EXTENSION}")));
        assert!(!PROJECT_FILE_NAME.ends_with(".json"));
    }

    #[test]
    fn created_project_round_trips_through_the_store() {
        let (store, root) = temporary_store();
        let project = store
            .create("  Spring cut 3  ")
            .expect("project should be created");
        let path = store.project_file(&project.id);
        let summary = store
            .remember(&project, &path)
            .expect("project should be remembered");

        assert_eq!(project.name, "Spring cut 3");
        assert_eq!(summary.path, path.to_string_lossy());

        let loaded = store.load(&path).expect("project should load");
        assert_eq!(loaded.id, project.id);
        assert_eq!(loaded.categories.len(), 6);

        let recents = store.recents().expect("recents should load");
        assert_eq!(recents.len(), 1);
        assert_eq!(recents[0].id, project.id);
        assert!(Path::new(&recents[0].path).exists());

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn rejects_an_empty_project_name() {
        let (store, root) = temporary_store();
        let result = store.create("   ");

        assert!(matches!(result, Err(AppError::InvalidName(_))));

        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn rejects_a_schema_version_from_the_future() {
        let (store, root) = temporary_store();
        let mut project = Project::new("Future".to_string());
        project.schema_version = PROJECT_SCHEMA_VERSION + 1;
        let path = store.project_file(&project.id);
        store
            .save(&path, &project)
            .expect("raw project should be written");

        let result = store.load(&path);

        assert!(matches!(
            result,
            Err(AppError::UnsupportedSchemaVersion { .. })
        ));

        std::fs::remove_dir_all(&root).ok();
    }
}
