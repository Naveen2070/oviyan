//! `WasmChart`: marshalling only. State and rules live in the native modules.

use crate::measure::CachingMeasurer;
use crate::options::{self, Options, SeriesMeta};
use crate::series::{split_labels, Series};
use oviyan_core::dl::Builder;
use oviyan_core::layout::bar::{build_bar, Bars};
use oviyan_core::layout::line::{
    build_lines, build_lines_prevalidated, validate_lines, LineScratch,
};
use oviyan_core::layout::{ChartConfig, Series as LineSeries, SeriesKind, PALETTE};
use oviyan_core::text::{FixedWidth, TextMeasurer};
use oviyan_core::ConfigError;
use wasm_bindgen::prelude::*;

/// Bumped when this JavaScript-facing surface changes; the web package compares it at init.
const WASM_API_VERSION: u32 = 3;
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

/// One chart. Setters may be called in any order; `build` reads what is set at that moment.
#[wasm_bindgen]
pub struct WasmChart {
    kind: u32,
    options: Options,
    /// One per series, in the order of `options.series`.
    series: Vec<Series>,
    labels: Vec<String>,
    measurer: Option<JsMeasurer>,
    scratch: LineScratch,
    builder: Builder,
    /// Address and length of the last successful display list; zero after a failed build.
    list: (usize, usize),
    /// Width the last built line plot has, or would have had if only the height left no room; 0
    /// after a failure or for a bar chart.
    plot_width: f32,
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
            scratch: LineScratch::default(),
            builder: Builder::new(),
            list: (0, 0),
            plot_width: 0.0,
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
        self.plot_width = 0.0;
        let cfg = ChartConfig {
            width,
            height,
            dpr,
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
                    validate_lines(&cfg, &line_series(&self.series, meta)).and_then(|()| {
                        self.series.iter_mut().for_each(Series::ensure_pyramid);
                        let lines = line_series(&self.series, meta);
                        let (s, b) = (&mut self.scratch, &mut self.builder);
                        if self.series.iter().all(Series::x_valid) {
                            build_lines_prevalidated(&cfg, &lines, measurer, s, b)
                        } else {
                            // the checking path reports the right error
                            build_lines(&cfg, &lines, measurer, s, b)
                        }
                        .map(|layout| layout.plot.w)
                    })
                }
                KIND_BAR => match (self.series.as_slice(), meta.as_slice()) {
                    ([series], [meta]) => {
                        let labels: Vec<&str> = self.labels.iter().map(String::as_str).collect();
                        let bars = Bars {
                            labels: &labels,
                            values: series.y(),
                        };
                        let cfg = ChartConfig {
                            line_rgba: meta.rgba.unwrap_or(PALETTE[0]),
                            ..cfg
                        };
                        build_bar(&cfg, &bars, measurer, &mut self.builder).map(|_| 0.0)
                    }
                    _ => Err(ConfigError::BarSeriesUnsupported),
                },
                _ => Err(ConfigError::OptionsBadValue),
            }
        };
        match built {
            Ok(plot_width) => {
                self.plot_width = plot_width;
                let bytes = self.builder.finish().bytes;
                self.list = (bytes.as_ptr() as usize, bytes.len());
                0
            }
            Err(e) => e.code(),
        }
    }

    /// Width left for the plot by the last built line chart, in CSS pixels; 0 when there is none.
    pub fn plot_width(&self) -> f32 {
        self.plot_width
    }

    /// Start of the display list; valid only until the next call on any chart.
    pub fn dl_ptr(&self) -> *const u8 {
        self.list.0 as *const u8
    }

    pub fn dl_len(&self) -> u32 {
        self.list.1 as u32
    }
}
