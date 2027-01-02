//! The pointer over the chart: its hits and the overlay drawn for them.

use super::ptr::{copy_out, list};
use super::{call, with};

/// The hover overlay list of the last `oviyan_hit_test`, under the rules of
/// `oviyan_display_list`.
///
/// # Safety
/// `len` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_overlay(handle: u64, len: *mut usize) -> *const u8 {
    let found = with(handle, |c| c.engine.overlay_list).unwrap_or_default();
    unsafe { list(found, len) }
}

/// A hover query at `(px, py)` in CSS px of the chart; `mode` 0 is grouped, 1 solo. Read the
/// answer with `oviyan_overlay`, `oviyan_hits` and `oviyan_nearest`.
#[unsafe(no_mangle)]
pub extern "C" fn oviyan_hit_test(handle: u64, px: f32, py: f32, mode: u8) -> u32 {
    call(handle, |c| {
        c.engine.hit_test(px, py, mode);
        0
    })
}

/// Ten values per hit: series, index, x, y, px, py, then open, high, low and rows (see
/// `docs/web-api.md`). Copies what fits and returns how many values there are.
///
/// # Safety
/// A non-null `out` has room for `cap` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_hits(handle: u64, out: *mut f64, cap: usize) -> usize {
    with(handle, |c| unsafe {
        copy_out(&c.engine.hits_flat(), out, cap)
    })
    .unwrap_or(0)
}

/// Which of the hits is nearest; -1 for none.
#[unsafe(no_mangle)]
pub extern "C" fn oviyan_nearest(handle: u64) -> i32 {
    with(handle, |c| c.engine.nearest()).unwrap_or(-1)
}
