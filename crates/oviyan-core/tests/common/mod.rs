//! Shared helpers for integration tests.

/// Dumps the display list `bytes` and compares the text with `tests/golden/<name>.txt` (CRLF read
/// as LF). With `UPDATE_GOLDEN=1` (not on wasm32) it rewrites that file and writes the raw list to
/// `<name>.bin` (read by the web reader's conformance test), then passes. The bytes are not
/// compared: only the rounded text is guaranteed identical across platforms.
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
