//! XML text and attribute escaping, and the number format.

/// The character actually drawn. The canvas draws every ASCII whitespace character as a space,
/// so those become U+0020; any other character XML 1.0 cannot hold becomes U+FFFD.
fn clean(c: char) -> char {
    match c {
        '\t' | '\n' | '\r' | '\u{c}' => ' ',
        '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => '\u{fffd}',
        c => c,
    }
}

/// The text as it will be drawn, not yet escaped: what fonts are asked to shape.
#[cfg(feature = "png")]
pub(crate) fn normalise(s: &str) -> std::borrow::Cow<'_, str> {
    if s.chars().all(|c| clean(c) == c) {
        s.into()
    } else {
        s.chars().map(clean).collect::<String>().into()
    }
}

/// Text for element content or an attribute value.
pub(crate) fn text(s: &str, out: &mut String) {
    for c in s.chars() {
        match clean(c) {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
}

/// `{:.2}` with trailing zeros trimmed; `-0.00` is `0`.
pub(crate) fn num(v: f32, out: &mut String) {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    out.push_str(if s == "-0" || s.is_empty() { "0" } else { s });
}

/// `#rrggbb`, and the opacity (`alpha / 255` to 3 decimals) unless it is opaque.
pub(crate) fn colour(rgba: u32) -> (String, Option<String>) {
    let hex = format!("#{:06x}", rgba >> 8);
    let a = rgba & 0xff;
    if a == 255 {
        return (hex, None);
    }
    let mut o = String::new();
    num_3(f32::from(a as u8) / 255.0, &mut o);
    (hex, Some(o))
}

fn num_3(v: f32, out: &mut String) {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    out.push_str(if s.is_empty() { "0" } else { s });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(s: &str) -> String {
        let mut o = String::new();
        text(s, &mut o);
        o
    }

    fn n(v: f32) -> String {
        let mut o = String::new();
        num(v, &mut o);
        o
    }

    #[test]
    fn markup_is_escaped() {
        assert_eq!(t("<img onerror=x>"), "&lt;img onerror=x&gt;");
        assert_eq!(t("a&b\"c'"), "a&amp;b&quot;c&apos;");
    }

    #[test]
    fn whitespace_and_illegal_characters() {
        assert_eq!(t("a\tb\nc\rd\u{c}e"), "a b c d e");
        assert_eq!(
            t("a\u{0}b\u{b}c\u{1f}d\u{fffe}e\u{ffff}"),
            "a\u{fffd}b\u{fffd}c\u{fffd}d\u{fffd}e\u{fffd}"
        );
        assert_eq!(t("தமிழ் 👍🏽"), "தமிழ் 👍🏽");
    }

    #[test]
    fn numbers() {
        assert_eq!(n(1.0), "1");
        assert_eq!(n(1.5), "1.5");
        assert_eq!(n(1.234), "1.23");
        assert_eq!(n(-0.001), "0");
        assert_eq!(n(0.0), "0");
        assert_eq!(n(-3.25), "-3.25");
        assert_eq!(n(100.0), "100");
    }

    #[test]
    fn colours() {
        assert_eq!(colour(0x11223344), ("#112233".into(), Some("0.267".into())));
        assert_eq!(colour(0xFF0000FF), ("#ff0000".into(), None));
        assert_eq!(colour(0xFF000000), ("#ff0000".into(), Some("0".into())));
    }
}
