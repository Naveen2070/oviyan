//! What the host does for the chart: measuring text, its time zone and its tick labels.

use super::{BAD_HANDLE, call, with};
use crate::host::{HostFormatter, HostOffset};
use crate::measure::CachingMeasurer;
use oviyan_core::limits::MAX_TICK_LABEL_BYTES;
use oviyan_core::timefmt::{OffsetSource, TickFormatter};
use std::ffi::c_void;
use std::rc::Rc;

/// The width in CSS px of `len` bytes of UTF-8 at `font_size`. It must not call back into this
/// library.
pub type MeasureFn =
    unsafe extern "C" fn(user: *mut c_void, text: *const u8, len: usize, font_size: f32) -> f32;

/// Milliseconds to add to UTC for local time at `utc_ms`. It must not call back into this library.
pub type OffsetFn = unsafe extern "C" fn(user: *mut c_void, utc_ms: f64) -> f64;

/// Writes the tick label for `utc_ms` as UTF-8 into `out` and returns its length; 0, or more than
/// `cap`, draws the English label. It must not call back into this library.
pub type FormatTickFn = unsafe extern "C" fn(
    user: *mut c_void,
    utc_ms: f64,
    tier: u8,
    out: *mut u8,
    cap: usize,
) -> usize;

/// Replaces the text measurer; a null `measure` goes back to fixed-width estimates.
///
/// # Safety
/// `measure` and `user` stay usable until they are replaced or the chart is destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_measurer(
    handle: u64,
    measure: Option<MeasureFn>,
    user: *mut c_void,
) -> u32 {
    with(handle, |c| {
        c.measurer = measure.map(|m| {
            CachingMeasurer::new(Box::new(move |text: &str, size: f32| {
                // SAFETY: the host keeps `m` and `user` usable until it replaces them
                unsafe { m(user, text.as_ptr(), text.len(), size) }
            }) as Box<dyn FnMut(&str, f32) -> f32>)
        });
        0
    })
    .unwrap_or(BAD_HANDLE)
}

/// The host time zone for a time axis; a null `offset` is UTC.
///
/// # Safety
/// `offset` and `user` stay usable until they are replaced or the chart is destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_offset(
    handle: u64,
    offset: Option<OffsetFn>,
    user: *mut c_void,
) -> u32 {
    call(handle, |c| {
        c.engine.invalidate();
        c.engine.offset = offset.map(|f| {
            // SAFETY: the host keeps `f` and `user` usable until it replaces them
            let raw = move |utc_ms: f64| unsafe { f(user, utc_ms) };
            Rc::new(HostOffset::new(raw)) as Rc<dyn OffsetSource>
        });
        0
    })
}

/// The host's tick labels for a time axis; a null `format` draws English ones.
///
/// # Safety
/// `format` and `user` stay usable until they are replaced or the chart is destroyed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn oviyan_set_format_tick(
    handle: u64,
    format: Option<FormatTickFn>,
    user: *mut c_void,
) -> u32 {
    call(handle, |c| {
        c.engine.invalidate();
        c.engine.format_tick = format.map(|f| {
            let raw = move |utc_ms: f64, tier: u8| {
                let mut out = [0u8; MAX_TICK_LABEL_BYTES];
                // SAFETY: as for the offset; `out` has room for the length passed
                let n = unsafe { f(user, utc_ms, tier, out.as_mut_ptr(), out.len()) };
                let label = out.get(..n).filter(|l| !l.is_empty())?;
                std::str::from_utf8(label).ok().map(str::to_owned)
            };
            Rc::new(HostFormatter::new(raw)) as Rc<dyn TickFormatter>
        });
        0
    })
}
