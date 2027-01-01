# Astroword v0.20.1 — release notes (DRAFT, local only, not published)

Fork of WordCraft for academic Arabic book production. Commit: d2e0004bfab295746e1cd9b7558ab21421b71360 (main = green-baseline, fast-forward merged).

## Highlights
- 17×24 cm page size preset with mirrored-margin defaults.
- Multilayer footnotes: ordinary stream plus three named academic layers (شرح المحقق، تخريج الحديث، فروق النسخ) with independent numbering and separators; DOCX round-trip preserved.
- Quran verse insertion (embedded Uthmani text, Amiri) and hadith insertion with index entries; automatic index registry (ayah/hadith/alam/topic) saved in custom XML.
- PDF export at exact 17×24 cm page size; Linux tarball built and smoke-tested; Windows portable ZIP built unsigned by CI (run 52995032148, success).
- Complete asset attribution: 1546/1546 assets documented.

## Verification (this commit)
- bookkit 21/21; wordcraft-docx 481; wordcraft-pdf 127/127; cargo xtask assets 1546/1546; cargo xtask layers OK (22 crates).
- Acceptance sample: target/acceptance-three-layers/ (PDF 1 page, 481.9x680.3pt, layers VII/VIII, 11/12, iii/iv).

## Packages (free / unsigned)
- Linux aarch64 tar.gz and Windows x86_64 portable unsigned zip — see SHA256SUMS.txt.
- No code signing in this candidate (signing certificates are paid; left untouched per owner instruction).

## Proposed tag
- v0.20.1 (local only in this round; not pushed)
