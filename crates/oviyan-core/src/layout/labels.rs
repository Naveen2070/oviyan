//! Tick label placement helpers.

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
