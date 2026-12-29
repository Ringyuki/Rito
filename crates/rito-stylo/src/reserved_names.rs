use std::borrow::Cow;

/// The custom properties this adapter carries declarations in. A
/// publication that could name one would steer the engine from its CSS.
const RESERVED_PREFIX: &str = "--rito-internal-";

/// Whether `css` names a property reserved for this adapter, spelled out or
/// through escapes.
pub fn names_reserved_property(css: &str) -> bool {
    unescape(css).contains(RESERVED_PREFIX)
}

/// `css` with every escape replaced by the character it stands for
/// (CSS Syntax 3, "consume an escaped code point").
fn unescape(css: &str) -> Cow<'_, str> {
    if !css.contains('\\') {
        return Cow::Borrowed(css);
    }
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        rest = &rest[at + 1..];
        let digits = rest
            .bytes()
            .take(6)
            .take_while(u8::is_ascii_hexdigit)
            .count();
        if digits == 0 {
            let mut characters = rest.chars();
            out.extend(characters.next());
            rest = characters.as_str();
            continue;
        }
        let code = u32::from_str_radix(&rest[..digits], 16).unwrap_or(0);
        out.push(
            char::from_u32(code)
                .filter(|character| *character != '\0')
                .unwrap_or(char::REPLACEMENT_CHARACTER),
        );
        rest = &rest[digits..];
        // One white space character ends the digits and belongs to the escape.
        rest = rest
            .strip_prefix("\r\n")
            .or_else(|| rest.strip_prefix([' ', '\t', '\n', '\r', '\u{c}']))
            .unwrap_or(rest);
    }
    out.push_str(rest);
    Cow::Owned(out)
}

#[cfg(test)]
mod tests {
    use super::{names_reserved_property, unescape};

    #[test]
    fn a_reserved_name_is_found_however_it_is_spelled() {
        for css in [
            "p { --rito-internal-break-before: always }",
            r"p { \2D\2D rito-internal-break-before: always }",
            r"p { \00002d\00002drito-internal-x: 1 }",
            r"p { --rito\-internal-break-before: always }",
            r"@property --\72 ito-internal-break-before {}",
        ] {
            assert!(names_reserved_property(css), "{css}");
        }
    }

    #[test]
    fn escapes_that_spell_nothing_reserved_are_ordinary_css() {
        for css in [
            r#"@font-face { font-family: "\@宋体" }"#,
            r".contbg { background-image: url(\1Images/contbg.jpg) }",
            r".\31 0 { color: red\9 }",
            r#"p::before { content: "\201C\A" }"#,
            "p { --author-token: 1 }",
            "\\",
        ] {
            assert!(!names_reserved_property(css), "{css}");
        }
    }

    #[test]
    fn an_escape_is_the_character_it_stands_for() {
        assert_eq!(unescape(r"\2D x"), "-x");
        assert_eq!(unescape("\\2D\r\nx"), "-x");
        assert_eq!(unescape(r"\0000410"), "A0");
        assert_eq!(unescape(r"\宋"), "宋");
        assert_eq!(unescape(r"\0 \D800 \110000 "), "\u{fffd}\u{fffd}\u{fffd}");
    }
}
