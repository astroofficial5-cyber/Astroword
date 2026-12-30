//! The document-level index registry.
//!
//! An index entry is not text placed in the body: it is a pointer into the body. `text` is how
//! the entry is listed in the generated index, `anchor` says where the entry occurs so the
//! generator can ask the real layout for the page it lands on. Entries of four kinds (ayat,
//! ahadith, a'lam, topics) share one registry so a single pass over the layout can number all of
//! them.
//!
//! The registry is document state, not page content. It is saved in a custom XML part the `docx`
//! crate owns, so it survives save and reopen in our own writer; Word does not know this part and
//! may drop it on save. Word-compatible `XE` fields remain usable to build Word-style indexes, but
//! they do not carry this registry's stable ids and anchors, so a missing registry cannot be rebuilt.

use serde::{Deserialize, Serialize};

/// Which index an entry belongs to. The generator writes one section per kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum IndexKind {
    Ayah,
    Hadith,
    Alam,
    Topic,
}

impl IndexKind {
    /// Every kind, in the order the generated sections appear.
    pub const ALL: [IndexKind; 4] = [IndexKind::Ayah, IndexKind::Hadith, IndexKind::Alam, IndexKind::Topic];

    pub fn as_str(self) -> &'static str {
        match self {
            IndexKind::Ayah => "ayah",
            IndexKind::Hadith => "hadith",
            IndexKind::Alam => "alam",
            IndexKind::Topic => "topic",
        }
    }

    /// The type this kind's entries carry in Word's own index fields (`XE \f "..."` and
    /// `INDEX \f "..."`), in Arabic as the author sees it in Word's Insert Index dialog. Word
    /// keeps the type on the entry itself, so the four kinds still mean something in a file that
    /// has lost this registry.
    pub fn word_type(self) -> &'static str {
        match self {
            IndexKind::Ayah => "آيات",
            IndexKind::Hadith => "أحاديث",
            IndexKind::Alam => "أعلام",
            IndexKind::Topic => "موضوعات",
        }
    }

    /// The kind Word's index type names, if it is one of ours.
    pub fn from_word_type(s: &str) -> Option<IndexKind> {
        IndexKind::ALL.into_iter().find(|k| k.word_type() == s)
    }

    pub fn parse(s: &str) -> Option<IndexKind> {
        match s {
            "ayah" => Some(IndexKind::Ayah),
            "hadith" => Some(IndexKind::Hadith),
            "alam" => Some(IndexKind::Alam),
            "topic" => Some(IndexKind::Topic),
            _ => None,
        }
    }
}

/// Where an entry points in the body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub enum Anchor {
    /// A bookmark name carried in the text itself (`w:bookmarkStart`/`w:bookmarkEnd`), which is
    /// what Word round-trips and what stays put when the text before it changes length.
    Bookmark {
        /// The bookmark name, unique within the document.
        name: String,
    },
    /// A fallback for entries whose bookmark has not been created yet: the block path from the
    /// body root plus the character offset into that block's text. It moves when text before it is
    /// edited, so it is refreshed by the next mark or generate pass.
    Position { path: Vec<usize>, offset: usize },
}

/// One entry in one of the indexes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexEntry {
    /// Stable identity, assigned by [`Indexes::add`]; never reused.
    pub id: u64,
    pub kind: IndexKind,
    /// How the entry is listed, e.g. "البقرة ٢٥٥" or "البخاري ١".
    pub text: String,
    pub anchor: Anchor,
}

/// The registry: every index entry in the document, of every kind.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Indexes {
    entries: Vec<IndexEntry>,
    next_id: u64,
}

impl Indexes {
    /// Every entry, in insertion order.
    pub fn entries(&self) -> &[IndexEntry] {
        &self.entries
    }

    /// The entries of one kind, in insertion order (the generator sorts them).
    pub fn of_kind(&self, kind: IndexKind) -> impl Iterator<Item = &IndexEntry> {
        self.entries.iter().filter(move |e| e.kind == kind)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Add an entry and return its id.
    pub fn add(&mut self, kind: IndexKind, text: impl Into<String>, anchor: Anchor) -> u64 {
        let last_existing_id = self.entries.iter().map(|entry| entry.id).max().unwrap_or(0);
        self.next_id = self.next_id.max(last_existing_id);
        self.next_id += 1;
        let id = self.next_id;
        self.entries.push(IndexEntry { id, kind, text: text.into(), anchor });
        id
    }

    pub fn get(&self, id: u64) -> Option<&IndexEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    /// Move an entry to a new anchor, keeping its id and text.
    pub fn set_anchor(&mut self, id: u64, anchor: Anchor) -> bool {
        match self.entries.iter_mut().find(|e| e.id == id) {
            Some(entry) => {
                entry.anchor = anchor;
                true
            }
            None => false,
        }
    }

    pub fn remove(&mut self, id: u64) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        self.entries.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_never_reused() {
        let mut indexes = Indexes::default();
        let first = indexes.add(IndexKind::Ayah, "البقرة ٢٥٥", Anchor::Bookmark { name: "astroword_index_1".into() });
        assert!(indexes.remove(first));
        let second = indexes.add(IndexKind::Topic, "التوحيد", Anchor::Position { path: vec![2, 0], offset: 4 });
        assert!(second > first, "id {second} must be greater than the removed id {first}");
    }

    #[test]
    fn add_recovers_when_deserialized_counter_trails_existing_entries() {
        let mut indexes = Indexes::default();
        let first = indexes.add(IndexKind::Ayah, "الفاتحة ١", Anchor::Bookmark { name: "a1".into() });
        indexes.next_id = 0;

        let next = indexes.add(IndexKind::Hadith, "حديث ١", Anchor::Bookmark { name: "h1".into() });

        assert_eq!(next, first + 1);
        assert_eq!(indexes.get(first).unwrap().text, "الفاتحة ١");
        assert_eq!(indexes.get(next).unwrap().text, "حديث ١");
    }

    #[test]
    fn kinds_filter_and_keep_insertion_order() {
        let mut indexes = Indexes::default();
        indexes.add(IndexKind::Hadith, "البخاري ١", Anchor::Bookmark { name: "b1".into() });
        indexes.add(IndexKind::Ayah, "الفاتحة ١", Anchor::Bookmark { name: "b2".into() });
        indexes.add(IndexKind::Hadith, "مسلم ٢", Anchor::Bookmark { name: "b3".into() });
        let hadith: Vec<&str> = indexes.of_kind(IndexKind::Hadith).map(|e| e.text.as_str()).collect();
        assert_eq!(hadith, ["البخاري ١", "مسلم ٢"]);
        assert_eq!(indexes.of_kind(IndexKind::Alam).count(), 0);
    }

    #[test]
    fn anchor_can_be_replaced() {
        let mut indexes = Indexes::default();
        let id = indexes.add(IndexKind::Alam, "ابن تيمية", Anchor::Position { path: vec![1], offset: 0 });
        assert!(indexes.set_anchor(id, Anchor::Bookmark { name: "astroword_index_1".into() }));
        assert_eq!(indexes.get(id).unwrap().anchor, Anchor::Bookmark { name: "astroword_index_1".into() });
        assert!(!indexes.set_anchor(id + 99, Anchor::Bookmark { name: "x".into() }));
    }
}
