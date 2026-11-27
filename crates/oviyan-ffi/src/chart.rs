//! `WasmChart`: marshalling only. State and rules live in the native modules.

use crate::measure::CachingMeasurer;
use crate::options;
use crate::series::{split_labels, Series};
use oviyan_core::dl::Builder;
use oviyan_core::layout::bar::{build_bar, Bars};
use oviyan_core::layout::line::{build_line, build_line_prevalidated, LineScratch};
use oviyan_core::layout::ChartConfig;
use oviyan_core::text::{FixedWidth, TextMeasurer};
use oviyan_core::ConfigError;
use wasm_bindgen::prelude::*;

/// Bumped when this JavaScript-facing surface changes; the web package compares it at init.
const WASM_API_VERSION: u32 = 1;
const KIND_LINE: u32 = 0;
const KIND_BAR: u32 = 1;

type JsMeasurer = CachingMeasurer<Box<dyn FnMut(&str, f32) -> f32>>;

#[wasm_bindgen]
pub fn version() -> u32 {
    WASM_API_VERSION
}

/// One chart. Setters may be called in any order; `build` reads what is set at that moment.
#[wasm_bindgen]
pub struct WasmChart {
    kind: u32,
    cfg: ChartConfig,
    series: Series,
    labels: Vec<String>,
    measurer: Option<JsMeasurer>,
    scratch: LineScratch,
    builder: Builder,
    /// Address and length of the last successful display list; zero after a failed build.
    list: (usize, usize),
}

#[wasm_bindgen]
impl WasmChart {
    /// `kind`: 0 line, 1 bar. Any other value makes `build` fail.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: u32) -> WasmChart {
        WasmChart {
            kind,
            cfg: ChartConfig::default(),
            series: Series::default(),
            labels: Vec::new(),
            measurer: None,
            scratch: LineScratch::default(),
            builder: Builder::new(),
            list: (0, 0),
        }
    }

    /// Replaces all options (an absent one returns to its default). 0, or a `ConfigError` code.
    pub fn set_options(&mut self, blob: &[u8]) -> u32 {
        let mut cfg = ChartConfig::default();
        match options::decode(blob, &mut cfg) {
            Ok(()) => {
                self.cfg = cfg;
                0
            }
            Err(e) => e.code(),
        }
    }

    pub fn set_x(&mut self, x: &[f64]) {
        self.series.set_x(x);
    }

    pub fn set_y(&mut self, y: &[f32]) {
        self.series.set_y(y);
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
        let cfg = ChartConfig {
            width,
            height,
            dpr,
            ..self.cfg.clone()
        };
        let fallback = FixedWidth::default();
        let measurer: &dyn TextMeasurer = match &self.measurer {
            Some(m) => m,
            None => &fallback,
        };
        let built = match self.kind {
            KIND_LINE => {
                self.series.ensure_pyramid();
                let (x, y, pyr) = (self.series.x(), self.series.y(), self.series.pyramid());
                let (s, b) = (&mut self.scratch, &mut self.builder);
                if self.series.x_valid() {
                    build_line_prevalidated(&cfg, x, y, pyr, measurer, s, b).map(drop)
                } else {
                    // the checking path reports the right error
                    build_line(&cfg, x, y, pyr, measurer, s, b).map(drop)
                }
            }
            KIND_BAR => {
                let labels: Vec<&str> = self.labels.iter().map(String::as_str).collect();
                let bars = Bars {
                    labels: &labels,
                    values: self.series.y(),
                };
                build_bar(&cfg, &bars, measurer, &mut self.builder).map(drop)
            }
            _ => Err(ConfigError::OptionsBadValue),
        };
        match built {
            Ok(()) => {
                let bytes = self.builder.finish().bytes;
                self.list = (bytes.as_ptr() as usize, bytes.len());
                0
            }
            Err(e) => e.code(),
        }
    }

    /// Start of the display list; valid only until the next call on any chart.
    pub fn dl_ptr(&self) -> *const u8 {
        self.list.0 as *const u8
    }

    pub fn dl_len(&self) -> u32 {
        self.list.1 as u32
    }
}
