use std::path::Path;

use chrono::{SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub const PROJECT_SCHEMA_VERSION: u32 = 1;
pub const PROJECT_EXTENSION: &str = "wichframe";
pub const PROJECT_FILE_NAME: &str = "project.wichframe";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rational {
    pub num: i64,
    pub den: i64,
}

impl Rational {
    pub const fn new(num: i64, den: i64) -> Self {
        Self { num, den }
    }

    pub fn is_valid(&self) -> bool {
        self.num > 0 && self.den > 0
    }

    pub fn as_f64(&self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IndexingStatus {
    #[default]
    NotIndexed,
    Indexing,
    PartiallyIndexed,
    FullyIndexed,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaAsset {
    pub id: String,
    pub project_id: String,
    pub source_path: String,
    pub filename: String,
    pub duration_seconds: Option<f64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub video_codec: Option<String>,
    pub pixel_format: Option<String>,
    pub nominal_frame_rate: Option<Rational>,
    pub average_frame_rate: Option<Rational>,
    pub time_base: Option<Rational>,
    pub stream_start_time: Option<f64>,
    pub declared_frame_count: Option<u64>,
    pub indexed_frame_count: Option<u64>,
    pub is_variable_frame_rate: Option<bool>,
    pub media_fingerprint: Option<String>,
    pub indexing_status: IndexingStatus,
    pub rotation_degrees: i32,
    pub has_audio: bool,
    pub audio_codec: Option<String>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub color: String,
    pub sort_order: u32,
    pub is_default: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationKind {
    Point,
    Range,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationStatus {
    Open,
    InProgress,
    Resolved,
    Approved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationPriority {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Annotation {
    pub id: String,
    pub project_id: String,
    pub media_id: String,
    pub kind: AnnotationKind,
    pub start_frame_index: i64,
    pub end_frame_index: i64,
    pub start_pts: String,
    pub end_pts: String,
    pub category_id: String,
    pub comment: String,
    pub status: AnnotationStatus,
    pub priority: Option<AnnotationPriority>,
    pub screenshot_path: Option<String>,
    pub screenshot_frame_index: Option<u32>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub created_at: String,
    pub updated_at: String,
    pub schema_version: u32,
    pub media: Option<MediaAsset>,
    pub categories: Vec<Category>,
    pub annotations: Vec<Annotation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSummary {
    pub id: String,
    pub name: String,
    pub path: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenProjectResult {
    pub project: Project,
    pub summary: ProjectSummary,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub schema_version: u32,
    pub project_file_extension: String,
    pub app_data_dir: String,
}

pub fn now_rfc3339() -> String {
    Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true)
}

impl Project {
    pub fn new(name: String) -> Self {
        let timestamp = now_rfc3339();

        Self {
            id: Uuid::new_v4().to_string(),
            name,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            schema_version: PROJECT_SCHEMA_VERSION,
            media: None,
            categories: default_categories(),
            annotations: Vec::new(),
        }
    }

    pub fn summary(&self, path: &Path) -> ProjectSummary {
        ProjectSummary {
            id: self.id.clone(),
            name: self.name.clone(),
            path: path.to_string_lossy().to_string(),
            created_at: self.created_at.clone(),
            updated_at: self.updated_at.clone(),
        }
    }
}

pub fn default_categories() -> Vec<Category> {
    let definitions = [
        ("visual-changes", "Visual changes", "#ef4444"),
        ("timing-pacing", "Timing / Pacing", "#f59e0b"),
        ("text-typography", "Text / Typography", "#3b82f6"),
        ("audio", "Audio", "#a855f7"),
        ("general-feedback", "General feedback", "#9ca3af"),
        ("approved", "Approved", "#22c55e"),
    ];

    definitions
        .iter()
        .enumerate()
        .map(|(index, (id, name, color))| Category {
            id: (*id).to_string(),
            name: (*name).to_string(),
            color: (*color).to_string(),
            sort_order: index as u32,
            is_default: true,
        })
        .collect()
}
