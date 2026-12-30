//! Helpers shared by the export tests.
#![allow(dead_code)]

use oviyan_core::dl::ops::{HAlign, VAlign};
use oviyan_core::dl::{Builder, Op, decode};

pub const HEADER_BYTES: usize = 48;

/// Copied from the core's `decode.rs` tests, where these helpers are private.
pub fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
}

pub fn set_word(b: &mut [u8], i: usize, v: u32) {
    b[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
}

/// Word index of the first int (the ints follow the floats).
pub fn first_int(b: &[u8]) -> usize {
    let f0 = (HEADER_BYTES + word(b, 2) as usize).div_ceil(4);
    f0 + word(b, 3) as usize
}

/// A list of `w` x `h` logical pixels.
pub fn build(w: f32, h: f32, f: impl FnOnce(&mut Builder)) -> Vec<u8> {
    let mut b = Builder::new();
    b.reset(w, h, 1.0);
    f(&mut b);
    b.finish().to_owned()
}

/// The raw list of a core golden.
pub fn golden_bin(name: &str) -> Vec<u8> {
    let path = format!(
        "{}/../oviyan-core/tests/golden/{name}.bin",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

pub fn golden_names() -> Vec<String> {
    let dir = format!("{}/../oviyan-core/tests/golden", env!("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let n = e.unwrap().file_name().into_string().unwrap();
            n.strip_suffix(".bin").map(str::to_owned)
        })
        .filter(|n| !n.starts_with("hover_"))
        .collect();
    names.sort();
    names
}

/// Compares `svg` with `tests/golden/<name>.svg`; `UPDATE_GOLDEN=1` rewrites it.
pub fn assert_svg_golden(name: &str, svg: &str) {
    let path = format!("{}/tests/golden/{name}.svg", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1") {
        std::fs::write(&path, svg).expect("write golden");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n");
    assert!(
        svg == want,
        "golden {name} differs; regenerate with UPDATE_GOLDEN=1\n--- want\n{want}--- got\n{svg}"
    );
}

/// The elements a drawable op becomes; none when the exporter draws nothing for it.
pub fn tags(op: &Op) -> Vec<&'static str> {
    match op {
        Op::RectBatch { rects, .. } => vec!["rect"; rects.len()],
        other => tag(other).into_iter().collect(),
    }
}

fn tag(op: &Op) -> Option<&'static str> {
    match op {
        Op::RectBatch { .. } => None, // several elements, see `tags`
        Op::FillRect { w, h, .. } => (*w != 0.0 && *h != 0.0).then_some("rect"),
        Op::Line { stroke_w, .. } => (*stroke_w > 0.0).then_some("line"),
        Op::Polyline {
            stroke_w,
            flags,
            points,
            ..
        } => {
            if points.len() < 4 || *stroke_w <= 0.0 {
                return None;
            }
            let dot = flags & 1 != 0
                && points
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .all(|c| c[0] == points[0] && c[1] == points[1]);
            Some(if dot { "circle" } else { "polyline" })
        }
        Op::Polygon { points, .. } => (points.len() >= 6).then_some("polygon"),
        Op::Arc {
            r_outer,
            start,
            end,
            ..
        } => (*r_outer > 0.0 && end > start).then_some("path"),
        Op::Text { text, .. } => (!text.is_empty()).then_some("text"),
        Op::ClipRect { .. } | Op::Restore => None,
    }
}

/// One text op of 10 px at (5, 5), with the given flags word patched in.
pub fn text_list(s: &str, flags: u32) -> Vec<u8> {
    let mut b = build(100.0, 50.0, |b| {
        b.text(5.0, 5.0, 10.0, 0x000000FF, 0, HAlign::Left, VAlign::Top, s)
    });
    let i = first_int(&b);
    // ints of a Text op: rgba, font_id, text_off, text_len, flags
    assert_eq!(decode(&b).unwrap().ops.len(), 1);
    set_word(&mut b, i + 4, flags);
    b
}

/// Compares `svg` with a file outside the crate (the web tests' copy); `UPDATE_GOLDEN=1` rewrites it.
pub fn assert_svg_at(path: &str, svg: &str) {
    let path = format!("{}/{path}", env!("CARGO_MANIFEST_DIR"));
    if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1") {
        std::fs::write(&path, svg).expect("write fixture");
        return;
    }
    let want = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n");
    assert!(
        svg == want,
        "{path} differs; regenerate with UPDATE_GOLDEN=1"
    );
}
