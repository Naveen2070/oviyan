//! C ABI and WASM bindings for oviyan-core.

pub use oviyan_core::DISPLAY_LIST_VERSION;

/// Points taken from an `x`/`y` pair: the shorter length, so x and y never misalign (extra
/// values on the longer side are ignored).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn aligned_len(x: &[f64], y: &[f32]) -> usize {
    x.len().min(y.len())
}

/// Values left unpaired (and so ignored) when `x` and `y` differ in length.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn ignored_len(x: &[f64], y: &[f32]) -> usize {
    x.len().abs_diff(y.len())
}

/// Whether x stays finite and non-decreasing after appending `new` to a series whose x so far was
/// `valid` and ended at `last`. O(new.len()), so validity is kept incrementally, never rescanned.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn x_valid_after_append(valid: bool, last: Option<f64>, new: &[f64]) -> bool {
    let joins = match (last, new.first()) {
        (Some(l), Some(&f)) => l <= f,
        _ => true,
    };
    valid && joins && oviyan_core::layout::line::validate_x(new).is_ok()
}

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::{aligned_len, ignored_len, x_valid_after_append};
    use oviyan_core::downsample;
    use wasm_bindgen::prelude::*;

    /// Series held in WASM memory so per-frame calls copy nothing in.
    /// Buffer-lifetime contract: the pointers from `out_ptr` and `breaks_ptr` are valid only until
    /// the next mutating call; JS must recreate its typed-array views over `memory.buffer` every
    /// frame. `new` and `append` take `min(x.len(), y.len())` points (extra values on the longer
    /// side are ignored) so x and y never misalign.
    #[wasm_bindgen]
    pub struct WasmSeries {
        x: Vec<f64>,
        /// x is finite and non-decreasing; kept incrementally by `new`/`append`.
        x_ok: bool,
        /// Total values dropped because x and y had different lengths (saturating).
        ignored: u32,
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
            let n = aligned_len(x, y);
            WasmSeries {
                x: x[..n].to_vec(),
                x_ok: x_valid_after_append(true, None, &x[..n]),
                ignored: ignored_len(x, y).try_into().unwrap_or(u32::MAX),
                y: y[..n].to_vec(),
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

        /// Gap breaks (u32 point indices) from the last call; same lifetime as `out_ptr`.
        pub fn breaks_ptr(&self) -> *const u32 {
            self.breaks.as_ptr()
        }

        /// True while every x is finite and non-decreasing (tracked in O(appended) per call), so
        /// layout can skip its O(n) x check. Once false it stays false for this series.
        pub fn x_valid(&self) -> bool {
            self.x_ok
        }

        /// Total values ignored so far because an `x` and `y` pair had different lengths (0 when
        /// every call was balanced). JS should treat a non-zero value as a caller bug.
        pub fn ignored(&self) -> u32 {
            self.ignored
        }

        /// Appends points (streaming); keeps the pyramid in sync incrementally if it exists.
        pub fn append(&mut self, x: &[f64], y: &[f32]) {
            let n = aligned_len(x, y);
            let dropped = ignored_len(x, y).try_into().unwrap_or(u32::MAX);
            self.ignored = self.ignored.saturating_add(dropped);
            let (x, y) = (&x[..n], &y[..n]);
            self.x_ok = x_valid_after_append(self.x_ok, self.x.last().copied(), x);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignored_len_counts_the_unpaired_values() {
        assert_eq!(ignored_len(&[0.0; 3], &[0.0; 5]), 2);
        assert_eq!(ignored_len(&[0.0; 4], &[0.0; 2]), 2);
        assert_eq!(ignored_len(&[0.0; 3], &[0.0; 3]), 0);
    }

    #[test]
    fn x_validity_is_tracked_across_appends() {
        assert!(x_valid_after_append(true, None, &[]));
        assert!(x_valid_after_append(true, None, &[0.0, 0.0, 1.0]));
        assert!(!x_valid_after_append(true, None, &[1.0, 0.0]));
        assert!(!x_valid_after_append(true, None, &[0.0, f64::NAN]));
        assert!(x_valid_after_append(true, Some(1.0), &[1.0, 2.0]));
        assert!(!x_valid_after_append(true, Some(3.0), &[2.0]));
        assert!(!x_valid_after_append(true, Some(3.0), &[f64::INFINITY]));
        assert!(x_valid_after_append(true, Some(3.0), &[]));
        // once broken, stays broken
        assert!(!x_valid_after_append(false, Some(0.0), &[1.0]));
    }

    #[test]
    fn aligned_len_is_the_shorter_side() {
        assert_eq!(aligned_len(&[0.0; 3], &[0.0; 5]), 3);
        assert_eq!(aligned_len(&[0.0; 4], &[0.0; 2]), 2);
    }
}
