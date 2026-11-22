//! "Nice" tick generation (1/2/5 x 10^k steps), d3-style.

/// Returns tick values covering [min, max] with roughly `count` ticks.
pub fn nice_ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !(min.is_finite() && max.is_finite()) || count == 0 || min == max {
        return if min == max && min.is_finite() {
            vec![min]
        } else {
            vec![]
        };
    }
    let (lo, hi) = if min < max { (min, max) } else { (max, min) };
    let step = nice_step((hi - lo) / count as f64);
    let first = (lo / step).ceil() as i64;
    let last = (hi / step).floor() as i64;
    // multiply from integer index: avoids accumulated float drift
    let mut v: Vec<f64> = (first..=last).map(|i| i as f64 * step).collect();
    if min > max {
        v.reverse();
    }
    v
}

fn nice_step(raw: f64) -> f64 {
    let pow = 10f64.powf(raw.log10().floor());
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
pub fn time_ticks(min: f64, max: f64, count: usize) -> Vec<f64> {
    if !(min.is_finite() && max.is_finite()) || count == 0 || max <= min {
        return vec![];
    }
    let target = (max - min) / count as f64;
    let step = TIME_STEPS_MS
        .iter()
        .copied()
        .min_by(|a, b| (a - target).abs().total_cmp(&(b - target).abs()))
        .unwrap();
    let (first, last) = ((min / step).ceil() as i64, (max / step).floor() as i64);
    (first..=last).map(|i| i as f64 * step).collect()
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
    fn time_ticks_hourly() {
        let t = time_ticks(0.0, 6.0 * 3600e3, 6);
        assert_eq!(t.len(), 7);
        assert_eq!(t[1], 3600e3);
    }
}
