//! Note stream definitions in a DOCX custom XML part, and the style id that carries a note's
//! stream through Word.
//!
//! Word has exactly two native note lists (footnotes and endnotes), so a stream is not a Word
//! construct. Two things carry it: the paragraph style of a note's first paragraph
//! (`AstrowordNote<k>`), which Word keeps and shows in its style gallery, and a private part of
//! our own holding the definitions (name, order, numbering, separators), written the same way as
//! the fit budget and the index registry. Word may drop a part it does not understand, so the
//! styles are what survive; with the part gone the streams are rebuilt from the style ids with
//! default numbering (see `model_bridge::from_shared_model`).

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

/// The paragraph style a note of stream `k` carries. Stream 0 has none: it is ordinary footnotes.
pub(crate) fn style_id(k: u8) -> String {
    format!("AstrowordNote{k}")
}

/// The stream a paragraph style id names, if it is one of ours.
pub(crate) fn stream_of_style(style: &str) -> Option<u8> {
    style.strip_prefix("AstrowordNote")?.parse::<u8>().ok().filter(|k| *k >= 1)
}

/// Serialize the stream definitions as the custom XML store.
pub(crate) fn write(streams: &std::collections::BTreeMap<u8, NoteStream>) -> Result<Vec<u8>, DocxError> {
    let json = serde_json::to_string(streams).map_err(|e| DocxError::Xml(e.to_string()))?;
    let esc_json = craft_xml::esc(&json);
    Ok(format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><{ROOT} xmlns="{NS}" kind="{KIND}"><streams>{esc_json}</streams></{ROOT}>"#
    )
    .into_bytes())
}

/// Read the stream definitions from a custom XML part's bytes, if it is ours.
pub(crate) fn read_from_bytes(bytes: &[u8]) -> Option<std::collections::BTreeMap<u8, NoteStream>> {
    let root = craft_xml::parse(bytes).ok()?;
    if root.local() != ROOT || root.attr("kind") != Some(KIND) {
        return None;
    }
    let text = root.child_text("streams")?;
    serde_json::from_str(text.as_ref()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stream's definitions survive the store: name, order and numbering.
    #[test]
    fn stream_definitions_round_trip_through_the_store() {
        let mut streams = std::collections::BTreeMap::new();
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
}
