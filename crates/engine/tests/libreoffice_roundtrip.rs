//! Opt-in integration coverage for the real DOCX → LibreOffice → Astroword cycle.
//! Run with `cargo test -p wordcraft-engine --test libreoffice_roundtrip -- --ignored`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::json;
use wordcraft_doc::para::{InlineObject, NoteKind, Paragraph};
use wordcraft_doc::section::{NoteRestart, NumFormat};
use wordcraft_doc::table::{Cell, Table};
use wordcraft_doc::{Block, Document, NoteSeparators, NoteStream, PartKind, Pos, StoryRef, para_block};
use wordcraft_engine::{Selection, Session, io};

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn libreoffice_round_trip(doc: &Document, root: &Path, name: &str) -> Document {
    let input = root.join(format!("{name}.docx"));
    let out = root.join(format!("{name}-saved"));
    let profile = root.join(format!("{name}-profile"));
    fs::create_dir_all(&out).expect("create conversion directory");
    fs::create_dir_all(&profile).expect("create LibreOffice profile");
    fs::write(&input, io::save_bytes(&format!("{name}.docx"), doc).expect("save DOCX")).expect("write DOCX");

    let output = Command::new("libreoffice")
        .arg(format!("-env:UserInstallation=file://{}", profile.display()))
        .args(["--headless", "--convert-to", "docx", "--outdir"])
        .arg(&out)
        .arg(&input)
        .output()
        .expect("LibreOffice must be installed to run this ignored test");
    assert!(output.status.success(), "LibreOffice failed: {}", String::from_utf8_lossy(&output.stderr));
    let saved = fs::read(out.join(format!("{name}.docx"))).expect("read LibreOffice DOCX");
    io::open_bytes(&format!("{name}.docx"), &saved).expect("Astroword reopens LibreOffice DOCX")
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.06
}

fn note_texts(doc: &Document) -> Vec<(u8, String)> {
    doc.parts
        .values()
        .filter(|part| part.kind == PartKind::Footnote)
        .map(|part| {
            let text = part.blocks.iter().filter_map(|block| block.as_para()).map(Paragraph::plain_text).collect::<String>();
            (part.stream, text)
        })
        .collect()
}

fn part_texts(doc: &Document, kind: PartKind) -> Vec<String> {
    doc.parts
        .values()
        .filter(|part| part.kind == kind)
        .map(|part| part.blocks.iter().filter_map(|block| block.as_para()).map(Paragraph::plain_text).collect::<String>())
        .collect()
}

fn field_instructions(doc: &Document) -> Vec<String> {
    doc.body
        .iter()
        .filter_map(|block| block.as_para())
        .flat_map(|para| para.objects.iter())
        .filter_map(|object| match object {
            InlineObject::Field { instr, .. } | InlineObject::FieldStart { instr, .. } => Some(instr.clone()),
            _ => None,
        })
        .collect()
}

fn arabic_book_fixture() -> Session {
    let mut doc = Document::from_text("مقدمة اختبارية\nنص عربي أصيل للتجربة، مع التشكيل: عَلِمَ اللهُ أنَّ هذا اختبارٌ.");
    doc.last_section.rtl = true;
    (doc.last_section.page_w, doc.last_section.page_h) = (481.89, 680.31);
    (
        doc.last_section.margin_top,
        doc.last_section.margin_bottom,
        doc.last_section.margin_left,
        doc.last_section.margin_right,
        doc.last_section.gutter,
    ) = (54.0, 54.0, 72.0, 36.0, 28.35);
    (doc.last_section.header, doc.last_section.footer) = (36.0, 36.0);
    doc.settings.mirror_margins = true;

    let header = doc.add_part(PartKind::Header, vec![para_block(Paragraph::with_text("عنوان الكتاب — رأس الصفحة", Default::default()))]);
    let footer = doc.add_part(PartKind::Footer, vec![para_block(Paragraph::with_text("تذييل الصفحة", Default::default()))]);
    doc.last_section.headers.default = Some(header);
    doc.last_section.footers.default = Some(footer);

    let mut table = Table::new(1, 2, 300.0);
    table.props.bidi_visual = true;
    table.rows[0].cells[0] = Cell::with_text("العمود الأيمن");
    table.rows[0].cells[1] = Cell::with_text("العمود الأيسر");
    doc.body.push(Arc::new(Block::Table(table)));
    doc.body.push(para_block(Paragraph::new()));

    let mut session = Session::new(doc);
    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("insert.quranVerse", &json!({"ref":"2:255"})).expect("insert actual Quran verse");
    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("references.markEntry", &json!({"entry":"مدخل اختبار اصطناعي","kind":"topic"})).expect("insert typed XE mark");
    session.sel = Selection::caret(session.doc.end_of(StoryRef::Body));
    session.run("text.newParagraph", &json!({})).expect("new paragraph for generated index");
    session.run("references.index", &json!({"kind":"topic","headings":false})).expect("generate topic index");

    for (stream, content) in [(0u8, "حاشية عربية أصلية"), (1, "شرح المحقق: تعليق نقدي"), (2, "طبقة تخريج اصطناعية"), (3, "فروق النسخ: قراءة المخطوط")]
    {
        let id = session.doc.add_part(PartKind::Footnote, vec![para_block(Paragraph::with_text(content, Default::default()))]);
        if stream != 0 {
            session.doc.parts.get_mut(&id).expect("note part").stream = stream;
        }
        let offset = session.doc.para(StoryRef::Body, &wordcraft_doc::Path::top(0)).expect("first paragraph").len();
        session
            .doc
            .insert_object(&Pos::body(0, offset), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default())
            .expect("insert footnote reference");
    }
    for (id, name, num_fmt, num_start, num_restart, separator) in [
        (1, "شرح المحقق", NumFormat::Decimal, 3, NoteRestart::EachPage, "فاصل شرح المحقق"),
        (2, "تخريج الحديث", NumFormat::UpperRoman, 7, NoteRestart::Continuous, "فاصل تخريج الحديث"),
        (3, "فروق النسخ", NumFormat::LowerLetter, 11, NoteRestart::EachSect, "فاصل فروق النسخ"),
    ] {
        session.doc.note_streams.insert(
            id,
            NoteStream {
                name: name.into(),
                order: i32::from(id),
                heading: Some(true),
                props: wordcraft_doc::section::NoteProps {
                    num_fmt: Some(num_fmt),
                    num_start: Some(num_start),
                    num_restart: Some(num_restart),
                    ..Default::default()
                },
                separators: NoteSeparators {
                    separator: Some(vec![para_block(Paragraph::with_text(separator, Default::default()))]),
                    ..Default::default()
                },
                ..Default::default()
            },
        );
    }
    session
}

fn assert_arabic_layout_and_body(reopened: &Document) {
    assert!(near(reopened.last_section.page_w, 481.89));
    assert!(near(reopened.last_section.page_h, 680.31));
    assert!(reopened.last_section.rtl);
    assert!(reopened.settings.mirror_margins);
    assert!(near(reopened.last_section.margin_top, 54.0));
    assert!(near(reopened.last_section.margin_bottom, 54.0));
    assert!(near(reopened.last_section.margin_left, 72.0));
    assert!(near(reopened.last_section.margin_right, 36.0));
    assert!(near(reopened.last_section.header, 36.0));
    assert!(near(reopened.last_section.footer, 36.0));
    assert!(near(reopened.last_section.gutter, 28.35));
    assert!(part_texts(reopened, PartKind::Header).iter().any(|text| text.contains("عنوان الكتاب — رأس الصفحة")));
    assert!(part_texts(reopened, PartKind::Footer).iter().any(|text| text.contains("تذييل الصفحة")));
    let plain = reopened.plain_text(StoryRef::Body);
    assert!(plain.contains("العمود الأيمن") && plain.contains("العمود الأيسر"));
    assert!(plain.contains("﴿البقرة: ٢٥٥﴾"));
    let rtl_table = reopened.body.iter().filter_map(|block| block.as_table()).find(|table| table.props.bidi_visual).expect("RTL table");
    assert_eq!(rtl_table.rows[0].cells[0].blocks.iter().filter_map(|b| b.as_para()).map(Paragraph::plain_text).collect::<String>(), "العمود الأيمن");
}

fn assert_note_layers_survive(reopened: &Document) {
    for (id, name, num_fmt, num_start, num_restart, separator) in [
        (1, "شرح المحقق", NumFormat::Decimal, 3, NoteRestart::EachPage, "فاصل شرح المحقق"),
        (2, "تخريج الحديث", NumFormat::UpperRoman, 7, NoteRestart::Continuous, "فاصل تخريج الحديث"),
        (3, "فروق النسخ", NumFormat::LowerLetter, 11, NoteRestart::EachSect, "فاصل فروق النسخ"),
    ] {
        let stream = reopened.note_streams.get(&id).unwrap_or_else(|| panic!("layer {name} recovered after LibreOffice removed the private part"));
        assert_eq!(stream.name, name);
        assert_eq!(stream.order, i32::from(id));
        assert_eq!(stream.props.num_fmt, Some(num_fmt));
        assert_eq!(stream.props.num_start, Some(num_start));
        assert_eq!(stream.props.num_restart, Some(num_restart));
        let separator_blocks = stream.separators.separator.as_ref().expect("layer separator restored from the settings docVar");
        assert_eq!(separator_blocks[0].as_para().expect("separator paragraph").plain_text(), separator);
    }
    let notes = note_texts(reopened);
    assert!(notes.contains(&(0, "حاشية عربية أصلية".into())));
    assert!(notes.contains(&(1, "شرح المحقق: تعليق نقدي".into())));
    assert!(notes.contains(&(2, "طبقة تخريج اصطناعية".into())));
    assert!(notes.contains(&(3, "فروق النسخ: قراءة المخطوط".into())));

    // Re-saving the LibreOffice document must reuse its uniquely renamed layer styles
    // rather than writing duplicate primary names alongside fresh AstrowordNote styles.
    let resaved_bytes = io::save_bytes("book.docx", reopened).expect("resave LibreOffice document");
    let resaved = io::open_bytes("book.docx", &resaved_bytes).expect("reopen Astroword save");
    for (stream, name, note) in
        [(1u8, "شرح المحقق", "شرح المحقق: تعليق نقدي"), (2, "تخريج الحديث", "طبقة تخريج اصطناعية"), (3, "فروق النسخ", "فروق النسخ: قراءة المخطوط")]
    {
        let named_styles = resaved.styles.styles.iter().filter(|style| style.name == name).count();
        assert_eq!(named_styles, 1, "the layer style name is unique after resaving: {name}");
        assert_eq!(resaved.note_streams.get(&stream).map(|stream| stream.name.as_str()), Some(name));
        assert!(note_texts(&resaved).iter().any(|(layer, text)| *layer == stream && text.contains(note)), "the note remains in layer {name}");
    }
}

fn assert_static_index_behavior(reopened: &Document) {
    // LibreOffice freezes the generated INDEX field to display text but retains the standard XE
    // marks. The generated text is deliberately not deleted automatically because it may be user
    // authored; after the author removes that static candidate, the surviving XE rebuilds the index.
    assert!(reopened.indexes.is_empty(), "LibreOffice removed the private index registry");
    let fields = field_instructions(reopened);
    assert!(fields.iter().any(|field| field.starts_with("XE ") && field.contains("موضوعات")));
    assert!(!fields.iter().any(|field| field.starts_with("INDEX")), "the active INDEX field was converted to text");
    let mut not_updated = Session::new(reopened.clone());
    let before = not_updated.doc.clone();
    let result = not_updated.run("references.updateIndex", &json!({})).expect("update reports a text-only index");
    assert!(
        result["warnings"].as_array().is_some_and(|warnings| {
            warnings.iter().any(|warning| warning.as_str().is_some_and(|text| text.contains("موضوعات") && text.contains("leaves it unchanged")))
        }),
        "the author is told the static candidate remains untouched: {result}"
    );
    assert_eq!(not_updated.doc, before, "Update Index must not rewrite possible user-authored static output");

    // The DOCX has no marker that can tell converted entries from an author's edit in the same
    // generated-style section. Keep such an edit intact rather than guessing that it is disposable.
    let mut authored = Session::new(reopened.clone());
    authored.doc.body.push(wordcraft_doc::para_block(Paragraph::with_text("ملاحظة كتبها المؤلف يدويًا", Default::default()).styled("ListEntry")));
    let before = authored.doc.clone();
    let result = authored.run("references.updateIndex", &json!({})).expect("ambiguous static output is left alone");
    assert!(
        result["warnings"].as_array().is_some_and(|warnings| {
            warnings.iter().any(|warning| warning.as_str().is_some_and(|text| text.contains("موضوعات") && text.contains("leaves it unchanged")))
        }),
        "the author is warned that the static section needs review: {result}"
    );
    assert_eq!(authored.doc, before, "Update Index must preserve authored text in the static section");

    let mut blocked = Session::new(reopened.clone());
    let before = blocked.doc.clone();
    blocked.sel = Selection::caret(blocked.doc.end_of(StoryRef::Body));
    let result = blocked.run("references.index", &json!({"kind":"topic","headings":false}));
    assert!(result.is_err() && format!("{result:?}").contains("possible text-only index"));
    assert_eq!(blocked.doc, before, "do not overwrite a possibly user-authored static index");

    let mut rebuilt = Session::new(reopened.clone());
    rebuilt.doc.body.retain(|block| {
        let Some(para) = block.as_para() else { return true };
        !matches!(para.props.style.as_deref(), Some("Heading1" | "ListEntry"))
    });
    rebuilt.sel = Selection::caret(rebuilt.doc.end_of(StoryRef::Body));
    rebuilt.run("text.newParagraph", &json!({})).expect("make room for rebuilt index");
    rebuilt.run("references.index", &json!({"kind":"topic","headings":false})).expect("rebuild from surviving XE marks");
    let rebuilt_fields = field_instructions(&rebuilt.doc);
    assert!(rebuilt_fields.iter().any(|field| field.starts_with("INDEX") && field.contains(r#"\f "موضوعات""#)));
    assert!(
        rebuilt
            .doc
            .body
            .iter()
            .filter_map(|block| block.as_para())
            .any(|para| { para.props.style.as_deref() == Some("ListEntry") && para.plain_text().contains("مدخل اختبار اصطناعي") })
    );
}

fn assert_header_footer_spacing_round_trips(root: &Path) {
    let mut no_refs = Document::from_text("نص بلا رأس أو تذييل");
    no_refs.last_section.header = 36.0;
    no_refs.last_section.footer = 36.0;
    let no_refs_reopened = libreoffice_round_trip(&no_refs, root, "no-refs");
    assert_eq!(no_refs_reopened.last_section.header, 0.0);
    assert_eq!(no_refs_reopened.last_section.footer, 0.0);

    let mut empty_parts = Document::from_text("رأس وتذييل فارغان");
    empty_parts.last_section.header = 36.0;
    empty_parts.last_section.footer = 36.0;
    let empty_header = empty_parts.add_part(PartKind::Header, vec![para_block(Paragraph::new())]);
    let empty_footer = empty_parts.add_part(PartKind::Footer, vec![para_block(Paragraph::new())]);
    empty_parts.last_section.headers.default = Some(empty_header);
    empty_parts.last_section.footers.default = Some(empty_footer);
    let empty_parts_reopened = libreoffice_round_trip(&empty_parts, root, "empty-parts");
    assert_eq!(empty_parts_reopened.last_section.header, 36.0);
    assert_eq!(empty_parts_reopened.last_section.footer, 36.0);
}

#[test]
#[ignore = "requires LibreOffice; run explicitly to check external-editor round trips"]
fn libreoffice_round_trip_keeps_arabic_book_features_and_exposes_real_losses() {
    let root = std::env::temp_dir().join(format!("astroword-lo-regression-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temporary test directory");
    let _cleanup = TempDir(root.clone());

    let session = arabic_book_fixture();
    let reopened = libreoffice_round_trip(&session.doc, &root, "book");
    assert_arabic_layout_and_body(&reopened);
    assert_note_layers_survive(&reopened);
    assert_static_index_behavior(&reopened);
    assert_header_footer_spacing_round_trips(&root);
}
