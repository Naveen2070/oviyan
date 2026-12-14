use oviyan_core::dl::DecodeError;
use std::fmt;

/// Why `svg` returned no output.
#[derive(Debug, Clone, PartialEq)]
pub enum ExportError {
    /// A part is not a valid display list.
    Decode(DecodeError),
    /// An option is not usable; the text names it.
    InvalidOption(&'static str),
    /// A size or position is not finite, or a width or height is not above zero.
    BadSize,
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::Decode(e) => write!(f, "invalid display list: {e:?}"),
            ExportError::InvalidOption(what) => write!(f, "invalid option: {what}"),
            ExportError::BadSize => f.write_str("bad size or position"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<DecodeError> for ExportError {
    fn from(e: DecodeError) -> Self {
        ExportError::Decode(e)
    }
}
