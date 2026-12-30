//! Invalid *configuration* is an error; bad *data* is never one (it becomes gaps or an empty list).

/// Stable numeric codes, safe to hand across an FFI boundary. Codes are only ever added.
#[non_exhaustive]
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    InvalidDpr = 1,
    InvalidTickCount = 2,
    InvalidDomain = 3,
    InvalidBandPadding = 4,
    InvalidLogDomain = 5,
    ViewportTooLarge = 6,
    InvalidViewport = 7,
    UnsortedX = 8,
    LengthMismatch = 9,
    TooManyItems = 10,
    InvalidFontSize = 11,
    /// The options blob ends inside a record.
    OptionsTruncated = 12,
    /// A known options record has the wrong length, or another bridge input is malformed.
    OptionsBadValue = 13,
    /// More series than `MAX_SERIES`.
    TooManySeries = 14,
    /// A series name longer than `MAX_NAME_BYTES`.
    NameTooLong = 15,
    /// A bar series where only line series are drawn, or more than one bar series.
    BarSeriesUnsupported = 16,
    /// `max_points` above `MAX_TOTAL_POINTS`.
    InvalidPointBudget = 17,
    /// More y axes than `MAX_Y_AXES`.
    TooManyAxes = 18,
    /// A series names a y axis the chart does not have.
    InvalidAxisIndex = 19,
    /// A y axis unit longer than `MAX_UNIT_BYTES`.
    UnitTooLong = 20,
    /// Bar series of one chart do not share one x.
    BarXMismatch = 21,
    /// A bar, area or scatter series beside a candlestick.
    CandlestickMix = 22,
    /// A heatmap beside another series.
    HeatmapMix = 23,
    /// A pie beside another series.
    PieMix = 24,
}

impl ConfigError {
    pub fn code(self) -> u32 {
        self as u32
    }

    pub fn from_code(code: u32) -> Option<ConfigError> {
        use ConfigError::*;
        Some(match code {
            1 => InvalidDpr,
            2 => InvalidTickCount,
            3 => InvalidDomain,
            4 => InvalidBandPadding,
            5 => InvalidLogDomain,
            6 => ViewportTooLarge,
            7 => InvalidViewport,
            8 => UnsortedX,
            9 => LengthMismatch,
            10 => TooManyItems,
            11 => InvalidFontSize,
            12 => OptionsTruncated,
            13 => OptionsBadValue,
            14 => TooManySeries,
            15 => NameTooLong,
            16 => BarSeriesUnsupported,
            17 => InvalidPointBudget,
            18 => TooManyAxes,
            19 => InvalidAxisIndex,
            20 => UnitTooLong,
            21 => BarXMismatch,
            22 => CandlestickMix,
            23 => HeatmapMix,
            24 => PieMix,
            _ => return None,
        })
    }
}

impl core::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid chart config (code {}): {:?}", self.code(), self)
    }
}

impl core::error::Error for ConfigError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_error_codes_are_stable() {
        const LAST_CODE: u32 = 24;
        assert_eq!(ConfigError::InvalidDpr.code(), 1);
        let boxed: Box<dyn core::error::Error> = Box::new(ConfigError::InvalidDpr);
        assert_eq!(
            boxed.to_string(),
            "invalid chart config (code 1): InvalidDpr"
        );
        assert_eq!(ConfigError::InvalidFontSize.code(), 11);
        assert_eq!(ConfigError::OptionsTruncated.code(), 12);
        assert_eq!(ConfigError::OptionsBadValue.code(), 13);
        assert_eq!(ConfigError::TooManySeries.code(), 14);
        assert_eq!(ConfigError::NameTooLong.code(), 15);
        assert_eq!(ConfigError::BarSeriesUnsupported.code(), 16);
        assert_eq!(ConfigError::InvalidPointBudget.code(), 17);
        assert_eq!(ConfigError::TooManyAxes.code(), 18);
        assert_eq!(ConfigError::InvalidAxisIndex.code(), 19);
        assert_eq!(ConfigError::UnitTooLong.code(), 20);
        assert_eq!(ConfigError::BarXMismatch.code(), 21);
        assert_eq!(ConfigError::CandlestickMix.code(), 22);
        assert_eq!(ConfigError::HeatmapMix.code(), 23);
        assert_eq!(ConfigError::PieMix.code(), 24);
        for c in 1..=LAST_CODE {
            assert_eq!(ConfigError::from_code(c).map(ConfigError::code), Some(c));
        }
        assert_eq!(ConfigError::from_code(0), None);
        assert_eq!(ConfigError::from_code(LAST_CODE + 1), None);
    }
}
