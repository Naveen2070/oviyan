//! x/y series state shared by the JS-facing types. Native, so it is tested without a browser.
#![cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]

use oviyan_core::ConfigError;
use oviyan_core::Xs;
use oviyan_core::downsample::Pyramid;
use oviyan_core::layout::candle::CandleData;
use oviyan_core::layout::heatmap::{ColorScale, HeatData};
use oviyan_core::layout::line::validate_x;

/// Points taken from an `x`/`y` pair: the shorter length, so x and y never misalign (extra
/// values on the longer side are ignored).
pub(crate) fn aligned_len(x: &[f64], y: &[f32]) -> usize {
    x.len().min(y.len())
}

/// Values left unpaired (and so ignored) when `x` and `y` differ in length.
pub(crate) fn ignored_len(x: &[f64], y: &[f32]) -> usize {
    x.len().abs_diff(y.len())
}

/// Whether x stays finite and non-decreasing after appending `new` to a series whose x so far was
/// `valid` and ended at `last`. O(new.len()), so validity is kept incrementally, never rescanned.
fn x_valid_after_append(valid: bool, last: Option<f64>, new: &[f64]) -> bool {
    let joins = match (last, new.first()) {
        (Some(l), Some(&f)) => l <= f,
        _ => true,
    };
    valid && joins && validate_x(new).is_ok()
}

/// Splits `joined` at n+1 UTF-8 byte boundaries: the first is 0, the last `joined.len()`, none
/// goes backwards and each falls on a char boundary. Anything else is `None`.
pub(crate) fn split_labels<'a>(joined: &'a str, offsets: &[u32]) -> Option<Vec<&'a str>> {
    let ends_match =
        offsets.first() == Some(&0) && offsets.last().map(|&o| o as usize) == Some(joined.len());
    if !ends_match {
        return None;
    }
    // `get` rejects a backwards range and a boundary inside a char
    offsets
        .iter()
        .zip(offsets.iter().skip(1))
        .map(|(&a, &b)| joined.get(a as usize..b as usize))
        .collect()
}

/// Where a series keeps its x: stored, or implied by `x0 + i * dx` (3 numbers instead of 8 bytes a point).
enum XData {
    Stored(Vec<f64>),
    Regular { x0: f64, dx: f64, n: usize },
}

impl Default for XData {
    fn default() -> Self {
        XData::Stored(Vec::new())
    }
}

/// x, y, the optional min/max pyramid over y, and whether x is finite and non-decreasing.
#[derive(Default)]
pub(crate) struct Series {
    x: XData,
    y: Vec<f32>,
    /// Inverted so that `Default` (an empty series) is valid.
    x_bad: bool,
    pyr: Option<Pyramid>,
    /// Of a candlestick series; it then holds the close and `y` is empty.
    candles: Option<CandleData>,
    /// Of a heatmap series; it then holds the values and `y` is empty.
    heat: Option<HeatGrid>,
    /// Of a pie series, the hole as a fraction of the radius.
    pub inner: f32,
}

/// A heatmap's values with where its cells sit and how they are coloured.
pub(crate) struct HeatGrid {
    pub data: HeatData,
    pub x0: f64,
    pub dx: f64,
    pub y0: f64,
    pub dy: f64,
    pub scale: ColorScale,
}

impl Series {
    pub fn set_x(&mut self, x: Vec<f64>) {
        self.x_bad = !x_valid_after_append(true, None, &x);
        self.x = XData::Stored(x);
    }

    /// x is `x0 + i * dx` for the `n` points of y; nothing is stored. Call after `set_y`.
    pub fn set_x_regular(&mut self, x0: f64, dx: f64, n: usize) {
        let run = Xs::Regular { x0, dx, n };
        self.x_bad = run.validate().is_err();
        self.x = XData::Regular { x0, dx, n };
    }

    /// Stores a regular run's values, for the readers that need a slice (bars, append).
    pub fn materialize_x(&mut self) {
        if let XData::Regular { x0, dx, n } = self.x {
            self.x = XData::Stored((0..n).map(|i| x0 + i as f64 * dx).collect());
        }
    }

    /// Makes y the close of a candlestick series. Unequal lengths change nothing.
    pub fn set_candles(
        &mut self,
        open: Vec<f32>,
        high: Vec<f32>,
        low: Vec<f32>,
    ) -> Result<(), ConfigError> {
        let n = self.y.len();
        // checked first: `CandleData::new` takes y, which must stay on an error
        if open.len() != n || high.len() != n || low.len() != n {
            return Err(ConfigError::LengthMismatch);
        }
        let close = std::mem::take(&mut self.y);
        self.candles = Some(CandleData::new(open, high, low, close)?);
        Ok(())
    }

    /// Makes y the grid of a heatmap, `columns` wide. A length that does not divide changes nothing.
    pub fn set_heat(
        &mut self,
        columns: usize,
        (x0, dx): (f64, f64),
        (y0, dy): (f64, f64),
        scale: ColorScale,
    ) -> Result<(), ConfigError> {
        let n = self
            .heat
            .as_ref()
            .map_or(self.y.len(), |h| h.data.values().len());
        // checked first: `HeatData::new` takes y, which must stay on an error
        if columns == 0 || !n.is_multiple_of(columns) {
            return Err(ConfigError::LengthMismatch);
        }
        let values = match self.heat.take() {
            Some(h) => h.data.values().to_vec(),
            None => std::mem::take(&mut self.y),
        };
        self.heat = Some(HeatGrid {
            data: HeatData::new(values, columns)?,
            x0,
            dx,
            y0,
            dy,
            scale,
        });
        Ok(())
    }

    pub fn heat(&self) -> Option<&HeatGrid> {
        self.heat.as_ref()
    }

    pub fn candles(&self) -> Option<&CandleData> {
        self.candles.as_ref()
    }

    /// Replaces y and drops the pyramid, which indexes the old values.
    pub fn set_y(&mut self, y: Vec<f32>) {
        self.y = y;
        self.pyr = None;
    }

    /// Appends the shorter of the two lengths and keeps an existing pyramid in step.
    pub fn append(&mut self, x: &[f64], y: &[f32]) {
        let n = aligned_len(x, y);
        let (x, y) = (x.get(..n).unwrap_or(x), y.get(..n).unwrap_or(y));
        self.materialize_x();
        let XData::Stored(stored) = &mut self.x else {
            return;
        };
        self.x_bad = !x_valid_after_append(!self.x_bad, stored.last().copied(), x);
        stored.extend_from_slice(x);
        self.y.extend_from_slice(y);
        if let Some(p) = &mut self.pyr {
            p.extend(&self.y);
        }
    }

    pub fn x(&self) -> Xs<'_> {
        match &self.x {
            XData::Stored(v) => Xs::Slice(v),
            XData::Regular { x0, dx, n } => Xs::Regular {
                x0: *x0,
                dx: *dx,
                n: *n,
            },
        }
    }

    pub fn y(&self) -> &[f32] {
        if let Some(h) = &self.heat {
            return h.data.values();
        }
        self.candles.as_ref().map_or(&self.y, CandleData::close)
    }

    pub fn x_valid(&self) -> bool {
        !self.x_bad
    }

    pub fn ensure_pyramid(&mut self) {
        let y = &self.y;
        self.pyr.get_or_insert_with(|| Pyramid::new(y));
    }

    pub fn pyramid(&self) -> Option<&Pyramid> {
        self.pyr.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_labels_uses_byte_boundaries() {
        assert_eq!(split_labels("aé", &[0, 1, 3]), Some(vec!["a", "é"]));
        assert_eq!(split_labels("", &[0]), Some(vec![]));
    }

    #[test]
    fn split_labels_rejects_bad_offsets() {
        // empty, inside "é", backwards, wrong start, wrong end, past the end
        for bad in [
            &[][..],
            &[0, 2, 3],
            &[0, 3, 1, 3],
            &[1, 3],
            &[0, 1],
            &[0, 9],
        ] {
            assert_eq!(split_labels("aé", bad), None, "{bad:?}");
        }
    }

    #[test]
    fn replacing_y_drops_the_pyramid() {
        let mut s = Series::default();
        s.set_x(vec![0.0, 1.0]);
        s.set_y(vec![1.0, 2.0]);
        s.ensure_pyramid();
        assert_eq!(s.pyramid().map(|p| p.len()), Some(2));
        s.set_y(vec![3.0]);
        assert!(s.pyramid().is_none());
    }

    #[test]
    fn validity_follows_replaced_x() {
        let mut s = Series::default();
        assert!(s.x_valid());
        s.set_x(vec![1.0, 0.0]);
        assert!(!s.x_valid());
        s.set_x(vec![0.0, 1.0]);
        assert!(s.x_valid());
    }

    #[test]
    fn append_aligns_and_keeps_the_pyramid_in_step() {
        let mut s = Series::default();
        s.append(&[0.0, 1.0, 2.0], &[1.0, 2.0]);
        assert_eq!((s.x().len(), s.y().len()), (2, 2));
        s.ensure_pyramid();
        s.append(&[3.0], &[4.0, 5.0]);
        assert_eq!(s.y(), [1.0, 2.0, 4.0]);
        assert_eq!(s.pyramid().map(|p| p.len()), Some(3));
        assert!(s.x_valid());
        s.append(&[0.0], &[0.0]);
        assert!(!s.x_valid());
    }

    #[test]
    fn ignored_len_counts_the_unpaired_values() {
        assert_eq!(ignored_len(&[0.0; 3], &[0.0; 5]), 2);
        assert_eq!(ignored_len(&[0.0; 4], &[0.0; 2]), 2);
        assert_eq!(ignored_len(&[0.0; 3], &[0.0; 3]), 0);
    }

    #[test]
    fn x_validity_is_tracked_across_appends() {
        assert!(x_valid_after_append(true, None, &[]));
        assert!(x_valid_after_append(true, None, &[0.0, 0.0, 1.0]));
        assert!(!x_valid_after_append(true, None, &[1.0, 0.0]));
        assert!(!x_valid_after_append(true, None, &[0.0, f64::NAN]));
        assert!(x_valid_after_append(true, Some(1.0), &[1.0, 2.0]));
        assert!(!x_valid_after_append(true, Some(3.0), &[2.0]));
        assert!(!x_valid_after_append(true, Some(3.0), &[f64::INFINITY]));
        assert!(x_valid_after_append(true, Some(3.0), &[]));
        // once broken, stays broken
        assert!(!x_valid_after_append(false, Some(0.0), &[1.0]));
    }

    #[test]
    fn aligned_len_is_the_shorter_side() {
        assert_eq!(aligned_len(&[0.0; 3], &[0.0; 5]), 3);
        assert_eq!(aligned_len(&[0.0; 4], &[0.0; 2]), 2);
    }

    #[test]
    fn a_window_change_leaves_the_series_and_its_pyramid_alone() {
        use oviyan_core::dl::Builder;
        use oviyan_core::layout::ChartConfig;
        use oviyan_core::layout::line::{LineScratch, build_line_prevalidated};
        use oviyan_core::text::FixedWidth;

        let n = 2_000;
        let mut s = Series::default();
        s.set_x((0..n).map(f64::from).collect::<Vec<_>>());
        s.set_y((0..n).map(|i| ((i * 37) % 101) as f32).collect::<Vec<_>>());
        s.ensure_pyramid();
        let (x, y) = (s.x().as_slice().unwrap().to_vec(), s.y().to_vec());
        let pyramid = s.pyramid().map(|p| p as *const _);

        let (mut scratch, mut b) = (LineScratch::default(), Builder::new());
        let mut lay = |x_domain| {
            let cfg = ChartConfig {
                x_domain,
                ..Default::default()
            };
            build_line_prevalidated(
                &cfg,
                s.x(),
                s.y(),
                s.pyramid(),
                &FixedWidth::default(),
                &mut scratch,
                &mut b,
            )
            .unwrap();
            b.finish().to_owned()
        };
        let whole = lay(None);
        let window = lay(Some((400.0, 600.0)));
        assert_ne!(whole, window);
        assert_eq!(lay(None), whole); // the window left nothing behind

        assert_eq!((s.x().as_slice(), s.y()), (Some(&x[..]), &y[..]));
        assert_eq!(s.pyramid().map(|p| p as *const _), pyramid);
    }
}
