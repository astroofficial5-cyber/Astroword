# Quran text attribution

`quran-uthmani.txt` is the Tanzil Quran text, Uthmani (Hafs) orthography, version 1.1,
downloaded from https://tanzil.net unmodified: 114 suras, 6236 ayahs, one ayah per line as
`sura|ayah|text`.

- Source: Tanzil Project, https://tanzil.net
- Licence: Creative Commons Attribution 3.0 (CC BY 3.0), https://creativecommons.org/licenses/by/3.0/
- Terms of use require the text to stay unmodified and the source to be credited with a link.
- `quran-data.xml` is the matching Tanzil metadata file (sura names and ayah counts), used to
  verify the text: every sura's line count in `quran-uthmani.txt` equals its `ayas` attribute,
  and the total is 6236.

Verification performed on 2026-12-08: 114 suras, 6236 ayahs, 0 sura mismatches against
`quran-data.xml`. Byte size 1,370,878, identical to the copy used in the earlier session.
