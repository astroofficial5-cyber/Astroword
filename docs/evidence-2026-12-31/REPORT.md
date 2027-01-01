# Astroword acceptance — three layers (updated 2027-01-01, final code hash 3b8e94713)

## What the samples are (read this first)

- The PDF and DOCX samples in this folder were generated locally from the
  **pdf crate test fixture** (`academic_note_document`), NOT from the
  Astroword app UI and NOT from a final release build. They prove the
  document model carries three footnote layers at 17x24cm; they do not
  prove an end-to-end export through the application.
- Document: 17x24cm (481.9 x 680.3 pt, 1 page), RTL section, ordinary
  stream 0 + streams 1/2/3 (شرح المحقق upperRoman start 7, تخريج الحديث
  decimal start 11, فروق النسخ lowerRoman start 3), 8 footnotes
  (2 per stream), separators per stream, index registry entries
  (ayah + hadith).
- PDF text shows the layer markers VII/VIII, 11/12 and iii/iv.
- DOCX: sample-17x24-three-layers.docx — validate PASS (earlier run).

## Real test logs from this executor run (2027-01-01)

These replace any earlier unverified numbers. Files in this folder:

- `agents-test.log` — `default_agent_name_matches_product_and_reads_the_legacy_folder`: **1 passed locally** on the final hash too (3b8e94713). The Printing Windows gate on 6b7e1fe4d still failed this same test because `read_root()` returns the shown form without Windows' `\\?\` prefix while the test compared against raw `canonicalize`; fixed in 3b8e94713 by comparing the shown form. CI confirmation on the final hash is pending (Printing 53158669154 queued at last check).
- `quranic-test.log` — `quranic_verse_pdf_text_extracts_exactly_with_marks_and_ayah_marker`: **1 passed locally** (Amiri present). The same test **fails in the CI gate** with reordered extraction (see CI status below); local pass does not override the CI failure.
- `assets-check.log` — `git diff --check` clean; `cargo xtask assets`: **1547/1547 attributed**.
- `nightly-icons-check.log` — `nightly-icons.py --check`: ok for all 4 outputs.
- `nightly-icons-tests.log` — 4 tests OK. `nightly-tests.log` — **87 tests OK**.
- `linux-package.log` — Linux tar rebuilt on 2952e4805; `wordcraft-cli 0.20.1` smoke OK after unpack. The delta 2952e4805..3b8e94713 touches only `packaging/icons.sh`, `packaging/linux/zsync-compat-test.sh`, `packaging/windows/check-install-policy.ps1` and one UI test file — none of it changes the shipped binary, so the tar built on 2952e4805 remains the final-hash package (SHA-256 below).
- `packaging-lint-final.log` — Packaging lint on de33c16a6 (run 53155681598): Windows installation policy **success**, lint/lint **success**, Nightly source contracts **success**. This closes the lint/policy failures; the only later code delta is the agents test fix in 3b8e94713.
- `printing-gate-win.log` — Printing Windows gate on 6b7e1fe4d (job 164591493955): 1270 passed, 1 failed — the agents test above (left `C:\Users\runneradmin\...` vs right `\\?\C:\Users\runneradmin\...`). This is the evidence for the 3b8e94713 fix.

Earlier full-suite numbers (bookkit 21/21, wordcraft-docx 481, wordcraft-pdf 127/127 on d2e0004bf) were from a previous run on a superseded hash and are not restated as current results.

## CI status on the final hash (GitHub, real runs)

Final code hash: `3b8e94713ba4a80792d55389917e277089d0fae3` (main = green-baseline, fast-forward; local tag `v0.20.1` moved to this hash, NOT pushed). Confirmed by ls-remote.

- SonarCloud on de33c16a6: 53155681602 **completed/success**. On 3b8e94713: 53158668732 in_progress at last check.
- CI on 6b7e1fe4d: 53151498225 **completed/failure** — single failing test `quranic_verse_pdf_text_extracts_exactly_with_marks_and_ayah_marker` at `crates/pdf/src/tests.rs:2618` (gate/ubuntu). Left/right differ only in word order; passes locally. Cause not guessed; needs investigation, not a local fix claim.
- CI on de33c16a6: 53155681668 in_progress at last check. CI on 3b8e94713: 53158668678 in_progress at last check. The quranic gate failure is therefore not yet re-confirmed or cleared on the final hash.
- Packaging lint on de33c16a6: 53155681598 **completed/success** (all three jobs). Root causes fixed on the way: (1) MSI `DefaultDir` carries a short-name prefix (`rzdhj_zu|Astroword`); `check-install-policy.ps1` now compares the long-name part after `|` via `Get-DefaultDirName`, in both dualScope and perUser checks, and the Directory dump is guarded against absent keys. (2) shellcheck: retired `packaging/icons.sh` gets a file-level disable for the unreachable-code warnings (SC2317/SC2329) behind its guard; `packaging/linux/zsync-compat-test.sh` gets a clean SC2254 directive before the `case` (the glob is intentional; a directive inside the case or with a `--` explanation breaks shellcheck parsing). Earlier SC2086 in `ui-preview.yml` was fixed in 2952e4805.
- Printing on 6b7e1fe4d: 53151498196 **completed/failure** — Windows gate failed only `default_agent_name_matches_product_and_reads_the_legacy_folder` (1270 passed, 1 failed). Fixed in 3b8e94713 (shown-form comparison); passes locally. Printing on 3b8e94713: 53158669154 queued at last check — CI confirmation pending.
- Windows x64 (unsigned): 53151513409 on 6b7e1fe4d **completed/success**; artifact downloaded locally (106MB, SHA-256 `990647671dff0134372304868f2ca37d40bd8c153ce126c49fd26dc7326bea60`). Caveat: built from 6b7e1fe4d, not the final hash. Fresh dispatches: 53155427318 on b22487c6f cancelled (superseded), 53155686356 on de33c16a6 in_progress at last check, 53158673656 on 3b8e94713 pending at last check. The clean final-hash artifact must come from 53158673656 (or a later dispatch on 3b8e94713) once it completes; until then the local Windows zip does NOT carry the final-hash claim. The earlier success 52995032148 was on d2e0004bf only. Windows ARM64 53154864191 on 6b7e1fe4d still in_progress at last check.
- Release: no run on the new hash; last known failure (53125798344 on d2e0004bf) is the external `storytold/craft-common-actions` check rejecting `replace-with = "vendored-sources"` in `.cargo/config.toml`. Removing it would break the offline `vendor/` build, so this needs an owner decision / separate PR. Not fixed here.
- Local packages: Linux `dist/release/astroword-0.20.1-linux-aarch64.tar.gz` (93MB, SHA-256 `bea501de748d64f43927b73ce6aaab5bea82e47c602850b05f87a46a3fe99473`, built on 2952e4805; delta to final hash does not change the binary). Windows zip above is from 6b7e1fe4d — final-hash Windows artifact still pending its CI run.

## What remains before any publish decision

1. Resolve the quranic CI-gate extraction ordering (environment/order-dependent; passes locally).
2. Confirm Printing (macOS + Windows), CI and Windows x64 complete on 3b8e94713; download the Windows portable artifact from the final-hash run and refresh `SHA256SUMS.txt`.
3. Decide the Release `replace-with` question (separate PR/decision).
4. Only then: push tag `v0.20.1` and create a GitHub Release — both explicitly NOT done in this round. No signing, no paid services. Packaging lint/policy is closed (success on de33c16a6; delta to final hash is a test-only fix).
