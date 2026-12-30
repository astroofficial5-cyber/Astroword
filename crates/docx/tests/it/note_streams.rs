//! A document with no note streams: the stream fields are inert and nothing is written for them.

/// An ordinary document (no notes at all) round trips with no streams and no stream part.
#[test]
fn a_document_without_notes_has_no_streams() {
    let doc = wordcraft_doc::Document::from_text("Alpha\nBeta");
    let bytes = wordcraft_docx::write(&doc).expect("write");
    let back = wordcraft_docx::read(&bytes).expect("read");
    assert!(back.note_streams.is_empty(), "no stream definitions may appear");
    assert!(back.parts.values().all(|p| p.stream == 0), "every part is in stream 0");
    assert!(!back.passthrough.keys().any(|k| k.to_ascii_lowercase().contains("astrowordindexes")));
}

/// A document carrying a footnote part writes no stream definition for it: stream 0 is not
/// written down, it is the absence of one, and the round trip leaves it absent.
///
/// (An unreferenced footnote part is not written at all, which is existing behaviour and not
/// this change: a note survives because something in the text points at it.)
#[test]
fn a_stream_zero_note_writes_no_stream_definition() {
    let mut doc = wordcraft_doc::Document::from_text("Alpha");
    let Some(id) = wordcraft_doc::free_id(doc.parts.keys().max().copied(), doc.parts.keys().copied(), 100) else { panic!("no free part id") };
    let note = wordcraft_doc::para_block(wordcraft_doc::Paragraph::with_text("note text", Default::default()));
    doc.parts.insert(id, wordcraft_doc::Part { kind: wordcraft_doc::PartKind::Footnote, blocks: vec![note], body: Default::default(), stream: 0 });
    let bytes = wordcraft_docx::write(&doc).expect("write");
    let back = wordcraft_docx::read(&bytes).expect("read");
    assert!(back.note_streams.is_empty(), "stream 0 is never written as a definition");
    assert_eq!(back.note_stream_of(id), 0);
}

/// A part that names a stream the document does not define counts as stream 0, never as a phantom.
#[test]
fn an_undefined_stream_is_normalized_to_zero() {
    let mut doc = wordcraft_doc::Document::from_text("Alpha");
    let Some(id) = wordcraft_doc::free_id(doc.parts.keys().max().copied(), doc.parts.keys().copied(), 100) else { panic!("no free part id") };
    doc.parts.insert(id, wordcraft_doc::Part { kind: wordcraft_doc::PartKind::Footnote, blocks: vec![], body: Default::default(), stream: 3 });
    assert_eq!(doc.note_stream_of(id), 0);
}

/// A note in stream 1 keeps its layer through a real DOCX write and read: the style on its first
/// paragraph names the layer, and the definitions come back from our private part.
#[test]
fn a_stream_keeps_its_layer_through_a_round_trip() {
    use wordcraft_doc::para::NoteKind;
    use wordcraft_doc::section::{NoteProps, NoteRestart, NumFormat};
    use wordcraft_doc::{InlineObject, NoteSeparators, NoteStream, PartKind, Pos};
    let mut doc = wordcraft_doc::Document::from_text("Alpha");
    doc.last_section.rtl = true;
    let mut continuation = wordcraft_doc::Paragraph::new();
    continuation.insert_object(0, InlineObject::note_separator(true), &Default::default()).expect("insert continuation rule");
    let id =
        doc.add_part(PartKind::Footnote, vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::with_text("تخريج الحديث", Default::default()))]);
    if let Some(part) = doc.parts.get_mut(&id) {
        part.stream = 1;
    }
    doc.note_streams.insert(
        1,
        NoteStream {
            name: "تخريج الحديث".into(),
            order: 1,
            props: NoteProps {
                num_fmt: Some(NumFormat::UpperRoman),
                num_start: Some(7),
                num_restart: Some(NoteRestart::EachPage),
                ..Default::default()
            },
            separators: NoteSeparators {
                separator: Some(vec![wordcraft_doc::para_block(wordcraft_doc::Paragraph::with_text("Layer separator", Default::default()))]),
                continuation_separator: Some(vec![wordcraft_doc::para_block(continuation)]),
                ..Default::default()
            },
            ..Default::default()
        },
    );
    doc.insert_object(&Pos::body(0, 0), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default())
        .expect("insert the reference");

    let bytes = wordcraft_docx::write(&doc).expect("write");
    let back = wordcraft_docx::read(&bytes).expect("read");
    assert_eq!(back.note_stream_of(id), 1, "the note is still in stream 1");
    assert_eq!(back.note_streams.get(&1).map(|s| s.name.as_str()), Some("تخريج الحديث"), "the definition came back with it");
    assert_eq!(back.note_streams[&1].props.num_fmt, Some(NumFormat::UpperRoman));
    assert_eq!(back.note_streams[&1].props.num_start, Some(7));
    assert_eq!(back.note_streams[&1].props.num_restart, Some(NoteRestart::EachPage));
    assert_eq!(back.note_streams[&1].separators.separator.as_ref().unwrap()[0].as_para().unwrap().plain_text(), "Layer separator");
    assert_eq!(
        back.note_streams[&1].separators.continuation_separator.as_ref().unwrap()[0].as_para().unwrap().objects[0].as_note_separator(),
        Some(true)
    );
    assert_eq!(back.parts.get(&id).map(|p| p.blocks.len()), Some(1), "and its text");

    // The style the note names is defined in the document, not left dangling, and it carries the
    // layer's name and the document's own direction.
    let style = back.styles.styles.iter().find(|s| s.id == "AstrowordNote1").expect("the layer's style is defined");
    assert_eq!(style.based_on.as_deref(), Some("FootnoteText"), "based on Word's footnote text style");
    assert_eq!(style.name, "تخريج الحديث", "named for the layer, as it shows in Word's gallery");
    assert_eq!(style.para.bidi, Some(true), "and it carries the document's right-to-left direction");
}
