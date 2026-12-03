use std::path::PathBuf;
use std::sync::Mutex;

use super::model::Project;

#[derive(Debug, Default)]
pub struct AppState {
    pub open: Mutex<Option<OpenProject>>,
}

#[derive(Debug)]
pub struct OpenProject {
    pub project: Project,
    pub path: PathBuf,
}
