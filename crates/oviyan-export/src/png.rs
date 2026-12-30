//! PNG output, and the parsed tree PDF output shares.

use crate::svg::raster_svg;
use crate::{ExportError, FontSet, Options, Part};
use resvg::tiny_skia::{Pixmap, Transform};
use resvg::usvg::{self, Font, FontData, FontFamily, FontKey, FontResolver, Resolvers, Tree};

const MAX_PIXELS: f64 = 64_000_000.0;

/// Maps the writer's `f{i}` family names to the set's fonts. There is no fallback: the writer
/// has already chosen a font that covers every character.
struct Resolver<'a>(&'a FontSet);

impl FontResolver for Resolver<'_> {
    fn select_font(&self, font: &Font) -> Option<FontKey> {
        let Some(FontFamily::Named(name)) = font.families().first() else {
            return None;
        };
        let index: usize = name.strip_prefix('f')?.parse().ok()?;
        (index < self.0.faces.len()).then_some(FontKey(index as u64))
    }

    fn select_fallback(&self, _: char, _: &Font, _: &[FontKey]) -> Option<FontKey> {
        None
    }

    fn load(&self, key: FontKey) -> Option<FontData> {
        let face = self.0.faces.get(usize::try_from(key.0).ok()?)?;
        Some(FontData {
            data: face.data.clone(),
            index: 0,
        })
    }
}

/// The parts as the drawing library reads them.
pub(crate) fn tree(
    parts: &[Part],
    options: &Options,
    fonts: &FontSet,
) -> Result<Tree, ExportError> {
    let svg = raster_svg(parts, options, fonts)?;
    let resolver = Resolver(fonts);
    let resolvers = Resolvers {
        font: &resolver,
        ..Resolvers::default()
    };
    Tree::from_str(&svg, &usvg::Options::default(), &resolvers)
        .map_err(|_| ExportError::Render("read the picture"))
}

/// Draws the parts as a PNG with a transparent background, `scale` pixels per logical pixel.
/// `options.font_family` is not used: `fonts` decides.
pub fn png(
    parts: &[Part],
    options: &Options,
    fonts: &FontSet,
    scale: f32,
) -> Result<Vec<u8>, ExportError> {
    if !(scale.is_finite() && scale > 0.0) {
        return Err(ExportError::BadSize);
    }
    let tree = tree(parts, options, fonts)?;
    let side = |v: f32| (f64::from(v) * f64::from(scale)).round();
    let (w, h) = (side(tree.size().width()), side(tree.size().height()));
    if w < 1.0 || h < 1.0 {
        return Err(ExportError::BadSize);
    }
    if w * h > MAX_PIXELS {
        return Err(ExportError::TooLarge);
    }
    let mut pixmap =
        Pixmap::new(w as u32, h as u32).ok_or(ExportError::Render("allocate the picture"))?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    pixmap
        .encode_png()
        .map_err(|_| ExportError::Render("encode the PNG"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use oviyan_core::dl::Builder;
    use oviyan_core::dl::ops::{HAlign, VAlign};
    use oviyan_core::text::TextMeasurer;
    use resvg::usvg::{Group, Node, Text};

    fn fonts() -> FontSet {
        let mut f = FontSet::new();
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../packages/chart/e2e/fixtures"
        );
        for name in ["noto-arabic", "noto-tamil"] {
            f.add(std::fs::read(format!("{dir}/{name}.ttf")).unwrap())
                .unwrap();
        }
        f
    }

    const LABELS: [&str; 6] = [
        "Sensor 1",
        "\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd}",
        "\u{645}\u{631}\u{62d}\u{628}\u{627}",
        "\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd} \u{645}\u{631}\u{62d}\u{628}\u{627}",
        "Sensor \u{644}\u{627}",
        "x \u{644}\u{627} y",
    ];

    fn texts<'a>(group: &'a Group, out: &mut Vec<&'a Text>) {
        for node in group.children() {
            match node {
                Node::Group(g) => texts(g, out),
                Node::Text(t) => out.push(t),
                _ => {}
            }
        }
    }

    fn laid_out(label: &str, fonts: &FontSet) -> Tree {
        let mut b = Builder::new();
        b.reset(400.0, 40.0, 1.0);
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
        tree(&[part], &Options::default(), fonts).unwrap()
    }

    #[test]
    fn mixed_scripts_draw_no_missing_glyph() {
        let fonts = fonts();
        for label in LABELS {
            let tree = laid_out(label, &fonts);
            let mut all = Vec::new();
            texts(tree.root(), &mut all);
            let ids: Vec<_> = all
                .iter()
                .flat_map(|t| t.layouted())
                .flat_map(|span| &span.positioned_glyphs)
                .map(|g| g.id.0)
                .collect();
            assert!(!ids.is_empty() && !ids.contains(&0), "{label}: {ids:?}");
        }
    }

    #[test]
    fn measured_width_is_the_drawn_width() {
        let fonts = fonts();
        for label in LABELS {
            let tree = laid_out(label, &fonts);
            let mut all = Vec::new();
            texts(tree.root(), &mut all);
            let left = all.iter().map(|t| t.bounding_box().left());
            let right = all.iter().map(|t| t.bounding_box().right());
            let drawn = right.fold(f32::MIN, f32::max) - left.fold(f32::MAX, f32::min);
            let measured = fonts.measure(label, 24.0);
            assert!(
                (drawn - measured).abs() < 1.0,
                "{label}: {drawn} {measured}"
            );
        }
    }
}
