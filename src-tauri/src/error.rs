use serde::ser::{Serialize, SerializeStruct, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("project not found: {0}")]
    ProjectNotFound(String),
    #[error("no project is open")]
    NoOpenProject,
    #[error("project {0} is not the open project")]
    ProjectNotOpen(String),
    #[error("project uses schema version {found}, this build supports version {supported}")]
    UnsupportedSchemaVersion { found: u32, supported: u32 },
    #[error("invalid project name: {0}")]
    InvalidName(String),
    #[error("invalid settings: {0}")]
    InvalidSettings(String),
    #[error("workspace state is unavailable")]
    StateLock,
    #[error("ffprobe is unavailable; reinstall Wichframe or install FFmpeg")]
    FfprobeMissing,
    #[error("ffmpeg is unavailable; reinstall Wichframe or install FFmpeg")]
    FfmpegMissing,
    #[error("frame indexing failed: {0}")]
    IndexFailed(String),
    #[error("frame indexing is unavailable: {0}")]
    IndexUnavailable(String),
    #[error("invalid annotation: {0}")]
    InvalidAnnotation(String),
    #[error("screenshot capture failed: {0}")]
    ScreenshotFailed(String),
    #[error("ffprobe could not read the media: {0}")]
    ProbeFailed(String),
    #[error("no video stream found in {0}")]
    NoVideoStream(String),
    #[error("media file is missing: {0}")]
    MediaNotFound(String),
    #[error("file system error: {0}")]
    Io(String),
    #[error("database error: {0}")]
    Database(String),
    #[error("export failed: {0}")]
    ExportFailed(String),
    #[error("serialization error: {0}")]
    Serialization(String),
}

impl AppError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::ProjectNotFound(_) => "project_not_found",
            Self::NoOpenProject => "no_open_project",
            Self::ProjectNotOpen(_) => "project_not_open",
            Self::UnsupportedSchemaVersion { .. } => "unsupported_schema_version",
            Self::InvalidName(_) => "invalid_name",
            Self::InvalidSettings(_) => "invalid_settings",
            Self::StateLock => "state_unavailable",
            Self::FfprobeMissing => "ffprobe_missing",
            Self::FfmpegMissing => "ffmpeg_missing",
            Self::IndexFailed(_) => "index_failed",
            Self::IndexUnavailable(_) => "index_unavailable",
            Self::InvalidAnnotation(_) => "invalid_annotation",
            Self::ScreenshotFailed(_) => "screenshot_failed",
            Self::ProbeFailed(_) => "probe_failed",
            Self::NoVideoStream(_) => "no_video_stream",
            Self::MediaNotFound(_) => "media_not_found",
            Self::Io(_) => "io_error",
            Self::Database(_) => "database_error",
            Self::ExportFailed(_) => "export_failed",
            Self::Serialization(_) => "serialization_error",
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::Serialization(error.to_string())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}
