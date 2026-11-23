#[macro_use]
mod common;

use oviyan_core::dl::ops::{HAlign, VAlign, FLAG_CLAMPED};
use oviyan_core::dl::{dump, Builder};

/// One of each op plus a gap split, a single-point run, a set flag, negative zero and non-ASCII
/// text with escapes.
#[test]
fn synthetic() {
    let mut b = Builder::new();
    b.reset(400.0, 300.0, 2.0);
    b.set_flag(FLAG_CLAMPED);
    b.clip_rect(40.0, 10.0, 350.0, 260.0);
    b.fill_rect(40.0, 10.0, 350.0, 260.0, 4.0, 0xF7FAFCFF);
    b.line(40.0, 270.0, 390.0, 270.0, 1.0, 0x4A5568FF, 0);
    let pts = [
        40.0,
        200.0,
        80.0,
        150.5,
        120.0,
        f32::NAN,
        160.0,
        90.25,
        200.0,
        -0.0,
        240.0,
        120.0,
    ];
    b.polyline_runs(&pts, &[5], 1.5, 0x2C5282FF, 0);
    b.text(
        215.0,
        290.0,
        12.0,
        0x1A202CFF,
        1,
        HAlign::Center,
        VAlign::Top,
        "மார்ச்",
    );
    b.text(
        35.0,
        200.0,
        11.0,
        0x1A202CFF,
        0,
        HAlign::Right,
        VAlign::Middle,
        "tab\there \"q\"",
    );
    b.restore();
    assert_golden!("synthetic", dump(b.finish().bytes).unwrap());
}
