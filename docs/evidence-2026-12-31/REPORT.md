# Astroword acceptance — three layers (updated 2027-01-01, final code hash 2952e4805)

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

## Real test logs from this executor run (2027-01-01, hash 6b7e1fe4d code)

These replace any earlier unverified numbers. Files in this folder:

- `agents-test.log` — `default_agent_name_matches_product_and_reads_the_legacy_folder`: **1 passed** (Printing gate root cause fixed by canonicalizing compared roots).
- `quranic-test.log` — `quranic_verse_pdf_text_extracts_exactly_with_marks_and_ayah_marker`: **1 passed locally** (Amiri present). The same test **fails in the CI gate** with reordered extraction (see CI status below); local pass does not override the CI failure.
- `assets-check.log` — `git diff --check` clean; `cargo xtask assets`: **1547/1547 attributed**.
- `nightly-icons-check.log` — `nightly-icons.py --check`: ok for all 4 outputs.
- `nightly-icons-tests.log` — 4 tests OK. `nightly-tests.log` — **87 tests OK**.
- `linux-package.log` — Linux tar rebuilt on the final hash; `wordcraft-cli 0.20.1` smoke OK after unpack.

Earlier full-suite numbers (bookkit 21/21, wordcraft-docx 481, wordcraft-pdf 127/127 on d2e0004bf) were from a previous run on a superseded hash and are not restated as current results.

## CI status on the final hash (GitHub, real runs)

Final code hash: `2952e48055c44fe62c831d082a964e33cb9f4a8c` (main = green-baseline, fast-forward; local tag `v0.20.1` moved to this hash, NOT pushed).

- SonarCloud on 6b7e1fe4d: 53151498264 **completed/success**. On 2952e4805: 53154979761 queued at last check.
- CI on 6b7e1fe4d: 53151498225 **completed/failure** — single failing test `quranic_verse_pdf_text_extracts_exactly_with_marks_and_ayah_marker` at `crates/pdf/src/tests.rs:2618` (gate/ubuntu). Left/right differ only in word order; passes locally. Cause not guessed; needs investigation, not a local fix claim.
- Packaging lint on 6b7e1fe4d: 53151498228 **completed/failure**:
  - Nightly source contracts: **success** (nightly icon fix verified in CI).
  - lint/lint: SC2086 in `ui-preview.yml` — fixed in 2952e4805 (last unquoted `$RUNNER_TEMP` path quoted); re-run pending on the new hash.
  - Windows installation policy: still fails at `check-install-policy.ps1:91` ("Expected the app under the Astroword suite folder"). Root-cause finding: `wordcraft.wxs` declares the suite folder via `StandardDirectory` (ProgramFiles6432Folder), while the check reads explicit Directory-table rows (`CraftSuiteFolder`); the failure predates the SuiteFolder change (same shape at 78b196cc3 and 89a059fb2). 2952e4805 adds a Directory-row dump to the check so the next CI log shows the compiled shape; the assertion itself is unchanged and still failing until the wxs/check mismatch is resolved with that evidence.
- Printing on 6b7e1fe4d: 53151498196 — Windows lint success, Windows gate in_progress, macOS legs cancelled at last check. The agents test that failed Printing on d2e0004bf now passes locally; macOS/Windows confirmation awaits the completed run.
- Windows x64 (unsigned): 53151513409 on 6b7e1fe4d **completed/success**. Its portable unsigned artifact (`astroword-0.20.1-nightly.20270101.12.1.g6b7e1fe4d0c3-windows-x86_64-nightly.unsigned.zip`, 106MB, SHA-256 `990647671dff0134372304868f2ca37d40bd8c153ce126c49fd26dc7326bea60`) was downloaded via the API into the local release-candidate folder. Caveat: this artifact is built from 6b7e1fe4d; the only delta to the final hash 2952e4805 is the shellcheck quote fix and the install-policy diagnostic dump, which do not change app code — but strictly it is not built from 2952e4805, and a fresh dispatch on 2952e4805 is the clean way to claim the final hash. The earlier success 52995032148 was on d2e0004bf only. Windows ARM64 53154864191 on 6b7e1fe4d was still in_progress at last check.
- Release: no run on the new hash; last known failure (53125798344 on d2e0004bf) is the external `storytold/craft-common-actions` check rejecting `replace-with = "vendored-sources"` in `.cargo/config.toml`. Removing it would break the offline `vendor/` build, so this needs an owner decision / separate PR. Not fixed here.

## What remains before any publish decision

1. Resolve the quranic CI-gate extraction ordering (environment/order-dependent; passes locally).
2. Resolve the WiX StandardDirectory vs Directory-table mismatch using the dumped rows from the next Packaging lint log.
3. Confirm Printing (macOS + Windows) and Windows x64 runs complete on the final hash; download the Windows portable artifact from that run.
4. Decide the Release `replace-with` question (separate PR/decision).
5. Only then: push tag `v0.20.1` and create a GitHub Release — both explicitly NOT done in this round. No signing, no paid services.
