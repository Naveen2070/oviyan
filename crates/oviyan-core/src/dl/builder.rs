//! Builds one display-list arena. See `docs/display-list-format.md`.

use super::ops::*;
use crate::DISPLAY_LIST_VERSION;
use crate::limits::{MAX_SECTION_LEN, MAX_TEXT_BYTES};

/// Records ops into reusable section buffers; `finish` assembles the arena. Ops with a
/// non-finite operand, or that would push a section past `MAX_SECTION_LEN` (the text blob past
/// `MAX_TEXT_BYTES`), are dropped and set `FLAG_DROPPED_OPS`. ClipRect/Restore balance is the
/// caller's job.
#[derive(Default)]
pub struct Builder {
    ops: Vec<u8>,
    floats: Vec<f32>,
    ints: Vec<u32>,
    text: Vec<u8>,
    arena: Vec<u8>,
    flags: u32,
    size: [f32; 3],
}

/// A finished list. Valid until the next `reset` or `finish`.
pub struct ListView<'a> {
    pub bytes: &'a [u8],
}

impl ListView<'_> {
    pub fn to_owned(&self) -> Vec<u8> {
        self.bytes.to_vec()
    }
}

fn finite_or_zero(v: f32) -> f32 {
    if v.is_finite() { v } else { 0.0 }
}

/// Radius, stroke width and text size: a finite negative becomes 0; a non-finite value passes
/// through so the op is dropped.
fn non_neg(v: f32) -> f32 {
    if v.is_finite() {
        if v > 0.0 {
            v
        } else {
            0.0 // negatives and -0.0 alike, so the stored bits are canonical
        }
    } else {
        v
    }
}

fn pad4(buf: &mut Vec<u8>) {
    buf.resize(buf.len().next_multiple_of(4), 0);
}

impl Builder {
    pub fn new() -> Builder {
        Builder::default()
    }

    /// Clears every section and the flags, keeps capacity. A non-finite size is stored as 0.
    pub fn reset(&mut self, width: f32, height: f32, dpr: f32) {
        self.ops.clear();
        self.floats.clear();
        self.ints.clear();
        self.text.clear();
        self.arena.clear();
        self.flags = 0;
        self.size = [width, height, dpr].map(finite_or_zero);
    }

    pub fn set_flag(&mut self, flag: u32) {
        self.flags |= flag;
    }

    /// Whether any op has been left out since `reset`.
    pub(crate) fn dropped(&self) -> bool {
        self.flags & FLAG_DROPPED_OPS != 0
    }

    fn fits(&self, floats: usize, ints: usize) -> bool {
        self.ops.len() < MAX_SECTION_LEN
            && self.floats.len().saturating_add(floats) <= MAX_SECTION_LEN
            && self.ints.len().saturating_add(ints) <= MAX_SECTION_LEN
    }

    /// Floats and ints still free in their sections.
    pub(crate) fn room(&self) -> (usize, usize) {
        (
            MAX_SECTION_LEN.saturating_sub(self.floats.len()),
            MAX_SECTION_LEN.saturating_sub(self.ints.len()),
        )
    }

    fn drop_op(&mut self) {
        self.flags |= FLAG_DROPPED_OPS;
    }

    /// Pushes one fixed-size op, or drops it.
    fn push(&mut self, code: u8, floats: &[f32], ints: &[u32]) {
        if !floats.iter().all(|f| f.is_finite()) || !self.fits(floats.len(), ints.len()) {
            return self.drop_op();
        }
        self.ops.push(code);
        self.floats.extend_from_slice(floats);
        self.ints.extend_from_slice(ints);
    }

    pub fn clip_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.push(OP_CLIP_RECT, &[x, y, w, h], &[]);
    }

    pub fn restore(&mut self) {
        self.push(OP_RESTORE, &[], &[]);
    }

    /// A slice of a ring, clockwise from `start` to `end` in radians (0 is +x). Radii are clamped
    /// to 0 or more, the inner one to the outer, and the sweep to one turn. A non-finite value or
    /// `end < start` drops the op.
    #[allow(clippy::too_many_arguments)]
    pub fn arc(
        &mut self,
        cx: f32,
        cy: f32,
        r_inner: f32,
        r_outer: f32,
        start: f32,
        end: f32,
        rgba: u32,
    ) {
        use core::f32::consts::TAU;
        // checked here too: the clamps below would hide a non-finite radius or end
        if ![r_inner, r_outer, start, end].iter().all(|v| v.is_finite()) || end < start {
            return self.drop_op();
        }
        let r_outer = non_neg(r_outer);
        let r_inner = non_neg(r_inner).min(r_outer);
        let end = if end - start > TAU { start + TAU } else { end };
        self.push(OP_ARC, &[cx, cy, r_inner, r_outer, start, end], &[rgba]);
    }

    /// Negative `w`/`h` are normalised so the stored `w, h >= 0`.
    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, rgba: u32) {
        let (x, w) = if w < 0.0 { (x + w, -w) } else { (x, w) };
        let (y, h) = if h < 0.0 { (y + h, -h) } else { (y, h) };
        self.push(OP_FILL_RECT, &[x, y, w, h, non_neg(radius)], &[rgba]);
    }

    /// One RectBatch of `rects` (`x, y, w, h`), all in `rgba` with one corner `radius`; nothing
    /// for no rectangles. A non-finite value or no room drops the whole batch.
    pub fn rect_batch(&mut self, radius: f32, rects: &[[f32; 4]], rgba: u32) {
        self.batch(radius, rects, std::iter::repeat(rgba));
    }

    /// `rect_batch` with one colour per rectangle; unequal lengths drop the batch.
    pub fn rect_batch_colored(&mut self, radius: f32, rects: &[[f32; 4]], colours: &[u32]) {
        if rects.len() != colours.len() {
            return self.drop_op();
        }
        self.batch(radius, rects, colours.iter().copied());
    }

    fn batch(&mut self, radius: f32, rects: &[[f32; 4]], colours: impl Iterator<Item = u32>) {
        if rects.is_empty() {
            return;
        }
        let radius = non_neg(radius);
        let floats = rects.len().saturating_mul(4).saturating_add(1);
        let finite = radius.is_finite() && rects.as_flattened().iter().all(|f| f.is_finite());
        if !finite || !self.fits(floats, rects.len().saturating_add(1)) {
            return self.drop_op();
        }
        self.ops.push(OP_RECT_BATCH);
        self.floats.push(radius);
        self.floats.extend_from_slice(rects.as_flattened());
        // len < MAX_SECTION_LEN, fits in u32
        self.ints.push(rects.len() as u32);
        self.ints.extend(colours.take(rects.len()));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        stroke_w: f32,
        rgba: u32,
        dash_id: u32,
    ) {
        self.push(
            OP_LINE,
            &[x0, y0, x1, y1, non_neg(stroke_w)],
            &[rgba, dash_id],
        );
    }

    /// `points` are x,y pairs (a trailing odd float is ignored). `breaks` are ascending point
    /// indices where a new run starts (as produced by `downsample`); non-finite points also split
    /// runs. Each run becomes one Polyline; a one-point run is stored as two identical points with
    /// `POLY_ROUND_CAPS`; empty runs are never emitted. Any split sets `FLAG_HAD_GAPS`.
    pub fn polyline_runs(
        &mut self,
        points: &[f32],
        breaks: &[u32],
        stroke_w: f32,
        rgba: u32,
        dash_id: u32,
    ) {
        if !stroke_w.is_finite() {
            return self.drop_op();
        }
        let stroke_w = non_neg(stroke_w);
        let style = [rgba, dash_id];
        self.runs(points, breaks, |b, start, end| {
            b.poly_run(points, start, end, stroke_w, style);
        });
    }

    /// Fills each run of `points` (split as in `polyline_runs`) down or up to `base_y`: the run,
    /// then `base_y` under its last and first x, as one Polygon. A run of one point fills nothing.
    pub fn polygon_runs(&mut self, points: &[f32], breaks: &[u32], base_y: f32, rgba: u32) {
        if !base_y.is_finite() {
            return self.drop_op();
        }
        self.runs(points, breaks, |b, start, end| {
            let Some(run) = points.get(2 * start..2 * end) else {
                return;
            };
            let (Some(&first_x), Some(&[last_x, _])) = (run.first(), run.last_chunk::<2>()) else {
                return;
            };
            if run.len() < 4 {
                return;
            }
            let count = run.len() / 2 + 2;
            if !b.fits(2 * count, 2) {
                return b.drop_op();
            }
            b.ops.push(OP_POLYGON);
            b.floats.extend_from_slice(run);
            b.floats
                .extend_from_slice(&[last_x, base_y, first_x, base_y]);
            // count <= MAX_SECTION_LEN, fits in u32
            b.ints.extend_from_slice(&[count as u32, rgba]);
        });
    }

    /// Calls `emit` with each run `[start, end)` of finite points; a run may be empty.
    fn runs(
        &mut self,
        points: &[f32],
        breaks: &[u32],
        mut emit: impl FnMut(&mut Builder, usize, usize),
    ) {
        let mut next_break = breaks.iter().map(|&b| b as usize).peekable();
        let mut start = 0;
        let mut split = false;
        for (i, p) in points.as_chunks::<2>().0.iter().enumerate() {
            while next_break.next_if(|&b| b < i).is_some() {}
            let at_break = next_break.next_if_eq(&i).is_some();
            if !(p[0].is_finite() && p[1].is_finite()) {
                emit(self, start, i);
                start = i + 1;
                split = true;
            } else if at_break && i > start {
                emit(self, start, i);
                start = i;
                split = true;
            }
        }
        emit(self, start, points.len() / 2);
        // per the format spec HAD_GAPS means "a split happened", even if a split-off run was dropped
        if split {
            self.flags |= FLAG_HAD_GAPS;
        }
    }

    /// Emits points `[start, end)` (all finite) as one Polyline.
    fn poly_run(
        &mut self,
        points: &[f32],
        start: usize,
        end: usize,
        stroke_w: f32,
        [rgba, dash_id]: [u32; 2],
    ) {
        let Some(run) = points.get(2 * start..2 * end) else {
            return; // empty run (start >= end)
        };
        let (count, caps) = match run.len() {
            0 => return,
            2 => (2, POLY_ROUND_CAPS),
            n => (n / 2, 0),
        };
        if !self.fits(1 + 2 * count, 4) {
            return self.drop_op();
        }
        self.ops.push(OP_POLYLINE);
        self.floats.push(stroke_w);
        self.floats.extend_from_slice(run);
        if caps != 0 {
            self.floats.extend_from_slice(run);
        }
        // count <= MAX_SECTION_LEN, fits in u32
        self.ints
            .extend_from_slice(&[count as u32, rgba, dash_id, caps]);
    }

    /// Text in direction `Dir::Auto`. The blob stores the UTF-8 bytes, not NUL-terminated.
    #[allow(clippy::too_many_arguments)]
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        rgba: u32,
        font_id: u32,
        h: HAlign,
        v: VAlign,
        s: &str,
    ) {
        let off = self.text.len();
        if off.saturating_add(s.len()) > MAX_TEXT_BYTES {
            return self.drop_op();
        }
        let flags = text_flags(h, v, Dir::Auto);
        // off + len <= MAX_TEXT_BYTES, fits in u32
        let before = self.ops.len();
        self.push(
            OP_TEXT,
            &[x, y, non_neg(size)],
            &[rgba, font_id, off as u32, s.len() as u32, flags],
        );
        if self.ops.len() > before {
            self.text.extend_from_slice(s.as_bytes());
        }
    }

    /// Assembles header, opcodes (padded to 4), floats, ints and text (padded to 4), little-endian.
    pub fn finish(&mut self) -> ListView<'_> {
        let a = &mut self.arena;
        a.clear();
        // every section length <= MAX_SECTION_LEN or MAX_TEXT_BYTES, fits in u32
        let [w, h, dpr] = self.size;
        let header = [
            MAGIC,
            DISPLAY_LIST_VERSION,
            self.ops.len() as u32,
            self.floats.len() as u32,
            self.ints.len() as u32,
            self.text.len() as u32,
            self.flags,
            0, // epoch
            w.to_bits(),
            h.to_bits(),
            dpr.to_bits(),
            0, // reserved
        ];
        debug_assert_eq!(header.len(), HEADER_WORDS);
        a.extend(header.iter().flat_map(|v| v.to_le_bytes()));
        a.extend_from_slice(&self.ops);
        pad4(a);
        a.extend(self.floats.iter().flat_map(|v| v.to_le_bytes()));
        a.extend(self.ints.iter().flat_map(|v| v.to_le_bytes()));
        a.extend_from_slice(&self.text);
        pad4(a);
        ListView { bytes: a }
    }

    #[cfg(test)]
    pub(crate) fn capacities(&self) -> (usize, usize, usize, usize) {
        (
            self.ops.capacity(),
            self.floats.capacity(),
            self.ints.capacity(),
            self.text.capacity(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(b: &[u8], i: usize) -> u32 {
        u32::from_le_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]])
    }

    fn header(b: &[u8]) -> Vec<u32> {
        (0..HEADER_WORDS).map(|i| word(b, i)).collect()
    }

    /// Opcode bytes, floats and ints of a finished list.
    fn sections(b: &[u8]) -> (Vec<u8>, Vec<f32>, Vec<u32>) {
        let h = header(b);
        let (n_ops, n_f, n_i) = (h[2] as usize, h[3] as usize, h[4] as usize);
        let ops = b[HEADER_BYTES..HEADER_BYTES + n_ops].to_vec();
        let f0 = (HEADER_BYTES + n_ops).div_ceil(4);
        let floats = (0..n_f).map(|i| f32::from_bits(word(b, f0 + i))).collect();
        let ints = (0..n_i).map(|i| word(b, f0 + n_f + i)).collect();
        (ops, floats, ints)
    }

    #[test]
    fn empty_list_has_valid_header() {
        let mut b = Builder::new();
        b.reset(100.0, 50.0, 2.0);
        let v = b.finish();
        assert_eq!(v.bytes.len(), 48);
        assert_eq!(
            header(v.bytes),
            [
                MAGIC,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                100f32.to_bits(),
                50f32.to_bits(),
                2f32.to_bits(),
                0
            ]
        );
        assert_eq!(v.to_owned(), v.bytes.to_vec());
    }

    #[test]
    fn arena_layout_matches_header_counts() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.clip_rect(0.0, 0.0, 10.0, 10.0);
        b.line(0.0, 0.0, 1.0, 1.0, 1.0, 0x000000FF, 0);
        b.text(
            1.0,
            2.0,
            12.0,
            0xFF,
            7,
            HAlign::Center,
            VAlign::Baseline,
            "hi",
        );
        let v = b.finish();
        assert_eq!(v.bytes.len(), 132);
        let h = header(v.bytes);
        assert_eq!(&h[2..6], &[3, 12, 7, 2]);
        let (ops, floats, ints) = sections(v.bytes);
        assert_eq!(ops, [3, 20, 30]);
        assert_eq!(floats[9..], [1.0, 2.0, 12.0]);
        let flags = text_flags(HAlign::Center, VAlign::Baseline, Dir::Auto);
        assert_eq!(ints, [0x000000FF, 0, 0xFF, 7, 0, 2, flags]);
        assert_eq!(&v.bytes[128..130], b"hi");
    }

    #[test]
    fn polyline_single_point_gets_round_caps_and_two_points() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.polyline_runs(&[1.0, 2.0], &[], 1.5, 0xAB, 0);
        let (ops, floats, ints) = sections(b.finish().bytes);
        assert_eq!(ops, [OP_POLYLINE]);
        assert_eq!(floats, [1.5, 1.0, 2.0, 1.0, 2.0]);
        assert_eq!(ints, [2, 0xAB, 0, POLY_ROUND_CAPS]);
    }

    #[test]
    fn polyline_runs_split_and_non_finite_are_gaps() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        // points 0..3 | 3, NaN, 5, 6
        #[rustfmt::skip]
        let pts = [0.0, 0.0, 1.0, 1.0, 2.0, 2.0,
                   3.0, 3.0, f32::NAN, 4.0, 5.0, 5.0, 6.0, 6.0];
        b.polyline_runs(&pts, &[3], 1.0, 0xFF, 0);
        let v = b.finish();
        assert_eq!(header(v.bytes)[6] & FLAG_HAD_GAPS, FLAG_HAD_GAPS);
        assert_eq!(header(v.bytes)[6] & FLAG_DROPPED_OPS, 0);
        let (ops, floats, ints) = sections(v.bytes);
        assert_eq!(ops, [OP_POLYLINE; 3]);
        assert_eq!(
            ints,
            [3, 0xFF, 0, 0, 2, 0xFF, 0, POLY_ROUND_CAPS, 2, 0xFF, 0, 0]
        );
        assert_eq!(floats.len(), 7 + 5 + 5);
        assert!(floats.iter().all(|f| f.is_finite()));

        // all-gap and empty input emit nothing
        b.reset(10.0, 10.0, 1.0);
        b.polyline_runs(&[f32::NAN, 0.0], &[0, 1], 1.0, 0, 0);
        b.polyline_runs(&[], &[], 1.0, 0, 0);
        assert_eq!(header(b.finish().bytes)[2], 0);
    }

    #[test]
    fn non_finite_scalar_op_is_dropped_and_flagged() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.line(f32::NAN, 0.0, 1.0, 1.0, 1.0, 0, 0);
        b.clip_rect(0.0, f32::INFINITY, 1.0, 1.0);
        b.polyline_runs(&[0.0, 0.0, 1.0, 1.0], &[], f32::NAN, 0, 0);
        b.text(0.0, 0.0, f32::NAN, 0, 0, HAlign::Left, VAlign::Top, "x");
        let v = b.finish();
        let h = header(v.bytes);
        assert_eq!(&h[2..6], &[0, 0, 0, 0]);
        assert_eq!(h[6], FLAG_DROPPED_OPS);
        assert_eq!(v.bytes.len(), 48);
    }

    #[test]
    fn negative_zero_operands_are_stored_as_positive_zero() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.fill_rect(0.0, 0.0, 1.0, 1.0, -0.0, 0);
        b.line(0.0, 0.0, 1.0, 1.0, -0.0, 0, 0);
        b.text(0.0, 0.0, -0.0, 0, 0, HAlign::Left, VAlign::Top, "x");
        let v = b.finish();
        let (_, floats, _) = sections(v.bytes);
        // radius, line stroke, text size
        for i in [4, 9, 12] {
            assert_eq!(floats[i].to_bits(), 0, "float {i}");
        }
    }

    #[test]
    fn negative_radius_stroke_and_size_clamp_to_zero() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.fill_rect(0.0, 0.0, 1.0, 1.0, -2.0, 0);
        b.line(0.0, 0.0, 1.0, 1.0, -1.0, 0, 0);
        b.polyline_runs(&[0.0, 0.0, 1.0, 1.0], &[], -1.5, 0, 0);
        b.text(0.0, 0.0, -12.0, 0, 0, HAlign::Left, VAlign::Top, "x");
        let v = b.finish();
        assert_eq!(header(v.bytes)[6], 0);
        let (_, floats, _) = sections(v.bytes);
        // radius, line stroke, polyline stroke, text size
        assert_eq!([floats[4], floats[9], floats[10], floats[17]], [0.0; 4]);
        // non-finite negatives are still dropped
        b.reset(10.0, 10.0, 1.0);
        b.fill_rect(0.0, 0.0, 1.0, 1.0, f32::NEG_INFINITY, 0);
        b.line(0.0, 0.0, 1.0, 1.0, f32::NEG_INFINITY, 0, 0);
        b.polyline_runs(&[0.0, 0.0, 1.0, 1.0], &[], f32::NEG_INFINITY, 0, 0);
        b.text(
            0.0,
            0.0,
            f32::NEG_INFINITY,
            0,
            0,
            HAlign::Left,
            VAlign::Top,
            "x",
        );
        let h = header(b.finish().bytes);
        assert_eq!((h[2], h[6]), (0, FLAG_DROPPED_OPS));
    }

    #[test]
    fn fill_rect_normalizes_negative_size() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.fill_rect(10.0, 20.0, -4.0, -6.0, 1.0, 0x11223344);
        b.fill_rect(-3e38, 0.0, -3e38, 1.0, 0.0, 0); // x + w overflows: dropped
        let v = b.finish();
        let (ops, floats, ints) = sections(v.bytes);
        assert_eq!(ops, [OP_FILL_RECT]);
        assert_eq!(floats, [6.0, 14.0, 4.0, 6.0, 1.0]);
        assert_eq!(ints, [0x11223344]);
        assert_eq!(header(v.bytes)[6], FLAG_DROPPED_OPS);
    }

    #[test]
    fn text_blob_is_utf8_bytes_not_nul_terminated() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, "a");
        b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, "தமிழ்");
        let v = b.finish();
        let h = header(v.bytes);
        assert_eq!(h[5], 16);
        let (_, _, ints) = sections(v.bytes);
        assert_eq!((ints[7], ints[8]), (1, 15)); // second op: text_off, text_len
        let blob = &v.bytes[v.bytes.len() - 16..];
        assert_eq!(&blob[1..], "தமிழ்".as_bytes());
        assert!(!blob.contains(&0));
    }

    #[test]
    fn text_over_cap_is_dropped_and_flagged() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        let big = "x".repeat(MAX_TEXT_BYTES);
        b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, &big);
        assert_eq!(header(b.finish().bytes)[6], 0);
        b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, "y");
        let v = b.finish();
        let h = header(v.bytes);
        assert_eq!(h[2], 1);
        assert_eq!(h[5] as usize, MAX_TEXT_BYTES);
        assert_eq!(h[6], FLAG_DROPPED_OPS);
    }

    #[test]
    fn section_cap_drops_ops() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        let pts = vec![1.0f32; MAX_SECTION_LEN]; // 2^21 points: 2^22 + 1 floats
        b.polyline_runs(&pts, &[], 1.0, 0, 0);
        let h = header(b.finish().bytes);
        assert_eq!(h[2], 0);
        assert_eq!(h[6], FLAG_DROPPED_OPS);
    }

    #[test]
    fn set_flag_and_header_sanitizes_size() {
        let mut b = Builder::new();
        b.reset(f32::NAN, f32::INFINITY, 2.0);
        b.set_flag(FLAG_CLAMPED);
        b.set_flag(FLAG_TRUNCATED_TICKS);
        let h = header(b.finish().bytes);
        assert_eq!(h[6], FLAG_CLAMPED | FLAG_TRUNCATED_TICKS);
        assert_eq!((h[8], h[9], h[10]), (0, 0, 2f32.to_bits()));
    }

    #[test]
    fn reset_keeps_capacity() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        b.polyline_runs(&[0.0; 64], &[], 1.0, 0, 0);
        b.text(0.0, 0.0, 12.0, 0, 0, HAlign::Left, VAlign::Top, "hello");
        let _ = b.finish();
        let caps = b.capacities();
        assert!(caps.0 > 0 && caps.1 > 0 && caps.2 > 0 && caps.3 > 0);
        b.reset(10.0, 10.0, 1.0);
        assert_eq!(b.capacities(), caps);
        assert_eq!(b.finish().bytes.len(), 48);
    }

    #[test]
    fn rect_batch_colored_writes_each_colour_and_drops_unequal_lengths() {
        let mut b = Builder::new();
        b.reset(10.0, 10.0, 1.0);
        let rects = [[0.0, 0.0, 1.0, 1.0], [1.0, 0.0, 1.0, 1.0]];
        b.rect_batch_colored(0.0, &rects, &[1, 2]);
        b.rect_batch_colored(0.0, &rects, &[1]);
        b.rect_batch_colored(0.0, &[], &[]);
        let d = crate::dl::decode(b.finish().bytes).unwrap();
        assert_eq!(d.ops.len(), 1);
        assert!(matches!(&d.ops[0], crate::dl::Op::RectBatch { rgba, .. } if rgba == &[1, 2]));
        assert!(d.header.flags & crate::dl::ops::FLAG_DROPPED_OPS != 0);
    }
}
