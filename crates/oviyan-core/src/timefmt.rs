//! Civil (calendar) date maths, the host offset seam and English tick labels for time axes.
//!
//! x values are epoch milliseconds. All civil maths is `i64` with `div_euclid`, so dates before
//! 1970 are right and nothing overflows for any finite input.

use crate::limits::MAX_OFFSET_MS;

const MS_PER_DAY: f64 = 86_400_000.0;
/// Input clamp for `civil`: about 3 million years either side of 1970, far inside `i64`.
const CIVIL_LIMIT_MS: f64 = 1e17;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];
const WEEKDAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// The largest calendar boundary a tick sits on. The codes are wire values: only append.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Year = 0,
    Month = 1,
    Day = 2,
    Hour = 3,
    Minute = 4,
    Second = 5,
}

impl Tier {
    pub fn from_code(code: u8) -> Option<Tier> {
        Some(match code {
            0 => Tier::Year,
            1 => Tier::Month,
            2 => Tier::Day,
            3 => Tier::Hour,
            4 => Tier::Minute,
            5 => Tier::Second,
            _ => return None,
        })
    }
}

/// Milliseconds to add to a UTC instant to get local time. Hosts clamp nothing: the core
/// sanitises every answer (NaN is 0, magnitude capped at 26 hours).
pub trait OffsetSource {
    fn offset_ms(&self, utc_ms: f64) -> f64;
}

/// No offset: local time is UTC.
pub struct Utc;

impl OffsetSource for Utc {
    fn offset_ms(&self, _utc_ms: f64) -> f64 {
        0.0
    }
}

/// A host label for a tick. `None` (or an unusable string) falls back to the English label.
pub trait TickFormatter {
    fn format(&self, utc_ms: f64, tier: Tier) -> Option<String>;
}

/// Days since 1970-01-01 of a proleptic Gregorian date (Howard Hinnant's algorithm).
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The inverse of `days_from_civil`: (year, month 1..=12, day 1..=31).
pub fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    (y, m, d)
}

/// A local time broken into calendar fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Civil {
    pub year: i64,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
    /// 0 is Monday.
    pub weekday: u32,
    pub millis: u32,
}

/// Calendar fields of a local time in epoch milliseconds. Non-finite input is 0; huge input is
/// clamped. Floors, so instants before 1970 are right.
pub fn civil(local_ms: f64) -> Civil {
    let ms = if local_ms.is_finite() {
        local_ms.clamp(-CIVIL_LIMIT_MS, CIVIL_LIMIT_MS)
    } else {
        0.0
    };
    let days_f = (ms / MS_PER_DAY).floor();
    let rem = (ms - days_f * MS_PER_DAY).clamp(0.0, MS_PER_DAY - 1.0) as i64;
    let days = days_f as i64;
    let (year, month, day) = civil_from_days(days);
    let secs = rem / 1000;
    Civil {
        year,
        month,
        day,
        hour: (secs / 3600) as u32,
        minute: (secs / 60 % 60) as u32,
        second: (secs % 60) as u32,
        // 1970-01-01 was a Thursday (index 3).
        weekday: (days + 3).rem_euclid(7) as u32,
        millis: (rem % 1000) as u32,
    }
}

/// The largest boundary this local time sits on.
pub fn tier_of(c: &Civil) -> Tier {
    if c.second != 0 || c.millis != 0 {
        Tier::Second
    } else if c.minute != 0 {
        Tier::Minute
    } else if c.hour != 0 {
        Tier::Hour
    } else if c.day != 1 {
        Tier::Day
    } else if c.month != 1 {
        Tier::Month
    } else {
        Tier::Year
    }
}

/// The built-in label: Year `2026`, Month `Mar`, Day `Mon 3`, Hour and Minute `10:00`,
/// Second `10:00:15`.
pub fn english_label(c: &Civil, tier: Tier) -> String {
    match tier {
        Tier::Year => format!("{}", c.year),
        Tier::Month => MONTHS[(c.month as usize + 11) % 12].to_string(),
        Tier::Day => format!("{} {}", WEEKDAYS[(c.weekday % 7) as usize], c.day),
        Tier::Hour | Tier::Minute => format!("{:02}:{:02}", c.hour, c.minute),
        Tier::Second => format!("{:02}:{:02}:{:02}", c.hour, c.minute, c.second),
    }
}

/// The host offset at `utc_ms`, made safe: NaN is 0, magnitude capped at 26 hours.
pub(crate) fn clean_offset(offsets: &dyn OffsetSource, utc_ms: f64) -> f64 {
    let o = offsets.offset_ms(utc_ms);
    if o.is_nan() {
        0.0
    } else {
        o.clamp(-MAX_OFFSET_MS, MAX_OFFSET_MS)
    }
}

/// The UTC instant whose local time is `local_ms`. A local time in a gap snaps forward to the
/// first valid instant (to 1 ms); a repeated local time uses its first occurrence. Non-finite
/// input is 0.
pub fn local_to_utc(local_ms: f64, offsets: &dyn OffsetSource) -> f64 {
    if !local_ms.is_finite() {
        return 0.0;
    }
    let off = |t: f64| clean_offset(offsets, t);
    let a = off(local_ms - MS_PER_DAY);
    let b = off(local_ms + MS_PER_DAY);
    let ua = local_ms - a;
    let ub = local_ms - b;
    let a_ok = off(ua) == a;
    let b_ok = off(ub) == b;
    match (a_ok, b_ok) {
        (true, true) => ua.min(ub),
        (true, false) => ua,
        (false, true) => ub,
        (false, false) => {
            // A gap: the first instant whose offset is `b` lies between the two candidates.
            let (mut lo, mut hi) = (ua.min(ub), ua.max(ub));
            if off(hi) != b {
                return ua;
            }
            while hi - lo > 1.0 {
                let mid = ((lo + hi) / 2.0).floor();
                if mid <= lo || mid >= hi {
                    break;
                }
                if off(mid) == b {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            hi
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN_MAR_8_0700: f64 = 1_772_953_200_000.0;

    #[test]
    fn epoch_is_day_zero() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
    }

    #[test]
    fn civil_days_round_trip() {
        assert_eq!(civil_from_days(days_from_civil(2026, 3, 8)), (2026, 3, 8));
        let start = days_from_civil(1, 1, 1);
        let end = days_from_civil(3000, 12, 31);
        let mut d = start;
        while d <= end {
            let (y, m, day) = civil_from_days(d);
            assert_eq!(days_from_civil(y, m, day), d);
            d += 997;
        }
    }

    #[test]
    fn civil_before_1970_floors() {
        let c = civil(-3_600_000.0);
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute),
            (1969, 12, 31, 23, 0)
        );
        assert_eq!(c.weekday, 2); // Wednesday
    }

    #[test]
    fn civil_of_a_known_instant() {
        let c = civil(SUN_MAR_8_0700);
        assert_eq!(
            (c.year, c.month, c.day, c.hour, c.minute, c.second),
            (2026, 3, 8, 7, 0, 0)
        );
        assert_eq!(c.weekday, 6);
    }

    fn at(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> Civil {
        let ms = (days_from_civil(y, mo, d) * 86_400 + (h * 3600 + mi * 60 + s) as i64) * 1000;
        civil(ms as f64)
    }

    #[test]
    fn tiers_and_english_labels() {
        let rows = [
            (at(2026, 1, 1, 0, 0, 0), Tier::Year, "2026"),
            (at(2026, 3, 1, 0, 0, 0), Tier::Month, "Mar"),
            (at(2026, 3, 8, 0, 0, 0), Tier::Day, "Sun 8"),
            (at(2026, 3, 8, 10, 0, 0), Tier::Hour, "10:00"),
            (at(2026, 3, 8, 10, 15, 0), Tier::Minute, "10:15"),
            (at(2026, 3, 8, 10, 15, 30), Tier::Second, "10:15:30"),
        ];
        for (c, tier, label) in rows {
            assert_eq!(tier_of(&c), tier, "{label}");
            assert_eq!(english_label(&c, tier), label);
        }
    }

    #[test]
    fn tier_codes() {
        assert_eq!(Tier::from_code(0), Some(Tier::Year));
        assert_eq!(Tier::from_code(5), Some(Tier::Second));
        assert_eq!(Tier::from_code(6), None);
    }

    /// Offset of the last row whose start is at or before the instant.
    struct Fake(&'static [(f64, f64)]);

    impl OffsetSource for Fake {
        fn offset_ms(&self, utc_ms: f64) -> f64 {
            let mut off = 0.0;
            for &(start, o) in self.0 {
                if start <= utc_ms {
                    off = o;
                }
            }
            off
        }
    }

    const NY: Fake = Fake(&[
        (f64::NEG_INFINITY, -18_000_000.0),
        (1_772_953_200_000.0, -14_400_000.0),
        (1_793_512_800_000.0, -18_000_000.0),
    ]);

    fn local(y: i64, mo: u32, d: u32, h: u32, mi: u32) -> f64 {
        ((days_from_civil(y, mo, d) * 86_400 + (h * 3600 + mi * 60) as i64) * 1000) as f64
    }

    #[test]
    fn solve_utc_is_identity() {
        assert_eq!(local_to_utc(SUN_MAR_8_0700, &Utc), SUN_MAR_8_0700);
    }

    #[test]
    fn solve_fixed_offset() {
        let ist = Fake(&[(f64::NEG_INFINITY, 19_800_000.0)]);
        assert_eq!(
            local_to_utc(SUN_MAR_8_0700, &ist),
            SUN_MAR_8_0700 - 19_800_000.0
        );
    }

    #[test]
    fn solve_gap_snaps_to_the_transition() {
        assert_eq!(
            local_to_utc(local(2026, 3, 8, 2, 30), &NY),
            1_772_953_200_000.0
        );
        assert_eq!(
            local_to_utc(local(2026, 3, 8, 3, 0), &NY),
            1_772_953_200_000.0
        );
    }

    #[test]
    fn solve_overlap_takes_the_first_occurrence() {
        // 01:30 on 2026-11-01 happens at 05:30Z (EDT) and again at 06:30Z (EST).
        let first = local(2026, 11, 1, 5, 30);
        assert_eq!(local_to_utc(local(2026, 11, 1, 1, 30), &NY), first);
    }

    #[test]
    fn solve_ordinary_dst_times() {
        // Before and after the spring gap, away from any transition.
        assert_eq!(
            local_to_utc(local(2026, 3, 7, 12, 0), &NY),
            local(2026, 3, 7, 17, 0)
        );
        assert_eq!(
            local_to_utc(local(2026, 3, 9, 12, 0), &NY),
            local(2026, 3, 9, 16, 0)
        );
    }

    #[test]
    fn solve_sanitises_offsets() {
        let nan = Fake(&[(f64::NEG_INFINITY, f64::NAN)]);
        assert_eq!(local_to_utc(SUN_MAR_8_0700, &nan), SUN_MAR_8_0700);
        let huge = Fake(&[(f64::NEG_INFINITY, 1e12)]);
        assert_eq!(
            local_to_utc(SUN_MAR_8_0700, &huge),
            SUN_MAR_8_0700 - MAX_OFFSET_MS
        );
    }

    #[test]
    fn solve_non_finite_is_zero() {
        assert_eq!(local_to_utc(f64::NAN, &Utc), 0.0);
        assert_eq!(local_to_utc(f64::INFINITY, &Utc), 0.0);
    }
}
