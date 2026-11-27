//! The one place host callbacks pass through: no re-entry and sanitised results. The core keeps
//! only traits.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use std::cell::Cell;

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
    fn sane_width_clamps() {
        for bad in [f32::NAN, f32::INFINITY, -1.0, 0.0] {
            assert_eq!(sane_width(bad), 0.0, "{bad}");
        }
        assert_eq!(sane_width(2e6), 1e6);
        assert_eq!(sane_width(12.5), 12.5);
    }
}
