/// Whether `segments`, the text a range's lines draw, is `flow_text`, the
/// source between its ends.
///
/// White space is not compared: how much of it the lines draw is layout's
/// to decide. They draw none where a paragraph starts or ends, and one space
/// where an element's text and the text around it each have their own. Every
/// other character has to be there, in order, and nothing else.
pub(super) fn source_segments_match(flow_text: &str, segments: &[String]) -> bool {
    let drawn = segments.iter().flat_map(|segment| segment.chars());
    flow_text
        .chars()
        .filter(is_solid)
        .eq(drawn.filter(is_solid))
}

/// Not white space CSS collapses: an ideographic or a no-break space is a
/// character like any other.
fn is_solid(character: &char) -> bool {
    !character.is_ascii_whitespace()
}

#[cfg(test)]
mod tests {
    use super::source_segments_match;

    #[test]
    fn accepts_only_whitespace_between_exact_source_segments() {
        let segments = ["first".to_owned(), "second".to_owned()];

        assert!(source_segments_match(
            "first \t\n\u{000C}\r second",
            &segments
        ));
        assert!(!source_segments_match("first hidden second", &segments));
        assert!(!source_segments_match("firstthird", &segments));
        assert!(!source_segments_match("first\u{00A0}second", &segments));
        assert!(!source_segments_match("first\u{3000}second", &segments));
    }

    #[test]
    fn accepts_whitespace_no_line_draws_at_either_end() {
        let segments = ["first".to_owned(), "second".to_owned()];

        assert!(source_segments_match("\n  first second\n  ", &segments));
        assert!(!source_segments_match("hidden first second", &segments));
        assert!(!source_segments_match("first second hidden", &segments));
        assert!(!source_segments_match("first second\u{3000}", &segments));
    }

    #[test]
    fn accepts_whitespace_layout_collapsed_around_an_element() {
        let segments = ["one two three".to_owned()];

        assert!(source_segments_match("one  two  three", &segments));
        assert!(!source_segments_match("one  two  four", &segments));
    }
}
