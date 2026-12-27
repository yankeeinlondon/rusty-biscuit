//! Prebuilt smoke: the built `ci-planner` binary run with `cargo`, `rustc`,
//! `rustup`, `git`, and the legacy helpers (`python3`, `python`, `ci-build`)
//! replaced on `PATH` by shims that log their argv and fail.
//!
//! The invocation contract: a published ordinary hit and every evidence-only
//! operation on a carried plan start no subprocess at all, and a cold miss
//! starts exactly one, `cargo metadata --no-deps --offline --format-version
//! 1`, and never compiles the workspace.
//!
//! On Windows the shims cannot stand in: `Command::new("cargo")` resolves
//! only `cargo.exe`, never a script. There `PATH` is an empty directory, so
//! any spawn fails the run, and a successful run is the proof that nothing
//! was spawned. The published selection those runs carry is calculated
//! in-process there with Cargo's answer canned. The cold miss, which must
//! reach Cargo, is checked there by its refusal: the first tool it needs is
//! Cargo, and it writes nothing.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::{
    Candidate, CandidateSource, LookupSnapshot, PlanningContext, Producer, ProducerKind, SelectionClaim,
};
use evidence_client::qualification::{BlockingEvidence, BlockingKind, DecisionBinding, EvidenceReference, Plan, decision_document};
use evidence_client::{CellDecision, CellKey, CellState, RepositoryContext, Scope, VerificationRequest, VerificationResult};

use crate::wiring::{git, path, write};

#[path = "../../src/policy_date.rs"]
mod policy_date;

/// The exact argv a cold miss may run.
const METADATA: &str = "cargo metadata --no-deps --offline --format-version 1";
/// The shimmed programs; each logs `<name> <argv>` and exits 3.
#[cfg(unix)]
const SHIMMED: &[&str] = &["cargo", "rustc", "rustup", "git", "python3", "python", "ci-build"];
const CHANGED: &str = "alpha/src/lib.rs";

/// A temporary checkout with its shims, log, and scratch files.
struct Smoke {
    _directory: tempfile::TempDir,
    /// The canonical checkout root, as Cargo reports `workspace_root`.
    repo: PathBuf,
    base: String,
    head: String,
    tree: String,
    /// Shims that fail every call.
    failing: PathBuf,
    /// The same shims, except that `cargo` answers the metadata call.
    answering: PathBuf,
    log: PathBuf,
    scratch: PathBuf,
}

impl Smoke {
    /// A one-member Cargo workspace whose head commit changes
    /// [`CHANGED`], with the frozen environment table (approval expiries
    /// moved to the last four-digit date, which also proves a claim written
    /// for it reads back).
    fn new() -> Self {
        let directory = tempfile::tempdir().expect("a scratch directory");
        let repo = directory.path().join("repo");
        std::fs::create_dir_all(repo.join(".github/ci")).expect("create .github/ci");
        std::fs::create_dir_all(repo.join("alpha/src")).expect("create alpha/src");
        let table = std::fs::read_to_string(
            biscuit_test_harness::manifest_dir!()
                .join("../tests/fixtures/reference/blobs/de36412ad162595f8fc5e0f33a165ac04b12cc09704cd818e3f86fdddf5e7c0d"),
        )
        .expect("read the frozen environment table")
        .replace("\"expiry\": \"2026-12-31\"", "\"expiry\": \"9999-12-31\"")
        .replace("\"expiry\": \"2027-01-31\"", "\"expiry\": \"9999-12-31\"");
        write(&repo.join(".github/ci"), "environments.json", &table);
        write(&repo, "Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha\"]\n");
        write(&repo, "Cargo.lock", "version = 4\n");
        write(&repo, "rust-toolchain.toml", "[toolchain]\nchannel = \"1.98.1\"\n");
        write(&repo.join("alpha"), "Cargo.toml", "[package]\nname = \"alpha-core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n");
        write(&repo.join("alpha/src"), "lib.rs", "");
        git(&repo, &["init", "-q"]);
        git(&repo, &["add", "-A"]);
        git(&repo, &["commit", "-q", "-m", "base"]);
        let base = git(&repo, &["rev-parse", "HEAD"]);
        write(&repo.join("alpha/src"), "lib.rs", "pub fn one() {}\n");
        git(&repo, &["commit", "-q", "-am", "head"]);
        let head = git(&repo, &["rev-parse", "HEAD"]);
        let tree = git(&repo, &["rev-parse", "HEAD^{tree}"]);
        let repo = biscuit_file::canonicalize_simplified(&repo).expect("canonicalize the checkout");

        let scratch = directory.path().join("scratch");
        let failing = directory.path().join("failing");
        let answering = directory.path().join("answering");
        for created in [&scratch, &failing, &answering] {
            std::fs::create_dir(created).expect("create a fixture directory");
        }
        let log = directory.path().join("calls.log");
        let metadata = write(&scratch, "metadata.json", &metadata(&repo));
        install_shims(&failing, &answering, &log, &metadata);
        Self { _directory: directory, repo, base, head, tree, failing, answering, log, scratch }
    }

    /// Runs the binary with `bin` as the whole `PATH` and a fresh log.
    fn run(&self, bin: &Path, args: &[&str]) -> Output {
        let _ = std::fs::remove_file(&self.log);
        let home = self.scratch.join("home");
        let mut command = Command::new(biscuit_test_harness::bin_exe!("ci-planner"));
        command
            .args(args)
            .env_clear()
            .env("PATH", bin)
            .env("HOME", &home)
            .env("USERPROFILE", &home)
            .env("CARGO_HOME", self.scratch.join("cargo-home"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0");
        for kept in ["SYSTEMROOT", "TEMP", "TMP", "TMPDIR"] {
            if let Some(value) = std::env::var_os(kept) {
                command.env(kept, value);
            }
        }
        command.output().expect("run ci-planner")
    }

    /// Every logged call, one per line.
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).map(|text| text.lines().map(str::to_owned).collect()).unwrap_or_default()
    }

    fn file(&self, name: &str) -> PathBuf {
        self.scratch.join(name)
    }

    /// The pull request's `select` flags with the context options.
    fn request_args(&self) -> Vec<String> {
        [
            "--repo",
            path(&self.repo),
            "--base",
            &self.base,
            "--head",
            &self.head,
            "--event",
            "pull_request",
            "--repository-id",
            "1131837348",
            "--integration-ref",
            "refs/heads/main",
        ]
        .map(str::to_owned)
        .to_vec()
    }

    /// `ci-planner context`, through the failing shims: the context is read
    /// in-process, so it spawns nothing either.
    fn context(&self) -> PathBuf {
        let out = self.file("context.json");
        let mut args = vec!["context".to_owned()];
        args.extend(self.request_args());
        args.extend(["--context-out".to_owned(), path(&out).to_owned(), "--".to_owned(), CHANGED.to_owned()]);
        let output = self.run(&self.failing, &borrowed(&args));
        assert_success(&output);
        assert_eq!(self.calls(), Vec::<String>::new(), "context spawned a process");
        out
    }

    /// `ci-planner resolve` with `bin` on `PATH` and `extra` options.
    fn resolve(&self, bin: &Path, context: &Path, extra: &[&str]) -> Output {
        let mut args = vec!["resolve".to_owned()];
        args.extend(self.request_args());
        args.extend(["--context", path(context)].map(str::to_owned));
        args.extend(extra.iter().map(|argument| (*argument).to_owned()));
        args.extend(["--".to_owned(), CHANGED.to_owned()]);
        self.run(bin, &borrowed(&args))
    }

    /// The pristine selection's bytes and its claim, as a producer
    /// publishes them: a cold miss through the answering shims, or on
    /// Windows, which has no Cargo stand-in, the same calculation in-process.
    fn calculated(&self, context: &Path) -> (Vec<u8>, SelectionClaim) {
        if cfg!(windows) {
            return in_process_selection(self);
        }
        let (plan, claim) = (self.file("calculated.json"), self.file("claim.json"));
        let output = self.resolve(&self.answering, context, &["--plan-out", path(&plan), "--claim-out", path(&claim)]);
        assert_success(&output);
        let claim = SelectionClaim::load(&std::fs::read(&claim).expect("the claim")).expect("a selection claim");
        (std::fs::read(&plan).expect("the calculated selection"), claim)
    }

    /// The pristine selection, written where a later step reads it.
    fn carried_selection(&self, context: &Path) -> PathBuf {
        let target = self.file("selection.json");
        std::fs::write(&target, self.calculated(context).0).expect("write the selection");
        target
    }
}

fn borrowed(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

#[track_caller]
fn assert_success(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "stderr: {}", String::from_utf8_lossy(&output.stderr));
}

/// The `cargo metadata --no-deps` document of the fixture workspace.
fn metadata(root: &Path) -> String {
    let root = path(root).replace('\\', "\\\\");
    let id = format!("path+file://{root}/alpha#alpha-core@0.1.0");
    let separator = if cfg!(windows) { "\\\\" } else { "/" };
    format!(
        r#"{{"packages":[{{"name":"alpha-core","version":"0.1.0","id":"{id}","source":null,"dependencies":[],"targets":[{{"kind":["lib"],"crate_types":["lib"],"name":"alpha_core","src_path":"{root}{separator}alpha{separator}src{separator}lib.rs","edition":"2024","doc":true,"doctest":true,"test":true}}],"features":{{}},"manifest_path":"{root}{separator}alpha{separator}Cargo.toml","metadata":null,"edition":"2024"}}],"workspace_members":["{id}"],"resolve":null,"target_directory":"{root}{separator}target","version":1,"workspace_root":"{root}","metadata":null}}"#
    )
}

/// Writes the logging shims into both directories: in `failing` every
/// shim fails; in `answering`, `cargo` prints `metadata` for exactly the
/// [`METADATA`] argv (and still logs it).
#[cfg(unix)]
fn install_shims(failing: &Path, answering: &Path, log: &Path, metadata: &Path) {
    use std::os::unix::fs::PermissionsExt;
    // Only shell builtins and absolute paths: `PATH` holds nothing else.
    let shim = |directory: &Path, name: &str, answer: &str| {
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"{name} $*\" >> '{log}'\n{answer}exit 3\n",
            log = path(log),
        );
        let target = write(directory, name, &script);
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o755)).expect("make a shim executable");
    };
    let answer = format!(
        "if [ \"$*\" = \"metadata --no-deps --offline --format-version 1\" ]; then while IFS= read -r line || [ -n \"$line\" ]; do printf '%s' \"$line\"; done < '{}'; exit 0; fi\n",
        path(metadata)
    );
    for name in SHIMMED {
        shim(failing, name, "");
        shim(answering, name, if *name == "cargo" { &answer } else { "" });
    }
}

/// On Windows both directories stay empty (see the module docs).
#[cfg(windows)]
fn install_shims(_failing: &Path, _answering: &Path, _log: &Path, _metadata: &Path) {}

/// A lookup snapshot holding `bytes` published by a workflow run under
/// `claim`, collected for the context's key.
fn published_snapshot(context: &Path, bytes: &[u8], claim: SelectionClaim, into: &Path) -> PathBuf {
    stored_snapshot(context, Some(bytes), claim, into)
}

/// As [`published_snapshot`], with whatever bytes the store returned
/// (`None` when they are gone).
fn stored_snapshot(context: &Path, bytes: Option<&[u8]>, claim: SelectionClaim, into: &Path) -> PathBuf {
    let key = PlanningContext::load(&std::fs::read(context).expect("the context")).expect("a context").sha256().expect("a key");
    let candidate = Candidate {
        source: CandidateSource::Published {
            producer: Producer { kind: ProducerKind::WorkflowRun, id: "123/1".to_owned(), started_at: 1_763_510_400 },
        },
        claim,
        selection: bytes.map(<[u8]>::to_vec),
    };
    let snapshot = LookupSnapshot { candidates: vec![candidate], ..LookupSnapshot::default() };
    let text = ci_planner::adapter::lookup_snapshot_text(&key, &snapshot).expect("a snapshot");
    write(into, "snapshot.json", &text)
}

/// The binary's own policy date: the selections it writes are judged by it.
fn today() -> PolicyDate {
    policy_date::today_utc()
}

/// What `evidence-client verify` prints for `selection` read at `prs/7`:
/// `cell` decided by `decide`, every other cell rejected.
fn decision(smoke: &Smoke, selection: &[u8], cell: &CellKey, decide: Decide) -> String {
    let validated = ci_planner::validate_selection(selection, today()).expect("a canonical selection");
    let repository = RepositoryContext::rusty_biscuit();
    let request = VerificationRequest::new(
        repository.clone(),
        Scope::PullRequest(7),
        ObjectId(smoke.head.clone()),
        Plan::from_value(validated.plan(), "selection").expect("a plan"),
        validated.cells().to_vec(),
    )
    .expect("a request");
    let decisions = request
        .cells()
        .iter()
        .map(|found| {
            let accepted = found == cell && decide == Decide::Pass;
            CellDecision {
                cell: found.clone(),
                state: if accepted { CellState::Accepted } else { CellState::Rejected },
                reasons: Vec::new(),
                evidence: accepted.then(|| {
                    ci_planner::obj! {
                        "package" => found.package.as_str(),
                        "environment" => found.environment.as_str(),
                        "gate" => found.gate.as_str(),
                        "origin" => "local",
                        "outcome" => "pass",
                        "measurements" => "1 passed",
                    }
                }),
                blocker: None,
                candidates: Vec::new(),
            }
        })
        .collect();
    let mut result = VerificationResult {
        decisions,
        policy_digest: evidence_client::git_inputs::policy_digest().to_owned(),
        rounds: 1,
        head: Some(request.head().clone()),
        scope: Some(request.scope().clone()),
        ..VerificationResult::default()
    };
    if decide == Decide::QualifiedFailure {
        let reason = "known-failure: the same inputs failed".to_owned();
        let references = vec![EvidenceReference { identifier: "obs-1".to_owned(), source: "r2:obs-1".to_owned() }];
        result
            .blocking_evidence
            .insert(cell.clone(), BlockingEvidence { kind: BlockingKind::Failure, reason: reason.clone(), references });
        result.blocked.insert(cell.clone(), reason);
    }
    let binding = DecisionBinding {
        plan_sha256: validated.sha256().to_owned(),
        base: Some(ObjectId(smoke.base.clone())),
        tree: ObjectId(smoke.tree.clone()),
    };
    evidence_client::canonical::canonical(&decision_document(&repository, &request, &result, &binding))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decide {
    Pass,
    QualifiedFailure,
}

/// The first cell of a plan that executes and that evidence may satisfy.
fn first_executing(plan: &[u8]) -> CellKey {
    use ci_planner::doc::ObjectExt;
    let validated = ci_planner::validate_selection(plan, today()).expect("a canonical selection");
    let cells = validated.plan().as_object().and_then(|root| root.array_of("cells")).expect("the plan's cells");
    let index = cells
        .iter()
        .filter_map(|cell| cell.as_object())
        .position(|cell| {
            cell.str_of("state") == Some("pending")
                && cell.get("reusable") == Some(&evidence_client::canonical::Json::Bool(true))
                && !ci_planner::selection::cells::never_reusable(cell).expect("a cell")
        })
        .expect("the selection executes a reusable cell");
    validated.cells()[index].clone()
}

/// Whether the projection's `area_rows` dispatch `cell`.
fn dispatches(stdout: &[u8], cell: &CellKey) -> bool {
    use evidence_client::canonical::Json;
    let document = evidence_client::canonical::load_strict(stdout.trim_ascii_end(), usize::MAX).expect("a document");
    let Some(Json::Object(areas)) = document.as_object().and_then(|root| root.get("area_rows")) else {
        panic!("the projection has no area_rows")
    };
    let text = |row: &evidence_client::canonical::Object, key: &str| row.get(key).and_then(Json::as_str).map(str::to_owned);
    areas.sorted().into_iter().filter_map(|(_, sets)| sets.as_object()).any(|sets| {
        sets.sorted().into_iter().filter_map(|(_, rows)| rows.as_array()).flatten().filter_map(Json::as_object).any(|row| {
            text(row, "package").as_deref() == Some(cell.package.as_str())
                && text(row, "gate").as_deref() == Some(cell.gate.as_str())
                && text(row, "environment").as_deref() == Some(cell.environment.as_str())
        })
    })
}

#[test]
fn a_cold_miss_runs_only_the_metadata_call_and_compiles_nothing() {
    let smoke = Smoke::new();
    let context = smoke.context();
    let (plan, status) = (smoke.file("plan.json"), smoke.file("status.json"));
    let extra = ["--plan-out", path(&plan), "--status-out", path(&status)];
    if cfg!(windows) {
        let output = smoke.resolve(&smoke.answering, &context, &extra);
        assert_eq!(output.status.code(), Some(1), "stderr: {}", String::from_utf8_lossy(&output.stderr));
        assert!(String::from_utf8_lossy(&output.stderr).contains("could not run cargo"));
        assert!(output.stdout.is_empty() && !plan.exists(), "a failed calculation emitted a plan");
        return;
    }
    let output = smoke.resolve(&smoke.answering, &context, &extra);
    assert_success(&output);
    assert_eq!(smoke.calls(), [METADATA], "the cold miss's subprocesses");
    let status = std::fs::read_to_string(&status).expect("the status file");
    assert!(status.contains(r#""resolution":"calculated""#) && status.contains(r#""code":"absent""#), "{status}");
    first_executing(&std::fs::read(&plan).expect("the plan"));

    // `select`, the seed and cross-check path, has the same contract.
    let selected = smoke.file("selected.json");
    let mut args = vec!["select", "--repo", path(&smoke.repo), "--base", &smoke.base, "--head", &smoke.head];
    args.extend(["--event", "pull_request", "--plan-out", path(&selected), "--", CHANGED]);
    assert_success(&smoke.run(&smoke.answering, &args));
    assert_eq!(smoke.calls(), [METADATA], "select's subprocesses");
}

#[test]
fn a_published_hit_runs_no_subprocess() {
    let smoke = Smoke::new();
    let context = smoke.context();
    let (bytes, claim) = smoke.calculated(&context);
    let snapshot = published_snapshot(&context, &bytes, claim, &smoke.scratch);
    let (plan, status) = (smoke.file("plan.json"), smoke.file("status.json"));
    let output = smoke.resolve(
        &smoke.failing,
        &context,
        &["--candidates", path(&snapshot), "--plan-out", path(&plan), "--status-out", path(&status)],
    );
    assert_success(&output);
    assert_eq!(smoke.calls(), Vec::<String>::new(), "the hit spawned a process");
    assert_eq!(std::fs::read(&plan).expect("the plan"), bytes, "the published bytes");
    let status = std::fs::read_to_string(&status).expect("the status file");
    assert!(status.contains(r#""resolution":"reused""#), "{status}");
    assert!(String::from_utf8_lossy(&output.stderr).contains("selection reused from the workflow_run 123/1"));
}

/// A published lookup whose selection bytes are gone or corrupt, with a
/// usable request: the selection is recalculated, and the miss is named.
#[test]
fn a_missing_or_corrupt_published_selection_recalculates() {
    let smoke = Smoke::new();
    let context = smoke.context();
    let (bytes, claim) = smoke.calculated(&context);
    let mut corrupt = bytes.clone();
    let last = corrupt.len() - 2;
    corrupt[last] ^= 1;
    for (case, stored) in [("missing", None), ("corrupt", Some(corrupt.as_slice()))] {
        let snapshot = stored_snapshot(&context, stored, claim.clone(), &smoke.scratch);
        let (plan, status) = (smoke.file("plan.json"), smoke.file("status.json"));
        let output = smoke.resolve(
            &smoke.answering,
            &context,
            &["--candidates", path(&snapshot), "--plan-out", path(&plan), "--status-out", path(&status)],
        );
        if cfg!(windows) {
            // Reaching for Cargo is the recalculation (see the module docs).
            assert_eq!(output.status.code(), Some(1), "{case}");
            assert!(String::from_utf8_lossy(&output.stderr).contains("could not run cargo"), "{case}");
            continue;
        }
        assert_success(&output);
        assert_eq!(smoke.calls(), [METADATA], "{case}: the recalculation's subprocesses");
        assert_eq!(std::fs::read(&plan).expect("the plan"), bytes, "{case}: the recalculated selection");
        let status = std::fs::read_to_string(&status).expect("the status file");
        assert!(status.contains(r#""resolution":"calculated""#) && status.contains(r#""code":"invalid""#), "{case}: {status}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("ci-planner: selection calculated: invalid: "), "{case}");
    }
}

/// A recalculation that fails emits no dispatch: the command fails, prints
/// nothing, and leaves the plan target as it was, with no temporary file.
#[test]
fn a_failed_recalculation_emits_nothing_and_fails() {
    let smoke = Smoke::new();
    let context = smoke.context();
    let outputs = smoke.scratch.join("outputs");
    std::fs::create_dir(&outputs).expect("create the output directory");
    let plan = write(&outputs, "plan.json", "an older plan");
    let (claim, status) = (outputs.join("claim.json"), outputs.join("status.json"));
    let output = smoke.resolve(
        &smoke.failing,
        &context,
        &["--plan-out", path(&plan), "--claim-out", path(&claim), "--status-out", path(&status)],
    );
    assert_eq!(output.status.code(), Some(1), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stdout.is_empty(), "stdout: {}", String::from_utf8_lossy(&output.stdout));
    let stderr = String::from_utf8_lossy(&output.stderr);
    if cfg!(unix) {
        assert!(stderr.contains("'metadata', '--no-deps', '--offline'") && stderr.contains("exit status 3"), "{stderr}");
        assert_eq!(smoke.calls(), [METADATA]);
    }
    assert_eq!(std::fs::read_to_string(&plan).unwrap(), "an older plan", "the target was replaced");
    let names: Vec<String> = std::fs::read_dir(&outputs)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["plan.json"], "a failed recalculation wrote a file");
}

#[test]
fn carried_plan_operations_run_no_subprocess() {
    let smoke = Smoke::new();
    let context = smoke.context();
    let selection = smoke.carried_selection(&context);
    let bytes = std::fs::read(&selection).expect("the selection");
    let cell = first_executing(&bytes);
    let verification = write(&smoke.scratch, "decision.json", &decision(&smoke, &bytes, &cell, Decide::Pass));
    let applied = smoke.file("applied.json");
    let args = [
        "apply",
        "--selection",
        path(&selection),
        "--context",
        path(&context),
        "--verification",
        path(&verification),
        "--scope",
        "prs/7",
        "--plan-out",
        path(&applied),
    ];
    assert_success(&smoke.run(&smoke.failing, &args));
    assert_eq!(smoke.calls(), Vec::<String>::new(), "bound apply spawned a process");

    let projected = smoke.file("projected.json");
    let output = smoke.run(&smoke.failing, &["project", "--plan", path(&applied), "--plan-out", path(&projected)]);
    assert_success(&output);
    assert_eq!(smoke.calls(), Vec::<String>::new(), "project spawned a process");
    assert_eq!(std::fs::read(&projected).unwrap(), std::fs::read(&applied).unwrap(), "re-projection is stable");
}

#[test]
fn a_qualified_failure_returns_the_executing_row_without_selection_calls() {
    let smoke = Smoke::new();
    let context = smoke.context();
    let selection = smoke.carried_selection(&context);
    let pristine = std::fs::read(&selection).expect("the selection");
    let cell = first_executing(&pristine);
    let apply = |decide: Decide| {
        let verification = write(&smoke.scratch, "decision.json", &decision(&smoke, &pristine, &cell, decide));
        let args = [
            "apply",
            "--selection",
            path(&selection),
            "--context",
            path(&context),
            "--verification",
            path(&verification),
            "--scope",
            "prs/7",
        ];
        let output = smoke.run(&smoke.failing, &args);
        assert_success(&output);
        assert_eq!(smoke.calls(), Vec::<String>::new(), "{decide:?}: apply spawned a process");
        output.stdout
    };
    assert!(!dispatches(&apply(Decide::Pass), &cell), "a passing cell is reused, not dispatched");
    assert!(dispatches(&apply(Decide::QualifiedFailure), &cell), "a qualified failure dispatches the cell again");
    assert_eq!(std::fs::read(&selection).unwrap(), pristine, "the pristine selection is untouched");
}

/// `resolve`'s calculation through the library, with Cargo's answer canned,
/// for the host whose `PATH` cannot carry a Cargo shim.
fn in_process_selection(smoke: &Smoke) -> (Vec<u8>, SelectionClaim) {
    use ci_planner::adapter::{self, ContextFlags};
    use ci_planner::context::RepositoryIdentity;
    use ci_planner::host::{FsWorkspace, Output as ToolOutput, ProcessTools, Revision, SourceTree, Tools};
    use evidence_client::git_inputs::routes::{GitTreeView, Refinement};
    /// Cargo's answer, and the empty Cargo home the binary's runs get.
    struct Canned(String, PathBuf);
    impl Tools for Canned {
        fn cargo_metadata(&self, _root: &Path) -> ci_planner::error::Result<ToolOutput> {
            Ok(ToolOutput { status: 0, stdout: self.0.clone().into_bytes(), stderr: Vec::new() })
        }
        fn git_name_status(&self, _root: &Path, _base: &str, _head: &str) -> ci_planner::error::Result<ToolOutput> {
            panic!("ran git diff")
        }
        fn git(&self, _root: &Path, args: &[&str], _stdin: &[u8]) -> ci_planner::error::Result<ToolOutput> {
            panic!("ran git {args:?}")
        }
        fn run(&self, _root: &Path, program: &str, _args: &[String]) -> ci_planner::error::Result<ToolOutput> {
            panic!("ran {program}")
        }
        // Read from the object database, as the binary does, with no process.
        fn source_tree(&self, root: &Path, revision: Revision<'_>) -> ci_planner::error::Result<Option<SourceTree>> {
            ProcessTools.source_tree(root, revision)
        }
        fn refined_inputs(
            &self,
            root: &Path,
            commit: &str,
            package: &str,
            input_paths: &[String],
        ) -> ci_planner::error::Result<Option<Refinement>> {
            ProcessTools.refined_inputs(root, commit, package, input_paths)
        }
        fn files(&self, root: &Path, revision: Revision<'_>) -> ci_planner::error::Result<Option<GitTreeView<'static>>> {
            ProcessTools.files(root, revision)
        }
        fn env(&self, name: &str) -> Option<String> {
            (name == "CARGO_HOME").then(|| path(&self.1).to_owned())
        }
    }
    let request = ci_planner::request::SelectRequest {
        today: Some(today()),
        base: smoke.base.clone(),
        head: smoke.head.clone(),
        event: Some("pull_request".to_owned()),
        files: vec![CHANGED.to_owned()],
        ..Default::default()
    };
    let flags = ContextFlags {
        repository: RepositoryIdentity { repository_id: 1_131_837_348, integration_ref: "refs/heads/main".to_owned() },
        request_mode: None,
        whole_run_proof: None,
        partial_paths: false,
    };
    let workspace = FsWorkspace::new(&smoke.repo);
    let facts = adapter::committed_facts(&smoke.repo, &request).expect("the committed facts");
    let prepared = adapter::prepare(&request, &flags, &facts, &workspace).expect("a context");
    let outcome = ci_planner::select(&request, &workspace, &Canned(metadata(&smoke.repo), smoke.scratch.join("cargo-home"))).expect("a selection");
    let claim = ci_planner::context::selection_claim(&prepared, &outcome).expect("a claim").expect("publishable");
    (evidence_client::plan_contract::canonical_plan(&outcome.plan).into_bytes(), claim)
}
