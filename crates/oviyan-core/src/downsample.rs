//! Min/max-per-pixel-column downsampling. Port of the v0.0 TS spike (packages/bench-v0/src/downsample.ts).

/// Maps the visible x-range [x0, x1] to pixels and writes (px, py) pairs into `out`.
/// `out` needs capacity >= width_px * 4. Returns the number of points written.
#[allow(clippy::too_many_arguments)]
pub fn minmax(
    x: &[f64],
    y: &[f32],
    x0: f64,
    x1: f64,
    width_px: usize,
    height_px: f32,
    y_min: f32,
    y_max: f32,
    out: &mut [f32],
) -> usize {
    if width_px == 0 || height_px <= 0.0 || x1 <= x0 || x.is_empty() {
        return 0;
    }
    debug_assert_eq!(x.len(), y.len());

    let start = x.partition_point(|&v| v < x0).saturating_sub(1);
    let end = x.partition_point(|&v| v < x1).min(x.len() - 1);
    if end < start {
        return 0;
    }
    let count = end - start + 1;

    let x_scale = width_px as f64 / (x1 - x0);
    let range = y_max - y_min;
    let y_scale = height_px / if range == 0.0 { 1.0 } else { range };
    let mut o = 0;
    let mut push = |i: usize| {
        out[o] = ((x[i] - x0) * x_scale) as f32;
        out[o + 1] = height_px - (y[i] - y_min) * y_scale;
        o += 2;
    };

    if count <= width_px * 2 {
        (start..=end).for_each(&mut push);
        return o / 2;
    }

    let step = count as f64 / width_px as f64;
    for col in 0..width_px {
        let b_start = start + (col as f64 * step) as usize;
        let b_end = end.min((start + ((col + 1) as f64 * step) as usize).saturating_sub(1));
        if b_start > b_end {
            continue;
        }
        let (mut min_i, mut max_i) = (b_start, b_start);
        for i in b_start..=b_end {
            if y[i] < y[min_i] {
                min_i = i;
            }
            if y[i] > y[max_i] {
                max_i = i;
            }
        }
        let (first, second) = if min_i < max_i {
            (min_i, max_i)
        } else {
            (max_i, min_i)
        };
        push(first);
        if second != first {
            push(second);
        }
    }
    o / 2
}

/// Largest-Triangle-Three-Buckets. Picks `threshold` of the (x, y) points that best preserve line shape.
/// Writes data-space (x, y) pairs into `out` (capacity >= threshold * 2). Returns points written.
/// For static series; use `minmax` for streaming/zoomed views (LTTB buckets shift as data grows).
pub fn lttb(x: &[f64], y: &[f32], threshold: usize, out: &mut [f64]) -> usize {
    let n = x.len();
    if n == 0 || threshold == 0 {
        return 0;
    }
    if threshold >= n || threshold < 3 {
        let k = if threshold >= n { n } else { threshold.min(n) };
        // threshold < 3: keep endpoints only (or first point)
        let idx: Vec<usize> = if threshold >= n {
            (0..n).collect()
        } else if k == 1 {
            vec![0]
        } else {
            vec![0, n - 1]
        };
        for (j, &i) in idx.iter().enumerate() {
            out[j * 2] = x[i];
            out[j * 2 + 1] = y[i] as f64;
        }
        return idx.len();
    }

    let mut o = 0;
    let mut put = |i: usize| {
        out[o] = x[i];
        out[o + 1] = y[i] as f64;
        o += 2;
    };
    put(0);
    let every = (n - 2) as f64 / (threshold - 2) as f64;
    let mut a = 0usize;
    for i in 0..threshold - 2 {
        // average of next bucket
        let ns = ((i + 1) as f64 * every) as usize + 1;
        let ne = (((i + 2) as f64 * every) as usize + 1).min(n);
        let (mut ax, mut ay) = (0.0, 0.0);
        for j in ns..ne {
            ax += x[j];
            ay += y[j] as f64;
        }
        let len = (ne - ns) as f64;
        let (ax, ay) = (ax / len, ay / len);

        let cs = (i as f64 * every) as usize + 1;
        let ce = ns;
        let (px, py) = (x[a], y[a] as f64);
        let (mut best, mut best_area) = (cs, -1.0);
        for j in cs..ce {
            let area = ((px - ax) * (y[j] as f64 - py) - (px - x[j]) * (ay - py)).abs();
            if area > best_area {
                best_area = area;
                best = j;
            }
        }
        put(best);
        a = best;
    }
    put(n - 1);
    o / 2
}

/// Min/max pyramid over y: level k (k >= 1) holds, per full block of 2^k points, the indices of the
/// block's min and max. Built once per DATA change and extended on append; a query then reads about
/// one block per pixel column instead of scanning every point in it.
// ponytail: stores u32 indices (8 B/pt total) so emitted x is exact; fan-out is 2, an 8/16-ary tree
// would build faster if build time shows up in profiles.
#[derive(Default)]
pub struct Pyramid {
    levels: Vec<Vec<[u32; 2]>>, // levels[k-1][block] = [min_idx, max_idx]
}

impl Pyramid {
    pub fn new(y: &[f32]) -> Self {
        let mut p = Pyramid::default();
        p.extend(y);
        p
    }

    /// Call after `y` grew by appending (existing values must be unchanged).
    /// Only blocks that became full are computed: O(new points) amortized.
    pub fn extend(&mut self, y: &[f32]) {
        let mut k = 1;
        while y.len() >> k > 0 {
            if self.levels.len() < k {
                self.levels.push(Vec::new());
            }
            for b in self.levels[k - 1].len()..(y.len() >> k) {
                let node = if k == 1 {
                    let (i, j) = (2 * b, 2 * b + 1);
                    [
                        if y[j] < y[i] { j } else { i } as u32,
                        if y[j] > y[i] { j } else { i } as u32,
                    ]
                } else {
                    let prev = &self.levels[k - 2];
                    let (l, r) = (prev[2 * b], prev[2 * b + 1]);
                    [
                        if y[r[0] as usize] < y[l[0] as usize] {
                            r[0]
                        } else {
                            l[0]
                        },
                        if y[r[1] as usize] > y[l[1] as usize] {
                            r[1]
                        } else {
                            l[1]
                        },
                    ]
                };
                self.levels[k - 1].push(node);
            }
            k += 1;
        }
    }

    /// (min_idx, max_idx) over raw indices [lo, hi), exact. Requires lo < hi. Ties go to the lower index.
    /// Walks the tree bottom-up: O(log n), touching at most two nodes per level.
    fn range(&self, y: &[f32], mut lo: usize, mut hi: usize) -> (usize, usize) {
        let (mut mn, mut mx) = (usize::MAX, usize::MAX);
        let mut take = |a: usize, b: usize| {
            if mn == usize::MAX || y[a] < y[mn] || (y[a] == y[mn] && a < mn) {
                mn = a;
            }
            if mx == usize::MAX || y[b] > y[mx] || (y[b] == y[mx] && b < mx) {
                mx = b;
            }
        };
        let mut k = 0;
        while lo < hi {
            if lo & 1 == 1 {
                match k {
                    0 => take(lo, lo),
                    _ => take(
                        self.levels[k - 1][lo][0] as usize,
                        self.levels[k - 1][lo][1] as usize,
                    ),
                }
                lo += 1;
            }
            if hi & 1 == 1 {
                hi -= 1;
                match k {
                    0 => take(hi, hi),
                    _ => take(
                        self.levels[k - 1][hi][0] as usize,
                        self.levels[k - 1][hi][1] as usize,
                    ),
                }
            }
            lo >>= 1;
            hi >>= 1;
            k += 1;
        }
        (mn, mx)
    }
}

/// M4 downsampling (first, min, max, last per pixel column) using a `Pyramid`. Exact: the per-column
/// min/max equal a linear scan of that column. Writes (px, py) pairs in x order; `out` needs
/// capacity >= width_px * 8. Returns points written.
///
/// `m4 = false` drops first/last and emits only min/max (<= 2 points per column). Prefer that when many
/// charts share a screen: M4's extra vertices made a 20-sparkline dashboard drop 22-31% of frames on an
/// Intel UHD desktop (canvas raster cost) while min/max dropped ~0%. M4 only fixes sub-pixel gaps between columns.
// ponytail: tree walk costs O(log n) per column. A single-level "mip" scan was considered but its
// blocks straddle column edges, which breaks x order and drops edge spikes; revisit only if profiling asks.
#[allow(clippy::too_many_arguments)]
pub fn m4_pyramid(
    m4: bool,
    pyr: &Pyramid,
    x: &[f64],
    y: &[f32],
    x0: f64,
    x1: f64,
    width_px: usize,
    height_px: f32,
    y_min: f32,
    y_max: f32,
    out: &mut [f32],
) -> usize {
    if width_px == 0 || height_px <= 0.0 || x1 <= x0 || x.is_empty() {
        return 0;
    }
    let start = x.partition_point(|&v| v < x0).saturating_sub(1);
    let end = x.partition_point(|&v| v < x1).min(x.len() - 1);
    if end < start {
        return 0;
    }
    let count = end - start + 1;
    if count <= width_px * 2 || pyr.levels.is_empty() {
        return minmax(x, y, x0, x1, width_px, height_px, y_min, y_max, out);
    }

    let x_scale = width_px as f64 / (x1 - x0);
    let range = y_max - y_min;
    let y_scale = height_px / if range == 0.0 { 1.0 } else { range };
    let mut o = 0;
    let mut push = |i: usize| {
        out[o] = ((x[i] - x0) * x_scale) as f32;
        out[o + 1] = height_px - (y[i] - y_min) * y_scale;
        o += 2;
    };

    let step = count as f64 / width_px as f64;
    for col in 0..width_px {
        let b_start = start + (col as f64 * step) as usize;
        let b_end = end.min((start + ((col + 1) as f64 * step) as usize).saturating_sub(1));
        if b_start > b_end {
            continue;
        }
        let (mn, mx) = pyr.range(y, b_start, b_end + 1);
        let mut idx = if m4 {
            [b_start, mn, mx, b_end]
        } else {
            [mn, mx, mn, mx]
        };
        idx.sort_unstable();
        let mut prev = usize::MAX;
        for i in idx {
            if i != prev {
                push(i);
                prev = i;
            }
        }
    }
    o / 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_input_passes_through() {
        let x = [0.0, 1.0, 2.0];
        let y = [0.0, 5.0, 10.0];
        let mut out = [0.0; 16];
        let n = minmax(&x, &y, 0.0, 2.0, 10, 100.0, 0.0, 10.0, &mut out);
        assert_eq!(n, 3);
        assert_eq!(&out[..2], &[0.0, 100.0]); // bottom-left
        assert_eq!(&out[4..6], &[10.0, 0.0]); // top-right
    }

    #[test]
    fn spike_survives_downsampling() {
        let n = 100_000;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let mut y = vec![0.0f32; n];
        y[50_000] = 100.0;
        let mut out = vec![0.0; 800 * 4];
        let pts = minmax(
            &x,
            &y,
            0.0,
            (n - 1) as f64,
            800,
            100.0,
            0.0,
            100.0,
            &mut out,
        );
        assert!(pts <= 1600);
        let top = (0..pts).any(|i| out[i * 2 + 1] == 0.0); // py == 0 is y_max
        assert!(top, "spike dropped");
    }

    #[test]
    fn lttb_keeps_endpoints_and_spike() {
        let n = 10_000;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let mut y = vec![0.0f32; n];
        y[5_000] = 100.0;
        let mut out = vec![0.0; 200 * 2];
        let k = lttb(&x, &y, 200, &mut out);
        assert_eq!(k, 200);
        assert_eq!(out[0], 0.0);
        assert_eq!(out[(k - 1) * 2], (n - 1) as f64);
        assert!((0..k).any(|i| out[i * 2 + 1] == 100.0), "spike dropped");
    }

    #[test]
    fn lttb_small_input_and_tiny_threshold() {
        let (x, y) = ([0.0, 1.0, 2.0], [1.0f32, 2.0, 3.0]);
        let mut out = [0.0; 8];
        assert_eq!(lttb(&x, &y, 10, &mut out), 3);
        assert_eq!(lttb(&x, &y, 2, &mut out), 2);
        assert_eq!(lttb(&[], &[], 5, &mut out), 0);
    }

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

    /// Brute-force M4: (px, py) per kept point, using the same column split as `m4_pyramid`.
    fn m4_reference(x: &[f64], y: &[f32], x0: f64, x1: f64, w: usize) -> Vec<(f32, f32)> {
        let start = x.partition_point(|&v| v < x0).saturating_sub(1);
        let end = x.partition_point(|&v| v < x1).min(x.len() - 1);
        let step = (end - start + 1) as f64 / w as f64;
        let (xs, ys) = (w as f64 / (x1 - x0), 100.0 / 1.0f32);
        let mut pts = vec![];
        for col in 0..w {
            let bs = start + (col as f64 * step) as usize;
            let be = end.min((start + ((col + 1) as f64 * step) as usize).saturating_sub(1));
            if bs > be {
                continue;
            }
            let (mut mn, mut mx) = (bs, bs);
            for i in bs..=be {
                if y[i] < y[mn] {
                    mn = i
                }
                if y[i] > y[mx] {
                    mx = i
                }
            }
            let mut c = [bs, mn, mx, be];
            c.sort_unstable();
            for (k, &i) in c.iter().enumerate() {
                if k == 0 || i != c[k - 1] {
                    pts.push((((x[i] - x0) * xs) as f32, 100.0 - (y[i] - 0.0) * ys));
                }
            }
        }
        pts
    }

    #[test]
    fn m4_matches_linear_scan_and_is_x_ordered() {
        let (x, y) = series(100_003, 12345);
        let p = Pyramid::new(&y);
        for (x0, x1, w) in [
            (0.0, 100_002.0, 800),
            (1234.5, 77_777.0, 333),
            (50_000.0, 52_000.0, 100),
        ] {
            let mut out = vec![0.0; w * 8];
            let k = m4_pyramid(true, &p, &x, &y, x0, x1, w, 100.0, 0.0, 1.0, &mut out);
            let got: Vec<(f32, f32)> = (0..k).map(|i| (out[i * 2], out[i * 2 + 1])).collect();
            assert_eq!(got, m4_reference(&x, &y, x0, x1, w), "window {x0}..{x1}");
            assert!(got.windows(2).all(|p| p[0].0 <= p[1].0), "not in x order");
        }
    }

    #[test]
    fn m4_keeps_spike_anywhere() {
        let n = 100_000;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        // sweep positions, including ones near column/block edges
        for pos in [0usize, 1, 62, 63, 64, 65, 77_777, 99_998, 99_999] {
            let mut y = vec![0.0f32; n];
            y[pos] = 100.0;
            let p = Pyramid::new(&y);
            let mut out = vec![0.0; 800 * 8];
            let k = m4_pyramid(
                true,
                &p,
                &x,
                &y,
                0.0,
                (n - 1) as f64,
                800,
                100.0,
                0.0,
                100.0,
                &mut out,
            );
            assert!(
                (0..k).any(|i| out[i * 2 + 1] == 0.0),
                "spike at {pos} dropped"
            );
        }
    }

    #[test]
    fn min_max_only_mode_emits_at_most_two_points_and_keeps_spike() {
        let n = 100_000;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let mut y = vec![0.0f32; n];
        y[40_001] = 100.0;
        let p = Pyramid::new(&y);
        let (mut a, mut b) = (vec![0.0; 800 * 8], vec![0.0; 800 * 8]);
        let k4 = m4_pyramid(
            true,
            &p,
            &x,
            &y,
            0.0,
            (n - 1) as f64,
            800,
            100.0,
            0.0,
            100.0,
            &mut a,
        );
        let k2 = m4_pyramid(
            false,
            &p,
            &x,
            &y,
            0.0,
            (n - 1) as f64,
            800,
            100.0,
            0.0,
            100.0,
            &mut b,
        );
        assert!(k2 <= 800 * 2 && k2 < k4);
        assert!((0..k2).any(|i| b[i * 2 + 1] == 0.0), "spike dropped");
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

    #[test]
    fn empty_and_degenerate() {
        let mut out = [0.0; 8];
        assert_eq!(minmax(&[], &[], 0.0, 1.0, 10, 10.0, 0.0, 1.0, &mut out), 0);
        assert_eq!(
            minmax(&[0.0], &[0.0], 1.0, 1.0, 10, 10.0, 0.0, 1.0, &mut out),
            0
        );
    }
}
