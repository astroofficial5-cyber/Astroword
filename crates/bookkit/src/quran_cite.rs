use crate::quran::Quran;

/// Reference to a specific verse in the Qur'an.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VerseRef {
    pub surah: u16,
    pub ayah: u16,
}

/// Parses a string like `2:255` or `٢:٢٥٥` into a `VerseRef`.
/// Returns `None` if the format is invalid.
pub fn parse_ref(s: &str) -> Option<VerseRef> {
    // split exactly once on ':'; surrounding spaces are common in typed references.
    let (surah_part, ayah_part) = s.trim().split_once(':')?;
    let (surah_part, ayah_part) = (surah_part.trim(), ayah_part.trim());
    if surah_part.is_empty() || ayah_part.is_empty() {
        return None;
    }

    // helper to parse a digit string (Arabic-Indic, Persian, or ASCII) into u16
    fn parse_number(num_str: &str) -> Option<u16> {
        let mut value: u16 = 0;
        for ch in num_str.chars() {
            let digit = match ch {
                '0'..='9' => (ch as u8 - b'0') as u16,
                '٠'..='٩' => (ch as u32 - 0x660) as u16, // Arabic‑Indic digits
                '۰'..='۹' => (ch as u32 - 0x6f0) as u16, // Persian digits
                _ => return None,
            };
            // overflow check (unlikely for Qur'an verses)
            value = value.checked_mul(10)?.checked_add(digit)?;
        }
        Some(value)
    }

    let surah = parse_number(surah_part)?;
    let ayah = parse_number(ayah_part)?;
    Some(VerseRef { surah, ayah })
}

/// Errors that can occur while citing a verse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CiteError {
    SurahOutOfRange(u16),
    AyahOutOfRange { surah: u16, ayah: u16 },
}

/// Validates that a `VerseRef` exists inside the given `Quran`.
pub fn validate(q: &Quran, r: VerseRef) -> Result<(), CiteError> {
    let max_surah = q.surah_count();
    if r.surah == 0 || r.surah > max_surah {
        return Err(CiteError::SurahOutOfRange(r.surah));
    }

    // Assume `ayah_count` returns the number of ayahs in a surah,
    // or `None` if the surah is empty/invalid.
    let max_ayah = match q.ayah_count(r.surah) {
        Some(cnt) => cnt,
        None => return Err(CiteError::AyahOutOfRange { surah: r.surah, ayah: r.ayah }),
    };

    if r.ayah == 0 || r.ayah > max_ayah {
        return Err(CiteError::AyahOutOfRange { surah: r.surah, ayah: r.ayah });
    }

    Ok(())
}

/// The result of a citation request.
#[derive(Debug, Clone, PartialEq)]
pub struct Citation {
    pub text: String,
    pub surah_name: String,
    pub ayah: u16,
}

/// Retrieves a citation for the given verse reference.
/// `surah_name` is supplied by the caller (e.g., from a lookup table).
pub fn cite(q: &Quran, r: VerseRef, surah_name: &str) -> Result<Citation, CiteError> {
    validate(q, r)?;

    // Assume `ayah_text` returns `Option<String>` with the verse text.
    let text = match q.ayah_text(r.surah, r.ayah) {
        Some(t) => t.to_string(),
        None => {
            // Treat missing text as an ayah‑range error.
            return Err(CiteError::AyahOutOfRange { surah: r.surah, ayah: r.ayah });
        }
    };

    Ok(Citation { text, surah_name: surah_name.to_string(), ayah: r.ayah })
}

/// Converts an Arabic‑Indic digit to its Unicode counterpart.
fn to_hindi_digit(d: u8) -> char {
    // Arabic‑Indic digits start at U+0660.
    char::from_u32(0x0660 + d as u32).unwrap_or('?')
}

/// Formats a `Citation` as:
/// ﴿<text>﴾ (سورة <surah_name>: <ayah in Hindi digits>)
pub fn format_reference(c: &Citation) -> String {
    // Convert ayah number to Hindi digits.
    let mut hindi = String::new();
    let mut n = c.ayah;
    if n == 0 {
        hindi.push(to_hindi_digit(0));
    } else {
        let mut digits = Vec::new();
        while n > 0 {
            digits.push((n % 10) as u8);
            n /= 10;
        }
        for d in digits.iter().rev() {
            hindi.push(to_hindi_digit(*d));
        }
    }

    format!("﴿{}﴾ (سورة {}: {})", c.text, c.surah_name, hindi)
}

#[cfg(test)]
mod tests {
    use super::{VerseRef, parse_ref};

    #[test]
    fn parses_ascii_arabic_and_persian_digits() {
        assert_eq!(parse_ref("2:255"), Some(VerseRef { surah: 2, ayah: 255 }));
        assert_eq!(parse_ref("٢:٢٥٥"), Some(VerseRef { surah: 2, ayah: 255 }));
        assert_eq!(parse_ref("۲:۲۵۵"), Some(VerseRef { surah: 2, ayah: 255 }));
    }

    #[test]
    fn trims_space_but_rejects_malformed_numbers() {
        assert_eq!(parse_ref(" ۲ : ۲۵۵ "), Some(VerseRef { surah: 2, ayah: 255 }));
        assert_eq!(parse_ref("2:255:1"), None);
        assert_eq!(parse_ref("2:255x"), None);
        assert_eq!(parse_ref(":255"), None);
        assert_eq!(parse_ref("2:"), None);
    }
}
