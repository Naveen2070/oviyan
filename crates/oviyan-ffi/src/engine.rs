//! The chart's state and build, native so it is tested without a browser. `WasmChart` only
//! forwards to it and owns the JS callbacks.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use crate::options::{self, Options};
use crate::series::{split_labels, Series};
use crate::view::View;
use oviyan_core::dl::Builder;
use oviyan_core::layout::chart::{build, validate, Laid};
use oviyan_core::layout::legend::{LegendBox, LegendItem};
use oviyan_core::layout::line::LineScratch;
use oviyan_core::layout::{ChartConfig, Series as LineSeries, SeriesKind, TimeAxis};
use oviyan_core::limits::MAX_LABELS;
use oviyan_core::text::TextMeasurer;
use oviyan_core::timefmt::{OffsetSource, TickFormatter, Utc};
use oviyan_core::ConfigError;
use std::rc::Rc;

/// Bumped when the JavaScript-facing surface changes; the web package compares it at init.
pub(crate) const WASM_API_VERSION: u32 = 7;

/// The core's view of the series: their data, the pyramids built so far and their records. A series
/// sent without x on a chart with categories takes the shared index x.
fn line_series<'a>(
    series: &'a [Series],
    meta: &'a [options::SeriesMeta],
    index_x: &'a [f64],
    categories: bool,
) -> Vec<LineSeries<'a>> {
    series
        .iter()
        .zip(meta)
        .map(|(s, m)| LineSeries {
            x: if categories && s.x().is_empty() {
                index_x
            } else {
                s.x()
            },
            y: s.y(),
            pyr: s.pyramid(),
            rgba: m.rgba,
            name: &m.name,
            visible: true,
            kind: if m.bar {
                SeriesKind::Bar
            } else {
                SeriesKind::Line
            },
            axis: m.axis,
        })
        .collect()
}

/// What a successful build reports besides the chart's display list.
#[derive(Default)]
pub(crate) struct Built {
    /// The plot and domains of the build.
    pub view: View,
    /// The closest gap between bar x; 0 when the chart has no bars. Read by tests only.
    #[allow(dead_code)]
    pub slot: f64,
    pub legend: Option<LegendBox>,
    /// One per series, with or without a legend.
    pub items: Vec<LegendItem>,
}

#[derive(Default)]
pub(crate) struct Engine {
    pub options: Options,
    /// One per series, in the order of `options.series`.
    pub series: Vec<Series>,
    pub labels: Vec<String>,
    /// 0..labels.len() as x, kept while the label count stays the same.
    pub index_x: Vec<f64>,
    /// The host time zone offset and tick labels, used when the options ask for a time axis.
    pub offset: Option<Rc<dyn OffsetSource>>,
    pub format_tick: Option<Rc<dyn TickFormatter>>,
    /// The x window the chart is laid out in, or the whole data when absent. Kept here, not in
    /// `options`, because `set_options` replaces the whole options value.
    pub view: Option<(f64, f64)>,
    pub scratch: LineScratch,
    pub builder: Builder,
    /// Address and length of the last successful display list; zero after a failed build.
    pub list: (usize, usize),
    pub legend_builder: Builder,
    pub legend_list: (usize, usize),
    /// Of the last build; everything in it is empty after a failure.
    pub built: Built,
}

impl Engine {
    pub fn set_options(&mut self, blob: &[u8]) -> u32 {
        let mut options = Options::default();
        match options::decode(blob, &mut options) {
            Ok(()) => {
                self.options = options;
                0
            }
            Err(e) => e.code(),
        }
    }

    pub fn add_series(&mut self, x: &[f64], y: &[f32]) {
        let mut series = Series::default();
        series.set_x(x);
        series.set_y(y);
        self.series.push(series);
    }

    pub fn set_labels(&mut self, joined: &str, offsets: &[u32]) -> u32 {
        match split_labels(joined, offsets) {
            Some(labels) => {
                self.labels = labels.into_iter().map(str::to_owned).collect();
                0
            }
            None => ConfigError::OptionsBadValue.code(),
        }
    }

    /// Three words per item: colour (`0xRRGGBBAA`), axis index, 1 when visible, kind (0 line,
    /// 1 bar). Four words in all.
    pub fn legend_meta(&self) -> Vec<u32> {
        self.built
            .items
            .iter()
            .flat_map(|i| {
                let bar = i.kind == SeriesKind::Bar;
                [i.rgba, i.axis.into(), i.visible.into(), bar.into()]
            })
            .collect()
    }

    /// Lays the chart out. 0, or a `ConfigError` code; never panics.
    pub fn build(&mut self, width: f32, height: f32, dpr: f32, measurer: &dyn TextMeasurer) -> u32 {
        self.list = (0, 0);
        self.legend_list = (0, 0);
        self.built = Built::default();
        let cfg = ChartConfig {
            width,
            height,
            dpr,
            x_time: self.options.time.then(|| TimeAxis {
                offsets: self.offset.clone().unwrap_or_else(|| Rc::new(Utc)),
                formatter: self.format_tick.clone(),
            }),
            // the window applies to lines and bars; the options keep their own x_domain
            x_domain: self.view.or(self.options.cfg.x_domain),
            ..self.options.cfg.clone()
        };
        match self.try_build(&cfg, measurer) {
            Ok(built) => {
                let bytes = self.builder.finish().bytes;
                self.list = (bytes.as_ptr() as usize, bytes.len());
                if built.legend.is_some() {
                    let bytes = self.legend_builder.finish().bytes;
                    self.legend_list = (bytes.as_ptr() as usize, bytes.len());
                }
                self.built = built;
                0
            }
            Err(e) => e.code(),
        }
    }

    fn try_build(
        &mut self,
        cfg: &ChartConfig,
        measurer: &dyn TextMeasurer,
    ) -> Result<Built, ConfigError> {
        if self.options.series.len() != self.series.len() {
            return Err(ConfigError::OptionsBadValue);
        }
        let categories = !self.labels.is_empty();
        // the index x depends on the label count only; built once and kept
        if !categories || self.labels.len() > MAX_LABELS {
            self.index_x.clear();
        } else if self.index_x.len() != self.labels.len() {
            self.index_x = (0..self.labels.len()).map(|i| i as f64).collect();
        }
        let labels: Vec<&str> = self.labels.iter().map(String::as_str).collect();
        let meta = &self.options.series;
        // refused before any pyramid is built: they are most of the memory
        let lines = line_series(&self.series, meta, &self.index_x, categories);
        validate(cfg, &lines, &labels)?;
        let prevalidated = self.series.iter().all(Series::x_valid);
        if prevalidated {
            // a broken x fails the build, so no pyramid is built for it; bars have none
            for (s, m) in self.series.iter_mut().zip(meta) {
                if !m.bar {
                    s.ensure_pyramid();
                }
            }
        }
        let lines = line_series(&self.series, meta, &self.index_x, categories);
        let (s, b, l) = (
            &mut self.scratch,
            &mut self.builder,
            &mut self.legend_builder,
        );
        Ok(
            match build(cfg, &lines, &labels, prevalidated, measurer, s, b, l)? {
                Laid::Line(l) => Built {
                    view: View::of(&l.lines),
                    legend: l.legend,
                    items: l.items,
                    ..Built::default()
                },
                Laid::Bar(l) => Built {
                    view: View::of_bar(&l),
                    slot: l.slot,
                    ..Built::default()
                },
                Laid::Mixed(m) => Built {
                    view: View::of_mixed(&m),
                    slot: m.slot,
                    legend: m.legend,
                    items: m.items,
                },
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oviyan_core::dl::{decode, Op};
    use oviyan_core::text::FixedWidth;

    fn record(tag: u16, value: &[u8]) -> Vec<u8> {
        let mut b = tag.to_le_bytes().to_vec();
        b.extend((value.len() as u32).to_le_bytes());
        b.extend_from_slice(value);
        b
    }

    /// A tag 2 record: a bar or a line with the default colour and no name.
    fn series_record(bar: bool) -> Vec<u8> {
        record(2, &[if bar { 2 } else { 0 }, 0, 0, 0, 0])
    }

    /// One engine with options for `kinds` (true is a bar), plus `extra` option records.
    fn engine(kinds: &[bool], extra: &[u8]) -> Engine {
        let mut e = Engine::default();
        let mut blob: Vec<u8> = kinds.iter().flat_map(|&b| series_record(b)).collect();
        blob.extend_from_slice(extra);
        assert_eq!(e.set_options(&blob), 0);
        e
    }

    fn build_it(e: &mut Engine) -> u32 {
        e.build(400.0, 300.0, 1.0, &FixedWidth::default())
    }

    fn ops(e: &mut Engine) -> Vec<Op> {
        decode(e.builder.finish().bytes).expect("decodes").ops
    }

    fn labels(e: &mut Engine, names: &[&str]) {
        let joined = names.concat();
        let mut at = 0;
        let mut offsets = vec![0u32];
        for n in names {
            at += n.len() as u32;
            offsets.push(at);
        }
        assert_eq!(e.set_labels(&joined, &offsets), 0);
    }

    #[test]
    fn api_version_is_7() {
        assert_eq!(WASM_API_VERSION, 7);
    }

    #[test]
    fn mixed_chart_builds_through_wasm_chart() {
        let mut e = engine(&[true, false], &[]);
        e.add_series(&[0.0, 1.0, 2.0], &[3.0, 5.0, 4.0]);
        e.add_series(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        assert_eq!(build_it(&mut e), 0);
        let o = ops(&mut e);
        let clip = o
            .iter()
            .position(|o| matches!(o, Op::ClipRect { .. }))
            .unwrap();
        let fills: Vec<usize> = (0..o.len())
            .filter(|&i| matches!(o[i], Op::FillRect { .. }))
            .collect();
        assert_eq!(fills.len(), 3);
        assert!(fills.iter().all(|&i| i < clip));
        assert!(e.built.view.plot_width > 0.0);
        // bars carry no pyramid, lines do
        assert!(e.series[0].pyramid().is_none() && e.series[1].pyramid().is_some());
    }

    #[test]
    fn validate_runs_before_pyramids() {
        let long: Vec<f64> = (0..5000).map(f64::from).collect();
        let y = vec![1.0f32; 5000];
        // a config error: the bar series differ in length
        let mut e = engine(&[true, true, false], &[]);
        e.add_series(&[0.0, 1.0], &[1.0, 2.0]);
        e.add_series(&[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0]);
        e.add_series(&long, &y);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
        assert!(e.series[2].pyramid().is_none());
        // a broken bar x: no pyramid either
        let mut e = engine(&[true, false], &[]);
        e.add_series(&[1.0, 0.0], &[1.0, 2.0]);
        e.add_series(&long, &y);
        assert_eq!(build_it(&mut e), ConfigError::UnsortedX.code());
        assert!(e.series[1].pyramid().is_none());
    }

    #[test]
    fn zero_series_builds_empty_chart() {
        let mut e = Engine::default();
        labels(&mut e, &["a", "b"]);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(build_it(&mut Engine::default()), 0);
    }

    #[test]
    fn category_chart_builds_the_index_x_once() {
        let mut e = engine(&[true, false], &[]);
        labels(&mut e, &["a", "b", "c"]);
        e.add_series(&[], &[1.0, 2.0, 3.0]);
        e.add_series(&[], &[3.0, 1.0, 2.0]);
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.index_x, [0.0, 1.0, 2.0]);
        let at = e.index_x.as_ptr();
        assert_eq!(build_it(&mut e), 0);
        assert_eq!(e.index_x.as_ptr(), at);
        // a new label count gives a new index
        labels(&mut e, &["a", "b"]);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
        assert_eq!(e.index_x, [0.0, 1.0]);
        // a line of the wrong length
        let mut e = engine(&[false], &[]);
        labels(&mut e, &["a", "b", "c"]);
        e.add_series(&[], &[1.0, 2.0]);
        assert_eq!(build_it(&mut e), ConfigError::LengthMismatch.code());
    }

    #[test]
    fn legend_meta_carries_the_kind() {
        let mut e = engine(&[true, false], &[]);
        e.add_series(&[0.0, 1.0], &[1.0, 2.0]);
        e.add_series(&[0.0, 1.0], &[2.0, 1.0]);
        assert_eq!(build_it(&mut e), 0);
        let m = e.legend_meta();
        assert_eq!(m.len(), 8);
        assert_eq!((m[3], m[7]), (1, 0));
        assert_eq!((m[1], m[2]), (0, 1));
    }

    // the shared vectors of the extent rule (packages/chart/test/fixtures/mixed-extent.json)

    #[derive(Debug)]
    enum Json {
        Num(f64),
        Str(String),
        Arr(Vec<Json>),
        Obj(Vec<(String, Json)>),
    }

    impl Json {
        fn get(&self, key: &str) -> Option<&Json> {
            match self {
                Json::Obj(o) => o.iter().find(|(k, _)| k == key).map(|(_, v)| v),
                _ => None,
            }
        }
        fn arr(&self) -> &[Json] {
            match self {
                Json::Arr(a) => a,
                _ => &[],
            }
        }
        fn num(&self) -> f64 {
            match self {
                Json::Num(n) => *n,
                _ => f64::NAN,
            }
        }
        fn nums(&self) -> Vec<f64> {
            self.arr().iter().map(Json::num).collect()
        }
        fn str(&self) -> &str {
            match self {
                Json::Str(s) => s,
                _ => "",
            }
        }
    }

    /// Just enough JSON for the fixture: no escapes in strings, no literals.
    fn parse(s: &mut &[u8]) -> Json {
        let skip = |s: &mut &[u8]| {
            while s.first().is_some_and(u8::is_ascii_whitespace) {
                *s = &s[1..];
            }
        };
        skip(s);
        let c = s[0];
        *s = &s[1..];
        let mut items = Vec::new();
        match c {
            b'[' | b'{' => {
                let close = if c == b'[' { b']' } else { b'}' };
                loop {
                    skip(s);
                    if s[0] == close {
                        *s = &s[1..];
                        break;
                    }
                    if s[0] == b',' {
                        *s = &s[1..];
                        continue;
                    }
                    let key = if c == b'{' {
                        let Json::Str(k) = parse(s) else { panic!() };
                        skip(s);
                        assert_eq!(s[0], b':');
                        *s = &s[1..];
                        k
                    } else {
                        String::new()
                    };
                    items.push((key, parse(s)));
                }
                if c == b'[' {
                    Json::Arr(items.into_iter().map(|(_, v)| v).collect())
                } else {
                    Json::Obj(items)
                }
            }
            b'"' => {
                let end = s.iter().position(|&b| b == b'"').unwrap();
                let text = String::from_utf8(s[..end].to_vec()).unwrap();
                *s = &s[end + 1..];
                Json::Str(text)
            }
            _ => {
                *s = &s[..];
                let mut text = vec![c];
                while s.first().is_some_and(|b| b"+-.eE0123456789".contains(b)) {
                    text.push(s[0]);
                    *s = &s[1..];
                }
                Json::Num(String::from_utf8(text).unwrap().parse().unwrap())
            }
        }
    }

    #[test]
    fn core_matches_the_shared_extent_vectors() {
        let file = include_str!("../../../packages/chart/test/fixtures/mixed-extent.json");
        let all = parse(&mut file.as_bytes());
        assert!(all.arr().len() >= 5);
        for v in all.arr() {
            let name = v.get("name").unwrap().str();
            let axis = v.get("xAxis").unwrap().str();
            let rows = v.get("series").unwrap().arr();
            let kinds: Vec<bool> = rows
                .iter()
                .map(|s| s.get("type").unwrap().str() == "bar")
                .collect();
            // a time axis, or a bar with categories, takes the option records it needs
            let extra = if axis == "time" {
                record(7, &[1])
            } else {
                Vec::new()
            };
            let mut e = engine(&kinds, &extra);
            if axis == "category" {
                let n = rows[0].get("y").unwrap().arr().len();
                let names: Vec<String> = (0..n).map(|i| i.to_string()).collect();
                labels(
                    &mut e,
                    &names.iter().map(String::as_str).collect::<Vec<_>>(),
                );
            }
            for s in rows {
                let x = s.get("x").map(Json::nums).unwrap_or_default();
                let y: Vec<f32> = s
                    .get("y")
                    .unwrap()
                    .nums()
                    .iter()
                    .map(|&v| v as f32)
                    .collect();
                e.add_series(&x, &y);
            }
            assert_eq!(build_it(&mut e), 0, "{name}");
            let want = v.get("extent").unwrap().nums();
            let (x0, x1) = (e.built.view.x_min, e.built.view.x_max);
            assert_eq!((x0, x1), (want[0], want[1]), "{name}: extent");
            assert_eq!(e.built.slot, v.get("slot").unwrap().num(), "{name}: slot");
        }
    }
}
