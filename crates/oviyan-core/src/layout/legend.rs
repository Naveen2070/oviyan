//! The legend: one item per series, drawn into a display list of its own that the host shows in a
//! scroll box beside or below the chart.

use super::line::{LineLayout, LineScratch, build_lines_prevalidated, validate_lines};
use super::{
    ChartConfig, Legend, LegendLayout, LegendPosition, Rect, Series, SeriesKind, series_rgba,
};
use crate::dl::Builder;
use crate::dl::ops::{HAlign, VAlign};
use crate::error::ConfigError;
use crate::text::{TextMeasurer, safe_width};
use unicode_segmentation::UnicodeSegmentation;

/// Sizes in css px. A bottom grid and a side legend include their two arrow strips.
const GRID_HEIGHT: f64 = 106.0;
const MAX_GRID_HEIGHT: f64 = 160.0;
const SIDE_WIDTH: f64 = 140.0;
const MIN_SIDE_WIDTH: f64 = 60.0;
const MAX_SIDE_WIDTH: f64 = 220.0;
/// The most of the chart's width a side legend may take.
const SIDE_SHARE: f64 = 0.4;
/// One arrow button of the host.
const ARROW: f64 = 20.0;
/// The narrowest scrolling area of a line legend.
const MIN_LINE_VIEW: f64 = 60.0;
/// The widest item of a bottom legend.
const MAX_ITEM_WIDTH: f64 = 200.0;
const MARK_WIDTH: f64 = 12.0;
const MARK_HEIGHT: f64 = 3.0;
/// A bar series' mark is a small filled bar.
const BAR_MARK_HEIGHT: f64 = 8.0;
/// The mark and the space to the text.
const TEXT_X: f64 = MARK_WIDTH + 6.0;
/// Between columns, and between the items of a line.
const ITEM_GAP: f64 = 12.0;
/// Space left and right of the content.
const INSET: f64 = 4.0;

/// The room a legend takes, in css px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LegendBox {
    /// The space reserved in the chart, arrow strips included.
    pub width: f32,
    pub height: f32,
    /// The scrolling area; smaller than the box when the content does not fit, the rest being for
    /// the arrows (left and right of it for a line, above and below otherwise) and, in a column,
    /// for what is left over once the area holds whole rows.
    pub view_width: f32,
    pub view_height: f32,
    /// The size of the legend's display list; never smaller than the view.
    pub content_width: f32,
    pub content_height: f32,
}

/// Where a chart's parts ended up.
#[derive(Clone, Debug)]
pub struct ChartLayout {
    /// The chart, laid out in the size left beside or above the legend.
    pub lines: LineLayout,
    /// `None` when no legend is asked for or none fits.
    pub legend: Option<LegendBox>,
    /// [`legend_items`] of the series, with or without a legend.
    pub items: Vec<LegendItem>,
}

/// How wide an item wants to be and the least it can be cut to, mark included.
#[derive(Clone, Copy)]
struct Width {
    natural: f64,
    /// An ellipsis and the unit, which is never cut.
    least: f64,
}

impl Width {
    /// The item's width in a bottom legend: at most `MAX_ITEM_WIDTH`, unless its unit needs more.
    fn bottom(self) -> f64 {
        self.natural.min(self.least.max(MAX_ITEM_WIDTH))
    }
}

/// A placed legend: its box and, per item, the top left corner and the widest text.
struct Plan {
    area: LegendBox,
    items: Vec<(f64, f64, f64)>,
}

fn area(box_size: (f64, f64), view: (f64, f64), content: (f64, f64)) -> LegendBox {
    LegendBox {
        width: box_size.0 as f32,
        height: box_size.1 as f32,
        view_width: view.0 as f32,
        view_height: view.1 as f32,
        content_width: content.0.max(view.0) as f32,
        content_height: content.1.max(view.1) as f32,
    }
}

/// The legend's place in the chart, or `None` when not even one row fits in its share.
fn plan(cfg: &ChartConfig, legend: Legend, widths: &[Width]) -> Option<Plan> {
    let (width, height) = (f64::from(cfg.width), f64::from(cfg.height));
    let row = (f64::from(cfg.font_size) * 9.0 / 5.0).ceil();
    let n = widths.len();
    // between the arrows only whole rows are shown, so a step never cuts one
    let between =
        |room: f64| Some(((room - 2.0 * ARROW) / row).floor() * row).filter(|&v| v >= row);
    let size = |default: f64| {
        let s = f64::from(legend.size);
        if s.is_finite() && s > 0.0 { s } else { default }
    };
    if legend.position != LegendPosition::Bottom {
        // wide enough for every unit, within the same limits
        let units = widths.iter().fold(0.0f64, |a, w| a.max(w.least));
        let w = size(SIDE_WIDTH)
            .clamp(MIN_SIDE_WIDTH, MAX_SIDE_WIDTH)
            .max((units + 2.0 * INSET).ceil())
            .min(MAX_SIDE_WIDTH)
            .min((width * SIDE_SHARE).floor());
        if w < MIN_SIDE_WIDTH {
            return None;
        }
        let content = n as f64 * row;
        let view = if content <= height {
            height
        } else {
            between(height)?
        };
        let text = w - 2.0 * INSET - TEXT_X;
        return Some(Plan {
            area: area((w, height), (w, view), (w, content)),
            items: (0..n).map(|i| (INSET, i as f64 * row, text)).collect(),
        });
    }
    let half = (height / 2.0).floor();
    match legend.layout {
        LegendLayout::Grid => {
            let available = (width - 2.0 * INSET).max(0.0);
            let column = widths
                .iter()
                .fold(0.0f64, |a, w| a.max(w.bottom()))
                .min(available);
            let columns = (((available + ITEM_GAP) / (column + ITEM_GAP)).floor() as usize).max(1);
            let content = n.div_ceil(columns) as f64 * row;
            // not `clamp`: a huge font puts the lower end above the upper one
            let limit = size(GRID_HEIGHT)
                .max(row + 2.0 * ARROW)
                .min(MAX_GRID_HEIGHT)
                .min(half);
            let (h, view) = if content <= limit {
                (content, content)
            } else {
                let view = between(limit)?;
                (view + 2.0 * ARROW, view)
            };
            let items = (0..n)
                .map(|i| {
                    let x = INSET + (i % columns) as f64 * (column + ITEM_GAP);
                    (x, (i / columns) as f64 * row, column - TEXT_X)
                })
                .collect();
            Some(Plan {
                area: area((width, h), (width, view), (width, content)),
                items,
            })
        }
        LegendLayout::Line => {
            if row > half {
                return None;
            }
            let mut x = INSET;
            let items = widths
                .iter()
                .map(|w| {
                    let w = w.bottom();
                    let at = (x, 0.0, w - TEXT_X);
                    x += w + ITEM_GAP;
                    at
                })
                .collect();
            let content = x - ITEM_GAP + INSET;
            let view = if content <= width {
                width
            } else {
                Some(width - 2.0 * ARROW).filter(|&v| v >= MIN_LINE_VIEW)?
            };
            Some(Plan {
                area: area((width, row), (view, row), (content, row)),
                items,
            })
        }
    }
}

/// Lays out a line chart and its legend: the chart into `b`, in the size the legend leaves, and
/// the legend into `legend` (both reset first, both left empty on error). Without
/// `ChartConfig::legend`, without series, or when no legend fits, `b` is exactly what
/// `build_lines` records. Checks every x (O(n)); see [`build_chart_prevalidated`].
pub fn build_chart(
    cfg: &ChartConfig,
    series: &[Series],
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
    legend: &mut Builder,
) -> Result<ChartLayout, ConfigError> {
    b.reset(cfg.width, cfg.height, cfg.dpr);
    legend.reset(0.0, 0.0, cfg.dpr);
    validate_lines(cfg, series)?; // before validate_x, so config errors keep priority
    series.iter().try_for_each(|s| s.x.validate())?;
    build_chart_prevalidated(cfg, series, measurer, scratch, b, legend)
}

/// [`build_chart`] without the O(n) x scan, under the promise of `build_lines_prevalidated`.
pub fn build_chart_prevalidated(
    cfg: &ChartConfig,
    series: &[Series],
    measurer: &dyn TextMeasurer,
    scratch: &mut LineScratch,
    b: &mut Builder,
    legend: &mut Builder,
) -> Result<ChartLayout, ConfigError> {
    b.reset(cfg.width, cfg.height, cfg.dpr);
    legend.reset(0.0, 0.0, cfg.dpr);
    validate_lines(cfg, series)?; // bounds the series count and the names before any work
    let items = legend_items(cfg, series);
    let (lines, legend, items) = compose(cfg, items, measurer, legend, |c| {
        build_lines_prevalidated(c, series, measurer, scratch, b)
    })?;
    Ok(ChartLayout {
        lines,
        legend,
        items,
    })
}

/// The legend half of [`build_chart_prevalidated`] around any inner layout: plans the legend,
/// calls `inner` with the config shrunk by the legend's area (or the config as it is when no
/// legend is asked for or none fits), then draws the legend into `legend`. The caller has
/// validated the series.
pub(crate) fn compose<L>(
    cfg: &ChartConfig,
    mut items: Vec<LegendItem>,
    measurer: &dyn TextMeasurer,
    legend: &mut Builder,
    inner: impl FnOnce(&ChartConfig) -> Result<L, ConfigError>,
) -> Result<(L, Option<LegendBox>, Vec<LegendItem>), ConfigError> {
    // with one axis the unit already stands above it
    let units = cfg.y_axes.len() > 1;
    let unit = |item: &'_ LegendItem| {
        if units {
            item.unit.clone()
        } else {
            String::new()
        }
    };
    let font = cfg.font_size;
    let wide = |text: &str| TEXT_X + f64::from(safe_width(measurer, text, font));
    let planned = cfg
        .legend
        .filter(|_| !items.is_empty() && cfg.width > 0.0 && cfg.height > 0.0)
        .and_then(|settings| {
            let widths: Vec<Width> = items
                .iter()
                .map(|item| {
                    let unit = unit(item);
                    Width {
                        natural: wide(&label(&item.name, &unit)),
                        least: wide(&label("\u{2026}", &unit)),
                    }
                })
                .collect();
            Some((settings, plan(cfg, settings, &widths)?))
        });
    let Some((
        settings,
        Plan {
            area,
            items: places,
        },
    )) = planned
    else {
        return Ok((inner(cfg)?, None, items));
    };

    let mut shrunk = cfg.clone();
    if settings.position == LegendPosition::Bottom {
        shrunk.height = (cfg.height - area.height).max(0.0);
    } else {
        shrunk.width = (cfg.width - area.width).max(0.0);
    }
    let laid = inner(&shrunk)?;

    let row = (f64::from(font) * 9.0 / 5.0).ceil();
    legend.reset(area.content_width, area.content_height, cfg.dpr);
    for (item, (x, y, max)) in items.iter_mut().zip(places) {
        item.rect = Rect {
            x: x as f32,
            y: y as f32,
            w: (TEXT_X + max).max(0.0) as f32,
            h: row as f32,
        };
        let mark = match item.kind {
            SeriesKind::Bar
            | SeriesKind::Area
            | SeriesKind::Scatter
            | SeriesKind::Candlestick
            | SeriesKind::Heatmap
            | SeriesKind::Pie => BAR_MARK_HEIGHT,
            SeriesKind::Line => MARK_HEIGHT,
        };
        legend.fill_rect(
            x as f32,
            (y + (row - mark) / 2.0) as f32,
            MARK_WIDTH as f32,
            mark as f32,
            0.0,
            dim(item.rgba, item.visible),
        );
        let text = fit_label(&item.name, &unit(item), max, font, measurer);
        legend.text(
            (x + TEXT_X) as f32,
            (y + row / 2.0) as f32,
            font,
            dim(cfg.text_rgba, item.visible),
            0,
            HAlign::Left,
            VAlign::Middle,
            &text,
        );
    }
    Ok((laid, Some(area), items))
}

/// What the legend says about one series.
#[derive(Clone, Debug, PartialEq)]
pub struct LegendItem {
    /// The series name, or `Series N` (N from 1); never cut.
    pub name: String,
    /// The colour the series is drawn in, 0xRRGGBBAA.
    pub rgba: u32,
    /// The unit of its y axis; empty for none.
    pub unit: String,
    pub axis: u8,
    pub visible: bool,
    /// Bar series get a filled bar mark, line series a thin line mark.
    pub kind: SeriesKind,
    /// The whole cell of the item (mark, gap and text) in the legend list's own frame, so a host
    /// can put a button on it. All zero until a legend is composed, and when none is drawn.
    pub rect: Rect,
}

/// The cell of an item that has no legend.
pub const NO_RECT: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 0.0,
    h: 0.0,
};

/// A hidden item is drawn at 40% of its alpha (rounded), so it stays in place and readable.
fn dim(rgba: u32, visible: bool) -> u32 {
    if visible {
        return rgba;
    }
    (rgba & !0xFF) | (((rgba & 0xFF) * 4 + 5) / 10)
}

/// One per series, in series order.
pub fn legend_items(cfg: &ChartConfig, series: &[Series]) -> Vec<LegendItem> {
    series
        .iter()
        .enumerate()
        .map(|(i, s)| LegendItem {
            name: match s.name {
                "" => format!("Series {}", i + 1),
                name => name.into(),
            },
            rgba: series_rgba(s, i),
            unit: cfg
                .y_axes
                .get(usize::from(s.axis))
                .map_or_else(String::new, |a| a.unit.clone()),
            axis: s.axis,
            visible: s.visible,
            kind: s.kind,
            rect: NO_RECT,
        })
        .collect()
}

/// `name`, then ` (unit)` when `unit` is not empty.
fn label(name: &str, unit: &str) -> String {
    if unit.is_empty() {
        name.into()
    } else {
        format!("{name} ({unit})")
    }
}

/// The item's text, at most `max` wide where possible: `name`, then ` (unit)` when `unit` is not
/// empty. Only the name is cut, at a grapheme cluster boundary, and then ends with an ellipsis.
/// When even that and the unit are too wide, they are returned anyway.
pub(crate) fn fit_label(
    name: &str,
    unit: &str,
    max: f64,
    font: f32,
    measurer: &dyn TextMeasurer,
) -> String {
    let fits = |s: &str| f64::from(safe_width(measurer, s, font)) <= max;
    let whole = label(name, unit);
    if fits(&whole) {
        return whole;
    }
    // ends[k] is the byte length of the first k clusters
    let ends: Vec<usize> = name.grapheme_indices(true).map(|(i, _)| i).collect();
    let cut = |k: usize| {
        let head = ends.get(k).and_then(|&end| name.get(..end)).unwrap_or("");
        label(&format!("{head}\u{2026}"), unit)
    };
    // the most clusters that fit, fewer than all of them
    let (mut fit, mut over) = (0, ends.len());
    while over - fit > 1 {
        let mid = fit + (over - fit) / 2;
        if fits(&cut(mid)) {
            fit = mid;
        } else {
            over = mid;
        }
    }
    cut(fit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dl::{Decoded, Op, decode};
    use crate::layout::PALETTE;
    use crate::layout::line::build_lines;
    use crate::layout::{SeriesKind, Side, YAxis};
    use crate::text::FixedWidth;
    use proptest::prelude::*;

    fn series(name: &str, axis: u8) -> Series<'_> {
        Series {
            x: crate::Xs::Slice(&[]),
            y: &[],
            pyr: None,
            rgba: None,
            name,
            visible: true,
            kind: SeriesKind::Line,
            axis,
            candles: None,
            heat: None,
            pie: None,
        }
    }

    /// At font 10 every char is 6 wide.
    fn fit(name: &str, unit: &str, max: f64) -> String {
        fit_label(name, unit, max, 10.0, &FixedWidth::default())
    }

    #[test]
    fn items_name_colour_and_unit() {
        let axis = |side, unit: &str| YAxis {
            side,
            unit: unit.into(),
            ..Default::default()
        };
        let cfg = ChartConfig {
            y_axes: vec![axis(Side::Left, "V"), axis(Side::Right, "A")],
            ..Default::default()
        };
        let mut hidden = series("c", 1);
        (hidden.visible, hidden.rgba) = (false, Some(0x0102_0304));
        let items = legend_items(&cfg, &[series("", 0), series("b", 1), hidden]);
        let item = |name: &str, rgba, unit: &str, axis, visible| LegendItem {
            name: name.into(),
            rgba,
            unit: unit.into(),
            axis,
            visible,
            kind: SeriesKind::Line,
            rect: NO_RECT,
        };
        assert_eq!(
            items,
            [
                item("Series 1", PALETTE[0], "V", 0, true),
                item("b", PALETTE[1], "A", 1, true),
                item("c", 0x0102_0304, "A", 1, false),
            ]
        );
        let bare = legend_items(&ChartConfig::default(), &[series("", 0)]);
        assert_eq!(bare, [item("Series 1", PALETTE[0], "", 0, true)]);
    }

    #[test]
    fn label_that_fits_is_whole() {
        assert_eq!(fit("abc", "A", 100.0), "abc (A)");
        assert_eq!(fit("abc", "", 100.0), "abc");
    }

    #[test]
    fn long_name_is_cut_and_unit_kept() {
        assert_eq!(fit(&"a".repeat(20), "A", 60.0), "aaaaa… (A)");
    }

    #[test]
    fn cut_keeps_grapheme_clusters() {
        let name = "நிலைநிலைநிலை";
        let out = fit(name, "", 40.0);
        let head = out.strip_suffix('…').expect("cut");
        let all: Vec<&str> = name.graphemes(true).collect();
        assert!(
            (1..all.len()).any(|k| all[..k].concat() == head),
            "{head:?} is not whole clusters of {name:?}"
        );
    }

    #[test]
    fn hopeless_labels_stay_safe() {
        let marks = format!("a{}", "\u{301}".repeat(500));
        for name in [marks.as_str(), "", "abc"] {
            for max in [0.0, -1.0, f64::NAN] {
                assert_eq!(fit(name, "A", max), "… (A)");
            }
        }
        // one cluster that does not fit is dropped whole
        assert_eq!(fit(&marks, "A", 60.0), "… (A)");
    }

    /// A 640 x 360 chart at the default 12 px font, so a legend row is 22 px.
    fn view(width: f32, height: f32, legend: Legend) -> ChartConfig {
        ChartConfig {
            width,
            height,
            legend: Some(legend),
            ..Default::default()
        }
    }

    fn sized(position: LegendPosition, size: f32) -> Legend {
        Legend {
            position,
            size,
            ..Default::default()
        }
    }

    fn line_layout() -> Legend {
        Legend {
            layout: LegendLayout::Line,
            ..Default::default()
        }
    }

    fn many<'a>(n: usize) -> Vec<Series<'a>> {
        (0..n).map(|_| series("", 0)).collect()
    }

    /// The layout, the chart list and the legend list.
    fn chart(cfg: &ChartConfig, series: &[Series]) -> (ChartLayout, Decoded, Decoded) {
        let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        let layout = build_chart(cfg, series, &m, &mut s, &mut b, &mut l).unwrap();
        let read = |b: &mut Builder| decode(b.finish().bytes).unwrap();
        (layout, read(&mut b), read(&mut l))
    }

    fn boxed(cfg: &ChartConfig, n: usize) -> Option<LegendBox> {
        chart(cfg, &many(n)).0.legend
    }

    fn texts(list: &Decoded) -> Vec<&str> {
        list.ops
            .iter()
            .filter_map(|op| match op {
                Op::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn an_area_item_has_the_filled_mark() {
        let area = Series {
            kind: SeriesKind::Area,
            ..series("a", 0)
        };
        let cfg = view(640.0, 360.0, Legend::default());
        let mut l = Builder::new();
        compose(
            &cfg,
            legend_items(&cfg, &[area]),
            &FixedWidth::default(),
            &mut l,
            |_| Ok(()),
        )
        .unwrap();
        let list = decode(l.finish().bytes).unwrap();
        let mark = list.ops.iter().find_map(|op| match *op {
            Op::FillRect { w, h, .. } => Some((w, h)),
            _ => None,
        });
        assert_eq!(mark, Some((12.0, 8.0)));
    }

    #[test]
    fn bar_item_mark_is_12_by_8_on_the_same_row() {
        let bar = Series {
            kind: SeriesKind::Bar,
            ..series("a", 0)
        };
        let cfg = view(640.0, 360.0, Legend::default());
        let mut l = Builder::new();
        compose(
            &cfg,
            legend_items(&cfg, &[bar, series("b", 0)]),
            &FixedWidth::default(),
            &mut l,
            |_| Ok(()),
        )
        .unwrap();
        let list = decode(l.finish().bytes).unwrap();
        let marks: Vec<_> = list
            .ops
            .iter()
            .filter_map(|op| match *op {
                Op::FillRect { x, y, w, h, .. } => Some((x, y, w, h)),
                _ => None,
            })
            .collect();
        // row 18 at font 10
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].2, 12.0);
        assert_eq!(marks[0].3, 8.0);
        assert_eq!(marks[1].3, 3.0);
        assert_eq!(marks[1].2, 12.0);
        // centred on the same row middle
        assert_eq!(marks[0].1 + 4.0, marks[1].1 + 1.5);
        // the second item is to the right on the same row: text x is mark x plus TEXT_X
        let xs: Vec<f32> = list
            .ops
            .iter()
            .filter_map(|op| match op {
                Op::Text { x, .. } => Some(*x),
                _ => None,
            })
            .collect();
        assert_eq!(xs[0] - marks[0].0, xs[1] - marks[1].0);
    }

    #[test]
    fn no_legend_matches_build_lines() {
        let (x, y) = ([0.0, 1.0], [1.0, 2.0]);
        let one = [Series {
            x: crate::Xs::Slice(&x),
            y: &y,
            ..series("a", 0)
        }];
        let cfg = ChartConfig::default();
        let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        build_lines(&cfg, &one, &m, &mut s, &mut b).unwrap();
        let want = b.finish().to_owned();
        let layout = build_chart(&cfg, &one, &m, &mut s, &mut b, &mut l).unwrap();
        assert_eq!(layout.legend, None);
        assert_eq!(b.finish().bytes, want);
        assert!(decode(l.finish().bytes).unwrap().ops.is_empty());
        // nothing to name
        assert_eq!(boxed(&view(640.0, 360.0, Legend::default()), 0), None);
    }

    #[test]
    fn two_series_make_one_row() {
        let (layout, main, list) = chart(&view(640.0, 360.0, Legend::default()), &many(2));
        let want = LegendBox {
            width: 640.0,
            height: 22.0,
            view_width: 640.0,
            view_height: 22.0,
            content_width: 640.0,
            content_height: 22.0,
        };
        assert_eq!(layout.legend, Some(want));
        assert_eq!((main.header.width, main.header.height), (640.0, 338.0));
        assert_eq!((list.header.width, list.header.height), (640.0, 22.0));
    }

    #[test]
    fn long_grid_scrolls() {
        let (layout, _, list) = chart(&view(320.0, 360.0, Legend::default()), &many(32));
        let b = layout.legend.unwrap();
        // 3 columns, 11 rows
        assert_eq!(
            (b.height, b.view_height, b.content_height),
            (106.0, 66.0, 242.0)
        );
        let marks = list
            .ops
            .iter()
            .filter(|op| matches!(op, Op::FillRect { .. }));
        assert_eq!(marks.count(), 32);
        assert_eq!(texts(&list).len(), 32);
    }

    #[test]
    fn grid_exactly_at_the_limit_has_no_arrows() {
        let at = |size| {
            let cfg = view(320.0, 360.0, sized(LegendPosition::Bottom, size));
            let b = boxed(&cfg, 12).unwrap();
            (b.height, b.view_height, b.content_height)
        };
        assert_eq!(at(88.0), (88.0, 88.0, 88.0));
        // the view holds whole rows, so an arrow step never cuts one
        assert_eq!(at(87.0), (84.0, 44.0, 88.0));
    }

    #[test]
    fn grid_height_is_clamped() {
        let height = |size| {
            let cfg = view(320.0, 360.0, sized(LegendPosition::Bottom, size));
            boxed(&cfg, 32).unwrap().height
        };
        assert_eq!(height(1000.0), 150.0); // five rows and the arrows, at most 160
        assert_eq!(height(1.0), 62.0);
        assert_eq!(height(f32::NAN), 106.0);
        assert_eq!(height(-5.0), 106.0);
    }

    #[test]
    fn half_height_limit() {
        let b = boxed(&view(320.0, 140.0, Legend::default()), 32).unwrap();
        assert_eq!((b.height, b.view_height), (62.0, 22.0));
        let (layout, main, list) = chart(&view(320.0, 100.0, Legend::default()), &many(32));
        assert_eq!(layout.legend, None);
        assert_eq!(main.header.height, 100.0);
        assert!(list.ops.is_empty());
        // one row does not fit either
        assert_eq!(boxed(&view(320.0, 40.0, line_layout()), 2), None);
    }

    #[test]
    fn line_scrolls_sideways() {
        let b = boxed(&view(640.0, 360.0, line_layout()), 32).unwrap();
        assert_eq!((b.height, b.view_height, b.view_width), (22.0, 22.0, 600.0));
        assert!(b.content_width > 640.0);
        let b = boxed(&view(640.0, 360.0, line_layout()), 2).unwrap();
        assert_eq!((b.view_width, b.content_width), (640.0, 640.0));
        // no room between the arrows
        assert_eq!(boxed(&view(90.0, 360.0, line_layout()), 8), None);
    }

    #[test]
    fn side_width_rules() {
        for position in [LegendPosition::Left, LegendPosition::Right] {
            let width = |chart_width, size| {
                boxed(&view(chart_width, 360.0, sized(position, size)), 2).map(|b| b.width)
            };
            assert_eq!(width(640.0, 0.0), Some(140.0));
            assert_eq!(width(640.0, 500.0), Some(220.0));
            assert_eq!(width(640.0, 10.0), Some(60.0));
            assert_eq!(width(200.0, 0.0), Some(80.0));
            assert_eq!(width(100.0, 0.0), None);
            let (_, main, _) = chart(&view(640.0, 360.0, sized(position, 0.0)), &many(2));
            assert_eq!((main.header.width, main.header.height), (500.0, 360.0));
        }
    }

    #[test]
    fn side_scrolls() {
        let cfg = view(640.0, 360.0, sized(LegendPosition::Right, 0.0));
        let b = boxed(&cfg, 32).unwrap();
        assert_eq!(
            (b.height, b.view_height, b.content_height),
            (360.0, 308.0, 704.0)
        );
        let b = boxed(&cfg, 3).unwrap();
        assert_eq!((b.view_height, b.content_height), (360.0, 360.0));
        let low = view(640.0, 50.0, sized(LegendPosition::Right, 0.0));
        assert_eq!(boxed(&low, 8), None);
    }

    #[test]
    fn unit_only_with_two_axes() {
        let axis = |unit: &str| YAxis {
            unit: unit.into(),
            ..Default::default()
        };
        let mut cfg = view(640.0, 360.0, Legend::default());
        cfg.y_axes = vec![axis("V")];
        assert_eq!(texts(&chart(&cfg, &[series("a", 0)]).2), ["a"]);
        cfg.y_axes.push(axis(""));
        let two = [series("a", 0), series("b", 1)];
        assert_eq!(texts(&chart(&cfg, &two).2), ["a (V)", "b"]);
    }

    /// One `name<TAB>text` per line, shared with the web tests.
    const NON_LATIN: &str = include_str!("../../tests/fixtures/non-latin.txt");

    fn non_latin() -> Vec<(&'static str, &'static str)> {
        NON_LATIN
            .lines()
            .map(|l| l.split_once('\t').expect("name<TAB>text"))
            .collect()
    }

    /// The heads a cut may leave, written by hand from the scripts' rules and independent of the
    /// segmenter: a consonant, its virama and the next consonant stay together (Devanagari, UAX #29
    /// GB9c), a Tamil base keeps its vowel sign or virama (GB9c does not cover Tamil), and an emoji
    /// sequence, a flag or a letter with a combining mark is one cluster. Scripts with no combining
    /// marks in the fixture may be cut after any char.
    fn allowed_heads(name: &str, text: &str) -> Vec<String> {
        let list = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
        match name {
            "tamil" => list(&["த", "தமி"]),
            "tamil_ksha" => list(&["க்"]),
            "devanagari" => list(&["क्ष", "क्षत्रि"]),
            "emoji_family" | "emoji_skin" | "emoji_flag" | "combining" => Vec::new(),
            _ => {
                let chars: Vec<char> = text.chars().collect();
                (1..chars.len())
                    .map(|k| chars[..k].iter().collect())
                    .collect()
            }
        }
    }

    /// Clusters at most 3: only the cuts above, or the ellipsis alone, are possible.
    fn is_short(name: &str) -> bool {
        matches!(
            name,
            "tamil"
                | "tamil_ksha"
                | "devanagari"
                | "emoji_family"
                | "emoji_skin"
                | "emoji_flag"
                | "combining"
        )
    }

    #[test]
    fn non_latin_cuts_only_at_allowed_points() {
        for (name, text) in non_latin() {
            let heads = allowed_heads(name, text);
            for unit in ["", "A"] {
                let whole = label(text, unit);
                let tail = label("", unit);
                let mut cut_with_head = false;
                for max in (0..200).map(f64::from) {
                    let out = fit(text, unit, max);
                    if out == whole {
                        continue;
                    }
                    let head = out
                        .strip_suffix(tail.as_str())
                        .and_then(|h| h.strip_suffix('…'))
                        .unwrap_or_else(|| {
                            panic!("{name}: {out:?} does not end with … and the unit")
                        });
                    if !head.is_empty() {
                        cut_with_head = true;
                        assert!(
                            heads.iter().any(|h| h == head),
                            "{name}: {head:?} splits a cluster of {text:?}"
                        );
                    }
                }
                if !is_short(name) || name == "tamil" || name == "devanagari" {
                    assert!(cut_with_head, "{name}: no width produced a real cut");
                }
            }
        }
    }

    #[test]
    fn non_latin_short_rows_give_the_ellipsis_alone() {
        for (name, text) in non_latin() {
            if !matches!(
                name,
                "emoji_family" | "emoji_skin" | "emoji_flag" | "combining"
            ) {
                continue;
            }
            // one cluster that does not fit is dropped whole
            assert_eq!(fit(text, "A", 6.0), "… (A)", "{name}");
            assert_eq!(fit(text, "", 0.0), "…", "{name}");
        }
    }

    #[test]
    fn non_latin_names_in_a_two_axis_legend_stay_whole_clusters() {
        let axis = |unit: &str| YAxis {
            unit: unit.into(),
            ..Default::default()
        };
        let rows = non_latin();
        let mut cuts = 0;
        for width in [640.0, 160.0, 90.0] {
            let mut cfg = view(width, 360.0, Legend::default());
            cfg.y_axes = vec![axis("V"), axis("")];
            let all: Vec<Series> = rows.iter().map(|(_, t)| series(t, 0)).collect();
            let list = chart(&cfg, &all).2;
            let shown = texts(&list);
            assert_eq!(shown.len(), rows.len());
            for ((name, text), got) in rows.iter().zip(&shown) {
                let whole = label(text, "V");
                if *got == whole {
                    continue;
                }
                let head = got
                    .strip_suffix(" (V)")
                    .and_then(|h| h.strip_suffix('…'))
                    .unwrap_or_else(|| panic!("{name}: {got:?}"));
                cuts += 1;
                let ok = head.is_empty() || allowed_heads(name, text).iter().any(|h| h == head);
                assert!(ok, "{name}: {head:?} splits a cluster of {text:?}");
            }
        }
        assert!(cuts > 0, "no legend name was cut, so nothing was tested");
    }

    /// The row, start and end of each item's text, at the default font.
    fn spans(list: &Decoded) -> Vec<(f32, f32, f32)> {
        list.ops
            .iter()
            .filter_map(|op| match op {
                Op::Text {
                    x, y, size, text, ..
                } => Some((*y, *x, x + FixedWidth::default().measure(text, *size))),
                _ => None,
            })
            .collect()
    }

    /// Two axes, the first with this unit.
    fn with_unit(width: f32, legend: Legend, unit: &str) -> ChartConfig {
        let axis = |unit: &str| YAxis {
            unit: unit.into(),
            ..Default::default()
        };
        ChartConfig {
            y_axes: vec![axis(unit), axis("")],
            ..view(width, 360.0, legend)
        }
    }

    #[test]
    fn a_long_unit_gets_room() {
        let (unit, name) = ("u".repeat(32), "n".repeat(60));
        for legend in [Legend::default(), line_layout()] {
            let all = [series(&name, 0), series(&name, 0), series(&name, 0)];
            let list = chart(&with_unit(640.0, legend, &unit), &all).2;
            assert!(texts(&list)[0].ends_with(&format!(" ({unit})")));
            let spans = spans(&list);
            for (i, &(y, _, end)) in spans.iter().enumerate() {
                assert!(end <= list.header.width, "{legend:?} item {i} leaves");
                // the next text on the row starts after this one and its own mark
                if let Some(&(next_y, next_x, _)) = spans.get(i + 1) {
                    assert!(next_y != y || end <= next_x - 18.0, "{legend:?} item {i}");
                }
            }
        }
    }

    #[test]
    fn a_side_legend_widens_to_keep_units() {
        let right = |size| sized(LegendPosition::Right, size);
        let laid = |chart_width, unit: &str| {
            let cfg = with_unit(chart_width, right(10.0), unit);
            let (layout, _, list) = chart(&cfg, &[series("a long name", 0)]);
            (layout.legend.unwrap().width, spans(&list)[0].2)
        };
        // an ellipsis and the unit, the mark and the insets
        for (unit, need) in [("V".to_string(), 62.0), ("u".repeat(20), 198.8)] {
            let (width, end) = laid(640.0, &unit);
            assert!((need..=need + 1.2).contains(&width), "{width} for {need}");
            assert!(end <= width);
        }
        // never past the maximum or the chart's share
        assert_eq!(laid(640.0, &"u".repeat(32)).0, 220.0);
        assert_eq!(laid(300.0, &"u".repeat(32)).0, 120.0);
    }

    #[test]
    fn items_come_with_the_layout() {
        let all = [series("a", 0), series("", 0)];
        for legend in [None, Some(Legend::default())] {
            let cfg = ChartConfig {
                legend,
                ..Default::default()
            };
            // the layout also fills in each item's cell; the rest is the same
            let mut laid = chart(&cfg, &all).0.items;
            laid.iter_mut().for_each(|item| item.rect = NO_RECT);
            assert_eq!(laid, legend_items(&cfg, &all));
        }
    }

    #[test]
    fn errors_leave_both_lists_empty() {
        let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
        let m = FixedWidth::default();
        let cfg = view(640.0, 360.0, Legend::default());
        let unsorted = [Series {
            x: crate::Xs::Slice(&[1.0, 0.0]),
            y: &[0.0, 0.0],
            ..series("a", 0)
        }];
        for (bad, want) in [
            (many(33), ConfigError::TooManySeries),
            (unsorted.to_vec(), ConfigError::UnsortedX),
        ] {
            build_chart(&cfg, &many(2), &m, &mut s, &mut b, &mut l).unwrap();
            let got = build_chart(&cfg, &bad, &m, &mut s, &mut b, &mut l);
            assert_eq!(got.map(|_| ()), Err(want));
            assert!(decode(b.finish().bytes).unwrap().ops.is_empty());
            assert!(decode(l.finish().bytes).unwrap().ops.is_empty());
        }
    }

    /// The rectangles of a legend, in item order.
    fn rects(layout: &ChartLayout) -> Vec<Rect> {
        layout.items.iter().map(|item| item.rect).collect()
    }

    #[test]
    fn item_rectangles_cover_each_cell_inside_the_content() {
        let all: Vec<Series> = (0..7).map(|_| series("name", 0)).collect();
        let legends = [
            Legend::default(),
            line_layout(),
            sized(LegendPosition::Right, 0.0),
            sized(LegendPosition::Left, 0.0),
        ];
        for legend in legends {
            let (layout, _, _) = chart(&view(640.0, 360.0, legend), &all);
            let bx = layout.legend.expect("legend");
            let list = rects(&layout);
            assert_eq!(list.len(), all.len());
            for r in &list {
                assert!(r.w > 0.0 && r.h > 0.0, "{r:?}");
                assert!(r.x >= 0.0 && r.y >= 0.0, "{r:?}");
                assert!(r.x + r.w <= bx.content_width, "{r:?} in {bx:?}");
                assert!(r.y + r.h <= bx.content_height, "{r:?} in {bx:?}");
            }
            for (i, a) in list.iter().enumerate() {
                for b in &list[i + 1..] {
                    let apart = a.x + a.w <= b.x
                        || b.x + b.w <= a.x
                        || a.y + a.h <= b.y
                        || b.y + b.h <= a.y;
                    assert!(apart, "{a:?} overlaps {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_cell_is_the_mark_gap_and_text_by_one_row() {
        let (layout, _, _) = chart(&view(640.0, 360.0, line_layout()), &many(2));
        let first = layout.items[0].rect;
        // row 22 at the default font; the text is the allotted width
        assert_eq!((first.x, first.y, first.h), (INSET as f32, 0.0, 22.0));
        assert!(first.w > TEXT_X as f32);
    }

    #[test]
    fn no_legend_leaves_zero_rectangles() {
        let cfg = ChartConfig {
            legend: None,
            ..Default::default()
        };
        let (layout, _, _) = chart(&cfg, &many(3));
        assert!(layout.items.iter().all(|item| item.rect == NO_RECT));
    }

    #[test]
    fn a_hidden_item_is_the_same_cell_at_lower_alpha() {
        let cfg = view(640.0, 360.0, Legend::default());
        let (shown, _, list_shown) = chart(&cfg, &many(3));
        let mut hide = many(3);
        hide[1].visible = false;
        let (hidden, _, list_hidden) = chart(&cfg, &hide);
        assert_eq!(rects(&shown), rects(&hidden));
        assert_eq!(list_shown.ops.len(), list_hidden.ops.len());
        let mut dimmed = 0;
        for (a, b) in list_shown.ops.iter().zip(&list_hidden.ops) {
            match (a, b) {
                (
                    Op::FillRect {
                        x,
                        y,
                        w,
                        h,
                        rgba: c0,
                        ..
                    },
                    Op::FillRect {
                        x: x1,
                        y: y1,
                        w: w1,
                        h: h1,
                        rgba: c1,
                        ..
                    },
                ) => {
                    assert_eq!((x, y, w, h), (x1, y1, w1, h1));
                    if c0 != c1 {
                        dimmed += 1;
                        assert_eq!(c0 & !0xFF, c1 & !0xFF, "only alpha changes");
                        assert_eq!(c1 & 0xFF, ((c0 & 0xFF) * 4 + 5) / 10);
                    }
                }
                (
                    Op::Text {
                        x,
                        y,
                        text,
                        rgba: c0,
                        ..
                    },
                    Op::Text {
                        x: x1,
                        y: y1,
                        text: t1,
                        rgba: c1,
                        ..
                    },
                ) => {
                    assert_eq!((x, y, text), (x1, y1, t1));
                    if c0 != c1 {
                        dimmed += 1;
                        assert_eq!(c0 & !0xFF, c1 & !0xFF, "only alpha changes");
                    }
                }
                _ => assert_eq!(a, b),
            }
        }
        // the mark and the text of the one hidden item
        assert_eq!(dimmed, 2);
    }

    #[test]
    fn a_truncated_name_still_has_a_cell() {
        let long = "नमस्ते".repeat(12);
        let all = [series(&long, 0), series("b", 0)];
        let (layout, _, _) = chart(&view(300.0, 200.0, Legend::default()), &all);
        let r = layout.items[0].rect;
        assert!(r.w > 0.0 && r.h > 0.0);
    }

    fn odd(max: f32) -> impl Strategy<Value = f32> {
        prop_oneof![
            4 => 0.0f32..max,
            1 => any::<f32>(),
            1 => Just(f32::NAN),
            1 => Just(0.0f32),
        ]
    }

    proptest! {
        #[test]
        fn build_chart_is_total(
            width in odd(800.0),
            height in odd(500.0),
            font in prop_oneof![4 => Just(12.0f32), 1 => odd(400.0)],
            position in 0u8..3,
            line in any::<bool>(),
            size in odd(400.0),
            names in prop::collection::vec(".{0,40}", 0..40),
            units in prop::collection::vec(".{0,8}", 0..5),
            hidden in prop::collection::vec(any::<bool>(), 0..40),
        ) {
            let legend = Legend {
                position: [LegendPosition::Bottom, LegendPosition::Left, LegendPosition::Right]
                    [usize::from(position)],
                layout: if line { LegendLayout::Line } else { LegendLayout::Grid },
                size,
            };
            let cfg = ChartConfig {
                font_size: font,
                y_axes: units.into_iter().map(|unit| YAxis { unit, ..Default::default() }).collect(),
                ..view(width, height, legend)
            };
            let all: Vec<Series> = names
                .iter()
                .enumerate()
                .map(|(i, n)| Series {
                    visible: !hidden.get(i).copied().unwrap_or(false),
                    ..series(n, 0)
                })
                .collect();
            let (mut b, mut l, mut s) = (Builder::new(), Builder::new(), LineScratch::default());
            let m = FixedWidth::default();
            if let Ok(layout) = build_chart(&cfg, &all, &m, &mut s, &mut b, &mut l) {
                prop_assert!(decode(b.finish().bytes).is_ok());
                prop_assert!(decode(l.finish().bytes).is_ok());
                if let Some(bx) = layout.legend {
                    if position == 0 {
                        prop_assert!(bx.height <= height / 2.0);
                    } else {
                        prop_assert!(bx.width <= width * 0.4);
                    }
                    prop_assert!(bx.view_width <= bx.width && bx.view_height <= bx.height);
                    prop_assert!(bx.content_width >= bx.view_width);
                    prop_assert!(bx.content_height >= bx.view_height);
                    prop_assert_eq!(layout.items.len(), all.len());
                }
            }
        }

        #[test]
        fn fit_label_is_total(
            name in ".{0,64}",
            unit in ".{0,8}",
            max in proptest::num::f64::ANY,
            font in proptest::num::f32::ANY,
        ) {
            let out = fit_label(&name, &unit, max, font, &FixedWidth::default());
            let tail = format!(" ({unit})");
            prop_assert!(unit.is_empty() || out.ends_with(&tail));
        }
    }
}
