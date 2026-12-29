//! The reader's typography overrides: how far each reaches, and the bytes a
//! request carries them in.

use crate::runtime::tests::fixture::fixture_epub_with_chapter_and_stylesheet;

use super::{
    convert::layout_config,
    tests::{open_test_session, request},
    *,
};

const SESSION: u64 = 331;

/// A chapter whose every paragraph the book gives its own line height.
fn spaced_paragraphs_epub() -> Vec<u8> {
    let paragraphs = (0..160)
        .map(|index| format!("<p>Paragraph {index} sits on lines the book spaced itself.</p>"))
        .collect::<String>();
    let chapter = format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><link rel="stylesheet" href="style.css"/></head><body>{paragraphs}</body></html>"#
    );
    fixture_epub_with_chapter_and_stylesheet(chapter.as_bytes(), "p { line-height: 3; }")
}

fn page_count(line_height_override: Option<f64>, line_height_force: bool) -> u32 {
    styled_page_count(line_height_override, line_height_force, None)
}

fn styled_page_count(
    line_height_override: Option<f64>,
    line_height_force: bool,
    user_stylesheet: Option<&str>,
) -> u32 {
    let mut session = open_test_session(SESSION, spaced_paragraphs_epub()).expect("opens");
    let mut first = request(SESSION, 1, "");
    first.layout.line_height_override = line_height_override;
    first.layout.line_height_force = line_height_force;
    first.layout.user_stylesheet = user_stylesheet.map(str::to_owned);
    let artifact = session.request_artifact(first).expect("chapter resolves");
    match session
        .resolve_navigation(ReaderNavigationRequest {
            session_id: SESSION,
            query: ReaderNavigationQuery::Layout {
                artifact_id: artifact.artifact_id,
                whole: true,
            },
        })
        .expect("layout resolves")
    {
        ReaderNavigationResult::Layout(layout) => layout.page_count,
        other => panic!("a layout answer: {other:?}"),
    }
}

#[test]
fn an_unforced_override_yields_to_the_books_own_declarations() {
    let as_written = page_count(None, false);
    let unforced = page_count(Some(1.0), false);
    let forced = page_count(Some(1.0), true);

    assert!(as_written > 2, "the fixture spans several pages");
    assert_eq!(
        unforced, as_written,
        "the book spaced its paragraphs itself, so an unforced override leaves them"
    );
    assert!(
        forced < as_written,
        "a forced override tightens them: {forced} pages against {as_written}"
    );
}

#[test]
fn a_force_flag_reaches_the_engine_only_with_its_override() {
    let mut layout = request(SESSION, 1, "").layout;
    layout.line_height_force = true;
    layout.font_family_force = true;
    let config = layout_config(layout.clone()).expect("layout converts");
    assert_eq!(config.line_height_force, None);
    assert_eq!(config.font_family_force, None);

    layout.line_height_override = Some(1.5);
    layout.font_family_override = Some("serif".to_owned());
    layout.font_family_force = false;
    let config = layout_config(layout).expect("layout converts");
    assert_eq!(config.line_height_force, Some(true));
    assert_eq!(config.font_family_force, Some(false));
}

/// A chapter of long paragraphs the book asks not to wrap, one of them in
/// its own `style` attribute.
fn unwrapped_paragraphs_epub() -> Vec<u8> {
    let words = "These words run on well past the edge of any page. ".repeat(6);
    let chapter = format!(
        r#"<html xmlns="http://www.w3.org/1999/xhtml"><head><link rel="stylesheet" href="style.css"/></head><body><p>{words}</p><p><span style="text-wrap-mode: nowrap">{words}</span></p></body></html>"#
    );
    fixture_epub_with_chapter_and_stylesheet(
        chapter.as_bytes(),
        "p { white-space: nowrap !important; }",
    )
}

/// The right edge of the widest text on the first page.
fn text_reaches(user_stylesheet: Option<&str>) -> f64 {
    let mut session = open_test_session(SESSION, unwrapped_paragraphs_epub()).expect("opens");
    let mut first = request(SESSION, 1, "");
    first.layout.user_stylesheet = user_stylesheet.map(str::to_owned);
    let artifact = session.request_artifact(first).expect("chapter resolves");
    session
        .read_page(artifact.artifact_id, artifact.local_page_index)
        .expect("page reads")
        .hits
        .iter()
        .map(|hit| hit.bounds.x + hit.bounds.width)
        .fold(0.0, f64::max)
}

#[test]
fn a_user_stylesheet_outranks_the_book_only_where_it_is_important() {
    let page = request(SESSION, 1, "").layout.viewport_width;
    assert!(text_reaches(None) > page, "the book runs off its page");
    assert_eq!(
        text_reaches(Some("* { text-wrap-mode: wrap }")),
        text_reaches(None),
        "a plain user declaration yields to the book's own"
    );
    assert!(
        text_reaches(Some("* { text-wrap-mode: wrap !important }")) <= page,
        "an important one outranks its stylesheet and its style attributes"
    );
}

#[test]
fn a_typography_override_follows_the_user_stylesheet_as_a_rule_on_every_element() {
    let forced = page_count(Some(1.0), true);
    assert_eq!(
        styled_page_count(Some(1.0), true, Some("* { line-height: 3 !important }")),
        forced,
        "it has the last word against another rule on every element"
    );
    assert_eq!(
        styled_page_count(Some(1.0), true, Some("p { line-height: 3 !important }")),
        page_count(None, false),
        "a more specific selector has it over the override"
    );
}

#[test]
fn a_user_stylesheets_imports_and_fonts_are_passed_over() {
    let page = request(SESSION, 1, "").layout.viewport_width;
    let css = "@import url(other.css); \
        @font-face { font-family: Host; src: url(host.ttf) } \
        * { text-wrap-mode: wrap !important }";
    assert!(
        text_reaches(Some(css)) <= page,
        "the rules after them apply"
    );
}

#[test]
fn a_user_stylesheet_changes_with_the_layout_that_carries_it() {
    let mut session = open_test_session(SESSION, unwrapped_paragraphs_epub()).expect("opens");
    let mut revision = |request_id, css: Option<&str>| {
        let mut asked = request(SESSION, request_id, "");
        asked.layout.user_stylesheet = css.map(str::to_owned);
        let artifact = session.request_artifact(asked).expect("chapter resolves");
        artifact.display_list.bytes
    };
    let written = revision(1, None);
    let wrapped = revision(2, Some("* { text-wrap-mode: wrap !important }"));
    assert_ne!(wrapped, written);
    assert_eq!(revision(3, None), written);
}

#[test]
fn a_user_stylesheet_cannot_name_the_engines_own_properties() {
    let mut session = open_test_session(SESSION, unwrapped_paragraphs_epub()).expect("opens");
    let mut asked = request(SESSION, 1, "");
    asked.layout.user_stylesheet = Some("p { --rito-internal-break-before: always }".to_owned());
    let error = session.request_artifact(asked).expect_err("refused");
    assert_eq!(error.kind, ReaderErrorKind::InvalidLayout);
    session
        .request_artifact(request(SESSION, 2, ""))
        .expect("the session goes on");
}

const USER_STYLESHEET: &str = "* { text-wrap-mode: wrap !important }";

fn artifact_request_fixture() -> ReaderArtifactRequest {
    ReaderArtifactRequest {
        session_id: 7,
        request_id: 12,
        layout: ReaderLayout {
            viewport_width: 393.0,
            viewport_height: 760.0,
            margin_top: 24.0,
            margin_right: 20.0,
            margin_bottom: 24.0,
            margin_left: 20.0,
            spread_mode: ReaderSpreadMode::Double,
            first_page_alone: true,
            spread_gap: 20.0,
            root_font_size: 18.0,
            line_height_override: Some(1.5),
            font_family_override: Some("serif".to_owned()),
            line_height_force: false,
            font_family_force: true,
            user_stylesheet: Some(USER_STYLESHEET.to_owned()),
            render_ratio: 3.0,
        },
        locator: ReaderLocator {
            href: "OEBPS/chapter-2.xhtml".to_owned(),
            anchor_id: None,
            source_point: None,
            source_range: None,
            progression: Some(0.25),
        },
        text_profile: ReaderTextRenderingProfile::PlatformStringRuns,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&hex[index..index + 2], 16).expect("hex"))
        .collect()
}

/// Produced by the encoder; the `rito_flutter` and `@ritojs/core-wasm`
/// request wire tests pin the same bytes.
const ARTIFACT_REQUEST_HEX: &str = concat!(
    "5249544f5245513101000000e90000000000000007000000000000000c000000",
    "000000008c0000000000000000000000009078400000000000c0874000000000",
    "0000384000000000000034400000000000003840000000000000344001000000",
    "010000000000003440000000000000324001000000000000f83f010500000073",
    "657269660000000000000840000101250000002a207b20746578742d77726170",
    "2d6d6f64653a20777261702021696d706f7274616e74207d2500000000000000",
    "150000004f454250532f636861707465722d322e7868746d6c00000001000000",
    "000000d03f00000000",
);

#[test]
fn the_artifact_request_wire_is_pinned_byte_for_byte() {
    let bytes = encode_reader_artifact_request(&artifact_request_fixture()).unwrap();
    assert_eq!(hex(&bytes), ARTIFACT_REQUEST_HEX);
    assert_eq!(
        decode_reader_artifact_request(&unhex(ARTIFACT_REQUEST_HEX)),
        Ok(artifact_request_fixture())
    );
    for length in 0..bytes.len() {
        assert!(decode_reader_artifact_request(&bytes[..length]).is_err());
    }
    // The user stylesheet closes the layout record: a record without it is
    // refused rather than read with a default.
    let layout_length = u64::from_le_bytes(bytes[36..44].try_into().unwrap());
    let closing = 1 + 4 + USER_STYLESHEET.len();
    let mut without_stylesheet = bytes.clone();
    let layout_end = 44 + usize::try_from(layout_length).unwrap();
    without_stylesheet.drain(layout_end - closing..layout_end);
    without_stylesheet[36..44]
        .copy_from_slice(&(layout_length - u64::try_from(closing).unwrap()).to_le_bytes());
    let total = u64::try_from(without_stylesheet.len()).unwrap();
    without_stylesheet[12..20].copy_from_slice(&total.to_le_bytes());
    assert!(decode_reader_artifact_request(&without_stylesheet).is_err());
}
