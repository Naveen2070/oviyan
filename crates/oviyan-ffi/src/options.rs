//! Decoder for the options blob (`docs/web-api.md`): little-endian `(tag u16, length u32, value)`
//! records. Unknown tags are skipped, a repeated tag keeps the last record (series and axis records
//! add up instead), and any error applies nothing.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use oviyan_core::ConfigError;
use oviyan_core::layout::{
    ChartConfig, Legend, LegendLayout, LegendPosition, SeriesKind, Side, YAxis,
};

/// Series colour, `u32` as `0xRRGGBBAA`. Tags are never reused or renumbered.
const TAG_SERIES_COLOR: u16 = 1;
/// One series, in series order: `u8` flags, `u32` colour, the y axis index (`u8`, only with
/// `FLAG_HAS_AXIS`), the falling colour (`u32`, only with `FLAG_CANDLE`), then the name in UTF-8.
const TAG_SERIES: u16 = 2;
/// Points allowed over all series, `u32`.
const TAG_MAX_POINTS: u16 = 3;
/// One y axis, in axis order: `u8` flags, `f32` min, `f32` max, the `f32` least label width (only
/// with `AXIS_HAS_LABEL_WIDTH`), then the unit in UTF-8.
const TAG_Y_AXIS: u16 = 4;
/// `u8`: 1 writes each unit in its axis's first series colour, 0 does not.
const TAG_COLOR_UNITS: u16 = 5;
/// The legend: `u8` position (0 bottom, 1 left, 2 right), `u8` layout (0 grid, 1 line), `f32`
/// size (0 for the default). Absent means no legend.
const TAG_LEGEND: u16 = 6;
/// `u8`: 1 draws x as a time axis. Absent means a linear x axis.
const TAG_X_AXIS: u16 = 7;

const FLAG_HAS_COLOR: u8 = 1;
const FLAG_BAR: u8 = 2;
const FLAG_HAS_AXIS: u8 = 4;
const FLAG_AREA: u8 = 8;
const FLAG_SCATTER: u8 = 16;
const FLAG_CANDLE: u8 = 32;
/// OHLC bars instead of candles; only with `FLAG_CANDLE`.
const FLAG_OHLC: u8 = 64;
/// A heatmap; no other kind flag. Its colour and axis are ignored.
const FLAG_HEAT: u8 = 128;
/// A pie: the heatmap and bar bits together, the eight bits being taken. Its colour and axis are
/// ignored.
const FLAG_PIE: u8 = FLAG_HEAT | FLAG_BAR;

const AXIS_HAS_MIN: u8 = 1;
const AXIS_HAS_MAX: u8 = 2;
const AXIS_RIGHT: u8 = 4;
const AXIS_HAS_LABEL_WIDTH: u8 = 8;

/// What the blob says about one series; its data crosses separately.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SeriesMeta {
    pub rgba: Option<u32>,
    pub kind: SeriesKind,
    pub axis: u8,
    pub name: String,
    /// The falling colour of a candlestick.
    pub down_rgba: Option<u32>,
    /// A candlestick drawn as OHLC bars.
    pub ohlc: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Options {
    pub cfg: ChartConfig,
    pub series: Vec<SeriesMeta>,
    /// The x axis is a time axis; the host callbacks live on the chart.
    pub time: bool,
}

fn series_record(value: &[u8]) -> Option<SeriesMeta> {
    let (&flags, rest) = value.split_first()?;
    let (rgba, name) = rest.split_first_chunk::<4>()?;
    let ohlc = flags & FLAG_OHLC != 0;
    if ohlc && flags & FLAG_CANDLE == 0 {
        return None;
    }
    // at most one of the kind flags
    let kind = match flags & (FLAG_BAR | FLAG_AREA | FLAG_SCATTER | FLAG_CANDLE | FLAG_HEAT) {
        0 => SeriesKind::Line,
        FLAG_BAR => SeriesKind::Bar,
        FLAG_AREA => SeriesKind::Area,
        FLAG_SCATTER => SeriesKind::Scatter,
        FLAG_CANDLE => SeriesKind::Candlestick,
        FLAG_HEAT => SeriesKind::Heatmap,
        FLAG_PIE => SeriesKind::Pie,
        _ => return None,
    };
    let (axis, name) = if flags & FLAG_HAS_AXIS != 0 {
        let (&axis, name) = name.split_first()?;
        (axis, name)
    } else {
        (0, name)
    };
    let (down_rgba, name) = if kind == SeriesKind::Candlestick {
        let (down, name) = name.split_first_chunk::<4>()?;
        (Some(u32::from_le_bytes(*down)), name)
    } else {
        (None, name)
    };
    // no colour or axis of their own
    let plain = matches!(kind, SeriesKind::Heatmap | SeriesKind::Pie);
    Some(SeriesMeta {
        rgba: (flags & FLAG_HAS_COLOR != 0 && !plain).then(|| u32::from_le_bytes(*rgba)),
        kind,
        axis: if plain { 0 } else { axis },
        name: std::str::from_utf8(name).ok()?.to_owned(),
        down_rgba,
        ohlc,
    })
}

fn axis_record(value: &[u8]) -> Option<YAxis> {
    let (&flags, rest) = value.split_first()?;
    let (min, rest) = rest.split_first_chunk::<4>()?;
    let (max, rest) = rest.split_first_chunk::<4>()?;
    if flags & !(AXIS_HAS_MIN | AXIS_HAS_MAX | AXIS_RIGHT | AXIS_HAS_LABEL_WIDTH) != 0 {
        return None;
    }
    let (label_width, unit) = if flags & AXIS_HAS_LABEL_WIDTH != 0 {
        let (w, unit) = rest.split_first_chunk::<4>()?;
        (f32::from_le_bytes(*w), unit)
    } else {
        (0.0, rest)
    };
    Some(YAxis {
        side: if flags & AXIS_RIGHT != 0 {
            Side::Right
        } else {
            Side::Left
        },
        min: (flags & AXIS_HAS_MIN != 0).then(|| f32::from_le_bytes(*min)),
        max: (flags & AXIS_HAS_MAX != 0).then(|| f32::from_le_bytes(*max)),
        unit: std::str::from_utf8(unit).ok()?.to_owned(),
        label_width,
    })
}

fn legend_record(value: &[u8]) -> Option<Legend> {
    let &[position, layout, a, b, c, d] = value else {
        return None;
    };
    Some(Legend {
        position: match position {
            0 => LegendPosition::Bottom,
            1 => LegendPosition::Left,
            2 => LegendPosition::Right,
            _ => return None,
        },
        layout: match layout {
            0 => LegendLayout::Grid,
            1 => LegendLayout::Line,
            _ => return None,
        },
        size: f32::from_le_bytes([a, b, c, d]),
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
            TAG_Y_AXIS => out
                .cfg
                .y_axes
                .push(axis_record(value).ok_or(OptionsBadValue)?),
            TAG_COLOR_UNITS => {
                out.cfg.color_units = match value {
                    [0] => false,
                    [1] => true,
                    _ => return Err(OptionsBadValue),
                }
            }
            TAG_LEGEND => out.cfg.legend = Some(legend_record(value).ok_or(OptionsBadValue)?),
            TAG_X_AXIS => {
                out.time = match value {
                    [1] => true,
                    _ => return Err(OptionsBadValue),
                }
            }
            _ => {}
        }
    }
    *options = out;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use oviyan_core::layout::{Legend, LegendLayout, LegendPosition, Side, YAxis};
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

    #[test]
    fn a_candlestick_record_carries_the_falling_colour_after_the_axis() {
        let down = 0x11223344u32.to_le_bytes();
        for (flags, axis) in [(32u8, None), (32 | 4 | 64 | 1, Some(1u8))] {
            let mut v = vec![flags, 9, 8, 7, 6];
            v.extend(axis);
            v.extend(down);
            v.extend(b"px");
            let (r, out) = decoded(&record(2, &v));
            assert_eq!(r, Ok(()));
            let m = &out.series[0];
            assert_eq!(m.kind, SeriesKind::Candlestick);
            assert_eq!(m.axis, axis.unwrap_or(0));
            assert_eq!((m.down_rgba, m.ohlc), (Some(0x11223344), flags & 64 != 0));
            assert_eq!(m.name, "px");
        }
    }

    #[test]
    fn candlestick_flags_that_do_not_fit_are_rejected() {
        for flags in [32 | 2, 32 | 8, 32 | 16, 64, 64 | 2] {
            let r = decoded(&series(flags, 0, b"\0\0\0\0")).0;
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{flags}");
        }
        // no room for the falling colour
        let r = decoded(&series(32, 0, b"ab")).0;
        assert_eq!(r, Err(ConfigError::OptionsBadValue));
    }

    #[test]
    fn a_heatmap_record_ignores_colour_and_axis() {
        for flags in [128u8, 128 | 1, 128 | 4] {
            let mut v = vec![flags, 9, 8, 7, 6];
            v.extend((flags & 4 != 0).then_some(1u8));
            v.extend(b"load");
            let (r, out) = decoded(&record(2, &v));
            assert_eq!(r, Ok(()), "{flags}");
            let m = &out.series[0];
            assert_eq!(m.kind, SeriesKind::Heatmap);
            assert_eq!((m.rgba, m.axis, m.name.as_str()), (None, 0, "load"));
        }
        for flags in [128 | 2 | 8, 128 | 8, 128 | 16, 128 | 32, 128 | 64] {
            let r = decoded(&series(flags, 0, b"\0\0\0\0")).0;
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{flags}");
        }
    }

    #[test]
    fn heat_and_bar_together_mean_a_pie() {
        for flags in [130u8, 130 | 1, 130 | 4] {
            let mut v = vec![flags, 9, 8, 7, 6];
            v.extend((flags & 4 != 0).then_some(1u8));
            v.extend(b"supply");
            let (r, out) = decoded(&record(2, &v));
            assert_eq!(r, Ok(()), "{flags}");
            let m = &out.series[0];
            assert_eq!(m.kind, SeriesKind::Pie);
            assert_eq!((m.rgba, m.axis, m.name.as_str()), (None, 0, "supply"));
        }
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
                kind: SeriesKind::Line,
                axis: 0,
                name: "a".into(),
                down_rgba: None,
                ohlc: false,
            },
            SeriesMeta {
                rgba: None,
                kind: SeriesKind::Bar,
                axis: 0,
                name: "ஓ".into(),
                down_rgba: None,
                ohlc: false,
            },
        ];
        assert_eq!(out.series, want);
    }

    #[test]
    fn flag_eight_is_an_area() {
        let (r, out) = decoded(&series(8, 0, b""));
        assert_eq!(r, Ok(()));
        assert_eq!(out.series[0].kind, SeriesKind::Area);
    }

    #[test]
    fn flag_sixteen_is_a_scatter() {
        let (r, out) = decoded(&series(16, 0, b""));
        assert_eq!(r, Ok(()));
        assert_eq!(out.series[0].kind, SeriesKind::Scatter);
    }

    #[test]
    fn bad_series_record_is_refused() {
        let short = record(2, &[0; 4]);
        let flags = series(0b10_0000, 0, b"");
        let bar_and_area = series(0b1010, 0, b"");
        for both in [16 | 2, 16 | 8] {
            let r = decoded(&series(both, 0, b"")).0;
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{both}");
        }
        let text = series(0, 0, &[0xFF, 0xFE]);
        for bad in [short, flags, bar_and_area, text] {
            let b = [color(0x11223344), series(0, 0, b"ok"), bad].concat();
            let (r, out) = decoded(&b);
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{b:?}");
            assert!(out.series.is_empty());
            assert_eq!(out.cfg.line_rgba, DEFAULT_RGBA);
        }
    }

    /// A tag 2 record that names a y axis.
    fn series_on(flags: u8, rgba: u32, axis: u8, name: &[u8]) -> Vec<u8> {
        let mut v = vec![flags];
        v.extend(rgba.to_le_bytes());
        v.push(axis);
        v.extend_from_slice(name);
        record(2, &v)
    }

    /// A tag 4 record: flags, min, max, unit.
    fn axis(flags: u8, min: f32, max: f32, unit: &[u8]) -> Vec<u8> {
        let mut v = vec![flags];
        v.extend(min.to_le_bytes());
        v.extend(max.to_le_bytes());
        v.extend_from_slice(unit);
        record(4, &v)
    }

    #[test]
    fn series_axis_index() {
        let (r, out) = decoded(&series_on(4, 0, 2, b"n"));
        assert_eq!(r, Ok(()));
        assert_eq!((out.series[0].axis, out.series[0].name.as_str()), (2, "n"));
        let (r, _) = decoded(&series(4, 0, b""));
        assert_eq!(r, Err(ConfigError::OptionsBadValue));
    }

    #[test]
    fn axis_records_are_applied_in_order() {
        let b = [
            axis(0, 9.0, 9.0, b"V"),
            axis(7, -1.5, 10.0, "°C".as_bytes()),
            record(5, &[1]),
        ]
        .concat();
        let (r, out) = decoded(&b);
        assert_eq!(r, Ok(()));
        let want = [
            YAxis {
                unit: "V".into(),
                ..Default::default()
            },
            YAxis {
                side: Side::Right,
                min: Some(-1.5),
                max: Some(10.0),
                unit: "°C".into(),
                ..Default::default()
            },
        ];
        assert_eq!(out.cfg.y_axes, want);
        assert!(out.cfg.color_units);
    }

    #[test]
    fn axis_label_width_is_read_before_the_unit() {
        let mut v = vec![8u8];
        v.extend(0f32.to_le_bytes());
        v.extend(0f32.to_le_bytes());
        v.extend(48.5f32.to_le_bytes());
        v.extend_from_slice(b"V");
        let (r, out) = decoded(&record(4, &v));
        assert_eq!(r, Ok(()));
        assert_eq!(
            (
                out.cfg.y_axes[0].label_width,
                out.cfg.y_axes[0].unit.as_str()
            ),
            (48.5, "V")
        );
        // the flag without its four bytes is refused
        let (r, _) = decoded(&axis(8, 0.0, 0.0, b""));
        assert_eq!(r, Err(ConfigError::OptionsBadValue));
    }

    #[test]
    fn bad_axis_record_is_refused() {
        let bad = [
            record(4, &[0; 8]),
            axis(0b10000, 0.0, 0.0, b""),
            axis(0, 0.0, 0.0, &[0xFF, 0xFE]),
            record(5, &[2]),
            record(5, &[]),
        ];
        for bad in bad {
            let b = [axis(0, 0.0, 0.0, b"ok"), bad].concat();
            let (r, out) = decoded(&b);
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{b:?}");
            assert!(out.cfg.y_axes.is_empty());
        }
    }

    /// A tag 6 record: position, layout, size.
    fn legend(position: u8, layout: u8, size: f32) -> Vec<u8> {
        let mut v = vec![position, layout];
        v.extend(size.to_le_bytes());
        record(6, &v)
    }

    #[test]
    fn legend_record_is_applied() {
        let (r, out) = decoded(&legend(2, 1, 90.0));
        assert_eq!(r, Ok(()));
        let want = Legend {
            position: LegendPosition::Right,
            layout: LegendLayout::Line,
            size: 90.0,
        };
        assert_eq!(out.cfg.legend, Some(want));
        assert_eq!(decoded(&[]).1.cfg.legend, None);
    }

    #[test]
    fn bad_legend_record_is_refused() {
        let bad = [
            record(6, &[0; 5]),
            record(6, &[0; 7]),
            legend(3, 0, 0.0),
            legend(0, 2, 0.0),
        ];
        for bad in bad {
            let b = [color(0x11223344), bad].concat();
            let (r, out) = decoded(&b);
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{b:?}");
            assert_eq!(out.cfg.legend, None);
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
    fn time_axis_record_sets_the_flag() {
        assert!(!decoded(&[]).1.time);
        let (r, out) = decoded(&record(7, &[1]));
        assert_eq!(r, Ok(()));
        assert!(out.time);
        // a later unknown tag is still skipped
        let b = [record(7, &[1]), record(8, &[3; 4]), color(5)].concat();
        let (r, out) = decoded(&b);
        assert_eq!((r, out.time, out.cfg.line_rgba), (Ok(()), true, 5));
    }

    #[test]
    fn time_axis_record_refuses_other_values() {
        for value in [&[][..], &[0], &[2], &[1, 1]] {
            let (r, out) = decoded(&record(7, value));
            assert_eq!(r, Err(ConfigError::OptionsBadValue), "{value:?}");
            assert!(!out.time);
        }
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
        let axes = [
            series_on(5, DEFAULT_RGBA, 1, b"a"),
            axis(0, 0.0, 0.0, b"V"),
            axis(7, -1.5, 10.0, "°C".as_bytes()),
            record(5, &[1]),
        ]
        .concat();
        for (name, bytes) in [
            ("y_axes", axes),
            ("empty", Vec::new()),
            ("color", color(DEFAULT_RGBA)),
            ("series_two", two),
            ("max_points", max_points(20_000_000)),
            ("legend", legend(0, 1, 0.0)),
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
