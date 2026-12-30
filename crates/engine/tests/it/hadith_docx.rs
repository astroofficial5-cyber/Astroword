//! Synthetic editor-to-DOCX round trip for Hadith-style index marks and footnotes.

use serde_json::json;
use wordcraft_doc::para::{InlineObject, NoteKind, OBJ};
use wordcraft_doc::{Path, StoryRef};
use wordcraft_engine::{Session, io};

#[test]
fn synthetic_text_note_source_and_hadith_xe_survive_docx_round_trip() {
    // These fixture strings are deliberately synthetic: the body is not a hadith, and the note
    // text is not a citation or a claimed source.
    const MATN: &str = "نص اختبار اصطناعي فقط؛ ليس حديثًا ولا يُنسب إلى مصدر.";
    const NOTE_SOURCE: &str = "مصدر حاشية اصطناعي للاختبار فقط؛ لا يشير إلى مرجع حقيقي.";
    const INDEX_ENTRY: &str = "مدخل اختبار اصطناعي";
    const XE_INSTRUCTION: &str = r#"XE "مدخل اختبار اصطناعي" \f "أحاديث""#;

    let mut session = Session::new(wordcraft_doc::Document::new());
    session.run("text.insert", &json!({"text": MATN})).expect("insert synthetic test text");
    session.run("references.markEntry", &json!({"entry": INDEX_ENTRY, "kind": "hadith"})).expect("insert Hadith XE marker");
    session.run("references.footnote", &json!({"text": NOTE_SOURCE})).expect("insert synthetic source note");

    let bytes = io::save_bytes("synthetic-hadith.docx", &session.doc).expect("save DOCX");
    let reopened = io::open_bytes("synthetic-hadith.docx", &bytes).expect("reopen DOCX");
    let body = reopened.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");

    let body_text: String = body.text.chars().filter(|character| *character != OBJ).collect();
    assert_eq!(body_text, MATN, "the synthetic body text survives unchanged");

    let xe: Vec<&str> = body
        .objects
        .iter()
        .filter_map(|object| match object {
            InlineObject::Field { instr, .. } if instr.starts_with("XE ") => Some(instr.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(xe, [XE_INSTRUCTION], "the Hadith XE instruction survives");

    let note_id = body
        .object_offsets()
        .into_iter()
        .find_map(|offset| match body.object_at(offset) {
            Some(InlineObject::NoteRef { kind: NoteKind::Footnote, id, .. }) => Some(*id),
            _ => None,
        })
        .expect("the body keeps a footnote reference");
    assert_eq!(reopened.plain_text(StoryRef::Part(note_id)), format!(" {NOTE_SOURCE}"), "the synthetic source text remains in the footnote");
}
