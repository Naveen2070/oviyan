//! The one opcode table. Builder, decoder and disassembler all read it.

/// `u32::from_le_bytes(*b"OVIY")`.
pub const MAGIC: u32 = u32::from_le_bytes(*b"OVIY");
pub const HEADER_WORDS: usize = 12;
pub const HEADER_BYTES: usize = 48;

pub const FLAG_EMPTY_VIEWPORT: u32 = 1 << 0;
pub const FLAG_HAD_GAPS: u32 = 1 << 1;
pub const FLAG_CLAMPED: u32 = 1 << 2;
pub const FLAG_TRUNCATED_TICKS: u32 = 1 << 3;
pub const FLAG_DROPPED_OPS: u32 = 1 << 4;

pub const OP_CLIP_RECT: u8 = 3;
pub const OP_RESTORE: u8 = 4;
pub const OP_FILL_RECT: u8 = 10;
pub const OP_RECT_BATCH: u8 = 12;
pub const OP_LINE: u8 = 20;
pub const OP_POLYLINE: u8 = 27;
pub const OP_POLYGON: u8 = 28;
pub const OP_TEXT: u8 = 30;
pub const OP_ARC: u8 = 31;

/// Polyline flags bit 0.
pub const POLY_ROUND_CAPS: u32 = 1;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HAlign {
    Left = 0,
    Center = 1,
    Right = 2,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VAlign {
    Top = 0,
    Middle = 1,
    Baseline = 2,
    Bottom = 3,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Auto = 0,
    Ltr = 1,
    Rtl = 2,
}

/// Text flags: bits 0-1 horizontal, bits 2-3 vertical, bits 4-5 direction.
pub fn text_flags(h: HAlign, v: VAlign, d: Dir) -> u32 {
    h as u32 | (v as u32) << 2 | (d as u32) << 4
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpSpec {
    pub code: u8,
    pub name: &'static str,
    /// Fixed float count; for a variable op, the floats before the variable part.
    pub floats: u32,
    pub ints: u32,
    pub variable: bool,
}

const fn op(code: u8, name: &'static str, floats: u32, ints: u32, variable: bool) -> OpSpec {
    OpSpec {
        code,
        name,
        floats,
        ints,
        variable,
    }
}

pub const OPS: &[OpSpec] = &[
    op(OP_CLIP_RECT, "ClipRect", 4, 0, false),
    op(OP_RESTORE, "Restore", 0, 0, false),
    op(OP_FILL_RECT, "FillRect", 5, 1, false),
    op(OP_RECT_BATCH, "RectBatch", 1, 1, true),
    op(OP_LINE, "Line", 5, 2, false),
    op(OP_POLYLINE, "Polyline", 1, 4, true),
    op(OP_POLYGON, "Polygon", 0, 2, true),
    op(OP_TEXT, "Text", 3, 5, false),
    op(OP_ARC, "Arc", 6, 1, false),
];

pub fn spec(code: u8) -> Option<&'static OpSpec> {
    OPS.iter().find(|s| s.code == code)
}

/// `(floats, ints)` consumed by one op. `ints` starts at the op's first int. Polyline consumes
/// `1 + 2 * ints[0]` floats, Polygon `2 * ints[0]`. RectBatch consumes `1 + 4 * ints[0]` floats and
/// `1 + ints[0]` ints. `None` for an unknown code, short `ints` or overflow.
pub fn operand_counts(code: u8, ints: &[u32]) -> Option<(usize, usize)> {
    let s = spec(code)?;
    let n_ints = s.ints as usize;
    if ints.len() < n_ints {
        return None;
    }
    if code == OP_RECT_BATCH {
        let count = *ints.first()? as usize;
        return Some((count.checked_mul(4)?.checked_add(1)?, count.checked_add(1)?));
    }
    let floats = if s.variable {
        let count = *ints.first()? as usize;
        count.checked_mul(2)?.checked_add(s.floats as usize)?
    } else {
        s.floats as usize
    };
    Some((floats, n_ints))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operand_counts_table() {
        assert_eq!(operand_counts(OP_POLYLINE, &[3, 0, 0, 0]), Some((7, 4)));
        assert_eq!(operand_counts(OP_POLYLINE, &[3]), None);
        assert_eq!(operand_counts(99, &[]), None);
        assert_eq!(operand_counts(OP_TEXT, &[0; 5]), Some((3, 5)));
        assert_eq!(operand_counts(OP_RESTORE, &[]), Some((0, 0)));
        assert_eq!(MAGIC.to_le_bytes(), *b"OVIY");
        assert_eq!(HEADER_BYTES, 4 * HEADER_WORDS);
        assert_eq!(
            text_flags(HAlign::Right, VAlign::Bottom, Dir::Rtl),
            2 | 3 << 2 | 2 << 4
        );
    }

    #[test]
    fn polygon_takes_two_floats_a_point() {
        assert_eq!(operand_counts(OP_POLYGON, &[4, 0]), Some((8, 2)));
    }
}
