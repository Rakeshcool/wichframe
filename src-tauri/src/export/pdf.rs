use std::borrow::Cow;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use flate2::write::ZlibEncoder;
use flate2::Compression;

use crate::error::AppError;
use crate::project::model::{Annotation, AnnotationStatus, Project};

use super::fontset::{hex_string, EmbedFont, FontSet};
use super::formats::{kind_label, seconds_of, timecode};
use super::{ExportOptions, PdfImageFormat, PdfQuality};

const PAGE_WIDTH: f64 = 595.0;
const PAGE_HEIGHT: f64 = 842.0;
const MARGIN: f64 = 48.0;
const CONTENT_WIDTH: f64 = PAGE_WIDTH - MARGIN * 2.0;
const BODY_SIZE: f64 = 9.0;
const SMALL_SIZE: f64 = 8.0;

struct Page {
    content: String,
    images: Vec<usize>,
}

struct Pdf {
    pages: Vec<Page>,
    content: String,
    images: Vec<usize>,
    y: f64,
    objects: Vec<Vec<u8>>,
    fonts: Option<FontSet>,
    quality: PdfQuality,
    image_format: PdfImageFormat,
}

pub fn render_pdf(
    project: &Project,
    options: &ExportOptions,
    annotations: &[&Annotation],
) -> Result<Vec<u8>, AppError> {
    let mut pdf = Pdf::new(options);

    pdf.cover(project, annotations, options);
    pdf.summary(project, annotations);

    if annotations.is_empty() {
        pdf.ensure(30.0);
        pdf.paragraph(MARGIN, BODY_SIZE, "No feedback entries match this export.", CONTENT_WIDTH, 12.0, false, (0.42, 0.45, 0.5));
    }

    for (index, annotation) in annotations.iter().enumerate() {
        pdf.entry(project, annotation, index + 1, options);
    }

    Ok(pdf.finish())
}

impl Pdf {
    fn new(options: &ExportOptions) -> Self {
        let objects = vec![
            b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
            Vec::new(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
                .to_vec(),
            b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>"
                .to_vec(),
        ];

        Self {
            pages: Vec::new(),
            content: String::new(),
            images: Vec::new(),
            y: PAGE_HEIGHT - MARGIN,
            objects,
            fonts: FontSet::load(),
            quality: options.pdf_quality,
            image_format: options.pdf_image_format,
        }
    }

    fn measure(&mut self, value: &str, size: f64, bold: bool) -> f64 {
        match self.fonts.as_mut() {
            Some(fonts) => fonts.measure(value, size, bold),
            None => estimate_width(value, size, bold),
        }
    }

    fn wrap(&mut self, value: &str, size: f64, max_width: f64, bold: bool) -> Vec<String> {
        let mut lines = Vec::new();
        let mut current = String::new();

        for word in value.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_string()
            } else {
                format!("{current} {word}")
            };

            if self.measure(&candidate, size, bold) > max_width && !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                current = word.to_string();
            } else {
                current = candidate;
            }
        }

        if !current.is_empty() {
            lines.push(current);
        }

        if lines.is_empty() {
            lines.push(String::new());
        }

        lines
    }

    fn cover(&mut self, project: &Project, annotations: &[&Annotation], options: &ExportOptions) {
        self.text(MARGIN, self.y, 20.0, true, "Wichframe review report", (0.06, 0.09, 0.16));
        self.y -= 26.0;
        self.text(MARGIN, self.y, 13.0, false, &project.name, (0.1, 0.13, 0.2));
        self.y -= 16.0;
        self.text(
            MARGIN,
            self.y,
            SMALL_SIZE,
            false,
            &format!(
                "Exported {} | {} feedback entries | resolved {}",
                crate::project::model::now_rfc3339(),
                annotations.len(),
                if options.include_resolved { "included" } else { "excluded" }
            ),
            (0.42, 0.45, 0.5),
        );
        self.y -= 22.0;

        self.rule();
        self.y -= 14.0;

        let media = project.media.as_ref();

        if let Some(media) = media {
            self.section_title("Video");
            self.key_value("File", &media.filename);
            self.key_value(
                "Resolution",
                &format!(
                    "{} x {}",
                    media.width.map(|value| value.to_string()).unwrap_or_else(|| "--".to_string()),
                    media.height.map(|value| value.to_string()).unwrap_or_else(|| "--".to_string())
                ),
            );
            self.key_value(
                "Frame rate",
                &media
                    .nominal_frame_rate
                    .map(|rate| format!("{}/{} ({:.3} fps)", rate.num, rate.den, rate.as_f64()))
                    .unwrap_or_else(|| "--".to_string()),
            );
            self.key_value(
                "Time base",
                &media
                    .time_base
                    .map(|rate| format!("{}/{}", rate.num, rate.den))
                    .unwrap_or_else(|| "--".to_string()),
            );
            self.key_value(
                "Variable frame rate",
                if media.is_variable_frame_rate.unwrap_or(false) { "yes" } else { "no" },
            );
            self.key_value(
                "Frames",
                &media
                    .indexed_frame_count
                    .or(media.declared_frame_count)
                    .map(|value| value.to_string())
                    .unwrap_or_else(|| "--".to_string()),
            );
            self.key_value(
                "Duration",
                &media
                    .duration_seconds
                    .map(|value| format!("{value:.3} s"))
                    .unwrap_or_else(|| "--".to_string()),
            );
            self.y -= 8.0;
        } else {
            self.text(MARGIN, self.y, BODY_SIZE, false, "No video imported into this project.", (0.42, 0.45, 0.5));
            self.y -= 20.0;
        }
    }

    fn summary(&mut self, project: &Project, annotations: &[&Annotation]) {
        self.section_title("Summary");

        let counts = [
            ("Open", AnnotationStatus::Open),
            ("In progress", AnnotationStatus::InProgress),
            ("Resolved", AnnotationStatus::Resolved),
            ("Approved", AnnotationStatus::Approved),
        ];

        let mut x = MARGIN;

        for (label, status) in counts {
            let count = project
                .annotations
                .iter()
                .filter(|annotation| annotation.status == status)
                .count();

            self.text(x, self.y, BODY_SIZE, false, &format!("{label}: {count}"), (0.1, 0.13, 0.2));
            x += 120.0;
        }

        self.y -= 14.0;
        self.text(
            MARGIN,
            self.y,
            SMALL_SIZE,
            false,
            &format!("Included in this report: {} of {}", annotations.len(), project.annotations.len()),
            (0.42, 0.45, 0.5),
        );
        self.y -= 20.0;
        self.rule();
        self.y -= 18.0;
    }

    fn entry(
        &mut self,
        project: &Project,
        annotation: &Annotation,
        index: usize,
        options: &ExportOptions,
    ) {
        let time_base = project.media.as_ref().and_then(|media| media.time_base);
        let start_seconds = seconds_of(&annotation.start_pts, time_base);
        let end_seconds = seconds_of(&annotation.end_pts, time_base);
        let last_frame = if kind_label(annotation) == "range" {
            annotation.end_frame_index - 1
        } else {
            annotation.start_frame_index
        };
        let frame_text = if kind_label(annotation) == "range" {
            format!("Frames {}-{}", annotation.start_frame_index, last_frame)
        } else {
            format!("Frame {}", annotation.start_frame_index)
        };
        let time_text = match (start_seconds, end_seconds) {
            (Some(start), Some(end)) if kind_label(annotation) == "range" => {
                format!("{} - {}", timecode(start), timecode(end))
            }
            (Some(start), _) => timecode(start),
            _ => "time unknown".to_string(),
        };
        let category = project
            .categories
            .iter()
            .find(|entry| entry.id == annotation.category_id);
        let category_name = category
            .map(|entry| entry.name.as_str())
            .unwrap_or("Uncategorised");
        let color = category
            .and_then(|entry| parse_color(&entry.color))
            .unwrap_or((0.61, 0.64, 0.69));

        let comment_lines = self
            .wrap(&annotation.comment, BODY_SIZE, CONTENT_WIDTH - 13.0, false)
            .len();
        let shot_path = annotation
            .screenshot_path
            .as_deref()
            .filter(|_| options.include_screenshots);
        let shot = shot_path.and_then(|path| load_screenshot(Path::new(path), self.quality.min_side()));
        let draw = shot.as_ref().map(|shot| shot_size(shot.width, shot.height));
        let screenshot_height = draw.map(|(_, height)| height);
        let needed = 14.0
            + 16.0
            + comment_lines as f64 * 12.0
            + screenshot_height.map(|height| height + 8.0).unwrap_or(0.0)
            + 26.0;

        if needed <= PAGE_HEIGHT - MARGIN * 2.0 {
            self.ensure(needed);
        } else {
            self.ensure(70.0);
        }

        let top = self.y;

        self.rect(MARGIN, top - 4.0, 7.0, 7.0, color);
        self.text(
            MARGIN + 13.0,
            top - 4.0,
            BODY_SIZE,
            true,
            &format!("{index}. {category_name}"),
            (0.1, 0.13, 0.2),
        );
        let status_width = self.measure(status_label(annotation), SMALL_SIZE, true);
        self.text(
            PAGE_WIDTH - MARGIN - status_width,
            top - 4.0,
            SMALL_SIZE,
            true,
            status_label(annotation),
            color,
        );
        self.y -= 14.0;
        self.text(
            MARGIN + 13.0,
            self.y,
            SMALL_SIZE,
            false,
            &format!("{frame_text} | {time_text} | pts {} - {}", annotation.start_pts, annotation.end_pts),
            (0.42, 0.45, 0.5),
        );
        self.y -= 16.0;
        self.y = self.paragraph(
            MARGIN + 13.0,
            BODY_SIZE,
            &annotation.comment,
            CONTENT_WIDTH - 13.0,
            12.0,
            false,
            (0.12, 0.15, 0.21),
        );

        if shot_path.is_some() {
            let frame = annotation
                .screenshot_frame_index
                .map(|value| format!("frame {value}"))
                .unwrap_or_else(|| "captured frame".to_string());
            let label = format!("Screenshot ({frame})");

            match (shot, draw) {
                (Some(shot), Some((draw_width, draw_height))) => {
                    self.screenshot(&shot, draw_width, draw_height, &label)
                }
                _ => self.missing_screenshot(&label),
            }
        }

        self.y -= 10.0;
        self.rule();
        self.y -= 16.0;
    }

    fn missing_screenshot(&mut self, label: &str) {
        self.ensure(16.0);
        self.text(
            MARGIN + 13.0,
            self.y,
            SMALL_SIZE,
            false,
            &format!("{label} unavailable"),
            (0.42, 0.45, 0.5),
        );
        self.y -= 12.0;
    }

    fn screenshot(&mut self, shot: &Shot, draw_width: f64, draw_height: f64, label: &str) {
        let left = MARGIN + 13.0;

        if draw_width <= 0.0 || draw_height <= 0.0 {
            return;
        }

        let gap = 8.0;

        self.ensure(draw_height + gap + 10.0);

        let index = self.embed_image(shot);
        self.y -= gap;

        let top = self.y;

        self.content.push_str(&format!(
            "q {:.2} 0 0 {:.2} {:.2} {:.2} cm /Im{} Do Q\n",
            draw_width,
            draw_height,
            left,
            top - draw_height,
            index
        ));
        self.text(
            left + draw_width + 10.0,
            top - 10.0,
            SMALL_SIZE,
            false,
            label,
            (0.42, 0.45, 0.5),
        );
        self.y = top - draw_height;
    }

    fn section_title(&mut self, title: &str) {
        self.ensure(24.0);
        self.text(MARGIN, self.y, 10.0, true, title, (0.1, 0.13, 0.2));
        self.y -= 16.0;
    }

    fn key_value(&mut self, label: &str, value: &str) {
        self.ensure(14.0);
        self.text(MARGIN, self.y, SMALL_SIZE, true, &format!("{label}:"), (0.42, 0.45, 0.5));
        self.text(MARGIN + 110.0, self.y, SMALL_SIZE, false, value, (0.1, 0.13, 0.2));
        self.y -= 13.0;
    }

    fn rule(&mut self) {
        self.ensure(2.0);
        self.content.push_str(&format!(
            "0.84 0.86 0.9 RG 0.6 w {:.2} {:.2} m {:.2} {:.2} l S\n",
            MARGIN,
            self.y,
            PAGE_WIDTH - MARGIN,
            self.y
        ));
    }

    fn ensure(&mut self, height: f64) {
        if self.y - height < MARGIN {
            self.finish_page();
        }
    }

    fn finish_page(&mut self) {
        self.pages.push(Page {
            content: std::mem::take(&mut self.content),
            images: std::mem::take(&mut self.images),
        });
        self.y = PAGE_HEIGHT - MARGIN;
    }

    fn text(&mut self, x: f64, y: f64, size: f64, bold: bool, value: &str, color: (f64, f64, f64)) {
        let mut runs: Vec<(String, String, f64)> = Vec::new();

        match self.fonts.as_mut() {
            Some(fonts) => {
                for (index, glyphs, width) in fonts.encode_runs(value, bold, size) {
                    runs.push((
                        format!("/F{}", index + 1),
                        format!("<{}>", hex_string(&glyphs)),
                        width,
                    ));
                }
            }
            None => runs.push((
                if bold { "/F2".to_string() } else { "/F1".to_string() },
                format!("({})", escape_text(value)),
                estimate_width(value, size, bold),
            )),
        }

        let mut cursor = x;

        for (font, payload, width) in runs {
            self.content.push_str(&format!(
                "{:.3} {:.3} {:.3} rg BT {font} {size:.2} Tf {cursor:.2} {y:.2} Td {payload} Tj ET 0 0 0 rg\n",
                color.0, color.1, color.2
            ));
            cursor += width;
        }
    }

    fn rect(&mut self, x: f64, y: f64, width: f64, height: f64, color: (f64, f64, f64)) {
        self.content.push_str(&format!(
            "{:.3} {:.3} {:.3} rg {x:.2} {y:.2} {width:.2} {height:.2} re f 0 0 0 rg\n",
            color.0,
            color.1,
            color.2
        ));
    }

    #[allow(clippy::too_many_arguments)]
    fn paragraph(
        &mut self,
        x: f64,
        size: f64,
        value: &str,
        max_width: f64,
        leading: f64,
        bold: bool,
        color: (f64, f64, f64),
    ) -> f64 {
        let mut y = self.y;
        let lines = self.wrap(value, size, max_width, bold);

        for line in lines {
            if y - leading < MARGIN {
                self.finish_page();
                y = self.y;
            }

            self.text(x, y, size, bold, &line, color);
            y -= leading;
        }

        y
    }

    fn embed_font(&mut self, font: &EmbedFont, object_id: usize) {
        let subset = font.subset();
        let (font_data, cid_map) = match subset {
            Some(subset) => (Cow::Owned(subset.data), Some(subset.cid_to_gid)),
            None => (Cow::Borrowed(font.data()), None),
        };
        let descendant_id = self.objects.len() + 1;
        let descriptor_id = descendant_id + 1;
        let file_id = descendant_id + 2;
        let tounicode_id = descendant_id + 3;
        let cid_map_id = descendant_id + 4;
        let base = format!("{}Embedded", font.name());
        let bbox = font.bbox();
        let cid_map_reference = if cid_map.is_some() {
            format!("{cid_map_id} 0 R")
        } else {
            "/Identity".to_string()
        };

        self.objects[object_id - 1] = format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{base} /Encoding /Identity-H /DescendantFonts [{descendant_id} 0 R] /ToUnicode {tounicode_id} 0 R >>"
        )
        .into_bytes();

        self.objects.push(
            format!(
                "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{base} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor_id} 0 R /W [{}] /CIDToGIDMap {cid_map_reference} >>",
                font.width_array()
            )
            .into_bytes(),
        );

        self.objects.push(
            format!(
                "<< /Type /FontDescriptor /FontName /{base} /Flags 4 /FontBBox [{:.0} {:.0} {:.0} {:.0}] /ItalicAngle 0 /Ascent {:.0} /Descent {:.0} /CapHeight {:.0} /StemV 80 /FontFile2 {file_id} 0 R >>",
                bbox[0], bbox[1], bbox[2], bbox[3], font.ascent(), font.descent(), font.ascent()
            )
            .into_bytes(),
        );

        let compressed = deflate(&font_data);
        let mut file_body = format!(
            "<< /Length {} /Length1 {} /Filter /FlateDecode >>\nstream\n",
            compressed.len(),
            font_data.len()
        )
        .into_bytes();
        file_body.extend_from_slice(&compressed);
        file_body.extend_from_slice(b"\nendstream");
        self.objects.push(file_body);

        let cmap = font.to_unicode();
        let mut cmap_body = format!("<< /Length {} >>\nstream\n", cmap.len()).into_bytes();
        cmap_body.extend_from_slice(cmap.as_bytes());
        cmap_body.extend_from_slice(b"\nendstream");
        self.objects.push(cmap_body);

        if let Some(mapping) = cid_map {
            let packed = deflate(&mapping);
            let mut body = format!(
                "<< /Length {} /Filter /FlateDecode >>\nstream\n",
                packed.len()
            )
            .into_bytes();
            body.extend_from_slice(&packed);
            body.extend_from_slice(b"\nendstream");
            self.objects.push(body);
        }
    }

    fn embed_image(&mut self, shot: &Shot) -> usize {
        let jpeg = match self.image_format {
            PdfImageFormat::Jpeg => encode_jpeg(shot, self.quality.jpeg_quality()),
            PdfImageFormat::Png => None,
        };
        let (filter, payload) = match jpeg {
            Some(data) => ("DCTDecode", data),
            None => ("FlateDecode", deflate(&shot.pixels)),
        };
        let id = self.objects.len() + 1;
        let mut body = format!(
            "<< /Type /XObject /Subtype /Image /Width {} /Height {} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /{filter} /Length {} >>\nstream\n",
            shot.width,
            shot.height,
            payload.len()
        )
        .into_bytes();
        body.extend_from_slice(&payload);
        body.extend_from_slice(b"\nendstream");

        self.objects.push(body);
        self.images.push(id);

        self.images.len() - 1
    }

    fn finish(mut self) -> Vec<u8> {
        if !self.content.trim().is_empty() {
            self.finish_page();
        }

        let mut font_entries: Vec<(usize, usize)> = Vec::new();

        if let Some(fonts) = self.fonts.take() {
            for (index, font) in fonts.fonts.iter().enumerate() {
                if !fonts.is_primary(index) && !font.is_used() {
                    continue;
                }

                let object_id = if index < 2 {
                    3 + index
                } else {
                    self.objects.push(Vec::new());
                    self.objects.len()
                };

                self.embed_font(font, object_id);
                font_entries.push((index + 1, object_id));
            }
        }

        let font_dict = if font_entries.is_empty() {
            "/F1 3 0 R /F2 4 0 R".to_string()
        } else {
            font_entries
                .iter()
                .map(|(number, id)| format!("/F{number} {id} 0 R"))
                .collect::<Vec<_>>()
                .join(" ")
        };

        let mut kids = Vec::new();

        for page in std::mem::take(&mut self.pages) {
            let content_id = self.objects.len() + 1;
            let mut content_body = format!("<< /Length {} >>\nstream\n", page.content.len()).into_bytes();
            content_body.extend_from_slice(page.content.as_bytes());
            content_body.extend_from_slice(b"\nendstream");
            self.objects.push(content_body);

            let mut xobjects = String::new();

            for (index, object) in page.images.iter().enumerate() {
                xobjects.push_str(&format!("/Im{index} {object} 0 R "));
            }

            let page_id = self.objects.len() + 1;
            let resources = if xobjects.is_empty() {
                format!("<< /Font << {font_dict} >> >>")
            } else {
                format!("<< /Font << {font_dict} >> /XObject << {xobjects}>> >>")
            };
            self.objects.push(
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] /Resources {resources} /Contents {content_id} 0 R >>"
                )
                .into_bytes(),
            );

            kids.push(format!("{page_id} 0 R"));
        }

        self.objects[1] = format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            kids.len()
        )
        .into_bytes();

        assemble(self.objects)
    }
}

fn assemble(objects: Vec<Vec<u8>>) -> Vec<u8> {
    let mut output = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());

    for (index, body) in objects.iter().enumerate() {
        offsets.push(output.len());
        output.extend_from_slice(format!("{} 0 obj\n", index + 1).as_bytes());
        output.extend_from_slice(body);
        output.extend_from_slice(b"\nendobj\n");
    }

    let xref_offset = output.len();
    output.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    output.extend_from_slice(b"0000000000 65535 f \n");

    for offset in offsets {
        output.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }

    output.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );

    output
}

fn shot_size(width: usize, height: usize) -> (f64, f64) {
    if width == 0 || height == 0 {
        return (0.0, 0.0);
    }

    let max_width = 180.0;
    let max_height = (PAGE_HEIGHT - MARGIN * 2.0 - 40.0).min(240.0);
    let mut draw_width = max_width;
    let mut draw_height = draw_width * height as f64 / width as f64;

    if draw_height > max_height {
        draw_height = max_height;
        draw_width = draw_height * width as f64 / height as f64;
    }

    (draw_width, draw_height)
}

struct Shot {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
}

struct Decoded {
    pixels: Vec<u8>,
    width: usize,
    height: usize,
    stride: usize,
    channels: usize,
}

fn load_screenshot(path: &Path, min_side: u32) -> Option<Shot> {
    let decoded = decode_image(path)?;
    let (target_width, target_height) = scaled_size(decoded.width, decoded.height, min_side);
    let pixels = resample(&decoded, target_width, target_height);

    Some(Shot {
        pixels,
        width: target_width,
        height: target_height,
    })
}

fn decode_image(path: &Path) -> Option<Decoded> {
    decode_png(path).or_else(|| decode_with_ffmpeg(path))
}

fn decode_png(path: &Path) -> Option<Decoded> {
    let file = std::io::BufReader::new(std::fs::File::open(path).ok()?);
    let decoder = png::Decoder::new(file);
    let mut reader = decoder.read_info().ok()?;
    let mut buffer = vec![0; reader.output_buffer_size().unwrap_or(0)];
    let info = reader.next_frame(&mut buffer).ok()?;

    if info.bit_depth != png::BitDepth::Eight {
        return None;
    }

    let channels = match info.color_type {
        png::ColorType::Rgb => 3usize,
        png::ColorType::Rgba => 4,
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Indexed => return None,
    };
    let width = info.width as usize;
    let height = info.height as usize;
    let stride = info.line_size;

    if stride < width * channels || width == 0 || height == 0 {
        return None;
    }

    Some(Decoded {
        pixels: buffer,
        width,
        height,
        stride,
        channels,
    })
}

fn decode_with_ffmpeg(path: &Path) -> Option<Decoded> {
    let output = Command::new(crate::tools::ffmpeg())
        .args(["-v", "error", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "image2pipe", "-vcodec", "ppm", "-"])
        .stdin(Stdio::null())
        .output()
        .ok()?;

    if !output.status.success() {
        return None;
    }

    let (width, height, pixels) = parse_ppm(&output.stdout)?;

    Some(Decoded {
        pixels,
        width,
        height,
        stride: width * 3,
        channels: 3,
    })
}

fn parse_ppm(bytes: &[u8]) -> Option<(usize, usize, Vec<u8>)> {
    let mut position = 0;
    let mut tokens: Vec<&str> = Vec::new();

    while tokens.len() < 4 {
        while position < bytes.len() && bytes[position].is_ascii_whitespace() {
            position += 1;
        }

        if bytes.get(position) == Some(&b'#') {
            while position < bytes.len() && bytes[position] != b'\n' {
                position += 1;
            }

            continue;
        }

        let start = position;

        while position < bytes.len() && !bytes[position].is_ascii_whitespace() {
            position += 1;
        }

        if start == position {
            return None;
        }

        tokens.push(std::str::from_utf8(&bytes[start..position]).ok()?);
    }

    if tokens[0] != "P6" {
        return None;
    }

    let width: usize = tokens[1].parse().ok()?;
    let height: usize = tokens[2].parse().ok()?;
    let maximum: usize = tokens[3].parse().ok()?;

    if width == 0 || height == 0 || maximum == 0 || maximum > 255 {
        return None;
    }

    position += 1;

    Some((
        width,
        height,
        bytes.get(position..position + width * height * 3)?.to_vec(),
    ))
}

fn resample(decoded: &Decoded, target_width: usize, target_height: usize) -> Vec<u8> {
    let buffer = &decoded.pixels;
    let width = decoded.width;
    let height = decoded.height;
    let stride = decoded.stride;
    let channels = decoded.channels;
    let mut pixels = Vec::with_capacity(target_width * target_height * 3);

    for row in 0..target_height {
        let top = row * height / target_height;
        let bottom = ((row + 1) * height)
            .div_ceil(target_height)
            .min(height)
            .max(top + 1);
        let lines = &buffer[top * stride..bottom * stride];

        for column in 0..target_width {
            let left = column * width / target_width;
            let right = ((column + 1) * width)
                .div_ceil(target_width)
                .min(width)
                .max(left + 1);
            let mut sums = [0u32; 3];
            let mut count = 0u32;

            for line in lines.chunks_exact(stride) {
                for pixel in line[left * channels..right * channels].chunks_exact(channels) {
                    let (red, green, blue) = if channels <= 2 {
                        (pixel[0], pixel[0], pixel[0])
                    } else {
                        (pixel[0], pixel[1], pixel[2])
                    };

                    sums[0] += u32::from(red);
                    sums[1] += u32::from(green);
                    sums[2] += u32::from(blue);
                    count += 1;
                }
            }

            let count = count.max(1);
            pixels.extend_from_slice(&[
                (sums[0] / count) as u8,
                (sums[1] / count) as u8,
                (sums[2] / count) as u8,
            ]);
        }
    }

    pixels
}

fn encode_jpeg(shot: &Shot, quality: u8) -> Option<Vec<u8>> {
    let mut data = Vec::new();
    let encoder = jpeg_encoder::Encoder::new(&mut data, quality);

    encoder
        .encode(
            &shot.pixels,
            u16::try_from(shot.width).ok()?,
            u16::try_from(shot.height).ok()?,
            jpeg_encoder::ColorType::Rgb,
        )
        .ok()?;

    Some(data)
}

fn deflate(pixels: &[u8]) -> Vec<u8> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());

    encoder
        .write_all(pixels)
        .and_then(|_| encoder.finish())
        .unwrap_or_default()
}

fn scaled_size(width: usize, height: usize, min_side: u32) -> (usize, usize) {
    let shortest = width.min(height);

    if shortest <= min_side as usize {
        return (width, height);
    }

    let scale = min_side as f64 / shortest as f64;

    (
        ((width as f64 * scale).round() as usize).max(1),
        ((height as f64 * scale).round() as usize).max(1),
    )
}

fn estimate_width(value: &str, size: f64, bold: bool) -> f64 {
    let factor = if bold { 0.56 } else { 0.5 };

    value.chars().count() as f64 * size * factor
}

fn escape_text(value: &str) -> String {
    let mut output = String::with_capacity(value.len());

    for character in value.chars() {
        let mapped = match character {
            '(' => "\\(".to_string(),
            ')' => "\\)".to_string(),
            '\\' => "\\\\".to_string(),
            '\u{2018}' | '\u{2019}' => "'".to_string(),
            '\u{201C}' | '\u{201D}' => "\"".to_string(),
            '\u{2013}' | '\u{2014}' | '\u{00B7}' | '\u{2022}' => "-".to_string(),
            '\u{2026}' => "...".to_string(),
            _ => {
                if character.is_ascii() {
                    character.to_string()
                } else {
                    "?".to_string()
                }
            }
        };

        output.push_str(&mapped);
    }

    output
}

fn parse_color(value: &str) -> Option<(f64, f64, f64)> {
    let hex = value.trim().trim_start_matches('#');

    if hex.len() != 6 {
        return None;
    }

    let red = u8::from_str_radix(&hex[0..2], 16).ok()? as f64 / 255.0;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()? as f64 / 255.0;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()? as f64 / 255.0;

    Some((red, green, blue))
}

fn status_label(annotation: &Annotation) -> &'static str {
    match annotation.status {
        AnnotationStatus::Open => "Open",
        AnnotationStatus::InProgress => "In progress",
        AnnotationStatus::Resolved => "Resolved",
        AnnotationStatus::Approved => "Approved",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::export::ExportOptions;
    use crate::project::model::{
        AnnotationKind, now_rfc3339, default_categories, IndexingStatus, MediaAsset, Rational,
    };

    fn sample_project() -> Project {
        let mut project = Project::new("Report".to_string());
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
            indexing_status: IndexingStatus::FullyIndexed,
            rotation_degrees: 0,
            has_audio: false,
            audio_codec: None,
            warnings: Vec::new(),
        });
        project.annotations = vec![Annotation {
            id: "a1".to_string(),
            project_id: project.id.clone(),
            media_id: "media".to_string(),
            kind: AnnotationKind::Range,
            start_frame_index: 40,
            end_frame_index: 47,
            start_pts: "10240".to_string(),
            end_pts: "12032".to_string(),
            category_id: "timing-pacing".to_string(),
            comment: "Pace drops here, lift the cut two frames earlier.".to_string(),
            status: AnnotationStatus::InProgress,
            priority: None,
            screenshot_path: None,
            screenshot_frame_index: None,
            created_at: now_rfc3339(),
            updated_at: now_rfc3339(),
        }];

        project
    }

    #[test]
    fn pdf_is_well_formed_and_mentions_the_feedback() {
        let project = sample_project();
        let options = ExportOptions::default();
        let annotations = crate::export::selected_annotations(&project, &options);
        let bytes = render_pdf(&project, &options, &annotations).expect("pdf should render");
        let text = String::from_utf8_lossy(&bytes);
        let decoded = extracted_text(&bytes);

        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.trim_end().ends_with("%%EOF"));
        assert!(decoded.contains("Wichframe review report"));
        assert!(decoded.contains("Frames 40-46"));
        assert!(decoded.contains("00:00:00.667"));
        assert!(decoded.contains("Timing / Pacing"));
        assert!(decoded.contains("Pace drops here"));
        assert!(text.contains("/Type /Page"));

        let marker = b"startxref\n";
        let start = bytes
            .windows(marker.len())
            .rposition(|window| window == marker)
            .expect("startxref should exist")
            + marker.len();
        let end = bytes[start..]
            .iter()
            .position(|byte| *byte == b'\n')
            .map(|offset| start + offset)
            .expect("offset line should end");
        let offset: usize = String::from_utf8_lossy(&bytes[start..end])
            .trim()
            .parse()
            .expect("offset should parse");

        assert_eq!(&bytes[offset..offset + 4], b"xref");
    }

    #[test]
    fn reports_without_non_latin_text_embed_only_the_primary_fonts() {
        let project = sample_project();
        let options = ExportOptions::default();
        let annotations = crate::export::selected_annotations(&project, &options);
        let bytes = render_pdf(&project, &options, &annotations).expect("pdf should render");
        let text = String::from_utf8_lossy(&bytes);

        assert_eq!(text.matches("/Subtype /Type0").count(), 2);
        assert_eq!(text.matches("/FontFile2").count(), 2);
    }

    #[test]
    fn pdf_keeps_non_latin_text() {
        if super::super::fontset::FontSet::load().is_none() {
            return;
        }

        let mut project = sample_project();
        project.name = "Rückblick — 日本語".to_string();
        project.annotations[0].comment =
            "Pause à la fin, 日本語の字幕も確認してください.".to_string();
        let options = ExportOptions::default();
        let annotations = crate::export::selected_annotations(&project, &options);
        let bytes = render_pdf(&project, &options, &annotations).expect("pdf should render");
        let decoded = extracted_text(&bytes);
        let text = String::from_utf8_lossy(&bytes);

        assert!(text.contains("/Identity-H"));
        assert!(decoded.contains("Rückblick"));
        assert!(decoded.contains("日本語"));
        assert!(decoded.contains("Pause à la fin"));
        assert!(!decoded.contains("?????"));
    }

    fn write_png(path: &Path, width: u32, height: u32) {
        let file = std::fs::File::create(path).expect("png should be created");
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header should write");
        let data = vec![180u8; (width * height * 3) as usize];
        writer.write_image_data(&data).expect("png data should write");
    }

    #[test]
    fn text_never_covers_the_screenshot() {
        let dir = std::env::temp_dir().join(format!("wichframe-pdf-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir should exist");
        let shot = dir.join("frame.png");
        write_png(&shot, 108, 192);

        let mut project = sample_project();
        let options = ExportOptions::default();
        project.annotations[0].screenshot_path = Some(shot.to_string_lossy().to_string());
        project.annotations[0].screenshot_frame_index = Some(41);

        let mut second = project.annotations[0].clone();
        second.id = "a2".to_string();
        second.kind = AnnotationKind::Point;
        second.start_frame_index = 90;
        second.end_frame_index = 90;
        second.comment = "Second note".to_string();
        second.screenshot_path = None;
        second.screenshot_frame_index = None;
        project.annotations.push(second);

        let mut pdf = Pdf::new(&ExportOptions::default());
        pdf.entry(&project, &project.annotations[0], 1, &options);
        pdf.entry(&project, &project.annotations[1], 2, &options);

        let content = pdf.content.clone();
        let mut image = None;

        for line in content.lines() {
            if line.contains("/Im0 Do Q") {
                let tokens = line.split_whitespace().collect::<Vec<_>>();
                image = Some((
                    tokens[5].parse::<f64>().expect("image x"),
                    tokens[6].parse::<f64>().expect("image y"),
                    tokens[1].parse::<f64>().expect("image width"),
                    tokens[4].parse::<f64>().expect("image height"),
                ));
            }
        }

        let (image_x, image_y, image_width, image_height) =
            image.expect("screenshot should be drawn");

        assert!(image_height > 100.0);

        let mut overlapped = Vec::new();

        for line in content.lines() {
            if !line.contains(" Td ") {
                continue;
            }

            let tokens = line.split_whitespace().collect::<Vec<_>>();
            let Some(td) = tokens.iter().position(|token| *token == "Td") else {
                continue;
            };

            if td < 2 {
                continue;
            }

            let x = tokens[td - 2].parse::<f64>().expect("text x");
            let y = tokens[td - 1].parse::<f64>().expect("text y");

            if y > image_y + 1.0 && y < image_y + image_height - 1.0 && x < image_x + image_width {
                overlapped.push((x, y));
            }
        }

        assert!(
            overlapped.is_empty(),
            "text drawn over the screenshot: {overlapped:?}"
        );

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pdf_quality_caps_the_stored_pixels_to_the_short_side() {
        let dir = std::env::temp_dir().join(format!("wichframe-pdf-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir should exist");
        let landscape = dir.join("wide.png");
        write_png(&landscape, 480, 320);
        let portrait = dir.join("tall.png");
        write_png(&portrait, 1080, 1920);

        for (path, quality, expected) in [
            (&landscape, PdfQuality::High, (480, 320)),
            (&landscape, PdfQuality::Medium, (480, 320)),
            (&landscape, PdfQuality::Low, (480, 320)),
            (&landscape, PdfQuality::UltraLow, (360, 240)),
            (&portrait, PdfQuality::High, (1080, 1920)),
            (&portrait, PdfQuality::Medium, (720, 1280)),
            (&portrait, PdfQuality::Low, (480, 853)),
            (&portrait, PdfQuality::UltraLow, (240, 427)),
        ] {
            let shot = load_screenshot(path, quality.min_side()).expect("png should decode");

            assert_eq!((shot.width, shot.height), expected, "{quality:?}");
        }

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ppm_headers_are_parsed_with_comments() {
        let mut data = b"P6\n# generated by ffmpeg\n2 1\n255\n".to_vec();
        data.extend_from_slice(&[1, 2, 3, 4, 5, 6]);

        assert_eq!(parse_ppm(&data), Some((2, 1, vec![1, 2, 3, 4, 5, 6])));
        assert_eq!(parse_ppm(b"P5\n1 1\n255\n\0"), None);
        assert_eq!(parse_ppm(b"P6\n2 1\n255\n\x01"), None);
    }

    #[test]
    fn jpeg_and_webp_screenshot_files_are_decoded() {
        if Command::new(crate::tools::ffmpeg())
            .arg("-version")
            .output()
            .is_err()
        {
            return;
        }

        let dir = std::env::temp_dir().join(format!("wichframe-pdf-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir should exist");
        let source = dir.join("frame.png");
        write_png(&source, 96, 64);

        for extension in ["jpg", "webp"] {
            let target = dir.join(format!("frame.{extension}"));
            let status = Command::new(crate::tools::ffmpeg())
                .args(["-v", "error", "-y", "-i"])
                .arg(&source)
                .arg(&target)
                .status()
                .expect("ffmpeg should run");

            if !status.success() {
                continue;
            }

            let shot = load_screenshot(&target, 240).expect("screenshot should decode");

            assert_eq!((shot.width, shot.height), (96, 64), "{extension}");
        }

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn jpeg_image_format_embeds_dct_streams() {
        let dir = std::env::temp_dir().join(format!("wichframe-pdf-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir should exist");
        let shot = dir.join("frame.png");
        write_png(&shot, 108, 192);

        let mut project = sample_project();
        project.annotations[0].screenshot_path = Some(shot.to_string_lossy().to_string());
        project.annotations[0].screenshot_frame_index = Some(41);

        let options = ExportOptions {
            pdf_image_format: PdfImageFormat::Jpeg,
            ..ExportOptions::default()
        };
        let annotations = crate::export::selected_annotations(&project, &options);
        let bytes = render_pdf(&project, &options, &annotations).expect("pdf should render");
        let text = String::from_utf8_lossy(&bytes);

        assert!(text.contains("/Filter /DCTDecode"));
        assert!(bytes.windows(2).any(|window| window == [0xFF, 0xD8]));

        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn an_entry_with_a_screenshot_moves_to_a_new_page_instead_of_splitting() {
        let dir = std::env::temp_dir().join(format!("wichframe-pdf-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("temp dir should exist");
        let shot = dir.join("frame.png");
        write_png(&shot, 108, 192);

        let mut project = sample_project();
        project.annotations[0].screenshot_path = Some(shot.to_string_lossy().to_string());
        project.annotations[0].screenshot_frame_index = Some(41);

        let mut pdf = Pdf::new(&ExportOptions::default());
        pdf.y = MARGIN + 60.0;
        pdf.entry(&project, &project.annotations[0], 1, &ExportOptions::default());

        assert_eq!(pdf.pages.len(), 1);
        assert!(!pdf.pages[0].content.contains("Do Q"));
        assert!(pdf.content.contains("Do Q"));
        assert!(pdf.content.contains("Td"));

        std::fs::remove_dir_all(&dir).ok();
    }

    fn extracted_text(bytes: &[u8]) -> String {
        use std::collections::HashMap;

        let text = String::from_utf8_lossy(bytes).to_string();
        let tokens = text.split_whitespace().collect::<Vec<_>>();
        let mut glyphs: HashMap<u16, char> = HashMap::new();

        for pair in tokens.windows(2) {
            let (left, right) = (pair[0], pair[1]);

            if left.len() < 6 || right.len() < 6 {
                continue;
            }

            if left.starts_with('<') && left.ends_with('>') && right.starts_with('<') && right.ends_with('>') {
                let glyph = u16::from_str_radix(&left[1..5], 16).ok();
                let unit = u16::from_str_radix(&right[1..5], 16).ok();

                if let (Some(glyph), Some(unit)) = (glyph, unit) {
                    if let Some(character) = char::from_u32(unit as u32) {
                        glyphs.insert(glyph, character);
                    }
                }
            }
        }

        let mut output = String::new();

        for (index, token) in tokens.iter().enumerate() {
            let next = tokens.get(index + 1).copied();

            if next != Some("Tj") || token.len() < 6 || !token.starts_with('<') || !token.ends_with('>') {
                continue;
            }

            let hex = &token[1..token.len() - 1];

            if hex.len() % 4 != 0 {
                continue;
            }

            for chunk in hex.as_bytes().chunks(4) {
                let code = std::str::from_utf8(chunk).ok();

                if let Some(glyph) = code.and_then(|value| u16::from_str_radix(value, 16).ok()) {
                    output.push(*glyphs.get(&glyph).unwrap_or(&'?'));
                }
            }

            output.push(' ');
        }

        output
    }
}
