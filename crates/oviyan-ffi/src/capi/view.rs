//! What part of the data is shown, and where the last build drew it.

use super::{BAD_ARGUMENT, call};
use oviyan_core::limits::MAX_Y_AXES;

/// The plot and domains of the last build; all zero after a failed one.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct OviyanView {
    pub plot_left: f32,
    pub plot_top: f32,
    pub plot_width: f32,
    pub plot_height: f32,
    pub x_min: f64,
    pub x_max: f64,
    pub y_axis_count: u32,
    pub y_min: [f64; MAX_Y_AXES],
    pub y_max: [f64; MAX_Y_AXES],
}

/// Lays the chart out in x window `min` to `max` until `oviyan_clear_viewport`.
#[unsafe(no_mangle)]
pub extern "C" fn oviyan_set_viewport(handle: u64, min: f64, max: f64) -> u32 {
    call(handle, |c| {
        c.engine.invalidate();
        c.engine.view = Some((min, max));
        0
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn oviyan_clear_viewport(handle: u64) -> u32 {
    call(handle, |c| {
        c.engine.invalidate();
        c.engine.view = None;
        0
    })
}

/// Hides series `i` for every set bit `i`.
#[unsafe(no_mangle)]
pub extern "C" fn oviyan_set_hidden(handle: u64, mask: u32) -> u32 {
    call(handle, |c| {
        c.engine.set_hidden(mask);
        0
    })
}

/// # Safety
/// `out` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_view(handle: u64, out: *mut OviyanView) -> u32 {
    if out.is_null() || !out.is_aligned() {
        return BAD_ARGUMENT;
    }
    call(handle, |c| {
        let from = &c.engine.built.view;
        let mut view = OviyanView {
            plot_left: from.plot_left,
            plot_top: from.plot_top,
            plot_width: from.plot_width,
            plot_height: from.plot_height,
            x_min: from.x_min,
            x_max: from.x_max,
            y_axis_count: from.y_axis_count().min(MAX_Y_AXES as u32),
            ..OviyanView::default()
        };
        for (axis, (min, max)) in (0..).zip(view.y_min.iter_mut().zip(&mut view.y_max)) {
            (*min, *max) = (from.y_min(axis), from.y_max(axis));
        }
        unsafe { out.write(view) };
        0
    })
}
