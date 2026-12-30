//! PNG output through the public API. `UPDATE_GOLDEN=1` rewrites the stored pictures.
#![cfg(feature = "png")]

use oviyan_core::dl::Builder;
use oviyan_core::dl::ops::{HAlign, VAlign};
use oviyan_export::{ExportError, FontSet, Options, Part, png};
use resvg::tiny_skia::Pixmap;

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

fn part(list: &[u8]) -> Part<'_> {
    Part {
        list,
        x: 0.0,
        y: 0.0,
        clip: None,
    }
}

fn label(text: &str) -> Vec<u8> {
    let mut b = Builder::new();
    b.reset(320.0, 40.0, 1.0);
    b.text(8.0, 20.0, 24.0, 0xFF, 0, HAlign::Left, VAlign::Middle, text);
    b.finish().to_owned()
}

fn draw(list: &[u8], scale: f32) -> Result<Vec<u8>, ExportError> {
    png(&[part(list)], &Options::default(), &fonts(), scale)
}

fn pixels(bytes: &[u8]) -> Pixmap {
    Pixmap::decode_png(bytes).unwrap()
}

#[test]
fn the_picture_is_the_list_size_times_the_scale() {
    let list = include_bytes!("../../oviyan-core/tests/golden/line_basic.bin");
    let header = oviyan_core::dl::decode(list).unwrap().header;
    for scale in [1.0, 2.0] {
        let map = pixels(&draw(list, scale).unwrap());
        assert_eq!(map.width(), (header.width * scale).round() as u32);
        assert_eq!(map.height(), (header.height * scale).round() as u32);
    }
    assert_eq!(draw(list, 1.0).unwrap(), draw(list, 1.0).unwrap());
}

#[test]
fn bad_scales_are_refused() {
    let list = label("a");
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY, 0.001] {
        assert_eq!(draw(&list, scale), Err(ExportError::BadSize), "{scale}");
    }
    assert_eq!(draw(&list, 1e6), Err(ExportError::TooLarge));
}

#[test]
fn markup_is_drawn_as_text() {
    let map = pixels(&draw(&label("<&\">"), 1.0).unwrap());
    assert!(map.pixels().iter().any(|p| p.alpha() > 0));
}

#[test]
fn stored_pictures() {
    for (name, text) in [
        ("tamil", "\u{ba4}\u{bae}\u{bbf}\u{bb4}\u{bcd}"),
        ("arabic", "\u{645}\u{631}\u{62d}\u{628}\u{627}"),
        (
            "arabic_words",
            "\u{645}\u{631}\u{62d}\u{628}\u{627} \u{628}\u{627}\u{644}\u{639}\u{627}\u{644}\u{645}",
        ),
        ("mixed", "Sensor \u{633}\u{646}\u{633}\u{648}\u{631} 1"),
    ] {
        let got = draw(&label(text), 1.0).unwrap();
        let path = format!("{}/tests/golden/{name}.png", env!("CARGO_MANIFEST_DIR"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            std::fs::write(&path, &got).unwrap();
            continue;
        }
        let (got, want) = (pixels(&got), pixels(&std::fs::read(&path).unwrap()));
        assert_eq!((got.width(), got.height()), (want.width(), want.height()));
        let (mut inked, mut wrong) = (0u32, 0u32);
        for (g, w) in got.pixels().iter().zip(want.pixels()) {
            if g.alpha() == 0 && w.alpha() == 0 {
                continue;
            }
            inked += 1;
            let far = [
                (g.red(), w.red()),
                (g.green(), w.green()),
                (g.blue(), w.blue()),
                (g.alpha(), w.alpha()),
            ]
            .iter()
            .any(|(a, b)| a.abs_diff(*b) > 16);
            wrong += u32::from(far);
        }
        assert!(inked > 100, "{name}: only {inked} inked pixels");
        assert!(wrong * 200 <= inked, "{name}: {wrong} of {inked} differ");
    }
}

#[cfg(feature = "pdf")]
mod pdf_output {
    use super::*;
    use oviyan_export::pdf;

    fn page(list: &[u8]) -> Result<Vec<u8>, ExportError> {
        pdf(&[part(list)], &Options::default(), &fonts())
    }

    fn has(bytes: &[u8], needle: &str) -> bool {
        bytes.windows(needle.len()).any(|w| w == needle.as_bytes())
    }

    #[test]
    fn a_pdf_holds_shapes_and_no_fonts_and_is_the_same_twice() {
        let list = label("Sensor \u{633}\u{646}\u{633}\u{648}\u{631} 1");
        let out = page(&list).unwrap();
        assert!(out.starts_with(b"%PDF-"));
        assert!(!has(&out, "/Font"));
        assert_eq!(out, page(&list).unwrap());
    }

    /// 96 chart pixels are 72 points.
    #[test]
    fn the_page_is_three_quarters_of_the_pixel_size() {
        let out = page(&label("a")).unwrap();
        assert!(has(&out, "/MediaBox [0 0 240 30]"));
    }

    #[test]
    fn a_huge_page_and_a_missing_glyph_are_refused() {
        let options = Options {
            size: Some((20_000.0, 40.0)),
            ..Options::default()
        };
        let list = label("a");
        assert_eq!(
            pdf(&[part(&list)], &options, &fonts()),
            Err(ExportError::TooLarge)
        );
        assert_eq!(
            page(&label("\u{1f44d}")),
            Err(ExportError::MissingGlyph('\u{1f44d}'))
        );
    }
}
