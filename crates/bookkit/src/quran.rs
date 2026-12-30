//! The Quran text, parsed from the Tanzil Uthmani file and stored byte-for-byte.
//!
//! The text is never normalised, trimmed or otherwise rewritten: a verse comes back exactly as
//! the source file wrote it. The only things `parse` strips are a leading BOM and the line
//! terminator.

/// Why a Quran text file could not be accepted.
#[derive(Debug, PartialEq)]
pub enum QuranError {
    /// The line is not `surah|ayah|text`. The line number is 1-based, counting every line read.
    Format { line: usize },
    /// The suras or the ayahs inside a sura are not consecutive from 1.
    Order { line: usize },
    /// The file does not hold 6236 ayahs.
    TotalAyahs { found: usize },
    /// The file does not hold 114 suras.
    SurahCount { found: usize },
}

/// The parsed text: one `Vec` of ayah texts per sura, in order.
#[derive(Debug, Default, PartialEq)]
pub struct Quran {
    suras: Vec<Vec<String>>,
}

impl Quran {
    /// Reads a Tanzil text file: one `surah|ayah|text` line per ayah, `#` lines skipped.
    pub fn parse(src: &str) -> Result<Quran, QuranError> {
        let src = src.strip_prefix('\u{FEFF}').unwrap_or(src);
        let mut suras: Vec<Vec<String>> = Vec::new();
        let mut total = 0usize;

        for (i, raw) in src.lines().enumerate() {
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            if line.trim().is_empty() || line.starts_with('#') {
                continue;
            }
            let mut parts = line.splitn(3, '|');
            let (Some(sura), Some(ayah), Some(text)) = (parts.next(), parts.next(), parts.next()) else {
                return Err(QuranError::Format { line: i + 1 });
            };
            if text.trim().is_empty() {
                return Err(QuranError::Format { line: i + 1 });
            }
            let (Ok(sura), Ok(ayah)) = (sura.trim().parse::<usize>(), ayah.trim().parse::<usize>()) else {
                return Err(QuranError::Format { line: i + 1 });
            };
            if sura == 0 || sura > suras.len() + 1 {
                return Err(QuranError::Order { line: i + 1 });
            }
            if sura == suras.len() + 1 {
                suras.push(Vec::new());
            }
            let Some(slot) = suras.get_mut(sura - 1) else {
                return Err(QuranError::Order { line: i + 1 });
            };
            if ayah != slot.len() + 1 {
                return Err(QuranError::Order { line: i + 1 });
            }
            slot.push(text.to_string());
            total += 1;
        }

        if suras.len() != 114 {
            return Err(QuranError::SurahCount { found: suras.len() });
        }
        if suras.iter().any(|s| s.is_empty()) {
            return Err(QuranError::SurahCount { found: suras.len() });
        }
        if total != 6236 {
            return Err(QuranError::TotalAyahs { found: total });
        }
        Ok(Quran { suras })
    }

    /// How many suras the text holds (114 for a complete file).
    pub fn surah_count(&self) -> u16 {
        u16::try_from(self.suras.len()).unwrap_or(u16::MAX)
    }

    /// How many ayahs the text holds in total (6236 for a complete file).
    pub fn total_ayahs(&self) -> usize {
        self.suras.iter().map(Vec::len).sum()
    }

    /// How many ayahs sura `surah` (1-based) holds, or `None` when there is no such sura.
    pub fn ayah_count(&self, surah: u16) -> Option<u16> {
        let s = self.suras.get(usize::from(surah.checked_sub(1)?))?;
        u16::try_from(s.len()).ok()
    }

    /// The text of ayah `ayah` (1-based) of sura `surah`, exactly as the file wrote it.
    pub fn ayah_text(&self, surah: u16, ayah: u16) -> Option<&str> {
        let s = self.suras.get(usize::from(surah.checked_sub(1)?))?;
        s.get(usize::from(ayah.checked_sub(1)?)).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = include_str!("../../../assets/quran/quran-uthmani.txt");

    #[test]
    fn the_whole_file_parses() {
        let q = Quran::parse(TEXT).expect("the Tanzil file parses");
        assert_eq!(q.surah_count(), 114);
        assert_eq!(q.total_ayahs(), 6236);
        assert_eq!(q.ayah_count(1), Some(7));
        assert_eq!(q.ayah_count(2), Some(286));
        assert_eq!(q.ayah_count(114), Some(6));
    }

    #[test]
    fn a_verse_is_returned_verbatim() {
        let q = Quran::parse(TEXT).expect("parses");
        let line = TEXT.lines().find(|l| l.starts_with("2|255|")).expect("the Ayat al-Kursi line is in the file");
        let want = line.splitn(3, '|').nth(2).expect("three fields");
        assert_eq!(q.ayah_text(2, 255), Some(want));
    }

    #[test]
    fn out_of_range_is_none() {
        let q = Quran::parse(TEXT).expect("parses");
        assert_eq!(q.ayah_text(0, 1), None);
        assert_eq!(q.ayah_text(115, 1), None);
        assert_eq!(q.ayah_text(1, 0), None);
        assert_eq!(q.ayah_text(1, 8), None);
        assert_eq!(q.ayah_count(0), None);
        assert_eq!(q.ayah_count(115), None);
    }

    #[test]
    fn a_broken_line_is_rejected() {
        assert_eq!(Quran::parse("1|1|بسم الله\nnonsense\n"), Err(QuranError::Format { line: 2 }));
        assert_eq!(Quran::parse("2|1|بسم الله\n"), Err(QuranError::Order { line: 1 }));
        assert!(matches!(Quran::parse(""), Err(QuranError::SurahCount { .. })));
    }

    #[test]
    fn an_empty_ayah_text_is_rejected() {
        let mut lines = TEXT.lines().collect::<Vec<_>>();
        lines[0] = "1|1|  ";
        let src = lines.join("\n");
        assert_eq!(Quran::parse(&src), Err(QuranError::Format { line: 1 }));
    }

    #[test]
    fn a_bom_is_ignored() {
        let src = format!("\u{FEFF}{TEXT}");
        assert!(Quran::parse(&src).is_ok());
    }
}
