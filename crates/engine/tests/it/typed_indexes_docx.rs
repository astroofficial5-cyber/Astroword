//! Typed ayah, hadith, person and topic markers remain distinct across a DOCX round trip.

use std::collections::BTreeMap;

use serde_json::json;
use wordcraft_doc::indexes::{Anchor, IndexKind};
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::{Document, Pos, StoryRef};
use wordcraft_engine::{Selection, Session, io};

#[test]
fn actual_ayah_hadith_person_and_topic_marks_build_separate_indexes_after_docx_reopen() {
    // The hadith text and locator are synthetic and are not attributed to a real source.
    const HADITH_TEXT: &str = "نص اختبار اصطناعي؛ ليس حديثًا ولا يُنسب إلى مصدر.";
    const HADITH_LOCATOR: &str = "مرجع اختبار اصطناعي، رقم ١";
    const PERSON: &str = "شخصية اختبارية";
    const TOPIC: &str = "موضوع اختباري";

    let mut session = Session::new(Document::new());
    session.run("insert.quranVerse", &json!({"ref": "2:255"})).expect("insert ayah");
    session.run("text.newParagraph", &json!({})).expect("start hadith paragraph");
    session
        .run("insert.hadith", &json!({"text": HADITH_TEXT, "collection": "bukhari", "reference": HADITH_LOCATOR}))
        .expect("insert synthetic hadith and source note");

    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("text.newParagraph", &json!({})).expect("start person and topic paragraph");
    session.run("text.insert", &json!({"text": format!("ذكر {PERSON} في {TOPIC}.")})).expect("insert synthetic labels");
    for (entry, kind) in [(PERSON, "alam"), (TOPIC, "topic")] {
        session.run("references.markEntry", &json!({"entry": entry, "text": entry, "all": true, "kind": kind})).expect("mark person or topic");
    }

    // Use the engine's normal DOCX save/open dispatch, before creating any generated indexes.
    let bytes = io::save_bytes("typed-index-round-trip.docx", &session.doc).expect("save DOCX");
    let reopened = io::open_bytes("typed-index-round-trip.docx", &bytes).expect("reopen DOCX");

    let expected_hadith = format!("صحيح البخاري، {HADITH_LOCATOR}");
    let expected_marks = [
        (IndexKind::Ayah, "البقرة ٢٥٥".to_string()),
        (IndexKind::Hadith, expected_hadith.clone()),
        (IndexKind::Alam, PERSON.to_string()),
        (IndexKind::Topic, TOPIC.to_string()),
    ];
    let actual_marks: Vec<String> = reopened
        .body
        .iter()
        .filter_map(|block| block.as_para())
        .flat_map(|paragraph| paragraph.objects.iter())
        .filter_map(|object| match object {
            InlineObject::Field { instr, .. } if instr.starts_with("XE ") => Some(instr.clone()),
            _ => None,
        })
        .collect();
    let mut expected_instructions: Vec<String> =
        expected_marks.iter().map(|(kind, entry)| format!(r#"XE "{entry}" \f "{}""#, kind.word_type())).collect();
    let mut actual_instructions = actual_marks;
    expected_instructions.sort();
    actual_instructions.sort();
    assert_eq!(actual_instructions, expected_instructions, "all four typed XE marks survive DOCX");

    // The Quran command also owns a stable body anchor in the private registry. The other three
    // marks are Word-compatible XE fields and do not need that registry to build their indexes.
    let ayah = reopened.indexes.of_kind(IndexKind::Ayah).next().expect("saved ayah registry entry");
    assert_eq!(ayah.text, "البقرة ٢٥٥");
    let Anchor::Bookmark { name } = &ayah.anchor else { panic!("ayah anchor should be a bookmark: {:?}", ayah.anchor) };
    assert!(reopened.bookmarks().iter().any(|(bookmark, _)| bookmark == name), "saved ayah bookmark exists");

    let mut reopened = Session::new(reopened);
    for kind in IndexKind::ALL {
        reopened.sel = Selection::caret(reopened.doc.end_of(StoryRef::Body));
        reopened.run("text.newParagraph", &json!({})).expect("make room for typed index");
        reopened.run("references.index", &json!({"kind": kind.as_str(), "headings": false})).expect("build typed index after reopening");
    }

    let actual_indexes = typed_index_entries(&reopened.doc);
    assert_eq!(actual_indexes.len(), IndexKind::ALL.len(), "one generated index per kind: {actual_indexes:?}");
    for (kind, expected_entry) in expected_marks {
        let entries = actual_indexes.get(&kind).unwrap_or_else(|| panic!("missing {kind:?} index: {actual_indexes:?}"));
        assert_eq!(entries.len(), 1, "{kind:?} index must not contain another kind: {entries:?}");
        assert!(entries[0].starts_with(&expected_entry), "{kind:?} index should contain {expected_entry:?}: {entries:?}");
    }

    // Simulate Word dropping our private XML store while retaining the bookmarks and XE fields.
    // The registry itself is not reconstructed, but each typed index remains generatable.
    let mut without_registry = session.doc.clone();
    without_registry.indexes = Default::default();
    let bytes = io::save_bytes("typed-index-without-registry.docx", &without_registry).expect("save without registry");
    let reopened = io::open_bytes("typed-index-without-registry.docx", &bytes).expect("reopen without registry");
    assert!(reopened.indexes.is_empty(), "a missing part cannot restore registry ids and anchors");

    let mut reopened = Session::new(reopened);
    for kind in IndexKind::ALL {
        reopened.sel = Selection::caret(reopened.doc.end_of(StoryRef::Body));
        reopened.run("text.newParagraph", &json!({})).expect("make room for typed index");
        reopened.run("references.index", &json!({"kind": kind.as_str(), "headings": false})).expect("build index from surviving XE fields");
    }
    let rebuilt_indexes = typed_index_entries(&reopened.doc);
    assert_eq!(rebuilt_indexes.len(), IndexKind::ALL.len(), "the Word-style indexes still rebuild: {rebuilt_indexes:?}");
    for (kind, entry) in [
        (IndexKind::Ayah, "البقرة ٢٥٥".to_string()),
        (IndexKind::Hadith, expected_hadith),
        (IndexKind::Alam, PERSON.to_string()),
        (IndexKind::Topic, TOPIC.to_string()),
    ] {
        let entries = rebuilt_indexes.get(&kind).unwrap_or_else(|| panic!("missing {kind:?} index: {rebuilt_indexes:?}"));
        assert_eq!(entries.len(), 1, "{kind:?} index must remain isolated: {entries:?}");
        assert!(entries[0].starts_with(&entry), "{kind:?} index should contain {entry:?}: {entries:?}");
    }
}

#[test]
fn update_index_refreshes_ayah_page_and_docx_reopen_keeps_four_typed_indexes() {
    const HADITH: &str = "حديث اختبار اصطناعي";
    const PERSON: &str = "عالم اختباري";
    const TOPIC: &str = "موضوع اختباري";

    let mut session = Session::new(Document::from_text("مقدمة قصيرة"));
    // Keep the fixture small while placing the text on page 2; the inserted break below then
    // moves the ayah's starting page by one without relying on a long filler corpus.
    session.sel = Selection::caret(Pos::body(0, 0));
    session.run("text.pageBreak", &json!({})).expect("put the introduction on page 2");
    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("text.newParagraph", &json!({})).expect("start the ayah paragraph");
    session.run("insert.quranVerse", &json!({"ref": "2:282"})).expect("insert the ayah");

    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("text.newParagraph", &json!({})).expect("start typed index marks");
    session.run("text.insert", &json!({"text": format!("{HADITH}؛ {PERSON}؛ {TOPIC}.")})).expect("insert synthetic labels");
    for (entry, kind) in [(HADITH, "hadith"), (PERSON, "alam"), (TOPIC, "topic")] {
        session
            .run("references.markEntry", &json!({"entry": entry, "text": entry, "all": true, "kind": kind}))
            .expect("mark a synthetic typed entry");
    }

    for kind in IndexKind::ALL {
        session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
        session.run("text.newParagraph", &json!({})).expect("make room for typed index");
        session.run("references.index", &json!({"kind": kind.as_str(), "headings": false})).expect("build typed index");
    }
    let entries_before = typed_index_entries(&session.doc);
    let ayah_page_before = entries_before[&IndexKind::Ayah][0].rsplit_once('\t').expect("ayah entry includes a page number").1.to_string();

    let verse_paragraph = session
        .doc
        .body
        .iter()
        .position(|block| block.as_para().is_some_and(|paragraph| paragraph.plain_text().contains("البقرة: ٢٨٢")))
        .expect("the inserted ayah paragraph exists");
    session.sel = Selection::caret(Pos::body(verse_paragraph, 0));
    session.run("text.pageBreak", &json!({})).expect("change page flow before the ayah");
    let update = session.run("references.updateIndex", &json!({})).expect("refresh all generated indexes");
    assert_eq!(update["settled"], true, "index page numbers settle: {update}");

    let entries_after = typed_index_entries(&session.doc);
    let ayah_page_after = entries_after[&IndexKind::Ayah][0].rsplit_once('\t').expect("updated ayah entry includes a page number").1.to_string();
    assert_ne!(ayah_page_after, ayah_page_before, "the ayah index page changes with the page flow");
    assert_one_of_each(field_kinds(&session.doc, "INDEX "), "generated indexes");
    for kind in IndexKind::ALL {
        assert_eq!(entries_after[&kind].len(), 1, "{kind:?} index has no missing or duplicate entry: {entries_after:?}");
    }

    let bytes = io::save_bytes("index-page-refresh.docx", &session.doc).expect("save the updated indexes as DOCX");
    let reopened = io::open_bytes("index-page-refresh.docx", &bytes).expect("reopen the saved DOCX");
    assert_one_of_each(field_kinds(&reopened, "XE "), "saved typed XE marks");
    assert_one_of_each(field_kinds(&reopened, "INDEX "), "saved generated indexes");

    let mut reopened = Session::new(reopened);
    reopened.run("references.updateIndex", &json!({})).expect("update indexes after DOCX reopen");
    let entries_reopened = typed_index_entries(&reopened.doc);
    assert_one_of_each(field_kinds(&reopened.doc, "XE "), "reopened typed XE marks");
    assert_one_of_each(field_kinds(&reopened.doc, "INDEX "), "reopened generated indexes");
    for kind in IndexKind::ALL {
        assert_eq!(entries_reopened[&kind].len(), 1, "{kind:?} index survives without loss or duplication: {entries_reopened:?}");
    }
    let ayah_page_reopened = entries_reopened[&IndexKind::Ayah][0].rsplit_once('\t').expect("reopened ayah entry includes a page number").1;
    assert_eq!(ayah_page_reopened, ayah_page_after, "the refreshed ayah page is preserved across DOCX reopen");
}

fn field_kinds(document: &Document, prefix: &str) -> Vec<IndexKind> {
    document
        .body
        .iter()
        .filter_map(|block| block.as_para())
        .flat_map(|paragraph| paragraph.objects.iter())
        .filter_map(|object| match object {
            InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if instr.starts_with(prefix) => Some(instr.as_str()),
            _ => None,
        })
        .filter_map(|instruction| IndexKind::ALL.into_iter().find(|kind| instruction.contains(&format!(r#"\f "{}""#, kind.word_type()))))
        .collect()
}

fn assert_one_of_each(kinds: Vec<IndexKind>, label: &str) {
    let mut counts: BTreeMap<IndexKind, usize> = IndexKind::ALL.into_iter().map(|kind| (kind, 0)).collect();
    for kind in kinds {
        *counts.entry(kind).or_default() += 1;
    }
    assert!(counts.values().all(|count| *count == 1), "{label} must contain each index kind exactly once: {counts:?}");
}

fn typed_index_entries(document: &Document) -> BTreeMap<IndexKind, Vec<String>> {
    document
        .body
        .iter()
        .enumerate()
        .filter_map(|(index, block)| {
            let instruction = block.as_para()?.objects.iter().find_map(|object| match object {
                InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } if instr.starts_with("INDEX") => Some(instr.as_str()),
                _ => None,
            })?;
            let kind = IndexKind::ALL.into_iter().find(|kind| instruction.contains(&format!(r#"\f "{}""#, kind.word_type())))?;
            let entries = document
                .body
                .iter()
                .skip(index + 1)
                .map_while(|block| block.as_para().filter(|paragraph| paragraph.props.style.as_deref() == Some("ListEntry")))
                .map(|paragraph| paragraph.plain_text())
                .collect();
            Some((kind, entries))
        })
        .collect()
}
