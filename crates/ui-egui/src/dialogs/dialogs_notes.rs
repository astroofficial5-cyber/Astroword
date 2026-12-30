//! Footnote and Endnote (References › Footnotes launcher, #385): where notes go, how they are
//! numbered, for the whole document or the caret's section; Convert; Insert with a custom mark.
//! The form ends in commands (`references.noteOptions`, `references.convertNotes`,
//! `references.footnote` / `references.endnote`), so agents get the same result without it.

use craft::ui::buttons::Button;
use craft::ui::choice::{Checkbox, Radio, RadioGroup};
use craft::ui::contract::{Bind, Entry, Props as _, Show as _, ShowContainer as _, Trigger};
use craft::ui::dialog::DialogId;
use craft::ui::form::Field;
use craft::ui::layout_components::{Row, Stack};
use craft::ui::menu::{Menu, MenuItem};
use craft::ui::patterns::form_dialogs::FormCx;
use craft::ui::pickers::Select;
use craft::ui::runtime::env::Label;
use craft::ui::sections::{DialogRole, FooterButton, GroupBox};
use craft::ui::text::{NumberField, TextField};
use egui::Ui;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::WordApp;
use crate::dialogs::host::{Asks, WordForm, open_form};

/// Number formats notes offer: OOXML name and a sample (not translated). The Format Page Numbers
/// dialog offers the same list (#1113).
pub(crate) const FORMATS: [(&str, &str); 5] = [
    ("decimal", "1, 2, 3, …"),
    ("lowerLetter", "a, b, c, …"),
    ("upperLetter", "A, B, C, …"),
    ("lowerRoman", "i, ii, iii, …"),
    ("upperRoman", "I, II, III, …"),
];

/// Longest custom mark, in characters.
const MARK_LIMIT: usize = 10;

/// Largest "Start at" value.
const MAX_START: f64 = 32_767.0;

/// One layer of apparatus (a footnote stream) as the dialog edits it: the way the Sunnah editions
/// print their takhrij and variant readings beside the matn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct StreamRow {
    /// The stream id, 1-255; stream 0 is the ordinary footnotes and is never a row.
    pub stream: u8,
    /// The name printed above the layer's block, e.g. "تخريج الحديث".
    pub name: String,
    /// Place among the layers' blocks on the page, top to bottom.
    pub order: i32,
    /// Print the name above the layer's block.
    pub heading: bool,
    /// Print the layer in the matn, in brackets, instead of at the foot of the page.
    pub inline: bool,
    /// Number format, or `default` to follow ordinary footnotes.
    pub fmt: String,
    /// First number in this layer's sequence.
    pub start: u32,
    /// The saved override, if any; `None` follows the ordinary footnotes.
    pub start_override: Option<u32>,
    /// Where this layer's sequence starts again.
    pub restart: String,
    /// The saved override, if any; `None` follows the ordinary footnotes.
    pub restart_override: Option<String>,
    /// How the layer's block opens; custom document content is left untouched.
    pub separator: String,
    /// How a continued note in this layer opens on the next page.
    pub continuation_separator: String,
}

impl Default for StreamRow {
    fn default() -> Self {
        StreamRow {
            stream: 1,
            name: String::new(),
            order: 1,
            heading: true,
            inline: false,
            fmt: "default".into(),
            start: 1,
            start_override: None,
            restart: "continuous".into(),
            restart_override: None,
            separator: "inherit".into(),
            continuation_separator: "inherit".into(),
        }
    }
}

/// The dialog's fields; `[footnotes, endnotes]` where each kind has its own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoteForm {
    /// Which kind the format fields and Insert are for.
    pub endnote: bool,
    pub pos: [String; 2],
    pub fmt: [String; 2],
    pub start: [u32; 2],
    pub restart: [String; 2],
    /// A custom mark for Insert (empty: numbered).
    pub mark: String,
    /// Apply to the whole document (else the caret's section).
    pub whole: bool,
    /// `numbered`: a mark in the matn and the notes at the foot of the page; `margin`: the notes of
    /// the streams after the first down the outer margin, as the Sunnah editions print them.
    pub style: String,
    /// The document's layers of apparatus.
    pub streams: Vec<StreamRow>,
    /// The layer for a newly inserted footnote; 0 is the ordinary footnote stream.
    pub insert_stream: u8,
    /// Layers removed in this dialog; their notes are returned to ordinary footnotes on Apply.
    pub removed_streams: Vec<u8>,
}

impl Default for NoteForm {
    /// Word's defaults: footnotes at the page bottom in 1, 2, 3; endnotes at the document end in i, ii, iii.
    fn default() -> Self {
        NoteForm {
            endnote: false,
            pos: ["pageBottom".into(), "docEnd".into()],
            fmt: ["decimal".into(), "lowerRoman".into()],
            start: [1, 1],
            restart: ["continuous".into(), "continuous".into()],
            mark: String::new(),
            whole: true,
            style: "numbered".into(),
            streams: Vec::new(),
            insert_stream: 0,
            removed_streams: Vec::new(),
        }
    }
}

impl NoteForm {
    /// The options in effect at the caret.
    pub fn read(app: &mut WordApp) -> NoteForm {
        let v = app.session.run("references.noteOptions", &json!({})).unwrap_or_default();
        let s = |kind: &str, k: &str, d: &str| v.get(kind).and_then(|o| o.get(k)).and_then(Value::as_str).unwrap_or(d).to_string();
        let n = |kind: &str| v.get(kind).and_then(|o| o.get("numStart")).and_then(Value::as_u64).unwrap_or(1).clamp(1, 32_767) as u32;
        NoteForm {
            endnote: false,
            pos: [s("footnote", "pos", "pageBottom"), s("endnote", "pos", "docEnd")],
            fmt: [s("footnote", "numFmt", "decimal"), s("endnote", "numFmt", "lowerRoman")],
            start: [n("footnote"), n("endnote")],
            restart: [s("footnote", "numRestart", "continuous"), s("endnote", "numRestart", "continuous")],
            mark: String::new(),
            whole: true,
            style: if matches!(app.session.doc.settings.note_style, wordcraft_doc::NoteStyle::Margin) { "margin" } else { "numbered" }.into(),
            streams: read_streams(app),
            insert_stream: 0,
            removed_streams: Vec::new(),
        }
    }

    /// `references.noteOptions` parameters for the chosen kind.
    pub fn params(&self) -> Value {
        let k = usize::from(self.endnote);
        let get = |a: &[String; 2]| a.get(k).cloned().unwrap_or_default();
        json!({
            "kind": if self.endnote { "endnote" } else { "footnote" },
            "pos": get(&self.pos),
            "numFmt": get(&self.fmt),
            "numStart": self.start.get(k).copied().unwrap_or(1),
            "numRestart": get(&self.restart),
            "scope": if self.whole { "document" } else { "section" },
        })
    }
}

impl NoteForm {
    /// Everything but the note itself: the options, the style and each layer's definition.
    fn settings_commands(&self) -> Vec<(String, Value)> {
        let mut out =
            vec![("references.noteOptions".to_string(), self.params()), ("layout.noteStyle".to_string(), json!({ "value": self.style.as_str() }))];
        for stream in &self.removed_streams {
            out.push(("references.noteStream".to_string(), json!({ "stream": stream, "remove": true })));
        }
        for row in &self.streams {
            if row.stream == 0 {
                continue;
            }
            let mut params = json!({
                "stream": row.stream,
                "id": null,
                "name": row.name.trim(),
                "order": row.order,
                "inline": row.inline,
                "heading": row.heading,
                "numFmt": if row.fmt == "default" { Value::Null } else { json!(row.fmt) },
                "numStart": if row.start_override.is_none() && row.start == 1 { Value::Null } else { json!(row.start) },
                "numRestart": if row.restart_override.is_none() && row.restart == "continuous" { Value::Null } else { json!(row.restart) },
            });
            if row.separator != "custom" {
                params["separator"] = json!(row.separator.as_str());
            }
            if row.continuation_separator != "custom" {
                params["continuationSeparator"] = json!(row.continuation_separator.as_str());
            }
            out.push(("references.noteStream".to_string(), params));
        }
        out
    }

    fn remove_stream(&mut self, index: usize) {
        let stream = self.streams.remove(index).stream;
        if self.insert_stream == stream {
            self.insert_stream = 0;
        }
        if !self.removed_streams.contains(&stream) {
            self.removed_streams.push(stream);
        }
    }
}

/// The document's layers of apparatus, from the engine (`references.noteStream` with no stream).
fn read_streams(app: &mut WordApp) -> Vec<StreamRow> {
    let Some(v) = app.session.run("references.noteStream", &json!({})).ok() else {
        return Vec::new();
    };
    v.get("streams")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|r| StreamRow {
                    stream: r.get("stream").and_then(Value::as_u64).unwrap_or(1).clamp(1, 255) as u8,
                    name: r.get("name").and_then(Value::as_str).unwrap_or_default().to_string(),
                    order: r.get("order").and_then(Value::as_i64).unwrap_or(1) as i32,
                    heading: r.get("heading").and_then(Value::as_bool).unwrap_or(true),
                    inline: r.get("inline").and_then(Value::as_bool).unwrap_or(false),
                    fmt: r.get("numFmt").and_then(Value::as_str).unwrap_or("default").to_string(),
                    start: r.get("numStart").and_then(Value::as_u64).unwrap_or(1).clamp(1, 32_767) as u32,
                    start_override: r.get("numStartOverride").and_then(Value::as_u64).map(|n| n.clamp(1, 32_767) as u32),
                    restart: r.get("numRestart").and_then(Value::as_str).unwrap_or("continuous").to_string(),
                    restart_override: r.get("numRestartOverride").and_then(Value::as_str).map(str::to_string),
                    separator: r.get("separator").and_then(Value::as_str).unwrap_or("inherit").to_string(),
                    continuation_separator: r.get("continuationSeparator").and_then(Value::as_str).unwrap_or("inherit").to_string(),
                })
                .collect()
        })
        .unwrap_or_default()
}

fn separator_modes(current: &str) -> Vec<Entry<String>> {
    let mut entries = vec![
        Entry::new("inherit".to_string(), Label::from(tl!("Follow ordinary footnotes").to_string())),
        Entry::new("shortLine".to_string(), Label::from(tl!("Short rule").to_string())),
        Entry::new("longLine".to_string(), Label::from(tl!("Full-width rule").to_string())),
        Entry::new("none".to_string(), Label::from(tl!("No separator").to_string())),
    ];
    if current == "custom" {
        entries.push(Entry::new("custom".to_string(), Label::from(tl!("Custom separator (kept unchanged)").to_string())));
    }
    entries
}

/// Opens Footnote and Endnote for the options in effect at the caret.
pub(crate) fn open(app: &mut WordApp, name: &str, params: &Value, parent: Option<DialogId>) -> Option<DialogId> {
    if name != "noteOptions" {
        return None;
    }
    let mut form = NoteForm::read(app);
    form.endnote = params.get("kind").and_then(Value::as_str) == Some("endnote");
    Some(open_form(app, parent, form))
}

impl WordForm for NoteForm {
    fn key(&self) -> &'static str {
        "noteOptions"
    }

    fn title(&self) -> Label {
        Label::from(tl!("Footnote and Endnote").to_string())
    }

    fn ok_label(&self) -> Option<Label> {
        Some(Label::from(if self.endnote { tl!("Insert Endnote").to_string() } else { tl!("Insert Footnote").to_string() }))
    }

    fn body(&mut self, ui: &mut Ui, _cx: &mut FormCx<'_, '_>, asks: &mut Vec<Asks>) -> bool {
        let endnote = self.endnote;
        let k = usize::from(endnote);
        Stack::new().show(ui, |ui, _| {
            GroupBox::new(Label::from(tl!("Location").to_string()), None).show(ui, |ui, _| {
                RadioGroup::new(Label::from(tl!("Location").to_string()), Bind::bound(&mut self.endnote)).show(ui, |ui, _| {
                    Stack::new().show(ui, |ui, _| {
                        Row::new().show(ui, |ui, _| {
                            Radio::new(false).label(Label::from(tl!("Footnotes").to_string())).show(ui);
                            if let Some(pos) = self.pos.get_mut(0) {
                                let options = [("pageBottom", "Bottom of Page"), ("beneathText", "Below text")];
                                let entries: Vec<Entry<String>> =
                                    options.iter().map(|(v, l)| Entry::new(v.to_string(), tl!(l).to_string())).collect();
                                Select::new(Label::from(tl!("Footnotes").to_string()), Bind::bound(pos), &entries).enabled(!endnote).show(ui);
                            }
                        });
                        Row::new().show(ui, |ui, _| {
                            Radio::new(true).label(Label::from(tl!("Endnotes").to_string())).show(ui);
                            if let Some(pos) = self.pos.get_mut(1) {
                                let options = [("sectEnd", "End of section"), ("docEnd", "End of document")];
                                let entries: Vec<Entry<String>> =
                                    options.iter().map(|(v, l)| Entry::new(v.to_string(), tl!(l).to_string())).collect();
                                Select::new(Label::from(tl!("Endnotes").to_string()), Bind::bound(pos), &entries).enabled(endnote).show(ui);
                            }
                        });
                    });
                });
                let opener = Button::new(Label::from(format!("{}…", tl!("Convert")))).show(ui);
                Menu::new(Label::from(tl!("Convert").to_string())).opened_by(&opener, Trigger::Click).show(ui, |ui, _| {
                    for (to, l) in
                        [("endnote", "Footnotes to endnotes"), ("footnote", "Endnotes to footnotes"), ("swap", "Swap footnotes and endnotes")]
                    {
                        if MenuItem::new(Label::from(tl!(l).to_string())).show(ui).ran {
                            asks.push(Asks::Run("references.convertNotes".to_string(), json!({ "to": to })));
                        }
                    }
                });
            });
            GroupBox::new(Label::from(tl!("Format").to_string()), None).show(ui, |ui, _| {
                Field::new(Label::from(tl!("Number format").to_string())).show(ui, |ui, _| {
                    if let Some(v) = self.fmt.get_mut(k) {
                        let entries: Vec<Entry<String>> = FORMATS.iter().map(|(v, l)| Entry::new(v.to_string(), l.to_string())).collect();
                        Select::new(Label::from(tl!("Number format").to_string()), Bind::bound(v), &entries).show(ui);
                    }
                });
                Field::new(Label::from(tl!("Custom mark:").to_string())).show(ui, |ui, _| {
                    TextField::new(Label::from(tl!("Custom mark:").to_string()), Bind::bound(&mut self.mark)).limit(Some(MARK_LIMIT)).show(ui);
                });
                Field::new(Label::from(tl!("Start at:").to_string())).show(ui, |ui, _| {
                    if let Some(v) = self.start.get_mut(k) {
                        let out = NumberField::new(Label::from(tl!("Start at:").to_string()), Bind::given(Some(f64::from(*v))))
                            .range(1.0..=MAX_START)
                            .show(ui);
                        if let Some(Some(n)) = out.value().copied() {
                            *v = n.round().clamp(1.0, MAX_START) as u32;
                        }
                    }
                });
                Field::new(Label::from(tl!("Numbering").to_string())).show(ui, |ui, _| {
                    if let Some(v) = self.restart.get_mut(k) {
                        let each_page: &[(&str, &str)] = if endnote { &[] } else { &[("eachPage", "Restart Each Page")] };
                        let entries: Vec<Entry<String>> = [("continuous", "Continuous numbering"), ("eachSect", "Restart Each Section")]
                            .into_iter()
                            .chain(each_page.iter().copied())
                            .map(|(v, l)| Entry::new(v.to_string(), tl!(l).to_string()))
                            .collect();
                        Select::new(Label::from(tl!("Numbering").to_string()), Bind::bound(v), &entries).show(ui);
                    }
                });
                Field::new(Label::from(tl!("Apply to:").to_string())).show(ui, |ui, _| {
                    let scopes = [
                        Entry::new(true, Label::from(tl!("Whole document").to_string())),
                        Entry::new(false, Label::from(tl!("This section").to_string())),
                    ];
                    Select::new(Label::from(tl!("Apply to:").to_string()), Bind::bound(&mut self.whole), &scopes).show(ui);
                });
            });
            GroupBox::new(Label::from(tl!("Notes").to_string()), None).show(ui, |ui, _| {
                Field::new(Label::from(tl!("Style").to_string())).show(ui, |ui, _| {
                    let entries = [
                        Entry::new("numbered".to_string(), Label::from(tl!("Numbers at the foot of the page").to_string())),
                        Entry::new("margin".to_string(), Label::from(tl!("A strip down the outer margin").to_string())),
                    ];
                    Select::new(Label::from(tl!("Style").to_string()), Bind::bound(&mut self.style), &entries).show(ui);
                });
            });
            GroupBox::new(Label::from(tl!("Layers of apparatus").to_string()), None).show(ui, |ui, _| {
                Field::new(Label::from(tl!("Insert footnote in:").to_string())).show(ui, |ui, _| {
                    let mut entries = vec![Entry::new(0_u8, Label::from(tl!("Ordinary footnotes").to_string()))];
                    entries.extend(self.streams.iter().map(|row| {
                        let label =
                            if row.name.is_empty() { format!("{} {}", tl!("Layer"), row.stream) } else { format!("{} ({})", row.name, row.stream) };
                        Entry::new(row.stream, Label::from(label))
                    }));
                    Select::new(Label::from(tl!("Insert footnote in:").to_string()), Bind::bound(&mut self.insert_stream), &entries)
                        .enabled(!endnote)
                        .show(ui);
                });
                ui.label(tl!("Removing a layer keeps its notes as ordinary footnotes.").to_string());
                let mut removed = Vec::new();
                for (index, row) in self.streams.iter_mut().enumerate() {
                    Row::new().show(ui, |ui, _| {
                        TextField::new(Label::from(tl!("Layer name").to_string()), Bind::bound(&mut row.name)).limit(Some(64)).show(ui);
                        let out = NumberField::new(Label::from(tl!("Order").to_string()), Bind::given(Some(f64::from(row.order))))
                            .range(0.0..=255.0)
                            .show(ui);
                        if let Some(Some(n)) = out.value().copied() {
                            row.order = n.round() as i32;
                        }
                        Checkbox::new(Bind::bound(&mut row.heading)).label(Label::from(tl!("Layer heading").to_string())).show(ui);
                        Checkbox::new(Bind::bound(&mut row.inline)).label(Label::from(tl!("In brackets in the text").to_string())).show(ui);
                    });
                    Field::new(Label::from(format!("{} {}", tl!("Layer numbering"), row.stream))).show(ui, |ui, _| {
                        let mut formats = vec![Entry::new("default".to_string(), Label::from(tl!("Follow ordinary footnotes").to_string()))];
                        formats.extend(FORMATS.iter().map(|(v, l)| Entry::new(v.to_string(), l.to_string())));
                        Select::new(Label::from(tl!("Number format").to_string()), Bind::bound(&mut row.fmt), &formats).show(ui);
                        let out = NumberField::new(Label::from(tl!("Start at:").to_string()), Bind::given(Some(f64::from(row.start))))
                            .range(1.0..=MAX_START)
                            .show(ui);
                        if let Some(Some(n)) = out.value().copied() {
                            row.start = n.round().clamp(1.0, MAX_START) as u32;
                        }
                        let restarts = [
                            Entry::new("continuous".to_string(), Label::from(tl!("Continuous numbering").to_string())),
                            Entry::new("eachSect".to_string(), Label::from(tl!("Restart Each Section").to_string())),
                            Entry::new("eachPage".to_string(), Label::from(tl!("Restart Each Page").to_string())),
                        ];
                        Select::new(Label::from(tl!("Numbering").to_string()), Bind::bound(&mut row.restart), &restarts).show(ui);
                    });
                    Field::new(Label::from(format!("{} {}", tl!("Layer separators"), row.stream))).show(ui, |ui, _| {
                        let modes = separator_modes(&row.separator);
                        Select::new(Label::from(tl!("Separator").to_string()), Bind::bound(&mut row.separator), &modes).show(ui);
                        let modes = separator_modes(&row.continuation_separator);
                        Select::new(Label::from(tl!("Continuation separator").to_string()), Bind::bound(&mut row.continuation_separator), &modes)
                            .show(ui);
                    });
                    if Button::new(Label::from(format!("{} {}", tl!("Remove layer"), row.stream))).show(ui).clicked() {
                        removed.push(index);
                    }
                }
                for index in removed.into_iter().rev() {
                    self.remove_stream(index);
                }
                let max_stream = self.streams.iter().map(|row| row.stream).chain(self.removed_streams.iter().copied()).max().unwrap_or(0);
                if Button::new(Label::from(tl!("Add a layer").to_string())).enabled(max_stream < u8::MAX).show(ui).clicked() {
                    let next = max_stream.saturating_add(1).max(1);
                    self.streams.push(StreamRow { stream: next, order: i32::from(next), ..Default::default() });
                }
            });
        });
        true
    }

    fn commands(&self) -> Vec<(String, Value)> {
        let insert = if self.endnote { "references.endnote" } else { "references.footnote" };
        // The layers are defined before the note goes in: the insert leaves the caret inside the new
        // note, and `references.noteStream` would then move that note into the layer instead of
        // defining it.
        let mut out = self.settings_commands();
        out.push((insert.to_string(), json!({ "mark": self.mark.trim() })));
        if !self.endnote && self.insert_stream != 0 && self.streams.iter().any(|row| row.stream == self.insert_stream) {
            out.push(("references.noteStream".to_string(), json!({ "stream": self.insert_stream })));
        }
        out
    }

    /// Apply keeps the dialog open and sets the options only.
    fn extra_buttons(&self) -> Vec<FooterButton> {
        vec![FooterButton::new(Label::from(tl!("Apply").to_string()), DialogRole::Other).stays_open(true)]
    }

    fn extra(&mut self, _at: usize) -> Vec<(String, Value)> {
        self.settings_commands()
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use wordcraft_engine::Session;

    use super::NoteForm;
    use crate::dialogs::host::{FormHost, WordForm};
    use crate::{Services, WordApp};

    /// #385: the Footnotes group's launcher opens Footnote and Endnote; its settings apply to the
    /// caret's section. Scripts get the options, never the dialog.
    #[test]
    fn footnote_and_endnote_opens_from_the_launcher_and_applies() {
        let mut a = WordApp::new(Session::new(wordcraft_doc::Document::new()), Services::default());
        assert_eq!(a.run("references.noteOptions", json!({})).unwrap(), json!({"pending": "noteOptions"}));
        let host = a.dialog_host.get_mut::<FormHost<NoteForm>>().expect("dialog");
        let form = host.form_mut();
        assert_eq!((form.pos[0].as_str(), form.fmt[1].as_str(), form.start[0]), ("pageBottom", "lowerRoman", 1));
        form.pos[0] = "beneathText".into();
        form.restart[0] = "eachPage".into();
        form.whole = false;
        let params = form.params();
        crate::dialogs::host::close_all(&mut a, &egui::Context::default());
        a.run("references.noteOptions", params).unwrap();
        let o = a.session.doc.note_options(&a.session.doc.last_section, false);
        assert_eq!(o.pos, wordcraft_doc::section::NotePos::BeneathText);
        assert!(a.session.doc.settings.footnote_pr.is_empty(), "this section only");
        let got = a.execute("references.noteOptions", json!({})).unwrap();
        assert_eq!(got["footnote"]["numRestart"], "eachPage");
    }

    #[test]
    fn removing_a_layer_from_the_dialog_keeps_its_note_text() {
        use wordcraft_doc::{NoteStream, Paragraph, PartKind};

        let mut a = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Body")), Services::default());
        let id = a.session.doc.add_part(PartKind::Footnote, vec![wordcraft_doc::para_block(Paragraph::with_text("note text", Default::default()))]);
        a.session.doc.parts.get_mut(&id).unwrap().stream = 4;
        a.session.doc.note_streams.insert(4, NoteStream { name: "تخريج".into(), ..Default::default() });
        let mut form = NoteForm::read(&mut a);
        assert_eq!(form.streams.iter().map(|row| row.stream).collect::<Vec<_>>(), [4]);
        form.streams.clear();
        form.removed_streams.push(4);

        for (command, params) in form.settings_commands() {
            a.session.run(&command, &params).unwrap();
        }

        assert_eq!(a.session.doc.parts[&id].stream, 0);
        assert_eq!(a.session.doc.parts[&id].blocks[0].as_para().unwrap().plain_text(), "note text");
        assert!(!a.session.doc.note_streams.contains_key(&4));
    }

    #[test]
    fn applying_unchanged_layer_settings_keeps_inherited_numbering() {
        use wordcraft_doc::NoteStream;

        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Body")), Services::default());
        app.session.doc.note_streams.insert(4, NoteStream { name: "تخريج".into(), ..Default::default() });

        let form = NoteForm::read(&mut app);
        assert_eq!(form.streams[0].start, 1);
        assert_eq!(form.streams[0].restart, "continuous");
        let commands = form.settings_commands();
        let (_, params) = commands.iter().find(|(command, params)| command == "references.noteStream" && params["stream"] == 4).unwrap();
        assert_eq!(params["numStart"], serde_json::Value::Null);
        assert_eq!(params["numRestart"], serde_json::Value::Null);

        for (command, params) in commands {
            app.session.run(&command, &params).unwrap();
        }
        assert!(app.session.doc.note_streams[&4].props.num_start.is_none());
        assert!(app.session.doc.note_streams[&4].props.num_restart.is_none());
    }

    #[test]
    fn insertion_assigns_the_new_footnote_to_the_chosen_layer() {
        use super::StreamRow;

        let form = NoteForm {
            streams: vec![StreamRow {
                stream: 4,
                name: "تخريج الحديث".into(),
                fmt: "upperRoman".into(),
                start: 7,
                restart: "eachPage".into(),
                separator: "longLine".into(),
                continuation_separator: "shortLine".into(),
                ..Default::default()
            }],
            insert_stream: 4,
            ..Default::default()
        };
        let commands = form.commands();
        assert_eq!(commands[commands.len() - 2].0, "references.footnote");
        assert_eq!(commands.last().unwrap(), &("references.noteStream".into(), json!({"stream": 4})));

        let mut app = WordApp::new(Session::new(wordcraft_doc::Document::from_text("Body")), Services::default());
        crate::dialogs::host::run_as_one_step(&mut app, commands).unwrap();
        assert!(app.session.doc.parts.values().any(|part| part.kind == wordcraft_doc::PartKind::Footnote && part.stream == 4));
        assert_eq!(app.session.doc.note_streams[&4].name, "تخريج الحديث");
        assert_eq!(app.session.doc.note_streams[&4].props.num_fmt, Some(wordcraft_doc::section::NumFormat::UpperRoman));
        assert_eq!(app.session.doc.note_streams[&4].props.num_start, Some(7));
        assert_eq!(app.session.doc.note_streams[&4].props.num_restart, Some(wordcraft_doc::section::NoteRestart::EachPage));
        assert_eq!(
            app.session.doc.note_streams[&4].separators.separator.as_ref().unwrap()[0].as_para().unwrap().objects[0].as_note_separator(),
            Some(true)
        );
        assert_eq!(
            app.session.doc.note_streams[&4].separators.continuation_separator.as_ref().unwrap()[0].as_para().unwrap().objects[0].as_note_separator(),
            Some(false)
        );
        app.run("edit.undo", json!({})).unwrap();
        assert!(!app.session.doc.parts.values().any(|part| part.kind == wordcraft_doc::PartKind::Footnote));
        assert!(!app.session.doc.note_streams.contains_key(&4), "one undo restores both the stream and inserted note");

        let endnote = NoteForm { endnote: true, insert_stream: 4, ..form };
        let commands = endnote.commands();
        let insert = commands.iter().position(|(command, _)| command == "references.endnote").unwrap();
        assert!(!commands[insert + 1..].iter().any(|(command, _)| command == "references.noteStream"), "endnotes are not moved into footnote layers");
    }

    #[test]
    fn removing_the_selected_layer_resets_new_footnotes_to_the_ordinary_stream() {
        use super::StreamRow;

        let mut form = NoteForm {
            streams: vec![StreamRow { stream: 4, name: "تخريج الحديث".into(), ..Default::default() }],
            insert_stream: 4,
            ..Default::default()
        };
        form.remove_stream(0);
        assert_eq!(form.insert_stream, 0);
        assert_eq!(form.removed_streams, [4]);
        let commands = form.commands();
        let insert = commands.iter().position(|(command, _)| command == "references.footnote").unwrap();
        assert!(!commands[insert + 1..].iter().any(|(command, _)| command == "references.noteStream"), "a removed layer must not be recreated");
    }
}
