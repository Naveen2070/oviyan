//! C ABI and WASM bindings for oviyan-core.

pub use oviyan_core::DISPLAY_LIST_VERSION;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use oviyan_core::downsample;
    use wasm_bindgen::prelude::*;

    /// Series held in WASM memory so per-frame calls copy nothing in.
    /// Buffer-lifetime contract: the pointer from `out_ptr` is valid only until the next `minmax` call;
    /// JS must recreate its Float32Array view over `memory.buffer` every frame.
    #[wasm_bindgen]
    pub struct WasmSeries {
        x: Vec<f64>,
        y: Vec<f32>,
        out: Vec<f32>,
        pyr: Option<downsample::Pyramid>,
    }

    #[wasm_bindgen]
    impl WasmSeries {
        #[wasm_bindgen(constructor)]
        pub fn new(x: &[f64], y: &[f32]) -> WasmSeries {
            WasmSeries {
                x: x.to_vec(),
                y: y.to_vec(),
                out: Vec::new(),
                pyr: None,
            }
        }

        /// Returns the number of (px, py) points written to the output buffer.
        pub fn minmax(
            &mut self,
            x0: f64,
            x1: f64,
            width_px: u32,
            height_px: f32,
            y_min: f32,
            y_max: f32,
        ) -> u32 {
            let need = width_px as usize * 4;
            if self.out.len() < need {
                self.out.resize(need, 0.0);
            }
            downsample::minmax(
                &self.x,
                &self.y,
                x0,
                x1,
                width_px as usize,
                height_px,
                y_min,
                y_max,
                &mut self.out,
            ) as u32
        }

        /// M4 (first/min/max/last per column) via the pyramid, built on first call (~8 B/point).
        /// Output holds up to 4 points per column.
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
            let need = width_px as usize * 8;
            if self.out.len() < need {
                self.out.resize(need, 0.0);
            }
            let pyr = self
                .pyr
                .get_or_insert_with(|| downsample::Pyramid::new(&self.y));
            downsample::m4_pyramid(
                m4,
                pyr,
                &self.x,
                &self.y,
                x0,
                x1,
                width_px as usize,
                height_px,
                y_min,
                y_max,
                &mut self.out,
            ) as u32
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
