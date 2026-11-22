//! Scales map a data domain to a pixel range. Time scale = Linear over epoch ms (see `ticks::time_ticks`).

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
    pub fn new(d0: f64, d1: f64, r0: f64, r1: f64) -> Option<Self> {
        (d0 > 0.0 && d1 > 0.0).then(|| {
            Log(Linear {
                d0: d0.log10(),
                d1: d1.log10(),
                r0,
                r1,
            })
        })
    }
    pub fn map(&self, v: f64) -> f64 {
        if v > 0.0 {
            self.0.map(v.log10())
        } else {
            f64::NAN
        }
    }
    pub fn invert(&self, p: f64) -> f64 {
        10f64.powf(self.0.invert(p))
    }
}

/// Band scale for bar charts: `n` equal bands in [r0, r1] with fractional `padding` (0..1) between them.
#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub n: usize,
    pub r0: f64,
    pub r1: f64,
    pub padding: f64,
}

impl Band {
    fn step(&self) -> f64 {
        if self.n == 0 {
            return 0.0;
        }
        (self.r1 - self.r0) / (self.n as f64 - self.padding).max(1.0)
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
        assert!(Log::new(0.0, 10.0, 0.0, 1.0).is_none());
    }

    #[test]
    fn band_geometry() {
        let b = Band {
            n: 4,
            r0: 0.0,
            r1: 100.0,
            padding: 0.0,
        };
        assert_eq!(b.bandwidth(), 25.0);
        assert_eq!(b.start(2), 50.0);
        assert_eq!(b.index_at(60.0), Some(2));
        assert_eq!(b.index_at(100.1), None);
        let p = Band {
            n: 2,
            r0: 0.0,
            r1: 100.0,
            padding: 0.2,
        };
        assert!(p.bandwidth() < p.start(1) - p.start(0)); // gap exists
    }
}
