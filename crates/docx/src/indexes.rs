//! The index registry in a DOCX custom XML part.
//!
//! Same shape as the fit budget (`fit.rs`): our own namespaced part, outside `docProps/custom.xml`.
//! Word keeps parts it does not understand in most saves, but it has no concept of this store, so
//! a Word save may drop it. Bookmarks and typed `XE` fields in the document remain, and Word-style
//! indexes can still be generated from the `XE` fields; they do not contain enough information to
//! reconstruct this registry's stable ids and anchors.

use craft_docx::DocxError;
use wordcraft_doc::indexes::Indexes;

/// The part this crate writes and reads back.
pub(crate) const PART: &str = "customxml/astrowordindexes.xml";
/// Root element of the store.
pub(crate) const ROOT: &str = "astrowordIndexes";
/// Namespace of the store.
pub(crate) const NS: &str = "urn:astroword:indexes";
/// Marker attribute the parser keeps (namespace declarations are stripped from `El`).
pub(crate) const KIND: &str = "astroword-indexes-v1";

/// Serialize the registry as the custom XML store.
pub(crate) fn write(indexes: &Indexes) -> Result<Vec<u8>, DocxError> {
    let json = serde_json::to_string(indexes).map_err(|e| DocxError::Xml(e.to_string()))?;
    let esc_json = craft_xml::esc(&json);
    Ok(format!(r#"<?xml version="1.0" encoding="UTF-8"?><{ROOT} xmlns="{NS}" kind="{KIND}"><indexes>{esc_json}</indexes></{ROOT}>"#).into_bytes())
}

/// Read the registry from a custom XML part's bytes, if it is ours.
pub(crate) fn read_from_bytes(bytes: &[u8]) -> Option<Indexes> {
    let root = craft_xml::parse(bytes).ok()?;
    if root.local() != ROOT || root.attr("kind") != Some(KIND) {
        return None;
    }
    let text = root.child_text("indexes")?;
    serde_json::from_str(text.as_ref()).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::indexes::{Anchor, IndexKind};

    fn registry() -> Indexes {
        let mut indexes = Indexes::default();
        indexes.add(IndexKind::Ayah, "البقرة ٢٥٥", Anchor::Bookmark { name: "astroword_index_1".into() });
        indexes.add(IndexKind::Hadith, "البخاري ١", Anchor::Position { path: vec![3, 0], offset: 12 });
        indexes.add(IndexKind::Topic, "التوحيد", Anchor::Bookmark { name: "astroword_index_3".into() });
        indexes
    }

    /// The registry survives a real DOCX write and read, ids and anchors included.
    #[test]
    fn index_registry_round_trips_through_docx() {
        let mut doc = wordcraft_doc::Document::from_text("Alpha\nBeta");
        doc.indexes = registry();
        let bytes = crate::write(&doc).expect("write docx");
        let back = crate::read(&bytes).expect("read docx");
        assert_eq!(back.indexes, doc.indexes);
        assert_eq!(back.indexes.len(), 3);
    }

    /// An empty registry writes no part, and reading a document without one gives an empty registry.
    #[test]
    fn no_registry_no_part() {
        let doc = wordcraft_doc::Document::from_text("Alpha");
        let bytes = crate::write(&doc).expect("write docx");
        let back = crate::read(&bytes).expect("read docx");
        assert!(back.indexes.is_empty());
        assert!(!back.passthrough.keys().any(|k| k.eq_ignore_ascii_case(PART)));
    }

    /// The store is ours alone: another part with a different marker is not read as a registry.
    #[test]
    fn foreign_part_is_ignored() {
        assert!(read_from_bytes(b"<?xml version=\"1.0\"?><astrowordIndexes kind=\"nope\"/>").is_none());
        assert!(read_from_bytes(b"<?xml version=\"1.0\"?><other/>").is_none());
    }
}
