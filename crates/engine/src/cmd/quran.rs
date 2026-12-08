//! `insert.quranVerse`: put a verse of the embedded Uthmani text at the caret, with its
//! citation (sura name and ayah number), set in Amiri.

use serde_json::{Value, json};

use super::sel_result;
use crate::{CmdError, CmdResult, CommandSpec, Session, p};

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
        Some(r) => wordcraft_quran::parse_reference(r)
            .ok_or_else(|| CmdError::Params(format!("`ref` must read like 2:255, not `{r}`")))?,
        // One click on the ribbon button names no verse: the opening verse goes in.
        None => match (num("sura"), num("ayah")) {
            (Some(sura), Some(ayah)) => (sura, ayah),
            (None, None) => (1, 1),
            _ => return Err(CmdError::Params("give both `sura` and `ayah`, or `ref`".into())),
        },
    };
    let found = wordcraft_quran::verse(sura, ayah)
        .ok_or_else(|| CmdError::Params(format!("no verse {sura}:{ayah} in the embedded text")))?;
    let text = wordcraft_quran::insert_text(&found);
    let before = s.sel.focus.clone();
    s.run("text.insert", &json!({"text": text, "raw": true}))?;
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
    sel_result(s)
}
