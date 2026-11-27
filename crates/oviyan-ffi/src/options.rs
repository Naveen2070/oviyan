//! Decoder for the options blob (`docs/web-api.md`): little-endian `(tag u16, length u32, value)`
//! records. Unknown tags are skipped, a repeated tag keeps the last record, and any error applies
//! nothing.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use oviyan_core::layout::ChartConfig;
use oviyan_core::ConfigError;

/// Series colour, `u32` as `0xRRGGBBAA`. Tags are never reused or renumbered.
const TAG_SERIES_COLOR: u16 = 1;

/// Applies every record of `blob` on top of `cfg`, or leaves `cfg` untouched on error.
pub(crate) fn decode(blob: &[u8], cfg: &mut ChartConfig) -> Result<(), ConfigError> {
    use ConfigError::{OptionsBadValue, OptionsTruncated};
    let mut out = cfg.clone();
    let mut rest = blob;
    while !rest.is_empty() {
        let (tag, after) = rest.split_first_chunk::<2>().ok_or(OptionsTruncated)?;
        let (len, after) = after.split_first_chunk::<4>().ok_or(OptionsTruncated)?;
        let len = u32::from_le_bytes(*len) as usize;
        let (value, after) = after.split_at_checked(len).ok_or(OptionsTruncated)?;
        rest = after;
        if u16::from_le_bytes(*tag) == TAG_SERIES_COLOR {
            let v = value.try_into().map_err(|_| OptionsBadValue)?;
            out.line_rgba = u32::from_le_bytes(v);
        }
    }
    *cfg = out;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const DEFAULT_RGBA: u32 = 0x2C5282FF;

    fn record(tag: u16, value: &[u8]) -> Vec<u8> {
        let mut b = tag.to_le_bytes().to_vec();
        b.extend((value.len() as u32).to_le_bytes());
        b.extend_from_slice(value);
        b
    }

    fn color(rgba: u32) -> Vec<u8> {
        record(1, &rgba.to_le_bytes())
    }

    fn run(blob: &[u8]) -> (Result<(), ConfigError>, u32) {
        let mut cfg = ChartConfig::default();
        let r = decode(blob, &mut cfg);
        (r, cfg.line_rgba)
    }

    #[test]
    fn empty_blob_keeps_defaults() {
        assert_eq!(run(&[]), (Ok(()), DEFAULT_RGBA));
    }

    #[test]
    fn color_is_applied() {
        let b = color(0x11223344);
        assert_eq!(b, [1, 0, 4, 0, 0, 0, 0x44, 0x33, 0x22, 0x11]);
        assert_eq!(run(&b), (Ok(()), 0x11223344));
    }

    #[test]
    fn short_header_is_truncated() {
        assert_eq!(
            run(&[1, 0, 4, 0, 0]),
            (Err(ConfigError::OptionsTruncated), DEFAULT_RGBA)
        );
    }

    #[test]
    fn length_past_end_is_truncated() {
        for len in [5u32, u32::MAX] {
            let mut b = color(0);
            b[2..6].copy_from_slice(&len.to_le_bytes());
            assert_eq!(
                run(&b),
                (Err(ConfigError::OptionsTruncated), DEFAULT_RGBA),
                "{len}"
            );
        }
    }

    #[test]
    fn wrong_length_is_bad_value() {
        assert_eq!(
            run(&record(1, &[0; 3])),
            (Err(ConfigError::OptionsBadValue), DEFAULT_RGBA)
        );
    }

    #[test]
    fn unknown_tag_is_skipped() {
        let b = [record(999, &[7; 9]), color(0xAABBCCDD)].concat();
        assert_eq!(run(&b), (Ok(()), 0xAABBCCDD));
    }

    #[test]
    fn repeated_tag_keeps_last() {
        let b = [color(1), color(2)].concat();
        assert_eq!(run(&b), (Ok(()), 2));
    }

    #[test]
    fn error_applies_nothing() {
        let b = [color(0x11223344), vec![1, 0, 4]].concat();
        assert_eq!(run(&b), (Err(ConfigError::OptionsTruncated), DEFAULT_RGBA));
    }

    /// The web encoder compares its bytes with these files. `UPDATE_GOLDEN=1` rewrites them.
    #[test]
    fn fixtures_match() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/options");
        for (name, bytes) in [("empty", Vec::new()), ("color", color(DEFAULT_RGBA))] {
            let path = format!("{dir}/{name}.bin");
            if std::env::var_os("UPDATE_GOLDEN").is_some_and(|v| v == "1") {
                std::fs::create_dir_all(dir).expect("fixture dir");
                std::fs::write(&path, &bytes).expect("write fixture");
            }
            assert_eq!(std::fs::read(&path).expect("fixture"), bytes, "{name}");
        }
    }

    proptest! {
        #[test]
        fn decoding_never_panics(blob in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = run(&blob);
        }
    }
}
