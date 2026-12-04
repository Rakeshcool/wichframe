use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use crate::error::AppError;
use crate::tools;

use super::{FrameRecord, THUMBNAIL_DIGITS, THUMBNAIL_EXTENSION};

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const DIAGNOSTIC_LINES: usize = 6;

#[derive(Debug)]
pub struct DecodeResult {
    pub frames: Vec<FrameRecord>,
    pub holes: bool,
    pub succeeded: bool,
    pub diagnostics: String,
}

pub fn decode_frames<F>(
    source: &Path,
    thumbnail_dir: &Path,
    thumbnail_height: u32,
    mut on_progress: F,
) -> Result<DecodeResult, AppError>
where
    F: FnMut(u64),
{
    let pattern = thumbnail_dir
        .join(format!(
            "%0{digits}d.{THUMBNAIL_EXTENSION}",
            digits = THUMBNAIL_DIGITS
        ))
        .to_string_lossy()
        .to_string();

    let filter = format!("showinfo,scale=-2:{thumbnail_height}:flags=bicubic");
    let source_text = source.to_string_lossy().to_string();

    let mut child = Command::new(tools::ffmpeg())
        .args([
            "-hide_banner",
            "-nostdin",
            "-nostats",
            "-i",
            &source_text,
            "-map",
            "0:v:0",
            "-fps_mode",
            "passthrough",
            "-vf",
            &filter,
            "-q:v",
            "4",
            "-y",
            &pattern,
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::NotFound => AppError::FfmpegMissing,
            _ => AppError::Io(error.to_string()),
        })?;

    let stderr = child
        .stderr
        .take()
        .ok_or_else(|| AppError::IndexFailed("ffmpeg produced no diagnostics".to_string()))?;

    let mut reader = BufReader::new(stderr);
    let mut line = String::new();
    let mut frames: Vec<FrameRecord> = Vec::new();
    let mut holes = false;
    let mut diagnostics: VecDeque<String> = VecDeque::new();
    let mut last_emit = Instant::now();

    loop {
        line.clear();

        if reader
            .read_line(&mut line)
            .map_err(|error| AppError::Io(error.to_string()))?
            == 0
        {
            break;
        }

        let text = line.trim_end();

        if let Some((frame_index, record)) = parse_frame_line(text) {
            if frame_index != frames.len() {
                holes = true;
            }

            frames.push(record);

            if last_emit.elapsed() >= PROGRESS_INTERVAL {
                last_emit = Instant::now();
                on_progress(frames.len() as u64);
            }
        } else if !text.is_empty() && !text.contains("Parsed_showinfo") {
            diagnostics.push_back(text.to_string());

            if diagnostics.len() > DIAGNOSTIC_LINES {
                diagnostics.pop_front();
            }
        }
    }

    let status = child
        .wait()
        .map_err(|error| AppError::Io(error.to_string()))?;

    Ok(DecodeResult {
        frames,
        holes,
        succeeded: status.success(),
        diagnostics: diagnostics.into_iter().collect::<Vec<_>>().join("\n"),
    })
}

fn parse_frame_line(line: &str) -> Option<(usize, FrameRecord)> {
    if !line.contains("Parsed_showinfo") {
        return None;
    }

    let frame_index: usize = number_after(line, " n:")?.parse().ok()?;
    let pts: i64 = number_after(line, " pts:")?.parse().ok()?;
    let duration: i64 = number_after(line, " duration:")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);

    Some((
        frame_index,
        FrameRecord {
            pts,
            duration,
        },
    ))
}

fn number_after<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let start = line.find(marker)? + marker.len();
    let rest = line[start..].trim_start();
    let end = rest
        .find(|character: char| !(character.is_ascii_digit() || character == '-'))
        .unwrap_or(rest.len());

    if end == 0 {
        return None;
    }

    Some(&rest[..end])
}

#[cfg(test)]
mod tests {
    use super::super::THUMBNAIL_HEIGHT;
    use super::*;

    #[test]
    fn parses_a_showinfo_frame_line() {
        let line = "[Parsed_showinfo_0 @ 00000246fa559280] n:   0 pts:      0 pts_time:0       duration:    256 duration_time:0.0166667 fmt:yuv420p cl:left sar:1/1 s:1080x1920 i:P iskey:1 type:I";

        assert_eq!(
            parse_frame_line(line),
            Some((
                0,
                FrameRecord {
                    pts: 0,
                    duration: 256
                }
            ))
        );
    }

    #[test]
    fn parses_later_frames_without_a_duration() {
        let line = "[Parsed_showinfo_0 @ 00000246fa559280] n: 176 pts:  45312 pts_time:2.95 fmt:yuv420p";

        assert_eq!(
            parse_frame_line(line),
            Some((
                176,
                FrameRecord {
                    pts: 45312,
                    duration: 0
                }
            ))
        );
    }

    #[test]
    fn ignores_showinfo_configuration_lines() {
        let line = "[Parsed_showinfo_0 @ 00000246fa559280] config in time_base: 1/15360, frame_rate: 60/1";

        assert_eq!(parse_frame_line(line), None);
    }

    #[test]
    fn decodes_the_repository_clip_frame_by_frame() {
        let clip = Path::new(env!("CARGO_MANIFEST_DIR")).join("../demo.mp4");

        if !clip.is_file() || Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }

        let root = std::env::temp_dir().join(format!("wichframe-decode-{}", std::process::id()));
        let thumbnails = root.join("frames");

        std::fs::create_dir_all(&thumbnails).expect("thumbnail directory should be created");

        let decoded = decode_frames(&clip, &thumbnails, THUMBNAIL_HEIGHT, |_| {})
            .expect("decode should succeed");

        assert!(decoded.succeeded, "ffmpeg should finish cleanly");
        assert!(!decoded.holes, "every presentation frame should be reported");
        assert_eq!(decoded.frames.len(), 177);
        assert_eq!(decoded.frames[0].pts, 0);
        assert_eq!(decoded.frames[1].pts, 256);
        assert_eq!(decoded.frames[176].pts, 45312);
        assert!(decoded.frames.iter().all(|frame| frame.duration > 0));

        for window in decoded.frames.windows(2) {
            assert!(window[1].pts > window[0].pts, "timestamps must be ordered");
        }

        assert_eq!(super::super::count_thumbnails(&thumbnails), 177);

        let digests: std::collections::HashSet<Vec<u8>> = std::fs::read_dir(&thumbnails)
            .expect("thumbnail directory should be readable")
            .filter_map(|entry| entry.ok())
            .filter_map(|entry| std::fs::read(entry.path()).ok())
            .collect();

        assert_eq!(digests.len(), 177, "every frame needs its own image");

        std::fs::remove_dir_all(&root).ok();
    }
}
