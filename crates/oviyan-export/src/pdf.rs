//! PDF output. Text becomes outlines first: the PDF library's own shaping breaks mixed Arabic.

use crate::{ExportError, FontSet, Options, Part, png::tree};
use resvg::usvg::WriteOptions;
use svg2pdf::{ConversionOptions, PageOptions, usvg};

/// The largest page side PDF readers commonly accept, in points.
const MAX_SIDE_PT: f32 = 14_400.0;
/// One chart pixel is 0.75 point, as on screen.
const DPI: f32 = 96.0;

/// The picture with every label already turned into paths.
fn outlined(parts: &[Part], options: &Options, fonts: &FontSet) -> Result<String, ExportError> {
    let tree = tree(parts, options, fonts)?;
    let (w, h) = (tree.size().width(), tree.size().height());
    if w.max(h) * 72.0 / DPI > MAX_SIDE_PT {
        return Err(ExportError::TooLarge);
    }
    Ok(tree.to_string(&WriteOptions::default()))
}

/// Draws the parts as a one-page PDF with a transparent background. The text cannot be selected.
/// `options.font_family` is not used: `fonts` decides.
pub fn pdf(parts: &[Part], options: &Options, fonts: &FontSet) -> Result<Vec<u8>, ExportError> {
    let svg = outlined(parts, options, fonts)?;
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default())
        .map_err(|_| ExportError::Render("read the outlined picture"))?;
    svg2pdf::to_pdf(
        &tree,
        ConversionOptions::default(),
        PageOptions { dpi: DPI },
    )
    .map_err(|_| ExportError::Render("write the PDF"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oviyan_core::dl::Builder;
    use oviyan_core::dl::ops::{HAlign, VAlign};

    /// Text is outlines by the time it reaches the PDF library, whose own shaping breaks Arabic.
    #[test]
    fn a_tamil_and_arabic_label_is_outlines_before_the_pdf() {
        let mut fonts = FontSet::new();
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/chart/e2e/fixtures"
        );
        for name in ["noto-arabic", "noto-tamil"] {
            fonts
                .add(std::fs::read(format!("{dir}/{name}.ttf")).unwrap())
                .unwrap();
        }
        let mut b = Builder::new();
        b.reset(320.0, 40.0, 1.0);
        let label = "\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd} \u{645}\u{631}\u{62d}\u{628}\u{627}";
        b.text(
            8.0,
            20.0,
            24.0,
            0xFF,
            0,
            HAlign::Left,
            VAlign::Middle,
            label,
        );
        let list = b.finish().to_owned();
        let part = Part {
            list: &list,
            x: 0.0,
            y: 0.0,
            clip: None,
        };
        let got = outlined(&[part], &Options::default(), &fonts).unwrap();
        assert!(!got.contains("<text") && got.contains("<path"));
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/golden/outlined_mixed.svg"
        );
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(path, &got).unwrap();
        } else {
            let want = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
            assert_eq!(got, want);
        }
    }
}
