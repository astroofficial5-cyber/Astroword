//! `insert.hadith`: insert author-supplied hadith text and a source locator as a footnote.
//!
//! This command deliberately has no bundled text corpus: the author supplies both the matn and
//! the locator from the edition they have checked.

use serde_json::{Value, json};

use super::sel_result;
use crate::{CmdError, CmdResult, CommandSpec, Session, p};

const MAX_MATN_CHARS: usize = 16_384;
const MAX_COLLECTION_CHARS: usize = 128;
const MAX_REFERENCE_CHARS: usize = 512;
const MAX_INDEX_ENTRY_CHARS: usize = 200;

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("insert.hadith", "Insert Hadith", "Insert › Text", insert).params(
        r#"{"text": string (author-supplied matn, up to 16384 characters), "collection": string (bukhari|muslim aliases or an author-supplied collection/edition name, one line up to 128 characters), "reference": string (a locator from the edition, up to 512 characters), "indexEntry"?: string (optional custom Hadith index entry; defaults to the source locator, up to 200 characters, without control characters or double quotes)} (inserts the supplied text and a footnote; no text is fetched or authenticated)"#,
    )]
}

fn insert(s: &mut Session, v: &Value) -> CmdResult {
    let text = p::req_str(v, "text")?;
    if text.trim().is_empty() {
        return Err(CmdError::Params("`text` must contain the author-supplied hadith text".into()));
    }
    if text.chars().count() > MAX_MATN_CHARS {
        return Err(CmdError::Params(format!("`text` must be at most {MAX_MATN_CHARS} characters")));
    }
    if text.chars().any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t')) {
        return Err(CmdError::Params("`text` contains a control character that cannot be inserted".into()));
    }

    let collection = p::req_str(v, "collection")?.trim();
    if collection.is_empty() {
        return Err(CmdError::Params("Enter the collection or edition name.".into()));
    }
    if collection.chars().count() > MAX_COLLECTION_CHARS || collection.chars().any(char::is_control) {
        return Err(CmdError::Params(format!("Collection or edition must be a single line of at most {MAX_COLLECTION_CHARS} characters.")));
    }
    let collection = match collection {
        "bukhari" | "Sahih al-Bukhari" | "صحيح البخاري" => "صحيح البخاري",
        "muslim" | "Sahih Muslim" | "صحيح مسلم" => "صحيح مسلم",
        other => other,
    };
    let reference = p::req_str(v, "reference")?.trim();
    if reference.is_empty() {
        return Err(CmdError::Params("`reference` must identify the location in the chosen edition".into()));
    }
    if reference.chars().count() > MAX_REFERENCE_CHARS {
        return Err(CmdError::Params(format!("`reference` must be at most {MAX_REFERENCE_CHARS} characters")));
    }
    if reference.chars().any(char::is_control) {
        return Err(CmdError::Params("`reference` must be a single line without control characters".into()));
    }
    let index_entry = match v.get("indexEntry") {
        None | Some(Value::Null) => None,
        Some(Value::String(entry)) => {
            if entry.chars().any(|c| c.is_control() || c == '"') {
                return Err(CmdError::Params("`indexEntry` must be a single-line term without control characters or double quotes".into()));
            }
            let entry = entry.trim();
            if entry.chars().count() > MAX_INDEX_ENTRY_CHARS {
                return Err(CmdError::Params(format!("`indexEntry` must be at most {MAX_INDEX_ENTRY_CHARS} characters")));
            }
            (!entry.is_empty()).then(|| entry.to_string())
        }
        Some(_) => return Err(CmdError::Params("`indexEntry` must be a string".into())),
    };

    let citation = format!("{collection}، {reference}");
    let index_entry = index_entry.unwrap_or_else(|| citation.clone());
    // Pasting keeps the supplied matn intact and its paragraphs, without typing autoformat.
    crate::cmd::paste_text(s, text)?;
    super::index::mark_entry(s, &json!({"entry": index_entry, "kind": "hadith"}))?;
    crate::cmd::references::insert_footnote(s, &citation)?;
    sel_result(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::para::{InlineObject, NoteKind};
    use wordcraft_doc::{Document, Path, StoryRef};

    #[test]
    fn supplied_matn_gets_the_collection_locator_and_undoes_as_one_action() {
        let matn = "قال رسول الله ﷺ: إنما الأعمال بالنيات";
        for (collection, source) in [("bukhari", "صحيح البخاري"), ("muslim", "صحيح مسلم")] {
            let mut s = Session::new(Document::new());
            s.run("insert.hadith", &json!({"text": matn, "collection": collection, "reference": "كتاب بدء الوحي، حديث رقم ١"})).unwrap();

            let body = s.doc.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");
            assert!(body.text.starts_with(matn), "inserted text must remain exactly as supplied: {:?}", body.text);
            let note_id = body
                .object_offsets()
                .into_iter()
                .find_map(|off| match body.object_at(off) {
                    Some(InlineObject::NoteRef { kind: NoteKind::Footnote, id, .. }) => Some(*id),
                    _ => None,
                })
                .expect("the inserted text has a footnote reference");
            assert_eq!(
                s.doc.plain_text(StoryRef::Part(note_id)),
                format!(" {source}، كتاب بدء الوحي، حديث رقم ١"),
                "the source and author-supplied locator appear in the note"
            );

            s.run("edit.undo", &json!({})).unwrap();
            assert!(s.doc.plain_text(StoryRef::Body).is_empty(), "undo removes the matn and footnote together");
            assert!(s.doc.parts.is_empty(), "undo removes the footnote part too");
        }
    }

    #[test]
    fn author_supplied_collection_name_is_kept_in_the_note_and_default_index_entry() {
        let mut s = Session::new(Document::new());
        s.run("insert.hadith", &json!({"text": "متن من تأليف المستخدم", "collection": "  مسند أحمد  ", "reference": "كتاب المسند، حديث ١"})).unwrap();

        let body = s.doc.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");
        let citation = "مسند أحمد، كتاب المسند، حديث ١";
        assert!(body.text.starts_with("متن من تأليف المستخدم"));
        assert!(
            body.objects
                .iter()
                .any(|object| matches!(object, InlineObject::Field { instr, .. } if instr == &format!(r#"XE "{citation}" \f "أحاديث""#))),
            "the default Hadith index entry includes the custom collection and locator"
        );
        let note_id = body
            .object_offsets()
            .into_iter()
            .find_map(|offset| match body.object_at(offset) {
                Some(InlineObject::NoteRef { kind: NoteKind::Footnote, id, .. }) => Some(*id),
                _ => None,
            })
            .expect("the insertion creates a footnote reference");
        assert_eq!(s.doc.plain_text(StoryRef::Part(note_id)), format!(" {citation}"));
    }

    #[test]
    fn invalid_hadith_inputs_do_not_change_the_document() {
        let too_long_collection = "م".repeat(MAX_COLLECTION_CHARS + 1);
        for params in [
            json!({"text": "  ", "collection": "bukhari", "reference": "كتاب بدء الوحي ١"}),
            json!({"text": "matn", "collection": "bukhari", "reference": "  "}),
            json!({"text": "matn", "collection": "  ", "reference": "١"}),
            json!({"text": "matn", "collection": "مجموعة\nحديث", "reference": "١"}),
            json!({"text": "matn", "collection": too_long_collection, "reference": "١"}),
            json!({"text": "matn", "collection": "muslim", "reference": "كتاب\nباب"}),
            json!({"text": "matn", "collection": "bukhari", "reference": "كتاب العلم ١", "indexEntry": "باب\nالإيمان"}),
            json!({"text": "matn", "collection": "bukhari", "reference": "كتاب العلم ١", "indexEntry": "\""}),
        ] {
            let mut s = Session::new(Document::from_text("بداية"));
            assert!(s.run("insert.hadith", &params).is_err(), "bad input should be refused: {params}");
            assert_eq!(s.doc.plain_text(StoryRef::Body), "بداية", "a rejected insert leaves body text unchanged");
            assert!(s.doc.parts.is_empty(), "a rejected insert creates no note");
        }
    }

    #[test]
    fn authored_index_entry_and_footnote_undo_with_the_matn_as_one_action() {
        let matn = "قال رسول الله ﷺ: إنما الأعمال بالنيات";
        let entry = "كتاب الإيمان";
        let mut s = Session::new(Document::new());
        s.run("insert.hadith", &json!({"text": matn, "collection": "muslim", "reference": "كتاب الإيمان، حديث ١", "indexEntry": entry})).unwrap();

        let body = s.doc.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");
        assert!(body.text.starts_with(matn), "the author-supplied text is preserved");
        let xe: Vec<&str> = body
            .objects
            .iter()
            .filter_map(|object| match object {
                InlineObject::Field { instr, .. } if instr.starts_with("XE ") => Some(instr.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(xe, [r#"XE "كتاب الإيمان" \f "أحاديث""#]);
        let note_id = body
            .object_offsets()
            .into_iter()
            .find_map(|off| match body.object_at(off) {
                Some(InlineObject::NoteRef { kind: NoteKind::Footnote, id, .. }) => Some(*id),
                _ => None,
            })
            .expect("the insertion creates a footnote reference");
        assert_eq!(s.doc.plain_text(StoryRef::Part(note_id)), " صحيح مسلم، كتاب الإيمان، حديث ١");

        s.run("edit.undo", &json!({})).unwrap();
        assert!(s.doc.plain_text(StoryRef::Body).is_empty(), "undo removes text and the XE mark");
        assert!(s.doc.parts.is_empty(), "undo removes the footnote too");
    }

    #[test]
    fn blank_index_entry_defaults_to_the_source_and_generates_a_hadith_index() {
        let mut s = Session::new(Document::new());
        s.run(
            "insert.hadith",
            &json!({"text": "متن من تأليف المستخدم", "collection": "bukhari", "reference": "كتاب العلم، حديث ١", "indexEntry": "   "}),
        )
        .unwrap();

        let body = s.doc.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");
        assert!(body.text.starts_with("متن من تأليف المستخدم"));
        let citation = "صحيح البخاري، كتاب العلم، حديث ١";
        assert!(
            body.objects
                .iter()
                .any(|object| matches!(object, InlineObject::Field { instr, .. } if instr == &format!(r#"XE "{citation}" \f "أحاديث""#))),
            "a blank custom entry defaults to an XE mark for the source locator"
        );
        assert!(
            body.object_offsets().into_iter().any(|off| matches!(body.object_at(off), Some(InlineObject::NoteRef { kind: NoteKind::Footnote, .. }))),
            "the insertion still creates a reference footnote"
        );

        s.sel = crate::Selection::caret(s.doc.end_of(StoryRef::Body));
        s.run("text.newParagraph", &json!({})).unwrap();
        s.run("references.index", &json!({"kind": "hadith", "headings": false})).unwrap();
        let entries: Vec<String> = s
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .filter(|para| para.props.style.as_deref() == Some("ListEntry"))
            .map(|para| para.plain_text())
            .collect();
        assert!(entries.iter().any(|entry| entry.starts_with(citation)), "generated Hadith index: {entries:?}");
    }
}
