//! Bar chart layout.

use super::labels;
use super::line::validate_x;
use super::{
    inside, plot_box, tick_step, validate_view, widen, y_label_rows, ChartConfig, Rect,
    GRID_STROKE, LABEL_GAP, PAD,
};
use crate::dl::ops::{HAlign, VAlign, FLAG_EMPTY_VIEWPORT, FLAG_HAD_GAPS};
use crate::dl::Builder;
use crate::error::ConfigError;
use crate::limits::{MAX_BARS, MAX_LABELS};
use crate::scale::{snap_hairline, Linear};
use crate::text::{safe_width, TextMeasurer};
use crate::ticks::{format_tick, nice_ticks};
use std::ops::Range;

/// Fraction of a slot left empty between neighbouring bars (inside the slot).
pub const BAR_PADDING: f64 = 0.2;

/// One value per bar. With `labels` the axis is a category axis: bar i sits at x = i and `x` is
/// ignored. Without labels it is a value axis: `x` has one finite, non-decreasing entry per value.
pub struct Bars<'a> {
    pub labels: &'a [&'a str],
    pub x: &'a [f64],
    pub values: &'a [f32],
}

#[derive(Clone, Debug)]
pub struct BarLayout {
    pub plot: Rect,
    /// Data x to pixels over `[x_first - slot/2, x_last + slot/2]`.
    pub x: Linear,
    /// The closest gap between distinct bar x; 1 for a category axis or a single bar.
    pub slot: f64,
    pub y: Linear,
    pub y_ticks: Vec<f64>,
}

/// The bars to draw as (x, value), in x order, and their slot. A later bar at an x already taken
/// is dropped; the slot is the smallest gap between the x that remain.
fn place(bars: &Bars) -> Result<(Vec<(f64, f32)>, f64), ConfigError> {
    // an index from `slots` is below `n`; the NaN fallback only keeps this total
    slots(bars.labels, bars.x, bars.values.len(), |i| {
        bars.values.get(i).copied().unwrap_or(f32::NAN)
    })
}

/// Bar positions as (x, `pick` of the index of the first source value at that x), in x order, and
/// the slot. With `labels` bar i sits at x = i and the slot is 1; otherwise `x` is a value axis.
pub(crate) fn slots<T>(
    labels: &[&str],
    x: &[f64],
    n: usize,
    pick: impl Fn(usize) -> T,
) -> Result<(Vec<(f64, T)>, f64), ConfigError> {
    if labels.is_empty() && x.len() == n {
        validate_x(x)?;
    }
    spread(labels, x, n, pick)
}

/// [`slots`] for an `x` already known to be finite and sorted (a promise like
/// `build_lines_prevalidated`'s); a broken promise gives odd bars, never a panic.
pub(crate) fn spread<T>(
    labels: &[&str],
    x: &[f64],
    n: usize,
    pick: impl Fn(usize) -> T,
) -> Result<(Vec<(f64, T)>, f64), ConfigError> {
    if !labels.is_empty() {
        return Ok(((0..n).map(|i| (i as f64, pick(i))).collect(), 1.0));
    }
    if x.len() != n {
        return Err(ConfigError::LengthMismatch);
    }
    let mut pairs: Vec<(f64, T)> = Vec::with_capacity(n);
    for (i, &x) in x.iter().enumerate() {
        if pairs.last().is_none_or(|l| l.0 != x) {
            pairs.push((x, pick(i)));
        }
    }
    let gap = pairs
        .windows(2)
        .map(|w| w[1].0 - w[0].0)
        .fold(f64::INFINITY, f64::min);
    // an overflowing gap means x spans more than f64 can hold: report it as bad x
    if gap.is_nan() || (gap.is_infinite() && pairs.len() > 1) {
        return Err(ConfigError::UnsortedX);
    }
    Ok((pairs, if gap.is_finite() { gap } else { 1.0 }))
}

/// Data-x left and right of bar `k` of `n` in the slot around `x`: the padded slot is split into
/// `n` equal widths. `n` counts every bar series, hidden ones too; `n == 0` is treated as 1.
pub(crate) fn group_rect(x: f64, slot: f64, k: usize, n: usize) -> (f64, f64) {
    let n = n.max(1) as f64;
    let width = slot * (1.0 - BAR_PADDING) / n;
    let centre = x + (k as f64 - (n - 1.0) / 2.0) * width;
    (centre - width / 2.0, centre + width / 2.0)
}

/// The indices of the bars that show in the window `x0` to `x1`: those with any part of their
/// width (`half` either side of x) inside it. `pairs` is sorted by x.
fn visible(pairs: &[(f64, f32)], half: f64, x0: f64, x1: f64) -> Range<usize> {
    let lo = pairs.partition_point(|p| p.0 + half < x0);
    let hi = pairs.partition_point(|p| p.0 - half <= x1);
    lo..hi.max(lo)
}

/// Layout returned with an empty list (zero viewport or no room for a plot).
fn empty_layout(b: &mut Builder) -> Result<BarLayout, ConfigError> {
    b.set_flag(FLAG_EMPTY_VIEWPORT);
    Ok(BarLayout {
        plot: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        x: Linear {
            d0: 0.0,
            d1: 1.0,
            r0: 0.0,
            r1: 0.0,
        },
        slot: 1.0,
        y: Linear {
            d0: 0.0,
            d1: 1.0,
            r0: 0.0,
            r1: 0.0,
        },
        y_ticks: Vec::new(),
    })
}

/// Lays out a bar chart and records it into `b` (reset first). Invalid config is an error; a
/// non-finite value draws no bar and sets `FLAG_HAD_GAPS`. Bars never leave the plot box, even
/// with an explicit y domain that excludes them.
pub fn build_bar(
    cfg: &ChartConfig,
    bars: &Bars,
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
) -> Result<BarLayout, ConfigError> {
    b.reset(cfg.width, cfg.height, cfg.dpr); // an Err leaves an empty list, not a stale chart
    validate_view(cfg)?;
    let n = bars.values.len();
    let mismatch = if bars.labels.is_empty() {
        bars.x.len() != n
    } else {
        bars.labels.len() != n
    };
    if mismatch {
        return Err(ConfigError::LengthMismatch);
    }
    // category labels are drawn for every bar and stay capped; a value axis has none, and its bars
    // are limited by what is drawn (below)
    if !bars.labels.is_empty() && n > MAX_LABELS {
        return Err(ConfigError::TooManyItems);
    }
    let (pairs, slot) = place(bars)?;
    if cfg.width == 0.0 || cfg.height == 0.0 {
        return empty_layout(b);
    }
    // the x domain: the window, or half a slot past the outer bars; none at all gives the unit domain
    let (x0, x1) = match (cfg.x_domain, pairs.first(), pairs.last()) {
        (Some(w), _, _) => widen(w, f64::MAX),
        (None, Some(f), Some(e)) => widen((f.0 - slot / 2.0, e.0 + slot / 2.0), f64::MAX),
        _ => (0.0, 1.0),
    };
    if !(x0.is_finite() && x1.is_finite()) {
        return Err(ConfigError::UnsortedX);
    }
    let half = slot * (1.0 - BAR_PADDING) / 2.0;
    let shown = visible(&pairs, half, x0, x1);
    if bars.labels.is_empty() && shown.len() > MAX_BARS {
        return Err(ConfigError::TooManyItems);
    }
    let bars_in = pairs.get(shown.clone()).unwrap_or_default();

    // the baseline is always inside the domain, so bars grow from it in both directions
    let (y0, y1) = match cfg.y_domain {
        Some((lo, hi)) => (lo.into(), hi.into()),
        None => {
            let (lo, hi) = bars_in
                .iter()
                .map(|p| p.1)
                .filter(|v| v.is_finite())
                .fold((0.0f64, 0.0f64), |(lo, hi), v| {
                    (lo.min(v.into()), hi.max(v.into()))
                });
            if lo == hi {
                (0.0, 1.0)
            } else {
                (lo, hi)
            }
        }
    };
    let (y0, y1) = widen((y0, y1), f64::MAX);
    let y_ticks = nice_ticks(y0, y1, cfg.y_ticks);

    let font = cfg.font_size;
    let step = tick_step(&y_ticks, y0, y1);
    let y_labels: Vec<(String, f64)> = y_ticks
        .iter()
        .map(|&v| {
            let s = format_tick(v, step);
            let w = safe_width(measurer, &s, font).into();
            (s, w)
        })
        .collect();
    let widest = y_labels.iter().map(|l| l.1).fold(0.0, f64::max);
    let (pad, gap) = (f64::from(PAD), f64::from(LABEL_GAP));
    let Some((l, t, plot_w, plot_h)) = plot_box(cfg, widest + pad + gap, pad, pad) else {
        return empty_layout(b);
    };
    let (r, bt) = (l + plot_w, t + plot_h);
    let ys = Linear {
        d0: y0,
        d1: y1,
        r0: bt,
        r1: t,
    };
    let xs = Linear {
        d0: x0,
        d1: x1,
        r0: l,
        r1: r,
    };
    let plot = Rect {
        x: l as f32,
        y: t as f32,
        w: plot_w as f32,
        h: plot_h as f32,
    };

    let snap = |v: f64| snap_hairline(v as f32, GRID_STROKE, cfg.dpr);
    let (lf, rf, tf, bf) = (l as f32, r as f32, t as f32, bt as f32);
    let (ax, ay) = (snap(l), snap(bt));
    // a grid line on the bottom axis is skipped: the axis is drawn over it anyway
    for &v in &y_ticks {
        let py = snap(ys.map(v));
        if py != ay {
            b.line(lf, py, rf, py, GRID_STROKE, cfg.grid_rgba, 0);
        }
    }
    b.line(ax, tf, ax, bf, GRID_STROKE, cfg.axis_rgba, 0);
    b.line(lf, ay, rf, ay, GRID_STROKE, cfg.axis_rgba, 0);

    let tx = (l - gap) as f32;
    let rows: Vec<f64> = y_ticks.iter().map(|&v| ys.map(v)).collect();
    let vh = f64::from(cfg.height);
    for (i, py) in y_label_rows(&rows, font.into(), vh) {
        let Some((s, _)) = y_labels.get(i) else {
            continue;
        };
        b.text(
            tx,
            py as f32,
            font,
            cfg.text_rgba,
            0,
            HAlign::Right,
            VAlign::Middle,
            s,
        );
    }

    // x labels: category names under their bars, or value ticks over the domain; each is pulled
    // inside the viewport, then thinned
    let vw = f64::from(cfg.width);
    let x_ticks = if bars.labels.is_empty() {
        nice_ticks(x0, x1, cfg.x_ticks)
    } else {
        Vec::new()
    };
    let x_step = tick_step(&x_ticks, x0, x1);
    let named: Vec<(String, f64)> = if bars.labels.is_empty() {
        x_ticks
            .iter()
            .map(|&v| (format_tick(v, x_step), xs.map(v)))
            .collect()
    } else {
        // a category label is kept while its bar's centre is in the window
        let names = bars.labels.get(shown.clone()).unwrap_or_default();
        names
            .iter()
            .zip(bars_in)
            .filter(|(_, p)| p.0 >= x0 && p.0 <= x1)
            .map(|(&s, p)| (s.to_owned(), xs.map(p.0)))
            .collect()
    };
    let cats: Vec<(&str, f64, f64)> = named
        .iter()
        .map(|(s, c)| {
            let w: f64 = safe_width(measurer, s, font).into();
            (s.as_str(), inside(*c, w, vw), w)
        })
        .collect();
    let spans: Vec<(f32, f32)> = cats
        .iter()
        .map(|&(_, c, w)| ((c - w / 2.0) as f32, (c + w / 2.0) as f32))
        .collect();
    let keep = labels::thin(&spans, LABEL_GAP);
    let ty = (bt + gap) as f32;
    for (&(s, c, _), k) in cats.iter().zip(keep) {
        if k {
            b.text(
                c as f32,
                ty,
                font,
                cfg.text_rgba,
                0,
                HAlign::Center,
                VAlign::Top,
                s,
            );
        }
    }

    let zero = ys.map(0.0);
    for &(x, v) in bars_in {
        if !v.is_finite() {
            b.set_flag(FLAG_HAD_GAPS);
            continue;
        }
        let py = ys.map(f64::from(v));
        let top = py.min(zero).max(t);
        let bottom = py.max(zero).min(bt);
        if top > bottom {
            continue; // wholly outside the plot
        }
        // a bar cut by the window edge stops at the plot box
        let (left, right) = (xs.map(x - half).max(l), xs.map(x + half).min(r));
        if right <= left {
            continue;
        }
        b.fill_rect(
            left as f32,
            top as f32,
            (right - left) as f32,
            (bottom - top) as f32,
            0.0,
            cfg.line_rgba,
        );
    }

    Ok(BarLayout {
        plot,
        x: xs,
        slot,
        y: ys,
        y_ticks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::ops::{text_flags, Dir, FLAG_EMPTY_VIEWPORT, FLAG_HAD_GAPS};
    use crate::dl::{decode, Decoded, Op};
    use crate::text::FixedWidth;
    use proptest::prelude::*;

    fn run_all(
        cfg: &ChartConfig,
        labels: &[&str],
        x: &[f64],
        values: &[f32],
    ) -> Result<(BarLayout, Decoded), ConfigError> {
        let mut b = Builder::new();
        let bars = Bars { labels, x, values };
        let l = build_bar(cfg, &bars, &FixedWidth::default(), &mut b)?;
        Ok((l, decode(b.finish().bytes).expect("layout output decodes")))
    }

    fn run_cfg(
        cfg: &ChartConfig,
        labels: &[&str],
        values: &[f32],
    ) -> Result<(BarLayout, Decoded), ConfigError> {
        run_all(cfg, labels, &[], values)
    }

    /// A value axis: no labels, one x per value.
    fn run_x(x: &[f64], values: &[f32]) -> Result<(BarLayout, Decoded), ConfigError> {
        run_all(&ChartConfig::default(), &[], x, values)
    }

    fn run(labels: &[&str], values: &[f32]) -> Result<(BarLayout, Decoded), ConfigError> {
        run_cfg(&ChartConfig::default(), labels, values)
    }

    /// (x, y, w, h) of every FillRect, in emission order.
    fn rects(d: &Decoded) -> Vec<(f32, f32, f32, f32)> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::FillRect { x, y, w, h, .. } => Some((*x, *y, *w, *h)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn constant_large_bar_value_decodes() {
        let (_, d) = run(&["a", "b"], &[1e8, 1e8]).unwrap();
        let r = rects(&d);
        assert_eq!(r.len(), 2);
        assert!(r.iter().all(|b| b.3 >= 0.0), "{r:?}");
    }

    #[test]
    fn negative_bars_have_nonnegative_height_and_span_baseline() {
        let (l, d) = run(&["a", "b", "c", "d"], &[-3.0, 4.0, -1.0, 6.0]).unwrap();
        let zero = l.y.map(0.0) as f32;
        let r = rects(&d);
        assert_eq!(r.len(), 4);
        for (i, &(_, y, _, h)) in r.iter().enumerate() {
            assert!(h >= 0.0, "bar {i} h={h}");
            assert!(
                y <= zero + 1e-3 && zero <= y + h + 1e-3,
                "bar {i} misses baseline"
            );
        }
        // a negative bar hangs from the baseline, a positive one stands on it
        assert!((r[0].1 - zero).abs() < 1e-3);
        assert!((r[1].1 + r[1].3 - zero).abs() < 1e-3);
    }

    #[test]
    fn all_zero_values_ok() {
        let (l, d) = run(&["a", "b", "c"], &[0.0; 3]).unwrap();
        assert_eq!((l.y.d0, l.y.d1), (0.0, 1.0));
        assert!(!l.y_ticks.is_empty());
        assert!(rects(&d).iter().all(|r| r.3 == 0.0));
    }

    #[test]
    fn no_bars_draws_axes_only() {
        let (l, d) = run(&[], &[]).unwrap();
        assert_eq!((l.y.d0, l.y.d1), (0.0, 1.0));
        assert!(rects(&d).is_empty());
        assert!(d.ops.iter().any(|o| matches!(o, Op::Line { .. })));
    }

    #[test]
    fn nan_value_skips_bar_and_sets_gap_flag() {
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            let (_, d) = run(&["a", "b", "c"], &[1.0, bad, 3.0]).unwrap();
            assert_eq!(rects(&d).len(), 2, "{bad}");
            assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0, "{bad}");
        }
        let (_, d) = run(&["a"], &[1.0]).unwrap();
        assert_eq!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn single_bar_has_slot_one_and_leaves_the_padding_inside_the_slot() {
        let (cat, d) = run(&["only"], &[5.0]).unwrap();
        let (val, e) = run_x(&[7.0], &[5.0]).unwrap();
        for (l, d, x) in [(&cat, &d, 0.0), (&val, &e, 7.0)] {
            assert_eq!(l.slot, 1.0);
            assert_eq!((l.x.d0, l.x.d1), (x - 0.5, x + 0.5));
            let r = rects(d);
            assert_eq!(r.len(), 1);
            let want = l.plot.w * 0.8;
            assert!((r[0].2 - want).abs() < 1e-3, "{r:?}");
            assert!((r[0].0 + r[0].2 / 2.0 - (l.plot.x + l.plot.w / 2.0)).abs() < 1e-3);
        }
    }

    #[test]
    fn category_bars_are_centred_in_equal_slots_and_inside_the_plot() {
        let (l, d) = run(&["a", "b", "c", "d", "e"], &[3.0, 7.0, 5.0, 9.0, 1.0]).unwrap();
        let r = rects(&d);
        assert_eq!(r.len(), 5);
        assert_eq!((l.x.d0, l.x.d1), (-0.5, 4.5));
        let slot_w = l.plot.w / 5.0;
        for (i, b) in r.iter().enumerate() {
            assert!((b.2 - slot_w * 0.8).abs() < 1e-3, "{b:?}");
            let centre = l.plot.x + slot_w * (i as f32 + 0.5);
            assert!((b.0 + b.2 / 2.0 - centre).abs() < 1e-3, "bar {i}");
        }
        assert!(r[0].0 > l.plot.x && r[4].0 + r[4].2 < l.plot.x + l.plot.w);
    }

    #[test]
    fn a_value_axis_on_whole_numbers_matches_the_category_layout() {
        let v = [3.0, 7.0, 5.0, 9.0];
        let (_, cat) = run(&["a", "b", "c", "d"], &v).unwrap();
        let (_, val) = run_x(&[0.0, 1.0, 2.0, 3.0], &v).unwrap();
        assert_eq!(rects(&cat), rects(&val));
    }

    #[test]
    fn uneven_x_keeps_the_closest_gap_as_the_slot() {
        let (l, d) = run_x(&[0.0, 1.0, 4.0], &[1.0, 2.0, 3.0]).unwrap();
        assert_eq!(l.slot, 1.0);
        assert_eq!((l.x.d0, l.x.d1), (-0.5, 4.5));
        let unit = l.x.map(1.0) - l.x.map(0.0);
        for (&x, b) in [0.0, 1.0, 4.0].iter().zip(rects(&d)) {
            assert!((f64::from(b.0 + b.2 / 2.0) - l.x.map(x)).abs() < 1e-3);
            assert!((f64::from(b.2) - 0.8 * unit).abs() < 1e-3);
        }
        let (l, d) = run_x(&[10.0, 10.5, 12.0], &[1.0, 2.0, 3.0]).unwrap();
        assert_eq!(l.slot, 0.5);
        assert_eq!((l.x.d0, l.x.d1), (9.75, 12.25));
        let w = f64::from(rects(&d)[0].2);
        assert!(
            (w - 0.4 * (l.x.map(1.0) - l.x.map(0.0))).abs() < 1e-3,
            "{w}"
        );
    }

    #[test]
    fn a_repeated_x_keeps_the_first_bar() {
        let (l, d) = run_x(&[1.0, 1.0, 2.0], &[5.0, 9.0, 3.0]).unwrap();
        assert_eq!(l.slot, 1.0);
        let r = rects(&d);
        assert_eq!(r.len(), 2);
        let zero = l.y.map(0.0) as f32;
        assert!(
            (r[0].3 - (zero - l.y.map(5.0) as f32)).abs() < 1e-3,
            "{r:?}"
        );
    }

    #[test]
    fn value_axis_x_must_be_finite_and_sorted() {
        use ConfigError::*;
        for bad in [[1.0, 0.0], [0.0, f64::NAN], [0.0, f64::INFINITY]] {
            assert_eq!(run_x(&bad, &[1.0, 2.0]).unwrap_err(), UnsortedX, "{bad:?}");
        }
        assert_eq!(run_x(&[0.0], &[1.0, 2.0]).unwrap_err(), LengthMismatch);
        assert_eq!(
            run_x(&[0.0, 1.0, 2.0], &[1.0, 2.0]).unwrap_err(),
            LengthMismatch
        );
        // a span too wide for f64 is bad x, not a NaN picture
        assert_eq!(
            run_x(&[-f64::MAX, f64::MAX], &[1.0, 2.0]).unwrap_err(),
            UnsortedX
        );
    }

    #[test]
    fn a_value_axis_takes_more_than_512_bars_and_a_category_axis_does_not() {
        let x: Vec<f64> = (0..600).map(f64::from).collect();
        let (_, d) = run_x(&x, &[1.0; 600]).unwrap();
        assert_eq!(rects(&d).len(), 600);
        let names = vec!["x"; 513];
        assert_eq!(
            run(&names, &[1.0; 513]).unwrap_err(),
            ConfigError::TooManyItems
        );
        assert!(run(&names[..512], &[1.0; 512]).is_ok());
    }

    #[test]
    fn a_category_chart_ignores_x() {
        let v = [1.0, 2.0, 3.0];
        let names = ["a", "b", "c"];
        let (_, a) = run(&names, &v).unwrap();
        let junk = [9.0, 1.0, f64::NAN];
        let (_, b) = run_all(&ChartConfig::default(), &names, &junk, &v).unwrap();
        assert_eq!(rects(&a), rects(&b));
    }

    #[test]
    fn value_axis_labels_are_ticks_of_the_domain() {
        let (l, d) = run_x(&[0.0, 10.0, 20.0, 30.0], &[1.0, 2.0, 3.0, 4.0]).unwrap();
        let flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
        let shown: Vec<String> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, flags: f, .. } if *f == flags => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(!shown.is_empty(), "{shown:?}");
        assert!(shown.iter().all(|s| s.parse::<f64>().is_ok()), "{shown:?}");
        assert_eq!((l.x.d0, l.x.d1), (-5.0, 35.0));
    }

    #[test]
    fn category_labels_are_centred_under_their_bands() {
        let (l, d) = run(&["a", "b", "c"], &[1.0, 2.0, 3.0]).unwrap();
        let flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
        let cats: Vec<(String, f32)> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text {
                    text, flags: f, x, ..
                } if *f == flags => Some((text.clone(), *x)),
                _ => None,
            })
            .collect();
        let names: Vec<&str> = cats.iter().map(|c| c.0.as_str()).collect();
        assert_eq!(names, ["a", "b", "c"]);
        for ((_, x), (rx, _, rw, _)) in cats.iter().zip(rects(&d)) {
            assert!((x - (rx + rw / 2.0)).abs() < 1e-3);
        }
        assert!(cats
            .iter()
            .all(|c| c.1 > l.plot.x && c.1 < l.plot.x + l.plot.w));
    }

    #[test]
    fn crowded_category_labels_are_thinned() {
        let labels = ["long label"; 40];
        let (_, d) = run(&labels, &[1.0; 40]).unwrap();
        let flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
        let shown = d
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Text { flags: f, .. } if *f == flags))
            .count();
        assert!(shown > 0 && shown < 40, "{shown}");
        assert_eq!(rects(&d).len(), 40);
    }

    #[test]
    fn bars_are_clamped_to_the_plot_when_the_domain_is_overridden() {
        let cfg = ChartConfig {
            y_domain: Some((0.0, 5.0)),
            ..Default::default()
        };
        let (l, d) = run_cfg(&cfg, &["a", "b"], &[100.0, -100.0]).unwrap();
        let (top, bottom) = (l.plot.y, l.plot.y + l.plot.h);
        for (_, y, _, h) in rects(&d) {
            assert!(y >= top - 1e-3 && y + h <= bottom + 1e-3, "y={y} h={h}");
        }
    }

    #[test]
    fn invalid_config_codes() {
        use ConfigError::*;
        assert_eq!(run(&["a", "b"], &[1.0]).unwrap_err(), LengthMismatch);
        let many = vec!["x"; 513];
        assert_eq!(run(&many, &vec![1.0; 513]).unwrap_err(), TooManyItems);
        assert!(run(&vec!["x"; 512], &vec![1.0; 512]).is_ok());
        for dpr in [f32::NAN, 0.0, -1.0, 17.0] {
            let cfg = ChartConfig {
                dpr,
                ..Default::default()
            };
            assert_eq!(run_cfg(&cfg, &["a"], &[1.0]).unwrap_err(), InvalidDpr);
        }
        let cfg = ChartConfig {
            width: f32::NAN,
            ..Default::default()
        };
        assert_eq!(run_cfg(&cfg, &["a"], &[1.0]).unwrap_err(), InvalidViewport);
        let cfg = ChartConfig {
            y_ticks: 65,
            ..Default::default()
        };
        assert_eq!(run_cfg(&cfg, &["a"], &[1.0]).unwrap_err(), InvalidTickCount);
        let cfg = ChartConfig {
            y_domain: Some((2.0, 1.0)),
            ..Default::default()
        };
        assert_eq!(run_cfg(&cfg, &["a"], &[1.0]).unwrap_err(), InvalidDomain);
    }

    #[test]
    fn error_leaves_an_empty_list_not_the_previous_frame() {
        let mut b = Builder::new();
        let m = FixedWidth::default();
        let ok = Bars {
            labels: &["a", "b"],
            x: &[],
            values: &[1.0, 2.0],
        };
        build_bar(&ChartConfig::default(), &ok, &m, &mut b).unwrap();
        let bad = Bars {
            labels: &["a"],
            x: &[],
            values: &[1.0, 2.0],
        };
        assert!(build_bar(&ChartConfig::default(), &bad, &m, &mut b).is_err());
        assert!(decode(b.finish().bytes).unwrap().ops.is_empty());
    }

    #[test]
    fn viewport_checks_both_dimensions_before_caps() {
        use ConfigError::*;
        let cfg = |width, height, dpr| ChartConfig {
            width,
            height,
            dpr,
            ..Default::default()
        };
        let err = |c| run_cfg(&c, &["a"], &[1.0]).unwrap_err();
        assert_eq!(err(cfg(20000.0, f32::NAN, 1.0)), InvalidViewport);
        assert_eq!(err(cfg(640.0, f32::NAN, 1.0)), InvalidViewport);
        assert_eq!(err(cfg(640.0, 20000.0, 1.0)), ViewportTooLarge);
        let (_, d) = run_cfg(&cfg(640.0, 360.0, 1.5), &["a"], &[1.0]).unwrap();
        assert_eq!(d.header.dpr, 1.5);
        assert_eq!(rects(&d).len(), 1);
    }

    #[test]
    fn y_labels_are_thinned_and_inside_the_viewport() {
        let cfg = ChartConfig {
            height: 70.0,
            y_ticks: 30,
            ..Default::default()
        };
        let (l, d) = run_cfg(&cfg, &["a", "b"], &[1.0, 100.0]).unwrap();
        let flags = text_flags(HAlign::Right, VAlign::Middle, Dir::Auto);
        let mut ys: Vec<f32> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { y, flags: f, .. } if *f == flags => Some(*y),
                _ => None,
            })
            .collect();
        assert!(!ys.is_empty() && ys.len() < l.y_ticks.len(), "{ys:?}");
        ys.sort_by(f32::total_cmp);
        for w in ys.windows(2) {
            assert!(w[1] - w[0] >= cfg.font_size + LABEL_GAP, "{ys:?}");
        }
        let half = cfg.font_size / 2.0;
        assert!(
            ys.iter()
                .all(|&v| v - half >= 0.0 && v + half <= cfg.height),
            "{ys:?}"
        );
    }

    #[test]
    fn y_label_thinning_keeps_the_baseline_label() {
        let cfg = ChartConfig {
            height: 120.0,
            y_ticks: 30,
            ..Default::default()
        };
        let (l, d) = run_cfg(&cfg, &["a", "b"], &[1.0, 100.0]).unwrap();
        let flags = text_flags(HAlign::Right, VAlign::Middle, Dir::Auto);
        let shown: Vec<String> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, flags: f, .. } if *f == flags => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert!(shown.len() < l.y_ticks.len(), "{shown:?}");
        assert!(shown.contains(&"0".to_string()), "{shown:?}");
    }

    #[test]
    fn no_grid_line_on_top_of_an_axis() {
        for dpr in [1.0, 1.5, 2.0] {
            let cfg = ChartConfig {
                dpr,
                ..Default::default()
            };
            let (_, d) = run_cfg(&cfg, &["a", "b"], &[-1.0, 2.0]).unwrap();
            let ls: Vec<_> = d
                .ops
                .iter()
                .filter_map(|o| match *o {
                    Op::Line { x0, y0, x1, y1, .. } => Some([x0, y0, x1, y1]),
                    _ => None,
                })
                .collect();
            for (i, a) in ls.iter().enumerate() {
                assert!(
                    !ls[i + 1..].contains(a),
                    "duplicate line {a:?} at dpr {dpr}"
                );
            }
        }
        // the 0 tick sits on the bottom axis of an all-positive chart
        let (l, d) = run(&["a"], &[5.0]).unwrap();
        let n = d
            .ops
            .iter()
            .filter(|o| matches!(o, Op::Line { .. }))
            .count();
        assert_eq!(n, l.y_ticks.len() + 1, "{:?}", l.y_ticks);
    }

    #[test]
    fn zero_viewport_is_empty_list() {
        let cfg = ChartConfig {
            width: 0.0,
            ..Default::default()
        };
        let (_, d) = run_cfg(&cfg, &["a"], &[1.0]).unwrap();
        assert!(d.ops.is_empty());
        assert_ne!(d.header.flags & FLAG_EMPTY_VIEWPORT, 0);
    }

    fn window(min: f64, max: f64) -> ChartConfig {
        ChartConfig {
            x_domain: Some((min, max)),
            ..Default::default()
        }
    }

    const WX: [f64; 5] = [0.0, 1.0, 4.0, 5.0, 9.0];
    const WV: [f32; 5] = [3.0, 7.0, 5.0, 9.0, 1.0];

    fn bytes(cfg: &ChartConfig, labels: &[&str], x: &[f64], values: &[f32]) -> Vec<u8> {
        let mut b = Builder::new();
        let bars = Bars { labels, x, values };
        build_bar(cfg, &bars, &FixedWidth::default(), &mut b).unwrap();
        b.finish().bytes.to_vec()
    }

    #[test]
    fn a_window_draws_only_the_visible_bars() {
        let (l, d) = run_all(&window(3.5, 5.5), &[], &WX, &WV).unwrap();
        assert_eq!(rects(&d).len(), 2);
        assert_eq!((l.x.d0, l.x.d1), (3.5, 5.5));
    }

    #[test]
    fn the_slot_comes_from_all_the_data_not_the_window() {
        let (l, d) = run_all(&window(3.0, 10.0), &[], &WX, &WV).unwrap();
        assert_eq!(l.slot, 1.0);
        let unit = l.x.map(1.0) - l.x.map(0.0);
        let r = rects(&d);
        assert_eq!(r.len(), 3);
        for b in r {
            assert!((f64::from(b.2) - 0.8 * unit).abs() < 1e-3, "{b:?}");
        }
    }

    #[test]
    fn y_fits_the_visible_bars_with_the_baseline() {
        let (l, _) = run_all(&window(3.5, 5.5), &[], &WX, &WV).unwrap();
        assert!(l.y.d1 >= 9.0 && l.y.d0 <= 0.0, "{:?}", (l.y.d0, l.y.d1));
        let (l, _) = run_all(&window(-0.5, 1.5), &[], &WX, &WV).unwrap();
        assert!(l.y.d1 >= 7.0 && l.y.d1 < 9.0 && l.y.d0 <= 0.0);
    }

    #[test]
    fn a_bar_cut_by_the_window_edge_is_clamped_to_the_plot() {
        let (l, d) = run_all(&window(0.9, 3.0), &[], &WX, &WV).unwrap();
        let r = rects(&d);
        assert_eq!(r.len(), 1);
        assert!((r[0].0 - l.plot.x).abs() < 1e-3, "{r:?}");
        assert!(r[0].0 + r[0].2 <= l.plot.x + l.plot.w + 1e-3);
    }

    #[test]
    fn a_window_between_the_bars_draws_the_axes_only() {
        let (l, d) = run_all(&window(2.0, 3.0), &[], &WX, &WV).unwrap();
        assert!(rects(&d).is_empty());
        assert_eq!((l.y.d0, l.y.d1), (0.0, 1.0));
        assert!(d.ops.iter().any(|o| matches!(o, Op::Line { .. })));
        assert_eq!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn a_window_narrower_than_a_bar_fills_the_plot() {
        let (l, d) = run_all(&window(4.1, 4.2), &[], &WX, &WV).unwrap();
        let r = rects(&d);
        assert_eq!(r.len(), 1);
        assert!((r[0].0 - l.plot.x).abs() < 1e-3 && (r[0].2 - l.plot.w).abs() < 1e-3);
    }

    #[test]
    fn a_window_of_the_padded_extent_draws_what_no_window_draws() {
        let none = bytes(&ChartConfig::default(), &[], &WX, &WV);
        assert_eq!(none, bytes(&window(-0.5, 9.5), &[], &WX, &WV));
        let names = ["a", "b", "c", "d", "e"];
        let none = bytes(&ChartConfig::default(), &names, &[], &WV);
        assert_eq!(none, bytes(&window(-0.5, 4.5), &names, &[], &WV));
    }

    #[test]
    fn a_category_window_keeps_the_labels_of_the_bars_in_it() {
        let names = ["a", "b", "c", "d", "e"];
        let (_, d) = run_all(&window(0.5, 2.5), &names, &[], &WV).unwrap();
        let flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
        let shown: Vec<&str> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, flags: f, .. } if *f == flags => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(shown, ["b", "c"]);
        assert_eq!(rects(&d).len(), 2);
    }

    #[test]
    fn too_many_visible_bars_are_refused_and_a_window_brings_them_back() {
        let n = crate::limits::MAX_BARS + 1;
        let x: Vec<f64> = (0..n).map(|i| i as f64).collect();
        let v = vec![1.0f32; n];
        assert_eq!(run_x(&x, &v).unwrap_err(), ConfigError::TooManyItems);
        let (_, d) = run_all(&window(0.0, 1000.0), &[], &x, &v).unwrap();
        assert_eq!(rects(&d).len(), 1001);
    }

    #[test]
    fn only_a_visible_gap_sets_the_gap_flag() {
        let x = [0.0, 1.0, 2.0, 3.0];
        let v = [1.0, f32::NAN, 3.0, f32::NAN];
        let (_, d) = run_all(&window(-0.5, 1.5), &[], &x, &v).unwrap();
        assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0);
        let (_, d) = run_all(&window(1.5, 2.5), &[], &x, &v).unwrap();
        assert_eq!(d.header.flags & FLAG_HAD_GAPS, 0);
        assert_eq!(rects(&d).len(), 1);
    }

    #[test]
    fn a_zero_width_window_is_widened_not_refused() {
        let (l, _) = run_all(&window(4.0, 4.0), &[], &WX, &WV).unwrap();
        assert!(l.x.d0 < 4.0 && l.x.d1 > 4.0);
    }

    #[test]
    fn group_rect_single_equals_today() {
        for (x, slot) in [(0.0, 1.0), (7.5, 0.5), (-3.0, 1e9)] {
            let half = slot * (1.0 - BAR_PADDING) / 2.0;
            assert_eq!(group_rect(x, slot, 0, 1), (x - half, x + half));
            assert_eq!(group_rect(x, slot, 0, 0), (x - half, x + half));
        }
    }

    #[test]
    fn slots_keep_first_duplicate_and_closest_gap() {
        let (p, slot) = slots(&[], &[0.0, 1.0, 1.0, 3.0], 4, |i| i).unwrap();
        assert_eq!(p, [(0.0, 0), (1.0, 1), (3.0, 3)]);
        assert_eq!(slot, 1.0);
        let (p, slot) = slots(&["a", "b"], &[], 2, |i| i).unwrap();
        assert_eq!((p, slot), (vec![(0.0, 0), (1.0, 1)], 1.0));
    }

    #[test]
    fn slots_overflowing_gap_is_unsorted_x() {
        assert_eq!(
            slots(&[], &[-f64::MAX, f64::MAX], 2, |i| i).unwrap_err(),
            ConfigError::UnsortedX
        );
        assert_eq!(
            slots(&[], &[0.0], 2, |i| i).unwrap_err(),
            ConfigError::LengthMismatch
        );
    }

    proptest! {
        #[test]
        fn group_rects_tile_inside_the_slot(n in 1usize..=32, slot in 0.001f64..1e9, x in -1e6f64..1e6) {
            let rs: Vec<(f64, f64)> = (0..n).map(|k| group_rect(x, slot, k, n)).collect();
            let tol = slot * 1e-9 + 1e-9;
            let (lo, hi) = (x - slot * 0.4, x + slot * 0.4);
            for w in rs.windows(2) {
                prop_assert!(w[0].1 <= w[1].0 + tol, "{rs:?}");
            }
            for r in &rs {
                prop_assert!(r.0 < r.1);
                prop_assert!(r.0 >= lo - tol && r.1 <= hi + tol, "{r:?}");
            }
            let total: f64 = rs.iter().map(|r| r.1 - r.0).sum();
            prop_assert!((total - slot * 0.8).abs() <= tol, "{total}");
        }
    }

    fn any_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            any::<f32>(),
            Just(f32::NAN),
            Just(f32::INFINITY),
            Just(f32::MAX),
            Just(-0.0),
        ]
    }

    proptest! {
        #[test]
        fn build_bar_is_total(
            values in prop::collection::vec(any_f32(), 0..40),
            width in prop_oneof![any::<f32>(), 0.0f32..800.0],
            height in prop_oneof![any::<f32>(), 0.0f32..600.0],
            dpr in prop_oneof![any::<f32>(), 0.5f32..4.0],
            font_size in prop_oneof![any::<f32>(), 1.0f32..40.0],
            y_ticks in 0usize..80,
            dom in prop::option::of((any_f32(), any_f32())),
            xs in prop::collection::vec(prop_oneof![-1e6f64..1e6, Just(f64::NAN), Just(f64::MAX)], 1..8),
            win in prop::option::of((-1e6f64..1e6, 0.0f64..1e6)),
        ) {
            let labels: Vec<&str> = values.iter().map(|_| "lbl").collect();
            let cfg = ChartConfig { width, height, dpr, font_size, y_ticks, y_domain: dom, x_domain: win.map(|(a, s)| (a, a + s)), ..Default::default() };
            let mut b = Builder::new();
            if build_bar(&cfg, &Bars { labels: &labels, x: &[], values: &values }, &FixedWidth::default(), &mut b).is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
            // the same values on a value axis, with x that may be unsorted, repeated or not finite
            let mut x: Vec<f64> = xs.iter().copied().cycle().take(values.len()).collect();
            x.sort_by(f64::total_cmp);
            let mut b = Builder::new();
            if let Ok(l) = build_bar(&cfg, &Bars { labels: &[], x: &x, values: &values }, &FixedWidth::default(), &mut b) {
                let d = decode(b.finish().bytes);
                prop_assert!(d.is_ok());
                for (rx, _, rw, _) in rects(&d.unwrap()) {
                    prop_assert!(rx >= l.plot.x - 1e-2 && rx + rw <= l.plot.x + l.plot.w + 1e-2);
                }
            }
        }
    }
}
