//! Decoder for the options blob (`docs/web-api.md`): little-endian `(tag u16, length u32, value)`
//! records. Unknown tags are skipped, a repeated tag keeps the last record (series records add up
//! instead), and any error applies nothing.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use oviyan_core::layout::ChartConfig;
use oviyan_core::ConfigError;

/// Series colour, `u32` as `0xRRGGBBAA`. Tags are never reused or renumbered.
const TAG_SERIES_COLOR: u16 = 1;
/// One series, in series order: `u8` flags, `u32` colour, then the name in UTF-8.
const TAG_SERIES: u16 = 2;
/// Points allowed over all series, `u32`.
const TAG_MAX_POINTS: u16 = 3;

const FLAG_HAS_COLOR: u8 = 1;
const FLAG_BAR: u8 = 2;

/// What the blob says about one series; its data crosses separately.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SeriesMeta {
    pub rgba: Option<u32>,
    pub bar: bool,
    pub name: String,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Options {
    pub cfg: ChartConfig,
    pub series: Vec<SeriesMeta>,
}

fn series_record(value: &[u8]) -> Option<SeriesMeta> {
    let (&flags, rest) = value.split_first()?;
    let (rgba, name) = rest.split_first_chunk::<4>()?;
    if flags & !(FLAG_HAS_COLOR | FLAG_BAR) != 0 {
        return None;
    }
    Some(SeriesMeta {
        rgba: (flags & FLAG_HAS_COLOR != 0).then(|| u32::from_le_bytes(*rgba)),
        bar: flags & FLAG_BAR != 0,
        name: std::str::from_utf8(name).ok()?.to_owned(),
    })
}

/// Applies every record of `blob` on top of `options`, or leaves them untouched on error.
pub(crate) fn decode(blob: &[u8], options: &mut Options) -> Result<(), ConfigError> {
    use ConfigError::{OptionsBadValue, OptionsTruncated};
    let word = |value: &[u8]| {
        let bytes = value.try_into().map_err(|_| OptionsBadValue)?;
        Ok::<_, ConfigError>(u32::from_le_bytes(bytes))
    };
    let mut out = options.clone();
    let mut rest = blob;
    while !rest.is_empty() {
        let (tag, after) = rest.split_first_chunk::<2>().ok_or(OptionsTruncated)?;
        let (len, after) = after.split_first_chunk::<4>().ok_or(OptionsTruncated)?;
        let len = u32::from_le_bytes(*len) as usize;
        let (value, after) = after.split_at_checked(len).ok_or(OptionsTruncated)?;
        rest = after;
        match u16::from_le_bytes(*tag) {
            TAG_SERIES_COLOR => out.cfg.line_rgba = word(value)?,
            TAG_SERIES => out
                .series
                .push(series_record(value).ok_or(OptionsBadValue)?),
            TAG_MAX_POINTS => out.cfg.max_points = word(value)? as usize,
            _ => {}
        }
    }
    *options = out;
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
        let (r, out) = decoded(blob);
        (r, out.cfg.line_rgba)
    }

    fn decoded(blob: &[u8]) -> (Result<(), ConfigError>, Options) {
        let mut out = Options::default();
        let r = decode(blob, &mut out);
        (r, out)
    }

    /// A tag 2 record: flags, colour, name.
    fn series(flags: u8, rgba: u32, name: &[u8]) -> Vec<u8> {
        let mut v = vec![flags];
        v.extend(rgba.to_le_bytes());
        v.extend_from_slice(name);
        record(2, &v)
    }

    fn max_points(n: u32) -> Vec<u8> {
        record(3, &n.to_le_bytes())
    }

    #[test]
    fn series_records_are_applied_in_order() {
        let b = [series(1, 0x2C5282FF, b"a"), series(2, 0, "ஓ".as_bytes())].concat();
        let (r, out) = decoded(&b);
        assert_eq!(r, Ok(()));
        let want = [
            SeriesMeta {
                rgba: Some(0x2C5282FF),
                bar: false,
                name: "a".into(),
            },
            SeriesMeta {
                rgba: None,
                bar: true,
                name: "ஓ".into(),
            },
        ];
        assert_eq!(out.series, want);
    }

    #[test]
    fn bad_series_record_is_refused() {
        let short = record(2, &[0; 4]);
        let flags = series(0b100, 0, b"");
        let text = series(0, 0, &[0xFF, 0xFE]);
        for bad in [short, flags, text] {
            let b = [color(0x11223344), series(0, 0, b"ok"), bad].concat();
            let (r, out) = decoded(&b);
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{b:?}");
            assert!(out.series.is_empty());
            assert_eq!(out.cfg.line_rgba, DEFAULT_RGBA);
        }
    }

    #[test]
    fn max_points_is_applied() {
        let (r, out) = decoded(&max_points(123));
        assert_eq!((r, out.cfg.max_points), (Ok(()), 123));
        let (r, _) = decoded(&record(3, &[0; 3]));
        assert_eq!(r, Err(ConfigError::OptionsBadValue));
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
        let two = [series(1, DEFAULT_RGBA, b"a"), series(0, 0, "ஓ".as_bytes())].concat();
        for (name, bytes) in [
            ("empty", Vec::new()),
            ("color", color(DEFAULT_RGBA)),
            ("series_two", two),
            ("max_points", max_points(20_000_000)),
        ] {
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
