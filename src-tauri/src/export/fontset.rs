use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, OnceLock};

use subsetter::GlyphRemapper;
use ttf_parser::Face;

const REGULAR: usize = 0;
const BOLD: usize = 1;

const REGULAR_CANDIDATES: [&str; 8] = [
    "C:/Windows/Fonts/segoeui.ttf",
    "C:/Windows/Fonts/arial.ttf",
    "C:/Windows/Fonts/tahoma.ttf",
    "C:/Windows/Fonts/verdana.ttf",
    "/System/Library/Fonts/Supplemental/Arial.ttf",
    "/System/Library/Fonts/Supplemental/Verdana.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/TTF/DejaVuSans.ttf",
];

const BOLD_CANDIDATES: [&str; 8] = [
    "C:/Windows/Fonts/segoeuib.ttf",
    "C:/Windows/Fonts/arialbd.ttf",
    "C:/Windows/Fonts/tahomabd.ttf",
    "C:/Windows/Fonts/verdanab.ttf",
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
    "/System/Library/Fonts/Supplemental/Verdana Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
];

const FALLBACK_CANDIDATES: [&str; 8] = [
    "C:/Windows/Fonts/msyh.ttc",
    "C:/Windows/Fonts/meiryo.ttc",
    "C:/Windows/Fonts/YuGothR.ttc",
    "C:/Windows/Fonts/msgothic.ttc",
    "C:/Windows/Fonts/simsun.ttc",
    "/System/Library/Fonts/PingFang.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
];

#[derive(Clone)]
struct FontTemplate {
    data: Arc<Vec<u8>>,
    name: String,
    units_per_em: f64,
    ascent: f64,
    descent: f64,
    bbox: [f64; 4],
}

static REGULAR_FONT: OnceLock<Option<FontTemplate>> = OnceLock::new();
static BOLD_FONT: OnceLock<Option<FontTemplate>> = OnceLock::new();
static FALLBACK_FONTS: [OnceLock<Option<Arc<FontTemplate>>>; FALLBACK_CANDIDATES.len()] =
    [const { OnceLock::new() }; FALLBACK_CANDIDATES.len()];

fn regular_font() -> Option<&'static FontTemplate> {
    REGULAR_FONT
        .get_or_init(|| load_first(&REGULAR_CANDIDATES))
        .as_ref()
}

fn bold_font() -> Option<&'static FontTemplate> {
    BOLD_FONT
        .get_or_init(|| load_first(&BOLD_CANDIDATES).or_else(|| regular_font().cloned()))
        .as_ref()
}

fn load_first(candidates: &[&'static str]) -> Option<FontTemplate> {
    candidates
        .iter()
        .find_map(|candidate| FontTemplate::from_path(Path::new(candidate)))
}

fn fallback_font(index: usize) -> Option<Arc<FontTemplate>> {
    FALLBACK_FONTS[index]
        .get_or_init(|| {
            FontTemplate::from_path(Path::new(FALLBACK_CANDIDATES[index])).map(Arc::new)
        })
        .clone()
}

impl FontTemplate {
    fn from_path(path: &Path) -> Option<Self> {
        if !path.is_file() {
            return None;
        }

        let data = Arc::new(std::fs::read(path).ok()?);
        let face = Face::parse(&data, 0).ok()?;
        let units_per_em = face.units_per_em() as f64;

        if units_per_em <= 0.0 {
            return None;
        }

        let bbox = face.global_bounding_box();
        let scale = 1000.0 / units_per_em;
        let ascent = face.ascender() as f64 * scale;
        let descent = face.descender() as f64 * scale;
        let name = path
            .file_stem()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| "Embedded".to_string());

        drop(face);

        Some(Self {
            data,
            name: sane_name(&name),
            units_per_em,
            ascent,
            descent,
            bbox: [
                bbox.x_min as f64 * scale,
                bbox.y_min as f64 * scale,
                bbox.x_max as f64 * scale,
                bbox.y_max as f64 * scale,
            ],
        })
    }
}

pub struct SubsetFont {
    pub data: Vec<u8>,
    pub cid_to_gid: Vec<u8>,
}

#[derive(Clone, Copy)]
struct UsedGlyph {
    character: char,
    width: u32,
}

#[derive(Clone)]
pub struct EmbedFont {
    template: FontTemplate,
    glyphs: BTreeMap<u16, UsedGlyph>,
    lookups: HashMap<char, Option<(u16, u32)>>,
}

pub struct FontSet {
    pub fonts: Vec<EmbedFont>,
    next_fallback: usize,
}

impl FontSet {
    pub fn load() -> Option<Self> {
        Some(Self {
            fonts: vec![
                EmbedFont::from_template(regular_font()?.clone()),
                EmbedFont::from_template(bold_font()?.clone()),
            ],
            next_fallback: 0,
        })
    }

    pub fn is_primary(&self, index: usize) -> bool {
        index <= BOLD
    }

    fn order(&self, bold: bool) -> Vec<usize> {
        let mut order = Vec::with_capacity(self.fonts.len());

        if bold {
            order.push(BOLD);
        }

        order.push(REGULAR);

        for index in BOLD + 1..self.fonts.len() {
            order.push(index);
        }

        order
    }

    fn load_next_fallback(&mut self) -> bool {
        while self.next_fallback < FALLBACK_CANDIDATES.len() {
            let index = self.next_fallback;
            self.next_fallback += 1;

            let Some(template) = fallback_font(index) else {
                continue;
            };

            if self.fonts.iter().any(|font| font.name() == template.name) {
                continue;
            }

            self.fonts
                .push(EmbedFont::from_template(FontTemplate::clone(&template)));

            return true;
        }

        false
    }

    pub fn encode_runs(
        &mut self,
        value: &str,
        bold: bool,
        size: f64,
    ) -> Vec<(usize, Vec<u16>, f64)> {
        let mut order = self.order(bold);
        let mut runs: Vec<(usize, Vec<u16>, f64)> = Vec::new();

        for character in value.chars() {
            let mut found = pick_glyph(&mut self.fonts, &order, character);

            while found.is_none() && self.load_next_fallback() {
                order.push(self.fonts.len() - 1);
                found = pick_glyph(&mut self.fonts, &order, character);
            }

            let (index, glyph) = found
                .unwrap_or_else(|| (REGULAR, self.fonts[REGULAR].notdef(character)));
            let width = self.fonts[index].width_of(glyph);

            match runs.last_mut() {
                Some((run_font, glyphs, run_width)) if *run_font == index => {
                    glyphs.push(glyph);
                    *run_width += width;
                }
                _ => runs.push((index, vec![glyph], width)),
            }
        }

        runs.into_iter()
            .map(|(index, glyphs, width)| (index, glyphs, width * size / 1000.0))
            .collect()
    }

    pub fn measure(&mut self, value: &str, size: f64, bold: bool) -> f64 {
        self.encode_runs(value, bold, size)
            .iter()
            .map(|(_, _, width)| *width)
            .sum()
    }
}

fn pick_glyph(fonts: &mut [EmbedFont], order: &[usize], character: char) -> Option<(usize, u16)> {
    order
        .iter()
        .find_map(|index| fonts[*index].glyph(character).map(|glyph| (*index, glyph)))
}

impl EmbedFont {
    fn from_template(template: FontTemplate) -> Self {
        Self {
            template,
            glyphs: BTreeMap::new(),
            lookups: HashMap::new(),
        }
    }

    pub fn name(&self) -> &str {
        &self.template.name
    }

    pub fn is_used(&self) -> bool {
        self.glyphs.keys().any(|glyph| *glyph != 0)
    }

    fn glyph(&mut self, character: char) -> Option<u16> {
        let entry = match self.lookups.get(&character) {
            Some(entry) => *entry,
            None => {
                let entry = lookup_glyph(&self.template, character);
                self.lookups.insert(character, entry);
                entry
            }
        };

        entry.map(|(glyph, width)| {
            self.glyphs.insert(glyph, UsedGlyph { character, width });

            glyph
        })
    }

    fn notdef(&mut self, character: char) -> u16 {
        self.glyphs.insert(
            0,
            UsedGlyph {
                character,
                width: 0,
            },
        );

        0
    }

    fn width_of(&self, glyph: u16) -> f64 {
        self.glyphs
            .get(&glyph)
            .map(|used| used.width as f64)
            .unwrap_or(0.0)
    }

    pub fn subset(&self) -> Option<SubsetFont> {
        let mut glyphs = self.glyphs.keys().copied().collect::<Vec<_>>();

        if !glyphs.contains(&0) {
            glyphs.push(0);
            glyphs.sort_unstable();
        }

        let remapper = GlyphRemapper::new_from_glyphs_sorted(&glyphs);
        let data = subsetter::subset(&self.template.data, 0, &remapper).ok()?;
        let largest = glyphs.iter().copied().max().unwrap_or(0) as usize;
        let mut cid_to_gid = vec![0u8; (largest + 1) * 2];

        for cid in glyphs {
            if let Some(glyph) = remapper.get(cid) {
                let offset = cid as usize * 2;
                cid_to_gid[offset] = (glyph >> 8) as u8;
                cid_to_gid[offset + 1] = (glyph & 0xff) as u8;
            }
        }

        Some(SubsetFont { data, cid_to_gid })
    }

    pub fn width_array(&self) -> String {
        self.glyphs
            .iter()
            .map(|(glyph, used)| format!("{glyph} [{}]", used.width))
            .collect::<Vec<_>>()
            .join(" ")
    }

    pub fn to_unicode(&self) -> String {
        let mappings = self
            .glyphs
            .iter()
            .map(|(glyph, used)| {
                let target = used
                    .character
                    .to_string()
                    .encode_utf16()
                    .map(|unit| format!("{unit:04X}"))
                    .collect::<String>();

                format!("<{glyph:04X}> <{target}>")
            })
            .collect::<Vec<_>>();

        let mut output = String::from(
            "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
             /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
             /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
             1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
        );

        for chunk in mappings.chunks(100) {
            output.push_str(&format!("{} beginbfchar\n", chunk.len()));
            output.push_str(&chunk.join("\n"));
            output.push_str("\nendbfchar\n");
        }

        output.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");

        output
    }

    pub fn ascent(&self) -> f64 {
        self.template.ascent
    }

    pub fn descent(&self) -> f64 {
        self.template.descent
    }

    pub fn bbox(&self) -> [f64; 4] {
        self.template.bbox
    }

    pub fn data(&self) -> &[u8] {
        &self.template.data
    }
}

pub fn hex_string(glyphs: &[u16]) -> String {
    glyphs
        .iter()
        .map(|glyph| format!("{glyph:04X}"))
        .collect()
}

fn lookup_glyph(template: &FontTemplate, character: char) -> Option<(u16, u32)> {
    let face = Face::parse(&template.data, 0).ok()?;
    let glyph = face.glyph_index(character)?.0;
    let scale = 1000.0 / template.units_per_em;
    let advance = face
        .glyph_hor_advance(ttf_parser::GlyphId(glyph))
        .map(|value| value as f64 * scale)
        .unwrap_or(0.0);

    Some((glyph, advance.round() as u32))
}

fn sane_name(value: &str) -> String {
    let cleaned = value
        .chars()
        .filter(|character| character.is_ascii_alphanumeric())
        .collect::<String>();

    if cleaned.is_empty() {
        "EmbeddedFont".to_string()
    } else {
        cleaned
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_fonts_cover_non_latin_text_when_available() {
        let Some(mut fonts) = FontSet::load() else {
            return;
        };
        let text = "Pause à la fin - 日本語";
        let runs = fonts.encode_runs(text, false, 10.0);
        let glyph_count: usize = runs.iter().map(|(_, glyphs, _)| glyphs.len()).sum();
        let first_glyphs = &runs[0].1;

        assert_eq!(glyph_count, text.chars().count());
        assert!(first_glyphs.iter().all(|glyph| *glyph != 0));
        assert!(fonts.measure(text, 10.0, false) > 0.0);
        assert!(runs
            .iter()
            .any(|(index, _, _)| fonts.fonts[*index].to_unicode().contains("<65E5>")));
    }

    #[test]
    fn fallback_fonts_load_only_when_a_glyph_needs_them() {
        let Some(mut fonts) = FontSet::load() else {
            return;
        };

        fonts.encode_runs("Plain latin text", false, 10.0);
        assert_eq!(fonts.fonts.len(), 2);

        fonts.encode_runs("日本語", false, 10.0);
        assert!(fonts.fonts.len() > 2);
    }

    #[test]
    fn subset_fonts_keep_the_used_glyph_outlines() {
        let Some(mut fonts) = FontSet::load() else {
            return;
        };
        let runs = fonts.encode_runs("日本語", false, 10.0);
        let (index, glyphs, _) = runs.first().expect("runs should exist");
        let font = &fonts.fonts[*index];
        let subset = font.subset().expect("subset should build");
        let face = Face::parse(&subset.data, 0).expect("subset should parse");
        let cid = glyphs[0] as usize;
        let offset = cid * 2;
        let glyph = u16::from_be_bytes([subset.cid_to_gid[offset], subset.cid_to_gid[offset + 1]]);

        assert!(face.number_of_glyphs() > glyph);

        struct Counter(usize);

        impl ttf_parser::OutlineBuilder for Counter {
            fn move_to(&mut self, _x: f32, _y: f32) {
                self.0 += 1;
            }

            fn line_to(&mut self, _x: f32, _y: f32) {}

            fn quad_to(&mut self, _x1: f32, _y1: f32, _x: f32, _y: f32) {}

            fn curve_to(&mut self, _x1: f32, _y1: f32, _x2: f32, _y2: f32, _x: f32, _y: f32) {}

            fn close(&mut self) {}
        }

        let mut counter = Counter(0);

        assert!(face
            .outline_glyph(ttf_parser::GlyphId(glyph), &mut counter)
            .is_some());
        assert!(counter.0 > 0);
    }
}
