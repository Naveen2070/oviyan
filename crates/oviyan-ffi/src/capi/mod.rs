//! The C ABI for native hosts. A chart is named by a handle and belongs to the thread that made
//! it: every call from another thread, or after `oviyan_destroy`, is `BAD_HANDLE`. Calls return 0,
//! a `ConfigError` code, `BAD_HANDLE`, `BAD_ARGUMENT` or `OUT_OF_MEMORY`.

mod data;
mod host;
mod hover;
mod output;
mod ptr;
#[cfg(test)]
mod tests;
mod view;

pub use data::*;
pub use host::*;
pub use hover::*;
pub use output::*;
pub use view::*;

use crate::engine::Engine;
use crate::measure::CachingMeasurer;
use oviyan_core::text::FixedWidth;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

pub const BAD_HANDLE: u32 = u32::MAX;

pub const BAD_ARGUMENT: u32 = u32::MAX - 1;
pub const OUT_OF_MEMORY: u32 = u32::MAX - 2;

type Measurer = CachingMeasurer<Box<dyn FnMut(&str, f32) -> f32>>;

#[derive(Default)]
struct Chart {
    engine: Engine,
    measurer: Option<Measurer>,
}

// ponytail: one registry per thread, as the engine is not `Send`; a shared one behind a Mutex
// needs the engine's host hooks to be `Send` first.
thread_local! {
    static CHARTS: RefCell<HashMap<u64, Chart>> = RefCell::default();
}

static NEXT: AtomicU64 = AtomicU64::new(1);

/// Runs `f` on the chart; `None` for an unknown handle or a call made from inside a callback.
fn with<T>(handle: u64, f: impl FnOnce(&mut Chart) -> T) -> Option<T> {
    CHARTS.with(|c| c.try_borrow_mut().ok()?.get_mut(&handle).map(f))
}

/// `with` for the calls that answer a code.
fn call(handle: u64, f: impl FnOnce(&mut Chart) -> u32) -> u32 {
    with(handle, f).unwrap_or(BAD_HANDLE)
}

#[unsafe(no_mangle)]
pub extern "C" fn oviyan_create() -> u64 {
    let handle = NEXT.fetch_add(1, Ordering::Relaxed);
    CHARTS.with(|c| {
        c.try_borrow_mut().map_or(0, |mut c| {
            c.insert(handle, Chart::default());
            handle
        })
    })
}

/// `BAD_HANDLE` when nothing was removed: the chart is another thread's, is gone already, or the
/// call came from inside a callback. Its memory is then still held.
#[unsafe(no_mangle)]
pub extern "C" fn oviyan_destroy(handle: u64) -> u32 {
    CHARTS
        .with(|c| c.try_borrow_mut().ok()?.remove(&handle))
        .map_or(BAD_HANDLE, |_| 0)
}

#[unsafe(no_mangle)]
pub extern "C" fn oviyan_build(handle: u64, width: f32, height: f32, dpr: f32) -> u32 {
    with(handle, |c| match &c.measurer {
        Some(m) => c.engine.build(width, height, dpr, m),
        None => c.engine.build(width, height, dpr, &FixedWidth::default()),
    })
    .unwrap_or(BAD_HANDLE)
}
