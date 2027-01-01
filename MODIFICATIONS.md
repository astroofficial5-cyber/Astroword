# Modifications

This repository is a modified fork of the upstream project. It is not the
upstream release, and the upstream project does not support it.

Modifications made by the fork's maintainers, December 2026:

- 2027-01-01: replaced the app icon artwork with owner-supplied raster art from `astroword-icon.zip` (SHA-256 `3aca18f5be9326802aa09beee3176180a9b5e4c273da4c22836b74110438cfd1`); stable/nightly icon outputs under `assets/app-icon/` regenerated locally from the supplied 1024px master (and the supplied `.ico` used as-is); provenance in `ATTRIBUTION.md`. Not yet committed — pending owner approval of the artwork.
- Rebranded the application as **Astroword**. The upstream product name and
  logos have been removed from user-facing product branding, including the
  interface, window title, About dialog, CLI version, printed document title,
  packaging display names and web page title. The application icons in
  `assets/app-icon/` use replacement artwork; the upstream logo files under
  `docs/brand/` are removed. The brand licence notice
  `docs/brand/LICENSE-brand.txt` is kept unchanged.
- Files modified for this licence/rebrand condition include
  `apps/wordcraft/src/main.rs`,
  `apps/wordcraft/tests/it/non_utf8_args.rs`,
  `apps/wordcraft/tests/it/control_arg.rs`,
  `apps/wordcraft/tests/it/appimage_env.rs`, `crates/formats/src/latex.rs`,
  `crates/formats/src/tests.rs`, `assets/app-icon/README.md`, `ATTRIBUTION.md`,
  `MODIFICATIONS.md`,
  and the platform icon outputs under `assets/app-icon/`, plus
  `docs/images/review.png`, regenerated with the `Astroword User` comment author.
  Packaging display names and exported-file metadata identify the fork as
  Astroword. Upstream licence and attribution notices remain preserved, as do
  internal identifiers needed for source compatibility and provenance; neither
  is product branding.
- Added Amiri 1.003 (five faces) under `assets/fonts/`, with its OFL notice,
  and the Quran text assets under `assets/quran/`.
- Added the `crates/bookkit` crate.
- Changed the text layout so that the end-of-ayah mark U+06DD opens its own
  shaping segment and its digit is shaped with the `kern` feature on, which
  places the number inside the rosette in Amiri.
- Added a 17x24 cm test document and its measurement scripts under
  `/downloads/book/` (not part of this repository).

- Added a 17 × 24 cm (170 × 240 mm) paper size to the size menu, and gave
  that preset a 10 mm default inside gutter for a section that has none.

## LibreOffice DOCX round-trip

- `crates/engine/tests/libreoffice_roundtrip.rs` exercises an Arabic 17 × 24 cm
  DOCX through LibreOffice 24.2.7.2 and reopening it in Astroword. It checks
  page size, mirrored margins, gutter, body and verse text, RTL table, headers,
  footers, and two independently numbered footnote layers.
- LibreOffice may remove Astroword's private custom XML and rewrite the
  footnote paragraph styles. A standard `w:docVar` backup now lets Astroword
  restore the layer name and numbering after reopening. The test confirms the
  layer survives this round-trip.
- LibreOffice can flatten an active `INDEX` field into static text while
  retaining `XE` entries. Astroword protects the static text from replacement;
  if the generated index is removed in a test copy, the remaining `XE` entries
  can generate a new display index. The private registry's stable ids and
  anchors remain distinct and are not reconstructed from `XE` alone.
- When a document has no header/footer references, LibreOffice may zero their
  spacing. Empty linked header/footer parts preserve the 36-point spacing in
  the round-trip fixture.

## Verification

- Release build and the 17 × 24 cm Arabic acceptance fixture passed. The DOCX
  passed structural validation; the PDF passed strict glyph/image checks and
  was two pages. Its visual layout was correct, though `pdftotext -layout` did
  not preserve Arabic extraction order and diacritics reliably.
- Relevant suites passed: application integration 11/11, LaTeX 7/7, PDF
  126/126, DOCX integration 463, UI 1269, engine 1899, formats 83, and Quran
  9/9. Layout had 996 passing tests; four language-specific spelling tests
  need optional `CRAFT_I18N_DIR` data. Two tests were intentionally ignored.
- `cargo fmt`, `git diff --check`, Clippy for the changed crates, the layer
  check, and the WASM check passed. A fresh static scan reproducing
  `xtask/src/assets.rs`'s path, extension and exact backtick-match rules covered
  1,546 asset files and found 394 without attribution, down from the original
  1,135. The 741 new rows cover 236 tiny-skia v0.11.4/v0.12.0 test PNGs
  (BSD-3-Clause), 494 Lucide/Carbon/Tabler SVGs (including 37 Feather-derived
  Lucide icons correctly recorded under MIT), and 11 JPEG fixtures (9 IJG-
  derived and 2 deterministic synthetic fixtures, as detailed in SOURCE.md).
  `cargo xtask assets` was not rerun. Remaining unmatched assets include 293
  custom Phosphor SVGs requiring clean-room provenance review, five Noto test
  fonts, two vendor Inter fonts without a verified exact source/version, and
  other vendor assets.

- Attribution audit completed (2026-12-30): the remaining 82 vendor assets now have
  per-file records in `ATTRIBUTION.md`, each verified by SHA-256 against its crates.io
  archive or the pinned craft-libs revision `ad10c35a` (fonts carry their own OFL/UFL
  texts; the craft-cms ICC profiles are generated by the crate, not Adobe's proprietary
  files; the craft-fonts-build `Sans*.ttf` fixtures are placeholder text files, as their
  manifest states). The 293 Phosphor-folder files are now also recorded per file: 167 are
  byte-identical to the pinned Phosphor v2.0.8 release (164 regular, `circle-filled` and
  `warning-filled` from fill weight, `panel-left` = `sidebar-simple`), `panel-right` is
  that glyph mirrored, `star-filled` is `star-fill` redrawn in suite style, and the other
  124 are suite-drawn glyphs listed in the set's ATTRIBUTION.md under the suite licence.
  No Phosphor drawing was changed. The static checker inventory still covers 1,546 asset
  files and now finds 0 without attribution. `cargo xtask assets` passes.
  A vendored checksum for `craft-ui-contract/icons/ATTRIBUTION.md` (edited in an earlier
  local round) was refreshed to the file's actual SHA-256 so the build accepts the tree.
  Linux tarball built locally: `dist/release/astroword-0.20.1-linux-aarch64.tar.gz`
  (92 MB, release build in 61m47s on this host); `wordcraft-cli --version` from the
  extracted tarball prints `wordcraft-cli 0.20.1`. The packaging scripts' deletion paths
  were audited first: every `rm -rf`/`rm -f` target derives from `CARGO_TARGET_DIR`
  (default `$ROOT/target`) or `$DIST` (default `$ROOT/dist/release`) under the repo root.
- Follow-up: all five Noto test-font subsets now have exact upstream release
  versions recorded from their font metadata, and the two Inter subsets match
  the `Version 4.001;git-9221beed3` metadata in the official Inter v4.1 release.
  Their per-file records are in `ATTRIBUTION.md`; the OFL-1.1 texts are beside
  the respective vendor font subsets. Eight keyboard-layout SVGs in the
  vendored `keyboard-types` and `winit` documentation now have verified
  CC BY-SA 4.0 attribution, based on both packages' attribution records and
  the cited Wikimedia source; each diagram's two vendored copies are
  byte-identical. Four annotate-snippets v0.11.5 diagnostic SVG examples now
  cite their exact vendored source revision and package licences. The same
  static checker inventory still covers 1,546 files; 375 paths remain
  unmatched (293 custom Phosphor SVGs and 82 other vendor assets). No Phosphor
  drawings were changed or attributed. `cargo xtask assets` remains unrun
  because assets are still missing attribution.

 Upstream licence and attribution notices are unchanged: see `LICENSE-MIT`,
 `LICENSE-APACHE`, `NOTICE`, `ATTRIBUTION.md` and the per-directory notices.
 Nothing in this file removes or replaces them.

## Index registry (automatic indexes, step 1)

- New crate module `wordcraft_doc::indexes` (no new dependencies): `Indexes` holds every index
  entry of the document, each with a stable id, a kind (ayah, hadith, alam, topic), the text to
  list, and an anchor (a bookmark name, or a block path plus character offset before the bookmark
  exists).
- The registry is saved in a private custom XML part, `customxml/astrowordindexes.xml`, declared in
  the package manifest and as a custom XML root, following the existing fit-budget part
  (`crates/docx/src/fit.rs`). It survives our own save and reopen.
- Word has no equivalent store for this four-kind registry, so **a Word save can drop the part**.
  Typed `XE` fields in the text remain usable to generate Word-style indexes, but they do not carry
  the registry's stable ids or anchors; Astroword cannot rebuild that registry when the part is
  gone. The two behaviors are distinct.
- Verified by unit tests only so far (registry logic, ids never reused, DOCX write/read round trip,
  no part when empty, foreign part ignored). No layout or UI work yet.

## Basmala at the head of a sura (insert.quranVerse)

- The basmala is never composed: the text is the asset's own. `wordcraft_quran::basmala()` is ayah
  1 of al-Fatiha, and a sura's head is the exact prefix of that sura's own first ayah, cut where the
  basmala's letters end (marks ignored when comparing, characters taken verbatim). Two suras, 95
  and 97, spell it with a different mark on the first letter; each keeps its own spelling.
- Inserting the first ayah of a sura other than al-Fatiha and at-Tawba puts the basmala above the
  verse as its own paragraph, unnumbered and with no citation. al-Fatiha 1 is the basmala numbered
  as ayah 1; at-Tawba 1 has none; 27:30 keeps the basmala inside the ayah, untouched.
- Each inserted verse adds one entry to the document's ayat index; the unnumbered basmala adds
  none, because it is not a verse.
- `docProps/app.xml` now names Astroword rather than upstream's name.

## Dependencies stored in the tree (vendor/)

- Every dependency, including the pinned Git ones (craft-libs, egui, harfbuzz, winit, vectorcraft,
  craft-ai-integrations, winprint.rs), is copied into `vendor/`, and `.cargo/config.toml` replaces
  crates.io and each Git source with that directory, so a build reads nothing from the network.
- To update a dependency: change the version or revision in `Cargo.toml`, run `cargo update`, then
  `cargo vendor vendor > /tmp/vendor-config.toml` again and paste its output into
  `.cargo/config.toml`. Upstream changes reach this fork only through that step, by hand.
- One vendored crate is patched by hand: `vendor/harfbuzz-subset-sys` compiled `../../src` of the
  HarfBuzz repository, which `cargo vendor` does not copy. That `src/` is now in
  `vendor/harfbuzz-subset-sys/hb-src/` and `build.rs` points to it. Redo this after every
  `cargo vendor` run.
- The vendored crate `xml` lives in `vendor/xml-1.4.0/`, not `vendor/xml/`: the `zbus-lockstep` macro
  looks for D-Bus XML in `../xml` first, and a directory of that name inside `vendor/` made the Linux
  build of `atspi-common` fail ("File has no extension"). Keep that name after every `cargo vendor` run.

## Windows packaging audit (2026-12-31, local validation)
- Deletion-path audit of `packaging/windows/*.ps1`: every `Remove-Item -Recurse -Force`
  target derives from `$TargetDir` (default `$Root\target`), `$Dist` (default
  `dist\release`), the system temp directory (`sign.ps1`), or a GUID-named fixture root
  under an explicit `-FixtureRoot` (the test scripts). No deletion target is a bare
  variable or a path outside those roots.
- All eight scripts pass PowerShell parsing (validated with a standalone pwsh 7.4.6 on
  this Linux host). `nightly-package-tests.ps1` and `test-packaging-script.ps1` pass
  locally. `nightly-signing-tests.ps1` stops at its frozen-clean-source refusal, which is
  the expected behaviour in this dirty working tree; `test-install-policy.ps1` needs a
  Windows host (it drives installer policy through Windows facilities).
- `wordcraft.wxs` and `install-policy.wxi` are well-formed XML and already carry the
  Astroword identity (package name, upgrade code, per-user-or-machine scope, launch
  shortcut, file associations).
- A real Windows build still needs a Windows environment: MSVC toolchain for
  `x86_64-pc-windows-msvc`, the Windows SDK (`rc.exe`, `signtool.exe`), and WiX v5 with
  the UI/Util extensions (`dotnet tool install --global wix`). None of that runs on this
  Linux host, and there is no Windows target installed here. The path that exists for it
  is `.github/workflows/windows-x64.yml` (dispatch-only, unsigned portable ZIP artifact,
  plus the nightly packaging contracts and a GUI smoke test); running it is a remote
  action for the owner, not done here.
- Remaining before a final release: a clean committed tree (the nightly Windows flow
  refuses a dirty checkout), the Windows CI run above, signing material if signed
  builds are wanted, and the usual release tagging. Nothing was committed, pushed, or
  published by this audit.
- Acceptance suites re-run locally: `bookkit` 21/21, `wordcraft-docx` 481/481
  (17 unit + 463 integration + 1), `cargo xtask layers` OK (22 crates).
