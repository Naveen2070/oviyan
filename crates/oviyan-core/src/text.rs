//! Text measurement seam. The core never measures glyphs itself; hosts plug in a measurer.

/// Width of `text` in logical pixels at `font_size`.
pub trait TextMeasurer {
    fn measure(&self, text: &str, font_size: f32) -> f32;
}

/// Deterministic fake: every char advances `advance_em` * font size.
// ponytail: counts chars, not grapheme clusters; grapheme-aware measuring is deferred to the
// real measurers (Tamil/Devanagari clusters are one glyph run, so this over-counts them).
pub struct FixedWidth {
    pub advance_em: f32,
}

impl Default for FixedWidth {
    fn default() -> Self {
        FixedWidth { advance_em: 0.6 }
    }
}

impl TextMeasurer for FixedWidth {
    fn measure(&self, text: &str, font_size: f32) -> f32 {
        self.advance_em * font_size * text.chars().count() as f32
    }
}

const MAX_WIDTH: f32 = 1e6;

/// Measure through any measurer, mapping non-finite or negative results to 0 and capping at 1e6.
pub fn safe_width(m: &dyn TextMeasurer, text: &str, font_size: f32) -> f32 {
    let w = m.measure(text, font_size);
    if w.is_finite() && w > 0.0 {
        w.min(MAX_WIDTH)
    } else {
        0.0
    }
}

/// Test helper: scales another measurer's width (used by layout tests from Task 11).
#[cfg(test)]
#[allow(dead_code)]
pub(crate) struct Scaled<M>(pub M, pub f32);

#[cfg(test)]
impl<M: TextMeasurer> TextMeasurer for Scaled<M> {
    fn measure(&self, text: &str, font_size: f32) -> f32 {
        self.0.measure(text, font_size) * self.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Const(f32);
    impl TextMeasurer for Const {
        fn measure(&self, _: &str, _: f32) -> f32 {
            self.0
        }
    }

    #[test]
    fn fixed_width_basic() {
        assert_eq!(FixedWidth::default().measure("abcd", 10.0), 24.0);
    }

    #[test]
    fn fixed_width_counts_chars_not_bytes() {
        assert_eq!(FixedWidth::default().measure("தமிழ்", 10.0), 30.0);
    }

    #[test]
    fn safe_width_sanitises() {
        for bad in [f32::NAN, -1.0, f32::INFINITY] {
            assert_eq!(safe_width(&Const(bad), "x", 10.0), 0.0);
        }
        assert_eq!(safe_width(&Const(2e6), "x", 10.0), 1e6);
    }
}
