//! The chart's state and build, native so it is tested without a browser. `WasmChart` only
//! forwards to it and owns the JS callbacks.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use crate::options::{self, Options};
use crate::series::{Series, split_labels};
use crate::view::View;
use oviyan_core::dl::Builder;
use oviyan_core::layout::candle::{CandleMark, Candles};
use oviyan_core::layout::chart::{Laid, build, validate};
use oviyan_core::layout::heatmap::{ColorScale, Heat, HeatLayout};
use oviyan_core::layout::hit::{HitFrame, HitMode, Hits, hit_test, overlay};
use oviyan_core::layout::legend::{LegendBox, LegendItem, legend_items};
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::pie::{Pie, PieLayout};
use oviyan_core::layout::{ChartConfig, Rect, Series as LineSeries, SeriesKind, TimeAxis};
use oviyan_core::limits::MAX_LABELS;
use oviyan_core::text::TextMeasurer;
use oviyan_core::timefmt::{OffsetSource, TickFormatter, Utc};
use oviyan_core::{ConfigError, Xs};
use std::rc::Rc;

/// Bumped when the JavaScript-facing surface changes; the web package compares it at init.
pub(crate) const WASM_API_VERSION: u32 = 15;

/// The core's view of the series: their data, the pyramids built so far and their records. A series
/// sent without x on a chart with categories takes the shared index x. Bit `i` of
/// `hidden` hides series `i`; a series past the 32 bits is shown.
fn line_series<'a>(
    series: &'a [Series],
    meta: &'a [options::SeriesMeta],
    index_x: &'a [f64],
    categories: bool,
    hidden: u32,
    row_names: &'a [&'a str],
    hidden_slices: &'a [&'a str],
) -> Vec<LineSeries<'a>> {
    series
        .iter()
        .zip(meta)
        .enumerate()
        .map(|(i, (s, m))| LineSeries {
            x: if categories && s.x().is_empty() {
                Xs::Slice(index_x)
            } else {
                s.x()
            },
            y: s.y(),
            pyr: s.pyramid(),
            rgba: m.rgba,
            name: &m.name,
            visible: hidden
                .checked_shr(i as u32)
                .is_none_or(|bits| bits & 1 == 0),
            kind: m.kind,
            axis: m.axis,
            candles: s.candles().map(|data| Candles {
                data,
                down_rgba: m.down_rgba,
                ohlc: m.ohlc,
            }),
            heat: s
                .heat()
                .filter(|_| m.kind == SeriesKind::Heatmap)
                .map(|h| Heat {
                    data: &h.data,
                    x0: h.x0,
                    dx: h.dx,
                    row_names,
                    y0: h.y0,
                    dy: h.dy,
                    scale: h.scale,
                }),
            pie: (m.kind == SeriesKind::Pie).then_some(Pie {
                inner: s.inner,
                hidden: hidden_slices,
            }),
        })
        .collect()
}

/// What a successful build reports besides the chart's display list.
#[derive(Default)]
pub(crate) struct Built {
    /// The plot and domains of the build.
    pub view: View,
    /// The closest gap between bar x; 0 when the chart has no bars.
    pub slot: f64,
    pub legend: Option<LegendBox>,
    /// One per series, with or without a legend.
    pub items: Vec<LegendItem>,
    /// The scatter dots drawn, moved into `frame` after the build.
    pub dots: Vec<(u32, u32)>,
    /// The candles drawn, moved into `frame` after the build.
    pub candles: Vec<CandleMark>,
    /// Where a heatmap's cells are, moved into `frame` after the build.
    pub heat: Option<HeatLayout>,
    /// Set for a pie.
    pub pie: Option<PieLayout>,
    /// What `hit_test` needs; `None` after a failed build.
    pub frame: Option<HitFrame>,
}

#[derive(Default)]
pub(crate) struct Engine {
    pub options: Options,
    /// One per series, in the order of `options.series`.
    pub series: Vec<Series>,
    pub labels: Vec<String>,
    /// The row names of a heatmap; empty for numbered rows.
    pub row_labels: Vec<String>,
    /// 0..labels.len() as x, kept while the label count stays the same.
    pub index_x: Vec<f64>,
    /// The host time zone offset and tick labels, used when the options ask for a time axis.
    pub offset: Option<Rc<dyn OffsetSource>>,
    pub format_tick: Option<Rc<dyn TickFormatter>>,
    /// The x window the chart is laid out in, or the whole data when absent. Kept here, not in
    /// `options`, because `set_options` replaces the whole options value.
    pub view: Option<(f64, f64)>,
    /// Bit `i` set hides series `i` (see `line_series`). Kept here for the same reason as `view`.
    pub hidden: u32,
    /// The names of the pie slices not drawn; kept over new data.
    pub hidden_slices: Vec<String>,
    pub scratch: LineScratch,
    pub builder: Builder,
    /// Address and length of the last successful display list; zero after a failed build.
    pub list: (usize, usize),
    pub legend_builder: Builder,
    pub legend_list: (usize, usize),
    /// Of the last build; everything in it is empty after a failure.
    pub built: Built,
    /// The hover overlay list and the hits of the last `hit_test`.
    pub overlay_builder: Builder,
    pub overlay_list: (usize, usize),
    pub hits: Hits,
    /// Width, height and dpr of the last build, for the overlay's header.
    size: (f32, f32, f32),
}

impl Engine {
    /// A `set_*` call leaves the last build out of date: hover queries answer nothing until the
    /// next `build`.
    pub fn invalidate(&mut self) {
        self.built.frame = None;
        self.overlay_list = (0, 0);
        self.hits = Hits::none();
    }

    /// Hides series `i` for every set bit `i` until the next call; the data and the pyramids stay.
    pub fn set_hidden(&mut self, mask: u32) {
        self.invalidate();
        self.hidden = mask;
    }

    /// Sets the hole of the pie series; see `WasmChart::set_pie`.
    pub fn set_pie(&mut self, inner: f32) -> u32 {
        self.invalidate();
        let n = self.series.len();
        let kind = n.checked_sub(1).and_then(|i| self.options.series.get(i));
        match self.series.last_mut() {
            Some(s) if kind.is_some_and(|m| m.kind == SeriesKind::Pie) => {
                s.inner = inner;
                0
            }
            _ => ConfigError::OptionsBadValue.code(),
        }
    }

    /// Hides the pie slices of these names until the next call.
    pub fn set_hidden_slices(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        self.invalidate();
        match split_labels(joined, offsets) {
            Some(names) => {
                self.hidden_slices = names.into_iter().map(str::to_owned).collect();
                0
            }
            None => ConfigError::OptionsBadValue.code(),
        }
    }

    pub fn set_options(&mut self, blob: &[u8]) -> u32 {
        self.invalidate();
        let mut options = Options::default();
        match options::decode(blob, &mut options) {
            Ok(()) => {
                self.options = options;
                0
            }
            Err(e) => e.code(),
        }
    }

    /// Takes the data by value: from the wasm entry point it is the one copy JS made into WASM memory.
    pub fn add_series(&mut self, x: Vec<f64>, y: Vec<f32>) {
        self.invalidate();
        let mut series = Series::default();
        series.set_x(x);
        series.set_y(y);
        self.series.push(series);
    }

    /// A series whose x is `x0 + i * dx`: only y crosses into WASM and no x array is kept.
    pub fn add_series_regular(&mut self, x0: f64, dx: f64, y: Vec<f32>) {
        self.invalidate();
        let n = y.len();
        let mut series = Series::default();
        series.set_y(y);
        series.set_x_regular(x0, dx, n);
        self.series.push(series);
    }

    /// See `WasmChart::set_candles`.
    pub fn set_candles(&mut self, open: Vec<f32>, high: Vec<f32>, low: Vec<f32>) -> u32 {
        self.invalidate();
        let done = self
            .series
            .last_mut()
            .ok_or(ConfigError::LengthMismatch)
            .and_then(|s| s.set_candles(open, high, low));
        done.map_or_else(ConfigError::code, |()| 0)
    }

    /// Drops the data, and what was said about it.
    pub fn clear_series(&mut self) {
        self.invalidate();
        self.series.clear();
        self.row_labels.clear();
    }

    /// See `WasmChart::set_heatmap`.
    #[allow(clippy::too_many_arguments)]
    pub fn set_heatmap(
        &mut self,
        columns: usize,
        x0: f64,
        dx: f64,
        y0: f64,
        dy: f64,
        diverging: bool,
        min: f32,
        max: f32,
        center: f32,
    ) -> u32 {
        self.invalidate();
        let n = self.series.len();
        let kind = n.checked_sub(1).and_then(|i| self.options.series.get(i));
        let Some(series) = self
            .series
            .last_mut()
            .filter(|_| kind.is_some_and(|m| m.kind == SeriesKind::Heatmap))
        else {
            return ConfigError::OptionsBadValue.code();
        };
        let scale = ColorScale {
            diverging,
            // NaN is unset
            min: (!min.is_nan()).then_some(min),
            max: (!max.is_nan()).then_some(max),
            center,
        };
        series
            .set_heat(columns, (x0, dx), (y0, dy), scale)
            .map_or_else(ConfigError::code, |()| 0)
    }

    pub fn set_row_labels(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        self.invalidate();
        match split_labels(joined, offsets) {
            Some(labels) => {
                self.row_labels = labels.into_iter().map(str::to_owned).collect();
                0
            }
            None => ConfigError::OptionsBadValue.code(),
        }
    }

    #[cfg(test)]
    fn add_slices(&mut self, x: &[f64], y: &[f32]) {
        self.add_series(x.to_vec(), y.to_vec());
    }

    pub fn set_labels(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        self.invalidate();
        match split_labels(joined, offsets) {
            Some(labels) => {
                self.labels = labels.into_iter().map(str::to_owned).collect();
                0
            }
            None => ConfigError::OptionsBadValue.code(),
        }
    }

    /// The legend of the last build: its width and height, the scrolling area's, then the
    /// content's, followed by four numbers per item (`x, y, width, height` of its cell in the
    /// content's frame). Empty when there is no legend.
    pub fn legend_box(&self) -> Vec<f32> {
        let mut v = Vec::new();
        if let Some(b) = self.built.legend {
            v.extend([
                b.width,
                b.height,
                b.view_width,
                b.view_height,
                b.content_width,
                b.content_height,
            ]);
            for i in &self.built.items {
                v.extend([i.rect.x, i.rect.y, i.rect.w, i.rect.h]);
            }
        }
        v
    }

    /// Four words per item: colour (`0xRRGGBBAA`), axis index, 1 when visible, kind (0 line,
    /// 1 bar, 2 area, 3 scatter, 4 candlestick, 5 heatmap, 6 pie).
    pub fn legend_meta(&self) -> Vec<u32> {
        self.built
            .items
            .iter()
            .flat_map(|i| {
                let kind = match i.kind {
                    SeriesKind::Line => 0,
                    SeriesKind::Bar => 1,
                    SeriesKind::Area => 2,
                    SeriesKind::Scatter => 3,
                    SeriesKind::Candlestick => 4,
                    SeriesKind::Heatmap => 5,
                    SeriesKind::Pie => 6,
                };
                [i.rgba, i.axis.into(), i.visible.into(), kind]
            })
            .collect()
    }

    /// The hits under the pointer `(px, py)` (CSS px in the chart canvas) and the overlay list for
    /// them; `mode` 0 is grouped, 1 solo. Returns the list's address and length, `(0, 0)` with no
    /// hits or no successful build. Replaces the hits of the previous call; `hits_flat` and
    /// `nearest` describe this query until the next `hit_test`, `build` or `set_*` call.
    pub fn hit_test(&mut self, px: f32, py: f32, mode: u8) -> (usize, usize) {
        self.overlay_list = (0, 0);
        self.hits = Hits::none();
        let Some(frame) = &self.built.frame else {
            return (0, 0);
        };
        let categories = !self.labels.is_empty();
        let meta = &self.options.series;
        // hover reads a heatmap's values only, so it needs no row names
        let lines = line_series(
            &self.series,
            meta,
            &self.index_x,
            categories,
            self.hidden,
            &[],
            &[],
        );
        let mode = HitMode::from_u8(mode);
        self.hits = hit_test(frame, &lines, px, py, mode);
        if self.hits.hits.is_empty() {
            return (0, 0);
        }
        let (w, h, dpr) = self.size;
        self.overlay_builder.reset(w, h, dpr);
        overlay(frame, &self.hits, mode, &mut self.overlay_builder);
        let bytes = self.overlay_builder.finish().bytes;
        self.overlay_list = (bytes.as_ptr() as usize, bytes.len());
        self.overlay_list
    }

    /// Ten values per hit: series, index, x, y, px, py (CSS px of the chart canvas), then open,
    /// high, low and rows, NaN unless the hit is a candle; for a heatmap cell NaN, max, min and
    /// count; for a pie slice its share of the total, then NaN.
    pub fn hits_flat(&self) -> Vec<f64> {
        self.hits
            .hits
            .iter()
            .flat_map(|h| {
                // a heatmap cell carries its max, min and count in the candle's places
                let cell = h.cell.map_or([f64::NAN; 4], |c| {
                    [f64::NAN, c.max.into(), c.min.into(), c.count.into()]
                });
                let cell = h
                    .share
                    .map_or(cell, |share| [share, f64::NAN, f64::NAN, f64::NAN]);
                let [open, high, low, rows] = h.candle.map_or(cell, |c| {
                    [c.open.into(), c.high.into(), c.low.into(), c.rows.into()]
                });
                [
                    f64::from(h.series),
                    f64::from(h.index),
                    h.x,
                    h.y,
                    f64::from(h.px),
                    f64::from(h.py),
                    open,
                    high,
                    low,
                    rows,
                ]
            })
            .collect()
    }

    /// Index into `hits_flat`'s hits of the nearest one, -1 for none.
    pub fn nearest(&self) -> i32 {
        self.hits.nearest
    }

    /// Lays the chart out. 0, or a `ConfigError` code; never panics.
    pub fn build(&mut self, width: f32, height: f32, dpr: f32, measurer: &dyn TextMeasurer) -> u32 {
        self.list = (0, 0);
        self.legend_list = (0, 0);
        self.built = Built::default();
        self.overlay_list = (0, 0);
        self.hits = Hits::none();
        self.size = (width, height, dpr);
        let cfg = ChartConfig {
            width,
            height,
            dpr,
            x_time: self.options.time.then(|| TimeAxis {
                offsets: self.offset.clone().unwrap_or_else(|| Rc::new(Utc)),
                formatter: self.format_tick.clone(),
            }),
            // the window applies to lines and bars; the options keep their own x_domain
            x_domain: self.view.or(self.options.cfg.x_domain),
            ..self.options.cfg.clone()
        };
        match self.try_build(&cfg, measurer) {
            Ok(mut built) => {
                built.frame = Some(HitFrame {
                    plot: Rect {
                        x: built.view.plot_left,
                        y: built.view.plot_top,
                        w: built.view.plot_width,
                        h: built.view.plot_height,
                    },
                    x: (built.view.x_min, built.view.x_max),
                    y: built.view.y.clone(),
                    slot: built.slot,
                    categories: !self.labels.is_empty(),
                    dots: std::mem::take(&mut built.dots),
                    candles: std::mem::take(&mut built.candles),
                    heat: built.heat.take(),
                    pie: built.pie.take(),
                });
                let bytes = self.builder.finish().bytes;
                self.list = (bytes.as_ptr() as usize, bytes.len());
                if built.legend.is_some() {
                    let bytes = self.legend_builder.finish().bytes;
                    self.legend_list = (bytes.as_ptr() as usize, bytes.len());
                }
                self.built = built;
                0
            }
            Err(e) => e.code(),
        }
    }

    fn try_build(
        &mut self,
        cfg: &ChartConfig,
        measurer: &dyn TextMeasurer,
    ) -> Result<Built, ConfigError> {
        if self.options.series.len() != self.series.len() {
            return Err(ConfigError::OptionsBadValue);
        }
        let categories = !self.labels.is_empty();
        // the index x depends on the label count only; built once and kept
        if !categories || self.labels.len() > MAX_LABELS {
            self.index_x.clear();
        } else if self.index_x.len() != self.labels.len() {
            self.index_x = (0..self.labels.len()).map(|i| i as f64).collect();
        }
        let labels: Vec<&str> = self.labels.iter().map(String::as_str).collect();
        let meta = &self.options.series;
        let rows: Vec<&str> = self.row_labels.iter().map(String::as_str).collect();
        let hidden: Vec<&str> = self.hidden_slices.iter().map(String::as_str).collect();
        // refused before bar x is expanded or a pyramid built: they are most of the memory
        let lines = line_series(
            &self.series,
            meta,
            &self.index_x,
            categories,
            self.hidden,
            &rows,
            &hidden,
        );
        validate(cfg, &lines, &labels)?;
        // bars read x as a slice
        for (s, m) in self.series.iter_mut().zip(meta) {
            if m.kind == SeriesKind::Bar {
                s.materialize_x();
            }
        }
        // scatter x is in any order, so it does not count against the lines
        let prevalidated = self
            .series
            .iter()
            .zip(meta)
            .all(|(s, m)| m.kind == SeriesKind::Scatter || s.x_valid());
        if prevalidated {
            // a broken x fails the build, so no pyramid is built for it; bars have none
            for (s, m) in self.series.iter_mut().zip(meta) {
                if m.kind.is_path() {
                    s.ensure_pyramid();
                }
            }
        }
        let lines = line_series(
            &self.series,
            meta,
            &self.index_x,
            categories,
            self.hidden,
            &rows,
            &hidden,
        );
        let (s, b, l) = (
            &mut self.scratch,
            &mut self.builder,
            &mut self.legend_builder,
        );
        Ok(
            match build(cfg, &lines, &labels, prevalidated, measurer, s, b, l)? {
                Laid::Line(l) => Built {
                    view: View::of(&l.lines),
                    legend: l.legend,
                    items: l.items,
                    ..Built::default()
                },
                Laid::Bar(l) => Built {
                    view: View::of_bar(&l),
                    slot: l.slot,
                    // no legend box, but the hover layer names the series by these
                    items: legend_items(cfg, &lines),
                    ..Built::default()
                },
                Laid::Heatmap(h) => Built {
                    view: View::of_heatmap(&h),
                    heat: Some(h),
                    // no legend box, but the hover layer names the series by these
                    items: legend_items(cfg, &lines),
                    ..Built::default()
                },
                Laid::Pie(p) => Built {
                    view: View::of_pie(&p),
                    legend: p.legend,
                    items: p.items.clone(),
                    pie: Some(p),
                    ..Built::default()
                },
                Laid::Mixed(m) => Built {
                    view: View::of_mixed(&m),
                    slot: m.slot,
                    legend: m.legend,
                    items: m.items,
                    dots: m.dots,
                    candles: m.candles,
                    ..Built::default()
                },
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oviyan_core::dl::{Op, decode};
    use oviyan_core::text::FixedWidth;

    fn record(tag: u16, value: &[u8]) -> Vec<u8> {
        let mut b = tag.to_le_bytes().to_vec();
        b.extend((value.len() as u32).to_le_bytes());
        b.extend_from_slice(value);
        b
    }

    /// A tag 2 record: a bar or a line with the default colour and no name.
    fn series_record(bar: bool) -> Vec<u8> {
        record(2, &[if bar { 2 } else { 0 }, 0, 0, 0, 0])
    }

    /// One engine with options for `kinds` (true is a bar), plus `extra` option records.
    fn engine(kinds: &[bool], extra: &[u8]) -> Engine {
        let mut e = Engine::default();
        let mut blob: Vec<u8> = kinds.iter().flat_map(|&b| series_record(b)).collect();
        blob.extend_from_slice(extra);
        assert_eq!(e.set_options(&blob), 0);
        e
    }

    fn build_it(e: &mut Engine) -> u32 {
        e.build(400.0, 300.0, 1.0, &FixedWidth::default())
    }

    fn ops(e: &mut Engine) -> Vec<Op> {
        decode(e.builder.finish().bytes).expect("decodes").ops
    }

    fn labels(e: &mut Engine, names: &[&str]) {
        let joined = names.concat();
        let mut at = 0;
        let mut offsets = vec![0u32];
        for n in names {
            at += n.len() as u32;
            offsets.push(at);
        }
        assert_eq!(e.set_labels(&joined, &offsets), 0);
    }

    #[test]
    fn api_version_is_15() {
        assert_eq!(WASM_API_VERSION, 15);
    }

    /// An engine with one pie series of the values 3 and 1, named a and b.
    fn pie_engine() -> Engine {
        let mut e = Engine::default();
        assert_eq!(e.set_options(&record(2, &[130, 0, 0, 0, 0])), 0);
        e.add_series(Vec::new(), vec![3.0, 1.0]);
        labels(&mut e, &["a", "b"]);
        e
    }

    #[test]
    fn a_pie_builds_and_answers_hover() {
        let mut e = pie_engine();
        assert_eq!(e.set_pie(0.5), 0);
        assert_eq!(build_it(&mut e), 0);
        let radii: Vec<(f32, f32)> = ops(&mut e)
            .iter()
            .filter_map(|o| match o {
                Op::Arc {
                    r_inner, r_outer, ..
                } => Some((*r_inner, *r_outer)),
                _ => None,
            })
            .collect();
        assert_eq!(radii.len(), 2);
        assert_eq!(radii[0].0, radii[0].1 / 2.0);
        assert!(e.built.view.y.is_empty() && e.built.view.plot_width > 0.0);
        assert_eq!(e.legend_meta()[3], 6);
        // right of the centre, inside the first slice
        let (cx, cy) = (200.0, 150.0);
        assert_ne!(e.hit_test(cx + radii[0].1 * 0.75, cy, 0), (0, 0));
        let hit = e.hits_flat();
        assert_eq!((hit[0], hit[1], hit[3], hit[6]), (0.0, 0.0, 3.0, 0.75));
        assert!(hit[7..10].iter().all(|v| v.is_nan()));
    }

    #[test]
    fn hidden_slice_names_are_kept_over_new_data() {
        let mut e = pie_engine();
        assert_eq!(e.set_hidden_slices("a", &[0, 1]), 0);
        e.clear_series();
        e.add_series(Vec::new(), vec![3.0, 1.0]);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.legend_meta()[2], 0);
        assert_eq!(e.legend_meta()[6], 1);
        assert_eq!(e.set_hidden_slices("", &[0]), 0);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.legend_meta()[2], 1);
        assert_ne!(e.set_hidden_slices("a", &[0, 9]), 0);
    }

    #[test]
    fn pie_settings_need_a_pie_and_the_right_names() {
        let mut e = heat_engine(&[1.0]);
        assert_eq!(e.set_pie(0.5), ConfigError::OptionsBadValue.code());
        let mut e = pie_engine();
        labels(&mut e, &["a"]);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
        labels(&mut e, &["a", "b"]);
        assert_eq!(e.set_pie(0.95), 0);
        assert_eq!(build_it(&mut e), ConfigError::InvalidDomain.code());
    }

    /// An engine with one heatmap series record and its values.
    fn heat_engine(values: &[f32]) -> Engine {
        let mut e = Engine::default();
        assert_eq!(e.set_options(&record(2, &[128, 0, 0, 0, 0])), 0);
        e.add_series(Vec::new(), values.to_vec());
        e
    }

    fn set_heat(e: &mut Engine, columns: usize) -> u32 {
        e.set_heatmap(columns, 0.0, 1.0, 0.0, 1.0, false, f32::NAN, f32::NAN, 0.0)
    }

    #[test]
    fn a_heatmap_builds_and_answers_hover() {
        let mut e = heat_engine(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(set_heat(&mut e, 2), 0);
        assert_eq!(build_it(&mut e), 0);
        assert!(matches!(&ops(&mut e)[0], Op::RectBatch { rgba, .. } if rgba.len() == 4));
        // zoom has nothing to read; one item names the series for hover
        assert_eq!(e.built.view.y_axis_count(), 0);
        assert_eq!(e.legend_meta(), [0x08519CFF, 0, 1, 5]);
        assert!(e.legend_box().is_empty());
        let p = e.built.view.clone();
        e.hit_test(p.plot_left + 1.0, p.plot_top + 1.0, 0);
        let h = e.hits_flat();
        // the top left cell is the first of the second row; high, low and rows carry max, min, count
        assert_eq!((h[1], h[3], h[7], h[8], h[9]), (2.0, 3.0, 3.0, 3.0, 1.0));
        assert!(h[6].is_nan());
    }

    #[test]
    fn named_rows_go_on_top() {
        let mut e = heat_engine(&[1.0, 2.0, 3.0, 4.0]);
        assert_eq!(set_heat(&mut e, 2), 0);
        assert_eq!(e.set_row_labels("ab", &[0, 1, 2]), 0);
        assert_eq!(build_it(&mut e), 0);
        let p = e.built.view.clone();
        e.hit_test(p.plot_left + 1.0, p.plot_top + 1.0, 0);
        assert_eq!(e.hits_flat()[1], 0.0);
        // one name for two rows
        assert_eq!(e.set_row_labels("a", &[0, 1]), 0);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
        // new data forgets the names
        e.clear_series();
        assert!(e.row_labels.is_empty());
    }

    #[test]
    fn bad_heatmap_calls_are_errors() {
        let mismatch = ConfigError::LengthMismatch.code();
        let bad = ConfigError::OptionsBadValue.code();
        let mut e = heat_engine(&[1.0, 2.0, 3.0]);
        assert_eq!(set_heat(&mut e, 0), mismatch);
        assert_eq!(set_heat(&mut e, 2), mismatch);
        // the values survive a refused call
        assert_eq!(set_heat(&mut e, 3), 0);
        assert_eq!(build_it(&mut e), 0);
        // no grid
        assert_eq!(build_it(&mut heat_engine(&[1.0])), mismatch);
        let mut line = engine(&[false], &[]);
        assert_eq!(set_heat(&mut line, 1), bad);
        line.add_slices(&[0.0], &[1.0]);
        assert_eq!(set_heat(&mut line, 1), bad);
    }

    fn candle_engine() -> Engine {
        let mut e = Engine::default();
        assert_eq!(
            e.set_options(&record(2, &[32, 0, 0, 0, 0, 0xFF, 0, 0, 0xFF])),
            0
        );
        e.add_slices(&[0.0, 1.0, 2.0], &[4.0, 3.5, 6.0]);
        e
    }

    #[test]
    fn a_candlestick_series_builds_and_hovers() {
        let mut e = candle_engine();
        let code = e.set_candles(
            vec![2.0, 4.0, 3.5],
            vec![5.0, 6.0, 7.0],
            vec![1.0, 3.0, 3.0],
        );
        assert_eq!((code, build_it(&mut e)), (0, 0));
        assert!(ops(&mut e).iter().any(
            |op| matches!(op, Op::RectBatch { rgba, .. } if rgba.first() == Some(&0xFF0000FF))
        ));
        assert_eq!(e.legend_meta()[3], 4);
        let p = &e.built.view;
        let (cx, cy) = (
            p.plot_left + p.plot_width / 2.0,
            p.plot_top + p.plot_height / 2.0,
        );
        e.hit_test(cx, cy, 0);
        let hits = e.hits_flat();
        assert_eq!(hits.len(), 10);
        assert_eq!((hits[1], hits[3]), (1.0, 3.5));
        assert_eq!(&hits[6..], [4.0, 6.0, 3.0, 1.0]);
    }

    #[test]
    fn set_candles_refuses_unequal_lengths_and_no_series() {
        let mismatch = ConfigError::LengthMismatch.code();
        let mut e = candle_engine();
        assert_eq!(e.set_candles(vec![1.0], vec![1.0], vec![1.0]), mismatch);
        assert_eq!(build_it(&mut e), mismatch);
        let mut none = Engine::default();
        assert_eq!(
            none.set_candles(Vec::new(), Vec::new(), Vec::new()),
            mismatch
        );
    }

    /// Three line series, each rising one unit, the legend on at the bottom.
    fn three_lines() -> Engine {
        let mut e = engine(&[false, false, false], &record(6, &[0, 0, 0, 0, 0, 0]));
        for k in 0..3 {
            let y = [1.0 + k as f32, 2.0 + k as f32, 3.0 + k as f32];
            e.add_slices(&[0.0, 1.0, 2.0], &y);
        }
        e
    }

    fn shown(e: &Engine) -> Vec<bool> {
        let (c, m) = (&e.options.series, &e.series);
        let lines = line_series(m, c, &e.index_x, false, e.hidden, &[], &[]);
        lines.iter().map(|l| l.visible).collect()
    }

    #[test]
    fn the_mask_hides_series_by_bit_and_is_total() {
        let mut e = three_lines();
        assert_eq!(shown(&e), [true; 3]);
        e.hidden = 0b010;
        assert_eq!(shown(&e), [true, false, true]);
        e.hidden = u32::MAX;
        assert_eq!(shown(&e), [false; 3]);
        // bit 31 reaches index 31; a series past the 32 bits is shown
        let (many, kinds) = (40, vec![false; 40]);
        let mut e = engine(&kinds, &[]);
        for _ in 0..many {
            e.add_slices(&[0.0, 1.0], &[1.0, 2.0]);
        }
        e.hidden = 1 << 31;
        let v = shown(&e);
        assert!(!v[31]);
        assert!(v[..31].iter().all(|&b| b) && v[32..].iter().all(|&b| b));
        e.hidden = u32::MAX;
        assert!(shown(&e)[32..].iter().all(|&b| b));
    }

    #[test]
    fn legend_meta_and_the_chart_follow_the_mask() {
        let mut e = three_lines();
        assert_eq!(build_it(&mut e), 0);
        let before = e.legend_meta();
        assert_eq!((before[2], before[6], before[10]), (1, 1, 1));
        let polylines = |e: &mut Engine| {
            ops(e)
                .iter()
                .filter(|o| matches!(o, Op::Polyline { .. }))
                .count()
        };
        assert_eq!(polylines(&mut e), 3);
        e.set_hidden(0b100);
        assert_eq!(build_it(&mut e), 0);
        let after = e.legend_meta();
        assert_eq!((after[2], after[6], after[10]), (1, 1, 0));
        assert_eq!(polylines(&mut e), 2);
        // all hidden: still a chart, still three legend items
        e.set_hidden(0b111);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(polylines(&mut e), 0);
        assert_eq!(e.legend_meta().len(), 12);
    }

    #[test]
    fn hit_test_skips_a_hidden_series() {
        let mut e = three_lines();
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        let (px, py) = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
        );
        e.hit_test(px, py, 0);
        let all = e.hits_flat().len() / 10;
        assert!(all >= 2);
        e.set_hidden(0b001);
        assert_eq!(build_it(&mut e), 0);
        e.hit_test(px, py, 0);
        let hits = e.hits_flat();
        assert!(hits.len() / 10 < all);
        assert!(hits.chunks(10).all(|h| h[0] != 0.0), "series 0 is hidden");
    }

    #[test]
    fn legend_box_is_six_numbers_then_four_per_item() {
        let mut e = three_lines();
        assert!(e.legend_box().is_empty(), "no build yet");
        assert_eq!(build_it(&mut e), 0);
        let b = e.legend_box();
        assert_eq!(b.len(), 6 + 4 * 3);
        let bx = e.built.legend.unwrap();
        assert_eq!(
            b[..6],
            [
                bx.width,
                bx.height,
                bx.view_width,
                bx.view_height,
                bx.content_width,
                bx.content_height
            ]
        );
        for (i, r) in b[6..].chunks(4).enumerate() {
            let want = e.built.items[i].rect;
            assert_eq!(r, [want.x, want.y, want.w, want.h]);
            assert!(r[2] > 0.0 && r[3] > 0.0);
        }
        // no legend: nothing, not even the six numbers
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0], &[1.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        assert!(e.legend_box().is_empty());
    }

    #[test]
    fn a_mask_change_keeps_the_data_and_the_pyramids() {
        let mut e = engine(&[false, false], &record(6, &[0, 0, 0, 0, 0, 0]));
        let x: Vec<f64> = (0..5000).map(f64::from).collect();
        let y = vec![1.0f32; 5000];
        e.add_slices(&x, &y);
        e.add_slices(&x, &y);
        assert_eq!(build_it(&mut e), 0);
        let before: Vec<*const f32> = e.series.iter().map(|s| s.y().as_ptr()).collect();
        let pyramids: Vec<bool> = e.series.iter().map(|s| s.pyramid().is_some()).collect();
        assert_eq!(pyramids, [true, true]);
        e.invalidate();
        e.hidden = 0b01;
        assert!(
            e.built.frame.is_none(),
            "a mask change leaves the build out of date"
        );
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.series.len(), 2);
        let after: Vec<*const f32> = e.series.iter().map(|s| s.y().as_ptr()).collect();
        assert_eq!(before, after);
        assert!(e.series.iter().all(|s| s.pyramid().is_some()));
    }

    #[test]
    fn mixed_chart_builds_through_wasm_chart() {
        let mut e = engine(&[true, false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[3.0, 5.0, 4.0]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        assert_eq!(build_it(&mut e), 0);
        let o = ops(&mut e);
        let clip = o
            .iter()
            .position(|o| matches!(o, Op::ClipRect { .. }))
            .unwrap();
        let fills: Vec<usize> = (0..o.len())
            .filter(|&i| matches!(o[i], Op::FillRect { .. }))
            .collect();
        assert_eq!(fills.len(), 3);
        assert!(fills.iter().all(|&i| i < clip));
        assert!(e.built.view.plot_width > 0.0);
        // bars carry no pyramid, lines do
        assert!(e.series[0].pyramid().is_none() && e.series[1].pyramid().is_some());
    }

    #[test]
    fn validate_runs_before_pyramids() {
        let long: Vec<f64> = (0..5000).map(f64::from).collect();
        let y = vec![1.0f32; 5000];
        // a config error: the bar series differ in length
        let mut e = engine(&[true, true, false], &[]);
        e.add_slices(&[0.0, 1.0], &[1.0, 2.0]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        e.add_slices(&long, &y);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
        assert!(e.series[2].pyramid().is_none());
        // a broken bar x: no pyramid either
        let mut e = engine(&[true, false], &[]);
        e.add_slices(&[1.0, 0.0], &[1.0, 2.0]);
        e.add_slices(&long, &y);
        assert_eq!(build_it(&mut e), ConfigError::UnsortedX.code());
        assert!(e.series[1].pyramid().is_none());
    }

    #[test]
    fn zero_series_builds_empty_chart() {
        let mut e = Engine::default();
        labels(&mut e, &["a", "b"]);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(build_it(&mut Engine::default()), 0);
    }

    #[test]
    fn category_chart_builds_the_index_x_once() {
        let mut e = engine(&[true, false], &[]);
        labels(&mut e, &["a", "b", "c"]);
        e.add_slices(&[], &[1.0, 2.0, 3.0]);
        e.add_slices(&[], &[3.0, 1.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.index_x, [0.0, 1.0, 2.0]);
        let at = e.index_x.as_ptr();
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.index_x.as_ptr(), at);
        // a new label count gives a new index
        labels(&mut e, &["a", "b"]);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
        assert_eq!(e.index_x, [0.0, 1.0]);
        // a line of the wrong length
        let mut e = engine(&[false], &[]);
        labels(&mut e, &["a", "b", "c"]);
        e.add_slices(&[], &[1.0, 2.0]);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
    }

    #[test]
    fn legend_meta_carries_the_kind() {
        let mut e = engine(&[true, false], &[]);
        e.add_slices(&[0.0, 1.0], &[1.0, 2.0]);
        e.add_slices(&[0.0, 1.0], &[2.0, 1.0]);
        assert_eq!(build_it(&mut e), 0);
        let m = e.legend_meta();
        assert_eq!(m.len(), 8);
        assert_eq!((m[3], m[7]), (1, 0));
        assert_eq!((m[1], m[2]), (0, 1));
    }

    #[test]
    fn legend_meta_marks_an_area() {
        let mut e = Engine::default();
        assert_eq!(e.set_options(&record(2, &[8, 0, 0, 0, 0])), 0);
        e.add_slices(&[0.0, 1.0], &[1.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.legend_meta()[3], 2);
    }

    /// A line (series 0) and a scatter (series 1) whose x is in no order.
    fn line_and_scatter() -> Engine {
        let mut e = Engine::default();
        let mut blob = record(2, &[0, 0, 0, 0, 0]);
        blob.extend(record(2, &[16, 0, 0, 0, 0]));
        assert_eq!(e.set_options(&blob), 0);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 1.0, 1.0]);
        e.add_slices(&[2.0, 0.0, 1.0], &[9.0, 5.0, 7.0]);
        assert_eq!(build_it(&mut e), 0);
        e
    }

    #[test]
    fn an_unsorted_scatter_leaves_the_line_its_pyramid() {
        let e = line_and_scatter();
        assert!(e.series[0].pyramid().is_some());
        assert!(e.series[1].pyramid().is_none());
        assert_eq!(e.legend_meta()[7], 3);
    }

    #[test]
    fn hit_test_finds_a_scatter_dot_after_a_build() {
        let mut e = line_and_scatter();
        let frame = e.built.frame.as_ref().unwrap();
        assert_eq!(frame.dots, [(1, 0), (1, 1), (1, 2)]);
        // the point (2, 9) is the top right corner of the plot's data
        let p = frame.plot;
        e.hit_test(p.x + p.w - 1.0, p.y + 20.0, 1);
        assert_eq!(&e.hits_flat()[..2], [1.0, 0.0]);
    }

    // the shared vectors of the extent rule (packages/chart/test/fixtures/mixed-extent.json)

    #[derive(Debug)]
    enum Json {
        Num(f64),
        Str(String),
        Arr(Vec<Json>),
        Obj(Vec<(String, Json)>),
    }

    impl Json {
        fn get(&self, key: &str) -> Option<&Json> {
            match self {
                Json::Obj(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
                _ => None,
            }
        }
        fn arr(&self) -> &[Json] {
            match self {
                Json::Arr(a) => a,
                _ => &[],
            }
        }
        fn num(&self) -> f64 {
            match self {
                Json::Num(n) => *n,
                _ => f64::NAN,
            }
        }
        fn nums(&self) -> Vec<f64> {
            self.arr().iter().map(Json::num).collect()
        }
        fn str(&self) -> &str {
            match self {
                Json::Str(s) => s,
                _ => "",
            }
        }
    }

    /// Just enough JSON for the fixture: no escapes in strings, no literals.
    fn parse(s: &mut &[u8]) -> Json {
        let skip = |s: &mut &[u8]| {
            while s.first().is_some_and(u8::is_ascii_whitespace) {
                *s = &s[1..];
            }
        };
        skip(s);
        let c = s[0];
        *s = &s[1..];
        let mut items = Vec::new();
        match c {
            b'[' | b'{' => {
                let close = if c == b'[' { b']' } else { b'}' };
                loop {
                    skip(s);
                    if s[0] == close {
                        *s = &s[1..];
                        break;
                    }
                    if s[0] == b',' {
                        *s = &s[1..];
                        continue;
                    }
                    let key = if c == b'{' {
                        let Json::Str(k) = parse(s) else { panic!() };
                        skip(s);
                        assert_eq!(s[0], b':');
                        *s = &s[1..];
                        k
                    } else {
                        String::new()
                    };
                    items.push((key, parse(s)));
                }
                if c == b'[' {
                    Json::Arr(items.into_iter().map(|(_, v)| v).collect())
                } else {
                    Json::Obj(items)
                }
            }
            b'"' => {
                let end = s.iter().position(|&b| b == b'"').unwrap();
                let text = String::from_utf8(s[..end].to_vec()).unwrap();
                *s = &s[end + 1..];
                Json::Str(text)
            }
            _ => {
                *s = &s[..];
                let mut text = vec![c];
                while s.first().is_some_and(|b| b"+-.eE0123456789".contains(b)) {
                    text.push(s[0]);
                    *s = &s[1..];
                }
                Json::Num(String::from_utf8(text).unwrap().parse().unwrap())
            }
        }
    }

    #[test]
    fn core_matches_the_shared_extent_vectors() {
        let file = include_str!("../../../packages/chart/test/fixtures/mixed-extent.json");
        let all = parse(&mut file.as_bytes());
        assert!(all.arr().len() >= 5);
        for v in all.arr() {
            let name = v.get("name").unwrap().str();
            let axis = v.get("xAxis").unwrap().str();
            let rows = v.get("series").unwrap().arr();
            let kinds: Vec<bool> = rows
                .iter()
                .map(|s| s.get("type").unwrap().str() == "bar")
                .collect();
            // a time axis, or a bar with categories, takes the option records it needs
            let extra = if axis == "time" {
                record(7, &[1])
            } else {
                Vec::new()
            };
            let mut e = engine(&kinds, &extra);
            if axis == "category" {
                let n = rows[0].get("y").unwrap().arr().len();
                let names: Vec<String> = (0..n).map(|i| i.to_string()).collect();
                labels(
                    &mut e,
                    &names.iter().map(String::as_str).collect::<Vec<_>>(),
                );
            }
            for s in rows {
                let x = s.get("x").map(Json::nums).unwrap_or_default();
                let y: Vec<f32> = s
                    .get("y")
                    .unwrap()
                    .nums()
                    .iter()
                    .map(|&v| v as f32)
                    .collect();
                e.add_slices(&x, &y);
            }
            assert_eq!(build_it(&mut e), 0, "{name}");
            let want = v.get("extent").unwrap().nums();
            let (x0, x1) = (e.built.view.x_min, e.built.view.x_max);
            assert_eq!((x0, x1), (want[0], want[1]), "{name}: extent");
            assert_eq!(e.built.slot, v.get("slot").unwrap().num(), "{name}: slot");
        }
    }

    #[test]
    fn hit_test_after_a_line_build_finds_the_nearest_point() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        // the pointer at the middle of the plot, on x = 1
        let (ymin, ymax) = (v.y_min(0), v.y_max(0));
        let py = v.plot_top + v.plot_height * (1.0 - ((5.0 - ymin) / (ymax - ymin)) as f32);
        let px = v.plot_left + v.plot_width / 2.0;
        let (ptr, len) = e.hit_test(px, py, 0);
        assert!(ptr != 0 && len > 0);
        let h = e.hits_flat();
        assert_eq!(h.len(), 10);
        assert_eq!((h[0], h[1], h[2], h[3]), (0.0, 1.0, 1.0, 5.0));
        assert!((h[4] - f64::from(px)).abs() < 1.0);
        assert_eq!(e.nearest(), 0);
    }

    #[test]
    fn nearest_is_minus_one_when_nothing_is_near() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        // grouped: the point is in reach sideways, but 40 px or more away vertically
        let (px, py) = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height - 1.0,
        );
        e.hit_test(px, py, 0);
        assert_eq!(e.hits_flat().len(), 10);
        assert_eq!(e.nearest(), -1);
        assert_eq!(e.hit_test(px, py, 1), (0, 0));
        assert!(e.hits_flat().is_empty());
    }

    #[test]
    fn hit_test_before_any_build_returns_nothing() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0], &[1.0, 2.0]);
        assert_eq!(e.hit_test(100.0, 100.0, 0), (0, 0));
        assert!(e.hits_flat().is_empty());
        assert_eq!(e.nearest(), -1);
    }

    #[test]
    fn hit_test_after_a_failed_build_returns_nothing() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        e.add_slices(&[0.0], &[1.0]); // one more series than the options: the build fails
        assert_ne!(build_it(&mut e), 0);
        assert_eq!(e.hit_test(200.0, 150.0, 0), (0, 0));
        assert!(e.hits_flat().is_empty());
    }

    #[test]
    fn a_set_call_invalidates_the_last_build() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        let (px, py) = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
        );
        assert!(e.hit_test(px, py, 0).1 > 0);
        // every mutator that changes the data or layout leaves the build out of date
        for step in 0..3 {
            match step {
                0 => e.add_slices(&[0.0], &[1.0]),
                1 => labels(&mut e, &["a"]),
                _ => assert_eq!(e.set_options(&series_record(false)), 0),
            }
            assert_eq!(e.hit_test(px, py, 0), (0, 0), "step {step}");
            assert!(e.hits_flat().is_empty());
            // rebuild for the next step (the extra series from step 0 stays, so rebuild a fresh engine)
            e = engine(&[false], &[]);
            e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
            assert_eq!(build_it(&mut e), 0);
            assert!(e.hit_test(px, py, 0).1 > 0);
        }
    }

    #[test]
    fn mixed_chart_hit_matches_core() {
        let mut e = engine(&[true, false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[3.0, 5.0, 4.0]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        // the middle of the plot is in the slot of x = 1
        let (px, py) = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
        );
        assert!(e.hit_test(px, py, 0).1 > 0);
        let h = e.hits_flat();
        assert_eq!(h.len(), 20);
        assert_eq!((h[0], h[1], h[2]), (0.0, 1.0, 1.0));
        assert_eq!((h[10], h[11], h[12]), (1.0, 1.0, 1.0));
        // the same query straight on the core
        let lines = line_series(
            &e.series,
            &e.options.series,
            &e.index_x,
            false,
            e.hidden,
            &[],
            &[],
        );
        let want = hit_test(
            e.built.frame.as_ref().unwrap(),
            &lines,
            px,
            py,
            HitMode::Grouped,
        );
        assert_eq!(want.hits.len(), 2);
        assert_eq!(want.nearest, e.nearest());
    }

    #[test]
    fn category_chart_hits_the_index() {
        let mut e = engine(&[true], &[]);
        labels(&mut e, &["a", "b", "c"]);
        e.add_slices(&[], &[1.0, 2.0, 3.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        let (px, py) = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
        );
        assert!(e.hit_test(px, py, 0).1 > 0);
        let h = e.hits_flat();
        assert_eq!((h[1], h[2], h[3]), (1.0, 1.0, 2.0));
    }

    #[test]
    fn a_lone_bar_series_has_a_legend_item_for_the_hover_layer() {
        let mut e = engine(&[true], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[3.0, 5.0, 4.0]);
        assert_eq!(build_it(&mut e), 0);
        // one item per series, with no legend box; hit_test reports series 0
        assert_eq!(e.built.items.len(), 1);
        assert!(e.built.legend.is_none());
        let v = e.built.view.clone();
        let (px, py) = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height - 2.0,
        );
        assert!(e.hit_test(px, py, 0).1 > 0);
        assert_eq!(e.hits_flat()[0], 0.0);
    }

    #[test]
    fn the_base_list_is_not_touched() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        let before = e.list;
        let bytes = ops(&mut e);
        let v = e.built.view.clone();
        e.hit_test(
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
            0,
        );
        assert_eq!(e.list, before);
        assert_eq!(ops(&mut e), bytes);
    }

    #[test]
    fn the_overlay_list_decodes_and_the_epoch_word_is_zero() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        let (ptr, len) = e.hit_test(
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
            0,
        );
        // SAFETY: the pair is the overlay builder's finished list, untouched since
        let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, len) };
        let d = decode(bytes).expect("decodes");
        assert!(matches!(d.ops.first(), Some(Op::ClipRect { .. })));
        assert!(matches!(d.ops.last(), Some(Op::Restore)));
        assert_eq!(d.header.epoch, 0);
    }

    #[test]
    fn hits_are_replaced_by_the_next_hit_test_and_build() {
        let mut e = engine(&[false], &[]);
        e.add_slices(&[0.0, 1.0, 2.0], &[1.0, 5.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        let v = e.built.view.clone();
        let mid = (
            v.plot_left + v.plot_width / 2.0,
            v.plot_top + v.plot_height / 2.0,
        );
        e.hit_test(mid.0, mid.1, 0);
        assert!(!e.hits_flat().is_empty());
        // outside the plot: replaced by nothing
        assert_eq!(e.hit_test(1.0, 1.0, 0), (0, 0));
        assert!(e.hits_flat().is_empty() && e.nearest() == -1);
        e.hit_test(mid.0, mid.1, 0);
        assert_eq!(build_it(&mut e), 0);
        assert!(e.hits_flat().is_empty() && e.overlay_list == (0, 0));
    }

    fn bytes(e: &mut Engine) -> Vec<u8> {
        e.builder.finish().bytes.to_vec()
    }

    #[test]
    fn a_regular_series_draws_what_stored_x_draws() {
        let (x0, dx, n) = (1.7e12, 60_000.0, 5_000);
        let y: Vec<f32> = (0..n).map(|i| ((i * 37) % 101) as f32).collect();
        let x: Vec<f64> = (0..n).map(|i| x0 + i as f64 * dx).collect();
        let mut stored = engine(&[false], &[]);
        stored.add_slices(&x, &y);
        let mut regular = engine(&[false], &[]);
        regular.add_series_regular(x0, dx, y.clone());
        assert_eq!((build_it(&mut stored), build_it(&mut regular)), (0, 0));
        assert_eq!(bytes(&mut stored), bytes(&mut regular));
        // the hover side reads the same x
        let at = |e: &mut Engine| {
            e.hit_test(200.0, 150.0, 0);
            e.hits_flat()
        };
        let hits = at(&mut regular);
        assert!(!hits.is_empty());
        // the candle values of a line are NaN, so compare bits
        let bits = |v: &[f64]| v.iter().map(|v| v.to_bits()).collect::<Vec<_>>();
        assert_eq!(bits(&hits), bits(&at(&mut stored)));
    }

    #[test]
    fn a_regular_bar_series_is_stored_for_the_build() {
        let y = [3.0f32, 1.0, 2.0];
        let mut stored = engine(&[true], &[]);
        stored.add_slices(&[10.0, 11.0, 12.0], &y);
        let mut regular = engine(&[true], &[]);
        regular.add_series_regular(10.0, 1.0, y.to_vec());
        assert_eq!((build_it(&mut stored), build_it(&mut regular)), (0, 0));
        assert_eq!(bytes(&mut stored), bytes(&mut regular));
    }

    #[test]
    fn a_bad_regular_step_fails_the_build() {
        for dx in [0.0, -1.0, f64::NAN] {
            let mut e = engine(&[false], &[]);
            e.add_series_regular(0.0, dx, vec![1.0, 2.0, 3.0]);
            assert_eq!(build_it(&mut e), ConfigError::UnsortedX.code(), "{dx}");
        }
    }

    #[test]
    fn a_refused_bar_series_keeps_its_regular_x() {
        // tag 3: at most one point
        let mut e = engine(&[true], &record(3, &1u32.to_le_bytes()));
        e.add_series_regular(0.0, 1.0, vec![1.0, 2.0]);
        assert_eq!(build_it(&mut e), ConfigError::TooManyItems.code());
        assert!(!matches!(e.series[0].x(), Xs::Slice(_)));
    }
}
