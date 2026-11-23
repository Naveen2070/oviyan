//! Shared helpers for integration tests.

/// Compares `actual` with `tests/golden/<name>.txt` (`\r\n` read as `\n`). With
/// `UPDATE_GOLDEN=1` (not on wasm32) it rewrites the file instead and passes.
macro_rules! assert_golden {
    ($name:literal, $actual:expr) => {{
        let actual: &str = &$actual;
        let update = cfg!(not(target_arch = "wasm32"))
            && std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1");
        if update {
            let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/golden/", $name, ".txt");
            std::fs::write(path, actual).expect("write golden");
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
