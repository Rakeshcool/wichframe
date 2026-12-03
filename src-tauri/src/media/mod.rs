pub mod commands;
pub mod ffprobe;

use std::path::Path;
use std::time::UNIX_EPOCH;

use crate::error::AppError;
use crate::project::model::{IndexingStatus, MediaAsset, Rational};
use ffprobe::ProbeStream;

#[derive(Debug, Clone)]
pub struct MediaMetadata {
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
    pub rotation_degrees: i32,
    pub is_variable_frame_rate: bool,
    pub has_audio: bool,
    pub audio_codec: Option<String>,
    pub media_fingerprint: String,
    pub warnings: Vec<String>,
}

impl MediaMetadata {
    pub fn into_asset(self, project_id: &str, path: &Path) -> MediaAsset {
        let filename = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());

        MediaAsset {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project_id.to_string(),
            source_path: path.to_string_lossy().to_string(),
            filename,
            duration_seconds: self.duration_seconds,
            width: self.width,
            height: self.height,
            video_codec: self.video_codec,
            pixel_format: self.pixel_format,
            nominal_frame_rate: self.nominal_frame_rate,
            average_frame_rate: self.average_frame_rate,
            time_base: self.time_base,
            stream_start_time: self.stream_start_time,
            declared_frame_count: self.declared_frame_count,
            indexed_frame_count: None,
            is_variable_frame_rate: Some(self.is_variable_frame_rate),
            media_fingerprint: Some(self.media_fingerprint),
            indexing_status: IndexingStatus::NotIndexed,
            rotation_degrees: self.rotation_degrees,
            has_audio: self.has_audio,
            audio_codec: self.audio_codec,
            warnings: self.warnings,
        }
    }
}

pub fn probe(path: &Path) -> Result<MediaMetadata, AppError> {
    if !path.is_file() {
        return Err(AppError::MediaNotFound(path.to_string_lossy().to_string()));
    }

    let output = ffprobe::run(path)?;

    let video = output
        .streams
        .iter()
        .find(|stream| stream.codec_type.as_deref() == Some("video"))
        .ok_or_else(|| AppError::NoVideoStream(path.to_string_lossy().to_string()))?;

    let duration_seconds = output
        .format
        .as_ref()
        .and_then(|format| parse_seconds(format.duration.as_deref()))
        .or_else(|| parse_seconds(video.duration.as_deref()));

    let nominal_frame_rate = parse_rational(video.r_frame_rate.as_deref());
    let average_frame_rate = parse_rational(video.avg_frame_rate.as_deref());
    let time_base = parse_rational(video.time_base.as_deref());
    let start_time = parse_seconds(video.start_time.as_deref());
    let declared_frame_count = parse_count(video.nb_frames.as_deref());

    let audio = output
        .streams
        .iter()
        .find(|stream| stream.codec_type.as_deref() == Some("audio"));

    let is_variable_frame_rate = matches!(
        (nominal_frame_rate, average_frame_rate),
        (Some(nominal), Some(average)) if (nominal.as_f64() - average.as_f64()).abs() > 0.01
    );

    let mut warnings = Vec::new();

    let rate_for_estimate = average_frame_rate.or(nominal_frame_rate);

    if let (Some(declared), Some(duration), Some(rate)) =
        (declared_frame_count, duration_seconds, rate_for_estimate)
    {
        let estimated = (duration * rate.as_f64()).round();

        if (estimated - declared as f64).abs() > 1.0 {
            warnings.push(format!(
                "Declared frame count {declared} disagrees with duration x frame rate (~{estimated:.0}). Treat the declared count as unreliable until indexing completes."
            ));
        }
    }

    if is_variable_frame_rate {
        warnings.push(
            "Variable frame rate detected. Frame stepping follows the nominal rate until indexing completes."
                .to_string(),
        );
    }

    if time_base.is_none() {
        warnings.push(
            "The video stream did not report a time base; timing is shown from the container only."
                .to_string(),
        );
    }

    if duration_seconds.is_none() {
        warnings.push("The container did not report a duration.".to_string());
    }

    if nominal_frame_rate.is_none() {
        warnings.push(
            "The video stream did not report a frame rate; frame numbers are unavailable until indexing completes."
                .to_string(),
        );
    }

    Ok(MediaMetadata {
        duration_seconds,
        width: video.width,
        height: video.height,
        video_codec: video.codec_name.clone(),
        pixel_format: video.pix_fmt.clone(),
        nominal_frame_rate,
        average_frame_rate,
        time_base,
        stream_start_time: start_time,
        declared_frame_count,
        rotation_degrees: rotation_of(video),
        is_variable_frame_rate,
        has_audio: audio.is_some(),
        audio_codec: audio.and_then(|stream| stream.codec_name.clone()),
        media_fingerprint: fingerprint(path),
        warnings,
    })
}

pub fn parse_rational(text: Option<&str>) -> Option<Rational> {
    let (numerator, denominator) = text?.split_once('/')?;
    let numerator: i64 = numerator.trim().parse().ok()?;
    let denominator: i64 = denominator.trim().parse().ok()?;

    if numerator <= 0 || denominator <= 0 {
        return None;
    }

    Some(Rational::new(numerator, denominator))
}

fn parse_seconds(text: Option<&str>) -> Option<f64> {
    let value: f64 = text?.trim().parse().ok()?;

    if value.is_finite() && value >= 0.0 {
        Some(value)
    } else {
        None
    }
}

fn parse_count(text: Option<&str>) -> Option<u64> {
    let value: u64 = text?.trim().parse().ok()?;

    Some(value)
}

fn rotation_of(stream: &ProbeStream) -> i32 {
    if let Some(rotation) = stream
        .side_data_list
        .as_ref()
        .and_then(|list| list.iter().find_map(|entry| entry.rotation))
    {
        return normalize_rotation(rotation);
    }

    if let Some(tags) = stream.tags.as_ref() {
        for (key, value) in tags {
            if key.eq_ignore_ascii_case("rotate") {
                if let Ok(parsed) = value.trim().parse::<f64>() {
                    return normalize_rotation(parsed);
                }
            }
        }
    }

    0
}

fn normalize_rotation(degrees: f64) -> i32 {
    let rounded = ((degrees.round() as i64) % 360 + 360) % 360;

    match rounded {
        90 | 180 | 270 => rounded as i32,
        _ => 0,
    }
}

fn fingerprint(path: &Path) -> String {
    let metadata = std::fs::metadata(path).ok();
    let size = metadata.as_ref().map(|value| value.len()).unwrap_or(0);
    let modified = metadata
        .and_then(|value| value.modified().ok())
        .and_then(|value| value.duration_since(UNIX_EPOCH).ok())
        .map(|value| value.as_millis())
        .unwrap_or(0);

    format!("{size}-{modified}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fractional_frame_rates() {
        assert_eq!(
            parse_rational(Some("30000/1001")),
            Some(Rational::new(30000, 1001))
        );
        assert_eq!(parse_rational(Some("60/1")), Some(Rational::new(60, 1)));
    }

    #[test]
    fn rejects_unusable_rationals() {
        assert_eq!(parse_rational(Some("0/0")), None);
        assert_eq!(parse_rational(Some("60/0")), None);
        assert_eq!(parse_rational(Some("N/A")), None);
        assert_eq!(parse_rational(None), None);
    }

    #[test]
    fn normalizes_rotation_values() {
        assert_eq!(normalize_rotation(90.0), 90);
        assert_eq!(normalize_rotation(-90.0), 270);
        assert_eq!(normalize_rotation(450.0), 90);
        assert_eq!(normalize_rotation(12.0), 0);
    }

    #[test]
    fn reads_rotation_from_side_data_and_tags() {
        let from_side_data = ProbeStream {
            codec_type: Some("video".to_string()),
            codec_name: None,
            width: None,
            height: None,
            pix_fmt: None,
            r_frame_rate: None,
            avg_frame_rate: None,
            time_base: None,
            start_time: None,
            duration: None,
            nb_frames: None,
            channels: None,
            tags: None,
            side_data_list: Some(vec![ffprobe::ProbeSideData {
                rotation: Some(-90.0),
            }]),
        };

        assert_eq!(rotation_of(&from_side_data), 270);

        let from_tags = ProbeStream {
            codec_type: Some("video".to_string()),
            codec_name: None,
            width: None,
            height: None,
            pix_fmt: None,
            r_frame_rate: None,
            avg_frame_rate: None,
            time_base: None,
            start_time: None,
            duration: None,
            nb_frames: None,
            channels: None,
            tags: Some(std::collections::HashMap::from([(
                "rotate".to_string(),
                "180".to_string(),
            )])),
            side_data_list: None,
        };

        assert_eq!(rotation_of(&from_tags), 180);
    }

    #[test]
    fn probes_the_repository_clip_when_available() {
        let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("../demo.mp4");

        if !clip.is_file() || ffprobe::run(&clip).is_err() {
            return;
        }

        let metadata = probe(&clip).expect("probe should succeed");

        assert_eq!(metadata.width, Some(1080));
        assert_eq!(metadata.height, Some(1920));
        assert_eq!(metadata.nominal_frame_rate, Some(Rational::new(60, 1)));
        assert_eq!(metadata.time_base, Some(Rational::new(1, 15360)));
        assert!(!metadata.has_audio);
        assert_eq!(metadata.declared_frame_count, Some(433));
        assert!(!metadata.warnings.is_empty());
        assert!(metadata
            .warnings
            .iter()
            .any(|warning| warning.contains("Declared frame count 433")));
    }
}
