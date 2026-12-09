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
        d.insert_object(&Pos::body(0, 3), InlineObject::NoteRef { kind: NoteKind::Footnote, id, custom: String::new() }, &Default::default())
            .unwrap();
        let l = lay(&d);
        let counts = body_lines(&l);
        assert!(counts.iter().sum::<usize>() > 0, "no body lines on any page (rtl {rtl}), pages: {counts:?}");
        assert!(counts[0] > 0, "the first page has no body lines (rtl {rtl}), pages: {counts:?}");
    }
}
