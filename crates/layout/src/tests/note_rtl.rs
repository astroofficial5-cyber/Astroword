//! A footnote must leave the body text on the page, in both directions: the book is matn first.

use super::*;
use wordcraft_doc::para::{InlineObject, NoteKind};
use wordcraft_doc::props::ParaProps;
use wordcraft_doc::{PartKind, Pos, StoryRef, para_block};

fn body_lines(l: &DocLayout) -> Vec<usize> {
    let mut out = Vec::new();
    for (i, p) in l.pages.iter().enumerate() {
        let n = p.items.iter().filter(|it| matches!(it, Placed::Lines { story: StoryRef::Body, .. })).count();
        out.push(n);
        let _ = i;
    }
    out
}

#[test]
fn a_footnote_keeps_the_body_on_the_page() {
    for rtl in [false, true] {
        let mut d = Document::from_text("بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ");
        if rtl {
            let at = Pos::body(0, 0);
            d.format_paragraphs(&at, &at, &|p: &mut ParaProps| p.bidi = Some(true)).unwrap();
        }
        let note = Paragraph::with_text("١ التخريج", Default::default());
        let id = d.add_part(PartKind::Footnote, vec![para_block(note)]);
        d.insert_object(&Pos::body(0, 2), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default())
            .unwrap();
        let l = lay(&d);
        let counts = body_lines(&l);
        assert!(counts.iter().sum::<usize>() > 0, "no body lines on any page (rtl {rtl}), pages: {counts:?}");
        assert!(counts[0] > 0, "the first page has no body lines (rtl {rtl}), pages: {counts:?}");
    }
}

#[test]
fn an_explicit_ltr_footnote_stays_ltr_in_an_rtl_section() {
    crate::test_fonts();
    let mut d = Document::from_text("متن عربي.");
    d.last_section.rtl = true;

    let mut citation = Paragraph::with_text("Al-Bukhari, Sahih 1:23", Default::default());
    citation.props.bidi = Some(false);
    let id = d.add_part(PartKind::Footnote, vec![para_block(citation)]);
    d.insert_object(&Pos::body(0, 0), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default()).unwrap();

    let l = lay(&d);
    let rtl = l.pages[0]
        .items
        .iter()
        .find_map(|it| match it {
            Placed::Lines { story: StoryRef::Part(s), para, .. } if *s == id => para.lines.first().map(|line| line.rtl),
            _ => None,
        })
        .expect("the citation footnote's line");
    assert!(!rtl, "an explicitly LTR citation stays left to right in an RTL section");
}

#[test]
fn a_stream_heading_uses_the_direction_of_the_section_it_appears_in() {
    crate::test_fonts();
    use wordcraft_doc::section::{SectionProps, SectionStart};

    let mut d = Document::from_text("First section\nالقسم الثاني");
    if let Some(wordcraft_doc::Block::Para(first)) = d.body.get_mut(0).map(std::sync::Arc::make_mut) {
        first.section = Some(Box::new(SectionProps { start: SectionStart::NextPage, rtl: false, ..Default::default() }));
    }
    d.last_section = SectionProps { start: SectionStart::Continuous, rtl: true, ..Default::default() };
    d.note_streams.insert(1, wordcraft_doc::NoteStream { name: "عنوان التخريج".into(), ..Default::default() });
    let id = d.add_part(PartKind::Footnote, vec![para_block(Paragraph::with_text("شرح", Default::default()))]);
    d.parts.get_mut(&id).unwrap().stream = 1;
    d.insert_object(&Pos::body(1, 0), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default()).unwrap();

    let l = lay(&d);
    let heading_rtl = l
        .pages
        .iter()
        .flat_map(|page| &page.items)
        .find_map(|it| match it {
            Placed::Lines { story, para, .. } if *story == crate::DECOR_STORY => para.lines.first().map(|line| line.rtl),
            _ => None,
        })
        .expect("the stream heading's line");
    assert!(heading_rtl, "the stream heading in the second, RTL section was laid out LTR");
}
