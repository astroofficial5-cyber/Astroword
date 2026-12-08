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

Upstream licence and attribution notices are unchanged: see `LICENSE`,
`ATTRIBUTION.md` and the per-directory notices. Nothing in this file removes or
replaces them.
