//! Where a source range's ends stand when they take no text.

use super::super::RuntimeChapterTextSpan;
use super::{
    annotation::point_in, source_point_offset, utf16_slice, RuntimeSourceChapterIndex,
    RuntimeSourcePoint, RuntimeSourceRange,
};

/// `range` with each end on a text node it takes text of.
///
/// An end can take nothing of its own node but white space: the line break
/// between one paragraph's end tag and the next one's start tag, or the
/// indentation the next paragraph's text starts with. No line draws that
/// white space, so no page has a place for it; the end moves to the nearest
/// character the range takes. An end whose node gives the range any other
/// character stays, and so does a range of white space alone.
pub(super) fn onto_text(
    index: &RuntimeSourceChapterIndex,
    range: RuntimeSourceRange,
) -> RuntimeSourceRange {
    let (Some(start), Some(end)) = (
        source_point_offset(index, &range.start),
        source_point_offset(index, &range.end),
    ) else {
        return range;
    };
    // Ruby annotations are laid out apart from the line a range runs along.
    let taken = |span: &&RuntimeChapterTextSpan| {
        !span.annotation && span.normalized_start < end && start < span.normalized_end
    };
    let piece = |span: &RuntimeChapterTextSpan| {
        let from = span.normalized_start.max(start);
        utf16_slice(
            &index.text.normalized_text,
            from,
            span.normalized_end.min(end),
        )
        .map(|text| (from, text))
    };
    let first = index.text.spans.iter().filter(taken).find_map(|span| {
        let (from, text) = piece(span)?;
        let at = text.find(|character: char| !character.is_ascii_whitespace())?;
        Some(point_in(span, from + utf16_len(&text[..at])))
    });
    let last = index
        .text
        .spans
        .iter()
        .rev()
        .filter(taken)
        .find_map(|span| {
            let (from, text) = piece(span)?;
            let drawn = text.trim_end_matches(|character: char| character.is_ascii_whitespace());
            (!drawn.is_empty()).then(|| point_in(span, from + utf16_len(drawn)))
        });
    RuntimeSourceRange {
        start: moved(range.start, first),
        end: moved(range.end, last),
    }
}

fn moved(point: RuntimeSourcePoint, onto: Option<RuntimeSourcePoint>) -> RuntimeSourcePoint {
    match onto {
        Some(onto) if onto.node_path != point.node_path => onto,
        _ => point,
    }
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}
