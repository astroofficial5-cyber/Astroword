use crate::arabic::sort_key;
use std::collections::{BTreeSet, HashMap};

/// The kind of index entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndexKind {
    Verses,
    Hadith,
    Persons,
    Topics,
}

/// A single occurrence of a term on a page.
#[derive(Debug, Clone, PartialEq)]
pub struct Occurrence {
    pub kind: IndexKind,
    pub term: String,
    pub page: u32,
}

/// A consolidated entry for the index.
#[derive(Debug, Clone, PartialEq)]
pub struct IndexEntry {
    pub display: String,
    pub sort_key: String,
    pub pages: Vec<u32>,
}

/// Build the index for a given `kind` from a slice of `Occurrence`s.
///
/// The function:
/// * filters occurrences by `kind`,
/// * skips terms that normalize to an empty string,
/// * computes a sort key for each term using `crate::arabic::sort_key`,
/// * merges repeated exact terms without merging distinct spellings that share a sort key,
/// * sorts page numbers ascending without duplicates,
/// * returns the entries sorted by sort key, then display spelling.
pub fn build(kind: IndexKind, occ: &[Occurrence]) -> Vec<IndexEntry> {
    let mut map: HashMap<String, (String, BTreeSet<u32>)> = HashMap::new();

    for o in occ.iter() {
        if o.kind != kind {
            continue;
        }
        let key = sort_key(&o.term);
        if key.is_empty() {
            continue;
        }
        let entry = map.entry(o.term.clone()).or_insert_with(|| (key, BTreeSet::new()));
        entry.1.insert(o.page);
    }

    let mut entries: Vec<IndexEntry> =
        map.into_iter().map(|(display, (sort_key, pages))| IndexEntry { display, sort_key, pages: pages.into_iter().collect() }).collect();

    entries.sort_by(|a, b| a.sort_key.cmp(&b.sort_key).then_with(|| a.display.cmp(&b.display)));
    entries
}

/// Render a single `IndexEntry` as a line.
///
/// The format is:
/// `display ..... page1، page2، …`
/// using an Arabic comma (U+060C) between page numbers.
pub fn render_line(e: &IndexEntry) -> String {
    let pages = e.pages.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("، ");
    format!("{} ..... {}", e.display, pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_merges_exact_terms_and_sorts_unique_pages() {
        let occurrences = [
            Occurrence { kind: IndexKind::Topics, term: "أدب".into(), page: 12 },
            Occurrence { kind: IndexKind::Topics, term: "أدب".into(), page: 3 },
            Occurrence { kind: IndexKind::Topics, term: "أدب".into(), page: 12 },
        ];

        let entries = build(IndexKind::Topics, &occurrences);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].display, "أدب");
        assert_eq!(entries[0].pages, vec![3, 12]);
    }

    #[test]
    fn build_keeps_distinct_arabic_spellings_with_the_same_sort_key() {
        let occurrences = [
            Occurrence { kind: IndexKind::Topics, term: "على".into(), page: 1 },
            Occurrence { kind: IndexKind::Topics, term: "علي".into(), page: 2 },
            Occurrence { kind: IndexKind::Topics, term: "رحمة".into(), page: 3 },
            Occurrence { kind: IndexKind::Topics, term: "رحمه".into(), page: 4 },
        ];

        let entries = build(IndexKind::Topics, &occurrences);

        assert_eq!(entries.len(), 4, "sort-key equivalence must not discard an entered spelling");
        for (term, page, same_sort_as) in [("على", 1, "علي"), ("علي", 2, "على"), ("رحمة", 3, "رحمه"), ("رحمه", 4, "رحمة")]
        {
            let entry = entries.iter().find(|entry| entry.display == term).expect("each entered term remains indexed");
            assert_eq!(entry.pages, [page]);
            let other = entries.iter().find(|entry| entry.display == same_sort_as).expect("the distinct spelling remains indexed");
            assert_eq!(entry.sort_key, other.sort_key);
        }
    }

    #[test]
    fn build_sorts_extended_quranic_marks_as_part_of_their_base_term() {
        let marked = "س\u{08D2}ا";
        let occurrences = [
            Occurrence { kind: IndexKind::Topics, term: "سب".into(), page: 2 },
            Occurrence { kind: IndexKind::Topics, term: marked.into(), page: 1 },
        ];

        let entries = build(IndexKind::Topics, &occurrences);

        assert_eq!(entries.iter().map(|entry| entry.display.as_str()).collect::<Vec<_>>(), [marked, "سب"]);
        assert_eq!(entries[0].sort_key, sort_key("سا"));
    }

    #[test]
    fn build_skips_empty_and_whitespace_only_terms() {
        let occurrences = [
            Occurrence { kind: IndexKind::Topics, term: String::new(), page: 1 },
            Occurrence { kind: IndexKind::Topics, term: " \t\n ".into(), page: 2 },
            Occurrence { kind: IndexKind::Topics, term: "اللغة العربية".into(), page: 3 },
        ];

        let entries = build(IndexKind::Topics, &occurrences);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].display, "اللغة العربية");
        assert_eq!(entries[0].pages, vec![3]);
    }

    #[test]
    fn build_filters_other_index_kinds() {
        let occurrences = [
            Occurrence { kind: IndexKind::Persons, term: "ابن سينا".into(), page: 5 },
            Occurrence { kind: IndexKind::Hadith, term: "ابن سينا".into(), page: 8 },
        ];

        let entries = build(IndexKind::Persons, &occurrences);

        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].pages, vec![5]);
    }

    #[test]
    fn render_line_uses_arabic_comma_between_sorted_pages() {
        let entry = IndexEntry { display: "الحديث".into(), sort_key: "الحديث".into(), pages: vec![2, 7, 14] };

        assert_eq!(render_line(&entry), "الحديث ..... 2، 7، 14");
    }
}
