//! Construction of production Stylo stylesheet inputs.
//!
//! CSS asks for more than the engine can represent, and Stylo drops what it
//! does not understand the way a browser does, so a publication is never
//! refused for the CSS it carries. The one exception is CSS that names a
//! property the style adapter keeps for itself.

use rito_source::SourceArena;
use rito_stylo::{names_reserved_property, StylesheetInput};

use crate::{
    epub::{join_epub_href, opf_dir, StylesheetSourceLedger},
    xhtml::AuthorStylesheetSource,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StyloSourceSelection {
    pub(crate) document_url: String,
    pub(crate) stylesheets: Vec<StylesheetInput>,
}

/// CSS that names a property reserved for the style adapter. `source_index`
/// is the sheet's cascade ordinal, or the source arena node index of a
/// `style` attribute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReservedPropertyNamed {
    pub(crate) source_index: usize,
}

/// The author stylesheets a chapter cascades, in cascade order. A linked
/// stylesheet the publication does not have is left out, as a browser goes
/// on without a stylesheet it could not load.
pub(crate) fn select_stylo_sources(
    stylesheet_ledger: &StylesheetSourceLedger,
    chapter_href: &str,
    author_stylesheets: &[AuthorStylesheetSource],
) -> Result<StyloSourceSelection, ReservedPropertyNamed> {
    let document_url = publication_url(chapter_href);
    let has_external_source = author_stylesheets
        .iter()
        .any(|source| matches!(source, AuthorStylesheetSource::External { .. }));
    // A chapter of a publication opened from its archive takes the
    // stylesheets it links and embeds and nothing else, as a browser lays
    // it out (a chapter without a `<link>` lays out under the UA sheet
    // alone). A document built through the API without any link keeps the
    // compatibility contract: every publication stylesheet precedes its
    // embedded sheets.
    let implicit = !has_external_source && !stylesheet_ledger.links_only();
    let mut stylesheets = Vec::with_capacity(author_stylesheets.len());
    let mut push = |css: &str, sheet_href: &str, base_url: String, media: &str| {
        let expanded = expand_css_imports(
            css,
            sheet_href,
            stylesheet_ledger,
            &mut vec![normalize_path(sheet_href)],
        );
        let source_index = stylesheets.len();
        admit(source_index, &expanded)?;
        stylesheets.push(StylesheetInput::author(expanded, base_url).with_media(media));
        Ok(())
    };
    if implicit {
        for source in stylesheet_ledger.sources() {
            push(
                source.text(),
                source.href(),
                publication_url(source.href()),
                "",
            )?;
        }
    }
    for source in author_stylesheets {
        match source {
            AuthorStylesheetSource::Embedded { css, media, .. } => {
                push(css, chapter_href, document_url.clone(), media)?;
            }
            AuthorStylesheetSource::External { href, media, .. } => {
                let resolved = resolve_stylesheet_href(chapter_href, href);
                if let Some(css) = linked_stylesheet(stylesheet_ledger, &resolved) {
                    push(css, &resolved, publication_url(&resolved), media)?;
                }
            }
        }
    }
    Ok(StyloSourceSelection {
        document_url,
        stylesheets,
    })
}

/// The hrefs of the linked stylesheets [`select_stylo_sources`] leaves out
/// because the publication does not have them, resolved against the chapter.
pub(crate) fn missing_linked_stylesheets(
    stylesheet_ledger: &StylesheetSourceLedger,
    chapter_href: &str,
    author_stylesheets: &[AuthorStylesheetSource],
) -> Vec<String> {
    author_stylesheets
        .iter()
        .filter_map(|source| match source {
            AuthorStylesheetSource::External { href, .. } => {
                Some(resolve_stylesheet_href(chapter_href, href))
            }
            AuthorStylesheetSource::Embedded { .. } => None,
        })
        .filter(|resolved| linked_stylesheet(stylesheet_ledger, resolved).is_none())
        .collect()
}

/// The publication's stylesheet at a resolved href. A manifest that lists
/// one file twice lists the same text twice.
fn linked_stylesheet<'a>(ledger: &'a StylesheetSourceLedger, resolved: &str) -> Option<&'a str> {
    ledger
        .sources()
        .iter()
        .find(|candidate| normalize_path(candidate.href()) == resolved)
        .map(|source| source.text())
}

fn admit(source_index: usize, css: &str) -> Result<(), ReservedPropertyNamed> {
    if names_reserved_property(css) {
        return Err(ReservedPropertyNamed { source_index });
    }
    Ok(())
}

/// Checks the `style` attributes of a source arena the way selected
/// stylesheets are checked.
pub(crate) fn validate_stylo_source_arena(
    source_arena: &SourceArena,
) -> Result<(), ReservedPropertyNamed> {
    for (node_id, node) in source_arena.iter() {
        let declarations = node
            .as_element()
            .and_then(|element| element.attribute("style"));
        if let Some(declarations) = declarations {
            admit(node_id.index(), declarations)?;
        }
    }
    Ok(())
}

/// Skips a CSS comment body, returning the index after `*/` (or the end).
fn skip_css_comment(bytes: &[u8], mut index: usize) -> usize {
    while index + 1 < bytes.len() {
        if bytes[index] == b'*' && bytes[index + 1] == b'/' {
            return index + 2;
        }
        index += 1;
    }
    bytes.len()
}

/// Expands a sheet's `@import` rules by inlining the imported
/// publication sheet's text at the rule's position, recursively. CSS
/// honours imports only in the sheet's prelude — before any rule other
/// than `@charset`/`@import` — and so does this expansion; later
/// `@import` text stays put and drops in the parser like the browser's.
/// A missing target, an import cycle, or a media list naming anything
/// beyond `all`/`screen` drops the import the way the browser would in
/// this environment. Without the expansion a publication styled through
/// `@import` chains lost its entire author cascade (a real book's
/// paragraphs fell to UA defaults: `line-height: normal`, uncollapsed
/// 1em margins, no text-indent — every page paginated apart from the
/// browser's).
fn expand_css_imports(
    css: &str,
    sheet_href: &str,
    ledger: &StylesheetSourceLedger,
    seen: &mut Vec<String>,
) -> String {
    if seen.len() > 8 {
        return css.to_owned();
    }
    let bytes = css.as_bytes();
    let mut out = String::with_capacity(css.len());
    let mut index = 0;
    loop {
        let rest_start = index;
        // Skip prelude whitespace and comments, copying them through.
        while index < bytes.len() {
            if bytes[index].is_ascii_whitespace() {
                index += 1;
                continue;
            }
            if bytes[index..].starts_with(b"/*") {
                index = skip_css_comment(bytes, index + 2);
                continue;
            }
            break;
        }
        out.push_str(&css[rest_start..index]);
        // Rule-name probes compare BYTES: a str slice at a fixed byte
        // width panics when it lands inside a multibyte char (b11's
        // `.co1/*格伦*/` opens with 6 ASCII bytes and the probe's 8th
        // byte fell inside 格 — the whole book failed to open).
        let rest = &bytes[index..];
        if rest.len() >= 8 && rest[..8].eq_ignore_ascii_case(b"@charset") {
            let end = css[index..]
                .find(';')
                .map_or(css.len(), |at| index + at + 1);
            out.push_str(&css[index..end]);
            index = end;
            continue;
        }
        if !(rest.len() >= 7 && rest[..7].eq_ignore_ascii_case(b"@import")) {
            out.push_str(&css[index..]);
            return out;
        }
        let end = css[index..]
            .find(';')
            .map_or(css.len(), |at| index + at + 1);
        let statement = &css[index + 7..end.saturating_sub(1).max(index + 7)];
        index = end;
        let Some((target, media)) = parse_import_target(statement) else {
            continue;
        };
        let media = media.trim();
        if !media.is_empty()
            && !media
                .split(',')
                .all(|entry| matches!(entry.trim().to_ascii_lowercase().as_str(), "all" | "screen"))
        {
            continue;
        }
        let sheet_dir = opf_dir(sheet_href);
        let resolved = if target.starts_with('/') {
            normalize_path(target.trim_start_matches('/'))
        } else {
            normalize_path(&join_epub_href(sheet_dir, &target))
        };
        if seen.contains(&resolved) {
            continue;
        }
        let Some(imported) = ledger
            .sources()
            .iter()
            .find(|candidate| normalize_path(candidate.href()) == resolved)
        else {
            continue;
        };
        seen.push(resolved);
        let expanded = expand_css_imports(imported.text(), imported.href(), ledger, seen);
        out.push_str(&expanded);
        out.push('\n');
    }
}

/// The import target (unquoted) and the trailing media text of one
/// `@import` statement body (everything between `@import` and `;`).
fn parse_import_target(statement: &str) -> Option<(String, String)> {
    let trimmed = statement.trim_start();
    if trimmed.len() >= 4 && trimmed[..4].eq_ignore_ascii_case("url(") {
        let inner_start = 4;
        let close = trimmed.find(')')?;
        let inner = trimmed[inner_start..close].trim();
        let target = inner.trim_matches('"').trim_matches('\'');
        return Some((target.to_owned(), trimmed[close + 1..].to_owned()));
    }
    let quote = trimmed.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let body = &trimmed[1..];
    let close = body.find(quote)?;
    Some((body[..close].to_owned(), body[close + 1..].to_owned()))
}

fn resolve_stylesheet_href(chapter_href: &str, stylesheet_href: &str) -> String {
    let normalized = stylesheet_href.replace('\\', "/");
    if normalized.starts_with('/') {
        normalize_path(normalized.trim_start_matches('/'))
    } else {
        normalize_path(&join_epub_href(opf_dir(chapter_href), &normalized))
    }
}

fn normalize_path(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    join_epub_href("", &normalized)
}

fn publication_url(href: &str) -> String {
    let path = normalize_path(href);
    let mut encoded = String::with_capacity(path.len());
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~' | b'/' | b'%') {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("https://rito.invalid/publication/{encoded}")
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rito_source::SourceArena;

    use super::{
        missing_linked_stylesheets, publication_url, select_stylo_sources,
        validate_stylo_source_arena, ReservedPropertyNamed,
    };
    use crate::{
        epub::{
            prepare_loaded_document_base, LoadedEpubDocument, LoadedTextResource, PackageDocument,
            PackageMetadata,
        },
        xhtml::AuthorStylesheetSource,
    };

    fn source_id() -> rito_source::NodeId {
        Arc::new(SourceArena::from_xhtml("<html><head/></html>").unwrap()).root()
    }

    fn ledger(stylesheets: &[(&str, &str)]) -> crate::epub::StylesheetSourceLedger {
        let document = LoadedEpubDocument {
            package: PackageDocument {
                metadata: PackageMetadata {
                    title: String::new(),
                    language: String::new(),
                    identifier: String::new(),
                    creator: None,
                },
                manifest: Vec::new(),
                spine: Vec::new(),
                toc: Vec::new(),
                page_progression: Default::default(),
            },
            stylesheets: stylesheets
                .iter()
                .map(|(href, text)| LoadedTextResource {
                    href: (*href).to_owned(),
                    text: (*text).to_owned(),
                })
                .collect(),
            fonts: Vec::new(),
            images: Vec::new(),
            chapters: Vec::new(),
            archive_source: None,
        };
        prepare_loaded_document_base(&document).stylesheet_ledger
    }

    fn embedded(css: &str) -> AuthorStylesheetSource {
        AuthorStylesheetSource::Embedded {
            source_node_id: source_id(),
            css: css.to_owned(),
            media: String::new(),
        }
    }

    fn linked(href: &str) -> AuthorStylesheetSource {
        AuthorStylesheetSource::External {
            source_node_id: source_id(),
            href: href.to_owned(),
            media: String::new(),
        }
    }

    #[test]
    fn import_expansion_probes_rule_names_on_char_boundaries() {
        // b11's sheet opens with a multibyte comment and a selector whose
        // trailing comment puts a CJK char across the 8-byte probe edge
        // (`.co1/*格` is 6 ASCII bytes + 格's first byte) — a str-slice
        // probe panicked inside 格 and the whole book failed to open.
        let ledger = ledger(&[]);
        let css = "/*彩插字体颜色*/\n.co1/*格伦*/{ color: #FFF; }";
        let mut seen = Vec::new();
        let expanded = super::expand_css_imports(css, "Styles/book.css", &ledger, &mut seen);
        assert_eq!(expanded, css);
    }

    #[test]
    fn preserves_document_order_and_assigns_source_specific_base_urls() {
        let ledger = ledger(&[("Styles/book.css", "p { color: red }")]);
        let sources = vec![
            AuthorStylesheetSource::Embedded {
                source_node_id: source_id(),
                css: "h1 { margin: 0 }".to_owned(),
                media: String::new(),
            },
            AuthorStylesheetSource::External {
                source_node_id: source_id(),
                href: "../Styles/book.css".to_owned(),
                media: String::new(),
            },
        ];
        let selection = select_stylo_sources(&ledger, "Text/chapter.xhtml", &sources).unwrap();
        assert_eq!(selection.stylesheets[0].css, "h1 { margin: 0 }");
        assert_eq!(selection.stylesheets[0].base_url, selection.document_url);
        assert_eq!(selection.stylesheets[1].css, "p { color: red }");
        assert_eq!(
            selection.stylesheets[1].base_url,
            "https://rito.invalid/publication/Styles/book.css"
        );
    }

    #[test]
    fn preserves_implicit_all_publication_stylesheets_compatibility() {
        let ledger = ledger(&[
            ("Styles/first.css", "p { color: red }"),
            ("Styles/second.css", "p { color: blue }"),
        ]);
        let embedded = AuthorStylesheetSource::Embedded {
            source_node_id: source_id(),
            css: "p { color: green }".to_owned(),
            media: String::new(),
        };
        let selection = select_stylo_sources(&ledger, "Text/chapter.xhtml", &[embedded]).unwrap();
        assert_eq!(selection.stylesheets.len(), 3);
        assert_eq!(selection.stylesheets[0].css, "p { color: red }");
        assert_eq!(selection.stylesheets[1].css, "p { color: blue }");
        assert_eq!(selection.stylesheets[2].css, "p { color: green }");
    }

    #[test]
    fn a_linked_stylesheet_the_publication_lacks_is_left_out() {
        let ledger = ledger(&[("Styles/book.css", "p { color: red }")]);
        let sources = [linked("../Styles/gone.css"), linked("../Styles/book.css")];
        let selection = select_stylo_sources(&ledger, "Text/chapter.xhtml", &sources).unwrap();
        assert_eq!(selection.stylesheets.len(), 1);
        assert_eq!(selection.stylesheets[0].css, "p { color: red }");
        assert_eq!(
            missing_linked_stylesheets(&ledger, "Text/chapter.xhtml", &sources),
            ["Styles/gone.css"]
        );
    }

    #[test]
    fn a_stylesheet_listed_twice_is_linked_once() {
        let ledger = ledger(&[
            ("Styles/book.css", "p { color: red }"),
            ("Styles/book.css", "p { color: red }"),
        ]);
        let sources = [linked("../Styles/book.css")];
        let selection = select_stylo_sources(&ledger, "Text/chapter.xhtml", &sources).unwrap();
        assert_eq!(selection.stylesheets.len(), 1);
    }

    #[test]
    fn a_stylesheet_brings_its_medium() {
        let ledger = ledger(&[("Styles/print.css", "p { color: red }")]);
        let source = AuthorStylesheetSource::External {
            source_node_id: source_id(),
            href: "../Styles/print.css".to_owned(),
            media: "print".to_owned(),
        };
        let selection = select_stylo_sources(&ledger, "Text/chapter.xhtml", &[source]).unwrap();
        assert_eq!(selection.stylesheets[0].media, "print");
    }

    #[test]
    fn css_the_engine_cannot_represent_never_refuses_the_publication() {
        let ledger = ledger(&[]);
        for css in [
            "p { cursor: help }",
            "p::before { content: \"x\" }",
            "p { color: red; & span { color: blue } }",
            r#"@font-face { font-family: "\@宋体"; panose-1: 2 1 6 0 3 1 1 1 1 1 }"#,
            r".contbg { background-image: url(\1Images/contbg.jpg) }",
            "p { color: red",
            "@page_name { margin: 0 }",
        ] {
            let selection =
                select_stylo_sources(&ledger, "Text/chapter.xhtml", &[embedded(css)]).unwrap();
            assert_eq!(selection.stylesheets.len(), 1, "{css}");
        }
    }

    #[test]
    fn a_reserved_property_is_refused_wherever_it_is_named() {
        let ledger = ledger(&[]);
        for css in [
            "p { --rito-internal-break-before: always }",
            r"p { \2D\2D rito-internal-break-before: always }",
            // An at-rule ahead of it does not hide it.
            "@unknown x; p { --rito-internal-break-before: always }",
        ] {
            assert_eq!(
                select_stylo_sources(
                    &ledger,
                    "Text/chapter.xhtml",
                    &[embedded("p {}"), embedded(css)]
                ),
                Err(ReservedPropertyNamed { source_index: 1 }),
                "{css}"
            );
        }
        let arena = |style: &str| {
            SourceArena::from_xhtml(&format!("<html><body><p style='{style}'/></body></html>"))
                .unwrap()
        };
        assert!(validate_stylo_source_arena(&arena("--rito-internal-x: 1")).is_err());
        assert_eq!(
            validate_stylo_source_arena(&arena(
                "page-break-before: always; box-sizing: border-box"
            )),
            Ok(())
        );
    }

    #[test]
    fn constructs_stable_percent_encoded_publication_urls() {
        assert_eq!(
            publication_url("Text/chapter one.xhtml#start"),
            "https://rito.invalid/publication/Text/chapter%20one.xhtml"
        );
    }
}
