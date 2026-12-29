//! NaN-safe min/max pyramid and `query`, a pyramid-backed `scan` with identical output.

use super::scan::scan_xs;
use super::{Frame, LineMode, Sink, Window};
use crate::limits::MAX_SERIES_LEN;
use crate::xs::Xs;

/// Node slot with no finite sample under it. Indices are < MAX_SERIES_LEN < NONE.
const NONE: u32 = u32::MAX;

/// Children per node.
const FAN: usize = 16;

/// Min/max pyramid over y with `FAN` children per node: level k (k >= 1) holds, per full block of
/// `FAN`^k points, the indices of the block's finite min and max (`NONE` when the block has no finite
/// sample). Non-finite runs are kept as a sorted list so a column's first and last finite samples are
/// a binary search away. Built once per DATA change and extended on append; a query reads at most
/// 2 * (`FAN` - 1) nodes per level per pixel column.
// ponytail: stores u32 indices (about 0.5 B/pt over all levels) so emitted x is exact, plus the gap-run
// list (8 B per run of non-finite y, so up to about 4 B/pt when finite and non-finite alternate). A
// binary tree (fan-out 2) cost 8 B/pt and about 3x the build time at 5M points; FAN = 16 builds in one
// compare per sample at level 1.
#[derive(Default)]
pub struct Pyramid {
    levels: Vec<Vec<[u32; 2]>>, // levels[k-1][block] = [min_idx, max_idx] over FAN^k points
    gaps: Vec<[u32; 2]>,        // maximal runs of non-finite y, inclusive [start, end], ascending
    len: usize,
}

/// Records the non-finite samples of `y[from..to]` in `gaps`, joining a run that ends just before.
fn add_gaps(gaps: &mut Vec<[u32; 2]>, y: &[f32], from: usize, to: usize) {
    for (i, v) in y.iter().enumerate().take(to).skip(from) {
        if v.is_finite() {
            continue;
        }
        match gaps.last_mut() {
            Some(r) if r[1] as usize + 1 == i => r[1] = i as u32,
            _ => gaps.push([i as u32; 2]),
        }
    }
}

/// The better of two candidate indices (`NONE` loses); ties go to the lower index, like `scan`.
fn pick(y: &[f32], a: u32, b: u32, max: bool) -> u32 {
    let (Some(&ya), Some(&yb)) = (y.get(a as usize), y.get(b as usize)) else {
        return if a == NONE { b } else { a };
    };
    let better = if max { yb > ya } else { yb < ya };
    if better || (yb == ya && b < a) { b } else { a }
}

fn leaf(y: &[f32], i: usize) -> u32 {
    match y.get(i) {
        Some(v) if v.is_finite() => i as u32,
        _ => NONE,
    }
}

/// Indices of the finite min and max of one block that starts at sample `base`; the lower index wins a tie.
fn block_minmax_scalar(block: &[f32; FAN], base: u32) -> ([u32; 2], bool) {
    let (mut mn, mut mx) = (NONE, NONE);
    let (mut lo, mut hi) = (0.0f32, 0.0f32);
    let mut finite = true;
    for (j, &v) in block.iter().enumerate() {
        if !v.is_finite() {
            finite = false;
            continue;
        }
        let i = base + j as u32;
        if mn == NONE {
            (mn, mx, lo, hi) = (i, i, v, v);
        } else if v < lo {
            (mn, lo) = (i, v);
        } else if v > hi {
            (mx, hi) = (i, v);
        }
    }
    ([mn, mx], finite)
}

/// [`block_minmax_scalar`] with WASM SIMD: four loads, vector min and max, then the first lane equal to
/// each. A block with a non-finite sample takes the scalar path, which skips those samples.
#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
fn block_minmax(block: &[f32; FAN], base: u32) -> ([u32; 2], bool) {
    use core::arch::wasm32::*;
    let p = block.as_ptr().cast::<v128>();
    // SAFETY: the block is 16 f32, four whole v128; v128_load has no alignment requirement
    let v = unsafe {
        [
            v128_load(p),
            v128_load(p.add(1)),
            v128_load(p.add(2)),
            v128_load(p.add(3)),
        ]
    };
    let top = f32x4_splat(f32::MAX);
    let finite = |x: v128| f32x4_le(f32x4_abs(x), top);
    let ok = v128_and(
        v128_and(finite(v[0]), finite(v[1])),
        v128_and(finite(v[2]), finite(v[3])),
    );
    if !i32x4_all_true(ok) {
        return block_minmax_scalar(block, base);
    }
    let lo = f32x4_min(f32x4_min(v[0], v[1]), f32x4_min(v[2], v[3]));
    let hi = f32x4_max(f32x4_max(v[0], v[1]), f32x4_max(v[2], v[3]));
    let lo = f32x4_min(lo, i32x4_shuffle::<2, 3, 0, 1>(lo, lo));
    let lo = f32x4_min(lo, i32x4_shuffle::<1, 0, 3, 2>(lo, lo));
    let hi = f32x4_max(hi, i32x4_shuffle::<2, 3, 0, 1>(hi, hi));
    let hi = f32x4_max(hi, i32x4_shuffle::<1, 0, 3, 2>(hi, hi));
    // lane bits of the samples equal to the extreme, in sample order; its lowest set bit is the first
    let first = |t: v128| {
        let m = |x: v128| i32x4_bitmask(f32x4_eq(x, t)) as u32;
        base + (m(v[0]) | m(v[1]) << 4 | m(v[2]) << 8 | m(v[3]) << 12).trailing_zeros()
    };
    ([first(lo), first(hi)], true)
}

#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
fn block_minmax(block: &[f32; FAN], base: u32) -> ([u32; 2], bool) {
    block_minmax_scalar(block, base)
}

impl Pyramid {
    pub fn new(y: &[f32]) -> Self {
        let mut p = Pyramid::default();
        p.extend(y);
        p
    }

    /// Number of samples indexed. `query` uses the pyramid only when this equals `y.len()`.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Call after `y` grew by appending (existing values must be unchanged); a shorter `y`
    /// rebuilds from scratch. Only blocks that became full are computed: O(new points) amortized.
    /// A series longer than `MAX_SERIES_LEN` leaves the pyramid empty, so `query` falls back to `scan`.
    pub fn extend(&mut self, y: &[f32]) {
        if y.len() < self.len || y.len() > MAX_SERIES_LEN {
            *self = Pyramid::default();
        }
        if y.len() > MAX_SERIES_LEN {
            return;
        }
        // Gaps are found where level 1 already reads every sample: a block that is not all finite is
        // searched, and so is the tail that fills no block. Samples before `seen` were done before.
        let seen = self.len;
        // Level by level over slices: per-node lookups cost several times more than the compare under
        // opt-level "z", and a first build of 5M points is this loop.
        let (mut k, mut span) = (1, FAN); // span: points under one node of level k
        while y.len() >= span {
            if self.levels.len() < k {
                self.levels.push(Vec::new());
            }
            let want = y.len() / span;
            let (done, rest) = self.levels.split_at_mut(k - 1);
            let Some(cur) = rest.first_mut() else { break };
            let have = cur.len();
            cur.reserve(want.saturating_sub(have)); // amortized, so repeated appends stay O(new points)
            if k == 1 {
                let new = y.get(have * FAN..want * FAN).unwrap_or_default();
                for (b, block) in new.as_chunks::<FAN>().0.iter().enumerate() {
                    let base = (have + b) * FAN;
                    let (node, finite) = block_minmax(block, base as u32);
                    cur.push(node);
                    if !finite {
                        add_gaps(&mut self.gaps, y, base.max(seen), base + FAN);
                    }
                }
            } else {
                let prev = done.last().map_or(&[][..], Vec::as_slice);
                let new = prev.get(have * FAN..want * FAN).unwrap_or_default();
                for kids in new.as_chunks::<FAN>().0 {
                    let (mut mn, mut mx) = (NONE, NONE);
                    for c in kids {
                        (mn, mx) = (pick(y, mn, c[0], false), pick(y, mx, c[1], true));
                    }
                    cur.push([mn, mx]);
                }
            }
            k += 1;
            span = span.saturating_mul(FAN);
        }
        add_gaps(&mut self.gaps, y, (y.len() / FAN * FAN).max(seen), y.len());
        self.len = y.len();
    }

    /// Node `i` of level `k` (level 0 is the samples themselves).
    fn node(&self, y: &[f32], k: usize, i: usize) -> [u32; 2] {
        if k == 0 {
            return [leaf(y, i); 2];
        }
        self.levels
            .get(k - 1)
            .and_then(|l| l.get(i))
            .copied()
            .unwrap_or([NONE; 2])
    }

    /// (min_idx, max_idx) over the finite samples in [lo, hi), `NONE` when there are none.
    /// Walks the tree bottom-up: at each level the nodes before the first and after the last whole
    /// parent are taken one by one (under 2 * FAN), the whole parents are left to the level above.
    fn range(&self, y: &[f32], mut lo: usize, mut hi: usize) -> (u32, u32) {
        let (mut mn, mut mx) = (NONE, NONE);
        let mut take = |[a, b]: [u32; 2]| (mn, mx) = (pick(y, mn, a, false), pick(y, mx, b, true));
        let mut k = 0;
        while lo < hi {
            let (up_lo, up_hi) = (lo.div_ceil(FAN), hi / FAN);
            if up_lo >= up_hi {
                (lo..hi).for_each(|i| take(self.node(y, k, i)));
                break;
            }
            (lo..up_lo * FAN).for_each(|i| take(self.node(y, k, i)));
            (up_hi * FAN..hi).for_each(|i| take(self.node(y, k, i)));
            (lo, hi) = (up_lo, up_hi);
            k += 1;
        }
        (mn, mx)
    }

    /// The non-finite run containing `i`, if any.
    fn gap_at(&self, i: usize) -> Option<[u32; 2]> {
        let k = self.gaps.partition_point(|r| r[0] as usize <= i);
        let r = *self.gaps.get(k.checked_sub(1)?)?;
        (i <= r[1] as usize).then_some(r)
    }

    /// First and last finite sample in [a, b] (runs are maximal, so one step over a run suffices).
    pub(crate) fn ends(&self, a: usize, b: usize) -> (Option<usize>, Option<usize>) {
        let first = self.gap_at(a).map_or(Some(a), |r| Some(r[1] as usize + 1));
        let last = self
            .gap_at(b)
            .map_or(Some(b), |r| (r[0] as usize).checked_sub(1));
        (first.filter(|&i| i <= b), last.filter(|&i| i >= a))
    }

    /// Min and max of the finite values in `y[lo..hi]` (`hi` clamped to `y.len()`); `None` if there
    /// are none. Uses the tree when it matches `y`, else a linear pass.
    pub fn visible_minmax(&self, y: &[f32], lo: usize, hi: usize) -> Option<(f32, f32)> {
        let hi = hi.min(y.len());
        if lo >= hi {
            return None;
        }
        if self.len != y.len() {
            return y.get(lo..hi)?.iter().filter(|v| v.is_finite()).fold(
                None,
                |acc, &v| match acc {
                    None => Some((v, v)),
                    Some((a, b)) => Some((a.min(v), b.max(v))),
                },
            );
        }
        let (mn, mx) = self.range(y, lo, hi);
        Some((*y.get(mn as usize)?, *y.get(mx as usize)?))
    }
}

/// `scan` backed by a pyramid: same contract and, for finite sorted x and y values that map to finite
/// pixels, the same `out` and `breaks`. Reads O(log n) per pixel column instead of every sample.
/// Falls back to `scan` when `pyr.len() != y.len()` (stale pyramid) and when no reduction is needed.
/// Candidates that do not map to finite pixels (non-finite x, overflowing coordinates) are dropped,
/// so the output stays finite and within `scan`'s bound.
pub fn query<'a>(
    pyr: &Pyramid,
    x: impl Into<Xs<'a>>,
    y: &[f32],
    w: &Window,
    mode: LineMode,
    out: &mut Vec<f32>,
    breaks: &mut Vec<u32>,
) -> usize {
    query_xs(pyr, x.into(), y, w, mode, out, breaks)
}

fn query_xs(
    pyr: &Pyramid,
    x: Xs<'_>,
    y: &[f32],
    w: &Window,
    mode: LineMode,
    out: &mut Vec<f32>,
    breaks: &mut Vec<u32>,
) -> usize {
    let f = match Frame::new(x, y, w) {
        Some(f) if pyr.len() == y.len() && f.reduced() => f,
        _ => return scan_xs(x, y, w, mode, out, breaks),
    };
    let mut sink = Sink::new(out, breaks);
    for col in 0..f.width {
        let (a, b) = f.column(col);
        let (mn, mx) = pyr.range(y, a, b + 1);
        let (first, last) = if mode == LineMode::M4 && mn != NONE {
            pyr.ends(a, b)
        } else {
            (None, None)
        };
        let some = |i: u32| (i != NONE).then_some(i as usize);
        f.emit_column(&mut sink, mode, [first, some(mn), some(mx), last]);
    }
    sink.points()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downsample::scan;
    use crate::limits::MAX_WIDTH_PX;
    use proptest::prelude::*;

    fn series(n: usize, seed: u32) -> (Vec<f64>, Vec<f32>) {
        // pseudo-random, tie-free; odd n exercises partial blocks
        let mut s = seed;
        let y = (0..n)
            .map(|i| {
                s = s.wrapping_mul(1664525).wrapping_add(1013904223);
                (s >> 8) as f32 / 16_777_216.0 + i as f32 * 1e-9
            })
            .collect();
        ((0..n).map(|i| i as f64).collect(), y)
    }

    fn win(x0: f64, x1: f64, width_px: usize) -> Window {
        Window {
            x0,
            x1,
            width_px,
            height_px: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            ox: 0.0,
            oy: 0.0,
        }
    }

    type Out = (Vec<f32>, Vec<u32>, usize);

    #[test]
    fn y_range_wider_than_f32_still_draws() {
        let n = 1000;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let y: Vec<f32> = (0..n).map(|i| [-3e38, 0.0, 3e38, 1e38][i % 4]).collect();
        let w = Window {
            y_min: -3e38,
            y_max: 3e38,
            ..win(0.0, (n - 1) as f64, 50)
        };
        for m in [LineMode::MinMax, LineMode::M4] {
            let (q, s) = both(&Pyramid::new(&y), &x, &y, &w, m);
            assert_eq!(q, s);
            let (out, breaks, pts) = q;
            assert!(pts >= 100 && breaks.is_empty(), "{pts} points, {breaks:?}");
            let (lo, hi) = out
                .iter()
                .skip(1)
                .step_by(2)
                .fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
            assert_eq!((lo, hi), (0.0, 100.0));
        }
    }

    fn both(p: &Pyramid, x: &[f64], y: &[f32], w: &Window, m: LineMode) -> (Out, Out) {
        let (mut o, mut b, mut o2, mut b2) = (vec![], vec![], vec![], vec![]);
        let n = query(p, x, y, w, m, &mut o, &mut b);
        let n2 = scan(x, y, w, m, &mut o2, &mut b2);
        ((o, b, n), (o2, b2, n2))
    }

    #[test]
    fn extend_equals_rebuild() {
        let (_, y) = series(70_001, 7);
        let mut p = Pyramid::new(&y[..1]);
        for cut in [2, 3, 100, 4_097, 33_333, 70_001] {
            p.extend(&y[..cut]);
            assert_eq!(
                p.levels,
                Pyramid::new(&y[..cut]).levels,
                "after appending to {cut}"
            );
        }
    }

    /// The maximal runs of non-finite samples, the slow way.
    fn runs(y: &[f32]) -> Vec<[u32; 2]> {
        let mut r: Vec<[u32; 2]> = vec![];
        for (i, _) in y.iter().enumerate().filter(|(_, v)| !v.is_finite()) {
            match r.last_mut() {
                Some(l) if l[1] as usize + 1 == i => l[1] = i as u32,
                _ => r.push([i as u32; 2]),
            }
        }
        r
    }

    #[test]
    fn extend_equals_rebuild_with_nans() {
        let (_, mut y) = series(70_001, 9);
        for (i, v) in y.iter_mut().enumerate() {
            if i % 7 == 0 || (500..900).contains(&i) || (4_090..4_100).contains(&i) || i == 70_000 {
                *v = f32::NAN;
            }
        }
        let mut p = Pyramid::new(&[]);
        // cuts inside a block, on a block edge, inside a run and just after one
        for cut in [
            1, 2, 3, 15, 16, 17, 100, 499, 500, 501, 899, 900, 901, 4_093, 4_097, 33_333, 69_999,
            70_000, 70_001,
        ] {
            p.extend(&y[..cut]);
            assert_eq!(p.gaps, runs(&y[..cut]), "gaps at {cut}");
            let r = Pyramid::new(&y[..cut]);
            assert_eq!(
                (&p.levels, &p.gaps, p.len()),
                (&r.levels, &r.gaps, cut),
                "at {cut}"
            );
        }
        // a shorter y rebuilds from scratch
        p.extend(&y[..50]);
        let r = Pyramid::new(&y[..50]);
        assert_eq!((&p.levels, &p.gaps, p.len()), (&r.levels, &r.gaps, 50));
    }

    #[test]
    fn nan_poison_regression() {
        let n = 10_000;
        let (x, mut y) = series(n, 3);
        y[0] = f32::NAN;
        y[5_000] = 100.0;
        let p = Pyramid::new(&y);
        for m in [LineMode::MinMax, LineMode::M4] {
            let (q, s) = both(&p, &x, &y, &win(0.0, (n - 1) as f64, 100), m);
            assert!(q.0.iter().all(|v| v.is_finite()));
            assert!(q.0.chunks(2).any(|p| p[1] == 0.0), "spike dropped");
            assert_eq!(q, s);
        }
    }

    #[test]
    fn stale_pyramid_falls_back_to_scan() {
        let (x, y) = series(20_000, 5);
        let p = Pyramid::new(&y[..1_000]);
        for m in [LineMode::MinMax, LineMode::M4] {
            let (q, s) = both(&p, &x, &y, &win(0.0, 19_999.0, 64), m);
            assert_eq!(q, s);
        }
    }

    #[test]
    fn visible_minmax_skips_gaps() {
        let y = [f32::NAN, 3.0, 1.0, f32::NAN, 7.0];
        let p = Pyramid::new(&y);
        assert_eq!(p.visible_minmax(&y, 0, 5), Some((1.0, 7.0)));
        assert_eq!(p.visible_minmax(&y, 3, 4), None);
        assert_eq!(p.visible_minmax(&y, 2, 2), None);
        assert_eq!(p.visible_minmax(&y, 4, 1), None);
        assert_eq!(p.visible_minmax(&y, 0, 99), Some((1.0, 7.0)));
        let nan = [f32::NAN; 9];
        assert_eq!(Pyramid::new(&nan).visible_minmax(&nan, 0, 9), None);
        // stale pyramid: still correct, via a linear pass
        assert_eq!(
            Pyramid::new(&y[..2]).visible_minmax(&y, 0, 5),
            Some((1.0, 7.0))
        );
    }

    /// The SIMD block pass picks what the scalar one picks, ties and signed zeros included.
    #[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
    #[test]
    fn simd_block_matches_scalar() {
        let specials = [
            0.0,
            -0.0,
            1.0,
            -1.0,
            f32::MAX,
            f32::MIN,
            f32::MIN_POSITIVE,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
        ];
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for round in 0..200_000u32 {
            let mut block = [0.0f32; FAN];
            // three kinds of block: random, few distinct values (ties), and with specials mixed in
            for v in &mut block {
                let r = next();
                *v = match round % 3 {
                    0 => (r % 2001) as f32 / 10.0 - 100.0,
                    1 => (r % 3) as f32,
                    _ => match r % 8 {
                        0 => specials[(r >> 8) as usize % specials.len()],
                        _ => (r >> 8) as f32 % 7.0,
                    },
                };
            }
            let base = (next() % 1000) as u32 * FAN as u32;
            assert_eq!(
                block_minmax(&block, base),
                block_minmax_scalar(&block, base),
                "{block:?}"
            );
        }
    }

    #[test]
    fn keeps_spike_anywhere() {
        let n = 100_000;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        // sweep positions, including ones near column/block edges
        for pos in [
            0usize, 1, 15, 16, 17, 62, 63, 64, 65, 255, 256, 257, 4_095, 4_096, 77_777, 99_998,
            99_999,
        ] {
            let mut y = vec![0.0f32; n];
            y[pos] = 100.0;
            let p = Pyramid::new(&y);
            for m in [LineMode::MinMax, LineMode::M4] {
                let (q, s) = both(&p, &x, &y, &win(0.0, (n - 1) as f64, 800), m);
                assert!(
                    q.0.chunks(2).any(|p| p[1] == 0.0),
                    "spike at {pos} dropped ({m:?})"
                );
                assert_eq!(q, s);
            }
        }
    }

    proptest! {
        #[test]
        fn query_equals_scan(
            v in (0usize..5000, prop::sample::select(vec![0u32, 1, 30, 100]))
                .prop_flat_map(|(n, d)| prop::collection::vec(any::<(u16, u8)>(), n..=n).prop_map(move |v| {
                    v.iter().map(|&(a, r)| {
                        if d == 100 || (r as u32 * 100 / 256) < d { f32::NAN } else { a as f32 / 655.35 }
                    }).collect::<Vec<f32>>()
                })),
            x0 in -50.0f64..5050.0, span in 0.5f64..6000.0, wpx in 1usize..300, m4 in any::<bool>(),
        ) {
            let x: Vec<f64> = (0..v.len()).map(|i| i as f64).collect();
            let p = Pyramid::new(&v);
            let mode = if m4 { LineMode::M4 } else { LineMode::MinMax };
            let (q, s) = both(&p, &x, &v, &win(x0, x0 + span, wpx), mode);
            prop_assert_eq!(q, s);
        }

        #[test]
        fn query_is_total_and_bounded(
            x in prop::collection::vec(any::<f64>(), 0..300),
            y in prop::collection::vec(prop_oneof![any::<f32>(), Just(f32::NAN), Just(f32::INFINITY)], 0..300),
            x0 in any::<f64>(), x1 in any::<f64>(), wpx in any::<usize>(),
            h in any::<f32>(), ymin in any::<f32>(), ymax in any::<f32>(),
            ox in any::<f32>(), oy in any::<f32>(), m4 in any::<bool>(),
        ) {
            let w = Window { x0, x1, width_px: wpx, height_px: h, y_min: ymin, y_max: ymax, ox, oy };
            let mode = if m4 { LineMode::M4 } else { LineMode::MinMax };
            let p = Pyramid::new(&y);
            let (mut o, mut b) = (vec![], vec![]);
            let n = query(&p, &x, &y, &w, mode, &mut o, &mut b);
            prop_assert_eq!(o.len(), n * 2);
            prop_assert!(o.iter().all(|v| v.is_finite()));
            let cap = if m4 { 4 } else { 2 } * wpx.min(MAX_WIDTH_PX);
            prop_assert!(n <= cap);
            prop_assert!(b.windows(2).all(|p| p[0] < p[1]) && b.iter().all(|&k| k >= 1 && (k as usize) < n));
        }
    }
}
