//! `insert.quranVerse`: put a verse of the embedded Uthmani text at the caret, with its
//! citation (sura name and ayah number), set in Amiri.
use super::sel_result;
use crate::{CmdError, CmdResult, CommandSpec, Selection, Session, p};
use serde_json::{Value, json};
use std::collections::HashSet;
use wordcraft_doc::StoryRef;
use wordcraft_doc::indexes::{Anchor, IndexKind};
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::CharProps;
/// The font an inserted verse is set in: the repository's Amiri faces (`assets/fonts`).
pub const FONT: &str = "Amiri";
pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("insert.quranVerse", "Insert Verse", "Insert", verse).params(
        r#"{"ref"?: "2:255", "sura"?: 1-114, "ayah"?: 1-286} (a verse from the embedded Uthmani text: its vocalized text, then the sura name and the ayah number, set in Amiri)"#,
    )]
}
fn verse(s: &mut Session, v: &Value) -> CmdResult {
    let num = |k: &str| -> Option<u16> { v.get(k).and_then(Value::as_u64).and_then(|n| u16::try_from(n).ok()) };
    let (sura, ayah) = match p::str(v, "ref") {
        Some(r) => wordcraft_quran::parse_reference(r).ok_or_else(|| CmdError::Params(format!("`ref` must read like 2:255, not `{r}`")))?,
        // One click on the ribbon button names no verse: the opening verse goes in.
        None => match (num("sura"), num("ayah")) {
            (Some(sura), Some(ayah)) => (sura, ayah),
            (None, None) => (1, 1),
            _ => return Err(CmdError::Params("give both `sura` and `ayah`, or `ref`".into())),
        },
    };
    let found = wordcraft_quran::verse(sura, ayah).ok_or_else(|| CmdError::Params(format!("no verse {sura}:{ayah} in the embedded text")))?;
    // A sura's head carries the basmala unnumbered: it is not an ayah, so it is printed above the
    // verse and gets no number, no citation and no index entry. al-Fatiha keeps its basmala as
    // ayah 1 and at-Tawba has none, so neither gets a head; 27:30's basmala stays inside its ayah.
    let head = wordcraft_quran::sura_head(&found);
    let body_text = wordcraft_quran::insert_body_text(&found);
    let mut text = String::new();
    if let Some(head) = head {
        text.push_str(head);
        text.push('\n');
    }
    text.push_str(&body_text);
    // A replacement selection starts at its earlier edge, not at the caret edge.
    let (before, _) = s.sel.ordered();
    let typing_props = s.typing_props();
    // Text insertion is one stage of this command, not an independent edit in the Undo list.
    s.join_next_undo();
    s.run("text.insert", &json!({"text": text, "raw": true, "paragraphs": true}))?;
    let after = s.sel.focus.clone();
    // The whole verse, text and citation, is one run in the verse font: the characters just
    // typed, not the word around them.
    if before.story == after.story {
        s.doc
            .format_range(&before, &after, &|c| {
                c.font = Some(FONT.to_string());
                c.font_cs = Some(FONT.to_string());
            })
            .map_err(|e| CmdError::Params(e.to_string()))?;
    }
    // The verse is set justified like the body of the book. A critical edition justifies its matn,
    // and the commentary around an inserted verse is justified already, so a verse that came in
    // ragged would stand out on the page. Every paragraph the verse occupies takes it: a sura's
    // basmala head is its own paragraph above the verse.
    if before.story == after.story {
        s.sel = Selection { anchor: before.clone(), focus: after.clone() };
        // Keep the formatting stage inside the same author-visible verse insertion.
        s.join_next_undo();
        s.run("para.align", &json!({"value": "justify"}))?;
        s.sel = Selection::caret(after.clone());
    }
    // The ayat index: one entry per verse inserted. The basmala above it is not a verse, so it
    // adds none; al-Fatiha 1 is a verse, so it adds its own. The generated index reads XE marks in
    // note stories too, but the registry's bookmark anchors name body positions only.
    let in_note = matches!(before.story, StoryRef::Part(id) if s.doc.parts.get(&id).is_some_and(|part| {
        matches!(part.kind, wordcraft_doc::PartKind::Footnote | wordcraft_doc::PartKind::Endnote)
    }));
    if before.story == StoryRef::Body || in_note {
        // The XE field is hidden in Word. Restore the typing format from before adding the field,
        // or text typed after the verse inherits the index marker's `hidden` property.
        let mut field_at = after.clone();
        let entry = format!("{} {}", found.sura_name, wordcraft_quran::arabic_digits(found.ayah));
        if before.story == StoryRef::Body {
            // Use real bookmarks rather than the insertion's old byte offset, which would point
            // elsewhere after edits before the verse.
            let mut verse_start = after.clone();
            verse_start.off =
                after.off.checked_sub(body_text.len()).ok_or_else(|| CmdError::Params("could not locate inserted verse text".into()))?;
            let name = next_ayah_bookmark(s);
            let props = CharProps::default();
            field_at =
                s.doc.insert_object(&after, InlineObject::BookmarkEnd { name: name.clone() }, &props).map_err(|e| CmdError::Params(e.to_string()))?;
            if verse_start.story == field_at.story && verse_start.path == field_at.path && verse_start.off <= field_at.off {
                field_at.off += '\u{FFFC}'.len_utf8();
            }
            s.doc
                .insert_object(&verse_start, InlineObject::BookmarkStart { name: name.clone() }, &props)
                .map_err(|e| CmdError::Params(e.to_string()))?;
            s.doc.indexes.add(IndexKind::Ayah, entry.clone(), Anchor::Bookmark { name });
        }
        // The same entry in Word's own model: an XE mark of type آيات whose text is the citation,
        // so the verse is still in the ayat index in a file that has lost our registry. The
        // position may be in a footnote or endnote, which the generated index also reads.
        let instr = format!("XE \"{entry}\" \\f \"{}\"", IndexKind::Ayah.word_type());
        let field = InlineObject::Field { instr, result: String::new(), locked: false, dirty: false, code: false, form: String::new() };
        let caret = s
            .doc
            .insert_object(&field_at, field, &CharProps { hidden: Some(true), ..Default::default() })
            .map_err(|e| CmdError::Params(e.to_string()))?;
        s.sel = Selection::caret(caret.clone());
        if s.pending_at.is_some() {
            s.pending_at = Some(caret);
        }
        s.pending = Some(typing_props);
    }
    sel_result(s)
}
/// A name unused by any bookmark in the body. The prefix also keeps generated verse anchors out
/// of the ordinary named-bookmark picker.
fn next_ayah_bookmark(s: &Session) -> String {
    let used: HashSet<String> = s.doc.bookmarks().into_iter().map(|(name, _)| name).collect();
    let mut n = 1usize;
    loop {
        let name = format!("_AstroAyah{n}");
        if !used.contains(&name) {
            return name;
        }
        n = n.saturating_add(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::{Document, Path, Pos};

    #[test]
    fn verse_index_bookmark_tracks_the_ayah_through_edits_and_docx_round_trip() {
        let mut s = Session::new(Document::new());
        s.run("insert.quranVerse", &json!({"ref": "2:1"})).unwrap();

        let entry = s.doc.indexes.entries().first().expect("the verse adds one index entry");
        assert_eq!(entry.kind, IndexKind::Ayah);
        assert_eq!(entry.text, "البقرة ١");
        let name = match &entry.anchor {
            Anchor::Bookmark { name } => name.clone(),
            other => panic!("the verse anchor should survive edits as a bookmark, got {other:?}"),
        };
        let start = s.doc.bookmarks().into_iter().find(|(bookmark, _)| bookmark == &name).expect("the anchor bookmark exists").1;
        assert_ne!(start.path, Path::top(0), "the unnumbered basmala is outside the verse bookmark");

        // Inserting text before the passage moves its bookmark; the registry still points to it
        // by name rather than retaining the old byte offset.
        s.sel = Selection::caret(Pos::body(0, 0));
        s.run("text.insert", &json!({"text": "مقدمة\n", "raw": true, "paragraphs": true})).unwrap();
        let moved = s.doc.bookmarks().into_iter().find(|(bookmark, _)| bookmark == &name).expect("the anchor bookmark survives the edit").1;
        assert_ne!(moved, start, "bookmark follows the verse after text is inserted before it");
        assert_eq!(s.doc.indexes.entries()[0].anchor, Anchor::Bookmark { name: name.clone() });

        let has_xe = s.doc.para_paths(StoryRef::Body).iter().any(|path| {
            s.doc.para(StoryRef::Body, path).is_some_and(|para| {
                para.objects_with_offsets()
                    .any(|(_, object)| matches!(object, InlineObject::Field { instr, .. } if instr.starts_with("XE \"البقرة ١\" \\f \"آيات\"")))
            })
        });
        assert!(has_xe, "the verse also has a Word-compatible ayat index marker");

        let bytes = wordcraft_docx::write(&s.doc).expect("write DOCX");
        let back = wordcraft_docx::read(&bytes).expect("read DOCX");
        assert_eq!(back.indexes.entries()[0].anchor, Anchor::Bookmark { name: name.clone() });
        assert!(back.bookmarks().iter().any(|(bookmark, _)| bookmark == &name));
    }

    #[test]
    fn hidden_ayah_index_marker_does_not_hide_the_next_paragraph() {
        let mut s = Session::new(Document::new());
        s.run("insert.quranVerse", &json!({"ref": "2:255"})).unwrap();

        let verse = s.doc.para(StoryRef::Body, &Path::top(0)).expect("the verse is in the body");
        let xe_at = verse
            .objects_with_offsets()
            .find_map(|(off, object)| matches!(object, InlineObject::Field { instr, .. } if instr.starts_with("XE ")).then_some(off))
            .expect("the verse retains its Word XE index marker");
        assert_eq!(verse.props_of_char(xe_at).hidden, Some(true), "the XE marker itself stays hidden");
        assert_eq!(s.doc.indexes.entries()[0].kind, IndexKind::Ayah);
        assert_eq!(s.doc.indexes.entries()[0].text, "البقرة ٢٥٥");
        assert_ne!(s.typing_props().hidden, Some(true), "the hidden marker must not set the next typing format");

        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("text.insert", &json!({"text": "نص ظاهر بعد الآية", "raw": true})).unwrap();
        let next = s.doc.para(StoryRef::Body, &Path::top(1)).expect("the following paragraph exists");
        assert_eq!(next.plain_text(), "نص ظاهر بعد الآية");
        assert!(next.runs.iter().all(|run| run.props.hidden != Some(true)), "typed text must not inherit hidden: {:?}", next.runs);

        let bytes = wordcraft_docx::write(&s.doc).expect("write DOCX");
        let back = wordcraft_docx::read(&bytes).expect("read DOCX");
        let saved_verse = back.para(StoryRef::Body, &Path::top(0)).expect("saved verse paragraph");
        let saved_xe_at = saved_verse
            .objects_with_offsets()
            .find_map(|(off, object)| matches!(object, InlineObject::Field { instr, .. } if instr.starts_with("XE ")).then_some(off))
            .expect("the saved document retains the XE marker");
        assert_eq!(saved_verse.props_of_char(saved_xe_at).hidden, Some(true));
        let saved_next = back.para(StoryRef::Body, &Path::top(1)).expect("saved following paragraph");
        assert!(saved_next.runs.iter().all(|run| run.props.hidden != Some(true)), "saved text must stay visible");
    }

    #[test]
    fn verse_replaces_a_multi_paragraph_selection_from_its_earlier_edge() {
        let mut s = Session::new(Document::new());
        s.run("text.insert", &json!({"text": "one\ntwo\nthree", "raw": true, "paragraphs": true})).unwrap();
        s.sel = Selection { anchor: Pos::body(0, 1), focus: Pos::body(2, 3) };

        s.run("insert.quranVerse", &json!({"ref": "1:1"})).unwrap();

        let paragraph = s.doc.para(StoryRef::Body, &Path::top(0)).expect("the replaced passage is in the body");
        let text = paragraph.plain_text();
        assert!(text.starts_with('O'), "replacement text: {text:?}");
        assert!(text.ends_with("ee"), "replacement text: {text:?}");
        let name = match &s.doc.indexes.entries()[0].anchor {
            Anchor::Bookmark { name } => name,
            other => panic!("the inserted verse should have a bookmark anchor, got {other:?}"),
        };
        let bookmark = s.doc.bookmarks().into_iter().find(|(bookmark, _)| bookmark == name).expect("the bookmark is present").1;
        assert_eq!(bookmark, Pos::body(0, 1), "the index begins at the earlier edge of the replaced selection");
    }

    #[test]
    fn verse_command_accepts_arabic_digits_and_rejects_an_out_of_range_ayah() {
        let mut s = Session::new(Document::new());
        s.run("insert.quranVerse", &json!({"ref": "٢:٢٥٥"})).unwrap();
        assert_eq!(s.doc.indexes.entries()[0].text, "البقرة ٢٥٥");

        let mut invalid = Session::new(Document::new());
        assert!(invalid.run("insert.quranVerse", &json!({"ref": "2:287"})).is_err());
        assert!(invalid.doc.indexes.entries().is_empty(), "invalid references leave the document unchanged");
    }

    #[test]
    fn verse_insertion_undo_and_redo_keep_text_marks_bookmarks_and_registry_together() {
        let mut s = Session::new(Document::new());
        s.run("insert.quranVerse", &json!({"ref": "2:255"})).unwrap();

        let original_text = s.doc.plain_text(StoryRef::Body);
        let original_bookmarks = s.doc.bookmarks();
        let original_indexes = s.doc.indexes.entries().to_vec();
        assert!(!original_text.is_empty());
        assert_eq!(original_indexes.len(), 1);
        assert_eq!(s.undo_depth(), 1, "all verse insertion stages belong to one undo step");
        assert!(s.can_undo(), "the user should be able to undo verse insertion");

        s.run("edit.undo", &json!({})).unwrap();
        assert!(s.doc.plain_text(StoryRef::Body).is_empty(), "undo removes the verse text");
        assert!(s.doc.bookmarks().is_empty(), "undo removes the verse's body anchor");
        assert!(s.doc.indexes.entries().is_empty(), "undo removes its ayat-index registry entry");

        s.run("edit.redo", &json!({})).unwrap();
        assert_eq!(s.doc.plain_text(StoryRef::Body), original_text, "redo restores the verse and citation");
        assert_eq!(s.doc.bookmarks(), original_bookmarks, "redo restores the bookmark anchor");
        assert_eq!(s.doc.indexes.entries(), original_indexes, "redo restores the ayat-index entry");
        assert!(
            s.doc.para_paths(StoryRef::Body).iter().any(|path| {
                s.doc.para(StoryRef::Body, path).is_some_and(|para| {
                    para.objects_with_offsets().any(|(_, object)| matches!(object, InlineObject::Field { instr, .. } if instr.starts_with("XE ")))
                })
            }),
            "redo restores the Word-compatible XE marker"
        );
    }

    #[test]
    fn verse_inserted_in_a_footnote_is_included_in_the_ayat_index() {
        let mut s = Session::new(Document::from_text("شرح"));
        let note = s.doc.add_part(wordcraft_doc::PartKind::Footnote, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::new())]);
        s.doc
            .insert_object(
                &Pos::body(0, 0),
                InlineObject::NoteRef { kind: wordcraft_doc::para::NoteKind::Footnote, id: note, custom: String::new() },
                &CharProps::default(),
            )
            .unwrap();
        s.sel = Selection::caret(Pos { story: StoryRef::Part(note), path: Path::top(0), off: 0 });

        s.run("insert.quranVerse", &json!({"ref": "2:255"})).unwrap();
        s.sel = Selection::caret(s.doc.end_of(StoryRef::Body));
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "ayah", "headings": false})).unwrap();

        let entries: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .filter(|para| para.props.style.as_deref() == Some("ListEntry"))
            .map(|para| para.plain_text())
            .collect();
        assert!(entries.iter().any(|entry| entry.starts_with("البقرة ٢٥٥")), "the footnote verse should appear in the generated index: {entries:?}");
    }
}
