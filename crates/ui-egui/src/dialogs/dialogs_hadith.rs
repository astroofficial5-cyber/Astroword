//! Insert an author-supplied hadith text and its locator in the checked edition.
use crate::WordApp;
use crate::dialogs::host::{Asks, WordForm, open_form};
use craft::ui::contract::{Bind, Show as _, ShowContainer as _};
use craft::ui::dialog::DialogId;
use craft::ui::form::Field;
use craft::ui::layout_components::Stack;
use craft::ui::patterns::form_dialogs::FormCx;
use craft::ui::runtime::env::Label;
use craft::ui::text::TextField;
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const MAX_COLLECTION_CHARS: usize = 128;
const MAX_MATN_CHARS: usize = 16_384;
const MAX_REFERENCE_CHARS: usize = 512;
const MAX_INDEX_ENTRY_CHARS: usize = 200;

/// The fields required by `insert.hadith`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct HadithForm {
    /// Text the author transcribes from their chosen edition.
    pub text: String,
    /// The collection key or author-supplied collection/edition name.
    pub collection: String,
    /// The locator in the edition used by the author.
    pub reference: String,
    /// Optional term supplied by the author for the Hadith index.
    pub index_entry: String,
}

impl Default for HadithForm {
    fn default() -> Self {
        Self { text: String::new(), collection: tl!("Sahih al-Bukhari").to_string(), reference: String::new(), index_entry: String::new() }
    }
}

impl HadithForm {
    fn params(&self) -> Value {
        json!({"text": self.text, "collection": self.collection, "reference": self.reference, "indexEntry": self.index_entry})
    }
}

impl WordForm for HadithForm {
    fn key(&self) -> &'static str {
        "insertHadith"
    }

    fn title(&self) -> Label {
        Label::from(tl!("Insert Hadith").to_string())
    }

    fn ok_label(&self) -> Option<Label> {
        Some(Label::from(tl!("Insert").to_string()))
    }

    fn check(&self, _app: &WordApp) -> Result<(), Label> {
        if self.text.trim().is_empty() {
            return Err(Label::from(tl!("Enter the hadith text.").to_string()));
        }
        if self.collection.trim().is_empty() {
            return Err(Label::from(tl!("Enter the collection or edition name.").to_string()));
        }
        if self.collection.chars().count() > MAX_COLLECTION_CHARS || self.collection.chars().any(char::is_control) {
            return Err(Label::from(tl!("Collection or edition must be a single line of at most 128 characters.").to_string()));
        }
        if self.reference.trim().is_empty() {
            return Err(Label::from(tl!("Enter a reference in the chosen edition.").to_string()));
        }
        Ok(())
    }

    fn body(&mut self, ui: &mut Ui, _cx: &mut FormCx<'_, '_>, _asks: &mut Vec<Asks>) -> bool {
        Stack::new().show(ui, |ui, _| {
            Field::new(Label::from(tl!("Hadith text").to_string())).show(ui, |ui, _| {
                TextField::new(Label::from(tl!("Hadith text").to_string()), Bind::bound(&mut self.text))
                    .lines(5)
                    .limit(Some(MAX_MATN_CHARS))
                    .show(ui);
            });
            Field::new(Label::from(tl!("Collection or edition").to_string())).show(ui, |ui, _| {
                TextField::new(Label::from(tl!("Collection or edition").to_string()), Bind::bound(&mut self.collection))
                    .limit(Some(MAX_COLLECTION_CHARS))
                    .show(ui);
            });
            ui.weak(tl!("Enter the collection or edition name."));
            Field::new(Label::from(tl!("Reference in edition").to_string())).show(ui, |ui, _| {
                TextField::new(Label::from(tl!("Reference in edition").to_string()), Bind::bound(&mut self.reference))
                    .limit(Some(MAX_REFERENCE_CHARS))
                    .show(ui);
            });
            ui.weak(tl!("Include the book, chapter, and hadith number as printed in the edition."));
            Field::new(Label::from(tl!("Hadith index entry (optional)").to_string())).show(ui, |ui, _| {
                TextField::new(Label::from(tl!("Hadith index entry (optional)").to_string()), Bind::bound(&mut self.index_entry))
                    .limit(Some(MAX_INDEX_ENTRY_CHARS))
                    .show(ui);
            });
            ui.weak(tl!("If blank, the edition reference is added to the Hadith index."));
            ui.weak(tl!("Text and reference are supplied by you; the app does not fetch or verify hadith text."));
        });
        true
    }

    fn commands(&self) -> Vec<(String, Value)> {
        vec![("insert.hadith".to_string(), self.params())]
    }
}

/// Opens the small form used from Insert › Hadith.
pub(crate) fn open(app: &mut WordApp, name: &str, _params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != "insertHadith" {
        return None;
    }
    Some(open_form(app, parent, HadithForm::default()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::vec2;
    use egui_kittest::kittest::Queryable;
    use serde_json::json;
    use wordcraft_doc::para::{InlineObject, NoteKind};
    use wordcraft_doc::{Document, Path, StoryRef};
    use wordcraft_engine::Session;

    fn app() -> WordApp {
        let mut app = WordApp::new(Session::new(Document::new()), crate::Services::default());
        app.ui.language = "en".into();
        app
    }

    #[test]
    fn dialog_command_preserves_the_author_fields() {
        let form = HadithForm {
            text: "Author supplied sample text".into(),
            collection: "مسند أحمد".into(),
            reference: "Example edition, page 12".into(),
            index_entry: "كتاب الإيمان".into(),
        };
        assert_eq!(
            form.commands(),
            vec![(
                "insert.hadith".to_string(),
                json!({"text": "Author supplied sample text", "collection": "مسند أحمد", "reference": "Example edition, page 12", "indexEntry": "كتاب الإيمان"})
            )]
        );
        assert!(form.check(&app()).is_ok());
        assert!(HadithForm::default().index_entry.is_empty(), "the optional index term has no default text");
    }

    #[test]
    fn dialog_insert_button_runs_engine_command_and_creates_edition_footnote() {
        use egui::accesskit::Role;
        let mut app = app();
        app.run("ui.dialog", json!({"name": "insertHadith"})).unwrap();
        let mut h = crate::test_harness::builder().with_size(vec2(1000.0, 760.0)).build_ui_state(
            |ui, app: &mut WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        h.run_steps(4);
        assert!(
            h.query_by_label_contains("Include the book, chapter, and hadith number as printed in the edition.").is_some(),
            "the reference field explains which locator details to enter"
        );
        h.get_by_role_and_label(Role::MultilineTextInput, "Hadith text").click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::MultilineTextInput, "Hadith text").type_text("Author supplied sample text");
        h.run_steps(2);
        h.get_by_role_and_label(Role::TextInput, "Collection or edition").click();
        h.run_steps(2);
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
        h.key_press(egui::Key::Backspace);
        h.run_steps(1);
        h.get_by_role_and_label(Role::TextInput, "Collection or edition").type_text("Musnad Ahmad");
        h.run_steps(2);
        h.get_by_role_and_label(Role::TextInput, "Reference in edition").click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::TextInput, "Reference in edition").type_text("Example edition, page 12");
        h.run_steps(2);
        h.get_by_role_and_label(Role::TextInput, "Hadith index entry (optional)").click();
        h.run_steps(2);
        h.get_by_role_and_label(Role::TextInput, "Hadith index entry (optional)").type_text("Faith");
        h.run_steps(2);
        let form =
            h.state().dialog_host.get::<crate::dialogs::host::FormHost<HadithForm>>().expect("the Hadith form remains open before submission").form();
        assert_eq!(form.text, "Author supplied sample text");
        assert_eq!(form.collection, "Musnad Ahmad");
        assert_eq!(form.reference, "Example edition, page 12");
        assert_eq!(form.index_entry, "Faith");
        h.get_by_role_and_label(Role::Button, "Insert").click();
        h.run_steps(4);

        let doc = &h.state().session.doc;
        let body = doc.para(StoryRef::Body, &Path::top(0)).expect("body paragraph");
        assert!(body.text.starts_with("Author supplied sample text"), "the author text should be inserted unchanged: {:?}", body.text);
        assert!(
            body.objects.iter().any(|object| matches!(object, InlineObject::Field { instr, .. } if instr == r#"XE "Faith" \f "أحاديث""#)),
            "the author's optional term is marked in the Hadith index"
        );
        let note_id = body
            .object_offsets()
            .into_iter()
            .find_map(|offset| match body.object_at(offset) {
                Some(InlineObject::NoteRef { kind: NoteKind::Footnote, id, .. }) => Some(*id),
                _ => None,
            })
            .expect("the insertion creates a footnote reference");
        assert_eq!(doc.plain_text(StoryRef::Part(note_id)), " Musnad Ahmad\u{060C} Example edition, page 12");
    }
}
