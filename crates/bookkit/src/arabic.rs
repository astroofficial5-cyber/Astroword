//! Arabic text utilities without external dependencies.

/// Returns `true` if the character `c` is an Arabic diacritic (tashkeel).
pub fn is_tashkeel(c: char) -> bool {
    matches!(
        c,
        '\u{0610}'..='\u{061A}' // Arabic combining marks
            | '\u{064B}'..='\u{065F}' // harakat, tanween, shadda, sukun, madda and the hamza marks
            | '\u{0670}'        // superscript (dagger) alef
            | '\u{06D6}'..='\u{06ED}' // Quranic annotation signs: waqf, sajda, small high marks
            | '\u{0898}'..='\u{089F}' // Arabic small high marks
            | '\u{08CA}'..='\u{08E1}' // extended Arabic Quranic marks
            | '\u{08E3}'..='\u{08FF}' // extended Arabic Quranic and combining marks
            | '\u{10EFD}'..='\u{10EFF}' // Arabic combining marks supplement
    )
}

/// Returns a new `String` with all Arabic diacritics removed from `s`.
pub fn strip_tashkeel(s: &str) -> String {
    s.chars().filter(|&c| !is_tashkeel(c) && c != '\u{0640}').collect()
}

/// Normalizes Arabic text for sorting:
/// 1. Removes diacritics.
/// 2. Normalizes certain letters:
///    - أ, إ, آ → ا
///    - ٱ → ا
///    - ى → ي
///    - ة → ه
/// 3. Collapses consecutive whitespace into a single space and trims edges.
pub fn sort_key(s: &str) -> String {
    // Step 1: strip diacritics.
    let without_tashkeel = strip_tashkeel(s);

    // Step 2: character normalization.
    let normalized: String = without_tashkeel
        .chars()
        .map(|c| match c {
            'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
            'ى' => 'ي',
            'ة' => 'ه',
            other => other,
        })
        .collect();

    // Step 3: collapse whitespace and trim.
    normalized.split_whitespace().collect::<Vec<&str>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_is_tashkeel() {
        assert!(is_tashkeel('\u{064B}')); // FATHATAN
        assert!(is_tashkeel('\u{0652}')); // SUKUN
        assert!(!is_tashkeel('ا'));
        assert!(!is_tashkeel('a'));
    }

    #[test]
    fn test_strip_tashkeel() {
        let original = "اَلْعَرَبِيَّةُ";
        let expected = "العربية";
        assert_eq!(strip_tashkeel(original), expected);
    }

    #[test]
    fn extended_quranic_marks_do_not_change_arabic_sort_keys() {
        for mark in ['\u{0611}', '\u{0898}', '\u{08D2}', '\u{08F0}', '\u{10EFD}'] {
            assert!(is_tashkeel(mark));
            assert_eq!(sort_key(&format!("س{mark}ا")), sort_key("سا"));
        }
    }

    #[test]
    fn test_sort_key_basic_equality() {
        let a = sort_key("أحمد");
        let b = sort_key("احمد");
        let c = sort_key("أَحْمَد");
        assert_eq!(a, b);
        assert_eq!(b, c);
    }

    #[test]
    fn test_sort_key_normalization() {
        // ة → ه, ى → ي, أ/إ/آ → ا
        let input = "آية ة";
        let expected = "ايه ه";
        assert_eq!(sort_key(input), expected);
        assert_eq!(sort_key("ٱلرحمن"), sort_key("الرحمن"));
    }

    #[test]
    fn test_sort_key_whitespace() {
        let input = "  س   لام   ";
        let expected = "س لام";
        assert_eq!(sort_key(input), expected);
    }
}
