use serde::Serialize;

use crate::error::AppError;
use crate::project::model::{now_rfc3339, Annotation, Category, MediaAsset, Project, Rational};

use super::ExportOptions;

pub const EXPORT_SCHEMA_VERSION: u32 = 1;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonExport {
    export_schema_version: u32,
    generator: String,
    exported_at: String,
    project: JsonProject,
    media: Option<JsonMedia>,
    categories: Vec<JsonCategory>,
    annotations: Vec<JsonAnnotation>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonProject {
    id: String,
    name: String,
    created_at: String,
    updated_at: String,
    schema_version: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonMedia {
    id: String,
    filename: String,
    source_path: String,
    duration_seconds: Option<f64>,
    width: Option<u32>,
    height: Option<u32>,
    rotation_degrees: i32,
    stream_start_time: Option<f64>,
    video_codec: Option<String>,
    nominal_frame_rate: Option<JsonRate>,
    time_base: Option<JsonRate>,
    is_variable_frame_rate: Option<bool>,
    declared_frame_count: Option<u64>,
    indexed_frame_count: Option<u64>,
    media_fingerprint: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonRate {
    numerator: i64,
    denominator: i64,
    value: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonCategory {
    id: String,
    name: String,
    color: String,
    sort_order: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonAnnotation {
    id: String,
    kind: String,
    range_semantics: String,
    start_frame_index: i64,
    end_frame_index: i64,
    start_pts: String,
    end_pts: String,
    start_time_seconds: Option<f64>,
    end_time_seconds: Option<f64>,
    start_timecode: Option<String>,
    end_timecode: Option<String>,
    category_id: String,
    category_name: String,
    category_color: String,
    comment: String,
    status: String,
    priority: Option<String>,
    screenshot: Option<JsonScreenshot>,
    created_at: String,
    updated_at: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct JsonScreenshot {
    path: String,
    frame_index: Option<u32>,
}

pub fn render_json(
    project: &Project,
    options: &ExportOptions,
    annotations: &[&Annotation],
) -> Result<Vec<u8>, AppError> {
    let document = JsonExport {
        export_schema_version: EXPORT_SCHEMA_VERSION,
        generator: "Wichframe".to_string(),
        exported_at: now_rfc3339(),
        project: JsonProject {
            id: project.id.clone(),
            name: project.name.clone(),
            created_at: project.created_at.clone(),
            updated_at: project.updated_at.clone(),
            schema_version: project.schema_version,
        },
        media: project.media.as_ref().map(media_json),
        categories: project.categories.iter().map(category_json).collect(),
        annotations: annotations
            .iter()
            .map(|annotation| annotation_json(project, options, annotation))
            .collect(),
    };

    Ok(serde_json::to_vec_pretty(&document)?)
}

pub fn render_csv(project: &Project, annotations: &[&Annotation]) -> Vec<u8> {
    let mut rows = vec![vec![
        "type".to_string(),
        "start_frame".to_string(),
        "end_frame".to_string(),
        "start_time".to_string(),
        "end_time".to_string(),
        "start_pts".to_string(),
        "end_pts".to_string(),
        "category".to_string(),
        "category_color".to_string(),
        "status".to_string(),
        "priority".to_string(),
        "comment".to_string(),
        "screenshot".to_string(),
    ]];

    let time_base = project.media.as_ref().and_then(|media| media.time_base);

    for annotation in annotations {
        let category = project
            .categories
            .iter()
            .find(|entry| entry.id == annotation.category_id);
        let start_seconds = seconds_of(&annotation.start_pts, time_base);
        let end_seconds = seconds_of(&annotation.end_pts, time_base);

        rows.push(vec![
            kind_label(annotation).to_string(),
            annotation.start_frame_index.to_string(),
            annotation.end_frame_index.to_string(),
            start_seconds.map(timecode).unwrap_or_default(),
            end_seconds.map(timecode).unwrap_or_default(),
            annotation.start_pts.clone(),
            annotation.end_pts.clone(),
            category.map(|entry| entry.name.clone()).unwrap_or_default(),
            category.map(|entry| entry.color.clone()).unwrap_or_default(),
            status_label(annotation).to_string(),
            annotation
                .priority
                .as_ref()
                .map(priority_label)
                .unwrap_or_default()
                .to_string(),
            annotation.comment.clone(),
            annotation.screenshot_path.clone().unwrap_or_default(),
        ]);
    }

    let mut output = String::new();

    for row in rows {
        let cells = row
            .iter()
            .map(|cell| csv_cell(cell))
            .collect::<Vec<_>>()
            .join(",");

        output.push_str(&cells);
        output.push_str("\r\n");
    }

    output.into_bytes()
}

pub fn render_markdown(
    project: &Project,
    options: &ExportOptions,
    annotations: &[&Annotation],
) -> Vec<u8> {
    let mut output = String::new();

    output.push_str(&format!("# {}\n\n", project.name.trim()));

    if let Some(media) = project.media.as_ref() {
        let frames = media
            .indexed_frame_count
            .or(media.declared_frame_count)
            .map(|count| format!(" · {count} frames"))
            .unwrap_or_default();
        let rate = media
            .nominal_frame_rate
            .map(|value| format!(" · {} fps", rate_label(value)))
            .unwrap_or_default();

        output.push_str(&format!(
            "Review of `{}`{frames}{rate}.\n\n",
            media.filename
        ));
    }

    for status in [
        crate::project::model::AnnotationStatus::Open,
        crate::project::model::AnnotationStatus::InProgress,
        crate::project::model::AnnotationStatus::Resolved,
        crate::project::model::AnnotationStatus::Approved,
    ] {
        let count = annotations
            .iter()
            .filter(|annotation| annotation.status == status)
            .count();

        output.push_str(&format!("- {}: {count}\n", display_status(status)));
    }

    output.push_str("\n## Feedback\n");

    let time_base = project.media.as_ref().and_then(|media| media.time_base);

    for annotation in annotations {
        let last = if annotation.end_frame_index > annotation.start_frame_index {
            annotation.end_frame_index - 1
        } else {
            annotation.start_frame_index
        };
        let heading = if last > annotation.start_frame_index {
            format!("Frames {}–{}", annotation.start_frame_index, last)
        } else {
            format!("Frame {}", annotation.start_frame_index)
        };
        let start_seconds = seconds_of(&annotation.start_pts, time_base);
        let end_seconds = seconds_of(&annotation.end_pts, time_base);
        let timing = match (start_seconds, end_seconds) {
            (Some(start), Some(end)) if last > annotation.start_frame_index => {
                format!("{} – {}", timecode(start), timecode(end))
            }
            (Some(start), _) => timecode(start),
            _ => String::new(),
        };
        let category = project
            .categories
            .iter()
            .find(|entry| entry.id == annotation.category_id);
        let mut meta = vec![
            category
                .map(|entry| entry.name.clone())
                .unwrap_or_else(|| "Uncategorised".to_string()),
            display_status(annotation.status).to_string(),
        ];

        if let Some(priority) = annotation.priority.as_ref() {
            meta.push(format!("{} priority", priority_label(priority)));
        }

        if !timing.is_empty() {
            meta.push(timing);
        }

        output.push_str(&format!("\n### {heading}\n\n{}", meta.join(" · ")));
        output.push_str("\n\n");
        output.push_str(&markdown_text(&annotation.comment));
        output.push('\n');

        if options.include_screenshots {
            if let Some(path) = annotation.screenshot_path.as_ref() {
                output.push_str(&format!(
                    "\n![Frame {}]({})\n",
                    annotation
                        .screenshot_frame_index
                        .unwrap_or(annotation.start_frame_index as u32),
                    path.replace('\\', "/")
                ));
            }
        }
    }

    output.into_bytes()
}

fn markdown_text(value: &str) -> String {
    value
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn display_status(status: crate::project::model::AnnotationStatus) -> &'static str {
    match status {
        crate::project::model::AnnotationStatus::Open => "Open",
        crate::project::model::AnnotationStatus::InProgress => "In progress",
        crate::project::model::AnnotationStatus::Resolved => "Resolved",
        crate::project::model::AnnotationStatus::Approved => "Approved",
    }
}

fn rate_label(rate: Rational) -> String {
    if rate.den <= 0 {
        return "--".to_string();
    }

    let value = rate.num as f64 / rate.den as f64;
    let rounded = (value * 100.0).round() / 100.0;

    if (rounded.fract()).abs() < f64::EPSILON {
        format!("{rounded:.0}")
    } else {
        format!("{rounded}")
    }
}

pub fn seconds_of(pts: &str, time_base: Option<Rational>) -> Option<f64> {
    let ticks: f64 = pts.parse().ok()?;
    let base = time_base?;

    if base.den <= 0 {
        return None;
    }

    Some(ticks * base.num as f64 / base.den as f64)
}

pub fn timecode(seconds: f64) -> String {
    let total = seconds.max(0.0);
    let hours = (total / 3600.0).floor() as u64;
    let minutes = ((total % 3600.0) / 60.0).floor() as u64;
    let remaining = total % 60.0;

    format!("{hours:02}:{minutes:02}:{remaining:06.3}")
}

pub fn kind_label(annotation: &Annotation) -> &'static str {
    match annotation.kind {
        crate::project::model::AnnotationKind::Point => "point",
        crate::project::model::AnnotationKind::Range => "range",
    }
}

pub fn range_semantics(annotation: &Annotation) -> &'static str {
    match annotation.kind {
        crate::project::model::AnnotationKind::Point => "single_frame",
        crate::project::model::AnnotationKind::Range => "start_inclusive_end_exclusive",
    }
}

pub fn status_label(annotation: &Annotation) -> &'static str {
    match annotation.status {
        crate::project::model::AnnotationStatus::Open => "open",
        crate::project::model::AnnotationStatus::InProgress => "in_progress",
        crate::project::model::AnnotationStatus::Resolved => "resolved",
        crate::project::model::AnnotationStatus::Approved => "approved",
    }
}

pub fn priority_label(
    priority: &crate::project::model::AnnotationPriority,
) -> &'static str {
    match priority {
        crate::project::model::AnnotationPriority::Low => "low",
        crate::project::model::AnnotationPriority::Normal => "normal",
        crate::project::model::AnnotationPriority::High => "high",
    }
}

fn media_json(media: &MediaAsset) -> JsonMedia {
    JsonMedia {
        id: media.id.clone(),
        filename: media.filename.clone(),
        source_path: media.source_path.clone(),
        duration_seconds: media.duration_seconds,
        width: media.width,
        height: media.height,
        rotation_degrees: media.rotation_degrees,
        stream_start_time: media.stream_start_time,
        video_codec: media.video_codec.clone(),
        nominal_frame_rate: media.nominal_frame_rate.map(rate_json),
        time_base: media.time_base.map(rate_json),
        is_variable_frame_rate: media.is_variable_frame_rate,
        declared_frame_count: media.declared_frame_count,
        indexed_frame_count: media.indexed_frame_count,
        media_fingerprint: media.media_fingerprint.clone(),
    }
}

fn rate_json(rate: Rational) -> JsonRate {
    JsonRate {
        numerator: rate.num,
        denominator: rate.den,
        value: rate.as_f64(),
    }
}

fn category_json(category: &Category) -> JsonCategory {
    JsonCategory {
        id: category.id.clone(),
        name: category.name.clone(),
        color: category.color.clone(),
        sort_order: category.sort_order,
    }
}

fn annotation_json(
    project: &Project,
    options: &ExportOptions,
    annotation: &Annotation,
) -> JsonAnnotation {
    let category = project
        .categories
        .iter()
        .find(|entry| entry.id == annotation.category_id);
    let time_base = project.media.as_ref().and_then(|media| media.time_base);
    let start_seconds = seconds_of(&annotation.start_pts, time_base);
    let end_seconds = seconds_of(&annotation.end_pts, time_base);
    let screenshot = annotation
        .screenshot_path
        .as_ref()
        .filter(|_| options.include_screenshots)
        .map(|path| JsonScreenshot {
            path: path.clone(),
            frame_index: annotation.screenshot_frame_index,
        });

    JsonAnnotation {
        id: annotation.id.clone(),
        kind: kind_label(annotation).to_string(),
        range_semantics: range_semantics(annotation).to_string(),
        start_frame_index: annotation.start_frame_index,
        end_frame_index: annotation.end_frame_index,
        start_pts: annotation.start_pts.clone(),
        end_pts: annotation.end_pts.clone(),
        start_time_seconds: start_seconds,
        end_time_seconds: end_seconds,
        start_timecode: start_seconds.map(timecode),
        end_timecode: end_seconds.map(timecode),
        category_id: annotation.category_id.clone(),
        category_name: category
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| "Uncategorised".to_string()),
        category_color: category
            .map(|entry| entry.color.clone())
            .unwrap_or_else(|| "#9ca3af".to_string()),
        comment: annotation.comment.clone(),
        status: status_label(annotation).to_string(),
        priority: annotation.priority.as_ref().map(|value| priority_label(value).to_string()),
        screenshot,
        created_at: annotation.created_at.clone(),
        updated_at: annotation.updated_at.clone(),
    }
}

fn csv_cell(value: &str) -> String {
    if value.contains(',') || value.contains('"') || value.contains('\n') || value.contains('\r') {
        format!("\"{}\"", value.replace('"', "\"\""))
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::model::{
        AnnotationKind, AnnotationStatus, default_categories, now_rfc3339,
    };

    fn sample_project() -> Project {
        let mut project = Project::new("Export check".to_string());
        project.categories = default_categories();
        project.media = Some(MediaAsset {
            id: "media".to_string(),
            project_id: project.id.clone(),
            source_path: "C:/clips/demo.mp4".to_string(),
            filename: "demo.mp4".to_string(),
            duration_seconds: Some(2.95),
            width: Some(1080),
            height: Some(1920),
            video_codec: Some("h264".to_string()),
            pixel_format: Some("yuv420p".to_string()),
            nominal_frame_rate: Some(Rational::new(60, 1)),
            average_frame_rate: Some(Rational::new(60, 1)),
            time_base: Some(Rational::new(1, 15360)),
            stream_start_time: Some(0.0),
            declared_frame_count: Some(177),
            indexed_frame_count: Some(177),
            is_variable_frame_rate: Some(false),
            media_fingerprint: Some("fingerprint".to_string()),
            indexing_status: crate::project::model::IndexingStatus::FullyIndexed,
            rotation_degrees: 0,
            has_audio: false,
            audio_codec: None,
            warnings: Vec::new(),
        });
        project.annotations = vec![
            Annotation {
                id: "a1".to_string(),
                project_id: project.id.clone(),
                media_id: "media".to_string(),
                kind: AnnotationKind::Range,
                start_frame_index: 40,
                end_frame_index: 47,
                start_pts: "10240".to_string(),
                end_pts: "12032".to_string(),
                category_id: "timing-pacing".to_string(),
                comment: "Pace drops, lift the cut".to_string(),
                status: AnnotationStatus::InProgress,
                priority: None,
                screenshot_path: Some("C:/shots/40.png".to_string()),
                screenshot_frame_index: Some(43),
                created_at: now_rfc3339(),
                updated_at: now_rfc3339(),
            },
            Annotation {
                id: "a2".to_string(),
                project_id: project.id.clone(),
                media_id: "media".to_string(),
                kind: AnnotationKind::Point,
                start_frame_index: 100,
                end_frame_index: 100,
                start_pts: "25600".to_string(),
                end_pts: "25600".to_string(),
                category_id: "text-typography".to_string(),
                comment: "Resolved already".to_string(),
                status: AnnotationStatus::Resolved,
                priority: None,
                screenshot_path: None,
                screenshot_frame_index: None,
                created_at: now_rfc3339(),
                updated_at: now_rfc3339(),
            },
        ];

        project
    }

    #[test]
    fn json_export_carries_exact_frame_and_time_data() {
        let project = sample_project();
        let options = ExportOptions::default();
        let annotations = super::super::selected_annotations(&project, &options);
        let bytes = render_json(&project, &options, &annotations).expect("json should render");
        let document: serde_json::Value =
            serde_json::from_slice(&bytes).expect("json should parse");

        assert_eq!(document["exportSchemaVersion"], 1);
        assert_eq!(document["project"]["name"], "Export check");
        assert_eq!(document["media"]["timeBase"]["numerator"], 1);
        assert_eq!(document["media"]["timeBase"]["denominator"], 15360);
        assert_eq!(document["media"]["streamStartTime"], 0.0);
        assert_eq!(document["media"]["rotationDegrees"], 0);
        assert_eq!(document["annotations"][0]["startPts"], "10240");
        assert_eq!(
            document["annotations"][0]["rangeSemantics"],
            "start_inclusive_end_exclusive"
        );
        assert_eq!(document["annotations"][0]["startTimecode"], "00:00:00.667");
        assert_eq!(document["annotations"][0]["startTimeSeconds"], 0.6666666666666666);
        assert_eq!(document["annotations"][0]["categoryName"], "Timing / Pacing");
        assert_eq!(document["annotations"][0]["screenshot"]["frameIndex"], 43);
    }

    #[test]
    fn json_export_keeps_the_stream_offset_and_rotation() {
        let mut project = sample_project();
        let media = project.media.as_mut().expect("sample media should exist");

        media.stream_start_time = Some(5.0);
        media.rotation_degrees = 90;

        let options = ExportOptions::default();
        let annotations = super::super::selected_annotations(&project, &options);
        let bytes = render_json(&project, &options, &annotations).expect("json should render");
        let document: serde_json::Value =
            serde_json::from_slice(&bytes).expect("json should parse");

        assert_eq!(document["media"]["streamStartTime"], 5.0);
        assert_eq!(document["media"]["rotationDegrees"], 90);
        assert_eq!(document["annotations"][0]["startPts"], "10240");
    }

    #[test]
    fn resolved_annotations_are_excluded_only_when_asked() {
        let project = sample_project();
        let all = super::super::selected_annotations(&project, &ExportOptions::default());
        let kept = super::super::selected_annotations(
            &project,
            &ExportOptions {
                include_resolved: false,
                include_screenshots: true,
                ..ExportOptions::default()
            },
        );

        assert_eq!(all.len(), 2);
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].id, "a1");
    }

    #[test]
    fn markdown_lists_status_counts_and_entries() {
        let project = sample_project();
        let annotations = super::super::selected_annotations(&project, &ExportOptions::default());
        let markdown = String::from_utf8(render_markdown(
            &project,
            &ExportOptions::default(),
            &annotations,
        ))
        .expect("markdown is utf-8");

        assert!(markdown.starts_with("# Export check"));
        assert!(markdown.contains("Review of `demo.mp4` · 177 frames · 60 fps."));
        assert!(markdown.contains("- Open: 0"));
        assert!(markdown.contains("- In progress: 1"));
        assert!(markdown.contains("### Frames 40–46"));
        assert!(markdown.contains("Timing / Pacing · In progress · 00:00:00.667 – 00:00:00.783"));
        assert!(markdown.contains("Pace drops, lift the cut"));
        assert!(markdown.contains("![Frame 43](C:/shots/40.png)"));
    }

    #[test]
    fn markdown_honours_the_screenshot_toggle_and_priority() {
        let mut project = sample_project();

        project.annotations[0].priority = Some(crate::project::model::AnnotationPriority::High);

        let annotations = super::super::selected_annotations(&project, &ExportOptions::default());
        let markdown = String::from_utf8(render_markdown(
            &project,
            &ExportOptions {
                include_screenshots: false,
                ..ExportOptions::default()
            },
            &annotations,
        ))
        .expect("markdown is utf-8");

        assert!(markdown.contains("high priority"));
        assert!(!markdown.contains("![Frame"));
    }

    #[test]
    fn csv_has_one_row_per_annotation_with_escaped_comments() {
        let project = sample_project();
        let annotations = super::super::selected_annotations(&project, &ExportOptions::default());
        let csv = String::from_utf8(render_csv(&project, &annotations)).expect("csv is utf-8");
        let lines = csv.lines().collect::<Vec<_>>();

        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("type,start_frame,end_frame"));
        assert!(lines[1].contains("range,40,47,00:00:00.667,00:00:00.783"));
        assert!(lines[1].contains("Timing / Pacing,#f59e0b,in_progress"));
        assert!(lines[2].starts_with("point,100,100"));
    }
}
