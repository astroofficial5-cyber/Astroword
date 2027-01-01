# Astroword acceptance — three layers (green-baseline d2e0004bf)
Generated locally from the pdf crate test document (academic_note_document): 17x24cm (481.89x680.31pt), RTL section, ordinary stream 0 + streams 1/2/3 (شرح المحقق upperRoman start 7, تخريج الحديث decimal start 11, فروق النسخ lowerRoman start 3), 8 footnotes (2 per stream), separators per stream, index registry entries (ayah + hadith).
- DOCX: sample-17x24-three-layers.docx — validate PASS
- PDF: sample-17x24-three-layers.pdf — see pdfinfo/pdftotext in run log
- Tests this run: bookkit 21/21, wordcraft-docx 481 (17+463+1), wordcraft-pdf 127/127, layer tests 2/2, xtask assets 1546/1546, xtask layers OK (22 crates), CLI smoke wordcraft-cli 0.20.1
- Note: debug `cargo build -p wordcraft-cli` timed out at 240s under parallel test load; release binary prebuilt and working.
