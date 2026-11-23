//! Line chart layout.

use super::labels;
use super::{
    inside, plot_box, tick_step, validate_view, widen, y_label_rows, ChartConfig, Rect,
    GRID_STROKE, LABEL_GAP, SERIES_STROKE,
};
use crate::dl::ops::{HAlign, VAlign, FLAG_EMPTY_VIEWPORT};
use crate::dl::Builder;
use crate::downsample::{query, scan, Pyramid, Window};
use crate::error::ConfigError;
use crate::limits::MAX_SERIES_LEN;
use crate::scale::{snap_hairline, Linear};
use crate::text::{safe_width, TextMeasurer};
use crate::ticks::{format_tick, nice_ticks};

/// Reusable downsampling buffers.
#[derive(Default)]
pub struct LineScratch {
    pub out: Vec<f32>,
    pub breaks: Vec<u32>,
}

#[derive(Clone, Debug)]
pub struct LineLayout {
    pub plot: Rect,
    pub x: Linear,
    pub y: Linear,
    pub x_ticks: Vec<f64>,
    pub y_ticks: Vec<f64>,
}

fn validate(cfg: &ChartConfig, x: &[f64], y: &[f32]) -> Result<(), ConfigError> {
    use ConfigError::*;
    validate_view(cfg)?;
    if x.len() != y.len() {
        return Err(LengthMismatch);
    }
    if x.len() > MAX_SERIES_LEN {
        return Err(TooManyItems);
    }
    Ok(())
}

/// `UnsortedX` unless every x is finite and x is non-decreasing. O(n): run it once per data
/// change (or keep the property incrementally on append), not once per frame.
pub fn validate_x(x: &[f64]) -> Result<(), ConfigError> {
    if x.iter().all(|v| v.is_finite()) && x.is_sorted() {
        Ok(())
    } else {
        Err(ConfigError::UnsortedX)
    }
}

/// Layout returned with an empty list (zero viewport or no room for a plot).
fn empty_layout(b: &mut Builder) -> LineLayout {
    b.set_flag(FLAG_EMPTY_VIEWPORT);
    let unit = Linear {
        d0: 0.0,
        d1: 1.0,
        r0: 0.0,
        r1: 0.0,
    };
    LineLayout {
        plot: Rect {
            x: 0.0,
            y: 0.0,
            w: 0.0,
            h: 0.0,
        },
        x: unit,
        y: unit,
        x_ticks: Vec::new(),
        y_ticks: Vec::new(),
    }
}

/// Lays out a line chart and records it into `b` (reset first). Invalid config is an error; bad
/// data (non-finite y, empty series) becomes gaps or an axes-only chart. `pyr`, when given and
/// built over `y`, makes the y extent and the downsampling O(log n) per pixel column.
/// Checks x with [`validate_x`] (O(n)); per-frame callers that already know x is valid use
/// [`build_line_prevalidated`].
pub fn build_line(
    cfg: &ChartConfig,
    x: &[f64],
    y: &[f32],
    pyr: Option<&Pyramid>,
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<LineLayout, ConfigError> {
    // reset first: an Err leaves an empty valid list, never the previous frame
    b.reset(cfg.width, cfg.height, cfg.dpr);
    validate(cfg, x, y)?; // before validate_x, so config errors keep priority over UnsortedX
    validate_x(x)?;
    build_line_prevalidated(cfg, x, y, pyr, measurer, scratch, b)
}

/// [`build_line`] without the O(n) x scan; every other config and length rule is still checked.
/// The caller guarantees x is finite and non-decreasing (checked once with [`validate_x`], or
/// maintained incrementally on append). If that guarantee is broken the chart is garbage but
/// safe: the call is total, never panics, and the list stays finite and decodable.
pub fn build_line_prevalidated(
    cfg: &ChartConfig,
    x: &[f64],
    y: &[f32],
    pyr: Option<&Pyramid>,
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
) -> Result<LineLayout, ConfigError> {
    b.reset(cfg.width, cfg.height, cfg.dpr); // an Err leaves an empty list, not a stale chart
    validate(cfg, x, y)?;
    if cfg.width == 0.0 || cfg.height == 0.0 {
        return Ok(empty_layout(b));
    }

    // x is finite and sorted, so its ends are its extent (the filter only matters when the
    // caller of build_line_prevalidated broke that promise)
    let ends = x.first().copied().zip(x.last().copied());
    let (x0, x1) = widen(
        cfg.x_domain
            .or(ends.filter(|&(a, b)| a.is_finite() && b.is_finite() && a <= b))
            .unwrap_or((0.0, 1.0)),
        f64::MAX,
    );

    let (y0, y1) = match cfg.y_domain {
        Some((a, b)) => (a.into(), b.into()),
        None => {
            let (lo, hi) = (
                x.partition_point(|&v| v < x0),
                x.partition_point(|&v| v <= x1),
            );
            let linear = Pyramid::default(); // empty: visible_minmax falls back to a linear pass
            match pyr.unwrap_or(&linear).visible_minmax(y, lo, hi) {
                Some((a, b)) => {
                    let (a, b) = (f64::from(a), f64::from(b));
                    let pad = (b - a) * 0.05;
                    let fits = ((a - pad) as f32).is_finite() && ((b + pad) as f32).is_finite();
                    if fits {
                        (a - pad, b + pad)
                    } else {
                        (a, b)
                    }
                }
                None => (0.0, 1.0),
            }
        }
    };
    // the window works in f32; the y scale uses the same narrowed domain so ticks match the data
    let (y0, y1) = widen((y0, y1), f32::MAX.into());
    let (y_min, y_max) = (y0 as f32, y1 as f32);
    let (y0, y1) = (f64::from(y_min), f64::from(y_max));

    let x_ticks = nice_ticks(x0, x1, cfg.x_ticks);
    let y_ticks = nice_ticks(y0, y1, cfg.y_ticks);

    let font = cfg.font_size;
    let label = |ticks: &[f64], d0, d1| -> Vec<(String, f64)> {
        let step = tick_step(ticks, d0, d1);
        ticks
            .iter()
            .map(|&v| {
                let s = format_tick(v, step);
                let w = safe_width(measurer, &s, font).into();
                (s, w)
            })
            .collect()
    };
    let x_labels = label(&x_ticks, x0, x1);
    let y_labels = label(&y_ticks, y0, y1);

    let gap = f64::from(LABEL_GAP);
    let widest = y_labels.iter().map(|l| l.1).fold(0.0, f64::max);
    let Some((l, t, plot_w, plot_h)) = plot_box(cfg, widest) else {
        return Ok(empty_layout(b));
    };
    let (r, bt) = (l + plot_w, t + plot_h);
    let xs = Linear {
        d0: x0,
        d1: x1,
        r0: l,
        r1: r,
    };
    let ys = Linear {
        d0: y0,
        d1: y1,
        r0: bt,
        r1: t,
    };
    let plot = Rect {
        x: l as f32,
        y: t as f32,
        w: plot_w as f32,
        h: plot_h as f32,
    };

    let window = Window {
        x0,
        x1,
        width_px: plot_w as usize, // <= MAX_WIDTH_PX
        height_px: plot.h,
        y_min,
        y_max,
        ox: plot.x,
        oy: plot.y,
    };
    let (out, breaks) = (&mut scratch.out, &mut scratch.breaks);
    match pyr {
        Some(p) => query(p, x, y, &window, cfg.mode, out, breaks),
        None => scan(x, y, &window, cfg.mode, out, breaks),
    };

    let snap = |v: f64| snap_hairline(v as f32, GRID_STROKE, cfg.dpr);
    let (lf, rf, tf, bf) = (l as f32, r as f32, t as f32, bt as f32);
    let (ax, ay) = (snap(l), snap(bt));
    // a grid line on an axis is skipped: the axis is drawn over it anyway
    for &v in &y_ticks {
        let py = snap(ys.map(v));
        if py != ay {
            b.line(lf, py, rf, py, GRID_STROKE, cfg.grid_rgba, 0);
        }
    }
    for &v in &x_ticks {
        let px = snap(xs.map(v));
        if px != ax {
            b.line(px, tf, px, bf, GRID_STROKE, cfg.grid_rgba, 0);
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
    // label centres are pulled inside the viewport (centred when wider than it), then thinned
    let vw = f64::from(cfg.width);
    let centres: Vec<f64> = x_ticks
        .iter()
        .zip(&x_labels)
        .map(|(&v, (_, w))| inside(xs.map(v), *w, vw))
        .collect();
    let spans: Vec<(f32, f32)> = centres
        .iter()
        .zip(&x_labels)
        .map(|(c, (_, w))| ((c - w / 2.0) as f32, (c + w / 2.0) as f32))
        .collect();
    let keep = labels::thin(&spans, LABEL_GAP);
    let ty = (bt + gap) as f32;
    for ((&c, (s, _)), k) in centres.iter().zip(&x_labels).zip(keep) {
        if k {
            let px = c as f32;
            b.text(
                px,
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

    // plot is finite (checked above), so the clip is never dropped and Restore balances it
    b.clip_rect(plot.x, plot.y, plot.w, plot.h);
    b.polyline_runs(out, breaks, SERIES_STROKE, cfg.line_rgba, 0);
    b.restore();

    Ok(LineLayout {
        plot,
        x: xs,
        y: ys,
        x_ticks,
        y_ticks,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::ops::{text_flags, Dir, FLAG_HAD_GAPS, POLY_ROUND_CAPS};
    use crate::dl::{decode, Decoded, Op};
    use crate::downsample::LineMode;
    use crate::text::{FixedWidth, Scaled};
    use proptest::prelude::*;

    fn run_with(
        cfg: &ChartConfig,
        x: &[f64],
        y: &[f32],
        m: &dyn TextMeasurer,
    ) -> Result<(LineLayout, Decoded), ConfigError> {
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let l = build_line(cfg, x, y, None, m, &mut s, &mut b)?;
        Ok((l, decode(b.finish().bytes).expect("layout output decodes")))
    }

    fn run(cfg: &ChartConfig, x: &[f64], y: &[f32]) -> Result<(LineLayout, Decoded), ConfigError> {
        run_with(cfg, x, y, &FixedWidth::default())
    }

    fn count(d: &Decoded, f: fn(&Op) -> bool) -> usize {
        d.ops.iter().filter(|o| f(o)).count()
    }

    fn is_poly(o: &Op) -> bool {
        matches!(o, Op::Polyline { .. })
    }

    fn texts(d: &Decoded) -> Vec<String> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, .. } => Some(text.clone()),
                _ => None,
            })
            .collect()
    }

    fn series(n: usize) -> (Vec<f64>, Vec<f32>) {
        (0..n).map(|i| (i as f64, ((i * 37) % 101) as f32)).unzip()
    }

    #[test]
    fn empty_series_draws_axes_only() {
        let (_, d) = run(&ChartConfig::default(), &[], &[]).unwrap();
        assert_eq!(count(&d, is_poly), 0);
        assert!(count(&d, |o| matches!(o, Op::Line { .. })) >= 2);
        let t = texts(&d);
        assert!(t.contains(&"0.0".to_string()), "{t:?}");
        // x labels are the centre/top ones; the last tick on the domain end must keep its label
        let x_flags = text_flags(HAlign::Center, VAlign::Top, Dir::Auto);
        let x_labels: Vec<_> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, flags, x, .. } if *flags == x_flags => Some((text.clone(), *x)),
                _ => None,
            })
            .collect();
        let width = ChartConfig::default().width;
        assert_eq!(
            x_labels.last().map(|l| l.0.as_str()),
            Some("1.0"),
            "{x_labels:?}"
        );
        for (s, x) in &x_labels {
            let half = FixedWidth::default().measure(s, 12.0) / 2.0;
            assert!(x - half >= 0.0 && x + half <= width, "{s} at {x}");
        }
    }

    #[test]
    fn all_nan_series_matches_empty() {
        let cfg = ChartConfig::default();
        let (le, de) = run(&cfg, &[], &[]).unwrap();
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        let (ln, dn) = run(&cfg, &x, &[f32::NAN; 10]).unwrap();
        assert_eq!(count(&dn, is_poly), 0);
        assert_eq!(ln.y_ticks, le.y_ticks);
        assert_eq!((ln.y.d0, ln.y.d1), (le.y.d0, le.y.d1));
        assert_eq!(dn.header.flags, de.header.flags);
    }

    #[test]
    fn single_point_draws_dot() {
        let (_, d) = run(&ChartConfig::default(), &[3.0], &[7.0]).unwrap();
        let polys: Vec<_> = d.ops.iter().filter(|o| is_poly(o)).collect();
        assert_eq!(polys.len(), 1);
        let Op::Polyline { flags, points, .. } = polys[0] else {
            unreachable!()
        };
        assert_eq!(points.len(), 4);
        assert_eq!(*flags, POLY_ROUND_CAPS);
    }

    #[test]
    fn constant_series_has_nondegenerate_domain() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        let (l, d) = run(&ChartConfig::default(), &x, &[5.0; 10]).unwrap();
        assert!(l.y_ticks.len() >= 2, "{:?}", l.y_ticks);
        assert!(l.y.d0 < l.y.d1);
        let p = l.plot;
        for o in &d.ops {
            if let Op::Polyline { points, .. } = o {
                for py in points.iter().skip(1).step_by(2) {
                    assert!(*py >= p.y && *py <= p.y + p.h, "{py}");
                }
            }
        }
    }

    #[test]
    fn large_constant_series_keeps_nondegenerate_f32_domain() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        for v in [1.6e7f32, 1e8, 1.7e9, 1e30] {
            let (l, d) = run(&ChartConfig::default(), &x, &[v; 10]).unwrap();
            assert!(l.y.d0 < l.y.d1, "{v}");
            assert!((l.y.d0 as f32) < (l.y.d1 as f32), "{v}");
            assert!(l.y_ticks.len() >= 2, "{v}: {:?}", l.y_ticks);
            let p = l.plot;
            let mut ys = Vec::new();
            for o in &d.ops {
                if let Op::Polyline { points, .. } = o {
                    ys.extend(points.iter().skip(1).step_by(2).copied());
                }
            }
            assert!(!ys.is_empty(), "{v}");
            for py in &ys {
                assert!(*py >= p.y && *py <= p.y + p.h, "{v}: {py}");
            }
            assert!(ys.iter().any(|&py| py < p.y + p.h), "{v}: on the x axis");
        }
    }

    #[test]
    fn domains_at_the_float_limits_stay_finite() {
        let x: Vec<f64> = (0..10).map(f64::from).collect();
        for v in [f32::MAX, -f32::MAX] {
            let (l, d) = run(&ChartConfig::default(), &x, &[v; 10]).unwrap();
            assert!(l.y.d0.is_finite() && l.y.d1.is_finite(), "{v}");
            assert!(
                (l.y.d0 as f32).is_finite() && (l.y.d1 as f32).is_finite(),
                "{v}"
            );
            assert!((l.y.d0 as f32) < (l.y.d1 as f32), "{v}");
            assert_eq!(count(&d, is_poly), 1, "{v}");
        }
        for v in [1.7e308, f64::MAX, -f64::MAX] {
            let (l, d) = run(&ChartConfig::default(), &[v, v], &[1.0, 2.0]).unwrap();
            assert!(
                l.x.d0.is_finite() && l.x.d1.is_finite() && l.x.d0 < l.x.d1,
                "{v}"
            );
            assert_eq!(count(&d, is_poly), 1, "{v}");
        }
    }

    #[test]
    fn single_point_at_huge_x_draws_dot() {
        let (l, d) = run(&ChartConfig::default(), &[1e16], &[7.0]).unwrap();
        assert!(l.x.d0 < l.x.d1);
        let polys: Vec<_> = d.ops.iter().filter(|o| is_poly(o)).collect();
        assert_eq!(polys.len(), 1);
        let Op::Polyline { flags, points, .. } = polys[0] else {
            unreachable!()
        };
        assert_eq!(points.len(), 4);
        assert_eq!(*flags, POLY_ROUND_CAPS);
    }

    #[test]
    fn gap_splits_polyline() {
        let x: Vec<f64> = (0..100).map(f64::from).collect();
        let mut y: Vec<f32> = (0..100u16).map(f32::from).collect();
        y[50] = f32::NAN;
        let (_, d) = run(&ChartConfig::default(), &x, &y).unwrap();
        assert_eq!(count(&d, is_poly), 2);
        assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn invalid_config_codes() {
        use ConfigError::*;
        let (x, y) = series(10);
        let err = |cfg: ChartConfig, x: &[f64], y: &[f32]| run(&cfg, x, y).unwrap_err();
        let base = ChartConfig::default;
        for dpr in [f32::NAN, 0.0, -1.0, 17.0] {
            assert_eq!(err(ChartConfig { dpr, ..base() }, &x, &y), InvalidDpr);
        }
        let w = |width| ChartConfig { width, ..base() };
        assert_eq!(err(w(f32::NAN), &x, &y), InvalidViewport);
        assert_eq!(err(w(-1.0), &x, &y), InvalidViewport);
        assert_eq!(err(w(20000.0), &x, &y), ViewportTooLarge);
        let ticks = ChartConfig {
            y_ticks: 65,
            ..base()
        };
        assert_eq!(err(ticks, &x, &y), InvalidTickCount);
        let font = ChartConfig {
            font_size: 0.0,
            ..base()
        };
        assert_eq!(err(font, &x, &y), InvalidFontSize);
        assert_eq!(err(base(), &[1.0, 0.0], &[0.0, 0.0]), UnsortedX);
        assert_eq!(err(base(), &[0.0, f64::NAN], &[0.0, 0.0]), UnsortedX);
        assert_eq!(err(base(), &x, &y[1..]), LengthMismatch);
        let inv = ChartConfig {
            y_domain: Some((2.0, 1.0)),
            ..base()
        };
        assert_eq!(err(inv, &x, &y), InvalidDomain);
        let nan = ChartConfig {
            x_domain: Some((0.0, f64::NAN)),
            ..base()
        };
        assert_eq!(err(nan, &x, &y), InvalidDomain);
    }

    #[test]
    fn error_leaves_an_empty_list_not_the_previous_frame() {
        let (x, y) = series(10);
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        build_line(&ChartConfig::default(), &x, &y, None, &m, &mut s, &mut b).unwrap();
        let bad = ChartConfig {
            dpr: 0.0,
            ..Default::default()
        };
        assert!(build_line(&bad, &x, &y, None, &m, &mut s, &mut b).is_err());
        assert!(decode(b.finish().bytes).unwrap().ops.is_empty());
        assert!(build_line(
            &ChartConfig::default(),
            &[1.0, 0.0],
            &y[..2],
            None,
            &m,
            &mut s,
            &mut b
        )
        .is_err());
        assert!(decode(b.finish().bytes).unwrap().ops.is_empty());
    }

    #[test]
    fn viewport_checks_both_dimensions_before_caps() {
        use ConfigError::*;
        let (x, y) = series(10);
        let cfg = |width, height, dpr| ChartConfig {
            width,
            height,
            dpr,
            ..Default::default()
        };
        assert_eq!(
            run(&cfg(20000.0, f32::NAN, 1.0), &x, &y).unwrap_err(),
            InvalidViewport
        );
        assert_eq!(
            run(&cfg(640.0, f32::NAN, 1.0), &x, &y).unwrap_err(),
            InvalidViewport
        );
        assert_eq!(
            run(&cfg(640.0, 20000.0, 1.0), &x, &y).unwrap_err(),
            ViewportTooLarge
        );
        let (_, d) = run(&cfg(640.0, 360.0, 1.5), &x, &y).unwrap();
        assert_eq!(d.header.dpr, 1.5);
        assert_eq!(count(&d, is_poly), 1);
    }

    /// Text ops with the given flags as (x, y, text).
    fn labels_with(d: &Decoded, h: HAlign, v: VAlign) -> Vec<(f32, f32, String)> {
        let want = text_flags(h, v, Dir::Auto);
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text {
                    x, y, flags, text, ..
                } if *flags == want => Some((*x, *y, text.clone())),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn y_labels_are_thinned_and_inside_the_viewport() {
        let (x, y) = series(10);
        let cfg = ChartConfig {
            height: 70.0,
            y_ticks: 30,
            ..Default::default()
        };
        let (l, d) = run(&cfg, &x, &y).unwrap();
        assert!(l.y_ticks.len() > 4, "{:?}", l.y_ticks);
        let mut ys: Vec<f32> = labels_with(&d, HAlign::Right, VAlign::Middle)
            .iter()
            .map(|l| l.1)
            .collect();
        assert!(!ys.is_empty() && ys.len() < l.y_ticks.len(), "{ys:?}");
        ys.sort_by(f32::total_cmp);
        let half = cfg.font_size / 2.0;
        for w in ys.windows(2) {
            assert!(w[1] - w[0] >= cfg.font_size + LABEL_GAP, "{ys:?}");
        }
        assert!(
            ys.iter()
                .all(|&v| v - half >= 0.0 && v + half <= cfg.height),
            "{ys:?}"
        );
    }

    #[test]
    fn y_label_thinning_keeps_the_baseline_label() {
        let (x, y) = series(2000);
        for (height, ticks) in [(120.0, 5), (120.0, 30), (70.0, 30)] {
            let cfg = ChartConfig {
                height,
                y_ticks: ticks,
                ..Default::default()
            };
            let (l, d) = run(&cfg, &x, &y).unwrap();
            let shown = labels_with(&d, HAlign::Right, VAlign::Middle);
            assert!(shown.len() < l.y_ticks.len(), "{height}: nothing thinned");
            let step = tick_step(&l.y_ticks, l.y.d0, l.y.d1);
            let lowest = format_tick(l.y_ticks[0], step);
            assert!(
                shown.iter().any(|s| s.2 == lowest),
                "{height}/{ticks}: {lowest} missing from {shown:?}"
            );
        }
    }

    #[test]
    fn no_grid_line_on_top_of_an_axis() {
        let (x, y) = series(20);
        for dpr in [1.0, 1.5, 2.0] {
            let cfg = ChartConfig {
                dpr,
                ..Default::default()
            };
            let (_, d) = run(&cfg, &x, &y).unwrap();
            let ls = lines(&d);
            for (i, a) in ls.iter().enumerate() {
                assert!(
                    !ls[i + 1..].contains(a),
                    "duplicate line {a:?} at dpr {dpr}"
                );
            }
        }
    }

    struct WideLong;
    impl TextMeasurer for WideLong {
        fn measure(&self, s: &str, size: f32) -> f32 {
            if s.len() > 6 {
                10_000.0
            } else {
                FixedWidth::default().measure(s, size)
            }
        }
    }

    #[test]
    fn x_label_wider_than_viewport_is_centred() {
        let cfg = ChartConfig {
            x_domain: Some((1e9, 1e9 + 1.0)),
            ..Default::default()
        };
        let (_, d) = run_with(&cfg, &[1e9], &[1.0], &WideLong).unwrap();
        let xl = labels_with(&d, HAlign::Center, VAlign::Top);
        assert_eq!(xl.len(), 1, "{xl:?}");
        assert_eq!(xl[0].0, cfg.width / 2.0);
    }

    #[test]
    fn zero_viewport_is_empty_list() {
        let (x, y) = series(10);
        for (width, height) in [(0.0, 100.0), (100.0, 0.0), (10.0, 10.0)] {
            let cfg = ChartConfig {
                width,
                height,
                ..Default::default()
            };
            let (_, d) = run(&cfg, &x, &y).unwrap();
            assert_eq!(d.header.flags, FLAG_EMPTY_VIEWPORT, "{width}x{height}");
            assert!(d.ops.is_empty());
        }
    }

    struct NanMeasurer;
    impl TextMeasurer for NanMeasurer {
        fn measure(&self, _: &str, _: f32) -> f32 {
            f32::NAN
        }
    }

    #[test]
    fn perturbed_measurer_never_breaks_layout() {
        let (x, y) = series(50);
        let cfg = ChartConfig::default();
        let ms: [&dyn TextMeasurer; 3] = [
            &Scaled(FixedWidth::default(), 0.9),
            &Scaled(FixedWidth::default(), 1.1),
            &NanMeasurer,
        ];
        for m in ms {
            let (l, d) = run_with(&cfg, &x, &y, m).unwrap();
            assert_eq!(count(&d, is_poly), 1);
            assert!(l.plot.w > 0.0 && l.plot.h > 0.0);
        }
    }

    #[test]
    fn layout_is_deterministic_and_reusable() {
        let (x, y) = series(5000);
        let cfg = ChartConfig {
            mode: LineMode::M4,
            ..Default::default()
        };
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        let pyr = Pyramid::new(&y);
        let l = build_line(&cfg, &x, &y, Some(&pyr), &m, &mut s, &mut b).unwrap();
        // reduction must run, or query just delegates to scan and the comparison below is vacuous
        let cols = l.plot.w as usize;
        assert!(x.len() > 2 * cols, "{} samples, {cols} columns", x.len());
        assert!(s.out.len() / 2 <= 4 * cols);
        let first = b.finish().to_owned();
        build_line(&cfg, &x, &y, Some(&pyr), &m, &mut s, &mut b).unwrap();
        assert_eq!(b.finish().bytes, &first[..]);
        // pyramid and linear scan agree
        build_line(&cfg, &x, &y, None, &m, &mut s, &mut b).unwrap();
        assert_eq!(b.finish().bytes, &first[..]);
    }

    #[test]
    fn validate_x_rejects_unsorted_and_non_finite() {
        assert_eq!(validate_x(&[]), Ok(()));
        assert_eq!(validate_x(&[0.0, 0.0, 1.0]), Ok(()));
        for bad in [
            &[1.0, 0.0][..],
            &[0.0, f64::NAN],
            &[f64::NEG_INFINITY, 0.0],
            &[0.0, f64::INFINITY],
        ] {
            assert_eq!(validate_x(bad), Err(ConfigError::UnsortedX), "{bad:?}");
        }
    }

    #[test]
    fn prevalidated_trusts_x_but_stays_total() {
        let cfg = ChartConfig::default();
        let m = FixedWidth::default();
        let (mut b, mut s) = (Builder::new(), LineScratch::default());
        let y = [1.0f32, 2.0, 3.0, 4.0, 5.0];
        let pyr = Pyramid::new(&y);
        for x in [
            [3.0, 1.0, 2.0, -5.0, 0.0],
            [f64::NAN, 1.0, 2.0, 3.0, f64::NAN],
            [f64::INFINITY, 1.0, f64::NEG_INFINITY, 3.0, 1.7e308],
        ] {
            let r = build_line(&cfg, &x, &y, None, &m, &mut s, &mut b);
            assert_eq!(r.unwrap_err(), ConfigError::UnsortedX, "{x:?}");
            for p in [None, Some(&pyr)] {
                build_line_prevalidated(&cfg, &x, &y, p, &m, &mut s, &mut b).unwrap();
                decode(b.finish().bytes).expect("decodes");
            }
        }
        // every other rule is still checked
        let x = [0.0, 1.0];
        let r = build_line_prevalidated(&cfg, &x, &y, None, &m, &mut s, &mut b);
        assert_eq!(r.unwrap_err(), ConfigError::LengthMismatch);
        let bad = ChartConfig {
            dpr: 0.0,
            ..Default::default()
        };
        let r = build_line_prevalidated(&bad, &x, &y[..2], None, &m, &mut s, &mut b);
        assert_eq!(r.unwrap_err(), ConfigError::InvalidDpr);
        // error order is unchanged: config errors win over UnsortedX
        let r = build_line(&bad, &[1.0, 0.0], &y[..2], None, &m, &mut s, &mut b);
        assert_eq!(r.unwrap_err(), ConfigError::InvalidDpr);
    }

    fn lines(d: &Decoded) -> Vec<[f32; 4]> {
        d.ops
            .iter()
            .filter_map(|o| match *o {
                Op::Line { x0, y0, x1, y1, .. } => Some([x0, y0, x1, y1]),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn dpr_changes_only_snapping() {
        let (x, y) = series(20);
        let cfg = |dpr| ChartConfig {
            width: 320.0,
            height: 180.0,
            dpr,
            ..Default::default()
        };
        let (_, a) = run(&cfg(1.0), &x, &y).unwrap();
        let (_, b) = run(&cfg(2.0), &x, &y).unwrap();
        let kinds = |d: &Decoded| -> Vec<_> { d.ops.iter().map(std::mem::discriminant).collect() };
        assert_eq!(kinds(&a), kinds(&b));
        assert_eq!((a.header.dpr, b.header.dpr), (1.0, 2.0));
        assert_ne!(lines(&a), lines(&b));
        let polys =
            |d: &Decoded| -> Vec<Op> { d.ops.iter().filter(|o| is_poly(o)).cloned().collect() };
        assert_eq!(polys(&a), polys(&b));
    }

    fn odd_f32() -> impl Strategy<Value = f32> {
        prop_oneof![
            4 => -100.0f32..2000.0,
            1 => any::<f32>(),
            1 => Just(f32::NAN),
            1 => Just(0.0f32),
        ]
    }

    proptest! {
        #[test]
        fn build_line_is_total(
            width in odd_f32(),
            height in odd_f32(),
            dpr in prop_oneof![Just(1.0f32), Just(2.0f32), odd_f32()],
            font_size in prop_oneof![Just(12.0f32), odd_f32()],
            x_ticks in 0usize..70,
            y_ticks in 0usize..70,
            m4 in any::<bool>(),
            ys in prop::collection::vec(prop_oneof![odd_f32(), any::<f32>()], 0..400),
            xraw in prop::collection::vec(any::<f64>(), 0..400),
            sorted in any::<bool>(),
            x_domain in prop::option::of((-1e3f64..1e3, 0.0f64..1e3)),
            y_domain in prop::option::of((odd_f32(), odd_f32())),
            use_pyr in any::<bool>(),
        ) {
            let x: Vec<f64> = if sorted {
                (0..ys.len()).map(|i| (i / 2) as f64 * 0.5).collect()
            } else {
                xraw
            };
            let cfg = ChartConfig {
                width, height, dpr, font_size, x_ticks, y_ticks,
                mode: if m4 { LineMode::M4 } else { LineMode::MinMax },
                x_domain: x_domain.map(|(a, s)| (a, a + s)),
                y_domain,
                ..Default::default()
            };
            let pyr = Pyramid::new(&ys);
            let (mut b, mut s) = (Builder::new(), LineScratch::default());
            let m = FixedWidth::default();
            let p = use_pyr.then_some(&pyr);
            let checked = build_line(&cfg, &x, &ys, p, &m, &mut s, &mut b);
            if checked.is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
            // skipping the x check never panics and never breaks the list
            let trusted = build_line_prevalidated(&cfg, &x, &ys, p, &m, &mut s, &mut b);
            if matches!(checked, Ok(_) | Err(ConfigError::UnsortedX)) {
                prop_assert!(trusted.is_ok(), "{:?}", trusted);
            }
            if trusted.is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
        }
    }
}
