//! The only place transcendental maths is called. Going through `libm` gives the same result on
//! every target (Linux, macOS, WASM); the platform libm can differ in the last digit.

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}

pub fn log10(x: f64) -> f64 {
    libm::log10(x)
}

/// 10^e as the correctly rounded double for every |e| <= 22 (built from exact multiplication and one
/// division, no libm), and via libm beyond that.
pub fn pow10(e: i32) -> f64 {
    if (0..=22).contains(&e) {
        (0..e).fold(1.0, |acc, _| acc * 10.0)
    } else if (-22..0).contains(&e) {
        1.0 / pow10(-e)
    } else {
        libm::pow(10.0, e as f64)
    }
}

/// 10^e for a fractional exponent (log-scale inversion).
pub fn pow10f(e: f64) -> f64 {
    libm::pow(10.0, e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pow10_is_exact_for_integer_exponents() {
        let table = [
            1.0, 10.0, 100.0, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
        ];
        for (k, want) in table.iter().enumerate() {
            assert_eq!(pow10(k as i32), *want, "10^{k}");
        }
    }

    #[test]
    fn pow10_negative_matches_literals() {
        assert_eq!(pow10(-1), 1e-1);
        assert_eq!(pow10(-3), 1e-3);
        assert_eq!(pow10(-6), 1e-6);
    }

    #[test]
    fn log10_of_1000_is_3_within_1e12() {
        assert!((log10(1000.0) - 3.0).abs() < 1e-12);
    }
}
