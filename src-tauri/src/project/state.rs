use std::path::PathBuf;
use std::sync::Mutex;

use super::model::{Annotation, Project};

#[derive(Debug, Default)]
pub struct AppState {
    pub open: Mutex<Option<OpenProject>>,
    pub pending_deletes: Mutex<Vec<PendingDelete>>,
}

#[derive(Debug)]
pub struct OpenProject {
    pub project: Project,
    pub path: PathBuf,
}

#[derive(Debug)]
pub struct PendingDelete {
    pub project_id: String,
    pub annotation: Annotation,
    pub owned_screenshot: Option<String>,
}
