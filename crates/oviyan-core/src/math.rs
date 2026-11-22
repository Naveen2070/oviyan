//! The only place transcendental maths is called. Going through `libm` gives the same result on
//! every target (Linux, macOS, WASM); the platform libm can differ in the last digit.

pub fn log10(x: f64) -> f64 {
    libm::log10(x)
}

pub fn pow10(e: i32) -> f64 {
    libm::pow(10.0, e as f64)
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
    fn log10_of_1000_is_3_within_1e12() {
        assert!((log10(1000.0) - 3.0).abs() < 1e-12);
    }
}
