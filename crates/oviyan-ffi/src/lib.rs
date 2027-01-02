//! C ABI and WASM bindings for oviyan-core.

pub use oviyan_core::DISPLAY_LIST_VERSION;

#[cfg(target_arch = "wasm32")]
mod chart;

mod engine;
mod host;
mod measure;
mod options;
mod series;
mod view;

#[cfg(not(target_arch = "wasm32"))]
pub mod capi;

#[cfg(target_os = "android")]
mod jni;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use crate::series::{Series, ignored_len};
    use oviyan_core::downsample;
    use wasm_bindgen::prelude::*;

    /// Series held in WASM memory so per-frame calls copy nothing in.
    /// Buffer-lifetime contract: the pointers from `out_ptr` and `breaks_ptr` are valid only until
    /// the next mutating call; JS must recreate its typed-array views over `memory.buffer` every
    /// frame. `new` and `append` take `min(x.len(), y.len())` points (extra values on the longer
    /// side are ignored) so x and y never misalign.
    #[wasm_bindgen]
    pub struct WasmSeries {
        series: Series,
        /// Total values dropped because x and y had different lengths (saturating).
        ignored: u32,
        out: Vec<f32>,
        breaks: Vec<u32>,
    }

    fn window(
        x0: f64,
        x1: f64,
        width_px: u32,
        height_px: f32,
        y_min: f32,
        y_max: f32,
    ) -> downsample::Window {
        downsample::Window {
            x0,
            x1,
            width_px: width_px as usize,
            height_px,
            y_min,
            y_max,
            ox: 0.0,
            oy: 0.0,
        }
    }

    #[wasm_bindgen]
    impl WasmSeries {
        #[wasm_bindgen(constructor)]
        pub fn new(x: &[f64], y: &[f32]) -> WasmSeries {
            let mut s = WasmSeries {
                series: Series::default(),
                ignored: 0,
                out: Vec::new(),
                breaks: Vec::new(),
            };
            s.append(x, y);
            s
        }

        /// Linear min/max scan. Returns the number of (px, py) points written to the output buffer.
        pub fn minmax(
            &mut self,
            x0: f64,
            x1: f64,
            width_px: u32,
            height_px: f32,
            y_min: f32,
            y_max: f32,
        ) -> u32 {
            let w = window(x0, x1, width_px, height_px, y_min, y_max);
            downsample::scan(
                self.series.x(),
                self.series.y(),
                &w,
                downsample::LineMode::MinMax,
                &mut self.out,
                &mut self.breaks,
            ) as u32
        }

        /// Pyramid query (min/max, or M4 when `m4`), pyramid built on first call (~8 B/point).
        #[allow(clippy::too_many_arguments)] // flat JS-facing signature
        pub fn m4_pyramid(
            &mut self,
            m4: bool,
            x0: f64,
            x1: f64,
            width_px: u32,
            height_px: f32,
            y_min: f32,
            y_max: f32,
        ) -> u32 {
            let w = window(x0, x1, width_px, height_px, y_min, y_max);
            let mode = if m4 {
                downsample::LineMode::M4
            } else {
                downsample::LineMode::MinMax
            };
            self.series.ensure_pyramid();
            let Some(pyr) = self.series.pyramid() else {
                return 0;
            };
            downsample::query(
                pyr,
                self.series.x(),
                self.series.y(),
                &w,
                mode,
                &mut self.out,
                &mut self.breaks,
            ) as u32
        }

        /// Number of gap breaks from the last call.
        pub fn breaks_len(&self) -> u32 {
            self.breaks.len() as u32
        }

        /// Gap breaks (u32 point indices) from the last call; same lifetime as `out_ptr`.
        pub fn breaks_ptr(&self) -> *const u32 {
            self.breaks.as_ptr()
        }

        /// True while every x is finite and non-decreasing (tracked in O(appended) per call), so
        /// layout can skip its O(n) x check. Once false it stays false for this series.
        pub fn x_valid(&self) -> bool {
            self.series.x_valid()
        }

        /// Total values ignored so far because an `x` and `y` pair had different lengths (0 when
        /// every call was balanced). JS should treat a non-zero value as a caller bug.
        pub fn ignored(&self) -> u32 {
            self.ignored
        }

        /// Appends points (streaming); keeps the pyramid in sync incrementally if it exists.
        pub fn append(&mut self, x: &[f64], y: &[f32]) {
            let dropped = ignored_len(x, y).try_into().unwrap_or(u32::MAX);
            self.ignored = self.ignored.saturating_add(dropped);
            self.series.append(x, y);
        }

        pub fn out_ptr(&self) -> *const f32 {
            self.out.as_ptr()
        }
    }
}
