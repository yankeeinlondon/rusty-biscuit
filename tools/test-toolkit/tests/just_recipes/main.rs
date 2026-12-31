//! What Just recipes say, for the tests that inspect a recipe without running
//! it.
//!
//! A recipe comes from `just --dump`, which parses a Just file and runs
//! nothing, so another recipe's text can never satisfy an assertion. Each such
//! test is declared in this package's `[package.metadata.ci.tests]
//! just-recipes`, which makes an edit to any other recipe of that file select
//! nothing here: keep the declared recipes and the ones a test examines the
//! same. A test that runs a recipe, or reads other files too, belongs with
//! the package it tests.
//!
//! The kache recipes' behavior is pinned by running them in
//! `kache_init_contracts.rs`, `kache_ensure_contracts.rs`, and
//! `kache_status_contracts.rs`; what is here of them is what the fixture host
//! cannot run.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Each test joins its own Just file onto this in its own body, so the
/// test-input index maps an edit to that test and not to the whole binary.
fn repo_root() -> PathBuf {
    let manifest_dir = biscuit_test_harness::manifest_dir!();
    manifest_dir
        .parent()
        .and_then(Path::parent)
        .expect("test-toolkit must live under <repo>/tools/test-toolkit")
        .to_path_buf()
}

struct Recipe {
    /// Each parameter's name and its default, when that is a plain string.
    parameters: Vec<(String, Option<String>)>,
    /// The body without its indentation, and without the comment lines of a
    /// recipe `just` runs line by line. A script keeps its comments.
    body: String,
}

/// The recipe `name` of `justfile`, or of a file it imports.
fn recipe(justfile: &Path, name: &str) -> Recipe {
    let output = Command::new("just")
        .arg("--justfile")
        .arg(justfile)
        .args(["--dump", "--dump-format", "json"])
        .output()
        .expect("run just, which this package's CI cells install");
    assert!(
        output.status.success(),
        "just cannot read {}: {}",
        justfile.display(),
        String::from_utf8_lossy(&output.stderr)
    );
    let dump: Value = serde_json::from_slice(&output.stdout).expect("just dumps JSON");
    let recipe = &dump["recipes"][name];
    assert!(recipe.is_object(), "{} must define a `{name}` recipe", justfile.display());
    let script = recipe["shebang"].as_bool().expect("the dump says whether a recipe is a script");
    let parameters = recipe["parameters"]
        .as_array()
        .expect("a list of parameters")
        .iter()
        .map(|parameter| {
            let name = parameter["name"].as_str().expect("a parameter has a name");
            (name.to_owned(), parameter["default"].as_str().map(str::to_owned))
        })
        .collect();
    let lines = recipe["body"].as_array().expect("a list of body lines").iter().map(line);
    let body: Vec<String> = lines.filter(|line| script || !line.starts_with('#')).collect();
    Recipe { parameters, body: body.join("\n") }
}

/// One dumped body line: text, and interpolations as nested lists.
fn line(fragments: &Value) -> String {
    let fragments = fragments.as_array().expect("a body line is a list of fragments");
    fragments
        .iter()
        .map(|fragment| match fragment {
            Value::String(text) => text.clone(),
            interpolation => format!("{{{{ {} }}}}", expression(&interpolation[0])),
        })
        .collect()
}

/// A dumped expression as it is spelled in a Just file, for the two forms
/// these tests look for; any other stays JSON, which no assertion matches.
fn expression(value: &Value) -> String {
    match value.as_array().map(Vec::as_slice) {
        Some([kind, Value::String(name)]) if kind == "variable" => name.clone(),
        Some([kind, Value::String(name), arguments @ ..]) if kind == "call" => {
            let arguments: Vec<String> = arguments.iter().map(expression).collect();
            format!("{name}({})", arguments.join(", "))
        }
        _ => value.to_string(),
    }
}

/// The arguments of the `cargo install` command `recipe` runs, up to the end
/// of that command; empty when it runs none.
fn cargo_install_arguments(recipe: &Recipe) -> Vec<String> {
    let logical = recipe.body.replace("\\\n", " ");
    logical
        .lines()
        .filter_map(|line| {
            let words: Vec<&str> = line.trim_start_matches(['@', '-', '?']).split_whitespace().collect();
            let after = words.strip_prefix(&["cargo", "install"])?;
            let end = after.iter().position(|word| matches!(*word, "||" | "&&" | "|" | ";" | "#")).unwrap_or(after.len());
            Some(after[..end].iter().map(|word| (*word).to_owned()).collect())
        })
        .next()
        .unwrap_or_default()
}

fn enables_image(arguments: &[String]) -> bool {
    arguments.windows(2).any(|pair| pair == ["--features", "image"])
}

/// Without `--features image` the installed `icon` cannot draw inline images,
/// and an icon without a glyph becomes text even in a terminal that could
/// draw it. An earlier version of the recipe shipped without the flag.
#[test]
fn install_recipe_enables_image_feature() {
    let install = recipe(&repo_root().join("biscuit-icon/justfile"), "install");
    let arguments = cargo_install_arguments(&install);
    assert!(
        enables_image(&arguments),
        "`install` must pass `--features image` to `cargo install`: {arguments:?}"
    );
}

/// Only an argument of the recipe's own `cargo install` counts.
#[test]
fn an_image_flag_anywhere_else_enables_nothing() {
    let directory = tempfile::tempdir().expect("a temporary directory");
    let justfile = directory.path().join("justfile");
    let other = "cli:\n    cargo run --features image\n";
    let enabled = |install: &str| {
        fs::write(&justfile, format!("{other}\n{install}")).expect("write the justfile");
        enables_image(&cargo_install_arguments(&recipe(&justfile, "install")))
    };
    assert!(enabled("install:\n    @cargo install --path ./cli --features image || exit 1\n"), "control");
    assert!(enabled("install:\n    cargo install --path ./cli \\\n        --features image\n"), "a continued line");
    for (case, install) in [
        ("another recipe", "install:\n    cargo install --path ./cli\n"),
        ("a comment above", "# --features image\ninstall:\n    cargo install --path ./cli\n"),
        ("a comment in the body", "install:\n    # --features image\n    cargo install --path ./cli\n"),
        ("a trailing comment", "install:\n    cargo install --path ./cli # --features image\n"),
        ("another command", "install:\n    cargo install --path ./cli || cargo build --features image\n"),
        ("no install", "install:\n    cargo build --features image\n"),
    ] {
        assert!(!enabled(install), "{case}");
    }
}

#[test]
fn notification_recipes_keep_their_background_cli_contract() {
    let notify = repo_root().join("just/notify.just");
    for name in ["_speak", "_say"] {
        let body = recipe(&notify, name).body;
        assert!(body.contains("so-you-say \"{{ args }}\" --background"), "{name}:\n{body}");
    }
    let play = recipe(&notify, "_play_background").body;
    assert!(play.contains("playa effect \"{{ effect }}\" --background"), "{play}");
}

#[test]
fn just_commit_is_deterministic_under_ci() {
    let recipe = recipe(&repo_root().join("justfile"), "commit").body;
    let ci_branch = recipe
        .find(r#"if [[ -n "${CI:-}" ]]; then"#)
        .expect("`just commit` must branch on CI");
    let ci_exit = recipe[ci_branch..]
        .find("exit 0")
        .expect("the CI branch must return before the interactive flow");
    let ci_path = &recipe[ci_branch..ci_branch + ci_exit];

    assert!(
        ci_path.contains("git commit -m"),
        "the CI branch must perform a plain git commit"
    );
    for interactive in ["claudine", "_speak", "COMMIT_MODEL"] {
        assert!(
            !ci_path.contains(interactive),
            "the CI branch must not reach `{interactive}` — no LLM, audio, or network on a runner"
        );
    }
    assert!(
        recipe.contains("{{ quote(args) }}"),
        "the CI message must be shell-quoted rather than interpolated raw"
    );
}

/// Git Bash answers `/d/a/repo` for `$PWD`, a spelling no native Windows
/// program can open, so what verification reports to the steps after it goes
/// through `_native_path`.
#[test]
fn an_archive_consumer_hands_native_programs_native_paths() {
    let justfile = repo_root().join("justfile");
    let verify = recipe(&justfile, "_ci_build_verify").body;
    let verifier_ran = verify
        .find("\"${tool}\" \"${verify_args[@]}\"")
        .expect("`_ci_build_verify` runs the verifier");
    let output_block = verify
        .find(">>\"${GITHUB_OUTPUT}\"")
        .expect("`_ci_build_verify` writes its outputs");
    let key_helper = verify
        .find("echo \"key_helper=${tool}\"")
        .expect("`_ci_build_verify` must report the verified tool as `key_helper`");
    assert!(
        verifier_ran < key_helper && key_helper < output_block,
        "`key_helper` must be reported only after the verifier succeeded, inside the \
         `$GITHUB_OUTPUT` block"
    );
    for normalized in [
        "dir=\"$(just _native_path '{{ dir }}')\"",
        "workspace=\"$(just _native_path \"$PWD\")\"",
    ] {
        assert!(
            verify.contains(normalized),
            "`_ci_build_verify` must normalize its paths: expected `{normalized}`"
        );
    }
    assert!(
        recipe(&justfile, "_native_path").body.contains("cygpath -m --"),
        "`_native_path` answers the drive-qualified, forward-slash spelling — the one \
         form both MSYS and Win32 accept, and the one with no verbatim prefix"
    );
}

/// The installer always targets the latest release (a same-version host is a
/// binstall no-op, so a second `just init` changes nothing) and exposes the
/// binary-only mode as a positional boolean. The meets-floor
/// "not reinstalling" skip is gone: the floor is a check the other recipes
/// apply, never a pin.
#[test]
fn install_kache_targets_latest_in_a_binary_only_mode() {
    let Recipe { parameters, body: block } = recipe(&repo_root().join("justfile"), "install-kache");
    assert_eq!(
        parameters,
        [("binary_only".to_owned(), Some("false".to_owned()))],
        "the recipe must declare the binary_only parameter with a full-mode default"
    );
    assert!(
        block.contains("cargo binstall --no-confirm kache"),
        "the install path is cargo-binstall against the latest release"
    );
    assert!(
        !block.contains("binstall --no-confirm --force"),
        "binstall --force would reinstall an already-latest binary on every init, breaking \
         idempotence (--force belongs to the source-install fallback alone)"
    );
    assert!(
        !block.contains("not reinstalling"),
        "the meets-floor skip is gone: install means install-or-upgrade"
    );
    assert!(
        block.contains("must be exactly 'true' or 'false', passed positionally"),
        "a mistyped mode value is a usage error, not a silent full run"
    );
}

/// On macOS every install or upgrade re-signs the binary ad hoc and is gated
/// on the shared env-passthrough probe, with a source install as the
/// fallback — so no upgrade path can skip the re-sign (spec §3).
#[test]
fn install_kache_resigns_and_gates_on_macos_with_source_fallback() {
    let block = recipe(&repo_root().join("justfile"), "install-kache").body;
    assert!(
        block.contains("codesign --force -s - \"$(command -v kache)\""),
        "the ad hoc re-sign runs against the installed binary immediately after install"
    );
    assert!(
        block.contains("./scripts/kache-host.sh probe-passthrough"),
        "the gate is the shared probe's verification, not the re-sign itself"
    );
    assert!(
        block.contains("cargo install --locked --force kache"),
        "a re-signed binary that still strips DYLD_* falls back to a source install; --force \
         replaces the binary cargo would otherwise skip as already installed"
    );
    // The probe runs first: an already re-signed binary is left untouched, so
    // a same-version init rewrites nothing and restarts no daemon (spec
    // verification check 5). A fresh binstall release is hardened, fails the
    // probe, and is re-signed — the re-sign cannot be skipped by any upgrade.
    let probe = block
        .find("./scripts/kache-host.sh probe-passthrough")
        .expect("the shared probe gates the install");
    let resign = block
        .find("codesign --force -s -")
        .expect("the ad hoc re-sign exists");
    assert!(
        probe < resign,
        "the passthrough probe must gate BEFORE the re-sign fires"
    );
}

/// The ownership split (2026-09-23 ruling): install-kache owns the binary and
/// nothing else — no daemon work in either mode, and config writes only in
/// full mode.
#[test]
fn install_kache_owns_the_binary_and_nothing_else() {
    let block = recipe(&repo_root().join("justfile"), "install-kache").body;
    assert!(
        !block.contains("kache daemon"),
        "daemon lifecycle belongs to _ensure-kache's post-config-write step, never here"
    );
    let mode_gate = block
        .find("if [[ \"{{ binary_only }}\" == \"false\" ]]; then")
        .expect("the config seed must sit behind the full-mode gate");
    let seed = block
        .find("local_max_size")
        .expect("the default store-cap seed stays in full mode");
    assert!(
        mode_gate < seed,
        "the store-cap seed is a config write and therefore full-mode only"
    );
}

/// CI never installs or upgrades kache; if a workflow ever runs `just init`,
/// the step steps aside before probing (2026-09-23 ruling).
#[test]
fn ensure_kache_steps_aside_in_ci_environments() {
    let block = recipe(&repo_root().join("justfile"), "_ensure-kache").body;
    let guard = block
        .find("${CI:-}")
        .or_else(|| block.find("${GITHUB_ACTIONS:-}"))
        .expect("the CI guard reads CI/GITHUB_ACTIONS");
    let probe = block
        .find("./scripts/kache-host.sh qualify")
        .expect("the probe runs");
    assert!(
        guard < probe,
        "the CI guard must run before anything that could install or upgrade"
    );
}

/// The report block (spec §6): verdict with devices, the worktree-base line,
/// version against the floor, passthrough, the store and whether it moved,
/// the old/abandoned store size (reported, never deleted), daemon state, and
/// the activation state.
#[test]
fn ensure_kache_ends_with_the_one_report_block() {
    let block = recipe(&repo_root().join("justfile"), "_ensure-kache").body;
    for key in [
        "say \"verdict\"",
        "say \"worktree base\"",
        "say \"version\"",
        "say \"passthrough\"",
        "say \"store\"",
        "say \"old store\"",
        "say \"daemon\"",
        "say \"activation\"",
    ] {
        assert!(
            block.contains(key),
            "the spec §6 report block must carry `{key}`"
        );
    }
    assert!(
        block.contains("du -sh"),
        "an abandoned store's size is reported; its deletion stays with the human"
    );
}

/// kache-status reads the store, devices, base, and passthrough from the
/// shared probe (`kache doctor` behind it) — never a reconstruction of
/// kache's resolution rules, which produced false verdicts — keeps the
/// activation-precedence reporting, and fails loudly on drift while active.
#[test]
fn kache_status_shares_the_probe_and_fails_loudly_on_drift() {
    let block = recipe(&repo_root().join("justfile"), "kache-status").body;
    assert!(
        block.contains("./scripts/kache-host.sh report"),
        "status facts come from the same probe the init verdict used"
    );
    assert!(
        !block.contains("KACHE_DIR"),
        "the KACHE_DIR reconstruction behind the false verdicts is gone"
    );
    assert!(
        block.contains("./scripts/kache-host.sh wrapper"),
        "the active wrapper comes from the shared Cargo-precedence helper, not a text search"
    );
    assert!(
        block.contains(r#"export RUSTC_WRAPPER=\"\""#),
        "the empty-value neutralization guidance stays, restated for the config-file era"
    );
    assert!(
        block.contains("exit 1"),
        "drift while active fails loudly (non-zero exit)"
    );
}

/// No recipe text may still assert the superseded policy anywhere in the
/// justfile — comment drift is checked in the same change as the behavior
/// (repo rule).
#[test]
fn justfile_carries_no_stale_kache_policy_text() {
    let justfile = fs::read_to_string(repo_root().join("justfile")).expect("read the root justfile");
    for stale in [
        "Installed, NOT activated",
        "never reinstall",
        "never reinstalling",
        "Activation stays a host decision",
        "Exists because activation is HOST policy",
        "does NOT activate it",
        "skipped on WSL",
        "skipped on Windows",
    ] {
        assert!(
            !justfile.contains(stale),
            "stale policy text `{stale}` remains in the justfile"
        );
    }
}
