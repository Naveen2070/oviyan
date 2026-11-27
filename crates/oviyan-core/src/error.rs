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
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_error_codes_are_stable() {
        const LAST_CODE: u32 = 13;
        assert_eq!(ConfigError::InvalidDpr.code(), 1);
        assert_eq!(ConfigError::InvalidFontSize.code(), 11);
        assert_eq!(ConfigError::OptionsTruncated.code(), 12);
        assert_eq!(ConfigError::OptionsBadValue.code(), 13);
        for c in 1..=LAST_CODE {
            assert_eq!(ConfigError::from_code(c).map(ConfigError::code), Some(c));
        }
        assert_eq!(ConfigError::from_code(0), None);
        assert_eq!(ConfigError::from_code(LAST_CODE + 1), None);
    }
}
