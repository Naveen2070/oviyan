//! The x positions of a series: a stored slice, or an evenly spaced run kept as three numbers.

use crate::error::ConfigError;

/// Finite, non-decreasing x values. `Regular` is `x0 + i * dx` for `i < n`, so a 5M-point series
/// with evenly spaced x needs no 40 MB array. Both forms give the same values to every reader
/// here; `Regular` is just not stored.
#[derive(Clone, Copy, Debug)]
pub enum Xs<'a> {
    Slice(&'a [f64]),
    Regular { x0: f64, dx: f64, n: usize },
}

impl<'a> From<&'a [f64]> for Xs<'a> {
    fn from(x: &'a [f64]) -> Self {
        Xs::Slice(x)
    }
}

impl<'a> From<&'a Vec<f64>> for Xs<'a> {
    fn from(x: &'a Vec<f64>) -> Self {
        Xs::Slice(x)
    }
}

impl<'a, const N: usize> From<&'a [f64; N]> for Xs<'a> {
    fn from(x: &'a [f64; N]) -> Self {
        Xs::Slice(x)
    }
}

impl<'a> Xs<'a> {
    pub fn len(&self) -> usize {
        match *self {
            Xs::Slice(s) => s.len(),
            Xs::Regular { n, .. } => n,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The i-th x, or `None` past the end.
    pub fn get(&self, i: usize) -> Option<f64> {
        match *self {
            Xs::Slice(s) => s.get(i).copied(),
            Xs::Regular { x0, dx, n } => (i < n).then_some(x0 + i as f64 * dx),
        }
    }

    pub fn first(&self) -> Option<f64> {
        self.get(0)
    }

    pub fn last(&self) -> Option<f64> {
        self.get(self.len().checked_sub(1)?)
    }

    /// The first `n` values (all of them when `n >= len`).
    pub fn truncate(self, n: usize) -> Xs<'a> {
        match self {
            Xs::Slice(s) => Xs::Slice(s.get(..n).unwrap_or(s)),
            Xs::Regular { x0, dx, n: m } => Xs::Regular {
                x0,
                dx,
                n: m.min(n),
            },
        }
    }

    /// How many values are below `t` (or at most `t` with `or_equal`), which is also the index of
    /// the first one that is not, as x is sorted. One body for both forms and both tests.
    pub fn count_below(&self, t: f64, or_equal: bool) -> usize {
        let below = |v: f64| v < t || (or_equal && v == t);
        match *self {
            Xs::Slice(s) => s.partition_point(|&v| below(v)),
            Xs::Regular { x0, dx, n } => {
                let (mut lo, mut hi) = (0, n);
                while lo < hi {
                    let mid = lo + (hi - lo) / 2;
                    if below(x0 + mid as f64 * dx) {
                        lo = mid + 1;
                    } else {
                        hi = mid;
                    }
                }
                lo
            }
        }
    }

    /// The stored values, or `None` for an evenly spaced run.
    pub fn as_slice(&self) -> Option<&'a [f64]> {
        match *self {
            Xs::Slice(s) => Some(s),
            Xs::Regular { .. } => None,
        }
    }

    /// `UnsortedX` unless every x is finite and non-decreasing. A slice is checked in O(n); a
    /// run in O(1): it is valid when its step is positive and finite and its last value is finite.
    pub fn validate(&self) -> Result<(), ConfigError> {
        let ok = match *self {
            Xs::Slice(s) => s.iter().all(|v| v.is_finite()) && s.is_sorted(),
            Xs::Regular { x0, dx, .. } => {
                x0.is_finite() && dx > 0.0 && self.last().is_none_or(f64::is_finite)
            }
        };
        if ok {
            Ok(())
        } else {
            Err(ConfigError::UnsortedX)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dense(x0: f64, dx: f64, n: usize) -> Vec<f64> {
        (0..n).map(|i| x0 + i as f64 * dx).collect()
    }

    #[test]
    fn a_run_reads_like_its_slice() {
        let (x0, dx, n) = (1_700_000_000_000.0, 60_000.0, 1000);
        let d = dense(x0, dx, n);
        let (r, s) = (Xs::Regular { x0, dx, n }, Xs::Slice(&d));
        assert_eq!(
            (r.len(), r.first(), r.last()),
            (s.len(), s.first(), s.last())
        );
        assert_eq!((r.get(n), s.get(n)), (None, None));
        for t in [x0 - 1.0, x0, x0 + 0.5 * dx, d[500], d[999], d[999] + 1.0] {
            assert_eq!(r.count_below(t, false), s.count_below(t, false));
            assert_eq!(r.count_below(t, true), s.count_below(t, true));
        }
        assert!(r.validate().is_ok() && s.validate().is_ok());
    }

    #[test]
    fn truncate_clamps() {
        let r = Xs::Regular {
            x0: 0.0,
            dx: 1.0,
            n: 10,
        };
        assert_eq!((r.truncate(4).len(), r.truncate(99).len()), (4, 10));
        let d = dense(0.0, 1.0, 10);
        assert_eq!(
            (
                Xs::Slice(&d).truncate(4).len(),
                Xs::Slice(&d).truncate(99).len()
            ),
            (4, 10)
        );
    }

    #[test]
    fn a_bad_run_is_unsorted() {
        for (x0, dx) in [
            (0.0, 0.0),
            (0.0, -1.0),
            (0.0, f64::NAN),
            (f64::NAN, 1.0),
            (0.0, f64::INFINITY),
            (f64::MAX, f64::MAX),
        ] {
            assert!(
                Xs::Regular { x0, dx, n: 3 }.validate().is_err(),
                "{x0} {dx}"
            );
        }
        assert!(
            Xs::Regular {
                x0: 0.0,
                dx: 1.0,
                n: 0
            }
            .validate()
            .is_ok()
        );
    }

    mod same_as_slice {
        use super::*;
        use crate::dl::Builder;
        use crate::downsample::{LineMode, Pyramid, Window, query, scan};
        use crate::layout::ChartConfig;
        use crate::layout::line::{LineScratch, build_line};
        use crate::text::FixedWidth;
        use proptest::prelude::*;

        proptest! {
            #[test]
            fn scan_query_and_layout_match(
                x0 in -1.0e6f64..1.0e6,
                dx in prop_oneof![Just(1.0), Just(0.25), 0.001f64..1000.0],
                y in prop::collection::vec(prop_oneof![9 => -1.0e3f32..1.0e3, 1 => Just(f32::NAN)], 1..600),
                a in -0.2f64..1.2,
                span in 0.001f64..1.5,
                width in 1usize..300,
            ) {
                let n = y.len();
                let run = Xs::Regular { x0, dx, n };
                let d = dense(x0, dx, n);
                let full = dx * n as f64;
                let (w0, w1) = (x0 + a * full, x0 + (a + span) * full);
                let w = Window { x0: w0, x1: w1, width_px: width, height_px: 100.0, y_min: -1e3, y_max: 1e3, ox: 0.0, oy: 0.0 };
                for mode in [LineMode::MinMax, LineMode::M4] {
                    let (mut o1, mut b1, mut o2, mut b2) = (vec![], vec![], vec![], vec![]);
                    let n1 = scan(run, &y, &w, mode, &mut o1, &mut b1);
                    let n2 = scan(&d, &y, &w, mode, &mut o2, &mut b2);
                    prop_assert_eq!((n1, &o1, &b1), (n2, &o2, &b2));
                    let p = Pyramid::new(&y);
                    let n3 = query(&p, run, &y, &w, mode, &mut o1, &mut b1);
                    let n4 = query(&p, &d, &y, &w, mode, &mut o2, &mut b2);
                    prop_assert_eq!((n3, &o1, &b1), (n4, &o2, &b2));
                }
                let cfg = ChartConfig { x_domain: Some((w0, w1)), ..Default::default() };
                let lay = |x: Xs| {
                    let (mut sc, mut b) = (LineScratch::default(), Builder::new());
                    build_line(&cfg, x, &y, None, &FixedWidth::default(), &mut sc, &mut b).unwrap();
                    b.finish().to_owned()
                };
                prop_assert_eq!(lay(run), lay(Xs::Slice(&d)));
            }
        }
    }
}
