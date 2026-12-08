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

/// `2:255` (also `2 255`, `2-255`) as (sura, ayah).
pub fn parse_reference(s: &str) -> Option<(u16, u16)> {
    let cleaned: String = s.chars().map(|c| if c.is_ascii_digit() { c } else { ' ' }).collect();
    let mut it = cleaned.split_whitespace().filter_map(|n| n.parse::<u16>().ok());
    let (sura, ayah) = (it.next()?, it.next()?);
    (sura >= 1 && sura <= SURA_COUNT && ayah >= 1).then_some((sura, ayah))
}

/// `n` in the Arabic-Indic digits Arabic books number with (255 -> ٢٥٥).
pub fn arabic_digits(n: u16) -> String {
    const DIGITS: [char; 10] = ['٠', '١', '٢', '٣', '٤', '٥', '٦', '٧', '٨', '٩'];
    n.to_string().chars().map(|c| DIGITS[c.to_digit(10).unwrap_or(0) as usize]).collect()
}

/// The verse's citation as the book prints it: ﴿البقرة: ٢٥٥﴾.
pub fn reference_text(v: &Verse) -> String {
    format!("﴿{}: {}﴾", v.sura_name, arabic_digits(v.ayah))
}

/// What an insert puts in the document: the vocalized text, then its citation.
pub fn insert_text(v: &Verse) -> String {
    format!("{} {}", v.text, reference_text(v))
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
        assert_eq!(v.text, "ٱللَّهُ لَآ إِلَٰهَ إِلَّا هُوَ ٱلْحَىُّ ٱلْقَيُّومُ لَا تَأْخُذُهُۥ سِنَةٌ وَلَا نَوْمٌ لَّهُۥ مَا فِى ٱلسَّمَٰوَٰتِ وَمَا فِى ٱلْأَرْضِ مَن ذَا ٱلَّذِى يَشْفَعُ عِندَهُۥٓ إِلَّا بِإِذْنِهِۦ يَعْلَمُ مَا بَيْنَ أَيْدِيهِمْ وَمَا خَلْفَهُمْ وَلَا يُحِيطُونَ بِشَىْءٍ مِّنْ عِلْمِهِۦٓ إِلَّا بِمَا شَآءَ وَسِعَ كُرْسِيُّهُ ٱلسَّمَٰوَٰتِ وَٱلْأَرْضَ وَلَا يَـُٔودُهُۥ حِفْظُهُمَا وَهُوَ ٱلْعَلِىُّ ٱلْعَظِيمُ");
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
        assert_eq!(parse_reference("0:1"), None);
        assert_eq!(parse_reference("115:1"), None);
        assert_eq!(parse_reference("junk"), None);
        assert_eq!(arabic_digits(255), "٢٥٥");
        assert_eq!(arabic_digits(1), "١");
        let v = verse(2, 255).unwrap();
        assert_eq!(reference_text(&v), "﴿البقرة: ٢٥٥﴾");
        assert!(insert_text(&v).starts_with(v.text));
        assert!(insert_text(&v).ends_with("٢٥٥﴾"));
    }
}
