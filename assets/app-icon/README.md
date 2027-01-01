# Astroword app icon

A **page and pen**: a sheet of paper with a folded corner and ruled lines, with a fountain pen
lying across its lower right, on the app's blue field. It is drawn in the canvas palette the app's
own artwork uses (`#3b5bdb` field, `#efe9dc` paper, `#0b0b0c` ink).

RETIRED 2027-01-01: the canonical master is now the owner-supplied raster
`wordcraft-1024.png` (from `astroword-icon.zip`, see ATTRIBUTION.md). The old vector
master `wordcraft.svg` was moved to `legacy/wordcraft-page-and-pen.svg` and is no longer
a generation source; `packaging/icons.sh` now refuses to regenerate app icons from it.

## Files

- `legacy/wordcraft-page-and-pen.svg`: retired legacy vector master (git history only).
- `astroword-logo-1024.png`: owner-supplied wordmark variant (not the app icon).
- `wordcraft-1024.png`: 1024 px full-bleed render.
- `wordcraft-macos-512.png`: the padded macOS render (Dock, window icon; embedded by the app).
- `wordcraft.icns`: macOS bundle icon (`CFBundleIconFile`), padded frames.
- `wordcraft.ico`: Windows icon, 16–256 px, embedded in `astroword.exe` by
  `apps/wordcraft/build.rs`.
- `hicolor/<size>/apps/ai.storyteller.wordcraft.png` (16–512) and `hicolor/scalable/...svg`:
  Linux icon theme.

## Regenerate

App icons are owner-supplied raster art (2027-01-01); resize the 1024px master locally
(Pillow/Lanczos) and pack `.ico` with `cargo run -p xtask -- ico`. `packaging/icons.sh`
is retired and exits with an error if run.

## Nightly channel

The Nightly icons keep the drawing, its alpha and the macOS padding exactly as the stable renders
have them. Only the background contribution changes: from the app blue to the deeper Nightly
background `#232c67`. There is no letter badge, crescent or other mark; the app and the Launcher
name the channel in text.

`packaging/nightly-icons.py` derives the four files from the committed stable renders (the `.ico`
frames, the `.icns` slots, the 256 px hicolor render and the padded 512 px macOS master) and
records their hashes in [`nightly-provenance.json`](nightly-provenance.json). `--check` re-derives
them and compares. The three smallest macOS slots (16, 32 and 64 px) are box-filtered from the
padded master; every other frame is the same size as the stable frame it comes from, so nothing is
upscaled. The stable files are not modified.
