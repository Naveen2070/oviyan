//! Bar chart layout.

use super::labels;
use super::{
    inside, plot_box, tick_step, validate_view, widen, y_label_rows, ChartConfig, Rect,
    GRID_STROKE, LABEL_GAP, PAD,
};
use crate::dl::ops::{HAlign, VAlign, FLAG_EMPTY_VIEWPORT, FLAG_HAD_GAPS};
use crate::dl::Builder;
use crate::error::ConfigError;
use crate::limits::MAX_LABELS;
use crate::scale::{snap_hairline, Band, Linear};
use crate::text::{safe_width, TextMeasurer};
use crate::ticks::{format_tick, nice_ticks};

/// Fraction of a band left empty between neighbouring bars.
pub const BAR_PADDING: f64 = 0.2;

/// One category label and one value per bar.
pub struct Bars<'a> {
    pub labels: &'a [&'a str],
    pub values: &'a [f32],
}

#[derive(Clone, Debug)]
pub struct BarLayout {
    pub plot: Rect,
    pub band: Band,
    pub y: Linear,
    pub y_ticks: Vec<f64>,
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
        band: Band::new(0, 0.0, 0.0, BAR_PADDING)?,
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
    if bars.labels.len() != n {
        return Err(ConfigError::LengthMismatch);
    }
    if n > MAX_LABELS {
        return Err(ConfigError::TooManyItems);
    }
    if cfg.width == 0.0 || cfg.height == 0.0 {
        return empty_layout(b);
    }

    // the baseline is always inside the domain, so bars grow from it in both directions
    let (y0, y1) = match cfg.y_domain {
        Some((lo, hi)) => (lo.into(), hi.into()),
        None => {
            let (lo, hi) = bars
                .values
                .iter()
                .filter(|v| v.is_finite())
                .fold((0.0f64, 0.0f64), |(lo, hi), &v| {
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
    let band = Band::new(n, l, r, BAR_PADDING)?;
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

    // category labels: centred under their band, pulled inside the viewport, then thinned
    let vw = f64::from(cfg.width);
    let half_bar = band.bandwidth() / 2.0;
    let cats: Vec<(&str, f64, f64)> = bars
        .labels
        .iter()
        .enumerate()
        .map(|(i, &s)| {
            let w: f64 = safe_width(measurer, s, font).into();
            (s, inside(band.start(i) + half_bar, w, vw), w)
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
    for (i, &v) in bars.values.iter().enumerate() {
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
        let (x, w) = (band.start(i), band.bandwidth());
        b.fill_rect(
            x as f32,
            top as f32,
            w as f32,
            (bottom - top) as f32,
            0.0,
            cfg.line_rgba,
        );
    }

    Ok(BarLayout {
        plot,
        band,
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

    fn run_cfg(
        cfg: &ChartConfig,
        labels: &[&str],
        values: &[f32],
    ) -> Result<(BarLayout, Decoded), ConfigError> {
        let mut b = Builder::new();
        let l = build_bar(
            cfg,
            &Bars { labels, values },
            &FixedWidth::default(),
            &mut b,
        )?;
        Ok((l, decode(b.finish().bytes).expect("layout output decodes")))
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
    fn single_bar_fills_plot_width() {
        let (l, d) = run(&["only"], &[5.0]).unwrap();
        let r = rects(&d);
        assert_eq!(r.len(), 1);
        assert!((r[0].0 - l.plot.x).abs() < 1e-4);
        assert!((r[0].2 - l.plot.w).abs() < 1e-4);
    }

    #[test]
    fn bars_are_flush_to_plot_edges() {
        let (l, d) = run(&["a", "b", "c", "d", "e"], &[3.0, 7.0, 5.0, 9.0, 1.0]).unwrap();
        let r = rects(&d);
        assert_eq!(r.len(), 5);
        assert!((r[0].0 - l.plot.x).abs() < 1e-4);
        let last = r[4];
        assert!((last.0 + last.2 - (l.plot.x + l.plot.w)).abs() < 1e-4);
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
            values: &[1.0, 2.0],
        };
        build_bar(&ChartConfig::default(), &ok, &m, &mut b).unwrap();
        let bad = Bars {
            labels: &["a"],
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
        ) {
            let labels: Vec<&str> = values.iter().map(|_| "lbl").collect();
            let cfg = ChartConfig { width, height, dpr, font_size, y_ticks, y_domain: dom, ..Default::default() };
            let mut b = Builder::new();
            if build_bar(&cfg, &Bars { labels: &labels, values: &values }, &FixedWidth::default(), &mut b).is_ok() {
                prop_assert!(decode(b.finish().bytes).is_ok());
            }
        }
    }
}
