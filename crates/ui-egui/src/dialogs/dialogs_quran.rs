//! Insert Verse (Insert › Quranic text): the sura and the ayah, or a reference written as `2:255`.
//! The verse goes in from the embedded Uthmani text (`insert.quranVerse`), so a script gets the same
//! result without the dialog.

use craft::ui::contract::{Bind, Entry, Show as _, ShowContainer as _};
use craft::ui::dialog::DialogId;
use craft::ui::form::Field;
use craft::ui::layout_components::Stack;
use craft::ui::patterns::form_dialogs::FormCx;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::text::{NumberField, TextField};
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::WordApp;
use crate::dialogs::host::{Asks, WordForm, open_form};

/// Longest reference the field takes: "114:6" and a little room.
const REFERENCE_LIMIT: usize = 8;

/// The dialog's fields: a sura and an ayah, or a reference that names both.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct VerseForm {
    /// The sura, 1-114.
    pub sura: u32,
    /// The ayah within it, 1 to that sura's count.
    pub ayah: u32,
    /// A reference written out, e.g. `2:255`; when it is set it decides the verse.
    pub reference: String,
}

impl Default for VerseForm {
    fn default() -> Self {
        VerseForm { sura: 1, ayah: 1, reference: String::new() }
    }
}

impl VerseForm {
    /// The ayat the chosen sura has.
    fn ayat(&self) -> u16 {
        let sura = self.sura.clamp(1, u32::from(wordcraft_quran::SURA_COUNT)) as u16;
        wordcraft_quran::ayah_count(sura).unwrap_or(1).max(1)
    }

    /// `insert.quranVerse` parameters: the reference when one is written, else the two numbers.
    fn params(&self) -> Value {
        let written = self.reference.trim();
        if written.is_empty() {
            json!({
                "sura": self.sura.clamp(1, u32::from(wordcraft_quran::SURA_COUNT)),
                "ayah": self.ayah.clamp(1, u32::from(self.ayat())),
            })
        } else {
            json!({ "ref": written })
        }
    }
}

impl WordForm for VerseForm {
    fn key(&self) -> &'static str {
        "insertVerse"
    }

    fn title(&self) -> Label {
        Label::from(tl!("Insert Verse").to_string())
    }

    fn ok_label(&self) -> Option<Label> {
        Some(Label::from(tl!("Insert").to_string()))
    }

    /// A written reference must read like `2:255` before anything runs.
    fn check(&self, _app: &WordApp) -> Result<(), Label> {
        let written = self.reference.trim();
        if written.is_empty() || wordcraft_quran::parse_reference(written).is_some() {
            Ok(())
        } else {
            Err(Label::from(tl!("Reference (for example 2:255)").to_string()))
        }
    }

    fn body(&mut self, ui: &mut Ui, _cx: &mut FormCx<'_, '_>, _asks: &mut Vec<Asks>) -> bool {
        Stack::new().show(ui, |ui, _| {
            Field::new(Label::from(tl!("Sura").to_string())).show(ui, |ui, _| {
                let entries: Vec<Entry<u32>> = (1..=u32::from(wordcraft_quran::SURA_COUNT))
                    .map(|n| {
                        let name = wordcraft_quran::sura_name(n as u16).unwrap_or_default();
                        Entry::new(n, Label::from(format!("{n}. {name}")))
                    })
                    .collect();
                Select::new(Label::from(tl!("Sura").to_string()), Bind::bound(&mut self.sura), &entries).show(ui);
            });
            Field::new(Label::from(tl!("Ayah").to_string())).show(ui, |ui, _| {
                let last = f64::from(self.ayat());
                let out = NumberField::new(Label::from(tl!("Ayah").to_string()), Bind::given(Some(f64::from(self.ayah))))
                    .range(1.0..=last)
                    .show(ui);
                if let Some(Some(n)) = out.value().copied() {
                    self.ayah = n.round().clamp(1.0, last) as u32;
                }
            });
            Field::new(Label::from(tl!("Reference").to_string())).show(ui, |ui, _| {
                TextField::new(Label::from(tl!("Reference (for example 2:255)").to_string()), Bind::bound(&mut self.reference))
                    .limit(Some(REFERENCE_LIMIT))
                    .show(ui);
            });
        });
        true
    }

    fn commands(&self) -> Vec<(String, Value)> {
        vec![("insert.quranVerse".to_string(), self.params())]
    }
}

/// Opens Insert Verse, on the verse the parameters name when they name one.
pub(crate) fn open(app: &mut WordApp, name: &str, params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != "insertVerse" {
        return None;
    }
    let mut form = VerseForm::default();
    if let Some(written) = params.get("ref").and_then(Value::as_str)
        && let Some((sura, ayah)) = wordcraft_quran::parse_reference(written)
    {
        form.sura = u32::from(sura);
        form.ayah = u32::from(ayah);
    }
    if let Some(sura) = params.get("sura").and_then(Value::as_u64) {
        form.sura = u32::try_from(sura).unwrap_or(1).clamp(1, u32::from(wordcraft_quran::SURA_COUNT));
    }
    if let Some(ayah) = params.get("ayah").and_then(Value::as_u64) {
        form.ayah = u32::try_from(ayah).unwrap_or(1).max(1);
    }
    Some(open_form(app, parent, form))
}
