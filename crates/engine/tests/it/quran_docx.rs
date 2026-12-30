//! Editor-to-DOCX round trips for Quran verse index marks placed in notes.

use serde_json::json;
use wordcraft_doc::indexes::IndexKind;
use wordcraft_doc::para::{InlineObject, NoteKind, Paragraph};
use wordcraft_doc::{Document, PartKind, Path, Pos, StoryRef, para_block};
use wordcraft_engine::{Selection, Session, io};

#[test]
fn verse_index_marks_in_footnotes_and_endnotes_survive_docx_round_trip() {
    const XE_INSTRUCTION: &str = r#"XE "البقرة ٢٥٥" \f "آيات""#;

    for (part_kind, note_kind) in [(PartKind::Footnote, NoteKind::Footnote), (PartKind::Endnote, NoteKind::Endnote)] {
        let mut session = Session::new(Document::from_text("شرح"));
        let note_id = session.doc.add_part(part_kind, vec![para_block(Paragraph::new())]);
        session
            .doc
            .insert_object(&Pos::body(0, 0), InlineObject::NoteRef { kind: note_kind, id: note_id, custom: String::new() }, &Default::default())
            .expect("insert note reference");
        session.sel = Selection::caret(Pos { story: StoryRef::Part(note_id), path: Path::top(0), off: 0 });
        session.run("insert.quranVerse", &json!({"ref": "2:255"})).expect("insert verse in note");

        assert!(session.doc.indexes.entries().is_empty(), "note verses do not create body-only registry anchors");
        assert!(fields_in_story(&session.doc, StoryRef::Body).is_empty(), "the body receives no XE marker");
        assert_eq!(fields_in_story(&session.doc, StoryRef::Part(note_id)), [XE_INSTRUCTION]);

        let bytes = io::save_bytes("ayah-in-note.docx", &session.doc).expect("save DOCX");
        let reopened = io::open_bytes("ayah-in-note.docx", &bytes).expect("reopen DOCX");
        let reopened_note_id = reopened
            .para(StoryRef::Body, &Path::top(0))
            .expect("body paragraph")
            .object_offsets()
            .into_iter()
            .find_map(|offset| match reopened.para(StoryRef::Body, &Path::top(0))?.object_at(offset) {
                Some(InlineObject::NoteRef { kind, id, .. }) if *kind == note_kind => Some(*id),
                _ => None,
            })
            .expect("the body keeps its note reference");
        assert_eq!(fields_in_story(&reopened, StoryRef::Body), Vec::<String>::new(), "the body still has no XE marker");
        assert_eq!(fields_in_story(&reopened, StoryRef::Part(reopened_note_id)), [XE_INSTRUCTION], "the note keeps its XE instruction");

        // Verify the reopened marker remains usable by Astroword's index builder, not merely present
        // in the serialized note stream.
        let mut reopened_session = Session::new(reopened);
        reopened_session.sel = Selection::caret(reopened_session.doc.end_of(StoryRef::Body));
        reopened_session.run("text.newParagraph", &json!({})).expect("make room for generated index");
        reopened_session.run("references.index", &json!({"kind": "ayah", "headings": false})).expect("build ayat index");
        let entries: Vec<String> = reopened_session
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .filter(|paragraph| paragraph.props.style.as_deref() == Some("ListEntry"))
            .map(|paragraph| paragraph.plain_text())
            .collect();
        assert!(entries.iter().any(|entry| entry.starts_with("البقرة ٢٥٥")), "the note's XE appears in the ayat index: {entries:?}");
        assert!(reopened_session.doc.indexes.entries().iter().all(|entry| entry.kind != IndexKind::Ayah), "note marks do not become body anchors");
    }
}

#[test]
fn inserted_ayah_text_citation_and_amiri_font_survive_docx_reopen_and_pdf_export() {
    const BODY_TEXT: &str = "متن الكتاب العادي";

    let ayah_text = include_str!("../../../../assets/quran/quran-uthmani.txt")
        .lines()
        .find_map(|line| {
            let mut fields = line.splitn(3, '|');
            if fields.next()? != "2" || fields.next()? != "255" {
                return None;
            }
            fields.next()
        })
        .expect("the embedded Uthmani asset contains 2:255");
    let expected = format!("{ayah_text} ﴿البقرة: ٢٥٥﴾");

    let mut session = Session::new(Document::from_text(BODY_TEXT));
    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("text.newParagraph", &json!({})).expect("start ayah paragraph");
    session.run("insert.quranVerse", &json!({"ref": "2:255"})).expect("insert the embedded ayah");

    let assert_ayah_and_font = |document: &Document| {
        let body = document.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");
        assert_eq!(body.plain_text(), BODY_TEXT);
        assert_ne!(body.props_of_char(0).font.as_deref(), Some("Amiri"), "book body keeps its own font");

        let ayah = document.para(StoryRef::Body, &Path::top(1)).expect("inserted ayah paragraph");
        assert_eq!(ayah.plain_text(), expected, "vocalized source text and sura/ayah citation remain exact");
        let visible_start = ayah.text.find(ayah_text).expect("bookmark objects precede the actual ayah text");
        assert_eq!(&ayah.text[visible_start..visible_start + expected.len()], expected);
        for (offset, _) in expected.char_indices() {
            let props = ayah.props_of_char(visible_start + offset);
            assert_eq!(props.font.as_deref(), Some("Amiri"), "ayah and citation use Amiri at byte {offset}");
            assert_eq!(props.font_cs.as_deref(), Some("Amiri"), "complex-script font stays Amiri at byte {offset}");
        }
    };

    assert_ayah_and_font(&session.doc);
    let docx = io::save_bytes("ayah-round-trip.docx", &session.doc).expect("save inserted ayah as DOCX");
    let reopened = io::open_bytes("ayah-round-trip.docx", &docx).expect("reopen saved DOCX");
    assert_ayah_and_font(&reopened);

    let pdf = io::save_bytes("ayah-round-trip.pdf", &reopened).expect("export the reopened DOCX to PDF");
    assert!(pdf.starts_with(b"%PDF-"), "the reopened document produces a PDF");
}

fn fields_in_story(document: &Document, story: StoryRef) -> Vec<String> {
    document
        .para_paths(story)
        .into_iter()
        .filter_map(|path| document.para(story, &path))
        .flat_map(|paragraph| {
            paragraph.objects_with_offsets().filter_map(|(_, object)| match object {
                InlineObject::Field { instr, .. } if instr.starts_with("XE ") => Some(instr.clone()),
                _ => None,
            })
        })
        .collect()
}
