//! "Nice" tick generation (1/2/5 x 10^k steps), d3-style. All maths goes through `math` so every
//! target produces the same ticks.

use crate::limits::MAX_TICKS;
use crate::math;

/// Largest integer k with `10^k <= x`, for finite `x > 0` (0 otherwise). Exact at powers of ten:
/// libm's `log10` can land a hair either side of an integer, so the estimate is corrected against
/// exact powers.
pub fn decade_exponent(x: f64) -> i32 {
    if !(x.is_finite() && x > 0.0) {
        return 0;
    }
    let mut e = (math::log10(x).floor() as i32).clamp(-323, 308);
    for _ in 0..3 {
        if e < 308 && math::pow10(e + 1) <= x {
            e += 1;
        } else if e > -323 && math::pow10(e) > x {
            e -= 1;
        } else {
            break;
        }
    }
    e
}

/// Returns tick values covering [min, max] with roughly `count` ticks (at most `MAX_TICKS` are
/// requested). Empty for non-finite input or a non-finite span.
pub fn nice_ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !(min.is_finite() && max.is_finite()) {
        return vec![];
    }
    if min == max {
        return vec![min];
    }
    if count == 0 {
        return vec![];
    }
    let (lo, hi) = if min < max { (min, max) } else { (max, min) };
    let span = hi - lo;
    if !span.is_finite() {
        return vec![];
    }
    let step = nice_step(span / count.min(MAX_TICKS) as f64);
    if !(step.is_finite() && step > 0.0) {
        return vec![];
    }
    let (first, last) = ((lo / step).ceil(), (hi / step).floor());
    if !(last - first).is_finite() || last - first > (2 * MAX_TICKS + 2) as f64 {
        return vec![];
    }
    // multiply from an integer index: avoids accumulated float drift
    let mut v: Vec<f64> = (first as i64..=last as i64)
        .map(|i| i as f64 * step)
        .collect();
    if min > max {
        v.reverse();
    }
    v
}

fn nice_step(raw: f64) -> f64 {
    let pow = math::pow10(decade_exponent(raw));
    let err = raw / pow;
    let mult = if err >= 7.07 {
        10.0
    } else if err >= 3.16 {
        5.0
    } else if err >= 1.41 {
        2.0
    } else {
        1.0
    };
    mult * pow
}

/// Label text for a tick: fixed decimals derived from the step (never an exponent), no `-0`.
pub fn format_tick(value: f64, step: f64) -> String {
    format_fixed(value, (-decade_exponent(step)).max(0) as usize)
}

/// `value` with `decimals` decimals (never an exponent), no `-0`.
pub fn format_fixed(value: f64, decimals: usize) -> String {
    let s = format!("{value:.decimals$}");
    match s.strip_prefix('-') {
        Some(rest) if rest.chars().all(|c| c == '0' || c == '.') => rest.to_string(),
        _ => s,
    }
}

/// Decimals that show both `start` and `step` exactly: the step's decade, up to 3 more, and the
/// upper bound when none is exact. A value counts as exact within 1e-6 of the step, or within
/// the rounding an f32 domain end carries.
pub fn tick_decimals(start: f64, step: f64) -> usize {
    let base = (-decade_exponent(step)).max(0);
    let top = base.saturating_add(3);
    let exact = |v: f64, d: i32| {
        let scale = math::pow10(d);
        let slack = (step.abs() * 1e-6).max(v.abs() * f64::from(f32::EPSILON));
        ((v * scale).round() / scale - v).abs() <= slack
    };
    (base..top)
        .find(|&d| exact(start, d) && exact(step, d))
        .unwrap_or(top) as usize
}

/// Fixed time steps in ms, from 1 s to ~1 year. Ticks are in UTC.
// ponytail: UTC only, no calendar-aware month/year steps; add when time axes need local-time labels.
const TIME_STEPS_MS: &[f64] = &[
    1e3,
    5e3,
    15e3,
    30e3,
    60e3,
    5.0 * 60e3,
    15.0 * 60e3,
    30.0 * 60e3,
    3600e3,
    3.0 * 3600e3,
    6.0 * 3600e3,
    12.0 * 3600e3,
    86400e3,
    2.0 * 86400e3,
    7.0 * 86400e3,
    30.0 * 86400e3,
    90.0 * 86400e3,
    365.0 * 86400e3,
];

/// Tick timestamps (ms since epoch) in [min, max], picking the step closest to (max-min)/count.
/// Empty when the span would need more than `2 * MAX_TICKS` ticks.
pub fn time_ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !(min.is_finite() && max.is_finite()) || count == 0 || max <= min {
        return vec![];
    }
    let target = (max - min) / count.min(MAX_TICKS) as f64;
    let step = TIME_STEPS_MS
        .iter()
        .copied()
        .min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs()))
        .unwrap();
    let (first, last) = ((min / step).ceil(), (max / step).floor());
    if !(last - first).is_finite() || last - first > (2 * MAX_TICKS) as f64 {
        return vec![];
    }
    (first as i64..=last as i64)
        .map(|i| i as f64 * step)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_ticks_basic() {
        assert_eq!(
            nice_ticks(0.0, 100.0, 5),
            vec![0.0, 20.0, 40.0, 60.0, 80.0, 100.0]
        );
        assert_eq!(
            nice_ticks(0.0, 1.0, 5),
            vec![0.0, 0.2, 0.4, 0.6000000000000001, 0.8, 1.0]
        );
    }

    #[test]
    fn nice_ticks_edges() {
        assert_eq!(nice_ticks(5.0, 5.0, 5), vec![5.0]);
        assert!(nice_ticks(f64::NAN, 1.0, 5).is_empty());
        assert_eq!(nice_ticks(100.0, 0.0, 2).first(), Some(&100.0)); // reversed domain
    }

    #[test]
    fn decade_exponent_at_exact_powers() {
        for k in -6..=15 {
            let x: f64 = format!("1e{k}").parse().unwrap();
            assert_eq!(decade_exponent(x), k, "10^{k}");
            assert_eq!(
                decade_exponent(f64::from_bits(x.to_bits() - 1)),
                k - 1,
                "just below 10^{k}"
            );
        }
        assert_eq!(decade_exponent(f64::NAN), 0);
        assert_eq!(decade_exponent(-5.0), 0);
    }

    #[test]
    fn nice_ticks_count_is_capped() {
        assert!(nice_ticks(0.0, 1e300, 1_000_000).len() <= 2 * MAX_TICKS + 2);
    }

    #[test]
    fn nice_ticks_rejects_non_finite() {
        assert!(nice_ticks(0.0, f64::INFINITY, 5).is_empty());
        assert!(nice_ticks(f64::NAN, 1.0, 5).is_empty());
        assert!(nice_ticks(-f64::MAX, f64::MAX, 5).is_empty()); // span overflows
    }

    #[test]
    fn time_ticks_hourly() {
        let t = time_ticks(0.0, 6.0 * 3600e3, 6);
        assert_eq!(t.len(), 7);
        assert_eq!(t[1], 3600e3);
    }

    #[test]
    fn time_ticks_huge_span_is_empty() {
        assert!(time_ticks(0.0, 1e18, 5).is_empty());
    }

    #[test]
    fn decimals_show_step_and_start() {
        assert_eq!(tick_decimals(0.0, 2.5), 1);
        assert_eq!(tick_decimals(0.0, 2.4), 1);
        assert_eq!(tick_decimals(0.5, 1.0), 1);
        assert_eq!(tick_decimals(0.0, 50.0), 0);
        assert_eq!(tick_decimals(0.0, 1.0 / 3.0), 4);
        assert_eq!(format_fixed(-0.04, 1), "0.0");
        assert_eq!(format_fixed(2.5, 1), "2.5");
    }

    #[test]
    fn format_tick_cases() {
        assert_eq!(format_tick(0.6000000000000001, 0.2), "0.6");
        assert_eq!(format_tick(-0.0, 1.0), "0");
        assert_eq!(format_tick(1500.0, 500.0), "1500");
        assert_eq!(format_tick(0.05, 0.01), "0.05");
        assert_eq!(format_tick(2.5, 0.5), "2.5");
        assert_eq!(format_tick(-0.04, 0.5), "0.0");
    }
}
