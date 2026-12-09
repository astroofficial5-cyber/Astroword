//! `insert.quranVerse`: put a verse of the embedded Uthmani text at the caret, with its
//! citation (sura name and ayah number), set in Amiri.

use serde_json::{Value, json};
use wordcraft_doc::StoryRef;
use wordcraft_doc::indexes::{Anchor, IndexKind};
use wordcraft_doc::para::InlineObject;
use wordcraft_doc::props::CharProps;

use super::sel_result;
use crate::{CmdError, CmdResult, CommandSpec, Selection, Session, p};

/// The font an inserted verse is set in: the repository's Amiri faces (`assets/fonts`).
pub const FONT: &str = "Amiri";

pub fn specs() -> Vec<CommandSpec> {
    vec![CommandSpec::new("insert.quranVerse", "Insert Verse", "Insert", verse).params(
        r#"{"ref"?: "2:255", "sura"?: 1-114, "ayah"?: 1-286} (a verse from the embedded Uthmani text: its vocalized text, then the sura name and the ayah number, set in Amiri)"#,
    )]
}

/// The size the document's body text is set in: its default character properties, which the
/// stylesheet carries (11 pt when it names none).
fn body_size(doc: &wordcraft_doc::Document) -> f32 {
    doc.styles.default_chr.size.unwrap_or(wordcraft_doc::props::DEFAULT_FONT_SIZE)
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
    let mut text = String::new();
    if let Some(head) = head {
        text.push_str(head);
        text.push('\n');
    }
    text.push_str(&wordcraft_quran::insert_body_text(&found));
    let before = s.sel.focus.clone();
    s.run("text.insert", &json!({"text": text, "raw": true, "paragraphs": true}))?;
    let after = s.sel.focus.clone();
    // The whole verse, text and citation, is one run in the verse font: the characters just
    // typed, not the word around them. It is the book's body text, so it takes the body's size
    // rather than the size of whatever paragraph it landed in (a verse inserted at the end of a
    // heading came out at the heading's size), and it is its own script: a verse quoted inside an
    // English paragraph is one right-to-left run, so its citation's brackets and number sit where
    // an Arabic reader expects them.
    if before.story == after.story {
        let body = body_size(&s.doc);
        s.doc
            .format_range(&before, &after, &|c| {
                c.font = Some(FONT.to_string());
                c.font_cs = Some(FONT.to_string());
                c.size = Some(body);
                c.size_cs = Some(body);
                c.rtl = Some(true);
            })
            .map_err(|e| CmdError::Params(e.to_string()))?;
    }
    // The verse is set justified like the body of the book. A critical edition justifies its matn,
    // and the commentary around an inserted verse is justified already, so a verse that came in
    // ragged would stand out on the page. Every paragraph the verse occupies takes it: a sura's
    // basmala head is its own paragraph above the verse.
    if before.story == after.story {
        s.sel = Selection { anchor: before.clone(), focus: after.clone() };
        s.run("para.align", &json!({"value": "justify"}))?;
        s.sel = Selection::caret(after.clone());
    }
    // The ayat index: one entry per verse inserted. The basmala above it is not a verse, so it
    // adds none; al-Fatiha 1 is a verse, so it adds its own.
    if before.story == StoryRef::Body {
        let anchor = Anchor::Position { path: before.path.0.iter().map(|&i| i as usize).collect(), offset: before.off };
        let entry = format!("{} {}", found.sura_name, wordcraft_quran::arabic_digits(found.ayah));
        s.doc.indexes.add(IndexKind::Ayah, entry.clone(), anchor);
        // The same entry in Word's own model: an XE mark of type آيات whose text is the citation,
        // so the verse is still in the ayat index in a file that has lost our registry.
        let instr = format!("XE \"{entry}\" \\f \"{}\"", IndexKind::Ayah.word_type());
        let field = InlineObject::Field { instr, result: String::new(), locked: false, dirty: false, code: false, form: String::new() };
        s.doc.insert_object(&after, field, &CharProps { hidden: Some(true), ..Default::default() }).map_err(|e| CmdError::Params(e.to_string()))?;
    }
    sel_result(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wordcraft_doc::Document;
    use wordcraft_doc::props::ParaProps;

    /// A verse is the book's body text: it takes the body's size, not the size of the paragraph it
    /// landed in (a verse typed at the end of a heading kept the heading's size), and it is its own
    /// right-to-left run, so its citation reads in the right order inside a left-to-right paragraph.
    #[test]
    fn a_verse_takes_the_body_size_and_its_own_direction() {
        let mut s = Session::new(Document::from_text("A heading about the verse"));
        let at = wordcraft_doc::Pos::body(0, 0);
        s.doc.format_paragraphs(&at, &at, &|p: &mut ParaProps| p.style = Some("Heading 1".into())).unwrap();
        s.run("caret.docEnd", &json!({})).unwrap();
        s.run("insert.quranVerse", &json!({"ref": "2:255"})).unwrap();
        let path = s.doc.para_paths(StoryRef::Body).first().cloned().expect("the paragraph the verse went into");
        let p = s.doc.para(StoryRef::Body, &path).expect("that paragraph");
        let text = p.plain_text();
        let at = text.find("البقرة").expect("the citation names the sura");
        let props = p.props_at(at);
        let body = body_size(&s.doc);
        assert_eq!(props.size, Some(body), "the verse is the body's size, not the heading's: {props:?}");
        assert_eq!(props.size_cs, Some(body), "its complex-script size too: {props:?}");
        assert_eq!(props.rtl, Some(true), "the verse is a right-to-left run of its own: {props:?}");
        assert_eq!(props.font.as_deref(), Some(FONT), "and it is set in Amiri: {props:?}");
    }
}
