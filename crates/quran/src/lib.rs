//! The Quran text an inserted verse comes from: the Tanzil Uthmani text
//! (`assets/quran/quran-uthmani.txt`, one `sura|ayah|text` line per ayah) and its metadata
//! (`assets/quran/quran-data.xml`, the sura names). Both are embedded, so a verse the app
//! inserts is always the asset's own text, never a retyped copy.

/// The Uthmani text, one ayah per line as `sura|ayah|text`.
const TEXT: &str = include_str!("../../../assets/quran/quran-uthmani.txt");
/// Tanzil's metadata: sura names and their ayah counts.
const DATA: &str = include_str!("../../../assets/quran/quran-data.xml");

/// The number of ayahs the embedded text holds.
pub const AYAH_COUNT: usize = 6236;
/// The number of suras the embedded metadata names.
pub const SURA_COUNT: u16 = 114;

/// One ayah: its numbers, its text exactly as the asset has it, and its sura's name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Verse {
    pub sura: u16,
    pub ayah: u16,
    pub text: &'static str,
    pub sura_name: &'static str,
}

/// The ayah `ayah` of sura `sura`, 1-based, or `None` when either number is out of range.
pub fn verse(sura: u16, ayah: u16) -> Option<Verse> {
    if sura == 0 || sura > SURA_COUNT || ayah == 0 {
        return None;
    }
    let text = TEXT.lines().find_map(|line| {
        let mut parts = line.splitn(3, '|');
        let (s, a) = (parts.next()?, parts.next()?);
        let t = parts.next()?;
        (s.trim().parse::<u16>().ok()? == sura && a.trim().parse::<u16>().ok()? == ayah).then_some(t.trim_end_matches('\r'))
    })?;
    Some(Verse { sura, ayah, text, sura_name: sura_name(sura)? })
}

/// The name of sura `sura` as the metadata spells it (البقرة for 2), or `None`.
pub fn sura_name(sura: u16) -> Option<&'static str> {
    let key = format!("<sura index=\"{sura}\"");
    let at = DATA.find(&key)?;
    let rest = DATA.get(at..)?;
    let name_at = rest.find(" name=\"")?;
    let after = rest.get(name_at + 7..)?;
    let end = after.find('"')?;
    after.get(..end)
}

/// How many ayahs sura `sura` has, from the metadata.
pub fn ayah_count(sura: u16) -> Option<u16> {
    let key = format!("<sura index=\"{sura}\"");
    let at = DATA.find(&key)?;
    let rest = DATA.get(at..)?;
    let a = rest.find(" ayas=\"")?;
    let after = rest.get(a + 7..)?;
    let end = after.find('"')?;
    after.get(..end)?.parse().ok()
}

/// Parse an ASCII, Arabic-Indic, or Persian digit as part of a sura or ayah number.
fn parse_reference_number(s: &str) -> Option<u16> {
    if s.is_empty() {
        return None;
    }
    let mut ascii = String::with_capacity(s.len());
    for c in s.chars() {
        let digit = match c {
            '0'..='9' => c,
            '٠'..='٩' => char::from(b'0' + (c as u32 - '٠' as u32) as u8),
            '۰'..='۹' => char::from(b'0' + (c as u32 - '۰' as u32) as u8),
            _ => return None,
        };
        ascii.push(digit);
    }
    ascii.parse().ok()
}

/// A valid `2:255` reference (also `2 255`, `2-255`, or `2–255`) as (sura, ayah), with ASCII,
/// Arabic-Indic, or Persian digits.
pub fn parse_reference(s: &str) -> Option<(u16, u16)> {
    let s = s.trim();
    let (sura, ayah) = if let Some((left, right)) = s.split_once(':') {
        if left.contains('-') || left.contains('–') || right.contains(':') || right.contains('-') || right.contains('–') {
            return None;
        }
        (parse_reference_number(left.trim())?, parse_reference_number(right.trim())?)
    } else if let Some((left, right)) = s.split_once('-') {
        if right.contains(':') || right.contains('-') || right.contains('–') {
            return None;
        }
        (parse_reference_number(left.trim())?, parse_reference_number(right.trim())?)
    } else if let Some((left, right)) = s.split_once('–') {
        if right.contains(':') || right.contains('-') || right.contains('–') {
            return None;
        }
        (parse_reference_number(left.trim())?, parse_reference_number(right.trim())?)
    } else {
        let mut parts = s.split_whitespace();
        let sura = parse_reference_number(parts.next()?)?;
        let ayah = parse_reference_number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        (sura, ayah)
    };
    let max_ayah = ayah_count(sura)?;
    (1..=max_ayah).contains(&ayah).then_some((sura, ayah))
}

/// `n` in the Arabic-Indic digits Arabic books number with (255 -> ٢٥٥).
pub fn arabic_digits(n: u16) -> String {
    const DIGITS: [char; 10] = ['٠', '١', '٢', '٣', '٤', '٥', '٦', '٧', '٨', '٩'];
    n.to_string().chars().map(|c| DIGITS[c.to_digit(10).unwrap_or(0) as usize]).collect()
}

/// The basmala exactly as the asset writes it: ayah 1 of al-Fatiha, where it is a numbered ayah.
/// Nothing here composes it; these are the asset's own characters.
pub fn basmala() -> &'static str {
    match verse(1, 1) {
        Some(v) => v.text,
        None => "",
    }
}

/// Whether `c` is an Arabic combining mark (haraka, shadda, sukun, dagger alif, Quranic marks),
/// which carries no letter of its own.
fn is_mark(c: char) -> bool {
    matches!(c as u32,
        0x0610..=0x061A | 0x064B..=0x065F | 0x0670 | 0x06D6..=0x06ED | 0x08D3..=0x08FF)
}

/// The letters `s` is built on, with the byte index of each, ignoring the marks over and under it.
fn letters(s: &str) -> Vec<(usize, char)> {
    s.char_indices().filter(|&(_, c)| !is_mark(c)).collect()
}

/// The unnumbered basmala a sura's head displays, or `None` when the sura has none of its own.
///
/// The asset merges the basmala into the first ayah of every sura except at-Tawba, so the head is
/// the exact prefix of that ayah, cut where the basmala's letters end. The prefix comes from the
/// ayah itself, not from another sura, because two suras (95 and 97) spell the basmala with a
/// different mark on its first letter, and the book must print what the asset has for that sura.
///
/// al-Fatiha keeps its basmala numbered as ayah 1 and at-Tawba has none, so both give `None`; any
/// ayah other than the first gives `None`, which leaves 27:30's basmala inside its ayah.
pub fn sura_head(v: &Verse) -> Option<&'static str> {
    if v.ayah != 1 || v.sura == 1 || v.sura == 9 {
        return None;
    }
    let want = letters(basmala());
    if want.is_empty() {
        return None;
    }
    let have = letters(v.text);
    if have.len() < want.len() {
        return None;
    }
    if !want.iter().zip(&have).all(|((_, a), (_, b))| a == b) {
        return None;
    }
    // Cut at the next letter after the basmala's, so the cut never falls inside a letter's marks.
    let cut = have.get(want.len()).map_or(v.text.len(), |&(i, _)| i);
    Some(&v.text[..cut])
}

/// The ayah's own text without the sura-head basmala: what follows the head in the same ayah.
pub fn verse_body(v: &Verse) -> &'static str {
    match sura_head(v) {
        Some(head) => v.text[head.len()..].trim_start(),
        None => v.text,
    }
}

/// The verse's citation as the book prints it: ﴿البقرة: ٢٥٥﴾.
pub fn reference_text(v: &Verse) -> String {
    format!("﴿{}: {}﴾", v.sura_name, arabic_digits(v.ayah))
}

/// What an insert puts in the document: the vocalized text, then its citation.
pub fn insert_text(v: &Verse) -> String {
    format!("{} {}", v.text, reference_text(v))
}

/// What an insert puts in the document when the sura's head basmala is printed above the verse:
/// the ayah's own text (the head's words are not repeated), then its citation.
pub fn insert_body_text(v: &Verse) -> String {
    format!("{} {}", verse_body(v), reference_text(v))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_verse_is_the_assets_own_text() {
        let v = verse(1, 1).unwrap();
        assert_eq!(v.text, "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ");
        assert_eq!(v.sura_name, "الفاتحة");
    }

    #[test]
    fn the_longest_verse_comes_from_the_asset_verbatim() {
        let v = verse(2, 255).unwrap();
        assert_eq!(
            v.text,
            "ٱللَّهُ لَآ إِلَٰهَ إِلَّا هُوَ ٱلْحَىُّ ٱلْقَيُّومُ لَا تَأْخُذُهُۥ سِنَةٌ وَلَا نَوْمٌ لَّهُۥ مَا فِى ٱلسَّمَٰوَٰتِ وَمَا فِى ٱلْأَرْضِ مَن ذَا ٱلَّذِى يَشْفَعُ عِندَهُۥٓ إِلَّا بِإِذْنِهِۦ يَعْلَمُ مَا بَيْنَ أَيْدِيهِمْ وَمَا خَلْفَهُمْ وَلَا يُحِيطُونَ بِشَىْءٍ مِّنْ عِلْمِهِۦٓ إِلَّا بِمَا شَآءَ وَسِعَ كُرْسِيُّهُ ٱلسَّمَٰوَٰتِ وَٱلْأَرْضَ وَلَا يَـُٔودُهُۥ حِفْظُهُمَا وَهُوَ ٱلْعَلِىُّ ٱلْعَظِيمُ"
        );
        assert_eq!(v.sura_name, "البقرة");
        assert!(v.text.chars().count() > 100);
    }

    #[test]
    fn every_sura_is_named_and_counted() {
        let mut total = 0usize;
        for sura in 1..=SURA_COUNT {
            let name = sura_name(sura).unwrap_or_else(|| panic!("sura {sura} has no name"));
            assert!(!name.is_empty());
            let n = ayah_count(sura).unwrap_or_else(|| panic!("sura {sura} has no ayah count"));
            assert!(n > 0);
            assert!(verse(sura, n).is_some(), "sura {sura} ayah {n} missing");
            assert!(verse(sura, n + 1).is_none(), "sura {sura} has more than {n} ayahs");
            total += usize::from(n);
        }
        assert_eq!(total, AYAH_COUNT);
    }

    #[test]
    fn the_basmala_is_the_assets_own_verse_text() {
        assert_eq!(basmala(), verse(1, 1).unwrap().text);
        assert!(basmala().starts_with('ب'));
    }

    #[test]
    fn a_sura_head_is_the_assets_own_prefix() {
        assert_eq!(sura_head(&verse(1, 1).unwrap()), None);
        assert_eq!(sura_head(&verse(9, 1).unwrap()), None);
        assert_eq!(sura_head(&verse(2, 255).unwrap()), None);
        assert_eq!(sura_head(&verse(27, 30).unwrap()), None);
        let two = verse(2, 1).unwrap();
        assert_eq!(sura_head(&two), Some(basmala()));
        assert_eq!(verse_body(&two), "الٓمٓ");
        for sura in [95u16, 97] {
            let v = verse(sura, 1).unwrap();
            let head = sura_head(&v).expect("a head");
            assert!(v.text.starts_with(head));
            assert_ne!(head, basmala(), "sura {sura} has its own spelling");
            assert!(!verse_body(&v).is_empty());
        }
        // The ayah's own text follows the head: it starts at the head's end and no longer starts
        // with the basmala's first letter. Written as a property, not a typed verse, because a
        // retyped Arabic literal is exactly the mistake this function exists to avoid.
        let one12 = verse(112, 1).unwrap();
        let head = sura_head(&one12).unwrap();
        let body = verse_body(&one12);
        assert_eq!(one12.text.trim_start_matches(head).trim_start(), body);
        assert!(!body.starts_with('ب'), "the head was not cut off: {body}");
    }

    #[test]
    fn every_sura_head_is_a_real_prefix_of_its_own_first_ayah() {
        for sura in 1..=SURA_COUNT {
            let v = verse(sura, 1).unwrap();
            match sura_head(&v) {
                Some(head) => {
                    assert!(v.text.starts_with(head), "sura {sura}");
                    assert!(letters(head).len() == letters(basmala()).len(), "sura {sura}");
                    assert!(!verse_body(&v).is_empty(), "sura {sura} lost its ayah text");
                }
                None => assert!(sura == 1 || sura == 9, "sura {sura} has no head"),
            }
        }
    }

    #[test]
    fn out_of_range_numbers_are_refused() {
        assert!(verse(0, 1).is_none());
        assert!(verse(115, 1).is_none());
        assert!(verse(1, 0).is_none());
        assert!(verse(1, 8).is_none());
        assert!(sura_name(0).is_none());
        assert!(sura_name(115).is_none());
    }

    #[test]
    fn references_parse_and_print() {
        assert_eq!(parse_reference("2:255"), Some((2, 255)));
        assert_eq!(parse_reference("2 255"), Some((2, 255)));
        assert_eq!(parse_reference("114-6"), Some((114, 6)));
        assert_eq!(parse_reference("2–255"), Some((2, 255)));
        assert_eq!(parse_reference("٢–٢٥٥"), Some((2, 255)));
        assert_eq!(parse_reference("2 : 255"), Some((2, 255)));
        assert_eq!(parse_reference("٢:٢٥٥"), Some((2, 255)));
        assert_eq!(parse_reference("۲ ۲۵۵"), Some((2, 255)));
        assert_eq!(parse_reference("0:1"), None);
        assert_eq!(parse_reference("115:1"), None);
        assert_eq!(parse_reference("junk"), None);
        assert_eq!(parse_reference("2abc255"), None);
        assert_eq!(parse_reference("2:255xyz"), None);
        assert_eq!(parse_reference("2:255:1"), None);
        assert_eq!(parse_reference("2–255–1"), None);
        assert_eq!(parse_reference("2–255-1"), None);
        assert_eq!(parse_reference("2-255–1"), None);
        assert_eq!(parse_reference("2 255 1"), None);
        assert_eq!(arabic_digits(255), "٢٥٥");
        assert_eq!(arabic_digits(1), "١");
        let v = verse(2, 255).unwrap();
        assert_eq!(reference_text(&v), "﴿البقرة: ٢٥٥﴾");
        assert!(insert_text(&v).starts_with(v.text));
        assert!(insert_text(&v).ends_with("٢٥٥﴾"));
    }

    #[test]
    fn references_reject_ayah_numbers_outside_the_sura() {
        assert_eq!(parse_reference("2:286"), Some((2, 286)));
        assert_eq!(parse_reference("2:287"), None);
        assert_eq!(parse_reference("1:7"), Some((1, 7)));
        assert_eq!(parse_reference("1:8"), None);
        assert_eq!(parse_reference("114:6"), Some((114, 6)));
        assert_eq!(parse_reference("114:7"), None);
    }
}
