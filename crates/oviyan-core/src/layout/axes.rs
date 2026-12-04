//! Y axis domain rules. The domain functions are total: any input gives finite ends with
//! `d0 < d1`, narrowed to f32 like the downsampling window.

use super::widen;
use crate::limits::MAX_TICKS;
use crate::math;
use crate::ticks::decade_exponent;

/// Share of the data span added on each side.
const PAD_SHARE: f64 = 0.05;

/// `(a, b)` as f32, if both stay finite and apart.
fn narrow((a, b): (f64, f64)) -> Option<(f32, f32)> {
    let (a, b) = (a as f32, b as f32);
    (a.is_finite() && b.is_finite() && a < b).then_some((a, b))
}

/// A usable domain around two finite values, in either order.
fn ordered(a: f64, b: f64) -> (f32, f32) {
    let (a, b) = (a.min(b), a.max(b));
    narrow(widen((a, b), f32::MAX.into()))
        .or_else(|| narrow(widen((a, a), f32::MAX.into())))
        .unwrap_or((0.0, 1.0))
}

/// The ends of `extent` in order, if both are finite.
fn finite_extent(extent: Option<(f32, f32)>) -> Option<(f64, f64)> {
    extent
        .filter(|(a, b)| a.is_finite() && b.is_finite())
        .map(|(a, b)| (a.min(b).into(), a.max(b).into()))
}

/// The y domain of a chart with one axis: the data padded by 5% (`(0, 1)` without data), a given
/// end replacing its side.
pub(crate) fn single_domain(
    extent: Option<(f32, f32)>,
    min: Option<f32>,
    max: Option<f32>,
) -> (f32, f32) {
    let min = min.filter(|v| v.is_finite()).map(f64::from);
    let max = max.filter(|v| v.is_finite()).map(f64::from);
    let (a, b) = match finite_extent(extent) {
        Some((a, b)) => {
            let pad = (b - a) * PAD_SHARE;
            let fits = ((a - pad) as f32).is_finite() && ((b + pad) as f32).is_finite();
            if fits {
                (a - pad, b + pad)
            } else {
                (a, b)
            }
        }
        None => (0.0, 1.0),
    };
    let (mut a, mut b) = (min.unwrap_or(a), max.unwrap_or(b));
    // a given end past the data: the other end moves onto it
    if a > b {
        if max.is_none() {
            b = a;
        } else {
            a = b;
        }
    }
    ordered(a, b)
}

/// The y domain of an axis that carries a bar: the data with 0 inside, exact (no pad), so bars grow
/// from the baseline in both directions. `(0, 1)` without data or when every value is 0; a given
/// end replaces its side.
pub(crate) fn bar_domain(
    extent: Option<(f32, f32)>,
    min: Option<f32>,
    max: Option<f32>,
) -> (f32, f32) {
    let min = min.filter(|v| v.is_finite()).map(f64::from);
    let max = max.filter(|v| v.is_finite()).map(f64::from);
    let (a, b) = finite_extent(extent).map_or((0.0, 0.0), |(a, b)| (a.min(0.0), b.max(0.0)));
    let (mut a, mut b) = (min.unwrap_or(a), max.unwrap_or(b));
    if a > b {
        if max.is_none() {
            b = a;
        } else {
            a = b;
        }
    }
    if a == 0.0 && b == 0.0 {
        (0.0, 1.0)
    } else {
        ordered(a, b)
    }
}

/// The number of rows used for `intervals`.
fn rows(intervals: usize) -> usize {
    intervals.clamp(2, MAX_TICKS)
}

/// The y domain of one of several axes, to be cut into `intervals` equal rows (2 to `MAX_TICKS`).
/// An end that is not given lands on a round 1, 2, 2.5 or 5 x 10^k step.
pub(crate) fn whole_rows(
    extent: Option<(f32, f32)>,
    min: Option<f32>,
    max: Option<f32>,
    intervals: usize,
) -> (f32, f32) {
    let n = rows(intervals) as f64;
    let min = min.filter(|v| v.is_finite()).map(f64::from);
    let max = max.filter(|v| v.is_finite()).map(f64::from);
    if let (Some(a), Some(b)) = (min, max) {
        return ordered(a, b);
    }
    let extent = finite_extent(extent);
    if extent.is_none() && min.is_none() && max.is_none() {
        return (0.0, 1.0);
    }
    let (lo, hi) = extent.unwrap_or((0.0, 1.0));
    let (a, b) = widen((lo, hi), f32::MAX.into());
    let pad = (b - a) * PAD_SHARE;
    let (mut a, mut b) = (a - pad, b + pad);
    // padding alone never takes an axis across zero
    if lo >= 0.0 && a < 0.0 && b > 0.0 {
        a = 0.0;
    }
    if hi <= 0.0 && b > 0.0 && a < 0.0 {
        b = 0.0;
    }
    // a given end with all the data on its far side: unit rows away from it
    let unit = |end: f64| (end.abs() * 1e-6).max(1.0) * n;
    let beyond = match (min, max) {
        (Some(m), _) if b <= m => Some((m, m + unit(m))),
        (_, Some(m)) if a >= m => Some((m - unit(m), m)),
        _ => None,
    };
    let found = match beyond {
        Some(d) => narrow(d),
        None => {
            let (near, far) = (min.unwrap_or(a), max.unwrap_or(b));
            steps((far - near) / n).find_map(|s| {
                let (d0, d1) = match (min, max) {
                    (Some(m), _) => (m, m + n * s),
                    (_, Some(m)) => (m - n * s, m),
                    _ => {
                        let t = (a / s).floor() * s;
                        (t, t + n * s)
                    }
                };
                let slack = s * 1e-9;
                let covers =
                    (max.is_some() || d1 >= b - slack) && (min.is_some() || d0 <= a + slack);
                narrow((d0, d1)).filter(|_| covers)
            })
        }
    };
    // extreme magnitudes: no round step fits in f32
    found.unwrap_or_else(|| ordered(min.unwrap_or(lo), max.unwrap_or(hi)))
}

/// Up to twelve 1, 2, 2.5, 5 x 10^k values, ascending from the largest one not above `x`; none
/// unless `x` is finite and positive.
fn steps(x: f64) -> impl Iterator<Item = f64> {
    let e = decade_exponent(x);
    let usable = x.is_finite() && x > 0.0;
    (e..e.saturating_add(6))
        .flat_map(|k| {
            let p = math::pow10(k);
            // each value with the one after it
            [
                (p, 2.0 * p),
                (2.0 * p, 2.5 * p),
                (2.5 * p, 5.0 * p),
                (5.0 * p, 10.0 * p),
            ]
        })
        .filter(move |&(s, _)| usable && s.is_finite() && s > 0.0)
        .skip_while(move |&(_, next)| next <= x)
        .map(|(s, _)| s)
        .take(12)
}

/// `intervals + 1` values from `d0` to `d1`, evenly spaced.
pub(crate) fn row_ticks((d0, d1): (f32, f32), intervals: usize) -> Vec<f64> {
    let n = rows(intervals);
    let (a, span) = (f64::from(d0), f64::from(d1) - f64::from(d0));
    (0..=n).map(|i| a + span * i as f64 / n as f64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn ok((a, b): (f32, f32)) -> bool {
        a.is_finite() && b.is_finite() && a < b
    }

    #[test]
    fn bar_domain_includes_zero_and_is_exact() {
        assert_eq!(bar_domain(Some((2.0, 9.0)), None, None), (0.0, 9.0));
        assert_eq!(bar_domain(Some((-9.0, -2.0)), None, None), (-9.0, 0.0));
        assert_eq!(bar_domain(Some((-3.0, 7.0)), None, None), (-3.0, 7.0));
    }

    #[test]
    fn bar_domain_flat_or_empty_is_zero_to_one() {
        assert_eq!(bar_domain(Some((0.0, 0.0)), None, None), (0.0, 1.0));
        assert_eq!(bar_domain(None, None, None), (0.0, 1.0));
        assert_eq!(bar_domain(Some((f32::NAN, 1.0)), None, None), (0.0, 1.0));
    }

    #[test]
    fn bar_domain_given_ends_win_per_end() {
        assert_eq!(bar_domain(Some((2.0, 9.0)), Some(-1.0), None), (-1.0, 9.0));
        assert_eq!(bar_domain(Some((2.0, 9.0)), None, Some(5.0)), (0.0, 5.0));
        // a given end past the data moves the other end onto it
        let d = bar_domain(Some((2.0, 9.0)), Some(20.0), None);
        assert!(ok(d) && d.0 <= 20.0 && d.1 >= 20.0, "{d:?}");
    }

    fn rows(lo: f32, hi: f32, min: Option<f32>, max: Option<f32>) -> (f32, f32) {
        whole_rows(Some((lo, hi)), min, max, 5)
    }

    #[test]
    fn rows_round_outward() {
        assert_eq!(rows(219.0, 237.0, None, None), (215.0, 240.0));
        assert_eq!(rows(1.0, 7.0, None, None), (0.0, 10.0));
        assert_eq!(rows(0.0, 7.0, None, None), (0.0, 10.0));
        assert_eq!(rows(-7.0, -1.0, None, None), (-8.0, 2.0));
    }

    /// A round data end must not push the axis to more than twice the data.
    #[test]
    fn rows_use_quarter_steps() {
        assert_eq!(rows(0.0, 100.0, None, None), (0.0, 125.0));
        assert_eq!(rows(0.0, 10.0, None, None), (0.0, 12.5));
        assert_eq!(rows(0.0, 1000.0, None, None), (0.0, 1250.0));
    }

    #[test]
    fn rows_without_data() {
        assert_eq!(whole_rows(None, None, None, 5), (0.0, 1.0));
    }

    #[test]
    fn rows_flat_signal() {
        assert_eq!(rows(230.0, 230.0, None, None), (229.0, 231.5));
        assert_eq!(rows(0.0, 0.0, None, None), (0.0, 1.0));
    }

    #[test]
    fn rows_min_given() {
        assert_eq!(rows(219.0, 237.0, Some(0.0), None), (0.0, 250.0));
    }

    #[test]
    fn rows_max_given() {
        assert_eq!(rows(219.0, 237.0, None, Some(300.0)), (200.0, 300.0));
    }

    #[test]
    fn rows_both_given() {
        let d = rows(1.0, 7.0, Some(0.0), Some(12.0));
        assert_eq!(d, (0.0, 12.0));
        let t = row_ticks(d, 5);
        for (got, want) in t.iter().zip([0.0, 2.4, 4.8, 7.2, 9.6, 12.0]) {
            assert!((got - want).abs() < 1e-6, "{t:?}");
        }
        assert_eq!(t.len(), 6);
    }

    #[test]
    fn rows_end_beyond_data() {
        assert_eq!(rows(1.0, 7.0, Some(500.0), None), (500.0, 505.0));
        assert_eq!(rows(1.0, 7.0, None, Some(-500.0)), (-505.0, -500.0));
        let d = whole_rows(None, Some(5.0), None, 5);
        assert_eq!(d.0, 5.0);
        assert!(ok(d), "{d:?}");
    }

    #[test]
    fn rows_extremes() {
        let max = f32::MAX;
        for d in [
            rows(-max, max, None, None),
            rows(max, max, None, None),
            rows(-max, -max, None, None),
            rows(1.0, 7.0, Some(1e30), None),
            rows(1.0, 7.0, None, Some(-1e30)),
            rows(1.0, 7.0, Some(max), None),
            rows(1.0, 7.0, Some(f32::NAN), Some(f32::INFINITY)),
            rows(1e-40, 2e-40, None, None),
            rows(1.0, 7.0, Some(3.0), Some(3.0)),
        ] {
            assert!(ok(d), "{d:?}");
        }
        for n in [0, 1, 2, 64, usize::MAX] {
            let d = whole_rows(Some((-3.0, 9.0)), None, None, n);
            assert!(ok(d), "{n}: {d:?}");
            let t = row_ticks(d, n);
            assert_eq!(t.len(), n.clamp(2, MAX_TICKS) + 1);
            assert!(t.iter().all(|v| v.is_finite()));
        }
    }

    proptest! {
        #[test]
        fn rows_cover_the_data(a in -1e12f32..1e12, b in -1e12f32..1e12, n in 2usize..=64) {
            let (lo, hi) = (a.min(b), a.max(b));
            let d = whole_rows(Some((lo, hi)), None, None, n);
            prop_assert!(ok(d), "{:?}", d);
            prop_assert!(d.0 <= lo && d.1 >= hi, "{} {} {:?}", lo, hi, d);
        }

        #[test]
        fn rows_are_total(
            ext in prop::option::of((any::<f32>(), any::<f32>())),
            min in prop::option::of(any::<f32>()),
            max in prop::option::of(any::<f32>()),
            n in any::<usize>(),
        ) {
            let d = whole_rows(ext, min, max, n);
            prop_assert!(ok(d), "{:?}", d);
            let s = single_domain(ext, min, max);
            prop_assert!(ok(s), "{:?}", s);
        }
    }

    #[test]
    fn single_one_end() {
        assert_eq!(
            single_domain(Some((0.0, 10.0)), Some(0.0), None),
            (0.0, 10.5)
        );
        let d = single_domain(Some((1.0, 7.0)), None, Some(-5.0));
        assert!(ok(d) && (d.1 + 5.0).abs() <= 0.5, "{d:?}");
    }
}
