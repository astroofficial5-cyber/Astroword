//! Note stream definitions in a DOCX custom XML part, a standard settings docVar, and the style
//! that carries a note's stream through Word and LibreOffice.
//!
//! Word has exactly two native note lists (footnotes and endnotes), so a stream is not a Word
//! construct. Astroword writes the full definitions to its custom XML part and mirrors them in a
//! standard `w:docVar`, which LibreOffice retains when it drops unknown custom XML parts. The
//! paragraph style on a note's first paragraph carries its stream; its stable style id is preferred,
//! with a unique custom style-name match as the fallback when LibreOffice has reassigned the id.

use std::collections::BTreeMap;
use std::sync::Arc;

use craft_docx::DocxError;
use wordcraft_doc::NoteStream;

/// The part this crate writes and reads back.
pub(crate) const PART: &str = "customxml/astrowordstreams.xml";
/// Root element of the store.
const ROOT: &str = "astrowordStreams";
/// Namespace of the store.
const NS: &str = "urn:astroword:streams";
/// Marker attribute the parser keeps (namespace declarations are stripped from `El`).
const KIND: &str = "astroword-streams-v1";
/// An unmodelled, standard Word settings variable retained and merged by craft-docx.
const SETTINGS_ORIG: &str = "wordcraft:settings.orig";
const DOCVAR_NAME: &str = "Astroword.NoteStreams.v1";
const WORD_NS: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const MAX_DOCVAR_JSON: usize = 512 * 1024;

/// The paragraph style a note of stream `k` carries. Stream 0 has none: it is ordinary footnotes.
pub(crate) fn style_id(k: u8) -> String {
    format!("AstrowordNote{k}")
}

/// The stream a paragraph style id names, if it is one of ours.
pub(crate) fn stream_of_style(style: &str) -> Option<u8> {
    style.strip_prefix("AstrowordNote")?.parse::<u8>().ok().filter(|k| *k >= 1)
}

/// Serialize the stream definitions as the custom XML store.
pub(crate) fn write(streams: &BTreeMap<u8, NoteStream>) -> Result<Vec<u8>, DocxError> {
    let json = serde_json::to_string(streams).map_err(|e| DocxError::Xml(e.to_string()))?;
    let esc_json = craft_xml::esc(&json);
    Ok(format!(r#"<?xml version="1.0" encoding="UTF-8"?><{ROOT} xmlns="{NS}" kind="{KIND}"><streams>{esc_json}</streams></{ROOT}>"#).into_bytes())
}

/// Read the stream definitions from a custom XML part's bytes, if it is ours.
pub(crate) fn read_from_bytes(bytes: &[u8]) -> Option<BTreeMap<u8, NoteStream>> {
    let root = craft_xml::parse(bytes).ok()?;
    if root.local() != ROOT || root.attr("kind") != Some(KIND) {
        return None;
    }
    let text = root.child_text("streams")?;
    serde_json::from_str(text.as_ref()).ok()
}

/// Read the standard settings backup if this is an Astroword note-stream variable.
pub(crate) fn read_from_settings(bytes: &[u8]) -> Option<BTreeMap<u8, NoteStream>> {
    let root = craft_xml::parse(bytes).ok()?;
    if root.local() != "settings" {
        return None;
    }
    let vars = root.elements().find(|el| el.local() == "docVars")?;
    // A later Astroword save replaces its marker. If a foreign producer left duplicates, the last
    // marker is the newest one in document order.
    vars.elements()
        .filter(|el| el.local() == "docVar" && el.attr_local("name") == Some(DOCVAR_NAME))
        .filter_map(|el| el.attr_local("val"))
        .filter_map(|value| serde_json::from_str(value).ok())
        .last()
}

/// Add, update, or remove our standard settings variable without changing other `w:docVars` or
/// other original settings. `SETTINGS_ORIG` is craft-docx's raw settings snapshot, merged back when
/// it writes the package; creating the minimal snapshot also gives a new document a settings part
/// that the merger can carry through LibreOffice.
pub(crate) fn update_settings_docvar(passthrough: &mut BTreeMap<String, Arc<Vec<u8>>>, streams: &BTreeMap<u8, NoteStream>) -> Result<(), DocxError> {
    let existing = passthrough.get(SETTINGS_ORIG).map(|bytes| bytes.as_slice());
    if existing.is_none() && streams.is_empty() {
        return Ok(());
    }

    let value = if streams.is_empty() {
        None
    } else {
        let value = serde_json::to_string(streams).map_err(|e| DocxError::Xml(e.to_string()))?;
        if value.len() > MAX_DOCVAR_JSON {
            // The private store remains authoritative; don't expand settings.xml without bound.
            return Ok(());
        }
        Some(value)
    };
    let patched = match existing {
        Some(bytes) => {
            let Ok(xml) = std::str::from_utf8(bytes) else { return Ok(()) };
            let Some(patched) = patch_settings(xml, value.as_deref()) else { return Ok(()) };
            patched
        }
        None => {
            let Some(patched) =
                patch_settings(&format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:settings xmlns:w="{WORD_NS}"></w:settings>"#), value.as_deref())
            else {
                return Ok(());
            };
            patched
        }
    };
    passthrough.insert(SETTINGS_ORIG.into(), Arc::new(patched.into_bytes()));
    Ok(())
}

#[derive(Clone, Debug)]
struct Tag {
    start: usize,
    end: usize,
    open_end: usize,
    close_start: Option<usize>,
    name: String,
    closing: bool,
    self_closing: bool,
}

fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

fn tag_end(xml: &str, start: usize) -> Option<usize> {
    let bytes = xml.as_bytes();
    let mut quote = None;
    let mut at = start;
    while let Some(&byte) = bytes.get(at) {
        match (quote, byte) {
            (Some(q), b) if q == b => quote = None,
            (Some(_), _) => {}
            (None, b'\'' | b'"') => quote = Some(byte),
            (None, b'>') => return Some(at + 1),
            _ => {}
        }
        at += 1;
    }
    None
}

/// Next element tag, skipping comments, declarations and processing instructions.
fn next_tag(xml: &str, mut from: usize) -> Option<Tag> {
    loop {
        let start = from.checked_add(xml.get(from..)?.find('<')?)?;
        let tail = xml.get(start..)?;
        if let Some(rest) = tail.strip_prefix("<!--") {
            from = start.checked_add(4)?.checked_add(rest.find("-->")?)?.checked_add(3)?;
            continue;
        }
        if let Some(rest) = tail.strip_prefix("<?") {
            from = start.checked_add(2)?.checked_add(rest.find("?>")?)?.checked_add(2)?;
            continue;
        }
        if tail.starts_with("<!") {
            from = tag_end(xml, start)?;
            continue;
        }
        let end = tag_end(xml, start)?;
        let inner = xml.get(start + 1..end - 1)?.trim();
        let closing = inner.starts_with('/');
        let content = inner.strip_prefix('/').unwrap_or(inner).trim_start();
        let name: String = content.chars().take_while(|c| !c.is_whitespace() && *c != '/' && *c != '>').collect();
        if name.is_empty() {
            return None;
        }
        let self_closing = !closing && inner.ends_with('/');
        return Some(Tag { start, end, open_end: end, close_start: None, name, closing, self_closing });
    }
}

fn attr_value(tag: &str, wanted: &str) -> Option<String> {
    let bytes = tag.as_bytes();
    let mut at = 1usize;
    while bytes.get(at).is_some_and(|b| !b.is_ascii_whitespace() && *b != b'>' && *b != b'/') {
        at += 1;
    }
    while at < bytes.len() {
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) || bytes.get(at) == Some(&b'/') {
            at += 1;
        }
        if bytes.get(at).is_none_or(|b| *b == b'>') {
            return None;
        }
        let key_start = at;
        while bytes.get(at).is_some_and(|b| !b.is_ascii_whitespace() && *b != b'=' && *b != b'>' && *b != b'/') {
            at += 1;
        }
        let key = tag.get(key_start..at)?;
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        if bytes.get(at) != Some(&b'=') {
            return None;
        }
        at += 1;
        while bytes.get(at).is_some_and(u8::is_ascii_whitespace) {
            at += 1;
        }
        let quote = *bytes.get(at)?;
        if quote != b'\'' && quote != b'"' {
            return None;
        }
        at += 1;
        let value_start = at;
        while bytes.get(at).is_some_and(|b| *b != quote) {
            at += 1;
        }
        let value = tag.get(value_start..at)?;
        if local(key) == wanted {
            return Some(value.to_string());
        }
        at = at.checked_add(1)?;
    }
    None
}

fn direct_children(xml: &str, parent: &Tag) -> Option<Vec<Tag>> {
    if parent.self_closing {
        return Some(Vec::new());
    }
    let limit = parent.close_start?;
    let mut children = Vec::new();
    let mut depth = 0usize;
    let mut open: Option<Tag> = None;
    let mut at = parent.open_end;
    while at < limit {
        let tag = next_tag(xml, at)?;
        at = tag.end;
        if tag.closing {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                let mut child = open.take()?;
                child.end = tag.end;
                children.push(child);
            }
        } else if depth == 0 {
            if tag.self_closing {
                children.push(tag);
            } else {
                open = Some(tag);
                depth = 1;
            }
        } else if !tag.self_closing {
            depth += 1;
        }
    }
    Some(children)
}

fn root_and_docvars(xml: &str) -> Option<(Tag, Tag, Option<Tag>)> {
    let root = next_tag(xml, 0)?;
    if root.closing || local(&root.name) != "settings" || root.self_closing {
        return None;
    }
    let mut depth = 1usize;
    let mut docvars: Option<Tag> = None;
    let mut at = root.end;
    while at < xml.len() {
        let tag = next_tag(xml, at)?;
        at = tag.end;
        if tag.closing {
            if depth == 2
                && local(&tag.name) == "docVars"
                && let Some(open) = docvars.as_mut()
            {
                open.close_start = Some(tag.start);
                open.end = tag.end;
            }
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some((root, tag, docvars));
            }
        } else {
            if depth == 1 && local(&tag.name) == "docVars" && docvars.is_none() {
                docvars = Some(tag.clone());
            }
            if !tag.self_closing {
                depth += 1;
            }
        }
    }
    None
}

fn patch_settings(xml: &str, value: Option<&str>) -> Option<String> {
    let (root, root_close, docvars) = root_and_docvars(xml)?;
    let prefix = root.name.split_once(':').map_or("w", |(prefix, _)| prefix);
    let marker = match value {
        Some(value) => format!("<{prefix}:docVar {prefix}:name=\"{DOCVAR_NAME}\" {prefix}:val=\"{}\"/>", craft_xml::esc_attr(value)),
        None => String::new(),
    };
    let mut out = xml.to_string();

    if let Some(docvars) = docvars {
        if docvars.self_closing {
            let replacement = if marker.is_empty() {
                out.get(docvars.start..docvars.end)?.to_string()
            } else {
                format!("<{prefix}:docVars>{marker}</{prefix}:docVars>")
            };
            out.replace_range(docvars.start..docvars.end, &replacement);
        } else {
            let children = direct_children(xml, &docvars)?;
            let mut removals: Vec<(usize, usize)> = children
                .iter()
                .filter(|child| local(&child.name) == "docVar")
                .filter_map(|child| {
                    let tag = xml.get(child.start..child.end)?;
                    (attr_value(tag, "name").as_deref() == Some(DOCVAR_NAME)).then_some((child.start, child.end))
                })
                .collect();
            removals.sort_unstable_by_key(|(start, _)| std::cmp::Reverse(*start));
            for (start, end) in removals {
                out.replace_range(start..end, "");
            }
            if !marker.is_empty() {
                let (_, _, refreshed) = root_and_docvars(&out)?;
                let refreshed = refreshed?;
                let close = refreshed.close_start?;
                out.insert_str(close, &marker);
            }
        }
    } else if !marker.is_empty() {
        out.insert_str(root_close.start, &format!("<{prefix}:docVars>{marker}</{prefix}:docVars>"));
    }

    // The common `w:` spelling already declares the prefix. For a default-namespaced settings
    // document, bind it explicitly for our qualified element and attribute names.
    if prefix == "w" {
        let root_start = out.get(root.start..root.end)?;
        if !root_start.contains("xmlns:w=") {
            let end = root.end.checked_sub(1)?;
            out.insert_str(end, &format!(" xmlns:w=\"{WORD_NS}\""));
        }
    }
    Some(out)
}

/// The paragraph style name a stream writes into `word/styles.xml`.
pub(crate) fn style_name(k: u8, stream: &NoteStream) -> String {
    if stream.name.is_empty() { format!("Astroword note {k}") } else { stream.name.clone() }
}

/// Recover a stream from a renamed, custom footnote style only when its name identifies exactly
/// one stream and the style still derives from Word's footnote-text style.
pub(crate) fn stream_of_renamed_style(
    style_id: &str,
    display_name: &str,
    based_on: Option<&str>,
    is_paragraph: bool,
    is_builtin: bool,
    streams: &BTreeMap<u8, NoteStream>,
) -> Option<u8> {
    if style_of_id_placeholder(style_id) || !is_paragraph || is_builtin || !based_on.is_some_and(|base| base.eq_ignore_ascii_case("FootnoteText")) {
        return None;
    }
    let mut matches = streams.iter().filter(|(k, stream)| style_name(**k, stream) == display_name).map(|(k, _)| *k);
    let first = matches.next()?;
    matches.next().is_none().then_some(first)
}

fn style_of_id_placeholder(style_id: &str) -> bool {
    stream_of_style(style_id).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream's definitions survive the store: name, order and numbering.
    #[test]
    fn stream_definitions_round_trip_through_the_store() {
        let mut streams = BTreeMap::new();
        streams.insert(1, NoteStream { name: "تخريج الحديث".into(), order: 1, ..Default::default() });
        streams.insert(2, NoteStream { name: "فروق النسخ".into(), order: 2, ..Default::default() });
        let xml = write(&streams).expect("write");
        assert_eq!(read_from_bytes(&xml), Some(streams));
    }

    /// Another part that happens to be custom XML is not ours.
    #[test]
    fn a_foreign_part_is_not_read_as_streams() {
        assert_eq!(read_from_bytes(b"<?xml version=\"1.0\"?><other kind=\"astroword-streams-v1\"><streams>{}</streams></other>"), None);
    }

    /// The style id names the stream, and nothing else is one of ours.
    #[test]
    fn the_style_id_names_the_stream() {
        assert_eq!(style_id(1), "AstrowordNote1");
        assert_eq!(stream_of_style("AstrowordNote1"), Some(1));
        assert_eq!(stream_of_style("AstrowordNote12"), Some(12));
        assert_eq!(stream_of_style("AstrowordNote0"), None);
        assert_eq!(stream_of_style("FootnoteText"), None);
        assert_eq!(stream_of_style("AstrowordNoteX"), None);
    }

    #[test]
    fn settings_docvar_round_trips_and_keeps_foreign_variables() {
        let mut streams = BTreeMap::new();
        streams.insert(1, NoteStream { name: "تخريج الحديث & النص \"المهم\"".into(), order: 7, ..Default::default() });
        let mut passthrough = BTreeMap::new();
        let original = format!(
            r#"<?xml version="1.0"?><w:settings xmlns:w="{WORD_NS}"><w:docVars><w:docVar w:name="Foreign" w:val="keep"/></w:docVars><w:compat/></w:settings>"#
        );
        passthrough.insert(SETTINGS_ORIG.into(), Arc::new(original.into_bytes()));
        update_settings_docvar(&mut passthrough, &streams).expect("update docVar");
        let updated = passthrough.get(SETTINGS_ORIG).expect("settings");
        assert_eq!(read_from_settings(updated), Some(streams.clone()));
        let xml = std::str::from_utf8(updated).expect("utf8");
        assert!(xml.contains("w:name=\"Foreign\" w:val=\"keep\""));
        assert!(xml.contains(DOCVAR_NAME));

        update_settings_docvar(&mut passthrough, &BTreeMap::new()).expect("remove docVar");
        let cleaned = passthrough.get(SETTINGS_ORIG).expect("settings");
        assert_eq!(read_from_settings(cleaned), None);
        assert!(std::str::from_utf8(cleaned).expect("utf8").contains("w:name=\"Foreign\""));
    }

    #[test]
    fn a_new_document_gets_a_standard_settings_docvar() {
        let mut streams = BTreeMap::new();
        streams.insert(2, NoteStream { name: "فروق النسخ".into(), order: 2, ..Default::default() });
        let mut passthrough = BTreeMap::new();
        update_settings_docvar(&mut passthrough, &streams).expect("create settings");
        let settings = passthrough.get(SETTINGS_ORIG).expect("settings");
        assert_eq!(read_from_settings(settings), Some(streams));
    }

    #[test]
    fn renamed_style_recovery_requires_one_custom_footnote_style_match() {
        let mut streams = BTreeMap::new();
        streams.insert(1, NoteStream { name: "تخريج الحديث".into(), ..Default::default() });
        assert_eq!(stream_of_renamed_style("Style5", "تخريج الحديث", Some("FootnoteText"), true, false, &streams), Some(1));
        assert_eq!(stream_of_renamed_style("Style5", "تخريج الحديث", Some("Normal"), true, false, &streams), None);
        assert_eq!(stream_of_renamed_style("Style5", "تخريج الحديث", Some("FootnoteText"), false, false, &streams), None);
        assert_eq!(stream_of_renamed_style("Style5", "تخريج الحديث", Some("FootnoteText"), true, true, &streams), None);
        streams.insert(2, NoteStream { name: "تخريج الحديث".into(), ..Default::default() });
        assert_eq!(stream_of_renamed_style("Style5", "تخريج الحديث", Some("FootnoteText"), true, false, &streams), None);
    }
}
