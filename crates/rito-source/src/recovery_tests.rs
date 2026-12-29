use super::recover_markup;
use crate::{SourceArena, SourceNodeKind};

fn recovered_body(body: &str) -> String {
    let recovered = recover_markup(&format!("<html><body>{body}</body></html>"));
    SourceArena::from_xhtml(&recovered).expect("recovered markup is well formed");
    recovered
        .strip_prefix("<html><body>")
        .and_then(|rest| rest.strip_suffix("</body></html>"))
        .expect("the body is kept")
        .to_owned()
}

#[test]
fn repairs_an_unclosed_element_at_its_ancestors_close() {
    let source = "<html><body><div><p>a</p></body></html>";
    let repaired = recover_markup(source);
    assert_eq!(repaired, "<html><body><div><p>a</p></div></body></html>");
}

#[test]
fn drops_an_orphan_close_tag() {
    let source = "<html><body><p>a</p></div></body></html>";
    let repaired = recover_markup(source);
    assert_eq!(repaired, "<html><body><p>a</p></body></html>");
}

#[test]
fn closes_everything_left_open_at_the_end() {
    let source = "<html><body><p>a";
    let repaired = recover_markup(source);
    assert_eq!(repaired, "<html><body><p>a</p></body></html>");
}

#[test]
fn well_formed_markup_needs_no_repair() {
    let source = "<html><body><p>a</p><br/><img src=\"x\"/></body></html>";
    assert_eq!(recover_markup(source), source);
}

#[test]
fn a_repaired_source_parses_into_a_full_tree() {
    // The b39 calibre shape: an unclosed div empties the whole chapter
    // under strict parsing; the recovery attempt must lay the story.
    let source = "<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><div class=\"a\"><p>story</p></body></html>";
    let arena = crate::SourceArena::from_xhtml(source).expect("recovers");
    let text: String = arena
        .descendants(arena.root())
        .filter_map(|(_, node)| node.as_text().map(str::to_owned))
        .collect();
    assert_eq!(text, "story");
}

#[test]
fn an_attribute_without_a_value_has_an_empty_one() {
    assert_eq!(
        recovered_body(r#"<img class="fit" src="../image/m-001.jpg" alt />"#),
        r#"<img class="fit" src="../image/m-001.jpg" alt=""/>"#
    );
    assert_eq!(
        recovered_body(r#"<img src="a.jpg" alt class="b"/>"#),
        r#"<img src="a.jpg" alt="" class="b"/>"#
    );
}

#[test]
fn attributes_are_read_as_html_reads_them() {
    for (source, expected) in [
        ("<p class=a id = 'b'>x</p>", r#"<p class="a" id="b">x</p>"#),
        ("<img src=a.jpg/>", r#"<img src="a.jpg"/>"#),
        (
            "<p id=\"a\"class=\"b\">x</p>",
            r#"<p id="a" class="b">x</p>"#,
        ),
        ("<p id=\"a\" id=\"b\">x</p>", r#"<p id="a">x</p>"#),
        (
            "<p title='say \"a<b\"'>x</p>",
            r#"<p title="say &quot;a&lt;b&quot;">x</p>"#,
        ),
        // Names XML cannot hold go; what they stood beside stays.
        ("<p \" 1a=\"x\" id=\"a\">x</p>", r#"<p id="a">x</p>"#),
        ("<P CLASS=\"a\">x</P>", r#"<p class="a">x</p>"#),
        ("<p>a</p class=\"b\">", "<p>a</p>"),
    ] {
        assert_eq!(recovered_body(source), expected, "{source}");
    }
}

#[test]
fn a_less_than_sign_that_begins_no_tag_is_text() {
    assert_eq!(
        recovered_body("<p>1 < 2 <3 <我> ]]></p>"),
        "<p>1 &lt; 2 &lt;3 &lt;我> ]]&gt;</p>"
    );
    assert_eq!(
        recovered_body("<script>if (a<b) {}</script><style>p > a {}</style>"),
        "<script>if (a&lt;b) {}</script><style>p > a {}</style>"
    );
}

#[test]
fn content_after_the_document_ends_is_still_content() {
    assert_eq!(
        recover_markup(
            "<html><head><title>a</title></head><body><p>a</p></body></html>\
             <html><head><title>b</title></head><body><p>b</p></body></html>"
        ),
        "<html><head><title>a</title></head><body><p>a</p>\
         <title>b</title><p>b</p></body></html>"
    );
    assert_eq!(
        recover_markup("<html><head><title>a</title><body><p>a</p></body></html>"),
        "<html><head><title>a</title></head><body><p>a</p></body></html>"
    );
}

#[test]
fn a_prefix_nothing_declares_is_declared() {
    let source = r##"<html xmlns:b="urn:b"><body><a epub:type="noteref" href="#n">1</a><o:p b:c="d">x</o:p></body></html>"##;
    assert!(SourceArena::from_xhtml(source).is_ok());
    assert_eq!(
        recover_markup(source),
        r##"<html xmlns:epub="http://www.idpf.org/2007/ops" xmlns:o="urn:undeclared:o" xmlns:b="urn:b"><body><a epub:type="noteref" href="#n">1</a><o:p b:c="d">x</o:p></body></html>"##
    );
}

#[test]
fn a_source_cut_short_keeps_what_came_before() {
    for cut in ["<p>a</p><p cla", "<p>a</p><img src=\"x"] {
        assert_eq!(
            recover_markup(&format!("<html><body>{cut}")),
            "<html><body><p>a</p></body></html>",
            "{cut}"
        );
    }
}

#[test]
fn recovery_reads_well_formed_sources_as_the_strict_parse_does() {
    let source = r##"<?xml version="1.0"?><!-- c --><html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>t &amp; u</title><style><![CDATA[a > b {}]]></style></head>
<body epub:type="bodymatter"><svg viewBox="0 0 1 1" xmlns="http://www.w3.org/2000/svg"><linearGradient id="g"/></svg>
<p>a<br/>b <ruby>c<rt>d</rt></ruby>&#160;</p><![CDATA[<e>]]></body></html>"##;
    let nodes = |source: &str| {
        let arena = SourceArena::from_xhtml(source).expect("parses");
        arena
            .iter()
            .filter(|(_, node)| !matches!(&node.kind, SourceNodeKind::Text(text) if text.trim().is_empty()))
            .map(|(_, node)| format!("{:?}", node.kind))
            .collect::<Vec<_>>()
    };
    assert_eq!(nodes(&recover_markup(source)), nodes(source));
}

#[test]
fn a_comment_xml_forbids_still_parts_the_text_around_it() {
    for comment in ["<!-- a -- b -->", "<!--->-->", "<?php x ?>"] {
        let source = format!("<html><body><p>one{comment}two</p></body></html>");
        let arena = SourceArena::from_xhtml(&source).expect("recovers");
        let texts = arena
            .iter()
            .filter_map(|(_, node)| node.as_text())
            .collect::<Vec<_>>();
        assert_eq!(texts, ["one", "two"], "{comment}");
    }
}
