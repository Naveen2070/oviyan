//! `WasmChart`: marshalling only. State and rules live in the native modules.

use crate::host::{HostFormatter, HostOffset};
use crate::measure::CachingMeasurer;
use crate::options::{self, Options, SeriesMeta};
use crate::series::{split_labels, Series};
use crate::view::View;
use oviyan_core::dl::Builder;
use oviyan_core::layout::bar::{build_bar, Bars};
use oviyan_core::layout::legend::{build_chart, build_chart_prevalidated, LegendBox, LegendItem};
use oviyan_core::layout::line::{validate_lines, LineScratch};
use oviyan_core::layout::{ChartConfig, Series as LineSeries, SeriesKind, TimeAxis, PALETTE};
use oviyan_core::text::{FixedWidth, TextMeasurer};
use oviyan_core::timefmt::{OffsetSource, TickFormatter, Utc};
use oviyan_core::ConfigError;
use std::rc::Rc;
use wasm_bindgen::prelude::*;

/// Bumped when this JavaScript-facing surface changes; the web package compares it at init.
const WASM_API_VERSION: u32 = 6;
const KIND_LINE: u32 = 0;
const KIND_BAR: u32 = 1;

type JsMeasurer = CachingMeasurer<Box<dyn FnMut(&str, f32) -> f32>>;

#[wasm_bindgen]
pub fn version() -> u32 {
    WASM_API_VERSION
}

/// The core's view of the series: their data, the pyramids built so far and their records.
fn line_series<'a>(series: &'a [Series], meta: &'a [SeriesMeta]) -> Vec<LineSeries<'a>> {
    series
        .iter()
        .zip(meta)
        .map(|(s, m)| LineSeries {
            x: s.x(),
            y: s.y(),
            pyr: s.pyramid(),
            rgba: m.rgba,
            name: &m.name,
            visible: true,
            kind: if m.bar {
                SeriesKind::Bar
            } else {
                SeriesKind::Line
            },
            axis: m.axis,
        })
        .collect()
}

/// What a successful build reports besides the chart's display list.
#[derive(Default)]
struct Built {
    /// The plot and domains of a line build; empty for any other build.
    view: View,
    legend: Option<LegendBox>,
    /// One per series of a line chart, with or without a legend.
    items: Vec<LegendItem>,
}

/// One chart. Setters may be called in any order; `build` reads what is set at that moment.
#[wasm_bindgen]
pub struct WasmChart {
    kind: u32,
    options: Options,
    /// One per series, in the order of `options.series`.
    series: Vec<Series>,
    labels: Vec<String>,
    measurer: Option<JsMeasurer>,
    /// The host time zone offset and tick labels, used when the options ask for a time axis.
    offset: Option<Rc<dyn OffsetSource>>,
    format_tick: Option<Rc<dyn TickFormatter>>,
    /// The x window a line or bar chart is laid out in, or the whole data when absent. Kept here, not in
    /// `options`, because `set_options` replaces the whole options value.
    view: Option<(f64, f64)>,
    scratch: LineScratch,
    builder: Builder,
    /// Address and length of the last successful display list; zero after a failed build.
    list: (usize, usize),
    legend_builder: Builder,
    /// Like `list`, for the legend's display list; zero when there is no legend.
    legend_list: (usize, usize),
    /// Of the last build; everything in it is empty after a failure.
    built: Built,
}

#[wasm_bindgen]
impl WasmChart {
    /// `kind`: 0 line, 1 bar. Any other value makes `build` fail.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: u32) -> WasmChart {
        WasmChart {
            kind,
            options: Options::default(),
            series: Vec::new(),
            labels: Vec::new(),
            measurer: None,
            offset: None,
            format_tick: None,
            view: None,
            scratch: LineScratch::default(),
            builder: Builder::new(),
            list: (0, 0),
            legend_builder: Builder::new(),
            legend_list: (0, 0),
            built: Built::default(),
        }
    }

    /// Replaces all options (an absent one returns to its default). 0, or a `ConfigError` code.
    pub fn set_options(&mut self, blob: &[u8]) -> u32 {
        let mut options = Options::default();
        match options::decode(blob, &mut options) {
            Ok(()) => {
                self.options = options;
                0
            }
            Err(e) => e.code(),
        }
    }

    /// Lays line charts out in x window `min` to `max` until `clear_viewport`. The web layer sends
    /// finite, ordered values; anything else makes `build` fail with `InvalidDomain`. The series
    /// data and their pyramids are not touched. Bar charts ignore it.
    pub fn set_viewport(&mut self, min: f64, max: f64) {
        self.view = Some((min, max));
    }

    pub fn clear_viewport(&mut self) {
        self.view = None;
    }

    pub fn clear_series(&mut self) {
        self.series.clear();
    }

    /// Adds one series' data; call once per series record of the options, in the same order.
    pub fn add_series(&mut self, x: &[f64], y: &[f32]) {
        let mut series = Series::default();
        series.set_x(x);
        series.set_y(y);
        self.series.push(series);
    }

    /// Bar categories as one string plus n+1 UTF-8 byte offsets. 0, or 13 for bad offsets.
    pub fn set_labels(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        match split_labels(joined, offsets) {
            Some(labels) => {
                self.labels = labels.into_iter().map(str::to_owned).collect();
                0
            }
            None => ConfigError::OptionsBadValue.code(),
        }
    }

    /// `f(text, size)` returns a width. A throw or a non-number measures 0. Starts a new cache.
    pub fn set_measure(&mut self, f: js_sys::Function) {
        let raw = move |text: &str, size: f32| {
            f.call2(
                &JsValue::NULL,
                &JsValue::from_str(text),
                &JsValue::from_f64(size.into()),
            )
            .ok()
            .and_then(|w| w.as_f64())
            .map_or(0.0, |w| w as f32)
        };
        self.measurer = Some(CachingMeasurer::new(Box::new(raw)));
    }

    /// `f(utc_ms)` returns the milliseconds to add to UTC for local time. A throw or a non-number
    /// is read as 0. `None` returns to UTC. Used only when the options ask for a time axis.
    pub fn set_offset(&mut self, f: Option<js_sys::Function>) {
        self.offset = f.map(|f| {
            let raw = move |utc_ms: f64| {
                f.call1(&JsValue::NULL, &JsValue::from_f64(utc_ms))
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(f64::NAN)
            };
            Rc::new(HostOffset::new(raw)) as Rc<dyn OffsetSource>
        });
    }

    /// `f(utc_ms, tier_code)` returns a tick label. A throw or a non-string is drawn as the
    /// English label. `None` clears it.
    pub fn set_format_tick(&mut self, f: Option<js_sys::Function>) {
        self.format_tick = f.map(|f| {
            let raw = move |utc_ms: f64, tier: u8| {
                f.call2(
                    &JsValue::NULL,
                    &JsValue::from_f64(utc_ms),
                    &JsValue::from_f64(tier.into()),
                )
                .ok()
                .and_then(|v| v.as_string())
            };
            Rc::new(HostFormatter::new(raw)) as Rc<dyn TickFormatter>
        });
    }

    pub fn clear_measure_cache(&mut self) {
        if let Some(m) = &self.measurer {
            m.clear();
        }
    }

    /// Records every measurement until `take_recording`, to replay a layout in a Rust test.
    pub fn start_recording(&mut self) {
        if let Some(m) = &self.measurer {
            m.start_recording();
        }
    }

    pub fn take_recording(&mut self) -> String {
        self.measurer
            .as_ref()
            .map(CachingMeasurer::take_recording)
            .unwrap_or_default()
    }

    /// Lays the chart out. 0, or a `ConfigError` code; never throws.
    pub fn build(&mut self, width: f32, height: f32, dpr: f32) -> u32 {
        self.list = (0, 0);
        self.legend_list = (0, 0);
        self.built = Built::default();
        let cfg = ChartConfig {
            width,
            height,
            dpr,
            x_time: self.options.time.then(|| TimeAxis {
                offsets: self.offset.clone().unwrap_or_else(|| Rc::new(Utc)),
                formatter: self.format_tick.clone(),
            }),
            ..self.options.cfg.clone()
        };
        let fallback = FixedWidth::default();
        let measurer: &dyn TextMeasurer = match &self.measurer {
            Some(m) => m,
            None => &fallback,
        };
        let meta = &self.options.series;
        let built = if meta.len() != self.series.len() {
            Err(ConfigError::OptionsBadValue)
        } else {
            match self.kind {
                // refused before any pyramid is built: they are most of the memory
                KIND_LINE => {
                    // the window applies to lines only; the options keep their own x_domain
                    let cfg = ChartConfig {
                        x_domain: self.view.or(cfg.x_domain),
                        ..cfg.clone()
                    };
                    validate_lines(&cfg, &line_series(&self.series, meta)).and_then(|()| {
                        self.series.iter_mut().for_each(Series::ensure_pyramid);
                        let lines = line_series(&self.series, meta);
                        let (s, b) = (&mut self.scratch, &mut self.builder);
                        let l = &mut self.legend_builder;
                        if self.series.iter().all(Series::x_valid) {
                            build_chart_prevalidated(&cfg, &lines, measurer, s, b, l)
                        } else {
                            // the checking path reports the right error
                            build_chart(&cfg, &lines, measurer, s, b, l)
                        }
                        .map(|layout| Built {
                            view: View::of(&layout.lines),
                            legend: layout.legend,
                            items: layout.items,
                        })
                    })
                }
                KIND_BAR => match (self.series.as_slice(), meta.as_slice()) {
                    ([series], [meta]) => {
                        let labels: Vec<&str> = self.labels.iter().map(String::as_str).collect();
                        let bars = Bars {
                            labels: &labels,
                            x: series.x(),
                            values: series.y(),
                        };
                        // the window applies to bars as to lines; the options keep their own x_domain
                        let cfg = ChartConfig {
                            line_rgba: meta.rgba.unwrap_or(PALETTE[0]),
                            x_domain: self.view.or(cfg.x_domain),
                            ..cfg
                        };
                        build_bar(&cfg, &bars, measurer, &mut self.builder).map(|layout| Built {
                            view: View::of_bar(&layout),
                            ..Built::default()
                        })
                    }
                    _ => Err(ConfigError::BarSeriesUnsupported),
                },
                _ => Err(ConfigError::OptionsBadValue),
            }
        };
        match built {
            Ok(built) => {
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

    /// Width left for the plot by the last built line chart, in CSS pixels; 0 when there is none.
    pub fn plot_width(&self) -> f32 {
        self.built.view.plot_width
    }

    /// The plot rectangle of the last built line chart in the plot canvas's own frame (a legend does
    /// not offset it), in CSS pixels; 0 when there is none.
    pub fn plot_left(&self) -> f32 {
        self.built.view.plot_left
    }

    pub fn plot_top(&self) -> f32 {
        self.built.view.plot_top
    }

    pub fn plot_height(&self) -> f32 {
        self.built.view.plot_height
    }

    /// The x domain the last line build used; 0 when there is none.
    pub fn used_x_min(&self) -> f64 {
        self.built.view.x_min
    }

    pub fn used_x_max(&self) -> f64 {
        self.built.view.x_max
    }

    /// How many y axes the last line build drew; 0 when there is none.
    pub fn y_axis_count(&self) -> u32 {
        self.built.view.y_axis_count()
    }

    /// The y domain of axis `axis` in the order of the options; 0.0 at or beyond `y_axis_count`.
    pub fn used_y_min(&self, axis: u32) -> f64 {
        self.built.view.y_min(axis)
    }

    pub fn used_y_max(&self, axis: u32) -> f64 {
        self.built.view.y_max(axis)
    }

    /// The legend of the last built chart: its width and height, the scrolling area's, then the
    /// content's. Empty when there is no legend.
    pub fn legend_box(&self) -> Vec<f32> {
        self.built.legend.map_or_else(Vec::new, |b| {
            vec![
                b.width,
                b.height,
                b.view_width,
                b.view_height,
                b.content_width,
                b.content_height,
            ]
        })
    }

    /// Start of the legend's display list, under the rules of `dl_ptr`.
    pub fn legend_ptr(&self) -> *const u8 {
        self.legend_list.0 as *const u8
    }

    pub fn legend_len(&self) -> u32 {
        self.legend_list.1 as u32
    }

    /// One name per series of the last built line chart, as its legend shows it uncut.
    pub fn legend_names(&self) -> Vec<String> {
        self.built.items.iter().map(|i| i.name.clone()).collect()
    }

    /// The unit of each item's y axis.
    pub fn legend_units(&self) -> Vec<String> {
        self.built.items.iter().map(|i| i.unit.clone()).collect()
    }

    /// Three words per item: colour (`0xRRGGBBAA`), axis index, 1 when visible.
    pub fn legend_meta(&self) -> Vec<u32> {
        self.built
            .items
            .iter()
            .flat_map(|i| [i.rgba, i.axis.into(), i.visible.into()])
            .collect()
    }

    /// Start of the display list; valid only until the next call on any chart.
    pub fn dl_ptr(&self) -> *const u8 {
        self.list.0 as *const u8
    }

    pub fn dl_len(&self) -> u32 {
        self.list.1 as u32
    }
}
