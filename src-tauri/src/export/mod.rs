pub mod commands;
mod fontset;
mod formats;
mod pdf;

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::project::model::{Annotation, AnnotationStatus, Project};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Json,
    Csv,
    Pdf,
    Markdown,
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfQuality {
    #[default]
    High,
    Medium,
    Low,
    UltraLow,
}

impl PdfQuality {
    pub fn min_side(self) -> u32 {
        match self {
            Self::High => 1080,
            Self::Medium => 720,
            Self::Low => 480,
            Self::UltraLow => 240,
        }
    }

    pub fn jpeg_quality(self) -> u8 {
        match self {
            Self::High => 92,
            Self::Medium => 88,
            Self::Low => 82,
            Self::UltraLow => 75,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PdfImageFormat {
    Png,
    #[default]
    Jpeg,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    #[serde(default = "enabled")]
    pub include_resolved: bool,
    #[serde(default = "enabled")]
    pub include_screenshots: bool,
    #[serde(default)]
    pub pdf_quality: PdfQuality,
    #[serde(default)]
    pub pdf_image_format: PdfImageFormat,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            include_resolved: true,
            include_screenshots: true,
            pdf_quality: PdfQuality::High,
            pdf_image_format: PdfImageFormat::Jpeg,
        }
    }
}

fn enabled() -> bool {
    true
}

pub struct ExportOutput {
    pub bytes: Vec<u8>,
    pub annotation_count: usize,
}

pub fn selected_annotations<'a>(
    project: &'a Project,
    options: &ExportOptions,
) -> Vec<&'a Annotation> {
    let mut annotations = project
        .annotations
        .iter()
        .filter(|annotation| {
            options.include_resolved
                || !matches!(
                    annotation.status,
                    AnnotationStatus::Resolved | AnnotationStatus::Approved
                )
        })
        .collect::<Vec<_>>();

    annotations.sort_by_key(|annotation| {
        (annotation.start_frame_index, annotation.end_frame_index)
    });

    annotations
}

pub fn render(
    format: ExportFormat,
    project: &Project,
    options: &ExportOptions,
) -> Result<ExportOutput, AppError> {
    let annotations = selected_annotations(project, options);

    let bytes = match format {
        ExportFormat::Json => formats::render_json(project, options, &annotations)?,
        ExportFormat::Csv => formats::render_csv(project, &annotations),
        ExportFormat::Pdf => pdf::render_pdf(project, options, &annotations)?,
        ExportFormat::Markdown => formats::render_markdown(project, options, &annotations),
    };

    Ok(ExportOutput {
        bytes,
        annotation_count: annotations.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_quality_defaults_to_high_and_parses_every_level() {
        let options: ExportOptions = serde_json::from_str(
            r#"{"includeResolved":true,"includeScreenshots":true}"#,
        )
        .expect("options should parse");

        assert_eq!(options.pdf_quality, PdfQuality::High);
        assert_eq!(options.pdf_quality.min_side(), 1080);
        assert_eq!(options.pdf_image_format, PdfImageFormat::Jpeg);

        for (value, quality, side) in [
            ("high", PdfQuality::High, 1080),
            ("medium", PdfQuality::Medium, 720),
            ("low", PdfQuality::Low, 480),
            ("ultra_low", PdfQuality::UltraLow, 240),
        ] {
            let parsed: ExportOptions = serde_json::from_str(&format!(
                r#"{{"includeResolved":true,"includeScreenshots":true,"pdfQuality":"{value}"}}"#
            ))
            .expect("options should parse");

            assert_eq!(parsed.pdf_quality, quality);
            assert_eq!(parsed.pdf_quality.min_side(), side);
        }

        for (value, format) in [
            ("png", PdfImageFormat::Png),
            ("jpeg", PdfImageFormat::Jpeg),
        ] {
            let parsed: ExportOptions = serde_json::from_str(&format!(
                r#"{{"includeResolved":true,"includeScreenshots":true,"pdfImageFormat":"{value}"}}"#
            ))
            .expect("options should parse");

            assert_eq!(parsed.pdf_image_format, format);
        }
    }
}
