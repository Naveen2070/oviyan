//! Total, gap-aware linear scan. Never panics on any input: lengths are clamped to the shorter
//! slice, the window to the caps, and an invalid window yields zero points.

use crate::limits::{MAX_HEIGHT_PX, MAX_WIDTH_PX};

#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub x0: f64,
    pub x1: f64,
    pub width_px: usize,
    pub height_px: f32,
    pub y_min: f32,
    pub y_max: f32,
    pub ox: f32,
    pub oy: f32,
}

impl Window {
    pub fn is_valid(&self) -> bool {
        self.x0.is_finite()
            && self.x1.is_finite()
            && self.height_px.is_finite()
            && self.y_min.is_finite()
            && self.y_max.is_finite()
            && self.ox.is_finite()
            && self.oy.is_finite()
            && self.x1 > self.x0
            && self.height_px > 0.0
            && self.width_px > 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineMode {
    MinMax,
    M4,
}

/// Maps the visible x-range to pixels and writes (px, py) pairs into \`out\` (cleared first).
/// Non-finite samples are gaps. \`breaks\` (cleared first) holds indices into the emitted POINT
/// sequence (pairs, not float indices), ascending, each in \`1..points\`, where a new run starts:
/// at least one non-finite sample lay between the previous emitted point and that one. Leading
/// and trailing gaps record no break. Returns the point count (\`out.len() / 2\`).
///
/// With at most \`2 * width_px\` visible samples every finite sample is emitted. Otherwise each
/// pixel column is split into maximal finite runs, and each run emits its min and max (MinMax) or
/// first, min, max, last (M4), in x order, deduplicated.
pub fn scan(
    x: &[f64],
    y: &[f32],
    w: &Window,
    mode: LineMode,
    out: &mut Vec<f32>,
    breaks: &mut Vec<u32>,
) -> usize {
    out.clear();
    breaks.clear();
    let n = x.len().min(y.len());
    if n == 0 || !w.is_valid() {
        return 0;
    }
    let (x, y) = (&x[..n], &y[..n]);
    let width = w.width_px.min(MAX_WIDTH_PX);
    let height = w.height_px.min(MAX_HEIGHT_PX as f32);
    let x_scale = width as f64 / (w.x1 - w.x0);
    let range = w.y_max - w.y_min;
    let range = if range == 0.0 || !range.is_finite() {
        1.0
    } else {
        range
    };
    let y_scale = height / range;

    // None = gap (any non-finite input or output).
    let map = |i: usize| -> Option<(f32, f32)> {
        let (xi, yi) = (*x.get(i)?, *y.get(i)?);
        if !xi.is_finite() || !yi.is_finite() {
            return None;
        }
        let px = w.ox + ((xi - w.x0) * x_scale) as f32;
        let py = w.oy + (height - (yi - w.y_min) * y_scale);
        (px.is_finite() && py.is_finite()).then_some((px, py))
    };

    let start = x.partition_point(|&v| v < w.x0).saturating_sub(1);
    let end = x.partition_point(|&v| v < w.x1).min(n - 1);
    if end < start {
        return 0;
    }
    let count = end - start + 1;

    // pending break: a gap was seen since the last emitted point
    let mut gap = false;
    let emit = |i: usize, gap: &mut bool, out: &mut Vec<f32>, breaks: &mut Vec<u32>| {
        if let Some((px, py)) = map(i) {
            if *gap && !out.is_empty() {
                breaks.push((out.len() / 2) as u32);
            }
            *gap = false;
            out.push(px);
            out.push(py);
        }
    };

    if count <= width * 2 {
        for i in start..=end {
            if map(i).is_some() {
                emit(i, &mut gap, out, breaks);
            } else {
                gap = true;
            }
        }
        return out.len() / 2;
    }

    let step = count as f64 / width as f64;
    for col in 0..width {
        let b_start = start + (col as f64 * step) as usize;
        let b_end = end.min((start + ((col + 1) as f64 * step) as usize).saturating_sub(1));
        if b_start > b_end {
            continue;
        }
        // current run: (first, min, max, last) and whether a gap preceded it
        let mut run: Option<[usize; 4]> = None;
        let mut run_gap = false;
        let flush = |run: &mut Option<[usize; 4]>,
                     run_gap: bool,
                     gap: &mut bool,
                     out: &mut Vec<f32>,
                     breaks: &mut Vec<u32>| {
            if let Some([first, mn, mx, last]) = run.take() {
                let mut idx = if mode == LineMode::M4 {
                    [first, mn, mx, last]
                } else {
                    [mn, mx, mn, mx]
                };
                idx.sort_unstable();
                *gap = run_gap;
                let mut prev = usize::MAX;
                for i in idx {
                    if i != prev {
                        emit(i, gap, out, breaks);
                        prev = i;
                    }
                }
            }
        };
        let mut seen_gap = gap;
        for (i, (&xi, &yi)) in x
            .iter()
            .zip(y)
            .enumerate()
            .skip(b_start)
            .take(b_end - b_start + 1)
        {
            let _ = xi;
            if map(i).is_none() {
                flush(&mut run, run_gap, &mut gap, out, breaks);
                seen_gap = true;
                continue;
            }
            match &mut run {
                None => {
                    run_gap = seen_gap;
                    seen_gap = false;
                    run = Some([i, i, i, i]);
                }
                Some(r) => {
                    if yi < y[r[1]] {
                        r[1] = i;
                    }
                    if yi > y[r[2]] {
                        r[2] = i;
                    }
                    r[3] = i;
                }
            }
        }
        flush(&mut run, run_gap, &mut gap, out, breaks);
        gap = seen_gap;
    }
    out.len() / 2
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn win(x1: f64, width_px: usize) -> Window {
        Window {
            x0: 0.0,
            x1,
            width_px,
            height_px: 100.0,
            y_min: 0.0,
            y_max: 100.0,
            ox: 0.0,
            oy: 0.0,
        }
    }

    fn run(x: &[f64], y: &[f32], w: &Window, m: LineMode) -> (Vec<f32>, Vec<u32>, usize) {
        let (mut o, mut b) = (vec![], vec![]);
        let n = scan(x, y, w, m, &mut o, &mut b);
        (o, b, n)
    }

    fn xs(n: usize) -> Vec<f64> {
        (0..n).map(|i| i as f64).collect()
    }

    #[test]
    fn nan_at_column_start_does_not_poison_extrema() {
        let n = 10_000;
        let mut y: Vec<f32> = (0..n).map(|i| i as f32 / 200.0).collect();
        y[0] = f32::NAN;
        y[5000] = 100.0;
        let (o, _, _) = run(&xs(n), &y, &win((n - 1) as f64, 100), LineMode::MinMax);
        assert!(o.iter().all(|v| v.is_finite()));
        assert!(o.chunks(2).any(|p| p[1] == 0.0));
    }

    #[test]
    fn run_breaks_at_gaps() {
        let y = [1.0, 2.0, 3.0, f32::NAN, 4.0, 5.0, 6.0];
        let (_, b, n) = run(&xs(7), &y, &win(6.0, 100), LineMode::MinMax);
        assert_eq!((n, b), (6, vec![3]));
    }

    #[test]
    fn single_point_runs() {
        let y = [1.0, f32::NAN, 2.0, f32::NAN, 3.0];
        let (_, b, n) = run(&xs(5), &y, &win(4.0, 100), LineMode::MinMax);
        assert_eq!((n, b), (3, vec![1, 2]));
    }

    #[test]
    fn leading_and_trailing_gaps_have_no_break() {
        let y = [f32::NAN, f32::NAN, 1.0, 2.0, f32::INFINITY];
        let (_, b, n) = run(&xs(5), &y, &win(4.0, 100), LineMode::MinMax);
        assert_eq!((n, b.len()), (2, 0));
    }

    #[test]
    fn all_non_finite_gives_zero_points() {
        let y = [f32::NAN; 50];
        for w in [100, 3] {
            let (o, b, n) = run(&xs(50), &y, &win(49.0, w), LineMode::M4);
            assert_eq!((n, o.len(), b.len()), (0, 0, 0));
        }
    }

    #[test]
    fn invalid_windows_return_zero_without_panic() {
        let (x, y) = (xs(10), [1.0f32; 10]);
        let g = win(9.0, 100);
        let bad = [
            Window { x0: f64::NAN, ..g },
            Window { x1: 0.0, ..g },
            Window { x1: -1.0, ..g },
            Window {
                height_px: f32::NAN,
                ..g
            },
            Window {
                height_px: 0.0,
                ..g
            },
            Window {
                height_px: -5.0,
                ..g
            },
            Window { width_px: 0, ..g },
            Window {
                y_min: f32::INFINITY,
                ..g
            },
        ];
        for w in bad {
            assert_eq!(run(&x, &y, &w, LineMode::MinMax).2, 0, "{w:?}");
        }
        let w = Window {
            width_px: usize::MAX,
            ..g
        };
        assert_eq!(run(&x, &y, &w, LineMode::M4).2, 10);
        assert_eq!(run(&x, &y[..4], &g, LineMode::M4).2, 4);
        assert_eq!(run(&x[..3], &y, &g, LineMode::M4).2, 3);
        assert_eq!(run(&x, &[f32::INFINITY; 10], &g, LineMode::M4).2, 0);
    }

    #[test]
    fn origin_offset_is_added() {
        let y: Vec<f32> = (0..2000).map(|i| (i % 37) as f32).collect();
        let x = xs(2000);
        let a = run(&x, &y, &win(1999.0, 50), LineMode::M4).0;
        let w = Window {
            ox: 10.0,
            oy: 5.0,
            ..win(1999.0, 50)
        };
        let b = run(&x, &y, &w, LineMode::M4).0;
        assert_eq!(a.len(), b.len());
        for (p, q) in a.chunks(2).zip(b.chunks(2)) {
            assert_eq!((q[0], q[1]), (p[0] + 10.0, p[1] + 5.0));
        }
    }

    #[test]
    fn m4_emits_first_and_last_of_each_run() {
        // 3 samples per column (count 9 > 2*3 is false for w=3? use w=2: 9 > 4)
        let y = [5.0, 9.0, 1.0, 5.0, 9.0, 1.0, 5.0, 9.0, 1.0];
        let x = xs(9);
        let w = win(8.0, 2);
        let m4 = run(&x, &y, &w, LineMode::M4).2;
        let mm = run(&x, &y, &w, LineMode::MinMax).2;
        assert!(m4 > mm);
        // first column covers indices 0..=3 (step 4.5): first=0 (5), last=3 (5)
        let (o, _, _) = run(&x, &y, &w, LineMode::M4);
        assert_eq!(o[0], 0.0); // first sample of first column is emitted
    }

    /// Independent restatement: per column, split into finite runs, keep min/max (+ ends for M4).
    fn brute(x: &[f64], y: &[f32], w: &Window, m4: bool) -> (Vec<(f32, f32)>, Vec<u32>) {
        let n = x.len().min(y.len());
        let ok = |i: usize| x[i].is_finite() && y[i].is_finite();
        let pos = |i: usize| {
            let px = w.ox + ((x[i] - w.x0) * (w.width_px as f64 / (w.x1 - w.x0))) as f32;
            let py = w.oy + (w.height_px - (y[i] - w.y_min) * (w.height_px / (w.y_max - w.y_min)));
            (px, py)
        };
        let s = (0..n).filter(|&i| x[i] < w.x0).count().saturating_sub(1);
        let e = (0..n).filter(|&i| x[i] < w.x1).count().min(n - 1);
        let cnt = e - s + 1;
        let mut idx: Vec<usize> = vec![];
        if cnt <= 2 * w.width_px {
            idx = (s..=e).filter(|&i| ok(i)).collect();
        } else {
            let step = cnt as f64 / w.width_px as f64;
            for c in 0..w.width_px {
                let a = s + (c as f64 * step) as usize;
                let b = e.min((s + ((c + 1) as f64 * step) as usize).saturating_sub(1));
                if a > b {
                    continue;
                }
                let col: Vec<usize> = (a..=b).collect();
                for r in col.split(|&i| !ok(i)).filter(|r| !r.is_empty()) {
                    let mut mn = r[0];
                    let mut mx = r[0];
                    for &i in r {
                        if y[i] < y[mn] {
                            mn = i;
                        }
                        if y[i] > y[mx] {
                            mx = i;
                        }
                    }
                    let mut k = vec![mn, mx];
                    if m4 {
                        k.push(r[0]);
                        k.push(r[r.len() - 1]);
                    }
                    k.sort_unstable();
                    k.dedup();
                    idx.extend(k);
                }
            }
        }
        let pts = idx.iter().map(|&i| pos(i)).collect();
        let breaks = (1..idx.len())
            .filter(|&k| (idx[k - 1]..idx[k]).any(|i| !ok(i)))
            .map(|k| k as u32)
            .collect();
        (pts, breaks)
    }

    fn series_strategy() -> impl Strategy<Value = (Vec<f32>, usize)> {
        (
            0usize..5000,
            1usize..120,
            prop::sample::select(vec![0u32, 1, 30, 100]),
        )
            .prop_flat_map(|(n, w, d)| {
                prop::collection::vec(any::<(u16, u8)>(), n..=n).prop_map(move |v| {
                    let y = v
                        .iter()
                        .map(|&(a, r)| {
                            if d == 100 || (r as u32 * 100 / 256) < d {
                                f32::NAN
                            } else {
                                a as f32 / 655.35
                            }
                        })
                        .collect();
                    (y, w)
                })
            })
    }

    proptest! {
        #[test]
        fn scan_matches_bruteforce((y, w) in series_strategy(), m4 in any::<bool>()) {
            prop_assume!(!y.is_empty());
            let x = xs(y.len());
            let win = win((y.len().max(2) - 1) as f64, w);
            let mode = if m4 { LineMode::M4 } else { LineMode::MinMax };
            let (o, b, n) = run(&x, &y, &win, mode);
            let (pts, br) = brute(&x, &y, &win, m4);
            let got: Vec<(f32, f32)> = o.chunks(2).map(|p| (p[0], p[1])).collect();
            prop_assert_eq!(n, pts.len());
            prop_assert_eq!(got, pts);
            prop_assert_eq!(b, br);
        }

        #[test]
        fn scan_is_total_and_bounded(
            x in prop::collection::vec(any::<f64>(), 0..300),
            y in prop::collection::vec(prop_oneof![any::<f32>(), Just(f32::NAN), Just(f32::INFINITY)], 0..300),
            x0 in any::<f64>(), x1 in any::<f64>(), wpx in any::<usize>(),
            h in any::<f32>(), ymin in any::<f32>(), ymax in any::<f32>(),
            ox in any::<f32>(), oy in any::<f32>(), m4 in any::<bool>(),
        ) {
            let w = Window { x0, x1, width_px: wpx, height_px: h, y_min: ymin, y_max: ymax, ox, oy };
            let mode = if m4 { LineMode::M4 } else { LineMode::MinMax };
            let (o, b, n) = run(&x, &y, &w, mode);
            prop_assert_eq!(o.len(), n * 2);
            prop_assert!(o.iter().all(|v| v.is_finite()));
            prop_assert!(n <= x.len().min(y.len()));
            prop_assert!(b.windows(2).all(|p| p[0] < p[1]) && b.iter().all(|&k| k >= 1 && (k as usize) < n));
        }

        // The 2x / 4x per-column bound holds when there are no gaps (each column is one run).
        #[test]
        fn scan_gapless_is_bounded(n in 0usize..3000, w in 1usize..200, seed in any::<u32>(), m4 in any::<bool>()) {
            let mut s = seed;
            let y: Vec<f32> = (0..n).map(|_| { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 8) as f32 / 167772.16 }).collect();
            let mode = if m4 { LineMode::M4 } else { LineMode::MinMax };
            let (_, b, k) = run(&xs(n), &y, &win(n.max(2) as f64 - 1.0, w), mode);
            let cap = if m4 { 4 } else { 2 } * w;
            prop_assert!(k <= cap);
            prop_assert!(b.is_empty());
        }
    }
}
