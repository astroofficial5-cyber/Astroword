# Modifications

This repository is a modified fork of the upstream project. It is not the
upstream release, and the upstream project does not support it.

Modifications made by the fork's maintainers, December 2026:

- Rebranded the application as **Astroword**. The upstream product name
  (WordCraft, part of the ArtCraft suite) no longer appears in the user
  interface, the window title, the About dialog, the printed document title,
  the packaging metadata or the web page title.
- Removed the upstream brand marks and logos: the ArtCraft logo files under
  `docs/brand/` and the upstream application icon artwork. The application
  icons in `assets/app-icon/` are replaced with a neutral mark. The brand
  licence notice `docs/brand/LICENSE-brand.txt` is kept unchanged.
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

Verification note: the rename is a string and asset rename only. It is not
compiler-verified for the user interface crate, because this build machine
cannot build `harfbuzz-subset-sys` (the C++ compiler is killed by the OOM
killer, reproduced with `-j 1` and with `-O0`). Every changed Rust line was
checked to be identical to the line it replaced once the brand token is
normalised (551 lines removed, 551 added, 0 mismatches), and the icon files
were checked to be valid in their formats. The parts of the interface that
were not compiled are listed in the commit message.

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
- Word has no equivalent store for a four-kind index, so **a Word save can drop the part**: the
  entry marks in the text are what Word keeps, and the registry is rebuilt from them. Stated here
  rather than discovered later.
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
  `cargo vendor --versioned-dirs vendor > /tmp/vendor-config.toml` again and paste its output into
  `.cargo/config.toml`. Upstream changes reach this fork only through that step, by hand.
- Always vendor with `--versioned-dirs`, so every crate lives in `vendor/<name>-<version>/`. Without
  it, `cargo vendor` puts the crate `xml` in `vendor/xml/`. The `zbus-lockstep` macro looks for
  D-Bus XML in `../xml` before the `xml/` folder of the crate it expands in, so it reads that
  directory instead and the Linux build of `atspi-common` fails ("File has no extension"). With
  versioned names no directory called `xml` or `XML` can exist in `vendor/`. A plain `cargo vendor`
  run brings the failure back.
- One vendored crate is patched by hand: `vendor/harfbuzz-subset-sys-0.1.0+harfbuzz-15.0.0` compiled
  `../../src` of the HarfBuzz repository, which `cargo vendor` does not copy. That `src/` is now in
  its `hb-src/` folder, and `build.rs` points to it. Redo this after every `cargo vendor` run.
