pub mod commands;

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use uuid::Uuid;

use crate::error::AppError;
use crate::index::FrameIndex;
use crate::project::model::{
    now_rfc3339, Annotation, AnnotationKind, AnnotationPriority, AnnotationStatus, Category,
    MediaAsset, Project,
};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotationInput {
    pub id: Option<String>,
    pub kind: AnnotationKind,
    pub start_frame_index: i64,
    pub end_frame_index: i64,
    pub category_id: String,
    pub comment: String,
    pub status: AnnotationStatus,
    pub priority: Option<AnnotationPriority>,
    pub screenshot_path: Option<String>,
    pub screenshot_frame_index: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInput {
    pub id: Option<String>,
    pub name: String,
    pub color: String,
}

pub fn prune_orphaned_screenshots(
    directory: &Path,
    annotations: &[Annotation],
) -> Result<usize, AppError> {
    if !directory.is_dir() {
        return Ok(0);
    }

    let referenced: HashSet<String> = annotations
        .iter()
        .filter_map(|annotation| annotation.screenshot_path.as_deref())
        .filter_map(|path| Path::new(path).file_name())
        .map(|name| name.to_string_lossy().to_string())
        .collect();
    let mut removed = 0;

    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();

        if !path.is_file() || !name.to_ascii_lowercase().ends_with(".png") || referenced.contains(&name)
        {
            continue;
        }

        if fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }

    Ok(removed)
}

pub fn build_category(input: &CategoryInput, project: &Project) -> Result<Category, AppError> {
    let name = input.name.trim();

    if name.is_empty() {
        return Err(AppError::InvalidAnnotation(
            "a category needs a name".to_string(),
        ));
    }

    if name.chars().count() > 60 {
        return Err(AppError::InvalidAnnotation(
            "category names are limited to 60 characters".to_string(),
        ));
    }

    let existing = input
        .id
        .as_ref()
        .and_then(|id| project.categories.iter().find(|category| &category.id == id));

    if input.id.is_some() && existing.is_none() {
        return Err(AppError::InvalidAnnotation(
            "that category no longer exists".to_string(),
        ));
    }

    let duplicate = project.categories.iter().any(|category| {
        category.name.eq_ignore_ascii_case(name)
            && Some(&category.id) != existing.map(|entry| &entry.id)
    });

    if duplicate {
        return Err(AppError::InvalidAnnotation(
            "another category already uses that name".to_string(),
        ));
    }

    Ok(Category {
        id: existing
            .map(|category| category.id.clone())
            .unwrap_or_else(|| Uuid::new_v4().to_string()),
        name: name.to_string(),
        color: normalize_color(&input.color)?,
        sort_order: existing.map(|category| category.sort_order).unwrap_or_else(|| {
            project
                .categories
                .iter()
                .map(|category| category.sort_order)
                .max()
                .unwrap_or(0)
                + 1
        }),
        is_default: existing
            .map(|category| category.is_default)
            .unwrap_or(false),
    })
}

fn normalize_color(value: &str) -> Result<String, AppError> {
    let trimmed = value.trim().to_ascii_lowercase();
    let hex = trimmed.strip_prefix('#').unwrap_or(&trimmed);

    if hex.len() == 6 && hex.chars().all(|character| character.is_ascii_hexdigit()) {
        return Ok(format!("#{hex}"));
    }

    Err(AppError::InvalidAnnotation(
        "category colors use the #rrggbb format".to_string(),
    ))
}

pub fn frame_bounds(
    kind: AnnotationKind,
    start: i64,
    end: i64,
    frame_count: usize,
) -> Result<(i64, i64), AppError> {
    if frame_count == 0 {
        return Err(AppError::IndexUnavailable(
            "the media has no decoded frames to attach feedback to".to_string(),
        ));
    }

    if start < 0 {
        return Err(AppError::InvalidAnnotation(
            "feedback cannot start before the first frame".to_string(),
        ));
    }

    let limit = frame_count as i64;
    let (start, end) = match kind {
        AnnotationKind::Point => (start, start),
        AnnotationKind::Range => {
            if end <= start {
                return Err(AppError::InvalidAnnotation(
                    "a range needs an end frame after its start frame".to_string(),
                ));
            }

            (start, end)
        }
    };

    if start >= limit {
        return Err(AppError::InvalidAnnotation(format!(
            "frame {start} is beyond the last decoded frame ({})",
            limit - 1
        )));
    }

    if end > limit {
        return Err(AppError::InvalidAnnotation(format!(
            "the range ends after the last decoded frame ({})",
            limit - 1
        )));
    }

    Ok((start, end))
}

pub fn build_annotation(
    input: &AnnotationInput,
    project: &Project,
    media: &MediaAsset,
    index: &FrameIndex,
    existing: Option<&Annotation>,
) -> Result<Annotation, AppError> {
    if !project
        .categories
        .iter()
        .any(|category| category.id == input.category_id)
    {
        return Err(AppError::InvalidAnnotation(format!(
            "unknown category {}",
            input.category_id
        )));
    }

    let comment = input.comment.trim();

    if comment.is_empty() {
        return Err(AppError::InvalidAnnotation(
            "add a comment describing the feedback".to_string(),
        ));
    }

    let (start, end) = frame_bounds(
        input.kind,
        input.start_frame_index,
        input.end_frame_index,
        index.frame_count(),
    )?;
    let screenshot_frame_index = screenshot_frame(input, start, end)?;
    let timestamp = now_rfc3339();
    let id = input
        .id
        .clone()
        .or_else(|| existing.map(|annotation| annotation.id.clone()))
        .unwrap_or_else(|| Uuid::new_v4().to_string());

    Ok(Annotation {
        id,
        project_id: project.id.clone(),
        media_id: media.id.clone(),
        kind: input.kind,
        start_frame_index: start,
        end_frame_index: end,
        start_pts: index.frames[start as usize].pts.to_string(),
        end_pts: end_pts(index, end as usize),
        category_id: input.category_id.clone(),
        comment: comment.to_string(),
        status: input.status,
        priority: input.priority,
        screenshot_path: input.screenshot_path.clone(),
        screenshot_frame_index,
        created_at: existing
            .map(|annotation| annotation.created_at.clone())
            .unwrap_or_else(|| timestamp.clone()),
        updated_at: timestamp,
    })
}

fn screenshot_frame(
    input: &AnnotationInput,
    start: i64,
    end: i64,
) -> Result<Option<u32>, AppError> {
    if input.screenshot_path.is_none() {
        return Ok(None);
    }

    let last = start.max(end - 1);
    let frame = input.screenshot_frame_index.map(i64::from).unwrap_or(start);

    if frame < start || frame > last {
        return Err(AppError::InvalidAnnotation(format!(
            "the screenshot frame must be between {start} and {last}"
        )));
    }

    Ok(Some(frame as u32))
}

fn end_pts(index: &FrameIndex, end: usize) -> String {
    match index.frames.get(end) {
        Some(frame) => frame.pts.to_string(),
        None => index
            .frames
            .last()
            .map(|frame| (frame.pts + frame.duration).to_string())
            .unwrap_or_else(|| "0".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::{default_categories, Category, Rational};

    fn sample_index() -> FrameIndex {
        use crate::index::{FrameRecord, THUMBNAIL_HEIGHT};

        FrameIndex::new(
            "media".to_string(),
            "1-1".to_string(),
            Rational::new(1, 60),
            vec![
                FrameRecord {
                    pts: 0,
                    duration: 1,
                },
                FrameRecord {
                    pts: 1,
                    duration: 1,
                },
                FrameRecord {
                    pts: 2,
                    duration: 1,
                },
            ],
            false,
            THUMBNAIL_HEIGHT,
        )
    }

    fn input(kind: AnnotationKind, start: i64, end: i64) -> AnnotationInput {
        AnnotationInput {
            id: None,
            kind,
            start_frame_index: start,
            end_frame_index: end,
            category_id: "visual-changes".to_string(),
            comment: "  tighten the cut  ".to_string(),
            status: AnnotationStatus::Open,
            priority: None,
            screenshot_path: None,
            screenshot_frame_index: None,
        }
    }

    fn project_with_categories() -> Project {
        let mut project = Project::new("Review".to_string());
        project.categories = default_categories();
        project
    }

    fn media() -> MediaAsset {
        let project = project_with_categories();
        let path = std::path::Path::new("clip.mp4");

        crate::media::MediaMetadata {
            duration_seconds: Some(1.0),
            width: Some(4),
            height: Some(4),
            video_codec: None,
            pixel_format: None,
            nominal_frame_rate: Some(Rational::new(60, 1)),
            average_frame_rate: Some(Rational::new(60, 1)),
            time_base: Some(Rational::new(1, 60)),
            stream_start_time: None,
            declared_frame_count: Some(3),
            rotation_degrees: 0,
            is_variable_frame_rate: false,
            has_audio: false,
            audio_codec: None,
            media_fingerprint: "1-1".to_string(),
            warnings: Vec::new(),
        }
        .into_asset(&project.id, path)
    }

    #[test]
    fn a_point_stores_one_frame() {
        assert_eq!(
            frame_bounds(AnnotationKind::Point, 1, 99, 3).unwrap(),
            (1, 1)
        );
    }

    #[test]
    fn a_range_keeps_an_exclusive_end() {
        assert_eq!(
            frame_bounds(AnnotationKind::Range, 0, 2, 3).unwrap(),
            (0, 2)
        );
        assert!(frame_bounds(AnnotationKind::Range, 1, 1, 3).is_err());
        assert!(frame_bounds(AnnotationKind::Range, 2, 1, 3).is_err());
    }

    #[test]
    fn rejects_frames_outside_the_index() {
        assert!(frame_bounds(AnnotationKind::Point, 3, 3, 3).is_err());
        assert!(frame_bounds(AnnotationKind::Range, 0, 4, 3).is_err());
        assert!(frame_bounds(AnnotationKind::Point, -1, -1, 3).is_err());
        assert!(frame_bounds(AnnotationKind::Point, 0, 0, 0).is_err());
    }

    #[test]
    fn builds_a_point_annotation_with_exact_pts() {
        let project = project_with_categories();
        let media = media();
        let index = sample_index();
        let annotation =
            build_annotation(&input(AnnotationKind::Point, 1, 1), &project, &media, &index, None)
                .expect("point should build");

        assert_eq!(annotation.start_frame_index, 1);
        assert_eq!(annotation.end_frame_index, 1);
        assert_eq!(annotation.start_pts, "1");
        assert_eq!(annotation.end_pts, "1");
        assert_eq!(annotation.comment, "tighten the cut");
        assert_eq!(annotation.media_id, media.id);
        assert_eq!(annotation.project_id, project.id);
    }

    #[test]
    fn builds_a_range_annotation_with_the_end_exclusive() {
        let project = project_with_categories();
        let media = media();
        let index = sample_index();
        let annotation =
            build_annotation(&input(AnnotationKind::Range, 0, 3), &project, &media, &index, None)
                .expect("range should build");

        assert_eq!(annotation.start_pts, "0");
        assert_eq!(annotation.end_pts, "3");
    }

    #[test]
    fn stores_the_picked_screenshot_frame_inside_the_range() {
        let project = project_with_categories();
        let media = media();
        let index = sample_index();
        let mut draft = input(AnnotationKind::Range, 0, 3);

        draft.screenshot_path = Some("shot.png".to_string());
        let defaulted = build_annotation(&draft, &project, &media, &index, None)
            .expect("screenshot should build");

        assert_eq!(defaulted.screenshot_frame_index, Some(0));

        draft.screenshot_frame_index = Some(2);
        let picked = build_annotation(&draft, &project, &media, &index, None)
            .expect("screenshot should build");

        assert_eq!(picked.screenshot_frame_index, Some(2));

        for outside in [3u32, 9] {
            draft.screenshot_frame_index = Some(outside);

            assert!(
                build_annotation(&draft, &project, &media, &index, None).is_err(),
                "frame {outside} is outside the range"
            );
        }

        draft.screenshot_frame_index = Some(2);
        draft.kind = AnnotationKind::Point;

        assert!(build_annotation(&draft, &project, &media, &index, None).is_err());
    }

    #[test]
    fn no_screenshot_means_no_screenshot_frame() {
        let project = project_with_categories();
        let media = media();
        let index = sample_index();
        let mut draft = input(AnnotationKind::Range, 0, 3);
        draft.screenshot_frame_index = Some(2);

        let annotation = build_annotation(&draft, &project, &media, &index, None)
            .expect("annotation should build");

        assert_eq!(annotation.screenshot_frame_index, None);
    }

    #[test]
    fn updates_keep_identity_and_creation_time() {
        let project = project_with_categories();
        let media = media();
        let index = sample_index();
        let mut draft = input(AnnotationKind::Point, 0, 0);
        draft.id = Some("fixed-id".to_string());

        let existing = build_annotation(&draft, &project, &media, &index, None)
            .expect("annotation should build");
        let mut second = draft.clone();
        second.comment = "changed".to_string();
        let updated = build_annotation(
            &second,
            &project,
            &media,
            &index,
            Some(&existing),
        )
        .expect("annotation should update");

        assert_eq!(updated.id, "fixed-id");
        assert_eq!(updated.created_at, existing.created_at);
        assert_eq!(updated.comment, "changed");
    }

    #[test]
    fn rejects_unknown_categories_and_empty_comments() {
        let project = project_with_categories();
        let media = media();
        let index = sample_index();
        let mut draft = input(AnnotationKind::Point, 0, 0);
        draft.category_id = "missing".to_string();

        assert!(build_annotation(&draft, &project, &media, &index, None).is_err());

        let mut blank = input(AnnotationKind::Point, 0, 0);
        blank.comment = "   ".to_string();

        assert!(build_annotation(&blank, &project, &media, &index, None).is_err());
    }

    #[test]
    fn exported_screenshots_match_the_decoded_frame() {
        use std::process::Command;

        let clip = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../demo.mp4");

        if !clip.is_file() || Command::new("ffmpeg").arg("-version").output().is_err() {
            return;
        }

        let source = clip.to_str().expect("clip path should be valid UTF-8");
        let digest = |args: &[&str]| -> String {
            let output = Command::new("ffmpeg")
                .args(args)
                .output()
                .expect("ffmpeg should run");

            String::from_utf8_lossy(&output.stdout).trim().to_string()
        };

        for (frame, pts) in [(0usize, 0i64), (100, 25600), (176, 45312)] {
            let filter = format!("select=eq(n\\,{frame})");
            let by_index = digest(&[
                "-v",
                "error",
                "-i",
                source,
                "-vf",
                &filter,
                "-frames:v",
                "1",
                "-f",
                "md5",
                "-",
            ]);
            let seconds = format!("{:.6}", pts as f64 / 15360.0);
            let by_seek = digest(&[
                "-v",
                "error",
                "-ss",
                &seconds,
                "-i",
                source,
                "-frames:v",
                "1",
                "-f",
                "md5",
                "-",
            ]);

            assert!(by_index.starts_with("MD5="));
            assert_eq!(
                by_index, by_seek,
                "screenshot for frame {frame} should be that exact frame"
            );
        }
    }

    #[test]
    fn creates_and_edits_categories_with_project_data() {
        let project = project_with_categories();
        let mut input = CategoryInput {
            id: None,
            name: "  Client notes  ".to_string(),
            color: "#FF00AA".to_string(),
        };
        let created = build_category(&input, &project).expect("category should build");

        assert_eq!(created.name, "Client notes");
        assert_eq!(created.color, "#ff00aa");
        assert!(!created.is_default);
        assert_eq!(created.sort_order, 6);

        let mut with_new = project.clone();
        with_new.categories.push(created.clone());
        input.id = Some(created.id.clone());
        input.name = "Client review notes".to_string();
        input.color = "#123456".to_string();

        let renamed = build_category(&input, &with_new).expect("category should update");

        assert_eq!(renamed.id, created.id);
        assert_eq!(renamed.name, "Client review notes");
        assert_eq!(renamed.color, "#123456");
        assert_eq!(renamed.sort_order, created.sort_order);
    }

    #[test]
    fn rejects_bad_category_names_and_colors() {
        let project = project_with_categories();

        for (name, color) in [
            ("   ", "#ffffff"),
            ("Visual changes", "#ffffff"),
            ("New", "red"),
            ("New", "#fff"),
            ("New", "#fffffff"),
        ] {
            let input = CategoryInput {
                id: None,
                name: name.to_string(),
                color: color.to_string(),
            };

            assert!(
                build_category(&input, &project).is_err(),
                "{name} / {color} should be rejected"
            );
        }
    }

    #[test]
    fn renaming_a_category_to_its_own_name_is_allowed() {
        let project = project_with_categories();
        let existing = project.categories[0].clone();
        let input = CategoryInput {
            id: Some(existing.id.clone()),
            name: existing.name.clone(),
            color: "#00ff00".to_string(),
        };
        let updated = build_category(&input, &project).expect("rename should be allowed");

        assert_eq!(updated.id, existing.id);
        assert_eq!(updated.color, "#00ff00");
    }

    #[test]
    fn pruning_keeps_referenced_screenshots_and_removes_orphans() {
        let root = std::env::temp_dir().join(format!("wichframe-prune-{}", Uuid::new_v4()));
        let screenshots = root.join("screenshots");
        fs::create_dir_all(&screenshots).unwrap();
        let kept = screenshots.join("media-000001.png");
        let orphan = screenshots.join("media-000002.png");
        let notes = screenshots.join("notes.txt");
        fs::write(&kept, b"png").unwrap();
        fs::write(&orphan, b"png").unwrap();
        fs::write(&notes, b"text").unwrap();

        let mut with_screenshot = input(AnnotationKind::Point, 1, 1);
        with_screenshot.screenshot_path = Some(kept.to_string_lossy().to_string());
        with_screenshot.screenshot_frame_index = Some(1);
        let annotation = build_annotation(
            &with_screenshot,
            &project_with_categories(),
            &media(),
            &sample_index(),
            None,
        )
        .expect("annotation should build");

        let removed = prune_orphaned_screenshots(&screenshots, &[annotation]).unwrap();

        assert_eq!(removed, 1);
        assert!(kept.exists());
        assert!(!orphan.exists());
        assert!(notes.exists());

        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn pruning_a_missing_folder_does_nothing() {
        let missing = std::env::temp_dir().join(format!("wichframe-prune-{}", Uuid::new_v4()));

        assert_eq!(prune_orphaned_screenshots(&missing, &[]).unwrap(), 0);
    }

    #[test]
    fn default_categories_cover_the_spec_list() {
        let categories: Vec<Category> = default_categories();

        assert_eq!(categories.len(), 6);
        assert!(categories.iter().any(|category| category.id == "approved"));
        assert!(categories
            .iter()
            .all(|category| category.color.starts_with('#')));
    }
}
