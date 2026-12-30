//! References › Index: Mark Entry (XE fields), Insert Index and Update Index (the INDEX field).
//! Field switches follow ECMA-376 §17.16.5.32 (INDEX) and §17.16.5.79 (XE).

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wordcraft_doc::collate::{SortKey, heading_letter, sort_key};
use wordcraft_doc::indexes::{Anchor, IndexKind};
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::{CharProps, TabAlign, TabLeader, TabStop};
use wordcraft_doc::section::SectionStart;
use wordcraft_doc::{Block, Paragraph, Path, Pos, StoryRef};
use wordcraft_layout::para::ClKind;
use wordcraft_layout::{DocLayout, Placed, ViewMode};

use super::references::{FieldCode, field_arg, leader, page_at, page_formats, page_text, quoted};
use super::sel_result;
use crate::{CmdError, CmdResult, CommandSpec, Session, p};

/// The paragraph style generated lists use for their entries (see `citations.rs`).
const ENTRY_STYLE: &str = "ListEntry";

pub fn specs() -> Vec<CommandSpec> {
    vec![
        CommandSpec::new("references.markEntry", "Mark Entry", "References › Index", mark_entry).params(
            r#"{"entry"?: string (the selection), "subentry"?: string, "crossReference"?: "See …", "bookmark"?: page-range bookmark, "bold"?: bool, "italic"?: bool, "all"?: bool (Mark All: every paragraph's first match of "text" or the selection), "kind"?: "ayah|hadith|alam|topic" (the index this entry belongs to)}"#,
        )
        .key(super::non_mac("Alt+Shift+X")),
        CommandSpec::new("references.index", "Insert Index", "References › Index", insert_index).params(
            r#"{"type"?: "indented|runIn", "columns"?: 1-4, "rightAlign"?: bool, "tabLeader"?: "dot|hyphen|underscore|none", "headings"?: bool (letter headings), "kind"?: "ayah|hadith|alam|topic" (which index: an index of that kind, or the untyped one)} (replaces that index's settings)"#,
        ),
        CommandSpec::new("references.updateIndex", "Update Index", "References › Index", |s, _| {
            check_index_reachable(s)?;
            let static_index_warnings = static_index_warnings(s);
            // Every generated list, until their page numbers stop moving (see `settle`).
            let mut last = entry_texts(s);
            let mut passes = 0;
            for pass in 1..=INDEX_PASS_CAP {
                super::citations::update_generated(s)?;
                s.drop_layout();
                passes = pass;
                let now = entry_texts(s);
                if now == last {
                    break;
                }
                last = now;
            }
            let mut out = sel_result(s)?;
            if let Value::Object(m) = &mut out {
                m.insert("indexPasses".into(), json!(passes));
                m.insert("settled".into(), json!(passes < INDEX_PASS_CAP));
                if !static_index_warnings.is_empty() {
                    m.insert("warnings".into(), json!(static_index_warnings));
                }
            }
            Ok(out)
        }),
    ]
}

fn clean(t: &str, max: usize) -> String {
    t.chars().filter(|c| !c.is_control()).take(max).collect::<String>().trim().to_string()
}

fn requested_kind(v: &Value) -> Result<Option<IndexKind>, CmdError> {
    match v.get("kind") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(name)) => IndexKind::parse(name).map(Some).ok_or_else(|| {
            let allowed = IndexKind::ALL.iter().map(|kind| kind.as_str()).collect::<Vec<_>>().join(", ");
            CmdError::Params(format!("unknown `kind` {name:?}; expected one of {allowed}"))
        }),
        Some(_) => Err(CmdError::Params("`kind` must be a string: ayah, hadith, alam or topic".into())),
    }
}

/// The XE field for `references.markEntry`'s parameters: `XE "Main:Sub" \t "See X"` or
/// `\r bookmark`, then `\b` and `\i` for a bold or italic page number.
fn xe_instr(s: &Session, v: &Value, main: &str, kind: Option<IndexKind>) -> Result<String, CmdError> {
    let sub = p::str(v, "subentry").map(|t| clean(t, 200)).unwrap_or_default();
    let term = if sub.is_empty() { main.to_string() } else { format!("{main}:{sub}") };
    let mut instr = format!("XE {}", quoted(&term));
    if let Some(see) = p::str(v, "crossReference").map(|t| clean(t, 200)).filter(|t| !t.is_empty()) {
        instr.push_str(&format!(" \\t {}", quoted(&see)));
    } else if let Some(bm) = p::str(v, "bookmark").map(str::trim).filter(|b| !b.is_empty()) {
        if !s.doc.bookmarks().iter().any(|(n, _)| n == bm) {
            return Err(CmdError::Params(format!("no bookmark `{bm}`")));
        }
        // A name read from a file may hold a space, a quote or a backslash.
        instr.push_str(&format!(" \\r {}", field_arg(bm)));
    }
    if p::bool(v, "bold").unwrap_or(false) {
        instr.push_str(" \\b");
    }
    if p::bool(v, "italic").unwrap_or(false) {
        instr.push_str(" \\i");
    }
    // The entry's index type: Word keeps it on the entry, and an INDEX field of that type draws
    // only these entries (see `collect`).
    if let Some(k) = kind {
        instr.push_str(&format!(" \\f \"{}\"", k.word_type()));
    }
    Ok(instr)
}

pub(super) fn mark_entry(s: &mut Session, v: &Value) -> CmdResult {
    let kind = requested_kind(v)?;
    let main = clean(&p::str(v, "entry").map(str::to_string).unwrap_or_else(|| s.selected_text()), 200);
    if main.is_empty() {
        return Err(CmdError::Params("select a word or give `entry`".into()));
    }
    let instr = xe_instr(s, v, &main, kind)?;
    let hidden = CharProps { hidden: Some(true), ..Default::default() };
    let field = || InlineObject::Field { instr: instr.clone(), result: String::new(), locked: false, dirty: false, code: false, form: String::new() };
    if !p::bool(v, "all").unwrap_or(false) {
        let collapsed = s.sel.is_collapsed();
        let typing_props = collapsed.then(|| s.caret_props());
        let (_, b) = s.sel.ordered();
        let after = s.doc.insert_object(&b, field(), &hidden)?;
        if let Some(props) = typing_props {
            s.sel = crate::Selection::caret(after.clone());
            s.pending = Some(props);
            s.pending_at = Some(after);
        }
        return Ok(json!({"entry": main, "marked": 1}));
    }
    // Mark All: the first whole-word, same-case match in every paragraph that hasn't this entry.
    let text = p::str(v, "text").map(str::to_string).unwrap_or_else(|| {
        let t = s.selected_text();
        if t.trim().is_empty() { main.clone() } else { t.trim().to_string() }
    });
    if text.is_empty() {
        return Err(CmdError::Params("nothing to look for".into()));
    }
    let mut marked = 0u32;
    let mut stories = vec![StoryRef::Body];
    stories.extend(
        s.doc
            .parts
            .iter()
            .filter(|(_, part)| matches!(part.kind, wordcraft_doc::PartKind::Footnote | wordcraft_doc::PartKind::Endnote))
            .map(|(id, _)| StoryRef::Part(*id)),
    );
    for story in stories {
        for path in s.doc.para_paths(story) {
            let Some(para) = s.doc.para(story, &path) else { continue };
            if para.props.style.as_deref().is_some_and(|st| st == ENTRY_STYLE || st.starts_with("TOC")) {
                continue;
            }
            if para.objects.iter().any(|o| matches!(o, InlineObject::Field { instr: i, .. } if *i == instr)) {
                continue;
            }
            let whole = |a: usize, b: usize| {
                let before = para.text.get(..a).and_then(|t| t.chars().next_back()).is_none_or(|c| !wordcraft_doc::bidi::is_word_char(c));
                let after = para.text.get(b..).and_then(|t| t.chars().next()).is_none_or(|c| !wordcraft_doc::bidi::is_word_char(c));
                before && after
            };
            let Some(end) = para.text.match_indices(&text).map(|(a, m)| (a, a + m.len())).find(|(a, b)| whole(*a, *b)).map(|(_, b)| b) else {
                continue;
            };
            s.doc.insert_object(&Pos { story, path, off: end }, field(), &hidden)?;
            marked += 1;
        }
    }
    s.clamp_selection();
    Ok(json!({"entry": main, "marked": marked}))
}

/// The INDEX field for `references.index`'s parameters: `\h "A"` letter headings, `\c "n"`
/// columns, `\e` with a tab for right-aligned page numbers, `\r` run-in subentries.
pub fn index_instr(v: &Value) -> String {
    let mut s = String::from("INDEX");
    if p::bool(v, "headings").unwrap_or(true) {
        s.push_str(" \\h \"A\"");
    }
    let cols = p::u64(v, "columns").unwrap_or(1).clamp(1, 4);
    if cols > 1 {
        s.push_str(&format!(" \\c \"{cols}\""));
    }
    if p::bool(v, "rightAlign").unwrap_or(false) {
        s.push_str(" \\e \"\t\"");
    }
    if p::str(v, "type") == Some("runIn") {
        s.push_str(" \\r");
    }
    // Which entries this index draws: only those of its type, when it has one.
    if let Some(k) = p::str(v, "kind").and_then(IndexKind::parse) {
        s.push_str(&format!(" \\f \"{}\"", k.word_type()));
    }
    s
}

/// The body block holding the INDEX field, and its instruction.
fn index_field(s: &Session) -> Option<(usize, String)> {
    s.doc.body.iter().enumerate().find_map(|(i, b)| {
        b.as_para()?.objects.iter().find_map(|o| match o {
            InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "INDEX" => Some((i, instr.clone())),
            _ => None,
        })
    })
}

/// The body block holding the INDEX field of type `want` (`None` = the untyped index, the one
/// that draws entries with no type), and its instruction.
fn index_field_of(s: &Session, want: Option<&str>) -> Option<(usize, String)> {
    s.doc.body.iter().enumerate().find_map(|(i, b)| {
        b.as_para()?.objects.iter().find_map(|o| match o {
            InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "INDEX" && FieldCode::parse(instr).arg('f') == want => {
                Some((i, instr.clone()))
            }
            _ => None,
        })
    })
}

fn laid_out_leader(layout: &DocLayout, path: Path, offset: usize) -> Option<TabLeader> {
    layout.index.get(&(StoryRef::Body, path))?.iter().find_map(|&(page, item)| {
        let Placed::Lines { para, l0, l1, .. } = layout.pages.get(page)?.items.get(item)? else { return None };
        para.lines.get(*l0..*l1)?.iter().find_map(|line| {
            let tab = (line.c0..line.c1).find(|&i| para.clusters.get(i).is_some_and(|c| c.start == offset && c.kind == ClKind::Tab))?;
            Some(line.leaders.iter().find(|&&(i, _)| i == tab).map_or(TabLeader::None, |&(_, leader)| leader))
        })
    })
}

/// Read the leader of the first page-number tab that is laid out. Layout chooses the next
/// stop after the text, including inherited and non-right stops.
fn entry_leader(s: &mut Session, tabs: &[(usize, usize)]) -> Option<TabLeader> {
    if tabs.is_empty() {
        return None;
    }
    let from_layout = |layout: &DocLayout| tabs.iter().find_map(|&(block, offset)| laid_out_leader(layout, Path::top(block), offset));
    // A screen view can reflow the index to a different width or hide its result.
    if !s.view.read_mode
        && s.view.mode == ViewMode::Print
        && !s.view.field_codes
        && let Some(leader) = from_layout(&s.layout())
    {
        return Some(leader);
    }
    if let Some(leader) = from_layout(&s.output_layout_of(&s.doc, false, false)) {
        return Some(leader);
    }
    // Measure hidden separators without revealing other hidden text, which could move the tab
    // past a different stop. The measurement leaves the document and view unchanged.
    let mut measurement = s.doc.clone();
    for &(block, offset) in tabs {
        if let Ok(p) = measurement.para_mut(StoryRef::Body, &Path::top(block)) {
            let _ = p.format(offset, offset + 1, &|props| props.hidden = Some(false));
        }
    }
    if let Some(leader) = from_layout(&s.output_layout_of(&measurement, false, false)) {
        return Some(leader);
    }
    // If the tab is still absent, retain an unambiguous saved leader.
    let mut saved = tabs
        .iter()
        .filter_map(|&(block, _)| s.doc.body.get(block)?.as_para())
        .flat_map(|p| s.doc.styles.resolve_para(&p.props).tabs)
        .map(|tab| tab.leader);
    let leader = saved.next()?;
    saved.all(|other| other == leader).then_some(leader)
}

fn inline_entry_leader(s: &mut Session, i: usize) -> Option<TabLeader> {
    let tabs: Vec<_> = s
        .doc
        .body
        .iter()
        .enumerate()
        .skip(i + 1)
        .map_while(|(j, b)| Some((j, b.as_para().filter(|p| super::citations::is_list_entry(p))?)))
        .filter_map(|(j, p)| p.text.rfind('\t').map(|offset| (j, offset)))
        .collect();
    entry_leader(s, &tabs)
}

/// Read the leader before replacing a wrapped INDEX result, within the field's bounds.
pub(in crate::cmd) fn wrapped_entry_leader(s: &mut Session, i: usize, start: usize, last: usize, end: usize) -> Option<TabLeader> {
    let tabs: Vec<_> = (i..=last)
        .filter_map(|j| {
            let p = s.doc.body.get(j)?.as_para()?;
            let from = if j == i { start } else { 0 };
            let to = if j == last { end } else { p.len() };
            p.text.get(from..to)?.rfind('\t').map(|offset| (j, from + offset))
        })
        .collect();
    entry_leader(s, &tabs)
}

/// The index Insert Index will update and the leader its current result shows.
pub fn index_settings(s: &mut Session) -> Option<(FieldCode, Option<TabLeader>)> {
    if let Some((i, instr)) = index_field(s) {
        let leader = inline_entry_leader(s, i);
        return Some((FieldCode::parse(&instr), leader));
    }

    (0..s.doc.body.len()).find_map(|i| {
        let (instr, start, last, end) = super::citations::wrapped_list(s, i)?;
        let field = FieldCode::parse(&instr);
        if field.name != "INDEX" {
            return None;
        }
        Some((field, wrapped_entry_leader(s, i, start, last, end)))
    })
}

/// Whether an INDEX field (a plain one or a range field, as Word files hold it) sits in the main
/// text's own paragraphs (`main`), or anywhere else a reader sees: a table cell, a text box, a
/// header or a footer in use. Stored headers and footers no page shows (a first-page header
/// while Different First Page is off) don't count. Only an index in the main text is rebuilt.
fn has_index(s: &Session, main: bool) -> bool {
    s.doc.shown_stories().into_iter().any(|story| {
        s.doc
            .para_paths(story)
            .iter()
            .filter(|path| (story == StoryRef::Body && path.depth() == 0) == main)
            .filter_map(|path| s.doc.para(story, path))
            .any(|p| {
                p.objects.iter().any(|o| {
                    matches!(o, InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if FieldCode::parse(instr).name == "INDEX")
                })
            })
    })
}

/// Refuses Insert and Update Index when the document has an index they can't rebuild, even beside
/// one in the main text, rather than adding a second index or reporting an update that left it
/// unchanged.
fn check_index_reachable(s: &Session) -> Result<(), CmdError> {
    if has_index(s, false) {
        return Err(CmdError::Failed(
            "the index is in a table, text box, header or footer, where it can't be updated; move it into the main text, then use Update Index"
                .into(),
        ));
    }
    // A range-field index after text in its paragraph is not rebuilt either: Update Index only
    // takes one that starts its paragraph.
    if range_index_after_text(s) {
        return Err(CmdError::Failed(
            "the index follows text in its paragraph, where it can't be updated; put it at the start of its own paragraph in the main text".into(),
        ));
    }
    Ok(())
}

/// Whether a field of `name` and index `kind` exists in the body or a note. The `XE` marks can
/// survive an editor that removes the `INDEX` field and its private result metadata.
fn has_typed_field(s: &Session, name: &str, kind: Option<&str>) -> bool {
    let mut stories = vec![StoryRef::Body];
    stories.extend(
        s.doc
            .parts
            .iter()
            .filter(|(_, part)| matches!(part.kind, wordcraft_doc::PartKind::Footnote | wordcraft_doc::PartKind::Endnote))
            .map(|(id, _)| StoryRef::Part(*id)),
    );
    stories.into_iter().any(|story| {
        s.doc.para_paths(story).iter().any(|path| {
            s.doc.para(story, path).is_some_and(|para| {
                para.objects.iter().any(|object| {
                    let instr = match object {
                        InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } => instr,
                        _ => return false,
                    };
                    let field = FieldCode::parse(instr);
                    field.name == name && field.arg('f') == kind
                })
            })
        })
    })
}

/// A narrow, non-destructive signature for an index whose field was converted to text: the
/// matching XE marks remain, its INDEX field is gone, and a generated-style entry follows the
/// generated heading. This is only a warning signal, never proof that the entry text is disposable.
fn possible_static_index_result(s: &Session, kind: Option<IndexKind>) -> bool {
    let word_type = kind.map(IndexKind::word_type);
    if has_typed_field(s, "INDEX", word_type) || !has_typed_field(s, "XE", word_type) {
        return false;
    }
    let heading = word_type.unwrap_or("Index");
    s.doc.body.iter().enumerate().any(|(index, block)| {
        let Some(para) = block.as_para() else { return false };
        if para.props.style.as_deref() != Some("Heading1") || para.plain_text().trim() != heading {
            return false;
        }
        let mut next = index + 1;
        while let Some(block) = s.doc.body.get(next) {
            let Some(candidate) = block.as_para() else { break };
            if candidate.props.style.as_deref() == Some("Heading1") && candidate.plain_text().trim().is_empty() {
                next += 1;
                continue;
            }
            return candidate.props.style.as_deref() == Some(ENTRY_STYLE) && !candidate.plain_text().trim().is_empty();
        }
        false
    })
}

fn static_index_warnings(s: &Session) -> Vec<String> {
    let mut warnings = Vec::new();
    for kind in IndexKind::ALL {
        if possible_static_index_result(s, Some(kind)) {
            warnings.push(format!(
                "Possible text-only index `{}`: matching XE marks remain but no INDEX field does; its ListEntry text may be converted output or user-authored. Review it manually; Astroword leaves it unchanged.",
                kind.word_type()
            ));
        }
    }
    if possible_static_index_result(s, None) {
        warnings.push(
            "Possible text-only index `Index`: untyped XE marks remain but no INDEX field does; its ListEntry text may be converted output or user-authored. Review it manually; Astroword leaves it unchanged.".into(),
        );
    }
    warnings
}

/// Whether a main-text range-field INDEX has text before it in its paragraph.
fn range_index_after_text(s: &Session) -> bool {
    s.doc.body.iter().filter_map(|b| b.as_para()).any(|p| {
        p.objects_with_offsets().any(|(off, o)| {
            matches!(o, InlineObject::FieldStart { instr, .. } if FieldCode::parse(instr).name == "INDEX")
                && !p.text.get(..off).is_some_and(|t| t.chars().all(|c| c.is_whitespace() || c == wordcraft_doc::para::OBJ))
        })
    })
}

fn insert_index(s: &mut Session, v: &Value) -> CmdResult {
    let kind = requested_kind(v)?;
    let want = kind.map(IndexKind::word_type);
    let instr = index_instr(v);
    check_index_reachable(s)?;
    if index_field_of(s, want).is_none() && possible_static_index_result(s, kind) {
        return Err(CmdError::Failed(format!(
            "possible text-only index `{}`: matching XE marks remain, but no INDEX field does and ListEntry text follows its heading. The text may be converted output or user-authored, so nothing was changed. Review the existing paragraphs; if they are the duplicate, remove them manually before inserting the index.",
            want.unwrap_or("Index")
        )));
    }
    let leader = p::str(v, "tabLeader").map(leader).or_else(|| index_settings(s).and_then(|(_, leader)| leader)).unwrap_or(TabLeader::Dot);
    // An index Word wrote as a range field is first made a plain field in its own paragraph, as
    // Update Index makes it, so it takes the new settings rather than a second index being added
    // beside it (#8034).
    if index_field(s).is_none() && has_index(s, true) {
        super::citations::update_generated(s)?;
    }
    match index_field_of(s, want) {
        Some((i, _)) => {
            // Settings for the index that is there: a new field code, then rebuild it.
            let para = s.doc.para_mut(StoryRef::Body, &Path::top(i))?;
            for o in para.objects.iter_mut() {
                if let InlineObject::Field { instr: old, .. } = o
                    && FieldCode::parse(old).name == "INDEX"
                {
                    *old = instr.clone();
                }
            }
            para.touch();
        }
        None => {
            // The heading names the kind, in the words the field types already use: an Arabic book
            // should not open its a'lam index with the English "Index".
            let heading = kind.map(|k| k.word_type().to_string()).unwrap_or_else(|| "Index".into());
            super::citations::generated_list(s, &instr, &heading)?
        }
    }
    let passes = settle(s, want, Some(leader))?;
    s.clamp_selection();
    let mut out = sel_result(s)?;
    if let Value::Object(m) = &mut out {
        m.insert("indexPasses".into(), json!(passes));
        m.insert("settled".into(), json!(passes < INDEX_PASS_CAP));
    }
    Ok(out)
}

/// One page reference of an entry.
#[derive(Clone, Debug, PartialEq)]
struct PageRef {
    /// The page's index in the layout (the first page of a range): pages are told apart by it,
    /// not by their labels, which repeat across sections.
    at: usize,
    page: String,
    bold: bool,
    italic: bool,
}

#[derive(Default)]
struct Node {
    /// The entry's levels as written (the key is their sort keys).
    levels: Vec<String>,
    pages: Vec<PageRef>,
    see: Vec<String>,
}

/// Every XE entry in the body of the index's own type (`kind`, the index field's `\f`; `None` =
/// untyped entries), with its page (or page range), grouped by entry and sorted in the order of
/// language `lang` (Polish files `Łódź` between `L` and `M`).
/// For sorting only, each digit run is encoded by its significant length and digits: an index
/// sorts العلامة2 before العلامة10, even when a number is longer than any fixed padding width. Leading
/// zeroes and Arabic digit forms share the same numeric key. The entry text is untouched.
fn numeric_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut digits = String::new();
    let flush = |out: &mut String, digits: &mut String| {
        if !digits.is_empty() {
            let significant = digits.trim_start_matches('0');
            let significant = if significant.is_empty() { "0" } else { significant };
            for _ in 0..significant.len() {
                out.push('1');
            }
            out.push_str("0#");
            out.push_str(significant);
            digits.clear();
        }
    };
    for c in s.chars() {
        let d = match c {
            '0'..='9' => Some(c),
            '\u{0660}'..='\u{0669}' => char::from_u32('0' as u32 + (c as u32 - 0x0660)),
            '\u{06f0}'..='\u{06f9}' => char::from_u32('0' as u32 + (c as u32 - 0x06f0)),
            _ => None,
        };
        match d {
            Some(d) => digits.push(d),
            None => {
                flush(&mut out, &mut digits);
                out.push(c);
            }
        }
    }
    flush(&mut out, &mut digits);
    out
}

fn collect(s: &mut Session, lang: Option<&str>, kind: Option<&str>) -> BTreeMap<Vec<SortKey>, Node> {
    let mut marks: Vec<(FieldCode, Pos)> = Vec::new();
    // The note stories as well as the body: names and hadith numbers are marked where the author
    // writes them, and in a tahqiq that is as often in the commentary and the takhrij as in the
    // text. A mark in a note takes the page the note sits on.
    let mut stories = vec![StoryRef::Body];
    stories.extend(
        s.doc
            .parts
            .iter()
            .filter(|(_, part)| matches!(part.kind, wordcraft_doc::PartKind::Footnote | wordcraft_doc::PartKind::Endnote))
            .map(|(id, _)| StoryRef::Part(*id)),
    );
    for story in stories {
        for path in s.doc.para_paths(story) {
            let Some(p) = s.doc.para(story, &path) else { continue };
            for off in p.object_offsets() {
                if let Some(InlineObject::Field { instr, .. }) = p.object_at(off) {
                    let f = FieldCode::parse(instr);
                    // Only the entries of this index's own type: Word draws an INDEX of type `\f` from
                    // the XE entries carrying that same type, and an untyped index from untyped ones.
                    if f.name == "XE" && f.arg('f') == kind {
                        marks.push((f, Pos { story, path: path.clone(), off }));
                    }
                }
            }
        }
    }
    let formats = page_formats(s);
    let l = s.layout();
    // A page's index in the layout and its number as its footer shows it (`ii`).
    let page = |pos: &Pos| page_at(&l, &formats, pos).map_or_else(|| (0, "1".to_string()), |(i, n, fmt)| (i, page_text(n, fmt)));
    let bookmark_end = |name: &str| {
        s.doc.para_paths(StoryRef::Body).into_iter().find_map(|path| {
            let p = s.doc.para(StoryRef::Body, &path)?;
            let off = p.object_offsets().into_iter().find(|o| matches!(p.object_at(*o), Some(InlineObject::BookmarkEnd { name: n }) if n == name))?;
            Some(Pos { story: StoryRef::Body, path, off })
        })
    };
    let starts = s.doc.bookmarks();
    let registered_ayah_start = |field: &FieldCode, mark: &Pos| {
        if kind != Some(IndexKind::Ayah.word_type()) {
            return None;
        }
        let term = field.args.first()?;
        s.doc
            .indexes
            .of_kind(IndexKind::Ayah)
            .filter(|entry| entry.text.as_str() == term.as_str())
            .filter_map(|entry| {
                let Anchor::Bookmark { name } = &entry.anchor else { return None };
                starts.iter().find_map(|(candidate, bookmark)| (candidate == name).then_some(bookmark))
            })
            .filter(|bookmark| bookmark.story == mark.story && bookmark.path == mark.path && bookmark.off <= mark.off)
            .max_by_key(|bookmark| bookmark.off)
            .cloned()
    };
    let mut tree: BTreeMap<Vec<SortKey>, Node> = BTreeMap::new();
    for (f, pos) in marks {
        let text = f.args.first().cloned().unwrap_or_default();
        let levels: Vec<String> = text.split(':').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).take(9).collect();
        if levels.is_empty() {
            continue;
        }
        // Every level above gets a line of its own, even without pages.
        for k in 1..levels.len() {
            let head: Vec<String> = levels.iter().take(k).cloned().collect();
            tree.entry(head.iter().map(|x| sort_key(&numeric_key(x), lang)).collect()).or_insert_with(|| Node { levels: head, ..Default::default() });
        }
        let node = tree
            .entry(levels.iter().map(|x| sort_key(&numeric_key(x), lang)).collect())
            .or_insert_with(|| Node { levels: levels.clone(), ..Default::default() });
        if let Some(see) = f.arg('t') {
            if !node.see.iter().any(|x| x == see) {
                node.see.push(see.to_string());
            }
            continue;
        }
        let range = f.arg('r').and_then(|bm| {
            let a = starts.iter().find(|(n, _)| n == bm).map(|(_, p)| page(p))?;
            let b = bookmark_end(bm).map(|p| page(&p)).unwrap_or_else(|| a.clone());
            Some(if b.0 > a.0 { (a.0, format!("{}\u{2013}{}", a.1, b.1)) } else { a })
        });
        let page_pos = registered_ayah_start(&f, &pos).unwrap_or_else(|| pos.clone());
        let (at, label) = range.unwrap_or_else(|| page(&page_pos));
        let r = PageRef { at, page: label, bold: f.has('b'), italic: f.has('i') };
        match node.pages.iter_mut().find(|x| x.at == r.at && x.page == r.page) {
            Some(x) => {
                x.bold |= r.bold;
                x.italic |= r.italic;
            }
            None => node.pages.push(r),
        }
    }
    tree
}

/// Text runs of one index line.
type Line = Vec<(String, CharProps)>;

fn refs(line: &mut Line, node: &Node, sep: &str) {
    for (k, r) in node.pages.iter().enumerate() {
        line.push((if k == 0 { sep.to_string() } else { ", ".into() }, CharProps::default()));
        line.push((r.page.clone(), CharProps { bold: r.bold.then_some(true), italic: r.italic.then_some(true), ..Default::default() }));
    }
    for (k, see) in node.see.iter().enumerate() {
        let lead = if k > 0 || !node.pages.is_empty() { "; " } else { ". " };
        line.push((lead.into(), CharProps::default()));
        line.push((see.clone(), CharProps { italic: Some(true), ..Default::default() }));
    }
}

/// Every generated entry line in the document, in order: what a pass wrote, to compare passes.
fn entry_texts(s: &Session) -> Vec<String> {
    s.doc.body.iter().filter_map(|b| b.as_para()).filter(|p| super::citations::is_list_entry(p)).map(|p| p.plain_text()).collect()
}

/// The index's own length moves the text after it, so the page numbers of one pass can be wrong by
/// the index's length (measured: forty entries at the front of an eleven-page document reported 1
/// for text that sat on page 4). Passes here: rebuild the entries from the layout as it stands,
/// which includes the entries the last pass wrote, then lay the whole document out again and
/// rebuild; stop when the entries stop changing. Three passes settle a fresh index (empty, then
/// with its entries, then confirming); the cap is five, and a document that has not settled by
/// then says so in the command's result instead of shipping numbers that are quietly wrong.
fn settle(s: &mut Session, want: Option<&str>, leader: Option<TabLeader>) -> Result<usize, CmdError> {
    let mut last = entry_texts(s);
    for pass in 1..=INDEX_PASS_CAP {
        let Some((i, _)) = index_field_of(s, want) else { return Ok(pass - 1) };
        rebuild(s, i, leader)?;
        // A fresh layout of the whole document, index included, with nothing carried over.
        s.drop_layout();
        let now = entry_texts(s);
        if now == last {
            return Ok(pass);
        }
        last = now;
    }
    Ok(INDEX_PASS_CAP)
}

/// How many passes `settle` may take before it stops and reports that the index did not settle.
const INDEX_PASS_CAP: usize = 5;

/// Rebuild the index whose field is in body block `i`: entries sorted and grouped, indented or
/// run-in (`\r`), letter headings (`\h`), the page separator (`\e`, a tab right-aligns the page
/// numbers with `leader` or the leader the entries had), and `\c` columns as a continuous
/// section of their own.
pub fn rebuild(s: &mut Session, i: usize, leader: Option<TabLeader>) -> Result<(), CmdError> {
    let Some(instr) = s.doc.body.get(i).and_then(|b| b.as_para()).and_then(|p| {
        p.objects.iter().find_map(|o| match o {
            InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "INDEX" => Some(instr.clone()),
            _ => None,
        })
    }) else {
        return Ok(());
    };
    rebuild_from(s, i, leader, instr)
}

/// [`rebuild`] the index at body block `i` from field code `instr` (that of the index field in
/// it, when the paragraph holds more than one).
pub fn rebuild_from(s: &mut Session, i: usize, leader: Option<TabLeader>, instr: String) -> Result<(), CmdError> {
    let f = FieldCode::parse(&instr);
    // Old entries go; keep their leader and the section their columns had.
    let leader = leader.or_else(|| inline_entry_leader(s, i)).unwrap_or(TabLeader::Dot);
    // The page numbers are read from the layout as it stands, this index's own entries included:
    // that is what makes a second pass converge (see `settle`). Reading them after the old entries
    // went would measure a document whose index is empty, and every pass would write the same
    // numbers again.
    let lang = s.doc.body.get(i).and_then(|b| b.as_para()).and_then(|p| super::para_lang(&s.doc, p)).or_else(|| super::default_lang(s));
    let tree = collect(s, lang.as_deref(), f.arg('f'));
    let old_len = s.doc.body.len();
    let mut old_sect = None;
    while let Some(p) = s.doc.body.get(i + 1).and_then(|b| b.as_para()).filter(|p| super::citations::is_list_entry(p)) {
        if p.section.is_some() {
            old_sect = p.section.clone();
        }
        s.doc.remove_block(StoryRef::Body, &Path::top(i + 1))?;
    }
    if s.doc.body.len() != old_len {
        s.touch();
    }
    let cols = f.arg('c').and_then(|c| c.trim().parse::<u32>().ok()).unwrap_or(1).clamp(1, 4);
    // Word's own default for `\e` is a tab, and a tab is what the entry's tab stop turns into the
    // dot leader to the page number; a comma would leave the leader nowhere to go.
    let sep = f.arg('e').map(str::to_string).unwrap_or_else(|| "\t".into());
    let run_in = f.has('r');
    let headings = f.switches.iter().find(|(c, _)| *c == 'h').map(|(_, a)| a.clone().unwrap_or_default());
    let mut lines: Vec<(usize, Line)> = Vec::new();
    let mut letter: Option<String> = None;
    let mut keys = tree.keys().peekable();
    while let Some(key) = keys.next() {
        let Some(node) = tree.get(key) else { continue };
        let Some(main) = node.levels.first() else { continue };
        if let Some(h) = &headings {
            let first = heading_letter(main, lang.as_deref());
            if first != letter {
                if letter.is_some() || !h.is_empty() {
                    lines.push((0, vec![(if h.is_empty() { String::new() } else { first.clone().unwrap_or_default() }, CharProps::default())]));
                }
                letter = first;
            }
        }
        if run_in {
            // Subentries follow their main entry on its line: `Main, 3: sub, 4; other, 5`.
            if node.levels.len() > 1 {
                continue;
            }
            let mut line: Line = vec![(main.clone(), CharProps::default())];
            refs(&mut line, node, &sep);
            let mut first = true;
            while let Some(sub) = keys.peek().filter(|k| k.len() > 1 && k.first() == key.first()).and_then(|k| tree.get(*k)) {
                keys.next();
                line.push((if first { ": " } else { "; " }.into(), CharProps::default()));
                first = false;
                line.push((sub.levels.iter().skip(1).cloned().collect::<Vec<_>>().join(", "), CharProps::default()));
                refs(&mut line, sub, ", ");
            }
            lines.push((0, line));
        } else {
            let mut line: Line = vec![(node.levels.last().cloned().unwrap_or_default(), CharProps::default())];
            refs(&mut line, node, &sep);
            lines.push((node.levels.len().saturating_sub(1), line));
        }
    }
    // Entries are laid out in the index's columns.
    let sects = s.doc.sections();
    let sect = sects.get(s.doc.section_index_of(i + 1)).map(|(_, x)| (*x).clone()).unwrap_or_default();
    let space = old_sect.as_ref().map_or(sect.columns.space, |x| x.columns.space);
    let col_w = (sect.text_width() - space * (cols as f32 - 1.0)) / cols as f32;
    let n = lines.len();
    // An index in a right-to-left section runs from the right: entries start at the right margin and
    // the page number sits at the left end of the line, so the entries are marked right-to-left as
    // the section is, and the index's own paragraph (its heading) with them.
    let rtl = s.doc.sections().get(s.doc.section_index_of(i)).is_some_and(|(_, x)| x.rtl);
    if rtl && let Some(head) = s.doc.body.get(i).and_then(|b| b.as_para()).filter(|p| p.props.bidi != Some(true)) {
        let _ = head;
        if let Ok(p) = s.doc.para_mut(StoryRef::Body, &Path::top(i)) {
            p.props.bidi = Some(true);
            p.touch();
        }
        s.touch();
    }
    for (k, (level, runs)) in lines.into_iter().enumerate() {
        let mut para = Paragraph::new().styled(ENTRY_STYLE);
        if rtl {
            para.props.bidi = Some(true);
        }
        for (t, props) in runs {
            let at = para.len();
            para.insert_text(at, &t, &props)?;
        }
        para.props.indent_left = Some(18.0 * (level as f32 + 1.0));
        para.props.indent_first = Some(-18.0);
        if para.text.contains('\t') {
            para.props.tabs = Some(vec![TabStop { pos: (col_w - 0.5).max(18.0), align: TabAlign::Right, leader }]);
        }
        s.doc.insert_block(StoryRef::Body, &Path::top(i + 1 + k), Block::Para(para))?;
    }
    columns(s, i, n, cols, old_sect.map(|b| *b))?;
    s.touch();
    Ok(())
}

/// Put the `n` entries after the index field's paragraph `i` in a continuous section with `cols`
/// columns (the field's paragraph ends the section before), or merge that section back when the
/// index has one column again.
fn columns(s: &mut Session, i: usize, n: usize, cols: u32, old: Option<wordcraft_doc::section::SectionProps>) -> Result<(), CmdError> {
    let last = i + n;
    if cols > 1 && n > 0 {
        // A paragraph after the index keeps the following section from being empty.
        if last + 1 >= s.doc.body.len() {
            s.doc.insert_block(StoryRef::Body, &Path::top(last + 1), Block::Para(Paragraph::new()))?;
        }
        let after = s.doc.sections().get(s.doc.section_index_of(last + 1)).map(|(_, x)| (*x).clone()).unwrap_or_default();
        let head = s.doc.para_mut(StoryRef::Body, &Path::top(i))?;
        let new = head.section.is_none();
        if new {
            head.section = Some(Box::new(after.clone()));
        }
        let mut sect = old.unwrap_or_else(|| after.clone());
        sect.columns.count = cols;
        sect.columns.widths.clear();
        sect.start = SectionStart::Continuous;
        sect.page_num_start = None;
        let end = s.doc.para_mut(StoryRef::Body, &Path::top(last))?;
        end.section = Some(Box::new(sect));
        if new {
            let rest = s.doc.section_mut(last + 1);
            rest.start = SectionStart::Continuous;
            rest.page_num_start = None;
        }
    } else if old.is_some() {
        // Back to one column: the sections around the index join again, with the first one's start.
        let head = s.doc.para_mut(StoryRef::Body, &Path::top(i))?;
        if let Some(before) = head.section.take() {
            head.touch();
            let rest = s.doc.section_mut(i);
            rest.start = before.start;
            rest.page_num_start = before.page_num_start;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_index_keys_order_long_numbers_and_normalize_digits() {
        let key = |text| sort_key(&numeric_key(text), None);
        assert!(key("مدخل 9999999999999") < key("مدخل 10000000000000"));
        assert!(key("مدخل 999") < key("مدخل 100000000000000000000"), "digit runs longer than 20 places sort by numeric value");
        assert_eq!(key("مدخل 02"), key("مدخل ٢"));
        assert_eq!(key("مدخل ۲"), key("مدخل 2"));
    }

    fn index_lines(s: &Session) -> Vec<String> {
        s.doc.body.iter().filter_map(|b| b.as_para()).filter(|p| p.props.style.as_deref() == Some(ENTRY_STYLE)).map(|p| p.plain_text()).collect()
    }

    #[test]
    fn generated_arabic_index_keeps_distinct_terms_with_similar_spellings() {
        let terms = ["على", "علي", "رحمة", "رحمه"];
        let text = terms.join(" ");
        let mut s = Session::new(wordcraft_doc::Document::from_text(&text));
        for term in terms {
            s.run("references.markEntry", &json!({"entry": term, "text": term, "all": true, "kind": "topic"})).unwrap();
        }
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "topic", "headings": false})).unwrap();

        let lines = index_lines(&s);
        let labels: Vec<&str> = lines.iter().map(|line| line.split('\t').next().unwrap_or(line)).collect();
        assert_eq!(labels.len(), terms.len(), "the index must not merge terms on similar letter forms: {lines:?}");
        for term in terms {
            assert!(labels.contains(&term), "missing {term:?} from generated index: {lines:?}");
        }
    }

    #[test]
    fn mark_all_does_not_split_arabic_words_at_combining_marks() {
        for mark in ['\u{064E}', '\u{08D2}', '\u{10EFD}'] {
            let word = format!("ك{mark}تاب");
            let mut s = Session::new(wordcraft_doc::Document::from_text(&word));
            let out = s.run("references.markEntry", &json!({"entry": "تاب", "text": "تاب", "all": true, "kind": "topic"})).unwrap();

            assert_eq!(out["marked"], 0, "{word:?}: a match after a combining mark is still inside the word");
            assert!(
                s.doc.body.iter().filter_map(|block| block.as_para()).all(|para| {
                    para.objects.iter().all(|object| !matches!(object, InlineObject::Field { instr, .. } if instr.starts_with("XE ")))
                }),
                "{word:?}: no index mark may split the base letters from their combining mark"
            );
        }
    }

    #[test]
    fn generated_arabic_index_sorts_extended_quranic_marks_with_their_base_letters() {
        let marked: Vec<String> = ['\u{0898}', '\u{08D2}', '\u{08F0}', '\u{10EFD}'].into_iter().map(|mark| format!("س{mark}ا")).collect();
        let mut terms = marked.clone();
        terms.push("سب".into());
        let mut s = Session::new(wordcraft_doc::Document::from_text(&terms.join(" ")));
        for term in &terms {
            s.run("references.markEntry", &json!({"entry": term, "text": term, "all": true, "kind": "topic"})).unwrap();
        }
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "topic", "headings": false})).unwrap();

        let labels: Vec<String> = index_lines(&s).iter().map(|line| line.split('\t').next().unwrap_or(line).to_string()).collect();
        assert_eq!(labels.len(), terms.len(), "all marked spellings remain visible: {labels:?}");
        assert_eq!(&labels[..marked.len()], marked, "extended Quranic marks must not sort as letters: {labels:?}");
        assert_eq!(labels.last().map(String::as_str), Some("سب"));
    }

    fn typed_index_entries(s: &Session) -> Vec<(String, Vec<String>)> {
        s.doc
            .body
            .iter()
            .enumerate()
            .filter_map(|(i, block)| {
                let instr = block.as_para()?.objects.iter().find_map(|object| match object {
                    InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if FieldCode::parse(instr).name == "INDEX" => {
                        Some(instr.as_str())
                    }
                    _ => None,
                })?;
                let kind = FieldCode::parse(instr).arg('f')?.to_string();
                let entries = s
                    .doc
                    .body
                    .iter()
                    .skip(i + 1)
                    .map_while(|block| block.as_para().filter(|p| p.props.style.as_deref() == Some(ENTRY_STYLE)))
                    .map(Paragraph::plain_text)
                    .collect();
                Some((kind, entries))
            })
            .collect()
    }

    #[test]
    fn known_index_kinds_are_preserved_by_mark_and_insert_commands() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Ayah\nHadith\nAlam\nTopic"));
        let entries = [
            ("آية ٢", "Ayah", IndexKind::Ayah),
            ("حديث ١", "Hadith", IndexKind::Hadith),
            ("عالم", "Alam", IndexKind::Alam),
            ("موضوع", "Topic", IndexKind::Topic),
        ];
        for (entry, text, kind) in entries {
            s.run("references.markEntry", &json!({"entry": entry, "text": text, "all": true, "kind": kind.as_str()})).unwrap();
        }
        let xe: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .flat_map(|para| para.objects.iter())
            .filter_map(|object| match object {
                InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "XE" => Some(instr.clone()),
                _ => None,
            })
            .collect();
        let expected_xe: Vec<String> = entries.iter().map(|(entry, _, kind)| format!(r#"XE "{entry}" \f "{}""#, kind.word_type())).collect();
        assert_eq!(xe, expected_xe);

        for kind in IndexKind::ALL {
            s.run("caret.docEnd", &json!({})).unwrap();
            s.run("text.newParagraph", &json!({})).unwrap();
            s.run("references.index", &json!({"kind": kind.as_str(), "headings": false})).unwrap();
        }
        let index_types: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .flat_map(|para| para.objects.iter())
            .filter_map(|object| match object {
                InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "INDEX" => FieldCode::parse(instr).arg('f').map(str::to_string),
                _ => None,
            })
            .collect();
        let expected_index_types: Vec<String> = IndexKind::ALL.iter().map(|kind| kind.word_type().to_string()).collect();
        assert_eq!(index_types, expected_index_types);
    }

    #[test]
    fn unknown_index_kinds_are_rejected_without_changing_the_document() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Unchanged"));
        let before = s.doc.clone();
        for (command, params) in
            [("references.markEntry", json!({"entry": "Unclassified", "kind": "ayat"})), ("references.index", json!({"kind": "ayat"}))]
        {
            let result = s.run(command, &params);
            assert!(matches!(result, Err(CmdError::Params(_))), "{command}: {result:?}");
            assert_eq!(s.doc, before, "{command} must not silently fall back to an untyped entry/index");
        }
    }

    fn session_with_possible_static_index(kind: IndexKind) -> Session {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Document body."));
        s.run("references.markEntry", &json!({"entry": "مدخل اختباري", "kind": kind.as_str()})).unwrap();
        s.doc.body.push(wordcraft_doc::para_block(Paragraph::with_text(kind.word_type(), CharProps::default()).styled("Heading1")));
        s.doc.body.push(wordcraft_doc::para_block(Paragraph::new().styled("Heading1")));
        s.doc.body.push(wordcraft_doc::para_block(Paragraph::with_text("مدخل اختباري\t1", CharProps::default()).styled(ENTRY_STYLE)));
        s
    }

    #[test]
    fn insert_index_stops_before_duplicating_possible_converted_text() {
        let mut s = session_with_possible_static_index(IndexKind::Topic);
        let before = s.doc.clone();

        let result = s.run("references.index", &json!({"kind": "topic"}));

        assert!(
            matches!(result, Err(CmdError::Failed(message)) if message.contains("possible text-only index") && message.contains("nothing was changed"))
        );
        assert_eq!(s.doc, before, "the candidate static result must stay untouched for manual review");
    }

    #[test]
    fn update_index_reports_possible_converted_text_without_editing_it() {
        let mut s = session_with_possible_static_index(IndexKind::Topic);
        let before = s.doc.clone();

        let result = s.run("references.updateIndex", &json!({})).unwrap();

        assert!(result["warnings"][0].as_str().is_some_and(|warning| warning.contains("موضوعات") && warning.contains("user-authored")), "{result}");
        assert_eq!(s.doc, before, "a text-only candidate is diagnostic-only during Update Index");
    }

    /// #3669: the bookmark is looked up trimmed, and a name with a space or a quote (one a file
    /// can hold) is quoted in the XE field, so it reads back whole.
    #[test]
    fn mark_entry_trims_and_quotes_its_bookmark() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Intro text.\nMore text."));
        s.run("select.text", &json!({"text": "Intro"})).unwrap();
        s.run("insert.bookmark", &json!({"name": "Intro"})).unwrap();
        let odd = "My \"Mark\" \\b";
        let p = s.doc.para_mut(StoryRef::Body, &Path::top(1)).unwrap();
        p.insert_object(0, InlineObject::BookmarkStart { name: odd.into() }, &CharProps::default()).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("references.markEntry", &json!({"entry": "Alpha", "bookmark": " Intro "})).unwrap();
        s.run("references.markEntry", &json!({"entry": "Beta", "bookmark": odd})).unwrap();
        let mut instrs: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|b| b.as_para())
            .flat_map(|p| p.objects.iter())
            .filter_map(|o| match o {
                InlineObject::Field { instr, .. } if instr.starts_with("XE") => Some(instr.clone()),
                _ => None,
            })
            .collect();
        instrs.sort();
        assert_eq!(instrs, vec![r#"XE "Alpha" \r Intro"#, r#"XE "Beta" \r "My \"Mark\" \\b""#]);
        let beta = FieldCode::parse(&instrs[1]);
        assert_eq!((beta.arg('r'), beta.has('b')), (Some(odd), false));
    }

    #[test]
    fn mark_entry_preserves_backslashes_in_terms_and_cross_references() {
        let entry = r"مدخل\ليلي";
        let subentry = r"فرع\";
        let cross_reference = r"انظر\f";
        let mut s = Session::new(wordcraft_doc::Document::from_text("نص"));

        s.run("references.markEntry", &json!({"entry": entry, "subentry": subentry, "crossReference": cross_reference, "kind": "topic"})).unwrap();

        let instr = s
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .flat_map(|para| para.objects.iter())
            .find_map(|object| match object {
                InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "XE" => Some(instr),
                _ => None,
            })
            .expect("Mark Entry inserts an XE field");
        let parsed = FieldCode::parse(instr);
        assert_eq!(parsed.args, [format!("{entry}:{subentry}")], "the main and subentry are read back intact");
        assert_eq!(parsed.arg('t'), Some(cross_reference), "the cross-reference is read back intact");
        assert_eq!(parsed.arg('f'), Some("موضوعات"), "the entry keeps its index kind");
    }

    #[test]
    fn mark_entry_preserves_quotes_in_terms_and_cross_references_through_docx() {
        let entry = r#"مدخل "مقتبس""#;
        let subentry = r#"فرع "ثانٍ""#;
        let cross_reference = r#"انظر "المدخل""#;
        let mut s = Session::new(wordcraft_doc::Document::from_text("نص"));

        s.run("references.markEntry", &json!({"entry": entry, "subentry": subentry, "crossReference": cross_reference, "kind": "topic"})).unwrap();

        fn find_xe(doc: &wordcraft_doc::Document) -> String {
            doc.body
                .iter()
                .filter_map(|block| block.as_para())
                .flat_map(|para| para.objects.iter())
                .find_map(|object| match object {
                    InlineObject::Field { instr, .. } if FieldCode::parse(instr).name == "XE" => Some(instr.clone()),
                    _ => None,
                })
                .expect("Mark Entry inserts an XE field")
        }

        let instr = find_xe(&s.doc);
        let parsed = FieldCode::parse(&instr);
        assert_eq!(parsed.args, [format!("{entry}:{subentry}")]);
        assert_eq!(parsed.arg('t'), Some(cross_reference));
        assert_eq!(parsed.arg('f'), Some("موضوعات"));

        let bytes = crate::io::save_bytes("quoted-index.docx", &s.doc).expect("save quoted XE field");
        let reopened = crate::io::open_bytes("quoted-index.docx", &bytes).expect("reopen quoted XE field");
        let reopened_instr = find_xe(&reopened);
        let reopened_field = FieldCode::parse(&reopened_instr);
        assert_eq!(reopened_field.args, [format!("{entry}:{subentry}")]);
        assert_eq!(reopened_field.arg('t'), Some(cross_reference));
        assert_eq!(reopened_field.arg('f'), Some("موضوعات"));
    }

    #[test]
    fn typing_after_mark_entry_keeps_visible_character_formatting() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Prefix suffix"));
        let before_suffix = "Prefix ".len();
        s.sel = crate::Selection::caret(Pos::body(0, before_suffix));

        s.run("references.markEntry", &json!({"entry": "Prefix"})).unwrap();
        let mark_end = before_suffix + wordcraft_doc::para::OBJ.len_utf8();
        assert_eq!(s.sel.focus, Pos::body(0, mark_end), "the caret should advance past the hidden XE field");

        s.run("text.insert", &json!({"text": "continued "})).unwrap();

        let para = s.doc.body[0].as_para().unwrap();
        assert_eq!(para.plain_text(), "Prefix continued suffix");
        let field_off = para.object_offsets()[0];
        assert_eq!(para.props_of_char(field_off).hidden, Some(true), "the XE marker itself remains hidden");
        let typed_off = para.text.find("continued").unwrap();
        assert_ne!(para.props_of_char(typed_off).hidden, Some(true), "newly typed text must remain visible");
    }

    /// #402: Mark Entry writes XE switches (subentry, bold page, cross-reference, Mark All) and
    /// the INDEX field's switches change the index: run-in subentries, letter headings, a tab
    /// before right-aligned page numbers, and two columns in a continuous section.
    #[test]
    fn index_switches_shape_the_index() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns are hot.\nGlaze the kilns.\nKilns again.\nPresses."));
        s.run("select.text", &json!({"text": "Kilns"})).unwrap();
        s.run("references.markEntry", &json!({"subentry": "firing", "bold": true})).unwrap();
        s.run("select.text", &json!({"text": "Presses"})).unwrap();
        s.run("references.markEntry", &json!({"crossReference": "See Kilns"})).unwrap();
        let all = s.run("references.markEntry", &json!({"entry": "Kilns", "text": "Kilns", "all": true})).unwrap();
        assert_eq!(all["marked"], 2, "the paragraphs with a whole-word, same-case match");
        let instrs: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|b| b.as_para())
            .flat_map(|p| p.objects.iter())
            .filter_map(|o| match o {
                InlineObject::Field { instr, .. } => Some(instr.clone()),
                _ => None,
            })
            .collect();
        assert!(
            instrs.contains(&"XE \"Kilns:firing\" \\b".to_string()) && instrs.contains(&"XE \"Presses\" \\t \"See Kilns\"".to_string()),
            "{instrs:?}"
        );
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"type": "runIn", "rightAlign": true, "columns": 2, "tabLeader": "hyphen"})).unwrap();
        let (i, instr) = index_field(&s).unwrap();
        assert_eq!(instr, "INDEX \\h \"A\" \\c \"2\" \\e \"\t\" \\r");
        assert_eq!(index_lines(&s), vec!["K", "Kilns\t1: firing, 1", "P", "Presses. See Kilns"]);
        let entry = s.doc.body[i + 2].as_para().unwrap();
        assert_eq!(entry.props.tabs.as_ref().unwrap()[0].leader, TabLeader::Hyphen);
        assert!(entry.runs.iter().any(|r| r.props.bold == Some(true)), "the \\b page number is bold");
        // The entries sit in a two-column continuous section.
        let last = s.doc.body[i + 4].as_para().unwrap();
        let sect = last.section.as_ref().expect("index section");
        assert_eq!((sect.columns.count, sect.start), (2, SectionStart::Continuous));
        // Indented again: subentries get lines of their own; the leader stays on update.
        s.run("references.index", &json!({"columns": 1, "rightAlign": true})).unwrap();
        assert_eq!(index_lines(&s), vec!["K", "Kilns\t1", "firing\t1", "P", "Presses. See Kilns"]);
        assert!(s.doc.body.iter().filter_map(|b| b.as_para()).all(|p| p.section.is_none()), "one section again");
        s.run("references.updateIndex", &json!({})).unwrap();
        let (i, _) = index_field(&s).unwrap();
        assert_eq!(s.doc.body[i + 2].as_para().unwrap().props.tabs.as_ref().unwrap()[0].leader, TabLeader::Hyphen);
    }

    /// Each kind's entries carry Word's own index type (`\f`), and each index draws only its own
    /// entry before and after a DOCX save/reopen and update. PDF export must accept the result too.
    #[test]
    fn four_kinds_make_four_indexes_word_distinguishes() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("البقرة آية الكرسي.\nحديث البخاري.\nابن تيمية عالم.\nالتوحيد موضوع."));
        let expected = [("آيات", "البقرة ٢٥٥"), ("أحاديث", "البخاري ١"), ("أعلام", "ابن تيمية"), ("موضوعات", "التوحيد")];
        for (entry, text, kind) in
            [("البقرة ٢٥٥", "البقرة", "ayah"), ("البخاري ١", "البخاري", "hadith"), ("ابن تيمية", "تيمية", "alam"), ("التوحيد", "التوحيد", "topic")]
        {
            s.run("references.markEntry", &json!({"entry": entry, "text": text, "all": true, "kind": kind})).unwrap();
        }
        let xe: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|b| b.as_para())
            .flat_map(|p| p.objects.iter())
            .filter_map(|o| match o {
                InlineObject::Field { instr, .. } if instr.starts_with("XE") => Some(instr.clone()),
                _ => None,
            })
            .collect();
        assert!(xe.contains(&"XE \"البقرة ٢٥٥\" \\f \"آيات\"".to_string()), "{xe:?}");
        assert!(xe.contains(&"XE \"التوحيد\" \\f \"موضوعات\"".to_string()), "{xe:?}");

        for kind in ["ayah", "hadith", "alam", "topic"] {
            s.run("caret.docEnd", &json!({})).unwrap();
            s.run("text.newParagraph", &json!({})).unwrap();
            s.run("references.index", &json!({"kind": kind, "headings": false})).unwrap();
        }

        let assert_isolated = |s: &Session| {
            let actual = typed_index_entries(s);
            assert_eq!(actual.len(), expected.len(), "one index per kind: {actual:?}");
            for (kind, entry) in expected {
                let entries =
                    &actual.iter().find(|(actual_kind, _)| actual_kind == kind).unwrap_or_else(|| panic!("missing {kind} index: {actual:?}")).1;
                assert_eq!(entries.len(), 1, "{kind} index must not include another kind: {entries:?}");
                assert!(entries[0].starts_with(entry), "{kind} index should list {entry:?}, got {:?}", entries[0]);
            }
        };
        assert_isolated(&s);

        let bytes = wordcraft_docx::write(&s.doc).expect("save typed indexes as DOCX");
        let reopened = wordcraft_docx::read(&bytes).expect("reopen typed indexes from DOCX");
        let mut reopened = Session::new(reopened);
        let saved_fields: Vec<String> = reopened
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .flat_map(|para| para.objects.iter())
            .filter_map(|object| match object {
                InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if FieldCode::parse(instr).name == "INDEX" => {
                    Some(instr.clone())
                }
                _ => None,
            })
            .collect();
        assert_eq!(saved_fields.len(), expected.len(), "DOCX keeps all four typed INDEX fields: {saved_fields:?}");
        for (kind, _) in expected {
            assert!(saved_fields.iter().any(|instr| FieldCode::parse(instr).arg('f') == Some(kind)), "DOCX lost {kind}: {saved_fields:?}");
        }

        reopened.run("references.updateIndex", &json!({})).unwrap();
        assert_isolated(&reopened);
        let pdf = crate::io::save_bytes("four-kinds.pdf", &reopened.doc).expect("export typed indexes to PDF");
        assert!(pdf.starts_with(b"%PDF-"), "PDF export should produce a PDF document");
    }

    #[test]
    fn verse_index_uses_the_registered_start_page_when_an_ayah_spans_pages() {
        let mut s = Session::new(wordcraft_doc::Document::new());
        s.run("insert.quranVerse", &json!({"ref": "2:282"})).unwrap();
        let entry = s.doc.indexes.of_kind(IndexKind::Ayah).next().expect("the inserted verse has an index entry");
        let entry_text = entry.text.clone();
        let Anchor::Bookmark { name } = &entry.anchor else { panic!("the verse entry should use a stable bookmark") };
        let verse_start = s.doc.bookmarks().into_iter().find(|(bookmark, _)| bookmark == name).expect("the verse bookmark is in the body").1;
        let mark = s
            .doc
            .para_paths(StoryRef::Body)
            .into_iter()
            .find_map(|path| {
                let paragraph = s.doc.para(StoryRef::Body, &path)?;
                let offset = paragraph.object_offsets().into_iter().find(
                    |offset| matches!(paragraph.object_at(*offset), Some(InlineObject::Field { instr, .. }) if FieldCode::parse(instr).name == "XE"),
                )?;
                Some(Pos { story: StoryRef::Body, path, off: offset })
            })
            .expect("the verse has an XE marker");

        let paragraph = s.doc.para_mut(StoryRef::Body, &Path::top(0)).expect("the verse paragraph");
        let end = paragraph.len();
        paragraph
            .format(0, end, &|props| {
                props.size = Some(72.0);
                props.size_cs = Some(72.0);
            })
            .unwrap();
        s.drop_layout();

        let formats = page_formats(&s);
        let layout = s.layout();
        let (start_page, start_number, start_format) = page_at(&layout, &formats, &verse_start).expect("the bookmark has a laid-out page");
        let (mark_page, _, _) = page_at(&layout, &formats, &mark).expect("the XE mark has a laid-out page");
        assert!(mark_page > start_page, "the test verse must extend past its starting page: {start_page} -> {mark_page}");
        let expected_page = page_text(start_number, start_format);

        s.sel = crate::Selection::caret(s.doc.end_of(StoryRef::Body));
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "ayah", "headings": false})).unwrap();

        let line = index_lines(&s).into_iter().find(|line| line.starts_with(&entry_text)).expect("the ayah appears in its index");
        assert!(line.ends_with(&expected_page), "the index should point to the verse's first page {expected_page:?}, not its XE end page: {line:?}");
    }

    /// The types live in the XE fields, not in our registry: with the registry gone, updating the
    /// index in Word's own model still draws each kind's entries into its own index.
    #[test]
    // Written but not run in this environment: building wordcraft-engine's test binary is killed
    // by the sandbox's memory ceiling (rustc dies with SIGKILL, with no compile error). The slice
    // is proved end to end through wordcraft-cli instead; see the commit that added it.
    fn the_kinds_survive_without_our_registry() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("البقرة آية الكرسي.\nالتوحيد موضوع."));
        for (entry, text, kind) in [("البقرة ٢٥٥", "البقرة", "ayah"), ("التوحيد", "التوحيد", "topic")] {
            s.run("references.markEntry", &json!({"entry": entry, "text": text, "all": true, "kind": kind})).unwrap();
        }
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "ayah", "headings": false})).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "topic", "headings": false})).unwrap();
        // Word drops our part on save: the registry is empty, the XE fields are not.
        s.doc.indexes = wordcraft_doc::indexes::Indexes::default();
        s.run("references.updateIndex", &json!({})).unwrap();
        let ayah = index_lines(&s);
        assert!(ayah.iter().any(|l| l.starts_with("البقرة ٢٥٥")), "{ayah:?}");
        assert!(ayah.iter().any(|l| l.starts_with("التوحيد")), "{ayah:?}");
    }

    #[test]
    fn index_keeps_the_leader_used_by_the_page_number_tab() {
        use std::sync::Arc;

        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns are hot."));
        s.run("references.markEntry", &json!({"entry": "Kilns"})).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("references.index", &json!({"rightAlign": true, "headings": false, "tabLeader": "hyphen"})).unwrap();
        let (i, _) = index_field(&s).unwrap();
        let path = Path::top(i + 1);
        assert_eq!(s.doc.para(StoryRef::Body, &path).unwrap().plain_text(), "Kilns\t1");

        for (align, leader, inherit_later_stop) in
            [(TabAlign::Left, TabLeader::Underscore, false), (TabAlign::Right, TabLeader::Hyphen, true), (TabAlign::Left, TabLeader::None, true)]
        {
            let generated_pos = s.doc.para(StoryRef::Body, &path).unwrap().props.tabs.as_ref().unwrap()[0].pos;
            Arc::make_mut(&mut s.doc.styles).get_mut(ENTRY_STYLE).unwrap().para.tabs =
                inherit_later_stop.then(|| vec![TabStop { pos: generated_pos + 0.75, align: TabAlign::Right, leader: TabLeader::Dot }]);
            let entry = s.doc.para_mut(StoryRef::Body, &path).unwrap();
            // The text already runs past the first stop. The next one wins over the later style stop.
            entry.props.tabs = Some(vec![TabStop { pos: 5.0, align: TabAlign::Right, leader: TabLeader::Dot }, TabStop { pos: 90.0, align, leader }]);
            entry.touch();
            s.touch();

            assert_eq!(index_settings(&mut s).unwrap().1, Some(leader), "{align:?}, {inherit_later_stop}");
            s.run("references.updateIndex", &json!({})).unwrap();
            assert_eq!(index_settings(&mut s).unwrap().1, Some(leader), "kept on update: {align:?}, {inherit_later_stop}");
        }

        // Updating an imported field consumes the result, so its tab must be read before conversion.
        let (_, instr) = index_field(&s).unwrap();
        let header = s.doc.para_mut(StoryRef::Body, &Path::top(i)).unwrap();
        let offset = header.object_offsets()[0];
        header.delete(0, offset).unwrap();
        header.objects[0] = InlineObject::FieldStart { instr, locked: false, dirty: false };
        header.touch();
        let entry = s.doc.para_mut(StoryRef::Body, &path).unwrap();
        entry.props.tabs = Some(vec![TabStop { pos: 90.0, align: TabAlign::Center, leader: TabLeader::Hyphen }]);
        entry.insert_object(entry.len(), InlineObject::FieldEnd, &CharProps::default()).unwrap();
        s.touch();
        assert_eq!(index_settings(&mut s).unwrap().1, Some(TabLeader::Hyphen));
        s.run("references.updateIndex", &json!({})).unwrap();
        assert!(s.doc.field_ranges(StoryRef::Body).is_empty());
        assert_eq!(index_settings(&mut s).unwrap().1, Some(TabLeader::Hyphen), "kept through wrapped field conversion");
    }

    #[test]
    fn index_keeps_the_page_number_leader_when_the_first_tab_is_hidden() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns and wheels."));
        s.view.marks = false;
        s.prefs.marks.hidden = false;
        for entry in ["Kilns", "Wheels"] {
            s.run("references.markEntry", &json!({"entry": entry})).unwrap();
        }
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("references.index", &json!({"rightAlign": true, "headings": false, "tabLeader": "hyphen"})).unwrap();
        let (i, _) = index_field(&s).unwrap();
        assert_eq!(index_lines(&s), ["Kilns\t1", "Wheels\t1"]);

        for (first, second, hide_second, expected) in [
            (TabLeader::Dot, TabLeader::Hyphen, false, TabLeader::Hyphen),
            (TabLeader::Hyphen, TabLeader::Hyphen, true, TabLeader::Hyphen),
            (TabLeader::Hyphen, TabLeader::None, false, TabLeader::None),
        ] {
            for (block, leader, hidden) in [(i + 1, first, true), (i + 2, second, hide_second)] {
                let p = s.doc.para_mut(StoryRef::Body, &Path::top(block)).unwrap();
                p.props.tabs.as_mut().unwrap()[0].leader = leader;
                let tab = p.text.rfind('\t').unwrap();
                p.format(tab, tab + 1, &|props| props.hidden = Some(hidden)).unwrap();
            }
            s.touch();
            let l = s.layout();
            assert_eq!(laid_out_leader(&l, Path::top(i + 1), "Kilns".len()), None, "the hidden tab has no layout leader");
            assert_eq!(laid_out_leader(&l, Path::top(i + 2), "Wheels".len()), (!hide_second).then_some(second));
            assert_eq!(index_settings(&mut s).unwrap().1, Some(expected));
            s.run("references.updateIndex", &json!({})).unwrap();
            assert_eq!(index_settings(&mut s).unwrap().1, Some(expected), "kept on update");
        }
    }

    /// #3670: an index in a table cell or a text box (as imported documents have it) can't be
    /// rebuilt where it is, so Insert and Update Index say so, and Insert Index doesn't add a
    /// second index at the caret.
    #[test]
    fn an_index_outside_the_main_text_is_refused_not_doubled() {
        let indexes = |s: &Session| {
            std::iter::once(StoryRef::Body)
                .chain(s.doc.parts.keys().map(|k| StoryRef::Part(*k)))
                .flat_map(|story| s.doc.para_paths(story).into_iter().filter_map(move |path| s.doc.para(story, &path).cloned()))
                .flat_map(|p| p.objects)
                .filter(|o| matches!(o, InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if FieldCode::parse(instr).name == "INDEX"))
                .count()
        };
        for in_box in [false, true] {
            let mut s = Session::new(wordcraft_doc::Document::from_text(
                "Kilns are hot.
End.",
            ));
            s.run("select.text", &json!({"text": "Kilns"})).unwrap();
            s.run("references.markEntry", &json!({})).unwrap();
            s.run("caret.docEnd", &json!({})).unwrap();
            let at = if in_box {
                s.run("insert.textBox", &json!({"text": "Box"})).unwrap();
                let id = s.doc.parts.iter().find(|(_, p)| p.kind == wordcraft_doc::PartKind::TextBox).map(|(id, _)| *id).unwrap();
                Pos { story: StoryRef::Part(id), path: Path::top(0), off: 0 }
            } else {
                s.run("insert.table", &json!({"rows": 1, "cols": 1})).unwrap();
                let cell = s.doc.para_paths(StoryRef::Body).into_iter().find(|path| path.depth() > 0).unwrap();
                Pos { story: StoryRef::Body, path: cell, off: 0 }
            };
            // A range field, as a Word file holds its index.
            let p = s.doc.para_mut(at.story, &at.path).unwrap();
            p.insert_object(0, InlineObject::FieldEnd, &CharProps::default()).unwrap();
            p.insert_object(0, InlineObject::FieldStart { instr: r#"INDEX \h "A""#.into(), locked: false, dirty: false }, &CharProps::default())
                .unwrap();
            s.run("caret.docEnd", &json!({})).unwrap();
            let r = s.run("references.index", &json!({"columns": 2}));
            assert!(r.is_err(), "Insert Index with the index in a {}: {r:?}", if in_box { "text box" } else { "table" });
            assert_eq!(indexes(&s), 1, "INDEX fields after Insert Index");
            assert!(s.run("references.updateIndex", &json!({})).is_err(), "Update Index reports the index it can't rebuild");
        }
    }

    /// #3670: an index in a table is refused even when the main text also has one, so the update
    /// can't report success and leave the table's index as it was.
    #[test]
    fn an_index_in_a_table_is_refused_beside_one_in_the_main_text() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns are hot."));
        s.run("select.text", &json!({"text": "Kilns"})).unwrap();
        s.run("references.markEntry", &json!({})).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("references.index", &json!({})).unwrap();
        s.run("insert.table", &json!({"rows": 1, "cols": 1})).unwrap();
        let cell = s.doc.para_paths(StoryRef::Body).into_iter().find(|path| path.depth() > 0).unwrap();
        let p = s.doc.para_mut(StoryRef::Body, &cell).unwrap();
        p.insert_object(0, InlineObject::FieldEnd, &CharProps::default()).unwrap();
        p.insert_object(0, InlineObject::FieldStart { instr: r#"INDEX \h "A""#.into(), locked: false, dirty: false }, &CharProps::default()).unwrap();
        assert!(s.run("references.index", &json!({"columns": 2})).is_err());
        assert!(s.run("references.updateIndex", &json!({})).is_err());
    }

    /// #3670: only the headers a page shows count. An INDEX in a first-page header is out of
    /// reach while Different First Page is on, and doesn't block Insert Index while it is off.
    #[test]
    fn an_index_in_a_header_blocks_insert_only_while_the_header_is_shown() {
        let with_header_index = |first: bool, title_page: bool| {
            let mut d = wordcraft_doc::Document::from_text("Kilns are hot.");
            let mut p = wordcraft_doc::Paragraph::new();
            p.insert_object(0, InlineObject::FieldEnd, &CharProps::default()).unwrap();
            p.insert_object(0, InlineObject::FieldStart { instr: r#"INDEX \h "A""#.into(), locked: false, dirty: false }, &CharProps::default())
                .unwrap();
            let id = d.add_part(wordcraft_doc::PartKind::Header, vec![std::sync::Arc::new(wordcraft_doc::Block::Para(p))]);
            if first {
                d.last_section.headers.first = Some(id);
            } else {
                d.last_section.headers.default = Some(id);
            }
            d.last_section.title_page = title_page;
            let mut s = Session::new(d);
            s.run("select.text", &json!({"text": "Kilns"})).unwrap();
            s.run("references.markEntry", &json!({})).unwrap();
            s.run("caret.docEnd", &json!({})).unwrap();
            s
        };
        let body_has_index = |s: &Session| index_field(s).is_some();
        // Linked (default) header: shown, so Insert Index is refused.
        let mut s = with_header_index(false, false);
        assert!(s.run("references.index", &json!({})).is_err());
        assert!(!body_has_index(&s));
        // First-page header with Different First Page off: hidden, so the body gets its index.
        let mut s = with_header_index(true, false);
        s.run("references.index", &json!({})).unwrap();
        assert!(body_has_index(&s));
        // The same header with Different First Page on is shown again.
        let mut s = with_header_index(true, true);
        assert!(s.run("references.index", &json!({})).is_err());
        assert!(!body_has_index(&s));
    }

    /// An index Word wrote as a range field in the main text takes Insert Index's settings and is
    /// rebuilt, rather than a second index being added at the caret (#8034).
    #[test]
    fn insert_index_gives_a_range_field_index_in_the_main_text_its_settings() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns are hot."));
        s.run("select.text", &json!({"text": "Kilns"})).unwrap();
        s.run("references.markEntry", &json!({})).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        let at = s.doc.body.len();
        let mut para = wordcraft_doc::para::Paragraph::new();
        para.insert_object(0, InlineObject::FieldEnd, &CharProps::default()).unwrap();
        para.insert_object(0, InlineObject::FieldStart { instr: r#"INDEX \h "A""#.into(), locked: false, dirty: false }, &CharProps::default())
            .unwrap();
        s.doc.insert_block(StoryRef::Body, &Path::top(at), wordcraft_doc::Block::Para(para)).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("references.index", &json!({"columns": 2})).unwrap();
        let instrs: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|b| b.as_para())
            .flat_map(|p| p.objects.iter())
            .filter_map(|o| match o {
                InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if FieldCode::parse(instr).name == "INDEX" => {
                    Some(instr.clone())
                }
                _ => None,
            })
            .collect();
        assert_eq!(instrs.len(), 1, "one index, not a second beside it: {instrs:?}");
        assert!(FieldCode::parse(&instrs[0]).arg('c').is_some(), "the index took the new columns setting: {instrs:?}");
        let text: String =
            s.doc.body.iter().filter_map(|b| b.as_para()).map(|p| p.text.replace(wordcraft_doc::para::OBJ, "")).collect::<Vec<_>>().join(
                "
",
            );
        assert!(text.contains("Kilns are hot."), "the text before the index survives: {text:?}");
        assert!(text.contains("Kilns\t1"), "Update Index generated an entry: {text:?}");
    }

    #[test]
    fn a_range_field_index_after_text_is_refused_not_reported_updated() {
        let mut s = Session::new(wordcraft_doc::Document::from_text("Kilns are hot."));
        s.run("select.text", &json!({"text": "Kilns"})).unwrap();
        s.run("references.markEntry", &json!({})).unwrap();
        let p = s.doc.para_mut(StoryRef::Body, &Path::top(0)).unwrap();
        let end = p.len();
        p.insert_object(end, InlineObject::FieldEnd, &CharProps::default()).unwrap();
        p.insert_object(end, InlineObject::FieldStart { instr: r#"INDEX \h "A""#.into(), locked: false, dirty: false }, &CharProps::default())
            .unwrap();
        assert!(s.run("references.updateIndex", &json!({})).is_err());
        assert!(s.run("references.index", &json!({})).is_err());
    }
}
