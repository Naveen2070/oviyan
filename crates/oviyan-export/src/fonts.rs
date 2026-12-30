//! The fonts of PNG and PDF export: coverage, label runs and widths.

use crate::{ExportError, escape::normalise};
use harfrust::{Buffer, Direction, ShapeOptions, ShaperFont};
use oviyan_core::text::TextMeasurer;
use skrifa::Font;
use std::sync::Arc;
use unicode_bidi::{BidiInfo, Level};
use unicode_segmentation::UnicodeSegmentation;

const MAX_FONT_BYTES: usize = 32 * 1024 * 1024;

pub(crate) type FontBytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

#[derive(Clone)]
pub(crate) struct Face {
    pub data: FontBytes,
    font: Font,
}

impl Face {
    fn new(data: FontBytes) -> Option<Face> {
        let font = Font::new(data.clone(), 0)?;
        // the text library drops text in a font outside this range
        (16..=16384)
            .contains(&font.metrics().raw_units_per_em)
            .then_some(Face { data, font })
    }

    /// The advance of `text` in ems, and whether every character has a glyph.
    fn shape(&self, text: &str, rtl: bool) -> (f32, bool) {
        let mut buffer = Buffer::new();
        buffer.push_str(text);
        buffer.set_direction(if rtl {
            Direction::RightToLeft
        } else {
            Direction::LeftToRight
        });
        buffer.guess_segment_properties();
        if harfrust::shape(
            &ShaperFont::new(&self.font),
            &mut buffer,
            ShapeOptions::new(),
        )
        .is_err()
        {
            return (0.0, false);
        }
        let advance: i64 = buffer
            .glyph_positions()
            .iter()
            .map(|p| i64::from(p.x_advance))
            .sum();
        let covered = buffer.glyph_infos().iter().all(|g| g.glyph_id != 0);
        (
            advance as f32 / f32::from(self.font.units_per_em()),
            covered,
        )
    }
}

/// The fonts PNG and PDF export draw with: the bundled Noto Sans, then those added. It also
/// measures text, so lay lists out with it to get widths that match the drawing.
#[derive(Clone)]
pub struct FontSet {
    pub(crate) faces: Vec<Face>,
}

/// A stretch of a label drawn with one font in one direction.
pub(crate) struct Run<'a> {
    pub font: usize,
    pub text: &'a str,
    pub rtl: bool,
    pub width_em: f32,
}

/// Unicode Default_Ignorable_Code_Point: never drawn, so no font needs a glyph for it.
fn ignorable(c: char) -> bool {
    matches!(u32::from(c),
        0xad | 0x34f | 0x61c | 0x115f..=0x1160 | 0x17b4..=0x17b5 | 0x180b..=0x180f
        | 0x200b..=0x200f | 0x202a..=0x202e | 0x2060..=0x206f | 0x3164 | 0xfe00..=0xfe0f
        | 0xfeff | 0xffa0 | 0xfff0..=0xfff8 | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a
        | 0xe0000..=0xe0fff)
}

impl Default for FontSet {
    fn default() -> Self {
        Self::new()
    }
}

impl FontSet {
    /// The bundled Noto Sans Latin and Latin-ext.
    pub fn new() -> Self {
        let bundled: [&'static [u8]; 2] = [
            include_bytes!("../fonts/NotoSans-Latin.ttf"),
            include_bytes!("../fonts/NotoSans-LatinExt.ttf"),
        ];
        FontSet {
            faces: bundled
                .into_iter()
                .filter_map(|d| Face::new(Arc::new(d)))
                .collect(),
        }
    }

    /// Adds a TTF or OTF font (the first face of a collection), tried after those before it.
    pub fn add(&mut self, data: Vec<u8>) -> Result<(), ExportError> {
        if data.len() > MAX_FONT_BYTES {
            return Err(ExportError::TooLarge);
        }
        self.faces
            .push(Face::new(Arc::new(data)).ok_or(ExportError::BadFont)?);
        Ok(())
    }

    /// Ascent and descent (both positive, in font units) of the first font, which place every
    /// baseline.
    pub(crate) fn ascent_descent(&self) -> (f32, f32) {
        self.faces
            .first()
            .and_then(|f| f.font.metrics().hhea_line.as_ref())
            .map(|line| (line.ascender.to_f32().abs(), line.descender.to_f32().abs()))
            .filter(|(a, d)| a + d > 0.0)
            .unwrap_or((0.8, 0.2))
    }

    /// The label in left to right drawing order, and the first character no font covers.
    /// `label` must be normalised. Spaces are runs of their own.
    pub(crate) fn runs<'a>(&self, label: &'a str) -> (Vec<Run<'a>>, Option<char>) {
        let (mut out, mut missing) = (Vec::new(), None);
        let bidi = BidiInfo::new(label, Some(Level::ltr()));
        for paragraph in &bidi.paragraphs {
            let (levels, runs) = bidi.visual_runs(paragraph, paragraph.range.clone());
            for range in runs {
                let Some(part) = label.get(range.clone()) else {
                    continue;
                };
                let rtl = levels.get(range.start).is_some_and(|l| l.is_rtl());
                let mut pieces: Vec<(usize, bool, usize, usize)> = Vec::new(); // font, space, from, to
                for (at, cluster) in part.grapheme_indices(true) {
                    let end = at + cluster.len();
                    let space = cluster.chars().all(char::is_whitespace);
                    let last = pieces.last_mut();
                    if cluster.chars().all(ignorable) {
                        match last {
                            Some(p) => p.3 = end,
                            None => pieces.push((0, false, at, end)),
                        }
                        continue;
                    }
                    let font = self.faces.iter().position(|f| f.shape(cluster, rtl).1);
                    if font.is_none() {
                        missing = missing.or_else(|| cluster.chars().find(|&c| !ignorable(c)));
                    }
                    let font = font.unwrap_or(0);
                    match last {
                        Some(p) if p.0 == font && p.1 == space => p.3 = end,
                        _ => pieces.push((font, space, at, end)),
                    }
                }
                if rtl {
                    pieces.reverse();
                }
                for (font, _, from, to) in pieces {
                    let (Some(text), Some(face)) = (part.get(from..to), self.faces.get(font))
                    else {
                        continue;
                    };
                    let width_em = face.shape(text, rtl).0;
                    out.push(Run {
                        font,
                        text,
                        rtl,
                        width_em,
                    });
                }
            }
        }
        (out, missing)
    }
}

impl TextMeasurer for FontSet {
    fn measure(&self, text: &str, font_size: f32) -> f32 {
        let text = normalise(text);
        self.runs(&text).0.iter().map(|r| r.width_em).sum::<f32>() * font_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ExportError;
    use oviyan_core::text::TextMeasurer;

    fn test_font(name: &str) -> Vec<u8> {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/chart/e2e/fixtures"
        );
        std::fs::read(format!("{dir}/{name}.ttf")).unwrap()
    }

    fn arabic() -> FontSet {
        let mut f = FontSet::new();
        f.add(test_font("noto-arabic")).unwrap();
        f
    }

    fn words<'a>(runs: &[Run<'a>]) -> Vec<(usize, &'a str)> {
        runs.iter().map(|r| (r.font, r.text)).collect()
    }

    #[test]
    fn bundled_fonts_measure_latin() {
        let f = FontSet::new();
        let w = f.measure("Hello", 10.0);
        assert!((20.0..35.0).contains(&w), "{w}");
        assert!(f.measure("AV", 100.0) < f.measure("A", 100.0) + f.measure("V", 100.0));
    }

    #[test]
    fn rupee_composed_and_ignorable_characters_are_covered() {
        let f = FontSet::new();
        for s in ["\u{20b9}5", "e\u{301}", "a\u{200d}b\u{200f}", "\u{ad}"] {
            assert_eq!(f.runs(s).1, None, "{s:?}");
        }
    }

    #[test]
    fn a_character_no_font_has_is_reported() {
        assert_eq!(FontSet::new().runs("a \u{1f44d}").1, Some('\u{1f44d}'));
    }

    #[test]
    fn a_mixed_label_splits_by_font_and_keeps_every_byte() {
        let f = arabic();
        let label = "Sensor \u{633}\u{646}\u{633}\u{648}\u{631} 1";
        let (runs, missing) = f.runs(label);
        assert_eq!(missing, None);
        assert_eq!(
            runs.iter().map(|r| r.text.len()).sum::<usize>(),
            label.len()
        );
        assert!(runs.iter().any(|r| r.font == 2 && r.rtl));
        assert!(runs.iter().any(|r| r.font == 0));
        // the test Arabic font has no space: it comes from the Latin font
        assert!(runs.iter().all(|r| r.text != " " || r.font == 0));
    }

    #[test]
    fn two_arabic_words_are_listed_right_to_left() {
        let f = arabic();
        let (first, second) = (
            "\u{645}\u{631}\u{62d}\u{628}\u{627}",
            "\u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        );
        let label = format!("{first} {second}");
        assert_eq!(
            words(&f.runs(&label).0),
            [(2, second), (0, " "), (2, first)]
        );
    }

    /// As a browser does on a left to right page, whatever the first letter is.
    #[test]
    fn a_line_is_laid_out_left_to_right() {
        let f = arabic();
        let (runs, _) = f.runs("(\u{633}\u{646}) 25%");
        assert_eq!(runs.first().map(|r| r.text), Some("("));
        let line: String = runs.iter().map(|r| r.text).collect();
        assert!(line.ends_with(" 25%"), "{line}");
    }

    #[test]
    fn bad_and_oversized_fonts_are_refused() {
        let mut f = FontSet::new();
        assert_eq!(f.add(vec![0; 16]), Err(ExportError::BadFont));
        assert_eq!(
            f.add(vec![0; 32 * 1024 * 1024 + 1]),
            Err(ExportError::TooLarge)
        );
    }

    #[test]
    fn a_font_with_an_unusable_em_size_is_refused() {
        let mut data = test_font("noto-latin");
        let tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let head = (0..tables)
            .map(|i| 12 + i * 16)
            .find(|&at| &data[at..at + 4] == b"head")
            .map(|at| u32::from_be_bytes(data[at + 8..at + 12].try_into().unwrap()) as usize)
            .unwrap();
        data[head + 18..head + 20].copy_from_slice(&1u16.to_be_bytes());
        assert_eq!(FontSet::new().add(data), Err(ExportError::BadFont));
    }
}
