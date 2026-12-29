//! Tick label placement helpers.

use super::{ChartConfig, LABEL_GAP, TimeAxis, inside};
use crate::dl::Builder;
use crate::dl::ops::{HAlign, VAlign};
use crate::limits::MAX_TICK_LABEL_BYTES;
use crate::text::{TextMeasurer, safe_width};
use crate::ticks::time_ticks;
use crate::timefmt::{civil, english_label};

/// The row of x labels at `top`, each given as (text, pixel centre): a label is pulled inside the
/// viewport, then they are thinned left to right.
pub(crate) fn draw_x(
    cfg: &ChartConfig,
    labels: &[(&str, f64)],
    top: f32,
    measurer: &dyn TextMeasurer,
    b: &mut Builder,
) {
    let vw = f64::from(cfg.width);
    let placed: Vec<(&str, f64, f64)> = labels
        .iter()
        .map(|&(s, centre)| {
            let w: f64 = safe_width(measurer, s, cfg.font_size).into();
            (s, inside(centre, w, vw), w)
        })
        .collect();
    let spans: Vec<(f32, f32)> = placed
        .iter()
        .map(|&(_, c, w)| ((c - w / 2.0) as f32, (c + w / 2.0) as f32))
        .collect();
    for (&(s, c, _), keep) in placed.iter().zip(thin(&spans, LABEL_GAP)) {
        if keep {
            b.text(
                c as f32,
                top,
                cfg.font_size,
                cfg.text_rgba,
                0,
                HAlign::Center,
                VAlign::Top,
                s,
            );
        }
    }
}

/// The time ticks over `x0..x1` as (epoch ms, label); the host's formatter may replace the English
/// label.
pub(crate) fn time_labels(t: &TimeAxis, x0: f64, x1: f64, count: usize) -> Vec<(f64, String)> {
    time_ticks(x0, x1, count, &*t.offsets)
        .iter()
        .map(|k| {
            let host = t.formatter.as_ref().and_then(|f| f.format(k.ms, k.tier));
            let label = host
                .filter(|s| !s.is_empty() && s.len() <= MAX_TICK_LABEL_BYTES)
                .unwrap_or_else(|| english_label(&civil(k.ms + k.offset), k.tier));
            (k.ms, label)
        })
        .collect()
}

/// Greedy left-to-right thinning of label spans `(start, end)`: a label is kept when its start is
/// at least `gap` past the end of the last kept label. Non-finite spans are dropped.
pub fn thin(spans: &[(f32, f32)], gap: f32) -> Vec<bool> {
    let mut last_end: Option<f32> = None;
    spans
        .iter()
        .map(|&(start, end)| {
            let keep = start.is_finite()
                && end.is_finite()
                && last_end.is_none_or(|last| start >= last + gap);
            if keep {
                last_end = Some(end);
            }
            keep
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thin_drops_overlaps_keeps_gaps() {
        let spans = [
            (0.0, 10.0),
            (12.0, 20.0), // starts 2 after: overlaps the gap of 4
            (14.0, 24.0), // 4 after the first: kept
            (f32::NAN, 30.0),
            (28.0, 30.0), // exactly gap after the last kept
            (31.0, f32::INFINITY),
        ];
        assert_eq!(thin(&spans, 4.0), [true, false, true, false, true, false]);
        assert!(thin(&[], 4.0).is_empty());
    }
}
