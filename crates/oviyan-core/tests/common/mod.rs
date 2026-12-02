//! Shared helpers for integration tests.

/// Dumps the display list `bytes` and compares the text with `tests/golden/<name>.txt` (CRLF read
/// as LF). With `UPDATE_GOLDEN=1` (not on wasm32) it rewrites that file and writes the raw list to
/// `<name>.bin` (read by the web reader's conformance test), then passes. The bytes are not
/// compared: only the rounded text is guaranteed identical across platforms.
#[allow(unused_macros)]
macro_rules! assert_golden {
    ($name:literal, $bytes:expr) => {{
        let bytes: Vec<u8> = $bytes;
        let actual = oviyan_core::dl::dump(&bytes).expect("decodable list");
        let update = cfg!(not(target_arch = "wasm32"))
            && std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1");
        if update {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/", $name);
            std::fs::write(format!("{path}.txt"), &actual).expect("write golden");
            std::fs::write(format!("{path}.bin"), &bytes).expect("write golden bytes");
        } else {
            let want = include_str!(concat!("golden/", $name, ".txt")).replace("\r\n", "\n");
            assert!(
                actual == want,
                "golden {} differs; regenerate with UPDATE_GOLDEN=1\n--- want\n{}--- got\n{}",
                $name,
                want,
                actual
            );
        }
    }};
}

/// Offset tables for time axis tests: rows of (start instant, offset ms); the offset of the last
/// row whose start is at or before the instant applies.
#[allow(dead_code)]
pub struct Table(pub &'static [(f64, f64)]);

impl oviyan_core::timefmt::OffsetSource for Table {
    fn offset_ms(&self, utc_ms: f64) -> f64 {
        self.0
            .iter()
            .rev()
            .find(|(start, _)| *start <= utc_ms)
            .map_or(0.0, |&(_, off)| off)
    }
}

#[allow(dead_code)]
pub const UTC_TABLE: Table = Table(&[(f64::NEG_INFINITY, 0.0)]);
#[allow(dead_code)]
pub const IST_TABLE: Table = Table(&[(f64::NEG_INFINITY, 19_800_000.0)]);
/// New York 2026: EDT from 2026-03-08T07:00Z, EST again from 2026-11-01T06:00Z.
#[allow(dead_code)]
pub const NY_TABLE: Table = Table(&[
    (f64::NEG_INFINITY, -18_000_000.0),
    (1_772_953_200_000.0, -14_400_000.0),
    (1_793_512_800_000.0, -18_000_000.0),
]);
/// A 30 minute shift at 2026-01-01T12:00Z.
#[allow(dead_code)]
pub const HALF_TABLE: Table =
    Table(&[(f64::NEG_INFINITY, 0.0), (1_767_268_800_000.0, 1_800_000.0)]);

/// A UTC instant as epoch milliseconds.
#[allow(dead_code)]
pub fn iso(y: i64, mo: u32, d: u32, h: u32, mi: u32) -> f64 {
    ((oviyan_core::timefmt::days_from_civil(y, mo, d) * 86_400 + i64::from(h * 3600 + mi * 60))
        * 1000) as f64
}
