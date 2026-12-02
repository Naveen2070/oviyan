//! The one place host callbacks pass through: no re-entry and sanitised results. The core keeps
//! only traits.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use oviyan_core::timefmt::{OffsetSource, TickFormatter, Tier};
use std::cell::{Cell, RefCell};

/// Refuses a call made while another call through the same guard is running.
#[derive(Default)]
pub(crate) struct Guard(Cell<bool>);

impl Guard {
    pub fn call<T>(&self, default: T, f: impl FnOnce() -> T) -> T {
        if self.0.replace(true) {
            return default;
        }
        let out = f();
        self.0.set(false);
        out
    }
}

/// The host's time zone offset: `f(utc_ms)` returns milliseconds to add to UTC. A re-entrant call
/// or one the closure cannot answer is NaN, which the core reads as 0; the core clamps the rest.
pub(crate) struct HostOffset<F> {
    raw: RefCell<F>,
    guard: Guard,
}

impl<F: FnMut(f64) -> f64> HostOffset<F> {
    pub fn new(raw: F) -> Self {
        HostOffset {
            raw: RefCell::new(raw),
            guard: Guard::default(),
        }
    }
}

impl<F: FnMut(f64) -> f64> OffsetSource for HostOffset<F> {
    fn offset_ms(&self, utc_ms: f64) -> f64 {
        self.guard.call(f64::NAN, || {
            self.raw
                .try_borrow_mut()
                .map_or(f64::NAN, |mut raw| (*raw)(utc_ms))
        })
    }
}

/// The host's tick labels: `f(utc_ms, tier_code)` returns a label or `None`; the core falls back
/// to the English label for anything unusable.
pub(crate) struct HostFormatter<F> {
    raw: RefCell<F>,
    guard: Guard,
}

impl<F: FnMut(f64, u8) -> Option<String>> HostFormatter<F> {
    pub fn new(raw: F) -> Self {
        HostFormatter {
            raw: RefCell::new(raw),
            guard: Guard::default(),
        }
    }
}

impl<F: FnMut(f64, u8) -> Option<String>> TickFormatter for HostFormatter<F> {
    fn format(&self, utc_ms: f64, tier: Tier) -> Option<String> {
        self.guard.call(None, || {
            let mut raw = self.raw.try_borrow_mut().ok()?;
            (*raw)(utc_ms, tier as u8)
        })
    }
}

/// A host width made safe for layout: non-finite or negative is 0, capped at 1e6 (as core's
/// `safe_width`).
pub(crate) fn sane_width(w: f32) -> f32 {
    if w.is_finite() && w > 0.0 {
        w.min(1e6)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_refuses_reentry() {
        let g = Guard::default();
        // the inner call is refused and yields its own default
        assert_eq!(g.call(7, || g.call(9, || 1)), 9);
        assert_eq!(g.call(0, || 5), 5);
    }

    #[test]
    fn offset_adapter_passes_values_through_for_the_core_to_clean() {
        let offset = HostOffset::new(|t: f64| if t < 0.0 { f64::NAN } else { t * 2.0 });
        assert!(offset.offset_ms(-1.0).is_nan());
        assert_eq!(offset.offset_ms(21.0), 42.0);
    }

    #[test]
    fn offset_adapter_refuses_reentry() {
        let offset = std::rc::Rc::new(HostOffset::new(|_| 5.0));
        // the host closure cannot reach the adapter it runs under, so test the guard directly
        let inner = offset.clone();
        let out = offset.guard.call(f64::NAN, || inner.offset_ms(0.0));
        assert!(out.is_nan());
        assert_eq!(offset.offset_ms(0.0), 5.0);
    }

    #[test]
    fn formatter_adapter_maps_none_and_passes_the_tier_code() {
        let none = HostFormatter::new(|_: f64, _: u8| None);
        assert_eq!(none.format(0.0, Tier::Day), None);
        let echo = HostFormatter::new(|t: f64, code: u8| Some(format!("{t}/{code}")));
        assert_eq!(echo.format(3.0, Tier::Minute), Some("3/4".to_string()));
    }

    #[test]
    fn sane_width_clamps() {
        for bad in [f32::NAN, f32::INFINITY, -1.0, 0.0] {
            assert_eq!(sane_width(bad), 0.0, "{bad}");
        }
        assert_eq!(sane_width(2e6), 1e6);
        assert_eq!(sane_width(12.5), 12.5);
    }
}
