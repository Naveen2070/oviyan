//! `WasmChart`: marshalling only. State and rules live in the native modules (`engine`).

use crate::engine::{Engine, WASM_API_VERSION};
use crate::host::{HostFormatter, HostOffset};
use crate::measure::CachingMeasurer;
use oviyan_core::text::{FixedWidth, TextMeasurer};
use oviyan_core::timefmt::{OffsetSource, TickFormatter};
use std::rc::Rc;
use wasm_bindgen::prelude::*;

type JsMeasurer = CachingMeasurer<Box<dyn FnMut(&str, f32) -> f32>>;

#[wasm_bindgen]
pub fn version() -> u32 {
    WASM_API_VERSION
}

/// One chart: any mix of line and bar series. Setters may be called in any order; `build` reads
/// what is set at that moment.
#[wasm_bindgen]
pub struct WasmChart {
    engine: Engine,
    measurer: Option<JsMeasurer>,
}

#[wasm_bindgen]
impl WasmChart {
    #[wasm_bindgen(constructor)]
    pub fn new() -> WasmChart {
        WasmChart {
            engine: Engine::default(),
            measurer: None,
        }
    }

    /// Replaces all options (an absent one returns to its default). 0, or a `ConfigError` code.
    pub fn set_options(&mut self, blob: &[u8]) -> u32 {
        self.engine.set_options(blob)
    }

    /// Lays the chart out in x window `min` to `max` until `clear_viewport`. The web layer sends
    /// finite, ordered values; anything else makes `build` fail with `InvalidDomain`. The series
    /// data and their pyramids are not touched.
    pub fn set_viewport(&mut self, min: f64, max: f64) {
        self.engine.invalidate();
        self.engine.view = Some((min, max));
    }

    pub fn clear_viewport(&mut self) {
        self.engine.invalidate();
        self.engine.view = None;
    }

    /// Hides series `i` for every set bit `i` until the next call. Series data and pyramids are
    /// not touched; the next `build` lays the chart out without them.
    pub fn set_hidden(&mut self, mask: u32) {
        self.engine.set_hidden(mask);
    }

    pub fn clear_series(&mut self) {
        self.engine.clear_series();
    }

    /// Adds one series' data; call once per series record of the options, in the same order. On a
    /// chart with categories send an empty `x`: the chart supplies the index.
    pub fn add_series(&mut self, x: Vec<f64>, y: Vec<f32>) {
        self.engine.add_series(x, y);
    }

    /// Like `add_series` for evenly spaced x (`x0 + i * dx`, `dx > 0`): no x array is sent or kept.
    pub fn add_series_regular(&mut self, x0: f64, dx: f64, y: Vec<f32>) {
        self.engine.add_series_regular(x0, dx, y);
    }

    /// Makes the last added series a candlestick, its y the close. 0, or 9 when the lengths differ
    /// or there is no series.
    pub fn set_candles(&mut self, open: Vec<f32>, high: Vec<f32>, low: Vec<f32>) -> u32 {
        self.engine.set_candles(open, high, low)
    }

    /// Makes the last added series a heatmap, its y the grid row by row, `columns` wide. `x0, dx`
    /// and `y0, dy` are the centre of the first column and row and the step to the next; a NaN
    /// `min` or `max` is the data's. 0, 9 when `columns` does not divide the values, or 13 without
    /// a heatmap series.
    #[allow(clippy::too_many_arguments)]
    pub fn set_heatmap(
        &mut self,
        columns: u32,
        x0: f64,
        dx: f64,
        y0: f64,
        dy: f64,
        diverging: bool,
        min: f32,
        max: f32,
        center: f32,
    ) -> u32 {
        self.engine.set_heatmap(
            columns as usize,
            x0,
            dx,
            y0,
            dy,
            diverging,
            min,
            max,
            center,
        )
    }

    /// The hole of the pie series added last, as a fraction of its radius (0 to 0.9, checked by
    /// `build`). 0, or a `ConfigError` code without a pie series. Its slice names are sent with
    /// `set_labels`.
    pub fn set_pie(&mut self, inner: f32) -> u32 {
        self.engine.set_pie(inner)
    }

    /// The names of the pie slices not drawn, as for `set_labels`; kept until the next call.
    pub fn set_hidden_slices(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        self.engine.set_hidden_slices(joined, offsets)
    }

    /// The names of a heatmap's rows, as for `set_labels`; an empty list for numbered rows.
    /// Columns are named with `set_labels`.
    pub fn set_row_labels(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        self.engine.set_row_labels(joined, offsets)
    }

    /// Categories as one string plus n+1 UTF-8 byte offsets. 0, or 13 for bad offsets.
    pub fn set_labels(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        self.engine.set_labels(joined, offsets)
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
        self.engine.offset = f.map(|f| {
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
        self.engine.format_tick = f.map(|f| {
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
        let fallback = FixedWidth::default();
        let measurer: &dyn TextMeasurer = match &self.measurer {
            Some(m) => m,
            None => &fallback,
        };
        self.engine.build(width, height, dpr, measurer)
    }

    /// Width left for the plot by the last build, in CSS pixels; 0 when there is none.
    pub fn plot_width(&self) -> f32 {
        self.engine.built.view.plot_width
    }

    /// The plot rectangle of the last build in the plot canvas's own frame (a legend does not
    /// offset it), in CSS pixels; 0 when there is none.
    pub fn plot_left(&self) -> f32 {
        self.engine.built.view.plot_left
    }

    pub fn plot_top(&self) -> f32 {
        self.engine.built.view.plot_top
    }

    pub fn plot_height(&self) -> f32 {
        self.engine.built.view.plot_height
    }

    /// The x domain the last build used; 0 when there is none.
    pub fn used_x_min(&self) -> f64 {
        self.engine.built.view.x_min
    }

    pub fn used_x_max(&self) -> f64 {
        self.engine.built.view.x_max
    }

    /// How many y axes the last build drew; 0 when there is none.
    pub fn y_axis_count(&self) -> u32 {
        self.engine.built.view.y_axis_count()
    }

    /// The y domain of axis `axis` in the order of the options; 0.0 at or beyond `y_axis_count`.
    pub fn used_y_min(&self, axis: u32) -> f64 {
        self.engine.built.view.y_min(axis)
    }

    pub fn used_y_max(&self, axis: u32) -> f64 {
        self.engine.built.view.y_max(axis)
    }

    /// The legend of the last built chart: its width and height, the scrolling area's, then the
    /// content's, followed by four numbers per item (its cell). Empty when there is no legend.
    pub fn legend_box(&self) -> Vec<f32> {
        self.engine.legend_box()
    }

    /// Start of the legend's display list, under the rules of `dl_ptr`.
    pub fn legend_ptr(&self) -> *const u8 {
        self.engine.legend_list.0 as *const u8
    }

    pub fn legend_len(&self) -> u32 {
        self.engine.legend_list.1 as u32
    }

    /// One name per series of the last build, as its legend shows it uncut.
    pub fn legend_names(&self) -> Vec<String> {
        self.engine
            .built
            .items
            .iter()
            .map(|i| i.name.clone())
            .collect()
    }

    /// The unit of each item's y axis.
    pub fn legend_units(&self) -> Vec<String> {
        self.engine
            .built
            .items
            .iter()
            .map(|i| i.unit.clone())
            .collect()
    }

    /// Four words per item: colour (`0xRRGGBBAA`), axis index, 1 when visible, kind (0 line,
    /// 1 bar, 2 area, 3 scatter, 4 candlestick, 5 heatmap, 6 pie).
    pub fn legend_meta(&self) -> Vec<u32> {
        self.engine.legend_meta()
    }

    /// Runs a hover query at `(px, py)` (CSS px in the chart canvas; `mode` 0 grouped, 1 solo) and
    /// builds the overlay list; read it with `hover_ptr` and `hover_len`, the hits with `hits` and
    /// `nearest`. They stay valid until the next `hit_test`, `build` or `set_*` call.
    pub fn hit_test(&mut self, px: f32, py: f32, mode: u8) {
        self.engine.hit_test(px, py, mode);
    }

    /// Start of the overlay list of the last `hit_test`, under the rules of `dl_ptr`; the length
    /// is 0 when there are no hits.
    pub fn hover_ptr(&self) -> *const u8 {
        self.engine.overlay_list.0 as *const u8
    }

    pub fn hover_len(&self) -> u32 {
        self.engine.overlay_list.1 as u32
    }

    /// Ten values per hit: series, index, x, y, px, py, open, high, low, rows (the last four are
    /// NaN unless the hit is a candle).
    pub fn hits(&self) -> Vec<f64> {
        self.engine.hits_flat()
    }

    /// Position in `hits` of the nearest hit; -1 for none.
    pub fn nearest(&self) -> i32 {
        self.engine.nearest()
    }

    /// Start of the display list; valid only until the next call on any chart.
    pub fn dl_ptr(&self) -> *const u8 {
        self.engine.list.0 as *const u8
    }

    pub fn dl_len(&self) -> u32 {
        self.engine.list.1 as u32
    }
}

impl Default for WasmChart {
    fn default() -> Self {
        Self::new()
    }
}
