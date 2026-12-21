//! Total, gap-aware linear scan. Never panics on any input: lengths are clamped to the shorter
//! slice, the window to the caps, and an invalid window yields zero points.

use super::{Frame, LineMode, Sink, Window};
use crate::xs::Xs;

/// Maps the visible x-range to pixels and writes (px, py) pairs into `out` (cleared first).
///
/// A sample is usable when x, y and the mapped px, py are all finite; others are gaps.
/// `breaks` (cleared first) holds indices into the emitted POINT sequence (pairs, not float
/// indices), ascending, each in `1..points`, where a new run starts. Leading and trailing gaps
/// record no break. Returns the point count (`out.len() / 2`).
///
/// With at most `2 * width_px` visible samples every usable sample is emitted, and a break is
/// recorded wherever an unusable sample lay between two emitted points. Otherwise each pixel column
/// is one unit: its usable samples emit min and max (MinMax) or first, min, max, last (M4), in x
/// order, deduplicated; a column with no usable sample emits nothing, and a break is recorded only
/// when at least one such empty column lay between two emitted points. Gaps narrower than a column
/// are therefore not rendered, and output is at most `2 * width_px` (MinMax) / `4 * width_px`
/// (M4) points for any input.
pub fn scan<'a>(
    x: impl Into<Xs<'a>>,
    y: &[f32],
    w: &Window,
    mode: LineMode,
    out: &mut Vec<f32>,
    breaks: &mut Vec<u32>,
) -> usize {
    scan_xs(x.into(), y, w, mode, out, breaks)
}

// one body for every x form: only the conversion above is generic
pub(super) fn scan_xs(
    x: Xs<'_>,
    y: &[f32],
    w: &Window,
    mode: LineMode,
    out: &mut Vec<f32>,
    breaks: &mut Vec<u32>,
) -> usize {
    let mut sink = Sink::new(out, breaks);
    let Some(f) = Frame::new(x, y, w) else {
        return 0;
    };
    if !f.reduced() {
        for i in f.start..=f.end {
            match f.map(i) {
                Some((px, py, _)) => sink.push(px, py),
                None => sink.gap = true,
            }
        }
        return sink.points();
    }
    for col in 0..f.width {
        let (a, b) = f.column(col);
        let (mut first, mut last) = (None, None);
        let mut mn: Option<(usize, f32)> = None;
        let mut mx = mn;
        for i in a..=b {
            let Some((_, _, yi)) = f.map(i) else {
                continue;
            };
            first = first.or(Some(i));
            last = Some(i);
            if mn.is_none_or(|m| yi < m.1) {
                mn = Some((i, yi));
            }
            if mx.is_none_or(|m| yi > m.1) {
                mx = Some((i, yi));
            }
        }
        f.emit_column(
            &mut sink,
            mode,
            [first, mn.map(|m| m.0), mx.map(|m| m.0), last],
        );
    }
    sink.points()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::downsample::{LineMode, Window};
    use crate::limits::{MAX_HEIGHT_PX, MAX_WIDTH_PX};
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
    fn m4_emits_first_min_max_last_per_column() {
        // 9 samples, width 2: columns are 0..=3 and 4..=8
        let y = [5.0, 9.0, 1.0, 6.0, 5.0, 9.0, 1.0, 5.0, 7.0];
        let x = xs(9);
        let w = win(8.0, 2);
        let (o, _, n) = run(&x, &y, &w, LineMode::M4);
        // column 0: first 0, max 1, min 2, last 3; column 1: first 4, max 5, min 6, last 8
        let px: Vec<f32> = o.chunks(2).map(|p| p[0]).collect();
        assert_eq!(n, 8);
        assert_eq!(px, [0.0, 0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0]);
        assert_eq!(run(&x, &y, &w, LineMode::MinMax).2, 4);
    }

    #[test]
    fn huge_width_is_clamped_not_rejected() {
        let g = win(9.0, usize::MAX);
        assert_eq!(run(&xs(10), &[1.0f32; 10], &g, LineMode::M4).2, 10);
    }

    #[test]
    fn alternating_nan_output_stays_bounded() {
        let n = 1_000_000;
        let y: Vec<f32> = (0..n)
            .map(|i| if i % 2 == 0 { f32::NAN } else { 1.0 })
            .collect();
        let (_, b, k) = run(&xs(n), &y, &win((n - 1) as f64, 100), LineMode::MinMax);
        assert!(k <= 200 && b.len() <= 100, "{k} points, {} breaks", b.len());
    }

    /// Independent restatement: per column, usable samples keep min/max (+ ends for M4).
    fn brute(x: &[f64], y: &[f32], w: &Window, m4: bool) -> (Vec<(f32, f32)>, Vec<u32>) {
        let n = x.len().min(y.len());
        let width = w.width_px.min(MAX_WIDTH_PX);
        let height = w.height_px.min(MAX_HEIGHT_PX as f32);
        let mut range = f64::from(w.y_max) - f64::from(w.y_min);
        if range == 0.0 {
            range = 1.0;
        }
        let pos = |i: usize| {
            let px = w.ox + ((x[i] - w.x0) * (width as f64 / (w.x1 - w.x0))) as f32;
            let dy = (f64::from(y[i]) - f64::from(w.y_min)) * (f64::from(height) / range);
            let py = w.oy + (f64::from(height) - dy) as f32;
            (px, py)
        };
        let ok = |i: usize| {
            let (px, py) = pos(i);
            x[i].is_finite() && y[i].is_finite() && px.is_finite() && py.is_finite()
        };
        let s = (0..n).filter(|&i| x[i] < w.x0).count().saturating_sub(1);
        let e = (0..n).filter(|&i| x[i] < w.x1).count().min(n - 1);
        let cnt = e - s + 1;
        let mut idx: Vec<usize> = vec![];
        let mut brk: Vec<u32> = vec![];
        if cnt <= 2 * width {
            idx = (s..=e).filter(|&i| ok(i)).collect();
            brk = (1..idx.len())
                .filter(|&k| (idx[k - 1]..idx[k]).any(|i| !ok(i)))
                .map(|k| k as u32)
                .collect();
        } else {
            let step = cnt as f64 / width as f64;
            let mut empty_seen = false;
            for c in 0..width {
                let a = s + (c as f64 * step) as usize;
                let b = e.min((s + ((c + 1) as f64 * step) as usize).saturating_sub(1));
                let r: Vec<usize> = (a..=b).filter(|&i| ok(i)).collect();
                if r.is_empty() {
                    empty_seen = true;
                    continue;
                }
                let mut mn = r[0];
                let mut mx = r[0];
                for &i in &r {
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
                for i in k {
                    if empty_seen && !idx.is_empty() {
                        brk.push(idx.len() as u32);
                    }
                    empty_seen = false;
                    idx.push(i);
                }
            }
        }
        (idx.iter().map(|&i| pos(i)).collect(), brk)
    }

    type Case = (Vec<f32>, usize, f32, (f32, f32));

    fn series_strategy() -> impl Strategy<Value = Case> {
        (
            0usize..5000,
            1usize..120,
            prop::sample::select(vec![0u32, 1, 30, 100]),
            prop::sample::select(vec![100.0f32, 20_000.0, 0.5]),
            prop::sample::select(vec![(0.0f32, 100.0f32), (5.0, 5.0), (100.0, 0.0)]),
        )
            .prop_flat_map(|(n, w, d, h, yr)| {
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
                    (y, w, h, yr)
                })
            })
    }

    proptest! {
        #[test]
        fn scan_matches_bruteforce((y, w, h, yr) in series_strategy(), m4 in any::<bool>()) {
            prop_assume!(!y.is_empty());
            let x = xs(y.len());
            let win = Window { height_px: h, y_min: yr.0, y_max: yr.1, ..win((y.len().max(2) - 1) as f64, w) };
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
            let cap = if m4 { 4 } else { 2 } * wpx.min(MAX_WIDTH_PX);
            prop_assert!(n <= cap);
            prop_assert!(b.windows(2).all(|p| p[0] < p[1]) && b.iter().all(|&k| k >= 1 && (k as usize) < n));
        }
    }
}
