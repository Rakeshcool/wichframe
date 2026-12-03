use std::collections::HashMap;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::error::AppError;
use crate::tools;

#[derive(Debug, Deserialize)]
pub struct ProbeOutput {
    #[serde(default)]
    pub streams: Vec<ProbeStream>,
    pub format: Option<ProbeFormat>,
}

#[derive(Debug, Deserialize)]
pub struct ProbeStream {
    pub codec_type: Option<String>,
    pub codec_name: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub pix_fmt: Option<String>,
    pub r_frame_rate: Option<String>,
    pub avg_frame_rate: Option<String>,
    pub time_base: Option<String>,
    pub start_time: Option<String>,
    pub duration: Option<String>,
    pub nb_frames: Option<String>,
    pub channels: Option<u32>,
    pub tags: Option<HashMap<String, String>>,
    pub side_data_list: Option<Vec<ProbeSideData>>,
}

#[derive(Debug, Deserialize)]
pub struct ProbeSideData {
    pub rotation: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct ProbeFormat {
    pub duration: Option<String>,
    pub format_name: Option<String>,
}

pub fn run(path: &Path) -> Result<ProbeOutput, AppError> {
    let output = Command::new(tools::ffprobe())
        .args([
            "-v",
            "error",
            "-print_format",
            "json",
            "-show_format",
            "-show_streams",
        ])
        .arg(path)
        .output()
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                AppError::FfprobeMissing
            } else {
                AppError::Io(error.to_string())
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

        return Err(AppError::ProbeFailed(if stderr.is_empty() {
            "ffprobe could not read this file".to_string()
        } else {
            stderr
        }));
    }

    serde_json::from_slice(&output.stdout)
        .map_err(|error| AppError::ProbeFailed(format!("unreadable ffprobe output: {error}")))
}
