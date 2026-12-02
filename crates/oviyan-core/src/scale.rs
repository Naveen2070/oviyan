//! Scales map a data domain to a pixel range. Time scale = Linear over epoch ms (ticks: `ticks::time_ticks`).

use crate::error::ConfigError;
use crate::math;

#[derive(Clone, Copy, Debug)]
pub struct Linear {
    pub d0: f64,
    pub d1: f64,
    pub r0: f64,
    pub r1: f64,
}

impl Linear {
    pub fn map(&self, v: f64) -> f64 {
        let span = self.d1 - self.d0;
        if span == 0.0 {
            return self.r0;
        }
        self.r0 + (v - self.d0) / span * (self.r1 - self.r0)
    }
    pub fn invert(&self, p: f64) -> f64 {
        let span = self.r1 - self.r0;
        if span == 0.0 {
            return self.d0;
        }
        self.d0 + (p - self.r0) / span * (self.d1 - self.d0)
    }
}

/// Log scale (base 10). Domain must be strictly positive; non-positive inputs map to NaN.
#[derive(Clone, Copy, Debug)]
pub struct Log(pub Linear);

impl Log {
    pub fn new(d0: f64, d1: f64, r0: f64, r1: f64) -> Result<Self, ConfigError> {
        if !(d0.is_finite() && d1.is_finite() && d0 > 0.0 && d1 > 0.0) {
            return Err(ConfigError::InvalidLogDomain);
        }
        Ok(Log(Linear {
            d0: math::log10(d0),
            d1: math::log10(d1),
            r0,
            r1,
        }))
    }
    pub fn map(&self, v: f64) -> f64 {
        if v > 0.0 {
            self.0.map(math::log10(v))
        } else {
            f64::NAN
        }
    }
    pub fn invert(&self, p: f64) -> f64 {
        math::pow10f(self.0.invert(p))
    }
}

/// Band scale for bar charts: `n` bands filling [r0, r1] exactly, with fractional `padding` (0..1)
/// between neighbours only. A single band fills the whole range.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    n: usize,
    r0: f64,
    r1: f64,
    padding: f64,
}

impl Band {
    pub fn new(n: usize, r0: f64, r1: f64, padding: f64) -> Result<Self, ConfigError> {
        if !(r0.is_finite()
            && r1.is_finite()
            && padding.is_finite()
            && (0.0..1.0).contains(&padding))
        {
            return Err(ConfigError::InvalidBandPadding);
        }
        Ok(Band { n, r0, r1, padding })
    }
    fn step(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        (self.r1 - self.r0) / (self.n as f64 - self.padding)
    }
    pub fn bandwidth(&self) -> f64 {
        self.step() * (1.0 - self.padding)
    }
    /// Left edge of band `i`.
    pub fn start(&self, i: usize) -> f64 {
        self.r0 + self.step() * i as f64
    }
    /// Band index containing pixel `p`, if any (used for bar hit-testing).
    pub fn index_at(&self, p: f64) -> Option<usize> {
        let step = self.step();
        if self.n == 0 || step <= 0.0 || p < self.r0 {
            return None;
        }
        let i = ((p - self.r0) / step) as usize;
        (i < self.n && p <= self.start(i) + self.bandwidth()).then_some(i)
    }
}

/// Snaps a hairline coordinate to the device pixel grid so 1 css px lines render crisp. Odd device
/// widths sit on pixel centres, even widths on pixel edges. Non-finite input is returned unchanged.
/// Apply to axis and grid lines only, never to data polylines.
pub fn snap_hairline(v: f32, stroke_css: f32, dpr: f32) -> f32 {
    if !(v.is_finite() && stroke_css.is_finite() && dpr.is_finite() && dpr > 0.0) {
        return v;
    }
    let device_width = (stroke_css * dpr).round().max(1.0);
    if device_width % 2.0 == 1.0 {
        ((v * dpr).floor() + 0.5) / dpr
    } else {
        (v * dpr).round() / dpr
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_roundtrip_and_flipped_range() {
        let s = Linear {
            d0: 0.0,
            d1: 10.0,
            r0: 100.0,
            r1: 0.0,
        }; // y axis: flipped
        assert_eq!(s.map(0.0), 100.0);
        assert_eq!(s.map(10.0), 0.0);
        assert_eq!(s.invert(s.map(3.0)), 3.0);
        assert_eq!(
            Linear {
                d0: 1.0,
                d1: 1.0,
                r0: 5.0,
                r1: 9.0
            }
            .map(1.0),
            5.0
        ); // zero span
    }

    #[test]
    fn log_decades() {
        let s = Log::new(1.0, 1000.0, 0.0, 300.0).unwrap();
        assert!((s.map(10.0) - 100.0).abs() < 1e-9);
        assert!(s.map(-1.0).is_nan());
        assert_eq!(
            Log::new(0.0, 10.0, 0.0, 1.0).unwrap_err(),
            ConfigError::InvalidLogDomain
        );
        assert!(Log::new(f64::NAN, 10.0, 0.0, 1.0).is_err());
    }

    #[test]
    fn band_geometry() {
        let b = Band::new(4, 0.0, 100.0, 0.0).unwrap();
        assert_eq!(b.bandwidth(), 25.0);
        assert_eq!(b.start(2), 50.0);
        assert_eq!(b.index_at(60.0), Some(2));
        assert_eq!(b.index_at(100.1), None);
        let p = Band::new(2, 0.0, 100.0, 0.2).unwrap();
        assert!(p.bandwidth() < p.start(1) - p.start(0)); // gap exists
    }

    #[test]
    fn band_new_validates() {
        for bad in [1.0, f64::NAN, -0.1, 1.5] {
            assert_eq!(
                Band::new(3, 0.0, 10.0, bad).unwrap_err(),
                ConfigError::InvalidBandPadding
            );
        }
        assert!(Band::new(3, f64::NAN, 10.0, 0.2).is_err());
        assert!(Band::new(3, 0.0, f64::INFINITY, 0.2).is_err());
        assert!(Band::new(0, 0.0, 10.0, 0.2).is_ok());
    }

    #[test]
    fn band_total_span_is_exact() {
        for n in 1..=5usize {
            let b = Band::new(n, 10.0, 110.0, 0.2).unwrap();
            assert!(
                (b.start(n - 1) + b.bandwidth() - 110.0).abs() < 1e-9,
                "n={n}"
            );
        }
        // a single bar fills the range
        let one = Band::new(1, 0.0, 100.0, 0.2).unwrap();
        assert!((one.bandwidth() - 100.0).abs() < 1e-9);
    }

    #[test]
    fn snap_hairline_cases() {
        assert_eq!(snap_hairline(10.3, 1.0, 1.0), 10.5);
        assert_eq!(snap_hairline(10.3, 1.0, 2.0), 10.5);
        assert_eq!(snap_hairline(10.0, 1.0, 1.5), 10.0);
        assert!((snap_hairline(10.3, 1.0, 3.0) - 30.5 / 3.0).abs() < 1e-6);
        assert!(snap_hairline(f32::NAN, 1.0, 1.0).is_nan());
        assert_eq!(snap_hairline(10.3, 1.0, 0.0), 10.3); // invalid dpr: unchanged
    }
}
