use oviyan_core::dl::DecodeError;
use std::fmt;

/// Why `svg` returned no output.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ExportError {
    /// A part is not a valid display list.
    Decode(DecodeError),
    /// An option is not usable; the text names it.
    InvalidOption(&'static str),
    /// A size or position is not finite, or a width or height is not above zero.
    BadSize,
    /// No font has a glyph for this character (PNG and PDF only).
    MissingGlyph(char),
    /// The bytes are not a usable TTF or OTF font.
    BadFont,
    /// A font file, the picture or the page is over its limit.
    TooLarge,
    /// A library refused to parse, draw or encode; the text says which step.
    Render(&'static str),
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::Decode(e) => write!(f, "invalid display list: {e:?}"),
            ExportError::InvalidOption(what) => write!(f, "invalid option: {what}"),
            ExportError::BadSize => f.write_str("bad size or position"),
            ExportError::MissingGlyph(c) => write!(f, "no font has a glyph for {c:?}"),
            ExportError::BadFont => f.write_str("not a usable TTF or OTF font"),
            ExportError::TooLarge => f.write_str("over a size limit"),
            ExportError::Render(step) => write!(f, "could not {step}"),
        }
    }
}

impl std::error::Error for ExportError {}

impl From<DecodeError> for ExportError {
    fn from(e: DecodeError) -> Self {
        ExportError::Decode(e)
    }
}
