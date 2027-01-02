//! Workspace tooling: `cargo xtask <command>`.
//!
//! Pure Rust (std + serde_json). External tools (`cargo`, `curl`, `tar`) are
//! invoked through `std::process::Command`.

mod assets;
mod docx_corpus;
mod ico;
mod layers;
mod parity;
mod stats;
mod version;
mod visual_diff;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

const USAGE: &str = "\
usage: cargo xtask <command>

commands:
  assets          check that every icon/image/font/asset is attributed in ATTRIBUTION.md
  layers          enforce the crate dependency layering (docs/architecture.md, Layers)
  wasm            cargo check --target wasm32-unknown-unknown for the wasm-safe crates and their wasm-safe test targets
  test            workspace tests (cargo nextest when installed, else cargo test), the interface
                  audit with its missing-translation report, then doctests
  i18n-report     the interface audit: fails on text that skips the catalog, and prints the
                  strings each language has no translation for (never a failure)
  language        the build embeds English Language data plus only what CRAFT_PROOF_EMBED names (`en`: English
                  only), or by default the carry-over locales (de, pl, pt, it, ru) until Language packs ship
  ci              fmt --check, clippy -D warnings, test, i18n-report, language, doctest, assets,
                  layers, wasm
                  (stops at first failure)
  corpus [--download]
                  show where test corpora live; --download fetches PngSuite into corpus/pngsuite
  docx-corpus --dir <path> [--out <report.json>] [--all-pages] [--timeout <secs>] [--cli <path>]
                  open, render and round-trip every .docx under a local corpus; writes JSON + Markdown
                  (--all-pages renders every page; --cli uses an existing wordcraft-cli;
                  `docx-corpus --help` lists all options)
  stats [--exact] count tests and lines per crate (--exact: ask the test harness via `-- --list`)
  parity          recompute the Word feature-parity summary in docs/parity-checklist.md
  version [set X.Y.Z[-pre]]
                  show the workspace version, or set it and update Cargo.lock
  visual-diff <ref.pdf> <test.pdf> <outdir> [--private] [--dpi N]
                  compare two PDFs of a document page by page (SSIM, line breaks, offsets);
                  needs poppler (pdftoppm, pdftotext)
  ico <out.ico> <in.png>...
                  pack square PNGs (<= 256 px) into a Windows .ico (see packaging/icons.sh)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rest: Vec<&str> = args.iter().skip(1).map(String::as_str).collect();
    let result = match args.first().map(String::as_str) {
        Some("assets") => assets::run(&root()),
        Some("layers") => cmd_layers(),
        Some("wasm") => cmd_wasm(),
        Some("test") => cmd_test().and_then(|()| cmd_i18n_report()).and_then(|()| cmd_doctest()),
        Some("i18n-report") => cmd_i18n_report(),
        Some("language") => cmd_language(),
        Some("ci") => cmd_ci(),
        Some("corpus") => cmd_corpus(rest.contains(&"--download")),
        Some("docx-corpus") => docx_corpus::run(&rest),
        Some("stats") => stats::run(&root(), rest.contains(&"--exact")),
        Some("parity") => parity::run(&root()),
        Some("ico") => ico::run(&rest),
        Some("visual-diff") => visual_diff::run(&rest),
        Some("version") => version::run(&root(), &rest),
        Some("-h" | "--help" | "help") | None => {
            print!("{USAGE}");
            Ok(())
        }
        Some(other) => Err(format!("unknown command `{other}`\n\n{USAGE}")),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Workspace root (parent of the xtask crate).
pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("xtask has a parent dir").to_path_buf()
}

pub fn cargo() -> Command {
    let mut c = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    c.current_dir(root());
    c
}

fn run(mut cmd: Command, what: &str) -> Result<(), String> {
    eprintln!("$ {what}");
    let status = cmd.status().map_err(|e| format!("{what}: failed to spawn: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("{what}: exited with {status}")) }
}

pub fn metadata() -> Result<serde_json::Value, String> {
    let out = cargo().args(["metadata", "--format-version", "1", "--no-deps"]).output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata failed:\n{}", String::from_utf8_lossy(&out.stderr)));
    }
    serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: bad JSON: {e}"))
}

fn cmd_layers() -> Result<(), String> {
    let crates = layers::from_metadata(&metadata()?)?;
    println!("Dependency layering (docs/architecture.md, Layers)\n");
    println!("{:<28} {:<14} workspace deps", "crate", "layer");
    for c in &crates {
        let ws: Vec<String> = c
            .deps
            .iter()
            .filter(|d| d.workspace)
            .map(|d| {
                let k = match d.kind {
                    layers::DepKind::Normal => "",
                    layers::DepKind::Dev => " (dev)",
                    layers::DepKind::Build => " (build)",
                };
                format!("{}{k}", layers::short_name(&d.name))
            })
            .collect();
        println!("{:<28} {:<14} {}", c.name, layers::describe(layers::classify(&c.name)), ws.join(", "));
    }
    let violations = layers::check(&crates);
    println!();
    if violations.is_empty() {
        println!("OK: {} crates, no layering violations.", crates.len());
        Ok(())
    } else {
        println!("{} violation(s):", violations.len());
        for v in &violations {
            println!("  - {v}");
        }
        Err(format!("{} layering violation(s)", violations.len()))
    }
}

/// Workspace packages that must build for wasm32: all L0–L5 crates plus
/// the egui shell.
fn wasm_set() -> Result<Vec<String>, String> {
    let crates = layers::from_metadata(&metadata()?)?;
    Ok(crates
        .into_iter()
        .filter(|c| match layers::classify(&c.name) {
            Some(layers::Class::Layer(l)) => l <= 5 || layers::short_name(&c.name) == "ui-egui",
            Some(layers::Class::Standalone) => true,
            _ => false,
        })
        .map(|c| c.name)
        .collect())
}

/// Crates in `wasm_set()` whose test targets still rely on native-only APIs or
/// dev-dependencies (`proptest` -> `wait-timeout`, `rayon`, `egui_kittest`, `load_system_fonts`).
const WASM_TEST_EXCLUDED: &[&str] = &["doc", "docx", "fonts", "formats", "ui-egui", "validate", "zotero"];

fn wasm_test_set(set: &[String]) -> Vec<String> {
    set.iter().filter(|pkg| !WASM_TEST_EXCLUDED.contains(&layers::short_name(pkg))).cloned().collect()
}

fn wasm_summary(set: &[String], test_set: &[String]) -> String {
    format!("wasm32-unknown-unknown check: ok ({} crates, {} test crates: {})", set.len(), test_set.len(), test_set.join(", "))
}

/// Checks the wasm-safe crates for `wasm32-unknown-unknown` (first all library
/// targets together so features unify across the set, then `--tests` for the
/// subset whose test targets compile on wasm32). `--keep-going` still reports
/// every failing crate.
fn cmd_wasm() -> Result<(), String> {
    let set = wasm_set()?;
    if set.is_empty() {
        return Err("no wasm-safe crates found in the workspace metadata".into());
    }
    let mut c = cargo();
    c.args(["check", "--target", "wasm32-unknown-unknown", "--keep-going"]);
    for pkg in &set {
        c.args(["-p", pkg]);
    }
    run(c, &format!("cargo check --target wasm32-unknown-unknown --keep-going -p {}", set.join(" -p ")))?;
    let test_set = wasm_test_set(&set);
    if !test_set.is_empty() {
        let mut t = cargo();
        t.args(["check", "--target", "wasm32-unknown-unknown", "--tests", "--keep-going"]);
        for pkg in &test_set {
            t.args(["-p", pkg]);
        }
        run(t, &format!("cargo check --target wasm32-unknown-unknown --tests --keep-going -p {}", test_set.join(" -p ")))?;
    }
    println!("\n{}", wasm_summary(&set, &test_set));
    Ok(())
}

fn nextest_available() -> bool {
    cargo().args(["nextest", "--version"]).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success())
}

/// The interface audit, which `cmd_i18n_report` runs on its own so its report is printed.
const I18N_AUDIT: &str = "i18n::audit::untranslated_interface_text";
const I18N_AUDIT_FILTER: &str = "package(wordcraft-ui-egui) & test(=i18n::audit::untranslated_interface_text)";

fn cmd_test() -> Result<(), String> {
    test_run(&["-E", &format!("not ({I18N_AUDIT_FILTER})")], &["--skip", I18N_AUDIT])
}

/// The test `cmd_language` runs.
const LANGUAGE_CHECK: &str = "packs::tests::the_default_build_embeds_only_english";
const LANGUAGE_CHECK_FILTER: &str = "package(wordcraft-engine) & test(=packs::tests::the_default_build_embeds_only_english)";

/// CP4.4: the embedded locales are English plus what the build asked for: `CRAFT_PROOF_EMBED`
/// (craft-proof's build.rs; `en` alone is the English-only build), else the carry-over locales
/// until Language packs ship.
fn cmd_language() -> Result<(), String> {
    test_run(&["-E", LANGUAGE_CHECK_FILTER], &["--exact", LANGUAGE_CHECK])
}

/// Missing translations never fail the build: the report lists them in the log.
fn cmd_i18n_report() -> Result<(), String> {
    test_run(&["-E", I18N_AUDIT_FILTER, "--no-capture"], &["--exact", I18N_AUDIT, "--nocapture"])
}

/// A test run over one package at a time (see `cmd_clippy`: `--workspace` unifies features across
/// packages, which builds a dependency two ways and fails with E0050). `nextest` and `libtest`
/// are the same filter arguments for every package.
/// The `cargo nextest run` arguments for one package. `--lib` only where a library target
/// exists (see `test_run`), and `--no-tests=pass` so a package with no test targets at all
/// (astroword-min) does not fail with nextest's exit 4 "no tests to run".
fn nextest_run_args<'a>(pkg: &'a str, has_lib: bool, nextest: &'a [&'a str]) -> Vec<&'a str> {
    let mut args = vec!["nextest", "run", "-p", pkg];
    if has_lib {
        args.push("--lib");
    }
    args.extend(["--bins", "--tests", "--no-tests=pass"]);
    args.extend_from_slice(nextest);
    args
}

fn test_run(nextest: &[&str], libtest: &[&str]) -> Result<(), String> {
    let packages = workspace_package_targets()?;
    let use_nextest = nextest_available();
    if !use_nextest {
        eprintln!("note: cargo-nextest is not installed, running cargo test (cargo install cargo-nextest --locked)");
    }
    for (i, (pkg, has_lib)) in packages.iter().enumerate() {
        let mut c = cargo();
        let label = format!("({}/{}) {pkg}", i + 1, packages.len());
        // `--lib` fails with "no library targets found" on binary-only packages
        // (astroword-min, wordcraft-web, xtask, ...), so pass it only where a
        // library target exists; `--bins --tests` still cover the rest.
        let lib_flag: &[&str] = if *has_lib { &["--lib"] } else { &[] };
        if use_nextest {
            c.args(nextest_run_args(pkg, *has_lib, nextest));
            run(c, &format!("cargo nextest run -p {pkg} {label}"))?;
        } else {
            c.args(["test", "-p", pkg]).args(lib_flag).args(["--bins", "--tests", "--"]).args(libtest);
            run(c, &format!("cargo test -p {pkg} {label}"))?;
        }
    }
    Ok(())
}

/// nextest does not run doctests.
fn cmd_doctest() -> Result<(), String> {
    let mut c = cargo();
    c.args(["test", "--workspace", "--doc"]);
    run(c, "cargo test --workspace --doc")
}

/// The workspace's packages, as `cargo metadata` lists them.
fn workspace_packages() -> Result<Vec<String>, String> {
    Ok(workspace_package_targets()?.into_iter().map(|(name, _)| name).collect())
}

/// The workspace's packages with whether each has a library target, as `cargo metadata` lists them.
fn workspace_package_targets() -> Result<Vec<(String, bool)>, String> {
    let mut c = cargo();
    c.args(["metadata", "--no-deps", "--format-version", "1"]);
    let out = c.output().map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!("cargo metadata: {}", String::from_utf8_lossy(&out.stderr).trim()));
    }
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).map_err(|e| format!("cargo metadata: {e}"))?;
    let packages = v.get("packages").and_then(serde_json::Value::as_array).ok_or("cargo metadata: no packages")?;
    let named: Vec<(String, bool)> = packages
        .iter()
        .filter_map(|p| {
            let name = p.get("name").and_then(serde_json::Value::as_str)?.to_string();
            let has_lib = p.get("targets").and_then(serde_json::Value::as_array).is_some_and(|targets| {
                targets
                    .iter()
                    .any(|t| t.get("kind").and_then(serde_json::Value::as_array).is_some_and(|kinds| kinds.iter().any(|k| k.as_str() == Some("lib"))))
            });
            Some((name, has_lib))
        })
        .collect();
    if named.is_empty() {
        return Err("cargo metadata: no packages".into());
    }
    Ok(named)
}

/// Clippy, one package at a time. `--workspace` resolves every package's features together, and
/// that unification builds a dependency two ways at once (the app's window backend reaching one
/// crate as a binary and another as a library), which fails the gate with E0050 on code that is
/// fine. Each package on its own keeps its own feature set, so the lint says what it means.
fn cmd_clippy() -> Result<(), String> {
    let packages = workspace_packages()?;
    for (i, pkg) in packages.iter().enumerate() {
        let mut c = cargo();
        c.args(["clippy", "-p", pkg, "--all-targets", "--", "-D", "warnings"]);
        run(c, &format!("cargo clippy -p {pkg} --all-targets -- -D warnings  ({}/{})", i + 1, packages.len()))?;
    }
    Ok(())
}

fn cmd_ci() -> Result<(), String> {
    type Step = (&'static str, Box<dyn Fn() -> Result<(), String>>);
    let steps: Vec<Step> = vec![
        (
            "fmt",
            Box::new(|| {
                let mut c = cargo();
                c.args(["fmt", "--all", "--", "--check"]);
                run(c, "cargo fmt --all -- --check")
            }),
        ),
        ("clippy", Box::new(cmd_clippy)),
        ("test", Box::new(cmd_test)),
        ("i18n-report", Box::new(cmd_i18n_report)),
        ("language", Box::new(cmd_language)),
        ("doctest", Box::new(cmd_doctest)),
        ("assets", Box::new(|| assets::run(&root()))),
        ("layers", Box::new(cmd_layers)),
        ("wasm", Box::new(cmd_wasm)),
    ];
    let mut done = Vec::new();
    for (name, f) in &steps {
        eprintln!("\n=== ci: {name} ===");
        if let Err(e) = f() {
            println!("\nCI summary:");
            for d in &done {
                println!("  ok    {d}");
            }
            println!("  FAIL  {name}: {e}");
            for (n, _) in steps.iter().skip(done.len() + 1) {
                println!("  skip  {n}");
            }
            return Err(format!("ci failed at `{name}`"));
        }
        done.push(*name);
    }
    println!("\nCI summary: all {} steps passed ({})", done.len(), done.join(", "));
    Ok(())
}

const PNGSUITE_URL: &str = "http://www.schaik.com/pngsuite/PngSuite-2017jul19.tgz";

fn cmd_corpus(download: bool) -> Result<(), String> {
    let corpus = root().join("corpus");
    println!(
        "Test corpora live under {} (git-ignored, never committed).
Tests that use a corpus skip cleanly when it is absent.

  corpus/pngsuite/   PngSuite (public domain) — wordcraft-codecs compares every file
                     against the `image` crate. Fetch: cargo xtask corpus --download
  corpus/psd/        PSD samples from MIT/BSD projects (ag-psd, psd-tools test data).
                     Copy files in manually; licences must be MIT/BSD/CC0.
  corpus/tiff/       libtiff pics (optional)
  corpus/exr/        OpenEXR sample images (optional)
  corpus/raw/        raw.pixls.us samples, CC0 (optional)
",
        corpus.display()
    );
    if !download {
        return Ok(());
    }
    let dest = corpus.join("pngsuite");
    std::fs::create_dir_all(&dest).map_err(|e| format!("create {}: {e}", dest.display()))?;
    let tgz = corpus.join("PngSuite-2017jul19.tgz");
    let mut curl = Command::new("curl");
    curl.args(["-fsSL", "-o"]).arg(&tgz).arg(PNGSUITE_URL);
    run(curl, &format!("curl {PNGSUITE_URL}"))?;
    let mut tar = Command::new("tar");
    tar.arg("-xzf").arg(&tgz).arg("-C").arg(&dest);
    run(tar, "tar -xzf PngSuite-2017jul19.tgz")?;
    let _ = std::fs::remove_file(&tgz);
    let n = std::fs::read_dir(&dest).map(|d| d.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).count()).unwrap_or(0);
    println!("PngSuite: {n} PNG files in {}", dest.display());
    if n == 0 { Err("no PNG files extracted".into()) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nextest invocation must carry `--no-tests`: binary-only packages with no
    /// test targets (astroword-min) make nextest exit 4 otherwise, while libtest
    /// exits 0 for the same package. The flag needs an explicit action in current
    /// nextest (`--no-tests=pass`); a bare `--no-tests` is a usage error (exit 2).
    #[test]
    fn nextest_run_allows_packages_without_any_tests() {
        let args = nextest_run_args("astroword-min", false, &["-E", "not (test(x))"]);
        assert!(args.contains(&"--no-tests=pass"), "nextest args must include --no-tests=pass: {args:?}");
        assert!(!args.contains(&"--lib"), "binary-only package must not get --lib: {args:?}");
        let with_lib = nextest_run_args("wordcraft-doc", true, &[]);
        assert!(with_lib.contains(&"--lib"), "library package must keep --lib: {with_lib:?}");
        assert!(with_lib.contains(&"--no-tests=pass"), "library package also keeps --no-tests=pass: {with_lib:?}");
    }

    #[test]
    fn wasm_summary_lists_only_crates_with_checked_test_targets() {
        let included = "wordcraft-geom".to_string();
        let excluded: Vec<String> = WASM_TEST_EXCLUDED.iter().map(|s| format!("wordcraft-{s}")).collect();
        let mut set = vec![included.clone()];
        set.extend(excluded.iter().cloned());

        let test_set = wasm_test_set(&set);
        assert!(test_set.contains(&included));
        for pkg in &excluded {
            assert!(!test_set.contains(pkg), "{pkg} should be excluded from wasm_test_set");
        }

        let summary = wasm_summary(&set, &test_set);
        for pkg in &test_set {
            assert!(summary.contains(pkg), "summary should include {pkg}: {summary}");
        }
        for pkg in &excluded {
            assert!(!summary.contains(pkg), "summary should omit excluded {pkg}: {summary}");
        }
    }
}
