//! Recovery of markup a strict XML parse rejects.
//!
//! Publications carry chapters that are HTML in all but name: attributes
//! without a value, unquoted values, tags left open. An XML parser gives
//! none of such a chapter; this reads it the way an HTML parser does (HTML,
//! "Tokenization" and "Tree construction") and writes it out well formed.

use std::{borrow::Cow, collections::BTreeSet, fmt::Write as _};

use crate::normalizer::{find_protected_section_end, HTML_VOID_ELEMENTS};

/// The namespaces of the prefixes EPUB content documents use. A chapter that
/// uses one without declaring it means that one.
const KNOWN_PREFIXES: &[(&str, &str)] = &[
    ("epub", "http://www.idpf.org/2007/ops"),
    ("m", "http://www.w3.org/1998/Math/MathML"),
    ("svg", "http://www.w3.org/2000/svg"),
    ("xlink", "http://www.w3.org/1999/xlink"),
];

/// `source` as well-formed XML. Of a source that is well formed already it
/// changes nothing a source tree holds.
///
/// - A tag is read by HTML's rules and written with every value quoted: an
///   attribute without a value has an empty one, the first of two with one
///   name counts, and `<` that begins no tag is text.
/// - An element left open when an ancestor closes closes with it, and a
///   close tag that matches nothing open is dropped.
/// - `</body>` and `</html>` end nothing until the source does, and a second
///   `<html>`, `<head>` or `<body>` begins nothing: what follows them is
///   still content.
/// - A namespace prefix nothing declares is declared on the root.
pub(crate) fn recover_markup(source: &str) -> String {
    let mut recovery = Recovery {
        output: String::with_capacity(source.len() + 64),
        ..Recovery::default()
    };
    let mut cursor = 0;
    while let Some(offset) = source[cursor..].find('<') {
        let start = cursor + offset;
        recovery.text(&source[cursor..start]);
        cursor = if let Some(end) = find_protected_section_end(source, start) {
            recovery
                .output
                .push_str(if source[start..].starts_with("<![CDATA[") {
                    &source[start..end]
                } else {
                    // What a comment says can break XML's rules; that it
                    // parts the text around it into two nodes stays, for
                    // positions kept in the chapter count nodes.
                    "<!---->"
                });
            end
        } else if let Some(tag) = read_tag(source, start) {
            let end = tag.end;
            let raw = !tag.closing && !tag.self_closing && is_raw_text_element(&tag.name);
            let raw_end = raw.then(|| find_raw_text_end(source, end, &tag.name));
            recovery.tag(tag);
            if let Some(raw_end) = raw_end {
                recovery.raw_text(&source[end..raw_end]);
            }
            raw_end.unwrap_or(end)
        } else if begins_tag(source, start) {
            // The source ends inside this tag: there is no more to read.
            source.len()
        } else {
            recovery.output.push_str("&lt;");
            start + 1
        };
    }
    recovery.text(&source[cursor..]);
    recovery.finish()
}

#[derive(Default)]
struct Recovery {
    output: String,
    open: Vec<String>,
    /// The one-per-document elements begun so far.
    begun: BTreeSet<String>,
    /// Where the root's attributes go in `output`.
    root_attributes: Option<usize>,
    used_prefixes: BTreeSet<String>,
    declared_prefixes: BTreeSet<String>,
}

impl Recovery {
    fn text(&mut self, text: &str) {
        // XML keeps this for the end of a CDATA section.
        self.output.push_str(&text.replace("]]>", "]]&gt;"));
    }

    fn tag(&mut self, tag: Tag<'_>) {
        // A name XML cannot hold is no element any reader knows.
        if !is_qualified_name(&tag.name) {
            return;
        }
        if tag.closing {
            self.close(&tag.name);
            return;
        }
        let name = tag.name.into_owned();
        let once = matches!(name.as_str(), "html" | "head" | "body");
        if once && !self.begun.insert(name.clone()) {
            return;
        }
        // A body begins where a head left open ends.
        if name == "body" {
            self.close("head");
        }
        self.note_prefix(&name);
        self.output.push('<');
        self.output.push_str(&name);
        self.root_attributes.get_or_insert(self.output.len());
        let mut written = BTreeSet::new();
        for attribute in tag.attributes {
            if is_qualified_name(&attribute.name) && written.insert(attribute.name.clone()) {
                self.attribute(&attribute);
            }
        }
        if tag.self_closing || HTML_VOID_ELEMENTS.contains(&name.as_str()) {
            self.output.push_str("/>");
        } else {
            self.output.push('>');
            self.open.push(name);
        }
    }

    fn attribute(&mut self, attribute: &Attribute<'_>) {
        if let Some(prefix) = attribute.name.strip_prefix("xmlns:") {
            // XML cannot undeclare a prefix.
            if attribute.value.is_empty() {
                return;
            }
            self.declared_prefixes.insert(prefix.to_owned());
        } else {
            self.note_prefix(&attribute.name);
        }
        let value = attribute.value.replace('<', "&lt;").replace('"', "&quot;");
        let _ = write!(self.output, " {}=\"{value}\"", attribute.name);
    }

    fn close(&mut self, name: &str) {
        if matches!(name, "body" | "html") {
            return;
        }
        // `<br></br>` closes an element that is closed already.
        if let Some(index) = self.open.iter().rposition(|open| open == name) {
            self.close_from(index);
        }
    }

    fn close_from(&mut self, index: usize) {
        for name in self.open.drain(index..).rev() {
            let _ = write!(self.output, "</{name}>");
        }
    }

    /// The text of a `<script>` or `<style>`, where `<` begins no tag.
    fn raw_text(&mut self, text: &str) {
        if text.contains("<![CDATA[") || text.contains("<!--") {
            self.output.push_str(text);
        } else {
            self.output.push_str(&text.replace('<', "&lt;"));
        }
    }

    fn note_prefix(&mut self, name: &str) {
        if let Some((prefix, _)) = name.split_once(':') {
            if !matches!(prefix, "xml" | "xmlns") {
                self.used_prefixes.insert(prefix.to_owned());
            }
        }
    }

    fn finish(mut self) -> String {
        self.close_from(0);
        if let Some(at) = self.root_attributes {
            let mut declarations = String::new();
            for prefix in self.used_prefixes.difference(&self.declared_prefixes) {
                let namespace = KNOWN_PREFIXES
                    .iter()
                    .find(|(known, _)| known == prefix)
                    .map_or_else(
                        || Cow::Owned(format!("urn:undeclared:{prefix}")),
                        |(_, namespace)| Cow::Borrowed(*namespace),
                    );
                let _ = write!(declarations, " xmlns:{prefix}=\"{namespace}\"");
            }
            self.output.insert_str(at, &declarations);
        }
        self.output
    }
}

struct Tag<'a> {
    end: usize,
    name: Cow<'a, str>,
    closing: bool,
    self_closing: bool,
    attributes: Vec<Attribute<'a>>,
}

struct Attribute<'a> {
    name: Cow<'a, str>,
    value: &'a str,
}

/// Whether HTML reads the `<` at `start` as the beginning of a tag.
fn begins_tag(source: &str, start: usize) -> bool {
    let bytes = source.as_bytes();
    let name = start + 1 + usize::from(bytes.get(start + 1) == Some(&b'/'));
    bytes.get(name).is_some_and(u8::is_ascii_alphabetic)
}

/// Reads the tag at `start` by HTML's tokenizer; none when no tag begins
/// there or the source ends inside it.
fn read_tag(source: &str, start: usize) -> Option<Tag<'_>> {
    if !begins_tag(source, start) {
        return None;
    }
    let bytes = source.as_bytes();
    let closing = bytes[start + 1] == b'/';
    let name_start = start + 1 + usize::from(closing);
    let mut cursor = skip_until(bytes, name_start, |byte| {
        byte.is_ascii_whitespace() || matches!(byte, b'/' | b'>')
    });
    let name = html_name(&source[name_start..cursor]);
    let mut attributes = Vec::new();
    loop {
        let gap = cursor;
        cursor = skip_until(bytes, cursor, |byte| {
            !byte.is_ascii_whitespace() && byte != b'/'
        });
        match bytes.get(cursor)? {
            b'>' => {
                return Some(Tag {
                    end: cursor + 1,
                    name,
                    closing,
                    self_closing: source[gap..cursor].contains('/'),
                    attributes,
                })
            }
            _ => {
                let (attribute, end) = read_attribute(source, cursor)?;
                attributes.push(attribute);
                cursor = end;
            }
        }
    }
}

fn read_attribute(source: &str, start: usize) -> Option<(Attribute<'_>, usize)> {
    let bytes = source.as_bytes();
    let is_space = |byte: u8| byte.is_ascii_whitespace();
    // An `=` in front is part of the name.
    let name_end = skip_until(bytes, start + 1, |byte| {
        is_space(byte) || matches!(byte, b'/' | b'>' | b'=')
    });
    let name = html_name(source.get(start..name_end)?);
    let after_name = skip_until(bytes, name_end, |byte| !is_space(byte));
    if bytes.get(after_name) != Some(&b'=') {
        return Some((Attribute { name, value: "" }, name_end));
    }
    let value_start = skip_until(bytes, after_name + 1, |byte| !is_space(byte));
    let quote = *bytes.get(value_start)?;
    if matches!(quote, b'"' | b'\'') {
        let end = skip_until(bytes, value_start + 1, |byte| byte == quote);
        bytes.get(end)?;
        let value = &source[value_start + 1..end];
        return Some((Attribute { name, value }, end + 1));
    }
    let mut end = skip_until(bytes, value_start, |byte| is_space(byte) || byte == b'>');
    // An unquoted value runs to the end of the tag, but the slash of a
    // self-closed one is not part of it here: these documents are XHTML.
    if bytes.get(end) == Some(&b'>') && source[value_start..end].ends_with('/') {
        end -= 1;
    }
    let value = &source[value_start..end];
    Some((Attribute { name, value }, end))
}

fn skip_until(bytes: &[u8], start: usize, stop: impl Fn(u8) -> bool) -> usize {
    bytes
        .get(start..)
        .and_then(|rest| rest.iter().position(|byte| stop(*byte)))
        .map_or(bytes.len(), |offset| start + offset)
}

/// HTML names ignore case. Only names in capitals throughout are lowered:
/// SVG's own names (`viewBox`) mix cases, and mean it.
fn html_name(name: &str) -> Cow<'_, str> {
    if name.bytes().any(|byte| byte.is_ascii_uppercase())
        && !name.bytes().any(|byte| byte.is_ascii_lowercase())
    {
        return Cow::Owned(name.to_ascii_lowercase());
    }
    Cow::Borrowed(name)
}

/// Whether XML can hold `name`, as a name with at most one prefix.
fn is_qualified_name(name: &str) -> bool {
    let is_part = |part: &str| {
        let mut characters = part.chars();
        characters
            .next()
            .is_some_and(|first| first.is_alphabetic() || first == '_')
            && characters.all(|character| {
                character.is_alphanumeric() || matches!(character, '-' | '_' | '.')
            })
    };
    match name.split_once(':') {
        Some((prefix, local)) => is_part(prefix) && is_part(local),
        None => is_part(name),
    }
}

fn is_raw_text_element(name: &str) -> bool {
    matches!(name, "script" | "style")
}

/// Where the close tag of the raw text element `name` begins.
fn find_raw_text_end(source: &str, start: usize, name: &str) -> usize {
    source[start..]
        .match_indices("</")
        .map(|(offset, _)| start + offset)
        .find(|&at| {
            source
                .as_bytes()
                .get(at + 2..at + 2 + name.len())
                .is_some_and(|close| close.eq_ignore_ascii_case(name.as_bytes()))
        })
        .unwrap_or(source.len())
}

#[cfg(test)]
#[path = "recovery_tests.rs"]
mod tests;
