//! Text dump of a display list, the golden-test form. Byte-identical on every platform: floats
//! go through Rust's own `{:.2}` formatting, never the platform's.

use super::decode::{DecodeError, Op, decode};
use super::ops::POLY_ROUND_CAPS;
use core::fmt::Write;

/// `{:.2}` of `v` widened to `f64`; `-0.00` (negative zero or a tiny negative) prints `0.00`.
fn f(v: f32) -> String {
    let s = format!("{:.2}", f64::from(v));
    if s == "-0.00" { "0.00".into() } else { s }
}

/// Name for a 2-bit field, or the raw number when out of range.
fn name(names: &[&str], v: u32) -> String {
    names
        .get(v as usize)
        .map_or_else(|| v.to_string(), |n| (*n).to_string())
}

/// Decodes `bytes` and prints one line per header field group and per op (grammar in the
/// display-list v0 plan, Task 9). Rejects exactly what `decode` rejects.
pub fn dump(bytes: &[u8]) -> Result<String, DecodeError> {
    let d = decode(bytes)?;
    let h = &d.header;
    let mut o = String::new();
    // writing to a String cannot fail
    let _ = writeln!(o, "version {}", h.version);
    let _ = writeln!(o, "size {}x{} dpr {}", f(h.width), f(h.height), f(h.dpr));
    let _ = writeln!(o, "flags 0x{:08X}", h.flags);
    let _ = writeln!(
        o,
        "counts ops={} floats={} ints={} text={}",
        h.n_ops, h.n_floats, h.n_ints, h.text_bytes
    );
    for op in &d.ops {
        let _ = match op {
            Op::ClipRect { x, y, w, h } => writeln!(
                o,
                "ClipRect x={} y={} w={} h={}",
                f(*x),
                f(*y),
                f(*w),
                f(*h)
            ),
            Op::Restore => writeln!(o, "Restore"),
            Op::FillRect {
                x,
                y,
                w,
                h,
                radius,
                rgba,
            } => writeln!(
                o,
                "FillRect x={} y={} w={} h={} r={} rgba=#{rgba:08X}",
                f(*x),
                f(*y),
                f(*w),
                f(*h),
                f(*radius)
            ),
            Op::RectBatch {
                radius,
                rects,
                rgba,
            } => {
                let items: Vec<String> = rects
                    .iter()
                    .zip(rgba)
                    .map(|([x, y, w, h], c)| {
                        format!("({},{},{},{})#{c:08X}", f(*x), f(*y), f(*w), f(*h))
                    })
                    .collect();
                writeln!(
                    o,
                    "RectBatch r={} n={} {}",
                    f(*radius),
                    items.len(),
                    items.join(" ")
                )
            }
            Op::Line {
                x0,
                y0,
                x1,
                y1,
                stroke_w,
                rgba,
                dash_id,
            } => writeln!(
                o,
                "Line x0={} y0={} x1={} y1={} w={} rgba=#{rgba:08X} dash={dash_id}",
                f(*x0),
                f(*y0),
                f(*x1),
                f(*y1),
                f(*stroke_w)
            ),
            Op::Polyline {
                stroke_w,
                rgba,
                dash_id,
                flags,
                points,
            } => {
                let caps = if flags & POLY_ROUND_CAPS != 0 {
                    "round"
                } else {
                    "butt"
                };
                let pairs = points.as_chunks::<2>().0;
                let pts: Vec<String> = pairs
                    .iter()
                    .map(|[x, y]| format!("({},{})", f(*x), f(*y)))
                    .collect();
                writeln!(
                    o,
                    "Polyline w={} rgba=#{rgba:08X} dash={dash_id} caps={caps} n={} pts={}",
                    f(*stroke_w),
                    pairs.len(),
                    pts.join(" ")
                )
            }
            Op::Polygon { rgba, points } => {
                let pairs = points.as_chunks::<2>().0;
                let pts: Vec<String> = pairs
                    .iter()
                    .map(|[x, y]| format!("({},{})", f(*x), f(*y)))
                    .collect();
                writeln!(
                    o,
                    "Polygon rgba=#{rgba:08X} n={} pts={}",
                    pairs.len(),
                    pts.join(" ")
                )
            }
            Op::Arc {
                cx,
                cy,
                r_inner,
                r_outer,
                start,
                end,
                rgba,
            } => {
                let angle = |v: f32| {
                    let s = format!("{v:.4}");
                    if s == "-0.0000" { "0.0000".into() } else { s }
                };
                writeln!(
                    o,
                    "Arc rgba=#{rgba:08X} c=({},{}) r=({},{}) a=({},{})",
                    f(*cx),
                    f(*cy),
                    f(*r_inner),
                    f(*r_outer),
                    angle(*start),
                    angle(*end)
                )
            }
            Op::Text {
                x,
                y,
                size,
                rgba,
                font_id,
                flags,
                text,
            } => {
                // inverse of ops::text_flags: bits 0-1 h, 2-3 v, 4-5 dir; higher bits ignored
                let ha = name(&["left", "center", "right"], flags & 3);
                let va = name(&["top", "middle", "baseline", "bottom"], flags >> 2 & 3);
                let dir = name(&["auto", "ltr", "rtl"], flags >> 4 & 3);
                writeln!(
                    o,
                    "Text x={} y={} size={} rgba=#{rgba:08X} font={font_id} align={ha}/{va} dir={dir} \"{}\"",
                    f(*x),
                    f(*y),
                    f(*size),
                    text.escape_debug()
                )
            }
        };
    }
    Ok(o)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::Builder;
    use crate::dl::ops::{HAlign, HEADER_BYTES, VAlign};

    fn every_op() -> Vec<u8> {
        let mut b = Builder::new();
        b.reset(400.0, 300.0, 2.0);
        b.clip_rect(10.0, 10.0, 380.0, 280.0);
        b.fill_rect(-0.0, 2.0, 3.0, 4.0, -0.001, 0xFF0000FF);
        b.line(0.0, 0.0, 1.0, 1.0, 1.0, 0x000000FF, 0);
        b.polyline_runs(&[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[], 1.5, 0x2C5282FF, 0);
        b.polyline_runs(&[7.0, 8.0], &[], 2.0, 0x2C5282FF, 3);
        b.text(
            5.0,
            6.0,
            12.0,
            0x000000FF,
            0,
            HAlign::Center,
            VAlign::Top,
            "a\"b\n",
        );
        b.restore();
        b.finish().to_owned()
    }

    #[test]
    fn dump_format_is_exact() {
        let want = "\
version 0
size 400.00x300.00 dpr 2.00
flags 0x00000000
counts ops=7 floats=29 ints=16 text=4
ClipRect x=10.00 y=10.00 w=380.00 h=280.00
FillRect x=0.00 y=2.00 w=3.00 h=4.00 r=0.00 rgba=#FF0000FF
Line x0=0.00 y0=0.00 x1=1.00 y1=1.00 w=1.00 rgba=#000000FF dash=0
Polyline w=1.50 rgba=#2C5282FF dash=0 caps=butt n=3 pts=(1.00,2.00) (3.00,4.00) (5.00,6.00)
Polyline w=2.00 rgba=#2C5282FF dash=3 caps=round n=2 pts=(7.00,8.00) (7.00,8.00)
Text x=5.00 y=6.00 size=12.00 rgba=#000000FF font=0 align=center/top dir=auto \"a\\\"b\\n\"
Restore
";
        assert_eq!(dump(&every_op()).unwrap(), want);
    }

    #[test]
    fn dump_text_flag_fallback_prints_raw() {
        let mut b = every_op();
        // the Text flags word is the 16th (last) int; set h=3, v=2, dir=3
        let last = b.len() - 4 - 4; // 4 text bytes, then back one int
        b[last..last + 4].copy_from_slice(&(3u32 | 2 << 2 | 3 << 4).to_le_bytes());
        let d = dump(&b).unwrap();
        assert!(d.contains("align=3/baseline dir=3 "), "{d}");
    }

    #[test]
    fn dump_rejects_what_decode_rejects() {
        let good = every_op();
        let mut cases = vec![
            good[..HEADER_BYTES - 1].to_vec(),
            good[..good.len() - 1].to_vec(),
        ];
        let mut magic = good.clone();
        magic[0] ^= 1;
        cases.push(magic);
        let mut op = good.clone();
        op[HEADER_BYTES] = 99;
        cases.push(op);
        for c in cases {
            let e = decode(&c).unwrap_err();
            assert_eq!(dump(&c), Err(e));
        }
    }

    #[test]
    fn dumps_a_polygon() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.polygon_runs(&[1.0, 2.0, 3.0, 4.0], &[], 9.0, 0x2C52823F);
        let text = dump(b.finish().bytes).unwrap();
        let want = "Polygon rgba=#2C52823F n=4 pts=(1.00,2.00) (3.00,4.00) (3.00,9.00) (1.00,9.00)";
        assert!(text.contains(want), "{text}");
    }

    #[test]
    fn dumps_an_arc() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.arc(5.0, 6.0, 1.0, 4.0, -1.5, 2.0, 0x2C5282FF);
        let text = dump(b.finish().bytes).unwrap();
        let want = "Arc rgba=#2C5282FF c=(5.00,6.00) r=(1.00,4.00) a=(-1.5000,2.0000)";
        assert!(text.contains(want), "{text}");
    }
}
