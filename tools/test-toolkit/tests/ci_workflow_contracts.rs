//! Durable CI/CD workflow contract tests.
//!
//! These guard the invariants of the package-keyed CI grid
//! (`fixes/2026-08-06-cicd`): the package is the unit of selection, execution,
//! and result identity; the repository tracks no rustc wrapper while `just
//! init` owns the compiler-cache host setup through one ordered sequence
//! (2026-09-23) that CI never enters; the
//! primary workflow runs a bootstrap preflight that gates the package fan-out;
//! declared test tiers are non-vacuous; and release automation follows
//! successful CI instead of racing it. They inspect workflow/action and
//! manifest source so a regression fails locally without a live GitHub Actions
//! run.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};

fn repo_root() -> PathBuf {
    let manifest_dir = biscuit_test_harness::manifest_dir!();
    manifest_dir
        .parent()
        .and_then(|path| path.parent())
        .expect("test-toolkit must live under <repo>/tools/test-toolkit")
        .to_path_buf()
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    // Working trees on Windows check out CRLF (core.autocrlf=true) while the
    // index holds LF; contract scanning must not depend on the host's checkout
    // convention.
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()))
        .replace("\r\n", "\n")
}

fn workflow(name: &str) -> String {
    read(&format!(".github/workflows/{name}"))
}

/// Splits a workflow's `jobs:` section into one block per job. Everything above
/// `jobs:` is dropped so an input's `description:` prose cannot be mistaken for a
/// step that runs the command it describes.
fn jobs(source: &str) -> Vec<String> {
    let jobs_section = source
        .split_once("\njobs:\n")
        .expect("every workflow declares a jobs: section")
        .1;

    let mut blocks: Vec<String> = Vec::new();
    for line in jobs_section.lines() {
        let opens_block = line.starts_with("  ")
            && !line.starts_with("   ")
            && line.ends_with(':')
            && !line.trim_start().starts_with(['#', '-']);
        if opens_block {
            blocks.push(String::new());
        }
        if let Some(block) = blocks.last_mut() {
            block.push_str(line);
            block.push('\n');
        }
    }
    blocks
}

fn job_block(file: &str, header: &str) -> String {
    let source = workflow(file);
    jobs(&source)
        .into_iter()
        .find(|job| job.starts_with(header))
        .unwrap_or_else(|| panic!("{file} must define the `{}` job", header.trim()))
}

/// Every workspace package's resolved `[package.metadata.ci]` policy plus its
/// manifest path, which source-based contracts use to find the owning crate.
///
/// EVERY member is enumerated: a package with no metadata block yields an
/// empty record (the default policy), because the default-policy packages are
/// precisely what the undeclared-tier guards exist for. Dropping them here is
/// how `claudine-gen` owned real L2 tests while every contract stayed green.
fn package_policies() -> Vec<serde_json::Value> {
    let output = Command::new("cargo")
        .args(["metadata", "--no-deps", "--format-version", "1"])
        .current_dir(repo_root())
        .output()
        .expect("cargo metadata runs");
    assert!(
        output.status.success(),
        "cargo metadata failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("metadata is JSON");
    let members: Vec<&str> = metadata["workspace_members"]
        .as_array()
        .expect("workspace_members is an array")
        .iter()
        .map(|value| value.as_str().expect("member id is a string"))
        .collect();
    metadata["packages"]
        .as_array()
        .expect("packages is an array")
        .iter()
        .filter(|package| members.contains(&package["id"].as_str().unwrap_or("")))
        .map(|package| {
            let mut record = serde_json::Map::new();
            record.insert("name".to_owned(), package["name"].clone());
            record.insert("manifest-path".to_owned(), package["manifest_path"].clone());
            if let Some(ci) = package["metadata"]["ci"].as_object() {
                for (key, value) in ci {
                    record.insert(key.clone(), value.clone());
                }
            }
            serde_json::Value::Object(record)
        })
        .collect()
}

fn gating_packages() -> Vec<serde_json::Value> {
    package_policies()
        .into_iter()
        .filter(|policy| policy["gates"].as_bool().unwrap_or(true))
        .collect()
}

// --- D1/D2: no tracked rustc wrapper; init owns the kache host setup ---------

#[test]
fn repository_tracks_no_rustc_wrapper() {
    let config = repo_root().join(".cargo/config.toml");
    if config.exists() {
        let source = fs::read_to_string(&config).expect("read .cargo/config.toml");
        assert!(
            !source.contains("rustc-wrapper"),
            ".cargo/config.toml must not set rustc-wrapper — that is host policy, \
             not repository policy (docs/kache-strategy.md)"
        );
    }
}

/// The Phase 1 compiler-work wrapper is bound to one command, never to a job or
/// a workflow.
///
/// Mixing wrapped and unwrapped units in one `target/` is a documented
/// repository hazard, and a workflow- or job-level `RUSTC_WRAPPER` is exactly
/// how that happens: the runner-tool builds, the native-prerequisite recipes,
/// and the counter's own build would all be wrapped too. The only permitted
/// non-step spelling is the empty value each workflow already sets to clear a
/// stray host wrapper.
#[test]
fn the_compiler_work_wrapper_is_never_global() {
    for file in ["_package-ci.yml", "_wsl-ci.yml", "_area-ci.yml", "ci.yml"] {
        let source = read(&format!(".github/workflows/{file}"));
        for line in source.lines() {
            let executable = line.split('#').next().unwrap_or("");
            if !executable.contains("RUSTC_WRAPPER:") {
                continue;
            }
            let value = executable
                .split_once("RUSTC_WRAPPER:")
                .map(|(_, rest)| rest.trim())
                .unwrap_or("");
            if value == "\"\"" {
                // The clearing value is allowed at any level; it can only ever
                // remove a wrapper.
                continue;
            }
            assert!(
                value.contains("steps.counter.outputs.wrapper"),
                "{file}: the only non-empty `RUSTC_WRAPPER` permitted is the measurement \
                 step's output, so an unmeasured run inherits the empty value; found \
                 `{value}`"
            );
            let indent = line.len() - line.trim_start().len();
            // A step's `env:` entry indents to ten in these files; a job-level
            // `env:` reaches six and a workflow-level one two.
            assert!(
                indent >= 8,
                "{file}: `RUSTC_WRAPPER` naming a binary must sit in a STEP's `env:`, not a \
                 job or workflow one — a job-wide wrapper would also wrap the runner-tool \
                 builds and mix wrapped and unwrapped units in one target/. Found indent \
                 {indent}"
            );
        }
        assert!(
            source.contains("RUSTC_WRAPPER: \"\""),
            "{file}: must still clear a stray host wrapper at workflow level"
        );
    }
}

/// Every workflow that runs on a Windows host runs Python in UTF-8 mode.
///
/// CI's scripts print non-ASCII, and a Windows runner's piped stdout is cp1252
/// otherwise: `completion.py`'s check mark raised `UnicodeEncodeError` after
/// every test of a Windows cell had passed, so no Windows cell could go green.
#[test]
fn windows_hosted_workflows_run_python_in_utf8_mode() {
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        let source = read(&format!(".github/workflows/{file}"));
        assert!(
            source.lines().any(|line| line == "  PYTHONUTF8: \"1\""),
            "{file}: must set `PYTHONUTF8: \"1\"` in its workflow-level `env:`"
        );
    }
}

/// The entries of the `env:` block that opens at `indent` spaces in `block`:
/// the first such block, read until the next line indented no deeper than it.
/// `None` when the block declares no `env:` at that indent.
fn env_block(block: &str, indent: usize) -> Option<BTreeMap<String, String>> {
    let opener = format!("{}env:", " ".repeat(indent));
    let mut lines = block.lines().skip_while(|line| *line != opener);
    lines.next()?;
    let mut entries = BTreeMap::new();
    for line in lines {
        let trimmed = line.trim_start();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if line.len() - trimmed.len() <= indent {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            entries.insert(key.trim().to_string(), value.trim().to_string());
        }
    }
    Some(entries)
}

/// Every job that runs `evidence-client capture begin` writes no Python
/// bytecode while its checkout is captured.
///
/// The cell's steps run repository Python (`scripts/ci/*.py`, and the tests
/// themselves) in the checkout the capture checks before and after the gate. A
/// `__pycache__` written there is an ignored path outside the declared outputs,
/// so a passing run was refused as a dirty checkout. The setting must reach
/// every step of the job, from a workflow-, job-, or step-level `env:`, and a
/// `wsl-bash` step must also forward it into the guest through WSLENV.
#[test]
fn every_capturing_job_writes_no_python_bytecode() {
    let workflows = repo_root().join(".github/workflows");
    let mut files: Vec<PathBuf> = fs::read_dir(&workflows)
        .expect("read .github/workflows")
        .map(|entry| entry.expect("a workflow entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yml" || ext == "yaml"))
        .collect();
    files.sort();
    // The innermost `env:` that names a variable is the one the step sees.
    let effective = |name: &str, scopes: [&Option<BTreeMap<String, String>>; 3]| {
        scopes
            .into_iter()
            .find_map(|env| env.as_ref().and_then(|entries| entries.get(name)).cloned())
    };
    let mut sites = 0;
    for path in files {
        let file = path.file_name().expect("a file name").to_string_lossy().into_owned();
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
            .replace("\r\n", "\n");
        let Some((preamble, _)) = source.split_once("\njobs:\n") else {
            continue;
        };
        let workflow_env = env_block(preamble, 0);
        for job in jobs(&source) {
            let captures = job.lines().any(|line| {
                !line.trim_start().starts_with('#') && line.contains("capture begin")
            });
            if !captures {
                continue;
            }
            sites += 1;
            let name = job.lines().next().unwrap_or_default().trim().to_string();
            let job_env = env_block(job.split("    steps:\n").next().unwrap_or_default(), 4);
            for step in steps(&job) {
                let step_env = env_block(&step, 8);
                let label = format!("{file} {name} step `{}`", step_name(&step));
                let scopes = [&step_env, &job_env, &workflow_env];
                assert_eq!(
                    effective("PYTHONDONTWRITEBYTECODE", scopes).as_deref(),
                    Some("\"1\""),
                    "{label}: must run with `PYTHONDONTWRITEBYTECODE: \"1\"` from the \
                     workflow, job, or step `env:`; a `__pycache__` in the captured checkout \
                     makes the run nonreusable"
                );
                if step.contains("shell: wsl-bash") {
                    let forwarded = effective("WSLENV", scopes).is_some_and(|value| {
                        value
                            .trim_matches('"')
                            .split(':')
                            .any(|entry| entry.split('/').next() == Some("PYTHONDONTWRITEBYTECODE"))
                    });
                    assert!(
                        forwarded,
                        "{label}: a `wsl-bash` step's WSLENV must list PYTHONDONTWRITEBYTECODE, \
                         or the guest never sees it"
                    );
                }
            }
        }
    }
    assert!(sites > 0, "no workflow job runs `capture begin`; the scan found nothing");
}

/// Measuring compiler work changes no cell, artifact, or gate.
///
/// The switch defaults off on every path, and its steps publish a measurement
/// artifact of their own rather than editing the status document the rollup
/// reads to decide a cell's outcome. A baseline that could change a result is
/// not a baseline.
#[test]
fn the_compiler_work_measurement_defaults_off_and_produces_its_own_artifact() {
    // `_wsl-ci.yml` is absent on purpose: the guest owns no compile to measure
    // any more. Its archive came from a package-local producer that no longer
    // exists, and the Linux owner's measurement is published under the
    // wsl2-ubuntu cell exactly as before.
    for file in ["_package-ci.yml", "_area-ci.yml"] {
        let source = read(&format!(".github/workflows/{file}"));
        let input = source
            .split("measure-compiler-work:")
            .nth(1)
            .unwrap_or_else(|| panic!("{file} must declare the measure-compiler-work input"));
        assert!(
            input.contains("type: boolean") && input.contains("default: false"),
            "{file}: measure-compiler-work must be a boolean defaulting to false"
        );
    }

    // `ci.yml` only exposes it on `workflow_dispatch`, so an ordinary pull
    // request or push cannot turn it on.
    let ci = read(".github/workflows/ci.yml");
    let dispatch = ci
        .split("workflow_dispatch:")
        .nth(1)
        .expect("ci.yml declares workflow_dispatch");
    assert!(
        dispatch.contains("measure-compiler-work:"),
        "ci.yml must expose the measurement switch on workflow_dispatch alone"
    );
    assert!(
        ci.contains("measure-compiler-work: ${{ inputs.measure-compiler-work == true }}"),
        "ci.yml must pass the switch as a strict boolean, so a null `inputs` on a \
         pull_request or push reads as false"
    );

    let package = read(".github/workflows/_package-ci.yml");
    let wsl = read(".github/workflows/_wsl-ci.yml");
    assert!(
        !wsl.contains("measure-compiler-work") && !wsl.contains("RUSTC_WRAPPER: ${{"),
        "_wsl-ci.yml compiles nothing and must carry no measurement switch or wrapper"
    );
    assert!(
        package.contains("name: measurement-${{ matrix.package }}-"),
        "_package-ci.yml: the measurement must be its own {{package, gate, environment}}-keyed \
         artifact"
    );
    assert!(
        !package.contains("BISCUIT_CI_STAGE_SECONDS") || !package.contains("compiler_work\":%s"),
        "_package-ci.yml: the measurement must not be written into status.json — the rollup \
         reads that document to decide cell outcomes"
    );
    // The status writers are unchanged: none of them reads a measurement output.
    for needle in ["steps.counter.outputs", "steps.compiler_work.outputs"] {
        for status_block in package.split("- name: Record producer status").skip(1) {
            let block = status_block.split("- name: Upload producer status").next().unwrap_or("");
            assert!(
                !block.contains(needle),
                "_package-ci.yml: a producer status step must not read `{needle}`"
            );
        }
    }
}

#[test]
fn kache_has_a_single_version_floor() {
    let version = read(".github/kache-min-version");
    assert!(
        !version.trim().is_empty(),
        ".github/kache-min-version must hold the single minimum kache version"
    );

    let justfile = fs::read_to_string(repo_root().join("justfile"))
        .expect("read the root justfile")
        .replace("\r\n", "\n");
    assert!(
        justfile.contains(".github/kache-min-version"),
        "root justfile must read KACHE_MIN_VERSION from the single authority file"
    );
    assert!(
        !justfile.contains(r#"KACHE_MIN_VERSION := ""#),
        "root justfile must not hard-code a second kache version literal"
    );
    assert!(
        !justfile.contains("--version \"{{ KACHE_MIN_VERSION }}\""),
        "install-kache installs the latest release; the floor is a check, not a pin"
    );
}

/// The root justfile plus every file it `import`s — the full recipe surface a
/// recipe could activate from. The caller reads the root text, so the CI
/// test-input index attributes that read to the calling test.
fn justfile_corpus(root: &str) -> Vec<String> {
    let mut corpus = vec![root.to_owned()];
    for line in root.lines() {
        if let Some(rest) = line.strip_prefix("import \"")
            && let Some(path) = rest.strip_suffix('"')
        {
            corpus.push(read(path));
        }
    }
    corpus
}

/// Ruling 2026-09-23 (`fixes/2026-09-23-ensuring-kache-support`), superseding
/// the 2026-09-09 activation-is-host-policy ruling this test used to pin:
/// `just init` owns the kache host setup end to end through `_ensure-kache`'s
/// ordered sequence — probe, install, store placement, user config write,
/// daemon lifecycle, activation LAST — under the failure contract pinned in
/// `just_recipes`. What stays structural here: the repository
/// tracks no rustc wrapper (a qualifying host's activation lives in its own
/// `$CARGO_HOME/config.toml`, written only by that sequence), the installer
/// stays an explicit recipe targeting latest (the floor is a check, not a
/// pin), and no recipe may activate outside the sequence — a bare `kache
/// init` or `export RUSTC_WRAPPER=kache` line, or an activation write from
/// any other recipe, is the ungated activation whose wrapped-but-broken
/// builds this fix exists to prevent.
#[test]
fn init_owns_the_kache_host_setup_through_the_ensure_step() {
    let justfile = fs::read_to_string(repo_root().join("justfile"))
        .expect("read the root justfile")
        .replace("\r\n", "\n");
    assert!(
        justfile.contains("    just _ensure-kache\n"),
        "`just init` must run the `_ensure-kache` step"
    );
    assert!(
        justfile.contains("_ensure-kache:"),
        "the `_ensure-kache` step must exist"
    );
    assert!(
        justfile.contains("install-kache binary_only="),
        "the installer must remain available as an explicit recipe (binary_only parameter)"
    );

    // No recipe — in the root justfile or any file it imports — may activate
    // kache by hand.
    for source in justfile_corpus(&justfile) {
        for line in source.lines() {
            let cmd = line.trim_start();
            assert!(
                !(cmd.starts_with("kache init")
                    || cmd.starts_with("export RUSTC_WRAPPER=kache")),
                "no recipe may activate kache by hand; activation is the last step of \
                 _ensure-kache's ordered sequence (docs/kache-strategy.md)"
            );
        }
    }

    // The activation write itself — the merge helper carrying a NON-EMPTY
    // rustc-wrapper value — may appear only inside `_ensure-kache`. (The
    // empty-value write is the failure contract's undo and travels with it.)
    let mut activators: Vec<String> = Vec::new();
    let mut recipe = String::new();
    for line in justfile.lines() {
        let is_header = !line.is_empty()
            && !line.starts_with(' ')
            && !line.starts_with('\t')
            && !line.starts_with('#')
            && !line.starts_with("import")
            && line.contains(':')
            && !line.contains(":=");
        if is_header {
            recipe = line.split(':').next().unwrap_or("").trim().to_owned();
        }
        if line.contains("rustc-wrapper kache") {
            activators.push(recipe.clone());
        }
    }
    assert_eq!(
        activators,
        vec!["_ensure-kache".to_owned()],
        "the activation write belongs to _ensure-kache's ordered sequence alone — \
         no other recipe may write a non-empty rustc-wrapper"
    );
}

/// The 2026-09-23 CI rule: CI never installs or upgrades kache — runners have
/// no clone-capable store of their own, and `Swatinem/rust-cache` serves the
/// legs that compile. `_ensure-kache` carries an in-recipe CI guard as a
/// backstop, but the contract is stronger than the guard: no workflow may run
/// `just init` (which owns the host setup) or reach for kache's installer at
/// all, so a workflow that starts fighting the runner's own cache setup fails
/// here before it ships.
#[test]
fn ci_never_runs_init_nor_installs_or_upgrades_kache() {
    let workflows = repo_root().join(".github/workflows");
    for entry in fs::read_dir(&workflows).expect("read .github/workflows") {
        let path = entry.expect("workflow entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yml") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = read(&format!(".github/workflows/{name}"));
        for line in source.lines() {
            // Comments and prose cannot execute; a marker inside them must
            // not fail the contract the way an executable step would.
            let executable = line.split('#').next().unwrap_or("").trim();
            if executable.is_empty() {
                continue;
            }
            assert!(
                !executable.contains("just init"),
                "{name}: CI must not run `just init` — init owns the kache host setup, \
                 and a runner's filesystem is not ours to qualify"
            );
            let manages_kache = executable.contains("kache")
                && (executable.contains("install-kache")
                    || executable.contains("binstall")
                    || executable.contains("cargo install")
                    || executable.contains("kache init"));
            assert!(
                !manages_kache,
                "{name}: CI must not install or upgrade kache (`{executable}`)"
            );
        }
    }
}

#[test]
fn ci_does_not_wire_the_kache_wrapper() {
    for stale in [".github/actions/enable-kache", ".github/actions/report-kache"] {
        assert!(
            !repo_root().join(stale).exists(),
            "{stale} must not exist — CI no longer uses the kache wrapper"
        );
    }

    let workflows = repo_root().join(".github/workflows");
    for entry in fs::read_dir(&workflows).expect("read .github/workflows") {
        let path = entry.expect("workflow entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yml") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = read(&format!(".github/workflows/{name}"));
        for marker in ["enable-kache", "report-kache", "kunobi-ninja/kache-action"] {
            assert!(
                !source.contains(marker),
                "{name} references `{marker}`; CI must not wire the kache wrapper"
            );
        }
    }
}

#[test]
fn every_cargo_workflow_neutralizes_a_stray_rustc_wrapper() {
    let workflows = repo_root().join(".github/workflows");
    for entry in fs::read_dir(&workflows).expect("read .github/workflows") {
        let path = entry.expect("workflow entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yml") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = read(&format!(".github/workflows/{name}"));
        let touches_cargo = source.contains("cargo ") || source.contains("just ");
        if !touches_cargo {
            continue;
        }
        assert!(
            source.contains("RUSTC_WRAPPER"),
            "{name} can invoke Cargo but does not clear RUSTC_WRAPPER"
        );
    }
}

#[test]
fn cross_check_unix_builds_neutralize_host_compiler_wrappers() {
    let source = read("scripts/cross-check.sh");
    let prelude = source
        .split_once("unix_prelude() {")
        .expect("Unix remote prelude")
        .1
        .split_once("\nEOF\n}")
        .expect("end of Unix remote prelude")
        .0;
    for variable in ["RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER"] {
        assert!(
            prelude.contains(&format!("export {variable}=\"\"")),
            "cross-check must clear {variable} before native and archive builds; \
             unsetting it permits host config or cold-build shims to reactivate caching"
        );
    }
}

// --- D3: bootstrap preflight gates package fan-out ---------------------------

#[test]
fn primary_ci_runs_a_bootstrap_preflight_before_fan_out() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("preflight:"),
        "ci.yml must define a bootstrap preflight job"
    );
    assert!(
        ci.contains("fromJSON(needs.scope.outputs.preflight_os)"),
        "preflight breadth must come from the scope-derived OS matrix"
    );
    assert!(
        ci.contains(r#"RUSTC_WRAPPER: """#),
        "preflight must prove Cargo works on a clean checkout with no wrapper"
    );
    assert!(
        ci.contains("needs: [scope, preflight]"),
        "the package fan-out must depend on a successful preflight"
    );
}

#[test]
fn expensive_tiers_stage_behind_l1_but_lint_never_gates_it() {
    let shared = workflow("_package-ci.yml");
    // The expensive L2 and browser tiers are ORDERED after L1 (D4) — but only
    // ordered. Requiring L1 to have passed meant one red L1 deleted the whole
    // tier's evidence and the rollup recorded MISSING.
    assert!(
        shared.matches("needs: test").count() >= 2,
        "the L2 and browser tiers must each be ordered after L1 (D4)"
    );
    assert!(
        shared.matches("!cancelled() && inputs.").count() >= 2,
        "the L2 and browser tiers must run on `!cancelled()`, not on L1 success — \
         absence of evidence must never be a side effect of a failure elsewhere"
    );
    // L1 does NOT stage behind lint. A clippy hint in one package must not
    // delete another package's L1 leg's evidence.
    assert!(
        !shared.contains("needs: lint"),
        "the L1 test job must not depend on lint — a lint failure must not suppress test evidence"
    );
}

#[test]
fn a_failing_leg_can_never_be_dropped_from_the_run_verdict() {
    // Job-level `continue-on-error` erases the leg from the run's verdict. The
    // STEP-level normalization of the gate commands is a different thing: the
    // job stays a blocking job, and the failed command reaches the area
    // rollup as a FAILED cell (`a_failed_gate_command_is_normalized_so_its_area_owns_the_outcome`).
    for block in jobs(&workflow("_package-ci.yml")) {
        assert!(
            !executable_lines(&block).contains("\n    continue-on-error"),
            "no gate job may be continue-on-error — that erases the leg from the run's verdict: {}",
            block.lines().next().unwrap_or("").trim()
        );
    }
}

#[test]
fn package_ci_selects_the_ci_nextest_profile_explicitly() {
    let shared = workflow("_package-ci.yml");
    assert!(
        shared.contains("NEXTEST_PROFILE: ci"),
        "package CI must explicitly select the `ci` nextest profile, not rely on detection (D6)"
    );
}

/// AC2/AC10: every matrix is planner-derived, never static or
/// directory-derived — the area fan-out in `ci.yml` and the row sets the area
/// hands to its one execution call.
#[test]
fn the_package_matrix_is_scope_derived_not_static() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("fromJSON(needs.scope.outputs.scheduled_areas)")
            && ci.contains("fromJSON(needs.scope.outputs.area_rows)[matrix.area]"),
        "ci.yml must fan out one caller identity per planner-selected area, and \
         hand that area its own planner-built dispatch rows"
    );
    let area = workflow("_area-ci.yml");
    // The four disjoint sets, forwarded verbatim. Nothing here re-derives or
    // re-partitions them: the planner's `row_sets` is the only producer.
    for set in ["test", "check", "lint", "wsl"] {
        assert!(
            area.contains(&format!("{set}-rows: ${{{{ toJSON(fromJSON(inputs.rows).{set}) }}}}")),
            "the area must forward the planner's {set} row set unchanged"
        );
    }
    let execution = workflow("_package-ci.yml");
    for set in ["test", "check", "lint", "wsl"] {
        assert!(
            execution.contains(&format!("include: ${{{{ fromJSON(inputs.{set}-rows) }}}}")),
            "the execution workflow must expand the {set} row set as an include matrix, \
             so each row's values become both the job's context and its label (R1)"
        );
    }
    // Every value a job needs beyond dispatch comes from the plan, through the
    // one reader — not from a second input surface.
    assert_eq!(
        3,
        execution.matches("python3 scripts/ci/cell_contract.py").count(),
        "each row-expanding job with steps resolves its contract from the plan; \
         the WSL2 delegation has none and resolves its row inside `_wsl-ci.yml`"
    );
    assert!(
        workflow("_wsl-ci.yml").contains("python3 scripts/ci/cell_contract.py"),
        "the guest resolves its own row against the same plan"
    );
}

/// The fan-out has no stage in front of it, and nothing named `canary` remains.
#[test]
fn the_fan_out_has_no_stage_in_front_of_it() {
    let ci = workflow("ci.yml");
    assert!(
        !ci.contains("\n  canary:"),
        "ci.yml must not define a canary stage"
    );
    assert!(
        !ci.contains("canary_matrix") && !ci.contains("has_canaries"),
        "the scope job must not emit a canary matrix or selection flag"
    );
    assert!(
        ci.contains("needs: [scope, preflight]"),
        "the package fan-out must depend on scope and preflight only"
    );
}

/// R9: CI runs the canonical per-package recipes. L1, L2, browser, and lint
/// invoke `_test`, `_test_l2`, `_test_browser`, and `_lint`.
#[test]
fn the_reusable_workflow_invokes_the_canonical_recipes() {
    let shared = workflow("_package-ci.yml");
    // One test job over three tiers, so the recipe is selected by the cell
    // contract rather than by three near-identical jobs. The mapping lives in
    // `cell_contract.py`, which is where this contract reads it from — a
    // second copy here would be the drift this feature exists to remove.
    assert!(
        shared.contains(r#"just "$RECIPE" "${{ matrix.package }}""#),
        "the test job invokes the canonical recipe the cell contract named"
    );
    let reader = read("scripts/ci/cell_contract.py");
    for (gate, recipe) in [("L1", "_test"), ("L2", "_test_l2"), ("browser", "_test_browser")] {
        assert!(
            reader.contains(&format!(r#""{gate}": "{recipe}""#)),
            "the cell reader must map the {gate} gate to {recipe}"
        );
    }
    // The guest runs exactly one gate, so it names its recipe directly.
    assert!(
        workflow("_wsl-ci.yml").contains(r#"just _test "${{ steps.cell.outputs.package }}""#),
        "the WSL2 guest invokes _test"
    );
    assert!(
        shared.contains(r#"just _lint "${{ matrix.package }}""#),
        "lint invokes _lint"
    );
    // Compile-check is `cargo check` over the planner's `check_args` (R9,
    // AC3): there is no per-package canonical check recipe, and the target
    // selection belongs to the plan, not the workflow.
    assert!(
        shared.contains("run: cargo check ${{ steps.cell.outputs.check_args }}"),
        "the check job runs cargo check over the plan's package selector"
    );
}

/// Open Question 1, ruled Option B (2026-09-12): a changed package's unchanged
/// direct reverse dependencies are compiled as a second step of its own check
/// cell, on `ubuntu-latest` only, with the planner's explicit arguments. The
/// consumer gets no job of its own; the planner's environment constant and the
/// step's condition must spell the same label, or the planner would give a
/// package a cell whose compile step never runs.
#[test]
fn unchanged_dependents_are_compiled_inside_the_changed_packages_linux_check() {
    // The seam travels on the PLAN, so the reader is what must name it — a
    // workflow input would be a second place to keep it aligned.
    let reader = read("scripts/ci/cell_contract.py");
    for field in ["dependents_check_args", "dependents", "dependents_native"] {
        assert!(
            reader.contains(&format!(r#""{field}""#)),
            "the cell reader must publish `{field}` from the plan's dependent seam"
        );
    }

    let check = job_block("_package-ci.yml", "  check:");
    let steps = steps(&check);
    let native = step_named(&steps, "Install native prerequisites").expect("check needs native setup");
    assert!(step_env(native).iter().any(|(key, value)|
        key == "DEPENDENTS_NATIVE" && value == "${{ steps.cell.outputs.dependents_native }}"
    ));
    for job in ["test", "lint"] {
        assert!(
            !job_block("_package-ci.yml", &format!("  {job}:")).contains("dependents_native"),
            "dependent provisioning belongs only to the owning check"
        );
    }
    let step = step_with_id(&steps, "dependents")
        .expect("the check job must carry the `dependents` compile step");
    assert_eq!(step_name(step), "Compile unchanged dependents");
    let executable = executable_lines(step);
    assert!(
        executable.contains("run: cargo check ${{ steps.cell.outputs.dependents_check_args }}"),
        "the dependents step runs cargo check over the planner's explicit arguments"
    );
    assert!(
        !executable.contains("--all-targets"),
        "the dependents' target selection belongs to the plan, never a blanket flag"
    );
    let condition = executable
        .lines()
        .find(|line| line.trim_start().starts_with("if:"))
        .expect("the dependents step must be conditional");
    assert!(
        condition.contains("steps.cell.outputs.dependents_check_args != ''"),
        "the step must skip when the planner attributed no dependent: {condition}"
    );
    // The ubuntu-only rule is spelled twice — once by the planner, once here —
    // and both spellings must be the same literal.
    let planner = planner_tables();
    let constant = planner
        .lines()
        .find_map(|line| line.strip_prefix("pub const DEPENDENTS_ENVIRONMENT: &str = "))
        .expect("the planner must define DEPENDENTS_ENVIRONMENT")
        .trim()
        .trim_end_matches(';')
        .trim_matches('"');
    assert_eq!(constant, "ubuntu-latest");
    assert!(
        condition.contains(&format!("matrix.environment == '{constant}'")),
        "the step condition must name the planner's dependents environment: {condition}"
    );

    // The status fold names what was compiled and which half broke.
    let status = step_named(&steps, "Record producer status").expect("checked elsewhere");
    let env = step_env(status);
    assert!(
        env.iter()
            .any(|(key, value)| key == "DEPENDENTS" && value == "${{ steps.cell.outputs.dependents }}"),
        "the status step must carry the dependent names into the artifact"
    );
    let script = step_script(status);
    assert!(
        script.contains("dependents: $dependents") && script.contains("detail: $detail"),
        "the status artifact must record `dependents` and a `detail` naming the failed half"
    );
}

/// AC3: the check command's target selection is the planner's explicit
/// `--examples`/`--benches`, so the workflow may add no blanket flag of its
/// own — and those selectors must never reach the archive the WSL2 guest runs,
/// whose target kinds are the L1 build's and nothing more.
#[test]
fn the_check_command_adds_no_blanket_target_flag() {
    let source = workflow("_package-ci.yml");
    let offenders: Vec<String> = jobs(&source)
        .iter()
        .flat_map(|job| job.lines())
        .filter(|line| !line.trim_start().starts_with('#') && line.contains("--all-targets"))
        .map(|line| line.trim().to_owned())
        .collect();
    assert!(
        offenders.is_empty(),
        "_package-ci.yml runs a blanket target flag outside comments: {offenders:?}"
    );

    // The guest is a pure consumer now: it is handed the plan's build records
    // and downloads one, so there is no archive-args input it could misuse and
    // no place a check selector could enter.
    let wsl_delegation = job_block("_package-ci.yml", "  wsl2:");
    assert!(
        wsl_delegation.contains("row: ${{ toJSON(matrix) }}"),
        "the WSL2 cell must be handed its dispatch row and resolve the rest, \
         including its build record, from the plan"
    );
    // Comments explain what was removed; only executable YAML can violate it.
    let delegation_yaml = executable_lines(&wsl_delegation);
    let wsl_yaml = executable_lines(&workflow("_wsl-ci.yml"));
    for forbidden in ["check_args", "archive-args"] {
        assert!(
            !delegation_yaml.contains(forbidden),
            "`{forbidden}` must not reach the guest: its target kinds are the L1 build's"
        );
        assert!(
            !wsl_yaml.contains(forbidden),
            "_wsl-ci.yml consumes a build record; `{forbidden}` is not an input it declares"
        );
    }
}

#[test]
fn scope_job_emits_an_actionable_summary() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("$GITHUB_STEP_SUMMARY") && ci.contains("## CI scope"),
        "the scope job must write an actionable scope summary to the step summary (D15)"
    );
    assert!(
        ci.contains("expanded job estimate"),
        "the scope summary must record the expanded job count (Phase 3)"
    );
    assert!(
        ci.contains("ci-scope"),
        "the scope job must upload its resolved policy for the rollup"
    );
}

#[test]
fn package_ci_treats_rust_warnings_as_failures_and_runs_lint() {
    let shared = workflow("_package-ci.yml");
    assert!(
        !shared.contains("\n  RUSTFLAGS:"),
        "RUSTFLAGS must not be set at workflow level — it would deny warnings in the test jobs too"
    );
    assert_eq!(
        shared.matches(r#"RUSTFLAGS: "-D warnings""#).count(),
        1,
        "lint is the only gate that may reject Rust warnings"
    );
    for job in jobs(&shared) {
        let denies_warnings = job.contains(r#"RUSTFLAGS: "-D warnings""#);
        let is_warning_gate = job.starts_with("  lint:");
        assert_eq!(
            denies_warnings,
            is_warning_gate,
            "only the lint gate may deny warnings; offending job: {}",
            job.lines().next().unwrap_or_default()
        );
    }
    assert!(
        shared.contains(r#"just _lint "${{ matrix.package }}""#),
        "package CI must lint through the canonical _lint recipe"
    );
    let devops = read("just/devops.just");
    assert!(
        devops.contains("cargo clippy") && devops.contains("-- -D warnings"),
        "`_lint` must pass -D warnings to clippy directly so lint denies warnings off CI too"
    );

    let check = job_block("_package-ci.yml", "  check:");
    assert!(
        !check.contains("RUSTFLAGS"),
        "the compile check must not promote warnings to errors — a warning is not \
         a build failure, and cross-platform dead code is normal"
    );
}

// --- package policy source of truth (manifests + environments.json) ---------

#[test]
fn package_metadata_carries_the_native_and_tier_policy() {
    // Playa's Linux ALSA/PulseAudio headers are a property of the package,
    // declared in its own manifest and installed before build/test (D9/R5).
    let playa = fs::read_to_string(repo_root().join("playa/lib/Cargo.toml")).unwrap();
    assert!(
        playa.contains("libasound2-dev") && playa.contains("libpulse-dev"),
        "playa must declare its Linux native audio prerequisites in its manifest"
    );

    // Tier ownership is package-scoped: sniff-detection-cli owns the area's L2 tier.
    let sniff_cli = fs::read_to_string(repo_root().join("sniff/cli/Cargo.toml")).unwrap();
    assert!(
        sniff_cli.contains("\"L2\"") && sniff_cli.contains("tmux"),
        "sniff-detection-cli must declare the L2 tier and its tmux backend"
    );

    // Feature contracts are declared per package and forwarded consistently
    // (R-feature-set-drift): biscuit-hash runs with every feature.
    let biscuit_hash = fs::read_to_string(repo_root().join("biscuit-hash/lib/Cargo.toml")).unwrap();
    assert!(
        biscuit_hash.contains("all-features = true"),
        "biscuit-hash must declare its all-features L1 contract"
    );
}

#[test]
fn the_environment_capability_table_covers_every_environment() {
    let environments = read(".github/ci/environments.json");
    for name in ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"] {
        assert!(
            environments.contains(&format!("\"name\": \"{name}\"")),
            "environments.json must declare the {name} environment"
        );
    }
    // The two governed unavailabilities the eight per-area policy_gaps records
    // used to restate, now declared once.
    assert!(
        environments.contains("\"tmux\": {") && environments.contains("\"available\": false"),
        "an unhostable L2 capability must carry governed unavailability metadata"
    );
    assert!(
        environments.contains("\"archive_only\": true"),
        "the wsl2-ubuntu environment must be recorded as archive-only"
    );
}

#[test]
fn l2_provisions_and_verifies_only_the_ci_capable_backend() {
    let shared = workflow("_package-ci.yml");
    // tmux/PTY is the only backend a headless runner can host; it is installed
    // AND its runtime reachability is verified (D8).
    assert!(
        shared.contains("apt-get install -y tmux") && shared.contains("tmux -V"),
        "the L2 job must provision AND verify the tmux backend"
    );
    // No global L2 hard-require: WezTerm/Kitty/Apple-backed tests must skip
    // cleanly here, not panic on a runner that cannot host their GUI.
    assert!(
        !shared.contains("BISCUIT_TEST_LEVEL_REQUIRED:"),
        "the L2 job must not SET a global L2 hard-require (would panic GUI-only tests)"
    );
    // Execution proof, not mere availability: the leg requires exactly the
    // backends the PLAN attached to the cell (the hostable subset of the
    // package's declaration), so an installed-but-never-exercised backend
    // fails `_test_l2`'s backend-proof bracket instead of rendering a green
    // cell with zero executed L2 tests.
    assert!(
        shared.contains("BISCUIT_TEST_REQUIRED_BACKENDS"),
        "the L2 job must require the provisioned backends through BISCUIT_TEST_REQUIRED_BACKENDS"
    );
    // The list is the cell's verbatim. Narrowing it here by name is what made
    // the expected manifest and the completion validator disagree: the job
    // recorded `["tmux"]` while the validator demanded the package's whole
    // declaration (review-1 of 2026-09-19-direct-cell-execution).
    assert!(
        !shared.contains(r#"select(. == "tmux")"#),
        "the L2 job must not hardcode which declared backend it requires; the plan decides"
    );
    assert!(
        shared.contains("REQUIRED_BACKENDS: ${{ steps.cell.outputs.backends }}"),
        "the required backends come from the cell contract's `backends` output"
    );
    // Focus safety: CI must never run L3 or take foreground focus.
    assert!(
        !shared.contains("BISCUIT_L3_TAKE_FOCUS") && !shared.contains("test-l3"),
        "CI must not run L3 or enable focus-taking"
    );
}

#[test]
fn packages_declaring_native_deps_are_provisioned_from_the_closure() {
    // One installer, shared by developer hosts and CI: the root justfile recipe
    // reads package manifests via `cargo metadata`. A second CI-only
    // implementation would drift from `just init`, so the retired composite
    // must not come back.
    assert!(
        !repo_root().join(".github/actions/install-native").exists(),
        "the install-native composite must stay retired; `just _ensure-native-libs` is the one installer"
    );
    let justfile = fs::read_to_string(repo_root().join("justfile"))
        .expect("read the root justfile")
        .replace("\r\n", "\n");
    assert!(
        justfile.contains("_ensure-native-libs"),
        "the native-libs recipe must exist"
    );
    assert!(
        justfile.contains("cargo metadata") && justfile.contains("metadata.ci.native"),
        "the recipe must read native declarations from package manifests"
    );
    assert!(
        justfile.contains("init: ") && justfile.contains("_ensure-native-libs"),
        "`just init` must depend on the same recipe CI runs"
    );

    // The reusable workflow passes the scope-computed closure union and the
    // recipe never runs its whole-workspace form inside a per-package job.
    let shared = workflow("_package-ci.yml");
    assert!(
        shared.contains("steps.cell.outputs.native_packages")
            && shared.contains("just _ensure-native-libs"),
        "the reusable workflow must provision the plan-derived native closure"
    );
}

#[test]
fn native_prerequisites_are_installed_before_anything_is_built() {
    const BUILD_COMMANDS: [&str; 4] = [
        "cargo check ",
        "cargo llvm-cov",
        r#"just "$RECIPE""#,
        "just _lint",
    ];
    const PROVISION: &str = "just _ensure-native-libs";

    let mut provisioning_jobs = 0;
    for name in ["_package-ci.yml", "ci.yml"] {
        let source = workflow(name);
        for job in jobs(&source) {
            let Some(provisioned_at) = job.find(PROVISION) else {
                for command in BUILD_COMMANDS {
                    assert!(
                        !job.contains(command),
                        "{name}: a job running `{command}` must first install native prerequisites"
                    );
                }
                continue;
            };
            provisioning_jobs += 1;
            for command in BUILD_COMMANDS {
                if let Some(built_at) = job.find(command) {
                    assert!(
                        provisioned_at < built_at,
                        "{name}: `{command}` must run after native prerequisites are installed"
                    );
                }
            }
        }
    }
    // check, test, and lint in the reusable execution workflow — three row
    // sets, three jobs, the test one covering all three tiers — plus
    // `ci.yml`'s build owner, the one job that compiles what every archive
    // consumer then runs and therefore the one whose missing prerequisite
    // would break every consumer at once.
    // (Coverage left CI entirely — decided 2026-08-12; `just coverage` is the
    // local tool.)
    assert_eq!(
        provisioning_jobs, 4,
        "every building CI job must provision native prerequisites"
    );
}

/// Schematic's fresh-output guard compiles generated client crates with a child
/// Cargo, which archive consumers do not have, so the build owner runs it
/// before producing the archive. Consumers leave the guard out only because its
/// tests are `slow_` and schematic-gen keeps the default L1 contract: declaring
/// `l1-include-slow` would put them into every consumer's executed and expected
/// listings, where they cannot run.
#[test]
fn the_build_owner_runs_the_schematic_fresh_output_guard_before_archiving() {
    let build = job_block("ci.yml", "  build:");
    let guard = build
        .find("just -f schematic/justfile test-fresh-output")
        .expect("the build owner must run the schematic fresh-output guard");
    let produce = build
        .find("scripts/ci/artifacts/produce.cjs")
        .expect("the build owner produces the archives");
    assert!(guard < produce, "the guard must run before the archive is produced");
    assert!(
        build.contains("name: fresh-output-schematic-gen-"),
        "the guard's JUnit report must be kept as an artifact"
    );

    let justfile = read("schematic/justfile");
    let recipe = justfile
        .lines()
        .skip_while(|line| !line.starts_with("test-fresh-output "))
        .nth(1)
        .expect("schematic/justfile defines test-fresh-output");
    assert!(
        recipe.contains("cargo nextest run -p schematic-gen --test l1")
            && recipe.contains(r"-E 'test(/(^|::)slow_/)'"),
        "test-fresh-output must select exactly schematic-gen's slow_ L1 tests: {recipe}"
    );
    assert!(
        recipe.contains("--no-tests=fail"),
        "an empty guard selection must fail rather than pass: {recipe}"
    );
    let manifest = read("schematic/gen/Cargo.toml");
    assert!(
        !manifest.contains("l1-include-slow"),
        "schematic-gen must not put its Cargo-invoking slow_ tests on archive consumers"
    );
}

/// The guard is selected by the owner's `fresh_output_guard` flag, which the
/// planner derives from the selection before reuse. The reuse-pruned
/// `.builds[]` drops the schematic-gen record once its tests are reused, so a
/// guard keyed on it would silently stop running.
#[test]
fn the_fresh_output_guard_keys_off_the_owner_flag_not_the_pruned_builds() {
    let build = job_block("ci.yml", "  build:");
    let all = steps(&build);
    let slice = step_with_id(&all, "slice").expect("the owner resolves its scope row");
    let resolve = step_script(slice);
    assert!(
        resolve.contains("ci-artifacts/ci-scope/scope.json")
            && resolve.contains(r#"echo "has_builds=$(jq -r '.builds | length > 0' <<<"$owner")""#)
            && resolve.contains("then .fresh_output_guard else"),
        "the owner's flags come from its own scope.json row: {resolve}"
    );
    let guard = step_with_id(&all, "fresh_output").expect("the owner runs the guard step");
    assert!(
        guard.contains("FRESH_OUTPUT_GUARD: ${{ steps.slice.outputs.fresh_output_guard }}")
            && !guard.contains(".builds[]")
            && !guard.contains("resolved-plan.json"),
        "the guard must read the owner's flag, never the pruned plan builds: {guard}"
    );
    assert!(
        !guard.contains("        if:") && !guard.contains("continue-on-error"),
        "the guard runs on every owner and a failure fails the job: {guard}"
    );
    let script = step_script(guard);
    let fetch = script
        .find("cargo fetch --manifest-path schematic/schema/Cargo.toml")
        .expect("the guard prepares its offline build");
    let run = script
        .find("just -f schematic/justfile test-fresh-output")
        .expect("the guard runs the canonical recipe");
    assert!(fetch < run, "the offline preparation precedes the guard: {script}");
    assert_eq!(1, build.matches("just -f schematic/justfile test-fresh-output").count());

    let report = step_named(&all, "Keep the fresh-output guard report")
        .expect("the guard's report is kept");
    assert!(
        report.contains("if: ${{ always() && steps.fresh_output.outputs.ran == 'true' }}")
            && report.contains("name: fresh-output-schematic-gen-${{ matrix.build }}")
            && report.contains("if-no-files-found: error")
            && !report.contains("has_builds"),
        "a guard that ran keeps its report, guard-only owner or not, even when it failed: {report}"
    );

    let scope = job_block("ci.yml", "  scope:");
    assert!(
        scope.contains(r#"echo "has_build_owners=$(jq -r '.build_owners | length > 0' <<<"$scope_json")""#)
            && scope.contains("has_build_owners: ${{ steps.scope.outputs.has_build_owners }}")
            && !scope.contains("has_builds"),
        "the owner job is scheduled by its owner rows, which include guard-only owners"
    );
}

/// A guard-only owner sets up what the guard needs and nothing an archive
/// needs: archive transport, the producer tool, production, and publication
/// are gated on the owner holding records.
#[test]
fn archive_steps_are_gated_on_the_owner_holding_records() {
    let build = job_block("ci.yml", "  build:");
    let all = steps(&build);
    let gated = |step: &String| step.contains("steps.slice.outputs.has_builds == 'true'");
    let find = |needle: &str| {
        all.iter()
            .find(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("the build owner must have a step containing `{needle}`"))
    };
    for needle in [
        "uses: actions/setup-node@",
        "npm ci --prefix scripts/ci/artifacts",
        "--bin ci-build",
        "produceOwner(owner.hostedOptions())",
        "finalizeOwner(hostedOptions())",
        "--label before-publication",
        "--label after-publication",
    ] {
        let step = find(needle);
        assert!(gated(step), "`{needle}` is archive-only work: {step}");
    }
    for needle in [
        "uses: actions/checkout@",
        "name: ${{ needs.scope.outputs.scope_artifact }}",
        "name: ${{ needs.scope.outputs.plan_artifact }}",
        "uses: extractions/setup-just@",
        "just _ensure-native-libs",
        "run: rustup show",
        "uses: taiki-e/install-action@nextest",
        "just -f schematic/justfile test-fresh-output",
        "name: fresh-output-schematic-gen-",
        "name: build-diagnostics-",
    ] {
        let step = find(needle);
        assert!(!gated(step), "a guard-only owner still needs `{needle}`: {step}");
    }
    // The cache is restored for the guard and saved only by an owner whose
    // tree holds the producer tool and its records' compiles.
    let cache = find("uses: Swatinem/rust-cache@v2");
    assert!(
        !cache.contains("        if:")
            && cache.contains("save-if: ${{ steps.slice.outputs.has_builds == 'true' }}"),
        "{cache}"
    );
}

/// The executable text of one `case` branch of the gate step's script, with
/// `#` comments removed.
///
/// Stripping is the whole point: each branch's comment *explains* the flag it
/// sets, so a substring search over the raw branch is satisfied by the prose
/// alone and still passes when the assignment itself is deleted. Both tier
/// contracts below were vacuous that way until 2026-09-21.
fn tier_branch_code(tier: &str) -> String {
    let test_job = job_block("_package-ci.yml", "  test:");
    let test_steps = steps(&test_job);
    let gate = step_with_id(&test_steps, "gate").expect("the test job carries the gate command");
    step_script(gate)
        .split(&format!("{tier})"))
        .nth(1)
        .unwrap_or_else(|| panic!("the gate command branches on the {tier} tier"))
        .split(";;")
        .next()
        .unwrap_or_default()
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_l1_suite_runs_no_fail_fast() {
    let shared = workflow("_package-ci.yml");
    // The tiers share one job, so the flag is set per tier branch.
    assert!(
        tier_branch_code("L1").contains("tier_args=(--no-fail-fast)"),
        "L1 suites must run --no-fail-fast so one failure cannot hide the suite's evidence (D7)"
    );
    assert!(
        workflow("_wsl-ci.yml").contains("--no-fail-fast"),
        "the guest runs the same L1 contract"
    );
    assert!(
        shared.contains("actions/upload-artifact")
            && shared.contains("name: ${{ steps.cell.outputs.junit_artifact }}"),
        "each test cell must publish its own per-package JUnit artifact (D7)"
    );
}

/// R1's environment policy is per *environment*, not per tier: a truncated L2
/// report costs the same full round-trip as a truncated L1 one, on the tier
/// whose backends an author's host is least likely to have. The L2 branch
/// carried no flag until 2026-09-21 — an omission preserved across the
/// row-driven refactor, never a decision.
#[test]
fn the_l2_suite_runs_no_fail_fast() {
    assert!(
        tier_branch_code("L2").contains("tier_args=(--no-fail-fast)"),
        "L2 suites must run --no-fail-fast so one failure cannot hide the rest \
         of the tier's evidence (R1: in CI, run to completion)"
    );
}

// --- D12: specialized runtime contracts are reusable and orchestrated ---------

/// Each surviving specialized runtime workflow the primary orchestrator calls,
/// paired with its unique runtime evidence and scope selector.
///
/// Empty as of `fixes/2026-09-13-cicd-redundancies`: the last entry,
/// `biscuit-tui-windows-captured-stdout.yml`, retired when its test became
/// ordinary `windows-latest` L1 evidence inside `biscuit-tui-cli`'s own cell.
/// The shape contract below still applies to any entry that returns, which is
/// why the inventory survives as a declaration rather than being deleted.
const ORCHESTRATED: [(&str, &str, &str); 0] = [];

#[test]
fn retired_specialized_workflows_and_jobs_are_absent() {
    let mut live = Vec::new();
    for name in [
        "messenger-desktop-tests.yml",
        "rendezvous-tests.yml",
        "playa-windows.yml",
        "biscuit-tui-windows-captured-stdout.yml",
    ] {
        if repo_root().join(".github/workflows").join(name).exists() {
            live.push(format!("workflow file {name}"));
        }
    }

    let ci = workflow("ci.yml");
    for header in [
        "  messenger-desktop:",
        "  rendezvous:",
        "  playa-windows:",
        "  claudine-generator-signals:",
        "  darkmatter-no-color:",
        "  biscuit-tui-captured-stdout:",
        "  ci-tooling:",
        "  summary:",
    ] {
        if jobs(&ci).iter().any(|job| job.starts_with(header)) {
            live.push(format!("ci.yml job {}", header.trim_end_matches(':').trim()));
        }
    }

    assert!(
        live.is_empty(),
        "retired specialized graph entries remain: {}",
        live.join(", ")
    );
}

#[test]
fn active_ci_authority_matches_the_retirement_contract() {
    let active_docs = [
        ".github/ci/README.md",
        "docs/topics/ci-cd.md",
        "docs/testing-strategy.md",
        "claudine/docs/rendezvous/local-ipc.md",
        "claudine/features/2026-07-12-rendezvous-dashboard/windows-support-followup.md",
        ".claude/skills/claudine/architecture.md",
    ];
    let corpus = active_docs
        .iter()
        .map(|path| read(path))
        .collect::<Vec<_>>()
        .join("\n");

    for retired in [
        "messenger-desktop-tests.yml",
        "rendezvous-tests.yml",
        "playa-windows.yml",
        "biscuit-tui-windows-captured-stdout.yml",
    ] {
        assert!(
            !corpus.contains(retired),
            "active CI authority must not assign coverage to retired {retired}"
        );
    }
    assert!(
        corpus.contains("`messenger-desktop-stubs`")
            && corpus.contains("MESSENGER_STUB_BIN_DIR")
            && corpus.contains("toolchain-free")
            && corpus.contains("package-keyed")
            && corpus.contains("wsl2-ubuntu"),
        "active CI authority must document the closed runner tool, explicit fixture path, toolchain-free WSL2 sidecar, and package-keyed result identity"
    );

    let ci_topic = read("docs/topics/ci-cd.md");
    assert!(
        !ci_topic.contains("claudine-windows-ctrl-c.yml"),
        "the active specialized inventory must contain only executable survivors"
    );
}

/// The messenger desktop stubs are the reference case for every compile-time
/// tool a test needs: six non-test binaries no consumer can build for itself.
///
/// The producer supplies them as a verified build sidecar, on every
/// environment. Task 6.5 deleted the legacy `cargo build` prebuild that served
/// an environment still compiling in place; a consumer must not be able to
/// reach one, and this is the reference case for saying so.
#[test]
fn messenger_stub_runner_tool_reaches_native_and_wsl2_execution() {
    let native_test = job_block("_package-ci.yml", "  test:");
    let wsl_test = job_block("_wsl-ci.yml", "  wsl:");
    let wsl_delegation = job_block("_package-ci.yml", "  wsl2:");
    let mut missing = Vec::new();

    if native_test.contains("name: Build messenger desktop stubs")
        || native_test.contains("-p messenger")
    {
        missing.push("the retired native prebuild still present");
    }
    if !native_test.contains("name: Provision the verified build sidecars")
        || !native_test.contains("stub_dunstify")
        || !native_test.contains("MESSENGER_STUB_BIN_DIR")
        || !native_test.contains("GITHUB_ENV")
    {
        missing.push("archive consumers taking the stubs from the verified sidecar directory");
    }
    if executable_lines(&native_test).contains("cargo build") {
        missing.push("a test job free of every nested fixture build");
    }
    if !wsl_test.contains("-sidecars'")
        || !wsl_test.contains("chown -R biscuit:biscuit")
        || !wsl_test.contains("MESSENGER_STUB_BIN_DIR")
    {
        missing.push("WSL2 sidecar delivery to the unprivileged guest");
    }
    if !wsl_delegation.contains("row: ${{ toJSON(matrix) }}")
        || !wsl_test.contains("scripts/ci/cell_contract.py")
    {
        // The guest resolves the package's runner tools from the plan, like
        // every other value; forwarding them as a second input would be a
        // second place to keep aligned.
        missing.push("_package-ci.yml row delegation to _wsl-ci.yml");
    }
    if !wsl_test.contains("command -v cargo") || !wsl_test.contains("command -v rustc") {
        missing.push("guest Cargo and rustc absence proof before L1");
    }

    assert!(
        missing.is_empty(),
        "messenger runner tooling is not end-to-end: {}",
        missing.join(", ")
    );
}

#[test]
fn retired_packages_reach_verdict_through_package_evidence() {
    let mut missing = Vec::new();
    for manifest in [
        "messenger/lib/Cargo.toml",
        "messenger/cli/Cargo.toml",
        "claudine/rendezvous/core/Cargo.toml",
        "claudine/rendezvous/client/Cargo.toml",
        "claudine/rendezvous/daemon/Cargo.toml",
    ] {
        if read(manifest).contains("gates = false") {
            missing.push(format!("{manifest} is not gating"));
        }
    }

    // Package-keyed evidence, on both the native and the WSL2 legs. The names
    // themselves are derived by `cell_contract.py` from the cell key, which is
    // where the package-keying now lives.
    let reader = read("scripts/ci/cell_contract.py");
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        let source = workflow(file);
        if !source.contains("name: ${{ steps.cell.outputs.junit_artifact }}")
            || !source.contains("name: ${{ steps.cell.outputs.status_artifact }}")
        {
            missing.push(format!("{file} package-keyed L1 evidence"));
        }
    }
    if !reader.contains(r#"f"junit-{row['package']}-{gate}-{row['environment']}""#)
        || !reader.contains(r#"f"status-{row['package']}-{gate}-{row['environment']}""#)
    {
        missing.push("package-keyed native/WSL2 L1 evidence".to_owned());
    }

    let gate = job_block("ci.yml", "  ci-gate:");
    for retired_job in ["rendezvous", "messenger-desktop"] {
        if gate.contains(&format!("      - {retired_job}\n")) {
            missing.push(format!("ci-gate still depends on {retired_job}"));
        }
    }
    let rollup = job_block("_area-ci.yml", "  coverage-audit:");
    if !rollup.contains("uses: actions/download-artifact@")
        || !rollup.contains("ci-rollup rollup")
        || !rollup.contains("ci-rollup verdict")
    {
        missing.push("artifact-driven area coverage-audit consumption".to_owned());
    }

    assert!(
        missing.is_empty(),
        "retired package failures are not exclusively package-keyed evidence: {}",
        missing.join(", ")
    );
}

#[test]
fn specialized_contracts_are_reusable_and_orchestrated_by_primary_ci() {
    let ci = workflow("ci.yml");
    for (name, evidence, selector) in ORCHESTRATED {
        let source = workflow(name);
        assert!(
            source.contains("workflow_call") && source.contains("workflow_dispatch"),
            "{name} must be reusable and still manually dispatchable (D12)"
        );
        assert!(
            !source.contains("\n  push:\n") && !source.contains("\n  pull_request:\n"),
            "{name} must not self-trigger once ci.yml orchestrates it — one CI run per commit"
        );
        assert!(
            !source.contains("\nconcurrency:\n"),
            "{name} must not carry its own concurrency group; ci.yml owns cancellation"
        );
        assert!(
            !source.contains("dtolnay/rust-toolchain"),
            "{name} must honor the pinned rust-toolchain.toml, not a floating @stable override"
        );
        assert!(
            source.contains("rustup show"),
            "{name} must materialize the pinned toolchain"
        );
        assert!(
            source.contains(evidence),
            "{name} must preserve its unique runtime evidence ({evidence})"
        );
        assert!(
            ci.contains(&format!("uses: ./.github/workflows/{name}")),
            "ci.yml must orchestrate {name} (D12)"
        );
        assert!(
            ci.contains(selector),
            "ci.yml must select {name} from the scope-derived flags"
        );
    }
}

#[test]
fn release_artifact_builds_stay_out_of_per_commit_validation() {
    let integrations = workflow("build-integrations.yml");
    assert!(
        integrations.contains("release:") && integrations.contains("types: [published]"),
        "build-integrations must stay release-triggered"
    );
    assert!(
        !workflow("ci.yml").contains("build-integrations.yml"),
        "ci.yml must not call the release artifact build on every commit"
    );
}

#[test]
fn ci_summarizes_the_first_actionable_failure_class() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("## Jobs outside the rollup") && ci.contains("First actionable failure class"),
        "ci.yml must write a failure-class summary for the un-rolled-up jobs (D15)"
    );
    // The stages `ci-reporting` can see. It waits on `ci-gate` rather than on
    // `preflight`, so a preflight failure is reported by the gate it blocks
    // and the summary must say so instead of naming a job it cannot read.
    for stage in [
        "bootstrap (admission)",
        "bootstrap (scope calculation)",
    ] {
        assert!(
            ci.contains(stage),
            "the failure-class summary must be able to report `{stage}`"
        );
    }
    assert!(
        ci.contains("it folds every blocking job's result, including \\`preflight\\`"),
        "the summary must point a reader at the gate that folds the stages it \
         cannot see itself"
    );
    for (name, _, _) in ORCHESTRATED {
        let job = name.trim_end_matches(".yml");
        assert!(
            ci.contains(&format!("uses: ./.github/workflows/{name}")),
            "{job} must be part of the orchestrated graph the summary classifies"
        );
    }
}

// --- D5: controlled required toolchain + latest-stable advisory ---------------

#[test]
fn required_ci_pins_an_exact_rust_toolchain() {
    let toolchain = read("rust-toolchain.toml");
    assert!(
        !toolchain.contains(r#"channel = "stable""#),
        "rust-toolchain.toml must not float on `stable` (fmt/clippy drift hazard)"
    );
    assert!(
        toolchain.contains(r#"channel = "1."#),
        "rust-toolchain.toml must pin an exact 1.x version"
    );
    assert!(
        toolchain.contains("clippy") && toolchain.contains("rustfmt"),
        "the pinned toolchain must ship clippy (lint) and rustfmt (read-only fmt check)"
    );
}

#[test]
fn required_ci_honors_the_toolchain_file_without_stable_override() {
    for name in ["ci.yml", "_area-ci.yml", "_package-ci.yml"] {
        let source = workflow(name);
        assert!(
            !source.contains("dtolnay/rust-toolchain@stable"),
            "{name} must honor rust-toolchain.toml, not override it with floating @stable"
        );
        assert!(
            source.contains("rustup show"),
            "{name} must materialize the pinned toolchain from rust-toolchain.toml"
        );
    }
}

#[test]
fn latest_stable_advisory_is_separate_and_non_required() {
    let advisory = workflow("rust-latest-stable.yml");
    assert!(
        advisory.contains("schedule:") && advisory.contains("workflow_dispatch"),
        "latest-stable must be a scheduled/manual advisory, not part of required CI"
    );
    assert!(
        advisory.contains("RUSTUP_TOOLCHAIN: stable"),
        "advisory must override the pin with floating latest stable"
    );
    assert!(
        advisory.contains("cargo fmt --all --check"),
        "advisory must run a read-only formatting check, never write-mode"
    );
}

// --- D13/OQ2/OQ3: release follows CI and stays hermetic -----------------------

#[test]
fn release_automation_follows_successful_ci() {
    // The release job runs only after a CI run's evidence is ingested, from the
    // protected `workflow_run` workflow, never on a bare push.
    let ingest = workflow("evidence-ingest.yml");
    assert!(
        ingest.contains("workflow_run:") && ingest.contains(r#"workflows: ["Continuous integration"]"#),
        "release publication must follow the ci workflow through evidence ingestion, not race it"
    );
    let release = named_job("evidence-ingest.yml", "release");
    for required in [
        "needs: [authority, ingest, inbox, certify]",
        "uses: ./.github/workflows/release-publication.yml",
        "github.event_name == 'workflow_run' && needs.certify.outputs.scoped_request == 'true'",
        "needs.authority.outputs.authority == 'r2'",
    ] {
        assert!(release.contains(required), "the post-merge release must require `{required}`:\n{release}");
    }
    for file in ["release-plz.yml", "release-publication.yml"] {
        let source = workflow(file);
        assert!(
            !source.contains("\n  push:\n") && !source.contains("\n  pull_request:\n"),
            "{file} must not run on a bare push or a pull request event"
        );
    }
}

/// `workflow_run` names the triggering workflow by its title. Renaming `ci.yml`
/// without moving the ingestion trigger silently stops every ingestion,
/// certification, and release.
#[test]
fn evidence_ingestion_triggers_on_the_ci_workflow_title() {
    let title = workflow_title(&workflow("ci.yml"));
    assert!(
        workflow("evidence-ingest.yml").contains(&format!(r#"workflows: ["{title}"]"#)),
        "evidence-ingest.yml must trigger on the workflow titled {title:?}"
    );
    assert!(
        !read("scripts/ci/release_path.py").contains("CI_WORKFLOW_TITLE"),
        "release_path.py selects no workflow run any more"
    );
}

/// release-plz resolves the branch it is releasing through
/// `git rev-parse --abbrev-ref --symbolic-full-name @{upstream}`. A checkout
/// pinned to a bare SHA detaches HEAD, that expression answers `fatal: HEAD
/// does not point to a branch`, and the calculation dies before computing a
/// single version — which is how every release run between 2026-08-31 and
/// 2026-09-13 failed. The release job checks out the default branch and
/// releases its tip; every package is then released from its own clone
/// detached at the authorized head.
#[test]
fn the_release_calculation_runs_on_a_branch_not_a_detached_head() {
    for file in ["release-plz.yml", "release-publication.yml", "evidence-ingest.yml"] {
        assert!(
            !workflow(file).contains("ref: ${{ github.event.workflow_run.head_sha }}"),
            "{file} must not check out a bare SHA; a detached HEAD has no `@{{upstream}}`"
        );
    }
    let publish = named_job("release-publication.yml", "publish");
    let checkout = steps(&publish)
        .into_iter()
        .find(|step| step.contains("uses: actions/checkout@"))
        .expect("the release job checks out the repository");
    assert!(
        checkout.contains("ref: ${{ github.event.repository.default_branch }}") && checkout.contains("fetch-depth: 0"),
        "the release job must check out the default branch with its history:\n{checkout}"
    );
    assert!(
        publish.contains(r#"head="$(git rev-parse HEAD)""#),
        "the released head is the checked-out tip, read once"
    );
}

/// `workflow_dispatch` honours the selected ref, so the dry run is the one seam
/// that proves the calculation from a branch — and it must stay unable to
/// publish.
#[test]
fn the_release_calculation_is_provable_from_a_branch_without_releasing() {
    let release = workflow("release-plz.yml");
    assert!(
        release.contains("workflow_dispatch:"),
        "release-plz needs a dispatchable seam that honours the selected ref"
    );
    let dry_run = job_block("release-plz.yml", "  release-dry-run:");
    assert!(
        dry_run.contains("github.event_name == 'workflow_dispatch'"),
        "the dry run must be reachable only by dispatch"
    );
    assert!(
        dry_run.contains("contents: read"),
        "the dry run must drop write permissions; it may not release"
    );
    // The calculation goes through `release_path.py`, which adds the shared
    // calculation environment (`calculation_env`); a bare `release-plz`
    // invocation would calculate without it. The environment itself is
    // driven by `update_calculates_in_the_shared_environment_without_credentials`.
    assert!(
        dry_run.contains("python3 scripts/ci/release_path.py update"),
        "the dry run must exercise the version calculation in the shared calculation environment"
    );
    assert!(
        !dry_run.lines().any(|line| line.trim_start().starts_with("release-plz ")),
        "the dry run must not run release-plz outside the shared calculation environment"
    );
    for forbidden in ["command: release-pr", "command: release\n", "GITHUB_TOKEN", "release_path.py publish"] {
        assert!(
            !dry_run.contains(forbidden),
            "the dry run must not reach a publishing path (found {forbidden:?})"
        );
    }
}

#[test]
fn lockfiles_are_tracked_and_the_release_premise_says_so() {
    let gitignore = read(".gitignore");
    assert!(
        !gitignore.contains("\n**/Cargo.lock"),
        ".gitignore must not re-ignore Cargo.lock; lockfiles are tracked on purpose"
    );

    let release = workflow("release-plz.yml");
    assert!(
        !release.contains("every `Cargo.lock` is gitignored"),
        "release-plz's lockfile note still claims lockfiles are gitignored"
    );
}

#[test]
fn release_calculation_asserts_a_clean_tracked_worktree() {
    let release = workflow("release-publication.yml");
    assert!(
        release.contains("git status --porcelain --untracked-files=no"),
        "the release job must assert a clean tracked worktree before publication"
    );
    assert!(
        release.contains("Assert clean tracked worktree before publication"),
        "the release job must keep the step `Assert clean tracked worktree before publication`"
    );
}

/// All three release jobs install the tool through one composite action, so the
/// dry run proves the exact version publication runs, on the repository's
/// pinned toolchain rather than a floating `stable`.
#[test]
fn the_release_tool_setup_pins_one_version_on_the_repository_toolchain() {
    let action = read(".github/actions/setup-release-plz/action.yml");
    assert!(
        action.contains("using: composite"),
        "the release tool setup must be a local composite action"
    );
    assert!(
        action.contains("RELEASE_PLZ_VERSION: 0.4.3\n")
            && action.contains(r#"release-plz-v${RELEASE_PLZ_VERSION}.tar.gz"#),
        "the action must build exactly release-plz 0.4.3"
    );
    assert!(
        action.contains(r#""release-plz ${RELEASE_PLZ_VERSION}""#),
        "the action must prove the installed binary is the pinned version"
    );
    assert!(
        action.contains(r#"open("rust-toolchain.toml", "rb")"#)
            && action.contains("toolchain: ${{ steps.toolchain.outputs.channel }}"),
        "the action must install the toolchain rust-toolchain.toml pins"
    );
    assert!(
        !action.contains("rust-toolchain@stable") && !action.contains("uses: release-plz/action"),
        "the action must not float the toolchain or delegate to release-plz/action"
    );
    let toolchain: toml::Table = read("rust-toolchain.toml").parse().expect("rust-toolchain.toml parses");
    let channel = toolchain["toolchain"]["channel"].as_str().expect("an exact channel");
    assert!(
        channel.split('.').count() == 3 && channel.split('.').all(|part| part.parse::<u32>().is_ok()),
        "the action's x.y.z check must accept the shipped pin, found {channel:?}"
    );
}

/// The release tool is the upstream 0.4.3 source with one in-repo patch, so
/// that renamed packages' tags (which point at commits carrying the old
/// names) still resolve. The source is verified by hash, the patch applies
/// exactly, the build is locked, and the cache key covers every input. There
/// is no route to an unpatched binary: it cannot calculate these releases.
#[test]
fn the_release_tool_is_built_from_verified_source_with_the_in_repo_patch() {
    let action = read(".github/actions/setup-release-plz/action.yml");
    let patch = read(".github/actions/setup-release-plz/release-plz-0.4.3-historical-manifest-path.patch");
    let pinned_sha = action
        .split("RELEASE_PLZ_SOURCE_SHA256: ")
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .expect("the action pins the source archive's SHA-256");
    assert!(
        pinned_sha.len() == 64 && pinned_sha.bytes().all(|byte| byte.is_ascii_hexdigit()),
        "the source pin must be a full SHA-256, found {pinned_sha:?}"
    );
    for (needle, why) in [
        (
            "https://github.com/release-plz/release-plz/archive/refs/tags/release-plz-v${RELEASE_PLZ_VERSION}.tar.gz",
            "download the upstream tag's source archive",
        ),
        (r#"echo "${RELEASE_PLZ_SOURCE_SHA256}  ${archive}" | sha256sum --check --strict"#, "verify the archive before extracting it"),
        (
            "RELEASE_PLZ_PATCH: ${{ github.action_path }}/release-plz-0.4.3-historical-manifest-path.patch\n",
            "apply the patch that sits next to the action",
        ),
        (r#"git apply --verbose "${RELEASE_PLZ_PATCH}""#, "apply the patch exactly, with no fuzz"),
        ("cargo build --locked --release -p release-plz\n", "build against upstream's lockfile"),
        ("RUSTUP_TOOLCHAIN: ${{ steps.toolchain.outputs.channel }}\n", "build with the repository's pinned toolchain"),
        (
            "hashFiles('.github/actions/setup-release-plz/release-plz-0.4.3-*.patch')",
            "key the cache on the patch",
        ),
        ("${{ steps.pin.outputs.version }}-${{ steps.pin.outputs.source-sha256 }}-patch-", "key the cache on version and source"),
        ("-rust-${{ steps.toolchain.outputs.channel }}-${{ runner.os }}-${{ runner.arch }}", "key the cache on toolchain and runner"),
        ("key: ${{ steps.cache.outputs.cache-primary-key }}\n", "save under the key that was restored"),
    ] {
        assert!(action.contains(needle), "the release tool setup must {why}: missing `{needle}`");
    }
    for (prefix, why) in [
        ("uses: actions/cache/restore@", "restore"),
        ("uses: actions/cache/save@", "save"),
    ] {
        let pin = action
            .split(prefix)
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .unwrap_or_else(|| panic!("the action must {why} the built binary explicitly"));
        assert!(
            pin.len() == 40 && pin.bytes().all(|byte| byte.is_ascii_hexdigit()),
            "the cache {why} action must be pinned by commit SHA, found {pin:?}"
        );
    }
    // The patch's tests run, and the binary is proven, before it can be saved.
    let tests = action
        .find("cargo test --locked -p release_plz_core --lib -- ")
        .expect("a cache miss runs the patch's upstream unit tests");
    let build = action.find("cargo build --locked --release").unwrap();
    let guard = action.find(r#""release-plz ${RELEASE_PLZ_VERSION}""#).expect("the version guard remains");
    let save = action.find("uses: actions/cache/save@").unwrap();
    assert!(tests < build && build < guard && guard < save, "test, build, prove, then save");
    let filters = action[tests..].lines().next().unwrap().split(" -- ").nth(1).unwrap();
    for filter in filters.split_whitespace() {
        assert!(
            patch.contains(&format!("+    fn {filter}")),
            "test filter `{filter}` must select a test the patch adds"
        );
    }
    for forbidden in ["binstall", "cargo install release-plz", "releases/download", "uses: actions/cache@"] {
        assert!(
            !action.contains(forbidden),
            "the release tool setup must have no unpatched or prebuilt route (`{forbidden}`)"
        );
    }
    // The patch changes only the git-only calculation; publication
    // (`command/release.rs`, `git_cmd`) is the verified upstream code.
    let touched: Vec<&str> = patch
        .lines()
        .filter_map(|line| line.strip_prefix("diff --git a/"))
        .map(|line| line.split(' ').next().unwrap())
        .collect();
    assert_eq!(
        touched,
        [
            "crates/release_plz_core/src/lock_compare.rs",
            "crates/release_plz_core/src/next_ver.rs",
            "crates/release_plz_core/src/registry_packages.rs",
        ],
        "the patch must stay confined to the historical package lookup"
    );
}

/// Tag-only recovery depends on two behaviors of release-plz itself, read
/// from the `release-plz-v0.4.3` sources (`release_plz_core` `release.rs`,
/// `git_cmd` `lib.rs`, `release_plz` `config.rs`):
///
/// - `release_package_if_needed` returns before any release handling when
///   `Repo::tag_exists` is true, and `tag_exists` is `git tag -l`, so it sees
///   only local tags. Deleting the tag in the disposable clone is enough.
/// - `release_package_git_only` reads `git_tag.enabled` and
///   `git_release.enabled` separately, and `git_tag_enable = false` disables
///   only the tag, so the Release is still created against the existing tag.
///
/// A fake release-plz cannot prove either, so the pin is tied to the version
/// whose sources were read. Changing the pin means re-reading those three
/// functions and then updating this constant.
#[test]
fn tag_only_recovery_relies_on_the_release_plz_version_it_was_verified_against() {
    const VERIFIED_RELEASE_PLZ: &str = "0.4.3";
    let action = read(".github/actions/setup-release-plz/action.yml");
    assert!(
        action.contains(&format!("RELEASE_PLZ_VERSION: {VERIFIED_RELEASE_PLZ}\n")),
        "the release-plz pin changed: re-verify release_package_if_needed (local `git tag -l` \
         short-circuit) and release_package_git_only (tag and Release enabled separately) in the \
         new version's sources, then update VERIFIED_RELEASE_PLZ"
    );
    let module = read("scripts/ci/release_path.py");
    let tag_delete = module
        .find(r#"_git(runner, clone, "tag", "-d", candidate.tag)"#)
        .expect("recovery deletes the tag in the disposable clone only");
    let invocation = module.find(r#""release-plz", "release","#).expect("publication runs release-plz release");
    assert!(
        tag_delete < invocation,
        "the local tag must be gone before release-plz looks for it"
    );
    assert!(
        module.contains(r#"workspace["git_tag_enable"] = False"#),
        "recovery must disable only tag creation, using the key the verified release-plz reads"
    );
    let config: toml::Table = read("release-plz.toml").parse().expect("release-plz.toml parses");
    assert_ne!(
        config["workspace"].get("git_release_enable"),
        Some(&toml::Value::Boolean(false)),
        "recovery carries git_release_enable over; it must leave Release creation on"
    );
}

/// The first release through a never-proven publication path may create tags
/// only for the approved packages (`release_path.APPROVED_RELEASE_SET`).
/// Everything else that shapes those tags and Releases is unchanged.
#[test]
fn release_eligibility_is_the_temporary_approved_allowlist() {
    let config: toml::Table = read("release-plz.toml").parse().expect("release-plz.toml parses");
    let workspace = config["workspace"].as_table().expect("[workspace]");
    for (key, expected) in [
        ("release", toml::Value::Boolean(false)),
        ("git_only", toml::Value::Boolean(true)),
        ("publish", toml::Value::Boolean(false)),
        ("release_always", toml::Value::Boolean(false)),
        ("semver_check", toml::Value::Boolean(false)),
        ("pr_draft", toml::Value::Boolean(true)),
        ("pr_branch_prefix", toml::Value::String("release-plz-".into())),
        ("git_tag_name", toml::Value::String("{{ package }}-v{{ version }}".into())),
    ] {
        assert_eq!(workspace.get(key), Some(&expected), "[workspace].{key}");
    }
    assert_eq!(
        workspace["pr_labels"],
        toml::Value::Array(vec!["release".into(), "automated".into()]),
        "proposals keep the release and automated labels"
    );

    let packages = config["package"].as_array().expect("[[package]] entries");
    let mut enabled = Vec::new();
    let mut excluded = Vec::new();
    let mut changelogs = BTreeMap::new();
    for package in packages {
        let name = package["name"].as_str().expect("package name").to_string();
        match package.get("release") {
            Some(toml::Value::Boolean(true)) => enabled.push(name.clone()),
            Some(toml::Value::Boolean(false)) => excluded.push(name.clone()),
            None => {}
            Some(other) => panic!("{name}: release must be a boolean, found {other}"),
        }
        if let Some(path) = package.get("changelog_path") {
            changelogs.insert(name, path.as_str().expect("changelog_path string").to_string());
        }
    }
    assert_eq!(enabled, ["sniff-detection-cli", "git-wt-cli", "evidence-client-cli", "ci-planner-cli"]);
    assert_eq!(excluded, ["biscuit-tui", "biscuit-tui-cli", "tabby", "ui"]);
    assert_eq!(changelogs["sniff-detection-cli"], "sniff/cli/CHANGELOG.md");
    assert_eq!(changelogs["git-wt-cli"], "worktree/cli/CHANGELOG.md");
    assert_eq!(
        changelogs.len(),
        10,
        "existing custom changelog paths are kept: {changelogs:?}"
    );
}

/// The two jobs that run release-plz: the one release job and the dry run.
const RELEASE_JOBS: [(&str, &str); 2] =
    [("release-publication.yml", "  publish:"), ("release-plz.yml", "  release-dry-run:")];

/// Everything from a step's `run:` key to the end of the step; `run:` is the
/// last key of every step in the release workflows.
fn step_run(step: &str) -> Option<&str> {
    step.split_once("\n        run:").map(|(_, run)| run)
}

/// The workflows' own tokens only read. The single place `write` appears is
/// the release job's App token request, which scopes its own installation
/// token.
#[test]
fn the_release_workflow_token_only_reads() {
    for file in ["release-plz.yml", "release-publication.yml"] {
        let source = workflow(file);
        let preamble = source.split_once("\njobs:\n").expect("a release workflow declares jobs").0;
        assert!(
            preamble.contains("\npermissions:\n  contents: read\n"),
            "{file}'s default permissions must be `contents: read`"
        );
    }
    for (file, header) in RELEASE_JOBS {
        assert_eq!(
            job_permissions(&job_block(file, header)),
            if file == "release-publication.yml" {
                vec![("contents".to_owned(), "read".to_owned()), ("pull-requests".to_owned(), "read".to_owned())]
            } else {
                vec![("contents".to_owned(), "read".to_owned())]
            },
            "{file} `{}` grants read permissions for the endpoints it uses",
            header.trim()
        );
    }
    assert!(
        !workflow("release-plz.yml").lines().any(|line| !line.trim().starts_with('#') && line.contains("write")),
        "the dry run's workflow may not ask for write access"
    );
    let publication = workflow("release-publication.yml");
    let writes: Vec<&str> = publication
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#') && line.ends_with(": write"))
        .collect();
    assert_eq!(
        writes,
        ["permission-contents: write", "permission-pull-requests: write"],
        "only the one App token request may ask for write access"
    );
}

/// Every route to a tag or Release queues on one fixed group, so a second
/// request waits for an active publication instead of canceling it.
#[test]
fn release_jobs_queue_on_fixed_groups_without_canceling() {
    assert!(
        named_job("release-publication.yml", "publish")
            .contains("\n    concurrency:\n      group: r2-release-publication\n      cancel-in-progress: false\n"),
        "the release job must queue on the fixed `r2-release-publication` group without canceling"
    );
    assert!(
        !workflow("release-plz.yml").contains("  release-plz-pr:")
            && !workflow("release-plz.yml").contains("  release-plz-release:"),
        "release-plz.yml must neither open a release proposal nor publish"
    );
}

/// Every release job installs release-plz through the shared action, and no
/// checkout leaves the workflow token in Git configuration for release-plz to
/// push with.
#[test]
fn release_jobs_share_one_tool_setup_and_drop_checkout_credentials() {
    for (file, header) in RELEASE_JOBS {
        let steps = steps(&job_block(file, header));
        let setups = steps
            .iter()
            .filter(|step| step.contains("uses: ./.github/actions/setup-release-plz\n"))
            .count();
        assert_eq!(setups, 1, "{file} `{}` must install release-plz through the shared action once", header.trim());
        let checkouts: Vec<&String> = steps.iter().filter(|step| step.contains("uses: actions/checkout@")).collect();
        assert!(!checkouts.is_empty(), "{file} `{}` must check out the repository", header.trim());
        for checkout in checkouts {
            assert!(
                checkout.contains("\n          persist-credentials: false\n"),
                "{file} `{}`: every checkout must drop its credentials:\n{checkout}",
                header.trim()
            );
        }
        assert!(
            !workflow(file).contains("uses: release-plz/action"),
            "{file} must not delegate to release-plz/action"
        );
    }
}

/// The App token is minted only once there is a candidate and the checkout is
/// proven clean, immediately before the step that hands it to release-plz,
/// and asks for exactly the scopes a Release needs.
#[test]
fn release_app_tokens_are_minted_after_selection_and_before_release_plz() {
    let steps = steps(&named_job("release-publication.yml", "publish"));
    let index = |needle: &str| {
        let found: Vec<usize> = (0..steps.len()).filter(|&at| steps[at].contains(needle)).collect();
        assert_eq!(found.len(), 1, "the release job must have exactly one step containing `{needle}`");
        found[0]
    };
    // `release reconcile` reads the request and its plan, so it follows both
    // and still precedes every GitHub write.
    let request = index("\n        id: request\n");
    let plan = index("- name: Calculate the draft\n");
    let reconcile = index("evidence-client release reconcile");
    let clean = index("- name: Assert clean tracked worktree before ");
    let token = index("uses: actions/create-github-app-token@v2\n");
    let invoke = index("release_path.py publish");
    assert!(
        request < plan && plan < reconcile && reconcile < clean && clean < token && token < invoke,
        "request ({request}) < plan ({plan}) < reconcile ({reconcile}) < clean-tree check ({clean}) < token ({token}) < publish ({invoke})"
    );
    let reconciliation = &steps[reconcile];
    assert!(
        reconciliation.contains(r#"--request "${RUNNER_TEMP}/release-path/request.json""#)
            && reconciliation.contains(r#"--plan "${RUNNER_TEMP}/release-path/release-plan.json""#),
        "reconciliation reads the request and plan the job wrote:\n{reconciliation}"
    );
    let mint = &steps[token];
    let propose = index("release_path.py propose");
    assert!(token < propose && steps[propose].contains("steps.request.outputs.mode == 'draft'"));
    assert!(!steps[plan].contains("steps.app-token.outputs.token"));
    assert!(steps[request].contains("release_path.py admit"));
    assert!(steps[invoke].contains("--release-guard"));

    let inputs: Vec<(&str, &str)> = mint
        .split_once("\n        with:\n")
        .expect("the token step takes inputs")
        .1
        .lines()
        .take_while(|line| line.starts_with("          "))
        .map(|line| line.trim().split_once(": ").expect("an input is `key: value`"))
        .collect();
    assert_eq!(
        inputs,
        [
            ("app-id", "${{ vars.RELEASE_APP_ID }}"),
            ("private-key", "${{ secrets.RELEASE_APP_PRIVATE_KEY }}"),
            ("owner", "${{ github.repository_owner }}"),
            ("repositories", "${{ github.event.repository.name }}"),
            ("permission-contents", "write"),
            ("permission-pull-requests", "write"),
        ],
        "the token is scoped to this repository and two permissions"
    );
    let publish = &steps[invoke];
    assert!(
        publish.contains("GIT_TOKEN: ${{ steps.app-token.outputs.token }}")
            && !publish.contains("github.token")
            && !publish.contains("GITHUB_TOKEN"),
        "release-plz receives the App token and never the workflow token"
    );
    assert!(
        publish.contains(r#"--evidence-client "$(command -v evidence-client)""#),
        "publication is authorized by the evidence client"
    );
}

/// The dry run calculates from any branch, so it must hold nothing that could
/// publish: no secret, no App token.
#[test]
fn the_release_dry_run_holds_no_credential() {
    let dry_run = job_block("release-plz.yml", "  release-dry-run:");
    for forbidden in ["secrets.", "app-token", "create-github-app-token", "github.token", "GIT_TOKEN", "environment:"] {
        assert!(!dry_run.contains(forbidden), "the dry run must not reference `{forbidden}`");
    }
}

/// Diagnostics and inventories are kept when the step before them fails.
#[test]
fn release_artifacts_upload_even_after_a_failure() {
    let mut uploads = 0;
    for (file, header) in RELEASE_JOBS {
        for step in steps(&job_block(file, header)) {
            if step.contains("uses: actions/upload-artifact@") {
                uploads += 1;
                assert!(step.contains("\n        if: always()"), "{file} `{}` must upload with `if: always()`:\n{step}", header.trim());
            }
        }
    }
    assert_eq!(uploads, 2, "the publication inventory and the dry-run diagnostics are both uploaded");
}

/// The release job is reached only from protected ingestion of a `main` run
/// or a manual dispatch, and the dry run only by dispatch. No pull request
/// event reaches either.
#[test]
fn release_triggers_are_ingestion_and_dispatch() {
    let triggers = |file: &str| -> Vec<String> {
        let source = workflow(file);
        source
            .split_once("\non:\n")
            .and_then(|(_, rest)| rest.split_once("\nenv:\n"))
            .unwrap_or_else(|| panic!("{file} declares `on:` before `env:`"))
            .0
            .lines()
            .filter(|line| line.starts_with("  ") && !line.starts_with("    ") && !line.trim_start().starts_with('#'))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(triggers("release-plz.yml"), ["  workflow_dispatch:"]);
    assert_eq!(triggers("release-publication.yml"), ["  workflow_call:", "  workflow_dispatch:"]);
    assert!(workflow("release-publication.yml").contains("expected-main:"));
    for file in ["release-plz.yml", "release-publication.yml"] {
        let source = workflow(file);
        for forbidden in ["pull_request", "ready_for_review", "workflow_run:"] {
            assert!(
                !executable_lines(&source).contains(forbidden),
                "{file} must not be reachable through `{forbidden}`"
            );
        }
    }
    let callers: Vec<String> = std::fs::read_dir(repo_root().join(".github/workflows"))
        .expect("the workflows directory is readable")
        .map(|entry| entry.expect("a workflow entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") && workflow(name).contains("uses: ./.github/workflows/release-publication.yml"))
        .collect();
    assert_eq!(callers, ["evidence-ingest.yml"], "only protected ingestion calls the release job");
}

/// An integration build checks out the commit its tag was resolved to, proves
/// it, and uploads to that exact tag; only the build job can write, and only
/// once a selection exists.
#[test]
fn integration_builds_check_out_and_upload_exactly_the_selected_tag() {
    let select = job_block("build-integrations.yml", "  select:");
    assert_eq!(job_permissions(&select), [("contents".to_owned(), "read".to_owned())], "the selector only reads");
    let selector = steps(&select);
    let selection = step_with_id(&selector, "select").expect("the selector has a `select` step");
    assert!(
        selection.contains("run: python3 scripts/ci/integration_release.py select\n"),
        "selection must resolve the tag's commit (no `--no-resolve`):\n{selection}"
    );
    assert!(select.contains("commit: ${{ steps.select.outputs.commit }}"), "the resolved commit is a job output");

    let build = job_block("build-integrations.yml", "  build:");
    assert_eq!(job_permissions(&build), [("contents".to_owned(), "write".to_owned())], "only the build job uploads");
    assert!(
        build.contains("\n    needs: select\n") && build.contains("\n    if: needs.select.outputs.selected == 'true'\n"),
        "the build job starts only for a selected integration"
    );
    for binding in [
        "COMMIT: ${{ needs.select.outputs.commit }}",
        "TAG: ${{ matrix.tag }}",
        "PACKAGE: ${{ matrix.package }}",
    ] {
        assert!(build.contains(binding), "the build job must bind `{binding}`");
    }
    let build_steps = steps(&build);
    let checkout = build_steps.iter().position(|step| step.contains("uses: actions/checkout@")).expect("a checkout");
    assert!(
        build_steps[checkout].contains("\n          ref: ${{ needs.select.outputs.commit }}\n")
            && build_steps[checkout].contains("\n          persist-credentials: false\n"),
        "the build checks out the resolved commit without credentials:\n{}",
        build_steps[checkout]
    );
    let proof = &build_steps[checkout + 1];
    assert!(
        proof.contains(r#"head="$(git rev-parse HEAD)""#) && proof.contains(r#"[ "${head}" != "${COMMIT}" ]"#) && proof.contains("exit 1"),
        "the step after the checkout must fail unless HEAD is the resolved commit:\n{proof}"
    );
    assert!(
        build_steps.iter().any(|step| step.contains("--target aarch64-unknown-linux-musl")),
        "the build targets aarch64-unknown-linux-musl"
    );
    let upload = build_steps.iter().find(|step| step.contains("gh release upload")).expect("an upload step");
    assert!(
        upload.contains(r#"gh release upload "${TAG}" "pkg/${PACKAGE}-aarch64.tar.gz""#),
        "the archive is uploaded to the selected tag, quoted:\n{upload}"
    );

    assert!(
        !workflow("build-integrations.yml").contains("github.event.release"),
        "event values reach the build only through the selector's outputs"
    );
    for (file, header) in RELEASE_JOBS
        .into_iter()
        .chain([("build-integrations.yml", "  select:"), ("build-integrations.yml", "  build:")])
    {
        for step in steps(&job_block(file, header)) {
            if let Some(run) = step_run(&step) {
                assert!(!run.contains("${{"), "{file}: no expression may be interpolated into a run script:\n{step}");
            }
        }
    }
}

/// A change to either release module schedules the contracts that execute it.
#[test]
fn release_module_changes_schedule_the_release_contracts() {
    let manifest: toml::Table = read("tools/test-toolkit/Cargo.toml").parse().expect("the manifest parses");
    let inputs = manifest["package"]["metadata"]["ci"]["tests"]["source-inputs"]
        .as_array()
        .expect("test-toolkit declares source-inputs");
    for module in ["scripts/ci/release_path.py", "scripts/ci/integration_release.py"] {
        assert!(
            inputs.iter().any(|input| input.as_str() == Some(module)),
            "source-inputs must list `{module}`: {inputs:?}"
        );
    }
}

/// A `git` command isolated from the host's global and system configuration,
/// so a developer's signing or line-ending settings cannot shape the fixture.
fn hermetic_git(repo: &Path, empty_config: &Path) -> Command {
    let mut command = Command::new("git");
    command
        .current_dir(repo)
        .env("GIT_CONFIG_GLOBAL", empty_config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(["-c", "user.name=fixture", "-c", "user.email=fixture@invalid"]);
    command
}

fn git_ok(repo: &Path, empty_config: &Path, args: &[&str]) -> String {
    let output = hermetic_git(repo, empty_config)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).expect("git output is UTF-8").trim().to_string()
}

/// The release diagnostic captures the state the historical calculation failed
/// in — a CRLF working-tree file under an `eol=crlf` rule, checked against a
/// revision that predates both the file and the rule — and changes nothing,
/// not even the index's stat cache.
#[test]
fn release_diagnostics_describe_a_crlf_checkout_without_changing_it() {
    let Some(python) = python_interpreter() else {
        eprintln!("no Python interpreter is available; skipping the release diagnostic fixture");
        return;
    };
    let module = repo_root().join("scripts/ci/release_path.py");
    let temp = tempfile::tempdir().expect("temp dir");
    let empty_config = temp.path().join("empty.gitconfig");
    fs::write(&empty_config, "").expect("empty config");
    let repo = temp.path().join("repo");
    fs::create_dir(&repo).expect("repo dir");
    let git = |args: &[&str]| git_ok(&repo, &empty_config, args);

    git(&["init", "-q", "-b", "main"]);
    fs::write(repo.join("README.md"), "fixture\n").expect("readme");
    git(&["add", "README.md"]);
    git(&["commit", "-q", "-m", "before attributes"]);
    let historical = git(&["rev-parse", "HEAD"]);

    fs::create_dir(repo.join("scripts")).expect("scripts dir");
    fs::write(repo.join(".gitattributes"), "* text=auto eol=lf\n*.ps1 text eol=crlf\n").expect("attributes");
    fs::write(repo.join(".gitignore"), "ignored.log\n").expect("gitignore");
    fs::write(repo.join("scripts/init.ps1"), "Write-Host one\r\nWrite-Host two\r\n").expect("ps1");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "add powershell"]);
    let head = git(&["rev-parse", "HEAD"]);
    git(&["remote", "add", "origin", "https://example.invalid/fixture.git"]);
    git(&["update-ref", "refs/remotes/origin/main", &head]);
    git(&["branch", "-q", "--set-upstream-to=origin/main"]);
    fs::write(repo.join("ignored.log"), "noise\n").expect("ignored file");
    fs::write(repo.join("new.txt"), "untracked\n").expect("untracked file");

    let diagnose = |output: &Path, historical: &str| {
        let run = Command::new(python)
            .arg(&module)
            .args(["diagnose", "--repo"])
            .arg(&repo)
            .arg("--output")
            .arg(output)
            .args(["--historical-revision", historical])
            .env("GIT_CONFIG_GLOBAL", &empty_config)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .output()
            .expect("the probed interpreter runs");
        assert!(
            run.status.success(),
            "diagnose must succeed: {}",
            String::from_utf8_lossy(&run.stderr)
        );
        let report: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(output).expect("report written"))
                .expect("report is JSON");
        (report, String::from_utf8(run.stdout).expect("summary is UTF-8"))
    };

    let index_before = fs::read(repo.join(".git/index")).expect("index");
    let (report, summary) = diagnose(&temp.path().join("out/clean.json"), &historical);
    assert_eq!(
        fs::read(repo.join(".git/index")).expect("index"),
        index_before,
        "diagnostics must not rewrite the index"
    );

    assert_eq!(report["source_sha"], head.as_str());
    assert_eq!(report["branch"], "main");
    assert_eq!(report["upstream"], "origin/main");
    assert_eq!(report["tracked_changes"], serde_json::json!([]));
    assert_eq!(
        report["untracked_not_ignored"],
        serde_json::json!(["new.txt"]),
        "untracked files are listed and ignored ones are not"
    );
    let probe = &report["probe"];
    assert_eq!(probe["path"], "scripts/init.ps1");
    assert!(
        probe["attributes"].as_str().is_some_and(|attrs| attrs.contains("eol: crlf")),
        "{probe}"
    );
    assert_eq!(probe["index"]["bytes"]["crlf"], 0, "{probe}");
    assert_eq!(probe["index"]["bytes"]["lf"], 2, "{probe}");
    assert_eq!(probe["worktree"]["bytes"]["crlf"], 2, "{probe}");
    assert_eq!(probe["worktree"]["bytes"]["lf"], 0, "{probe}");
    assert_eq!(probe["worktree"]["matches_index_after_filters"], true, "{probe}");
    assert_ne!(
        probe["worktree"]["hash_without_filters"], probe["index"]["blob"],
        "the raw CRLF bytes differ from the LF blob: {probe}"
    );
    assert_eq!(probe["diff_quiet_exit"], 0, "{probe}");
    let history = &report["historical"];
    assert_eq!(history["revision"], historical.as_str());
    assert_eq!(history["available"], true);
    assert_eq!(history["probe_present"], false);
    assert_eq!(history["gitattributes_present"], false);
    assert!(summary.contains("### Release calculation diagnostics"), "{summary}");
    assert!(
        summary.contains(&format!("`{historical}` available: True")),
        "{summary}"
    );

    // A tracked edit and an unknown historical revision are both reported,
    // not raised.
    fs::write(repo.join("README.md"), "edited\n").expect("edit");
    let missing = "0".repeat(40);
    let (report, _) = diagnose(&temp.path().join("out/dirty.json"), &missing);
    assert_eq!(report["tracked_changes"], serde_json::json!([" M README.md"]));
    assert_eq!(report["historical"]["available"], false);
    assert!(report["historical"].get("probe_present").is_none(), "{report}");
}

/// Builds the history shape behind the historical release failure: `P0` has no
/// PowerShell script, `P` adds it with LF content, and `B` adds only the
/// attribute rule, leaving the script's blob unchanged. HEAD is `B` with the
/// script's CRLF working copy, as a checkout under that rule writes it.
/// Returns `(P0, P)`.
fn crlf_rule_history(repo: &Path, empty_config: &Path, with_rule: bool) -> (String, String) {
    let git = |args: &[&str]| git_ok(repo, empty_config, args);
    git(&["init", "-q", "-b", "main"]);
    fs::write(repo.join("README.md"), "fixture\n").expect("readme");
    git(&["add", "README.md"]);
    git(&["commit", "-q", "-m", "P0: before the script"]);
    let before_script = git(&["rev-parse", "HEAD"]);
    fs::create_dir(repo.join("scripts")).expect("scripts dir");
    fs::write(repo.join("scripts/init.ps1"), "Write-Host one\nWrite-Host two\n").expect("ps1");
    git(&["add", "scripts/init.ps1"]);
    git(&["commit", "-q", "-m", "P: add the script"]);
    let before_rule = git(&["rev-parse", "HEAD"]);
    let rule = if with_rule { "*.ps1 text eol=crlf\n" } else { "*.md text\n" };
    fs::write(repo.join(".gitattributes"), rule).expect("attributes");
    git(&["add", ".gitattributes"]);
    git(&["commit", "-q", "-m", "B: add the attribute rule"]);
    if with_rule {
        // Git writes the working copy, and records its CRLF size and stat in
        // the index, exactly as a fresh checkout under the rule does.
        fs::remove_file(repo.join("scripts/init.ps1")).expect("remove LF copy");
        git(&["checkout", "-q", "--", "scripts/init.ps1"]);
        assert_eq!(git(&["status", "--porcelain"]), "", "the CRLF copy is clean under the rule");
    }
    (before_script, before_rule)
}

/// Regression for the historical release calculation failure. release-plz walks
/// history with one `git checkout --quiet <sha>` per commit inside a copy of
/// the repository. Walking back across the commit that introduced
/// `*.ps1 eol=crlf` without changing `scripts/init.ps1` leaves the CRLF working
/// copy in place under no rule, so it differs from its LF blob. A copied tree
/// has a stale stat cache, Git re-reads the file, and the next checkout to a
/// commit before the script aborts. The diagnostic reports that state.
#[test]
fn release_history_walk_back_across_the_crlf_rule_aborts_on_a_stale_stat_cache() {
    let temp = tempfile::tempdir().expect("temp dir");
    let empty_config = temp.path().join("empty.gitconfig");
    fs::write(&empty_config, "").expect("empty config");

    let walk = |name: &str, with_rule: bool| {
        let repo = temp.path().join(name);
        fs::create_dir(&repo).expect("repo dir");
        let (before_script, before_rule) = crlf_rule_history(&repo, &empty_config, with_rule);
        git_ok(&repo, &empty_config, &["checkout", "-q", &before_rule]);
        // A copy rewrites every file; identical bytes with a fresh mtime are
        // exactly the stale stat cache a copied repository carries.
        let script = repo.join("scripts/init.ps1");
        let bytes = fs::read(&script).expect("script bytes");
        fs::write(&script, &bytes).expect("rewrite script");
        let next = hermetic_git(&repo, &empty_config)
            .args(["checkout", "--quiet", &before_script])
            .output()
            .expect("git runs");
        (repo, bytes, next)
    };

    // Control: the same walk without the CRLF rule reaches the oldest commit.
    let (_, control_bytes, control) = walk("control", false);
    assert!(!control_bytes.contains(&b'\r'), "the control copy is LF");
    assert!(
        control.status.success(),
        "the control walk must succeed: {}",
        String::from_utf8_lossy(&control.stderr)
    );

    let (repo, bytes, failed) = walk("historical", true);
    assert!(bytes.windows(2).any(|pair| pair == b"\r\n"), "the copy kept its CRLF bytes");
    let stderr = String::from_utf8_lossy(&failed.stderr);
    assert!(!failed.status.success(), "the walk must abort");
    assert!(
        stderr.contains("would be overwritten by checkout") && stderr.contains("scripts/init.ps1"),
        "the historical error names the script: {stderr}"
    );

    let Some(python) = python_interpreter() else {
        eprintln!("no Python interpreter is available; skipping the diagnostic half of the regression");
        return;
    };
    let module = repo_root().join("scripts/ci/release_path.py");
    let report_path = temp.path().join("report.json");
    let run = Command::new(python)
        .arg(&module)
        .args(["diagnose", "--repo"])
        .arg(&repo)
        .arg("--output")
        .arg(&report_path)
        .env("GIT_CONFIG_GLOBAL", &empty_config)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("the probed interpreter runs");
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));
    let report: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&report_path).expect("report")).expect("JSON");
    let probe = &report["probe"];
    assert_eq!(report["branch"], "HEAD", "the walk is detached: {report}");
    assert_eq!(probe["worktree"]["bytes"]["crlf"], 2, "{probe}");
    assert_eq!(probe["index"]["bytes"]["crlf"], 0, "{probe}");
    assert_eq!(probe["worktree"]["matches_index_after_filters"], false, "{probe}");
    assert!(
        probe["attributes"].as_str().is_some_and(|attrs| !attrs.contains("eol")),
        "no rule applies at the walked commit: {probe}"
    );
    assert_eq!(
        report["tracked_changes"],
        serde_json::json!([" M scripts/init.ps1"]),
        "the diagnostic names the file Git refuses to overwrite"
    );
}

/// The repair for the historical failure above, exercised with the environment
/// `release_path.py` itself builds for `release-plz update`
/// (`calculation_env`): the same walk back across the rule now reaches the
/// oldest commit, and returning to the newest leaves the tree clean. The
/// fallback rule must be the repository's own PowerShell rule, or it would
/// change how current trees are checked out.
#[test]
fn release_history_walk_back_succeeds_in_the_release_calculation_environment() {
    let Some(python) = python_interpreter() else {
        eprintln!("no Python interpreter is available; skipping the release calculation environment");
        return;
    };
    let temp = tempfile::tempdir().expect("temp dir");
    let empty_config = temp.path().join("empty.gitconfig");
    fs::write(&empty_config, "").expect("empty config");
    let attributes_dir = temp.path().join("attributes");
    fs::create_dir(&attributes_dir).expect("attributes dir");

    let built = Command::new(python)
        .arg("-c")
        .arg(
            "import json, sys\n\
             from pathlib import Path\n\
             sys.path.insert(0, sys.argv[1])\n\
             import release_path\n\
             env = release_path.calculation_env({'GIT_CONFIG_COUNT': '1', 'GIT_CONFIG_KEY_0': 'core.autocrlf', \
             'GIT_CONFIG_VALUE_0': 'false'}, attributes_dir=Path(sys.argv[2]))\n\
             print(json.dumps({'env': env, 'rule': release_path.CALCULATION_ATTRIBUTES}))\n",
        )
        .arg(repo_root().join("scripts/ci"))
        .arg(&attributes_dir)
        .output()
        .expect("the probed interpreter runs");
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stderr));
    let built: serde_json::Value = serde_json::from_slice(&built.stdout).expect("JSON");
    let env: BTreeMap<String, String> = serde_json::from_value(built["env"].clone()).expect("string env");
    let rule = built["rule"].as_str().expect("rule text");

    let repository_rules = fs::read_to_string(repo_root().join(".gitattributes")).expect(".gitattributes");
    assert!(
        repository_rules.lines().any(|line| line == rule.trim_end()),
        "the fallback rule {rule:?} must be a line of .gitattributes"
    );
    // Appended after the caller's entries, and pointing outside any checkout.
    assert_eq!(env["GIT_CONFIG_COUNT"], "2", "{env:?}");
    assert_eq!(env["GIT_CONFIG_KEY_0"], "core.autocrlf", "{env:?}");
    assert_eq!(env["GIT_CONFIG_KEY_1"], "core.attributesFile", "{env:?}");
    let attributes_file = Path::new(&env["GIT_CONFIG_VALUE_1"]);
    assert!(attributes_file.starts_with(&attributes_dir), "{env:?}");
    // Python's text mode writes CRLF on Windows; Git's attribute parser treats
    // the `\r` as trailing blank, so only the lines are part of the contract.
    let written = fs::read_to_string(attributes_file).expect("attributes file");
    assert_eq!(written.lines().collect::<Vec<_>>(), rule.lines().collect::<Vec<_>>());

    let repo = temp.path().join("repo");
    fs::create_dir(&repo).expect("repo dir");
    let (before_script, before_rule) = crlf_rule_history(&repo, &empty_config, true);
    let calculating = |args: &[&str]| {
        let output = hermetic_git(&repo, &empty_config).envs(&env).args(args).output().expect("git runs");
        assert!(
            output.status.success(),
            "git {args:?} in the calculation environment: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("UTF-8").trim().to_string()
    };
    calculating(&["checkout", "-q", &before_rule]);
    let script = repo.join("scripts/init.ps1");
    let bytes = fs::read(&script).expect("script bytes");
    assert!(bytes.windows(2).any(|pair| pair == b"\r\n"), "the copy kept its CRLF bytes");
    fs::write(&script, &bytes).expect("rewrite script");
    assert_eq!(calculating(&["status", "--porcelain"]), "", "the rule still covers the CRLF copy");
    calculating(&["checkout", "--quiet", &before_script]);
    calculating(&["checkout", "--quiet", "main"]);
    assert_eq!(calculating(&["status", "--porcelain", "--untracked-files=all"]), "", "the walk ends clean");
}

#[test]
fn release_diagnostics_refuse_a_directory_outside_git() {
    let Some(python) = python_interpreter() else {
        eprintln!("no Python interpreter is available; skipping the release diagnostic fixture");
        return;
    };
    let module = repo_root().join("scripts/ci/release_path.py");
    let temp = tempfile::tempdir().expect("temp dir");
    let plain = temp.path().join("plain");
    fs::create_dir(&plain).expect("plain dir");
    let report = temp.path().join("report.json");
    let run = Command::new(python)
        .arg(&module)
        .args(["diagnose", "--repo"])
        .arg(&plain)
        .arg("--output")
        .arg(&report)
        .env("GIT_CEILING_DIRECTORIES", temp.path())
        .output()
        .expect("the probed interpreter runs");
    assert_eq!(run.status.code(), Some(2), "a non-checkout is a usage error");
    assert!(
        String::from_utf8_lossy(&run.stderr).contains("not inside a Git working tree"),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    assert!(!report.exists(), "no report is written for a non-checkout");
}

// The release path's decisions, exercised in-process through the two modules'
// public functions by `tests/fixtures/release_path/driver.py`. Each test below
// runs its group's driver cases, or one case of a split group, in one
// interpreter; the groups together must name every case
// (`release_path_case_groups_cover_every_driver_case`).

/// Runs `cases` from the release path driver. `modules` are the production
/// scripts the cases import; each test names them so a change to either
/// schedules it.
fn run_release_path_cases(driver: &Path, modules: &[PathBuf], cases: &[&str]) {
    let Some(python) = python_interpreter() else {
        eprintln!("no Python interpreter is available; skipping the release path driver");
        return;
    };
    for module in modules {
        assert!(module.is_file(), "{} must exist", module.display());
    }
    let run = Command::new(python)
        .arg(driver)
        .arg(repo_root())
        .args(cases)
        .env("GIT_CEILING_DIRECTORIES", std::env::temp_dir())
        .output()
        .expect("the probed interpreter runs");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(
        run.status.success(),
        "release path cases failed:\n{stdout}\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    for case in cases {
        assert!(stdout.contains(&format!("ok   {case}")), "case {case} did not report success:\n{stdout}");
    }
}

const RELEASE_SELECTION_CASES: &[&str] = &[
    "publication_selects_the_release_apps_merged_proposal",
    "unrelated_pull_requests_are_no_ops",
    "a_plausible_proposal_failing_identity_is_refused",
    "the_strict_json_loader_refuses_ambiguous_documents",
    "the_shipped_configuration_is_the_approved_allowlist",
    "per_package_configuration_keeps_settings_and_disables_tags_only_on_recovery",
    "remote_tags_are_peeled_to_their_commit",
    "automation_env_scopes_the_token_and_identity_to_one_process",
    "only_an_exact_integration_tag_selects_one_build",
];
const RELEASE_REVISION_CASES: &[&str] = &[
    "candidates_are_the_untagged_enabled_subset_at_the_head",
    "previous_release_tags_follow_semver_precedence",
];
const RELEASE_PUBLICATION_CASES: &[&str] = &[
    "new_candidates_are_published_from_the_head_one_package_each",
    "a_complete_rerun_writes_nothing",
    "results_are_recorded_after_each_github_write",
];
const RELEASE_RECOVERY_CASES: &[&str] = &[
    "a_tag_without_its_release_is_recovered_without_moving_the_tag",
    "a_failure_after_the_first_package_keeps_its_status_and_inventory",
    "a_partial_batch_resumes_idempotently",
];
const RELEASE_REFUSAL_CASES: &[&str] = &[
    "refused_remote_states_stop_before_any_release_command",
    "publication_refuses_without_a_verified_authorization",
    "publication_refuses_an_authorization_that_disagrees_with_git_or_the_forge",
    "previous_tag_ancestry_is_rechecked_before_each_tag",
];
const RELEASE_COMMAND_CASES: &[&str] = &[
    "the_select_command_writes_outputs_and_locates_errors",
    "the_request_and_publish_commands_refuse_without_the_clients_authorization",
    "the_request_and_publish_commands_act_only_on_the_clients_authorization",
    "the_request_and_publish_commands_release_nothing_untagged_at_a_later_head",
];
const RELEASE_FIELD_CASES: &[&str] = &[
    "shared_validators_locate_every_field_shape",
    "malformed_authorizations_are_refused_at_a_located_path",
    "publication_records_are_validated_and_bound_to_the_authorization",
    "label_lists_are_read_whole_or_refused",
    "publication_reads_every_selector_strictly",
];
const RELEASE_CONFIG_CASES: &[&str] = &[
    "the_toml_loader_accepts_equivalent_syntax_and_refuses_ambiguity",
    "every_required_release_setting_is_typed_and_located",
];
const RELEASE_FORGE_CASES: &[&str] = &[
    "github_forge_reads_release_state_over_http",
    "github_forge_never_reads_a_failure_or_malformed_response_as_absence",
];
const RELEASE_REMOTE_TAG_CASES: &[&str] = &[
    "remote_tag_targets_are_peeled_from_a_real_origin",
    "integration_select_resolves_the_tag_commit_from_origin",
];
const RELEASE_DRY_RUN_COMMAND_CASES: &[&str] = &[
    "update_calculates_in_the_shared_environment_without_credentials",
    "calculation_report_lists_the_approved_bumps_and_every_change",
];
const RELEASE_BOOTSTRAP_CASES: &[&str] = &[
    "the_bootstrap_publishes_the_client_alone_without_the_evidence_client",
    "the_bootstrap_refuses_any_existing_client_tag_before_any_release_command",
    "the_bootstrap_commands_check_then_publish_the_client_once",
];

/// Unrelated or forged proposals, malformed event and configuration shapes,
/// and integration tags that only resemble a release, all decided before any
/// credential.
#[test]
fn release_path_selects_only_trusted_events() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[
            repo_root().join("scripts/ci/release_path.py"),
            repo_root().join("scripts/ci/integration_release.py"),
        ],
        RELEASE_SELECTION_CASES,
    );
}

/// Candidates are the release-enabled versions at the head with no tag (or a
/// tag at the head itself), each with the release it follows; a later `main`
/// cannot change what is released.
#[test]
fn release_path_selects_only_untagged_versions_at_the_head() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        RELEASE_REVISION_CASES,
    );
}

// Publication from a fresh clone, one package at a time.
// One test per case: grouped in one interpreter the publication cases exceeded the
// 5 s L1 budget under suite load on native Windows. Each test below runs a
// distinct index; a new case must add a test.
const _: () = assert!(RELEASE_PUBLICATION_CASES.len() == 3);

#[test]
fn release_path_publishes_each_package_once_from_a_fresh_clone() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_PUBLICATION_CASES[0]],
    );
}

#[test]
fn release_path_publication_rerun_writes_nothing() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_PUBLICATION_CASES[1]],
    );
}

#[test]
fn release_path_publication_records_each_github_write() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_PUBLICATION_CASES[2]],
    );
}

// Recovery of a missing release, a failing status, and a partial batch.
// One test per case: grouped in one interpreter the recovery cases exceeded the
// 5 s L1 budget under suite load on native Windows. Each test below runs a
// distinct index; a new case must add a test.
const _: () = assert!(RELEASE_RECOVERY_CASES.len() == 3);

#[test]
fn release_path_recovers_a_missing_release_without_moving_the_tag() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_RECOVERY_CASES[0]],
    );
}

#[test]
fn release_path_recovery_keeps_a_failing_status_and_inventory() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_RECOVERY_CASES[1]],
    );
}

#[test]
fn release_path_recovery_resumes_a_partial_batch_idempotently() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_RECOVERY_CASES[2]],
    );
}

// A tag at another commit, a Release without its tag, a draft Release, an
// API failure, an authorization the client did not grant or that disagrees
// with Git or the forge, and a previous tag outside the head's history each
// stop publication before the release command it would have run.
// One test per case: grouped in one interpreter the refusal cases exceeded the
// 5 s L1 budget under suite load on native Windows. Each test below runs a
// distinct index; a new case must add a test.
const _: () = assert!(RELEASE_REFUSAL_CASES.len() == 4);

#[test]
fn release_path_refuses_inconsistent_remote_state_before_mutation() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_REFUSAL_CASES[0]],
    );
}

#[test]
fn release_path_refuses_publication_without_a_verified_authorization() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_REFUSAL_CASES[1]],
    );
}

#[test]
fn release_path_refuses_an_authorization_that_disagrees_with_git_or_the_forge() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_REFUSAL_CASES[2]],
    );
}

#[test]
fn release_path_rechecks_previous_tag_ancestry_before_each_tag() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_REFUSAL_CASES[3]],
    );
}

// The command entry points.
// One test per case: grouped in one interpreter the command cases exceeded the
// 5 s L1 budget under suite load on native Windows. Each test below runs a
// distinct index; a new case must add a test.
const _: () = assert!(RELEASE_COMMAND_CASES.len() == 4);

#[test]
fn release_path_commands_write_step_outputs_and_locate_errors() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[
            repo_root().join("scripts/ci/release_path.py"),
            repo_root().join("scripts/ci/integration_release.py"),
        ],
        &[RELEASE_COMMAND_CASES[0]],
    );
}

#[test]
fn release_path_commands_refuse_without_the_clients_authorization() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[
            repo_root().join("scripts/ci/release_path.py"),
            repo_root().join("scripts/ci/integration_release.py"),
        ],
        &[RELEASE_COMMAND_CASES[1]],
    );
}

#[test]
fn release_path_commands_act_only_on_the_clients_authorization() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[
            repo_root().join("scripts/ci/release_path.py"),
            repo_root().join("scripts/ci/integration_release.py"),
        ],
        &[RELEASE_COMMAND_CASES[2]],
    );
}

#[test]
fn release_path_commands_release_nothing_untagged_at_a_later_head() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[
            repo_root().join("scripts/ci/release_path.py"),
            repo_root().join("scripts/ci/integration_release.py"),
        ],
        &[RELEASE_COMMAND_CASES[3]],
    );
}

/// Each shared validator once over every shape (absent, null, wrong type,
/// empty, format), then every selector both select functions read, wired with
/// a control and one invalid shape.
#[test]
fn release_path_validators_locate_every_malformed_field() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        RELEASE_FIELD_CASES,
    );
}

/// Equivalent TOML spellings load identically; duplicate keys, trailing or
/// malformed content, a missing or empty allowlist, and every mistyped required
/// setting are refused at a located path.
#[test]
fn release_path_configuration_loader_refuses_ambiguous_or_mistyped_settings() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        RELEASE_CONFIG_CASES,
    );
}

/// The real `GitHubForge` against a local HTTP server: only a 404 means
/// absence; other statuses, malformed bodies, and a refused connection are
/// located errors.
#[test]
fn release_path_forge_never_reads_an_api_failure_as_absence() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        RELEASE_FORGE_CASES,
    );
}

/// Lightweight and annotated tags on a local bare `origin` resolve to their
/// commit, for publication and for integration selection alike.
#[test]
fn release_path_resolves_tags_to_their_peeled_commit_on_origin() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[
            repo_root().join("scripts/ci/release_path.py"),
            repo_root().join("scripts/ci/integration_release.py"),
        ],
        RELEASE_REMOTE_TAG_CASES,
    );
}

/// The dry run's commands: `update` calculates in the shared environment
/// with no credential, and `calculation-report` lists what it changed.
#[test]
fn release_path_dry_run_commands_calculate_without_credentials() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        RELEASE_DRY_RUN_COMMAND_CASES,
    );
}

// The one-time client bootstrap publishes `evidence-client-cli-v0.1.0` alone
// with the per-package release machinery, never runs the evidence client, and
// refuses before any release command once any client tag exists. One test per
// case: grouped in one interpreter the three exceeded the 5 s L1 budget under
// suite load. Each test below runs a distinct index; a new case must add a test.
const _: () = assert!(RELEASE_BOOTSTRAP_CASES.len() == 3);

#[test]
fn release_path_the_bootstrap_publishes_the_client_alone() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_BOOTSTRAP_CASES[0]],
    );
}

#[test]
fn release_path_the_bootstrap_refuses_any_existing_client_tag() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_BOOTSTRAP_CASES[1]],
    );
}

#[test]
fn release_path_the_bootstrap_commands_check_then_publish_once() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        &[RELEASE_BOOTSTRAP_CASES[2]],
    );
}

/// The notes provider's key reaches one step of the protected draft job, and
/// inside the notes action only the step that sends requests; the splice, the
/// calculation, and every write step hold no provider key.
#[test]
fn the_notes_provider_key_reaches_only_the_notes_step() {
    let job = named_job("release-publication.yml", "publish");
    let job_steps = steps(&job);
    let holders: Vec<&String> = job_steps.iter().filter(|step| step.contains("ZAI_API_KEY")).collect();
    assert_eq!(holders.len(), 1, "exactly one release step receives the provider key");
    let notes = holders[0];
    assert!(notes.starts_with("      - name: Draft release notes\n"), "{notes}");
    assert!(notes.contains("uses: ./.github/actions/draft-release-notes"), "{notes}");
    assert!(notes.contains("continue-on-error: true"), "a notes failure never stops the draft:\n{notes}");
    assert_eq!(notes.matches("secrets.").count(), 1, "the notes step holds no other secret:\n{notes}");
    for forbidden in ["github.token", "app-token", "GIT_TOKEN", "EVIDENCE_R2_", "GITHUB_TOKEN"] {
        assert!(!notes.contains(forbidden), "the notes step must not receive `{forbidden}`:\n{notes}");
    }
    let order = |name: &str| {
        job_steps.iter().position(|step| step.starts_with(&format!("      - name: {name}\n")))
            .unwrap_or_else(|| panic!("the release job has a `{name}` step"))
    };
    let (calculate, draft, apply, token) =
        (order("Calculate the draft"), order("Draft release notes"), order("Apply the drafted notes"), order("Mint the release App token"));
    assert!(calculate < draft && draft < apply && apply < token, "notes are drafted and applied before any write credential exists");
    assert!(job_steps[calculate].contains("release_path.py draft-content") && !job_steps[calculate].contains("--notes"));
    assert!(job_steps[apply].contains("release_path.py draft-content") && job_steps[apply].contains("--notes"));

    let action = read(".github/actions/draft-release-notes/action.yml");
    let action_steps: Vec<&str> = action.split("\n    - name: ").skip(1).collect();
    let keyed: Vec<&&str> = action_steps.iter().filter(|step| step.contains("ZAI_API_KEY")).collect();
    assert_eq!(keyed.len(), 1, "one action step holds the key:\n{action}");
    assert!(keyed[0].starts_with("Draft\n") && keyed[0].contains("notes.ts\" draft"), "{}", keyed[0]);
    assert!(!action.contains("secrets."), "the action reads only its inputs");
    assert!(action.contains("node --experimental-strip-types"));
}

/// The dry run proves and describes the calculated draft without the notes
/// step: it holds no provider key and keeps the private draft report out of
/// the uploaded diagnostics.
#[test]
fn the_release_dry_run_describes_the_guarded_draft_without_notes() {
    let dry_run = job_block("release-plz.yml", "  release-dry-run:");
    let describe = steps(&dry_run)
        .into_iter()
        .find(|step| step.contains("release_path.py draft-content"))
        .expect("the dry run guards and describes the calculated draft");
    assert!(!describe.contains("--notes") && !dry_run.contains("ZAI_API_KEY") && !dry_run.contains("draft-release-notes"));
    assert!(describe.contains("--report \"${RUNNER_TEMP}/release-calculation-private.json\""), "{describe}");
    assert!(dry_run.contains("path: ${{ runner.temp }}/release-diagnostics\n"));
    assert!(!"${RUNNER_TEMP}/release-calculation-private.json".contains("release-diagnostics"));
}

/// Runs one `describe` group of the notes adapter's Node suite. Node 22.6 or
/// later is required for `--experimental-strip-types`; without it the group
/// is reported as skipped, as the Python driver is without Python.
fn run_notes_group(suite: &Path, sources: &[PathBuf], group: &str) {
    for source in sources {
        assert!(source.is_file(), "{} must exist", source.display());
    }
    // A Node built without TypeScript support accepts the flag and fails only
    // when it loads a `.ts` file, so the probe loads one.
    let probe_dir = tempfile::tempdir().expect("a probe directory");
    let probe_file = probe_dir.path().join("probe.ts");
    std::fs::write(&probe_file, "const probe: number = 1;\n").expect("the probe is written");
    let usable = Command::new("node")
        .arg("--experimental-strip-types")
        .arg(&probe_file)
        .output()
        .is_ok_and(|probe| probe.status.success());
    if !usable {
        eprintln!("no Node.js with type stripping is available; skipping the notes adapter suite");
        return;
    }
    let run = Command::new("node")
        .args(["--experimental-strip-types", "--no-warnings", "--test", "--test-reporter=tap"])
        .arg(format!("--test-name-pattern=^{group}"))
        .arg(suite)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_TERMINAL_PROMPT", "0")
        .output()
        .expect("the probed Node runs");
    let stdout = String::from_utf8_lossy(&run.stdout);
    assert!(run.status.success(), "notes suite `{group}` failed:\n{stdout}\n{}", String::from_utf8_lossy(&run.stderr));
    assert!(stdout.contains(&format!("ok 1 - {group}")) || stdout.contains(&format!("- {group}\n")), "group `{group}` ran no tests:\n{stdout}");
    assert!(!stdout.lines().any(|line| line.starts_with("# pass 0")), "group `{group}` passed no test:\n{stdout}");
}

macro_rules! notes_adapter_groups {
    ($($name:ident: $group:literal;)*) => {
        /// Every `describe` group in the suite has a test here.
        #[test]
        fn notes_adapter_groups_cover_the_suite() {
            let suite = read(".github/actions/draft-release-notes/notes.test.ts");
            let declared: Vec<&str> = suite
                .lines()
                .filter_map(|line| line.strip_prefix("describe(\""))
                .map(|rest| rest.split('"').next().unwrap())
                .collect();
            assert_eq!(declared, [$($group),*]);
        }
        /// The normal suite never reads a repository file such as the live
        /// `prompts/release.md`, which may be a draft: its prompts are
        /// committed to temporary Git fixtures, and the live prompt's own
        /// test is the opt-in `prompt.test.ts` run by `just test-prompts`.
        #[test]
        fn notes_adapter_suite_reads_no_repository_file() {
            let suite = read(".github/actions/draft-release-notes/notes.test.ts");
            assert!(!suite.contains("import.meta.url"), "notes.test.ts resolves a path in the repository");
            let recipes = read("justfile");
            assert!(recipes.contains(".github/actions/draft-release-notes/prompt.test.ts"), "`just test-prompts` runs the opt-in prompt test");
        }
        $(
            #[test]
            fn $name() {
                run_notes_group(
                    &repo_root().join(".github/actions/draft-release-notes/notes.test.ts"),
                    &[
                        repo_root().join(".github/actions/draft-release-notes/notes.ts"),
                        repo_root().join(".github/lib/strict-json/loader.ts"),
                        repo_root().join(".github/lib/strict-json/json.ts"),
                    ],
                    $group,
                );
            }
        )*
    };
}

notes_adapter_groups! {
    release_notes_drafting: "draft";
    release_notes_reply_validation: "reply validation";
    release_notes_input_confinement: "input confinement";
    release_notes_report_loader: "report loader";
    release_notes_splice: "splice";
    release_notes_command_line: "command line";
}

const REVIEWED_RELEASE_CASES: &[&str] = &[
    "protected_draft_is_idempotent_and_checks_main_after_readiness",
    "draft_notes_documents_fall_back_on_every_malformed_shape",
    "draft_body_names_sources_and_caps_copies",
];

#[test]
fn release_path_stages_and_recovers_reviewed_drafts() {
    run_release_path_cases(
        &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
        &[repo_root().join("scripts/ci/release_path.py")],
        REVIEWED_RELEASE_CASES,
    );
}

// The draft lifecycle around a moving main and a lost record, and the
// accepted Release PR at publication: its commit and changelog are what is
// tagged and published. One test per case, each with its own Git fixture.
const RELEASE_HANDOFF_CASES: &[&str] = &[
    "protected_draft_is_closed_when_main_moves_during_or_after_its_write",
    "protected_draft_without_its_record_is_replaced_on_rerun",
    "accepted_release_tags_its_commit_with_the_authors_changelog_section",
    "accepted_release_refuses_a_changed_selection_tag_or_comparison_before_any_write",
    "accepted_release_is_refused_when_the_evidence_at_its_base_no_longer_qualifies",
    "accepted_release_resumes_after_its_first_tag_with_the_accepted_notes",
    "admission_publishes_only_a_merged_conforming_release",
];
const _: () = assert!(RELEASE_HANDOFF_CASES.len() == 7);

macro_rules! release_handoff_tests {
    ($($name:ident: $index:literal;)*) => {$(
        #[test]
        fn $name() {
            run_release_path_cases(
                &repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"),
                &[repo_root().join("scripts/ci/release_path.py")],
                &[RELEASE_HANDOFF_CASES[$index]],
            );
        }
    )*};
}

release_handoff_tests! {
    release_draft_is_closed_when_main_moves_around_its_write: 0;
    release_draft_without_its_record_is_replaced_on_rerun: 1;
    accepted_release_is_tagged_at_its_commit_with_its_changelog_notes: 2;
    accepted_release_refuses_a_changed_selection_tag_or_comparison: 3;
    accepted_release_is_refused_when_the_evidence_at_its_base_no_longer_qualifies: 4;
    accepted_release_recovery_keeps_the_accepted_notes: 5;
    release_admission_publishes_only_a_merged_conforming_release: 6;
}

#[test]
fn release_path_case_groups_cover_every_driver_case() {
    let Some(python) = python_interpreter() else {
        eprintln!("no Python interpreter is available; skipping the release path driver");
        return;
    };
    let listing = Command::new(python)
        .arg(repo_root().join("tools/test-toolkit/tests/fixtures/release_path/driver.py"))
        .arg(repo_root())
        .arg("--list")
        .output()
        .expect("the probed interpreter runs");
    assert!(listing.status.success(), "{}", String::from_utf8_lossy(&listing.stderr));
    let mut listed: Vec<String> = String::from_utf8_lossy(&listing.stdout).lines().map(str::to_owned).collect();
    listed.sort();
    let mut grouped: Vec<String> = [
        RELEASE_SELECTION_CASES,
        RELEASE_REVISION_CASES,
        RELEASE_PUBLICATION_CASES,
        RELEASE_RECOVERY_CASES,
        RELEASE_REFUSAL_CASES,
        RELEASE_COMMAND_CASES,
        RELEASE_FIELD_CASES,
        RELEASE_CONFIG_CASES,
        RELEASE_FORGE_CASES,
        RELEASE_REMOTE_TAG_CASES,
        RELEASE_DRY_RUN_COMMAND_CASES,
        RELEASE_BOOTSTRAP_CASES,
        REVIEWED_RELEASE_CASES,
        RELEASE_HANDOFF_CASES,
    ]
    .concat()
    .into_iter()
    .map(str::to_owned)
    .collect();
    grouped.sort();
    assert_eq!(listed, grouped, "every driver case must run in exactly one group");
}

// --- D14: scheduled automation is separate and bounded ------------------------

#[test]
fn scheduled_workflows_are_operationally_distinct() {
    const SCHEDULED: [&str; 2] = ["fuzz-nightly.yml", "maintenance-audit.yml"];

    let mut names: Vec<String> = Vec::new();
    let mut crons: Vec<String> = Vec::new();
    for file in SCHEDULED {
        let source = workflow(file);
        let name = source
            .lines()
            .find_map(|line| line.strip_prefix("name: "))
            .unwrap_or_else(|| panic!("{file} must declare a workflow name"))
            .to_string();
        assert!(
            !names.contains(&name),
            "{file}: workflow name `{name}` is not unique"
        );
        names.push(name);

        for line in source.lines() {
            if let Some(cron) = line.trim().strip_prefix("- cron: ") {
                let cron = cron.split('#').next().unwrap_or(cron).trim().to_string();
                assert!(
                    !crons.contains(&cron),
                    "{file}: schedule slot {cron} collides with another scheduled workflow"
                );
                crons.push(cron);
            }
        }
    }
    assert_eq!(
        crons.len(),
        SCHEDULED.len(),
        "each scheduled workflow must own exactly one schedule slot"
    );
}

#[test]
fn maintenance_audit_reports_without_changing_anything() {
    let audit = workflow("maintenance-audit.yml");
    assert!(
        audit.contains("schedule:") && audit.contains("workflow_dispatch"),
        "the maintenance audit must be scheduled and manually dispatchable"
    );
    assert!(
        audit.contains("permissions:") && audit.contains("contents: read"),
        "the audit must hold read-only permissions — it never writes to the repository"
    );
    for forbidden in ["git commit", "git push", "create-pull-request", "peter-evans"] {
        assert!(
            !audit.contains(forbidden),
            "the maintenance audit must not change the repository (found `{forbidden}`)"
        );
    }
    for authority in ["rust-toolchain.toml", ".github/kache-min-version", "nextest"] {
        assert!(
            audit.contains(authority),
            "the audit must cover the pinned authority `{authority}`"
        );
    }
}

// --- environment is not os ----------------------------------------------------

/// Every test job stamps its result identity. The package half comes from the
/// recipe argument; the environment comes from `BISCUIT_CI_ENVIRONMENT`.
#[test]
fn every_test_tier_stamps_its_environment_identity() {
    for (file, expected_jobs) in [("_package-ci.yml", 1), ("_wsl-ci.yml", 1)] {
        let source = workflow(file);
        let mut stamped = 0;
        for job in jobs(&source) {
            if !job.contains("BISCUIT_CI_ENVIRONMENT") {
                continue;
            }
            stamped += 1;
        }
        assert!(
            stamped >= expected_jobs,
            "{file}: every job that runs tests must stamp BISCUIT_CI_ENVIRONMENT (found {stamped})"
        );
    }
}

#[test]
fn wsl_is_an_environment_and_never_a_runner_label() {
    // A WSL job runs on `windows-latest` and executes through `wsl-bash`. If it
    // shared the native matrix, every `runner.os == 'Windows'` branch — native
    // packages, paths, shells, cache keys, artifact names — would apply to a
    // Linux guest. Isolation is structural, not by review.
    let package_ci = workflow("_package-ci.yml");
    assert!(
        package_ci.contains("_wsl-ci.yml"),
        "_package-ci.yml must delegate wsl2-ubuntu rather than host it"
    );
    for job in jobs(&package_ci) {
        if !(job.starts_with("  test:")
            || job.starts_with("  test-l2:")
            || job.starts_with("  test-browser:"))
        {
            continue;
        }
        // Comments explain the separation; only executable YAML can violate it.
        let executable: String = job
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !executable.contains("wsl"),
            "_package-ci.yml: wsl2-ubuntu must never enter a runs-on matrix"
        );
    }

    let wsl = workflow("_wsl-ci.yml");
    assert!(
        wsl.contains("BISCUIT_CI_ENVIRONMENT: wsl2-ubuntu") && wsl.contains("runs-on: windows-latest"),
        "the WSL job runs on a Windows runner but MUST report the wsl2-ubuntu environment"
    );
    // WSLg (GUI, audio, clipboard, D-Bus) is WSL2-only. Under WSL1 the
    // capability-probing packages take their fallback branches, so a green WSL1
    // leg would misreport them for every real user.
    let executable: String = wsl
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !executable.contains("wsl-version:"),
        "no wsl-version pin: the action defaults to 2 and WSL1 is not an acceptable fallback"
    );
    assert!(
        wsl.contains("microsoft-standard-WSL2"),
        "the WSL job must verify it actually got WSL2 before reporting any result"
    );
    // The 9p boundary penalty, and where real WSL developers keep repositories.
    assert!(
        wsl.contains("git clone") && wsl.contains("env.GUEST_ROOT"),
        "the WSL job must check out onto ext4 at its own `GUEST_ROOT`"
    );
    // Relocation, not reconstruction. The guest used to recreate the producer's
    // literal checkout path because ~150 targets read the compile-time
    // `CARGO_MANIFEST_DIR`; those are gone, and reintroducing the derivation
    // would hide the next one that comes back.
    assert!(
        !wsl.contains("producer_workspace"),
        "the WSL guest path must not be derived from the producer's workspace"
    );
    // Build once on Linux, run in the guest: no toolchain install, no compile,
    // and the SAME artifact the native Linux tiers consume.
    assert!(
        wsl.contains("--archive-file") && wsl.contains("--workspace-remap"),
        "the WSL leg must run from a nextest archive rather than compiling in the guest"
    );
    assert!(
        !executable.contains("cargo nextest archive") && !executable.contains("cargo build"),
        "the WSL workflow must produce nothing: its archive comes from the run's Linux owner"
    );
    assert!(
        !wsl.contains("sh.rustup.rs"),
        "the WSL guest must not install a Rust toolchain"
    );
}

#[test]
fn wsl_provisioning_retries_with_a_delay_and_the_test_step_never_does() {
    // Measured: `Vampire/setup-wsl@v7` already retries internally, and a retry
    // with no delay re-asks a throttle that has not moved, so the delay is the
    // load-bearing part of this guard, not the second attempt.
    let wsl = workflow("_wsl-ci.yml");
    assert_eq!(
        wsl.matches("uses: Vampire/setup-wsl@v7").count(),
        2,
        "provisioning must get exactly one bounded retry — unbounded retries turn a \
         dead runner into a long timeout instead of a fast red cell"
    );
    // Without `continue-on-error` on the first attempt the job dies there and the
    // second is unreachable, which is a retry that never runs.
    assert!(
        wsl.contains("id: provision\n        continue-on-error: true"),
        "the first provisioning attempt must be non-fatal, or the retry is dead code"
    );
    assert!(
        wsl.contains("if: ${{ steps.provision.outcome == 'failure' }}\n        shell: bash")
            && wsl.contains("run: sleep 90"),
        "a delay must separate the two attempts; the action's own retry has none"
    );
    // The second attempt is NOT continue-on-error: a guest that cannot be
    // provisioned twice has to turn the cell red.
    let retry = wsl
        .split("- name: Provision the WSL2 guest (second attempt)")
        .nth(1)
        .expect("_wsl-ci.yml must define a second provisioning attempt");
    let retry = &retry[..retry.find("\n      - name:").unwrap_or(retry.len())];
    assert!(
        !retry.contains("continue-on-error"),
        "a guest that fails to provision twice must still fail the job"
    );

    // The whole point of bounding the retry to provisioning: a retried TEST step
    // turns a timeout or a killed guest into something that eventually looks
    // healthy, which is the exact failure this pipeline exists to surface.
    let executable: String = wsl
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        executable.matches("just _test ").count() == 1,
        "the WSL test step must be invoked exactly once — a retried test hides a real failure"
    );
    let l1 = executable
        .split("id: l1")
        .nth(1)
        .expect("_wsl-ci.yml must define the L1 test step");
    let l1 = &l1[..l1.find("\n      - name:").unwrap_or(l1.len())];
    // Never retried and visible on the job. The status artifact independently
    // preserves the cell-level diagnosis.
    assert!(
        !l1.contains("continue-on-error"),
        "the L1 test step must fail its producer visibly"
    );
}

#[test]
fn a_failed_wsl_guest_leaves_evidence_of_which_backing_store_ran_out() {
    // Confirmed: extraction exhausts the WINDOWS RUNNER's disk. The host census
    // is the load-bearing measurement AND has to precede extraction — a
    // post-mortem cannot run on a dead runner.
    let wsl = workflow("_wsl-ci.yml");
    let host_census = wsl
        .find("- name: Census the Windows host before extraction")
        .expect("_wsl-ci.yml must measure host headroom before extraction");
    let extraction = wsl
        .find("- name: Run Level 1 tests from the archive")
        .expect("_wsl-ci.yml must define the L1 test step");
    assert!(
        host_census < extraction,
        "the host disk census must run BEFORE extraction"
    );
    let executable: String = wsl
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        executable.contains("findmnt -T"),
        "the census must name the FILESYSTEM behind /tmp"
    );
    assert!(
        executable.contains("dmesg -T"),
        "an OOM kill and an ext4 I/O error are recorded in the kernel log and nowhere else"
    );
    assert!(
        executable.contains("ext4.vhdx"),
        "the host post-mortem must size the VHDX and the volume it grows into"
    );
    assert!(
        executable.contains(r#""$workspace/wsl-diag/guest-resources.log""#),
        "the resource sampler must write across the 9p mount, not onto guest ext4"
    );
    for step in ["Collect guest diagnostics", "Collect host diagnostics"] {
        let block = wsl
            .split(&format!("- name: {step}"))
            .nth(1)
            .unwrap_or_else(|| panic!("_wsl-ci.yml must define `{step}`"));
        let block = &block[..block.find("\n      - name:").unwrap_or(block.len())];
        assert!(
            block.contains("continue-on-error: true"),
            "`{step}` must not be able to overwrite the tier's real outcome"
        );
    }
    assert!(
        !wsl.contains("name: status-${{ steps.cell.outputs.package }}-wsl-diag")
            && wsl.contains("name: wsl-diag-${{ steps.cell.outputs.package }}-wsl2-ubuntu"),
        "the diagnostic artifact must use a prefix ci-rollup does not walk"
    );
}

#[test]
fn artifact_names_carry_the_environment_not_the_runner_label() {
    // `junit-<package>-L1-windows-latest-*` and
    // `junit-<package>-L1-wsl2-ubuntu-*` are two different cells produced on the
    // same runner label. Keying the artifact to the label would merge them.
    // The names are derived ONCE, by the cell reader, from the cell key the
    // row names — which is what makes "the environment, never the runner
    // label" true by construction rather than by five careful spellings.
    let reader = read("scripts/ci/cell_contract.py");
    assert!(
        reader.contains(r#"f"junit-{row['package']}-{gate}-{row['environment']}""#),
        "the JUnit artifact must be keyed by package, gate, and ENVIRONMENT"
    );
    assert!(
        reader.contains(r#"f"completion-{row['package']}-{gate}-{row['environment']}""#),
        "so must the completion record"
    );
    assert!(
        !reader.contains("row['runner']}\""),
        "no result identity may carry the runner label: `windows-latest` hosts \
         both the native Windows cell and the wsl2-ubuntu guest"
    );
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        let source = workflow(file);
        assert!(
            source.contains("name: ${{ steps.cell.outputs.junit_artifact }}")
                && source.contains("name: ${{ steps.cell.outputs.status_artifact }}")
                && source.contains("name: ${{ steps.cell.outputs.completion_artifact }}"),
            "{file}: every producer publishes the names the cell reader derived"
        );
    }
}

#[test]
fn l2_runs_on_every_environment_with_a_provisioned_backend() {
    // tmux is the only backend headless CI can host, and it installs on BOTH
    // Linux (apt) and macOS (brew) — so L2 is a matrix, not a hardcoded ubuntu
    // leg. `tmux -V` needs no server, display, or pane, so verification takes no
    // focus; CI must never steal focus.
    let package_ci = workflow("_package-ci.yml");
    assert!(
        package_ci.contains("brew install tmux") && package_ci.contains("apt-get install -y tmux"),
        "the L2 job must provision tmux on both macOS and Linux"
    );
    // The planner decides where an L2 cell exists at all — package policy
    // crossed with the environment capability table — and emits one row for
    // each. The workflow provisions on exactly those rows and nowhere else.
    let test_job = job_block("_package-ci.yml", "  test:");
    for step in ["Provision and verify the tmux backend", "Report L2 backend coverage"] {
        let block = test_job
            .split(&format!("- name: {step}"))
            .nth(1)
            .unwrap_or_else(|| panic!("_package-ci.yml must define `{step}`"));
        let block = &block[..block.find("\n      - name:").unwrap_or(block.len())];
        assert!(
            block.contains("if: ${{ matrix.gate == 'L2' }}"),
            "`{step}` belongs to the L2 rows alone"
        );
    }
    assert!(
        package_ci.contains("Report L2 backend coverage")
            && package_ci.contains("CI is truthy"),
        "the L2 job must report which declared backends were reachable and which skipped"
    );

    // An unhostable L2 capability is a governed POLICY GAP in environments.json,
    // never a green `0 run / N skipped` cell.
    let environments = read(".github/ci/environments.json");
    assert!(
        environments.contains("\"tmux\": {") && environments.contains("POLICY GAP"),
        "an unhostable L2 tier must be governed as a policy gap"
    );
}

/// A `requires-toolchain` suite (`repo-deps`, `test-toolkit`) drives `cargo`
/// and `rustc` itself, but its binaries arrive in an archive that brings no
/// toolchain. On run 35326800778 the hosted consumer's rustup proxy installed
/// the pin from inside the first tests to reach it, concurrently, and the race
/// corrupted the download directory. The pin is installed once, up front, on
/// exactly the cells whose package declares it and whose environment has
/// `cargo_toolchain`.
#[test]
fn a_declared_toolchain_requirement_is_provisioned_once_before_the_suite_runs() {
    let policy = read("ci-planner/lib/src/policy/package.rs");
    assert!(
        policy.contains(r#"record.insert("requires_toolchain", field("requires-toolchain", Json::Bool(false)));"#),
        "the plan's package record must carry the `requires-toolchain` declaration"
    );

    // The decision stays the planner's; the reader hands it to the job as one
    // resolved flag, so the workflow carries no capability table of its own.
    let reader = read("scripts/ci/cell_contract.py");
    assert!(
        reader.contains(r#"capability(environment, "cargo_toolchain")"#),
        "the cell reader must cross `requires-toolchain` with the environment's \
         declared capability, from the plan"
    );

    let test_job = job_block("_package-ci.yml", "  test:");
    let all = steps(&test_job);
    let step = step_named(&all, "Set up the pinned Rust toolchain")
        .expect("the L1 consumer must provision the pinned toolchain in a named step");
    assert!(
        step.contains("if: ${{ steps.cell.outputs.requires_toolchain == 'true' }}"),
        "the toolchain step must gate on the plan's answer, never on a runner label"
    );
    assert!(
        step.contains("run: rustup show"),
        "the step installs the pin `rust-toolchain.toml` names, nothing else"
    );
    let index = |name: &str| {
        all.iter()
            .position(|step| step.starts_with(&format!("      - name: {name}\n")))
            .unwrap_or_else(|| panic!("the test job must define the `{name}` step"))
    };
    assert!(
        index("Set up the pinned Rust toolchain") < index("Run planned tests"),
        "the toolchain must be provisioned before the suite starts, not repaired after"
    );
    assert!(
        index("Set up the pinned Rust toolchain") < index("List this cell's expected tests"),
        "listing RUNS each test binary, so it needs the same provisioning the gate does"
    );
    assert_eq!(
        all.iter().filter(|step| step.contains("rustup")).count(),
        1,
        "no other step in the consumer may touch rustup: a second one would be a toolchain \
         the recipe could compile a replacement with"
    );
}

#[test]
fn a_declared_node_capability_is_provisioned_verified_and_hard_required() {
    // `homelab-server`'s canonical L1 runs a Vue + Vitest + jsdom companion
    // suite after its Rust tests. pnpm exists on no runner image, so the suite
    // must be provisioned on the declared leg and hard-required there.
    let environments = read(".github/ci/environments.json");
    assert!(
        environments.contains("\"node_pnpm\": true"),
        "environments.json must record a node-pnpm-capable environment"
    );

    let policy = read("ci-planner/lib/src/selection/cells.rs");
    assert!(
        policy.contains(r#"capability(entry, "node_pnpm")"#),
        "the planner must derive node environments from the capability table"
    );

    assert!(
        policy.contains("\"requires_node\""),
        "the planner must resolve the capability per CELL, so a consumer reads \
         one answer instead of re-crossing the table"
    );

    let test_job = job_block("_package-ci.yml", "  test:");
    // Gated on the PLAN's answer, never on a runner label written into the YAML.
    assert_eq!(
        test_job
            .matches("if: ${{ steps.cell.outputs.requires_node == 'true' }}")
            .count(),
        4,
        "pnpm setup, Node setup, the verification step, and the workspace install must each \
         gate on the declared capability"
    );
    assert!(
        test_job.contains("- name: Verify the pnpm toolchain") && test_job.contains("pnpm --version"),
        "a declared node capability must be verified reachable in its own named step"
    );
    // A toolchain on PATH is not a runnable suite. `tsc` and `vitest` resolve
    // through `node_modules`, so a companion whose recipe calls `pnpm` directly
    // dies on a missing binary without this — which is how
    // `test-audit-typecheck` failed once the suites moved onto the registry,
    // away from a job whose own step paired the install with the command.
    assert!(
        test_job.contains("- name: Install workspace Node dependencies")
            && test_job.contains("pnpm install --frozen-lockfile"),
        "a declared node capability must install the workspace lockfile before any suite runs"
    );
    assert!(
        test_job.contains(
            "BISCUIT_FRONTEND_REQUIRED: ${{ steps.cell.outputs.requires_node == 'true' && '1' || '' }}"
        ),
        "the cell that declared the capability must hard-require it through the recipe too"
    );

    // AC13: the declared companion suites are invoked, not dropped. Which
    // suites those are is the registry's answer (spec section 3: validate
    // identities and owners, not shell-command strings), so what this pins is
    // that the job runs the registry-driven runner for its own cell.
    assert!(
        test_job.contains("scripts/ci/companion_suites.py")
            && test_job.contains(r#"--gate "$GATE""#)
            && test_job.contains(r#"--environment "$ENVIRONMENT""#),
        "the declared companion suites must execute, resolved against the \
         registry for THIS cell's environment"
    );
    // Its producer status downgrades a green Rust JUnit report on failure (R12).
    // Comment lines are excluded: a YAML comment mentioning the mechanism must
    // not satisfy the guard.
    let status_step = job_block("_package-ci.yml", "  test:")
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .any(|line| line.contains("COMPANION") && line.contains("failure"));
    assert!(
        status_step,
        "a failed companion suite must reach the producer status and downgrade the cell"
    );

    // The recipe self-gates and is identical on every environment — the skip is
    // LOUD and non-fatal off the declared leg, fatal on it.
    let recipe = read("homelab/justfile");
    assert!(
        recipe.contains("FRONTEND TEST SUITE DID NOT RUN"),
        "a missing pnpm must announce that the suite did not run; a silent skip is what produced \
         the PASS-over-a-failed-job cell"
    );
    assert!(
        recipe.contains(r#"if [ -n "${BISCUIT_FRONTEND_REQUIRED:-}" ]; then"#)
            && recipe.contains("PROVISIONING FAILURE"),
        "the recipe must fail when the capability was declared and pnpm is still unreachable"
    );
}

#[test]
fn exclusions_are_owned_and_time_bounded() {
    // A non-gating package is never inferred from zero observed tests; it is
    // always an explicit, owned, dated record in its manifest (AC15).
    let policy = read("ci-planner/lib/src/policy.rs");
    assert!(
        policy.contains("pub fn validate_expiry(") && policy.contains("expired on"),
        "the planner must reject a lapsed exclusion or policy gap"
    );
    let policies = package_policies();
    let excluded: Vec<&serde_json::Value> = policies
        .iter()
        .filter(|policy| policy["gates"].as_bool() == Some(false))
        .collect();
    assert!(
        !excluded.is_empty(),
        "at least one package must declare a non-gating exclusion"
    );
    for policy in &excluded {
        assert!(
            policy["owner"].as_str().is_some_and(|owner| !owner.is_empty()),
            "an exclusion must name an owner: {}",
            policy["name"]
        );
        assert!(
            policy["reason"].as_str().is_some_and(|reason| !reason.is_empty()),
            "an exclusion must give a reason: {}",
            policy["name"]
        );
        assert!(
            policy["exclusion-class"].as_str().is_some(),
            "an exclusion must declare its class: {}",
            policy["name"]
        );
    }
    // The time-bounded zero-or-few-tests areas are now gating: they record
    // NOTHING TO RUN rather than holding an exclusion.
    for name in ["visualizer", "reaper", "agent-sandbox-cli", "tabby"] {
        let excluded = policies.iter().any(|policy| {
            policy["name"].as_str() == Some(name) && policy["gates"].as_bool() == Some(false)
        });
        assert!(
            !excluded,
            "{name} must be gating (records NOTHING TO RUN), not excluded merely for having zero tests"
        );
    }
}

// --- the single required check: ci-gate ---------------------------------------

/// Every producer job, paired with the `job:` value its status artifact
/// carries. The native test job covers L1, L2, and browser in one row set, so
/// its gate is the ROW's — which is exactly the identity `ci-rollup` keys on.
const PRODUCER_STATUS: [(&str, &str, &str); 4] = [
    ("_package-ci.yml", "  check:", "JOB: check"),
    ("_package-ci.yml", "  test:", "JOB: ${{ matrix.gate }}"),
    ("_package-ci.yml", "  lint:", "JOB: lint"),
    ("_wsl-ci.yml", "  wsl:", "JOB: L1"),
];

#[test]
fn every_producer_job_emits_an_explicit_status_artifact() {
    // A failed or cancelled producer must be able neither to prevent the
    // verdict from running nor to be silently read as a pass. An explicit
    // status artifact carrying {package, job, environment, result} is the only
    // durable evidence that job existed.
    for (file, header, job_value) in PRODUCER_STATUS {
        let name = header.trim();
        let block = job_block(file, header);
        assert!(
            block.contains("name: Record producer status"),
            "{file}: `{name}` must record its own conclusion"
        );
        assert!(
            block.contains("JOB_STATUS: ${{ job.status }}"),
            "{file}: `{name}` must read GitHub's own job status — the fold that turns a \
             failed gate command into `result: failure` starts from it"
        );
        assert!(
            block.contains(job_value),
            "{file}: `{name}` must publish `{job_value}` — ci-rollup reads `job` as a tier"
        );
        assert!(
            block.contains("name: ${{ steps.cell.outputs.status_artifact }}"),
            "{file}: `{name}` must upload the status artifact the cell reader named"
        );

        // `always()`, not `!cancelled()` and not the default: the whole point is
        // that a FAILED job still reports itself. The upload also needs the
        // contract's name, so it skips only when the contract never resolved.
        let tail = &block[block
            .find("name: Record producer status")
            .expect("checked above")..];
        assert_eq!(
            tail.matches("if: ${{ always() }}").count(),
            1,
            "{file}: `{name}` must guard the status write with always()"
        );
        // The binding step shares this guard, so read the upload step's own.
        let upload = &tail[tail
            .find("name: Upload producer status")
            .unwrap_or_else(|| panic!("{file}: `{name}` must upload its producer status"))..];
        let upload = &upload[..upload[1..].find("- name:").map_or(upload.len(), |end| end + 1)];
        assert!(
            upload.contains("if: ${{ always() && steps.cell.outputs.status_artifact != '' }}"),
            "{file}: `{name}` must guard the status upload with always() and a named artifact"
        );
    }
}

// --- truthful producers and retained cell evidence ---------------------------

/// Every gate-command step, as `(file, job header, step id, step name)`. A
/// gate command is a test, lint, or compile command whose failure must fail the
/// producer while its status artifact retains the cell-level diagnosis.
const GATE_STEPS: [(&str, &str, &str, &str); 8] = [
    ("_package-ci.yml", "  check:", "check", "Check compilation of declared targets"),
    ("_package-ci.yml", "  check:", "dependents", "Compile unchanged dependents"),
    ("_package-ci.yml", "  test:", "gate", "Run planned tests"),
    ("_package-ci.yml", "  test:", "companion", "Run companion test suites"),
    ("_package-ci.yml", "  lint:", "clippy", "Lint source"),
    ("_package-ci.yml", "  lint:", "zed", "Verify the Zed extension package"),
    ("_package-ci.yml", "  lint:", "companion", "Run companion lint suites"),
    ("_wsl-ci.yml", "  wsl:", "l1", "Run Level 1 tests from the archive"),
];

/// The steps of a job block, each as its own text (comments between steps
/// dropped, comments inside a step kept).
fn steps(job: &str) -> Vec<String> {
    let body = match job.split_once("    steps:\n") {
        Some((_, body)) => body,
        None => return Vec::new(),
    };
    let mut steps: Vec<String> = Vec::new();
    for line in body.lines() {
        if line.starts_with("      - ") {
            steps.push(String::new());
        } else if line.starts_with("      #") || steps.is_empty() {
            continue;
        }
        if let Some(step) = steps.last_mut() {
            step.push_str(line);
            step.push('\n');
        }
    }
    steps
}

fn step_named<'a>(steps: &'a [String], name: &str) -> Option<&'a String> {
    steps
        .iter()
        .find(|step| step.starts_with(&format!("      - name: {name}\n")))
}

fn step_with_id<'a>(steps: &'a [String], id: &str) -> Option<&'a String> {
    steps
        .iter()
        .find(|step| step.contains(&format!("\n        id: {id}\n")))
}

fn step_name(step: &str) -> String {
    step.lines()
        .next()
        .unwrap_or("")
        .trim_start_matches("      - name: ")
        .to_owned()
}

/// The `KEY: value` entries of a step's `env:` block.
fn step_env(step: &str) -> Vec<(String, String)> {
    let Some((_, rest)) = step.split_once("\n        env:\n") else {
        return Vec::new();
    };
    rest.lines()
        .take_while(|line| line.starts_with("          "))
        .filter(|line| !line.trim_start().starts_with('#'))
        .filter_map(|line| line.trim().split_once(": "))
        .map(|(key, value)| (key.to_owned(), value.to_owned()))
        .collect()
}

/// A step's `run: |` script, dedented to what the runner executes.
fn step_script(step: &str) -> String {
    let (_, rest) = step
        .split_once("\n        run: |\n")
        .expect("the step must carry a block-scalar run script");
    rest.lines()
        .take_while(|line| line.is_empty() || line.starts_with("          "))
        .map(|line| line.get(10..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A failed test, lint, or compile command must be visible as a failed producer
/// job. Its status artifact still records the same failed cell so the area
/// coverage audit can render the precise package/environment/tier diagnosis.
#[test]
fn a_failed_gate_command_fails_its_producer_and_is_still_reported() {
    for (file, header, id, name) in GATE_STEPS {
        let job = job_block(file, header);
        let steps = steps(&job);
        let gate = step_with_id(&steps, id)
            .unwrap_or_else(|| panic!("{file}: `{}` must carry the `{id}` gate step", header.trim()));
        assert_eq!(
            step_name(gate),
            name,
            "{file}: the `{id}` step must be the `{name}` gate command"
        );
        assert!(
            !executable_lines(gate).contains("\n        continue-on-error: true\n"),
            "{file}: `{name}` must fail its producer visibly; fail-fast:false preserves the \
             other unevidenced matrix cells"
        );

        let status = step_named(&steps, "Record producer status")
            .unwrap_or_else(|| panic!("{file}: `{}` must record its producer status", header.trim()));
        let env = step_env(status);
        assert!(
            env.iter()
                .any(|(_, value)| value.contains(&format!("steps.{id}.outcome"))),
            "{file}: the status step of `{}` must read `steps.{id}.outcome` — a gate outcome \
             that never reaches the status artifact is a failure the rollup cannot see",
            header.trim()
        );
        assert!(
            env.iter()
                .any(|(key, value)| key == "JOB_STATUS" && value == "${{ job.status }}"),
            "{file}: the status step must still read `job.status` as JOB_STATUS, so setup, \
             upload, and cancellation failures are reported unchanged"
        );
        assert!(
            !env.iter().any(|(key, _)| key == "RESULT"),
            "{file}: `result` is folded from JOB_STATUS and the gate outcomes, never taken \
             from `job.status` alone"
        );
        let script = step_script(status);
        assert!(
            script.contains("result=failure"),
            "{file}: the status step must retain a defensive failed-gate fold so the \
             artifact cannot claim success if job.status is observed during always()"
        );
    }
}

/// Only bounded recovery and diagnostic steps may ignore an error. Gate,
/// setup, staging, and upload failures must remain producer failures.
#[test]
fn only_recovery_and_diagnostic_steps_ignore_errors() {
    let normalized = |file: &str, header: &str| -> Vec<String> {
        steps(&job_block(file, header))
            .iter()
            .filter(|step| executable_lines(step).contains("continue-on-error: true"))
            .map(|step| step_name(step))
            .collect()
    };
    // The Phase 1 compiler-work measurement is the one advisory pair in these
    // jobs. It publishes a baseline, not a result: a counter that failed to
    // build or a measurement artifact that failed to upload must leave the
    // cell's outcome exactly as the gate command decided it.
    let measurement = vec![
        "Report compiler work".to_owned(),
        "Upload the compiler-work measurement".to_owned(),
    ];
    // The proof-mode capture is advisory the same way: a client that cannot
    // be set up or a capture that cannot begin records no proof, and never
    // changes the verdict the gate decided.
    let capture = vec!["Set up the evidence client".to_owned(), "Begin this cell's attempt capture".to_owned()];
    // `check` and `lint` are measured too, from Phase 5: each is its own
    // compile configuration, and the same advisory pair carries it. Their
    // attempt-proof recorder is advisory; its upload is not.
    for header in ["  check:", "  lint:"] {
        assert_eq!(
            normalized("_package-ci.yml", header),
            [capture.clone(), measurement.clone(), vec!["Record this cell's attempt proof".to_owned()]].concat(),
            "_package-ci.yml: `{}` may hide the capture, the measurement steps, and the proof recorder, \
             and nothing else",
            header.trim()
        );
    }
    // The test job also hides the scheduled observation recorder: it must
    // never change a cell's verdict, and it refuses (with an annotation) rather
    // than invent proof. Its upload is NOT hidden: a lost observation is a
    // failed producer.
    // It also tolerates its build-status download, and only that download: an
    // absent status is what the following check reports as an unknown outcome.
    assert_eq!(
        normalized("_package-ci.yml", "  test:"),
        [
            vec!["Download this cell's build status".to_owned()],
            capture,
            measurement.clone(),
            vec![
                "Record this cell's observation".to_owned(),
                "Record this cell's observation with its attempt proof".to_owned(),
            ],
        ]
        .concat(),
        "_package-ci.yml: `test` may hide the build-status download, the capture, the measurement \
         steps, and the two observation recorders only"
    );
    // `ci.yml`'s build owner hides nothing: a failed produce, a failed upload,
    // and a lost runner must all reach the fold and the dependent cells.
    assert_eq!(
        normalized("ci.yml", "  build:"),
        Vec::<String>::new(),
        "ci.yml: the build owner may not hide any step failure"
    );
    // The WSL leg ignores only its build-status download (the check after it
    // reports an absent status), its first provisioning attempt (so the bounded
    // retry is reachable), and diagnostics that must not overwrite a test result.
    assert_eq!(
        normalized("_wsl-ci.yml", "  wsl:"),
        vec![
            "Download this cell's build status",
            "Provision the WSL2 guest",
            "Census the Windows host before extraction",
            "Install the evidence client in the guest",
            "Begin this cell's attempt capture in the guest",
            "Collect guest diagnostics",
            "Collect host diagnostics",
            "Record this cell's observation",
            "Record this cell's observation in the guest",
        ],
        "_wsl-ci.yml: `wsl` may ignore only the build-status download, the first \
         provisioning attempt, diagnostics, the proof-mode capture, and the two \
         observation recorders — never tests, staging, or upload"
    );
    // The audit tool's own exit 2 is normalized so its enforcement step can
    // explain a coverage block; `package-ci` is a `uses:` job with no steps.
    assert!(normalized("_area-ci.yml", "  package-ci:").is_empty());
    assert_eq!(
        normalized("_area-ci.yml", "  coverage-audit:"),
        vec!["Roll up this area's cells"],
        "_area-ci.yml: `coverage-audit` may normalize only grid rendering, never enforcement"
    );
}

/// GitHub rejects `continue-on-error` on a `uses:` job, and even if it did not,
/// it would hide a called workflow's setup failures from the fold. The
/// normalization lives at the STEP level for that reason; no caller may try
/// to do it at the job level.
#[test]
fn no_reusable_workflow_call_is_advisory() {
    for file in READER_FACING_WORKFLOWS {
        for block in jobs(&workflow(file)) {
            let executable = executable_lines(&block);
            if !executable.contains("uses: ./.github/workflows/") {
                continue;
            }
            assert!(
                !executable.contains("\n    continue-on-error"),
                "{file}: `{}` calls a reusable workflow and must not be advisory",
                block.lines().next().unwrap_or("").trim()
            );
        }
    }
}

/// One real execution of the Lint step body.
#[cfg(unix)]
struct LintStepRun {
    exit_code: Option<i32>,
    /// The value the step published for `duration_s`, empty when it published
    /// the key with no measurement.
    duration_s: String,
    context: String,
}

/// The host's `bash`, resolved absolutely: one Lint-step case hands the script
/// a `PATH` stripped down to the fixture's stubs, and which shell interprets
/// the body must not depend on that.
#[cfg(unix)]
fn host_bash() -> PathBuf {
    let located = Command::new("sh")
        .arg("-c")
        .arg("command -v bash")
        .output()
        .expect("`sh` must be runnable");
    assert!(located.status.success(), "the host must provide `bash`");
    PathBuf::from(String::from_utf8_lossy(&located.stdout).trim())
}

/// A `sitecustomize` that pins every clock the step's own script reads: the
/// first reading is an arbitrary origin and every later one is that origin plus
/// `BISCUIT_TEST_ELAPSED_NS`. Only calls made from the step's `__main__` are
/// faked, so the standard library's own timing inside `subprocess` keeps the
/// real clock.
#[cfg(unix)]
const FAKE_CLOCK_SITECUSTOMIZE: &str = r#"import os
import sys
import time

_ORIGIN_NS = 7_000_000_000
_ELAPSED_NS = int(os.environ["BISCUIT_TEST_ELAPSED_NS"])
_calls = []


def _fake(real, scale):
    def reading():
        if sys._getframe(1).f_globals.get("__name__") != "__main__":
            return real()
        ns = _ORIGIN_NS + (_ELAPSED_NS if _calls else 0)
        _calls.append(ns)
        return ns if scale is None else ns / scale

    return reading


for _name, _scale in [
    ("monotonic", 1e9),
    ("perf_counter", 1e9),
    ("monotonic_ns", None),
    ("perf_counter_ns", None),
]:
    setattr(time, _name, _fake(getattr(time, _name), _scale))
"#;

/// Runs the real Lint step body with `just` stubbed to exit `just_exit`.
///
/// `python3_visible` chooses between a `PATH` carrying the host's interpreters
/// and one holding only the fixture's stubs, which reaches the
/// no-interpreter case without uninstalling anything. `elapsed_ns`, when set,
/// replaces the step's clock with [`FAKE_CLOCK_SITECUSTOMIZE`], so the published
/// value is a function of the input rather than of how fast the host ran.
#[cfg(unix)]
fn run_lint_step(
    script: &str,
    just_exit: i32,
    python3_visible: bool,
    elapsed_ns: Option<u64>,
) -> LintStepRun {
    use std::os::unix::fs::PermissionsExt;

    let temp = tempfile::tempdir().expect("temp dir");
    let bin = temp.path().join("bin");
    fs::create_dir(&bin).expect("the stub directory is created");
    let site = temp.path().join("site");
    fs::create_dir(&site).expect("the sitecustomize directory is created");
    fs::write(site.join("sitecustomize.py"), FAKE_CLOCK_SITECUSTOMIZE)
        .expect("the fake clock is written");
    let stub = bin.join("just");
    fs::write(&stub, format!("#!/bin/sh\nexit {just_exit}\n")).expect("the `just` stub is written");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("the stub is executable");
    let github_output = temp.path().join("github-output");
    fs::write(&github_output, "").expect("the step output file exists");

    let path = if python3_visible {
        format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default())
    } else {
        bin.display().to_string()
    };
    let mut command = Command::new(host_bash());
    command
        .arg("-c")
        .arg(script)
        .env_clear()
        .env("PATH", path)
        .env("GITHUB_OUTPUT", &github_output);
    if let Some(elapsed_ns) = elapsed_ns {
        command
            .env("PYTHONPATH", &site)
            .env("BISCUIT_TEST_ELAPSED_NS", elapsed_ns.to_string());
    }
    let output = command.output().expect("bash must be runnable");

    let written = fs::read_to_string(&github_output).expect("the step output is readable");
    let context = format!(
        "`just` stub exiting {just_exit}, python3 {}; wrote {written:?}\n{}\n{}",
        if python3_visible { "visible" } else { "hidden" },
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    let duration_s = written
        .trim()
        .strip_prefix("duration_s=")
        .unwrap_or_else(|| panic!("the lint step must publish `duration_s`; {context}"))
        .to_owned();
    LintStepRun { exit_code: output.status.code(), duration_s, context }
}

/// The interpolated Lint step body, as the runner hands it to Bash.
#[cfg(unix)]
fn lint_step_script() -> String {
    let job = job_block("_package-ci.yml", "  lint:");
    let steps = steps(&job);
    let lint = step_with_id(&steps, "clippy")
        .expect("_package-ci.yml: `lint` must carry the `clippy` gate step");
    step_script(lint).replace("${{ matrix.package }}", "queue")
}

/// AC13: the lint step must MEASURE a command that finishes in under a second
/// rather than recording the `0` an absent measurement is reported as, and the
/// timing must never decide the gate.
///
/// Run for real, with `just` stubbed — the case Bash's integer `SECONDS` wrote
/// `duration_s=0` for, which `ci-rollup` could not tell apart from a step that
/// never ran. The host's own `bash` executes the step body, so the portability
/// traps are part of the assertion rather than a CI-only surprise: macOS ships
/// Bash 3.2 (no `EPOCHREALTIME`) and BSD `date` has no `%N`.
///
/// A failing stub runs too, because a step that owns the timing can swallow the
/// child's status: a failing lint must exit with the child's code AND still
/// publish its duration. The success case repeats because a clock read in two
/// processes is only *usually* ordered — review 3 of
/// `fixes/2026-09-13-cicd-redundancies` saw the two-interpreter form publish
/// `duration_s=-0.001`, so a single sample can pass by luck. The exact
/// publication of short durations is pinned by
/// `the_lint_step_publishes_a_short_measured_duration_as_positive`, which fakes
/// the clock; this test runs the real one.
#[cfg(unix)]
#[test]
fn the_lint_step_measures_a_sub_second_command_instead_of_recording_zero() {
    let script = lint_step_script();

    for (just_exit, samples) in [(0, 8), (7, 1)] {
        for _ in 0..samples {
            let run = run_lint_step(&script, just_exit, true, None);
            assert_eq!(
                run.exit_code,
                Some(just_exit),
                "the lint step must exit with its gate's status, not the timing machinery's; {}",
                run.context
            );

            let recorded = &run.duration_s;
            let seconds: f64 = recorded.parse().unwrap_or_else(|error| {
                panic!("`duration_s={recorded}` must be a number: {error}; {}", run.context)
            });
            assert!(
                seconds.is_finite(),
                "the lint duration must be a finite measurement — NaN and infinity reach the \
                 artifact as values the report cannot rank; {}",
                run.context
            );
            assert!(
                seconds > 0.0,
                "a command that ran took a measurable, positive amount of time; two clock \
                 readings taken in separate interpreters subtract unrelated origins and can go \
                 backwards, and a sub-millisecond run must not round to zero; {}",
                run.context
            );
            assert!(
                recorded.contains('.'),
                "the lint duration must be fractional — an integer clock reports a fast command \
                 as `0`, which the report renders as `not recorded`; {}",
                run.context
            );
            assert!(
                seconds < 60.0,
                "the step must time the COMMAND, not the epoch; {}",
                run.context
            );
        }
    }
}

/// A positive measurement must never be published as the `0` that reads as no
/// measurement, however short the command was. The step's clock is pinned, so
/// each row is exact rather than a sample of the host's speed: a 400 ns
/// command once rounded to `0.0` at three decimals, and a command shorter
/// than the clock's resolution reads as no elapsed time at all, which is
/// published as the smallest positive unit (1 ns). Elapsed time and the
/// gate's exit status are independent, so every row runs a passing and a
/// failing `just`.
#[cfg(unix)]
#[test]
fn the_lint_step_publishes_a_short_measured_duration_as_positive() {
    let script = lint_step_script();

    for (elapsed_ns, expected) in [
        (400, "0.000000400"),
        (499_999, "0.000499999"),
        (0, "0.000000001"),
        (1_500_000_000, "1.500000000"),
    ] {
        for just_exit in [0, 7] {
            let run = run_lint_step(&script, just_exit, true, Some(elapsed_ns));
            assert_eq!(
                run.exit_code,
                Some(just_exit),
                "the lint step must exit with its gate's status; {}",
                run.context
            );
            assert_eq!(
                run.duration_s, expected,
                "{elapsed_ns} ns must be published exactly and never as zero; {}",
                run.context
            );
        }
    }
}

/// A measurement the step cannot take is an unavailable MEASUREMENT, never a
/// gate verdict: with no `python3` on `PATH` the step still runs `just _lint`,
/// still exits with its status, and publishes an EMPTY `duration_s` rather than
/// the `0` the report renders identically to a step that never ran.
#[cfg(unix)]
#[test]
fn the_lint_step_publishes_an_empty_duration_when_it_cannot_time_the_command() {
    let script = lint_step_script();

    for just_exit in [0, 7] {
        let run = run_lint_step(&script, just_exit, false, None);
        assert_eq!(
            run.exit_code,
            Some(just_exit),
            "an unavailable clock must not change the gate's status; {}",
            run.context
        );
        assert_eq!(
            run.duration_s, "",
            "an unavailable measurement is spelled as an empty `duration_s`; {}",
            run.context
        );
    }
}

/// The fold, run for real: each producer's status script is executed under
/// the job/gate outcome combinations its `always()` step may observe, and the
/// artifact it writes is read back. Unix only because the
/// scripts declare `shell: bash` and the assertion is about Bash semantics,
/// not about the host; `test-toolkit`'s own suite runs on Linux too.
#[cfg(unix)]
#[test]
fn the_status_fold_preserves_every_failure_shape() {
    /// (file, job header, principal gate step id)
    const PRODUCERS: [(&str, &str, &str); 5] = [
        ("_package-ci.yml", "  check:", "check"),
        ("_package-ci.yml", "  check:", "dependents"),
        ("_package-ci.yml", "  test:", "gate"),
        ("_package-ci.yml", "  lint:", "clippy"),
        ("_wsl-ci.yml", "  wsl:", "l1"),
    ];
    /// (job.status, principal gate outcome, companion outcome, expected result)
    const CASES: [(&str, &str, &str, &str); 6] = [
        ("success", "success", "success", "success"),
        // Defensive: even if job.status is sampled as healthy during always(),
        // the gate outcome keeps the cell failed.
        ("success", "failure", "success", "failure"),
        // A companion suite is a gate command too.
        ("success", "success", "failure", "failure"),
        // Setup failed before the gate ran: the job's own failure is reported.
        ("failure", "skipped", "skipped", "failure"),
        // The gate passed and a later upload failed: still the job's failure.
        ("failure", "success", "success", "failure"),
        ("cancelled", "cancelled", "cancelled", "cancelled"),
    ];

    for (file, header, gate_id) in PRODUCERS {
        let job = job_block(file, header);
        let steps = steps(&job);
        let status = step_named(&steps, "Record producer status").expect("checked elsewhere");
        let env = step_env(status);
        let script = step_script(status);
        let has_companion = env.iter().any(|(key, _)| key == "COMPANION");

        for (job_status, gate, companion, expected) in CASES {
            if companion == "failure" && !has_companion {
                continue;
            }
            let temp = tempfile::tempdir().expect("temp dir");
            let mut command = Command::new("bash");
            command
                .arg("-c")
                .arg(&script)
                .env_clear()
                .env("PATH", std::env::var("PATH").unwrap_or_default())
                .env("RUNNER_TEMP", temp.path());
            for (key, value) in &env {
                let resolved = if value.contains("job.status") {
                    job_status
                } else if value.contains(&format!("steps.{gate_id}.outcome")) {
                    gate
                } else if value.contains("steps.companion.outcome") {
                    companion
                } else if value.contains(".outputs.duration_s") {
                    // A measured command duration, not a step outcome. The
                    // status folds it as a number, so "success" would make the
                    // script die where the real runner would not.
                    "12"
                } else if value.contains("outputs.dependents")
                    || value.contains("outputs.companion_suites")
                {
                    // Both are JSON documents from the cell reader; an empty
                    // list is the case the fold under test is exercised against.
                    "[]"
                } else if value.contains("outputs.build_key")
                    || value.contains("outputs.build_producer")
                {
                    // A cell that consumes no archive reports no build, which
                    // is the branch the fold takes when the key is empty.
                    ""
                } else if value.contains("matrix.gate") {
                    "L1"
                } else if value.contains("matrix.package") || value.contains("outputs.package") {
                    "pkg"
                } else if value.contains("matrix.") {
                    "ubuntu-latest"
                } else if !value.contains("${{") {
                    value.as_str()
                } else {
                    // Any other step outcome (a second provisioning attempt,
                    // JUnit staging, the Zed verification) is healthy here.
                    "success"
                };
                command.env(key, resolved);
            }
            let output = command.output().expect("bash must be runnable");
            let stdout = String::from_utf8_lossy(&output.stdout);
            let case = format!(
                "{file} `{}` with job.status={job_status}, gate={gate}, companion={companion}",
                header.trim()
            );
            assert!(
                output.status.success(),
                "{case}: the status script must exit 0 — it runs under always() and a \
                 failure here loses the cell's only evidence:\n{stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            let written = fs::read_to_string(temp.path().join("status/status.json"))
                .unwrap_or_else(|error| panic!("{case}: no status.json written: {error}"));
            let json: serde_json::Value = serde_json::from_str(&written)
                .unwrap_or_else(|error| panic!("{case}: malformed status.json {written:?}: {error}"));
            assert_eq!(
                json["result"].as_str(),
                Some(expected),
                "{case}: the cell's result must be folded from the job status and the gate \
                 outcomes; got {written}"
            );
            let normalized = job_status == "success" && expected == "failure";
            assert_eq!(
                stdout.contains("::error title="),
                normalized,
                "{case}: only a failure not already represented by job.status needs a \
                 workflow-command annotation; stdout was:\n{stdout}"
            );
        }
    }
}

/// AC4/AC13/R14: the producer status carries ONE record per companion suite,
/// with that suite's own counts and command duration.
///
/// Run for real, like the fold above: the status script is executed with a
/// companions document beside it and the artifact it writes is read back. The
/// single `companion` string this replaced could not say which suite ran, how
/// many tests it had, or how long it took — so one suite's success satisfied
/// every suite the package declared.
#[cfg(unix)]
#[test]
fn the_producer_status_carries_one_record_per_companion_suite() {
    let companions = serde_json::json!({
        "homelab-frontend": {
            "outcome": "success",
            "duration_s": 0.96,
            "counts": {"total": 218, "passed": 189, "failed": 0, "skipped": 29, "errored": 0},
        },
        "test-audit-typecheck": {
            "outcome": "failure",
            "duration_s": 0.86,
            "reason": "typecheck gate reports no test counts",
        },
    });

    for header in ["  test:", "  lint:"] {
        let job = job_block("_package-ci.yml", header);
        let steps = steps(&job);
        let status = step_named(&steps, "Record producer status").expect("checked elsewhere");
        let temp = tempfile::tempdir().expect("temp dir");
        fs::write(
            temp.path().join("companions.json"),
            serde_json::to_string(&companions).expect("the fixture serializes"),
        )
        .expect("the companions document is written where the runner writes it");

        let mut command = Command::new("bash");
        command
            .arg("-c")
            .arg(step_script(status))
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("RUNNER_TEMP", temp.path());
        for (key, value) in step_env(status) {
            let resolved = if value.contains("runner.temp") {
                format!("{}/companions.json", temp.path().display())
            } else if value.contains("job.status") {
                "success".to_owned()
            } else if value.contains("steps.companion.outcome") {
                "failure".to_owned()
            } else if value.contains(".outputs.duration_s") {
                // The lint step's nine-decimal shape for a sub-millisecond run:
                // the fold must carry the measurement through unrounded.
                "0.000000400".to_owned()
            } else if value.contains("${{") {
                "success".to_owned()
            } else {
                value.clone()
            };
            command.env(key, resolved);
        }
        let output = command.output().expect("bash must be runnable");
        assert!(
            output.status.success(),
            "_package-ci.yml `{}`: the status script must exit 0:\n{}",
            header.trim(),
            String::from_utf8_lossy(&output.stderr)
        );

        let written = fs::read_to_string(temp.path().join("status/status.json"))
            .expect("the status artifact is written");
        let json: serde_json::Value =
            serde_json::from_str(&written).expect("the status artifact is JSON");
        let recorded = &json["companions"];
        assert_eq!(
            recorded["homelab-frontend"]["counts"]["total"],
            serde_json::json!(218),
            "each suite's own counts reach the artifact: {written}"
        );
        assert_eq!(
            recorded["homelab-frontend"]["duration_s"],
            serde_json::json!(0.96),
            "each suite's own command duration reaches the artifact: {written}"
        );
        assert_eq!(
            recorded["test-audit-typecheck"]["reason"],
            serde_json::json!("typecheck gate reports no test counts"),
            "an unmeasured suite carries its reason rather than a zero: {written}"
        );
        assert_eq!(json["result"], serde_json::json!("failure"));
        let detail = json["detail"].as_str().unwrap_or_default();
        assert!(
            detail.contains("test-audit-typecheck") && !detail.contains("homelab-frontend"),
            "the detail must name the suite that failed and not the one that \
             passed; got {detail:?}"
        );
        if header == "  lint:" {
            assert_eq!(
                json["duration_s"],
                serde_json::json!(0.000_000_4),
                "R14/AC13: the lint COMMAND's duration is recorded, because no JUnit \
                 report carries it — and a sub-second measurement survives the fold \
                 as a measurement rather than being rounded to the `0` that reads as \
                 an absence: {written}"
            );
        }
    }
}

/// Resolves every `${{ <output> || 'null' }}` in a step's env value the way the
/// runner would: the output's value when `outputs` holds it, the JSON `null`
/// literal when the step never set it.
#[cfg(unix)]
fn resolve_optional_outputs(value: &str, outputs: &[(&str, &str)]) -> String {
    let mut resolved = String::new();
    let mut rest = value;
    while let Some(start) = rest.find("${{") {
        let end = start + rest[start..].find("}}").expect("an expression closes");
        let expression = rest[start + 3..end].trim();
        let output = expression
            .strip_suffix("|| 'null'")
            .unwrap_or_else(|| panic!("unexpected expression `{expression}` in a timing"))
            .trim();
        resolved.push_str(&rest[..start]);
        resolved.push_str(
            outputs.iter().find(|(name, _)| *name == output).map_or("null", |(_, value)| value),
        );
        rest = &rest[end + 2..];
    }
    resolved.push_str(rest);
    resolved
}

/// A stage timing is measured in whole seconds, so a fast stage is a measured
/// `0`; a stage nobody measured must therefore be OMITTED from the status
/// document rather than published as the same `0`. Both archive consumers'
/// status steps run for real: one stage measured as `0`, one measured as a
/// positive value, and the others never reported.
#[cfg(unix)]
#[test]
fn an_unmeasured_consumer_stage_is_omitted_rather_than_published_as_zero() {
    // `_package-ci.yml`: the stage values arrive as step outputs.
    let job = job_block("_package-ci.yml", "  test:");
    let package_steps = steps(&job);
    let status = step_named(&package_steps, "Record producer status").expect("checked elsewhere");
    let temp = tempfile::tempdir().expect("temp dir");
    let mut command = Command::new("bash");
    command
        .arg("-c")
        .arg(step_script(status))
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RUNNER_TEMP", temp.path());
    // `step_env` reads single-line values; `TIMINGS` is a folded (`>-`) block,
    // whose lines YAML joins with one space.
    let (_, folded) = status.split_once("TIMINGS: >-\n").expect("`TIMINGS` is a folded block");
    let timings = folded
        .lines()
        .take_while(|line| line.starts_with("            "))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ");
    for (key, value) in step_env(status) {
        let resolved = if key == "TIMINGS" {
            resolve_optional_outputs(
                &timings,
                &[
                    ("steps.verified.outputs.download_seconds", "0"),
                    ("steps.verified.outputs.extract_ms", "12"),
                ],
            )
        } else if key == "CARGO_WORK" {
            // A Bash-only row has no archive stages to time.
            "true".to_owned()
        } else if value.contains("runner.temp") {
            temp.path().join("absent.json").display().to_string()
        } else if value.contains("${{") {
            "success".to_owned()
        } else {
            value
        };
        command.env(key, resolved);
    }
    let output = command.output().expect("bash must be runnable");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let written = fs::read_to_string(temp.path().join("status/status.json"))
        .expect("the status artifact is written");
    let json: serde_json::Value = serde_json::from_str(&written).expect("JSON");
    assert_eq!(
        json["timings"],
        serde_json::json!({"download_seconds": 0, "extract_ms": 12}),
        "_package-ci.yml: a measured `0` stays and an unreported stage is omitted: {written}"
    );

    // `_wsl-ci.yml`: the guest's stages cross the mount as files; this guest
    // left only `verify.seconds`, and the host's transfer clock reported nothing.
    let job = job_block("_wsl-ci.yml", "  wsl:");
    let wsl_steps = steps(&job);
    let status = step_named(&wsl_steps, "Record producer status").expect("checked elsewhere");
    let temp = tempfile::tempdir().expect("temp dir");
    fs::create_dir(temp.path().join("wsl-timing")).expect("the timing directory is created");
    fs::write(temp.path().join("wsl-timing/verify.seconds"), "0\n").expect("written");
    let mut command = Command::new("bash");
    command
        .arg("-c")
        .arg(step_script(status))
        .current_dir(temp.path())
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("RUNNER_TEMP", temp.path());
    for (key, value) in step_env(status) {
        let resolved = if key == "DOWNLOAD_SECONDS" {
            String::new()
        } else if key == "CONSUMES_ARCHIVE" {
            // A row without an archive has no archive stages to time.
            "true".to_owned()
        } else if value.contains("${{") {
            "success".to_owned()
        } else {
            value
        };
        command.env(key, resolved);
    }
    let output = command.output().expect("bash must be runnable");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let written = fs::read_to_string(temp.path().join("status/status.json"))
        .expect("the status artifact is written");
    let json: serde_json::Value = serde_json::from_str(&written).expect("JSON");
    assert_eq!(
        json["timings"],
        serde_json::json!({"verify_seconds": 0}),
        "_wsl-ci.yml: a measured `0` stays and a missing stage is omitted: {written}"
    );
}

/// The compiler-work measurement's stage seconds come from the same
/// whole-second clock, so an unset step output defaults to `null`, never to
/// the `0` a fast stage measures.
#[test]
fn no_stage_timing_defaults_an_unset_output_to_zero() {
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        let text = workflow(file);
        assert!(
            !text.contains("|| 0 }}"),
            "{file}: an unset timing output must default to `null`, not `0`"
        );
    }
}

#[test]
fn junit_uploads_carry_the_whole_staging_directory_and_its_manifest() {
    // `.config/nextest.toml` writes every ci-profile invocation to the SAME
    // `target/nextest/ci/test-results.xml`, so uploading that path published
    // only the LAST package's report. The staging tree holds one XML per
    // invocation plus `manifest.jsonl`, and the manifest is what carries
    // {package, environment, tier} identity.
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        let executable: String = workflow(file)
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !executable.contains("target/nextest/ci/test-results.xml"),
            "{file}: a JUnit upload must not point at the single overwritten report"
        );
    }
    let package_ci = workflow("_package-ci.yml");
    // One native test job over all three tiers, so one test upload — and it
    // publishes the whole staging directory, `manifest.jsonl` and this cell's
    // `expected-<gate>.json` included. The lint job's one upload of the same
    // root carries a maintenance syntax check's staged result, and only then.
    assert_eq!(
        package_ci.matches("path: target/nextest/ci-reports").count(),
        2,
        "the native test upload, and the lint job's staged maintenance upload, \
         each publish the whole staging directory"
    );
    let lint_upload = steps(&job_block("_package-ci.yml", "  lint:"))
        .into_iter()
        .find(|step| step.contains("path: target/nextest/ci-reports"))
        .expect("the lint job uploads its staged maintenance results");
    assert!(
        lint_upload.contains("steps.cell.outputs.maintenance == 'true'")
            && lint_upload.contains("name: ${{ steps.cell.outputs.junit_artifact }}"),
        "the lint upload runs only for a maintenance attachment, under the cell's JUnit name"
    );
    assert!(
        package_ci.contains("--artifacts target/nextest/ci-reports"),
        "the completeness validator reads the same staging tree the upload publishes"
    );

    // The guest stages onto ext4, which the Windows host cannot read, so the
    // reports cross the 9p mount once. Copying the staging root's CONTENTS is
    // what puts manifest.jsonl at the artifact root.
    // The guest root is the job's own `GUEST_ROOT`, so two `wsl-bash`
    // invocations agree on it through one `env:` entry.
    let wsl = workflow("_wsl-ci.yml");
    assert!(
        wsl.contains(
            r#"export BISCUIT_JUNIT_STAGE_DIR="$guest_root/target/nextest/ci-reports""#
        ),
        "the WSL job must pin the guest staging root under the guest checkout"
    );
    assert!(
        wsl.contains(
            r#"cp -R '${{ env.GUEST_ROOT }}/target/nextest/ci-reports/.' \"#
        ),
        "the WSL job must copy the staging root's contents so manifest.jsonl lands at the artifact root"
    );
}

/// The jobs `ci-gate` folds: every top-level job of `ci.yml` whose failure
/// must block a merge. The advisory `ci-reporting` is the only job outside it.
const GATED_JOBS: [&str; 8] = [
    "validation",
    "scope",
    "preflight",
    // The native build owners. A failed owner leg is a real infrastructure
    // failure of the run, and folding it here is what keeps it from being
    // visible only through whichever consumer happened to notice the archive
    // was missing.
    "build",
    "area-ci",
    // AC15's planner-vs-sniff contract. It skips on every pull request that
    // cannot move area derivation, and the fold reads `skipped` as a pass.
    "area-drift",
    // The permission-change report. A failed checker blocks; a change that
    // may widen is reported on the pull request, never held for an approval.
    "permission-scope",
    "release-guard",
];

/// Spec §5 / OQ3 Option B, proven in
/// `fixes/2026-09-11-cicd-cleanup/fixtures/scratch-2026-09-12.md`: the single
/// required check is a fixed-name job whose only step folds `needs.*.result`
/// and applies no policy of its own.
#[test]
fn ci_gate_is_the_single_required_check() {
    let ci = workflow("ci.yml");
    let gate = job_block("ci.yml", "  ci-gate:");
    let executable: String = gate
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");

    assert!(
        executable.contains("\n    if: always()\n"),
        "ci-gate must run even when every producer failed or was cancelled"
    );
    let needs = executable
        .split_once("    needs:\n")
        .expect("ci-gate must declare a needs list")
        .1
        .lines()
        .take_while(|line| line.starts_with("      - "))
        .map(|line| line.trim_start_matches("      - ").to_owned())
        .collect::<Vec<_>>();
    assert_eq!(
        needs, GATED_JOBS,
        "ci-gate must wait on exactly the blocking jobs, in this order"
    );
    for job in GATED_JOBS {
        assert!(
            executable.contains(&format!("{job}:${{{{ needs.{job}.result }}}}")),
            "ci-gate must fold `needs.{job}.result`"
        );
    }
    assert!(
        !executable.contains("continue-on-error"),
        "the gate itself must never be advisory"
    );
    assert!(
        !executable.contains("\n    permissions:"),
        "the fold needs nothing beyond the workflow's default token"
    );
    assert!(
        !executable.contains("uses: "),
        "the fold must check out nothing and download nothing"
    );
    // Policy-free: no rollup, no baseline, no plan, no scope. Any of these
    // would make it the global verdict specification section 5 removes.
    for policy in [
        "ci-rollup",
        "ci-baseline.toml",
        "resolved-plan",
        "download-artifact",
        "--scope",
        "cargo build",
    ] {
        assert!(
            !executable.contains(policy),
            "ci-gate must not evaluate policy: found `{policy}`"
        );
    }
    assert!(
        executable.contains("success|skipped)") && executable.contains("exit 1"),
        "the fold must accept exactly `success` and `skipped` and fail closed on anything else"
    );
    assert!(
        !ci.contains("baseline-failures.txt"),
        "the retired display-name baseline must have no consumers"
    );
}

/// A blocking job that `ci-gate` does not `need` is a job whose failure never
/// reaches the required check. Derived from the workflow, so a new top-level
/// job cannot be added without deciding whether it blocks.
#[test]
fn every_top_level_job_is_either_folded_by_ci_gate_or_the_advisory_report() {
    let ci = workflow("ci.yml");
    let mut headers = jobs(&ci)
        .iter()
        .map(|block| block.lines().next().unwrap_or("").trim().trim_end_matches(':').to_owned())
        // The observation publisher runs beside the gate and is checked by its
        // own contract. Promotion writes evidence for the post-merge plan;
        // publication never gates a merge, and a failed promotion is seen
        // through the plan that scope still resolves.
        .filter(|name| {
            !["ci-gate", "ci-reporting", "post-merge-record", "publish-observations", "promote"]
                .contains(&name.as_str())
        })
        .collect::<Vec<_>>();
    headers.sort_unstable();
    let mut gated = GATED_JOBS.map(str::to_owned).to_vec();
    gated.sort_unstable();
    assert_eq!(headers, gated, "every other top-level job must be folded by ci-gate");
}

const RELEASE_TRUSTED: &str = "$RUNNER_TEMP/release-trusted";

fn scope_step(name: &str) -> String {
    step_named(&steps(&named_job("ci.yml", "scope")), name)
        .unwrap_or_else(|| panic!("ci.yml: `scope` must carry the `{name}` step"))
        .clone()
}

/// The comparison client and the guard on the classified path are built from
/// a clone of fetched `main`, and the planner is the asset `main`'s pin names,
/// installed by `main`'s own setup action; none comes from the candidate's
/// workspace, and the Python comparison no longer exists.
#[test]
fn release_comparison_tools_come_from_the_trusted_main_build() {
    let build = executable_lines(&scope_step("Build the release comparison tools from main"));
    let fetch = build.find("git fetch --no-tags origin refs/heads/main").expect("main is fetched");
    let clone = build
        .find(&format!(r#"git clone --quiet --no-checkout "$GITHUB_WORKSPACE" "{RELEASE_TRUSTED}""#))
        .expect("a separate trusted clone");
    let checkout = build.find(r#"git checkout --quiet --detach "$trusted""#).expect("main's commit is checked out");
    let cargo = build.find("cargo build --locked -p release-guard -p evidence-client-cli").expect("both tools are built");
    assert!(build.contains(r#"trusted="$(git rev-parse FETCH_HEAD)""#));
    assert!(fetch < clone && clone < checkout && checkout < cargo, "fetch main, clone, check it out, then build");
    assert!(build.contains(&format!(r#"cd "{RELEASE_TRUSTED}""#)), "the build runs in the trusted clone");

    let compare = executable_lines(&scope_step("Verify the release comparison"));
    assert!(compare.contains(&format!(r#"client="{RELEASE_TRUSTED}/target/debug/evidence-client""#)));
    assert!(compare.contains(r#""$client" release comparison --event "$EVENT""#));
    assert!(!compare.contains("release_path.py"), "the comparison is the Rust command");

    let plan = executable_lines(&scope_step("Calculate package and area scope"));
    assert!(plan.contains(r#"planner="${BISCUIT_CI_PLANNER:-}""#), "the classified path plans with the pinned planner");
    assert!(!plan.contains("affected_scope.py"), "no Python planner runs on the classified path");
    let pin = scope_step("Checkout the trusted planner pin");
    assert!(pin.contains("ref: refs/heads/main") && pin.contains("path: planner-trusted"));
    assert!(
        scope_step("Set up the pinned CI planner").contains("uses: ./planner-trusted/.github/actions/setup-ci-planner"),
        "the planner is installed by main's action from main's pin"
    );
    assert!(plan.contains(&format!(r#"--release-guard "{RELEASE_TRUSTED}/target/debug/release-guard""#)));
    assert!(workflow("ci.yml").contains(r#"scope_source="CI (trusted release comparison)""#));
    let scope = executable_lines(&named_job("ci.yml", "scope"));
    for workspace_tool in ["$GITHUB_WORKSPACE/target", "./target/debug/release-guard", "./target/debug/evidence-client"] {
        assert!(!scope.contains(workspace_tool), "scope must not run a candidate-built `{workspace_tool}`");
    }

    let release_path = read("scripts/ci/release_path.py");
    for retired in ["add_parser(\"comparison\"", "\"comparison\": _command_comparison", "def compare_release("] {
        assert!(!release_path.contains(retired), "release_path.py must not keep `{retired}`");
    }
    assert!(
        release_path.contains(r#"self._run("comparison", "--event", "push", "--head", head)"#),
        "admission and publication ask the client for the comparison"
    );
}

/// The comparison binds the validated head and the event's own number, and a
/// client failure still leaves a document the planner records as unavailable.
#[test]
fn release_comparison_binds_the_validated_head_and_survives_a_client_failure() {
    let step = scope_step("Verify the release comparison");
    let env = step_env(&step);
    let value = |key: &str| env.iter().find(|(name, _)| name == key).map(|(_, value)| value.as_str());
    assert_eq!(value("HEAD_SHA"), Some("${{ needs.validation.outputs.head }}"));
    assert_eq!(value("PR_NUMBER"), Some("${{ github.event.pull_request.number }}"));
    let script = step_script(&step);
    assert!(!script.contains("${{"), "event data reaches the script only through env");
    assert!(script.contains(r#"--head "$HEAD_SHA" "${pr[@]}""#));
    assert!(script.contains(r#"--repo "$GITHUB_WORKSPACE" --output json > "$document""#));
    assert!(script.contains(r#"if [[ "$EVENT" == "workflow_dispatch" ]]; then EVENT=push; fi"#));
    assert!(script.contains(r#"reason: "comparison-unavailable""#), "a failed client is recorded, not fatal");
    assert!(step_condition(&step) == "steps.release_probe.outputs.possible == 'true'");
    let probe = step_with_id(&steps(&named_job("ci.yml", "scope")), "release_probe")
        .expect("scope carries the release prefilter")
        .clone();
    assert!(!step_script(&probe).contains("${{"), "the PR login reaches the prefilter only through env");
}

/// The scope job reads pull requests and nothing more; R2 read credentials
/// reach only the comparison and the planner; and neither the scope job nor
/// the Release guard holds a writer, App, or notes-provider credential.
#[test]
fn release_comparison_credentials_stay_on_their_steps() {
    let scope = named_job("ci.yml", "scope");
    assert_eq!(
        job_permissions(&scope),
        [("contents", "read"), ("actions", "read"), ("pull-requests", "read")]
            .map(|(scope, access)| (scope.to_owned(), access.to_owned()))
    );
    let readers: Vec<String> = steps(&scope)
        .iter()
        .filter(|step| step.contains("EVIDENCE_R2_READ_"))
        .map(|step| step_name(step))
        .collect();
    assert_eq!(readers, ["Verify the release comparison", "Calculate package and area scope"]);
    let guard = executable_lines(&named_job("ci.yml", "release-guard"));
    assert!(!guard.contains("secrets."), "the Release guard holds no secret");
    for job in [executable_lines(&scope), guard] {
        for credential in ["EVIDENCE_R2_ACCESS_KEY_ID", "EVIDENCE_R2_SECRET_ACCESS_KEY", "RELEASE_APP_PRIVATE_KEY", "create-github-app-token", "GIT_TOKEN"] {
            assert!(!job.contains(credential), "`{credential}` must not reach the release comparison path");
        }
    }
    let ci = executable_lines(&workflow("ci.yml"));
    for credential in ["ZAI_API_KEY", "create-github-app-token", "RELEASE_APP_PRIVATE_KEY"] {
        assert!(!ci.contains(credential), "ci.yml must not carry `{credential}`");
    }
}

/// The Release guard runs for every classified event, even after a failed
/// scope step, reads only the exact plan artifact, plans and builds nothing,
/// and is folded by `ci-gate`.
#[test]
fn release_guard_runs_for_classified_events_from_the_exact_plan_only() {
    let scope = executable_lines(&named_job("ci.yml", "scope"));
    assert!(scope.contains(
        "release_classified: ${{ steps.release_probe.outputs.possible == 'true' && steps.release_comparison.outputs.ordinary != 'true' }}"
    ));
    let job = executable_lines(&named_job("ci.yml", "release-guard"));
    assert!(job.contains("    needs: [validation, scope]\n"));
    assert!(job.contains("    if: always() && needs.scope.outputs.release_classified == 'true'\n"));
    assert_eq!(job_permissions(&job), [("actions".to_owned(), "read".to_owned())]);
    let all = steps(&job);
    assert_eq!(
        all.iter().map(|step| step_name(step)).collect::<Vec<_>>(),
        ["Download the resolved execution plan", "Report the planner's release verdict"]
    );
    let download = &all[0];
    assert!(download.contains("uses: actions/download-artifact@"));
    assert!(download.contains("name: ${{ needs.scope.outputs.plan_artifact }}"));
    assert_eq!(step_condition(download), "needs.scope.outputs.plan_artifact != ''");
    assert_eq!(step_condition(&all[1]), "${{ !cancelled() }}", "an absent plan is still reported");
    for unplanned in ["actions/checkout", "cargo", "release_path.py", "affected_scope.py", "rustup", "evidence-client"] {
        assert!(!job.contains(unplanned), "the Release guard must not run `{unplanned}`");
    }
    let report = step_script(&all[1]);
    assert!(!report.contains("${{"), "candidate data reaches the report only through the plan file");
    assert!(step_env(&all[1]).contains(&("EXPECTED_HEAD".to_owned(), "${{ needs.validation.outputs.head }}".to_owned())));

    let gate = job_block("ci.yml", "  ci-gate:");
    assert!(gate.contains("      - release-guard\n"));
    assert!(gate.contains("release-guard:${{ needs.release-guard.result }}"));
}

#[cfg(unix)]
struct ReleaseGuardRun {
    exit_code: Option<i32>,
    summary: String,
    output: String,
}

/// Runs the Release guard's report step in a scratch directory holding `plan`
/// as `resolved-plan.json` (or no plan at all).
#[cfg(unix)]
fn run_release_guard(plan: Option<&serde_json::Value>, expected_head: &str) -> ReleaseGuardRun {
    let job = named_job("ci.yml", "release-guard");
    let script = step_script(
        step_named(&steps(&job), "Report the planner's release verdict").expect("the Release guard reports"),
    );
    let temp = tempfile::tempdir().expect("temp dir");
    if let Some(plan) = plan {
        fs::write(temp.path().join("resolved-plan.json"), plan.to_string()).expect("the plan is written");
    }
    let summary = temp.path().join("summary.md");
    fs::write(&summary, "").expect("the summary file exists");
    let output = Command::new(host_bash())
        .arg("-c")
        .arg(&script)
        .current_dir(temp.path())
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("GITHUB_STEP_SUMMARY", &summary)
        .env("EXPECTED_HEAD", expected_head)
        .env("PLAN_ARTIFACT", "ci-resolved-plan")
        .output()
        .expect("bash must be runnable");
    ReleaseGuardRun {
        exit_code: output.status.code(),
        summary: fs::read_to_string(&summary).expect("the summary is readable"),
        output: format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)),
    }
}

/// The Release guard passes only a conforming projection for the validated
/// head, and renders a conforming and a rejected plan through the same
/// escaped summary table.
#[cfg(unix)]
#[test]
fn release_guard_verdict_and_summary_follow_the_projection() {
    if Command::new("jq").arg("--version").output().is_err() {
        eprintln!("no jq is available; skipping the Release guard step");
        return;
    }
    let head = "a".repeat(40);
    let base = "b".repeat(40);
    let plan = |outcome: &str, reason: &str, packages: serde_json::Value, violations: serde_json::Value| {
        serde_json::json!({
            "head": head,
            "release_comparison": {
                "head": head, "pr": 7, "base": base, "outcome": outcome, "reason": reason,
                "applied_environments": [],
                "verdict": {
                    "schema_version": 1, "base": base, "head": head, "outcome": outcome,
                    "packages": packages, "paths": [], "violations": violations,
                },
            },
        })
    };
    let conforming = plan(
        "conforming",
        "verified",
        serde_json::json!([{"name": "git-wt-cli", "manifest": "worktree/cli/Cargo.toml",
            "changelog": "worktree/cli/CHANGELOG.md", "from": "0.1.0", "to": "0.2.0"}]),
        serde_json::json!([]),
    );
    let run = run_release_guard(Some(&conforming), &head);
    assert_eq!(run.exit_code, Some(0), "{}", run.output);
    for row in [
        "| outcome | conforming |",
        "| reason | verified |",
        "| pull request | #7 |",
        &format!("| base | {base} |"),
        &format!("| head | {head} |"),
        "| git-wt-cli | 0.1.0 | 0.2.0 |",
        "No violations.",
    ] {
        assert!(run.summary.contains(row), "missing `{row}`:\n{}", run.summary);
    }

    let rejected = plan(
        "rejected",
        "guard-rejected",
        serde_json::json!([]),
        serde_json::json!([{"path": "a|b`<x>.md", "code": "edit", "detail": "line one\nline two | 100%"}]),
    );
    let run = run_release_guard(Some(&rejected), &head);
    assert_eq!(run.exit_code, Some(1), "{}", run.output);
    assert!(run.summary.contains("| outcome | rejected |"), "{}", run.summary);
    assert!(
        run.summary.contains(r"| a\|b\`&lt;x&gt;.md | edit | line one line two \| 100% |"),
        "candidate strings are escaped:\n{}",
        run.summary
    );
    assert!(run.output.contains("::error title=Release guard::the release comparison is rejected (guard-rejected)"));

    let mut conforming_but_dirty = conforming.clone();
    conforming_but_dirty["release_comparison"]["verdict"]["violations"] =
        serde_json::json!([{"path": "x", "code": "edit", "detail": "50%\r\nmore"}]);
    let mut unavailable = conforming.clone();
    unavailable["release_comparison"] = serde_json::json!({
        "head": head, "pr": 7, "outcome": "unavailable", "reason": "record-missing", "applied_environments": [],
    });
    let mut missing = conforming.clone();
    missing.as_object_mut().unwrap().remove("release_comparison");
    for (label, document, expected_head, message) in [
        ("absent", None, head.as_str(), "the plan artifact ci-resolved-plan is absent"),
        ("missing", Some(&missing), head.as_str(), "carries no release comparison"),
        ("stale", Some(&conforming), base.as_str(), "does not name the validated head"),
        ("unusable", Some(&conforming_but_dirty), head.as_str(), "is unusable"),
        ("unavailable", Some(&unavailable), head.as_str(), "is unavailable (record-missing)"),
    ] {
        let run = run_release_guard(document, expected_head);
        assert_eq!(run.exit_code, Some(1), "{label}: {}", run.output);
        assert!(run.output.contains(message), "{label}: {}", run.output);
        assert!(run.summary.starts_with("## Release guard\n"), "{label}: {}", run.summary);
    }
}

/// A push may leave out Linux, and only Linux, when its pull request's run
/// already tested this exact tree on this exact base (`reuse_validation.py`),
/// and only on the Git-note path, where every push environment is otherwise
/// planned in full. A re-check, a full dispatch, and every request on the R2
/// path plan their own scope. Only an ordinary pull request looks up a shared
/// selection; the scope receipt it once consulted is retired.
#[test]
fn a_pull_requests_run_excuses_only_a_note_path_push_and_only_its_environments() {
    let validation = named_job("ci.yml", "validation");
    assert!(
        !executable_lines(&validation).contains("reuse_validation.py")
            && !executable_lines(&validation).contains("pull-requests:"),
        "admission reads no pull request"
    );
    let ci = workflow("ci.yml");
    let scope_steps = steps(&named_job("ci.yml", "scope"));
    let reuse = step_with_id(&scope_steps, "reuse").expect("the reuse step");
    assert_eq!(1, executable_lines(&ci).matches("reuse_validation.py check").count());
    assert_eq!(
        step_guard(reuse).as_deref(),
        Some("github.event_name == 'push' && needs.validation.outputs.authority == 'notes'")
    );
    assert!(reuse.contains("continue-on-error: true"), "a check that fails only costs the reuse");
    assert!(reuse.contains("timeout-minutes: 12") && reuse.contains("check --wait-minutes 10"));
    assert!(
        reuse.contains("--reduced-packages-out reduced-packages.json --lint-packages-out lint-packages.json"),
        "the check names the packages whose Linux work or lint the push restores"
    );

    let plan = step_with_id(&scope_steps, "scope").expect("the planning step");
    assert!(plan.contains(
        "PULL_REQUEST_PROOF: ${{ steps.reuse.outcome == 'success' && steps.reuse.outputs.proof || '' }}"
    ));
    let position = |id: &str| scope_steps.iter().position(|step| step_with_id(std::slice::from_ref(step), id).is_some());
    assert!(position("reuse") < position("scope"), "the proof is read before planning");
    let plan = executable_lines(plan);
    assert_eq!(1, executable_lines(&ci).matches("--proven-event").count());
    let narrowed = plan.find("proof_args=(--proven-event pull_request --whole-run-proof").expect("the narrowing");
    let guard = &plan[plan[..narrowed].rfind("\n          if ").expect("a guard")..narrowed];
    for condition in [
        r#""$MODE" == "push""#,
        r#""$anchors_reason" == "policy-uncertified""#,
        r#""$AUTHORITY" == "notes""#,
        r#""${EVIDENCE_CREDIT:-}" == "true""#,
        r#""${PULL_REQUEST_PROOF:-}" =~ ^[0-9a-f]{64}$"#,
    ] {
        assert!(guard.contains(condition), "the narrowing needs `{condition}`: {guard}");
    }
    // Each list travels only with the proof, inside the same guard, so a
    // package the pull request tested in part is never left out silently.
    // `test_ci_local.py` runs the step, the planner's refusals included.
    let guard_end = narrowed + plan[narrowed..].find("\n          fi\n").expect("the guard ends");
    for list in ["reduced-packages", "lint-packages"] {
        let handover = format!("if [[ -s {list}.json ]]; then\n              proof_args+=(--{list}-file {list}.json)\n");
        let handover = plan.find(&handover).expect("the restored packages");
        assert!(narrowed < handover && handover < guard_end, "{list} is passed only beside the proof, whatever the other holds");
    }

    let receipt = step_with_id(&scope_steps, "receipt").expect("the receipt step");
    assert_eq!(step_guard(receipt).as_deref(), Some("github.event_name == 'pull_request'"));
    assert!(receipt.contains("reuse_validation.py record --plan resolved-plan.json"));
    let upload = step_named(&scope_steps, "Upload the tested pull request tree").expect("the receipt upload");
    assert!(upload.contains("path: ci-validation.json") && upload.contains("overwrite: true"));
    assert_eq!(step_guard(upload).as_deref(), Some("github.event_name == 'pull_request'"));
    assert!(position("plan_published") < position("receipt"), "a run that planned nothing records nothing");

    let scope = executable_lines(&named_job("ci.yml", "scope"));
    assert!(
        scope.contains("needs: [validation, promote]")
            && scope.contains("if: ${{ !cancelled() && needs.validation.outputs.head != '' }}"),
        "scope plans whenever admission resolved a head"
    );
    // The retired scope receipt is read nowhere.
    for workflow_file in workflow_files() {
        assert!(
            !executable_lines(&workflow(&workflow_file)).contains("local_evidence.py scope-verify"),
            "{workflow_file} must not consult the retired scope receipt"
        );
    }
    // A shared selection is looked up once, for a pull request alone: a
    // scoped request (planned as `push`) and a full dispatch always
    // calculate their own.
    let command = "evidence-client plan candidates --context";
    assert_eq!(1, scope.matches(command).count());
    let lookup = scope.find(command).expect("the shared-selection lookup");
    let guard_start = scope[..lookup].rfind("\n          if ").expect("the lookup is guarded");
    let guard = &scope[guard_start..lookup];
    assert!(
        guard.contains(r#""$EVENT_NAME" == "pull_request""#) && guard.contains(r#""$AUTHORITY" == "r2""#),
        "only a pull request on r2 looks up a shared selection: {guard}"
    );

    let gate = job_block("ci.yml", "  ci-gate:");
    assert!(
        gate.contains("      - validation\n") && gate.contains("if: always()"),
        "the required gate folds admission, so a refused admission blocks"
    );
    // The suite is owned by a package like every other; no workflow job runs one.
    assert!(
        suite_registry().contains_key("test_reuse_validation.py"),
        "the reuse suite must be registered to an owning package"
    );
    for job in ["  preflight:", "  ci-gate:"] {
        assert!(
            !job_block("ci.yml", job).contains("scripts/ci/test_"),
            "{job} must run no CI suite; its owner's cell does"
        );
    }
}

/// The policy/verdict words `the_report_makes_no_merge_or_policy_claim` in
/// `scripts/ci-rollup-tests.rs` bans from the Rust advisory renderer. That test
/// exercises the renderer only, so the bootstrap-failure shell in `ci.yml` —
/// which writes its own step summary and never reaches the renderer — is held
/// to the same list here.
const POLICY_VOCABULARY: [&str; 8] = [
    "BLOCKED",
    "CLEAR —",
    "must not merge",
    "may merge",
    "baseline-",
    "policy-gap-",
    "## CI verdict",
    "cicd",
];

#[test]
fn only_ci_gate_makes_a_run_level_claim() {
    let package_ci = workflow("_package-ci.yml");
    assert!(
        !package_ci.contains("  classify:") && !package_ci.contains("first actionable failure class"),
        "_package-ci.yml must not carry a second, environment-blind failure reporter"
    );

    let report = job_block("ci.yml", "  ci-reporting:");
    assert!(
        !report.contains("No gate reported a failure"),
        "the advisory report must make no run-level green claim"
    );
    // Emphasis, code spans, and the shell's backslash escaping are removed
    // first: `**CLEAR**` is the same verdict as `CLEAR` and must not evade a
    // literal match.
    let prose = report.replace(['*', '`', '\\'], "");
    let rollup_tests = read("scripts/ci-rollup-tests.rs");
    for policy_word in POLICY_VOCABULARY {
        assert!(
            rollup_tests.contains(&format!("{policy_word:?},")),
            "scripts/ci-rollup-tests.rs no longer bans {policy_word:?}; the two \
             vocabularies must stay identical"
        );
        assert!(
            !prose.contains(policy_word),
            "the ci-reporting job applied policy ({policy_word:?}): {report}"
        );
    }
    assert!(
        !report.contains("needs.area-ci.result"),
        "every package gate is covered by its own area's workflow; the advisory \
         report must not report them a second time"
    );
    assert!(
        report.contains("ci-gate") && !report.contains("ci-verdict"),
        "the advisory report must name ci-gate as the run's gate"
    );
}

// --- `ci-reporting`'s two modes: exclusive, exhaustive, and executed ---------

/// One token of the GitHub-expression subset the `ci-reporting` guards use.
#[derive(Clone, Debug, PartialEq, Eq)]
enum GuardToken {
    Not,
    And,
    Or,
    Open,
    Close,
    Eq,
    Ne,
    Path(String),
    Literal(String),
}

fn tokenize_guard(expression: &str) -> Vec<GuardToken> {
    let chars: Vec<char> = expression.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        match chars[at] {
            ' ' | '\t' | '\n' => at += 1,
            '(' => {
                tokens.push(GuardToken::Open);
                at += 1;
            }
            ')' => {
                tokens.push(GuardToken::Close);
                at += 1;
            }
            '\'' => {
                at += 1;
                let start = at;
                while at < chars.len() && chars[at] != '\'' {
                    at += 1;
                }
                assert!(at < chars.len(), "unterminated literal in {expression:?}");
                tokens.push(GuardToken::Literal(chars[start..at].iter().collect()));
                at += 1;
            }
            '&' | '|' => {
                let pair = chars[at];
                assert_eq!(
                    chars.get(at + 1),
                    Some(&pair),
                    "a single {pair:?} is not a GitHub operator: {expression:?}"
                );
                tokens.push(if pair == '&' {
                    GuardToken::And
                } else {
                    GuardToken::Or
                });
                at += 2;
            }
            '=' => {
                assert_eq!(chars.get(at + 1), Some(&'='), "expected `==` in {expression:?}");
                tokens.push(GuardToken::Eq);
                at += 2;
            }
            '!' => {
                if chars.get(at + 1) == Some(&'=') {
                    tokens.push(GuardToken::Ne);
                    at += 2;
                } else {
                    tokens.push(GuardToken::Not);
                    at += 1;
                }
            }
            other => {
                let start = at;
                while at < chars.len()
                    && (chars[at].is_ascii_alphanumeric() || matches!(chars[at], '.' | '_' | '-'))
                {
                    at += 1;
                }
                assert!(
                    at > start,
                    "unsupported character {other:?} in guard {expression:?}"
                );
                tokens.push(GuardToken::Path(chars[start..at].iter().collect()));
            }
        }
    }
    tokens
}

struct GuardParser<'a> {
    tokens: &'a [GuardToken],
    at: usize,
    context: &'a BTreeMap<String, String>,
    source: &'a str,
}

impl GuardParser<'_> {
    fn peek(&self) -> Option<&GuardToken> {
        self.tokens.get(self.at)
    }

    fn any(&mut self) -> bool {
        let mut value = self.all();
        while self.peek() == Some(&GuardToken::Or) {
            self.at += 1;
            value = self.all() || value;
        }
        value
    }

    fn all(&mut self) -> bool {
        let mut value = self.unary();
        while self.peek() == Some(&GuardToken::And) {
            self.at += 1;
            value = self.unary() && value;
        }
        value
    }

    fn unary(&mut self) -> bool {
        if self.peek() == Some(&GuardToken::Not) {
            self.at += 1;
            return !self.unary();
        }
        self.comparison()
    }

    fn comparison(&mut self) -> bool {
        if self.peek() == Some(&GuardToken::Open) {
            self.at += 1;
            let value = self.any();
            assert_eq!(
                self.peek(),
                Some(&GuardToken::Close),
                "unbalanced parentheses in {}",
                self.source
            );
            self.at += 1;
            return value;
        }
        let Some(GuardToken::Path(path)) = self.peek().cloned() else {
            panic!("expected a `needs.…` path in {}", self.source);
        };
        self.at += 1;
        let operator = self.peek().cloned();
        self.at += 1;
        let Some(GuardToken::Literal(literal)) = self.peek().cloned() else {
            panic!("expected a quoted literal after `{path}` in {}", self.source);
        };
        self.at += 1;
        // A guard that reads state this test does not model is drift, not a
        // default: fail here rather than silently evaluate it as absent.
        let actual = self.context.get(&path).unwrap_or_else(|| {
            panic!(
                "the guard reads `{path}`, which this contract's context does not model: {}",
                self.source
            )
        });
        match operator {
            Some(GuardToken::Eq) => *actual == literal,
            Some(GuardToken::Ne) => *actual != literal,
            other => panic!("unsupported operator {other:?} after `{path}` in {}", self.source),
        }
    }
}

fn eval_guard(guard: &str, context: &BTreeMap<String, String>) -> bool {
    let body = guard
        .trim()
        .strip_prefix("${{")
        .and_then(|rest| rest.strip_suffix("}}"))
        .unwrap_or_else(|| {
            panic!("a ci-reporting guard must be one `${{{{ … }}}}` expression: {guard:?}")
        });
    let tokens = tokenize_guard(body);
    let mut parser = GuardParser {
        tokens: &tokens,
        at: 0,
        context,
        source: guard,
    };
    let value = parser.any();
    assert_eq!(parser.at, tokens.len(), "trailing tokens in guard {guard:?}");
    value
}

fn step_guard(step: &str) -> Option<String> {
    step.lines()
        .find_map(|line| line.strip_prefix("        if: "))
        .map(|guard| guard.trim().to_owned())
}

/// The two mode guards as `ci.yml` writes them, in step order, together with
/// the step names assigned to each. Read from the workflow so a guard that
/// drifts cannot be satisfied by a copy kept here.
fn reporting_mode_guards() -> Vec<String> {
    let job = job_block("ci.yml", "  ci-reporting:");
    let job_steps = steps(&job);
    assert!(
        job_steps.len() >= 2,
        "ci-reporting must carry both modes"
    );

    let mut guards: Vec<String> = Vec::new();
    let mut mode_of_step: Vec<(String, usize)> = Vec::new();
    for step in &job_steps {
        let guard = step_guard(step).unwrap_or_else(|| {
            panic!("every ci-reporting step must name the mode it belongs to:\n{step}")
        });
        let mode = match guards.iter().position(|known| known == &guard) {
            Some(index) => index,
            None => {
                guards.push(guard);
                guards.len() - 1
            }
        };
        mode_of_step.push((step_name(step), mode));
    }

    assert_eq!(
        guards.len(),
        2,
        "ci-reporting has exactly two modes, so exactly two distinct guards: {guards:#?}"
    );
    assert_eq!(
        mode_of_step.first().map(|(name, mode)| (name.as_str(), *mode)),
        Some(("Check out the repository", 0)),
        "mode 1 (a successful scope) is the first step"
    );
    assert_eq!(
        mode_of_step.last().map(|(name, mode)| (name.as_str(), *mode)),
        Some(("Classify the first actionable failure", 1)),
        "mode 2 is the last step"
    );
    for (name, mode) in &mode_of_step[..mode_of_step.len() - 1] {
        assert_eq!(
            *mode, 0,
            "`{name}` precedes mode 2 and must carry mode 1's guard"
        );
    }
    guards
}

fn bootstrap_context(validation: &str, scope: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        ("needs.validation.result".to_owned(), validation.to_owned()),
        ("needs.scope.result".to_owned(), scope.to_owned()),
    ])
}

/// The 1-based modes whose guard is true for a given bootstrap state.
fn speaking_modes(guards: &[String], context: &BTreeMap<String, String>) -> Vec<usize> {
    guards
        .iter()
        .enumerate()
        .filter(|(_, guard)| eval_guard(guard, context))
        .map(|(index, _)| index + 1)
        .collect()
}

/// Specification section 6 gives `ci-reporting` one voice per run: the full
/// report of a successful scope, or the first actionable failure of an
/// admission or scope that failed or was cancelled. No reused-PR mode
/// remains, because no run skips its own plan on the strength of a pull
/// request's. Overlapping guards would render two reports for the same run,
/// and a gap renders none.
#[test]
fn exactly_one_ci_reporting_mode_speaks_for_every_bootstrap_state() {
    let guards = reporting_mode_guards();

    /// (validation.result, scope.result, modes)
    const NAMED: [(&str, &str, &[usize]); 6] = [
        ("success", "success", &[1]),
        // A failed admission (a re-check of another ref, a stale retry)
        // resolves no head, so scope is skipped.
        ("failure", "skipped", &[2]),
        ("cancelled", "skipped", &[2]),
        ("success", "failure", &[2]),
        ("success", "cancelled", &[2]),
        ("success", "skipped", &[2]),
    ];

    for (validation, scope, expected) in NAMED {
        let speaking = speaking_modes(&guards, &bootstrap_context(validation, scope));
        assert_eq!(
            speaking,
            expected.to_vec(),
            "validation={validation} scope={scope}: modes {expected:?} must report this \
             run, but {speaking:?} did"
        );
    }

    for validation in JOB_RESULTS {
        for scope in JOB_RESULTS {
            let speaking = speaking_modes(&guards, &bootstrap_context(validation, scope));
            assert_eq!(
                speaking.len(),
                1,
                "validation={validation} scope={scope}: the report modes must be exclusive \
                 and exhaustive, but {speaking:?} spoke"
            );
        }
    }
}

const JOB_RESULTS: [&str; 4] = ["success", "failure", "cancelled", "skipped"];

/// Mode 3's `RESULTS` document with the `needs.*` expressions resolved, exactly
/// as the runner would hand it to the script.
#[cfg(unix)]
fn bootstrap_results_document(step: &str, validation: &str, scope: &str) -> String {
    let (_, rest) = step
        .split_once("\n          RESULTS: |\n")
        .expect("mode 3 must list the bootstrap stages it can see as a `RESULTS` block");
    let document = rest
        .lines()
        .take_while(|line| line.starts_with("            "))
        .map(|line| {
            line[12..]
                .replace("${{ needs.validation.result }}", validation)
                .replace("${{ needs.scope.result }}", scope)
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !document.contains("${{"),
        "mode 3 reads a stage this contract does not resolve: {document}"
    );
    document
}

/// Mode 3 promises "a failed or cancelled bootstrap". Run for real — a source
/// scan can see that both labels exist while the loop still matches only
/// `failure`, which is how a cancelled validation came to be reported as
/// no bootstrap failure at all.
///
/// Unix only because the step declares `shell: bash` and the assertion is about
/// what that script renders; `test-toolkit`'s own suite runs on Linux too.
#[cfg(unix)]
#[test]
fn the_bootstrap_report_names_cancellation_instead_of_denying_a_failure() {
    let job = job_block("ci.yml", "  ci-reporting:");
    let job_steps = steps(&job);
    let classify = step_named(&job_steps, "Classify the first actionable failure")
        .expect("ci-reporting must carry the failed-or-cancelled bootstrap mode");
    let script = step_script(classify);

    /// (validation.result, scope.result, must appear, must not appear)
    const CASES: [(&str, &str, &str, &str); 4] = [
        (
            "cancelled",
            "skipped",
            "First actionable failure class: bootstrap (admission) (cancelled)",
            "No bootstrap stage failed",
        ),
        (
            "failure",
            "skipped",
            "First actionable failure class: bootstrap (admission) (failed)",
            "No bootstrap stage failed",
        ),
        (
            "success",
            "cancelled",
            "First actionable failure class: bootstrap (scope calculation) (cancelled)",
            "No bootstrap stage failed",
        ),
        // Nothing failed and nothing was cancelled, yet mode 3 is speaking, so
        // scope did not succeed either. The report says that rather than
        // inventing a failure.
        (
            "success",
            "skipped",
            "No bootstrap stage failed or was cancelled",
            "First actionable failure class",
        ),
    ];

    for (validation, scope, expected, forbidden) in CASES {
        let temp = tempfile::tempdir().expect("temp dir");
        let summary = temp.path().join("step-summary.md");
        fs::write(&summary, "").expect("the runner pre-creates the step summary");

        let output = Command::new("bash")
            .arg("-c")
            .arg(&script)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("GITHUB_STEP_SUMMARY", &summary)
            .env(
                "RESULTS",
                bootstrap_results_document(classify, validation, scope),
            )
            .output()
            .expect("bash must be runnable");
        let case = format!("validation={validation}, scope={scope}");
        assert!(
            output.status.success(),
            "{case}: the report script must exit 0 — it is the run's only account of a \
             bootstrap that produced no result artifacts:\n{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );

        let rendered = fs::read_to_string(&summary).expect("the script writes the step summary");
        assert!(
            rendered.contains(expected),
            "{case}: the report must state {expected:?}, but rendered:\n{rendered}"
        );
        assert!(
            !rendered.contains(forbidden),
            "{case}: the report must not state {forbidden:?}, but rendered:\n{rendered}"
        );
        // The observed state of every stage is rendered, so the reader can tell
        // a cancelled stage from a skipped one without opening the run.
        assert!(
            rendered.contains(&format!("- bootstrap (admission): {validation}"))
                && rendered.contains(&format!("- bootstrap (scope calculation): {scope}")),
            "{case}: the report must name each stage's observed state, but rendered:\n{rendered}"
        );
    }
}

// --- a PR that schedules no run at all ----------------------------------------

/// A conflicted PR must be reported, not merely fail to schedule anything.
#[test]
fn a_conflicted_pr_is_reported_rather_than_silently_unscheduled() {
    let health = read(".github/workflows/pr-health.yml");
    assert!(
        health.contains("pull_request_target:"),
        "the guard must use `pull_request_target`, which runs against the base \
         branch and needs no merge commit"
    );
    assert!(
        health.contains("branches-ignore: [main, 'evidence/inbox/**']"),
        "a push to a branch with an existing PR must also be covered"
    );
    let steps: String = health
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !steps.contains("actions/checkout"),
        "pr-health must never check out pull-request code under `pull_request_target`"
    );
    assert!(
        health.contains("exit 1"),
        "a conflicted PR must fail the check, not emit a warning"
    );
}

/// The guard and the workflow it guards must agree on which pull requests are in
/// scope.
#[test]
fn pr_health_and_ci_agree_on_which_pull_requests_are_in_scope() {
    fn pull_request_base_filter(source: &str, trigger: &str) -> Option<String> {
        let after = source.split_once(&format!("\n  {trigger}:\n"))?.1;
        after
            .lines()
            .take_while(|line| line.starts_with("    ") || line.trim().is_empty())
            .find(|line| line.trim_start().starts_with("branches:"))
            .map(|line| line.trim().to_string())
    }

    let ci = workflow("ci.yml");
    let health = workflow("pr-health.yml");

    assert_eq!(
        pull_request_base_filter(&ci, "pull_request"),
        None,
        "ci.yml must not filter `pull_request` by base branch"
    );
    assert_eq!(
        pull_request_base_filter(&health, "pull_request_target"),
        None,
        "pr-health must watch the same pull requests as ci.yml"
    );
    assert!(ci.contains("\n  push:\n    branches: [main]"));
    assert!(health.contains("branches-ignore: [main, 'evidence/inbox/**']"));
    assert!(!executable_lines(&health).contains("actions/checkout"));
}

/// The dispatch input has two modes. `recheck`, the default, is a scoped
/// request: admitted on `main` only and planned as a push. `full` validates
/// the selected revision in full without reuse, writes no admission, and is
/// marked by the `mode-full` step the retry workflow reads. Admission runs on
/// every event, so a re-check of another ref fails visibly rather than
/// skipping.
#[test]
fn ci_recheck_and_full_dispatch_have_distinct_admission() {
    let ci = workflow("ci.yml");
    let triggers = ci.split_once("\non:\n").unwrap().1.split_once("\npermissions:").unwrap().0;
    let mode = triggers
        .split_once("\n      mode:\n")
        .expect("the dispatch declares a `mode` input")
        .1;
    for line in [
        "        type: choice\n",
        "        options: [recheck, full]\n",
        "        default: recheck\n",
    ] {
        assert!(mode.contains(line), "the `mode` input must carry `{}`", line.trim());
    }
    assert!(triggers.contains("\n      measure-compiler-work:\n"), "full dispatch keeps its measurement input");

    let validation = named_job("ci.yml", "validation");
    assert!(
        !validation.contains("\n    if:"),
        "admission runs on every event; a foreign re-check fails it instead of skipping"
    );
    for output in [
        "      head: ${{ steps.admit.outputs.head }}\n",
        "      mode: ${{ steps.request.outputs.mode }}\n",
        "      authority: ${{ steps.authority.outputs.authority }}\n",
        "      admission_attempt: ${{ steps.admit.outputs.admission_attempt }}\n",
    ] {
        assert!(validation.contains(output), "admission must output `{}`", output.trim());
    }
    let admission = steps(&validation);
    assert_eq!(
        admission.first().map(|step| step.as_str()),
        Some(
            "      - name: mode-full\n        if: github.event_name == 'workflow_dispatch' && inputs.mode == 'full'\n        \
             run: echo \"A full dispatch validates ${GITHUB_SHA} in full, without reuse.\"\n"
        ),
        "the explicit full-dispatch marker succeeds only for `mode: full`"
    );
    // Only a scoped request checks out the writer, recovers attempt 1, and
    // uploads an admission; a full dispatch tests its own revision.
    for name in [
        "Check out the admission writer",
        "Download the original admission",
        "Upload the admission",
    ] {
        let step = step_named(&admission, name).unwrap_or_else(|| panic!("admission step `{name}`"));
        assert!(
            step_guard(step).is_some_and(|guard| guard.starts_with("steps.request.outputs.scoped == 'true'")),
            "`{name}` runs for a scoped request only: {step}"
        );
    }

    let scope = executable_lines(&named_job("ci.yml", "scope"));
    let full = scope.find(r#"if [[ "$MODE" == "full" ]]; then"#).expect("the full branch");
    let all = scope.find("scope_args=(--all)").expect("a full dispatch selects everything");
    let scoped = scope
        .find(r#"elif [[ "$MODE" == "push" || "$MODE" == "recheck" ]]; then"#)
        .expect("the scoped branch");
    assert!(full < all && all < scoped, "full selects `--all` before the scoped branch");
    assert!(!scope.contains("DISPATCH_MODE"), "scope routes on the admitted mode alone");
    let promote = executable_lines(&named_job("ci.yml", "promote"));
    assert!(promote.find("evidence-client inbox ingest").unwrap() < promote.find("evidence-client promote").unwrap());
}

/// The admission's request-mode step, run for real: each event maps to one
/// mode, only a push and a main re-check are scoped, and a re-check of any
/// other ref fails with a diagnostic directing the caller to `main` and
/// writes no mode at all.
#[cfg(unix)]
#[test]
fn the_request_mode_routes_each_event_and_refuses_a_foreign_recheck() {
    let validation = named_job("ci.yml", "validation");
    let admission = steps(&validation);
    let request = step_with_id(&admission, "request").expect("the request-mode step");
    let script = step_script(request);

    /// `(mode, scoped)` as the step writes them, or `None` for a refusal.
    type Admitted = Option<(&'static str, &'static str)>;
    /// (event, dispatch mode, ref, expected outputs)
    const CASES: [(&str, &str, &str, Admitted); 7] = [
        ("pull_request", "", "refs/pull/7/merge", Some(("pull_request", "false"))),
        ("push", "", "refs/heads/main", Some(("push", "true"))),
        ("workflow_dispatch", "recheck", "refs/heads/main", Some(("recheck", "true"))),
        ("workflow_dispatch", "full", "refs/heads/main", Some(("full", "false"))),
        ("workflow_dispatch", "full", "refs/heads/feature", Some(("full", "false"))),
        ("workflow_dispatch", "recheck", "refs/heads/feature", None),
        ("schedule", "", "refs/heads/main", None),
    ];
    for (event, dispatch, git_ref, expected) in CASES {
        let temp = tempfile::tempdir().expect("temp dir");
        let output_file = temp.path().join("github-output");
        fs::write(&output_file, "").expect("the runner pre-creates GITHUB_OUTPUT");
        let output = Command::new("bash")
            .arg("-c")
            .arg(&script)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("EVENT_NAME", event)
            .env("DISPATCH_MODE", dispatch)
            .env("GITHUB_REF", git_ref)
            .env("GITHUB_OUTPUT", &output_file)
            .output()
            .expect("bash must be runnable");
        let written = fs::read_to_string(&output_file).expect("GITHUB_OUTPUT");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let case = format!("{event} mode={dispatch:?} ref={git_ref}");
        match expected {
            Some((mode, scoped)) => {
                assert!(output.status.success(), "{case}: admitted, but failed:\n{stdout}");
                assert_eq!(written, format!("mode={mode}\nscoped={scoped}\n"), "{case}");
            }
            None => {
                assert!(!output.status.success(), "{case}: must fail admission");
                assert!(written.is_empty(), "{case}: a refused request writes no mode: {written}");
                assert!(stdout.contains("::error title=CI admission::"), "{case}: {stdout}");
            }
        }
        if dispatch == "recheck" && expected.is_none() {
            assert!(stdout.contains("dispatch it on main"), "{case}: the diagnostic directs the caller to main: {stdout}");
        }
    }
}

/// A push to `main` and a main re-check share `ci-post-merge` and never
/// cancel: GitHub keeps the active run and one pending one, replacing the
/// pending request when another arrives. A pull request, a full dispatch,
/// and a re-check of another ref keep per-ref groups that cancel superseded
/// runs, and none of them can name the post-merge group. The two expressions
/// share one predicate, evaluated here for each request.
#[test]
fn push_and_main_recheck_share_the_uncancelled_post_merge_queue() {
    const QUEUED: &str = "(github.event_name == 'push' || (github.event_name == 'workflow_dispatch' \
                          && github.ref == 'refs/heads/main' && inputs.mode != 'full'))";
    let ci = workflow("ci.yml");
    let block = ci
        .split_once("\nconcurrency:\n")
        .expect("ci.yml declares workflow concurrency")
        .1;
    let mut lines = block.lines();
    let group = lines.next().unwrap().trim().strip_prefix("group: ").expect("the group line");
    let cancel = lines
        .next()
        .unwrap()
        .trim()
        .strip_prefix("cancel-in-progress: ")
        .expect("the cancellation line");
    assert_eq!(group, format!("ci-${{{{ {QUEUED} && 'post-merge' || github.ref }}}}"));
    assert_eq!(cancel, format!("${{{{ !{QUEUED} }}}}"));

    /// (event, ref, dispatch mode, group, cancels)
    const CASES: [(&str, &str, &str, &str, bool); 6] = [
        ("push", "refs/heads/main", "", "ci-post-merge", false),
        ("workflow_dispatch", "refs/heads/main", "recheck", "ci-post-merge", false),
        ("workflow_dispatch", "refs/heads/main", "full", "ci-refs/heads/main", true),
        ("workflow_dispatch", "refs/heads/topic", "full", "ci-refs/heads/topic", true),
        ("workflow_dispatch", "refs/heads/topic", "recheck", "ci-refs/heads/topic", true),
        ("pull_request", "refs/pull/9/merge", "", "ci-refs/pull/9/merge", true),
    ];
    for (event, git_ref, mode, expected_group, cancels) in CASES {
        let context = BTreeMap::from([
            ("github.event_name".to_owned(), event.to_owned()),
            ("github.ref".to_owned(), git_ref.to_owned()),
            ("inputs.mode".to_owned(), mode.to_owned()),
        ]);
        let queued = eval_guard(&format!("${{{{ {QUEUED} }}}}"), &context);
        let resolved = if queued { "ci-post-merge".to_owned() } else { format!("ci-{git_ref}") };
        assert_eq!(resolved, expected_group, "{event} {git_ref} {mode:?}: group");
        assert_eq!(!queued, cancels, "{event} {git_ref} {mode:?}: cancel-in-progress");
    }
}

/// CI has no schedule: `ci.yml` triggers on pull requests, pushes to `main`,
/// and dispatch only, and no environment of the live table names the
/// `schedule` event (the historical name stays readable in the contract
/// vocabularies for archived runs, not in configuration).
#[test]
fn ci_has_no_schedule_trigger_and_the_table_schedules_no_nightly() {
    let ci = workflow("ci.yml");
    let triggers = ci.split_once("\non:\n").unwrap().1.split_once("\npermissions:").unwrap().0;
    let events: Vec<&str> = triggers
        .lines()
        .filter(|line| line.starts_with("  ") && !line.starts_with("   ") && !line.trim_start().starts_with('#'))
        .map(|line| line.trim().trim_end_matches(':'))
        .collect();
    assert_eq!(events, ["pull_request", "push", "workflow_dispatch"], "ci.yml's triggers");
    assert!(
        !executable_lines(&ci).contains("'schedule'") && !executable_lines(&ci).contains("cron:"),
        "no ci.yml job routes on a schedule event"
    );

    let table: serde_json::Value =
        serde_json::from_str(&read(".github/ci/environments.json")).expect("environments.json");
    for record in table["environments"].as_array().expect("environments list") {
        let name = record["name"].as_str().unwrap_or("?");
        let events = record["events"]
            .as_array()
            .unwrap_or_else(|| panic!("{name} lists its events explicitly"));
        assert!(
            events.iter().all(|event| event != "schedule"),
            "{name} must not be scheduled on `schedule`: {events:?}"
        );
    }
}

/// A scoped request's admission is written and uploaded before anything that
/// can fail on evidence: before the full checkout, the trusted authority
/// reader, and the authority read. Only `scripts/ci` is checked out first.
#[test]
fn the_admission_is_uploaded_before_the_checkout_and_the_authority_read() {
    let validation = named_job("ci.yml", "validation");
    let names: Vec<String> = steps(&validation).iter().map(|step| step_name(step)).collect();
    let position = |name: &str| {
        names
            .iter()
            .position(|step| step == name)
            .unwrap_or_else(|| panic!("admission must carry `{name}`: {names:?}"))
    };
    let order = [
        "mode-full",
        "Resolve the request mode",
        "Check out the admission writer",
        "Download the original admission",
        "Admit the tested head",
        "Upload the admission",
        "      - uses: actions/checkout@v5",
        "Checkout trusted authority reader",
        "Set up the pinned authority reader",
        "Read the evidence authority",
    ];
    let positions: Vec<usize> = order.iter().map(|name| position(name)).collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "admission steps must run in the order {order:?}, got {names:?}"
    );

    let admission = steps(&validation);
    let upload = step_named(&admission, "Upload the admission").expect("the admission upload");
    for line in [
        "        if: steps.request.outputs.scoped == 'true'\n",
        "          name: ci-admission-${{ github.run_attempt }}\n",
        "          path: admission/admission.json\n",
        "          retention-days: 90\n",
        "          if-no-files-found: error\n",
    ] {
        assert!(upload.contains(line), "the admission upload must carry `{}`", line.trim());
    }
    assert!(!upload.contains("continue-on-error"), "a lost admission fails the request");
    let admit = step_script(step_with_id(&admission, "admit").expect("the admit step"));
    assert!(
        admit.contains("post_merge_report.py admission write")
            && admit.contains("--out admission/admission.json"),
        "the admit step writes the file the upload names"
    );
    // The full checkout tests the admitted head, never the event's revision.
    let checkout = admission
        .iter()
        .find(|step| step.starts_with("      - uses: actions/checkout@v5\n"))
        .expect("the full checkout");
    assert!(checkout.contains("ref: ${{ steps.admit.outputs.head }}"), "{checkout}");
}

/// A retry (attempt > 1) of a scoped request re-tests attempt 1's admitted
/// head and only while it is still `main`'s tip. Run for real with stub `gh`
/// and `python3`: a stale or unavailable original fails the job and emits no
/// head, so `scope` (which requires one) plans nothing and nothing dispatches.
#[cfg(unix)]
#[test]
fn a_stale_or_unavailable_retry_admits_no_head() {
    use std::os::unix::fs::PermissionsExt;

    let validation = named_job("ci.yml", "validation");
    let admission = steps(&validation);
    let script = step_script(step_with_id(&admission, "admit").expect("the admit step"));
    let scope = named_job("ci.yml", "scope");
    assert!(
        scope.contains("if: ${{ !cancelled() && needs.validation.outputs.head != '' }}"),
        "scope plans only for an admitted head"
    );
    let download = step_named(&admission, "Download the original admission").expect("the recovery step");
    assert!(
        download.contains("if: steps.request.outputs.scoped == 'true' && github.run_attempt > 1")
            && download.contains("name: ci-admission-1")
            && download.contains("continue-on-error: true"),
        "a retry downloads attempt 1's admission, and its absence reaches the admit step: {download}"
    );

    const TIP: &str = "1111111111111111111111111111111111111111";
    const ADMITTED: &str = "2222222222222222222222222222222222222222";
    /// (attempt, original admission present, recheck exit, head, diagnostic)
    const CASES: [(&str, bool, i32, Option<&str>, &str); 5] = [
        ("1", false, 0, Some(TIP), ""),
        ("2", true, 0, Some(ADMITTED), ""),
        ("2", true, 3, None, "::error title=CI admission::stale:"),
        ("2", true, 1, None, "::error title=CI admission::unavailable:"),
        ("2", false, 0, None, "::error title=CI admission::unavailable: attempt 2 found no ci-admission-1"),
    ];
    for (attempt, present, recheck_status, head, diagnostic) in CASES {
        let temp = tempfile::tempdir().expect("temp dir");
        let work = temp.path().join("work");
        let bin = temp.path().join("bin");
        fs::create_dir_all(work.join("original-admission")).unwrap();
        fs::create_dir_all(&bin).unwrap();
        if present {
            fs::write(work.join("original-admission/admission.json"), "{}").unwrap();
        }
        let stubs = [
            ("gh", format!("#!/bin/sh\ncase \"$2\" in\n  */git/ref/heads/main) echo {TIP} ;;\n  *) echo '{{}}' ;;\nesac\n")),
            (
                "python3",
                format!(
                    "#!/bin/sh\ncase \"$3\" in\n  recheck) [ {recheck_status} -eq 0 ] && echo {ADMITTED}; exit {recheck_status} ;;\n  *) exit 0 ;;\nesac\n"
                ),
            ),
        ];
        for (name, body) in stubs {
            let path = bin.join(name);
            fs::write(&path, body).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let output_file = temp.path().join("github-output");
        let summary = temp.path().join("summary");
        fs::write(&output_file, "").unwrap();
        fs::write(&summary, "").unwrap();
        let output = Command::new("bash")
            .arg("-c")
            .arg(&script)
            .current_dir(&work)
            .env_clear()
            .env(
                "PATH",
                format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()),
            )
            .env("MODE", "push")
            .env("SCOPED", "true")
            .env("EVENT_NAME", "push")
            .env("EVENT_REVISION", "3333333333333333333333333333333333333333")
            .env("GITHUB_REPOSITORY", "owner/repo")
            .env("GITHUB_REPOSITORY_ID", "1")
            .env("GITHUB_RUN_ID", "42")
            .env("GITHUB_RUN_ATTEMPT", attempt)
            .env("GITHUB_OUTPUT", &output_file)
            .env("GITHUB_STEP_SUMMARY", &summary)
            .output()
            .expect("bash must be runnable");
        let written = fs::read_to_string(&output_file).unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let case = format!("attempt {attempt}, original {present}, recheck exit {recheck_status}");
        match head {
            Some(head) => {
                assert!(output.status.success(), "{case}: admitted, but failed:\n{stdout}");
                assert!(written.contains(&format!("head={head}\n")), "{case}: {written}");
                assert!(written.contains(&format!("admission_attempt={attempt}\n")), "{case}: {written}");
            }
            None => {
                assert!(!output.status.success(), "{case}: must fail admission");
                assert!(!written.contains("head="), "{case}: a refused retry emits no head: {written}");
                assert!(stdout.contains(diagnostic), "{case}: expected {diagnostic:?} in:\n{stdout}");
            }
        }
    }
}

/// `ci-infra-retry.yml` keeps the failed-jobs endpoint for the routes whose
/// retained outputs carry no admitted head (a pull request, a positively full
/// dispatch), and reruns a scoped request's admission job instead, fenced by
/// a read of `main`'s tip immediately before the POST. Run for real with a
/// recording `gh`: a stale head posts nothing, and a current one posts the
/// fence's endpoint right after the tip read.
#[cfg(unix)]
#[test]
fn the_lost_runner_retry_fences_a_scoped_rerun_on_mains_tip() {
    use std::os::unix::fs::PermissionsExt;

    let retry = named_job("ci-infra-retry.yml", "retry");
    assert!(
        job_condition(&retry).contains("github.event.workflow_run.run_attempt == 1"),
        "the retry is one-shot"
    );
    let retry_steps = steps(&retry);
    let failed_jobs = step_named(&retry_steps, "Rerun the failed jobs once").expect("the failed-jobs route");
    let rerun_admission = step_named(&retry_steps, "Rerun the admission job once while its head is main's tip")
        .expect("the admission route");
    assert_eq!(
        step_guard(failed_jobs).as_deref(),
        Some("${{ steps.decide.outputs.rerun == 'true' && steps.decide.outputs.route == 'failed-jobs' }}")
    );
    assert_eq!(
        step_guard(rerun_admission).as_deref(),
        Some("${{ steps.decide.outputs.rerun == 'true' && steps.decide.outputs.route == 'admission' }}")
    );
    let executable = executable_lines(&workflow("ci-infra-retry.yml"));
    assert_eq!(1, executable.matches("rerun-failed-jobs").count(), "one failed-jobs POST");
    assert!(!step_script(rerun_admission).contains("rerun-failed-jobs"));
    let runner_loss = read("scripts/ci/runner_loss.py");
    for fact in [
        r#"ADMISSION_JOB_NAME = "Admit CI request""#,
        r#"MODE_FULL_STEP = "mode-full""#,
        r#"return f"repos/{repo}/actions/jobs/{route['admission_job_id']}/rerun""#,
        "a dispatch is never assumed full",
    ] {
        assert!(runner_loss.contains(fact), "runner_loss.py must carry `{fact}`");
    }

    let script = step_script(rerun_admission);
    const TIP: &str = "1111111111111111111111111111111111111111";
    const ENDPOINT: &str = "repos/owner/repo/actions/jobs/77/rerun";
    for (fence_status, posts) in [(0, true), (3, false)] {
        let temp = tempfile::tempdir().expect("temp dir");
        let bin = temp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let log = temp.path().join("gh.log");
        let stubs = [
            (
                "gh",
                format!(
                    "#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$*\" in\n  *git/ref/heads/main*) echo {TIP} ;;\nesac\n",
                    log.display()
                ),
            ),
            (
                "python3",
                format!(
                    "#!/bin/sh\necho \"python3 $*\" >> '{}'\n[ {fence_status} -eq 0 ] && echo {ENDPOINT}; [ {fence_status} -eq 0 ] || echo 'admitted head is no longer main' >&2\nexit {fence_status}\n",
                    log.display()
                ),
            ),
        ];
        for (name, body) in stubs {
            let path = bin.join(name);
            fs::write(&path, body).unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        let summary = temp.path().join("summary");
        fs::write(&summary, "").unwrap();
        let output = Command::new("bash")
            .arg("-c")
            .arg(&script)
            .current_dir(temp.path())
            .env_clear()
            .env(
                "PATH",
                format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()),
            )
            .env("GITHUB_REPOSITORY", "owner/repo")
            .env("RUN_ID", "42")
            .env("GITHUB_STEP_SUMMARY", &summary)
            .output()
            .expect("bash must be runnable");
        assert!(
            output.status.success(),
            "fence exit {fence_status}: the step succeeds either way:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let calls: Vec<String> = fs::read_to_string(&log)
            .unwrap()
            .lines()
            .map(str::to_owned)
            .collect();
        let expected_prefix = [
            "api repos/owner/repo/git/ref/heads/main --jq .object.sha".to_owned(),
            format!("python3 scripts/ci/runner_loss.py fence --decision decision.json --main-tip {TIP}"),
        ];
        assert_eq!(calls[..2], expected_prefix, "the tip is read, then fenced, first");
        if posts {
            assert_eq!(calls[2..], [format!("api -X POST {ENDPOINT}")], "the POST follows the fence directly");
        } else {
            assert_eq!(calls.len(), 2, "a stale head posts nothing: {calls:?}");
            assert!(fs::read_to_string(&summary).unwrap().contains("Not rerun:"));
        }
    }
}

// --- AC11/AC4: sharding is gone; areas.json has no readers -------------------

/// No job passes `--partition`, and no shard identity appears in any result
/// (R7a/AC11).
#[test]
fn no_workflow_passes_partition() {
    let workflows = repo_root().join(".github/workflows");
    for entry in fs::read_dir(&workflows).expect("read .github/workflows") {
        let path = entry.expect("workflow entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yml") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = read(&format!(".github/workflows/{name}"));
        assert!(
            !source.contains("--partition"),
            "{name} must not pass nextest --partition; sharding is removed (R7a)"
        );
        assert!(
            !source.contains("BISCUIT_CI_SHARD") && !source.contains("BISCUIT_CI_AREA"),
            "{name} must not stamp the retired area/shard identity"
        );
    }
    let devops = read("just/devops.just");
    assert!(
        !devops.contains("BISCUIT_CI_AREA") && !devops.contains("BISCUIT_CI_SHARD"),
        "the staging recipes must not reference the retired area/shard identity"
    );
}

/// AC4: `areas.json` is deleted, and no workflow, recipe, or script reads it.
/// The guard GLOBS — a hardcoded file list cannot keep the repo clean (the
/// homelab justfile carried an areas.json reference while off the old list).
#[test]
fn areas_json_is_gone_and_has_no_readers() {
    assert!(
        !repo_root().join(".github/ci/areas.json").exists(),
        ".github/ci/areas.json must be deleted (Phase 5)"
    );

    let mut candidates: Vec<PathBuf> = Vec::new();
    let mut collect = |dir: &str, extensions: &[&str]| {
        let mut pending = vec![repo_root().join(dir)];
        while let Some(dir) = pending.pop() {
            for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display())) {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let name = path.file_name().unwrap().to_string_lossy().to_string();
                    let matches = name == "justfile"
                        || extensions
                            .iter()
                            .any(|ext| name.ends_with(&format!(".{ext}")));
                    if matches {
                        candidates.push(path);
                    }
                }
            }
        }
    };
    collect(".github/workflows", &["yml", "yaml"]);
    collect("just", &["just"]);
    collect("scripts", &["rs", "py", "sh"]);
    candidates.push(repo_root().join("justfile"));
    // One justfile per package area directory.
    for entry in fs::read_dir(repo_root()).expect("read repo root") {
        let path = entry.expect("root entry").path().join("justfile");
        if path.is_file() {
            candidates.push(path);
        }
    }

    assert!(
        candidates.len() > 30,
        "the glob itself must be non-vacuous (found {} files)",
        candidates.len()
    );
    for path in candidates {
        let source = fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
            .replace("\r\n", "\n");
        assert!(
            !source.contains("areas.json"),
            "{} must not read the deleted areas.json",
            path.display()
        );
    }
}

/// AC12: a declared tier is non-vacuous, and a package that owns its tests
/// declares the tier. The contract scans test definitions rather than nesting
/// workspace builds inside the test suite. Nested `cargo nextest list` calls
/// made this check depend on every unrelated package compiling on the host and
/// multiplied the same cold build across nextest's process-per-test workers.
fn nextest_filter(tier: &str, package: &str) -> String {
    let mut args = vec!["_tier_filter", tier];
    if !package.is_empty() {
        args.push(package);
    }
    let output = Command::new("just")
        .args(&args)
        .current_dir(repo_root())
        .output()
        .unwrap_or_else(|error| panic!("just _tier_filter {tier} {package} failed: {error}"));
    assert!(
        output.status.success(),
        "just _tier_filter {tier} {package} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("a filter expression")
        .trim()
        .to_owned()
}

/// Per-package test counts for the two non-default tiers.
#[derive(Debug, Clone, Copy, Default)]
struct TierCounts {
    l2: usize,
    browser: usize,
}

/// Repository-relative paths of `.rs` files the index records as regular files
/// (mode `100644` or `100755`) whose working-tree bytes Git reports free of
/// `level2_` and `browser_`, so [`tier_counts`] need not open them; empty when
/// Git cannot answer (no repository, as in an extracted CI archive), which
/// makes the walk read every file.
///
/// A test process's first open of each file costs about 0.8 ms on the native
/// Windows rig, most of this walk there; one single-threaded `git grep` reads
/// the same bytes faster. Only entries `ls-files -v` tags `H` qualify: for
/// assume-unchanged and skip-worktree entries Git greps the index blob, not
/// the working file. Git never greps a symlink (`120000`) entry, and does not
/// read through a working-tree symlink the index records as regular, so a
/// caller must still read every path whose working-tree entry is a symlink.
fn files_without_tier_markers(root: &Path) -> std::collections::BTreeSet<String> {
    let git = |args: &[&str]| -> Option<Vec<u8>> {
        let output = Command::new("git")
            .args(args)
            .arg(":(glob)**/*.rs")
            .current_dir(root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        match output.status.code() {
            Some(0) => Some(output.stdout),
            Some(1) if args.contains(&"grep") => Some(Vec::new()),
            _ => None,
        }
    };
    let paths = |output: Vec<u8>| -> Vec<String> {
        output
            .split(|&byte| byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect()
    };
    let (Some(listed), Some(matching)) = (
        // `-v -s` prints `<tag> <mode> <object> <stage>\t<path>`.
        git(&["ls-files", "-z", "-v", "-s", "--"]),
        // `grep.fullName` would print paths from the top of the repository
        // rather than relative to `root`, as `ls-files` does.
        git(&[
            "-c", "grep.fullName=false", "grep", "--threads", "1", "--no-color", "--no-textconv", "-a",
            "-l", "-z", "-F", "-e", "level2_", "-e", "browser_", "--",
        ]),
    ) else {
        return std::collections::BTreeSet::new();
    };
    let matching: std::collections::BTreeSet<String> = paths(matching).into_iter().collect();
    paths(listed)
        .into_iter()
        .filter_map(|entry| {
            let (stat, path) = entry.split_once('\t')?;
            let mut fields = stat.split(' ');
            let regular = fields.next() == Some("H")
                && matches!(fields.next(), Some("100644" | "100755"))
                && fields.nth(1) == Some("0");
            regular.then(|| path.to_owned())
        })
        .filter(|path| !matching.contains(path))
        .collect()
}

/// `cleared` holds repository-relative paths (under `root`) of regular files
/// known to hold no tier marker; see [`files_without_tier_markers`]. A path
/// whose working-tree entry is a symlink is read even when listed.
fn tier_counts(
    policy: &serde_json::Value,
    root: &Path,
    cleared: &std::collections::BTreeSet<String>,
) -> TierCounts {
    // Tier markers belong on the test function itself. Keeping that convention
    // makes ownership visible in source and prevents a helper module name from
    // silently moving ordinary tests out of L1.
    fn visit(
        dir: &std::path::Path,
        root: &Path,
        cleared: &std::collections::BTreeSet<String>,
        counts: &mut TierCounts,
    ) {
        for entry in
            fs::read_dir(dir).unwrap_or_else(|error| panic!("read {}: {error}", dir.display()))
        {
            let entry = entry.expect("source entry");
            let path = entry.path();
            // The listing's own type avoids a stat per entry, which costs a
            // handle open on native Windows; only a symlink is followed.
            let file_type = entry.file_type().expect("source entry type");
            let is_dir = file_type.is_dir() || (file_type.is_symlink() && path.is_dir());
            if is_dir {
                // A nested crate's tests belong to that crate, not to the
                // package being measured. `scripts/ci/fixtures/` holds one:
                // a scratch package the archive-portability suite COMPILES,
                // whose `level2_marker` and `browser_marker` targets exist to
                // prove a filterset reaches them from an archive. Counting
                // them here would make `repo-deps` declare tiers it does not
                // own — and it only started to matter when `scripts/` became a
                // root workspace member and so a gating package.
                let nested_crate = path.join("Cargo.toml").is_file();
                if !nested_crate
                    && path.file_name().and_then(|name| name.to_str()) != Some("target")
                {
                    visit(&path, root, cleared, counts);
                }
                continue;
            }
            if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
                continue;
            }
            let key = path.strip_prefix(root).ok().map(|relative| {
                relative
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/")
            });
            if !file_type.is_symlink() && key.is_some_and(|key| cleared.contains(&key)) {
                continue;
            }

            let source = fs::read_to_string(&path)
                .unwrap_or_else(|error| panic!("read {}: {error}", path.display()));
            // Only a name with one of these prefixes is counted, so a file
            // spelling neither cannot change a count; skipping its lines
            // saves most of the scan over the workspace's sources. `find`, not
            // `contains`: in this unoptimized test build `contains` measured
            // about 3x slower over the same 112 MB.
            if source.find("level2_").is_none() && source.find("browser_").is_none() {
                continue;
            }
            let mut test_attribute = false;
            for line in source.lines() {
                let line = line.trim();
                if let Some(attribute) = line.strip_prefix("#[") {
                    let attribute = attribute
                        .split(['(', ']'])
                        .next()
                        .unwrap_or_default()
                        .trim();
                    test_attribute |= attribute.rsplit("::").next().is_some_and(|name| {
                        matches!(name, "test" | "rstest" | "test_case" | "traced_test")
                    });
                    continue;
                }
                if line.is_empty() || line.starts_with("//") {
                    continue;
                }
                if test_attribute {
                    let mut words = line.split_whitespace();
                    while let Some(word) = words.next() {
                        if word != "fn" {
                            continue;
                        }
                        let name = words
                            .next()
                            .unwrap_or_default()
                            .split(['(', '<'])
                            .next()
                            .unwrap_or_default();
                        if name.starts_with("level2_") {
                            counts.l2 += 1;
                        } else if name.starts_with("browser_") {
                            counts.browser += 1;
                        }
                        break;
                    }
                }
                test_attribute = false;
            }
        }
    }

    let manifest = PathBuf::from(
        policy["manifest-path"]
            .as_str()
            .expect("a package manifest path"),
    );
    let mut counts = TierCounts::default();
    visit(
        manifest.parent().expect("manifest has a parent directory"),
        root,
        cleared,
        &mut counts,
    );
    counts
}

/// AC12 covers both non-default tiers in one process: declarations must own at
/// least one test, and owned tests must have a declaration so CI schedules them.
#[test]
fn declared_test_tiers_match_owned_tests() {
    assert_eq!(nextest_filter("L2", ""), "test(/(^|::)level2_/)");
    assert_eq!(nextest_filter("browser", ""), "test(/(^|::)browser_/)");

    let root = repo_root();
    let cleared = files_without_tier_markers(&root);
    for policy in gating_packages() {
        let package = policy["name"].as_str().expect("a package name");
        let tiers = policy["tests"]["tiers"]
            .as_array()
            .map(|tiers| {
                tiers
                    .iter()
                    .filter_map(|tier| tier.as_str())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let counts = tier_counts(&policy, &root, &cleared);

        assert_eq!(
            tiers.contains(&"L2"),
            counts.l2 > 0,
            "{package} must declare the L2 tier exactly when it owns level2_ tests (found {})",
            counts.l2
        );
        assert_eq!(
            tiers.contains(&"browser"),
            counts.browser > 0,
            "{package} must declare the browser tier exactly when it owns browser_ tests (found {})",
            counts.browser
        );
    }
}

/// The tier-marker prefilter clears only regular tracked files Git grepped:
/// a regular file the index records as a symlink, and (where a file symlink
/// can be made) tracked, retyped, and untracked `.rs` symlinks are all read.
/// `std::os::windows::fs::symlink_file` needs Developer Mode or elevation,
/// which no CI runner here guarantees.
#[test]
fn the_tier_marker_prefilter_reads_what_git_did_not_grep() {
    const MARKED: &str = "#[test]\nfn level2_marked() {}\n";
    let tree = tempfile::tempdir().expect("temp dir");
    let root = tree.path();
    let write = |relative: &str, body: &str| {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("has a parent")).expect("create dir");
        fs::write(path, body).expect("write fixture");
    };
    let git = |args: &[&str]| {
        let status = Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@invalid"])
            .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?}: {status}");
    };
    write("Cargo.toml", "");
    write("empty.txt", "");
    write("src/clean.rs", "fn main() {}\n");
    write("src/marked.rs", MARKED);
    write("src/link_mode.rs", "fn main() {}\n");
    #[cfg(unix)]
    {
        write("src/marked.txt", MARKED);
        std::os::unix::fs::symlink("marked.txt", root.join("src/tracked_link.rs"))
            .expect("create file symlink");
        write("src/retyped.rs", "fn main() {}\n");
    }
    git(&["init", "-q", "--object-format=sha1"]);
    git(&["add", "-A"]);
    git(&["commit", "-q", "--no-verify", "-m", "fixture"]);
    git(&[
        "update-index",
        "--cacheinfo",
        "120000,e69de29bb2d1d6434b8b29ae775ad8c2e48c5391,src/link_mode.rs",
    ]);
    write("src/link_mode.rs", MARKED);
    #[cfg(unix)]
    {
        fs::remove_file(root.join("src/retyped.rs")).expect("remove regular file");
        std::os::unix::fs::symlink("marked.txt", root.join("src/retyped.rs"))
            .expect("create file symlink");
        std::os::unix::fs::symlink("marked.txt", root.join("src/untracked_link.rs"))
            .expect("create file symlink");
    }
    // `src/retyped.rs` is still listed `100644`; only the walk's file type
    // keeps it read.
    let (expected, expected_cleared): (usize, &[&str]) = if cfg!(unix) {
        (5, &["src/clean.rs", "src/retyped.rs"])
    } else {
        (2, &["src/clean.rs"])
    };
    let policy = serde_json::json!({
        "manifest-path": root.join("Cargo.toml").to_string_lossy(),
    });

    let cleared = files_without_tier_markers(root);
    let counts = tier_counts(&policy, root, &cleared);

    assert_eq!(
        cleared.iter().map(String::as_str).collect::<Vec<_>>(),
        expected_cleared
    );
    assert_eq!(counts.l2, expected);
}

/// B5: a change touching only `gates = false` packages impacts packages but
/// schedules none. The fan-out gate must derive from the list the area matrix
/// expands, or that change fails the area-ci job at strategy evaluation.
#[test]
fn the_fan_out_gate_derives_from_the_scheduled_areas_not_the_impacted_list() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("has_packages=$(jq -r '.scheduled_areas | length > 0'"),
        "has_packages must be computed from the scheduled areas; the impacted \
         package list includes non-gating packages"
    );
    assert!(
        ci.contains("area: ${{ fromJSON(needs.scope.outputs.scheduled_areas) }}"),
        "the area matrix must expand the same list has_packages guards"
    );
    assert!(
        !ci.contains("has_packages=$(jq -r '.packages | length > 0'"),
        "deriving has_packages from the impacted list crashes a `gates = false`-only change"
    );
}

/// CI's own tooling is verified by two ordinary workspace members, so an input
/// one of their suites reads must select that OWNER — not a boolean flag whose
/// only consumer was a job outside the scheduling model.
#[test]
fn tooling_inputs_select_their_registered_suite_owner() {
    let policy = planner_tables();
    let declared = policy
        .lines()
        .find(|line| line.starts_with("pub const SUITE_OWNER_PREFIXES: "))
        .expect("ci-planner/lib/src/tables.rs must declare SUITE_OWNER_PREFIXES");
    for (prefix, owner) in [
        (".github/ci/", "repo-deps"),
        (".github/workflows/", "test-toolkit"),
        ("tools/test-audit/", "test-toolkit"),
    ] {
        assert!(
            declared.contains(&format!(r#"("{prefix}", &["{owner}"])"#)),
            "the planner must select {owner} for a change under {prefix}"
        );
    }
    // R13.4: `scripts/` is `repo-deps`'s own package directory, so ordinary
    // source ownership already selects it. A trigger here would double-select.
    assert!(
        !declared.contains(r#""scripts/""#),
        "`scripts/` must not be a trigger prefix; it is repo-deps's package directory"
    );

    for retired in ["CI_TOOLING_PREFIXES", "CI_TOOLING_PATHS"] {
        assert!(
            !policy.contains(retired),
            "{retired} is replaced by the suite-owner table; a flag nothing \
             schedules on cannot select a package"
        );
    }
    let ci = workflow("ci.yml");
    assert!(
        !ci.contains(".flags.ci_tooling"),
        "the scope job must emit no ci_tooling flag; ownership replaces it"
    );
}

/// Spec section 3: every registered suite has exactly one owner. This suite is
/// the evidence behind AC10, AC11, and AC14–AC17; `test-toolkit` owns it and
/// therefore has to gate.
#[test]
fn the_workflow_contract_suite_is_owned_by_test_toolkit() {
    let registry = suite_registry();
    assert_eq!(
        registry.get("test-toolkit-l1").and_then(|suite| suite.get("owner")).and_then(serde_json::Value::as_str),
        Some("test-toolkit"),
        "the registry must name this package's Cargo suite and its owner"
    );

    let manifest = read("tools/test-toolkit/Cargo.toml");
    assert!(
        !manifest.contains("gates = false"),
        "test-toolkit owns a registered suite, so it cannot opt out of gating"
    );
}

/// The archive-path guard's eligibility policy now exists twice — in
/// [`test_toolkit::archive_guard`] and in the planner, which must select the
/// guard from the same files the scanner will read. A path the planner selects
/// and the scanner then refuses is a cell that ran nothing, and a directory one
/// side skips and the other does not is a corpus nobody checks.
///
/// The two are compared as source text, the way
/// `tooling_inputs_select_their_registered_suite_owner` compares the ownership
/// table: the planner's tables are another package's source, and a test that
/// re-stated either list would be a third copy to keep in step.
#[test]
fn the_guards_eligibility_policy_agrees_across_the_language_boundary() {
    let policy = planner_tables();

    let skipped = rust_str_list(&policy, "ARCHIVE_GUARD_SKIPPED_DIRS");
    for (directory, _) in test_toolkit::archive_guard::SKIPPED_DIRS {
        assert!(
            skipped.iter().any(|entry| entry == directory),
            "the scanner skips `{directory}` and the planner does not, so a change \
             under it would select a scan that then refuses every file it was given; \
             add it to ARCHIVE_GUARD_SKIPPED_DIRS in ci-planner/lib/src/tables.rs"
        );
    }
    let declared = skipped.len();
    assert_eq!(
        declared,
        test_toolkit::archive_guard::SKIPPED_DIRS.len(),
        "the planner skips {declared} director(ies) and the scanner skips {}; a \
         directory only the planner skips is source nothing ever scans",
        test_toolkit::archive_guard::SKIPPED_DIRS.len()
    );

    let owned = rust_str_list(&policy, "ARCHIVE_GUARD_OWN_INPUTS");
    for (source, _) in test_toolkit::archive_guard::GUARD_OWN_SOURCES {
        assert!(
            owned.iter().any(|entry| entry == source),
            "`{source}` is excluded from the scan as one of the guard's own \
             sources, so editing it would select the guard nowhere; add it to \
             ARCHIVE_GUARD_OWN_INPUTS in ci-planner/lib/src/tables.rs"
        );
    }
    // The recipe, the selection rule, both registry bindings (the owner's
    // manifest and the planner's registry entry), the workflow holding the
    // guard's execution controls, and the cell contract that carries
    // `companions_only` are owned inputs the scanner has no opinion about, so
    // they are named here rather than derived. The planner's `.rs` sources
    // need no entry: the guard scans them, so they select it already.
    for extra in [
        "tools/test-toolkit/justfile",
        "ci-planner/lib/src/tables/suite_registry.json",
        "tools/test-toolkit/Cargo.toml",
        ".github/workflows/_package-ci.yml",
        "scripts/ci/cell_contract.py",
    ] {
        assert!(
            owned.iter().any(|entry| entry == extra),
            "changing `{extra}` changes what the guard runs or what selects it, \
             and must therefore select it"
        );
    }

    // Every entry names a file that is still there. An owned input is a path
    // literal in the planner's table and nothing there resolves it, so a
    // rename turns the entry into a rule that matches no change — the guard
    // stops being selected by the very input it is supposed to watch, and no
    // gate goes red. The count is compared too, so an entry added to the
    // table and not to this test's reasoning cannot pass unexamined.
    let root = repo_root();
    let entries = owned;
    assert_eq!(
        8,
        entries.len(),
        "ARCHIVE_GUARD_OWN_INPUTS declares {} entr(ies); update this contract \
         and `.github/ci/README.md` alongside the policy: {entries:?}",
        entries.len()
    );
    for entry in &entries {
        assert!(
            root.join(entry).exists(),
            "ARCHIVE_GUARD_OWN_INPUTS names `{entry}`, which no longer exists; a \
             renamed owned input is a selection rule that matches nothing and \
             silently stops scheduling the guard"
        );
    }
}

/// `python3` where it exists, `python` where only that name is installed, and
/// `None` on a host with neither.
///
/// Windows ships an App Execution Alias named `python3` that exits non-zero
/// into the Store, so only a successful `--version` counts as an interpreter.
fn python_interpreter() -> Option<&'static str> {
    ["python3", "python"].into_iter().find(|candidate| {
        Command::new(candidate)
            .arg("--version")
            .output()
            .is_ok_and(|probe| probe.status.success())
    })
}

/// The Rust planner's module tables (`ci-planner/lib/src/tables.rs`), the
/// planning constants every production caller runs.
fn planner_tables() -> String {
    read("ci-planner/lib/src/tables.rs")
}

/// The entries of the one-line `pub const NAME: &[&str] = &[...];` in `tables`.
fn rust_str_list(tables: &str, name: &str) -> Vec<String> {
    let line = tables
        .lines()
        .find(|line| line.starts_with(&format!("pub const {name}: &[&str] = &[")))
        .unwrap_or_else(|| panic!("ci-planner/lib/src/tables.rs must declare `{name}`"));
    let list = line.split_once("= &[").and_then(|(_, rest)| rest.rsplit_once("];")).expect("a list").0;
    list.split('"').skip(1).step_by(2).map(str::to_owned).collect()
}

/// The planner's suite registry (`ci-planner/lib/src/tables/suite_registry.json`),
/// keyed by suite name.
fn suite_registry() -> serde_json::Map<String, serde_json::Value> {
    let text = read("ci-planner/lib/src/tables/suite_registry.json");
    match serde_json::from_str(&text).expect("the suite registry is JSON") {
        serde_json::Value::Object(registry) => registry,
        other => panic!("the suite registry must be an object, found {other}"),
    }
}

/// The `archive-path-guard` entry of the planner's suite registry.
fn archive_guard_registry_entry() -> serde_json::Map<String, serde_json::Value> {
    match suite_registry().remove("archive-path-guard") {
        Some(serde_json::Value::Object(entry)) => entry,
        other => panic!("the suite registry must register the archive-path-guard suite, found {other:?}"),
    }
}

/// The archive-path companion reaches the required check through its lint
/// cell, package workflow, and area workflow.
#[test]
fn a_failing_archive_path_guard_blocks_the_merge_through_the_existing_fold() {
    assert!(!TARGET_CI_JOBS.contains(&"archive-path-guard"));
    assert_eq!(
        8,
        GATED_JOBS.len(),
        "the guard reaches ci-gate through `area-ci` and adds nothing to its \
         fold; ci-gate now folds {GATED_JOBS:?}"
    );
    assert!(
        GATED_JOBS.contains(&"area-ci"),
        "the whole chain hangs off `area-ci` being folded"
    );

    // The chain itself, one link per assertion.
    assert!(
        job_block("ci.yml", "  area-ci:").contains("uses: ./.github/workflows/_area-ci.yml"),
        "`area-ci` must call the area workflow"
    );
    assert!(
        job_block("_area-ci.yml", "  package-ci:")
            .contains("uses: ./.github/workflows/_package-ci.yml"),
        "the area's package fan-out must call the package workflow"
    );

    let lint = job_block("_package-ci.yml", "  lint:");
    assert!(
        !lint.contains("\n    continue-on-error:"),
        "a lint job that swallowed its own failure would hand `area-ci` a \
         success and the guard could never block"
    );
    // The companions-only fold: the companion's outcome IS the cell's, and
    // only `success` passes. Anything weaker lets a red guard merge.
    assert!(
        lint.contains(r#"if [ "$COMPANIONS_ONLY" = "true" ]; then"#)
            && lint.contains(r#"if [ "$result" = "success" ] && [ "$COMPANION" != "success" ]; then"#),
        "the lint producer must fail a companions-only cell whose companion did \
         not SUCCEED; `!= failure` would pass a companion that never ran"
    );
}

/// The other half of the specification's integration requirement: a guard-only
/// selection must neither invoke unrelated suites nor run without the plan
/// that scheduled it.
#[test]
fn a_guard_only_selection_runs_the_guard_and_nothing_else() {
    // The registry half. A `recipe` would attach the guard to the owner's L1
    // cell as well, which would run the same scan twice on Linux under two
    // different sets of evidence rules.
    let entry = archive_guard_registry_entry();
    assert_eq!(
        entry.get("lint_recipe").and_then(serde_json::Value::as_str),
        Some("cd tools/test-toolkit && just archive-path-guard"),
        "the guard's lint half must name the canonical recipe: {entry:?}"
    );
    assert!(
        !entry.contains_key("recipe"),
        "the guard must declare NO test half; with one it would also run as an \
         L1 companion: {entry:?}"
    );

    // The workflow half. Clippy is `if`-gated rather than deleted, so an
    // ordinary lint cell — every other cell — is untouched. The flag is the
    // plan cell's own, resolved through `cell_contract.py` like every other
    // execution input; no workflow input carries it.
    let lint = job_block("_package-ci.yml", "  lint:");
    assert!(
        lint.contains(
            "      - name: Lint source\n        id: clippy\n        if: ${{ steps.cell.outputs.companions_only != 'true' }}\n"
        ),
        "the clippy step must be skipped on a companions-only cell, and only there"
    );
    assert!(
        lint.contains("COMPANIONS_ONLY: ${{ steps.cell.outputs.companions_only }}"),
        "the status fold must read the same cell output the clippy gate reads"
    );
    assert!(
        read("scripts/ci/cell_contract.py")
            .contains(r#""companions_only": "true" if cell.get("companions_only") else "","#),
        "the cell contract must carry the planner's field to the lint job"
    );
    for name in ["_area-ci.yml", "_package-ci.yml"] {
        assert!(
            !read(&format!(".github/workflows/{name}")).contains("lint-companions-only"),
            "{name} must not reintroduce a workflow input for a cell field"
        );
    }

    // The execution half. The guard runs because the plan's cell names it, so
    // a run that lost its plan must fail rather than run or skip the guard on
    // a guess. The plan is downloaded, resolved once through the cell
    // contract, and the companion runner reads that resolution's output.
    let download = lint
        .split_once("      - name: Download the resolved execution plan\n")
        .map(|(_, rest)| rest.split("\n      - name: ").next().unwrap_or("").to_owned())
        .expect("the lint job must download the plan it points the guard at");
    assert!(
        download.contains("name: ${{ inputs.plan-artifact }}")
            && download.contains("path: ci-artifacts/ci-resolved-plan"),
        "the download must land the run's one plan artifact where the cell \
         contract reads it: {download}"
    );
    assert!(
        !download.contains("continue-on-error") && !download.contains("if:"),
        "a lost plan artifact must FAIL this job. Tolerating or skipping it \
         would leave the cell with no contract to say which companions it \
         owes: {download}"
    );
    assert_eq!(
        1,
        lint.matches("      - name: Download the resolved execution plan\n").count(),
        "the cell contract reads the one downloaded plan"
    );
    assert!(
        lint.contains(
            "python3 scripts/ci/cell_contract.py \\\n            --plan ci-artifacts/ci-resolved-plan/resolved-plan.json \\\n"
        ),
        "the lint job must resolve its cell from the downloaded plan"
    );
    let companion = lint
        .split_once("      - name: Run companion lint suites\n")
        .map(|(_, rest)| rest.split("\n      - name: ").next().unwrap_or("").to_owned())
        .expect("the lint job must run its companion lint suites");
    assert!(
        companion.contains("if: ${{ !cancelled() && steps.cell.outputs.companion_suites != '[]' }}")
            && companion.contains("COMPANION_SUITES: ${{ steps.cell.outputs.companion_suites }}")
            && companion.contains(r#"--suites "$COMPANION_SUITES""#),
        "the companion runner must run exactly the suites the cell contract \
         resolved: {companion}"
    );
    assert!(
        !lint.contains("BISCUIT_ARCHIVE_GUARD_PLAN"),
        "the guard scans the full tree and reads no plan; the retired scope \
         variable must not come back"
    );
}

/// The specification's "one scheduler", as a negative: no consumer on the
/// guard's execution path takes a diff of its own.
///
/// The planner's diff decides whether the guard runs; the guard itself scans
/// the full tree. A second `git diff` on the execution path would be a second
/// scheduler, deciding against a base the planner never used.
#[test]
fn no_guard_consumer_derives_its_own_source_scope() {
    // The planner's own diff is the only one. `ci.yml`'s scope job takes it
    // and every consumer reads the plan that job publishes.
    let mut deriving: Vec<String> = Vec::new();
    let workflows = repo_root().join(".github/workflows");
    let mut entries: Vec<PathBuf> = fs::read_dir(&workflows)
        .expect("the workflow directory must be readable")
        .map(|entry| entry.expect("workflow directory entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "yml"))
        .collect();
    entries.sort();
    for path in entries {
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .expect("workflow file names are UTF-8")
            .to_owned();
        for job in jobs(&workflow(&name)) {
            if job.contains("git diff --name-") {
                let header = job.lines().next().unwrap_or("").trim().to_owned();
                deriving.push(format!("{name}:{}", header.trim_end_matches(':')));
            }
        }
    }
    assert_eq!(
        vec!["ci.yml:scope".to_string()],
        deriving,
        "exactly one job may take a source diff — the one that resolves the plan"
    );

    // The recipe, which every caller reaches, including a standalone run.
    let recipe = read("tools/test-toolkit/justfile")
        .split_once("\narchive-path-guard:\n")
        .map(|(_, rest)| {
            rest.split("\n\n")
                .next()
                .expect("the recipe has a body")
                .to_owned()
        })
        .expect("tools/test-toolkit/justfile must define the guard recipe");
    assert!(
        !recipe.contains("git "),
        "the canonical recipe must not take a diff: {recipe}"
    );

    // The lint job and the local runner, which are the two callers of that
    // recipe.
    let lint = job_block("_package-ci.yml", "  lint:");
    assert!(
        !lint.contains("git diff") && !lint.contains("--name-only"),
        "the lint job must not take a diff of its own"
    );
    let local = read("just/ci-local.just")
        .split_once("        if (( run_lint == 1 )) && [[ \"${guard_planned}\" == \"true\" ]]; then\n")
        .map(|(_, rest)| {
            rest.split("\n        if (( run_test")
                .next()
                .expect("the guard block is followed by the test block")
                .to_owned()
        })
        .expect("just/ci-local.just must run the planned guard");
    assert!(
        !local.contains("git diff"),
        "the local run must not take a diff of its own either: {local}"
    );
}

/// Every selection boundary takes the deletion status from its one diff and
/// declares it to the planner.
///
/// `--name-only` prints a removed path and a modified path identically, so the
/// planner's `--deleted` argument existed with no caller able to reach it,
/// `change_inventory.deleted` was empty on every hosted and local run, and the
/// guard had to read an absent file as "probably a deletion". Source contracts
/// here; `scripts/ci/test_ci_local.py`, `scripts/ci/test_diff_scope.py`,
/// and repo-deps' `ci_push::tests::git` run the three boundaries against real
/// repositories that delete and rename.
#[test]
fn every_selection_boundary_declares_its_deletions_to_the_planner() {
    let boundaries = [
        (".github/workflows/ci.yml", job_block("ci.yml", "  scope:")),
        ("just/ci-local.just", read("just/ci-local.just")),
    ];
    for (name, source) in &boundaries {
        assert!(
            source.contains("git diff --name-status -z"),
            "{name} must take the deletion status from its diff, not `--name-only`"
        );
        assert!(
            !source.contains("git diff --name-only"),
            "{name} must not keep a second, status-blind diff"
        );
        assert!(
            source.contains("scripts/ci/diff_scope.py"),
            "{name} must render its diff through the one shared parser, which is \
             what emits `--deleted`"
        );
    }

    // The pre-push hook launches `ci-push`, which diffs the committed trees
    // itself and writes the same arguments file; `ci_push::tests::git` holds
    // its bytes equal to `diff_scope.py`'s for one diff.
    assert!(
        read(".githooks/pre-push").contains("--bin ci-push"),
        "the pre-push hook must hand the push to ci-push"
    );
    let rust = read("scripts/ci-push/git.rs");
    assert!(
        rust.contains(r#"push(b"--deleted")"#),
        "ci-push must declare deletions to the planner"
    );

    // And the parser is the only other thing that emits the argument, so a
    // further boundary cannot hand-roll a list that drifts from these.
    let parser = read("scripts/ci/diff_scope.py");
    assert!(
        parser.contains(r#"parts.extend((b"--deleted", path))"#),
        "scripts/ci/diff_scope.py must emit the planner's repeatable --deleted argument"
    );
}

/// The registry's `lint_recipe` and its `just` tuple are two spellings of one
/// recipe. `validate_package_ci` already proves the TUPLE names a recipe the
/// justfile defines; what it cannot see is the two drifting apart, which would
/// leave the tuple's check green while the lint cell shelled out to something
/// else.
#[test]
fn the_guards_lint_recipe_and_its_just_tuple_name_the_same_recipe() {
    let entry = archive_guard_registry_entry();
    assert_eq!(
        entry.get("just"),
        Some(&serde_json::json!([["tools/test-toolkit", "archive-path-guard"]])),
        "the registry must declare the guard's recipe as a `just` pair so \
         `validate_package_ci` checks it exists: {entry:?}"
    );
    assert_eq!(
        entry.get("lint_recipe").and_then(serde_json::Value::as_str),
        Some("cd tools/test-toolkit && just archive-path-guard"),
        "the lint recipe must be the same directory and recipe as that pair: {entry:?}"
    );
    // And the definition itself, because a contract that only compared the two
    // strings would stay green while both named a recipe nobody defines.
    assert!(
        read("tools/test-toolkit/justfile").contains("\narchive-path-guard:\n"),
        "tools/test-toolkit/justfile must define the `archive-path-guard` recipe"
    );
}

/// AC15: the planner replicates sniff's area rule and owns no mapping of its
/// own, so the contract that asks the real binary belongs ON the merge path.
/// It is a job of its own — not a companion suite of `repo-deps`, whose cell is
/// an archive consumer and must not go red for a sniff compile error — scoped
/// by its own planner flag and folded by
/// `ci-gate` like every other blocking job. `area-drift.yml` keeps only the
/// nightly backstop, because a planner defect could skip the gate job itself.
#[test]
fn the_area_drift_contract_is_enforced_on_the_merge_path() {
    let tables = planner_tables();
    for source in [
        r#"pub const AREA_DRIFT_PREFIXES: &[&str] = &["sniff/"];"#,
        r#"pub const AREA_DRIFT_MANIFEST: &str = "Cargo.toml";"#,
    ] {
        assert!(
            tables.contains(source),
            "ci-planner/lib/src/tables.rs must declare `{source}` — sniff and every \
             package manifest are the inputs ordinary package selection cannot see"
        );
    }
    // The planner's own copy of sniff's rule moves one side of the equivalence.
    let rule = "ci-planner/lib/src/policy/toolchain.rs";
    assert!(read(rule).contains("pub fn package_area("), "{rule} holds the planner's area rule");
    assert!(
        rust_str_list(&tables, "AREA_DRIFT_PATHS").contains(&rule.to_owned()),
        "a change to the planner's area rule must schedule the area-drift job"
    );
    assert!(
        read("ci-planner/lib/src/selection/scope.rs").contains(r#"flags.insert("area_drift", area_drift);"#),
        "the resolved plan must carry the area_drift flag"
    );

    let ci = workflow("ci.yml");
    assert!(
        ci.contains("area_drift=$(jq -r '.flags.area_drift'"),
        "the scope job must emit the derived area_drift flag"
    );

    let leg = job_block("ci.yml", "  area-drift:");
    assert!(
        leg.contains("needs.scope.outputs.area_drift == 'true'"),
        "the area-drift job must be gated on the scope-derived flag"
    );
    // Both sides come from the tree under test, and the class is handed the
    // planner it built rather than the pinned one scope ran.
    let backstop_source = workflow("area-drift.yml");
    for backstop_or_leg in [leg.as_str(), backstop_source.as_str()] {
        assert!(
            backstop_or_leg.contains("cargo build --locked --release -p sniff-detection-cli -p ci-planner-cli"),
            "the area-drift job must build the area authority and the planner it compares"
        );
        assert!(
            backstop_or_leg.contains(r#"export BISCUIT_CI_PLANNER="${GITHUB_WORKSPACE}/target/release/ci-planner""#),
            "the area-drift contracts must run the planner built from this tree"
        );
        assert!(!executable_lines(backstop_or_leg).contains("affected_scope.py"));
    }
    // The guard turns an unprovisioned binary into a failure. Without it the
    // job would report three green tests having run nothing — the exact shape
    // this contract exists to prevent.
    assert!(
        leg.contains(r#"BISCUIT_REQUIRE_SNIFF: "1""#),
        "the area-drift job must set BISCUIT_REQUIRE_SNIFF so an absent sniff fails"
    );
    assert!(
        leg.contains("python3 scripts/ci/test_resolved_plan.py AreaGroupingTests"),
        "the area-drift job must run the contract class, not the whole suite"
    );
    // Folding is asserted structurally by `ci_gate_is_the_single_required_check`
    // against `GATED_JOBS`; named here so the two cannot drift apart silently.
    assert!(
        GATED_JOBS.contains(&"area-drift"),
        "ci-gate must fold the area-drift job"
    );

    // The standalone workflow is the backstop for a planner defect that would
    // skip the gate job. Its pull-request leg would now duplicate that job on
    // the same pull request.
    let backstop = workflow("area-drift.yml");
    assert!(
        backstop.contains("schedule:") && backstop.contains("workflow_dispatch:"),
        "area-drift.yml must keep the scheduled and manual backstop legs"
    );
    assert!(
        !backstop.contains("pull_request:"),
        "area-drift.yml must not re-run the gate job's class on the same pull request"
    );
}

/// Every host-tool guard in the CI Python suites, the workflow job that
/// provisions its tools, and the tools that job therefore declares.
///
/// Rows are `(invocation, workflow, job header, tools)`, where `invocation` is
/// what the step's body actually names. Most of these suites no longer appear
/// in a workflow by filename: they are `repo-deps`' companion suites, dispatched
/// from one step by `companion_suites.py` against `SUITE_REGISTRY`, so the
/// runner is what the row can point at.
///
/// The declaration is per step rather than a blanket fail under `CI` because
/// the two surfaces provision different things: the companion step installs
/// `just` and runs where Cargo, `jq`, and a modern Bash already are, while
/// `area-drift` is the only job anywhere that builds `sniff`.
const TOOL_GUARD_DECLARATIONS: &[(&str, &str, &str, &[&str])] = &[
    (
        "companion_suites.py",
        "_package-ci.yml",
        "  test:",
        &["CARGO", "JUST", "JQ", "BASH"],
    ),
    ("test_resolved_plan.py", "ci.yml", "  area-drift:", &["SNIFF"]),
    ("test_resolved_plan.py", "area-drift.yml", "  sniff-area-drift:", &["SNIFF"]),
];

/// The one step of `job` whose body mentions `needle`, as source.
///
/// Step-level rather than job-level because a `BISCUIT_REQUIRE_*` set on some
/// other step of the same job reaches the suite's process not at all.
fn step_containing(job: &str, needle: &str) -> String {
    job.split("\n      - ")
        .find(|step| step.contains(needle))
        .unwrap_or_else(|| panic!("no step of this job runs `{needle}`"))
        .to_string()
}

/// A guard on a host tool must skip on a developer host and FAIL in the job
/// that provisioned the tool, and its skip must name where the contract is
/// enforced. `BISCUIT_REQUIRE_<TOOL>` is how a job declares the tool present;
/// a declaration no job sets is the same silent skip wearing a different hat,
/// so both directions are closed here.
#[test]
fn every_tool_guard_declaration_is_set_by_the_job_that_enforces_it() {
    let mut declared: Vec<String> = Vec::new();
    for (suite, file, header, tools) in TOOL_GUARD_DECLARATIONS {
        let job = job_block(file, header);
        let step = step_containing(&job, &format!("scripts/ci/{suite}"));
        for tool in *tools {
            let variable = format!("BISCUIT_REQUIRE_{tool}");
            // Cargo is declared exactly where the row ran Cargo work: a
            // Bash-only companion row provisions no Cargo, so declaring it
            // present there would be the false declaration this guards.
            let conditional = *tool == "CARGO"
                && step.contains(&format!(
                    "{variable}: ${{{{ steps.cell.outputs.cargo_work == 'true' && '1' || '' }}}}"
                ));
            assert!(
                step.contains(&format!("{variable}: \"1\"")) || conditional,
                "{file}'s `{}` job runs {suite} and provisions {tool}, so that step \
                 must set {variable} — without it the guard skips and reports a green \
                 cell that verified nothing",
                header.trim().trim_end_matches(':')
            );
            declared.push(variable);
        }
    }

    // The reverse direction: a variable a workflow sets that no guard reads is
    // as dead as one no workflow sets.
    let workflows = repo_root().join(".github/workflows");
    for entry in fs::read_dir(&workflows).expect("read .github/workflows") {
        let path = entry.expect("workflow entry").path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("yml") {
            continue;
        }
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        let source = read(&format!(".github/workflows/{name}"));
        for line in source.lines() {
            let Some(start) = line.find("BISCUIT_REQUIRE_") else {
                continue;
            };
            let variable: String = line[start..]
                .chars()
                .take_while(|character| character.is_ascii_uppercase() || *character == '_')
                .collect();
            let variable = variable.trim_end_matches('_').to_string();
            assert!(
                declared.contains(&variable),
                "{name} mentions {variable}, which no guard in TOOL_GUARD_DECLARATIONS reads"
            );
        }
    }
}

/// One mechanism, not thirteen. `tool_guard.require_tools` is the only place a
/// CI Python suite may decide that an absent host tool means skip: it forces
/// every caller to name the enforcing job, and it fails where that job declared
/// the tool. A suite that reaches for `unittest.skipUnless(shutil.which(...))`
/// again has reintroduced the guard that can only ever skip.
#[test]
fn no_ci_python_suite_gates_a_host_tool_outside_the_shared_guard() {
    let directory = repo_root().join("scripts/ci");
    let mut suites_using_the_guard = 0;
    for entry in fs::read_dir(&directory).expect("read scripts/ci") {
        let path = entry.expect("scripts/ci entry").path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        if !name.starts_with("test_") || !name.ends_with(".py") {
            continue;
        }
        let source = read(&format!("scripts/ci/{name}"));
        if source.contains("require_tools(") {
            suites_using_the_guard += 1;
        }
        for line in source.lines() {
            assert!(
                !(line.contains("skipUnless") && line.contains("which(")),
                "{name} gates a host tool with skipUnless: `{}` — use \
                 tool_guard.require_tools, which names its enforcing job and fails \
                 where that job provisioned the tool",
                line.trim()
            );
        }
    }
    assert!(
        suites_using_the_guard >= 3,
        "the three suites holding host-tool guards must all reach the shared \
         mechanism; found {suites_using_the_guard}"
    );

}

/// The artifact publisher writes the owner measurement AC8 is read from, and it
/// is CommonJS that no Cargo package and no pnpm workspace entry selects. With
/// the tooling leg retired, the registry is the only thing that can schedule
/// it: a suite absent from `SUITE_REGISTRY` and from its owner's declared
/// companions runs nowhere, which is the silent gap this whole family closes.
#[test]
fn the_owner_measurement_publisher_suite_is_scheduled_by_the_registry() {
    let registry = serde_json::Value::Object(suite_registry()).to_string();
    assert!(
        registry.contains("scripts/ci/artifacts/*.test.cjs"),
        "SUITE_REGISTRY must schedule the artifact publisher's Node suite; \
         no Cargo package or pnpm workspace entry selects it, so without an \
         entry it runs nowhere"
    );
    // A bare directory argument is resolved as a module, so the pattern must
    // reach `node --test` quoted and unexpanded, and the suite needs the
    // pinned Node the `node` attribute provisions.
    assert!(
        registry.contains("node --test 'scripts/ci/artifacts/*.test.cjs'"),
        "the publisher suite must be invoked by quoted glob, not by directory"
    );

    let manifest = read("scripts/Cargo.toml");
    assert!(
        manifest.contains("artifact-publisher"),
        "`repo-deps` must declare the publisher suite among its companion \
         suites; a registry entry nobody owns is scheduled for no cell"
    );
}

/// B3/B4: the WSL guest must have `jq` before its native-prerequisites step
/// parses with it, and the package's declared L1 slow-test contract must reach
/// the guest or darkmatter's L1 suite silently narrows on wsl2-ubuntu only.
#[test]
fn the_wsl_leg_provisions_jq_and_forwards_the_slow_test_contract() {
    let wsl = workflow("_wsl-ci.yml");
    assert!(
        wsl.contains("xz-utils jq python3"),
        "the WSL guest must be provisioned with jq — the native-prerequisites step \
         parses with it before anything could install it — and with python3, which \
         the guest's own completeness validator needs and no compiler can supply \
         (ruling R2)"
    );
    let apt = wsl
        .split("- name: Install guest packages")
        .nth(1)
        .expect("_wsl-ci.yml must install its guest packages in a named step");
    let apt = &apt[..apt.find("\n      - name:").unwrap_or(apt.len())];
    assert!(
        apt.contains("python3 --version") && apt.contains("jq --version"),
        "reachability is proved in the SAME step that installs: a package apt \
         installed but cannot execute is a provisioning failure, and finding that \
         out after the suite reads as a validator defect"
    );
    assert!(
        wsl.contains("export BISCUIT_L1_INCLUDE_SLOW='${{ steps.cell.outputs.l1_include_slow }}'"),
        "the guest must export the package's l1-include-slow contract, resolved \
         from the plan; without it darkmatter's L1 narrows on wsl2-ubuntu alone"
    );
    // Twice: the gate and the expected-test listing must agree about which
    // tests the cell owes, or the comparison is between two different suites.
    assert_eq!(
        2,
        wsl.matches("export BISCUIT_L1_INCLUDE_SLOW=").count(),
        "the listing and the gate must select from one slow-test contract"
    );
}

#[test]
fn the_wsl_guest_runs_and_lists_the_narrowing_its_capture_records() {
    let steps = steps(&job_block("_wsl-ci.yml", "  wsl:"));
    let narrow = "export BISCUIT_TEST_NARROW='${{ steps.cell.outputs.test_filter }}'";
    for name in ["List this cell's expected tests", "Run Level 1 tests from the archive"] {
        let step = step_named(&steps, name).unwrap_or_else(|| panic!("_wsl-ci.yml must define `{name}`"));
        assert!(
            step_script(step).contains(narrow),
            "`{name}` must apply the cell's planned narrowing: the capture records it as the \
             run's selection, so a guest run of the whole tier would prove a selection it never ran"
        );
    }
    let capture = step_named(&steps, "Begin this cell's attempt capture in the guest")
        .expect("_wsl-ci.yml must begin its attempt capture in a named step");
    assert!(
        step_env(capture).contains(&("TEST_FILTER".to_owned(), "${{ steps.cell.outputs.test_filter }}".to_owned())),
        "the capture's `--filter` must come from the same planned output the guest runs"
    );
}

// ---------------------------------------------------------------------------
// The area-owned CI presentation
//
// Phase 2 of `fixes/2026-09-11-cicd-cleanup/plan.md` froze these as pending
// contracts; Phase 6 and the review-5 accepted-gap publisher implemented every
// one, so they are all ordinary assertions now and a regression fails this
// suite. The Rust `pending_contract` wrapper survives in
// `scripts/ci-rollup-tests.rs`; the Python twin is
// `scripts/ci/pending_contracts.py`.
// ---------------------------------------------------------------------------

/// The workflows whose job names reach a reader through the Actions graph and
/// the PR Checks tab.
const READER_FACING_WORKFLOWS: [&str; 4] =
    ["ci.yml", "_area-ci.yml", "_package-ci.yml", "_wsl-ci.yml"];

/// A job's declared `name:`, when it has one.
fn job_name(block: &str) -> Option<String> {
    block
        .lines()
        .find(|line| line.starts_with("    name:"))
        .map(|line| line.trim_start_matches("    name:").trim().to_owned())
}

/// Jobs that can be skipped as a whole *and* carry an expression in their name.
///
/// GitHub never evaluates the matrix context for a job skipped through `if:` or
/// `needs:`, so the whole matrix collapses into one skipped job labelled with
/// the raw expression. Run 34638047631 produced 63 such entries.
fn skippable_jobs_with_expression_names() -> Vec<String> {
    let mut offenders = Vec::new();
    for file in READER_FACING_WORKFLOWS {
        let source = workflow(file);
        for block in jobs(&source) {
            let header = block.lines().next().unwrap_or("").trim().to_owned();
            let skippable = block.contains("\n    if:") || block.contains("\n    needs:");
            match job_name(&block) {
                Some(name) if skippable && name.contains("${{") => {
                    offenders.push(format!("{file}:{header} name: {name}"));
                }
                _ => {}
            }
        }
    }
    offenders
}

/// Every tier's cell runs through the same steps of `_package-ci.yml`, so the
/// one wiring here narrows L1, L2, and browser cells alike.
#[test]
fn both_producers_list_capture_and_run_the_planned_selection() {
    let filter = "${{ steps.cell.outputs.test_filter }}";
    let selectors = "${{ steps.cell.outputs.selectors }}";
    let wsl = steps(&job_block("_wsl-ci.yml", "  wsl:"));
    let native = steps(&job_block("_package-ci.yml", "  test:"));
    let step = |steps: &[String], name: &str| {
        step_named(steps, name).unwrap_or_else(|| panic!("a producer must define `{name}`")).clone()
    };
    let list = step_env(&step(&native, "List this cell's expected tests"));
    assert!(list.contains(&("BISCUIT_TEST_NARROW".to_owned(), filter.to_owned())), "{list:?}");
    assert!(list.contains(&("BISCUIT_TEST_SELECTORS".to_owned(), selectors.to_owned())), "{list:?}");
    let capture = step_env(&step(&native, "Begin this cell's attempt capture"));
    assert!(capture.contains(&("TEST_FILTER".to_owned(), filter.to_owned())), "{capture:?}");
    let run = step_env(&step(&native, "Run planned tests"));
    assert!(run.contains(&("BISCUIT_TEST_NARROW".to_owned(), filter.to_owned())), "{run:?}");
    let guest_list = step(&wsl, "List this cell's expected tests");
    assert!(step_script(&guest_list).contains(&format!("export BISCUIT_TEST_SELECTORS='{selectors}'")));
}

/// A narrowed L2 run asks `backend-proof` only about the backends its selected
/// tests use, and no recipe leaves the filter in its tests' environment, where
/// a nested `just _test` would narrow itself to it.
#[test]
fn each_tier_recipe_consumes_its_filter_and_fails_on_an_empty_selection() {
    let devops = read("just/devops.just");
    for recipe in ["_test", "_test_l2", "_test_browser"] {
        let start = devops.find(&format!("\n{recipe} pkg")).unwrap_or_else(|| panic!("just/devops.just must define `{recipe}`"));
        let body = &devops[start + 1..];
        let body = &body[..body.find("\n# ").unwrap_or(body.len())];
        assert!(body.contains("no_tests=fail"), "`{recipe}` must fail a narrowed run that selects nothing");
        assert!(body.contains("unset BISCUIT_TEST_NARROW"), "`{recipe}` must not hand its filter to the tests");
        assert_eq!(body.contains("--narrowed"), recipe == "_test_l2", "{recipe}");
    }
}

/// AC10.
#[test]
fn no_skippable_job_is_labelled_with_an_unresolved_expression() {
    let offenders = skippable_jobs_with_expression_names();
    assert!(
        offenders.is_empty(),
        "{} job(s) are skippable and labelled with an unresolved \
         expression:\n  {}",
        offenders.len(),
        offenders.join("\n  ")
    );
}

/// AC10, from the other side: a skippable job must still be *identifiable*.
///
/// Dropping `name:` is what makes the label static, because GitHub falls back
/// to the job id (and appends the matrix values when the job does expand). A
/// job that instead kept a static but uninformative name would satisfy the
/// test above and tell a reader nothing.
#[test]
fn every_skippable_job_has_a_static_human_readable_identity() {
    let mut checked = 0;
    for file in READER_FACING_WORKFLOWS {
        let source = workflow(file);
        for block in jobs(&source) {
            let id = block
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches(':')
                .to_owned();
            if !(block.contains("\n    if:") || block.contains("\n    needs:")) {
                continue;
            }
            checked += 1;
            let label = job_name(&block).unwrap_or_else(|| id.clone());
            assert!(
                label.len() >= 4 && label.chars().any(|c| c.is_ascii_alphabetic()),
                "{file}: skippable job `{id}` collapses to the label {label:?}, \
                 which names nothing a reader can act on"
            );
        }
    }
    assert!(
        checked >= 8,
        "expected the reader-facing workflows to contain skippable jobs; found {checked}"
    );
}

// --- legible names: the frozen naming contract --------------------------------
//
// The reader-facing names of the four workflows, as the legible-CI-names
// convention fixes them. `None` means the job keeps NO `name:`: GitHub then
// renders the job id plus the row's four values (`test (research, L1,
// ubuntu-latest, ubuntu-latest)`), which `scripts/ci/runner_loss.py` reads to
// attribute a lost runner. A static name keeps those values (GitHub appends
// them: `Run tests (research, L1, …)`) but replaces the job id the reader
// matches; an expression name renders raw when the job is skipped. A
// `Some(..)` on a matrix job (`preflight`) therefore
// renders with its matrix value appended when it runs, and as the bare name
// when skipped (display check run 42963148323).

/// One job: identifier and its declared display name.
type JobNaming = (&'static str, Option<&'static str>);

/// One workflow: file, title, and every job in file order.
struct WorkflowNaming {
    file: &'static str,
    title: &'static str,
    jobs: &'static [JobNaming],
}

const NAMING_CONTRACT: [WorkflowNaming; 4] = [
    WorkflowNaming {
        file: "ci.yml",
        title: "Continuous integration",
        jobs: &[
            ("validation", Some("Admit CI request")),
            ("promote", Some("Promote merged evidence")),
            ("scope", Some("Choose required work")),
            ("release-guard", Some("Release guard")),
            ("preflight", Some("Verify build prerequisites")),
            ("build", None),
            ("area-ci", None),
            ("area-drift", Some("Verify package area mapping")),
            ("permission-scope", Some("Report permission changes")),
            ("ci-gate", Some("ci-gate")),
            ("publish-observations", Some("Publish test observations")),
            ("ci-reporting", Some("Report CI results (advisory)")),
            ("post-merge-record", Some("Record post-merge observations (advisory)")),
        ],
    },
    WorkflowNaming {
        file: "_area-ci.yml",
        title: "Package area checks",
        jobs: &[
            ("package-ci", Some("Run package work")),
            ("accepted-gaps", Some("Publish accepted capability gaps")),
            ("coverage-audit", Some("Check required results")),
        ],
    },
    WorkflowNaming {
        file: "_package-ci.yml",
        title: "Package checks",
        jobs: &[
            ("check", None),
            ("test", None),
            ("lint", None),
            ("wsl2", None),
        ],
    },
    WorkflowNaming {
        file: "_wsl-ci.yml",
        title: "WSL2 tests",
        jobs: &[("wsl", Some("Run guest tests"))],
    },
];

/// Step display names that the convention replaces: the workflows each old
/// name appears in, the old name, and its replacement.
const STEP_RENAMES: [(&[&str], &str, &str); 11] = [
    (&["_package-ci.yml"], "cargo check (declared kinds no test gate compiles)", "Check compilation of declared targets"),
    (&["_package-ci.yml"], "Tests", "Run planned tests"),
    (&["_package-ci.yml"], "Companion suites", "Run companion test suites"),
    (&["_package-ci.yml"], "Lint", "Lint source"),
    (&["_package-ci.yml"], "Companion suites (lint)", "Run companion lint suites"),
    (&["_package-ci.yml", "_wsl-ci.yml"], "Certify this cell's completeness", "Verify all expected results reported"),
    (&["_wsl-ci.yml"], "L1 tests from the archive", "Run Level 1 tests from the archive"),
    (&["_wsl-ci.yml"], "Upload wsl2-ubuntu L1 JUnit", "Upload WSL2 Level 1 test results"),
    (&["_wsl-ci.yml"], "Guest post-mortem", "Collect guest diagnostics"),
    (&["_wsl-ci.yml"], "Host post-mortem", "Collect host diagnostics"),
    (&["_area-ci.yml"], "Enforce coverage completeness and exceptions", "Verify required results and policy exceptions"),
];

/// A workflow's top-level `name:`.
fn workflow_title(source: &str) -> String {
    source
        .lines()
        .find_map(|line| line.strip_prefix("name:"))
        .map(|title| title.trim().to_owned())
        .expect("every reader-facing workflow declares a title")
}

/// Every step display name a workflow declares, in file order.
fn step_names(source: &str) -> Vec<String> {
    source
        .lines()
        .filter_map(|line| line.strip_prefix("      - name: "))
        .map(|name| name.trim().to_owned())
        .collect()
}

/// The naming contract covers every job of the four workflows, in file order,
/// and each declared name is the contract's. Jobs whose contract name is
/// `None` carry no `name:`.
#[test]
fn reader_facing_jobs_follow_the_naming_contract() {
    let files: Vec<&str> = NAMING_CONTRACT.iter().map(|workflow| workflow.file).collect();
    assert_eq!(files, READER_FACING_WORKFLOWS, "the contract covers exactly the reader-facing workflows");
    for contract in &NAMING_CONTRACT {
        let source = workflow(contract.file);
        let title = workflow_title(&source);
        assert_eq!(title, contract.title, "{}: workflow title", contract.file);
        let blocks = jobs(&source);
        let ids: Vec<String> = blocks.iter().map(|block| job_id(block)).collect();
        let expected: Vec<&str> = contract.jobs.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, expected, "{}: job identifiers must not change", contract.file);
        for (block, (id, name)) in blocks.iter().zip(contract.jobs) {
            assert_eq!(
                job_name(block).as_deref(),
                *name,
                "{}: job `{id}` must carry the contract's name",
                contract.file
            );
        }
    }
}

/// Every name the contract introduces is a literal a skipped job can show:
/// no expression, no empty or punctuation-only label, and never a row value
/// that would make a static name masquerade as a cell identity.
#[test]
fn the_naming_contract_uses_only_literal_descriptive_names() {
    for contract in &NAMING_CONTRACT {
        let names = std::iter::once(contract.title)
            .chain(contract.jobs.iter().filter_map(|(_, name)| *name));
        for name in names {
            let suffix_free = !name.contains(['(', ',']) || name.ends_with(" (advisory)");
            assert!(
                !name.contains("${{") && suffix_free,
                "{}: {name:?} must be a literal without a matrix-style suffix",
                contract.file
            );
            assert!(
                name.trim() == name && name.chars().filter(char::is_ascii_alphabetic).count() >= 4,
                "{}: {name:?} names nothing a reader can act on",
                contract.file
            );
        }
    }
    for (_, old, new) in STEP_RENAMES {
        assert!(
            !new.contains("${{") && new != old && new.trim() == new,
            "step rename {old:?} -> {new:?} must be a different literal"
        );
    }
}

/// The required check and the advisory report keep their contracts across the
/// rename: `ci-gate` is still the exact required context, and the report still
/// says it is advisory.
#[test]
fn the_rename_keeps_the_required_context_and_the_advisory_report() {
    let gate = job_block("ci.yml", "  ci-gate:");
    assert_eq!(
        job_name(&gate).as_deref(),
        Some("ci-gate"),
        "ci-gate is the required context `protect-your-bacon` names; its \
         displayed name must stay exactly `ci-gate`"
    );
    let report = job_block("ci.yml", "  ci-reporting:");
    let name = job_name(&report).expect("the report declares a static name");
    assert!(name.ends_with("(advisory)"), "the report must stay visibly advisory: {name:?}");
}

/// The WSL2 delegation, `ci.yml`'s area fan-out, and its build owners keep
/// GitHub's automatic matrix labels, as `check`, `test`, and `lint` do (see
/// `lint_and_check_labels_identify_their_environment`). `runner_loss.py`
/// recovers a lost WSL2 cell from `wsl2 (<package>, <gate>, <environment>,
/// <runner>)` and a lost build owner from `build (<owner>)`.
#[test]
fn delegation_area_and_build_jobs_keep_their_automatic_labels() {
    let wsl2 = job_block("_package-ci.yml", "  wsl2:");
    assert!(job_name(&wsl2).is_none(), "wsl2 must keep its automatic label");
    assert!(
        wsl2.contains("include: ${{ fromJSON(inputs.wsl-rows) }}"),
        "wsl2 must expand its row set, so its automatic label carries the row's values"
    );
    let area = job_block("ci.yml", "  area-ci:");
    assert!(job_name(&area).is_none(), "area-ci must keep `area-ci (<directory>)` as its label");
    assert!(area.contains("area: ${{ fromJSON(needs.scope.outputs.scheduled_areas) }}"));
    let build = job_block("ci.yml", "  build:");
    assert!(job_name(&build).is_none(), "build must keep `build (<owner>)`, which runner_loss.py reads");
    assert!(build.contains("build: ${{ fromJSON(needs.scope.outputs.build_producers) }}"));
}

/// The complete names a reader sees, composed the way GitHub renders a called
/// workflow's job: `<caller label> / <called label>`, where a job with no
/// `name:` is labelled by its id plus, when it expands, every value of its
/// row. These strings are composed from the workflow text, not read from a
/// production run; display check run 42963148323 observed exactly these
/// shapes for unnamed and statically named jobs at the same nesting depth.
/// `scripts/ci/test_runner_loss.py` parses the same strings.
#[test]
fn projected_full_names_compose_from_the_declared_names() {
    let declared = |file: &str, job: &str| {
        job_name(&job_block(file, &format!("  {job}:")))
            .unwrap_or_else(|| panic!("{file}: `{job}` declares a static name"))
    };
    let package_work = declared("_area-ci.yml", "package-ci");
    let audit = declared("_area-ci.yml", "coverage-audit");
    let guest = declared("_wsl-ci.yml", "wsl");
    let automatic = |id: &str, row: [&str; 4]| format!("{id} ({})", row.join(", "));

    let expanded = [
        format!(
            "area-ci (research) / {package_work} / {}",
            automatic("test", ["research", "L1", "ubuntu-latest", "ubuntu-latest"])
        ),
        format!(
            "area-ci (research) / {package_work} / {}",
            automatic("test", ["research", "L2", "ubuntu-latest", "ubuntu-latest"])
        ),
        format!(
            "area-ci (schematic) / {package_work} / {} / {guest}",
            automatic("wsl2", ["schematic-gen", "L1", "wsl2-ubuntu", "windows-latest"])
        ),
        format!("area-ci (claudine/rendezvous) / {audit}"),
    ];
    assert_eq!(
        expanded,
        [
            "area-ci (research) / Run package work / test (research, L1, ubuntu-latest, ubuntu-latest)",
            "area-ci (research) / Run package work / test (research, L2, ubuntu-latest, ubuntu-latest)",
            "area-ci (schematic) / Run package work / wsl2 (schematic-gen, L1, wsl2-ubuntu, windows-latest) / Run guest tests",
            "area-ci (claudine/rendezvous) / Check required results",
        ]
    );
    assert_ne!(expanded[0], expanded[1], "two levels of one package stay distinguishable");

    // A skipped job never has its contexts evaluated, so it shows its literal
    // name or its bare id: an area with nothing selected, a producer job with
    // an empty row set, and a delegation that never ran.
    let skipped = [
        "area-ci".to_owned(),
        format!("area-ci (research) / {package_work}"),
        format!("area-ci (research) / {package_work} / test"),
        format!("area-ci (schematic) / {package_work} / wsl2"),
    ];
    for name in &skipped {
        assert!(!name.contains("${{"), "a skipped name must not show an expression: {name:?}");
    }
}

/// Each step rename has landed: every workflow the row lists declares the new
/// name and no longer declares the old one. A name shared by several jobs of
/// one workflow (the completeness certification) appears at most once per
/// job. The dependent-compilation step keeps its name verbatim.
#[test]
fn step_renames_name_real_steps() {
    for (files, old, new) in STEP_RENAMES {
        for file in files {
            let names = step_names(&workflow(file));
            let old_count = names.iter().filter(|name| *name == old).count();
            let new_count = names.iter().filter(|name| *name == new).count();
            assert!(
                old_count == 0 && new_count >= 1,
                "{file}: step {old:?} must be renamed to {new:?} \
                 (old {old_count}, new {new_count})"
            );
            for block in jobs(&workflow(file)) {
                let in_job = step_names(&block).iter().filter(|name| *name == new).count();
                assert!(in_job <= 1, "{file}: `{}` declares {new:?} {in_job} times", job_id(&block));
            }
        }
    }
    let package_steps = step_names(&workflow("_package-ci.yml"));
    assert_eq!(
        package_steps.iter().filter(|name| *name == "Compile unchanged dependents").count(),
        1,
        "`Compile unchanged dependents` keeps its name"
    );
}

/// AC10: every producer label identifies its cell — package, gate, and
/// environment — without a `name:` GitHub would render raw on a whole-job skip.
///
/// Under the row layout this is one rule rather than two: every producer
/// expands an `include:` matrix of rows, so GitHub builds the label from the
/// row's own values. `lint` used to need a static `name:` because it had no
/// matrix to take an environment from; it has one now.
#[test]
fn lint_and_check_labels_identify_their_environment() {
    for job_id in ["lint", "check", "test"] {
        let block = job_block("_package-ci.yml", &format!("  {job_id}:"));
        assert!(
            job_name(&block).is_none(),
            "{job_id} is skippable, so it must take its label from its matrix \
             rather than from a `name:` GitHub would render raw"
        );
        assert!(
            block.contains(&format!("include: ${{{{ fromJSON(inputs.{job_id}-rows) }}}}")),
            "{job_id} must expand its own row set, so its label carries the \
             package, the gate, and the environment"
        );
    }
}

/// AC2: the area, not the package, is the top-level identity of the fan-out.
#[test]
fn the_area_is_the_top_level_identity_of_the_package_fan_out() {
    let ci = workflow("ci.yml");
    let fan_out = job_block("ci.yml", "  area-ci:");
    assert!(
        fan_out.contains("area: ${{ fromJSON(needs.scope.outputs.scheduled_areas) }}")
            && fan_out.contains("uses: ./.github/workflows/_area-ci.yml"),
        "ci.yml's tested fan-out must be one caller identity per selected area"
    );
    assert!(
        !jobs(&ci).iter().any(|block| block.starts_with("  package-ci:")),
        "a package-level fan-out in ci.yml would put packages back at the top level"
    );
    // The package stays the stored identity underneath (Design Decision 1) —
    // carried by the ROW now, not by a caller job's name. Area is a grouping;
    // nothing below re-keys an artifact, a baseline entry, or a receipt by it.
    let area = workflow("_area-ci.yml");
    assert!(
        area.contains("uses: ./.github/workflows/_package-ci.yml"),
        "each area must delegate execution to _package-ci.yml"
    );
    assert!(
        !job_block("_area-ci.yml", "  package-ci:").contains("\n    strategy:"),
        "one call per area: a second fan-out here would be a second place \
         deciding what runs"
    );
    let reader = read("scripts/ci/cell_contract.py");
    assert!(
        reader.contains(r#""package": row["package"]"#),
        "the package remains the result identity, read from the row"
    );
}

/// AC11: each selected area owns its own outcome, and only its own.
#[test]
fn every_selected_area_owns_an_always_coverage_audit() {
    let rollup = job_block("_area-ci.yml", "  coverage-audit:");
    assert!(
        rollup.contains("needs: package-ci") && rollup.contains("if: always()"),
        "the area coverage audit must wait for its producers and render even when they failed"
    );
    assert!(
        rollup.contains(r#"--area "$AREA""#),
        "the area coverage audit must narrow the rollup tool to its own area"
    );
    assert!(
        rollup.contains("ci-rollup verdict") && rollup.contains("--baseline"),
        "the area coverage audit must apply its own baseline and fail closed"
    );
    let audit_steps = steps(&rollup);
    let enforcement = step_named(&audit_steps, "Verify required results and policy exceptions")
        .expect("the coverage audit must have one explicit enforcement step");
    assert!(
        enforcement.contains(
            "if: needs.package-ci.result == 'success' || needs.package-ci.result == 'skipped'"
        ),
        "an ordinary producer failure must not create a second red coverage-audit \
         check, and an area whose producer call was skipped — all-reused, \
         gap-only, or wrongly skipped — must still be judged"
    );
    assert!(
        enforcement.contains("PRODUCERS: ${{ needs.package-ci.result }}")
            && enforcement.contains(r#"--producers "$PRODUCERS""#),
        "the verdict must be told the producer call's result, so a call skipped \
         over executing cells blocks as missing coverage instead of passing an \
         audit with nothing to read"
    );
    // Package stays the stored identity: only the artifact NAME carries the
    // area, and it carries the slug so a nested area is a legal artifact name.
    // A scoped run appends the auditing attempt; every other run keeps the
    // historical name.
    assert!(
        rollup.contains(
            "name: ${{ inputs.attempt-bound && format('ci-results-{0}-{1}', inputs.slug, \
             github.run_attempt) || format('ci-results-{0}', inputs.slug) }}"
        ),
        "each area must publish its own result slice under an artifact-safe name"
    );
}

/// AC11/spec §5: runner-loss attribution moved into the per-area path.
#[test]
fn runner_loss_attribution_is_narrowed_to_the_owning_area() {
    let rollup = job_block("_area-ci.yml", "  coverage-audit:");
    assert!(
        rollup.contains("runner_loss.py attribute") && rollup.contains("--package"),
        "an area must synthesize statuses only for its own packages; a job name \
         carries no area, so the narrowing is expressed as a package list"
    );
    assert!(
        rollup.contains("select(.area == $area and (.gates | length) > 0)"),
        "the package list must come from the PLAN — an all-reused or gap-only \
         area dispatches no row and still owns every package the audit accounts \
         for — and never be hand-written"
    );
}

/// AC4: a reused cell is published without any runner work for it.
#[test]
fn a_reused_cell_reaches_its_area_summary_without_being_re_executed() {
    let area = workflow("_area-ci.yml");
    let rollup = job_block("_area-ci.yml", "  coverage-audit:");
    // The rollup renders the reused cells (`render_grid`'s "Reused results"
    // table) into the area's step summary, and it is the only job in the area
    // workflow that is not a package execution.
    assert!(
        rollup.contains("ci-rollup rollup") && rollup.contains("--plan "),
        "the area coverage audit must read the plan, which says a cell was reused"
    );
    for forbidden in ["just _test", "cargo nextest", "install-action@nextest"] {
        assert!(
            !rollup.contains(forbidden),
            "the area coverage audit runs `{forbidden}`; publishing a reused cell must \
             invoke no setup, build, archive, or test step"
        );
    }
    // And the scheduling half: the rows the area hands its execution call are
    // derived from the plan's EXECUTING cells alone, so no runner is scheduled
    // for a cell a receipt satisfied — and the job that would run it is not
    // called at all when every row set is empty.
    for set in ["test", "check", "lint", "wsl"] {
        assert!(
            area.contains(&format!("{set}-rows: ${{{{ toJSON(fromJSON(inputs.rows).{set}) }}}}")),
            "the area must forward the planner's {set} row set verbatim"
        );
    }
    let call = job_block("_area-ci.yml", "  package-ci:");
    assert!(
        call.contains("fromJSON(inputs.rows).has_test_rows"),
        "the call is guarded by the planner's scalar row flags"
    );
    let adapter = read("ci-planner/lib/src/projection/rows.rs");
    assert!(
        adapter.contains(r#"if field(cell, "execution")?.as_str() != Some("execute") {"#),
        "the row adapter emits a row for an executing cell and nothing else"
    );
}

#[test]
fn empty_execution_matrices_skip_before_expansion() {
    for (job, input) in [
        ("check", "check-rows"),
        ("test", "test-rows"),
        ("lint", "lint-rows"),
        ("wsl2", "wsl-rows"),
    ] {
        let block = job_block("_package-ci.yml", &format!("  {job}:"));
        let condition = block.lines()
            .find(|line| line.starts_with("    if:"))
            .expect("an empty execution matrix needs a job-level guard");
        assert!(
            condition.contains(&format!("inputs.{input} != '[]'")),
            "{job} must skip before expanding an empty {input} matrix: {condition}"
        );
    }
}

/// AC13/spec §7: the concurrency correction survives the scheduling redesign.
#[test]
fn the_worker_policy_survives_the_area_restructure() {
    let package_ci = workflow("_package-ci.yml");
    let devops = read("just/devops.just");
    let l2_policy = devops
        .split("\n_test_l2_threads:")
        .nth(1)
        .and_then(|rest| rest.split("\n\n").next())
        .expect("devops.just defines `_test_l2_threads`");
    assert!(
        package_ci.contains("just _test_l2_threads") && l2_policy.contains("just _test_threads"),
        "the CI worker policy must still come from the shared `_test_threads` recipe"
    );
    let test_job = job_block("_package-ci.yml", "  test:");
    let job_steps = steps(&test_job);
    let gate = step_with_id(&job_steps, "gate").expect("the test job carries the gate command");
    let script = step_script(gate);
    let l2_branch = script
        .split("L2)")
        .nth(1)
        .expect("the gate command branches on the L2 tier")
        .split(";;")
        .next()
        .unwrap_or_default();
    assert!(
        l2_branch.contains("l2-serial")
            && l2_branch.contains("just _test_l2_threads")
            && l2_branch.contains("BISCUIT_L2_THREADS"),
        "L2 must use the parallel L2 worker budget unless the package declares `l2-serial`"
    );
    assert!(
        l2_branch.contains("BISCUIT_TEST_REQUIRED_BACKENDS"),
        "backend execution proof must survive the restructure"
    );
    // The declared suites come from the plan now, so the vocabulary they are
    // drawn from is the registry's — which is where the name lives.
    assert!(
        suite_registry().contains_key("homelab-frontend"),
        "declared companion suites must survive the restructure"
    );
    assert!(
        test_job.contains("companion_suites.py"),
        "the test job must still run its cell's declared companion suites"
    );
}

/// AC11 (Phase 7): a failure-classifying job must not fail the run.
#[test]
fn advisory_jobs_cannot_fail_the_run_and_gates_are_not_advisory() {
    let report = job_block("ci.yml", "  ci-reporting:");
    assert!(
        report.contains("continue-on-error: true"),
        "the advisory report must be structurally unable to fail the run: the \
         merge gate this repository is moving to folds the run's conclusion"
    );
    // The converse. Anything that is allowed to block must not silently opt
    // out of blocking.
    for (file, header) in [
        ("ci.yml", "  scope:"),
        ("ci.yml", "  preflight:"),
        ("ci.yml", "  ci-gate:"),
        ("_area-ci.yml", "  coverage-audit:"),
    ] {
        let block = job_block(file, header);
        let executable: String = block
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            !executable.contains("\n    continue-on-error:"),
            "{file}: `{}` is a gate and must not be job-level continue-on-error",
            header.trim()
        );
    }
}

/// AC11: no standalone global policy verdict. `ci-gate` is a fold, and
/// `ci_gate_is_the_single_required_check` pins that it stays one.
#[test]
fn no_standalone_global_verdict_job_remains() {
    let ci = workflow("ci.yml");
    assert!(
        !jobs(&ci).iter().any(|block| block.starts_with("  ci-verdict:")),
        "ci.yml still declares a standalone `ci-verdict` job"
    );
    for block in jobs(&ci) {
        let header = block.lines().next().unwrap_or("").trim().to_owned();
        if header == "ci-gate:" {
            continue;
        }
        assert!(
            !block.contains("ci-rollup verdict"),
            "`{header}` re-judges the run; only each area's coverage audit may run the verdict"
        );
    }
}

/// AC11: the job's removal was atomic with its consumers'. Nothing outside the
/// workflows may still key on `ci-verdict` by name or on the whole-run
/// `ci-results` artifact it used to upload.
#[test]
fn the_verdict_consumers_are_rewired_when_the_job_goes() {
    let ci_diff = read("just/devops.just");
    assert!(
        !ci_diff.contains("-n ci-results ") && ci_diff.contains("-p 'ci-results-*'"),
        "`just ci-diff` must download each run's per-area slices, not a whole-run artifact"
    );
    assert!(
        ci_diff.contains("compare_args+=(--base") && ci_diff.contains("compare_args+=(--head"),
        "`just ci-diff` must hand every slice to `ci-rollup compare`"
    );
    let watchdog = read(".claudine/scripts/ci-watchdog.ts");
    assert!(
        !watchdog.contains("\"ci-verdict\"") && watchdog.contains("\"ci-gate\""),
        "the CI watchdog must wait for the `ci-gate` job"
    );
    let runner_loss = read("scripts/ci/runner_loss.py");
    let non_producers = runner_loss
        .split_once("NON_PRODUCER_JOBS = {")
        .and_then(|(_, rest)| rest.split_once('}'))
        .map(|(block, _)| block)
        .expect("runner_loss.py must declare NON_PRODUCER_JOBS");
    assert!(
        non_producers.contains("\"ci-gate\"") && !runner_loss.contains("\"ci-verdict\""),
        "runner-loss attribution must exclude the gate, not the retired verdict"
    );
}

// ---------------------------------------------------------------------------
// Phase 7 — the seams the merge-authority migration moves across
//
// The ruleset edit itself is Ken's (OQ3/B3), but the properties the migration
// depends on are static and testable now: the run conclusion must already be a
// faithful conjunction, every area's results must already be published, and
// every area coverage audit must read the plan, policy, and baseline.
// ---------------------------------------------------------------------------

/// Spec §5: `reuse_validation.py` and `ci-infra-retry.yml` key on the `ci`
/// run's conclusion, which after the migration is also what branch protection
/// folds. Publication no longer does: `release-plz.yml` is a dispatch-only dry
/// run, and the release job is reached through `evidence-ingest.yml`, which
/// runs whatever the run concluded because release authorization reads the
/// evidence itself.
#[test]
fn every_downstream_consumer_reads_the_same_ci_run_conclusion() {
    assert!(
        !workflow("release-plz.yml").contains("workflow_run:"),
        "release-plz.yml publishes nothing, so it must not follow a `ci` run"
    );
    let file = "ci-infra-retry.yml";
    let source = workflow(file);
    assert!(
        source.contains("workflow_run:"),
        "{file}: must key on a `ci` run, not race it"
    );
    // `workflow_run` matches a workflow by its TITLE, so renaming
    // `ci.yml`'s `name:` without these triggers silently stops them.
    let title = workflow_title(&workflow("ci.yml"));
    assert!(
        source.contains(&format!(r#"workflows: ["{title}"]"#)),
        "{file}: must watch the `ci.yml` workflow by its title {title:?}"
    );
    assert!(
        source.contains("github.event.workflow_run.conclusion"),
        "{file}: must read the run conclusion, not a named check"
    );
    let reuse = read("scripts/ci/reuse_validation.py");
    assert!(
        reuse.contains(r#"run.get("status") != "completed""#)
            && reuse.contains(r#"run.get("conclusion") != "success""#),
        "reuse_validation must accept only a completed, successful run; a \
         failure, a cancellation, or an in-flight run must fall back to \
         normal CI"
    );
    assert!(
        reuse.contains(r#"run.get("path") == ".github/workflows/ci.yml""#),
        "reuse_validation must pin the run to this repository's ci.yml"
    );
}

/// Spec §5: a `continue-on-error` job is invisible to the run conclusion, so
/// only the advisory jobs — the report and the post-merge record — may carry it.
#[test]
fn only_the_advisory_report_is_excluded_from_the_run_conclusion() {
    let mut advisory = Vec::new();
    for file in READER_FACING_WORKFLOWS {
        let source = workflow(file);
        for block in jobs(&source) {
            let header = block.lines().next().unwrap_or("").trim().to_owned();
            let executable: String = block
                .lines()
                .filter(|line| !line.trim_start().starts_with('#'))
                .collect::<Vec<_>>()
                .join("\n");
            if executable.contains("\n    continue-on-error: true") {
                advisory.push(format!("{file}:{header}"));
            }
        }
    }
    assert_eq!(
        vec!["ci.yml:ci-reporting:".to_owned(), "ci.yml:post-merge-record:".to_owned()],
        advisory,
        "only the advisory report may opt out of the run conclusion; every \
         other job's failure has to reach the gate that folds it"
    );
}

/// Spec §5: the per-area result slices are the only machine-readable results
/// a run produces, so a blocked area must still publish one.
#[test]
fn a_coverage_blocked_area_still_publishes_its_result_slice() {
    let rollup = job_block("_area-ci.yml", "  coverage-audit:");
    let upload = rollup
        .find("name: Upload this area's result slice")
        .expect("the area coverage audit must upload its result slice");
    let judge = rollup
        .find("name: Verify required results and policy exceptions")
        .expect("the area coverage audit must enforce its policy");
    assert!(
        upload < judge,
        "the slice must be uploaded BEFORE the verdict step, so a blocked \
         area's results are still available for reporting and future reuse"
    );
    assert!(
        rollup[upload..judge].contains("if: always()"),
        "the upload must be unconditional; a cancelled producer must not take \
         the area's results with it"
    );
    // Written, staged, uploaded, and judged under one name, so the artifact a
    // reader downloads is the document the verdict was taken against. The
    // slice is staged beside its `coverage-proof.json` (and, on a scoped run,
    // the `binding.json` over both), and the stage is what is uploaded.
    let stage = rollup
        .find("name: Stage this area's result slice")
        .expect("the coverage audit must stage its slice before uploading it");
    assert!(stage < upload && rollup[stage..upload].contains("if: always()"));
    for usage in [
        r#"--out "ci-results-${{ inputs.slug }}.json""#,
        "RESULTS: ci-results-${{ inputs.slug }}",
        r#"for member in "$RESULTS.json" coverage-proof.json; do"#,
        "path: ${{ runner.temp }}/slice",
        r#"--results "ci-results-${{ inputs.slug }}.json""#,
    ] {
        assert!(
            rollup.contains(usage),
            "the coverage audit must write, stage, upload, and judge one slice file: `{usage}`"
        );
    }
}

/// The coverage audit is the only reader of the plan, policy, environment
/// table, and baseline after execution.
#[test]
fn the_area_coverage_audit_reads_plan_policy_and_baseline() {
    let rollup = job_block("_area-ci.yml", "  coverage-audit:");
    for input in [
        "name: ${{ inputs.scope-artifact }}",
        "name: ${{ inputs.plan-artifact }}",
        "--environments .github/ci/environments.json",
        ".github/ci/ci-baseline.toml",
        "pattern: '{junit-*,status-*,build-status-*,completion-*}'",
    ] {
        assert!(
            rollup.contains(input),
            "the area coverage audit must read `{input}`"
        );
    }
    assert!(
        job_block("ci.yml", "  ci-gate:").contains("      - area-ci\n"),
        "ci-gate must wait on the area fan-out so producer and audit failures reach the fold"
    );
}

/// Every `uses: ./.github/workflows/…` edge reachable from an entry workflow.
fn reusable_workflow_depth(entry: &str, seen: &mut Vec<String>) -> usize {
    if seen.iter().any(|name| name == entry) {
        panic!("reusable-workflow cycle through {entry}: {seen:?}");
    }
    seen.push(entry.to_owned());
    let source = workflow(entry);
    let deepest = source
        .lines()
        .filter_map(|line| line.trim().strip_prefix("uses: ./.github/workflows/"))
        .map(|called| reusable_workflow_depth(called.trim(), seen))
        .max()
        .unwrap_or(0);
    seen.pop();
    1 + deepest
}

#[test]
fn the_reusable_workflow_chain_stays_within_githubs_four_levels() {
    // The tightest constraint Phase 6 had. `ci.yml -> _area-ci.yml ->
    // _package-ci.yml -> _wsl-ci.yml` is four levels including the caller,
    // GitHub's maximum, so no margin remains for a later insertion.
    let depth = reusable_workflow_depth("ci.yml", &mut Vec::new());
    assert!(
        depth <= 4,
        "the reusable-workflow chain from ci.yml is {depth} levels deep; GitHub \
         allows four including the caller"
    );
    assert_eq!(
        depth, 4,
        "the chain is expected to sit exactly at GitHub's ceiling; a different \
         depth means the area or WSL level moved and this contract needs rereading"
    );
    assert!(
        !workflow("_wsl-ci.yml").contains("uses: ./.github/workflows/"),
        "_wsl-ci.yml is the last level the chain can afford; it must call no \
         further reusable workflow"
    );
}

/// A job block's lines outside comments, so a permission or endpoint named
/// in prose is not read as one the job holds or calls.
fn executable_lines(block: &str) -> String {
    block
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The job ids of `file` whose executable lines contain `needle`.
fn jobs_containing(file: &str, needle: &str) -> Vec<String> {
    jobs(&workflow(file))
        .iter()
        .filter(|block| executable_lines(block).contains(needle))
        .map(|block| {
            block
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches(':')
                .to_owned()
        })
        .collect()
}

/// AC9, OQ4 (ruled `neutral`, 2026-09-12): an accepted policy gap is published
/// the moment its area starts, by the one job allowed to write checks, and the
/// workflow itself spells no conclusion.
#[test]
fn the_gap_publisher_is_the_only_job_holding_checks_write() {
    // A called workflow's token is CAPPED by its caller's, so `area-ci` must
    // carry the grant for `_area-ci.yml` to be able to confine it — and it is
    // the only job in `ci.yml` that does.
    assert_eq!(
        vec!["area-ci".to_owned()],
        jobs_containing("ci.yml", "checks: write"),
        "ci.yml must grant `checks: write` on `area-ci` and nowhere else"
    );
    assert_eq!(
        vec!["accepted-gaps".to_owned()],
        jobs_containing("_area-ci.yml", "checks: write"),
        "exactly one job in _area-ci.yml may hold `checks: write`, and it is the publisher"
    );
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        assert!(
            jobs_containing(file, "checks:").is_empty(),
            "{file} must declare no checks permission of its own; it inherits \
             the read-only set `package-ci` confines it to"
        );
    }

    let publisher = executable_lines(&job_block("_area-ci.yml", "  accepted-gaps:"));
    assert!(
        !publisher.contains("\n    needs:"),
        "the publisher must wait on nothing: an accepted gap appears immediately, \
         before any test or archive build"
    );
    assert!(
        publisher.contains("python3 scripts/ci/publish_gaps.py") && publisher.contains("--area"),
        "the publisher must delegate to publish_gaps.py for this area"
    );
    assert!(
        publisher.contains("HEAD_SHA: ${{ inputs.tested-revision }}"),
        "the check runs must land on the tested revision — the PR head, which is \
         also what this job checks out. `github.sha` is the merge commit on a \
         `pull_request` event, and a check there never shows in the PR checks list"
    );
    assert!(
        publisher.contains("name: ${{ inputs.plan-artifact }}"),
        "the publisher reads the plan the scope job already uploaded"
    );
    let label = job_name(&job_block("_area-ci.yml", "  accepted-gaps:"))
        .expect("the publisher declares a static name");
    assert!(
        !label.contains("${{"),
        "the publisher is skippable, so its name must be a literal (AC10): {label:?}"
    );
    for scope in ["actions:", "pull-requests:", "contents: write"] {
        assert!(
            !publisher.contains(scope),
            "the publisher holds `contents: read` and `checks: write` only; found `{scope}`"
        );
    }
    assert!(publisher.contains("contents: read"), "checkout needs contents: read");

    // The read-only siblings.
    let rollup = executable_lines(&job_block("_area-ci.yml", "  coverage-audit:"));
    assert!(
        rollup.contains("checks: read") && !rollup.contains("checks: write"),
        "the coverage audit stays at `checks: read`"
    );
    let package_ci = executable_lines(&job_block("_area-ci.yml", "  package-ci:"));
    assert!(
        package_ci.contains("permissions:") && package_ci.contains("contents: read"),
        "`package-ci` must declare its own read-only permissions so the fan-out \
         does not inherit the caller's `checks: write`"
    );
    assert!(!package_ci.contains("checks:"), "`package-ci` holds no checks scope at all");

    // The workflow posts nothing itself and names no conclusion; the tool is
    // where `neutral` lives, and `cancelled` keeps its one meaning.
    for block in jobs(&workflow("_area-ci.yml")) {
        let executable = executable_lines(&block);
        assert!(
            !executable.contains("check-runs") && !executable.contains("conclusion"),
            "_area-ci.yml must not create check runs or spell a conclusion outside the tool"
        );
    }
    let tool = read("scripts/ci/publish_gaps.py");
    assert!(
        tool.contains("CONCLUSION = \"neutral\""),
        "publish_gaps.py publishes `neutral` (OQ4)"
    );
    assert!(
        !tool.contains("\"cancelled\""),
        "publish_gaps.py must never emit `cancelled`; that conclusion means interruption"
    );
}

#[test]
fn the_rollup_binary_is_still_built_without_the_monorepo_crates() {
    // `scripts/Cargo.toml`'s `local-tools` feature exists so the always-runs
    // required check does not pay for gix, duckdb, and the terminal renderer.
    // Phase 4's `--plan` renderer stays out of this invocation. Every per-area
    // coverage audit builds it; `ci.yml` builds nothing itself, because CI's
    // own Cargo suites now run in `repo-deps`'s ordinary cells.
    let source = workflow("_area-ci.yml");
    assert!(
        source.contains("--no-default-features") && source.contains("--bin ci-rollup"),
        "_area-ci.yml must build ci-rollup with --no-default-features"
    );
    assert!(
        !workflow("ci.yml").contains("cargo nextest run"),
        "ci.yml must run no Cargo suite of its own; its packages' cells do"
    );
    let rollup = read("scripts/ci-rollup.rs");
    assert!(
        !rollup.contains("biscuit_terminal"),
        "ci-rollup must link none of the monorepo crates"
    );
}

// ---------------------------------------------------------------------------
// Phase 4 — per-cell evidence and the pre-trigger plan
// ---------------------------------------------------------------------------

/// AC5: the scope job consumes a per-CELL verified set, not one environment.
///
/// One environment name can never combine a macOS receipt with a prior WSL
/// cross-check receipt, which is the whole of spec section 3.
#[test]
fn the_scope_job_consumes_verified_cells_not_one_environment() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("verify --cells") && ci.contains("--accepted-cells"),
        "the scope job must verify per cell and pass the accepted set to the planner"
    );
    assert!(
        !ci.contains("--accepted-environment") && !ci.contains("--exclude-environment"),
        "no whole-environment exclusion may remain: it cannot express two hosts, \
         and the retired form omitted the cell along with its execution"
    );
}

/// AC7: a refused receipt is reported, never silently dropped.
#[test]
fn refused_evidence_is_carried_into_the_plan() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("--rejections") && ci.contains("--evidence-rejections"),
        "the coded rejection reasons must reach the plan, or a reviewer cannot \
         tell a missing receipt from a rejected one"
    );
}

/// The canonical plan is published beside the legacy projection it produced.
#[test]
fn the_resolved_plan_is_uploaded_for_review() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("--plan-out resolved-plan.json"),
        "one calculation must serve both documents"
    );
    let scope = job_block("ci.yml", "  scope:");
    let upload = step_named(&steps(&scope), "Upload the resolved execution plan")
        .expect("the scope job uploads the plan")
        .clone();
    assert!(
        upload.contains("name: ${{ steps.names.outputs.plan_artifact }}")
            && upload.contains("path: |\n            resolved-plan.json\n            gate-input-identities.json\n"),
        "the resolved plan must be uploaded for the rollup and for reviewers, with its identities beside it"
    );
    // A scoped request binds the plan and policy names to the attempt that
    // planned it; every other event keeps the historical names.
    let names = executable_lines(
        step_named(&steps(&scope), "Name this attempt's plan artifacts").expect("the naming step"),
    );
    for line in [
        r#"if [[ "$MODE" == "push" || "$MODE" == "recheck" ]]; then"#,
        r#"echo "plan_artifact=ci-resolved-plan-${GITHUB_RUN_ATTEMPT}""#,
        r#"echo "scope_artifact=ci-scope-${GITHUB_RUN_ATTEMPT}""#,
        r#"echo "attempt_bound=true""#,
        r#"echo "plan_artifact=ci-resolved-plan""#,
        r#"echo "scope_artifact=ci-scope""#,
        r#"echo "attempt_bound=false""#,
    ] {
        assert!(names.contains(line), "the plan artifact names must carry `{line}`");
    }
    for output in [
        "plan_artifact: ${{ steps.names.outputs.plan_artifact }}",
        "scope_artifact: ${{ steps.names.outputs.scope_artifact }}",
        "attempt_bound: ${{ steps.names.outputs.attempt_bound }}",
    ] {
        assert!(scope.contains(output), "scope must publish `{output}`");
    }
    // Every reader takes the name from the scope job, never a literal.
    let executable = executable_lines(&ci);
    assert!(
        !executable.contains("name: ci-resolved-plan\n") && !executable.contains("name: ci-scope\n"),
        "no ci.yml job may download the plan or policy by its historical literal name"
    );
}

/// AC17: the constraint store is a trigger-boundary concern only.
///
/// Design Decision 8. A constraint CI could read would let it silently skip
/// required coverage; a constraint only the hook reads can only ever stop a
/// push.
#[test]
fn ci_never_reads_the_execution_constraint_store() {
    for name in ["ci.yml", "_package-ci.yml", "_wsl-ci.yml"] {
        let text = workflow(name);
        // `scripts/ci/constraints.py`, not `test_constraints.py`: the tooling
        // leg runs the store's own suite, which is not the store being read.
        assert!(
            !text.contains("BISCUIT_CI_CONSTRAINTS_DIR")
                && !text.contains("ci/constraints.py"),
            "{name} reads the execution-constraint store; constraints bind the \
             trigger, never CI scheduling"
        );
    }
    assert!(
        read(".githooks/pre-push").contains("--bin ci-push"),
        "the pre-push hook must hand the push to ci-push"
    );
    assert!(
        read("scripts/ci-push/review.rs").contains("constraints::unsatisfied"),
        "ci-push, behind the pre-push hook, is where a recorded constraint is enforced"
    );
}

/// The three feature levels of `scripts/`, each holding its own cost line.
///
/// `ci-rollup` links none of the monorepo's crates. `ci-plan` and `ci-build`
/// are `build-tools`: both link biscuit-terminal, and `ci-build` is on the
/// critical path of every scope calculation, so gating it at `local-tools`
/// would make resolving a plan compile sniff's duckdb and gix closure.
#[test]
fn the_planner_facing_binaries_are_gated_below_local_tools() {
    let manifest = read("scripts/Cargo.toml");
    let bin = |name: &str| {
        manifest
            .split("[[bin]]")
            .find(|block| block.contains(&format!("name = \"{name}\"")))
            .unwrap_or_else(|| panic!("scripts/Cargo.toml must declare the {name} bin"))
            .to_owned()
    };
    for name in ["ci-plan", "ci-build"] {
        assert!(
            bin(name).contains("required-features = [\"build-tools\"]"),
            "{name} links biscuit-terminal and must be build-tools gated"
        );
    }
    assert!(
        manifest.contains("build-tools = [\"dep:biscuit-hash\", \"dep:biscuit-terminal\", \"dep:object\", \"dep:find-msvc-tools\"]"),
        "build-tools includes the archive inspector and native linker discovery without the local-tools closure"
    );
    assert!(
        !bin("ci-rollup").contains("required-features"),
        "the always-runs merge-gate binary links none of the monorepo's crates"
    );
    let recipe = read("just/ci-local.just");
    assert!(
        !recipe.contains("cargo build") && !recipe.contains("cargo run"),
        "`--plan` is a pre-trigger review and must not start a build"
    );
}

/// AC14: the reader-facing CI documentation states the implemented behavior and
/// no longer states the behavior this fix retired.
///
/// ## Notes
///
/// This guard exists because two claims in the `os` skill went false silently:
/// "the current verifier/calculator supports only one excluded environment per
/// run" and "the proposed scope-only mode … is not implemented yet". Both were
/// true when written and both survived the changes that falsified them, because
/// prose has no compiler. The retired phrases below are matched literally, so a
/// future change that reintroduces one fails here rather than misleading a
/// reader into skipping a required environment.
///
/// Deliberately narrow: it asserts the claims this fix moved, not doc style.
#[test]
fn the_ci_documentation_states_the_implemented_behavior() {
    /// (file, phrase, why it is wrong now)
    const RETIRED: &[(&str, &str, &str)] = &[
        (
            ".claude/skills/os/SKILL.md",
            "only one excluded environment",
            "evidence is verified and omitted per cell across every environment's notes ref",
        ),
        (
            ".claude/skills/os/SKILL.md",
            "is not implemented yet",
            "scope-only is implemented; `off` is its deprecated alias",
        ),
        (
            ".claude/skills/rust-devops/ci-cd.md",
            "reverse dependency receives compile-check only",
            "an unchanged reverse dependent receives no area, job, or cell",
        ),
        (
            "docs/topics/ci-cd.md",
            "direct reverse dependencies for compile-check only",
            "an unchanged reverse dependent receives no area, job, or cell",
        ),
        (
            "docs/topics/ci-cd.md",
            "direct reverse dependencies receive only the Windows compile-check",
            "a check cell exists only where example or bench targets are declared",
        ),
        (
            ".github/ci/README.md",
            "Phase 6 measures it against a real run",
            "the package-scoped cache key has not been measured against a real run",
        ),
        // fixes/2026-09-13-cicd-redundancies, Phase 10.
        (
            ".github/ci/README.md",
            "the advisory summary links",
            "the reporting job is `ci-reporting`; `summary` no longer exists",
        ),
        (
            ".github/ci/README.md",
            "the CI-tooling job",
            "CI's own suites are owned by `repo-deps` and `test-toolkit` and run in their cells",
        ),
        (
            "docs/topics/ci-cd.md",
            "advisory summary",
            "the reporting job is `ci-reporting`; `summary` no longer exists",
        ),
        (
            "docs/topics/ci-cd.md",
            "until Ken switches that context to",
            "`protect-your-bacon` has required `ci-gate` since 2026-09-13",
        ),
        (
            ".claude/skills/rust-devops/ci-cd.md",
            "ci.yml:summary",
            "the advisory job carrying `continue-on-error` is `ci.yml:ci-reporting`",
        ),
        (
            ".claude/skills/rust-devops/ci-cd.md",
            "still names the retired",
            "`protect-your-bacon` has required `ci-gate` since 2026-09-13",
        ),
        // `build` and `area-drift` arrived with the single-OS-compile fix and
        // `ci-gate` folds both; see `TARGET_CI_JOBS` and `GATED_JOBS`.
        (
            ".github/ci/README.md",
            "exactly six top-level jobs",
            "`ci.yml` defines ten top-level jobs",
        ),
        (
            ".github/ci/README.md",
            "fold of the four above",
            "`ci-gate` folds six jobs, including `build` and `area-drift`",
        ),
        (
            ".github/ci/README.md",
            "small contract-test leg",
            "CI's own suites are owned by `repo-deps` and `test-toolkit` and run in their cells",
        ),
        (
            "docs/topics/ci-cd.md",
            "exactly six top-level jobs",
            "`ci.yml` defines ten top-level jobs",
        ),
        (
            "docs/topics/ci-cd.md",
            "fold of those four",
            "`ci-gate` folds six jobs, including `build` and `area-drift`",
        ),
        (
            ".claude/skills/rust-devops/ci-cd.md",
            "exactly six top-level jobs",
            "`ci.yml` defines ten top-level jobs",
        ),
        // fixes/2026-11-06-ubuntu-archive-disk: a consumer refuses before the
        // download, and the owner publishes one record at a time.
        (
            "docs/topics/ci-cd.md",
            "blocked by build",
            "a blocked consumer reads `not run: producer failed` or `not run: producer outcome unknown`",
        ),
        (
            ".github/ci/README.md",
            "blocked by build",
            "a blocked consumer reads `not run: producer failed` or `not run: producer outcome unknown`",
        ),
        (
            ".claude/skills/rust-devops/ci-cd.md",
            "blocked by build",
            "a blocked consumer reads `not run: producer failed` or `not run: producer outcome unknown`",
        ),
        (
            ".claude/skills/rust-testing/ci-execution.md",
            "blocked by build",
            "a blocked consumer reads `not run: producer failed` or `not run: producer outcome unknown`",
        ),
        (
            ".claude/skills/rust-devops/ci-cd.md",
            "invokes the producer once without",
            "the coordinator runs `produce-owner.sh --key` once per record",
        ),
        (
            ".github/ci/README.md",
            "it still needs a\n`SUITE_REGISTRY` entry",
            "`artifact-publisher` is registered in `SUITE_REGISTRY`",
        ),
    ];
    for (file, phrase, why) in RETIRED {
        let source = read(file);
        assert!(
            !source.contains(phrase),
            "{file} still claims {phrase:?}; {why}"
        );
    }

    // The live facts a reader must be able to find. Each is load-bearing: a
    // reader who misses it either reruns a proven environment, or trusts an
    // area-keyed identity that does not exist.
    const REQUIRED: &[(&str, &str)] = &[
        (".github/ci/README.md", "Package is the stored identity"),
        ("docs/topics/ci-cd.md", "Area groups; package identifies"),
        ("docs/topics/ci-cd.md", "BISCUIT_CI_CONSTRAINTS_DIR"),
        ("docs/topics/ci-cd.md", "ACCEPTED GAP"),
        ("docs/topics/ci-cd.md", "compile_coverage_from"),
        ("CLAUDE.md", "BISCUIT_CI_CONSTRAINTS_DIR"),
        ("CLAUDE.md", "Area groups, package identifies"),
        (".claude/skills/rust-devops/ci-cd.md", "ACCEPTED GAP"),
        (".claude/skills/os/ci-evidence.md", "BISCUIT_CI_CONSTRAINTS_DIR"),
        (".claude/skills/os/ci-runners.md", "gate-input identity"),
        // fixes/2026-09-13-cicd-redundancies, Phase 10.
        (".github/ci/README.md", "ci-reporting"),
        (".github/ci/README.md", "change_inventory"),
        (".github/ci/README.md", "suite_registry.json"),
        ("docs/topics/ci-cd.md", "ci-reporting"),
        ("docs/topics/ci-cd.md", "suite_registry.json"),
        ("docs/topics/ci-cd.md", "change inventory"),
        (".claude/skills/rust-devops/ci-cd.md", "ci-reporting"),
        (".claude/skills/rust-devops/ci-cd.md", "change_inventory"),
        (".claude/skills/rust-testing/verification-scope.md", "repo-deps"),
        (
            ".claude/skills/os/windows-console.md",
            "Attaching a console inside a nextest process",
        ),
        ("docs/dependencies.md", "root Cargo workspace member"),
        // fixes/2026-11-06-ubuntu-archive-disk.
        ("docs/topics/ci-cd.md", "publication-ledger.json"),
        ("docs/topics/ci-cd.md", "PRODUCE_MODE=record"),
        ("docs/topics/ci-cd.md", "compiler-work-owner-<producer>"),
        ("docs/topics/ci-cd.md", "not run: producer failed"),
        ("docs/topics/ci-cd.md", "not run: producer outcome unknown"),
        (".github/ci/README.md", "not run: producer outcome unknown"),
        (".claude/skills/rust-devops/ci-cd.md", "publication-ledger.json"),
        (".claude/skills/rust-devops/ci-cd.md", "not run: producer outcome unknown"),
    ];
    for (file, phrase) in REQUIRED {
        let source = read(file);
        assert!(
            source.contains(phrase),
            "{file} must state {phrase:?} — see fixes/2026-09-11-cicd-cleanup/spec.md AC14"
        );
    }

    let job_count = top_level_job_ids("ci.yml").len();
    for file in [
        "docs/topics/ci-cd.md",
        ".github/ci/README.md",
        ".claude/skills/rust-devops/ci-cd.md",
    ] {
        assert!(
            read(file).contains(&format!("exactly {job_count} top-level jobs")),
            "{file} must state the current workflow's job count ({job_count})"
        );
    }

    // The gate is `ci-gate`, a policy-free fold. Documentation that still
    // presents `ci-verdict` as the live required check sends a reader to a job
    // that no longer exists, so both files consulted before touching branch
    // protection must name the fold and must not claim the old job gates.
    for file in [
        ".claude/skills/rust-devops/ci-cd.md",
        "docs/topics/ci-cd.md",
        ".github/ci/README.md",
        "CLAUDE.md",
    ] {
        let source = read(file);
        assert!(
            source.contains("ci-gate") && !source.contains("still the single required context"),
            "{file} must describe `ci-gate` as the required check"
        );
    }
}

// ---------------------------------------------------------------------------
// Native build owners and archive consumers
// (fixes/2026-09-12-single-os-compile, Phase 4)
// ---------------------------------------------------------------------------

/// The four workflows that make up one `ci` run.
const CI_CHAIN: [&str; 4] = ["ci.yml", "_area-ci.yml", "_package-ci.yml", "_wsl-ci.yml"];

/// Every `actions/checkout` in the CI chain, as
/// `(workflow, job header, the `ref:` line it pins)`. An unpinned checkout
/// yields an empty ref, which is the failure the contract below reports.
fn ci_chain_checkouts() -> Vec<(&'static str, String, String)> {
    let mut found = Vec::new();
    for file in CI_CHAIN {
        let source = workflow(file);
        for job in jobs(&source) {
            let header = job.lines().next().unwrap_or_default().trim().to_owned();
            let lines: Vec<&str> = job.lines().collect();
            for (index, line) in lines.iter().enumerate() {
                if !line.contains("uses: actions/checkout@") {
                    continue;
                }
                let mut pinned = String::new();
                for next in lines.iter().skip(index + 1) {
                    let trimmed = next.trim();
                    if let Some(rest) = trimmed.strip_prefix("ref:") {
                        pinned = rest.trim().to_owned();
                        break;
                    }
                    // The step's own `with:` block, and nothing past it.
                    if trimmed.starts_with("- ") || trimmed.is_empty() {
                        break;
                    }
                }
                found.push((file, header.clone(), pinned));
            }
        }
    }
    found
}

/// One immutable revision, from scope through every archive consumer.
///
/// `pull_request` checks out the MERGE branch by default while the plan is
/// labelled with the pull-request head, and `ci-build` refuses any checkout
/// that is not `plan.head`. Left unpinned, the owner could not produce and no
/// consumer could verify. So: `validation` admits one head (the event
/// expression, or `main`'s tip on a post-merge run), the jobs that run before a
/// plan exists check out what it admitted, everything after reads the plan's
/// own `head`, and the reusable workflows are TOLD it rather than recomputing
/// it.
#[test]
fn every_ci_checkout_pins_the_one_revision_the_plan_names() {
    let scope_sourced = "${{ needs.scope.outputs.head }}";
    let passed_down = "${{ inputs.tested-revision }}";
    let admitted = "${{ steps.admit.outputs.head }}";
    let validated = "${{ needs.validation.outputs.head }}";

    let checkouts = ci_chain_checkouts();
    assert!(
        checkouts.len() >= 12,
        "the chain's checkouts must all be found, got {}",
        checkouts.len()
    );
    for (file, header, pinned) in &checkouts {
        if *file == "ci.yml" && header == "validation:" && pinned == "refs/heads/main" {
            let trusted = steps(&named_job("ci.yml", "validation")).into_iter()
                .find(|step| step_name(step) == "Checkout trusted authority reader").unwrap();
            assert!(trusted.contains("path: authority-reader") && trusted.contains("persist-credentials: false"));
            continue;
        }
        // The admission writer: `scripts/ci` alone, at the workflow's own
        // revision, read before any head is admitted. It is never the tree
        // under test.
        if *file == "ci.yml" && header == "validation:" && pinned == "${{ github.sha }}" {
            let writer = steps(&named_job("ci.yml", "validation")).into_iter()
                .find(|step| step_name(step) == "Check out the admission writer").unwrap();
            assert!(
                writer.contains("path: admission-tools")
                    && writer.contains("sparse-checkout: scripts/ci")
                    && writer.contains("persist-credentials: false")
                    && writer.contains("if: steps.request.outputs.scoped == 'true'"),
                "{writer}"
            );
            continue;
        }
        // The planner pin: `main`'s pin and setup action, read so a candidate
        // cannot choose the planner that schedules it. Nothing is built from
        // it, so it is never the tree under test.
        if *file == "ci.yml" && header == "scope:" && pinned == "refs/heads/main" {
            let job_steps = steps(&named_job("ci.yml", "scope"));
            let trusted = step_named(&job_steps, "Checkout the trusted planner pin").unwrap();
            assert!(trusted.contains("path: planner-trusted") && trusted.contains("persist-credentials: false"));
            let readers: Vec<&String> = job_steps.iter().filter(|step| step.contains("planner-trusted")).collect();
            assert_eq!(readers.len(), 3, "only the checkout, the pin check, and the setup action read `planner-trusted/`: {readers:?}");
            assert!(readers[1].contains("if [[ -e planner-trusted/.github/ci/ci-planner-pin.json ]]"), "{}", readers[1]);
            assert!(readers[2].contains("uses: ./planner-trusted/.github/actions/setup-ci-planner"), "{}", readers[2]);
            // The checkout's own planner is built only while main has no pin
            // file; any pin, valid or not, goes to the verifying installer.
            assert!(readers[2].contains("if: ${{ steps.planner_pin.outputs.present == 'true' }}"), "{}", readers[2]);
            let build = step_named(&job_steps, "Build the CI planner while main has no pin").unwrap();
            assert!(build.contains("if: ${{ steps.planner_pin.outputs.present == 'false' }}"), "{build}");
            continue;
        }
        let allowed: &[&str] = match (*file, header.as_str()) {
            // No plan exists yet. `validation` admits the head (on a post-merge
            // run, `main`'s tip when the run leaves the queue, not the pushed
            // commit), and `promote` and `scope` check out what it admitted.
            ("ci.yml", "validation:") => &[admitted],
            ("ci.yml", "promote:" | "scope:") => &[validated],
            // The run record reports a failed scope too, so it reads the
            // admitted head rather than a plan's.
            ("ci.yml", "post-merge-record:") => &[validated],
            ("ci.yml", _) => &[scope_sourced],
            _ => &[passed_down],
        };
        assert!(
            allowed.contains(&pinned.as_str()),
            "{file} `{header}` checks out `{pinned}`; it must be one of {allowed:?} \
             or `ci-build` refuses the tree as build-source-mismatch"
        );
    }

    // The one definition site, and the only place the event is read.
    let ci = workflow("ci.yml");
    assert!(
        ci.contains("TESTED_REVISION: ${{ github.event.pull_request.head.sha || github.sha }}"),
        "ci.yml must define the pre-plan revision once, as the pull-request head \
         with a push/dispatch fallback"
    );
    for file in CI_CHAIN.iter().skip(1) {
        assert!(
            !workflow(file).contains("github.event.pull_request.head.sha"),
            "{file} must be told the tested revision, not recompute it"
        );
    }

    // And the scope job publishes it from the PLAN, so the document the
    // producer is bound to is the document every later checkout follows.
    let scope = job_block("ci.yml", "  scope:");
    assert!(
        scope.contains("head: ${{ steps.scope.outputs.head }}"),
        "the scope job must publish the tested revision as an output"
    );
    assert!(
        scope.contains(r#"echo "head=$(jq -r '.head' resolved-plan.json)""#),
        "the published revision must be read back from the written plan"
    );
}

/// The revision is an input every called workflow must be given, so a caller
/// that forgets it fails at parse instead of silently testing the merge ref.
#[test]
fn every_called_workflow_requires_the_tested_revision() {
    for file in CI_CHAIN.iter().skip(1) {
        let source = workflow(file);
        let inputs = source
            .split_once("\njobs:\n")
            .expect("every workflow declares a jobs: section")
            .0;
        let body = inputs
            .split_once("\n      tested-revision:\n")
            .unwrap_or_else(|| panic!("{file} must declare a `tested-revision` input"))
            .1;
        // The input's own keys are indented deeper than its name; the next
        // sibling input ends it.
        let declaration: String = body
            .lines()
            .take_while(|line| line.starts_with("        "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            declaration.contains("required: true"),
            "{file}'s `tested-revision` must be required, got:\n{declaration}"
        );
    }
    // Every call site hands it on, unchanged.
    for (file, job) in [
        ("ci.yml", "  area-ci:"),
        ("_area-ci.yml", "  package-ci:"),
        ("_package-ci.yml", "  wsl2:"),
    ] {
        let block = job_block(file, job);
        assert!(
            block.contains("tested-revision: ${{ needs.scope.outputs.head }}")
                || block.contains("tested-revision: ${{ inputs.tested-revision }}"),
            "{file} `{job}` must pass the tested revision down the chain"
        );
    }
}

/// The owner job schedules nothing of its own: one leg per producer
/// environment, its matrix and runner taken from the resolved plan's own
/// projections, and that producer's whole record set built in one invocation.
#[test]
fn the_build_owner_expands_one_leg_per_producer() {
    let build = job_block("ci.yml", "  build:");
    assert!(
        build.contains("needs: [scope, preflight]"),
        "the owner must wait for the plan that resolved its records"
    );
    assert!(
        build.contains("needs.scope.outputs.has_build_owners == 'true'"),
        "a plan with no record and no fresh-output guard must schedule no owner — and \
         a SKIPPED scope job leaves the outputs empty, which an emptiness test \
         against `'[]'` would read as `there are owners`"
    );
    assert!(
        build.contains("fail-fast: false"),
        "one failed key must not cancel an unrelated one"
    );
    assert!(
        build.contains("build: ${{ fromJSON(needs.scope.outputs.build_producers) }}"),
        "the matrix must be the plan's own owner projection"
    );
    assert!(
        build.contains("runs-on: ${{ fromJSON(needs.scope.outputs.build_owner_runners)[matrix.build] }}"),
        "the runner must come from the projection, never from a hardcoded label"
    );
    // One leg produces every record its owner holds, one `--key` child at a
    // time through the coordinator; the workflow itself names no key.
    let build_steps = steps(&build);
    let produce = step_with_id(&build_steps, "produce").expect("the owner produces its records");
    assert!(
        produce.contains("uses: actions/github-script@")
            && produce.contains("scripts/ci/artifacts/produce.cjs")
            && produce.contains("produceOwner(owner.hostedOptions())")
            && !build.contains("--key"),
        "a leg must produce all of its owner's records through the coordinator: {produce}"
    );
    let coordinator = read("scripts/ci/artifacts/produce.cjs");
    assert!(
        coordinator.contains(".sort(byPackageThenKey)")
            && coordinator.contains("'scripts/ci/produce-owner.sh'")
            && coordinator.contains("[script, '--key', record.key, ...extraArgs]")
            && coordinator.contains("PRODUCE_MODE: 'record'"),
        "the coordinator runs the wrapper once per sorted record, in record mode"
    );
    // The plan is the scheduling authority: the owner reads its projection and
    // recalculates nothing.
    let executable = executable_lines(&build);
    assert!(
        !executable.contains("affected_scope.py"),
        "the owner must not reopen affected scope"
    );
}

/// A build artifact is plumbing keyed by `{package, producer, key}`, retained
/// for this run alone, and its status exists whatever the archive did.
#[test]
fn every_build_publishes_a_keyed_artifact_and_a_status_for_any_outcome() {
    let build = job_block("ci.yml", "  build:");
    let build_steps = steps(&build);
    let publish = step_named(&build_steps, "Publish package builds and statuses")
        .expect("the owner must publish every package's archive and status");
    assert!(publish.contains("if: ${{ always() && steps.slice.outputs.has_builds == 'true' }}"));
    assert!(
        publish.contains("scripts/ci/artifacts/publish.cjs")
            && publish.contains("finalizeOwner(hostedOptions())")
            && publish.contains("JOB_STATUS: ${{ job.status }}"),
        "the always-run finalizer publishes what production left outstanding: {publish}"
    );
    // Production publishes each record as it finishes, but only under the
    // default condition: a failed schematic guard skips it, and nothing after
    // it turns the job green again.
    let produce = step_with_id(&build_steps, "produce").expect("the owner produces its records");
    assert!(
        produce.contains("        if: steps.slice.outputs.has_builds == 'true'\n")
            && !["always()", "failure()", "cancelled()", "continue-on-error"]
                .iter()
                .any(|escape| produce.contains(escape)),
        "production runs only for actual records, keeps the implicit success() so a \
         failed guard skips it, and hides no failure of its own: {produce}"
    );
    assert!(
        produce.contains("core.setFailed(") && publish.contains("core.setFailed("),
        "a failed record or upload fails the owner"
    );
    let position = |step: &String| build_steps.iter().position(|candidate| candidate == step);
    assert!(position(produce) < position(publish), "the finalizer runs after production");
    // A build never creates a result cell: no `status-<package>-<tier>-<env>`
    // artifact, no JUnit, no manifest record.
    let executable = executable_lines(&build);
    for forbidden in ["name: status-", "name: junit-", "manifest.jsonl"] {
        assert!(
            !executable.contains(forbidden),
            "the owner must not publish `{forbidden}`: a build is not a result cell"
        );
    }
}

/// The Ubuntu owner leaves a storage record at every boundary the disk fix
/// needs (cache restore, schematic guard, each record via the producer, and
/// publication), keeps it under `always()`, and never lets the diagnostic
/// decide the job's result. Scope, runner, and timeout stay as they were.
#[test]
fn the_ubuntu_build_owner_samples_storage_at_every_boundary_without_deciding_the_result() {
    let build = job_block("ci.yml", "  build:");
    let all = steps(&build);
    assert!(build.contains("timeout-minutes: 180\n"), "the owner's timeout is unchanged");
    assert!(
        build.contains("runs-on: ${{ fromJSON(needs.scope.outputs.build_owner_runners)[matrix.build] }}"),
        "the owner's runner still comes from the plan"
    );

    let start = step_with_id(&all, "job_start").expect("the owner marks its start");
    assert!(
        start.contains(r#"if [ "$RUNNER_OS" = Linux ]; then"#)
            && start.contains(r#"echo "BUILD_DIAGNOSTICS=$RUNNER_TEMP/build-diagnostics" >>"$GITHUB_ENV""#),
        "only the Ubuntu owner turns storage sampling on: {start}"
    );

    let position = |needle: &str| {
        all.iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("the build owner must have a step containing `{needle}`"))
    };
    let order = [
        "--label before-cache-restore",
        "uses: Swatinem/rust-cache@v2",
        "--label after-cache-restore",
        "--label before-schematic-guard",
        "just -f schematic/justfile test-fresh-output",
        "--label after-schematic-guard",
        "produceOwner(owner.hostedOptions())",
        "--label before-publication",
        "finalizeOwner(hostedOptions())",
        "--label after-publication",
        "name: build-diagnostics-${{ matrix.build }}",
    ];
    let positions: Vec<usize> = order.iter().map(|needle| position(needle)).collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "the samples must bracket each boundary in order: {order:?} at {positions:?}"
    );

    let samples: Vec<&String> = all
        .iter()
        .filter(|step| step.contains("scripts/ci/storage_sample.py"))
        .collect();
    assert_eq!(samples.len(), 6, "six workflow-level samples; records are sampled by the producer");
    for step in &samples {
        // `|| true`, not `continue-on-error`: the owner hides no step failure
        // (`the_owner_job_reaches_the_gate_as_infrastructure_and_owns_no_cell`),
        // so the sampler's own exit is what is discarded.
        assert!(step.contains("env.BUILD_DIAGNOSTICS != ''"), "samples are Ubuntu-only: {step}");
        assert!(step.trim_end().ends_with("|| true"), "a sample's exit status is ignored: {step}");
    }
    for label in ["after-schematic-guard", "before-publication", "after-publication"] {
        let step = samples
            .iter()
            .find(|step| step.contains(&format!("--label {label}")))
            .expect("the labelled sample exists");
        assert!(step.contains("always()"), "{label} must still sample after a failure: {step}");
    }
    let restored = samples
        .iter()
        .find(|step| step.contains("--label after-cache-restore"))
        .expect("the restore is sampled");
    assert!(
        restored.contains("steps.cache.outputs.cache-hit")
            && restored.contains("--restored-since before-cache-restore")
            && restored.contains("--plan ci-artifacts/ci-resolved-plan/resolved-plan.json"),
        "the restore sample classifies restored entries against this owner's plan: {restored}"
    );

    let keep = &all[position("name: build-diagnostics-${{ matrix.build }}")];
    assert!(
        keep.contains("if: ${{ always() && env.BUILD_DIAGNOSTICS != '' }}")
            && keep.contains("path: ${{ runner.temp }}/build-diagnostics"),
        "the samples are kept whatever happened before: {keep}"
    );

    let wrapper = read("scripts/ci/produce-owner.sh");
    assert!(
        wrapper.contains(r#"if [ -n "${BUILD_DIAGNOSTICS:-}" ]; then"#)
            && wrapper.contains("--sample-command")
            && wrapper.contains("storage_sample.py"),
        "the producer samples each record only when the hosted job asks it to"
    );
}

/// Every archive consumer verifies before it extracts, and compiles nothing.
#[test]
fn an_archive_consumer_verifies_first_and_never_reaches_a_compiler() {
    let header = "  test:";
    let job = job_block("_package-ci.yml", header);
    let all = steps(&job);
    // The build reference is the PLAN's, resolved by the one reader. A record
    // the plan does not carry refuses the row before anything is downloaded.
    assert!(
        job.contains("name: ${{ steps.cell.outputs.build_artifact }}"),
        "{header}: the cell must download the build its contract named"
    );
    assert!(
        read("scripts/ci/cell_contract.py").contains("cell-contract-build"),
        "a cell naming a build the plan does not carry must refuse, not compile"
    );

    let index = |name: &str| {
        all.iter()
            .position(|step| step.contains(name))
            .unwrap_or_else(|| panic!("{header} must define the `{name}` step"))
    };
    assert!(
        index("Download this cell's build") < index("Verify this cell's build"),
        "{header}: nothing may be verified before it is downloaded"
    );
    assert!(
        index("Verify this cell's build") < index("List this cell's expected tests"),
        "{header}: listing runs the archived binaries, so it follows verification too"
    );
    assert!(
        index("Verify this cell's build") < index("- name: Run planned tests"),
        "{header}: verification must precede the tier, not follow it"
    );

    // The Cargo cache belongs to a cell that compiles, and a test tier no
    // longer is one: Task 6.5 deleted it with the compile-in-place path it
    // served. A restored cache here would be the one thing that can make
    // a silent rebuild look fast.
    assert!(
        !job.contains("Swatinem/rust-cache@v2"),
        "{header}: a Cargo cache belongs to a cell that compiles; this one consumes an archive"
    );
    // So does a toolchain, with one exception: a `requires-toolchain`
    // package's cell installs the pin for its SUITE to drive, gated on the
    // plan's own answer and never on a runner label
    // (`a_declared_toolchain_requirement_is_provisioned_once_before_the_suite_runs`).
    let toolchain_steps: Vec<&String> = all
        .iter()
        .filter(|step| step.contains("rustup") || step.contains("Rust toolchain"))
        .collect();
    assert_eq!(
        toolchain_steps.len(),
        1,
        "{header}: exactly one step may install a toolchain, and only for the suite's own use"
    );
    assert!(
        toolchain_steps[0].contains("if: ${{ steps.cell.outputs.requires_toolchain == 'true' }}"),
        "{header}: the toolchain step must be gated on the plan's answer"
    );

    // The gate itself passes the verified archive and remaps the workspace;
    // nothing in that path is a Cargo build flag. So does the listing that
    // decides what the gate owed.
    for id in ["gate", "expected"] {
        let step = step_with_id(&all, id)
            .unwrap_or_else(|| panic!("{header} must carry the `{id}` step"));
        assert!(
            step.contains("--archive-file \"$ARCHIVE_FILE\"")
                && step.contains("--workspace-remap \"$ARCHIVE_WORKSPACE\""),
            "{header}: `{id}` must name the verified archive and this checkout"
        );
        for compiler in ["cargo build", "cargo check", "cargo clippy", "rustup", "cargo test"] {
            assert!(
                !step.contains(compiler),
                "{header}: an archive consumer must not invoke `{compiler}`"
            );
        }
    }
}

/// Every archive consumer reads its build record's status before it downloads
/// the archive. Only that status download may fail: an absent status is the
/// check's `producer outcome unknown` finding, and a failed, cancelled, absent,
/// or malformed status stops the cell before any archive, guest, or test.
#[test]
fn an_archive_consumer_checks_its_build_status_before_downloading() {
    let status_name = "name: build-status-${{ steps.cell.outputs.package }}-\
                       ${{ steps.cell.outputs.build_producer }}-${{ steps.cell.outputs.build_key }}";
    let consumes = "if: ${{ steps.cell.outputs.consumes_archive == 'true' }}";
    for (file, header) in [("_package-ci.yml", "  test:"), ("_wsl-ci.yml", "  wsl:")] {
        let all = steps(&job_block(file, header));
        let position = |name: &str| {
            all.iter()
                .position(|step| step.starts_with(&format!("      - name: {name}\n")))
                .unwrap_or_else(|| panic!("{file} {header} must define `{name}`"))
        };
        let download = &all[position("Download this cell's build status")];
        let check = &all[position("Check this cell's build status")];
        assert!(
            download.contains("uses: actions/download-artifact@") && download.contains(status_name),
            "{file}: the status download must name exactly the cell's build-status artifact"
        );
        assert!(
            executable_lines(download).contains("continue-on-error: true"),
            "{file}: an absent status is reported by the check, not by the download"
        );
        let check_lines = executable_lines(check);
        assert!(
            check_lines.contains("python3 scripts/ci/build_status.py")
                && check_lines.contains("--package '${{ steps.cell.outputs.package }}'")
                && check_lines.contains("--key '${{ steps.cell.outputs.build_key }}'")
                && check_lines.contains("--producer '${{ steps.cell.outputs.build_producer }}'")
                && check_lines.contains("--artifact '${{ steps.cell.outputs.build_artifact }}'"),
            "{file}: the check must judge the status against the resolved cell's record"
        );
        assert!(
            !check_lines.contains("continue-on-error")
                && !check_lines.contains("always()")
                && !check_lines.contains("cancelled()"),
            "{file}: a refused status must fail the job"
        );
        assert!(
            position("Download this cell's build status") < position("Check this cell's build status")
                && position("Check this cell's build status") < position("Download this cell's build"),
            "{file}: status download, then check, then the archive download"
        );
        if file == "_package-ci.yml" {
            assert!(
                download.contains(consumes) && check.contains(consumes),
                "{file}: the status steps run exactly where the archive download does"
            );
        }

        // A refused check leaves an ordinary failure status and no completion:
        // the status steps still run, and certification does not.
        assert!(
            all[position("Record producer status")].contains("if: ${{ always() }}")
                && all[position("Upload producer status")].contains("if: ${{ always() && "),
            "{file}: a blocked cell must still publish its failure status"
        );
        let mut after_check = vec![
            "Download this cell's build",
            "List this cell's expected tests",
            "Verify all expected results reported",
        ];
        if file == "_wsl-ci.yml" {
            // Resolved on the Windows host before the guest exists, so a
            // refusal costs no provisioning.
            after_check.extend([
                "Provision the WSL2 guest",
                "Provision the WSL2 guest (second attempt)",
                "Boot the guest and verify it is WSL2",
                "Install guest packages",
                "Create the unprivileged test user",
                "Place the source and the build in the guest",
                "Install just and cargo-nextest in the guest",
                "Install native prerequisites in the guest",
                "Verify the build in the guest",
                "Run Level 1 tests from the archive",
            ]);
        } else {
            after_check.extend(["Verify this cell's build", "Run planned tests"]);
        }
        for name in after_check {
            let step = executable_lines(&all[position(name)]);
            assert!(
                position("Check this cell's build status") < position(name)
                    && !step.contains("always()")
                    && !step.contains("cancelled()"),
                "{file}: `{name}` must follow the check and never run after a refusal"
            );
        }
    }

    // The WSL status names the refusal instead of reporting the provisioning
    // it skipped as a provisioning failure.
    let wsl = steps(&job_block("_wsl-ci.yml", "  wsl:"));
    let status = step_named(&wsl, "Record producer status").expect("the WSL leg records a status");
    assert!(
        step_env(status)
            .iter()
            .any(|(key, value)| key == "BUILD_STATUS"
                && value == "${{ steps.build_status.outcome }}"),
        "_wsl-ci.yml: the status step must see the build-status check's outcome"
    );
    let refused = status
        .find("if [ \"$BUILD_STATUS\" = \"failure\" ]")
        .expect("_wsl-ci.yml: a refused build status must have its own detail");
    let provision = status
        .find("[ \"$PROVISION\" != \"success\" ]")
        .expect("_wsl-ci.yml: the provisioning detail remains");
    assert!(refused < provision, "_wsl-ci.yml: the refusal is reported before provisioning");
}

/// An artifact that is missing, corrupt, or refused must stop the cell — never
/// silently start a build that produces a second, unverified set of binaries.
#[test]
fn an_archive_miss_never_enters_a_fallback_build() {
    for (file, header) in [("_package-ci.yml", "  test:"), ("_wsl-ci.yml", "  wsl:")] {
        let job = job_block(file, header);
        for name in ["Download this cell's build", "Verify this cell's build", "Verify the build in the guest"] {
            if let Some(step) = step_named(&steps(&job), name) {
                assert!(
                    !step.contains("continue-on-error"),
                    "{file} {header}: `{name}` may not be ignored — a refused build has no \
                     replacement a consumer is allowed to compile"
                );
            }
        }
    }
    // The verifier the consumer runs is the one the producer shipped with the
    // archive, so a guest with no Cargo can still refuse a bad one.
    // `hostedOptions` is the build job's one source of publication arguments.
    let build = job_block("ci.yml", "  build:");
    assert!(
        build.contains("hostedOptions()")
            && read("scripts/ci/artifacts/produce.cjs")
                .contains("verifier: path.join(root, 'target/release/ci-build'"),
        "the producer must ship the verifier inside the artifact it produced"
    );
}

/// A cell the plan names no build for refuses, rather than compiling in place.
///
/// Until Task 6.5 `_ci_build_consumer` answered `archive=` (empty) and the tier
/// fell back to a local compile. Nothing can fall back now: every executing
/// L1/L2/browser cell references exactly one build record, so an empty answer
/// is a disagreement between the plan and the workflow — and on a
/// toolchain-free consumer the fallback would not even fail honestly.
///
/// Driven through the shipped recipe, because the refusal is the recipe's
/// behavior and a string match would pass against a recipe that printed the
/// message and carried on.
#[test]
fn a_cell_with_no_build_record_refuses_instead_of_compiling_in_place() {
    let recipe = |builds: &str, environment: &str| {
        std::process::Command::new("just")
            .arg("--justfile")
            .arg(repo_root().join("justfile"))
            .arg("--working-directory")
            .arg(repo_root())
            .arg("_ci_build_consumer")
            .arg(builds)
            .arg(environment)
            .arg("L1")
            .output()
            .expect("just must be present: it is this repository's canonical runner")
    };
    let builds = r#"[{"key":"0f1e2d3c4b5a6978","package":"alpha","producer":"ubuntu-latest",
        "artifact":"build-alpha-ubuntu-latest-0f1e2d3c4b5a6978",
        "consumers":[{"environment":"ubuntu-latest","gate":"L1"}]}]"#;

    let matched = recipe(builds, "ubuntu-latest");
    assert!(
        matched.status.success(),
        "a cell the plan names a build for must resolve it: {}",
        String::from_utf8_lossy(&matched.stderr)
    );

    let unmatched = recipe(builds, "macos-latest");
    assert!(
        !unmatched.status.success(),
        "a cell with no record must refuse, not answer 'compile in place'"
    );
    let stderr = String::from_utf8_lossy(&unmatched.stderr);
    assert!(
        stderr.contains("names no build for it")
            && stderr.contains("will not compile a replacement"),
        "the refusal must say what is missing and that nothing will be rebuilt: {stderr}"
    );
    assert!(
        !String::from_utf8_lossy(&unmatched.stdout).contains("compiling in place"),
        "the retired fallback message must be gone with the fallback"
    );
}

/// The specification's central claim, as a property of the shipped workflows:
/// ONE Linux build, two environments, two result cells.
#[test]
fn the_wsl2_guest_consumes_the_same_build_as_native_linux() {
    let wsl = workflow("_wsl-ci.yml");
    assert_eq!(
        jobs(&wsl).len(),
        1,
        "the package-local WSL2 archive producer is retired: the guest consumes \
         the run's Linux build"
    );
    // Both legs resolve their build through the SAME reader, against the same
    // plan, by their own cell key — which is what makes "one build, two cells"
    // a property rather than a coincidence of two matching jq expressions.
    let guest = job_block("_wsl-ci.yml", "  wsl:");
    let native = job_block("_package-ci.yml", "  test:");
    for (name, block) in [("the guest", &guest), ("native Linux", &native)] {
        assert!(
            block.contains("python3 scripts/ci/cell_contract.py"),
            "{name} must resolve its build record from the plan"
        );
        assert!(
            block.contains("name: ${{ steps.cell.outputs.build_artifact }}"),
            "{name} must download the artifact the plan named, not one of its own"
        );
    }
    // Two cells, one build: the guest keeps its own JUnit and status identity,
    // derived from `wsl2-ubuntu` and never from its Windows runner label.
    for artifact in [
        "name: ${{ steps.cell.outputs.junit_artifact }}",
        "name: ${{ steps.cell.outputs.status_artifact }}",
    ] {
        assert!(wsl.contains(artifact), "the guest must keep `{artifact}`");
    }
    assert!(
        guest.contains("BISCUIT_CI_ENVIRONMENT: wsl2-ubuntu"),
        "the guest's results must never merge into the native Windows cell"
    );
}

/// The consumers report what they ran, so a reader can confirm the claim.
#[test]
fn every_archive_consumer_reports_its_planned_key_and_realized_digest() {
    let package = workflow("_package-ci.yml");
    assert_eq!(
        package
            .matches("BUILD_KEY: ${{ steps.cell.outputs.build_key }}")
            .count(),
        1,
        "the native test status writer must record the key it ran"
    );
    assert_eq!(
        package
            .matches("BUILD_DIGEST: ${{ steps.verified.outputs.digest }}")
            .count(),
        1,
        "and the digest its verification realized"
    );
    let wsl = workflow("_wsl-ci.yml");
    assert!(
        wsl.contains("BUILD_KEY: ${{ steps.cell.outputs.build_key }}")
            && wsl.contains("BUILD_DIGEST: ${{ steps.manifest.outputs.digest }}"),
        "the guest must report the same pair; its manifest is read on the host \
         because `wsl-bash` cannot write a Windows $GITHUB_OUTPUT"
    );
}

/// A failed owner leg must block its own consumers and nothing else.
#[test]
fn the_area_fan_out_waits_for_the_owner_without_being_cancelled_by_it() {
    let area = job_block("ci.yml", "  area-ci:");
    assert!(
        area.contains("needs: [scope, preflight, build]"),
        "a consumer must not start before its archive exists"
    );
    assert!(
        area.contains("!cancelled()"),
        "one failed owner leg must not skip every area"
    );
    let gate = job_block("ci.yml", "  ci-gate:");
    assert!(
        gate.contains("      - build\n") && gate.contains("build:${{ needs.build.result }}"),
        "an owner failure is a blocking infrastructure failure of the run"
    );
}

/// Archive mode reaches Cargo for nothing at all — not even `cargo metadata`.
///
/// `_stage_junit` asks `cargo metadata` for the workspace root and target
/// directory when the overrides are unset, and `_backend_proof` builds its
/// checker with `cargo run`. A hosted Linux consumer happens to have Cargo, so
/// both would silently succeed there and fail only in the toolchain-free guest.
/// One spelling for both: the overrides, and the sidecar the producer built.
/// The planner's key helper is a third unintended build: the verified
/// `ci-build` the archive carries is bound as `BISCUIT_CI_BUILD_BIN`, so a
/// planner test never `cargo run`s a cold one. A `requires-toolchain` suite
/// still makes its own deliberate Cargo calls; this contract is about runner
/// setup, not those.
#[test]
fn an_archive_consumer_asks_cargo_for_nothing_including_metadata() {
    let header = "  test:";
    let job = job_block("_package-ci.yml", header);
    let job_steps = steps(&job);
    let gate = step_with_id(&job_steps, "gate").expect("the gate command exists");
    for knob in [
        "export BISCUIT_NEXTEST_BIN='cargo-nextest nextest'",
        "export BISCUIT_JUNIT_WORKSPACE_ROOT=\"$ARCHIVE_WORKSPACE\"",
        "export BISCUIT_JUNIT_TARGET_DIR=\"$ARCHIVE_WORKSPACE/target\"",
        "export INSTA_WORKSPACE_ROOT=\"$ARCHIVE_WORKSPACE\"",
        "export BISCUIT_CI_BUILD_BIN=\"$ARCHIVE_KEY_HELPER\"",
    ] {
        assert!(
            gate.contains(knob),
            "{header}: archive mode must set `{knob}` so no consumer path reaches Cargo"
        );
    }
    // The planner's key helper is the verified `ci-build` the archive carries.
    // The binding is the gate's alone, and it must sit inside the archive branch
    // and ahead of the recipe, or a native cell would export an empty override
    // and the recipe would run without it.
    assert!(
        step_env(gate).contains(&(
            "ARCHIVE_KEY_HELPER".to_owned(),
            "${{ steps.verified.outputs.key_helper }}".to_owned()
        )),
        "{header}: the gate must bind `ARCHIVE_KEY_HELPER` from the verification output"
    );
    let require = ": \"${ARCHIVE_KEY_HELPER:?verification did not report the ci-build key helper}\"";
    let export = "export BISCUIT_CI_BUILD_BIN=\"$ARCHIVE_KEY_HELPER\"";
    let branch_start = gate
        .find("if [ -n \"${ARCHIVE_FILE:-}\" ]; then\n            archive_args=(")
        .expect("the gate has an archive branch");
    let branch_end = gate[branch_start..]
        .find("\n          fi\n")
        .map(|offset| branch_start + offset)
        .expect("the archive branch closes");
    let recipe = gate
        .find("just \"$RECIPE\"")
        .expect("the gate runs the canonical recipe");
    let required_at = gate.find(require).expect("the gate requires a nonempty key helper");
    let exported_at = gate.find(export).expect("the gate exports the key helper");
    assert!(
        branch_start < required_at
            && required_at < exported_at
            && exported_at < branch_end
            && branch_end < recipe,
        "{header}: the key-helper requirement and export belong inside the archive branch, \
         in that order, before the canonical recipe"
    );
    assert!(
        gate.matches("BISCUIT_CI_BUILD_BIN").count() == 1,
        "{header}: the gate exports the key helper once, in the archive branch only"
    );
    // The expected-test listing runs the same archived binaries, so it needs
    // the same knobs; `insta` is the one exception — a listing renders no
    // snapshot.
    let expected = step_with_id(&job_steps, "expected").expect("the listing step exists");
    for knob in [
        "export BISCUIT_NEXTEST_BIN='cargo-nextest nextest'",
        "export BISCUIT_JUNIT_WORKSPACE_ROOT=\"$ARCHIVE_WORKSPACE\"",
        "export BISCUIT_JUNIT_TARGET_DIR=\"$ARCHIVE_WORKSPACE/target\"",
    ] {
        assert!(
            expected.contains(knob),
            "{header}: the listing must set `{knob}` so it reaches Cargo for nothing either"
        );
    }
    assert!(
        !expected.contains("BISCUIT_CI_BUILD_BIN") && !expected.contains("ARCHIVE_KEY_HELPER"),
        "{header}: the listing runs no planner, so it binds no key helper"
    );
    // The L2 execution proof is a producer-built sidecar, not a `cargo run`.
    assert!(
        job.contains("BISCUIT_BACKEND_PROOF_BIN=$proof"),
        "the L2 consumer must take its backend-proof checker from the verified sidecars"
    );
    let devops = read("just/devops.just");
    assert!(
        devops.contains("if [[ -n \"${BISCUIT_BACKEND_PROOF_BIN:-}\" ]]; then"),
        "`_backend_proof` must prefer the sidecar over building the checker"
    );
    let sidecars = read(".github/ci/sidecars.json");
    for name in ["backend-proof", "harness-broker"] {
        assert!(
            sidecars.contains(&format!("\"{name}\"")),
            "`{name}` must be a declared build sidecar"
        );
    }
}

// ---------------------------------------------------------------------------
// macOS and native-Windows owners
// (fixes/2026-09-12-single-os-compile, Phase 5)
// ---------------------------------------------------------------------------

/// Every native producer owns the archive its consumers execute, and nothing
/// in the table can say otherwise.
///
/// Until Task 6.5 this was `archive_cutover`, a per-producer boolean that
/// narrowed the owner matrix while a producer's consumers still compiled in
/// place. The field is gone with those paths: ownership is now exactly
/// "declares an `executes` list", so a producer that somehow stopped owning its
/// archive would have to stop declaring what it executes — which
/// `load_environments` refuses outright.
#[test]
fn every_native_producer_owns_the_archive_its_consumers_execute() {
    let table: serde_json::Value =
        serde_json::from_str(&read(".github/ci/environments.json")).expect("the table is JSON");
    let environments = table["environments"]
        .as_array()
        .expect("the table lists environments");
    let mut producers = Vec::new();
    for environment in environments {
        let build = &environment["build"];
        let name = environment["name"].as_str().expect("an environment is named");
        assert!(
            build.get("archive_cutover").is_none(),
            "{name} still carries the retired `archive_cutover` migration switch"
        );
        // A producer is the environment that declares what it executes; the
        // archive-only guest declares only the predicates it is checked against.
        if build.get("executes").is_none() {
            continue;
        }
        producers.push(name.to_owned());
    }
    assert_eq!(
        producers,
        ["ubuntu-latest", "windows-latest", "macos-latest"],
        "the three native producers, in the order the shipped table declares them"
    );
}

/// The owner leg is one job for all three producers, not three OS branches.
///
/// `runs-on` comes from the plan's projection and the record's own native
/// prerequisites are installed through the shared recipe, so adding a producer
/// is a data change. The one place `runner.os` may appear is the executable
/// suffix on the staged verifier — a file NAME, never a compatibility claim.
#[test]
fn the_owner_leg_is_one_job_across_macos_linux_and_windows() {
    let build = job_block("ci.yml", "  build:");
    let executable = executable_lines(&build);
    assert!(
        executable.contains("runs-on: ${{ fromJSON(needs.scope.outputs.build_owner_runners)[matrix.build] }}"),
        "the producer's runner is the plan's, never a hardcoded or branched label"
    );
    for os in ["ubuntu-latest", "macos-latest", "windows-latest"] {
        assert!(
            !executable.contains(&format!("runs-on: {os}")),
            "the owner job must not name `{os}` directly"
        );
    }
    // Compatibility is proven by the toolchain, in `ci-build produce`, not
    // inferred from the label that selected the leg.
    let archive = read("scripts/ci-build-archive.rs");
    assert!(
        archive.contains("fn preflight_toolchain(")
            && archive.contains("BuildStatus::of(record, \"failure\", \"preflight\")"),
        "the producer must prove its own compiler host against the plan and report a \
         `preflight` refusal when it does not match"
    );
    // Every `runner.os` in the owner job is an executable suffix.
    for line in executable.lines().filter(|line| line.contains("runner.os")) {
        assert!(
            line.contains("'.exe'"),
            "the owner job may read `runner.os` only for an executable suffix: {line}"
        );
    }
    // One native-prerequisite path for all three, from the record's own closure.
    assert!(
        executable.contains("just _ensure-native-libs \"${native_args[@]}\""),
        "the owner installs the record's declared native prerequisites through the \
         shared recipe, which is what resolves the per-OS installer"
    );
}

/// An archive consumer spells every path the way its own OS does.
///
/// Git Bash answers `/d/a/repo` for `$PWD`, and `$RUNNER_TEMP` is a Windows
/// path even inside it. Both would have reached `--workspace-remap`, insta, the
/// JUnit staging root, and the verifier as spellings no native program can
/// open — and only on Windows, which is where nothing else in this plan had
/// run until now.
#[test]
fn an_archive_consumer_takes_its_workspace_spelling_from_verification() {
    for (header, id) in [("  test:", "gate"), ("  test:", "expected")] {
        let job = job_block("_package-ci.yml", header);
        let job_steps = steps(&job);
        let step = step_with_id(&job_steps, id)
            .unwrap_or_else(|| panic!("{header} must carry the `{id}` step"));
        assert!(
            step.contains("ARCHIVE_WORKSPACE: ${{ steps.verified.outputs.workspace }}"),
            "{header}: the gate must take the workspace spelling from verification, \
             which computes it once for every consumer"
        );
        for msys in ["--workspace-remap \"$PWD\"", "INSTA_WORKSPACE_ROOT=\"$PWD\""] {
            assert!(
                !step.contains(msys),
                "{header}: `{msys}` is an MSYS path on a Windows runner"
            );
        }
    }
}

/// The Windows consumer finds its verified tools under their own file names.
///
/// A sidecar resolved from `PATH` needs nothing — `PATHEXT` finds the `.exe`.
/// A sidecar bound to a VARIABLE is an exact file name, and a consumer that
/// probed only the Unix spelling would silently leave the binding empty and
/// send the test back to the fallback the archive exists to remove.
#[test]
fn every_consumer_resolves_its_bound_sidecars_under_their_windows_names() {
    let header = "  test:";
    let job = job_block("_package-ci.yml", header);
    let job_steps = steps(&job);
    let step = step_named(&job_steps, "Provision the verified build sidecars")
        .unwrap_or_else(|| panic!("{header} must provision its verified sidecars"));
    assert!(
        step.contains("echo \"$sidecars\" >>\"$GITHUB_PATH\""),
        "{header}: the verified sidecar directory must reach PATH"
    );
    for tool in ["stub_dunstify", "biscuit-harness-broker", "backend-proof"] {
        assert!(
            step.contains(&format!("{tool}.exe")),
            "{header}: the `{tool}` binding must also be looked for under its \
             Windows name"
        );
    }
    // One provisioning step now serves all three tiers, so the bindings are
    // unconditional — a browser row simply binds nothing it does not declare.
    assert_eq!(
        1,
        job_steps
            .iter()
            .filter(|step| step.contains("Provision the verified build sidecars"))
            .count(),
        "{header}: one sidecar provisioning step serves every native test row"
    );
}

/// No compile-in-place path survives in a test tier.
///
/// Task 6.5 deleted them all — the two legacy runner-tool prebuilds, the
/// toolchain setup, and the Cargo cache — once every producer owned its
/// archive. A tier that grew one back would rebuild the very tools the
/// producer already shipped it, and on a toolchain-free consumer it would not
/// even fail honestly: the build would simply not be there.
///
/// The one toolchain a tier may still install is not a compile path: a
/// `requires-toolchain` package's L1 cell provisions the pin for its suite to
/// drive, gated on the planner's `toolchain-environments`, and the recipe
/// still compiles nothing with it.
#[test]
fn no_test_tier_carries_a_compile_in_place_path() {
    for header in ["  test:"] {
        let job = job_block("_package-ci.yml", header);
        for retired in [
            "Build messenger desktop stubs",
            "Build the darkmatter md fixture",
            "!steps.build.outputs.archive",
            "Swatinem/rust-cache@v2",
        ] {
            assert!(
                !job.contains(retired),
                "{header}: `{retired}` is a compile-in-place path and this job consumes an archive"
            );
        }
        for step in steps(&job).iter().filter(|step| step.contains("rustup")) {
            assert!(
                step.contains("if: ${{ steps.cell.outputs.requires_toolchain == 'true' }}"),
                "{header}: an ungated toolchain install is a compile-in-place path:\n{step}"
            );
        }
        // The one Cargo invocation a tier may still make, and only under the
        // opt-in measurement dispatch: a consumer's compiler-work count must be
        // ZERO, which is the cleanest proof the cutover worked, and the tool
        // that counts it has to exist to say so.
        for line in executable_lines(&job).lines() {
            let line = line.trim();
            if !line.contains("cargo ") {
                continue;
            }
            assert!(
                line.contains("just _ci_build_counter") || line.contains("cargo-nextest"),
                "{header}: `{line}` is a compiler invocation in an archive consumer"
            );
        }
    }
}

/// macOS keeps the runtime provisioning an archive cannot carry.
///
/// A build record ships compile-time outputs. tmux is a runtime facility, so
/// its provisioning is deliberately NOT conditioned on the archive — and it
/// must still fail loudly, on the environment that declared the capability,
/// rather than let a tier report zero executed tests as a pass.
#[test]
fn the_l2_consumer_still_provisions_and_proves_its_runtime_backend() {
    let l2 = job_block("_package-ci.yml", "  test:");
    let l2_steps = steps(&l2);
    let tmux = step_named(&l2_steps, "Provision and verify the tmux backend")
        .expect("the L2 rows provision the one CI-hostable backend");
    assert!(
        tmux.contains("if: ${{ matrix.gate == 'L2' }}"),
        "tmux belongs to the L2 rows and to no other tier sharing this job"
    );
    assert!(
        !tmux.contains("steps.cell.outputs.build_artifact"),
        "tmux is a RUNTIME facility: an archive consumer needs it exactly as much as \
         a cell that compiled in place"
    );
    for environment in ["ubuntu-latest", "macos-latest"] {
        assert!(
            tmux.contains(&format!("{environment})")),
            "the tmux provisioning must cover `{environment}`"
        );
    }
    assert!(
        tmux.contains("tmux -V"),
        "a declared backend that cannot start must fail its own named step"
    );
    assert!(
        l2.contains("apple-terminal") && l2.contains("its tests skip"),
        "the macOS backend coverage row must still name the GUI emulators that skip"
    );
}

/// The certify step reads the backend-proof document from the stage tree the
/// tier wrote it into — the same tree that holds the expected manifest and the
/// JUnit reports it already reads.
///
/// `backend-proof verify` (bracketed by `_test_l2`) writes
/// `backend-proofs.json` beside `backend-executions.jsonl` in
/// `$BISCUIT_JUNIT_STAGE_DIR`, which defaults to `target/nextest/ci-reports`
/// under the workspace root. Without this flag `completion.py` reads an empty
/// proof map and refuses every L2 cell as `completion-backend-unproven`.
#[test]
fn the_certify_step_reads_backend_proofs_from_the_same_stage_tree() {
    let native = job_block("_package-ci.yml", "  test:");
    let native_steps = steps(&native);
    let certify = step_named(&native_steps, "Verify all expected results reported")
        .expect("the native test job certifies its cell");
    for flag in [
        r#"--expected-manifest "target/nextest/ci-reports/expected-${{ matrix.gate }}.json""#,
        "--artifacts target/nextest/ci-reports",
        "--backend-proofs target/nextest/ci-reports/backend-proofs.json",
    ] {
        assert!(
            certify.contains(flag),
            "the native certify step must pass `{flag}` so every input comes from one stage tree"
        );
    }

    let wsl = workflow("_wsl-ci.yml");
    let wsl_steps = steps(&wsl);
    let certify = step_named(&wsl_steps, "Verify all expected results reported")
        .expect("the guest certifies its cell");
    for flag in [
        r#"--artifacts "$stage""#,
        r#"--backend-proofs "$stage/backend-proofs.json""#,
    ] {
        assert!(
            certify.contains(flag),
            "the guest certify step must pass `{flag}`; the two certify steps stay parallel"
        );
    }
}

/// Lint and check compile on purpose, and their work is counted as its own
/// configuration rather than read as a duplicate of the archive.
///
/// Spec section 6: Clippy is another compiler driver and check-only target
/// kinds may emit no executable, so neither consumes an archive. What Phase 5
/// adds is the accounting — `{package, environment, gate}` measurement
/// documents for `lint` and `check` — so a post-cutover measurement shows one
/// archive plus two named configurations, not an unexplained third compile.
#[test]
fn the_lint_and_check_gates_are_measured_as_their_own_configurations() {
    for (header, gate, label, environment) in [
        (
            "  check:",
            "check",
            "check ${{ matrix.environment }}",
            "${{ matrix.environment }}",
        ),
        // Lint expands a row set of its own now, so it takes its environment
        // from the row exactly as check does — one compiler driver, one cell.
        (
            "  lint:",
            "lint",
            "lint ${{ matrix.environment }}",
            "${{ matrix.environment }}",
        ),
    ] {
        let job = job_block("_package-ci.yml", header);
        let job_steps = steps(&job);
        // They still compile, with their own feature and target selection.
        assert!(
            job.contains("Set up the pinned Rust toolchain") && job.contains("rust-cache@v2"),
            "{header}: a compile gate keeps its toolchain and its cache"
        );
        assert!(
            !job.contains("steps.cell.outputs.build_artifact"),
            "{header}: a lint or check cell references no build record"
        );
        let counter = step_named(&job_steps, "Prepare the compiler-work counter")
            .unwrap_or_else(|| panic!("{header} must prepare the compiler-work counter"));
        assert!(
            counter.contains(&format!("just _ci_build_counter \"{label}\"")),
            "{header}: the counter must be labelled `{label}`"
        );
        assert!(
            job.contains(&format!("BISCUIT_CI_BUILD_CONFIGURATION: {label}")),
            "{header}: the measured command must name its own configuration"
        );
        let report = step_named(&job_steps, "Report compiler work")
            .unwrap_or_else(|| panic!("{header} must report its compiler work"));
        assert!(
            report.contains(&format!("\"{environment}\" {gate}")),
            "{header}: the measurement is keyed `{{package, environment, {gate}}}`"
        );
        assert!(
            report.contains("continue-on-error: true"),
            "{header}: a broken measurement must never turn a green gate red"
        );
    }
}

/// The owner job blocks the merge for its own infrastructure failure only.
///
/// A compile failure is already a cell: the rollup renders every dependent cell
/// MISSING and names the build record. What no cell can show is an owner that
/// never reached a compile at all — a lost runner, a failed upload, a
/// cancellation — so the owner sits in the fold as an infrastructure job. It
/// produces no cell of its own, and `continue-on-error` would hide it.
#[test]
fn the_owner_job_reaches_the_gate_as_infrastructure_and_owns_no_cell() {
    let build = job_block("ci.yml", "  build:");
    assert!(
        !build.contains("continue-on-error"),
        "an advisory owner would fold into `ci-gate` as success and hide a lost archive"
    );
    let gate = job_block("ci.yml", "  ci-gate:");
    assert!(
        gate.contains("      - build\n") && gate.contains("build:${{ needs.build.result }}"),
        "the owner's own result must reach the policy-free fold"
    );
    // The cell outcomes stay where they were: in the package jobs and their
    // area's rollup. The owner publishes neither.
    let executable = executable_lines(&build);
    for forbidden in ["name: status-", "name: junit-", "checks:"] {
        assert!(
            !executable.contains(forbidden),
            "the owner must not carry `{forbidden}`"
        );
    }
    let area = job_block("ci.yml", "  area-ci:");
    assert!(
        area.contains("needs: [scope, preflight, build]") && area.contains("!cancelled()"),
        "the area fan-out waits for the owner without one failed leg cancelling the rest"
    );
}

// --- the reporting contract: every stage measured where it happened ----------

/// Every archive-consuming tier, as `(file, job header, gate step id)`.
const ARCHIVE_CONSUMERS: [(&str, &str, &str); 2] = [
    ("_package-ci.yml", "  test:", "gate"),
    ("_wsl-ci.yml", "  wsl:", "l1"),
];

/// Transfer, verification, extraction, and execution are four separate numbers.
///
/// The specification's reporting contract requires download, extraction, and
/// test execution to be reported apart, so a measurement cannot hide setup cost
/// inside test time. An artifact download is an action rather than a command,
/// so its window can only be observed between two steps — which is what makes
/// the transfer marker part of the contract rather than an implementation
/// detail of one tier.
#[test]
fn every_archive_consumer_reports_its_stages_separately_in_its_status() {
    for (file, header, gate) in ARCHIVE_CONSUMERS {
        let block = job_block(file, header);
        let name = header.trim();
        assert!(
            block.contains("id: transfer"),
            "{file}: `{name}` must mark when its build transfer started"
        );
        for field in [
            "download_seconds",
            "verify_seconds",
            "extract_ms",
            "execute_seconds",
        ] {
            assert!(
                block.contains(field),
                "{file}: `{name}` must report `{field}` apart from the others"
            );
        }
        assert!(
            block.contains("timings: $timings"),
            "{file}: `{name}` must carry its stage timings in the status document \
             the rollup reads"
        );
        assert!(
            block.contains("BUILD_KEY:") && block.contains("BUILD_DIGEST:"),
            "{file}: `{name}` must display the planned key and realized digest it ran"
        );
        let _ = gate;
    }
}

/// The hosted tiers close the transfer window with the verifier itself.
#[test]
fn a_hosted_consumer_hands_its_transfer_clock_to_the_verifier() {
    for (file, header, _) in ARCHIVE_CONSUMERS
        .iter()
        .filter(|(file, ..)| *file == "_package-ci.yml")
    {
        let block = job_block(file, header);
        assert!(
            block.contains("BISCUIT_CI_TRANSFER_STARTED_EPOCH: ${{ steps.transfer.outputs.epoch }}"),
            "{file}: `{}` must give `_ci_build_verify` the epoch its download began",
            header.trim()
        );
    }
}

/// The guest cannot write `$GITHUB_OUTPUT`, so its measurements cross the mount.
#[test]
fn the_wsl_guest_carries_its_own_measurements_back_to_the_host() {
    let block = job_block("_wsl-ci.yml", "  wsl:");
    for artifact in [
        "wsl-timing/verify.seconds",
        "wsl-timing/l1.seconds",
        "wsl-timing/verdict.json",
    ] {
        assert!(
            block.contains(artifact),
            "the guest must leave `{artifact}` where the host's status step can read it"
        );
    }
    assert!(
        block.contains("download_seconds=$(( $(date +%s) - "),
        "the host closes the transfer window: the guest never sees the download"
    );
}

/// Queueing closes before the producer tool starts and the upload opens after
/// it exits, so neither can be measured by `ci-build` and both must be observed
/// by the owner job.
#[test]
fn the_owner_job_reports_its_queue_and_upload_windows() {
    let build = job_block("ci.yml", "  build:");
    assert!(
        build.contains("id: job_start"),
        "the owner must record when it started, or its queue time is unknowable"
    );
    assert!(
        build.contains("PLAN_EPOCH: ${{ needs.scope.outputs.plan_epoch }}"),
        "queue time is measured from the moment the plan that names this leg existed"
    );
    let publisher = std::fs::read_to_string(repo_root().join("scripts/ci/artifacts/publish.cjs")).unwrap();
    // Whole seconds: the rollup reads `ProducerStageSeconds` as integers and a
    // fractional window failed every area's audit on run 35412170320.
    assert!(publisher.contains("upload_seconds: Math.round((Date.now() - start) / 1000)"));
    assert!(publisher.contains("status.stage_seconds.queue_seconds = queueSeconds"));
    let scope = job_block("ci.yml", "  scope:");
    assert!(
        scope.contains("plan_epoch: ${{ steps.plan_published.outputs.epoch }}"),
        "the scope job publishes the moment an owner became schedulable"
    );
}

/// Every reader-facing document and recipe, swept for the identities this fix
/// retired.
///
/// ## Notes
///
/// `the_ci_documentation_states_the_implemented_behavior` matches named phrases
/// in a fixed file list, which is the right shape for a claim that became false.
/// It cannot catch the other failure mode: a *new* document, or one nobody
/// thought to list, telling a reader to look for a job, flag, recipe, or
/// workflow that does not exist. So this one globs instead — the same reason
/// `areas_json_is_gone_and_has_no_readers` globs.
///
/// Historical records under `fixes/` and `features/` are deliberately out of
/// scope: they describe what was true when they were written and are the only
/// place these names may survive.
#[test]
fn no_reader_facing_document_or_recipe_names_a_retired_ci_entity() {
    /// (retired identity, what owns that work now)
    const RETIRED: &[(&str, &str)] = &[
        (
            "ci-tooling",
            "CI's own suites are owned by `repo-deps` and `test-toolkit`",
        ),
        (
            "ci_tooling",
            "the `flags.ci_tooling` boolean is replaced by SUITE_OWNER_PREFIXES/PATHS",
        ),
        (
            "biscuit-tui-captured-stdout",
            "the test is ordinary L1 in `biscuit-tui-cli`'s own windows-latest cell",
        ),
        (
            "test-windows-captured-stdout",
            "the canonical `just test` recipe reaches the test",
        ),
        (
            "biscuit-tui-windows-captured-stdout",
            "the specialized workflow is deleted",
        ),
    ];

    let mut swept: Vec<PathBuf> = Vec::new();
    let mut collect_tree = |dir: &str| {
        let root = repo_root().join(dir);
        let mut pending = vec![root];
        while let Some(dir) = pending.pop() {
            for entry in
                fs::read_dir(&dir).unwrap_or_else(|e| panic!("read {}: {e}", dir.display()))
            {
                let path = entry.expect("dir entry").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    swept.push(path);
                }
            }
        }
    };
    collect_tree("docs");
    collect_tree(".github");
    collect_tree(".claude/skills");
    collect_tree("just");

    // Every justfile: the root one, each package area's, and each `tools/`
    // member's. A stale recipe comment is what this sweep found first.
    swept.push(repo_root().join("justfile"));
    for parent in [repo_root(), repo_root().join("tools")] {
        for entry in fs::read_dir(&parent).unwrap_or_else(|e| panic!("read {}: {e}", parent.display()))
        {
            let path = entry.expect("entry").path().join("justfile");
            if path.is_file() {
                swept.push(path);
            }
        }
    }
    // The one package README that documented why CI provisions Node here.
    swept.push(repo_root().join("tools/test-audit/README.md"));

    assert!(
        swept.len() > 60,
        "the sweep itself must be non-vacuous (found {} files)",
        swept.len()
    );

    let mut violations = Vec::new();
    for path in &swept {
        // Binary fixtures (images, archives) live under these trees too.
        let Ok(source) = fs::read_to_string(path) else {
            continue;
        };
        let source = source.replace("\r\n", "\n");
        for (retired, owner) in RETIRED {
            if source.contains(retired) {
                let relative = path.strip_prefix(repo_root()).unwrap_or(path);
                violations.push(format!("{} names {retired:?} — {owner}", relative.display()));
            }
        }
    }
    assert!(
        violations.is_empty(),
        "reader-facing documentation names retired CI entities:\n  {}",
        violations.join("\n  ")
    );
}

// ---------------------------------------------------------------------------
// The post-surgery workflow graph — fixes/2026-09-13-cicd-redundancies
//
// Each fixture below entered as a `pending_contract` oracle and was promoted
// with Phase 8's surgery. They pin the SHAPE of the graph; the assertions
// above — `GATED_JOBS`, `ci_gate_is_the_single_required_check`,
// `retired_specialized_workflows_and_jobs_are_absent`, and the two
// suite-ownership tests — pin what each surviving job may do.
// ---------------------------------------------------------------------------

/// One job's block, or `None` when the workflow does not define it.
///
/// [`job_block`] panics with its own wording for a missing job; the caller
/// below needs to say which job is missing and why that matters instead.
fn optional_job_block(file: &str, header: &str) -> Option<String> {
    jobs(&workflow(file))
        .into_iter()
        .find(|job| job.starts_with(header))
}

/// Every top-level job id of `ci.yml`, in file order.
fn top_level_job_ids(file: &str) -> Vec<String> {
    jobs(&workflow(file))
        .iter()
        .map(|block| {
            block
                .lines()
                .next()
                .unwrap_or("")
                .trim()
                .trim_end_matches(':')
                .to_owned()
        })
        .collect()
}

/// `ci.yml`'s whole top-level job set. `permission-scope` reports a change
/// that may widen the repository's committed permissions. `ci-tooling` and
/// `biscuit-tui-captured-stdout` retired into their owners' package cells and
/// the advisory `summary` became `ci-reporting`; `build` and `area-drift`
/// arrived with the single-OS-compile fix; `publish-observations`, which
/// turns post-merge hosted cell observations into notes, sits outside the
/// gate's fold; `promote` (R2 path) copies merged pull requests' evidence
/// into `main` before a post-merge plan, also outside the fold. The nightly
/// `certify-nightly` retired with the CI schedule. The advisory
/// `post-merge-record` writes a scoped request's run record.
const TARGET_CI_JOBS: [&str; 13] = [
    "validation",
    "promote",
    "scope",
    "release-guard",
    "preflight",
    "build",
    "area-ci",
    "area-drift",
    "permission-scope",
    "publish-observations",
    "ci-gate",
    "ci-reporting",
    "post-merge-record",
];

/// The workflow declares exactly the jobs in its scheduling and reporting contract.
#[test]
fn ci_defines_exactly_the_surviving_top_level_jobs() {
    let mut actual = top_level_job_ids("ci.yml");
    actual.sort_unstable();
    let mut expected = TARGET_CI_JOBS.map(str::to_owned).to_vec();
    expected.sort_unstable();
    assert_eq!(
        expected, actual,
        "ci.yml must define exactly {expected:?}, got {actual:?}"
    );
}

/// AC15/R11: the gate folds exactly [`GATED_JOBS`] — no more, no fewer.
#[test]
fn ci_gate_needs_exactly_the_surviving_blocking_jobs() {
    let gate = job_block("ci.yml", "  ci-gate:");
    let executable: String = gate
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");

    let needs: Vec<String> = executable
        .split_once("    needs:\n")
        .expect("ci-gate must declare a needs list")
        .1
        .lines()
        .take_while(|line| line.starts_with("      - "))
        .map(|line| line.trim_start_matches("      - ").trim().to_owned())
        .collect();
    let expected = GATED_JOBS;
    assert_eq!(
        expected.map(str::to_owned).to_vec(),
        needs,
        "ci-gate must fold exactly {expected:?}, got {needs:?}"
    );

    for retired in ["biscuit-tui-captured-stdout", "ci-tooling"] {
        assert!(
            !executable.contains(retired),
            "ci-gate must fold exactly the surviving jobs; its RESULTS \
             block still names {retired}"
        );
    }

    // Unchanged by this fix (spec D6): the accept clause and the
    // fixed name the `protect-your-bacon` ruleset requires.
    assert!(
        executable.contains("success|skipped)") && executable.contains("exit 1"),
        "ci-gate must still accept exactly `success` and `skipped`"
    );
    assert!(
        executable.contains("\n    name: ci-gate\n"),
        "the required context name is not this fix's to change"
    );
}

/// AC7: the dedicated Windows workflow retires with the job that called it.
#[test]
fn the_windows_captured_stdout_workflow_is_absent() {
    let path = repo_root()
        .join(".github/workflows/biscuit-tui-windows-captured-stdout.yml");
    assert!(
        !path.exists(),
        "biscuit-tui-windows-captured-stdout.yml must be absent once \
         the test is ordinary L1 evidence"
    );
    assert!(
        ORCHESTRATED.is_empty(),
        "the specialized-workflow inventory must be absent of retired \
         entries; it still names {:?}",
        ORCHESTRATED.map(|(name, _, _)| name)
    );

    // B4: retiring the caller orphans the flag that selected it. A
    // flag nothing reads is the shape this whole fix removes.
    let ci = workflow("ci.yml");
    assert!(
        !ci.contains("biscuit_tui"),
        "the `biscuit_tui` scope output must be absent once its only \
         consumer is gone"
    );
    assert!(
        !read("ci-planner/lib/src/selection/scope.rs").contains("\"biscuit-tui\""),
        "the `biscuit-tui` area flag must be absent from the planner"
    );
}

/// AC12: the report is advisory, and nothing that blocks may be.
#[test]
fn ci_reporting_is_advisory_and_no_blocking_job_is() {
    let report = optional_job_block("ci.yml", "  ci-reporting:").unwrap_or_else(|| {
        panic!("ci-reporting must exist; `summary` has not been replaced")
    });
    assert!(
        report.contains("\n    if: always()\n"),
        "ci-reporting must run even when every producer failed"
    );
    assert!(
        report.contains("\n    continue-on-error: true\n"),
        "ci-reporting must be structurally advisory, not advisory by \
         virtue of its script always succeeding"
    );

    // R11: it is NOT folded. `continue-on-error` would convert its
    // failure to `success` in the fold anyway, so listing it would be
    // misleading rather than merely redundant. Comments are stripped first —
    // `ci-gate`'s `needs:` comment names the job it deliberately omits.
    let gate = job_block("ci.yml", "  ci-gate:");
    let gate_executable: String = gate
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        !gate_executable.contains("ci-reporting"),
        "ci-gate must not fold the advisory report"
    );

    for id in TARGET_CI_JOBS {
        if id == "ci-reporting" || id == "post-merge-record" {
            continue;
        }
        let block = job_block("ci.yml", &format!("  {id}:"));
        assert!(
            !block.contains("\n    continue-on-error:"),
            "ci-reporting must be the only advisory job; `{id}` carries \
             continue-on-error at job level"
        );
    }
}

/// Spec §6: the report waits for the whole run, `ci-gate` included, so the
/// account it writes describes a settled run rather than one in flight.
#[test]
fn ci_reporting_needs_exactly_the_four_documents_it_reports_on() {
    let report = job_block("ci.yml", "  ci-reporting:");
    let executable: String = report
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect::<Vec<_>>()
        .join("\n");

    let needs: Vec<String> = executable
        .split_once("    needs:\n")
        .expect("ci-reporting must declare a needs list")
        .1
        .lines()
        .take_while(|line| line.starts_with("      - "))
        .map(|line| line.trim_start_matches("      - ").trim().to_owned())
        .collect();
    let expected = ["validation", "scope", "area-ci", "ci-gate"];
    assert_eq!(
        expected.map(str::to_owned).to_vec(),
        needs,
        "ci-reporting must wait on exactly {expected:?}, got {needs:?}"
    );
}

/// Spec §6 / D7: the report aggregates through the shared typed model. Parsing
/// the raw JUnit artifacts here would be a second result model, free to
/// disagree with the area that produced them.
#[test]
fn ci_reporting_aggregates_through_ci_rollup_rather_than_reparsing_artifacts() {
    let report = job_block("ci.yml", "  ci-reporting:");
    assert!(
        report.contains("ci-rollup summarize"),
        "the successful-scope mode must fold the areas' own slices"
    );
    assert!(
        report.contains("--plan ci-artifacts/ci-resolved-plan/resolved-plan.json"),
        "the report's change inventory and dependency sets come from the plan"
    );
    assert!(
        report.contains("pattern: 'ci-results-*'"),
        "the report must read every area's result slice"
    );
    for reparse in ["junit-", "manifest.jsonl", "status-"] {
        assert!(
            !report.contains(reparse),
            "the advisory report must not build a second result model from \
             `{reparse}` artifacts"
        );
    }
}

/// AC16: an area whose cells were all satisfied by evidence still fans out, so
/// its slice still reaches the report.
///
/// This half is the workflow's: with every cell reused, `package-ci` runs no
/// leg, so the slice exists only because the coverage audit neither waits for a
/// successful producer nor conditions its upload on one. The planner's half —
/// that such an area is still in the fan-out at all — is ci-planner's
/// `row_sets_list_an_all_reused_area_so_it_keeps_its_audit`.
#[test]
fn an_all_reused_area_still_produces_its_result_slice() {
    let audit = job_block("_area-ci.yml", "  coverage-audit:");
    assert!(
        audit.contains("\n    if: always()\n"),
        "the coverage audit must run even when no package job executed"
    );
    let upload = audit
        .split_once("name: Upload this area's result slice")
        .expect("the coverage audit must upload its slice")
        .1;
    assert!(
        upload.trim_start().starts_with("if: always()"),
        "the slice upload must not be conditional on a package job having run"
    );
}

// ---------------------------------------------------------------------------
// Work-group 2.C — the Windows captured-stdout test becomes ordinary L1
// ---------------------------------------------------------------------------

/// AC8/AC9: nothing stands between the test and normal L1 discovery.
///
/// Asserted from this suite rather than from a Biscuit TUI test because the
/// subject is *discoverability* — a test that no recipe selects cannot assert
/// its own reachability, which is the failure mode
/// `features/2026-07-24-devops/ci-failure-inventory.md` records.
#[test]
fn the_windows_captured_stdout_test_is_discoverable_as_ordinary_l1() {
    let test = read("biscuit-tui/cli/tests/level2/windows_captured_stdout.rs");
    assert!(
        !test.contains("#[ignore"),
        "the test must be reachable by the canonical L1 recipe, but it \
         is still `#[ignore]`d"
    );
    assert!(
        !test.contains("sleep(Duration::from_millis("),
        "the test must be reachable by the canonical L1 recipe without \
         a fixed readiness sleep (AC9); bounded observation replaces it"
    );
    // The tier contract expresses "Windows-only" with the `cfg`, never
    // with a prefix or an attribute (spec D4).
    assert!(
        test.contains("#![cfg(windows)]"),
        "the test must be reachable by the canonical L1 recipe on \
         Windows and compiled out elsewhere; its `#![cfg(windows)]` is \
         gone"
    );

    let justfile = read("biscuit-tui/justfile");
    assert!(
        !justfile.contains("test-windows-captured-stdout"),
        "the test must be reachable by the canonical L1 recipe, so the \
         dedicated recipe that invoked it by exact name is gone"
    );
}

/// NOT pending: the starting advantage Phase 7 depends on.
///
/// `biscuit-tui-cli` already declares `features = ["terminal-tests"]` under
/// `[package.metadata.ci.tests]`, so the CI L1 cell already COMPILES this test
/// target. Removing that declaration would leave the test green-by-absence.
#[test]
fn the_biscuit_tui_cli_l1_cell_already_compiles_the_terminal_test_target() {
    let manifest = read("biscuit-tui/cli/Cargo.toml");
    let tests = manifest
        .split_once("[package.metadata.ci.tests]")
        .expect("biscuit-tui-cli must declare its CI test policy")
        .1;
    assert!(
        tests.contains(r#"features = ["terminal-tests"]"#),
        "the CI L1 cell must compile the terminal-tests target, or the Windows \
         captured-stdout test is absent rather than passing"
    );
}

// ---------------------------------------------------------------------------
// Direct cell execution (`features/2026-09-19-direct-cell-execution`)
//
// These entered as Phase 2 `pending_contract` oracles and were promoted in
// Phase 5, when the row-driven layout landed: every one of them now asserts
// the shipped shape, so a regression fails this suite rather than a decorator.
// ---------------------------------------------------------------------------

/// The input names a workflow declares that carry a LIST OF ENVIRONMENTS —
/// the interface this feature removes. `check-os` is the same interface under
/// a shorter name.
fn declared_environment_list_inputs(file: &str) -> Vec<String> {
    let source = workflow(file);
    let Some((_, inputs_section)) = source.split_once("\n    inputs:\n") else {
        return Vec::new();
    };
    let section = inputs_section
        .split_once("\n\n")
        .map(|(inputs, _)| inputs)
        .unwrap_or(inputs_section);
    section
        .lines()
        .filter_map(|line| line.strip_prefix("      "))
        .filter_map(|line| line.split(':').next())
        .filter(|name| name.ends_with("-environments") || *name == "check-os")
        .map(str::to_owned)
        .collect()
}

/// The row-expanding jobs of `_package-ci.yml`: those whose matrix comes from
/// one of the four row-set inputs the area call passes.
fn row_expanding_jobs() -> Vec<String> {
    let source = workflow("_package-ci.yml");
    let mut found = Vec::new();
    for block in jobs(&source) {
        let executable = executable_lines(&block);
        if ["test-rows", "check-rows", "lint-rows", "wsl-rows"]
            .iter()
            .any(|name| executable.contains(&format!("inputs.{name}")))
        {
            found.push(
                block
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(':')
                    .to_owned(),
            );
        }
    }
    found
}

/// Every producer's `(file, job id, validation step, upload step)` for R10's
/// separate, validated-then-uploaded completion artifact.
///
/// The artifact NAME is derived by `cell_contract.py` from the cell key, so
/// what identifies the upload here is the step, not a literal prefix.
fn completion_upload_steps() -> Vec<(String, String, String, String)> {
    let mut found = Vec::new();
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        for block in jobs(&workflow(file)) {
            let job_steps = steps(&block);
            let Some(upload) = step_named(&job_steps, "Upload this cell's completion record")
            else {
                continue;
            };
            let validation = step_named(&job_steps, "Verify all expected results reported")
                .expect("a completion record is uploaded only where one was validated");
            found.push((
                file.to_owned(),
                block
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .trim_end_matches(':')
                    .to_owned(),
                validation.clone(),
                upload.clone(),
            ));
        }
    }
    found
}

/// AC2 / migration step 2: `_area-ci.yml` calls the execution workflow ONCE
/// for its area, never once per package.
#[test]
fn the_area_workflow_calls_the_execution_workflow_once() {
        assert_eq!(
            vec!["package-ci".to_owned()],
            jobs_containing("_area-ci.yml", "uses: ./.github/workflows/_package-ci.yml"),
            "exactly one job may call the execution workflow"
        );
        let call = executable_lines(&job_block("_area-ci.yml", "  package-ci:"));
        assert!(
            !call.contains("strategy:"),
            "the per-package fan-out is gone: one call per area, no matrix"
        );
}

/// AC2: no reader-facing workflow accepts an independent environment list.
#[test]
fn no_reader_facing_workflow_declares_an_environment_list_input() {
        for file in READER_FACING_WORKFLOWS {
            let offenders = declared_environment_list_inputs(file);
            assert!(
                offenders.is_empty(),
                "{file} still declares the environment list inputs \
                 {offenders:?}; every consumer resolves its execution \
                 contract from the resolved plan by exact cell key"
            );
        }
}

/// Ruling R9 as amended in Phase 7 of `2026-09-19-direct-cell-execution`:
/// exactly one dispatch path per area. The plan contract admits only the
/// path the workflows implement, so no area can be scheduled onto a second
/// one; rollback is a revert of workflows, planner, and audit together rather
/// than a per-area allowlist that could leave them disagreeing.
#[test]
fn the_plan_admits_exactly_the_dispatch_path_the_workflows_implement() {
        let contract: serde_json::Value =
            serde_json::from_str(&read(".github/ci/schemas/contract.json"))
                .expect("contract.json is JSON");
        let admitted: Vec<&str> = contract["vocabulary"]["execution_paths"]
            .as_array()
            .expect("the contract lists its execution paths")
            .iter()
            .filter_map(serde_json::Value::as_str)
            .collect();
        assert_eq!(
            vec!["rows"],
            admitted,
            "the plan may only name a dispatch path a shipped workflow implements"
        );
        assert!(
            !row_expanding_jobs().is_empty(),
            "the admitted `rows` path has no row-expanding job to run it"
        );
        for file in READER_FACING_WORKFLOWS {
            assert!(
                declared_environment_list_inputs(file).is_empty(),
                "{file} declares an environment list beside the rows: an area \
                 would have two dispatch paths"
            );
            assert!(
                !executable_lines(&workflow(file)).contains("execution_path"),
                "{file} branches on `execution_path`, which implies a second path"
            );
        }
        assert!(
            !repo_root().join(".github/ci/direct-execution.json").exists(),
            "the retired per-area allowlist is back; nothing reads it"
        );
}

/// Phase 8 of `2026-09-19-direct-cell-execution` retired the scope document's
/// `matrix` and `area_matrix`. A reader that still asks for either gets
/// `null` from `jq`, which iterates to nothing: the gate loop would run no
/// gate and report green. So every shipped reader is swept for the lookup.
#[test]
fn no_shipped_reader_consumes_a_retired_environment_list_projection() {
    let mut readers: Vec<PathBuf> = vec![
        repo_root().join(".githooks/pre-push"),
        repo_root().join("justfile"),
    ];
    for dir in [".github/workflows", "just", "scripts/ci"] {
        for entry in fs::read_dir(repo_root().join(dir)).expect("read reader directory") {
            let path = entry.expect("dir entry").path();
            let name = path.file_name().and_then(|name| name.to_str()).unwrap_or("");
            // The suites assert the retirement, so they name the fields.
            if path.is_file() && !name.starts_with("test_") {
                readers.push(path);
            }
        }
    }
    assert!(readers.len() > 20, "the sweep must be non-vacuous ({} files)", readers.len());
    let lookups = [".area_matrix", ".matrix[", ".matrix |", r#"["matrix"]"#, r#"["area_matrix"]"#];
    let mut offenders = Vec::new();
    for path in &readers {
        let Ok(source) = fs::read_to_string(path) else {
            continue;
        };
        for lookup in lookups {
            if source.contains(lookup) {
                offenders.push(format!("{} reads `{lookup}`", path.display()));
            }
        }
    }
    assert!(
        offenders.is_empty(),
        "read the plan's package records and cells instead: {offenders:#?}"
    );
}

/// The `workflow_call` input names `file` declares, in declaration order.
fn workflow_call_inputs(file: &str) -> Vec<String> {
    let source = workflow(file);
    let mut lines = source
        .lines()
        .skip_while(|line| *line != "  workflow_call:")
        .skip_while(|line| *line != "    inputs:")
        .skip(1);
    let mut names = Vec::new();
    for line in lines.by_ref() {
        let indent = line.len() - line.trim_start().len();
        if line.trim().is_empty() || line.trim_start().starts_with('#') || indent > 6 {
            continue;
        }
        if indent < 6 {
            break;
        }
        names.push(line.trim().trim_end_matches(':').to_owned());
    }
    names
}

/// Phase 8 of `2026-09-19-direct-cell-execution`: the environment-list
/// interface is retired, so each reusable workflow's inputs are pinned
/// exactly rather than screened by name. A reintroduced `packages`, `gates`,
/// `wsl`, or `builds` input is a second description of what runs, and a
/// heuristic on `-environments` would not see it.
#[test]
fn the_reusable_workflows_accept_only_rows_and_run_scalars() {
    const EXPECTED: &[(&str, &[&str])] = &[
        (
            "_area-ci.yml",
            &[
                "tested-revision",
                "area",
                "slug",
                "rows",
                "accepted-gaps",
                "measure-compiler-work",
                "evidence-proof",
                "evidence-writes",
                "plan-artifact",
                "scope-artifact",
                "attempt-bound",
            ],
        ),
        (
            "_package-ci.yml",
            &[
                "tested-revision",
                "test-rows",
                "check-rows",
                "lint-rows",
                "wsl-rows",
                "measure-compiler-work",
                "evidence-proof",
                "evidence-writes",
                "plan-artifact",
            ],
        ),
        (
            "_wsl-ci.yml",
            &[
                "tested-revision",
                "row",
                "distribution",
                "evidence-proof",
                "evidence-writes",
                "plan-artifact",
            ],
        ),
    ];
    for (file, expected) in EXPECTED {
        assert_eq!(
            workflow_call_inputs(file),
            *expected,
            "{file}'s inputs changed: a producer takes its rows and per-run \
             scalars only, and resolves everything else from the plan by cell key"
        );
    }
    // The attempt-binding inputs are optional and default to the historical
    // names, so a pull request or full dispatch reads exactly what it did.
    for (file, input, default) in [
        ("_area-ci.yml", "plan-artifact", "ci-resolved-plan"),
        ("_area-ci.yml", "scope-artifact", "ci-scope"),
        ("_area-ci.yml", "attempt-bound", "false"),
        ("_package-ci.yml", "plan-artifact", "ci-resolved-plan"),
        ("_wsl-ci.yml", "plan-artifact", "ci-resolved-plan"),
    ] {
        let source = workflow(file);
        let block: String = source
            .split_once(&format!("\n      {input}:\n"))
            .unwrap_or_else(|| panic!("{file} declares `{input}`"))
            .1
            .lines()
            .take_while(|line| line.starts_with("        "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            block.contains("required: false") && block.contains(&format!("default: {default}")),
            "{file} `{input}` must be optional with default `{default}`: {block}"
        );
    }
}

/// Every producer status is bound to the attempt that wrote it on every
/// event: a status names no attempt, so a pull request's rerun of failed
/// jobs uploads the same name twice, and only the binding lets evidence
/// ingestion read the rerun attempt's own status.
#[test]
fn every_producer_status_is_bound_on_every_event() {
    for (file, count) in [("_package-ci.yml", 3), ("_wsl-ci.yml", 1)] {
        let source = workflow(file);
        let steps: Vec<&str> = source.split("- name: Bind producer status to this attempt\n").skip(1).collect();
        assert_eq!(steps.len(), count, "{file} binds each producer status it uploads");
        for step in steps {
            let guard = step.lines().next().unwrap_or_default().trim();
            assert_eq!(
                guard, "if: ${{ always() && steps.cell.outputs.status_artifact != '' }}",
                "{file}: a status binding is never limited to scoped runs"
            );
        }
    }
}

/// The row-expanding jobs exist, each behind its scalar guard, none labelled
/// with an expression GitHub would render raw on a whole-job skip.
#[test]
fn every_row_expanding_job_carries_a_scalar_guard_and_no_expression_name() {
        let rows = row_expanding_jobs();
        assert!(
            !rows.is_empty(),
            "no row-driven job expands a row-set input; the workflows are \
             still driven by environment lists"
        );
        for job_id in &rows {
            let block = job_block("_package-ci.yml", &format!("  {job_id}:"));
            let executable = executable_lines(&block);
            assert!(
                executable.contains("if:"),
                "{job_id} must carry the planner's scalar guard so an empty \
                 row set skips before matrix expansion"
            );
            if let Some(name) = job_name(&block) {
                assert!(
                    !name.contains("${{"),
                    "{job_id} is skippable and must carry no expression name: \
                     GitHub never evaluates the matrix context for a skipped job"
                );
            }
        }
}

/// R3's negative: expensive tiers no longer stage behind L1. One native test
/// job over L1, L2, and browser rows cannot express `needs:`-ordered staging,
/// and the specification forbids an L1 prerequisite that would suppress
/// required L2 or browser work after a test failure.
#[test]
fn no_test_row_job_stages_behind_another_test_row_job() {
        let source = workflow("_package-ci.yml");
        assert!(
            !source.contains("needs: test\n"),
            "the D4 staging (`needs: test`) is gone: no test row's job may \
             depend on another test job's success"
        );
        for block in jobs(&source) {
            let header = block.lines().next().unwrap_or("").trim().to_owned();
            let executable = executable_lines(&block);
            if !executable.contains("inputs.test-rows")
                && !executable.contains("inputs.wsl-rows")
            {
                continue;
            }
            assert!(
                !executable.contains("\n    needs:"),
                "{header}: a row-expanding test job must not wait on another \
                 test job"
            );
        }
}

/// R10 / AC5: every executing cell's producer uploads JUnit, status, AND a
/// completion artifact; the completion upload is written only after
/// validation succeeds.
#[test]
fn every_producer_uploads_a_completion_artifact() {
        let uploads = completion_upload_steps();
        assert_eq!(
            4,
            uploads.len(),
            "every executing cell's producer — check, test, lint, and the guest \
             — must certify itself; a green status without its completion \
             record must not be possible"
        );
        for (file, job_id, validation, upload) in &uploads {
            assert!(
                upload.contains("name: ${{ steps.cell.outputs.completion_artifact }}"),
                "{file}:{job_id} names its completion artifact from the cell reader"
            );
            assert!(
                validation.contains("scripts/ci/completion.py"),
                "{file}:{job_id} validates before it publishes"
            );
            // Unconditional, in both steps: a cell that did not prove itself
            // must not reach the upload at all, and `if: always()` here would
            // publish whatever an earlier attempt left behind.
            for (what, step) in [("validation", validation), ("upload", upload)] {
                assert!(
                    !step.contains("if:"),
                    "{file}:{job_id}: the completion {what} carries no status \
                     predicate — it runs when the gate ran, or not at all"
                );
            }
            let block = job_block(file, &format!("  {job_id}:"));
            let job_steps = steps(&block);
            let junit = step_named(&job_steps, "Upload JUnit")
                .or_else(|| step_named(&job_steps, "Upload WSL2 Level 1 test results"));
            let status = step_named(&job_steps, "Upload producer status")
                .expect("every producer uploads its status");
            assert!(
                status.contains("if: ${{ always() && steps.cell.outputs.status_artifact != '' }}"),
                "{file}:{job_id}: the status upload still publishes after a failure"
            );
            if let Some(junit) = junit {
                assert!(
                    junit.contains("!cancelled()"),
                    "{file}:{job_id}: the JUnit upload still publishes after a failure"
                );
            }
        }
}

/// AC5's upload-failure case: a REQUIRED upload failure fails the producer.
#[test]
fn a_failed_required_upload_fails_the_job() {
        let uploads = completion_upload_steps();
        assert!(
            !uploads.is_empty(),
            "the completion upload this contract judges does not exist"
        );
        for (file, job_id, validation, upload) in &uploads {
            // Scoped to the two steps that carry the proof. The measurement
            // steps in the same job stay advisory on purpose — a broken
            // instrument must never turn a green gate red — so a job-wide
            // check here would forbid the wrong thing.
            for (what, step) in [("validation", validation), ("upload", upload)] {
                assert!(
                    !step.contains("continue-on-error"),
                    "{file}:{job_id}: a failed required {what} fails the job; an \
                     unuploaded completion record would leave a green cell with \
                     no evidence behind it"
                );
            }
        }
}

/// AC5's cancellation case: failure-path publication stays best effort under
/// the existing cancellation rules — the diagnostic uploads keep their
/// non-success conditions while the completion upload stays required.
#[test]
fn cancellation_keeps_failure_path_publication_best_effort() {
        assert!(
            !completion_upload_steps().is_empty(),
            "the completion upload steps this contract judges do not exist"
        );
        for file in ["_package-ci.yml", "_wsl-ci.yml"] {
            for block in jobs(&workflow(file)) {
                let executable = executable_lines(&block);
                if executable.contains("name: ${{ steps.cell.outputs.junit_artifact }}") {
                    assert!(
                        executable.contains("!cancelled()") || executable.contains("always()"),
                        "{file}: the JUnit diagnostic upload keeps publishing \
                         after a failure or cancellation"
                    );
                }
            }
        }
}

/// AC3: an all-reused or gap-only area makes no execution call but keeps its
/// blocking audit, its slice, and its gap publisher.
#[test]
fn an_all_reused_area_skips_execution_but_keeps_its_audit_slice_and_publisher() {
        let call = executable_lines(&job_block("_area-ci.yml", "  package-ci:"));
        assert!(
            call.contains("if:"),
            "the execution call is guarded by the planner's row-set flags so \
             an all-reused or gap-only area makes no call at all"
        );
        assert!(
            call.contains("has_test_rows")
                || call.contains("has_check_rows")
                || call.contains("has_lint_rows")
                || call.contains("has_wsl_rows"),
            "the guard is the planner's scalar row-set flags"
        );

        // The area's own obligations survive the skipped call.
        let audit = executable_lines(&job_block("_area-ci.yml", "  coverage-audit:"));
        assert!(
            audit.contains("if: always()"),
            "the audit runs even when every producer was skipped"
        );
        assert!(
            audit.contains("ci-results-"),
            "the area's result slice is still uploaded"
        );
        let publisher = executable_lines(&job_block("_area-ci.yml", "  accepted-gaps:"));
        assert!(
            publisher.contains("publish_gaps.py"),
            "the neutral gap checks are still published"
        );
}

/// NOT pending: every matrix in the reader-facing workflows keeps
/// `fail-fast: false`, today and under the row-driven layout Phase 5 lands.
#[test]
fn every_matrix_in_the_reader_facing_workflows_keeps_fail_fast_false() {
    let mut checked = 0;
    for file in READER_FACING_WORKFLOWS {
        for block in jobs(&workflow(file)) {
            if !block.contains("\n    strategy:") {
                continue;
            }
            checked += 1;
            let header = block.lines().next().unwrap_or("").trim().to_owned();
            assert!(
                block.contains("fail-fast: false"),
                "{file}:{header} declares a matrix without fail-fast: false; one \
                 red cell must never cancel its unevidenced siblings"
            );
        }
    }
    assert!(
        checked > 0,
        "the reader-facing workflows carry matrices; this contract went vacuous"
    );
}

// --- the nightly plans per environment anchor and certifies what it proved -----

/// The `permissions:` entries a job block declares at job level, as
/// `(scope, access)` pairs; empty when the job inherits the workflow's.
fn job_permissions(block: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut inside = false;
    for line in executable_lines(block).lines() {
        if line == "    permissions:" {
            inside = true;
            continue;
        }
        if inside {
            if !line.starts_with("      ") {
                break;
            }
            let (scope, access) = line.trim().split_once(':').expect("a permission entry");
            entries.push((scope.to_owned(), access.trim().to_owned()));
        }
    }
    entries
}

fn named_job(file: &str, id: &str) -> String {
    job_block(file, &format!("  {id}:"))
}

/// Both scoped modes plan as the `push` event from a zero base, each
/// environment from its own coverage anchor; a failed anchor read, or any
/// authority but `r2`, plans every push environment in full through the same
/// anchored path with a coded reason. No push's own diff and no single base.
#[test]
fn the_scoped_request_plans_from_per_environment_anchors_and_never_a_single_base() {
    let ci = workflow("ci.yml");
    let scope = executable_lines(&named_job("ci.yml", "scope"));
    let branch = scope
        .find(r#"elif [[ "$MODE" == "push" || "$MODE" == "recheck" ]]; then"#)
        .expect("the scoped branch");
    let end = branch
        + scope[branch..]
            .find(r#"base="$PR_BASE""#)
            .expect("the pull-request branch follows the scoped one");
    let scoped = &scope[branch..end];
    let mut at = 0;
    for line in [
        "planner_event=push",
        r#"base="0000000000000000000000000000000000000000""#,
        r#"head="$PUSH_HEAD""#,
        r#"if [[ "$AUTHORITY" == "r2" ]]; then"#,
        "if evidence-client anchors read --event push > coverage-anchors.json; then",
        "scope_args=(--anchors coverage-anchors.json)",
        "anchors_reason=api-failure",
        "anchors_reason=policy-uncertified",
        r#"scope_args=(--full-recovery-anchors "$anchors_reason")"#,
    ] {
        let found = scoped[at..]
            .find(line)
            .unwrap_or_else(|| panic!("the scoped branch must carry, in order, `{line}`:\n{scoped}"));
        at += found + line.len();
    }
    assert!(
        !scoped.contains("git diff") && !scoped.contains("diff_scope.py"),
        "a scoped plan takes no file list from the push's own diff"
    );
    assert!(scope.contains(r#"event_args=(--event "$planner_event")"#));
    for stale in ["nightly-base", "nightly_base", "nightly-anchors"] {
        assert!(
            !executable_lines(&ci).contains(stale),
            "ci.yml must not call the retired lookup `{stale}`"
        );
    }
}

/// The evidence verifier runs for every request but a full dispatch. A scoped
/// request always overlays the verifier's failures and blocking dispositions
/// (none included): on r2 through the bound `apply --overlay-failures`, on
/// notes through the note verifier's typed blocking list. A pull request
/// passes neither.
#[test]
fn the_evidence_verifier_runs_for_scoped_requests_and_skips_full_dispatch() {
    let scope = executable_lines(&named_job("ci.yml", "scope"));
    assert!(
        scope.contains(r#"if [[ "$MODE" != "full" ]]; then"#),
        "the verifier and overlay run for every mode but a full dispatch"
    );
    assert!(
        !scope.contains(r#""$EVENT_NAME" != "schedule""#) && !scope.contains("--failure-decision"),
        "no schedule exclusion, and the typed overlay replaced the failure decision"
    );
    assert!(
        scope.contains(
            "overlay=(apply --selection resolved-plan.json --context context.json\n                \
             --verification evidence-decision.json --scope \"$scope_label\")\n              \
             if (( scoped )); then\n                overlay+=(--overlay-failures)"
        ),
        "on r2 the bound overlay carries the decision's failures for a scoped request alone"
    );
    assert!(
        scope.contains("if (( scoped )); then\n                notes_blocking=(--blocking-evidence blocking-evidence.json)"),
        "on notes a scoped request asks the note verifier for the same list"
    );
    assert_eq!(1, scope.matches("--overlay-failures").count(), "only the scoped r2 overlay applies failures");
    assert!(
        scope.contains(r#"elif [[ "$AUTHORITY" == "r2" ]] || (( ${#notes_blocking[@]} )) || "#)
            && scope.contains(r#"--accepted-cells accepted-cells.json
                "${notes_blocking[@]}""#),
        "an armed overlay always runs, even with nothing accepted"
    );
}

#[test]
fn the_evidence_verifier_vouches_for_hosted_artifacts_through_the_token() {
    let scope = named_job("ci.yml", "scope");
    let lines = executable_lines(&scope);
    assert!(
        lines.contains(r#"--artifact-repo "$GITHUB_REPOSITORY""#),
        "discovery must fetch hosted artifacts, or a hosted observation earns no credit"
    );
    assert!(
        scope.contains("GH_TOKEN: ${{ github.token }}"),
        "the artifact lookup needs the read-only job token"
    );
}

#[test]
fn the_scope_job_reads_contents_and_actions_and_writes_nothing() {
    let scope = named_job("ci.yml", "scope");
    assert_eq!(
        vec![
            ("contents".to_owned(), "read".to_owned()),
            ("actions".to_owned(), "read".to_owned()),
            ("pull-requests".to_owned(), "read".to_owned()),
        ],
        job_permissions(&scope),
        "the scope job reads anchors, hosted artifacts and live Release PR facts"
    );
}

/// Git-note certification ended with the CI schedule: no job certifies a
/// re-check's coverage from notes, no plan output feeds one, and the gate's
/// fold and the write scopes are what they were.
#[test]
fn no_ci_job_certifies_coverage_from_git_notes() {
    let ci = executable_lines(&workflow("ci.yml"));
    for retired in [
        "certify-nightly",
        "reuse_validation.py certify",
        "reuse_validation.py nightly-anchors",
        "nightly-anchors.json",
        "coverage_environments",
    ] {
        assert!(!ci.contains(retired), "ci.yml must not carry the retired `{retired}`");
    }

    let gate = executable_lines(&named_job("ci.yml", "ci-gate"));
    let gate_needs: Vec<&str> = gate
        .lines()
        .skip_while(|line| line.trim() != "needs:")
        .skip(1)
        .take_while(|line| line.trim_start().starts_with("- "))
        .map(|line| line.trim_start_matches([' ', '-']))
        .collect();
    assert_eq!(
        gate_needs,
        [
            "validation",
            "scope",
            "preflight",
            "build",
            "area-ci",
            "area-drift",
            "permission-scope",
            "release-guard",
        ],
        "ci-gate stays a policy-free fold of the blocking jobs"
    );
    assert_eq!(
        vec!["area-ci".to_owned()],
        jobs_containing("ci.yml", "checks: write"),
        "no certification or scope job may hold `checks: write`"
    );
    assert_eq!(
        vec!["publish-observations".to_owned()],
        jobs_containing("ci.yml", "contents: write"),
        "only the Git-note observation publisher may hold `contents: write`"
    );
}

/// A pull request proves Linux and macOS; the post-merge push proves Linux,
/// Windows and WSL2, so their failures surface on the merge that caused them; a
/// main re-check is the recovery path, and no event waits for another. macOS is
/// proved only for a pull request, from a developer's Mac: hosted macOS runners
/// cannot be relied on, and post-merge work would request them.
#[test]
fn each_event_proves_its_environments() {
    let table: serde_json::Value =
        serde_json::from_str(&read(".github/ci/environments.json")).expect("environments.json");
    let environments = table["environments"].as_array().expect("environments list");
    let scheduled_on = |event: &str| -> Vec<&str> {
        environments
            .iter()
            .filter(|record| {
                record["events"]
                    .as_array()
                    .is_some_and(|events| events.iter().any(|name| name == event))
            })
            .filter_map(|record| record["name"].as_str())
            .collect()
    };
    assert_eq!(
        vec!["ubuntu-latest", "macos-latest"],
        scheduled_on("pull_request"),
        "a pull request proves Linux and macOS only"
    );
    assert_eq!(
        vec!["ubuntu-latest", "windows-latest", "wsl2-ubuntu"],
        scheduled_on("push"),
        "the post-merge push proves every environment but macOS"
    );
    assert_eq!(
        vec!["ubuntu-latest", "windows-latest", "wsl2-ubuntu"],
        scheduled_on("workflow_dispatch"),
        "a main re-check can recover missing evidence on every environment but macOS"
    );
    assert!(scheduled_on("schedule").is_empty());
    let validation = executable_lines(&named_job("ci.yml", "validation"));
    assert!(
        !validation.contains("--wait-minutes"),
        "no request waits for a pull request's run"
    );
}

// --- hosted cells are recorded as durable observations ------------------------

/// The producer jobs that finish a hosted cell, as `(file, job header, the
/// step id of the gate command, the artifact name the upload uses, the
/// proof-mode recorder's step name, the step id that says the client is
/// available)`. An empty id means the job-level `BISCUIT_EVIDENCE_CLIENT`
/// the setup action exports.
type ObservationProducer = (&'static str, &'static str, &'static str, &'static str, &'static str, &'static str);

fn observation_producers() -> [ObservationProducer; 2] {
    [
        (
            "_package-ci.yml",
            "  test:",
            "gate",
            "observation-${{ matrix.package }}-${{ matrix.gate }}-${{ matrix.environment }}",
            "Record this cell's observation with its attempt proof",
            "",
        ),
        (
            "_wsl-ci.yml",
            "  wsl:",
            "l1",
            "observation-${{ steps.cell.outputs.package }}-${{ steps.cell.outputs.gate }}-wsl2-ubuntu",
            "Record this cell's observation in the guest",
            "guest_client",
        ),
    ]
}

#[test]
fn every_hosted_producer_records_and_uploads_its_cell_on_every_event() {
    let guard = "if: ${{ !cancelled() && inputs.evidence-writes }}";
    for (file, header, gate_id, artifact, proof_name, client_id) in observation_producers() {
        let job = job_block(file, header);
        let all = steps(&job);
        let names: Vec<String> = all.iter().map(|step| step_name(step)).collect();
        let position = |name: &str| {
            names
                .iter()
                .position(|candidate| candidate == name)
                .unwrap_or_else(|| panic!("{file}: `{}` must carry the `{name}` step", header.trim()))
        };
        let completion = position("Upload this cell's completion record");
        let record = position("Record this cell's observation");
        let proof = position(proof_name);
        let upload = position("Upload this cell's observation");
        assert!(
            completion < record && record + 1 == proof && proof + 1 == upload && upload + 1 == all.len(),
            "{file}: the observation is recorded after the completion record is uploaded, by the \
             legacy recorder or the proof-mode one, uploaded straight after, and is the job's last step"
        );

        // The two recorders' guards are complements over the same two facts,
        // so exactly one records the cell: the default (`legacy`) and a proof
        // mode whose client could not be set up keep the Python emitter.
        let available = if client_id.is_empty() {
            ("env.BISCUIT_EVIDENCE_CLIENT == ''".to_owned(), "env.BISCUIT_EVIDENCE_CLIENT != ''".to_owned())
        } else {
            (format!("steps.{client_id}.outcome != 'success'"), format!("steps.{client_id}.outcome == 'success'"))
        };
        let legacy_guard = format!(
            "if: ${{{{ !cancelled() && inputs.evidence-writes && (inputs.evidence-proof != 'attempt-proof' || {}) }}}}",
            available.0
        );
        let proof_guard = format!(
            "if: ${{{{ !cancelled() && inputs.evidence-writes && inputs.evidence-proof == 'attempt-proof' && {} }}}}",
            available.1
        );
        for (index, step_guard, emitter) in [
            (record, &legacy_guard, "scripts/ci/hosted_observations.py emit"),
            (proof, &proof_guard, "hosted emit"),
        ] {
            let recorder = executable_lines(&all[index]);
            assert!(
                recorder.contains(step_guard.as_str()) && recorder.contains("continue-on-error: true"),
                "{file}: `{}` runs on `!cancelled()` (a failed gate records its honest failure, \
                 a cancelled job records nothing), on every event whose activation permits \
                 writes, under its half of the `evidence-proof` guard, and never changes the verdict",
                names[index]
            );
            assert!(
                recorder.contains(emitter)
                    && recorder.contains(&format!("steps.{gate_id}.outcome"))
                    && recorder.contains("--completion"),
                "{file}: `{}` must emit from the gate's own outcome and the completion record",
                names[index]
            );
            assert!(
                !recorder.contains("success()") && !recorder.contains("always()"),
                "{file}: neither a green-only nor a cancel-proof guard"
            );
        }
        let proof_recorder = executable_lines(&all[proof]);
        assert!(
            proof_recorder.contains("--envelope-version 2")
                && proof_recorder.contains("--status")
                && !proof_recorder.contains("hosted_observations.py"),
            "{file}: the proof-mode recorder writes a version 2 envelope that cites the status"
        );

        // A name the cell contract supplies is empty when the contract never
        // resolved, so that upload also requires it.
        let upload_guard = if artifact.contains("steps.cell.outputs.") {
            "if: ${{ !cancelled() && inputs.evidence-writes && steps.cell.outputs.package != '' }}"
        } else {
            guard
        };
        let uploader = executable_lines(&all[upload]);
        assert!(
            uploader.contains(upload_guard)
                && uploader.contains("uses: actions/upload-artifact@v6")
                && uploader.contains(&format!("name: {artifact}"))
                && uploader.contains("retention-days: 90")
                && uploader.contains("if-no-files-found: ignore"),
            "{file}: the observation uploads under the exact name the publisher collects, kept \
             90 days, and a cell that recorded nothing uploads nothing"
        );
        assert!(
            !uploader.contains("continue-on-error"),
            "{file}: a lost observation upload is a failed producer"
        );
    }
}

#[test]
fn the_observation_recorder_changes_nothing_a_pull_request_can_reach() {
    // Every event records and uploads its observation, pull requests
    // included, so no step that touches one may hold a credential: the
    // artifact is data that a protected reader validates later.
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        for job in jobs(&workflow(file)) {
            for step in steps(&job) {
                let text = executable_lines(&step);
                if text.contains("hosted_observations.py") || text.contains("name: observation-") {
                    assert!(
                        !text.contains("secrets.") && !text.contains("github.token"),
                        "{file}: `{}` handles observations and must hold no credential",
                        step_name(&step)
                    );
                }
            }
        }
        let source = executable_lines(&workflow(file));
        assert!(
            !source.contains("contents: write") && !source.contains("checks: write"),
            "{file}: producers keep the read-only token they inherit"
        );
    }
    let area = executable_lines(&job_block("_area-ci.yml", "  package-ci:"));
    assert!(
        area.contains("contents: read") && !area.contains(": write"),
        "`package-ci` keeps `contents: read` and no permission set to `write`"
    );
    assert_eq!(
        vec!["accepted-gaps".to_owned()],
        jobs_containing("_area-ci.yml", "checks: write"),
        "accepted-gaps stays the sole `checks: write` owner"
    );
}

/// Every attempt-proof step is dormant unless the caller passes
/// `evidence-proof: attempt-proof`, never changes a verdict, and holds no
/// credential: the run's read-only token reaches only the guest's release
/// download, and no bucket secret reaches any of them.
#[test]
fn the_attempt_proof_capture_is_dormant_and_credential_free() {
    let proof_mode = "inputs.evidence-proof == 'attempt-proof'";
    let captured = "steps.capture.outcome == 'success'";
    let mut seen = 0;
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        let source = workflow(file);
        assert!(
            source.contains("      evidence-proof:\n") && source.contains("        default: legacy\n"),
            "{file}: `evidence-proof` defaults to `legacy`, so a caller that passes nothing records v1 as before"
        );
        for job in jobs(&source) {
            for step in steps(&job) {
                let text = executable_lines(&step);
                let proof_step = ["setup-evidence-client", "capture begin", "hosted emit", "hosted command-proof", "name: attempt-proof-"]
                    .iter()
                    .any(|needle| text.contains(needle));
                if !proof_step {
                    continue;
                }
                seen += 1;
                let name = step_name(&step);
                assert!(
                    text.contains(proof_mode) || text.contains(captured),
                    "{file}: `{name}` runs only in proof mode (or after a capture that only proof mode begins)"
                );
                assert!(
                    text.contains("continue-on-error: true") || text.contains("uses: actions/upload-artifact@v6"),
                    "{file}: `{name}` never changes the cell's verdict"
                );
                assert!(!text.contains("secrets."), "{file}: `{name}` must hold no secret");
                assert!(
                    !text.contains("github.token") || name == "Install the evidence client in the guest",
                    "{file}: `{name}` must hold no token; only the guest's release download reads one"
                );
            }
        }
    }
    assert!(seen >= 12, "the proof-mode steps went missing ({seen} found)");
}

/// A hosted cell's attempt proof records what `capture observe` saw on the
/// runner, never the plan's own build record: each job observes with the
/// profile its gate builds and the capabilities it provisions, an archive
/// consumer observes only its tools (its settings are its verified
/// manifest's), and the lint job's flags are the ones the verifier adds for
/// a lint cell.
#[test]
fn hosted_attempt_proofs_record_observed_execution_facts() {
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        assert!(
            !workflow(file).contains("select(.name == $environment) | .build"),
            "{file}: a capture copies no build settings from the plan; it observes them"
        );
    }
    let observing = |file: &str, header: &str| {
        let job = job_block(file, header);
        let found: Vec<String> =
            steps(&job).into_iter().map(|step| executable_lines(&step)).filter(|text| text.contains("capture observe")).collect();
        assert_eq!(found.len(), 1, "{file} `{header}`: one step observes the execution");
        (job, found.into_iter().next().unwrap())
    };
    for (header, profile) in [("  check:", "--profile dev"), ("  lint:", "--profile dev")] {
        let (_, step) = observing("_package-ci.yml", header);
        assert!(step.contains(profile), "`{header}` observes the profile its command builds: {profile}");
    }
    let (_, test) = observing("_package-ci.yml", "  test:");
    assert!(
        test.contains("--profile test") && test.contains("--provides ai-provider-stubs") && test.contains("--provides l2-serial"),
        "the test job observes the test profile and the capabilities it provisions"
    );
    assert!(
        test.contains("if [[ \"$CONSUMES_ARCHIVE\" == true ]]") && test.contains("observe+=(--tools-only)"),
        "an archive consumer observes only its tools"
    );
    let wsl = executable_lines(&workflow("_wsl-ci.yml"));
    assert!(wsl.contains("capture observe") && wsl.contains("--profile test --tools-only"), "the WSL2 guest observes only its tools");

    let (lint, _) = observing("_package-ci.yml", "  lint:");
    assert!(lint.contains("      RUSTFLAGS: \"-D warnings\"\n"), "the lint job's flags");
    assert!(
        read("evidence-client/lib/src/recording/observe.rs").contains(r#"pub const LINT_FLAGS: [&str; 2] = ["-D", "warnings"];"#),
        "the verifier adds the lint job's flags to a lint cell's contract"
    );
}

/// A check or lint cell's attempt proof is recorded after its completion
/// record, on `!cancelled()` so a failed gate keeps a failing proof, and
/// uploaded under the exact name `hosted ingest` reads.
#[test]
fn every_command_cell_uploads_its_attempt_proof_after_its_completion_record() {
    let library = read("evidence-client/lib/src/hosted.rs");
    assert!(
        library.contains(r#"format!("attempt-proof-{package}-{gate}-{environment}")"#),
        "ingestion reads `attempt-proof-<package>-<gate>-<environment>`"
    );
    for gate in ["check", "lint"] {
        let job = job_block("_package-ci.yml", &format!("  {gate}:"));
        let all = steps(&job);
        let names: Vec<String> = all.iter().map(|step| step_name(step)).collect();
        let position = |name: &str| {
            names.iter().position(|candidate| candidate == name).unwrap_or_else(|| panic!("`{gate}` must carry `{name}`"))
        };
        let begin = position("Begin this cell's attempt capture");
        let completion = position("Upload this cell's completion record");
        let record = position("Record this cell's attempt proof");
        let upload = position("Upload this cell's attempt proof");
        assert!(
            begin < completion && completion + 1 == record && record + 1 == upload && upload + 1 == all.len(),
            "`{gate}`: the capture begins before the gate, and its proof is recorded after the \
             completion record and uploaded as the job's last step"
        );
        let guard = "if: ${{ !cancelled() && steps.capture.outcome == 'success' }}";
        let recorder = executable_lines(&all[record]);
        assert!(
            recorder.contains(guard)
                && recorder.contains("evidence-client hosted command-proof")
                && recorder.contains("steps.completion.outcome")
                && recorder.contains("--status"),
            "`{gate}`: the proof cites the status, and the completion record only when it was written"
        );
        let uploader = executable_lines(&all[upload]);
        assert!(
            uploader.contains(guard)
                && uploader.contains(&format!("name: attempt-proof-${{{{ matrix.package }}}}-{gate}-${{{{ matrix.environment }}}}"))
                && uploader.contains("retention-days: 90")
                && uploader.contains("if-no-files-found: ignore"),
            "`{gate}`: the proof uploads under the name ingestion reads, and a refused proof uploads nothing"
        );
    }
}

/// The capture's before and after checks pass an ignored path only inside a
/// declared output, so a cell whose planned work installs Node dependencies
/// must declare every directory that install writes, by its exact path. pnpm
/// installs the whole workspace from any member: the root and each
/// `pnpm-workspace.yaml` member gain `node_modules`. The test job installs
/// before its capture begins, and the homelab frontend lint installs after
/// it; the check job runs no Node work and needs no nested declaration. The
/// hook declares the same set (`every_node_companion_install_is_a_declared_capture_output`
/// in `repo-deps`), from the same workspace file.
#[test]
fn every_node_capable_capture_declares_the_workspace_install_directories() {
    let workspace = read("pnpm-workspace.yaml");
    let members: Vec<&str> = workspace
        .lines()
        .skip_while(|line| *line != "packages:")
        .skip(1)
        .map_while(|line| line.strip_prefix("  - "))
        .map(str::trim)
        .collect();
    assert!(
        members.contains(&"homelab/server/frontend") && members.contains(&"tools/test-audit"),
        "the registered Node companions install through the pnpm workspace: {members:?}"
    );
    let mut install: Vec<String> = vec!["node_modules".to_owned()];
    install.extend(members.iter().map(|member| format!("{member}/node_modules")));
    let declared = |job: &str| -> Vec<String> {
        let all = steps(job);
        let begin = executable_lines(step_named(&all, "Begin this cell's attempt capture").expect("a capture step"));
        let words: Vec<&str> = begin.split_whitespace().collect();
        let mut outputs: Vec<String> =
            words.windows(2).filter(|pair| pair[0] == "--output").map(|pair| pair[1].to_owned()).collect();
        outputs.sort();
        outputs
    };
    for header in ["  test:", "  lint:"] {
        let job = job_block("_package-ci.yml", header);
        assert!(job.contains("steps.cell.outputs.requires_node == 'true'"), "`{header}` can run Node companions");
        let mut expected: Vec<String> = vec!["target".to_owned(), "ci-artifacts".to_owned()];
        expected.extend(install.iter().cloned());
        expected.sort();
        assert_eq!(declared(&job), expected, "`{header}` declares exactly its build output and the workspace install");
    }
    let test = job_block("_package-ci.yml", "  test:");
    let all = steps(&test);
    let position = |name: &str| all.iter().position(|step| step_name(step) == name).expect(name);
    assert!(
        position("Install workspace Node dependencies") < position("Begin this cell's attempt capture"),
        "the test job's install precedes its capture, so the first check already sees it"
    );
    let check = job_block("_package-ci.yml", "  check:");
    assert!(!check.contains("pnpm") && !check.contains("requires_node"), "the check job runs no Node work");
    assert!(
        declared(&check).iter().all(|output| !output.contains('/')),
        "the check job declares no nested dependency directory it never generates"
    );
}

#[test]
fn the_observation_publisher_is_a_trusted_post_merge_job_outside_the_gate() {
    let publisher = named_job("ci.yml", "publish-observations");
    let body = executable_lines(&publisher);
    for required in [
        "always()",
        "(needs.validation.outputs.mode == 'push' || needs.validation.outputs.mode == 'recheck')",
        "needs.validation.outputs.authority == 'notes'",
        "needs.scope.result == 'success'",
        "needs: [validation, scope, area-ci]",
        "ref: ${{ needs.scope.outputs.head }}",
        "scripts/ci/hosted_observations.py publish",
        r#"--run-id "$GITHUB_RUN_ID""#,
        "name: ${{ needs.scope.outputs.plan_artifact }}",
        "--identities ci-artifacts/ci-resolved-plan/gate-input-identities.json",
    ] {
        assert!(body.contains(required), "publish-observations must carry `{required}`");
    }
    assert_eq!(
        vec![
            ("contents".to_owned(), "write".to_owned()),
            ("actions".to_owned(), "read".to_owned()),
        ],
        job_permissions(&publisher),
        "the publisher writes refs (notes) and reads artifacts, nothing else"
    );
    assert!(
        !body.contains("continue-on-error") && !body.contains("|| true"),
        "a publication that fails must fail the run visibly"
    );
    assert!(
        !body.contains("pull_request") && !body.contains("github.head_ref"),
        "no pull-request value reaches the job that holds the write token"
    );

    let gate = executable_lines(&named_job("ci.yml", "ci-gate"));
    assert!(
        !gate.contains("publish-observations"),
        "ci-gate stays a policy-free fold and must not wait on, or fold, the publisher"
    );
    let report = executable_lines(&named_job("ci.yml", "ci-reporting"));
    assert!(
        !report.contains("publish-observations"),
        "the advisory report does not wait on the publisher"
    );
    assert_eq!(
        vec!["publish-observations".to_owned()],
        jobs_containing("ci.yml", "contents: write"),
        "no other ci.yml job holds a write token"
    );
}

/// Producers and the publisher have no planner, so the scope job computes
/// every recorded identity: from the plan as the evidence overlay left it, and
/// before the upload that hands both files on. A failure there loses the
/// observations and never the plan.
#[test]
fn the_scope_job_supplies_every_recorded_gate_input_identity() {
    let scope = steps(&named_job("ci.yml", "scope"));
    let position = |name: &str| {
        scope.iter().position(|step| step_name(step) == name).unwrap_or_else(|| panic!("the scope job must have the `{name}` step"))
    };
    let write = position("Write the plan's gate-input identities");
    assert!(position("Calculate package and area scope") < write && write < position("Upload the resolved execution plan"));
    let step = executable_lines(&scope[write]);
    for required in [
        "if: steps.activation.outputs.evidence_writes == 'true'",
        "continue-on-error: true",
        "hosted_observations.py identities",
        "--plan resolved-plan.json",
        "--out gate-input-identities.json",
    ] {
        assert!(step.contains(required), "the identities step must carry `{required}`");
    }
    for (file, plan) in [("_package-ci.yml", "ci-artifacts/ci-resolved-plan"), ("_wsl-ci.yml", "ci-resolved-plan")] {
        let emit = format!(
            "hosted_observations.py emit \\\n            --plan {plan}/resolved-plan.json \\\n            --identities {plan}/gate-input-identities.json \\\n"
        );
        assert!(executable_lines(&workflow(file)).contains(&emit), "{file}: the recorder reads the scope job's identities");
    }
}

/// A run whose publication never happened leaves its finished cells as
/// artifacts. On the R2 path the next scoped request's protected `promote`
/// ingests the newest completed runs before it promotes; the scope job
/// recovers nothing itself, and the Git-note publisher pushes only its own
/// run's observations. Recovery adds no write credential anywhere.
#[test]
fn earlier_runs_unpublished_evidence_is_recovered_by_promotion_without_a_new_credential() {
    let scope = executable_lines(&named_job("ci.yml", "scope"));
    assert!(
        !scope.contains("hosted_observations.py publish")
            && !scope.contains("hosted_observations.py emit")
            && !scope.contains("hosted ingest"),
        "the scope job reads evidence and writes nothing, recovered or not"
    );

    let promote = named_job("ci.yml", "promote");
    let promote_steps = steps(&promote);
    let recovery = step_named(&promote_steps, "Recover earlier runs' unpublished evidence")
        .expect("promotion recovers recent runs");
    let recovery = executable_lines(recovery);
    assert!(
        recovery.contains(r#"evidence-client hosted ingest --repository "$GITHUB_REPOSITORY" --recent 20"#)
            && recovery.contains(r#"--expected-main "$EXPECTED_MAIN""#),
        "promotion recovers a bounded window, validated against the admitted head"
    );

    let publisher = named_job("ci.yml", "publish-observations");
    let publishing: Vec<String> = steps(&publisher)
        .into_iter()
        .filter(|step| step.contains("hosted_observations.py publish"))
        .collect();
    assert_eq!(1, publishing.len(), "the Git-note publisher has one publication step");
    assert!(
        publishing[0].contains(r#"--run-id "$GITHUB_RUN_ID""#) && !publishing[0].contains("--recent"),
        "the Git-note publisher publishes this run's observations only"
    );
    assert_eq!(
        vec!["publish-observations".to_owned()],
        jobs_containing("ci.yml", "contents: write"),
        "recovery adds no write credential anywhere else"
    );
}

#[test]
fn the_observation_artifact_prefix_is_the_one_the_publisher_collects() {
    let python = read("scripts/ci/hosted_observations.py");
    assert!(
        python.contains(r#"name.startswith("observation-")"#)
            && python.contains(r#"f"observation-{package}-{gate}-{environment}""#),
        "the publisher collects `observation-*` and the module derives names the workflows upload"
    );
    for (file, _, _, artifact, _, _) in observation_producers() {
        assert!(
            workflow(file).contains(&format!("name: {artifact}")),
            "{file}: the uploaded name must follow `observation-<package>-<gate>-<environment>`"
        );
    }
}

// --- cadence guidance agrees with the environment table ------------------------

/// The active documents that state when each environment runs. A bounded list:
/// historical specs and dated timing measurements are snapshots and stay out.
const CADENCE_GUIDANCE: &[&str] = &[
    "CLAUDE.md",
    "docs/topics/ci-cd.md",
    ".github/ci/README.md",
    ".claude/skills/rust-devops/ci-cd.md",
    ".claude/skills/os/SKILL.md",
];

fn environment_events(name: &str) -> Vec<String> {
    let table: serde_json::Value =
        serde_json::from_str(&read(".github/ci/environments.json")).expect("environments.json is JSON");
    table["environments"]
        .as_array()
        .expect("environments.json lists environments")
        .iter()
        .find(|environment| environment["name"] == name)
        .unwrap_or_else(|| panic!("environments.json declares {name}"))["events"]
        .as_array()
        .expect("each environment names its events")
        .iter()
        .map(|event| event.as_str().expect("events are strings").to_owned())
        .collect()
}

/// Lowercased, with backticks dropped and whitespace collapsed, so a claim
/// matches however a document wraps or formats it.
fn normalized(text: &str) -> String {
    text.replace('`', "").split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

/// Claims about the schedule that contradict the environment table, checked as
/// short phrases rather than whole sentences so wording can move freely.
#[test]
fn active_cadence_guidance_agrees_with_the_environment_table() {
    let windows = environment_events("windows-latest");
    let wsl = environment_events("wsl2-ubuntu");
    let windows_on_push = windows.iter().any(|event| event == "push");
    let windows_nightly = windows.iter().any(|event| event == "schedule");
    let wsl_nightly = wsl.iter().any(|event| event == "schedule");

    let mut contradicted: Vec<&str> = Vec::new();
    if !windows_on_push {
        contradicted.extend([
            "push to main adds windows",
            "a push to main adds windows-latest",
            "windows is proven by every push",
            "only windows runs",
        ]);
    }
    if windows_on_push {
        contradicted.extend([
            "a pull request and a push to main prove linux and macos",
            "a push to main proves linux and macos",
            "a push proves linux and macos",
            "push to main no longer adds windows",
        ]);
    }
    if windows_nightly {
        contradicted.extend(["runs wsl2 alone", "plans wsl2 alone", "plans wsl2-ubuntu alone", "the nightly is wsl2's alone"]);
    }

    let mut problems = Vec::new();
    for document in CADENCE_GUIDANCE {
        let text = normalized(&read(document));
        for claim in &contradicted {
            if text.contains(claim) {
                problems.push(format!("{document} says \"{claim}\""));
            }
        }
        if windows_nightly && wsl_nightly && !text.contains("nightly") {
            problems.push(format!("{document} no longer says when Windows and WSL2 run"));
        }
    }
    assert!(
        problems.is_empty(),
        "active CI guidance contradicts .github/ci/environments.json (windows-latest: {windows:?}, \
         wsl2-ubuntu: {wsl:?}):\n  {}",
        problems.join("\n  ")
    );
}

/// The permission-change report runs only the BASE commit's code. The
/// candidate is fetched as objects and never checked out, built, or run; its
/// one Rust build happens in the trusted checkout outside the workspace, so
/// no candidate `.cargo` configuration or toolchain file applies.
#[test]
fn the_permission_classifier_runs_only_trusted_base_code() {
    let job = executable_lines(&job_block("ci.yml", "  permission-scope:"));
    // It waits for admission but not on its outcome: the report describes the
    // event's own delta, so a refused admission still gets one.
    assert!(job.contains("\n    needs: validation\n") && job.contains("\n    if: ${{ !cancelled() }}\n"));
    assert!(
        !job.contains("needs.validation.outputs") && !job.contains("REUSED"),
        "no reuse bypass: every pull request and push is compared"
    );
    assert!(
        job.contains("BASE: ${{ github.event.pull_request.base.sha || github.event.before }}")
            && job.contains("HEAD: ${{ github.event.pull_request.head.sha || github.sha }}"),
        "pull requests compare base/head and pushes before/after"
    );
    assert!(
        !job.contains("actions/checkout"),
        "no workspace checkout: the candidate tree is never materialized"
    );
    assert!(
        job.contains(r#"TRUSTED="$RUNNER_TEMP/permissions-trusted""#),
        "the trusted checkout lives outside the workspace"
    );
    assert!(job.contains(r#"fetch -q --no-tags --depth=1 origin "$BASE" "$HEAD""#));
    assert!(job.contains(r#"checkout -q --detach "$BASE""#), "only the base is checked out");
    assert!(!job.contains(r#"checkout -q --detach "$HEAD""#));
    assert!(job.contains("core.hooksPath /dev/null"), "no hook can run in the trusted checkout");
    for invocation in [
        r#"python3 -I "$helper" scope --repository "$TRUSTED""#,
        r#"python3 -I "$TRUSTED/scripts/ci/permission_scope.py" decide"#,
    ] {
        assert!(job.contains(invocation), "the helper runs isolated, from the trusted checkout: `{invocation}`");
    }
    assert_eq!(job.matches("python3 -I").count(), 2, "no other Python runs in the job");
    assert!(
        job.contains(r#"helper="$TRUSTED/scripts/ci/permission_scope.py""#),
        "the scope helper is the trusted copy"
    );
    assert!(
        job.contains("if [ ! -f \"$helper\" ]; then\n            echo \"decision=uncompared\""),
        "a base without the checker is reported as not compared (bootstrap), never as unchanged"
    );
    let cargo_steps: Vec<&str> = job.split("\n      - ").filter(|step| step.contains("cargo ") || step.contains("rustup ")).collect();
    assert_eq!(cargo_steps.len(), 3, "one toolchain step, one checker step, and one report render");
    for step in cargo_steps {
        assert!(
            step.contains("working-directory: ${{ runner.temp }}/permissions-trusted"),
            "Rust runs only in the trusted checkout: {step}"
        );
        assert!(
            step.contains("if: steps.scope.outputs.decision == 'compare'")
                || step.contains(r#"if: contains(fromJSON('["widens","narrows","unknown"]'), steps.report.outputs.change)"#),
            "compile only on a changed input, and render only a real permission change: {step}"
        );
    }
    assert!(job.contains("cargo run -q --locked -p darkmatter --example permission_widening"));
    assert!(job.contains("RUSTC_WRAPPER: \"\""));
    assert!(!job.contains("continue-on-error"), "a failed classifier must reach ci-gate as `failure`");
    assert!(
        job.contains(r#"*) echo "no scope decision was made" >&2; exit 1 ;;"#),
        "an unknown decision fails closed"
    );
    assert!(!job.contains("\n    outputs:"), "no later job reads the report: the merge is the decision");
}

/// A change that may widen is reported where the merge is decided: one
/// comment on the pull request, rewritten on every push. Nothing requests an
/// approval, and the token can write the comment and nothing else.
#[test]
fn a_possible_widening_is_reported_on_the_pull_request_without_an_approval() {
    let ci = workflow("ci.yml");
    assert!(!ci.contains("environment: permission-widening"), "no job waits for a deployment approval");
    let job = executable_lines(&job_block("ci.yml", "  permission-scope:"));
    assert_eq!(
        job_permissions(&job_block("ci.yml", "  permission-scope:")),
        [
            ("contents".to_owned(), "read".to_owned()),
            ("actions".to_owned(), "read".to_owned()),
            ("pull-requests".to_owned(), "write".to_owned()),
        ],
        "the report comment is the job's only write"
    );
    let report = step_containing(&job, "id: report");
    assert!(
        report.contains(r#"PERMISSION_REPORT_DATA="$RUNNER_TEMP/permission-data.json""#),
        "the trusted script hands the template its data through a file an older copy ignores"
    );
    let render = step_containing(&job, "--render ");
    assert!(
        render.contains(r#"--render "$TRUSTED/.github/ci/permission-report.md""#),
        "the comment is composed from the BASE commit's template"
    );
    let comment = step_containing(&job, "<!-- permission-report -->");
    for condition in [
        "steps.report.outcome == 'success'",
        "github.event_name == 'pull_request'",
        "github.event.pull_request.head.repo.full_name == github.repository",
    ] {
        assert!(comment.contains(condition), "the comment is written only when `{condition}`");
    }
    assert!(
        comment.contains("--method PATCH") && comment.contains("--method POST"),
        "one comment per pull request: the marked one is rewritten, or created"
    );
    assert!(!comment.contains("exit 1"), "the comment never blocks the merge");
}

/// Every file the classifier's decision depends on is itself a checker input,
/// so an attempt to weaken the check is a potential widening.
#[test]
fn the_permission_inputs_name_the_gate_itself() {
    let inputs: serde_json::Value =
        serde_json::from_str(&read(".github/ci/permission-inputs.json")).expect("the inputs file is JSON");
    let checker: Vec<&str> = inputs["checker-inputs"]
        .as_array()
        .expect("checker-inputs is a list")
        .iter()
        .map(|entry| entry.as_str().expect("each input is a path"))
        .collect();
    for required in [
        ".github/ci/permission-inputs.json",
        ".github/workflows/ci.yml",
        "scripts/ci/permission_scope.py",
        ".github/ci/permission-report.md",
        "darkmatter/lib/examples/permission_widening.rs",
        "darkmatter/lib/src/config/",
    ] {
        assert!(checker.contains(&required), "`{required}` must be a checker input");
    }
}


/// The step's own `if:` expression, or an empty string when it has none.
fn step_condition(step: &str) -> &str {
    step.lines()
        .find_map(|line| line.strip_prefix("        if: "))
        .unwrap_or_default()
}

#[test]
fn uploads_named_by_the_cell_contract_skip_when_it_failed_to_resolve() {
    // `cell_contract.py` emits its outputs only once the whole contract
    // resolves. An upload that runs after a failed step (`always()` or
    // `!cancelled()`) and takes its artifact name from those outputs would then
    // run with an empty name and add a second, misleading error.
    let expected = [
        ("_package-ci.yml", "  check:", "Upload producer status", "always()", "status_artifact"),
        ("_package-ci.yml", "  test:", "Upload producer status", "always()", "status_artifact"),
        ("_package-ci.yml", "  lint:", "Upload producer status", "always()", "status_artifact"),
        ("_wsl-ci.yml", "  wsl:", "Upload producer status", "always()", "status_artifact"),
        ("_package-ci.yml", "  test:", "Upload JUnit", "!cancelled()", "junit_artifact"),
        ("_wsl-ci.yml", "  wsl:", "Upload WSL2 Level 1 test results", "!cancelled()", "junit_artifact"),
        ("_wsl-ci.yml", "  wsl:", "Upload this cell's observation", "!cancelled()", "package"),
    ];
    let mut problems = Vec::new();
    for (file, header, name, runs_after_failure, output) in expected {
        let job_steps = steps(&job_block(file, header));
        let Some(step) = step_named(&job_steps, name) else {
            problems.push(format!("{file} {} has no `{name}` step", header.trim()));
            continue;
        };
        let condition = step_condition(step);
        let guard = format!("steps.cell.outputs.{output} != ''");
        if !condition.contains(runs_after_failure) || !condition.contains(&guard) {
            problems.push(format!(
                "{file} {} `{name}` must run on `{runs_after_failure}` and require `{guard}`, \
                 found `if: {condition}`",
                header.trim()
            ));
        }
        // The guard qualifies when the upload runs; the published name stays
        // the contract's (see `retired_packages_reach_verdict_through_package_evidence`).
        if name == "Upload producer status"
            && !step.contains("name: ${{ steps.cell.outputs.status_artifact }}")
        {
            problems.push(format!(
                "{file} {} `{name}` must be named by `steps.cell.outputs.status_artifact`",
                header.trim()
            ));
        }
    }

    // No other upload may be added later without the same guard.
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        for job in jobs(&workflow(file)) {
            for step in steps(&job) {
                if !step.contains("uses: actions/upload-artifact@") {
                    continue;
                }
                let condition = step_condition(&step);
                // A diagnostic gated on a later step's failure cannot run after a
                // failed resolution: that step is skipped, never failed.
                if !(condition.contains("always()") || condition.contains("!cancelled()"))
                    || condition.contains(".outcome == 'failure'")
                {
                    continue;
                }
                let Some(artifact) = step
                    .lines()
                    .find_map(|line| line.strip_prefix("          name: "))
                else {
                    continue;
                };
                // One guarded output suffices: the contract emits all of them
                // or none (the WSL observation's name embeds two).
                let guarded = condition.contains("steps.cell.outputs.") && condition.contains(" != ''");
                if artifact.contains("steps.cell.outputs.") && !guarded {
                    problems.push(format!(
                        "{file} `{}` is named by `{artifact}` but runs after a failed contract \
                         without a nonempty guard",
                        step_name(&step)
                    ));
                }
            }
        }
    }

    assert!(problems.is_empty(), "contract-named uploads:\n  {}", problems.join("\n  "));
}

// ---------------------------------------------------------------------------
// Binary distribution (`distribute-binaries.yml`): credentials, the
// verification boundary, immutability, and recovery
// ---------------------------------------------------------------------------

const DISTRIBUTION: &str = "distribute-binaries.yml";

/// The id of a job block (`  upload:` -> `upload`).
fn job_id(block: &str) -> String {
    block.lines().next().unwrap_or_default().trim().trim_end_matches(':').to_owned()
}

/// A job's `if:` expression, folded block scalars joined into one line.
fn job_condition(block: &str) -> String {
    let mut lines = block.lines().skip_while(|line| !line.starts_with("    if:"));
    let Some(first) = lines.next() else {
        return String::new();
    };
    let mut condition = first.trim_start_matches("    if:").trim().trim_start_matches(">-").trim().to_owned();
    for line in lines.take_while(|line| line.starts_with("      ")) {
        condition.push(' ');
        condition.push_str(line.trim());
    }
    condition
}

/// The workflow token reads everywhere except `upload`, the only writer;
/// only `reuse-bundle`, `bootstrap-certificate`, and the two jobs that verify
/// the bootstrap proof (`preflight`, `upload`) may read the Actions API. The
/// tap token
/// reaches the tap publisher only; the npm first-publish token and the OIDC
/// permission reach the npm publisher only; the evidence bucket's read-only
/// credential reaches the two jobs that ask the evidence client for release
/// authorization; and no job holds any other secret, least of all the
/// bucket's writer credential.
#[test]
fn distribution_scopes_each_credential_to_the_one_job_that_needs_it() {
    let source = workflow(DISTRIBUTION);
    let preamble = source.split_once("\njobs:\n").expect("the workflow declares jobs").0;
    assert!(
        preamble.contains("\npermissions:\n  contents: read\n"),
        "{DISTRIBUTION}'s default permissions must be `contents: read`"
    );
    let read_only = [("contents".to_owned(), "read".to_owned())];
    let mut seen = Vec::new();
    for block in jobs(&source) {
        let id = job_id(&block);
        let expected: Vec<(String, String)> = match id.as_str() {
            "upload" => vec![
                ("contents".to_owned(), "write".to_owned()),
                ("actions".to_owned(), "read".to_owned()),
            ],
            "reuse-bundle" | "bootstrap-certificate" | "preflight" => vec![
                ("contents".to_owned(), "read".to_owned()),
                ("actions".to_owned(), "read".to_owned()),
            ],
            "npm-publish" | "pypi-publish" => vec![
                ("contents".to_owned(), "read".to_owned()),
                ("actions".to_owned(), "read".to_owned()),
                ("id-token".to_owned(), "write".to_owned()),
            ],
            _ => read_only.to_vec(),
        };
        assert_eq!(job_permissions(&block), expected, "`{id}` declares the wrong permissions");
        let executable = executable_lines(&block);
        let secrets: Vec<&str> = executable
            .lines()
            .filter(|line| line.contains("secrets."))
            .map(str::trim)
            .collect();
        let allowed: &[&str] = match id.as_str() {
            "homebrew-tap" => &["HOMEBREW_TAP_TOKEN: ${{ secrets.HOMEBREW_TAP_TOKEN }}"],
            "preflight" | "upload" | "pypi-publish" => &[
                "EVIDENCE_R2_READ_ENDPOINT: ${{ secrets.EVIDENCE_R2_READ_ENDPOINT }}",
                "EVIDENCE_R2_READ_BUCKET: ${{ secrets.EVIDENCE_R2_READ_BUCKET }}",
                "EVIDENCE_R2_READ_ACCESS_KEY_ID: ${{ secrets.EVIDENCE_R2_READ_ACCESS_KEY_ID }}",
                "EVIDENCE_R2_READ_SECRET_ACCESS_KEY: ${{ secrets.EVIDENCE_R2_READ_SECRET_ACCESS_KEY }}",
            ],
            "npm-publish" => &[
                "EVIDENCE_R2_READ_ENDPOINT: ${{ secrets.EVIDENCE_R2_READ_ENDPOINT }}",
                "EVIDENCE_R2_READ_BUCKET: ${{ secrets.EVIDENCE_R2_READ_BUCKET }}",
                "EVIDENCE_R2_READ_ACCESS_KEY_ID: ${{ secrets.EVIDENCE_R2_READ_ACCESS_KEY_ID }}",
                "EVIDENCE_R2_READ_SECRET_ACCESS_KEY: ${{ secrets.EVIDENCE_R2_READ_SECRET_ACCESS_KEY }}",
                "NPM_FIRST_PUBLISH_TOKEN: ${{ secrets.NPM_FIRST_PUBLISH_TOKEN }}",
            ],
            _ => &[],
        };
        let mut distinct = secrets.clone();
        distinct.sort_unstable();
        distinct.dedup();
        let mut expected_secrets = allowed.to_vec();
        expected_secrets.sort_unstable();
        assert_eq!(distinct, expected_secrets, "`{id}` may hold only its own secrets");
        for step in steps(&block) {
            if step.contains("uses: actions/checkout@") {
                assert!(
                    step.contains("\n          persist-credentials: false\n"),
                    "`{id}`: every checkout must drop its credentials:\n{step}"
                );
            }
        }
        seen.push(id);
    }
    for id in [
        "bootstrap-certificate",
        "preflight",
        "prepare",
        "build",
        "package",
        "reuse-bundle",
        "smoke",
        "upload",
        "install",
        "binstall",
        "homebrew-tap",
        "brew-install",
        "npm-fixture-install",
        "npm-publish",
        "npm-install",
        "pypi-fixture-install",
        "pypi-publish",
        "pypi-install",
        "rollout-candidate",
    ] {
        assert!(seen.iter().any(|job| job == id), "{DISTRIBUTION} must define `{id}`: {seen:?}");
    }
}

/// Verification mode builds and keeps artifacts but can never reach a write:
/// each publishing job requires a production event AND the selection's
/// `publishable`, the publish command has no fixture forge, and the jobs
/// after upload start only from a successful upload.
#[test]
fn distribution_verification_runs_cannot_reach_publication() {
    let production = "(github.event_name == 'release' || (github.event_name == 'workflow_dispatch' && inputs.mode == 'recover'))";
    for id in ["upload", "homebrew-tap", "brew-install", "npm-publish", "pypi-publish", "rollout-candidate"] {
        let condition = job_condition(&named_job(DISTRIBUTION, id));
        assert!(
            condition.contains("needs.preflight.outputs.publishable == 'true'") && condition.contains(production),
            "`{id}` must require a publishable selection from a production event: {condition}"
        );
    }
    for id in ["install", "binstall"] {
        let condition = job_condition(&named_job(DISTRIBUTION, id));
        assert!(
            condition.contains("needs.upload.result == 'success'"),
            "`{id}` runs only after a successful upload: {condition}"
        );
    }
    let tap = named_job(DISTRIBUTION, "homebrew-tap");
    assert!(
        tap.contains("\n    needs: [preflight, upload, install]\n")
            && job_condition(&tap).contains("needs.install.result == 'success'")
            && job_condition(&tap).contains("needs.preflight.outputs.formula_update == 'true'"),
        "the formula is published only after every target installs from the Release"
    );

    let select = steps(&named_job(DISTRIBUTION, "preflight"));
    let select = step_with_id(&select, "select").expect("preflight has a `select` step");
    assert!(
        select.contains(r#"if [ "${GITHUB_EVENT_NAME}" = workflow_dispatch ] && [ "${MODE}" = verify ]; then"#)
            && select.contains("args=(verify-select ")
            && select.contains("args=(preflight "),
        "only a verify-mode dispatch selects with fixture approval:\n{select}"
    );

    let source = executable_lines(&workflow(DISTRIBUTION));
    assert!(!source.contains("--forge-fixture"), "no job may substitute a fixture forge");
    // Preflight's rollout gate reads the default branch's ledger.
    assert!(!source.contains("--rollout "), "no job may substitute a rollout ledger");
    let upload = steps(&named_job(DISTRIBUTION, "upload"));
    let publish = upload
        .iter()
        .find(|step| step.contains("scripts/ci/distribution.py \"${args[@]}\""))
        .expect("upload runs distribution.py publish");
    assert!(
        publish.contains("args=(publish --selection ") && publish.contains("check-bundle"),
        "upload rechecks the bundle and publishes through `distribution.py publish`:\n{publish}"
    );
}

/// `brew: pass` in a rollout candidate is earned by installing, never by
/// publishing: a separate, secret-free `brew-install` job runs `brew install`
/// from the public tap on every build target once the tap job reports that the
/// formula names this version, and the candidate receives that job's result
/// and the tap's `formula_current` output. A runner without Homebrew gets the
/// pinned Homebrew/brew release, checked against its commit.
#[test]
fn distribution_records_brew_pass_only_after_homebrew_installs_on_every_target() {
    let source = read(".github/workflows/distribute-binaries.yml");
    let job = |id: &str| {
        jobs(&source)
            .into_iter()
            .find(|block| job_id(block) == id)
            .unwrap_or_else(|| panic!("distribute-binaries.yml must define `{id}`"))
    };

    let tap = job("homebrew-tap");
    assert!(
        tap.contains("\n    outputs:\n")
            && tap.contains("\n      formula_current: ${{ steps.current.outputs.formula_current }}\n"),
        "`homebrew-tap` must expose `formula_current` from its tap report:\n{tap}"
    );
    let tap_steps = steps(&tap);
    let current = step_with_id(&tap_steps, "current").expect("homebrew-tap has a `current` step");
    assert!(
        current.contains("scripts/distribution/tap.py formula-current ")
            && current.contains("--tap-report \"${RUNNER_TEMP}/tap-report.json\""),
        "`formula_current` comes from the strict reader of the publish report:\n{current}"
    );

    let install = job("brew-install");
    assert!(install.contains("\n    needs: [preflight, homebrew-tap]\n"), "`brew-install` follows the tap job:\n{install}");
    let condition = job_condition(&install);
    for required in [
        "always()",
        "needs.homebrew-tap.result == 'success'",
        "needs.homebrew-tap.outputs.formula_current == 'true'",
        "needs.preflight.outputs.formula_update == 'true'",
    ] {
        assert!(condition.contains(required), "`brew-install` must require `{required}`: {condition}");
    }
    assert!(
        install.contains("\n    runs-on: ${{ matrix.runner }}\n")
            && install.contains("\n      fail-fast: false\n")
            && install.contains("\n        include: ${{ fromJSON(needs.preflight.outputs.build_matrix) }}\n")
            && install.contains("\n    timeout-minutes: "),
        "`brew-install` runs on every build target, unaborted by a sibling, with a bounded timeout:\n{install}"
    );
    let executable = executable_lines(&install);
    for credential in ["secrets.", "github.token", "GITHUB_TOKEN", "HOMEBREW_TAP_TOKEN", "HOMEBREW_GITHUB_API_TOKEN"] {
        assert!(!executable.contains(credential), "`brew-install` installs anonymously; it must not name `{credential}`");
    }
    assert!(
        executable.contains("scripts/distribution/tap.py install-check ")
            && executable.contains("--target \"${TARGET}\"")
            && executable.contains("name: distribution-brew-install-${{ matrix.target }}"),
        "`brew-install` runs the install check for its own target and keeps the evidence:\n{install}"
    );
    let tag = executable
        .lines()
        .find_map(|line| line.trim().strip_prefix("HOMEBREW_BREW_TAG: "))
        .expect("the Homebrew/brew release is pinned");
    let commit = executable
        .lines()
        .find_map(|line| line.trim().strip_prefix("HOMEBREW_BREW_COMMIT: "))
        .expect("the Homebrew/brew release's commit is pinned");
    assert!(
        !tag.is_empty() && tag.chars().all(|c| c.is_ascii_digit() || c == '.'),
        "HOMEBREW_BREW_TAG must be a release version, found `{tag}`"
    );
    assert!(
        commit.len() == 40 && commit.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()),
        "HOMEBREW_BREW_COMMIT must be a full commit SHA, found `{commit}`"
    );
    assert!(
        executable.contains("--branch \"${HOMEBREW_BREW_TAG}\"")
            && executable.contains(r#"[ "${head}" != "${HOMEBREW_BREW_COMMIT}" ]"#)
            && !executable.contains("install.sh")
            && !executable.contains("| bash"),
        "Homebrew is installed only from the pinned tag, checked against its commit:\n{install}"
    );

    let candidate = job("rollout-candidate");
    assert!(
        candidate.contains(
            "\n    needs: [preflight, upload, install, binstall, homebrew-tap, brew-install, npm-publish, npm-install, pypi-publish,\n            pypi-install]\n"
        ),
        "`rollout-candidate` must wait for `brew-install`:\n{candidate}"
    );
    for wiring in [
        "BREW_INSTALL_RESULT: ${{ needs.brew-install.result }}",
        "FORMULA_CURRENT: ${{ needs.homebrew-tap.outputs.formula_current }}",
        r#"--brew-install "${BREW_INSTALL_RESULT}" --formula-current "${FORMULA_CURRENT}""#,
    ] {
        assert!(candidate.contains(wiring), "`rollout-candidate` must pass `{wiring}`:\n{candidate}");
    }
}

/// Assets are added to the Release release-plz already published; nothing in
/// the workflow creates, edits, or deletes a Release, replaces an asset,
/// writes a tag, or points at a mutable `latest` URL.
#[test]
fn distribution_never_edits_releases_tags_or_existing_assets() {
    let source = executable_lines(&workflow(DISTRIBUTION));
    for forbidden in [
        "gh release create",
        "gh release edit",
        "gh release delete",
        "gh release upload",
        "--clobber",
        "git push",
        "git tag",
        "make_latest",
        "releases/latest",
        "create-release",
        "--method PATCH",
        "--method DELETE",
        "-X DELETE",
        "-X PATCH",
    ] {
        assert!(!source.contains(forbidden), "{DISTRIBUTION} must not use `{forbidden}`");
    }
    let triggers = workflow(DISTRIBUTION).split_once("\non:\n").expect("triggers").1.split_once("\nenv:\n").expect("env").0.to_owned();
    assert!(
        triggers.contains("  release:\n    types:\n      - published\n") && triggers.contains("  workflow_dispatch:\n"),
        "distribution starts from a published Release or a manual run:\n{triggers}"
    );
    for event in ["pull_request", "push:", "workflow_run", "schedule"] {
        assert!(!triggers.contains(event), "distribution must not run on `{event}`");
    }
}

/// A package's uploads queue behind each other and every package's formula
/// updates share one tap-wide queue; neither ever cancels a run in progress,
/// and neither is keyed on a value that changes every run.
#[test]
fn distribution_serializes_publication_without_canceling() {
    for (id, group) in [
        ("upload", "distribute-binaries-${{ needs.preflight.outputs.package }}"),
        ("homebrew-tap", "homebrew-tap"),
        ("npm-publish", "npm-publish-${{ needs.preflight.outputs.npm }}"),
        ("pypi-publish", "pypi-publish-${{ needs.preflight.outputs.uv }}"),
    ] {
        assert!(
            named_job(DISTRIBUTION, id).contains(&format!(
                "\n    concurrency:\n      group: {group}\n      cancel-in-progress: false\n"
            )),
            "`{id}` must queue on `{group}` without canceling"
        );
    }
    let source = executable_lines(&workflow(DISTRIBUTION));
    assert!(!source.contains("cancel-in-progress: true"), "no distribution run may cancel another");
    for line in source.lines().filter(|line| line.trim_start().starts_with("group:")) {
        assert!(!line.contains("run_id") && !line.contains("run_number"), "a concurrency group keyed per run serializes nothing: {line}");
    }
}

/// Event values reach shell code only through `env:`, and every job that
/// builds checks out the selected commit and proves it before using it.
#[test]
fn distribution_builds_only_the_selected_commit_and_interpolates_nothing() {
    for block in jobs(&workflow(DISTRIBUTION)) {
        let id = job_id(&block);
        for step in steps(&block) {
            if let Some(run) = step_run(&step) {
                assert!(!run.contains("${{"), "`{id}`: no expression may be interpolated into a run script:\n{step}");
            }
        }
    }
    for id in ["prepare", "build", "package"] {
        let block = named_job(DISTRIBUTION, id);
        assert!(
            block.contains("\n      COMMIT: ${{ needs.preflight.outputs.commit }}\n"),
            "`{id}` binds the selected commit"
        );
        let job_steps = steps(&block);
        let checkout = job_steps
            .iter()
            .position(|step| step.contains("\n          ref: ${{ needs.preflight.outputs.commit }}\n"))
            .unwrap_or_else(|| panic!("`{id}` checks out the selected commit"));
        let proof = &job_steps[checkout + 1];
        assert!(
            proof.contains(r#"head="$(git -C source rev-parse HEAD)""#) && proof.contains(r#"[ "${head}" != "${COMMIT}" ]"#) && proof.contains("exit 1"),
            "`{id}`: the step after the checkout must fail unless HEAD is the selected commit:\n{proof}"
        );
    }
}

/// Manual recovery with a bundle run id rebuilds nothing: the original run's
/// bundle is checked against this run's preflight and that run's Package job
/// before it becomes this run's bundle. Without one, upload is told it is a
/// fresh rebuild, which a partially published Release refuses.
#[test]
fn distribution_recovery_reuses_only_a_verified_original_bundle() {
    for id in ["prepare", "build", "package"] {
        assert!(
            job_condition(&named_job(DISTRIBUTION, id)).contains("needs.preflight.outputs.bundle_run_id == ''"),
            "`{id}` must not run when a bundle is reused"
        );
    }
    let reuse = named_job(DISTRIBUTION, "reuse-bundle");
    assert!(
        job_condition(&reuse).contains("needs.preflight.outputs.bundle_run_id != ''")
            && reuse.contains("\n          run-id: ${{ needs.preflight.outputs.bundle_run_id }}\n")
            && reuse.contains("--run \"${docs}/run.json\"")
            && reuse.contains("--jobs \"${docs}/jobs.json\""),
        "`reuse-bundle` downloads the named run's bundle and checks it against that run:\n{reuse}"
    );
    let package = named_job(DISTRIBUTION, "package");
    let keep = steps(&package);
    let bundle_check = keep.iter().position(|step| step.contains("check-bundle")).expect("package checks its bundle");
    let keep_bundle = keep.iter().position(|step| step.contains("name: distribution-bundle\n")).expect("package keeps its bundle");
    assert!(bundle_check < keep_bundle, "the bundle is verified before it is kept");
    let upload = named_job(DISTRIBUTION, "upload");
    assert!(
        upload.contains("FRESH_REBUILD: ${{ github.event_name == 'workflow_dispatch' && needs.preflight.outputs.bundle_run_id == '' }}")
            && upload.contains(r#"[ "${FRESH_REBUILD}" != true ] || args+=(--fresh-rebuild)"#),
        "a recovery run without a bundle is a fresh rebuild:\n{upload}"
    );
    // A reused bundle names its original run, so the upload's recheck needs
    // that run's records, which `reuse-bundle` keeps for it.
    assert!(
        reuse.contains("\n          name: distribution-bundle-run\n")
            && upload.contains("\n          name: distribution-bundle-run\n")
            && upload.contains(r#"[ "${REUSED_BUNDLE}" != true ] || check+=(--run "${RUNNER_TEMP}/bundle-run/run.json" --jobs "${RUNNER_TEMP}/bundle-run/jobs.json")"#),
        "`upload` rechecks a reused bundle against its original run's records:\n{upload}"
    );
    // Each registry publisher checks a reused bundle against its original
    // run in every step that reads the bundle; a newly enabled channel or
    // destination never borrows old bytes (the bundle check's identity rule).
    for (id, steps_reading) in [("npm-publish", 3), ("pypi-publish", 2)] {
        let job = named_job(DISTRIBUTION, id);
        assert!(
            job.contains("\n          name: distribution-bundle-run\n")
                && job.contains("REUSED_BUNDLE: ${{ needs.preflight.outputs.bundle_run_id != '' }}"),
            "`{id}` downloads the original run's records for a reused bundle:\n{job}"
        );
        assert_eq!(
            job.matches(r#"[ "${REUSED_BUNDLE}" != true ] || args+=(--bundle-run "${RUNNER_TEMP}/bundle-run/run.json" --bundle-jobs "${RUNNER_TEMP}/bundle-run/jobs.json")"#)
                .count(),
            steps_reading,
            "every `{id}` step that reads the bundle checks it against its original run:\n{job}"
        );
    }
}

/// The npm and PyPI payloads are built on the production path and kept in
/// the bundle, and only `npm-publish` and `pypi-publish` can write one to a
/// registry.
/// Each target's build receives the selection (so a `uv` selection wraps its
/// inspected archive); `package` drops dist's raw npm line from `sha256.sum`
/// before the checksums are verified, hardens the wrapper only after, and
/// bundles the registry payloads before the bundle is checked and kept. The
/// verify inputs reach the selector only through the environment, and the
/// wheel tools install from hash-pinned requirements.
#[test]
fn distribution_registry_payloads_reach_the_bundle_before_any_registry_writer() {
    let source = workflow(DISTRIBUTION);
    for input in ["npm", "uv"] {
        let declaration = format!("\n      {input}:\n        description: \"verify: ");
        let declared = source.split_once(&declaration).map(|(_, rest)| rest).unwrap_or_default();
        assert!(
            declared.contains("\n        type: string\n        default: \"\"\n"),
            "`{input}` is a string verify input that is off when empty"
        );
    }
    let select = steps(&named_job(DISTRIBUTION, "preflight"));
    let select = step_with_id(&select, "select").expect("preflight has a `select` step");
    assert!(
        select.contains("          NPM: ${{ inputs.npm }}\n")
            && select.contains("          UV: ${{ inputs.uv }}\n")
            && select.contains(r#"[ -z "${NPM}" ] || args+=(--npm "${NPM}")"#)
            && select.contains(r#"[ -z "${UV}" ] || args+=(--uv "${UV}")"#),
        "the verify names reach verify-select through env and argv only:\n{select}"
    );

    let build = named_job(DISTRIBUTION, "build");
    assert_eq!(
        build.matches(r#""${RUNNER_TEMP}/inputs/selection.json""#).count(),
        2,
        "both build branches hand the selection to build.sh:\n{build}"
    );

    let package = steps(&named_job(DISTRIBUTION, "package"));
    let generate = package
        .iter()
        .find(|step| step.contains("name: Generate the installer, formula, and checksums"))
        .expect("package generates the global artifacts");
    let position = |needle: &str| generate.find(needle).unwrap_or_else(|| panic!("package runs `{needle}`:\n{generate}"));
    let detach = position("scripts/ci/distribution.py detach-npm-sum ");
    let sums = position("scripts/distribution/installers.py check-sums ");
    let harden = position("scripts/distribution/npm_package.py harden ");
    assert!(detach < sums && sums < harden, "detach, then check-sums, then harden:\n{generate}");
    assert!(
        generate.contains(r#"cp "${dir}"/wheel/*.whl "${RUNNER_TEMP}/registries/uv/""#)
            && generate.contains(r#"cp "${dir}/wheel/audits/${target}.json" "${RUNNER_TEMP}/registries/audits/""#),
        "package collects every target's wheel and audit:\n{generate}"
    );
    let record = package
        .iter()
        .find(|step| step.contains("name: Record provenance and keep the verified bundle"))
        .expect("package records the bundle");
    let bundled = record.find("\"${registries[@]}\"").expect("the bundle receives the registry payloads");
    let checked = record.find("check-bundle").expect("package checks its bundle");
    assert!(
        record.contains(r#"registries=(--registries-dir "${RUNNER_TEMP}/registries")"#) && bundled < checked,
        "the registry payloads are bundled before the bundle is checked:\n{record}"
    );

    let executable = executable_lines(&source);
    for writer in ["npm publish", "twine upload", "uv publish", "NODE_AUTH_TOKEN", "NPM_TOKEN", "PYPI_API_TOKEN", "password:"] {
        assert!(!executable.contains(writer), "{DISTRIBUTION} has no such registry writer; found `{writer}`");
    }
    for block in jobs(&source) {
        let id = job_id(&block);
        let executable = executable_lines(&block);
        let writer = id == "npm-publish" || id == "pypi-publish";
        for credential in ["id-token", "registry_publish.py", "environment:"] {
            assert!(writer || !executable.contains(credential), "only the registry publishers may name `{credential}`; `{id}` does");
        }
        for (credential, owner) in [("NPM_FIRST_PUBLISH_TOKEN", "npm-publish"), ("gh-action-pypi-publish", "pypi-publish")] {
            assert!(id == owner || !executable.contains(credential), "only `{owner}` may name `{credential}`; `{id}` does");
        }
    }

    let build_sh = read("scripts/distribution/build.sh");
    assert!(
        build_sh.contains("--require-hashes --only-binary :all: --no-deps -r \"$requirements\""),
        "build.sh installs the wheel tools from hashes only"
    );
    for requirements in ["scripts/distribution/requirements-wheel.txt", "scripts/distribution/requirements-wheel-linux.txt"] {
        let text = read(requirements);
        let pins: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
        assert!(!pins.is_empty(), "{requirements} pins the wheel tools");
        for pin in pins {
            let (requirement, digest) = pin.split_once(" --hash=sha256:").unwrap_or_else(|| panic!("`{pin}` needs a SHA-256"));
            assert!(requirement.split_once("==").is_some_and(|(name, version)| !name.is_empty() && !version.is_empty()), "`{pin}` is an exact pin");
            assert!(digest.len() == 64 && digest.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "`{pin}` names a SHA-256");
        }
    }
    assert!(read("scripts/distribution/requirements-wheel-linux.txt").contains("auditwheel==6.8.2 "), "auditwheel is pinned at 6.8.2");
}

/// npm is published once, by one job, from the verified bundle: `npm-publish`
/// starts only after the Release upload and every target's install passed,
/// runs in the `npm` environment, queues per destination, installs its tools
/// before the publisher's first authorization, and keeps its receipt even
/// when it fails. Only the first-publish step, gated on the read-only plan's
/// route, sees `NPM_FIRST_PUBLISH_TOKEN`; the trusted step never does.
/// `npm-install` proves the public registry on every target without any
/// credential and only after a successful publisher; a verify run's
/// `npm-fixture-install` installs the bundle's package instead and cannot
/// reach the publisher. The candidate receives both jobs' results and their
/// receipts.
#[test]
fn distribution_npm_publishes_once_from_the_bundle_and_installs_on_every_target() {
    let publish = named_job(DISTRIBUTION, "npm-publish");
    assert!(publish.contains("\n    needs: [preflight, upload, install]\n"), "`npm-publish` follows upload and install:\n{publish}");
    let condition = job_condition(&publish);
    for required in [
        "always()",
        "needs.upload.result == 'success'",
        "needs.install.result == 'success'",
        "needs.preflight.outputs.npm != ''",
    ] {
        assert!(condition.contains(required), "`npm-publish` must require `{required}`: {condition}");
    }
    assert!(
        publish.contains("\n    environment: npm\n") && publish.contains("\n    runs-on: ubuntu-latest\n"),
        "`npm-publish` runs on a hosted Linux runner in the `npm` environment:\n{publish}"
    );
    let publish_steps = steps(&publish);
    let position = |needle: &str| {
        publish_steps
            .iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("`npm-publish` has a step containing `{needle}`"))
    };
    let tools = position("uses: ./.github/actions/setup-dist");
    let plan = position("name: Plan the npm publication");
    let first = position("name: First publish to npm");
    let trusted = position("name: Publish to npm with trusted publishing");
    let keep = position("name: distribution-npm-publication");
    assert!(publish_steps[tools].contains("\n          npm: \"true\"\n"), "the publisher installs the pinned npm");
    assert!(tools < plan && plan < first && first < trusted && trusted < keep, "tools, plan, publish, then keep the receipt");
    assert!(
        publish_steps[plan].contains("args=(npm-plan ") && !publish_steps[plan].contains("secrets."),
        "the plan is read-only and sees no secret:\n{}",
        publish_steps[plan]
    );
    let first_step = &publish_steps[first];
    assert!(
        step_condition(first_step).contains("steps.plan.outputs.route == 'first-publish'")
            && first_step.contains("NPM_FIRST_PUBLISH_TOKEN: ${{ secrets.NPM_FIRST_PUBLISH_TOKEN }}")
            && first_step.contains("args=(npm --route first-publish "),
        "only the first-publish route sees the first-publish token:\n{first_step}"
    );
    let trusted_step = &publish_steps[trusted];
    assert!(
        step_condition(trusted_step).contains("steps.plan.outputs.route == 'trusted'")
            && trusted_step.contains("args=(npm --route trusted ")
            && !trusted_step.contains("NPM_FIRST_PUBLISH_TOKEN"),
        "trusted publishing never sees a token:\n{trusted_step}"
    );
    assert_eq!(
        executable_lines(&publish).lines().filter(|line| line.contains("NPM_FIRST_PUBLISH_TOKEN")).count(),
        1,
        "the token is bound in exactly one step"
    );
    for step in [first_step, trusted_step] {
        assert!(
            step.contains("--current-root current") && step.contains("--receipt \"${RUNNER_TEMP}/npm-publication.json\""),
            "the publisher rechecks main and writes its receipt:\n{step}"
        );
    }
    assert!(step_condition(&publish_steps[keep]).contains("always()"), "the receipt is kept when the attempt fails");

    let install = named_job(DISTRIBUTION, "npm-install");
    assert!(install.contains("\n    needs: [preflight, npm-publish]\n"), "`npm-install` follows the publisher:\n{install}");
    assert!(
        job_condition(&install).contains("needs.npm-publish.result == 'success'")
            && install.contains("\n    runs-on: ${{ matrix.runner }}\n")
            && install.contains("\n      fail-fast: false\n")
            && install.contains("\n        include: ${{ fromJSON(needs.preflight.outputs.build_matrix) }}\n"),
        "`npm-install` runs on every build target after a successful publisher:\n{install}"
    );
    let executable = executable_lines(&install);
    assert!(
        executable.contains(r#".status == "complete""#)
            && executable.contains("scripts/distribution/verify_registry_install.py npm ")
            && executable.contains("--mode public")
            && executable.contains("name: distribution-npm-install-${{ matrix.target }}"),
        "`npm-install` requires a complete receipt, installs from the public registry, and keeps its receipt:\n{install}"
    );

    let fixture = named_job(DISTRIBUTION, "npm-fixture-install");
    let condition = job_condition(&fixture);
    assert!(
        condition.contains("needs.preflight.outputs.publishable == 'false'")
            && condition.contains("inputs.mode == 'verify'")
            && executable_lines(&fixture).contains("--mode fixture"),
        "the npm dry run belongs to verify mode only:\n{fixture}"
    );
    for id in ["npm-install", "npm-fixture-install"] {
        let executable = executable_lines(&named_job(DISTRIBUTION, id));
        for credential in ["secrets.", "github.token", "GITHUB_TOKEN", "id-token"] {
            assert!(!executable.contains(credential), "`{id}` installs anonymously; it must not name `{credential}`");
        }
        assert!(!executable.contains("--mode public") || id == "npm-install", "`{id}` never installs from the live registry");
    }

    let candidate = named_job(DISTRIBUTION, "rollout-candidate");
    for wiring in [
        "NPM_PUBLISH_RESULT: ${{ needs.npm-publish.result }}",
        "NPM_INSTALL_RESULT: ${{ needs.npm-install.result }}",
        r#"--npm-publish "${NPM_PUBLISH_RESULT}" --npm-install "${NPM_INSTALL_RESULT}""#,
        r#"--receipts "${RUNNER_TEMP}/receipts""#,
        "pattern: distribution-npm-*",
    ] {
        assert!(candidate.contains(wiring), "`rollout-candidate` must pass `{wiring}`:\n{candidate}");
    }
    let tap = named_job(DISTRIBUTION, "homebrew-tap");
    assert!(
        tap.contains("--current-root current") && tap.contains("\n          path: current\n"),
        "the tap publisher rechecks main's policy immediately before its commit:\n{tap}"
    );
}

/// PyPI is published by one job, from the verified bundle, through trusted
/// publishing only: `pypi-publish` starts after the Release upload and every
/// target's install, runs in the `pypi` environment, queues per destination,
/// installs its tools before the plan's authorizations, and runs the pinned
/// upload action exactly once, only over the plan's staged wheels, with its
/// own verdict ignored. The reconciliation decides the job and the receipt is
/// kept even on failure. `pypi-install` proves the public index on every
/// target without any credential and only after a successful publisher; a
/// verify run's `pypi-fixture-install` installs the bundle's wheels instead.
/// The candidate receives both jobs' results and their receipts.
#[test]
fn distribution_pypi_publishes_missing_wheels_once_and_installs_on_every_target() {
    let publish = named_job(DISTRIBUTION, "pypi-publish");
    assert!(publish.contains("\n    needs: [preflight, upload, install]\n"), "`pypi-publish` follows upload and install:\n{publish}");
    let condition = job_condition(&publish);
    for required in [
        "always()",
        "needs.upload.result == 'success'",
        "needs.install.result == 'success'",
        "needs.preflight.outputs.uv != ''",
    ] {
        assert!(condition.contains(required), "`pypi-publish` must require `{required}`: {condition}");
    }
    assert!(
        publish.contains("\n    environment: pypi\n") && publish.contains("\n    runs-on: ubuntu-latest\n"),
        "`pypi-publish` runs on a hosted Linux runner in the `pypi` environment:\n{publish}"
    );
    let publish_steps = steps(&publish);
    let position = |needle: &str| {
        publish_steps
            .iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("`pypi-publish` has a step containing `{needle}`"))
    };
    let tools = position("uses: ./.github/actions/setup-dist");
    let plan = position("name: Plan and stage the PyPI upload");
    let upload = position("name: Upload the staged wheels to PyPI");
    let reconcile = position("name: Reconcile PyPI after the upload");
    let keep = position("name: distribution-pypi-publication");
    assert!(tools < plan && plan < upload && upload < reconcile && reconcile < keep, "tools, plan, upload, reconcile, then keep");
    assert!(
        publish_steps[plan].contains("args=(pypi-plan ")
            && publish_steps[plan].contains("--current-root current")
            && publish_steps[plan].contains(r#"--stage "${RUNNER_TEMP}/pypi-stage""#)
            && publish_steps[plan].contains(r#"--receipt "${RUNNER_TEMP}/pypi-publication.json""#)
            && publish_steps[plan].contains(r#"echo "upload=true" >> "$GITHUB_OUTPUT""#),
        "the plan authorizes against main, stages into the action's directory, and writes the receipt:\n{}",
        publish_steps[plan]
    );
    let action = &publish_steps[upload];
    assert_eq!(
        executable_lines(&workflow(DISTRIBUTION)).matches("uses: pypa/gh-action-pypi-publish@").count(),
        1,
        "the upload action runs in exactly one step"
    );
    assert!(
        action.contains("uses: pypa/gh-action-pypi-publish@7245906fb61fa33a13554f9d5fb856fe61758086 # v1.14.3\n")
            && step_condition(action).contains("steps.plan.outputs.upload == 'true'")
            && action.contains("\n        continue-on-error: true\n")
            && action.contains("packages-dir: ${{ runner.temp }}/pypi-stage\n")
            && action.contains("attestations: true\n")
            && action.contains("skip-existing: false\n")
            && !action.contains("password:")
            && !action.contains("repository-url:"),
        "the pinned action uploads only the staged wheels to the default index, attested, with trusted publishing:\n{action}"
    );
    let reconcile_step = &publish_steps[reconcile];
    assert!(
        step_condition(reconcile_step).contains("always()")
            && step_condition(reconcile_step).contains("steps.plan.outputs.upload == 'true'")
            && reconcile_step.contains("ACTION_OUTCOME: ${{ steps.upload.outcome }}")
            && reconcile_step.contains("args=(pypi-reconcile ")
            && !reconcile_step.contains("continue-on-error"),
        "every attempted upload is reconciled, and the reconciliation decides the job:\n{reconcile_step}"
    );
    assert!(step_condition(&publish_steps[keep]).contains("always()"), "the receipt is kept when the attempt fails");
    assert!(!executable_lines(&publish).contains("NPM_FIRST_PUBLISH_TOKEN"), "PyPI has no token path");

    let install = named_job(DISTRIBUTION, "pypi-install");
    assert!(install.contains("\n    needs: [preflight, pypi-publish]\n"), "`pypi-install` follows the publisher:\n{install}");
    assert!(
        job_condition(&install).contains("needs.pypi-publish.result == 'success'")
            && install.contains("\n    runs-on: ${{ matrix.runner }}\n")
            && install.contains("\n      fail-fast: false\n")
            && install.contains("\n        include: ${{ fromJSON(needs.preflight.outputs.build_matrix) }}\n"),
        "`pypi-install` runs on every build target after a successful publisher:\n{install}"
    );
    let executable = executable_lines(&install);
    assert!(
        executable.contains(r#".channel == "uv" and .status == "complete""#)
            && executable.contains("scripts/distribution/verify_registry_install.py uv ")
            && executable.contains("--mode public")
            && executable.contains("name: distribution-pypi-install-${{ matrix.target }}"),
        "`pypi-install` requires a complete receipt, installs from the public index, and keeps its receipt:\n{install}"
    );

    let fixture = named_job(DISTRIBUTION, "pypi-fixture-install");
    let condition = job_condition(&fixture);
    assert!(
        condition.contains("needs.preflight.outputs.publishable == 'false'")
            && condition.contains("inputs.mode == 'verify'")
            && executable_lines(&fixture).contains("--mode fixture"),
        "the PyPI dry run belongs to verify mode only:\n{fixture}"
    );
    for id in ["pypi-install", "pypi-fixture-install"] {
        let job = named_job(DISTRIBUTION, id);
        let executable = executable_lines(&job);
        for credential in ["secrets.", "github.token", "GITHUB_TOKEN", "id-token"] {
            assert!(!executable.contains(credential), "`{id}` installs anonymously; it must not name `{credential}`");
        }
        assert!(!executable.contains("--mode public") || id == "pypi-install", "`{id}` never installs from the live index");
        let tools = steps(&job).into_iter().find(|step| step.contains("uses: ./.github/actions/setup-dist")).expect("setup-dist");
        assert!(tools.contains("\n          uv: \"true\"\n"), "`{id}` installs with the pinned uv");
    }

    let candidate = named_job(DISTRIBUTION, "rollout-candidate");
    for wiring in [
        "PYPI_PUBLISH_RESULT: ${{ needs.pypi-publish.result }}",
        "PYPI_INSTALL_RESULT: ${{ needs.pypi-install.result }}",
        r#"--uv-publish "${PYPI_PUBLISH_RESULT}" --uv-install "${PYPI_INSTALL_RESULT}""#,
        "pattern: distribution-pypi-*",
    ] {
        assert!(candidate.contains(wiring), "`rollout-candidate` must pass `{wiring}`:\n{candidate}");
    }
}

/// The subcommands a distribution script dispatches: argparse's
/// `add_parser("<name>"` in Python, a `<name>) cmd_` case arm in shell.
/// Empty for a script that takes only positional arguments.
fn dispatched_subcommands(source: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if let Some(rest) = line.split_once("add_parser(\"").map(|(_, rest)| rest) {
            names.extend(rest.split('"').next().map(str::to_owned));
        } else if let Some((name, _)) = line.split_once(") cmd_") {
            names.push(name.trim().to_owned());
        }
    }
    names
}

/// Every script the distribution workflow runs exists, and every subcommand it
/// names is one that script dispatches. The workflow and the scripts live in
/// different files, so a renamed or dropped subcommand would otherwise surface
/// only on the first real release, after the Release is already published.
#[test]
fn distribution_workflow_calls_only_declared_script_entry_points() {
    let scripts = [
        ("scripts/ci/distribution.py", read("scripts/ci/distribution.py")),
        ("scripts/ci/evidence_client.py", read("scripts/ci/evidence_client.py")),
        ("scripts/distribution/build.sh", read("scripts/distribution/build.sh")),
        ("scripts/distribution/install_check.sh", read("scripts/distribution/install_check.sh")),
        ("scripts/distribution/installers.py", read("scripts/distribution/installers.py")),
        ("scripts/distribution/licenses.sh", read("scripts/distribution/licenses.sh")),
        ("scripts/distribution/npm_package.py", read("scripts/distribution/npm_package.py")),
        ("scripts/distribution/publish-tap.sh", read("scripts/distribution/publish-tap.sh")),
        ("scripts/distribution/registry_publish.py", read("scripts/distribution/registry_publish.py")),
        ("scripts/distribution/tap.py", read("scripts/distribution/tap.py")),
        ("scripts/distribution/verify_binstall.py", read("scripts/distribution/verify_binstall.py")),
        ("scripts/distribution/verify_registry_install.py", read("scripts/distribution/verify_registry_install.py")),
    ];
    let source = executable_lines(&workflow(DISTRIBUTION));

    // (script, the token after it) for every invocation in a run script.
    let mut calls: Vec<(String, String)> = Vec::new();
    for line in source.lines() {
        let mut rest = line;
        while let Some(start) = rest.find("scripts/") {
            let tail = &rest[start..];
            let end = tail
                .find(|c: char| !(c.is_ascii_alphanumeric() || "_-./".contains(c)))
                .unwrap_or(tail.len());
            let path = &tail[..end];
            if path.ends_with(".py") || path.ends_with(".sh") {
                // A subcommand ends at the first character no subcommand
                // name has, such as a command substitution's `)"`.
                let next: String = tail[end..]
                    .split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || "-_".contains(*c))
                    .collect();
                calls.push((path.to_owned(), next));
            }
            rest = &tail[end..];
        }
    }
    // The subcommands passed through a Bash array, and `install_check.sh`'s
    // mode variable, spelled where they are assigned.
    for (assignment, script) in [
        ("args=(verify-select ", "scripts/ci/distribution.py"),
        ("args=(preflight ", "scripts/ci/distribution.py"),
        ("args=(publish ", "scripts/ci/distribution.py"),
        ("args=(bootstrap-select ", "scripts/ci/distribution.py"),
        ("check=(check-bundle ", "scripts/ci/distribution.py"),
        ("args=(rollout-candidate ", "scripts/ci/distribution.py"),
        ("args=(npm-plan ", "scripts/distribution/registry_publish.py"),
        ("args=(npm ", "scripts/distribution/registry_publish.py"),
        ("args=(pypi-plan ", "scripts/distribution/registry_publish.py"),
        ("args=(pypi-reconcile ", "scripts/distribution/registry_publish.py"),
        ("mode=native", "scripts/distribution/install_check.sh"),
        ("mode=container", "scripts/distribution/install_check.sh"),
        ("mode=archive", "scripts/distribution/install_check.sh"),
    ] {
        assert!(source.contains(assignment), "{DISTRIBUTION} no longer assigns `{assignment}`; update this contract");
        let name = assignment
            .trim_start_matches("args=(")
            .trim_start_matches("check=(")
            .trim_start_matches("mode=")
            .trim();
        calls.push((script.to_owned(), name.to_owned()));
    }

    let mut called: Vec<&str> = calls.iter().map(|(path, _)| path.as_str()).collect();
    called.sort_unstable();
    called.dedup();
    let listed: Vec<&str> = scripts.iter().map(|(path, _)| *path).collect();
    assert_eq!(called, listed, "the scripts {DISTRIBUTION} runs must be exactly the ones this contract checks");

    for (path, next) in &calls {
        let (_, script) = scripts.iter().find(|(listed, _)| listed == path).expect("listed above");
        let declared = dispatched_subcommands(script);
        if declared.is_empty() || !next.starts_with(|c: char| c.is_ascii_lowercase()) {
            continue;
        }
        assert!(
            declared.iter().any(|name| name == next),
            "{DISTRIBUTION} runs `{path} {next}`, but {path} dispatches only {declared:?}"
        );
    }
}

/// Every tool the distribution jobs download is pinned to one version and
/// checked against a SHA-256 before it runs, and the Python requirements are
/// exact pins. An unpinned tool would let two runs of the same tag build or
/// verify with different code.
#[test]
fn distribution_tools_are_pinned_by_version_and_digest() {
    let is_digest = |value: &str| value.len() == 64 && value.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
    let targets = ["aarch64-apple-darwin", "x86_64-apple-darwin", "aarch64-unknown-linux-gnu", "x86_64-unknown-linux-gnu"];

    let requirements = read("scripts/ci/requirements-distribution.txt");
    let pins: Vec<&str> = requirements.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    assert!(!pins.is_empty(), "requirements-distribution.txt must pin the suites' libraries");
    for pin in pins {
        let (name, version) = pin.split_once("==").unwrap_or_else(|| panic!("`{pin}` must be an exact `==` pin"));
        assert!(!name.is_empty() && !version.is_empty() && !version.contains(['*', ',', ' ']), "`{pin}` must be an exact pin");
    }

    let images: serde_json::Value = serde_json::from_str(&read(".github/distribution/build-images.json")).expect("build-images.json parses");
    let dist = &images["dist"];
    let version = dist["version"].as_str().expect("dist.version");
    assert!(
        dist["release_url"].as_str().is_some_and(|url| url.ends_with(&format!("/download/v{version}"))),
        "dist's download URL must name its pinned version"
    );
    let digests = dist["sha256"].as_object().expect("dist.sha256");
    let mut pinned: Vec<&str> = digests.keys().map(String::as_str).collect();
    pinned.sort_unstable();
    // The Windows host's digest is optional: until it is recorded,
    // setup-dist refuses that host visibly instead of downloading.
    let mut expected = targets.to_vec();
    if pinned.contains(&"x86_64-pc-windows-msvc") {
        expected.push("x86_64-pc-windows-msvc");
    }
    expected.sort_unstable();
    assert_eq!(pinned, expected, "dist must be pinned for the four Unix build hosts and, at most, the Windows one");
    assert!(digests.values().all(|digest| digest.as_str().is_some_and(is_digest)), "every dist pin is a SHA-256");
    let linux = &images["linux"];
    for digest in [&linux["index_digest"], &linux["platform_digests"]["amd64"], &linux["platform_digests"]["arm64"]] {
        assert!(
            digest.as_str().and_then(|d| d.strip_prefix("sha256:")).is_some_and(is_digest),
            "the Ubuntu image must be pinned by digest: {digest}"
        );
    }

    let action = read(".github/actions/setup-dist/action.yml");
    assert!(action.contains("-r scripts/ci/requirements-distribution.txt"), "the venv installs exactly the pinned requirements");
    assert!(
        action.contains("if host not in dist[\"sha256\"]:")
            && action.contains("sys.exit(3)")
            && action.contains("::error title=distribution tools setup pending::"),
        "a build host without a recorded dist digest fails visibly as pending setup"
    );
    assert!(action.contains("CARGO_ABOUT_VERSION: 0.8.4\n") && action.contains("BINSTALL_VERSION: 1.26.2\n"), "cargo-about and cargo-binstall are pinned");
    let mut digests_in_action = 0;
    for line in action.lines().map(str::trim) {
        let value = line
            .strip_prefix("CARGO_ABOUT_SHA256: ")
            .or_else(|| line.strip_prefix("NPM_TARBALL_SHA256: "))
            .or_else(|| line.strip_prefix("sha="))
            .map(|value| value.trim_end_matches(" ;;"));
        if let Some(value) = value {
            assert!(is_digest(value), "`{line}` must be a SHA-256");
            digests_in_action += 1;
        }
    }
    assert_eq!(
        digests_in_action, 10,
        "cargo-about and the npm tarball once, cargo-binstall and Node.js once per build host"
    );
    assert_eq!(action.matches("| shasum -a 256 -c -").count(), 5, "each download is checked before it is unpacked");
    assert!(
        action.contains("NODE_VERSION: 24.14.0\n") && action.contains("NPM_VERSION: 11.21.0\n"),
        "the npm jobs run Node 24.14.0 with npm 11.21.0"
    );
    for unpinned in ["cargo install", "cargo binstall", "pip install --upgrade", "@latest", "releases/latest"] {
        assert!(!executable_lines(&action).contains(unpinned), "setup-dist must not use `{unpinned}`");
    }

    // uv installs from its hash-pinned requirements into the pinned
    // interpreter's environment, for the suites and for the install jobs.
    let uv = read("scripts/distribution/requirements-uv.txt");
    let uv: Vec<&str> = uv.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with('#')).collect();
    assert_eq!(uv.first().copied(), Some("uv==0.9.5 \\"), "uv is pinned at exactly 0.9.5");
    let hashes: Vec<&str> = uv.iter().skip(1).map(|line| line.trim_end_matches(" \\")).collect();
    assert!(
        hashes.len() >= 4 && hashes.iter().all(|line| line.strip_prefix("--hash=sha256:").is_some_and(is_digest)),
        "every uv wheel the hosts install is named by SHA-256: {hashes:?}"
    );
    let install = "--require-hashes --only-binary :all: -r scripts/distribution/requirements-uv.txt";
    assert!(action.contains(install) && action.contains(r#""uv 0.9.5" | "uv 0.9.5 "*) ;;"#), "setup-dist installs and checks the pinned uv");
    assert!(read("scripts/distribution/pinned-python.sh").contains(install), "the suites run the pinned uv");
}

/// `just distribution-test` is the one command that runs the distribution
/// Python suites, locally and as `repo-deps`'s `distribution` companion suite in
/// CI, in a temporary environment holding exactly the pinned requirements.
#[test]
fn distribution_suites_run_through_the_registered_companion_recipe() {
    let root_justfile = fs::read_to_string(repo_root().join("justfile"))
        .expect("read the root justfile")
        .replace("\r\n", "\n");
    assert!(root_justfile.contains("\nimport \"./just/distribution.just\"\n"), "the root justfile imports the distribution recipes");
    let recipes = read("just/distribution.just");
    let test_recipe = recipes.split_once("\ndistribution-test ").expect("distribution-test is defined").1;
    let test_recipe = test_recipe.split("\n\n").next().unwrap_or_default();
    assert!(
        test_recipe.contains("bash scripts/distribution/pinned-python.sh ")
            && test_recipe.contains("\"${PYTHON}\" scripts/distribution/run_suites.py \"$@\""),
        "distribution-test runs every suite through run_suites.py with the pinned interpreter:\n{test_recipe}"
    );
    let verify_recipe = recipes.split_once("\ndistribution-verify ").expect("distribution-verify is defined").1;
    assert!(
        verify_recipe.contains("bash scripts/distribution/pinned-python.sh bash scripts/distribution/verify.sh"),
        "distribution-verify runs with the pinned interpreter"
    );
    let pinned = read("scripts/distribution/pinned-python.sh");
    assert!(
        pinned.contains(" -m venv ")
            && pinned.contains("-r scripts/ci/requirements-distribution.txt")
            && pinned.contains("export PYTHON"),
        "pinned-python.sh provisions a temporary environment holding exactly the pinned requirements"
    );
    let check_recipe = recipes.split_once("\ndistribution-check:").expect("distribution-check is defined").1;
    assert!(
        check_recipe.contains("just distribution-test") && check_recipe.contains("-p test-toolkit --test ci_workflow_contracts -E 'test(/^distribution_/)'"),
        "distribution-check runs the suites and these contracts"
    );

    let registry = suite_registry();
    let entry = registry.get("distribution").expect("the suite registry registers `distribution`");
    for (field, value) in [
        ("owner", "repo-deps"),
        ("kind", "companion"),
        ("recipe", "just distribution-test"),
        ("counts", "json"),
    ] {
        assert_eq!(
            entry.get(field).and_then(serde_json::Value::as_str),
            Some(value),
            "the `distribution` registry entry must declare {field} = {value}:\n{entry}"
        );
    }
    assert!(read("scripts/Cargo.toml").contains("\n    \"distribution\",\n"), "repo-deps declares the `distribution` companion suite");
}

// ---------------------------------------------------------------------------
// The one-time evidence client bootstrap
// ---------------------------------------------------------------------------

const BOOTSTRAP: &str = "evidence-client-bootstrap.yml";
const BOOTSTRAP_TAG: &str = "evidence-client-cli-v0.1.0";

/// The bootstrap runs only by hand, on the default branch of the canonical
/// repository, and queues behind (never cancels) every other publication on
/// the shared group. Its job names are the ones `distribution.py`'s
/// `verify_bootstrap` requires to have succeeded.
#[test]
fn the_client_bootstrap_is_a_default_branch_dispatch_on_the_shared_publication_group() {
    let source = workflow(BOOTSTRAP);
    let (preamble, _) = source.split_once("\njobs:\n").expect("the bootstrap declares jobs");
    let triggers = preamble
        .split_once("\non:\n")
        .expect("the bootstrap declares its triggers")
        .1
        .split("\n\n")
        .next()
        .unwrap_or_default();
    let events: Vec<&str> = triggers
        .lines()
        .filter(|line| line.starts_with("  ") && !line.starts_with("   ") && line.ends_with(':'))
        .map(|line| line.trim().trim_end_matches(':'))
        .collect();
    assert_eq!(events, ["workflow_dispatch"], "{BOOTSTRAP} runs only by manual dispatch:\n{triggers}");
    for forbidden in ["pull_request", "pull_request_target", "push:", "schedule:", "workflow_call", "workflow_run"] {
        assert!(!executable_lines(preamble).contains(forbidden), "{BOOTSTRAP} must not trigger on `{forbidden}`");
    }
    assert!(
        preamble.contains("\nconcurrency:\n  group: r2-release-publication\n  cancel-in-progress: false\n"),
        "{BOOTSTRAP} queues on `r2-release-publication` without canceling"
    );
    assert!(
        preamble.contains("\npermissions:\n  contents: read\n"),
        "{BOOTSTRAP}'s default permissions must be `contents: read`"
    );

    let verify = named_job(BOOTSTRAP, "verify");
    let publish = named_job(BOOTSTRAP, "publish");
    assert_eq!(job_name(&verify).as_deref(), Some("Verify bootstrap evidence"));
    assert_eq!(job_name(&publish).as_deref(), Some("Publish bootstrap release"));
    let distribution = read("scripts/ci/distribution.py");
    assert!(
        distribution.contains(
            "BOOTSTRAP_REQUIRED_JOBS = (\"Verify bootstrap evidence\", \"Publish bootstrap release\")"
        ) && distribution.contains(&format!("BOOTSTRAP_WORKFLOW = \".github/workflows/{BOOTSTRAP}\"")),
        "distribution.py must require exactly these job names from {BOOTSTRAP}"
    );
    assert_eq!(jobs(&source).len(), 2, "{BOOTSTRAP} has exactly the two required jobs");
    assert!(
        job_condition(&verify).contains("github.ref == format('refs/heads/{0}', github.event.repository.default_branch)")
            && job_condition(&verify).contains("github.repository == 'yankeeinlondon/rusty-biscuit'"),
        "the bootstrap verifies only on the canonical default branch: {}",
        job_condition(&verify)
    );
    assert!(
        publish.contains("\n    needs: verify\n") && !publish.contains("\n    if:"),
        "publication depends on verification and cannot run without it"
    );
    assert_eq!(
        job_permissions(&verify),
        [("contents".to_owned(), "read".to_owned()), ("actions".to_owned(), "read".to_owned())],
        "verification only reads"
    );
    assert_eq!(
        job_permissions(&publish),
        [("contents".to_owned(), "read".to_owned())],
        "the publisher's own token only reads; it writes with the App token"
    );
    assert!(
        publish.contains("\n    environment: client-bootstrap\n"),
        "the release App token is minted only in the protected bootstrap environment"
    );
    let writes: Vec<&str> = source
        .lines()
        .map(str::trim)
        .filter(|line| !line.starts_with('#') && line.ends_with(": write"))
        .collect();
    assert_eq!(
        writes,
        ["permission-contents: write", "permission-pull-requests: write"],
        "only the one App token request may ask for write access"
    );
    for step in steps(&verify).iter().chain(steps(&publish).iter()) {
        if step.contains("uses: actions/checkout@") {
            assert!(step.contains("\n          persist-credentials: false\n"), "every checkout drops its credentials:\n{step}");
        }
    }
}

/// The bootstrap proves the client from Git notes with the Python verifier
/// against the frozen plan the canonical planner (`ci-planner`, built from this
/// revision by `scripts/ci/ci-planner.sh`) resolves, stores its certificate before
/// the job that writes the tag can start, and never runs the evidence client
/// it is bootstrapping.
#[test]
fn the_client_bootstrap_certifies_from_notes_before_any_tag_is_written() {
    let source = executable_lines(&workflow(BOOTSTRAP));
    for forbidden in ["evidence-client ", "evidence-client\"", "setup-evidence-client", "release authorize", "secrets.EVIDENCE_R2_ENDPOINT"] {
        assert!(!source.contains(forbidden), "{BOOTSTRAP} must not use `{forbidden}`");
    }

    let verify = steps(&named_job(BOOTSTRAP, "verify"));
    let position = |needle: &str| {
        verify
            .iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("`Verify bootstrap evidence` must run `{needle}`"))
    };
    let authority = position("evidence_client.py authority");
    assert!(
        verify[authority].contains("[ -e .github/ci/evidence-client-pin.json ]"),
        "the first release requires the pre-pin notes path"
    );
    let check = position("release_path.py bootstrap-check");
    let plan = position("bash scripts/ci/ci-planner.sh calc select");
    assert!(!source.contains("affected_scope.py"), "{BOOTSTRAP} runs no Python planner");
    let notes = position("local_evidence.py verify --cells");
    let certificate = position("distribution.py bootstrap-certificate");
    let stored = position("name: client-bootstrap-certificate\n");
    assert!(
        check < plan && plan < notes && notes < certificate && certificate < stored,
        "the candidate, frozen plan, note verification, certificate, and its upload run in that order"
    );
    assert!(
        verify[plan].contains("--release-packages-file ") && verify[plan].contains("--base 0000000000000000000000000000000000000000"),
        "the frozen plan is the canonical release-readiness plan:\n{}",
        verify[plan]
    );
    assert!(
        verify[notes].contains("refs/notes/ci-local/*") && verify[notes].contains("--plan \"${work}/plan.json\""),
        "the note verifier reads the fetched notes against the frozen plan:\n{}",
        verify[notes]
    );
    assert!(verify[stored].contains("uses: actions/upload-artifact@"), "the certificate is stored as an artifact");

    let publish = steps(&named_job(BOOTSTRAP, "publish"));
    let tag = publish
        .iter()
        .position(|step| step.contains("release_path.py bootstrap-publish"))
        .expect("`Publish bootstrap release` runs release_path.py bootstrap-publish");
    let token = publish
        .iter()
        .position(|step| step.contains("uses: actions/create-github-app-token@"))
        .expect("the publisher mints the release App token");
    assert!(token < tag, "the App token is minted immediately before the tag write");
    assert!(
        !executable_lines(&named_job(BOOTSTRAP, "verify")).contains("RELEASE_APP_PRIVATE_KEY")
            && !executable_lines(&named_job(BOOTSTRAP, "verify")).contains("git push"),
        "verification can write nothing"
    );
    assert!(
        read("scripts/ci/release_path.py").contains("BOOTSTRAP_TAG = f\"{BOOTSTRAP_PACKAGE}-v0.1.0\"")
            && read("scripts/ci/release_path.py").contains("BOOTSTRAP_PACKAGE = \"evidence-client-cli\""),
        "release_path.py bootstraps {BOOTSTRAP_TAG} alone"
    );
}

/// Distribution reads the bootstrap certificate for the bootstrap tag only,
/// from GitHub's record of the default-branch bootstrap run (never from a
/// Release body), and passes it to both proof checks. Every other tag skips
/// the job, and preflight runs either way.
#[test]
fn distribution_reads_the_bootstrap_certificate_for_the_bootstrap_tag_only() {
    let job = named_job(DISTRIBUTION, "bootstrap-certificate");
    let condition = job_condition(&job);
    assert_eq!(
        condition.trim(),
        format!(
            "(github.event_name == 'release' && github.event.release.tag_name == '{BOOTSTRAP_TAG}') || \
             (github.event_name == 'workflow_dispatch' && inputs.mode == 'recover' && inputs.tag == '{BOOTSTRAP_TAG}')"
        ),
        "`bootstrap-certificate` runs for {BOOTSTRAP_TAG} alone"
    );
    assert!(
        workflow(DISTRIBUTION).contains("  # RETIRED AT CUTOVER: this job and every use of its outputs exist only for\n"),
        "the bootstrap path says it is retired at cutover"
    );
    let body = executable_lines(&job);
    assert!(
        body.contains("actions/workflows/evidence-client-bootstrap.yml/runs?branch=main&event=workflow_dispatch&head_sha=")
            && body.contains("distribution.py bootstrap-run --runs "),
        "the bootstrap run is found through the Actions API:\n{body}"
    );
    assert!(
        !body.contains("releases/tags") && !body.contains(".body") && !body.contains("release.body"),
        "nothing is read from the Release body"
    );
    let download = steps(&job)
        .into_iter()
        .find(|step| step.contains("name: client-bootstrap-certificate\n") && step.contains("download-artifact@"))
        .expect("the certificate is downloaded from the bootstrap run");
    assert!(download.contains("run-id: ${{ steps.find.outputs.run_id }}"), "from the run the API named:\n{download}");

    let preflight = named_job(DISTRIBUTION, "preflight");
    assert!(
        preflight.contains("\n    needs: bootstrap-certificate\n")
            && job_condition(&preflight).contains("needs.bootstrap-certificate.result == 'skipped'"),
        "preflight runs whether or not the bootstrap job did"
    );
    for (id, flag) in [
        ("preflight", r#"args+=(--bootstrap-certificate "${RUNNER_TEMP}/certificate/certificate.json")"#),
        ("upload", r#"args+=(--bootstrap-certificate "${RUNNER_TEMP}/certificate/certificate.json")"#),
    ] {
        let block = named_job(DISTRIBUTION, id);
        assert!(block.contains(flag), "`{id}` passes the certificate to its proof check");
        let guard = steps(&block)
            .into_iter()
            .find(|step| step.contains("name: client-bootstrap-certificate\n"))
            .unwrap_or_else(|| panic!("`{id}` downloads the certificate"));
        let guarded = guard.contains("if: needs.bootstrap-certificate.result == 'success'\n")
            || guard.contains("if: needs.preflight.outputs.bootstrap == 'true'\n");
        assert!(guarded, "`{id}` reads the certificate only on the bootstrap path:\n{guard}");
    }
    assert!(
        preflight.contains(r#"BOOTSTRAP_CERTIFICATE: ${{ needs.bootstrap-certificate.result == 'success' }}"#),
        "preflight's bootstrap path follows the job's success, not an input"
    );

    // Bootstrap mode builds before the tag exists and, like verify mode, never
    // reaches an upload.
    let select = steps(&preflight);
    let select = step_with_id(&select, "select").expect("preflight has a `select` step");
    assert!(
        select.contains(r#"[ "${MODE}" = bootstrap ]"#)
            && select.contains(r#"if [ "${GITHUB_REF}" != refs/heads/main ]; then"#)
            && select.contains("args=(bootstrap-select --root .)"),
        "bootstrap mode selects on main only:\n{select}"
    );
    assert!(
        !job_condition(&named_job(DISTRIBUTION, "upload")).contains("bootstrap"),
        "no bootstrap-mode dispatch reaches `upload`"
    );
}

// ---------------------------------------------------------------------------
// Evidence ingestion, post-merge execution, and the writer credential
// ---------------------------------------------------------------------------

/// Every workflow file under `.github/workflows/`.
fn workflow_files() -> Vec<String> {
    let mut files: Vec<String> = fs::read_dir(repo_root().join(".github/workflows"))
        .expect("the workflows directory is readable")
        .map(|entry| entry.expect("a workflow entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml") || name.ends_with(".yaml"))
        .collect();
    files.sort();
    files
}

/// A line that hands the bucket's WRITER credential to a step; the
/// `EVIDENCE_R2_READ_*` credential only reads.
fn holds_the_writer_credential(text: &str) -> bool {
    text.lines()
        .any(|line| line.contains("secrets.EVIDENCE_R2_") && !line.contains("secrets.EVIDENCE_R2_READ_"))
}

/// The writer credential reaches exactly the protected jobs that write, each
/// through the `evidence-operator` environment (whose deployment branch policy
/// admits the default branch alone). No producer, no pull-request job, and no
/// reusable CI workflow can name it.
#[test]
fn the_evidence_writer_credential_is_held_only_by_protected_jobs() {
    let mut holders = Vec::new();
    for file in workflow_files() {
        for block in jobs(&workflow(&file)) {
            if holds_the_writer_credential(&executable_lines(&block)) {
                let id = job_id(&block);
                assert!(
                    block.contains("\n    environment: evidence-operator\n"),
                    "{file} `{id}` holds the writer credential outside the `evidence-operator` environment"
                );
                holders.push(format!("{file}:{id}"));
            }
        }
    }
    assert_eq!(
        holders,
        [
            "ci.yml:promote",
            "evidence-cutover.yml:operation",
            "evidence-ingest.yml:ingest",
            "evidence-ingest.yml:inbox",
            "evidence-ingest.yml:certify",
            "evidence-maintenance.yml:retention",
            "release-publication.yml:publish",
        ],
        "only promotion, cutover, ingestion, certification, retention, and the release job write evidence"
    );
    let promote = named_job("ci.yml", "promote");
    assert!(
        job_condition(&promote).contains("needs.validation.outputs.authority == 'r2'")
            && job_condition(&promote).contains("(needs.validation.outputs.mode == 'push' || needs.validation.outputs.mode == 'recheck')"),
        "promotion runs only on the R2 path and the post-merge queue's scoped modes"
    );
}

/// `workflow_run` executes the default branch's copy of the ingestion
/// workflow; every job also checks out the default branch, uses no action a
/// pull request could supply, and skips a fork's run.
#[test]
fn evidence_ingestion_runs_only_trusted_default_branch_code() {
    const FILE: &str = "evidence-ingest.yml";
    let source = workflow(FILE);
    let on = source
        .split_once("\non:\n")
        .and_then(|(_, rest)| rest.split_once("\npermissions:\n"))
        .expect("evidence-ingest.yml declares `on:` before `permissions:`")
        .0;
    let triggers: Vec<&str> = on
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .collect();
    assert_eq!(
        triggers,
        [
            "  workflow_run:",
            r#"    workflows: ["Continuous integration"]"#,
            "    types:",
            "      - completed",
            "  workflow_dispatch:",
            "    inputs:",
            "      expected-main:",
            "        description: Exact current main SHA to admit for recovery.",
            "        required: true",
            "        type: string",
            "      source_run_id:",
            "        description: Replay exactly this ci.yml run's ingestion (with source_attempt).",
            "        required: false",
            "        type: string",
            "      source_attempt:",
            "        description: The attempt of source_run_id to replay.",
            "        required: false",
            "        type: string",
        ]
    );
    assert!(
        source.contains("\nconcurrency:\n  group: evidence-ingest-${{ github.event.workflow_run.id || github.run_id }}\n  cancel-in-progress: false\n"),
        "one ingestion per run, and a re-run's attempt queues instead of cancelling"
    );
    let preamble = source.split_once("\njobs:\n").expect("jobs").0;
    assert!(preamble.contains("\npermissions:\n  contents: read\n"), "the default token only reads");

    let authority = named_job(FILE, "authority");
    let condition = job_condition(&authority);
    assert!(
        condition.contains("github.event.workflow_run.head_repository.full_name == github.repository")
            && condition.contains("github.event.workflow_run.repository.full_name == github.repository"),
        "a fork's run is never ingested: {condition}"
    );
    assert!(!holds_the_writer_credential(&authority), "reading the authority needs no writer credential");
    for id in ["ingest", "inbox", "certify", "release"] {
        let job = named_job(FILE, id);
        assert!(
            (job.contains("\n    needs: authority\n") || job.contains("\n    needs: [authority, "))
                && job_condition(&job).contains("needs.authority.outputs.authority == 'r2'"),
            "`{id}` runs only on the R2 path, after the fork check"
        );
    }

    let executable = executable_lines(&source);
    let uses: Vec<&str> = executable
        .lines()
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("uses: "))
        .map(str::trim)
        .collect();
    assert!(!uses.is_empty(), "{FILE} declares its actions");
    for used in &uses {
        assert!(
            [
                "actions/checkout@v5",
                "actions/upload-artifact@v6",
                "actions/download-artifact@v7",
                "./.github/actions/setup-evidence-client",
                "./.github/workflows/release-publication.yml",
            ]
            .contains(used),
            "{FILE} uses `{used}`; only pinned actions and default-branch definitions may run"
        );
    }
    for block in jobs(&source) {
        for step in steps(&block) {
            if step.contains("uses: actions/checkout@") {
                assert!(
                    step.contains("\n          ref: ${{ github.event.repository.default_branch }}\n")
                        && step.contains("\n          persist-credentials: false\n"),
                    "{FILE} `{}`: every checkout is the default branch without credentials:\n{step}",
                    job_id(&block)
                );
            }
        }
    }
    for forbidden in ["workflow_run.head_sha", "workflow_run.head_branch }}", "pull_request_target", "cargo install", "pip install"] {
        assert!(
            !executable_lines(&source).contains(forbidden),
            "{FILE} must not check out, run, or install from the candidate (found `{forbidden}`)"
        );
    }
}

/// Post-merge completion on the R2 path, in order: ingestion writes the run's
/// evidence, then the exact attempt is certified environment by environment,
/// then the one release job runs. Certification follows a same-repository
/// `main` run of `ci.yml` only, even after a failed or partial ingestion, and
/// reads no gate result; release follows a request the client validated as
/// scoped, whatever coverage it earned.
#[test]
fn post_merge_ingestion_certifies_before_it_releases() {
    const FILE: &str = "evidence-ingest.yml";
    let ingest = executable_lines(&named_job(FILE, "ingest"));
    assert!(
        ingest.contains(r#"evidence-client hosted ingest --repository "$GITHUB_REPOSITORY""#)
            && ingest.contains(r#"--run-id "$RUN_ID" --attempt "$RUN_ATTEMPT""#),
        "ingestion names the completed run and attempt"
    );
    assert!(
        ingest.contains("fetch-depth: 0") && ingest.contains(r#"git fetch --no-tags origin "+refs/heads/main:refs/remotes/origin/main""#),
        "a `main` run is imported only when the checkout's objects verify its head as main's history"
    );
    let certify = named_job(FILE, "certify");
    assert!(certify.contains("\n    needs: [authority, ingest]\n"), "certification waits for ingestion");
    let condition = job_condition(&certify);
    assert!(
        condition.trim_start().starts_with("!cancelled() &&") && !condition.contains("needs.ingest.result"),
        "certification runs after a failed or partial ingestion, so durable proof of another environment can advance:\n{condition}"
    );
    for required in [
        "needs.authority.outputs.authority == 'r2'",
        "github.event_name == 'workflow_run'",
        "github.event.workflow_run.path == '.github/workflows/ci.yml'",
        "github.event.workflow_run.head_branch == github.event.repository.default_branch",
        "(github.event.workflow_run.event == 'push' || github.event.workflow_run.event == 'workflow_dispatch')",
    ] {
        assert!(condition.contains(required), "certify must require `{required}`:\n{condition}");
    }
    assert!(
        !condition.contains("'schedule'"),
        "no scheduled run certifies coverage; archived schedule runs are still ingested"
    );
    let body = executable_lines(&certify);
    assert!(
        body.contains("RUN_ID: ${{ github.event.workflow_run.id }}")
            && body.contains("RUN_ATTEMPT: ${{ github.event.workflow_run.run_attempt }}")
            && body.contains(r#"evidence-client anchors certify --run-id "$RUN_ID" --attempt "$RUN_ATTEMPT""#)
            && body.contains("--repo . --out certifications"),
        "certification validates the exact attempt's admission and plan through the protected client"
    );
    for retired in ["--gate-result", "--source-run", "--plan ", "ci-gate"] {
        assert!(!body.contains(retired), "certification must not read `{retired}`; the gate is never coverage proof");
    }
    assert!(
        certify.contains("\n      scoped_request: ${{ steps.certify.outputs.scoped_request }}\n"),
        "the client's validated-scoped-request verdict is the certify job's output"
    );
    assert!(
        body.contains("1) echo \"::notice") && body.contains("*) exit \"$status\" ;;"),
        "an attempt that is not a scoped request is a notice; any other failure fails the job"
    );
    let release = named_job(FILE, "release");
    assert!(
        release.contains("\n    needs: [authority, ingest, inbox, certify]\n") && job_condition(&release).trim_start().starts_with("!cancelled() &&"),
        "the release job follows certification whatever it concluded"
    );
    let release_condition = job_condition(&release);
    assert!(
        release_condition.contains("github.event_name == 'workflow_run' && needs.certify.outputs.scoped_request == 'true'")
            && release_condition.contains("github.event_name == 'workflow_dispatch' && needs.ingest.result == 'success'"),
        "a CI run reaches release only as a validated scoped request; manual recovery after a successful ingestion:\n{release_condition}"
    );
    for retired in ["needs.certify.result", "workflow_run.event == 'schedule'", "workflow_run.conclusion"] {
        assert!(
            !release_condition.contains(retired),
            "release is independent of certification's coverage verdict and the run's conclusion (found `{retired}`)"
        );
    }
    let inbox = executable_lines(&named_job(FILE, "inbox"));
    assert!(inbox.contains("group: protected-inbox-acknowledgment"));
    assert!(inbox.contains(r#"recovery=(--expected-main "$EXPECTED_MAIN")"#));
    assert!(inbox.contains("evidence-client inbox ingest --acknowledge"));
    let mut token_uses = Vec::new();
    for file in workflow_files() {
        for block in jobs(&workflow(&file)) {
            if executable_lines(&block).contains("secrets.EVIDENCE_INBOX_ACK_TOKEN") {
                token_uses.push(format!("{file}:{}", job_id(&block)));
            }
        }
    }
    assert_eq!(token_uses, ["evidence-ingest.yml:inbox"]);
}

/// Run records and the source receipt: `ingest` stores a scoped `main`
/// request's run records (or a manual replay's exact attempt) only when the
/// pinned client advertises the run-record receipt, keeps the receipt even
/// when ingestion fails, and the `receipt` job publishes `source.json` with
/// read scopes only, after every protected job, whatever they concluded.
#[test]
fn evidence_ingestion_stores_run_records_and_publishes_a_source_receipt() {
    const FILE: &str = "evidence-ingest.yml";
    let ingest = named_job(FILE, "ingest");
    let step = steps(&ingest)
        .into_iter()
        .find(|step| step.contains("evidence-client hosted ingest"))
        .expect("the ingestion step");
    let body = executable_lines(&step);
    assert!(
        body.contains("jq -e '.introduced.ci_run_record_receipt == 1'")
            && body.contains("records=(--source-receipt-out run-record-receipt/receipt.json)")
            && body.contains("::notice title=run records not stored::"),
        "run records are gated on the pinned client's compatibility, with a named notice otherwise:\n{body}"
    );
    for required in [
        "github.event_name == 'workflow_run' &&",
        "github.event.workflow_run.path == '.github/workflows/ci.yml' &&",
        "github.event.workflow_run.head_branch == github.event.repository.default_branch &&",
        "(github.event.workflow_run.event == 'push' || github.event.workflow_run.event == 'workflow_dispatch') }}",
    ] {
        assert!(body.contains(required), "run records follow only a scoped main request; missing `{required}`");
    }
    assert!(
        body.contains(r#"--run-id "$RUN_ID" --attempt "$RUN_ATTEMPT" "${records[@]}" --repo ."#),
        "a completed run's exact attempt carries the run-record flag"
    );
    assert!(
        body.contains(r#"--run-id "$SOURCE_RUN_ID" --attempt "$SOURCE_ATTEMPT" --expected-main "$EXPECTED_MAIN""#)
            && body.contains(r#"[[ ! "$SOURCE_RUN_ID" =~ ^[1-9][0-9]{0,19}$ || ! "$SOURCE_ATTEMPT" =~ ^[1-9][0-9]{0,9}$ ]]"#),
        "a manual replay names one validated attempt and keeps the expected-main fence"
    );
    let recent = body.lines().find(|line| line.contains("--recent 20")).expect("recovery of recent runs");
    assert!(!recent.contains("records"), "`--recent` recovery never stores run records: {recent}");
    let run_block = |step: &str| step.split_once("        run: |\n").map(|(_, script)| script.to_owned()).unwrap_or_default();
    assert!(!run_block(&step).contains("${{"), "event data reaches the ingestion script only through env:");
    let keep = steps(&ingest)
        .into_iter()
        .find(|step| step.contains("name: ci-run-record-receipt-${{ github.run_attempt }}"))
        .expect("the receipt is kept");
    assert!(keep.contains("if: ${{ !cancelled() }}") && keep.contains("path: run-record-receipt/receipt.json"), "{keep}");

    let receipt = named_job(FILE, "receipt");
    assert!(receipt.contains("\n    needs: [authority, ingest, certify]\n"), "the receipt follows every protected job");
    let condition = job_condition(&receipt);
    assert!(condition.trim_start().starts_with("always() &&"), "the receipt is published whatever the protected jobs concluded: {condition}");
    for required in [
        "github.repository == 'yankeeinlondon/rusty-biscuit'",
        "github.event.workflow_run.head_repository.full_name == github.repository",
        "github.event.workflow_run.repository.full_name == github.repository",
        "github.event.workflow_run.path == '.github/workflows/ci.yml'",
        "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && inputs.source_run_id != ''",
    ] {
        assert!(condition.contains(required), "the receipt job requires `{required}`: {condition}");
    }
    assert!(!receipt.contains("environment:"), "the receipt job is outside evidence-operator");
    assert!(!executable_lines(&receipt).contains("secrets."), "the receipt job holds no secret");
    assert!(
        receipt.contains("\n    permissions:\n      actions: read\n      contents: read\n    steps:\n"),
        "the receipt job reads runs and artifacts only:\n{receipt}"
    );
    let script = executable_lines(&receipt);
    for step in steps(&receipt) {
        assert!(!run_block(&step).contains("${{"), "event data reaches the receipt script only through env:\n{step}");
    }
    assert!(
        script.contains("evidence-client hosted source-receipt")
            && script.contains(r#"--source-run-id "$SOURCE_RUN_ID" --source-attempt "$SOURCE_ATTEMPT""#)
            && script.contains("SOURCE_RUN_ID: ${{ github.event.workflow_run.id || inputs.source_run_id }}")
            && script.contains("INGEST_RESULT: ${{ needs.ingest.result }}")
            && script.contains("CERTIFY_RESULT: ${{ needs.certify.result }}")
            && script.contains("name: ci-run-record-receipt-${{ github.run_attempt }}")
            && script.contains("name: ci-ingestion-source-${{ github.run_attempt }}")
            && script.contains("path: ingestion-source/source.json"),
        "the receipt job cites this run's receipt artifact and publishes source.json:\n{script}"
    );
}

/// The certify step's exit routing, executed: a validated attempt (exit 0)
/// and one that is not a scoped request (exit 1) leave the job green with the
/// client's `scoped_request` verdict; an unreadable attempt or a failed
/// anchor write (exit 7) fails the job, still after the verdict is written.
#[cfg(unix)]
#[test]
fn the_certify_step_routes_the_clients_exit_and_keeps_its_verdict() {
    let certify = named_job("evidence-ingest.yml", "certify");
    let step = steps(&certify)
        .into_iter()
        .find(|step| step.contains("evidence-client anchors certify"))
        .expect("the certify step");
    let script = step.split_once("        run: |\n").expect("a run block").1;
    let script: String = script
        .lines()
        .map(|line| line.strip_prefix("          ").unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n");
    for (exit, scoped, job_passes) in [(0, "true", true), (1, "false", true), (7, "true", false), (7, "false", false)] {
        let dir = tempfile::tempdir().expect("temp dir");
        let bin = dir.path().join("bin");
        std::fs::create_dir_all(&bin).expect("bin");
        let output = dir.path().join("github-output");
        let calls = dir.path().join("calls");
        let stub = |name: &str, body: &str| {
            let path = bin.join(name);
            std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("stub");
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).expect("chmod");
        };
        stub("git", "exit 0");
        stub(
            "evidence-client",
            &format!("echo \"$@\" >> \"{}\"\necho \"scoped_request={scoped}\" >> \"$GITHUB_OUTPUT\"\nexit {exit}", calls.display()),
        );
        let status = std::process::Command::new("bash")
            .arg("-c")
            .arg(&script)
            .env("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()))
            .env("GITHUB_OUTPUT", &output)
            .env("RUN_ID", "900")
            .env("RUN_ATTEMPT", "2")
            .stdin(std::process::Stdio::null())
            .output()
            .expect("run the certify step");
        assert_eq!(status.status.success(), job_passes, "exit {exit}: {status:?}");
        let recorded = std::fs::read_to_string(&output).unwrap_or_default();
        assert_eq!(recorded.trim(), format!("scoped_request={scoped}"), "exit {exit} keeps the verdict");
        let call = std::fs::read_to_string(&calls).expect("the client ran");
        assert_eq!(call.trim(), "anchors certify --run-id 900 --attempt 2 --repo . --out certifications");
    }
}

/// The scoped lane's order inside `ci.yml`: admission reads `main`'s tip, then
/// `promote` recovers recent runs and promotes merged pull requests' evidence
/// on both scoped modes, then `scope` reads the push anchors, then it plans.
#[test]
fn the_scoped_lane_admits_then_promotes_then_reads_anchors_then_plans() {
    let validation = named_job("ci.yml", "validation");
    let admit = step_with_id(&steps(&validation), "admit")
        .expect("validation admits the tested head")
        .clone();
    assert!(
        admit.contains(r#"gh api "repos/${GITHUB_REPOSITORY}/git/ref/heads/main" --jq '.object.sha'"#),
        "a scoped request admits main's tip, read when the run leaves the queue:\n{admit}"
    );
    assert!(validation.contains("head: ${{ steps.admit.outputs.head }}"));

    let promote = named_job("ci.yml", "promote");
    assert!(promote.contains("\n    needs: validation\n"));
    assert_eq!(
        job_condition(&promote).trim(),
        "needs.validation.outputs.authority == 'r2' && \
         (needs.validation.outputs.mode == 'push' || needs.validation.outputs.mode == 'recheck')",
        "promotion routes on the admitted mode, both scoped modes alike"
    );
    let promote_steps = steps(&promote);
    let recovery = step_named(&promote_steps, "Recover earlier runs' unpublished evidence")
        .expect("promote recovers recent runs first");
    assert_eq!(
        step_guard(recovery).as_deref(),
        Some("steps.activation.outputs.evidence_writes == 'true'"),
        "recovery is keyed on the write decision alone, never on the event or dispatch mode"
    );
    let promote = executable_lines(&promote);
    let ingest = promote
        .find(r#"evidence-client hosted ingest --repository "$GITHUB_REPOSITORY" --recent 20"#)
        .expect("bounded recovery of completed runs' artifacts");
    let inbox = promote.find("evidence-client inbox ingest").expect("inbox ingestion");
    let promotion = promote.find("evidence-client promote").expect("promotion");
    assert!(ingest < inbox && inbox < promotion, "recovery, then inbox, then promotion");
    // Promotion requests the full candidate inventory, apart from the plan.
    assert!(promote.contains("--plan-out promotion-plan.json"));

    let scope = executable_lines(&named_job("ci.yml", "scope"));
    assert!(scope.contains("needs: [validation, promote]"), "the plan waits for promotion");
    let branch = scope
        .find(r#"elif [[ "$MODE" == "push" || "$MODE" == "recheck" ]]; then"#)
        .expect("the scoped branch");
    let anchors = scope
        .find("evidence-client anchors read --event push > coverage-anchors.json")
        .expect("the R2 plan reads the push anchors");
    let context = scope
        .find(r#""$planner" context --context-out context.json"#)
        .expect("the scope job builds the planning context");
    let plan = scope
        .find(r#""$planner" resolve "${resolve_args[@]}""#)
        .expect("the scope job plans");
    assert!(
        branch < anchors && anchors < context && context < plan,
        "anchors are read before the planner builds its context and resolves"
    );
    assert!(!scope.contains("--event \"$EVENT_NAME\" > coverage-anchors.json"));
}

/// The post-merge queue: pushes to `main` and the nightly share one group and
/// are never cancelled, so a merge's Windows and WSL2 work is not lost to the
/// next merge. Pull requests keep cancelling superseded runs.
#[test]
fn post_merge_work_is_queued_and_never_cancelled() {
    let ci = workflow("ci.yml");
    assert!(
        ci.contains(
            "\nconcurrency:\n  group: ci-${{ (github.event_name == 'push' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && inputs.mode != 'full')) && 'post-merge' || github.ref }}\n  cancel-in-progress: ${{ !(github.event_name == 'push' || (github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main' && inputs.mode != 'full')) }}\n"
        ),
        "push and schedule share the `ci-post-merge` group without cancellation"
    );
}

/// `ci-gate` stays a policy-free fold: promotion, ingestion, certification,
/// and publication never gate a merge.
#[test]
fn ci_gate_folds_no_evidence_publication() {
    let gate = executable_lines(&named_job("ci.yml", "ci-gate"));
    let needs: Vec<&str> = gate
        .lines()
        .skip_while(|line| line.trim() != "needs:")
        .skip(1)
        .take_while(|line| line.trim_start().starts_with("- "))
        .map(|line| line.trim_start_matches([' ', '-']))
        .collect();
    assert_eq!(
        needs,
        ["validation", "scope", "preflight", "build", "area-ci", "area-drift", "permission-scope", "release-guard"],
        "ci-gate includes the dedicated Release PR guard"
    );
    for forbidden in ["promote", "publish-observations", "certify", "evidence-client", "release-publication"] {
        assert!(!gate.contains(forbidden), "ci-gate must not reference `{forbidden}`");
    }
}

/// Usage monitoring runs by dispatch on the default
/// branch only, with the metrics token and no object credential, and a red
/// result never reaches `ci-gate`.
#[test]
fn evidence_monitoring_is_protected_and_holds_no_object_credential() {
    const FILE: &str = "evidence-monitoring.yml";
    let source = workflow(FILE);
    let on = source
        .split_once("\non:\n")
        .and_then(|(_, rest)| rest.split_once("\npermissions:\n"))
        .expect("evidence-monitoring.yml declares `on:` before `permissions:`")
        .0;
    let triggers: Vec<&str> = on
        .lines()
        .map(|line| line.split('#').next().unwrap_or(line).trim_end())
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(triggers, ["  workflow_dispatch:", "    inputs:", "      expected-main:",
            "        description: Exact current main SHA to admit for the operation.", "        type: string", "        required: true"]);
    let usage = named_job(FILE, "usage");
    assert!(
        job_condition(&usage)
            .contains("github.ref == format('refs/heads/{0}', github.event.repository.default_branch)"),
        "monitoring runs on the default branch only"
    );
    assert_eq!(job_permissions(&usage), [("contents".to_owned(), "read".to_owned())]);
    assert!(usage.contains("environment: evidence-operator"), "the metrics token lives in the protected operator environment");
    assert!(!source.contains("EVIDENCE_R2_"), "monitoring holds no object credential");
    let body = executable_lines(&usage);
    assert!(
        body.find("evidence-client-pin.json").expect("the pin check")
            < body.find("evidence-client operator usage").expect("the usage check"),
        "an absent pin is reported before the client is needed"
    );
    assert!(!executable_lines(&named_job("ci.yml", "ci-gate")).contains("monitoring"));
}

/// Retention runs by dispatch on the default branch
/// only; no pull request event reaches the job that deletes evidence.
#[test]
fn evidence_maintenance_is_never_reached_by_a_pull_request() {
    const FILE: &str = "evidence-maintenance.yml";
    let source = workflow(FILE);
    let on = source
        .split_once("\non:\n")
        .and_then(|(_, rest)| rest.split_once("\npermissions:\n"))
        .expect("evidence-maintenance.yml declares `on:` before `permissions:`")
        .0;
    let triggers: Vec<&str> = on
        .lines()
        .map(|line| line.split('#').next().unwrap_or(line).trim_end())
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(triggers, ["  workflow_dispatch:", "    inputs:", "      expected-main:",
            "        description: Exact current main SHA to admit for the operation.", "        type: string", "        required: true"]);
    assert!(
        source.contains("\nconcurrency:\n  group: evidence-maintenance\n  cancel-in-progress: false\n"),
        "a second pass waits rather than interrupting a sweep"
    );
    assert!(
        job_condition(&named_job(FILE, "authority"))
            .contains("github.ref == format('refs/heads/{0}', github.event.repository.default_branch)"),
        "maintenance runs on the default branch only"
    );
    let retention = named_job(FILE, "retention");
    assert!(job_condition(&retention).contains("needs.authority.outputs.authority == 'r2'"));
    assert_eq!(
        job_permissions(&retention),
        [("contents".to_owned(), "read".to_owned()), ("pull-requests".to_owned(), "read".to_owned())],
        "retention reads pull requests and writes only the bucket"
    );
    let body = executable_lines(&retention);
    assert!(
        retention.contains("!cancelled() && steps.setup.outcome == 'success'"),
        "sweep requires successful admission and installation even after certification fails"
    );
    assert!(
        body.find("evidence-client retention certify").expect("certification")
            < body.find("evidence-client retention sweep").expect("the sweep"),
        "closed pull requests are certified before the sweep"
    );
}
/// One real execution of the maintenance workflow's closed-PR certification
/// step.
#[cfg(unix)]
struct CertifyStepRun {
    exit_code: Option<i32>,
    /// The pull request numbers handed to `evidence-client retention certify`,
    /// in call order.
    certified: Vec<String>,
    context: String,
}

/// Runs the certification step body with a fake `gh` serving `pages` of the
/// closed-PR listing and a recording `evidence-client` that fails for `fail`.
///
/// The fake `gh` applies the step's own `--jq` expression with the host's
/// `jq` and, like the real one, follows later pages only under `--paginate`.
#[cfg(unix)]
fn run_certify_step(script: &str, pages: &[String], fail: Option<&str>) -> CertifyStepRun {
    use std::os::unix::fs::PermissionsExt;

    const MAIN: &str = "0123456789abcdef0123456789abcdef01234567";
    let temp = tempfile::tempdir().expect("temp dir");
    let bin = temp.path().join("bin");
    fs::create_dir(&bin).expect("the stub directory is created");
    for (index, page) in pages.iter().enumerate() {
        fs::write(temp.path().join(format!("page-{}.json", index + 1)), page)
            .expect("a page is written");
    }
    let gh = r#"#!/bin/sh
[ "$1" = api ] || { echo "fake gh: unexpected command $*" >&2; exit 64; }
shift
paginate=0
if [ "$1" = --paginate ]; then paginate=1; shift; fi
url="$1"
[ "$2" = --jq ] || { echo "fake gh: expected --jq after $url" >&2; exit 64; }
expr="$3"
case "$url" in
  "repos/$GITHUB_REPOSITORY/git/ref/heads/main")
    printf '{"object":{"sha":"%s"}}' "$FAKE_MAIN" | jq -r "$expr"; exit ;;
  "repos/$GITHUB_REPOSITORY/pulls?"*state=closed*) ;;
  *) echo "fake gh: unexpected route $url" >&2; exit 64 ;;
esac
for page in "$FAKE_PAGES"/page-*.json; do
  jq -r "$expr" "$page" || exit 1
  [ "$paginate" = 1 ] || break
done
"#;
    let client = r#"#!/bin/sh
[ "$1 $2 $3" = "retention certify --pull-request" ] || { echo "fake client: unexpected $*" >&2; exit 64; }
echo "$4" >> "$FAKE_PAGES/certified"
[ "$4" != "$FAKE_FAIL" ]
"#;
    for (name, body) in [("gh", gh), ("evidence-client", client)] {
        let stub = bin.join(name);
        fs::write(&stub, body).expect("a stub is written");
        fs::set_permissions(&stub, fs::Permissions::from_mode(0o755))
            .expect("the stub is executable");
    }

    let output = Command::new(host_bash())
        .arg("-c")
        .arg(script)
        .env_clear()
        .env(
            "PATH",
            format!(
                "{}:{}",
                bin.display(),
                std::env::var("PATH").unwrap_or_default()
            ),
        )
        .env("GITHUB_REPOSITORY", "owner/repo")
        .env("EXPECTED_MAIN", MAIN)
        .env("FAKE_MAIN", MAIN)
        .env("FAKE_PAGES", temp.path())
        .env("FAKE_FAIL", fail.unwrap_or(""))
        .output()
        .expect("bash must be runnable");
    let certified = fs::read_to_string(temp.path().join("certified"))
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect();
    let context = format!(
        "failing #{fail:?}\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    CertifyStepRun {
        exit_code: output.status.code(),
        certified,
        context,
    }
}

/// Maintenance runs only when dispatched, so its closed-PR discovery is the
/// backlog of missed cleanup, not a recent sample: a pull request closed long
/// before the dispatch, or listed only on a later page, is certified like a
/// recent one, and one failed certification still fails the step after the
/// rest were attempted.
#[cfg(unix)]
#[test]
fn maintenance_certifies_every_closed_pull_request_on_every_page() {
    let source = fs::read_to_string(repo_root().join(".github/workflows/evidence-maintenance.yml"))
        .expect("the maintenance workflow is readable")
        .replace("\r\n", "\n");
    let retention = jobs(&source)
        .into_iter()
        .find(|job| job.starts_with("  retention:"))
        .expect("evidence-maintenance.yml defines the `retention` job");
    let steps = steps(&retention);
    let script = step_script(
        step_named(&steps, "Certify closed pull requests")
            .expect("the retention job certifies closed pull requests"),
    );

    let now = Command::new("date")
        .args(["-u", "+%Y-%m-%dT%H:%M:%SZ"])
        .output()
        .expect("`date` runs");
    let now = String::from_utf8_lossy(&now.stdout).trim().to_owned();
    let pr = |number: u32, closed_at: Option<&str>| match closed_at {
        Some(at) => format!(r#"{{"number":{number},"closed_at":"{at}"}}"#),
        None => format!(r#"{{"number":{number},"closed_at":null}}"#),
    };
    let pages = [
        format!(
            "[{},{},{}]",
            pr(11, Some(&now)),
            pr(12, Some("2026-01-02T03:04:05Z")),
            pr(13, None)
        ),
        format!("[{}]", pr(21, Some("2025-06-07T08:09:10Z"))),
    ];

    let run = run_certify_step(&script, &pages, None);
    assert_eq!(run.exit_code, Some(0), "{}", run.context);
    assert_eq!(
        run.certified,
        ["11", "12", "21"],
        "the recent PR, the PR closed months ago, and the page-2 PR are all certified; {}",
        run.context
    );

    let run = run_certify_step(&script, &pages, Some("12"));
    assert_ne!(
        run.exit_code,
        Some(0),
        "a failed certification fails the step; {}",
        run.context
    );
    assert_eq!(
        run.certified,
        ["11", "12", "21"],
        "a failure is accumulated, not fatal to the remaining certifications; {}",
        run.context
    );
    assert!(
        run.context.contains("certification failed for #12"),
        "{}",
        run.context
    );
}

// --- The scope job's activation read and the advisory evidence report --------

/// The scope job's steps, with the one that decides activation and the one
/// that plans located by name.
fn scope_steps() -> (Vec<String>, usize, usize) {
    let scope = steps(&named_job("ci.yml", "scope"));
    let position = |name: &str| {
        scope
            .iter()
            .position(|step| step_name(step) == name)
            .unwrap_or_else(|| panic!("the scope job must have the `{name}` step"))
    };
    let activation = position("Decide the evidence generations");
    let plan = position("Calculate package and area scope");
    (scope, activation, plan)
}

/// Rule 15: the activation decision is read once per run, from main's pin,
/// after the client is installed and before anything plans or verifies.
#[test]
fn the_scope_job_decides_activation_once_before_planning() {
    let (scope, activation, plan) = scope_steps();
    let setup = scope
        .iter()
        .position(|step| step_name(step) == "Set up the evidence client")
        .expect("the scope job installs the client on r2");
    assert!(setup < activation && activation < plan, "client setup, then activation, then planning");
    let step = &scope[activation];
    assert!(step.contains("\n        id: activation\n") && step.contains("continue-on-error: true"));
    let run = executable_lines(step);
    assert!(
        run.contains("git show 'origin/main:.github/ci/evidence-client-pin.json'")
            && run.contains(r#"--authority "$AUTHORITY" "${pin_args[@]}" --github-output "$GITHUB_OUTPUT""#),
        "the decision reads main's pin, never the head's, and publishes step outputs:\n{run}"
    );
    // Once per job that resolves a plan: `promote` plans before `scope` exists
    // and makes the same decision itself.
    let reads = |text: &str| text.matches("evidence_client.py activation").count() + text.matches("evidence-client activation").count();
    assert_eq!(1, reads(&executable_lines(&named_job("ci.yml", "scope"))), "the scope job reads the decision once");
    assert_eq!(1, reads(&executable_lines(&named_job("ci.yml", "promote"))), "promotion reads the decision once");
    assert_eq!(2, reads(&executable_lines(&workflow("ci.yml"))), "no other ci.yml job reads the decision");
    let job = named_job("ci.yml", "scope");
    for output in [
        "plan_generation",
        "evidence_credit",
        "evidence_writes",
        "activation_state",
        "activation_reason",
    ] {
        assert!(
            job.contains(&format!("      {output}: ${{{{ steps.activation.outputs.{output} }}}}\n")),
            "the scope job publishes `{output}` from the activation step"
        );
    }
    assert!(job.contains("      evidence_proof: ${{ steps.activation.outputs.evidence_proof || 'legacy' }}\n"));
    let calculate = &scope[plan];
    assert!(
        calculate.contains("| evidence activation | ${ACTIVATION_STATE:-unread} (${ACTIVATION_REASON:-activation-unread})"),
        "the scope summary shows the decision"
    );
}

/// Every planner command (context, resolve, and the overlay) is asked for the
/// one generation `plan-generation.sh` derives from the activation output and
/// what the installed planner can write.
#[test]
fn the_plan_generation_reaches_every_scope_tool_only_through_activation() {
    let (scope, _, plan) = scope_steps();
    let calculate = executable_lines(&scope[plan]);
    assert!(calculate.contains("PLAN_GENERATION: ${{ steps.activation.outputs.plan_generation }}"));
    assert_eq!(
        1,
        calculate.matches("--plan-generation").count(),
        "the flag is spelled once, in the assignment from the activation:\n{calculate}"
    );
    assert!(calculate.contains(
        "plan_generation=\"$(bash scripts/ci/plan-generation.sh \"$planner\" \"${PLAN_GENERATION:-}\")\"\n          generation_args=(--plan-generation \"$plan_generation\")"
    ));
    for reader in [
        r#"request_args=("${context_args[@]}" --repo "$GITHUB_WORKSPACE" "${release_args[@]}" "${generation_args[@]}""#,
        r#"overlaid_json="$("$planner" "${overlay[@]}" "${generation_args[@]}" --plan-out applied-plan.json)""#,
    ] {
        assert!(calculate.contains(reader), "`{reader}` must take the activation's generation");
    }
    // Context and resolve both read the shared request, so the context the
    // lookup is keyed on and the selection resolved against it name one
    // generation.
    for command in [r#""$planner" context --context-out context.json "${request_args[@]}""#, r#"--status-out resolution.json "${request_args[@]}")"#] {
        assert!(calculate.contains(command), "`{command}` must read the shared request");
    }
    assert!(!calculate.contains("local_evidence.py scope-verify"), "the retired receipt check is gone");
}

/// The promotion plan is resolved before the scope job runs, so `promote`
/// makes the same activation decision itself and takes the generation only
/// from it, as the scope job does.
#[test]
fn the_promotion_plan_takes_its_generation_from_the_activation() {
    let promote = steps(&named_job("ci.yml", "promote"));
    let position = |name: &str| {
        promote
            .iter()
            .position(|step| step_name(step) == name)
            .unwrap_or_else(|| panic!("the promote job must have the `{name}` step"))
    };
    let decide = position("Decide the evidence generations");
    let plan = position("Promote merged pull requests' evidence into main");
    assert!(decide < plan, "the decision precedes the promotion plan");
    let activation = executable_lines(&promote[decide]);
    assert!(activation.contains("id: activation") && activation.contains("continue-on-error: true"));
    assert!(activation.contains(
        "python3 scripts/ci/evidence_client.py activation \\\n            --authority r2 \"${pin_args[@]}\" --github-output \"$GITHUB_OUTPUT\""
    ));
    assert!(activation.contains("git show 'origin/main:.github/ci/evidence-client-pin.json'"));
    let promotion = executable_lines(&promote[plan]);
    assert!(promotion.contains("PLAN_GENERATION: ${{ steps.activation.outputs.plan_generation }}"));
    assert_eq!(1, promotion.matches("--plan-generation").count(), "{promotion}");
    assert!(promotion.contains(
        "plan_generation=\"$(bash scripts/ci/plan-generation.sh \"$BISCUIT_CI_PLANNER\" \"${PLAN_GENERATION:-}\")\"\n          generation_args=(--plan-generation \"$plan_generation\")"
    ));
    assert!(promotion.contains(r#""$BISCUIT_CI_PLANNER" select --all --resolved-plan "${generation_args[@]}""#));
    assert!(!promotion.contains("affected_scope.py"), "the promotion plan comes from the pinned planner");
    let setup = position("Set up the pinned CI planner");
    assert!(setup < plan && promote[setup].contains("uses: ./.github/actions/setup-ci-planner"));
}

/// A refused activation credits nothing: no verifier runs, and the existing
/// conservative path (nothing reused, a warning) reports why.
#[test]
fn refused_evidence_credit_runs_no_verifier() {
    let (scope, _, plan) = scope_steps();
    let calculate = executable_lines(&scope[plan]);
    let guard = calculate
        .find("if [[ \"${EVIDENCE_CREDIT:-}\" != \"true\" ]]; then\n              :\n            elif [[ \"$AUTHORITY\" == \"r2\" ]]; then")
        .expect("the credit refusal is the verifier chain's first branch");
    for verifier in ["evidence-client verify", "local_evidence.py verify --cells"] {
        assert!(guard < calculate.find(verifier).unwrap(), "`{verifier}` is behind the credit guard");
    }
    assert!(calculate.contains(r#"evidence_failure="evidence credit refused: ${ACTIVATION_REASON:-activation-unread}""#));
    assert!(calculate.contains("EVIDENCE_CREDIT: ${{ steps.activation.outputs.evidence_credit }}"));
}

/// The advisory rides on the r2 verification of a reporting-generation plan, is
/// uploaded by its own best-effort step, and the overlay takes the client's
/// whole decision, which the planner binds to the selection, never a raw
/// accepted list.
#[test]
fn the_evidence_advisory_is_a_separate_best_effort_upload() {
    let (scope, _, plan) = scope_steps();
    let calculate = executable_lines(&scope[plan]);
    assert!(calculate.contains(
        "if jq -e '.schema_version == 13 or .schema_version == 15' resolved-plan.json >/dev/null 2>&1; then\n                advisory_args=(--advisory evidence-advisory.json)"
    ));
    assert!(
        calculate.contains("--verification evidence-decision.json --scope \"$scope_label\")")
            && !calculate.contains("jq '.accepted'")
            && !calculate.contains("dispatch-acceptances"),
        "the overlay takes the client's bound decision, never the raw accepted list"
    );
    assert!(calculate.contains(r#"echo "advisory_unavailable=${advisory_unavailable}""#));
    for code in ["authority-${AUTHORITY}", "full-run", "credit-refused", "plan-generation-", "verifier-failed"] {
        assert!(calculate.contains(&format!("advisory_unavailable=\"{code}")), "the scope job names `{code}`");
    }
    let upload = scope
        .iter()
        .find(|step| step_name(step) == "Upload the evidence advisory")
        .expect("the advisory has its own upload step");
    for setting in [
        "continue-on-error: true",
        "name: ci-evidence-advisory",
        "path: evidence-advisory.json",
        "if-no-files-found: ignore",
        "retention-days: 3",
    ] {
        assert!(upload.contains(setting), "the advisory upload must set `{setting}`:\n{upload}");
    }
    assert!(!upload.contains("        if:"), "the upload runs whenever the scope step did");
}

/// The comparison of candidate selections is advisory by construction: it
/// describes a plan that is already published, can fail without failing the
/// scope job, and has one reader, which no job waits for.
#[test]
fn candidate_selections_are_described_after_the_plan_and_read_only_by_the_report() {
    let (scope, _, _) = scope_steps();
    let position = |name: &str| {
        scope.iter().position(|step| step_name(step) == name).unwrap_or_else(|| panic!("the scope job has `{name}`"))
    };
    let (describe, upload) = (position("Describe the candidate selections"), position("Upload the candidate selections"));
    assert!(position("Upload the resolved execution plan") < describe && describe < upload);
    for at in [describe, upload] {
        assert!(scope[at].contains("\n        continue-on-error: true\n"), "{}", scope[at]);
        assert_eq!(step_guard(&scope[at]).as_deref(), Some("github.event_name == 'pull_request'"));
        assert!(!scope[at].contains("\n        id:"), "no output can carry it to another step or job:\n{}", scope[at]);
    }
    assert!(scope[describe].contains("\n        timeout-minutes: 4\n"), "{}", scope[describe]);
    let run = executable_lines(&scope[describe]);
    assert!(run.contains("select --candidate-out candidate-selection.json --candidate-plan resolved-plan.json"), "{run}");
    for kept in ["GITHUB_OUTPUT", "GITHUB_ENV", "secrets.", "--plan-out"] {
        assert!(!run.contains(kept), "the step must not use `{kept}`:\n{run}");
    }
    // The report names these to its reader: `the_named_artifact_is_the_one_the_workflow_uploads` in `repo-deps`.
    for setting in ["name: ci-candidate-selection", "path: candidate-selection.json", "if-no-files-found: ignore", "retention-days: 3"] {
        assert!(scope[upload].contains(setting), "the upload sets `{setting}`:\n{}", scope[upload]);
    }

    let report = named_job("ci.yml", "ci-reporting");
    assert!(report.contains("\n    continue-on-error: true\n"), "the report cannot fail the run");
    let report_steps = steps(&report);
    let named = |name: &str| report_steps.iter().find(|step| step_name(step) == name).expect(name).clone();
    let download = named("Download the candidate selections");
    assert!(download.contains("continue-on-error: true") && download.contains("name: ci-candidate-selection"));
    let render = named("Render the run report");
    assert!(render.contains("--candidate-selection ci-artifacts/ci-candidate-selection/candidate-selection.json"), "{render}");
    assert!(render.contains(r#"--plan-sha256 "$plan_sha256""#) && render.contains(r#""${candidates[@]}""#), "{render}");

    let gate = executable_lines(&named_job("ci.yml", "ci-gate"));
    assert!(!gate.contains("ci-reporting") && !gate.contains("candidate"), "the merge gate knows nothing of it:\n{gate}");
    let all: Vec<(String, String)> = fs::read_dir(repo_root().join(".github/workflows"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".yml"))
        .flat_map(|file| jobs(&workflow(&file)).into_iter().map(|job| (file.clone(), executable_lines(&job))).collect::<Vec<_>>())
        .collect();
    let readers: Vec<String> = all
        .iter()
        .filter(|(_, job)| job.contains("candidate-selection"))
        .map(|(file, job)| format!("{file} {}", job_id(job)))
        .collect();
    assert_eq!(readers, ["ci.yml scope", "ci.yml ci-reporting"]);
}

/// `evidence-proof` flows from the scope job's activation output through every
/// level of the reusable chain, and each level defaults to `legacy`.
#[test]
fn the_activation_evidence_proof_reaches_every_producer_workflow() {
    assert!(named_job("ci.yml", "area-ci").contains("      evidence-proof: ${{ needs.scope.outputs.evidence_proof }}\n"));
    for (file, caller) in [("_area-ci.yml", "package-ci"), ("_package-ci.yml", "wsl2")] {
        assert!(
            named_job(file, caller).contains("      evidence-proof: ${{ inputs.evidence-proof }}\n"),
            "{file} `{caller}` forwards its evidence-proof input"
        );
    }
    for file in ["_area-ci.yml", "_package-ci.yml", "_wsl-ci.yml"] {
        let source = workflow(file);
        let inputs = source.split_once("\njobs:\n").unwrap().0;
        let declaration: String = inputs
            .split_once("\n      evidence-proof:\n")
            .unwrap_or_else(|| panic!("{file} declares an evidence-proof input"))
            .1
            .lines()
            .take_while(|line| line.starts_with("        "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            declaration.contains("required: false") && declaration.contains("default: legacy"),
            "{file}'s evidence-proof defaults to legacy:\n{declaration}"
        );
    }
}

// --- Withheld evidence writes reach no producer or publisher ------------------
//
// The guards below are evaluated, not matched: a small model of GitHub's
// expression language enumerates every value each fact a guard reads could
// take, where a step's outcome is what the earlier steps' own guards permit
// and the client variable is set only by a setup step that could run. A
// refusal is then proved to reach every write, whatever the remaining facts.

/// A value of the expression language, as far as these guards need it.
#[derive(Debug, Clone, PartialEq)]
enum GuardValue {
    Null,
    Bool(bool),
    Text(String),
}

impl GuardValue {
    fn truthy(&self) -> bool {
        match self {
            GuardValue::Null => false,
            GuardValue::Bool(value) => *value,
            GuardValue::Text(text) => !text.is_empty(),
        }
    }
}

#[derive(Debug)]
enum Guard {
    Literal(GuardValue),
    /// A context reference, or an opaque call (`fromJSON(…).x`), by its text.
    Fact(String),
    Not(Box<Guard>),
    And(Box<Guard>, Box<Guard>),
    Or(Box<Guard>, Box<Guard>),
    Equal(Box<Guard>, Box<Guard>, bool),
}

impl Guard {
    fn parse(text: &str) -> Guard {
        let text = text.trim();
        let text = text.strip_prefix("${{").and_then(|rest| rest.strip_suffix("}}")).unwrap_or(text);
        let tokens = guard_tokens(text);
        let mut at = 0;
        let guard = guard_or(&tokens, &mut at);
        assert_eq!(at, tokens.len(), "unparsed guard tail in `{text}`: {:?}", &tokens[at..]);
        guard
    }

    fn facts(&self, into: &mut Vec<String>) {
        match self {
            Guard::Literal(_) => {}
            Guard::Fact(name) => {
                if !into.contains(name) {
                    into.push(name.clone());
                }
            }
            Guard::Not(inner) => inner.facts(into),
            Guard::And(left, right) | Guard::Or(left, right) | Guard::Equal(left, right, _) => {
                left.facts(into);
                right.facts(into);
            }
        }
    }

    fn literals(&self, into: &mut Vec<GuardValue>) {
        match self {
            Guard::Literal(value) => into.push(value.clone()),
            Guard::Fact(_) => {}
            Guard::Not(inner) => inner.literals(into),
            Guard::And(left, right) | Guard::Or(left, right) | Guard::Equal(left, right, _) => {
                left.literals(into);
                right.literals(into);
            }
        }
    }

    fn evaluate(&self, facts: &BTreeMap<String, GuardValue>) -> GuardValue {
        match self {
            Guard::Literal(value) => value.clone(),
            Guard::Fact(name) => facts[name].clone(),
            Guard::Not(inner) => GuardValue::Bool(!inner.evaluate(facts).truthy()),
            Guard::And(left, right) => {
                let left = left.evaluate(facts);
                if left.truthy() { right.evaluate(facts) } else { left }
            }
            Guard::Or(left, right) => {
                let left = left.evaluate(facts);
                if left.truthy() { left } else { right.evaluate(facts) }
            }
            Guard::Equal(left, right, equal) => GuardValue::Bool((left.evaluate(facts) == right.evaluate(facts)) == *equal),
        }
    }
}

fn guard_tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
        } else if c == '\'' {
            let mut literal = String::from("'");
            at += 1;
            loop {
                assert!(at < chars.len(), "unterminated string in `{text}`");
                if chars[at] == '\'' {
                    if chars.get(at + 1) == Some(&'\'') {
                        literal.push('\'');
                        at += 2;
                        continue;
                    }
                    at += 1;
                    break;
                }
                literal.push(chars[at]);
                at += 1;
            }
            tokens.push(literal);
        } else if let Some(pair) = ["&&", "||", "==", "!="].iter().find(|pair| text[text.char_indices().nth(at).unwrap().0..].starts_with(*pair)) {
            tokens.push((*pair).to_owned());
            at += 2;
        } else if "()!,".contains(c) {
            tokens.push(c.to_string());
            at += 1;
        } else {
            let start = at;
            while at < chars.len() && (chars[at].is_alphanumeric() || "_-.*[]".contains(chars[at])) {
                at += 1;
            }
            assert!(at > start, "unexpected `{c}` in `{text}`");
            tokens.push(chars[start..at].iter().collect());
        }
    }
    tokens
}

fn guard_or(tokens: &[String], at: &mut usize) -> Guard {
    let mut left = guard_and(tokens, at);
    while tokens.get(*at).map(String::as_str) == Some("||") {
        *at += 1;
        left = Guard::Or(Box::new(left), Box::new(guard_and(tokens, at)));
    }
    left
}

fn guard_and(tokens: &[String], at: &mut usize) -> Guard {
    let mut left = guard_equality(tokens, at);
    while tokens.get(*at).map(String::as_str) == Some("&&") {
        *at += 1;
        left = Guard::And(Box::new(left), Box::new(guard_equality(tokens, at)));
    }
    left
}

fn guard_equality(tokens: &[String], at: &mut usize) -> Guard {
    let left = guard_unary(tokens, at);
    match tokens.get(*at).map(String::as_str) {
        Some(operator @ ("==" | "!=")) => {
            let equal = operator == "==";
            *at += 1;
            Guard::Equal(Box::new(left), Box::new(guard_unary(tokens, at)), equal)
        }
        _ => left,
    }
}

fn guard_unary(tokens: &[String], at: &mut usize) -> Guard {
    let token = tokens[*at].clone();
    *at += 1;
    match token.as_str() {
        "!" => Guard::Not(Box::new(guard_unary(tokens, at))),
        "(" => {
            let inner = guard_or(tokens, at);
            assert_eq!(tokens[*at], ")");
            *at += 1;
            inner
        }
        "true" | "false" => Guard::Literal(GuardValue::Bool(token == "true")),
        "null" => Guard::Literal(GuardValue::Null),
        _ if token.starts_with('\'') => Guard::Literal(GuardValue::Text(token[1..].to_owned())),
        _ if tokens.get(*at).map(String::as_str) == Some("(") => {
            // A call is opaque: its whole text (and any property read off its
            // result) is one fact.
            let mut text = token;
            let mut depth = 0;
            loop {
                let next = &tokens[*at];
                *at += 1;
                text.push_str(next);
                match next.as_str() {
                    "(" => depth += 1,
                    ")" => depth -= 1,
                    _ => {}
                }
                if depth == 0 {
                    break;
                }
            }
            if let Some(property) = tokens.get(*at).filter(|token| token.starts_with('.')) {
                text.push_str(property);
                *at += 1;
            }
            Guard::Fact(text)
        }
        _ => Guard::Fact(token),
    }
}

/// What the evaluated job knows before a step: the fixed inputs, and for
/// each earlier step id the outcomes its guard permits.
struct JobModel {
    inputs: BTreeMap<String, GuardValue>,
    outcomes: BTreeMap<String, Vec<GuardValue>>,
    client: Vec<GuardValue>,
}

impl JobModel {
    fn domain(&self, fact: &str, literals: &[GuardValue]) -> Vec<GuardValue> {
        if let Some(value) = fact.strip_prefix("inputs.").and_then(|name| self.inputs.get(name)) {
            return vec![value.clone()];
        }
        if fact == "env.BISCUIT_EVIDENCE_CLIENT" {
            return self.client.clone();
        }
        if let Some(rest) = fact.strip_prefix("steps.") {
            let (id, field) = rest.split_once('.').expect("steps.<id>.<field>");
            if let Some(outcomes) = self.outcomes.get(id) {
                let ran = outcomes.iter().any(|outcome| outcome != &GuardValue::Text("skipped".to_owned()));
                return match field {
                    "outcome" | "conclusion" => outcomes.clone(),
                    _ if !ran => vec![GuardValue::Null],
                    _ => free_domain(literals),
                };
            }
        }
        free_domain(literals)
    }

    /// Whether some assignment of the guard's facts makes it `want`.
    fn can_be(&self, guard: &Guard, want: bool) -> bool {
        let mut facts = Vec::new();
        guard.facts(&mut facts);
        let mut literals = Vec::new();
        guard.literals(&mut literals);
        let domains: Vec<Vec<GuardValue>> = facts.iter().map(|fact| self.domain(fact, &literals)).collect();
        let mut index = vec![0; facts.len()];
        loop {
            let assignment: BTreeMap<String, GuardValue> =
                facts.iter().zip(&index).zip(&domains).map(|((fact, at), domain)| (fact.clone(), domain[*at].clone())).collect();
            if guard.evaluate(&assignment).truthy() == want {
                return true;
            }
            let mut digit = 0;
            loop {
                if digit == index.len() {
                    return false;
                }
                index[digit] += 1;
                if index[digit] < domains[digit].len() {
                    break;
                }
                index[digit] = 0;
                digit += 1;
            }
        }
    }
}

/// Every value an unconstrained fact may hold, including each literal it is
/// compared against.
fn free_domain(literals: &[GuardValue]) -> Vec<GuardValue> {
    let mut domain = vec![GuardValue::Null, GuardValue::Bool(true), GuardValue::Bool(false), GuardValue::Text(String::new())];
    for literal in literals {
        if !domain.contains(literal) {
            domain.push(literal.clone());
        }
    }
    domain
}

/// A step's `if:` (a single line or a folded block), or `success()`, the
/// guard GitHub applies to a step that declares none.
fn step_if_guard(step: &str) -> Guard {
    let lines: Vec<&str> = step.lines().collect();
    let Some(at) = lines.iter().position(|line| line.starts_with("        if:")) else {
        return Guard::parse("success()");
    };
    let first = lines[at].trim_start_matches("        if:").trim();
    if !first.starts_with('>') && !first.starts_with('|') {
        return Guard::parse(first);
    }
    let folded: Vec<&str> =
        lines[at + 1..].iter().take_while(|line| line.starts_with("          ")).map(|line| line.trim()).collect();
    Guard::parse(&folded.join(" "))
}

fn step_id(step: &str) -> Option<String> {
    step.lines().find_map(|line| line.strip_prefix("        id: ")).map(str::to_owned)
}

/// Each step of `job` with whether, under `inputs`, its guard can let it run.
fn runnable_steps(job: &str, inputs: &[(&str, GuardValue)]) -> Vec<(String, bool)> {
    let mut model = JobModel {
        inputs: inputs.iter().map(|(name, value)| ((*name).to_owned(), value.clone())).collect(),
        outcomes: BTreeMap::new(),
        client: vec![GuardValue::Text(String::new())],
    };
    let mut result = Vec::new();
    for step in steps(job) {
        let guard = step_if_guard(&step);
        let runs = model.can_be(&guard, true);
        if let Some(id) = step_id(&step) {
            let mut outcomes = Vec::new();
            if runs {
                outcomes.extend([GuardValue::Text("success".to_owned()), GuardValue::Text("failure".to_owned())]);
            }
            if model.can_be(&guard, false) {
                outcomes.push(GuardValue::Text("skipped".to_owned()));
            }
            model.outcomes.insert(id, outcomes);
        }
        if runs && step.contains("uses: ./.github/actions/setup-evidence-client") {
            let installed = GuardValue::Text("/opt/evidence-client".to_owned());
            if !model.client.contains(&installed) {
                model.client.push(installed);
            }
        }
        result.push((step, runs));
    }
    result
}

/// A producer step that records, captures, or uploads evidence.
fn writes_evidence(step: &str) -> bool {
    let text = executable_lines(step);
    [
        "hosted_observations.py emit",
        "hosted emit",
        "hosted command-proof",
        "capture begin",
        "capture observe",
        "setup-evidence-client",
        "name: observation-",
        "name: attempt-proof-",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

#[test]
fn the_guard_model_reads_github_expressions() {
    let model = JobModel { inputs: BTreeMap::new(), outcomes: BTreeMap::new(), client: vec![GuardValue::Text(String::new())] };
    let never = Guard::parse("${{ inputs.x && !inputs.x }}");
    assert!(!model.can_be(&never, true) && model.can_be(&never, false));
    let compared = Guard::parse("steps.a.outputs.b != 'true' && (cancelled() || x == 'it''s')");
    assert!(model.can_be(&compared, true) && model.can_be(&compared, false));
    let opaque = Guard::parse("fromJSON(inputs.rows).has_test_rows || contains(a, 'b')");
    let mut facts = Vec::new();
    opaque.facts(&mut facts);
    assert_eq!(facts, ["fromJSON(inputs.rows).has_test_rows", "contains(a,'b)"]);
}

/// Plan rule 15: a run whose activation withholds writes records no
/// observation, begins no capture, and installs no capture client, in proof
/// mode or not; the status and completion records the area audits read are
/// still uploaded. With writes permitted, the same model lets each recorder
/// run, so the refusal is what stops them.
#[test]
fn withheld_evidence_writes_record_no_producer_evidence() {
    let mut recorders_seen = 0;
    for file in ["_package-ci.yml", "_wsl-ci.yml"] {
        for job in jobs(&workflow(file)) {
            if steps(&job).is_empty() {
                continue;
            }
            let header = job.lines().next().unwrap_or_default().trim().to_owned();
            for proof in ["legacy", "attempt-proof"] {
                let refused = [("evidence-writes", GuardValue::Bool(false)), ("evidence-proof", GuardValue::Text(proof.to_owned()))];
                for (step, runs) in runnable_steps(&job, &refused) {
                    let name = step_name(&step);
                    if writes_evidence(&step) {
                        assert!(!runs, "{file} {header} `{name}` can run when evidence writes are withheld ({proof})");
                    }
                    let diagnostic = step.contains("name: ${{ steps.cell.outputs.status_artifact }}")
                        || step.contains("name: ${{ steps.cell.outputs.completion_artifact }}");
                    if diagnostic {
                        assert!(runs, "{file} {header} `{name}` still uploads its audit record when writes are withheld");
                    }
                }
                let permitted = [("evidence-writes", GuardValue::Bool(true)), ("evidence-proof", GuardValue::Text(proof.to_owned()))];
                for (step, runs) in runnable_steps(&job, &permitted) {
                    let text = executable_lines(&step);
                    let recorder = if proof == "legacy" {
                        text.contains("hosted_observations.py emit")
                    } else {
                        text.contains("hosted emit") || text.contains("hosted command-proof")
                    };
                    if recorder {
                        recorders_seen += 1;
                        assert!(runs, "{file} {header} `{}` can run when writes are permitted ({proof})", step_name(&step));
                    }
                }
            }
        }
    }
    assert!(recorders_seen >= 6, "the recorders went missing ({recorders_seen} found)");
}

/// The write decision travels from the scope job's activation output to
/// every producer as a required boolean, never defaulted.
#[test]
fn the_activation_write_decision_reaches_every_producer_workflow() {
    assert!(
        named_job("ci.yml", "area-ci").contains("      evidence-writes: ${{ needs.scope.outputs.evidence_writes == 'true' }}\n"),
        "an empty (unread) decision is `false`, never a write"
    );
    for (file, caller) in [("_area-ci.yml", "package-ci"), ("_package-ci.yml", "wsl2")] {
        assert!(
            named_job(file, caller).contains("      evidence-writes: ${{ inputs.evidence-writes }}\n"),
            "{file} `{caller}` forwards its evidence-writes input"
        );
    }
    for file in ["_area-ci.yml", "_package-ci.yml", "_wsl-ci.yml"] {
        let source = workflow(file);
        let inputs = source.split_once("\njobs:\n").unwrap().0;
        let declaration: String = inputs
            .split_once("\n      evidence-writes:\n")
            .unwrap_or_else(|| panic!("{file} declares an evidence-writes input"))
            .1
            .lines()
            .take_while(|line| line.starts_with("        "))
            .collect::<Vec<_>>()
            .join("\n");
        assert!(
            declaration.contains("type: boolean") && declaration.contains("required: true") && !declaration.contains("default:"),
            "{file}'s evidence-writes is a required boolean:\n{declaration}"
        );
    }
}

/// The activation step's `evidence_writes` output as each of its outcomes
/// leaves it: `true` or `false` from a decision, empty when the step failed.
fn activation_write_outputs() -> [(GuardValue, bool); 4] {
    [
        (GuardValue::Text("true".to_owned()), true),
        (GuardValue::Text("false".to_owned()), false),
        (GuardValue::Text(String::new()), false),
        (GuardValue::Null, false),
    ]
}

/// The run-level refusal ingestion honors is uploaded exactly when the scope
/// job's decision withholds writes, before the plan, under the name the
/// ingester refuses.
#[test]
fn the_scope_job_marks_a_run_whose_writes_were_withheld_before_its_plan() {
    let scope = steps(&named_job("ci.yml", "scope"));
    let position = |name: &str| {
        scope
            .iter()
            .position(|step| step_name(step) == name)
            .unwrap_or_else(|| panic!("the scope job must have the `{name}` step"))
    };
    let decide = position("Decide the evidence generations");
    let mark = position("Mark the run's evidence writes refused");
    let upload = position("Upload the evidence writes refusal");
    let plan = position("Upload the resolved execution plan");
    assert!(decide < mark && mark + 1 == upload && upload < plan, "decide, mark, upload the marker, then the plan");
    let uploader = executable_lines(&scope[upload]);
    for setting in ["uses: actions/upload-artifact@v6", "name: ci-evidence-writes-refused", "retention-days: 90", "if-no-files-found: error"] {
        assert!(uploader.contains(setting), "the marker upload must set `{setting}`:\n{uploader}");
    }
    for step in [mark, upload] {
        assert!(!scope[step].contains("continue-on-error"), "a lost marker fails the scope job before its plan exists");
    }
    for (output, permitted) in activation_write_outputs() {
        let mut model = JobModel { inputs: BTreeMap::new(), outcomes: BTreeMap::new(), client: vec![GuardValue::Text(String::new())] };
        model.outcomes.insert("activation".to_owned(), vec![GuardValue::Text("success".to_owned())]);
        for step in [mark, upload] {
            let guard = step_if_guard(&scope[step]);
            let mut facts = BTreeMap::new();
            facts.insert("steps.activation.outputs.evidence_writes".to_owned(), output.clone());
            assert_eq!(
                guard.evaluate(&facts).truthy(),
                !permitted,
                "`{}` runs exactly when the decision ({output:?}) withholds writes",
                step_name(&scope[step])
            );
        }
    }
    assert!(
        read("evidence-client/lib/src/hosted.rs")
            .contains("pub const WRITES_REFUSED_ARTIFACT: &str = \"ci-evidence-writes-refused\";"),
        "the ingester refuses a run by the marker's exact name"
    );
}

/// The trusted writers in `ci.yml` (promotion with its recovery and inbox
/// ingestion, and the Git-note publisher) write only when their decision
/// permits writes; an empty output from a failed decision writes nothing.
#[test]
fn the_trusted_writers_in_ci_write_only_when_the_decision_permits() {
    let promote = steps(&named_job("ci.yml", "promote"));
    let decide = promote
        .iter()
        .position(|step| step_name(step) == "Decide the evidence generations")
        .expect("promotion decides");
    let writers = [
        "Recover earlier runs' unpublished evidence",
        "Ingest inbox evidence before promotion",
        "Promote merged pull requests' evidence into main",
    ];
    for writer in writers {
        let at = promote.iter().position(|step| step_name(step) == writer).unwrap_or_else(|| panic!("promotion has `{writer}`"));
        assert!(decide < at, "the decision precedes `{writer}`");
        let guard = step_if_guard(&promote[at]);
        for (output, permitted) in activation_write_outputs() {
            for event in ["push", "workflow_dispatch"] {
                let facts: BTreeMap<String, GuardValue> = [
                    ("steps.activation.outputs.evidence_writes".to_owned(), output.clone()),
                    ("github.event_name".to_owned(), GuardValue::Text(event.to_owned())),
                    ("cancelled()".to_owned(), GuardValue::Bool(false)),
                ]
                .into_iter()
                .collect();
                if !permitted {
                    assert!(!guard.evaluate(&facts).truthy(), "`{writer}` writes nothing when the decision is {output:?}");
                }
            }
        }
        let permitted: BTreeMap<String, GuardValue> = [
            ("steps.activation.outputs.evidence_writes".to_owned(), GuardValue::Text("true".to_owned())),
            ("github.event_name".to_owned(), GuardValue::Text("workflow_dispatch".to_owned())),
            ("cancelled()".to_owned(), GuardValue::Bool(false)),
        ]
        .into_iter()
        .collect();
        assert!(guard.evaluate(&permitted).truthy(), "`{writer}` still writes when permitted");
    }
    let publisher = steps(&named_job("ci.yml", "publish-observations"));
    let publish = step_named(&publisher, "Publish this run's observations").expect("the Git-note publisher");
    let guard = step_if_guard(publish);
    for (output, permitted) in activation_write_outputs() {
        let facts: BTreeMap<String, GuardValue> =
            [("needs.scope.outputs.evidence_writes".to_owned(), output.clone())].into_iter().collect();
        assert_eq!(guard.evaluate(&facts).truthy(), permitted, "the publisher follows the decision ({output:?})");
    }
}

/// Rule 11: the advisory report reads the advisory and both PR source heads
/// with read-only permissions and no secret, and nothing waits on it.
#[test]
fn the_advisory_report_reads_the_advisory_and_pr_heads_without_any_write() {
    let report = named_job("ci.yml", "ci-reporting");
    assert_eq!(
        vec![
            ("contents".to_owned(), "read".to_owned()),
            ("pull-requests".to_owned(), "read".to_owned()),
        ],
        job_permissions(&report)
    );
    let executable = executable_lines(&report);
    assert!(!executable.contains("secrets.") && !executable.contains(": write"), "the report holds no secret or write");
    let report_steps = steps(&report);
    let download = report_steps
        .iter()
        .find(|step| step_name(step) == "Download the evidence advisory")
        .expect("the report downloads the advisory");
    assert!(download.contains("continue-on-error: true") && download.contains("name: ci-evidence-advisory"));
    let render = report_steps
        .iter()
        .find(|step| step_name(step) == "Render the run report")
        .expect("the report renders");
    for flag in [
        "--evidence-advisory ci-artifacts/ci-evidence-advisory/evidence-advisory.json",
        r#"--evidence-authority "$AUTHORITY""#,
        r#"--evidence-unavailable "$ADVISORY_UNAVAILABLE""#,
        r#"--pr-admitted-head "$ADMITTED_HEAD" --pr-live-head "$live""#,
        r#""${evidence[@]}""#,
    ] {
        assert!(render.contains(flag), "the report passes `{flag}`:\n{render}");
    }
    for source in [
        "ADMITTED_HEAD: ${{ github.event.pull_request.head.sha }}",
        "ADVISORY_UNAVAILABLE: ${{ needs.scope.outputs.advisory_unavailable }}",
        r#"live="$(gh api "repos/$GITHUB_REPOSITORY/pulls/$PR_NUMBER" --jq .head.sha 2>/dev/null)" || live="""#,
        r#"[[ "$live" =~ ^[0-9a-f]{40}$ ]] || live=unreadable"#,
    ] {
        assert!(render.contains(source), "the report reads `{source}`");
    }
    for block in jobs(&workflow("ci.yml")) {
        let needs: String = executable_lines(&block)
            .lines()
            .skip_while(|line| !line.starts_with("    needs:"))
            .take_while(|line| line.starts_with("    needs:") || line.starts_with("      - "))
            .collect();
        assert!(!needs.contains("ci-reporting"), "`{}` must not wait on the advisory report", job_id(&block));
    }
}

// --- `post-merge-record`: the advisory run record of a scoped request -------

fn post_merge_record_job() -> String {
    executable_lines(&job_block("ci.yml", "  post-merge-record:"))
}

/// Rules 13–14 of the merge-triggered OS runs plan: the record job exists
/// under its id and name, and nothing that blocks a merge waits on it.
#[test]
fn post_merge_record_is_an_advisory_job_outside_ci_gate() {
    let job = post_merge_record_job();
    assert!(
        job.contains("\n    name: Record post-merge observations (advisory)\n"),
        "the record job keeps the name runner_loss.py excludes from retry classification:\n{job}"
    );
    assert!(job.contains("\n    continue-on-error: true\n"), "the record job must be structurally advisory");
    let gate = executable_lines(&job_block("ci.yml", "  ci-gate:"));
    assert!(!gate.contains("post-merge-record"), "ci-gate must not fold the advisory record job");
    for block in jobs(&workflow("ci.yml")) {
        let needs: String = executable_lines(&block)
            .lines()
            .skip_while(|line| !line.starts_with("    needs:"))
            .take_while(|line| line.starts_with("    needs:") || line.starts_with("      - "))
            .collect();
        assert!(
            !needs.contains("post-merge-record"),
            "`{}` must not wait on the advisory record",
            job_id(&block)
        );
    }
}

#[test]
fn post_merge_record_holds_only_contents_and_actions_read() {
    let job = post_merge_record_job();
    let permissions: Vec<&str> = job
        .split_once("\n    permissions:\n")
        .expect("the record job declares its permissions")
        .1
        .lines()
        .take_while(|line| line.starts_with("      "))
        .map(str::trim)
        .collect();
    assert_eq!(vec!["contents: read", "actions: read"], permissions);
    assert!(!job.contains("secrets."), "the record job reads no secret");
    assert!(!job.contains("environment:"), "the record job holds no protected environment");
}

/// It reports after failed or successful work, on scoped requests that
/// admitted a head, and only then.
#[test]
fn post_merge_record_runs_always_on_admitted_scoped_requests() {
    let job = post_merge_record_job();
    let condition = job
        .split_once("\n    if: >-\n")
        .expect("the record job carries a folded `if:`")
        .1
        .lines()
        .take_while(|line| line.starts_with("      "))
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(condition.starts_with("always() &&"), "the record must run after failed work: {condition}");
    for clause in [
        "(needs.validation.outputs.mode == 'push' || needs.validation.outputs.mode == 'recheck')",
        "needs.validation.outputs.head != ''",
        "needs.validation.outputs.admission_attempt != ''",
    ] {
        assert!(condition.contains(clause), "the record's guard must contain `{clause}`: {condition}");
    }
    assert!(
        job.contains("\n    needs: [validation, scope, build, area-ci, ci-gate]\n"),
        "the record waits for the whole run, whose artifacts it reads"
    );
}

/// The record reads exact-attempt GitHub facts and attempt-bound inputs, and
/// uploads under its attempt-bound name.
#[test]
fn post_merge_record_reads_the_exact_attempt_and_uploads_its_attempt_bound_record() {
    let job = post_merge_record_job();
    let steps = steps(&job);
    let write = step_named(&steps, "Write the run record").expect("the record is written");
    for fragment in [
        r#"gh api "repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT" \"#,
        "gh api --paginate --slurp",
        "/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100",
        "post_merge_report.py record write",
        "--scope-attempt \"$scope_attempt\"",
    ] {
        assert!(write.contains(fragment), "the writer step must contain `{fragment}`:\n{write}");
    }
    let admission = step_named(&steps, "Download the admission").expect("the admission is downloaded");
    assert!(admission.contains("name: ci-admission-${{ needs.validation.outputs.admission_attempt }}"));
    assert!(admission.contains("run-id: ${{ github.run_id }}"), "a retained admission is read run-wide");
    let plan = step_named(&steps, "Download the resolved execution plan").expect("the plan is downloaded");
    assert!(plan.contains("name: ${{ needs.scope.outputs.plan_artifact }}"));
    let current = step_named(&steps, "Download current-attempt slices and build statuses").expect("current artifacts");
    assert!(!current.contains("run-id:"), "current-attempt artifacts come from the in-run service");
    let overlay = step_named(&steps, "Overlay retained run-wide slices and build statuses").expect("retained artifacts");
    assert!(overlay.contains("if: github.run_attempt > 1") && overlay.contains("run-wide: \"true\""));
    for step in [admission, plan, current, overlay] {
        assert!(step.contains("continue-on-error: true"), "a missing input still produces a record:\n{step}");
    }
    let upload = step_named(&steps, "Upload the run record").expect("the record is uploaded");
    assert!(upload.contains("name: ci-post-merge-record-${{ github.run_attempt }}"));
    assert!(upload.contains("path: post-merge-record/post-merge-record.json"));
}

// --- pattern downloads: one directory per artifact ---------------------------

/// The shared action every pattern download goes through.
const DOWNLOAD_ARTIFACTS: &str = ".github/actions/download-artifacts";

/// The one direct `download-artifact` pattern download left: a distribution
/// run's `package` job needs every `build` matrix job, and the matrix is the
/// selection's target list, which `distribution.py` refuses unless it is the
/// package's whole list (four targets or more), so it always selects several
/// artifacts and the action gives each its directory.
const DIRECT_PATTERN_DOWNLOADS: &[(&str, &str)] =
    &[("distribute-binaries.yml", "Download every target's outputs")];

/// `(file, step)` for every step of every workflow.
fn workflow_steps() -> Vec<(String, String)> {
    workflow_files()
        .into_iter()
        .flat_map(|file| {
            let source = workflow(&file);
            jobs(&source)
                .into_iter()
                .flat_map(|job| steps(&job))
                .map(|step| (file.clone(), executable_lines(&step)))
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether `step` runs the shared download action.
fn uses_shared_download(step: &str) -> bool {
    step.lines().any(|line| {
        line.trim()
            .strip_prefix("uses: ")
            .is_some_and(|action| action.ends_with(DOWNLOAD_ARTIFACTS))
    })
}

fn step_input<'a>(step: &'a str, input: &str) -> Option<&'a str> {
    step.lines()
        .find_map(|line| line.trim().strip_prefix(&format!("{input}: ")))
        .map(|value| value.trim_matches(|c| c == '\'' || c == '"'))
}

/// `download-artifact` extracts a lone pattern match straight into `path`,
/// so a reader that finds an artifact by its directory name misses it. Every
/// pattern download therefore goes through the shared action, which places
/// zero, one, or many matches as `<path>/<name>/`; a new direct pattern
/// download fails here before it can drop a one-artifact run from a report.
#[test]
fn every_pattern_download_places_each_artifact_in_its_own_directory() {
    let mut shared = 0;
    let mut direct = Vec::new();
    for (file, step) in workflow_steps() {
        let name = step
            .lines()
            .next()
            .and_then(|line| line.trim().strip_prefix("- name: "))
            .unwrap_or("")
            .to_owned();
        if step.contains("uses: actions/download-artifact@") && step_input(&step, "pattern").is_some() {
            direct.push((file.clone(), name.clone()));
        }
        if uses_shared_download(&step) {
            shared += 1;
            assert!(
                step.contains(&format!("uses: ./{DOWNLOAD_ARTIFACTS}\n"))
                    || step.contains(&format!("uses: ./record-tools/{DOWNLOAD_ARTIFACTS}\n")),
                "{file} `{name}` must use the action from a checkout of this repository"
            );
            assert!(
                step_input(&step, "pattern").is_some() && step_input(&step, "path").is_some(),
                "{file} `{name}` must name its pattern and destination"
            );
        }
    }
    let allowed: Vec<(String, String)> = DIRECT_PATTERN_DOWNLOADS
        .iter()
        .map(|(file, name)| ((*file).to_owned(), (*name).to_owned()))
        .collect();
    assert_eq!(
        allowed, direct,
        "a pattern download must go through ./{DOWNLOAD_ARTIFACTS}, not download-artifact itself"
    );
    assert!(shared >= 5, "the report, record, and audit downloads must all be found, got {shared}");
    let targets = read("scripts/ci/distribution.py");
    assert!(
        targets.contains("if fields.strings([\"targets\"], allow_empty=False) != list(package_targets(package)):"),
        "the exempt distribution download relies on a selection naming every target of its package"
    );
}

/// An in-run use names a key no other call shares, because the key names the
/// anchor artifact the job uploads; a run-wide use reads through the REST API
/// and so runs in a job that holds `actions: read`.
#[test]
fn each_shared_download_has_a_unique_anchor_or_reads_run_wide_with_actions_read() {
    let mut keys = Vec::new();
    for file in workflow_files() {
        let source = workflow(&file);
        for job in jobs(&source) {
            for step in steps(&job).iter().map(|step| executable_lines(step)) {
                if !uses_shared_download(&step) {
                    continue;
                }
                if step_input(&step, "run-wide") == Some("true") {
                    assert!(
                        job_permissions(&job).contains(&("actions".to_owned(), "read".to_owned())),
                        "{file}: a run-wide download needs `actions: read`:\n{job}"
                    );
                    assert!(step_input(&step, "key").is_none(), "{file}: a run-wide download uploads no anchor");
                } else {
                    let key = step_input(&step, "key")
                        .unwrap_or_else(|| panic!("{file}: an in-run download needs a key:\n{step}"));
                    keys.push(key.to_owned());
                }
            }
        }
    }
    let mut unique = keys.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(keys.len(), unique.len(), "anchor keys must not repeat: {keys:?}");
    assert!(
        keys.iter().any(|key| key.contains("${{ inputs.slug }}")),
        "every area's audit runs the same step, so its key must carry the area slug: {keys:?}"
    );
}

/// The action's in-run form uploads its anchor before the download, widens
/// the pattern by exactly that anchor, downloads into a staging directory of
/// its own, and only then places the artifacts; its run-wide form never
/// hands `run-id` to `download-artifact`, whose lone match would flatten.
#[test]
fn the_shared_download_action_anchors_then_normalizes() {
    let action = read(&format!("{DOWNLOAD_ARTIFACTS}/action.yml"));
    let position = |needle: &str| {
        action
            .find(needle)
            .unwrap_or_else(|| panic!("the action must contain `{needle}`"))
    };
    let anchor = position("artifact_dirs.py\" anchor");
    let upload = position("uses: actions/upload-artifact@");
    let download = position("uses: actions/download-artifact@");
    let listed = position("artifact_dirs.py\" listed");
    let normalize = position("artifact_dirs.py\" normalize");
    assert!(
        anchor < upload && upload < download && download < listed && listed < normalize,
        "anchor, upload, download, check the listing, normalize"
    );
    let again = action
        .split("    - name: ")
        .find(|step| step.starts_with("Download again after a stale listing\n"))
        .expect("the second download");
    assert!(again.contains("if: inputs.run-wide != 'true' && steps.listing.outputs.listed != 'true'"));
    for fragment in [
        "ANCHOR: ci-download-anchor-${{ inputs.key }}-${{ github.run_attempt }}",
        "name: ${{ steps.anchor.outputs.name }}",
        "pattern: ${{ steps.anchor.outputs.pattern }}",
        "path: ${{ steps.anchor.outputs.download }}",
        "merge-multiple: false",
        "--download \"$DOWNLOAD\" --anchor \"$ANCHOR\" --dest \"$DEST\"",
        "artifact_dirs.py\" fetch",
        "GH_TOKEN: ${{ inputs.github-token }}",
    ] {
        assert!(action.contains(fragment), "the action must contain `{fragment}`");
    }
    assert!(!action.contains("run-id:"), "the run-wide form is `fetch`, never download-artifact's `run-id`");
    assert_eq!(2, action.matches("uses: actions/download-artifact@").count(), "the download and its one retry");
    let record = executable_lines(&job_block("ci.yml", "  post-merge-record:"));
    assert!(
        record.contains("            .github/actions/download-artifacts\n"),
        "the record's sparse checkout must carry the action it uses"
    );
}

// ---------------------------------------------------------------------------
// OS failure reports: the trusted reporter workflow
// ---------------------------------------------------------------------------

/// The script of a step's `run: |` block, empty for an action step.
fn run_script(step: &str) -> String {
    step.split_once("        run: |\n").map(|(_, script)| script.to_owned()).unwrap_or_default()
}

/// The reporter wakes on every completion of `Evidence ingestion` and on a
/// dispatch with exactly `mode`, `environment`, `head`, and `closed_pr`; it
/// runs one serialized lane with no default token scope, executes only the
/// default branch's code, and hands event data to scripts only through
/// `env:` and the event file.
#[test]
fn os_failure_reports_runs_only_trusted_default_branch_code() {
    const FILE: &str = "os-failure-reports.yml";
    let source = workflow(FILE);
    let on = source
        .split_once("\non:\n")
        .and_then(|(_, rest)| rest.split_once("\npermissions:"))
        .expect("os-failure-reports.yml declares `on:` before `permissions:`")
        .0;
    let triggers: Vec<&str> = on
        .lines()
        .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
        .filter(|line| !line.trim_start().starts_with("description:"))
        .collect();
    assert_eq!(
        triggers,
        [
            "  workflow_run:",
            r#"    workflows: ["Evidence ingestion"]"#,
            "    types:",
            "      - completed",
            "  workflow_dispatch:",
            "    inputs:",
            "      mode:",
            "        required: true",
            "        default: preview",
            "        type: choice",
            "        options:",
            "          - preview",
            "          - reconcile",
            "          - resume",
            "      environment:",
            "        required: true",
            "        default: all",
            "        type: choice",
            "        options:",
            "          - all",
            "          - windows-latest",
            "          - wsl2-ubuntu",
            "      head:",
            "        required: false",
            "        type: string",
            "      closed_pr:",
            "        required: false",
            "        type: string",
        ],
        "any ingestion conclusion wakes the reporter; dispatch inputs are fixed"
    );
    assert!(
        workflow("evidence-ingest.yml").starts_with("name: Evidence ingestion\n"),
        "the reporter listens to the workflow titled `Evidence ingestion`"
    );
    let preamble = source.split_once("\njobs:\n").expect("jobs").0;
    assert!(preamble.contains("\npermissions: {}\n"), "the default token holds no scope");
    assert!(
        preamble.contains("\nconcurrency:\n  group: os-failure-reports\n  cancel-in-progress: false\n  queue: max\n"),
        "one lane for every invocation, never cancelled, pending requests retained"
    );
    assert_eq!(jobs(&source).iter().map(|block| job_id(block)).collect::<Vec<_>>(), ["evaluate", "publish"]);

    let condition = job_condition(&named_job(FILE, "evaluate"));
    for required in [
        "github.repository == 'yankeeinlondon/rusty-biscuit'",
        "github.event_name == 'workflow_dispatch' && github.ref == 'refs/heads/main'",
        "github.event.workflow_run.head_repository.full_name == github.repository",
        "github.event.workflow_run.repository.full_name == github.repository",
        "github.event.workflow_run.path == '.github/workflows/evidence-ingest.yml'",
    ] {
        assert!(condition.contains(required), "evaluate must require `{required}`: {condition}");
    }
    assert!(!condition.contains("conclusion"), "a failed or cancelled ingestion is still reported: {condition}");

    let executable = executable_lines(&source);
    let uses: Vec<&str> = executable
        .lines()
        .filter_map(|line| line.trim().trim_start_matches("- ").strip_prefix("uses: "))
        .map(str::trim)
        .collect();
    for used in &uses {
        assert!(
            [
                "actions/checkout@v5",
                "actions/upload-artifact@v6",
                "actions/download-artifact@v7",
                "actions/create-github-app-token@v2",
                "./.github/actions/setup-evidence-client",
            ]
            .contains(used),
            "{FILE} uses `{used}`; only pinned actions and default-branch definitions may run"
        );
    }
    for block in jobs(&source) {
        let checkouts: Vec<String> =
            steps(&block).into_iter().filter(|step| step.contains("uses: actions/checkout@")).collect();
        assert_eq!(checkouts.len(), 1, "`{}` checks out once", job_id(&block));
        for required in [
            "\n          ref: ${{ github.event.repository.default_branch }}\n",
            "\n          fetch-depth: 0\n",
            "\n          persist-credentials: false\n",
        ] {
            assert!(checkouts[0].contains(required), "`{}` checkout must set `{}`", job_id(&block), required.trim());
        }
        for step in steps(&block) {
            assert!(!run_script(&step).contains("${{"), "event data reaches a script only through env:\n{step}");
        }
    }
    for forbidden in [
        "inputs.head",
        "inputs.closed_pr",
        "inputs.environment",
        "workflow_run.head_sha",
        "workflow_run.head_branch",
        "pull_request_target",
        "cargo install",
        "pip install",
    ] {
        assert!(!executable.contains(forbidden), "{FILE} must not expand or run `{forbidden}`; the CLI reads the event file");
    }
}

/// Exact per-job scopes: evaluation reads, publication adds only
/// `pull-requests: write` for the marked comment. No job deploys to
/// `evidence-operator` or names the bucket's writer credential; the App's
/// private key reaches the token step alone.
#[test]
fn os_failure_reports_scopes_each_credential_to_its_step() {
    const FILE: &str = "os-failure-reports.yml";
    let evaluate = named_job(FILE, "evaluate");
    assert!(
        evaluate.contains("\n    permissions:\n      actions: read\n      contents: read\n      pull-requests: read\n    outputs:\n"),
        "evaluate reads runs, contents, and pull requests only:\n{evaluate}"
    );
    let publish = named_job(FILE, "publish");
    assert!(
        publish.contains("\n    permissions:\n      actions: read\n      contents: read\n      pull-requests: write\n    steps:\n"),
        "publish writes pull requests (the marked comment) and nothing else:\n{publish}"
    );
    for block in jobs(&workflow(FILE)) {
        let id = job_id(&block);
        assert!(!block.contains("environment:"), "`{id}` must not deploy to an environment");
        assert!(!holds_the_writer_credential(&executable_lines(&block)), "`{id}` must not hold the writer credential");
        for line in executable_lines(&block).lines().filter(|line| line.contains("secrets.")) {
            assert!(
                line.contains("secrets.EVIDENCE_R2_READ_") || line.contains("secrets.OS_FAILURE_REPORTS_APP_PRIVATE_KEY"),
                "`{id}` names an unexpected secret: {line}"
            );
        }
    }
    let key_holders: Vec<String> = steps(&publish)
        .into_iter()
        .filter(|step| step.contains("OS_FAILURE_REPORTS_APP_PRIVATE_KEY"))
        .collect();
    assert_eq!(key_holders.len(), 1);
    assert!(key_holders[0].contains("uses: actions/create-github-app-token@"), "{}", key_holders[0]);
    let token_holders: Vec<String> = steps(&publish)
        .into_iter()
        .filter(|step| step.contains("steps.app-token.outputs.token"))
        .collect();
    assert_eq!(token_holders.len(), 1, "the App token reaches one step");
    assert!(
        token_holders[0].contains("OS_FAILURE_REPORTS_APP_TOKEN: ${{ steps.app-token.outputs.token }}")
            && token_holders[0].contains("evidence-client failure-report publish"),
        "only the publish step holds the App token:\n{}",
        token_holders[0]
    );
    assert!(!executable_lines(&evaluate).contains("app-token"), "evaluation never mints a token");
}

/// Evaluation stops before any store read under a `notes` or `paused`
/// authority, runs only under a client that advertises the proposal format,
/// summarizes every evaluation, and keeps the artifact even when evaluation
/// fails, so failed sources stay visible without a publication job.
#[test]
fn os_failure_reports_evaluates_behind_the_authority_and_compatibility_gates() {
    const FILE: &str = "os-failure-reports.yml";
    let evaluate = named_job(FILE, "evaluate");
    let all = steps(&evaluate);
    let authority = step_with_id(&all, "authority").expect("the authority step");
    assert!(
        authority.contains("python3 scripts/ci/evidence_client.py authority")
            && authority.contains("notes|paused|r2) ;;")
            && authority.contains(">>\"$GITHUB_STEP_SUMMARY\""),
        "the authority is read and a non-r2 authority is summarized:\n{authority}"
    );
    let run = step_with_id(&all, "evaluate").expect("the evaluate step");
    assert!(run.contains("if: steps.authority.outputs.authority == 'r2'"), "nothing is read under notes or paused");
    let script = run_script(run);
    assert!(
        script.contains("jq -e '.introduced.ci_failure_report_proposal == 1'")
            && script.contains("::notice title=OS failure reports not evaluated::"),
        "an older pin is named and skipped:\n{script}"
    );
    assert!(
        script.contains(r#"evidence-client failure-report evaluate --event-file "$GITHUB_EVENT_PATH" --repo ."#)
            && script.contains(r#"--out "$RUNNER_TEMP/failure-report""#),
        "the trusted entry point reads the event file:\n{script}"
    );
    assert!(
        script.contains(r#"cat "$RUNNER_TEMP/failure-report/summary.md" >>"$GITHUB_STEP_SUMMARY""#)
            && script.contains(r#"exit "$status""#),
        "the summary is kept whatever evaluation concluded:\n{script}"
    );
    let proposal = step_with_id(&all, "proposal").expect("the proposal output step");
    assert!(proposal.contains("if: ${{ !cancelled() }}") && proposal.contains("failure-report/proposal.json"));
    assert!(evaluate.contains("\n      proposal: ${{ steps.proposal.outputs.proposal }}\n"));
    let keep = all
        .iter()
        .find(|step| step.contains("uses: actions/upload-artifact@"))
        .expect("the artifact is kept");
    for required in [
        "if: ${{ !cancelled() }}",
        "name: os-failure-report-${{ github.run_attempt }}",
        "path: ${{ runner.temp }}/failure-report",
        "retention-days: 30",
    ] {
        assert!(keep.contains(required), "the artifact step must contain `{required}`:\n{keep}");
    }
}

/// Publication follows only a proposal from a non-preview run, reads this
/// run's exact artifact, and mints the App token only after
/// `check-publication` passes. A disabled reporter (the client's exit 3) is a
/// read-only evaluation; every other refusal, a disabled resume included,
/// fails.
#[test]
fn os_failure_reports_mints_the_app_token_only_after_check_publication() {
    const FILE: &str = "os-failure-reports.yml";
    let publish = named_job(FILE, "publish");
    assert!(publish.contains("\n    needs: evaluate\n"));
    let condition = job_condition(&publish);
    assert!(
        condition.contains("needs.evaluate.outputs.proposal == 'true'")
            && condition.contains("(github.event_name == 'workflow_run' || inputs.mode != 'preview')"),
        "a preview never reaches publication: {condition}"
    );
    let all = steps(&publish);
    let position = |needle: &str| {
        all.iter()
            .position(|step| step.contains(needle))
            .unwrap_or_else(|| panic!("publish must have a step containing `{needle}`"))
    };
    let download = position("uses: actions/download-artifact@");
    let check = position("evidence-client failure-report check-publication");
    let mint = position("uses: actions/create-github-app-token@");
    let write = position("evidence-client failure-report publish");
    assert!(download < check && check < mint && mint < write, "download, check, mint, publish");

    let fetched = &all[download];
    assert!(
        fetched.contains("name: os-failure-report-${{ github.run_attempt }}") && !fetched.contains("run-id:") && !fetched.contains("pattern:"),
        "only this run's exact artifact is read:\n{fetched}"
    );
    let gate = &all[check];
    let script = run_script(gate);
    for required in [
        "OS_FAILURE_REPORTS_ENABLED: ${{ vars.OS_FAILURE_REPORTS_ENABLED }}",
        "EVIDENCE_R2_READ_ENDPOINT: ${{ secrets.EVIDENCE_R2_READ_ENDPOINT }}",
        "jq -e '.introduced.ci_failure_report_state == 1'",
        r#"--proposal "$RUNNER_TEMP/failure-report/proposal.json""#,
        r#"if [[ "$status" -eq 3 ]]; then"#,
        "publication is disabled; this run is a read-only evaluation",
    ] {
        assert!(gate.contains(required), "check-publication must contain `{required}`:\n{gate}");
    }
    assert!(!gate.contains("MODE"), "the client, not the script, decides that a resume is never disabled:\n{gate}");
    let disabled = script.find("publication is disabled").expect("disabled branch");
    assert!(
        script[..disabled].contains(r#"echo "ready=true" >>"$GITHUB_OUTPUT""#) && script.trim_end().ends_with(r#"exit "$status""#),
        "only a passing check sets ready, and any other refusal (a disabled resume included) fails:\n{script}"
    );
    let token = &all[mint];
    for required in [
        "if: steps.check.outputs.ready == 'true'",
        "app-id: ${{ vars.OS_FAILURE_REPORTS_APP_ID }}",
        "private-key: ${{ secrets.OS_FAILURE_REPORTS_APP_PRIVATE_KEY }}",
        "repositories: ${{ github.event.repository.name }}",
        "permission-contents: write",
        "permission-pull-requests: write",
    ] {
        assert!(token.contains(required), "the App token step must contain `{required}`:\n{token}");
    }
    let publishing = &all[write];
    for required in [
        "if: steps.check.outputs.ready == 'true'",
        "GITHUB_TOKEN: ${{ github.token }}",
        "OS_FAILURE_REPORTS_BOT_LOGIN: ${{ vars.OS_FAILURE_REPORTS_BOT_LOGIN }}",
        r#"evidence-client failure-report publish \"#,
        r#">>"$GITHUB_STEP_SUMMARY""#,
    ] {
        assert!(publishing.contains(required), "the publish step must contain `{required}`:\n{publishing}");
    }
}

// ---------------------------------------------------------------------------
// The planner cutover: one Rust planner, no scope-note transport
// ---------------------------------------------------------------------------

/// The value of a job's own `runs-on:` key.
fn job_runs_on(block: &str) -> Option<String> {
    block
        .lines()
        .find_map(|line| line.strip_prefix("    runs-on: "))
        .map(|value| value.trim().to_owned())
}

/// No workflow or composite action runs the Python planner, and none reads
/// the retired scope receipt: the only spelling of `refs/notes/ci-local/scope`
/// left is the exclusion that keeps a wildcard notes fetch from carrying it.
#[test]
fn no_workflow_runs_the_python_planner_or_the_scope_note_transport() {
    let mut sources: Vec<(String, String)> =
        workflow_files().into_iter().map(|file| (file.clone(), workflow(&file))).collect();
    for entry in fs::read_dir(repo_root().join(".github/actions")).expect("the actions directory is readable") {
        let action = entry.expect("an action entry").path().join("action.yml");
        if action.is_file() {
            let relative = action.strip_prefix(repo_root()).unwrap().to_string_lossy().replace('\\', "/");
            sources.push((relative.clone(), read(&relative)));
        }
    }
    assert!(sources.len() > 20, "every workflow and action is read, got {}", sources.len());
    for (file, source) in &sources {
        let executable = executable_lines(source);
        assert!(!executable.contains("affected_scope.py"), "{file} must not run the Python planner");
        for (index, _) in executable.match_indices("refs/notes/ci-local/scope") {
            assert!(
                index > 0 && &executable[index - 1..index] == "^",
                "{file} names the retired scope-receipt ref other than as a fetch exclusion"
            );
        }
        assert!(!executable.contains("scope-verify"), "{file} must not verify a scope receipt");
    }
    // The run's own notes fetch is a wildcard, so it states the exclusion.
    let fetch = scope_step("Fetch local test evidence");
    assert!(
        fetch.contains(r#"git fetch origin '+refs/notes/ci-local/*:refs/notes/ci-local/*' '^refs/notes/ci-local/scope'"#),
        "the scope job's notes fetch must exclude the retired scope receipt:\n{fetch}"
    );
}

/// The Python planner and its helpers are gone, not merely unused: no
/// workflow, hook, recipe, or retained Python module can reach them, because
/// the files do not exist and nothing under `scripts/ci` imports them.
#[test]
fn the_python_planner_and_its_helpers_are_retired() {
    let root = repo_root();
    for retired in [
        root.join("scripts/ci/affected_scope.py"),
        root.join("scripts/ci/test_affected_scope.py"),
        root.join("scripts/ci/test_inputs.py"),
        root.join("scripts/ci/build_key.py"),
        root.join("scripts/ci/test_build_key.py"),
        root.join("scripts/ci/fixtures/pre-push/affected_scope_stub.py"),
    ] {
        assert!(!retired.exists(), "{} is retired and must stay deleted", retired.display());
    }
    for entry in fs::read_dir(root.join("scripts/ci")).expect("read scripts/ci") {
        let path = entry.expect("scripts/ci entry").path();
        if path.extension().is_none_or(|extension| extension != "py") {
            continue;
        }
        let source = fs::read_to_string(&path).expect("read a scripts/ci module");
        for line in source.lines().map(str::trim_start) {
            for module in ["affected_scope", "build_key", "test_inputs"] {
                assert!(
                    !(line.starts_with(&format!("import {module}")) || line.starts_with(&format!("from {module} "))),
                    "{} imports the retired `{module}`: `{line}`",
                    path.display()
                );
            }
        }
    }
    let mut recipes = vec![fs::read_to_string(repo_root().join("justfile")).expect("read the root justfile")];
    for entry in fs::read_dir(root.join("just")).expect("read just/") {
        let path = entry.expect("just/ entry").path();
        if path.extension().is_some_and(|extension| extension == "just") {
            recipes.push(fs::read_to_string(&path).expect("read a just module"));
        }
    }
    for entry in fs::read_dir(root.join(".githooks")).expect("read .githooks") {
        recipes.push(fs::read_to_string(entry.expect("a hook").path()).unwrap_or_default());
    }
    for source in &recipes {
        let executable = executable_lines(source);
        assert!(!executable.contains("affected_scope.py"), "a recipe or hook still runs the Python planner");
        assert!(!executable.contains("build_key.py"), "a recipe or hook still runs the retired key helper");
    }
}

/// Every job that runs `ci-planner` gets it from one of three places, and a
/// candidate can choose none of them: the asset `main`'s pin names, installed
/// by `setup-ci-planner` from a checkout of `main` (while `main` has no pin
/// file, the scope job builds this revision's own); `scripts/ci/ci-planner.sh`,
/// which builds this revision's own planner; or, for the area-drift contract
/// alone, the planner the job builds from the tree it checks. No job runs a
/// `ci-planner` it found on `PATH`.
#[test]
fn every_planner_run_installs_a_trusted_planner_or_uses_the_launcher() {
    let mut planner_jobs = Vec::new();
    for file in workflow_files() {
        for job in jobs(&workflow(&file)) {
            let executable = executable_lines(&job);
            let runs_planner = executable.contains("BISCUIT_CI_PLANNER")
                || executable.contains("ci-planner.sh")
                || executable.contains("setup-ci-planner");
            if !runs_planner {
                continue;
            }
            let id = job_id(&job);
            planner_jobs.push(format!("{file}:{id}"));
            assert!(
                !executable.lines().any(|line| line.trim_start().starts_with("ci-planner ")),
                "{file} `{id}` must not run a `ci-planner` from PATH"
            );
            let job_steps = steps(&job);
            if executable.contains("uses: ./planner-trusted/.github/actions/setup-ci-planner") {
                let checkout = job_steps
                    .iter()
                    .find(|step| step.contains("path: planner-trusted"))
                    .unwrap_or_else(|| panic!("{file} `{id}` installs from a `planner-trusted` checkout it never makes"));
                assert!(
                    checkout.contains("ref: refs/heads/main") && checkout.contains("persist-credentials: false"),
                    "{file} `{id}`: the planner's pin and action come from `main`:\n{checkout}"
                );
            } else if executable.contains("uses: ./.github/actions/setup-ci-planner") {
                // The job's own checkout is `main`: the protected release job
                // checks out the default branch, and `promote` runs only on the
                // scoped modes, whose admitted head is `main`'s tip.
                match (file.as_str(), id.as_str()) {
                    ("release-publication.yml", "publish") => assert!(
                        executable.contains("ref: ${{ github.event.repository.default_branch }}"),
                        "the release job installs the planner from its default-branch checkout"
                    ),
                    ("ci.yml", "promote") => assert!(
                        job_condition(&job).contains("needs.validation.outputs.mode == 'push' || needs.validation.outputs.mode == 'recheck'"),
                        "promote installs from its checkout only on the modes that admit main's tip"
                    ),
                    _ => panic!(
                        "{file} `{id}` installs the planner from its own checkout; install it from a \
                         `refs/heads/main` checkout (`planner-trusted`) instead"
                    ),
                }
            } else if executable.contains("bash scripts/ci/ci-planner.sh ") {
                assert!(
                    !executable.contains("\"$BISCUIT_CI_PLANNER\""),
                    "{file} `{id}` runs the launcher, never a planner the job did not install"
                );
            } else {
                assert!(
                    executable.contains("cargo build --locked --release -p sniff-detection-cli -p ci-planner-cli")
                        && executable.contains(r#"export BISCUIT_CI_PLANNER="${GITHUB_WORKSPACE}/target/release/ci-planner""#)
                        && executable.contains("test_resolved_plan.py AreaGroupingTests"),
                    "{file} `{id}` runs a planner it neither installed from main's pin nor launched \
                     through scripts/ci/ci-planner.sh"
                );
            }
        }
    }
    planner_jobs.sort();
    assert_eq!(
        planner_jobs,
        [
            "area-drift.yml:sniff-area-drift",
            "ci.yml:area-drift",
            "ci.yml:promote",
            "ci.yml:scope",
            "evidence-client-bootstrap.yml:verify",
            "release-publication.yml:publish",
        ],
        "a new planner caller must be classified here"
    );
}

/// The prebuilt planner has no Windows asset and its setup action refuses a
/// Windows runner, so it is installed only on a job whose runner is a literal
/// Linux or macOS label: never a matrix expression that could resolve to a
/// native Windows runner.
#[test]
fn no_native_windows_job_installs_the_prebuilt_planner() {
    let mut installs = 0;
    for file in workflow_files() {
        for job in jobs(&workflow(&file)) {
            if !executable_lines(&job).contains("/.github/actions/setup-ci-planner") {
                continue;
            }
            installs += 1;
            let id = job_id(&job);
            let runner = job_runs_on(&job).unwrap_or_else(|| panic!("{file} `{id}` names its runner"));
            assert!(
                runner.starts_with("ubuntu-") || runner.starts_with("macos-"),
                "{file} `{id}` installs the prebuilt planner on `{runner}`; only a literal Linux \
                 or macOS runner may"
            );
        }
    }
    assert_eq!(installs, 3, "the scope, promote, and release jobs install the pinned planner");
    let action = read(".github/actions/setup-ci-planner/action.yml");
    assert!(!action.contains("windows-latest"), "the setup action declares no Windows asset");
}

/// The trusted run's selection handoff leaves only a `push` run on r2 whose
/// writes are allowed: a re-check, a pull request, and a full dispatch upload
/// no `ci-pristine-selection-` artifact.
#[test]
fn the_scope_job_hands_over_its_pristine_selection_only_on_push() {
    let calculate = executable_lines(&scope_step("Calculate package and area scope"));
    let handoff = calculate.find("pristine_selection=true").expect("the handoff decision");
    let guard = calculate[..handoff].rfind("\n          if ").expect("the handoff is guarded");
    assert_eq!(
        calculate[guard..].lines().nth(1).map(str::trim),
        Some(
            r#"if [[ "$MODE" == "push" && "$AUTHORITY" == "r2" && "${EVIDENCE_WRITES:-}" == "true" && -s selection-claim.json ]]; then"#
        ),
        "only a push on r2 with writes hands over its selection"
    );
    assert_eq!(1, calculate.matches("pristine_selection=true").count());
    let upload = scope_step("Upload the pristine selection");
    assert_eq!(step_condition(&upload), "steps.scope.outputs.pristine_selection == 'true'");
    assert!(upload.contains("name: ci-pristine-selection-${{ github.run_attempt }}"));
    assert!(upload.contains("continue-on-error: true"), "a failed handoff never fails the plan");
    for file in workflow_files() {
        let uploads = executable_lines(&workflow(&file)).matches("name: ci-pristine-selection-").count();
        assert_eq!(uploads, usize::from(file == "ci.yml"), "{file}: the scope job is the one uploader");
    }
}

// ---------------------------------------------------------------------------
// The Bash-only route: a companion-only row (`cargo_work` empty) runs its
// registered maintenance check with no Cargo work at all, and a mixed row runs
// both components before one completion verdict.
// ---------------------------------------------------------------------------

const CARGO_WORK: &str = "steps.cell.outputs.cargo_work == 'true'";
const CONSUMES_ARCHIVE: &str = "steps.cell.outputs.consumes_archive == 'true'";
const REQUIRES_NEXTEST: &str = "steps.cell.outputs.requires_nextest == 'true'";

/// The named step of `all`, or a panic naming the job it is missing from.
fn required_step<'a>(all: &'a [String], context: &str, name: &str) -> &'a String {
    step_named(all, name).unwrap_or_else(|| panic!("{context} must define `{name}`"))
}

/// Each `(step, gate)` pair: the step runs only under that projected output.
#[track_caller]
fn assert_gated(all: &[String], context: &str, gated: &[(&str, &str)]) {
    for (name, gate) in gated {
        let condition = step_condition(required_step(all, context, name));
        assert!(
            condition.contains(gate),
            "{context}: `{name}` must run only where the contract says `{gate}`, found `if: {condition}`"
        );
    }
}

#[test]
fn a_bash_only_test_row_skips_every_cargo_step() {
    let all = steps(&job_block("_package-ci.yml", "  test:"));
    let context = "_package-ci.yml test";
    assert_gated(
        &all,
        context,
        &[
            ("Set up the pinned Rust toolchain", "steps.cell.outputs.requires_toolchain == 'true'"),
            ("Install native prerequisites", CARGO_WORK),
            ("Install cargo-nextest", REQUIRES_NEXTEST),
            ("Download this cell's build status", CONSUMES_ARCHIVE),
            ("Check this cell's build status", CONSUMES_ARCHIVE),
            ("Mark the build transfer start", CONSUMES_ARCHIVE),
            ("Download this cell's build", CONSUMES_ARCHIVE),
            ("Verify this cell's build", CONSUMES_ARCHIVE),
            ("Provision the verified build sidecars", CONSUMES_ARCHIVE),
            ("List this cell's expected tests", CARGO_WORK),
            ("Run planned tests", CARGO_WORK),
        ],
    );
    // What a Bash-only row still runs: checkout, the plan, its contract, and
    // the companion runner, none of them gated on Cargo work.
    for name in [
        "Download the resolved execution plan",
        "Resolve this cell's execution contract",
        "Run companion test suites",
    ] {
        let condition = step_condition(required_step(&all, context, name));
        assert!(
            !condition.contains("cargo_work"),
            "{context}: `{name}` serves both routes: `if: {condition}`"
        );
    }
    let companion = required_step(&all, context, "Run companion test suites");
    assert!(
        companion.contains("BISCUIT_REQUIRE_CARGO: ${{ steps.cell.outputs.cargo_work == 'true' && '1' || '' }}"),
        "a Bash-only row provisions no Cargo, so it must not declare one present"
    );
}

#[test]
fn a_bash_only_lint_row_installs_no_rust_toolchain_and_a_guard_row_keeps_nextest() {
    let all = steps(&job_block("_package-ci.yml", "  lint:"));
    let context = "_package-ci.yml lint";
    assert_gated(
        &all,
        context,
        &[
            ("Install native prerequisites", CARGO_WORK),
            ("Set up the pinned Rust toolchain", CARGO_WORK),
            ("Install cargo-nextest (archive-path guard)", REQUIRES_NEXTEST),
            ("Lint source", "steps.cell.outputs.companions_only != 'true'"),
        ],
    );
    let cache = all
        .iter()
        .find(|step| step.contains("uses: Swatinem/rust-cache@v2"))
        .expect("the lint job restores its Cargo cache");
    assert!(
        step_condition(cache).contains(CARGO_WORK),
        "{context}: a Bash-only row restores no Cargo cache"
    );
    let capture = required_step(&all, context, "Begin this cell's attempt capture");
    assert!(
        run_script(capture).contains(r#"if [[ "$CARGO_WORK" != true ]]; then given+=(--tools-only); fi"#),
        "{context}: a Bash-only capture observes no compiler"
    );
}

#[test]
fn the_companion_runner_stages_maintenance_results_under_the_junit_root() {
    for (header, name) in [("  test:", "Run companion test suites"), ("  lint:", "Run companion lint suites")] {
        let all = steps(&job_block("_package-ci.yml", header));
        let step = required_step(&all, header, name);
        assert!(
            step.contains("MAINTENANCE: ${{ steps.cell.outputs.maintenance }}")
                && run_script(step).contains("stage=(--stage target/nextest/ci-reports)")
                && run_script(step).contains(r#"${stage[@]+"${stage[@]}"}"#),
            "{header}: a maintenance attachment stages its case results under the JUnit root"
        );
    }
    // The lint job uploads that root under the cell's JUnit name, where the
    // rollup looks for the staged result, and validates it in place.
    let lint = steps(&job_block("_package-ci.yml", "  lint:"));
    let upload = required_step(&lint, "lint", "Upload the staged companion reports");
    assert!(upload.contains("name: ${{ steps.cell.outputs.junit_artifact }}"));
    assert!(run_script(required_step(&lint, "lint", "Verify all expected results reported"))
        .contains("--artifacts target/nextest/ci-reports"));

    let wsl = steps(&job_block("_wsl-ci.yml", "  wsl:"));
    let step = required_step(&wsl, "_wsl-ci.yml wsl", "Run companion suites in the guest");
    let script = run_script(step);
    assert!(step.contains("shell: wsl-bash {0}"), "the guest's companions run in the guest");
    assert!(
        script.contains("exec runuser -u biscuit --"),
        "the guest's companions run as the unprivileged user, as the archive gate does"
    );
    assert!(
        script.contains(r#"stage=(--stage "$guest_root/target/nextest/ci-reports")"#)
            && script.contains("--plan '${{ env.GUEST_BUILD }}/resolved-plan.json'")
            && script.contains("--environment wsl2-ubuntu"),
        "the guest stages its results under the guest's JUnit root, from the admitted plan"
    );
    assert!(
        step_condition(step).contains("!cancelled()") && !step_condition(step).contains("cargo_work"),
        "the guest's companions run on both routes, whatever the archive gate did"
    );
    let position = |name: &str| {
        wsl.iter()
            .position(|step| step.starts_with(&format!("      - name: {name}\n")))
            .unwrap_or_else(|| panic!("_wsl-ci.yml must define `{name}`"))
    };
    assert!(
        position("Run Level 1 tests from the archive") < position("Run companion suites in the guest")
            && position("Run companion suites in the guest") < position("Stage the JUnit reports for upload"),
        "both components are staged before the reports cross back to the host"
    );
}

#[test]
fn both_routes_publish_status_and_completion_and_fold_each_component() {
    for (file, header, gate) in [("_package-ci.yml", "  test:", "GATE"), ("_wsl-ci.yml", "  wsl:", "L1")] {
        let all = steps(&job_block(file, header));
        let context = format!("{file}{}", header.trim_end_matches(':'));
        let status = required_step(&all, &context, "Record producer status");
        assert_eq!(step_condition(status), "${{ always() }}", "{context}: the status records both routes");
        let script = run_script(status);
        assert!(
            script.contains(&format!(r#"[ "${gate}" = "failure" ] || [ "$COMPANION" = "failure" ]"#)),
            "{context}: a mixed row fails when either component fails"
        );
        assert!(
            script.contains(r#"[ "$CARGO_WORK" != true ] && [ "$COMPANION" != "success" ]"#),
            "{context}: a Bash-only row passes only on its companions' success"
        );
        for name in ["Upload producer status", "Verify all expected results reported", "Upload this cell's completion record"] {
            let condition = step_condition(required_step(&all, &context, name));
            assert!(
                !condition.contains("cargo_work") && !condition.contains("consumes_archive"),
                "{context}: `{name}` is armed for both routes: `if: {condition}`"
            );
        }
        let completion = run_script(required_step(&all, &context, "Verify all expected results reported"));
        assert!(
            completion.contains(r#"${expected[@]+"${expected[@]}"}"#) && !completion.contains("    --expected-manifest"),
            "{context}: the nextest listing is required exactly when the row ran Cargo work"
        );
        for observation in all.iter().filter(|step| step.contains("--gate-outcome \"$GATE_OUTCOME\"")) {
            assert!(
                observation.contains("cargo_work == 'true' &&") && observation.contains("|| steps.companion.outcome }}"),
                "{context}: a Bash-only row's observation reports its companion step as the gate:\n{observation}"
            );
        }
    }
}

#[test]
fn a_bash_only_row_reports_its_bootstrap_apart_from_its_suites() {
    for (file, header) in [("_package-ci.yml", "  test:"), ("_package-ci.yml", "  lint:"), ("_wsl-ci.yml", "  wsl:")] {
        let job = job_block(file, header);
        let all = steps(&job);
        let mark = required_step(&all, header, "Mark the bootstrap start");
        assert!(
            step_condition(mark).is_empty() && mark.contains("id: bootstrap"),
            "{file}{header}: the bootstrap clock starts on every event"
        );
        let status = run_script(required_step(&all, header, "Record producer status"));
        for field in ["bootstrap_seconds", "companion_seconds"] {
            assert!(status.contains(field), "{file}{header}: the status must report `{field}`");
        }
    }
}

#[test]
fn the_wsl_leg_conditions_its_archive_setup_on_projected_need() {
    let all = steps(&job_block("_wsl-ci.yml", "  wsl:"));
    let context = "_wsl-ci.yml wsl";
    assert_gated(
        &all,
        context,
        &[
            ("Download this cell's build status", CONSUMES_ARCHIVE),
            ("Check this cell's build status", CONSUMES_ARCHIVE),
            ("Mark the build transfer start", CONSUMES_ARCHIVE),
            ("Download this cell's build", CONSUMES_ARCHIVE),
            ("Read the producer's manifest", CONSUMES_ARCHIVE),
            ("Verify the build in the guest", CONSUMES_ARCHIVE),
            ("Census the Windows host before extraction", CONSUMES_ARCHIVE),
            ("Census the guest before the archive is extracted", CONSUMES_ARCHIVE),
            ("Install just and cargo-nextest in the guest", CARGO_WORK),
            ("Install native prerequisites in the guest", CARGO_WORK),
            ("List this cell's expected tests", CARGO_WORK),
            ("Run Level 1 tests from the archive", CARGO_WORK),
        ],
    );
    // The guest itself, the source, and the admitted plan serve both routes.
    for name in [
        "Resolve this cell's execution contract",
        "Boot the guest and verify it is WSL2",
        "Install guest packages",
        "Create the unprivileged test user",
        "Place the source and the build in the guest",
    ] {
        assert!(
            step_condition(required_step(&all, context, name)).is_empty(),
            "{context}: `{name}` runs on every row"
        );
    }
    let place = run_script(required_step(&all, context, "Place the source and the build in the guest"));
    assert!(
        place.contains("if [ '${{ steps.cell.outputs.consumes_archive }}' = true ]; then")
            && place.contains(r#"cp "$workspace/ci-resolved-plan/resolved-plan.json""#),
        "{context}: the build is copied only when one was downloaded; the plan always is"
    );
    let status = run_script(required_step(&all, context, "Record producer status"));
    assert!(
        status.contains(r#"elif [ "$CONSUMES_ARCHIVE" = true ] && [ "$VERIFIED" != "success" ]; then"#),
        "{context}: a row with no archive is never reported as a refused verification"
    );
}

#[test]
fn a_run_without_builds_still_dispatches_its_wsl_rows() {
    let build = job_block("ci.yml", "  build:");
    assert!(
        build.contains("needs.scope.outputs.has_build_owners == 'true'"),
        "a plan with no build record schedules no owner"
    );
    let area = job_block("ci.yml", "  area-ci:");
    assert!(
        area.contains("needs: [scope, preflight, build]") && area.contains("!cancelled()"),
        "a skipped build job must not skip the area fan-out"
    );
    let wsl = job_block("_package-ci.yml", "  wsl2:");
    assert!(
        !wsl.contains("    needs:") && wsl.contains("if: ${{ inputs.wsl-rows != '[]' }}"),
        "the WSL2 dispatch waits on nothing and runs whenever the area has WSL2 rows"
    );
}
