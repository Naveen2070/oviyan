//! Scatter dots: at most one per dot-sized cell per series, drawn as one rectangle batch a series.

use super::line::Frame;
use super::{PALETTE, Series, SeriesKind};
use crate::dl::Builder;
use crate::dl::ops::FLAG_HAD_GAPS;
use crate::scale::Linear;
use crate::xs::Xs;

/// The side of a dot in CSS px; also the least size of the cell that holds at most one dot.
pub const DOT_SIZE_PX: f32 = 6.0;

/// Above this many dots on one chart they are square: a canvas draws about three times as many
/// squares as circles in a frame, and dots this dense overlap anyway.
const DENSE_DOTS: usize = 5_000;

fn shown<'a, 'b>(series: &'a [Series<'b>]) -> impl Iterator<Item = (usize, &'a Series<'b>)> {
    series
        .iter()
        .enumerate()
        .filter(|(_, s)| s.visible && s.kind == SeriesKind::Scatter)
}

/// Calls `f` with each point as (index, x, y); either value may be non-finite. Internal iteration
/// over the two slices: a 1M-point series is read three times a layout.
#[inline(always)]
fn each_point(s: &Series, mut f: impl FnMut(usize, f64, f32)) {
    match s.x {
        Xs::Slice(x) => {
            for (i, (&x, &y)) in x.iter().zip(s.y).enumerate() {
                f(i, x, y);
            }
        }
        Xs::Regular { x0, dx, n } => {
            for (i, &y) in s.y.iter().take(n).enumerate() {
                f(i, x0 + i as f64 * dx, y);
            }
        }
    }
}

/// The least and greatest finite x of the visible scatter series (x is in any order).
pub(crate) fn x_extent(series: &[Series]) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for (_, s) in shown(series) {
        each_point(s, |_, x, _| {
            if x.is_finite() {
                lo = if x < lo { x } else { lo };
                hi = if x > hi { x } else { hi };
            }
        });
    }
    (lo <= hi).then_some((lo, hi))
}

/// The finite y range of the scatter points on `axis` whose x lies in `x0..=x1`.
pub(crate) fn y_extent(series: &[Series], axis: usize, x0: f64, x1: f64) -> Option<(f32, f32)> {
    let (mut lo, mut hi) = (f32::INFINITY, f32::NEG_INFINITY);
    for (_, s) in shown(series).filter(|(_, s)| usize::from(s.axis) == axis) {
        each_point(s, |_, x, y| {
            if x >= x0 && x <= x1 && y.is_finite() {
                lo = if y < lo { y } else { lo };
                hi = if y > hi { y } else { hi };
            }
        });
    }
    (lo <= hi).then_some((lo, hi))
}

/// One batch of dots per visible scatter series, after the frame and the lines. A dot is drawn when
/// its point is inside the plot and is the first of its series in its cell; the cell grows until
/// the list can hold the dots. Returns the drawn dots as (series, index), in draw order.
pub(crate) fn draw_scatter(series: &[Series], f: &Frame, b: &mut Builder) -> Vec<(u32, u32)> {
    let mut drawn = Vec::new();
    let n = shown(series).count();
    if n == 0 {
        return drawn;
    }
    let (l, t) = (f64::from(f.plot.x), f64::from(f.plot.y));
    let (w, h) = (f64::from(f.plot.w), f64::from(f.plot.h));
    let (floats, ints) = b.room();
    // a batch takes four floats and one int a dot, plus one of each
    let room = (floats.saturating_sub(n) / 4).min(ints.saturating_sub(n));
    let mut cell = f64::from(DOT_SIZE_PX);
    let (cols, rows) = loop {
        let (cols, rows) = ((w / cell) as usize + 1, (h / cell) as usize + 1);
        let cells = cols.saturating_mul(rows);
        let wanted: usize = shown(series).map(|(_, s)| s.y.len().min(cells)).sum();
        if wanted <= room || cells <= 1 {
            break (cols, rows);
        }
        cell *= 2.0;
    };
    let mut taken = vec![0u64; cols.saturating_mul(rows).div_ceil(64)];
    let mut rects: Vec<[f32; 4]> = Vec::new();
    // one (series, end in `rects`) a batch: they are written once the whole chart is counted
    let mut batches: Vec<(usize, usize)> = Vec::new();
    let half = DOT_SIZE_PX / 2.0;
    // the ends of the range must not be lost to rounding
    let edge = 0.01;
    for (si, s) in shown(series) {
        let Some(a) = f.axes.get(usize::from(s.axis)) else {
            continue;
        };
        taken.fill(0);
        // the same mapping as `Linear::map`, with its division done once
        let factor = |m: &Linear| {
            let span = m.d1 - m.d0;
            if span == 0.0 {
                0.0
            } else {
                (m.r1 - m.r0) / span
            }
        };
        let (kx, ky, per_cell) = (factor(&f.x), factor(&a.y), 1.0 / cell);
        let mut gaps = false;
        each_point(s, |i, x, y| {
            if !(x.is_finite() && y.is_finite()) {
                gaps = true;
                return;
            }
            let px = f.x.r0 + (x - f.x.d0) * kx;
            let py = a.y.r0 + (f64::from(y) - a.y.d0) * ky;
            if !(px >= l - edge && px <= l + w + edge && py >= t - edge && py <= t + h + edge) {
                return;
            }
            // `as` saturates, so a point a hair outside lands in the first cell
            let col = (((px - l) * per_cell) as usize).min(cols - 1);
            let row = (((py - t) * per_cell) as usize).min(rows - 1);
            let at = row * cols + col;
            let Some(word) = taken.get_mut(at / 64) else {
                return;
            };
            if *word & (1 << (at % 64)) != 0 {
                return;
            }
            *word |= 1 << (at % 64);
            rects.push([px as f32 - half, py as f32 - half, DOT_SIZE_PX, DOT_SIZE_PX]);
            drawn.push((si as u32, i as u32));
        });
        if gaps {
            b.set_flag(FLAG_HAD_GAPS);
        }
        batches.push((si, rects.len()));
    }
    let radius = if rects.len() > DENSE_DOTS { 0.0 } else { half };
    let mut from = 0;
    let mut kept = 0;
    for (si, to) in batches {
        let batch = rects.get(from..to).unwrap_or_default();
        // a batch the list cannot take is dropped whole: its dots are not on screen
        let (floats, ints) = b.room();
        if floats > batch.len() * 4 && ints > batch.len() {
            drawn.copy_within(from..to, kept);
            kept += batch.len();
        }
        let rgba = series.get(si).and_then(|s| s.rgba);
        b.rect_batch(radius, batch, rgba.unwrap_or(PALETTE[si % PALETTE.len()]));
        from = to;
    }
    drawn.truncate(kept);
    drawn
}

#[cfg(test)]
mod tests {
    use crate::dl::ops::{FLAG_DROPPED_OPS, FLAG_HAD_GAPS};
    use crate::dl::{Builder, Decoded, Op, decode};
    use crate::error::ConfigError;
    use crate::layout::chart::{Laid, MixedLayout, build};
    use crate::layout::line::{LineScratch, build_lines};
    use crate::layout::{ChartConfig, Series, SeriesKind};
    use crate::text::FixedWidth;
    use crate::xs::Xs;

    fn dots<'a>(x: &'a [f64], y: &'a [f32]) -> Series<'a> {
        Series {
            x: Xs::Slice(x),
            y,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Scatter,
            axis: 0,
            candles: None,
            heat: None,
            pie: None,
        }
    }

    fn try_run(
        cfg: &ChartConfig,
        series: &[Series],
        labels: &[&str],
    ) -> Result<(MixedLayout, Decoded), ConfigError> {
        let (mut b, mut l) = (Builder::new(), Builder::new());
        let laid = build(
            cfg,
            series,
            labels,
            false,
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut b,
            &mut l,
        )?;
        let Laid::Mixed(m) = laid else {
            panic!("not the mixed route: {laid:?}");
        };
        Ok((m, decode(b.finish().bytes).unwrap()))
    }

    fn run(cfg: &ChartConfig, series: &[Series]) -> (MixedLayout, Decoded) {
        try_run(cfg, series, &[]).unwrap()
    }

    fn rects(d: &Decoded) -> usize {
        d.ops
            .iter()
            .map(|o| match o {
                Op::RectBatch { rects, .. } => rects.len(),
                _ => 0,
            })
            .sum()
    }

    #[test]
    fn scatter_alone_lays_out_unsorted_x() {
        let (x, y) = ([5.0, 1.0, 3.0], [1.0, 2.0, 3.0]);
        let (m, d) = run(&ChartConfig::default(), &[dots(&x, &y)]);
        assert_eq!((m.x.d0, m.x.d1), (1.0, 5.0));
        assert_eq!(m.dots, [(0, 0), (0, 1), (0, 2)]);
        assert_eq!(rects(&d), 3);
        assert!(!d.ops.iter().any(|o| matches!(o, Op::Polyline { .. })));
    }

    #[test]
    fn a_dot_is_a_six_pixel_circle_at_its_point() {
        let (m, d) = run(&ChartConfig::default(), &[dots(&[0.0, 1.0], &[0.0, 1.0])]);
        let Some(Op::RectBatch { radius, rects, .. }) =
            d.ops.iter().find(|o| matches!(o, Op::RectBatch { .. }))
        else {
            panic!("no dots");
        };
        let [x, y, w, h] = rects[0];
        assert_eq!((*radius, w, h), (3.0, 6.0, 6.0));
        assert!((f64::from(x + 3.0) - m.x.map(0.0)).abs() < 0.01);
        assert!((f64::from(y + 3.0) - m.axes[0].y.map(0.0)).abs() < 0.01);
    }

    #[test]
    fn dots_turn_square_when_the_chart_holds_too_many_to_draw_round() {
        // a 100-wide grid of points, one to a cell
        let grid = |n: usize| {
            let x: Vec<f64> = (0..n).map(|i| (i % 100) as f64).collect();
            let y: Vec<f32> = (0..n).map(|i| (i / 100) as f32).collect();
            (x, y)
        };
        let cfg = ChartConfig {
            width: 1000.0,
            height: 600.0,
            ..Default::default()
        };
        let radii = |sizes: &[usize]| -> Vec<f32> {
            let data: Vec<_> = sizes.iter().map(|&n| grid(n)).collect();
            let series: Vec<Series> = data.iter().map(|(x, y)| dots(x, y)).collect();
            let (m, d) = run(&cfg, &series);
            assert_eq!(m.dots.len(), sizes.iter().sum::<usize>());
            d.ops
                .iter()
                .filter_map(|o| match o {
                    Op::RectBatch { radius, .. } => Some(*radius),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(radii(&[5000]), [3.0]);
        assert_eq!(radii(&[5100]), [0.0]);
        // the count is of the whole chart, and every series gets the same shape
        assert_eq!(radii(&[3000, 3000]), [0.0, 0.0]);
    }

    #[test]
    fn one_dot_per_cell_and_the_first_point_wins() {
        let x = [0.0, 10.0, 0.0001];
        let y = [0.0, 10.0, 0.0001];
        let (m, _) = run(&ChartConfig::default(), &[dots(&x, &y)]);
        assert_eq!(m.dots, [(0, 0), (0, 1)]);
    }

    #[test]
    fn non_finite_points_are_skipped() {
        let x = [0.0, f64::NAN, 2.0, f64::INFINITY, 4.0];
        let y = [1.0, 2.0, f32::NAN, 3.0, 5.0];
        let (m, d) = run(&ChartConfig::default(), &[dots(&x, &y)]);
        assert_eq!(m.dots, [(0, 0), (0, 4)]);
        assert_eq!((m.x.d0, m.x.d1), (0.0, 4.0));
        assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn one_point_or_identical_points_draw_one_dot() {
        for (x, y) in [(vec![2.0], vec![3.0]), (vec![2.0; 4], vec![3.0; 4])] {
            let (m, _) = run(&ChartConfig::default(), &[dots(&x, &y)]);
            assert_eq!(m.dots, [(0, 0)]);
            assert!(m.x.d1 > m.x.d0);
        }
    }

    #[test]
    fn a_point_outside_a_fixed_range_is_not_drawn() {
        let cfg = ChartConfig {
            y_domain: Some((0.0, 1.0)),
            ..Default::default()
        };
        let (m, _) = run(&cfg, &[dots(&[0.0, 1.0], &[0.5, 10.0])]);
        assert_eq!(m.dots, [(0, 0)]);
    }

    #[test]
    fn a_hidden_scatter_draws_nothing_and_leaves_both_ranges() {
        let (x, y) = ([0.0, 1.0], [1.0, 2.0]);
        let far = [-1000.0, 1000.0];
        let tall = [-1000.0_f32, 1000.0];
        let mut hidden = dots(&far, &tall);
        hidden.visible = false;
        let cfg = ChartConfig::default();
        let with = run(&cfg, &[dots(&x, &y), hidden]).1;
        assert_eq!(with.ops, run(&cfg, &[dots(&x, &y)]).1.ops);
    }

    #[test]
    fn the_dot_cell_grows_until_the_list_holds_the_dots() {
        let x: Vec<f64> = (0..40_000).map(|i| f64::from(i % 200)).collect();
        let y: Vec<f32> = (0..40_000).map(|i| (i / 200) as f32).collect();
        let cfg = ChartConfig {
            width: 16_384.0,
            height: 16_384.0,
            ..Default::default()
        };
        let series: Vec<Series> = (0..32).map(|_| dots(&x, &y)).collect();
        let (m, d) = run(&cfg, &series);
        assert_eq!(d.header.flags & FLAG_DROPPED_OPS, 0);
        assert_eq!(rects(&d), m.dots.len());
        assert_eq!(m.dots.last().map(|d| d.0), Some(31));
    }

    #[test]
    fn lengths_must_match_and_the_line_layout_refuses_scatter() {
        let cfg = ChartConfig::default();
        let short = dots(&[0.0], &[1.0, 2.0]);
        assert_eq!(
            try_run(&cfg, &[short], &[]).err(),
            Some(ConfigError::LengthMismatch)
        );
        let r = build_lines(
            &cfg,
            &[dots(&[0.0], &[1.0])],
            &FixedWidth::default(),
            &mut LineScratch::default(),
            &mut Builder::new(),
        );
        assert_eq!(r.err(), Some(ConfigError::BarSeriesUnsupported));
    }

    #[test]
    fn scatter_on_categories_uses_the_index() {
        let series = [dots(&[0.0, 1.0], &[1.0, 2.0])];
        let (m, _) = try_run(&ChartConfig::default(), &series, &["a", "b"]).unwrap();
        assert_eq!(m.dots, [(0, 0), (0, 1)]);
        assert_eq!((m.x.d0, m.x.d1), (-0.5, 1.5));
    }
}
