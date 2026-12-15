mod common;

use common::*;
use oviyan_core::ticks::{TimeTick, time_ticks};
use oviyan_core::timefmt::{OffsetSource, Utc, civil, english_label, tier_of};
use proptest::prelude::*;
use std::cell::Cell;

fn labels(ticks: &[TimeTick], offsets: &dyn OffsetSource) -> Vec<String> {
    ticks
        .iter()
        .map(|t| english_label(&civil(t.ms + offsets.offset_ms(t.ms)), t.tier))
        .collect()
}

fn ms(ticks: &[TimeTick]) -> Vec<f64> {
    ticks.iter().map(|t| t.ms).collect()
}

#[test]
fn day_utc() {
    let t = time_ticks(iso(2026, 1, 1, 0, 0), iso(2026, 1, 2, 0, 0), 6, &Utc);
    assert_eq!(t.len(), 9);
    assert_eq!(t[1].ms - t[0].ms, 3.0 * 3_600_000.0);
    assert_eq!(
        labels(&t, &Utc),
        [
            "2026", "03:00", "06:00", "09:00", "12:00", "15:00", "18:00", "21:00", "Fri 2"
        ]
    );
}

#[test]
fn ist_six_hour() {
    let t = time_ticks(
        iso(2026, 5, 31, 18, 30),
        iso(2026, 6, 2, 6, 30),
        6,
        &IST_TABLE,
    );
    assert_eq!(t.len(), 7);
    assert!(t.windows(2).all(|w| w[1].ms - w[0].ms == 6.0 * 3_600_000.0));
    assert_eq!(
        labels(&t, &IST_TABLE),
        ["Jun", "06:00", "12:00", "18:00", "Tue 2", "06:00", "12:00"]
    );
}

#[test]
fn month() {
    let t = time_ticks(iso(2026, 1, 15, 0, 0), iso(2026, 7, 15, 0, 0), 6, &Utc);
    assert_eq!(
        ms(&t),
        [
            iso(2026, 2, 1, 0, 0),
            iso(2026, 3, 1, 0, 0),
            iso(2026, 4, 1, 0, 0),
            iso(2026, 5, 1, 0, 0),
            iso(2026, 6, 1, 0, 0),
            iso(2026, 7, 1, 0, 0),
        ]
    );
    assert_eq!(labels(&t, &Utc), ["Feb", "Mar", "Apr", "May", "Jun", "Jul"]);
}

#[test]
fn year() {
    let t = time_ticks(iso(2020, 6, 1, 0, 0), iso(2030, 6, 1, 0, 0), 6, &Utc);
    assert_eq!(
        ms(&t),
        [2022, 2024, 2026, 2028, 2030].map(|y| iso(y, 1, 1, 0, 0))
    );
    assert_eq!(labels(&t, &Utc), ["2022", "2024", "2026", "2028", "2030"]);
}

#[test]
fn gap_hourly() {
    let t = time_ticks(iso(2026, 3, 8, 5, 0), iso(2026, 3, 8, 11, 0), 6, &NY_TABLE);
    assert_eq!(
        ms(&t),
        [5, 6, 7, 8, 9, 10, 11].map(|h| iso(2026, 3, 8, h, 0))
    );
    assert_eq!(
        labels(&t, &NY_TABLE),
        [
            "Sun 8", "01:00", "03:00", "04:00", "05:00", "06:00", "07:00"
        ]
    );
}

#[test]
fn gap_daily() {
    let t = time_ticks(
        iso(2026, 3, 6, 12, 0),
        iso(2026, 3, 12, 12, 0),
        6,
        &NY_TABLE,
    );
    assert_eq!(
        ms(&t),
        [
            iso(2026, 3, 7, 5, 0),
            iso(2026, 3, 8, 5, 0),
            iso(2026, 3, 9, 4, 0),
            iso(2026, 3, 10, 4, 0),
            iso(2026, 3, 11, 4, 0),
            iso(2026, 3, 12, 4, 0),
        ]
    );
    assert_eq!(
        labels(&t, &NY_TABLE),
        ["Sat 7", "Sun 8", "Mon 9", "Tue 10", "Wed 11", "Thu 12"]
    );
}

#[test]
fn overlap_hourly() {
    let t = time_ticks(
        iso(2026, 11, 1, 4, 0),
        iso(2026, 11, 1, 10, 0),
        6,
        &NY_TABLE,
    );
    assert_eq!(ms(&t), [4, 5, 7, 8, 9, 10].map(|h| iso(2026, 11, 1, h, 0)));
    assert_eq!(
        labels(&t, &NY_TABLE),
        ["Nov", "01:00", "02:00", "03:00", "04:00", "05:00"]
    );
}

#[test]
fn half_hour_shift() {
    let t = time_ticks(
        iso(2026, 1, 1, 9, 0),
        iso(2026, 1, 1, 15, 0),
        6,
        &HALF_TABLE,
    );
    assert_eq!(
        ms(&t),
        [
            iso(2026, 1, 1, 9, 0),
            iso(2026, 1, 1, 10, 0),
            iso(2026, 1, 1, 11, 0),
            iso(2026, 1, 1, 12, 0),
            iso(2026, 1, 1, 12, 30),
            iso(2026, 1, 1, 13, 30),
            iso(2026, 1, 1, 14, 30),
        ]
    );
    assert_eq!(
        labels(&t, &HALF_TABLE),
        [
            "09:00", "10:00", "11:00", "12:30", "13:00", "14:00", "15:00"
        ]
    );
}

#[test]
fn degenerate() {
    assert!(time_ticks(5.0, 5.0, 6, &Utc).is_empty());
    assert!(time_ticks(f64::NAN, 1.0, 6, &Utc).is_empty());
    assert!(time_ticks(1.0, 0.0, 6, &Utc).is_empty());
    assert!(time_ticks(0.0, 1e9, 0, &Utc).is_empty());
    assert!(time_ticks(-1e300, 1e300, 6, &Utc).is_empty());
    assert!(time_ticks(0.0, f64::INFINITY, 6, &Utc).is_empty());
    // A sub-second window has at most one tick.
    let base = iso(2026, 1, 1, 0, 0);
    assert!(time_ticks(base + 100.0, base + 600.0, 6, &Utc).len() <= 1);
}

#[test]
fn across_zero() {
    let t = time_ticks(iso(1969, 12, 31, 22, 0), iso(1970, 1, 1, 2, 0), 4, &Utc);
    assert_eq!(
        ms(&t),
        [-7_200_000.0, -3_600_000.0, 0.0, 3_600_000.0, 7_200_000.0]
    );
    assert_eq!(labels(&t, &Utc)[2], "1970");
}

struct Counting {
    calls: Cell<usize>,
    value: f64,
}

impl OffsetSource for Counting {
    fn offset_ms(&self, _utc_ms: f64) -> f64 {
        self.calls.set(self.calls.get() + 1);
        self.value
    }
}

#[test]
fn offset_calls_are_capped() {
    for (a, b) in [
        (iso(2000, 1, 1, 0, 0), iso(2040, 1, 1, 0, 0)),
        (iso(2026, 1, 1, 0, 0), iso(2026, 1, 2, 0, 0)),
        (iso(2026, 1, 1, 0, 0), iso(2026, 1, 1, 0, 30)),
    ] {
        let src = Counting {
            calls: Cell::new(0),
            value: 3_600_000.0,
        };
        let _ = time_ticks(a, b, 64, &src);
        assert!(src.calls.get() <= 512, "{} calls", src.calls.get());
    }
}

#[test]
fn hostile_offsets_still_give_increasing_ticks() {
    for value in [f64::NAN, 1e12, f64::INFINITY, -1e12] {
        let src = Counting {
            calls: Cell::new(0),
            value,
        };
        let t = time_ticks(iso(2026, 1, 1, 0, 0), iso(2026, 1, 2, 0, 0), 6, &src);
        assert!(!t.is_empty(), "{value}");
        assert!(t.windows(2).all(|w| w[1].ms > w[0].ms), "{value}");
    }
}

const TABLES: [&Table; 4] = [&UTC_TABLE, &IST_TABLE, &NY_TABLE, &HALF_TABLE];

proptest! {
    #[test]
    fn ticks_increase_and_sit_on_boundaries(
        start_s in 946_684_800i64..2_208_988_800i64,
        span_s in 3_600i64..315_576_000i64,
        which in 0usize..4,
        count in 1usize..=12,
    ) {
        let table = TABLES[which];
        let min = (start_s * 1000) as f64;
        let max = min + (span_s * 1000) as f64;
        let t = time_ticks(min, max, count, table);
        prop_assert!(t.len() <= 2 * 64 + 2);
        for w in t.windows(2) {
            prop_assert!(w[1].ms > w[0].ms);
        }
        for tick in &t {
            prop_assert!(tick.ms >= min && tick.ms <= max);
            let off = table.offset_ms(tick.ms);
            let c = civil(tick.ms + off);
            prop_assert_eq!(tick.tier, tier_of(&c));
            // Whole seconds, unless the tick is a gap snap (the offset changes at this instant).
            let snapped = table.offset_ms(tick.ms - 1.0) != off;
            prop_assert!(c.millis == 0 || snapped);
        }
    }
}

#[test]
fn many_requested_ticks_still_draw_a_coarser_axis() {
    // 1,150 days at 64 ticks would take about 165 week boundaries, past the cap: a longer step
    // is used instead of drawing nothing.
    let min = iso(2026, 1, 1, 0, 0);
    let t = time_ticks(min, min + 1150.0 * 86_400_000.0, 64, &Utc);
    assert!(!t.is_empty());
    assert!(t.len() <= 2 * 64 + 2);
    assert!(t.windows(2).all(|w| w[1].ms > w[0].ms));
}
