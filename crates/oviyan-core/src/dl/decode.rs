//! Reference reader for display list v0 (`docs/display-list-format.md`). Native players mirror
//! it. Validates the whole list first and returns nothing for a rejected list.

use super::ops::*;
use crate::DISPLAY_LIST_VERSION;

#[derive(Debug, Clone, PartialEq)]
pub struct Header {
    pub version: u32,
    pub n_ops: u32,
    pub n_floats: u32,
    pub n_ints: u32,
    pub text_bytes: u32,
    pub flags: u32,
    pub epoch: u32,
    pub width: f32,
    pub height: f32,
    pub dpr: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    ClipRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    },
    Restore,
    RectBatch {
        radius: f32,
        rects: Vec<[f32; 4]>,
        rgba: Vec<u32>,
    },
    FillRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        rgba: u32,
    },
    Line {
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stroke_w: f32,
        rgba: u32,
        dash_id: u32,
    },
    Polyline {
        stroke_w: f32,
        rgba: u32,
        dash_id: u32,
        flags: u32,
        points: Vec<f32>,
    },
    Polygon {
        rgba: u32,
        points: Vec<f32>,
    },
    Arc {
        cx: f32,
        cy: f32,
        r_inner: f32,
        r_outer: f32,
        start: f32,
        end: f32,
        rgba: u32,
    },
    Text {
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
        font_id: u32,
        flags: u32,
        text: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    pub header: Header,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    Truncated,
    BadMagic,
    UnsupportedVersion(u32),
    UnknownOpcode(u8),
    CursorMismatch,
    UnbalancedClip,
    NonFiniteFloat,
    TextOutOfBounds,
    BadUtf8,
    TrailingBytes,
}

/// Little-endian `u32` words of `b` (a trailing partial word is ignored).
fn words(b: &[u8]) -> impl Iterator<Item = u32> + '_ {
    b.as_chunks::<4>().0.iter().map(|c| u32::from_le_bytes(*c))
}

fn finite(f: &[f32]) -> Result<(), DecodeError> {
    if f.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(DecodeError::NonFiniteFloat)
    }
}

/// Validates and decodes one list. Checks, in order: length >= 48, magic, version, total length,
/// opcode operand counts, clip balance, finite floats (header size too), text bounds and UTF-8,
/// and that the float and int cursors end exactly at the header counts.
pub fn decode(bytes: &[u8]) -> Result<Decoded, DecodeError> {
    use DecodeError::*;
    let (head, body) = bytes.split_first_chunk::<HEADER_BYTES>().ok_or(Truncated)?;
    let mut hw = [0u32; HEADER_WORDS];
    hw.iter_mut().zip(words(head)).for_each(|(d, s)| *d = s);
    let [
        magic,
        version,
        n_ops,
        n_floats,
        n_ints,
        text_bytes,
        flags,
        epoch,
        w,
        h,
        dpr,
        _reserved,
    ] = hw;
    if magic != MAGIC {
        return Err(BadMagic);
    }
    if version != DISPLAY_LIST_VERSION {
        return Err(UnsupportedVersion(version));
    }

    // Section sizes; every later allocation is bounded by `bytes.len()` through this check.
    let (n_ops, n_floats, n_ints, n_text) = (
        n_ops as usize,
        n_floats as usize,
        n_ints as usize,
        text_bytes as usize,
    );
    let sizes = (|| {
        let ops = n_ops.checked_next_multiple_of(4)?;
        let floats = n_floats.checked_mul(4)?;
        let ints = n_ints.checked_mul(4)?;
        let text = n_text.checked_next_multiple_of(4)?;
        let total = ops
            .checked_add(floats)?
            .checked_add(ints)?
            .checked_add(text)?;
        Some((ops, floats, total))
    })();
    let (ops_len, floats_len) = match sizes {
        None => return Err(Truncated),
        Some((_, _, total)) if body.len() < total => return Err(Truncated),
        Some((_, _, total)) if body.len() > total => return Err(TrailingBytes),
        Some((o, f, _)) => (o, f),
    };
    let (op_sec, rest) = body.split_at_checked(ops_len).ok_or(Truncated)?;
    let (float_sec, rest) = rest.split_at_checked(floats_len).ok_or(Truncated)?;
    let (int_sec, text_sec) = rest.split_at_checked(4 * n_ints).ok_or(Truncated)?;
    let codes = op_sec.get(..n_ops).ok_or(Truncated)?;
    let blob = text_sec.get(..n_text).ok_or(Truncated)?;
    let floats: Vec<f32> = words(float_sec).map(f32::from_bits).collect();
    let ints: Vec<u32> = words(int_sec).collect();

    let (mut fc, mut ic, mut depth, mut text_total) = (0usize, 0usize, 0usize, 0usize);
    let mut ops = Vec::with_capacity(codes.len());
    for &code in codes {
        spec(code).ok_or(UnknownOpcode(code))?;
        let (nf, ni) =
            operand_counts(code, ints.get(ic..).unwrap_or_default()).ok_or(CursorMismatch)?;
        let f_end = fc.checked_add(nf).ok_or(CursorMismatch)?;
        let i_end = ic.checked_add(ni).ok_or(CursorMismatch)?;
        let f = floats.get(fc..f_end).ok_or(CursorMismatch)?;
        let i = ints.get(ic..i_end).ok_or(CursorMismatch)?;
        (fc, ic) = (f_end, i_end);
        if code == OP_RESTORE {
            depth = depth.checked_sub(1).ok_or(UnbalancedClip)?;
        }
        finite(f)?;
        ops.push(match (code, f, i) {
            (OP_CLIP_RECT, &[x, y, w, h], _) => {
                depth += 1; // bounded by the op count
                Op::ClipRect { x, y, w, h }
            }
            (OP_RESTORE, _, _) => Op::Restore,
            (OP_FILL_RECT, &[x, y, w, h, radius], &[rgba]) => Op::FillRect {
                x,
                y,
                w,
                h,
                radius,
                rgba,
            },
            (OP_RECT_BATCH, &[radius, ref rects @ ..], &[_, ref rgba @ ..]) => Op::RectBatch {
                radius,
                rects: rects.as_chunks::<4>().0.to_vec(),
                rgba: rgba.to_vec(),
            },
            (OP_LINE, &[x0, y0, x1, y1, stroke_w], &[rgba, dash_id]) => Op::Line {
                x0,
                y0,
                x1,
                y1,
                stroke_w,
                rgba,
                dash_id,
            },
            (OP_POLYLINE, &[stroke_w, ref points @ ..], &[_, rgba, dash_id, flags]) => {
                Op::Polyline {
                    stroke_w,
                    rgba,
                    dash_id,
                    flags,
                    points: points.to_vec(),
                }
            }
            (OP_POLYGON, points, &[_, rgba]) => Op::Polygon {
                rgba,
                points: points.to_vec(),
            },
            (OP_ARC, &[cx, cy, r_inner, r_outer, start, end], &[rgba]) => Op::Arc {
                cx,
                cy,
                r_inner,
                r_outer,
                start,
                end,
                rgba,
            },
            (OP_TEXT, &[x, y, size], &[rgba, font_id, off, len, flags]) => {
                let (off, len) = (off as usize, len as usize);
                // Builder ranges never overlap, so their lengths sum to at most text_bytes; this
                // bounds the decoded text by the input size (overlapping ranges would not be).
                text_total = text_total
                    .checked_add(len)
                    .filter(|&t| t <= n_text)
                    .ok_or(TextOutOfBounds)?;
                let bytes = off
                    .checked_add(len)
                    .and_then(|end| blob.get(off..end))
                    .ok_or(TextOutOfBounds)?;
                let text = core::str::from_utf8(bytes).map_err(|_| BadUtf8)?.to_owned();
                Op::Text {
                    x,
                    y,
                    size,
                    rgba,
                    font_id,
                    flags,
                    text,
                }
            }
            // unreachable: operand_counts matches the patterns above
            _ => return Err(CursorMismatch),
        });
    }
    if depth != 0 {
        return Err(UnbalancedClip);
    }
    let (width, height, dpr) = (f32::from_bits(w), f32::from_bits(h), f32::from_bits(dpr));
    finite(&[width, height, dpr])?;
    if fc != floats.len() || ic != ints.len() {
        return Err(CursorMismatch);
    }
    Ok(Decoded {
        header: Header {
            version,
            n_ops: n_ops as u32,
            n_floats: n_floats as u32,
            n_ints: n_ints as u32,
            text_bytes,
            flags,
            epoch,
            width,
            height,
            dpr,
        },
        ops,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::Builder;
    use proptest::prelude::*;

    fn set_word(b: &mut [u8], i: usize, v: u32) {
        b[4 * i..4 * i + 4].copy_from_slice(&v.to_le_bytes());
    }

    fn word(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes(b[4 * i..4 * i + 4].try_into().unwrap())
    }

    /// Word index of the first float, int and the byte offset of the text blob.
    fn offsets(b: &[u8]) -> (usize, usize, usize) {
        let f0 = (HEADER_BYTES + word(b, 2) as usize).div_ceil(4);
        let i0 = f0 + word(b, 3) as usize;
        (f0, i0, 4 * (i0 + word(b, 4) as usize))
    }

    fn build(f: impl FnOnce(&mut Builder)) -> Vec<u8> {
        let mut b = Builder::new();
        b.reset(100.0, 50.0, 2.0);
        f(&mut b);
        b.finish().to_owned()
    }

    fn every_op() -> Vec<u8> {
        build(|b| {
            b.clip_rect(0.0, 1.0, 100.0, 50.0);
            b.fill_rect(1.0, 2.0, 3.0, 4.0, 0.5, 0x11223344);
            b.line(0.0, 0.0, 10.0, 10.0, 1.5, 0xFF, 0);
            b.polyline_runs(&[0.0, 0.0, 1.0, 2.0, 3.0, 4.0], &[], 2.0, 0xAB, 0);
            b.polyline_runs(&[5.0, 6.0], &[], 2.0, 0xAB, 0);
            b.text(
                1.0,
                2.0,
                12.0,
                0xCC,
                7,
                HAlign::Center,
                VAlign::Baseline,
                "hi",
            );
            b.text(3.0, 4.0, 10.0, 0xDD, 1, HAlign::Left, VAlign::Top, "தமிழ்");
            b.restore();
        })
    }

    #[test]
    fn non_latin_text_round_trips_byte_for_byte() {
        let rows: Vec<&str> = include_str!("../../tests/fixtures/non-latin.txt")
            .lines()
            .map(|l| l.split_once('\t').expect("name<TAB>text").1)
            .collect();
        let bytes = build(|b| {
            for (i, text) in rows.iter().enumerate() {
                b.text(
                    1.0,
                    i as f32,
                    10.0,
                    0xFF,
                    0,
                    HAlign::Left,
                    VAlign::Top,
                    text,
                );
            }
        });
        let d = decode(&bytes).unwrap();
        let got: Vec<&str> = d
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(got, rows);
        assert_eq!(
            d.header.text_bytes as usize,
            rows.iter().map(|t| t.len()).sum::<usize>()
        );
    }

    #[test]
    fn builder_output_round_trips() {
        let d = decode(&every_op()).unwrap();
        assert_eq!(
            d.header,
            Header {
                version: 0,
                n_ops: 8,
                n_floats: 4 + 5 + 5 + 7 + 5 + 3 + 3,
                n_ints: 1 + 2 + 4 + 4 + 5 + 5,
                text_bytes: 17,
                flags: 0,
                epoch: 0,
                width: 100.0,
                height: 50.0,
                dpr: 2.0,
            }
        );
        let center = text_flags(HAlign::Center, VAlign::Baseline, Dir::Auto);
        assert_eq!(
            d.ops,
            vec![
                Op::ClipRect {
                    x: 0.0,
                    y: 1.0,
                    w: 100.0,
                    h: 50.0
                },
                Op::FillRect {
                    x: 1.0,
                    y: 2.0,
                    w: 3.0,
                    h: 4.0,
                    radius: 0.5,
                    rgba: 0x11223344
                },
                Op::Line {
                    x0: 0.0,
                    y0: 0.0,
                    x1: 10.0,
                    y1: 10.0,
                    stroke_w: 1.5,
                    rgba: 0xFF,
                    dash_id: 0
                },
                Op::Polyline {
                    stroke_w: 2.0,
                    rgba: 0xAB,
                    dash_id: 0,
                    flags: 0,
                    points: vec![0.0, 0.0, 1.0, 2.0, 3.0, 4.0],
                },
                Op::Polyline {
                    stroke_w: 2.0,
                    rgba: 0xAB,
                    dash_id: 0,
                    flags: POLY_ROUND_CAPS,
                    points: vec![5.0, 6.0, 5.0, 6.0],
                },
                Op::Text {
                    x: 1.0,
                    y: 2.0,
                    size: 12.0,
                    rgba: 0xCC,
                    font_id: 7,
                    flags: center,
                    text: "hi".into()
                },
                Op::Text {
                    x: 3.0,
                    y: 4.0,
                    size: 10.0,
                    rgba: 0xDD,
                    font_id: 1,
                    flags: 0,
                    text: "தமிழ்".into()
                },
                Op::Restore,
            ]
        );
        let empty = decode(&build(|_| {})).unwrap();
        assert!(empty.ops.is_empty());
    }

    #[test]
    fn rejects_bad_magic() {
        let mut b = every_op();
        b[0] ^= 1;
        assert_eq!(decode(&b), Err(DecodeError::BadMagic));
    }

    #[test]
    fn rejects_future_version() {
        let mut b = every_op();
        set_word(&mut b, 1, 1);
        assert_eq!(decode(&b), Err(DecodeError::UnsupportedVersion(1)));
    }

    #[test]
    fn rejects_unknown_opcode() {
        let mut b = every_op();
        b[HEADER_BYTES + 1] = 99;
        assert_eq!(decode(&b), Err(DecodeError::UnknownOpcode(99)));
    }

    #[test]
    fn rejects_truncated_at_every_length() {
        let b = every_op();
        for n in 0..b.len() {
            assert!(decode(&b[..n]).is_err(), "prefix {n}");
        }
        let mut long = b.clone();
        long.extend_from_slice(&[0; 4]);
        assert_eq!(decode(&long), Err(DecodeError::TrailingBytes));
    }

    #[test]
    fn rejects_unbalanced_restore() {
        let b = build(|b| {
            b.clip_rect(0.0, 0.0, 1.0, 1.0);
            b.restore();
            b.restore();
        });
        assert_eq!(decode(&b), Err(DecodeError::UnbalancedClip));
    }

    #[test]
    fn rejects_unclosed_clip() {
        let b = build(|b| b.clip_rect(0.0, 0.0, 1.0, 1.0));
        assert_eq!(decode(&b), Err(DecodeError::UnbalancedClip));
    }

    #[test]
    fn rejects_nan_float() {
        let mut b = every_op();
        let (f0, _, _) = offsets(&b);
        set_word(&mut b, f0 + 5, f32::NAN.to_bits()); // FillRect x
        assert_eq!(decode(&b), Err(DecodeError::NonFiniteFloat));
        let mut b = every_op();
        set_word(&mut b, 10, f32::INFINITY.to_bits()); // header dpr
        assert_eq!(decode(&b), Err(DecodeError::NonFiniteFloat));
    }

    fn one_text(s: &str) -> Vec<u8> {
        build(|b| b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, s))
    }

    #[test]
    fn rejects_text_out_of_bounds() {
        let mut b = one_text("hi");
        let (_, i0, _) = offsets(&b);
        set_word(&mut b, i0 + 3, 3); // text_len past the 2-byte blob
        assert_eq!(decode(&b), Err(DecodeError::TextOutOfBounds));
        set_word(&mut b, i0 + 2, u32::MAX); // text_off far past the blob
        assert_eq!(decode(&b), Err(DecodeError::TextOutOfBounds));
    }

    #[test]
    fn rejects_overlapping_text_past_text_bytes() {
        let mut b = build(|b| {
            b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, "ab");
            b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, "cd");
        });
        let (_, i0, _) = offsets(&b);
        // both ops read the whole 4-byte blob: each range is in bounds, the sum (8) is not
        set_word(&mut b, i0 + 3, 4);
        set_word(&mut b, i0 + 7, 0);
        set_word(&mut b, i0 + 8, 4);
        assert_eq!(decode(&b), Err(DecodeError::TextOutOfBounds));
    }

    #[test]
    fn rejects_header_with_huge_counts() {
        let mut b = build(|_| {});
        for i in 2..6 {
            set_word(&mut b, i, u32::MAX);
        }
        assert_eq!(b.len(), HEADER_BYTES);
        assert_eq!(decode(&b), Err(DecodeError::Truncated));
    }

    #[test]
    fn rejects_invalid_utf8() {
        let mut b = one_text("hi");
        let (_, _, t0) = offsets(&b);
        b[t0 + 1] = 0xFF;
        assert_eq!(decode(&b), Err(DecodeError::BadUtf8));
        // a range that splits a multi-byte char
        let mut b = one_text("த");
        let (_, i0, _) = offsets(&b);
        set_word(&mut b, i0 + 3, 2);
        assert_eq!(decode(&b), Err(DecodeError::BadUtf8));
    }

    #[test]
    fn rejects_unconsumed_float() {
        let mut b = build(|b| b.fill_rect(1.0, 2.0, 3.0, 4.0, 0.0, 0xFF));
        let (_, i0, _) = offsets(&b);
        b.splice(4 * i0..4 * i0, 1.0f32.to_le_bytes());
        let n_floats = word(&b, 3);
        set_word(&mut b, 3, n_floats + 1);
        assert_eq!(decode(&b), Err(DecodeError::CursorMismatch));
    }

    #[derive(Debug, Clone)]
    enum Call {
        Clip([f32; 4]),
        Restore,
        Fill([f32; 5], u32),
        Line([f32; 5], u32, u32),
        Poly(Vec<f32>, Vec<u32>, f32, u32, u32),
        Text([f32; 3], u32, u32, HAlign, VAlign, String),
        Flag(u32),
    }

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            any::<f32>(),
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::NEG_INFINITY),
            Just(f32::MAX),
            Just(-f32::MAX),
        ]
    }

    fn call() -> impl Strategy<Value = Call> {
        use prop::num::f32::{NEGATIVE, NORMAL, POSITIVE, SUBNORMAL, ZERO};
        let finite = POSITIVE | NEGATIVE | NORMAL | SUBNORMAL | ZERO;
        let f = any_f32;
        let s = prop::collection::vec(any::<char>(), 0..8).prop_map(String::from_iter);
        let h = prop::sample::select(vec![HAlign::Left, HAlign::Center, HAlign::Right]);
        let v = prop::sample::select(vec![
            VAlign::Top,
            VAlign::Middle,
            VAlign::Baseline,
            VAlign::Bottom,
        ]);
        prop_oneof![
            [finite; 4].prop_map(Call::Clip),
            Just(Call::Restore),
            ([f(), f(), f(), f(), f()], any::<u32>()).prop_map(|(a, c)| Call::Fill(a, c)),
            ([f(), f(), f(), f(), f()], any::<u32>(), any::<u32>())
                .prop_map(|(a, c, d)| Call::Line(a, c, d)),
            (
                prop::collection::vec(f(), 0..16),
                prop::collection::vec(0u32..10, 0..4),
                f(),
                any::<u32>(),
                any::<u32>()
            )
                .prop_map(|(p, mut br, w, c, d)| {
                    br.sort_unstable();
                    Call::Poly(p, br, w, c, d)
                }),
            ([f(), f(), f()], any::<u32>(), any::<u32>(), h, v, s)
                .prop_map(|(a, c, font, h, v, s)| Call::Text(a, c, font, h, v, s)),
            (0u32..5).prop_map(|i| Call::Flag(1 << i)),
        ]
    }

    /// A list with a valid magic, version and length-consistent header but random counts, opcode
    /// bytes (mostly known codes), operands and text, so the per-op paths run.
    fn shaped_list() -> impl Strategy<Value = Vec<u8>> {
        let code = prop_oneof![
            4 => prop::sample::select(OPS.iter().map(|s| s.code).collect::<Vec<_>>()),
            1 => any::<u8>(),
        ];
        let float = prop_oneof![
            8 => (-1e4f32..1e4).prop_map(f32::to_bits),
            1 => any::<u32>(),
        ];
        let int = prop_oneof![4 => 0u32..12, 1 => any::<u32>()];
        (
            prop::collection::vec(code, 0..12),
            prop::collection::vec(float, 0..48),
            prop::collection::vec(int, 0..48),
            prop::collection::vec(any::<u8>(), 0..24),
            any::<u32>(),
            [any::<u32>(), any::<u32>(), any::<u32>()],
        )
            .prop_map(|(ops, floats, ints, text, flags, size)| {
                let head = [
                    MAGIC,
                    DISPLAY_LIST_VERSION,
                    ops.len() as u32,
                    floats.len() as u32,
                    ints.len() as u32,
                    text.len() as u32,
                    flags,
                    0,
                    size[0],
                    size[1],
                    size[2],
                    0,
                ];
                let mut b: Vec<u8> = head.iter().flat_map(|w| w.to_le_bytes()).collect();
                b.extend_from_slice(&ops);
                b.resize(b.len().next_multiple_of(4), 0);
                b.extend(floats.iter().chain(&ints).flat_map(|w| w.to_le_bytes()));
                b.extend_from_slice(&text);
                b.resize(b.len().next_multiple_of(4), 0);
                b
            })
    }

    proptest! {
        #[test]
        fn decode_is_total_on_shaped_lists(bytes in shaped_list()) {
            // the header always passes the length rule, so any error comes from the op checks
            match decode(&bytes) {
                Ok(d) => prop_assert_eq!(d.ops.len(), word(&bytes, 2) as usize),
                Err(e) => prop_assert!(!matches!(e, DecodeError::Truncated | DecodeError::BadMagic | DecodeError::UnsupportedVersion(_) | DecodeError::TrailingBytes), "{:?}", e),
            }
        }

        #[test]
        fn decode_never_panics_on_random_bytes(
            bytes in prop::collection::vec(any::<u8>(), 0..512),
            at in any::<prop::sample::Index>(),
            byte in any::<u8>(),
        ) {
            let _ = decode(&bytes);
            let mut b = every_op();
            let i = at.index(b.len());
            b[i] = byte;
            let _ = decode(&b);
        }

        #[test]
        fn builder_output_always_decodes(
            size in [any_f32(), any_f32(), any_f32()],
            calls in prop::collection::vec(call(), 0..24),
        ) {
            let mut b = Builder::new();
            b.reset(size[0], size[1], size[2]);
            let mut depth = 0u32;
            for c in calls {
                match c {
                    Call::Clip([x, y, w, h]) => {
                        b.clip_rect(x, y, w, h);
                        depth += 1;
                    }
                    Call::Restore if depth > 0 => {
                        b.restore();
                        depth -= 1;
                    }
                    Call::Restore => {}
                    Call::Fill([x, y, w, h, r], c) => b.fill_rect(x, y, w, h, r, c),
                    Call::Line([x0, y0, x1, y1, w], c, d) => b.line(x0, y0, x1, y1, w, c, d),
                    Call::Poly(p, br, w, c, d) => b.polyline_runs(&p, &br, w, c, d),
                    Call::Text([x, y, sz], c, font, h, v, s) => b.text(x, y, sz, c, font, h, v, &s),
                    Call::Flag(fl) => b.set_flag(fl),
                }
            }
            for _ in 0..depth {
                b.restore();
            }
            let bytes = b.finish().to_owned();
            let d = decode(&bytes);
            prop_assert!(d.is_ok(), "{:?}", d);
            prop_assert_eq!(d.unwrap().ops.len(), word(&bytes, 2) as usize);
        }
    }

    #[test]
    fn a_polygon_is_each_run_closed_down_to_the_base() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        // the lone point after the gap fills nothing
        let pts = [1.0, 2.0, 3.0, 4.0, f32::NAN, 0.0, 5.0, 6.0];
        b.polygon_runs(&pts, &[], 9.0, 0x2C52823F);
        let d = decode(b.finish().bytes).unwrap();
        assert_eq!(
            d.ops,
            vec![Op::Polygon {
                rgba: 0x2C52823F,
                points: vec![1.0, 2.0, 3.0, 4.0, 3.0, 9.0, 1.0, 9.0],
            }]
        );
        assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn a_polygon_with_a_non_finite_base_is_dropped() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.polygon_runs(&[1.0, 2.0, 3.0, 4.0], &[], f32::NAN, 0xFF);
        let d = decode(b.finish().bytes).unwrap();
        assert!(d.ops.is_empty());
        assert_ne!(d.header.flags & FLAG_DROPPED_OPS, 0);
    }

    #[test]
    fn rect_batch_round_trips() {
        let rects = [[1.0, 2.0, 6.0, 6.0], [7.0, 8.0, 6.0, 6.0]];
        let d = decode(&build(|b| b.rect_batch(3.0, &rects, 0x2C52_82FF))).unwrap();
        let op = Op::RectBatch {
            radius: 3.0,
            rects: rects.to_vec(),
            rgba: vec![0x2C52_82FF; 2],
        };
        assert_eq!(d.ops, vec![op]);
        assert_eq!(operand_counts(OP_RECT_BATCH, &[2]), Some((9, 3)));
    }

    #[test]
    fn empty_and_bad_rect_batches_write_nothing() {
        let d = decode(&build(|b| b.rect_batch(3.0, &[], 1))).unwrap();
        assert!(d.ops.is_empty() && d.header.flags == 0);
        let nan = [[0.0, 0.0, f32::NAN, 1.0]];
        let d = decode(&build(|b| b.rect_batch(3.0, &nan, 1))).unwrap();
        assert!(d.ops.is_empty());
        assert_eq!(d.header.flags, FLAG_DROPPED_OPS);
    }

    #[test]
    fn rect_batch_count_past_its_section_is_rejected() {
        let mut bytes = build(|b| b.rect_batch(3.0, &[[0.0; 4]], 1));
        let (_, i0, _) = offsets(&bytes);
        set_word(&mut bytes, i0, 2);
        assert_eq!(decode(&bytes), Err(DecodeError::CursorMismatch));
        set_word(&mut bytes, i0, u32::MAX);
        assert_eq!(decode(&bytes), Err(DecodeError::CursorMismatch));
    }

    #[test]
    fn an_arc_round_trips_with_its_limits() {
        use core::f32::consts::TAU;
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.arc(5.0, 6.0, 1.0, 4.0, -1.0, 2.0, 0x2C5282FF);
        b.arc(5.0, 6.0, -1.0, -2.0, 0.0, 9.0, 1);
        b.arc(5.0, 6.0, 8.0, 4.0, 0.0, 1.0, 2);
        let ops = decode(b.finish().bytes).unwrap().ops;
        let arc = |r_inner, r_outer, start, end, rgba| Op::Arc {
            cx: 5.0,
            cy: 6.0,
            r_inner,
            r_outer,
            start,
            end,
            rgba,
        };
        let want = [
            arc(1.0, 4.0, -1.0, 2.0, 0x2C5282FF),
            arc(0.0, 0.0, 0.0, TAU, 1),
            arc(4.0, 4.0, 0.0, 1.0, 2),
        ];
        assert_eq!(ops, want);
    }

    #[test]
    fn a_bad_arc_is_dropped() {
        for [cx, r, start, end] in [
            [f32::NAN, 1.0, 0.0, 1.0],
            [0.0, f32::INFINITY, 0.0, 1.0],
            [0.0, 1.0, 1.0, 0.5],
        ] {
            let mut b = Builder::new();
            b.reset(10.0, 10.0, 1.0);
            b.arc(cx, 0.0, 0.0, r, start, end, 1);
            let list = decode(b.finish().bytes).unwrap();
            assert!(list.ops.is_empty());
            assert_ne!(list.header.flags & crate::dl::ops::FLAG_DROPPED_OPS, 0);
        }
    }
}
