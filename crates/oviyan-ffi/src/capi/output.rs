//! What a build leaves to draw: the display list and the legend.

use super::ptr::{copy_out, list};
use super::with;

/// The last build's display list, or null with length 0. It is valid until the next call that
/// changes or destroys the chart.
///
/// # Safety
/// `len` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_display_list(handle: u64, len: *mut usize) -> *const u8 {
    let found = with(handle, |c| c.engine.list).unwrap_or_default();
    unsafe { list(found, len) }
}

/// The legend's display list, under the rules of `oviyan_display_list`.
///
/// # Safety
/// `len` is null or writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_legend_list(handle: u64, len: *mut usize) -> *const u8 {
    let found = with(handle, |c| c.engine.legend_list).unwrap_or_default();
    unsafe { list(found, len) }
}

/// The legend's width and height, the scrolling area's and the content's, then `x, y, width,
/// height` per item. Copies what fits and returns how many values there are; 0 without a legend.
///
/// # Safety
/// A non-null `out` has room for `cap` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_legend_box(handle: u64, out: *mut f32, cap: usize) -> usize {
    with(handle, |c| unsafe {
        copy_out(&c.engine.legend_box(), out, cap)
    })
    .unwrap_or(0)
}

/// Four words per item: colour (`0xRRGGBBAA`), axis, 1 when visible, kind (0 line, 1 bar, 2 area,
/// 3 scatter, 4 candlestick, 5 heatmap, 6 pie). Copies and returns as `oviyan_legend_box`.
///
/// # Safety
/// A non-null `out` has room for `cap` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_legend_meta(handle: u64, out: *mut u32, cap: usize) -> usize {
    with(handle, |c| unsafe {
        copy_out(&c.engine.legend_meta(), out, cap)
    })
    .unwrap_or(0)
}

/// The name of legend item `index` as UTF-8: copies what fits into `out` and returns its length, 0
/// for no such item.
///
/// # Safety
/// A non-null `out` has room for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_legend_name(
    handle: u64,
    index: u32,
    out: *mut u8,
    cap: usize,
) -> usize {
    with(handle, |c| {
        let item = c.engine.built.items.get(index as usize)?;
        Some(unsafe { copy_out(item.name.as_bytes(), out, cap) })
    })
    .flatten()
    .unwrap_or(0)
}

/// The y axis unit of legend item `index` as UTF-8: copies what fits into `out` and returns its length, 0
/// for no such item.
///
/// # Safety
/// A non-null `out` has room for `cap` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_legend_unit(
    handle: u64,
    index: u32,
    out: *mut u8,
    cap: usize,
) -> usize {
    with(handle, |c| {
        let item = c.engine.built.items.get(index as usize)?;
        Some(unsafe { copy_out(item.unit.as_bytes(), out, cap) })
    })
    .flatten()
    .unwrap_or(0)
}
