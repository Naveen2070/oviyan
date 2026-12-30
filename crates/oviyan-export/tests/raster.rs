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

/// A value far outside a pinned axis lands hundreds of millions of pixels away. The drawing
/// library panics there, so such geometry is cut to the picture first.
#[test]
fn geometry_far_outside_the_picture_is_cut_and_the_rest_is_drawn() {
    for far in [2.0e7f32, 1.0e8, 5.0e8, 1.0e10, 1.0e30, f32::MAX] {
        let mut b = Builder::new();
        b.reset(320.0, 40.0, 1.0);
        b.clip_rect(-far, -far, far, far);
        b.restore();
        b.polyline_runs(
            &[
                10.0, 20.0, 100.0, 20.0, 150.0, -far, 200.0, 20.0, 300.0, 20.0,
            ],
            &[],
            4.0,
            0xFF,
            0,
        );
        b.line(10.0, 35.0, far, -far, 2.0, 0xFF, 0);
        b.line(10.0, 35.0, 20.0, 35.0, far, 0x00000001, 0);
        b.fill_rect(far, far, far, far, far, 0xFF);
        b.polygon_runs(&[10.0, -far, far, far], &[], 30.0, 0x00000010);
        b.text(far, -far, 12.0, 0xFF, 0, HAlign::Left, VAlign::Middle, "x");
        let list = b.finish().to_owned();
        let map = pixels(&draw(&list, 1.0).unwrap());
        assert!(map.pixel(50, 20).unwrap().alpha() > 200, "{far}: the line");
    }
}

#[test]
fn a_size_the_library_cannot_hold_is_refused_before_it_is_read() {
    let list = label("a");
    let sized = |w: f32, h: f32| Options {
        size: Some((w, h)),
        ..Options::default()
    };
    for (w, h) in [(3.4e38, 1.0), (40_000.0, 10.0), (10.0, 2.0e6)] {
        assert_eq!(
            png(&[part(&list)], &sized(w, h), &fonts(), 1.0),
            Err(ExportError::TooLarge),
            "{w} x {h}"
        );
    }
    let mut far = part(&list);
    far.x = 1.0e20;
    assert_eq!(
        png(&[far], &Options::default(), &fonts(), 1.0),
        Err(ExportError::BadSize)
    );
}

/// Every clip costs a layer as large as the picture, however many are open at once.
#[test]
fn too_many_clips_for_the_picture_are_refused() {
    let mut b = Builder::new();
    b.reset(320.0, 40.0, 1.0);
    for _ in 0..80 {
        b.clip_rect(0.0, 0.0, 10.0, 10.0);
        b.restore();
    }
    let list = b.finish().to_owned();
    assert!(draw(&list, 1.0).is_ok());
    // 80 clips of 29 million pixels
    assert_eq!(draw(&list, 48.0), Err(ExportError::TooLarge));
}

/// Shaping time grows faster than the length of one label.
#[test]
fn a_very_long_label_is_refused() {
    assert!(draw(&label(&"a".repeat(4096)), 1.0).is_ok());
    assert_eq!(
        draw(&label(&"a".repeat(4097)), 1.0),
        Err(ExportError::TooLarge)
    );
}

/// Arcs and letters cannot be cut to the picture; the core never makes them this large.
#[test]
fn an_arc_or_a_font_far_larger_than_the_picture_is_refused() {
    let mut b = Builder::new();
    b.reset(320.0, 40.0, 1.0);
    b.arc(20.0, 20.0, 0.0, 1.0e10, 0.0, 1.0, 0xFF);
    assert_eq!(
        draw(&b.finish().to_owned(), 1.0),
        Err(ExportError::TooLarge)
    );
    b.reset(320.0, 40.0, 1.0);
    b.text(
        8.0,
        20.0,
        1.0e10,
        0xFF,
        0,
        HAlign::Left,
        VAlign::Middle,
        "a",
    );
    assert_eq!(
        draw(&b.finish().to_owned(), 1.0),
        Err(ExportError::TooLarge)
    );
}

/// The builder keeps the inner radius inside the outer one; hand-made bytes need not.
#[test]
fn an_inner_radius_far_larger_than_the_picture_is_refused() {
    let mut b = Builder::new();
    b.reset(320.0, 40.0, 1.0);
    b.arc(20.0, 20.0, 1.25, 10.0, 0.0, 1.0, 0xFF);
    let mut list = b.finish().to_owned();
    let at = list
        .windows(4)
        .position(|w| w == 1.25f32.to_le_bytes())
        .unwrap();
    list[at..at + 4].copy_from_slice(&1.0e10f32.to_le_bytes());
    assert!(oviyan_core::dl::decode(&list).is_ok());
    assert_eq!(draw(&list, 1.0), Err(ExportError::TooLarge));
}

/// The size is checked as it is written, with two decimals, not as it was given.
#[test]
fn a_side_that_grows_when_written_cannot_pass_the_pixel_limit() {
    // an empty list: a label would be refused for its size first
    let mut b = Builder::new();
    b.reset(320.0, 40.0, 1.0);
    let list = b.finish().to_owned();
    let options = Options {
        size: Some((0.0051, 0.0051)),
        ..Options::default()
    };
    // 7,650 pixels a side as given, 15,000 as written
    assert_eq!(
        png(&[part(&list)], &options, &fonts(), 1.5e6),
        Err(ExportError::TooLarge)
    );
}
