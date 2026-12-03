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
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportOptions {
    #[serde(default = "enabled")]
    pub include_resolved: bool,
    #[serde(default = "enabled")]
    pub include_screenshots: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            include_resolved: true,
            include_screenshots: true,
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
    };

    Ok(ExportOutput {
        bytes,
        annotation_count: annotations.len(),
    })
}
