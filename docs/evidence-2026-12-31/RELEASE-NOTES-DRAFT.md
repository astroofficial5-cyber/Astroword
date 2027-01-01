# Astroword v0.20.1 — release notes (DRAFT, local only, not published)

Fork of WordCraft for academic Arabic book production. Final code hash:
`2952e48055c44fe62c831d082a964e33cb9f4a8c` (main = green-baseline,
fast-forward). Local tag `v0.20.1` points at this hash and has NOT been
pushed. No GitHub Release has been created.

## Highlights

- 17×24 cm page size preset with mirrored-margin defaults.
- Multilayer footnotes: ordinary stream plus three named academic layers
  (شرح المحقق، تخريج الحديث، فروق النسخ) with independent numbering and
  separators; DOCX round-trip preserved.
- Quran verse insertion (embedded Uthmani text, Amiri) and hadith
  insertion with index entries; automatic index registry
  (ayah/hadith/alam/topic) saved in custom XML.
- PDF export at exact 17×24 cm page size.
- Owner-supplied app icon (golden A on crescent, 2027-01-01); legacy SVG
  master retired to `assets/app-icon/legacy/`; nightly icons reuse the
  same artwork unchanged (no invented recolour).
- Complete asset attribution: 1547/1547 assets documented.

## Verification (real logs in this folder, 2027-01-01)

- `cargo xtask assets`: 1547/1547. `git diff --check`: clean.
- agents test (Printing root cause): 1 passed locally — see `agents-test.log`.
- quranic verse PDF extraction test: 1 passed locally — see `quranic-test.log`.
  NOTE: the same test fails in the CI gate (run 53151498225 on 6b7e1fe4d)
  with reordered extraction. This is unresolved; see REPORT.md.
- nightly icons: `--check` ok; 87 packaging tests OK.
- Acceptance sample caveat: the PDF/DOCX samples were generated from the
  **pdf crate test fixture**, not from the app UI and not from a final
  release build. They show the three-layer model at 17×24cm
  (481.9x680.3pt, markers VII/VIII, 11/12, iii/iv) only.

## Packages (free / unsigned, on the final hash)

- Linux aarch64 tar.gz rebuilt locally on 2952e4805 and smoke-tested
  (unpack + `wordcraft-cli --version`): see SHA256SUMS in
  `target/release-candidate/` (local only).
- Windows x86_64 portable unsigned zip: downloaded from CI run
  53151513409 (**completed/success** on 6b7e1fe4d;
  `astroword-0.20.1-nightly.20270101.12.1.g6b7e1fe4d0c3-windows-x86_64-nightly.unsigned.zip`,
  SHA-256 `990647671dff0134372304868f2ca37d40bd8c153ce126c49fd26dc7326bea60`).
  Caveat: built from 6b7e1fe4d; the delta to 2952e4805 is lint/diagnostic
  only (no app-code change), but a fresh dispatch on 2952e4805 is the
  clean claim for the final hash. The earlier success 52995032148 was on
  d2e0004bf and is not claimed here.
- No code signing in this candidate (signing certificates are paid; left
  untouched per owner instruction). No paid services used.

## Proposed tag

- v0.20.1 (local only; not pushed — publishing needs a separate explicit
  owner decision after the CI items in REPORT.md are resolved)
