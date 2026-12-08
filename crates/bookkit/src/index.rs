use crate::arabic::sort_key;
use std::collections::HashMap;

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
/// * computes a sort key for each term using `crate::arabic::sort_key`,
/// * merges occurrences that share the same sort key,
/// * keeps the first encountered term as the display value,
/// * sorts page numbers ascending without duplicates,
/// * returns the entries sorted by their sort key.
pub fn build(kind: IndexKind, occ: &[Occurrence]) -> Vec<IndexEntry> {
    let mut map: HashMap<String, (String, Vec<u32>)> = HashMap::new();

    for o in occ.iter() {
        if o.kind != kind {
            continue;
        }
        let key = sort_key(&o.term);
        let entry = map.entry(key.clone()).or_insert_with(|| (o.term.clone(), Vec::new()));
        if !entry.1.contains(&o.page) {
            entry.1.push(o.page);
        }
    }

    let mut entries: Vec<IndexEntry> = map
        .into_iter()
        .map(|(key, (display, mut pages))| {
            pages.sort_unstable();
            pages.dedup();
            IndexEntry {
                display,
                sort_key: key,
                pages,
            }
        })
        .collect();

    entries.sort_by(|a, b| a.sort_key.cmp(&b.sort_key));
    entries
}

/// Render a single `IndexEntry` as a line.
///
/// The format is:
/// `display ..... page1، page2، …`
/// using an Arabic comma (U+060C) between page numbers.
pub fn render_line(e: &IndexEntry) -> String {
    let pages = e
        .pages
        .iter()
        .map(|p| p.to_string())
        .collect::<Vec<_>>()
        .join("، ");
    format!("{} ..... {}", e.display, pages)
}