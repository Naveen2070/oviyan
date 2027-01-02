//! The options, series and names that go into a chart.

use super::ptr::{names, slice};
use super::{BAD_ARGUMENT, call};
use oviyan_core::limits::{MAX_SERIES, MAX_TEXT_BYTES, MAX_TOTAL_POINTS};

/// # Safety
/// `ptr` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_options(handle: u64, ptr: *const u8, len: usize) -> u32 {
    let Some(blob) = (unsafe { slice(ptr, len, MAX_TEXT_BYTES) }) else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| c.engine.set_options(blob))
}

/// Copies one series of `len` points. A null `x` is for a chart with categories, a heatmap or a
/// pie, which supply their own.
///
/// # Safety
/// `y` points to `len` values, and so does a non-null `x`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_add_series(
    handle: u64,
    x: *const f64,
    y: *const f32,
    len: usize,
) -> u32 {
    let x_len = if x.is_null() { 0 } else { len };
    let data = unsafe {
        (
            slice(x, x_len, MAX_TOTAL_POINTS),
            slice(y, len, MAX_TOTAL_POINTS),
        )
    };
    let (Some(x), Some(y)) = data else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| {
        if c.engine.series.len() >= MAX_SERIES {
            return BAD_ARGUMENT;
        }
        c.engine.add_series(x.to_vec(), y.to_vec());
        0
    })
}

/// Like `oviyan_add_series` for x at `x0 + i * dx` (`dx > 0`): no x array is kept.
///
/// # Safety
/// `y` points to `len` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_add_series_regular(
    handle: u64,
    x0: f64,
    dx: f64,
    y: *const f32,
    len: usize,
) -> u32 {
    let Some(y) = (unsafe { slice(y, len, MAX_TOTAL_POINTS) }) else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| {
        if c.engine.series.len() >= MAX_SERIES {
            return BAD_ARGUMENT;
        }
        c.engine.add_series_regular(x0, dx, y.to_vec());
        0
    })
}

/// Makes the last added series a candlestick, its y the close.
///
/// # Safety
/// `open`, `high` and `low` each point to `len` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_candles(
    handle: u64,
    open: *const f32,
    high: *const f32,
    low: *const f32,
    len: usize,
) -> u32 {
    let data = unsafe {
        (
            slice(open, len, MAX_TOTAL_POINTS),
            slice(high, len, MAX_TOTAL_POINTS),
            slice(low, len, MAX_TOTAL_POINTS),
        )
    };
    let (Some(open), Some(high), Some(low)) = data else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| {
        c.engine
            .set_candles(open.to_vec(), high.to_vec(), low.to_vec())
    })
}

/// Makes the last added series a heatmap, its y the grid row by row, `columns` wide. `x0, dx` and
/// `y0, dy` are the centre of the first column and row and the step to the next; a NaN `min` or
/// `max` is the data's.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn oviyan_set_heatmap(
    handle: u64,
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
    call(handle, |c| {
        c.engine.set_heatmap(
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
    })
}

/// The hole of the pie series added last, as a fraction of its radius.
#[unsafe(no_mangle)]
pub extern "C" fn oviyan_set_pie(handle: u64, inner: f32) -> u32 {
    call(handle, |c| c.engine.set_pie(inner))
}

#[unsafe(no_mangle)]
pub extern "C" fn oviyan_clear_series(handle: u64) -> u32 {
    call(handle, |c| {
        c.engine.clear_series();
        0
    })
}

/// The category or slice names, joined, with `count` byte offsets marking where each starts and ends.
///
/// # Safety
/// `text` points to `len` bytes and `offsets` to `count` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_labels(
    handle: u64,
    text: *const u8,
    len: usize,
    offsets: *const u32,
    count: usize,
) -> u32 {
    let Some((text, offsets)) = (unsafe { names(text, len, offsets, count) }) else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| c.engine.set_labels(text, offsets))
}

/// The names of a heatmap's rows, as for `oviyan_set_labels`.
///
/// # Safety
/// `text` points to `len` bytes and `offsets` to `count` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_row_labels(
    handle: u64,
    text: *const u8,
    len: usize,
    offsets: *const u32,
    count: usize,
) -> u32 {
    let Some((text, offsets)) = (unsafe { names(text, len, offsets, count) }) else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| c.engine.set_row_labels(text, offsets))
}

/// The names of the pie slices not drawn, as for `oviyan_set_labels`.
///
/// # Safety
/// `text` points to `len` bytes and `offsets` to `count` values.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_hidden_slices(
    handle: u64,
    text: *const u8,
    len: usize,
    offsets: *const u32,
    count: usize,
) -> u32 {
    let Some((text, offsets)) = (unsafe { names(text, len, offsets, count) }) else {
        return BAD_ARGUMENT;
    };
    call(handle, |c| c.engine.set_hidden_slices(text, offsets))
}
