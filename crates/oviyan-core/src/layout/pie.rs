//! Pie and donut charts: one `Arc` per slice, a label with a leader line beside it, and a legend
//! entry per slice.

use super::legend::{LegendBox, LegendItem, NO_RECT, compose, fit_label};
use super::{ChartConfig, PAD, PALETTE, Rect, SeriesKind};
use crate::dl::Builder;
use crate::dl::ops::{FLAG_EMPTY_VIEWPORT, FLAG_HAD_GAPS, HAlign, VAlign};
use crate::error::ConfigError;
use crate::math;
use crate::text::{TextMeasurer, safe_width};
use core::f64::consts::{FRAC_PI_2, TAU};

/// The slice small values are gathered into.
const OTHER: &str = "Other";
const OTHER_RGBA: u32 = 0xA0AEC0FF;
/// A value under this share of the total is small.
const SMALL: f64 = 0.02;
/// Values are f32, so a share meant to be exactly a threshold can come out this much under it.
const ROUNDING: f64 = 1e-6;
/// Room kept outside the ring for the hover outline.
pub(super) const RING: f64 = 4.0;
/// The radial and the flat part of a leader line, and the space to the text.
const LEADER: f64 = 8.0;
const TEXT_GAP: f64 = 4.0;
/// Under this outer radius the labels go and the ring takes their room.
const MIN_LABELLED_RADIUS: f64 = 20.0;

/// What a pie series has besides its values; the slice names are the labels of the chart.
#[derive(Clone, Copy, Debug)]
pub struct Pie<'a> {
    /// The hole, as a fraction of the outer radius; 0 for a pie, at most 0.9.
    pub inner: f32,
    /// The names of the slices not drawn.
    pub hidden: &'a [&'a str],
}

/// One slice, hidden ones included.
#[derive(Clone, Debug, PartialEq)]
pub struct Slice {
    pub name: String,
    /// Of `Other`, the sum of what it gathers.
    pub value: f64,
    /// Of the visible total, 0 to 1; 0 when hidden.
    pub share: f64,
    /// Index of its value; of `Other`, the lowest one it gathers.
    pub first: u32,
    pub visible: bool,
    pub rgba: u32,
    /// Radians, 0 is +x, clockwise; equal when hidden.
    pub start: f32,
    pub end: f32,
}

/// Where a pie's parts ended up.
#[derive(Clone, Debug)]
pub struct PieLayout {
    /// The chart area beside the legend, less the padding.
    pub plot: Rect,
    pub cx: f32,
    pub cy: f32,
    pub r_inner: f32,
    pub r_outer: f32,
    pub slices: Vec<Slice>,
    pub legend: Option<LegendBox>,
    /// Item `k` is slice `k`.
    pub items: Vec<LegendItem>,
}

/// The slices of `values`: those above 0 in order, the small ones gathered at the end.
pub fn slices(values: &[f32], names: &[&str], hidden: &[&str]) -> Vec<Slice> {
    let valid: Vec<(usize, &str, f64)> = values
        .iter()
        .zip(names)
        .enumerate()
        .filter(|(_, (v, _))| v.is_finite() && **v > 0.0)
        .map(|(i, (&v, &name))| (i, name, f64::from(v)))
        .collect();
    let total: f64 = valid.iter().map(|v| v.2).sum();
    let small = |&(_, name, v): &(usize, &str, f64)| name != OTHER && v / total < SMALL - ROUNDING;
    let group = valid.iter().filter(|v| small(v)).count() >= 2;
    let gathered = |v: &(usize, &str, f64)| group && (small(v) || v.1 == OTHER);
    let mut out: Vec<Slice> = Vec::new();
    let slice = |name: &str, value: f64, first: usize, rgba: u32| Slice {
        name: name.into(),
        value,
        share: 0.0,
        first: first as u32,
        visible: !hidden.contains(&name),
        rgba,
        start: 0.0,
        end: 0.0,
    };
    for &(i, name, v) in valid.iter().filter(|v| !gathered(v)) {
        let rgba = PALETTE[out.len() % PALETTE.len()];
        out.push(slice(name, v, i, rgba));
    }
    // the ring closes on the first slice, so the last must not share its colour
    let named = out.len();
    if let Some(last) = out.last_mut()
        && named > 1
        && (named - 1).is_multiple_of(PALETTE.len())
    {
        last.rgba = PALETTE[4];
    }
    if let Some(&(first, ..)) = valid.iter().find(|v| gathered(v)) {
        let sum = valid.iter().filter(|v| gathered(v)).map(|v| v.2).sum();
        out.push(slice(OTHER, sum, first, OTHER_RGBA));
    }
    let shown: f64 = out.iter().filter(|s| s.visible).map(|s| s.value).sum();
    let mut run = 0.0;
    let angle = |run: f64| {
        let turn = if shown > 0.0 { run / shown } else { 0.0 };
        (turn * TAU - FRAC_PI_2) as f32
    };
    for s in &mut out {
        s.start = angle(run);
        if s.visible {
            s.share = s.value / shown;
            run += s.value;
        }
        s.end = angle(run);
    }
    out
}

/// Records a pie into `b` and its legend into `legend`, both reset by the caller. The names and
/// their number are already checked (`chart::validate`).
pub(crate) fn draw(
    cfg: &ChartConfig,
    pie: &Pie,
    values: &[f32],
    names: &[&str],
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
    legend: &mut Builder,
) -> Result<PieLayout, ConfigError> {
    let zero = Rect {
        x: 0.0,
        y: 0.0,
        w: 0.0,
        h: 0.0,
    };
    let mut layout = PieLayout {
        plot: zero,
        cx: 0.0,
        cy: 0.0,
        r_inner: 0.0,
        r_outer: 0.0,
        slices: Vec::new(),
        legend: None,
        items: Vec::new(),
    };
    if cfg.width == 0.0 || cfg.height == 0.0 {
        b.set_flag(FLAG_EMPTY_VIEWPORT);
        return Ok(layout);
    }
    let slices = slices(values, names, pie.hidden);
    let items = slices
        .iter()
        .map(|s| LegendItem {
            name: s.name.clone(),
            rgba: s.rgba,
            unit: String::new(),
            axis: 0,
            visible: s.visible,
            kind: SeriesKind::Pie,
            rect: NO_RECT,
        })
        .collect();
    let gaps = values.iter().any(|v| !(v.is_finite() && *v > 0.0));
    let (mut plot, area, items) = compose(cfg, items, measurer, legend, |c| {
        b.reset(c.width, c.height, c.dpr);
        if gaps {
            b.set_flag(FLAG_HAD_GAPS);
        }
        Ok(ring(c, pie, &slices, measurer, b))
    })?;
    plot.slices = slices;
    plot.legend = area;
    plot.items = items;
    layout = plot;
    Ok(layout)
}

/// The slices and their labels in the chart area `cfg`; the layout without slices or legend.
fn ring(
    cfg: &ChartConfig,
    pie: &Pie,
    slices: &[Slice],
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
) -> PieLayout {
    let pad = f64::from(PAD);
    let w = (f64::from(cfg.width) - 2.0 * pad).max(0.0);
    let h = (f64::from(cfg.height) - 2.0 * pad).max(0.0);
    let (cx, cy) = (pad + w / 2.0, pad + h / 2.0);
    let font = cfg.font_size;
    let side = slices
        .iter()
        .filter(|s| s.visible)
        .map(|s| {
            let text = format!("{} ({})", s.name, percent(s.share));
            f64::from(safe_width(measurer, &text, font))
        })
        .fold(0.0, f64::max)
        .min(w / 4.0);
    let beside = w / 2.0 - side - (2.0 * LEADER + TEXT_GAP);
    let mut r = beside.min(h / 2.0 - LEADER - f64::from(font));
    let labelled = r >= MIN_LABELLED_RADIUS;
    if !labelled {
        r = (w.min(h) / 2.0 - RING).max(0.0);
    }
    let (r_outer, r_inner) = (r, r * f64::from(pie.inner));
    if r_outer > 0.0 {
        for s in slices.iter().filter(|s| s.visible) {
            b.arc(
                cx as f32,
                cy as f32,
                r_inner as f32,
                r_outer as f32,
                s.start,
                s.end,
                s.rgba,
            );
        }
    }
    if labelled {
        labels(
            cfg,
            slices,
            (cx, cy, r_outer),
            side,
            (pad, pad + h),
            measurer,
            b,
        );
    }
    PieLayout {
        plot: Rect {
            x: PAD,
            y: PAD,
            w: w as f32,
            h: h as f32,
        },
        cx: cx as f32,
        cy: cy as f32,
        r_inner: r_inner as f32,
        r_outer: r_outer as f32,
        slices: Vec::new(),
        legend: None,
        items: Vec::new(),
    }
}

/// The larger slices are labelled first; a label that would overlap one already placed on its side,
/// or leave `(top, bottom)`, is left out with its leader line.
fn labels(
    cfg: &ChartConfig,
    slices: &[Slice],
    (cx, cy, r): (f64, f64, f64),
    side: f64,
    (top, bottom): (f64, f64),
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
) {
    let font = f64::from(cfg.font_size);
    // largest first, equal shares in order; inserted rather than sorted, which keeps the standard
    // sort out of the wasm file
    let mut order: Vec<&Slice> = Vec::new();
    for s in slices.iter().filter(|s| s.visible) {
        let at = order.partition_point(|o| o.share >= s.share);
        order.insert(at, s);
    }
    let mut placed: Vec<(bool, f64)> = Vec::new();
    for s in order {
        let mid = (f64::from(s.start) + f64::from(s.end)) / 2.0;
        let right = mid < FRAC_PI_2;
        let (sin, cos) = (math::sin(mid), math::cos(mid));
        let y = cy + (r + LEADER) * sin;
        // the percentage is never cut, so in a narrow chart the text can still be too wide
        let text = fit_label(&s.name, &percent(s.share), side, cfg.font_size, measurer);
        let wide = f64::from(safe_width(measurer, &text, cfg.font_size)) > side;
        let outside = y - font / 2.0 < top || y + font / 2.0 > bottom;
        if outside
            || wide
            || placed
                .iter()
                .any(|&(other, at)| other == right && (at - y).abs() < font)
        {
            continue;
        }
        placed.push((right, y));
        let out = if right { 1.0 } else { -1.0 };
        let elbow = cx + (r + LEADER) * cos;
        let end = elbow + out * LEADER;
        let mut line = |x0: f64, y0: f64, x1: f64, y1: f64| {
            b.line(
                x0 as f32,
                y0 as f32,
                x1 as f32,
                y1 as f32,
                1.0,
                cfg.axis_rgba,
                0,
            );
        };
        line(cx + r * cos, cy + r * sin, elbow, y);
        line(elbow, y, end, y);
        b.text(
            (end + out * TEXT_GAP) as f32,
            y as f32,
            cfg.font_size,
            cfg.text_rgba,
            0,
            if right { HAlign::Left } else { HAlign::Right },
            VAlign::Middle,
            &text,
        );
    }
}

fn percent(share: f64) -> String {
    if share < 0.01 - ROUNDING {
        "<1%".into()
    } else {
        // an integer, so float formatting stays out of the wasm file
        format!("{}%", (share * 100.0 + 0.5) as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Xs;
    use crate::dl::{Decoded, Op, decode};
    use crate::layout::chart::{Laid, build};
    use crate::layout::heatmap::{ColorScale, Heat, HeatData};
    use crate::layout::line::LineScratch;
    use crate::layout::{Legend, Series};
    use crate::text::FixedWidth;

    const NINE: [&str; 9] = ["a", "b", "c", "d", "e", "f", "g", "h", "i"];

    fn cfg(width: f32, height: f32) -> ChartConfig {
        ChartConfig {
            width,
            height,
            ..ChartConfig::default()
        }
    }

    fn series<'a>(values: &'a [f32], pie: Pie<'a>) -> Series<'a> {
        Series {
            x: Xs::Slice(&[]),
            y: values,
            pyr: None,
            rgba: None,
            name: "",
            visible: true,
            kind: SeriesKind::Pie,
            axis: 0,
            candles: None,
            heat: None,
            pie: Some(pie),
        }
    }

    fn lay(
        cfg: &ChartConfig,
        series: &[Series],
        names: &[&str],
    ) -> Result<(PieLayout, Decoded), ConfigError> {
        let (mut b, mut legend) = (Builder::new(), Builder::new());
        let mut s = LineScratch::default();
        let m = FixedWidth::default();
        let laid = build(cfg, series, names, false, &m, &mut s, &mut b, &mut legend)?;
        let Laid::Pie(l) = laid else {
            panic!("not a pie")
        };
        Ok((l, decode(b.finish().bytes).expect("decodes")))
    }

    fn draw_at(c: &ChartConfig, values: &[f32], names: &[&str]) -> (PieLayout, Decoded) {
        let pie = Pie {
            inner: 0.0,
            hidden: &[],
        };
        lay(c, &[series(values, pie)], names).unwrap()
    }

    fn names_of(s: &[Slice]) -> Vec<&str> {
        s.iter().map(|s| s.name.as_str()).collect()
    }

    fn arcs(d: &Decoded) -> usize {
        d.ops.iter().filter(|o| matches!(o, Op::Arc { .. })).count()
    }

    fn lines(d: &Decoded) -> usize {
        d.ops
            .iter()
            .filter(|o| matches!(o, Op::Line { .. }))
            .count()
    }

    fn texts(d: &Decoded) -> Vec<&str> {
        d.ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn skips_values_that_are_not_above_zero() {
        let values = [1.0, 0.0, -2.0, f32::NAN, f32::INFINITY, 3.0];
        let s = slices(&values, &NINE[..6], &[]);
        assert_eq!(names_of(&s), ["a", "f"]);
        assert_eq!((s[1].first, s[1].value, s[1].share), (5, 3.0, 0.75));
        let (_, d) = draw_at(&cfg(400.0, 300.0), &values, &NINE[..6]);
        assert_ne!(d.header.flags & FLAG_HAD_GAPS, 0);
    }

    #[test]
    fn nothing_to_draw_is_an_empty_picture() {
        for values in [&[][..], &[0.0, -1.0]] {
            let (l, d) = draw_at(&cfg(400.0, 300.0), values, &NINE[..values.len()]);
            assert!(l.slices.is_empty() && l.items.is_empty() && d.ops.is_empty());
        }
        let (l, d) = draw_at(&cfg(0.0, 300.0), &[1.0], &["a"]);
        assert!(d.ops.is_empty() && l.r_outer == 0.0);
        assert_ne!(d.header.flags & FLAG_EMPTY_VIEWPORT, 0);
    }

    #[test]
    fn slices_run_clockwise_from_twelve_and_share_edges() {
        let s = slices(&[1.0, 2.0, 1.0], &NINE[..3], &[]);
        let top = -core::f32::consts::FRAC_PI_2;
        assert_eq!(s[0].start, top);
        assert_eq!(s[0].end, 0.0);
        assert_eq!((s[1].start, s[2].start), (s[0].end, s[1].end));
        assert_eq!(s[2].end, (-FRAC_PI_2 + TAU) as f32);
    }

    #[test]
    fn one_value_is_a_full_ring() {
        let s = slices(&[5.0], &["a"], &[]);
        assert_eq!(s[0].end - s[0].start, core::f32::consts::TAU);
        let (_, d) = draw_at(&cfg(400.0, 300.0), &[5.0], &["a"]);
        assert_eq!(arcs(&d), 1);
    }

    #[test]
    fn two_or_more_small_values_become_other() {
        let s = slices(&[97.0, 1.0, 1.0, 1.0], &NINE[..4], &[]);
        assert_eq!(names_of(&s), ["a", "Other"]);
        assert_eq!((s[1].value, s[1].first, s[1].rgba), (3.0, 1, OTHER_RGBA));
        // 2% itself is not small
        let s = slices(&[96.0, 2.0, 2.0], &NINE[..3], &[]);
        assert_eq!(names_of(&s), ["a", "b", "c"]);
    }

    #[test]
    fn a_value_at_the_threshold_is_not_under_it() {
        // fractions are not exact as f32: 0.02 is stored a little low
        let s = slices(&[0.5, 0.46, 0.02, 0.02], &NINE[..4], &[]);
        assert_eq!(names_of(&s), ["a", "b", "c", "d"]);
        let (_, d) = draw_at(&cfg(400.0, 300.0), &[0.99, 0.01], &NINE[..2]);
        assert_eq!(texts(&d), ["a (99%)", "b (1%)"]);
    }

    #[test]
    fn a_label_wider_than_its_room_is_left_out() {
        // room beside the ring is a quarter of the plot: 8 px, too little even for the percentage
        let (_, d) = draw_at(&cfg(48.0, 400.0), &[1.0], &["a"]);
        assert!(texts(&d).is_empty());
        let (_, d) = draw_at(&cfg(176.0, 320.0), &[1.0], &["a long name indeed"]);
        assert!(texts(&d).is_empty() && lines(&d) == 0, "{:?}", texts(&d));
    }

    #[test]
    fn one_small_value_keeps_its_name() {
        let s = slices(&[99.0, 1.0], &NINE[..2], &[]);
        assert_eq!(names_of(&s), ["a", "b"]);
    }

    #[test]
    fn a_value_named_other_joins_a_group() {
        let s = slices(&[50.0, 30.0, 1.0, 1.0], &["a", "Other", "c", "d"], &[]);
        assert_eq!(names_of(&s), ["a", "Other"]);
        assert_eq!((s[1].value, s[1].first), (32.0, 1));
    }

    #[test]
    fn a_value_named_other_alone_is_ordinary() {
        // with one small value beside it, there is still no group
        let s = slices(&[50.0, 50.0, 1.0], &["Other", "b", "c"], &[]);
        assert_eq!(names_of(&s), ["Other", "b", "c"]);
        assert_eq!(s[0].rgba, PALETTE[0]);
    }

    #[test]
    fn hidden_slices_give_up_their_share() {
        let all = slices(&[97.0, 100.0, 1.0, 1.0, 1.0], &NINE[..5], &[]);
        let s = slices(&[97.0, 100.0, 1.0, 1.0, 1.0], &NINE[..5], &["b", "zz"]);
        assert_eq!(names_of(&s), names_of(&all));
        assert_eq!(
            (s[1].visible, s[1].share, s[1].start),
            (false, 0.0, s[1].end)
        );
        assert_eq!(s[0].share, 0.97);
        assert_eq!(s[1].rgba, all[1].rgba);
        let s = slices(&[97.0, 1.0, 1.0, 1.0], &NINE[..4], &["Other"]);
        assert_eq!((s[0].share, s[1].visible), (1.0, false));
    }

    #[test]
    fn a_hidden_grouped_name_is_ignored() {
        let s = slices(&[97.0, 1.0, 1.0, 1.0], &NINE[..4], &["b"]);
        assert_eq!((s[1].value, s[1].visible, s[1].share), (3.0, true, 0.03));
    }

    #[test]
    fn everything_hidden_keeps_the_legend() {
        let mut c = cfg(400.0, 300.0);
        c.legend = Some(Legend::default());
        let pie = Pie {
            inner: 0.5,
            hidden: &["a", "b"],
        };
        let (l, d) = lay(&c, &[series(&[1.0, 2.0], pie)], &NINE[..2]).unwrap();
        assert_eq!((arcs(&d), lines(&d), texts(&d).len()), (0, 0, 0));
        assert_eq!(l.items.len(), 2);
        assert!(l.legend.is_some() && l.items.iter().all(|i| !i.visible));
        assert!(l.slices.iter().all(|s| s.share == 0.0 && s.start == s.end));
    }

    #[test]
    fn colours() {
        let s = slices(&[1.0; 9], &NINE, &[]);
        let want: Vec<u32> = PALETTE.into_iter().chain([PALETTE[4]]).collect();
        assert_eq!(s.iter().map(|s| s.rgba).collect::<Vec<_>>(), want);
        let names = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"];
        let rgba = |values: &[f32]| -> Vec<u32> {
            let s = slices(values, &names, &[]);
            s.iter().skip(8).map(|s| s.rgba).collect()
        };
        // Other follows the ninth: it is still the last named one
        let mut values = [10.0; 11];
        values[9..].fill(0.1);
        assert_eq!(rgba(&values), [PALETTE[4], OTHER_RGBA]);
        // not the last named one: it keeps its colour
        let mut values = [10.0; 12];
        values[10..].fill(0.1);
        assert_eq!(rgba(&values), [PALETTE[0], PALETTE[1], OTHER_RGBA]);
    }

    #[test]
    fn labels_follow_the_layout_rules() {
        let (l, d) = draw_at(&cfg(400.0, 300.0), &[3.0, 1.0], &["A", "B"]);
        assert_eq!((l.cx, l.cy), (200.0, 150.0));
        // beside the labels: 384 / 2 - 7 glyphs of 7.2 - 20
        assert!((l.r_outer - 121.6).abs() < 1e-3, "{}", l.r_outer);
        assert_eq!(texts(&d), ["A (75%)", "B (25%)"]);
        assert_eq!(lines(&d), 4);
        // A is below on the right and starts its text there; B is above on the left and ends it
        let places: Vec<(bool, bool, u32)> = d
            .ops
            .iter()
            .filter_map(|o| match o {
                Op::Text { x, y, flags, .. } => Some((*x > l.cx, *y > l.cy, flags & 3)),
                _ => None,
            })
            .collect();
        assert_eq!(places, [(true, true, 0), (false, false, 2)]);
        // a long name is cut, the percentage kept; under 1% is said so
        let long = "n".repeat(200);
        let (_, d) = draw_at(&cfg(400.0, 300.0), &[1000.0, 5.0], &[&long, "b"]);
        let t = texts(&d);
        assert!(t[0].contains('\u{2026}') && t[0].ends_with("(100%)"));
        assert_eq!(t.get(1), Some(&"b (<1%)"));
    }

    #[test]
    fn the_larger_label_wins_an_overlap() {
        let (_, d) = draw_at(&cfg(400.0, 300.0), &[3.0, 4.0, 93.0], &NINE[..3]);
        assert_eq!(texts(&d), ["c (93%)", "b (4%)"]);
        assert_eq!((arcs(&d), lines(&d)), (3, 4));
    }

    #[test]
    fn a_small_chart_has_no_labels() {
        let (l, d) = draw_at(&cfg(80.0, 80.0), &[3.0, 1.0], &["A", "B"]);
        assert_eq!((texts(&d).len(), lines(&d), l.r_outer), (0, 0, 28.0));
        let (l, d) = draw_at(&cfg(10.0, 10.0), &[1.0], &["A"]);
        assert_eq!((arcs(&d), l.r_outer), (0, 0.0));
    }

    #[test]
    fn legend_has_one_item_per_slice() {
        let mut c = cfg(400.0, 300.0);
        c.legend = Some(Legend::default());
        let (l, _) = draw_at(&c, &[97.0, 1.0, 1.0, 1.0], &["", "b", "c", "d"]);
        let names: Vec<&str> = l.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["", "Other"]);
        assert!(l.items.iter().all(|i| i.kind == SeriesKind::Pie));
        assert!(l.legend.is_some() && l.plot.h < 284.0 && l.items[0].rect.w > 0.0);
    }

    #[test]
    fn checks() {
        use ConfigError::*;
        let values = [1.0, 2.0];
        let pie = |inner| Pie { inner, hidden: &[] };
        let one = || series(&values, pie(0.0));
        let err = |c: &ChartConfig, s: &[Series], n: &[&str]| lay(c, s, n).unwrap_err();
        let c = cfg(400.0, 300.0);
        let names = ["a", "b"];
        assert_eq!(err(&c, &[one(), one()], &names), PieMix);
        let data = HeatData::new(vec![1.0], 1).unwrap();
        let heat = Series {
            kind: SeriesKind::Heatmap,
            y: data.values(),
            heat: Some(Heat {
                data: &data,
                x0: 0.0,
                dx: 1.0,
                row_names: &[],
                y0: 0.0,
                dy: 1.0,
                scale: ColorScale::default(),
            }),
            pie: None,
            ..one()
        };
        assert_eq!(err(&c, &[one(), heat], &names), HeatmapMix);
        let long = "n".repeat(257);
        let named = Series {
            name: &long,
            ..one()
        };
        assert_eq!(err(&c, &[named], &names), NameTooLong);
        let budget = ChartConfig {
            max_points: 1,
            ..cfg(400.0, 300.0)
        };
        assert_eq!(err(&budget, &[one()], &names), TooManyItems);
        let none = Series { pie: None, ..one() };
        assert_eq!(err(&c, &[none], &names), LengthMismatch);
        assert_eq!(err(&c, &[one()], &["a"; 513]), TooManyItems);
        assert_eq!(err(&c, &[one()], &["a"]), LengthMismatch);
        assert_eq!(err(&c, &[one()], &["a", &long]), NameTooLong);
        for inner in [-0.1, 0.95, f32::NAN] {
            assert_eq!(
                err(&c, &[series(&values, pie(inner))], &names),
                InvalidDomain
            );
        }
        assert!(lay(&c, &[series(&values, pie(0.9))], &names).is_ok());
    }
}
