//! Invalid *configuration* is an error; bad *data* is never one (it becomes gaps or an empty list).

/// Stable numeric codes, safe to hand across an FFI boundary.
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
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_error_codes_are_stable() {
        assert_eq!(ConfigError::InvalidDpr.code(), 1);
        assert_eq!(ConfigError::InvalidFontSize.code(), 11);
        for c in 1..=11 {
            assert_eq!(ConfigError::from_code(c).unwrap().code(), c);
        }
        assert_eq!(ConfigError::from_code(0), None);
        assert_eq!(ConfigError::from_code(12), None);
    }
}
