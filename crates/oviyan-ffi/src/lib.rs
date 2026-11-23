//! C ABI and WASM bindings for oviyan-core.

pub use oviyan_core::DISPLAY_LIST_VERSION;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use oviyan_core::downsample;
    use wasm_bindgen::prelude::*;

    /// Series held in WASM memory so per-frame calls copy nothing in.
    /// Buffer-lifetime contract: the pointer from `out_ptr` is valid only until the next mutating call;
    /// JS must recreate its Float32Array view over `memory.buffer` every frame.
    #[wasm_bindgen]
    pub struct WasmSeries {
        x: Vec<f64>,
        y: Vec<f32>,
        out: Vec<f32>,
        breaks: Vec<u32>,
        pyr: Option<downsample::Pyramid>,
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
            WasmSeries {
                x: x.to_vec(),
                y: y.to_vec(),
                out: Vec::new(),
                breaks: Vec::new(),
                pyr: None,
            }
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
                &self.x,
                &self.y,
                &w,
                downsample::LineMode::MinMax,
                &mut self.out,
                &mut self.breaks,
            ) as u32
        }

        /// Pyramid query (min/max, or M4 when `m4`), pyramid built on first call (~8 B/point).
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
            let y = &self.y;
            let pyr = self.pyr.get_or_insert_with(|| downsample::Pyramid::new(y));
            downsample::query(
                pyr,
                &self.x,
                &self.y,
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

        /// Appends points (streaming); keeps the pyramid in sync incrementally if it exists.
        pub fn append(&mut self, x: &[f64], y: &[f32]) {
            self.x.extend_from_slice(x);
            self.y.extend_from_slice(y);
            if let Some(p) = &mut self.pyr {
                p.extend(&self.y);
            }
        }

        pub fn out_ptr(&self) -> *const f32 {
            self.out.as_ptr()
        }
    }
}
