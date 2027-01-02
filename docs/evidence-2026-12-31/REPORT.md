# Astroword acceptance — three layers (updated 2027-01-02, final code hash ab2670eea)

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

## CI failures diagnosed from real logs, and their fixes (each reproduced locally before any edit; no test deleted, no #[ignore], no timeout raised)

1. **quranic verse extraction** (`9eda71e29`): the test names the Amiri family,
   which is not in the bundled fonts and CI runners have no system Amiri, so
   family resolution fell back to Noto Naskh and reordered the extracted marks.
   Fix: load the repo's `assets/fonts/Amiri-Regular.ttf` in that one test.
   CI on 9eda71e29 then passed this test.
2. **Three-layer notes fit** (`7d5b915e9`): the fixture named no font, so CI's
   bundled craft-fonts supplied Noto Sans Arabic (line height 2.112em vs
   Amiri 1.758em) and the last layer overflowed to a second page under the
   fixture's 1-inch margins. Fix: name Amiri (font + font_cs) in the fixture,
   load the repo Amiri file, use academic 17x24 margins (54/54/56.7/42.5pt)
   and zero/1.0 spacing. Verified locally in normal, CI-simulated and
   no-system-Arabic-font environments; wordcraft-pdf suite 127/127.
3. **rustfmt** (`8d080c9cf`): the layers fix introduced two rustfmt diffs, so
   CI failed at the fmt step before any test ran. Fix: `cargo fmt` on that
   one file (formatting only).
4. **MCP server name** (`3ddaaf8b9`): `lifecycle_and_tools` expected
   serverInfo.name "wordcraft", but the server was deliberately renamed to
   "astroword" (`crates/mcp/src/server.rs`, confirmed by the oracle test).
   Fix: correct the single stale expectation. Local mcp suite 50/50.
5. **xtask `--lib` flag** (`0ae87dd69`): `test_run` passed `--lib` to all 22
   packages; the 5 binary-only packages (astroword-min, wordcraft,
   wordcraft-cli, wordcraft-web, xtask) fail with "no library targets found".
   Fix: read target kinds from `cargo metadata` and pass `--lib` only where a
   library target exists (`--bins --tests` for all). Clippy path unchanged.
6. **CLI help text** (`8d089f8f4`): two help tests expected stdout to start
   with "wordcraft-cli — ", but the binary prints "Astroword CLI" since the
   rename. Fix: correct the expectation. (Latent: never reached before
   because failure 5 stopped the run at package 18, before cli at 20.)
7. **CLI reproducible-PDF timestamps** (`1a4433402`): tracked-change `w:date`
   stamps are written in local wall-clock time with a `Z` suffix by design
   (Word parity, #6851; UTC preserved in `w16du:dateUtc`), while the test
   compared them against a UTC range — passes under TZ=UTC, fails in +02.
   Fix: pin `TZ=UTC` for the child process in the test helper only; product
   behavior untouched. Local wordcraft-cli suite: 50+2+47 passed.
8. **nextest no-tests exit** (`e05400097` + `ab2670eea`): astroword-min has no
   test targets at all, so nextest exited 4 ("no tests to run") where libtest
   exits 0. Fix: pass `--no-tests=pass` to nextest in `test_run` (the bare
   `--no-tests` form is a usage error, exit 2 — corrected in `ab2670eea`).
   A unit test in xtask now pins the exact nextest arguments. Local xtask
   suite 42/42.

All commits since `9eda71e29` touch only tests, the xtask CI runner and
rustfmt formatting — the shipped application binary code is unchanged.

## Real test logs from this executor run (2027-01-01/02)

Files in this folder include the earlier `agents-test.log`, `quranic-test.log`,
`assets-check.log` (1547/1547), `nightly-icons-check.log`,
`nightly-icons-tests.log`, `nightly-tests.log` (87 tests OK),
`linux-package.log`, `packaging-lint-final.log` and `printing-gate-win.log`,
plus `ci-final-chain.log` with verbatim excerpts of the last three CI
failures (3ddaaf8b9, 1a4433402, e05400097) from this run's logs.

## Workflow status on the final hash (GitHub, real runs)

Final code hash: `ab2670eea45f8594dfc7b2eb94a89de41b55d58b` — both `main`
and `green-baseline` point at this exact hash (verified by ls-remote);
local tag `v0.20.1` moved to this hash, NOT pushed.

- **CI on ab2670eea: 53238674006 completed/success** — gate/gate
  (ubuntu-24.04) job 164868582251 completed/success (fmt, clippy, all
  workspace tests, i18n-report, language, doctest, assets, layers, wasm).
- **Windows x64 (unsigned) on ab2670eea: 53238672066 completed/success**;
  artifact `astroword-windows-x86_64-unsigned` (18442849760) downloaded and
  the inner zip verified (see packages below).
- **SonarCloud on ab2670eea: 53238674117 completed/success.**
- **Packaging lint on ab2670eea: 53273259149 completed/success** (dispatched
  on the final hash 2027-01-02; earlier success on de33c16a6, 53155681598).
- **Printing on ab2670eea: 53273257263 completed/success** (attempt 3).
  Attempt 1: Windows gate (164978654462) and lint (164978654048) success;
  both macOS jobs cancelled after exactly 15 minutes with no runner
  assigned and no steps run. Attempt 2 (full rerun): Windows gate
  (164992594685) and macOS lint (164992594481) success; macOS gate
  (164992594631) cancelled the same way. Attempt 3 (rerun-failed-jobs):
  macOS gate (165009180560) completed/success, alongside the carried-over
  Windows gate/lint and macOS lint successes. No code change was needed —
  both cancellations were runner provisioning, not test failures. Earlier:
  success on 3b8e94713 (53158669154, Windows gate+lint; macOS cancelled).
- Release: scheduled dry-run 53280365934 on ab2670eea **completed/failure**
  at the external `git-sources` check (job 165002106916, "Git dependencies
  come from storytold"), log line verbatim: `.cargo/config.toml replaces,
  patches or overrides a source`. All build jobs skipped. The check lives
  in `storytold/craft-common-actions` (`.github/workflows/release.yml`, job
  `git-sources`, used at `@main` by this repo's `release.yml`); earlier
  failure 53125798344 on d2e0004bf is the same check. Verbatim condition,
  read 2027-01-02:
  check parses `.cargo/config.toml` and fails if any `[source.*]` table
  contains `replace-with`, or if top-level `patch`/`paths` keys exist
  (message: "`<path>` replaces, patches or overrides a source"); the second
  half fails any Cargo.lock git source not starting with
  `git+https://github.com/storytold/`. This repo's `.cargo/config.toml` sets
  `replace-with = "vendored-sources"` for crates-io and every git source, so
  it fails the first half even though all git sources are storytold.
  Removing `replace-with` breaks offline vendored builds. Smallest safe
  options for an owner decision: (1) upstream exception via RFC in
  craft-common-actions for an in-repo `vendor/` replacement; (2) a supported
  local bypass input in that check; (3) restructure vendoring so release
  builds resolve without `replace-with` while offline builds keep working.
  Not executed here.

## Local packages (free / unsigned, no signing)

- Linux: `dist/release/astroword-0.20.1-linux-aarch64.tar.gz` — 96583629
  bytes, SHA-256 `351524a246f0141392b4410350666edad8e2d6271ce5a3e49347f1f58a8a7057`,
  built on 9eda71e29. Smoke test against this exact tarball (unpacked
  2027-01-02): `bin/wordcraft-cli --version` printed `wordcraft-cli 0.20.1`.
  Caveat stated plainly: the tarball was built on 9eda71e29; every commit
  since is tests/xtask/rustfmt only, so the shipped binary is unchanged.
- Windows: `target/release-candidate/windows-artifact/astroword-0.20.1-nightly.20270102.23.1.gab2670eea45f-windows-x86_64-nightly.unsigned.zip`
  — 110435287 bytes, SHA-256
  `24f2fa93b850c9ecec69a005253d8c5bb9af8ebd9355fb0f13810d47dbf96dc5`, from CI
  run 53238672066 on the final hash ab2670eea. `sha256sum -c` passes for both
  packages (`target/release-candidate/SHA256SUMS.txt`, local only). Size
  audit: the GitHub artifact container `astroword-windows-x86_64-unsigned`
  (18442849760) is 110435577 bytes, SHA-256
  `a41948aec2c22545c1b84abcc2f3147784f8f25c12439e0849e7a10bee1702b5`, and
  wraps exactly one inner zip of 110435287 bytes (verified with
  `unzip -l`). The 290-byte difference is container overhead, not content.
  The inner zip is the file that would be published and hashed.

## What remains before any publish decision

1. Decide the Release `replace-with` question (separate owner-approved PR;
   removing it breaks offline vendored builds). The verbatim external
   condition and the three smallest options are recorded above.
2. Optionally: a Linux tarball rebuild on ab2670eea (binary unchanged;
   would only re-stamp the package).
3. Only then: push tag `v0.20.1` and create a GitHub Release — both
   explicitly NOT done in this round. No signing, no paid services.
