//! "Nice" tick generation (1/2/5 x 10^k steps), d3-style. All maths goes through `math` so every
//! target produces the same ticks.

use crate::limits::{MAX_OFFSET_CALLS, MAX_TICKS};
use crate::math;
use crate::timefmt::{
    OffsetSource, Tier, civil, clean_offset, days_from_civil, local_to_utc, tier_of,
};
use std::cell::Cell;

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

/// A calendar tick: a UTC instant and the largest calendar boundary its local time sits on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeTick {
    pub ms: f64,
    pub tier: Tier,
    /// The (sanitised) offset used for this tick: local time is `ms + offset`.
    pub offset: f64,
}

const SEC: f64 = 1e3;
const MIN: f64 = 60.0 * SEC;
const HOUR: f64 = 60.0 * MIN;
const DAY: f64 = 24.0 * HOUR;
/// Local days from the epoch (a Thursday) to the first Monday, 1970-01-05.
const FIRST_MONDAY: f64 = 4.0 * DAY;
/// Calendar steps compare by these lengths only; the real boundaries follow the calendar.
const MONTH_NOMINAL: f64 = 30.4375 * DAY;
const YEAR_NOMINAL: f64 = 365.25 * DAY;
/// x beyond this (about 3 million years) draws no ticks.
const TIME_LIMIT_MS: f64 = 1e17;

#[derive(Clone, Copy)]
enum Unit {
    Second,
    Minute,
    Hour,
    Day,
    Week,
    Month,
    Year,
}

#[derive(Clone, Copy)]
struct Step {
    unit: Unit,
    n: i64,
}

impl Step {
    fn nominal_ms(self) -> f64 {
        let unit = match self.unit {
            Unit::Second => SEC,
            Unit::Minute => MIN,
            Unit::Hour => HOUR,
            Unit::Day => DAY,
            Unit::Week => 7.0 * DAY,
            Unit::Month => MONTH_NOMINAL,
            Unit::Year => YEAR_NOMINAL,
        };
        unit * self.n as f64
    }
}

const fn step(unit: Unit, n: i64) -> Step {
    Step { unit, n }
}

/// Steps below one year, ascending.
const STEPS: [Step; 20] = [
    step(Unit::Second, 1),
    step(Unit::Second, 5),
    step(Unit::Second, 15),
    step(Unit::Second, 30),
    step(Unit::Minute, 1),
    step(Unit::Minute, 5),
    step(Unit::Minute, 15),
    step(Unit::Minute, 30),
    step(Unit::Hour, 1),
    step(Unit::Hour, 3),
    step(Unit::Hour, 6),
    step(Unit::Hour, 12),
    step(Unit::Day, 1),
    step(Unit::Day, 2),
    step(Unit::Week, 1),
    step(Unit::Month, 1),
    step(Unit::Month, 3),
    step(Unit::Year, 1),
    step(Unit::Year, 2),
    step(Unit::Year, 5),
];

/// Every step, shortest first. Beyond 5 years the year steps continue 10, 20, 50, 100, 200, ...
fn all_steps() -> Vec<Step> {
    let mut steps = STEPS.to_vec();
    let mut decade = 10_i64;
    while decade <= 10_000_000 {
        steps.extend([1, 2, 5].map(|m| step(Unit::Year, decade * m)));
        decade *= 10;
    }
    steps
}

/// Index of the step whose length is closest to `target` ms; ties go to the smaller.
fn closest(steps: &[Step], target: f64) -> usize {
    let mut best = 0;
    let mut best_gap = f64::INFINITY;
    for (i, s) in steps.iter().enumerate() {
        let gap = (s.nominal_ms() - target).abs();
        if gap < best_gap {
            best = i;
            best_gap = gap;
        }
    }
    best
}

/// Wraps the host offset: sanitises every answer and, past `MAX_OFFSET_CALLS`, stops calling the
/// host and reuses the last good offset.
struct Counted<'a> {
    inner: &'a dyn OffsetSource,
    calls: Cell<usize>,
    last: Cell<f64>,
}

impl OffsetSource for Counted<'_> {
    fn offset_ms(&self, utc_ms: f64) -> f64 {
        if self.calls.get() >= MAX_OFFSET_CALLS {
            return self.last.get();
        }
        self.calls.set(self.calls.get() + 1);
        let o = clean_offset(self.inner, utc_ms);
        self.last.set(o);
        o
    }
}

/// Local-time boundaries of `step` in `[lo, hi]`, or `None` when there are too many.
fn local_boundaries(step: Step, lo: f64, hi: f64) -> Option<Vec<f64>> {
    const LIMIT: f64 = (2 * MAX_TICKS + 2) as f64;
    match step.unit {
        Unit::Month | Unit::Year => {
            let (a, b) = (civil(lo), civil(hi));
            let (per, from, to) = match step.unit {
                Unit::Month => (
                    step.n,
                    a.year * 12 + i64::from(a.month) - 1,
                    b.year * 12 + i64::from(b.month) - 1,
                ),
                _ => (step.n, a.year, b.year),
            };
            let first =
                from.div_euclid(per) * per + if from.rem_euclid(per) == 0 { 0 } else { per };
            if (to - first) as f64 / per as f64 + 1.0 > LIMIT {
                return None;
            }
            let at = |i: i64| match step.unit {
                Unit::Month => days_from_civil(i.div_euclid(12), i.rem_euclid(12) as u32 + 1, 1),
                _ => days_from_civil(i, 1, 1),
            } as f64
                * DAY;
            Some(
                (0..)
                    .map(|k| first + k * per)
                    .take_while(|&i| i <= to)
                    .map(at)
                    .collect(),
            )
        }
        _ => {
            let len = step.nominal_ms();
            let phase = if matches!(step.unit, Unit::Week) {
                FIRST_MONDAY
            } else {
                0.0
            };
            let first = ((lo - phase) / len).ceil();
            let last = ((hi - phase) / len).floor();
            if last - first + 1.0 > LIMIT {
                return None;
            }
            Some(
                (first as i64..=last as i64)
                    .map(|k| phase + k as f64 * len)
                    .collect(),
            )
        }
    }
}

/// Calendar-aware ticks in `[min, max]` (epoch ms, UTC instants) at local boundaries, picking the
/// step closest to `(max - min) / count`, or the next longer one while that would need more than
/// `2 * MAX_TICKS` boundaries. Empty when `min`/`max` are not finite or beyond about 3 million
/// years, `count` is 0 or `max <= min`. Each boundary is converted with `local_to_utc`; ticks that fall outside the window or
/// do not exceed the previous one (a gap snap) are dropped.
pub fn time_ticks(min: f64, max: f64, count: usize, offsets: &dyn OffsetSource) -> Vec<TimeTick> {
    let ok = |v: f64| v.is_finite() && v.abs() <= TIME_LIMIT_MS;
    if !(ok(min) && ok(max)) || count == 0 || max <= min {
        return vec![];
    }
    let offsets = Counted {
        inner: offsets,
        calls: Cell::new(0),
        last: Cell::new(0.0),
    };
    let steps = all_steps();
    let first = closest(&steps, (max - min) / count.min(MAX_TICKS) as f64);
    let (local_min, local_max) = (min + offsets.offset_ms(min), max + offsets.offset_ms(max));
    let Some(boundaries) = steps[first..].iter().find_map(|&s| {
        let widen = s.nominal_ms();
        local_boundaries(s, local_min - widen, local_max + widen)
    }) else {
        return vec![];
    };
    let mut ticks: Vec<TimeTick> = Vec::with_capacity(boundaries.len());
    for local in boundaries {
        let ms = local_to_utc(local, &offsets);
        if ms < min || ms > max || ticks.last().is_some_and(|t| ms <= t.ms) {
            continue;
        }
        let offset = offsets.offset_ms(ms);
        let tier = tier_of(&civil(ms + offset));
        ticks.push(TimeTick { ms, tier, offset });
    }
    ticks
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
    fn counted_offsets_stop_calling_the_host_at_the_cap() {
        struct Host(Cell<usize>);
        impl OffsetSource for Host {
            fn offset_ms(&self, _: f64) -> f64 {
                self.0.set(self.0.get() + 1);
                7.0
            }
        }
        let host = Host(Cell::new(0));
        let counted = Counted {
            inner: &host,
            calls: Cell::new(0),
            last: Cell::new(0.0),
        };
        for _ in 0..MAX_OFFSET_CALLS + 50 {
            assert_eq!(counted.offset_ms(0.0), 7.0);
        }
        assert_eq!(host.0.get(), MAX_OFFSET_CALLS);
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
