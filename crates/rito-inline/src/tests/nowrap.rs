//! Text that asks not to wrap. A page clips what runs past it and has no
//! overflow to scroll to, so such text stays on one line only while the
//! line can hold it.

use super::*;

fn style(size: f32, mode: TextWrapMode) -> InlineFormattingStyle {
    let mut style = tinos_style(0.0);
    style.font.size = px(size);
    style.text_flow.text_wrap_mode = mode;
    style
}

/// The lines of one flow of text items, each with its own wrap mode.
fn lines(items: &[(&str, TextWrapMode)], inline_size: f64) -> Vec<String> {
    let mut inline = InlineStyleTable::new(items.len());
    let mut text = String::new();
    let flow = items
        .iter()
        .enumerate()
        .map(|(node, (item, mode))| {
            text.push_str(item);
            InlineItem::Text {
                text: (*item).to_owned(),
                style: inline
                    .intern_for_node(node, style(16.0, *mode))
                    .expect("style interns"),
                baseline_shift_px: 0.0,
                ruby_annotation: None,
            }
        })
        .collect();
    let tree = FormattingTree::with_styles(
        vec![FormattingNode {
            style: rito_style_contract::LayoutStyleId::from_raw(0),
            content: FormattingNodeContent::InlineFlow { items: flow },
            children: Vec::new(),
        }],
        FormattingNodeId(0),
        rito_fragment::FormattingTreeStyles {
            layout: LayoutStyleTable::new(0),
            inline,
        },
    )
    .expect("inline tree builds");
    let context = ParleyInlineContext::new(vec![tinos_bytes()]).expect("context builds");
    let outcome = context
        .layout(
            &tree,
            FormattingNodeId(0),
            &ConstraintSpace::continuous(inline_size),
            None,
            &CancelFlag::new(),
        )
        .expect("layout succeeds");
    line_texts(&outcome, &text)
}

const PROSE: &str = "The quick brown fox jumps over the lazy dog and runs on";

#[test]
fn text_too_long_for_a_line_wraps_as_if_it_had_not_asked() {
    for inline_size in [60.0, 90.0, 137.5, 200.0] {
        let wrapped = lines(&[(PROSE, TextWrapMode::Wrap)], inline_size);
        assert!(wrapped.len() > 1);
        assert_eq!(
            lines(&[(PROSE, TextWrapMode::NoWrap)], inline_size),
            wrapped,
            "{inline_size}"
        );
    }
}

#[test]
fn text_a_line_can_hold_is_not_broken() {
    assert_eq!(lines(&[(PROSE, TextWrapMode::NoWrap)], 600.0), [PROSE]);
    // It moves to the next line whole rather than split where this one ends.
    let items = [
        ("Chapter one of ", TextWrapMode::Wrap),
        ("The Long Way Home", TextWrapMode::NoWrap),
        (" begins", TextWrapMode::Wrap),
    ];
    assert_eq!(
        lines(&items, 150.0),
        ["Chapter one of ", "The Long Way Home ", "begins"]
    );
}

#[test]
fn a_word_with_nowhere_to_break_still_overflows() {
    assert_eq!(
        lines(&[("Donaudampfschiff ab", TextWrapMode::NoWrap)], 40.0),
        ["Donaudampfschiff ", "ab"]
    );
}
