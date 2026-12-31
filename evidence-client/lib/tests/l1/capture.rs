//! L1: capture at the runner (`recording::capture`). Host facts are
//! injected; checkouts are either injected facts or a real Git repository
//! in a temporary directory, never the current directory.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

use async_trait::async_trait;
use evidence_client::canonical::Json;
use evidence_client::contracts::{
    ArchiveProof, ArchiveVerdict, ArtifactRef, Availability, CellRecord, CheckOutcome, CommandObservation,
    CommandObservationBody, CommandRun, ExecutionMode, Invocation, Isolation, OriginalContext, ReferenceKind, Selection,
    Tools,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::pending::PendingStore;
use evidence_client::recording::capture::{
    self, ActualBuild, AttemptOutcome, BeginRequest, CheckoutFacts, CheckoutInspector, CommandCapture,
    CompanionOutcome, FinishRequest, Finished, GitCheckout, HostFacts, HostPlatform, ProofWrites, SessionDocument,
    Session, SmokeCode,
};
use evidence_client::recording::{self, NativeFiles, TestOutcome};
use evidence_client::qualification::Retained;
use evidence_client::{CellKey, CellState, EvidenceError, LocalBytes, RepositoryContext, Scope, VerificationResult};
use serde_json::{Value, json};

use crate::common::{plan_sample, ready};
use crate::recording::{ENVIRONMENT, EmptyTree, HEAD, Observed, TREE, id_of, observation, report_bytes};

// --- Fixtures ----------------------------------------------------------------

struct Linux;

impl HostFacts for Linux {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        HostPlatform::new("linux", false, "amd64")
    }
}

/// Answers each inspection with the next scripted facts, repeating the last.
struct Scripted(Mutex<Vec<CheckoutFacts>>);

impl Scripted {
    fn new(facts: &[CheckoutFacts]) -> Self {
        Self(Mutex::new(facts.iter().rev().cloned().collect()))
    }
}

impl CheckoutInspector for Scripted {
    fn inspect(&self, _: &Path, _: &ObjectId) -> Result<CheckoutFacts, EvidenceError> {
        let mut facts = self.0.lock().expect("facts");
        Ok(if facts.len() > 1 { facts.pop() } else { facts.last().cloned() }.expect("scripted facts"))
    }
}

fn clean() -> CheckoutFacts {
    CheckoutFacts {
        head: Some(ObjectId(HEAD.into())),
        tree: Some(ObjectId(TREE.into())),
        expected_tree: Some(ObjectId(TREE.into())),
        linked: true,
        ..CheckoutFacts::default()
    }
}

fn environments() -> Value {
    let build = json!({
        "host": "x86_64-unknown-linux-gnu", "target": "x86_64-unknown-linux-gnu", "profile": "test", "rustflags": "",
        "cargo_config": [], "linker": "cc", "nextest": "latest", "runtime": {"arch": "x86_64"},
    });
    json!([
        {"name": "ubuntu-latest", "native_key": "ubuntu-latest", "capabilities": {"archive_only": false}, "build": build},
        {"name": "wsl2-ubuntu", "native_key": "ubuntu-latest", "capabilities": {"archive_only": true},
         "build": {"nextest": "latest", "runtime": {"arch": "x86_64"}}},
    ])
}

const NARROWED: &str = "test(=reads_the_fixture)";

fn plan_bytes(head: &str) -> Vec<u8> {
    let plan = plan_sample(json!({
        "head": head,
        "environments": environments(),
        "cells": [
            {"package": "alpha", "environment": ENVIRONMENT, "gate": "L1", "reusable": true},
            {"package": "alpha", "environment": ENVIRONMENT, "gate": "lint", "reusable": false},
            {"package": "beta", "environment": ENVIRONMENT, "gate": "L1", "reusable": true, "test_filter": NARROWED},
            {"package": "alpha", "environment": "wsl2-ubuntu", "gate": "L1", "reusable": true},
        ],
    }));
    serde_json::to_vec(&plan).expect("plan bytes")
}

fn cell(package: &str, environment: &str, gate: &str) -> CellKey {
    CellKey { package: package.into(), environment: environment.into(), gate: gate.into() }
}

struct Dirs {
    temp: tempfile::TempDir,
}

impl Dirs {
    fn new() -> Self {
        let temp = tempfile::tempdir().expect("temp");
        for name in ["checkout", "run", "evidence"] {
            std::fs::create_dir_all(temp.path().join(name)).expect("dir");
        }
        Self { temp }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.temp.path().join(name)
    }

    fn write_run(&self, relative: &str, bytes: &[u8]) {
        std::fs::write(self.path("run").join(relative), bytes).expect("run file");
    }

    fn store(&self) -> PendingStore {
        PendingStore::open(&self.path("evidence"), &RepositoryContext::rusty_biscuit()).expect("pending")
    }
}

fn begin_request(dirs: &Dirs, head: &str, cells: Vec<CellKey>) -> BeginRequest {
    BeginRequest {
        plan: plan_bytes(head),
        cells,
        native_environment: None,
        mode: ExecutionMode::Native,
        checkout: dirs.path("checkout"),
        isolation: Isolation::DisposableCheckout,
        predecessors: Vec::new(),
        filters: BTreeMap::new(),
        features: None,
        outputs: vec!["target".into()],
        staging: dirs.path("staging"),
    }
}

fn alpha() -> Vec<CellKey> {
    vec![cell("alpha", ENVIRONMENT, "L1")]
}

fn tools() -> Tools {
    Tools { rust: Some(crate::execution::TOOLCHAIN.into()), nextest: Some("0.9.100".into()), others: Vec::new() }
}

fn build() -> ActualBuild {
    ActualBuild {
        target: "x86_64-unknown-linux-gnu".into(),
        profile: "test".into(),
        flags: Vec::new(),
        config_sha256: capture::cargo_config_identity(&Json::Array(Vec::new())).expect("identity"),
        linker: "cc".into(),
    }
}

fn finish_request(dirs: &Dirs, session: &Session, collection: Option<Vec<u8>>) -> FinishRequest {
    FinishRequest {
        staging: session.staging().to_path_buf(),
        session: session.id().to_owned(),
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::PullRequest(7),
        reference: "refs/heads/feature".into(),
        collection,
        commands: Vec::new(),
        run_root: dirs.path("run"),
        outcome: AttemptOutcome::Completed,
        tools: tools(),
        build: build(),
        archive: None,
        companions: Vec::new(),
        writes: ProofWrites::AttemptProof,
        retried: Vec::new(),
    }
}

fn collection_at(head: &str, tree: &str, observations: &[Value]) -> Vec<u8> {
    let mut observations = observations.to_vec();
    observations.sort_by_key(id_of);
    json!({"schema_version": 3, "environment": ENVIRONMENT, "head": head, "tree": tree, "observations": observations})
        .to_string()
        .into_bytes()
}

/// A passing `alpha` L1 run whose report and expected listing sit in the
/// run root.
fn passing_run(dirs: &Dirs, head: &str, tree: &str) -> (Value, Vec<u8>) {
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", br#"{"tests":["alpha::works"]}"#);
    let observed = observation(&Observed::new("alpha", "pass", &report));
    let bytes = collection_at(head, tree, std::slice::from_ref(&observed));
    (observed, bytes)
}

fn finish_with(request: &FinishRequest, inspector: &dyn CheckoutInspector, dirs: &Dirs) -> Result<Finished, EvidenceError> {
    ready(capture::finish(request, inspector, &EmptyTree, &NativeFiles, &dirs.store()))
}

fn only_record(finished: &Finished) -> CellRecord {
    let targets = &finished.bundle.manifest().targets;
    assert_eq!(targets.len(), 1, "one target: {targets:?}");
    finished.bundle.record(&targets[0]).expect("staged record")
}

fn codes(session: &Session) -> Vec<SmokeCode> {
    session.document().smoke.iter().map(|reason| reason.code).collect()
}

/// A one-commit repository with an ignore file, in `root`.
fn repository(root: &Path) -> String {
    std::fs::create_dir_all(root).expect("repo dir");
    std::fs::write(root.join("source.txt"), "committed\n").expect("source");
    std::fs::write(root.join(".gitignore"), "target/\n*.log\n").expect("ignore");
    git(root, &["init", "-q"]);
    // A host-wide `core.autocrlf` (the Windows default) would check the
    // snapshot out with CRLF, so its bytes would differ from the commit's.
    let mut config = std::fs::OpenOptions::new().append(true).open(root.join(".git/config")).expect("repo config");
    std::io::Write::write_all(&mut config, b"[core]\n\tautocrlf = false\n").expect("pin line endings");
    git(root, &["add", "."]);
    git(root, &["commit", "-qm", "one"]);
    git(root, &["rev-parse", "HEAD"])
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid", "-c", "commit.gpgsign=false"])
        .args(args)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("git runs");
    assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

// --- begin -------------------------------------------------------------------

#[test]
fn begin_prints_the_cells_the_mode_and_reusable_and_writes_a_private_session() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");

    assert_eq!(session.preflight(), ["capture: cells alpha/ubuntu-latest/L1", "capture: mode native", "capture: reusable"]);
    assert!(session.reusable());
    assert_eq!(session.document().host.architecture, "x86_64", "the plan's spelling of amd64");
    let bytes = std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("session file");
    assert_eq!(biscuit_hash::sha256_hash_bytes(&bytes), session.id());
    assert_eq!(SessionDocument::load(&bytes).expect("reads back"), *session.document());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| std::fs::metadata(path).expect("metadata").permissions().mode() & 0o777;
        assert_eq!(mode(&dirs.path("staging")), 0o700);
        assert_eq!(mode(&dirs.path("staging").join(capture::SESSION_FILE)), 0o600);
    }
}

#[test]
fn each_known_smoke_reason_is_named_before_launch() {
    type Change = Box<dyn Fn(&mut BeginRequest, &mut CheckoutFacts)>;
    let cases: Vec<(&str, Change, SmokeCode)> = vec![
        ("dirty tree", Box::new(|_, facts| facts.modified = vec!["source.txt".into()]), SmokeCode::DirtyCheckout),
        ("shared checkout", Box::new(|request, _| request.isolation = Isolation::Shared), SmokeCode::SharedCheckout),
        (
            "a snapshot that is not one",
            Box::new(|request, facts| {
                request.isolation = Isolation::PrivateSnapshot;
                facts.linked = false;
            }),
            SmokeCode::IsolationUnavailable,
        ),
        (
            "manual filter",
            Box::new(|request, _| {
                request.filters.insert(cell("alpha", ENVIRONMENT, "L1"), "test(=one)".into());
            }),
            SmokeCode::FilterMismatch,
        ),
        (
            "another filter than the narrowed one",
            Box::new(|request, _| {
                request.cells = vec![cell("beta", ENVIRONMENT, "L1")];
                request.filters.insert(cell("beta", ENVIRONMENT, "L1"), "test(=other)".into());
            }),
            SmokeCode::FilterMismatch,
        ),
        ("feature override", Box::new(|request, _| request.features = Some("--features extra".into())), SmokeCode::FeatureOverride),
        (
            "native on an archive-only environment",
            Box::new(|request, _| request.cells = vec![cell("alpha", "wsl2-ubuntu", "L1")]),
            SmokeCode::NativeOnArchiveOnly,
        ),
    ];
    for (name, change, code) in cases {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, alpha());
        let mut facts = clean();
        change(&mut request, &mut facts);
        let session = capture::begin(&request, &Scripted::new(&[facts]), &Linux).expect(name);
        assert!(codes(&session).contains(&code), "{name}: {:?}", session.document().smoke);
        assert!(!session.reusable(), "{name}");
        let preflight = session.preflight();
        assert!(preflight.iter().any(|line| line.starts_with(&format!("capture: smoke: {}: ", code.as_str()))), "{name}: {preflight:?}");
        assert!(!preflight.contains(&"capture: reusable".to_owned()), "{name}");
    }

    let dirs = Dirs::new();
    let mut request = begin_request(&dirs, HEAD, vec![cell("beta", ENVIRONMENT, "L1")]);
    request.filters.insert(cell("beta", ENVIRONMENT, "L1"), NARROWED.into());
    let session = capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect("narrowed");
    assert!(session.reusable(), "the exact planner-narrowed filter is not smoke: {:?}", session.document().smoke);
}

/// A capture of several cells binds each one's own selection: a narrowed
/// reader beside a whole-tier cell is reusable when each carries its
/// planned filter, and a mismatch names only the cell that differs.
#[test]
fn begin_binds_each_cells_own_filter_and_names_only_a_mismatched_cell() {
    let (alpha, beta) = (cell("alpha", ENVIRONMENT, "L1"), cell("beta", ENVIRONMENT, "L1"));
    let begin_with = |filters: &[(&CellKey, &str)]| {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, vec![alpha.clone(), beta.clone()]);
        request.filters = filters.iter().map(|(cell, filter)| ((*cell).clone(), (*filter).to_owned())).collect();
        let session = capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect("begun");
        let bytes = std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("session file");
        (session, serde_json::from_slice::<Value>(&bytes).expect("json"))
    };

    let (session, written) = begin_with(&[(&beta, NARROWED)]);
    assert!(session.reusable(), "{:?}", session.document().smoke);
    assert_eq!((session.document().filter(&alpha), session.document().filter(&beta)), (None, Some(&crate::common::test_input(NARROWED))));
    assert!(written.get("filter").is_none(), "differing selections are bound per cell");
    assert_eq!(written["cells"][1]["filter"], NARROWED);
    assert!(written["cells"][0].get("filter").is_none(), "alpha runs its whole tier");
    let bytes = written.to_string();
    assert_eq!(SessionDocument::load(bytes.as_bytes()).expect("reads back"), *session.document());

    for (filters, named) in [(vec![], &beta), (vec![(&alpha, NARROWED), (&beta, NARROWED)], &alpha)] {
        let (session, _) = begin_with(&filters);
        let reasons: Vec<&str> = session.document().smoke.iter().map(|reason| reason.detail.as_str()).collect();
        assert_eq!(codes(&session), [SmokeCode::FilterMismatch], "{reasons:?}");
        assert!(reasons[0].starts_with(&format!("{}/{}/L1 selects", named.package, ENVIRONMENT)), "{reasons:?}");
    }

    // One cell, or cells sharing a filter: the top-level form every
    // earlier writer wrote, so a pinned reader of a single-cell session is
    // unaffected.
    let dirs = Dirs::new();
    let mut request = begin_request(&dirs, HEAD, vec![beta.clone()]);
    request.filters.insert(beta.clone(), NARROWED.into());
    capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let written: Value = serde_json::from_slice(&std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("file")).expect("json");
    assert_eq!(written["filter"], NARROWED);
    assert!(written["cells"][0].get("filter").is_none());
}

/// A run states only its filter; the plan says why its cell was narrowed.
#[test]
fn begin_takes_a_filters_kind_from_the_planned_cell() {
    let beta = cell("beta", ENVIRONMENT, "L1");
    let begin_at = |edit: fn(&mut Value)| {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, vec![beta.clone()]);
        let mut plan: Value = serde_json::from_slice(&request.plan).expect("plan");
        edit(&mut plan["cells"][2]);
        request.plan = serde_json::to_vec(&plan).expect("plan");
        request.filters.insert(beta.clone(), NARROWED.into());
        let session = capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect("begun");
        let written: Value = serde_json::from_slice(&std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("file")).expect("json");
        (session, written)
    };

    let (session, written) = begin_at(|cell| cell["filter_kind"] = json!("test-code"));
    assert!(session.reusable(), "{:?}", session.document().smoke);
    assert_eq!(session.document().filter(&beta), Some(&crate::common::test_code(NARROWED)));
    assert_eq!((&written["filter"], &written["filter_kind"]), (&json!(NARROWED), &json!("test-code")));

    let (session, written) = begin_at(|cell| cell["filter_kind"] = json!("test-input"));
    assert_eq!(session.document().filter(&beta), Some(&crate::common::test_input(NARROWED)));
    assert!(written.get("filter_kind").is_none(), "spelled as before there was a second kind: {written}");

    let (session, _) = begin_at(|cell| drop(cell.as_object_mut().expect("a cell").remove("test_filter")));
    assert_eq!(codes(&session), [SmokeCode::FilterMismatch], "the plan narrows nothing");
}

struct Mac;

impl HostFacts for Mac {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        HostPlatform::new("macos", false, "arm64")
    }
}

/// The v11 plan with alpha's ubuntu L1 narrowed to a changed file's readers
/// and no L1 of its own on macOS.
fn linux_reader_plan(plan: &mut Value) {
    narrowed_alpha(plan);
    for list in ["cells", "reporting_requirements"] {
        plan[list]
            .as_array_mut()
            .expect("rows")
            .retain(|row| !(row["package"] == "alpha" && row["environment"] == "macos-latest" && row["gate"] == "L1"));
    }
}

/// A macOS host runs the readers planned on Linux: the run is bound as what
/// it was, a macOS run, recorded in the host's store under macOS, and read
/// back satisfies the Linux cell.
#[test]
fn a_macos_run_of_a_linux_test_input_cell_is_recorded_and_satisfies_it() {
    let dirs = Dirs::new();
    let (planned, ran) = (cell("alpha", ENVIRONMENT, "L1"), cell("alpha", "macos-latest", "L1"));
    let mut begin = begin_request(&dirs, HEAD, vec![planned.clone()]);
    begin.plan = serde_json::to_vec(&crate::execution::v11_plan_document(linux_reader_plan)).expect("plan");
    begin.native_environment = Some("macos-latest".into());
    begin.filters.insert(planned.clone(), READER.into());
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Mac).expect("begun");
    assert!(session.reusable(), "{:?}", session.document().smoke);
    assert_eq!(session.document().cells, std::slice::from_ref(&ran));

    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", br#"{"tests":["alpha::works"]}"#);
    let observed = observation(&Observed { filter: Some(READER), ..Observed::new("alpha", "pass", &report) });
    let collection = json!({"schema_version": 3, "environment": "macos-latest", "head": HEAD, "tree": TREE, "observations": [observed]});
    let mut request = finish_request(&dirs, &session, Some(collection.to_string().into_bytes()));
    request.build.target = "aarch64-apple-darwin".into();
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
    assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);

    let record = only_record(&finished);
    assert_eq!(finished.bundle.manifest().targets[0].cell, ran, "stored as the run it was");
    let decide = |edit: fn(&mut Value)| {
        crate::execution::decide_v11_with(edit, crate::execution::record_candidates(&record), &RunFiles(dirs.path("run")))
    };
    let result = decide(linux_reader_plan);
    assert_eq!(decided(&result, "alpha").state, CellState::Accepted, "{:?}", decided(&result, "alpha").reasons);
    let whole = decide(|_| {});
    assert_ne!(decided(&whole, "alpha").state, CellState::Accepted, "it proves nothing of the whole tier");
}

#[test]
fn a_run_elsewhere_binds_only_a_cell_it_can_satisfy() {
    let begin_from = |native: &str, target: CellKey, edit: fn(&mut Value)| {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, vec![target.clone()]);
        let mut plan: Value = serde_json::from_slice(&request.plan).expect("plan");
        edit(&mut plan["cells"]);
        request.plan = serde_json::to_vec(&plan).expect("plan");
        request.native_environment = Some(native.into());
        request.filters.insert(target, NARROWED.into());
        let begun = capture::begin(&request, &Scripted::new(&[clean()]), &Mac);
        assert_eq!(dirs.path("staging").exists(), begun.is_ok(), "a refusal writes nothing");
        begun
    };
    let beta = cell("beta", ENVIRONMENT, "L1");
    assert!(begin_from("macos-latest", beta.clone(), |_| {}).is_ok(), "the control");
    for (why, native, target, edit, says) in [
        ("changed test code", "macos-latest", beta.clone(), (|cells| cells[2]["filter_kind"] = json!("test-code")) as fn(&mut Value), "test-input"),
        ("a whole tier", "macos-latest", cell("alpha", ENVIRONMENT, "L1"), |_| {}, "test-input"),
        (
            "maintenance checks",
            "macos-latest",
            beta.clone(),
            |cells| cells[2]["companions"] = json!([{"name": "sweep", "maintenance": {"cases": ["one"], "inputs": ["scripts/sweep.sh"]}}]),
            "maintenance",
        ),
        (
            "a cell of its own",
            "macos-latest",
            beta.clone(),
            |cells| cells.as_array_mut().expect("cells").push(json!({"package": "beta", "environment": "macos-latest", "gate": "L1", "reusable": true})),
            "the plan has beta/macos-latest/L1 itself",
        ),
        ("no such cell", "macos-latest", cell("gamma", ENVIRONMENT, "L1"), |_| {}, "is not a cell of the plan"),
    ] {
        let error = begin_from(native, target, edit).expect_err(why).to_string();
        assert!(error.contains(says), "{why}: {error}");
    }
}

#[test]
fn begin_refuses_usage_errors_before_writing_anything() {
    type Change = Box<dyn Fn(&mut BeginRequest, &Dirs)>;
    let cases: Vec<(&str, Change)> = vec![
        ("a cell the plan lacks", Box::new(|request, _| request.cells = vec![cell("gamma", ENVIRONMENT, "L1")])),
        ("no cells", Box::new(|request, _| request.cells.clear())),
        (
            "two environments",
            Box::new(|request, _| request.cells.push(cell("alpha", "wsl2-ubuntu", "L1"))),
        ),
        (
            "an archive lint",
            Box::new(|request, _| {
                request.mode = ExecutionMode::Archive;
                request.cells = vec![cell("alpha", ENVIRONMENT, "lint")];
            }),
        ),
        (
            "an archive feature override",
            Box::new(|request, _| {
                request.mode = ExecutionMode::Archive;
                request.features = Some("--features x".into());
            }),
        ),
        ("an escaping output", Box::new(|request, _| request.outputs = vec!["../target".into()])),
        ("a broad output", Box::new(|request, _| request.outputs = vec![".".into()])),
        ("a malformed predecessor", Box::new(|request, _| request.predecessors = vec!["abc".into()])),
        ("staging inside the checkout", Box::new(|request, dirs| request.staging = dirs.path("checkout").join("staging"))),
        ("a relative checkout", Box::new(|request, _| request.checkout = PathBuf::from("checkout"))),
        (
            "an empty filter",
            Box::new(|request, _| {
                request.filters.insert(cell("alpha", ENVIRONMENT, "L1"), " ".into());
            }),
        ),
        (
            "a filter for a cell not selected",
            Box::new(|request, _| {
                request.filters.insert(cell("beta", ENVIRONMENT, "L1"), NARROWED.into());
            }),
        ),
    ];
    for (name, change) in cases {
        let dirs = Dirs::new();
        let mut request = begin_request(&dirs, HEAD, alpha());
        change(&mut request, &dirs);
        let error = capture::begin(&request, &Scripted::new(&[clean()]), &Linux).expect_err(name);
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{name}: {error}");
        assert_eq!(error.exit_code(), 2, "{name}");
        assert!(!request.staging.exists(), "{name}: nothing is written");
    }
    let dirs = Dirs::new();
    std::fs::create_dir(dirs.path("staging")).expect("existing");
    let error = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect_err("exists");
    assert!(error.to_string().contains("must not exist yet"), "{error}");
}

// --- checkout isolation (real Git) -------------------------------------------

#[test]
fn a_snapshot_keeps_the_run_reusable_while_the_developer_checkout_changes_and_restores() {
    let dirs = Dirs::new();
    let developer = dirs.path("developer");
    let head = repository(&developer);
    let tree = git(&developer, &["rev-parse", "HEAD^{tree}"]);
    let snapshot = capture::snapshot(&developer, &ObjectId(head.clone()), &dirs.path("snapshot")).expect("snapshot");
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = snapshot.path().to_path_buf();
    request.isolation = Isolation::PrivateSnapshot;
    let session = capture::begin(&request, &GitCheckout, &Linux).expect("begun");
    assert!(session.reusable(), "a clean linked snapshot: {:?}", session.document().smoke);

    std::fs::write(developer.join("source.txt"), "edited mid-run\n").expect("edit");
    let read = std::fs::read_to_string(snapshot.path().join("source.txt")).expect("the run reads its snapshot");
    std::fs::write(developer.join("source.txt"), "committed\n").expect("restore");
    std::fs::create_dir_all(snapshot.path().join("target/debug")).expect("build output");
    std::fs::write(snapshot.path().join("target/debug/alpha"), b"binary").expect("build output");

    let (observed, collection) = passing_run(&dirs, &head, &tree);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &GitCheckout, &dirs).expect("finished");
    assert_eq!(read, "committed\n", "the developer's edit never reached the snapshot");
    assert!(finished.reusable, "{:?}", finished.after_failures);
    assert!(finished.proofs[&id_of(&observed)].checkout.admits_pass());
    snapshot.remove().expect("removed");
    assert!(!dirs.path("snapshot").exists());
}

#[test]
fn an_edit_inside_the_snapshot_is_caught_after_the_run_and_retained_without_a_passing_proof() {
    let dirs = Dirs::new();
    let developer = dirs.path("developer");
    let head = repository(&developer);
    let tree = git(&developer, &["rev-parse", "HEAD^{tree}"]);
    let snapshot = capture::snapshot(&developer, &ObjectId(head.clone()), &dirs.path("snapshot")).expect("snapshot");
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = snapshot.path().to_path_buf();
    request.isolation = Isolation::PrivateSnapshot;
    let session = capture::begin(&request, &GitCheckout, &Linux).expect("begun");
    assert!(session.reusable());

    std::fs::write(snapshot.path().join("source.txt"), "changed by the run\n").expect("contaminate");
    let (observed, collection) = passing_run(&dirs, &head, &tree);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &GitCheckout, &dirs).expect("finished");

    assert!(!finished.reusable);
    assert_eq!(finished.after.tracked, CheckOutcome::Fail);
    assert!(finished.after_failures.iter().any(|line| line.contains("source.txt")), "{:?}", finished.after_failures);
    let record = only_record(&finished);
    let proof = record.attempt_proof(&id_of(&observed)).expect("the attempt is retained with its proof");
    assert!(!proof.checkout.admits_pass());
    assert_eq!(finished.test, TestOutcome::Passed, "the tests passed; the proof is what refuses it");
}

/// A committed checkout of `source.txt` and `sparse.txt`, and its head.
///
/// Status skips an assume-unchanged entry, and a skip-worktree entry whose
/// file is present, without comparing the file, so a local edit hidden that
/// way must be reported as a tracked file differing from the index; a sparse
/// checkout's absent skip-worktree path is no edit. Each case is its own
/// test: on Windows every `git` start costs tens of milliseconds, and one
/// inspection runs five.
fn index_flag_checkout() -> (Dirs, PathBuf, ObjectId) {
    let dirs = Dirs::new();
    let developer = dirs.path("developer");
    std::fs::create_dir_all(&developer).expect("repo dir");
    std::fs::write(developer.join("sparse.txt"), "committed\n").expect("sparse");
    let head = ObjectId(repository(&developer));
    (dirs, developer, head)
}

/// Whether nothing is staged, and the paths reported as modified.
fn index_flag_modified(developer: &Path, head: &ObjectId, label: &str) -> (bool, Vec<String>) {
    let facts = GitCheckout.inspect(developer, head).unwrap_or_else(|error| panic!("{label}: {error}"));
    (facts.staged.is_empty(), facts.modified)
}

/// The clean checkout is the control.
#[test]
fn an_assume_unchanged_edit_is_a_tracked_difference() {
    let (_dirs, developer, head) = index_flag_checkout();
    let clean = index_flag_modified(&developer, &head, "clean");
    git(&developer, &["update-index", "--assume-unchanged", "source.txt"]);
    std::fs::write(developer.join("source.txt"), "hidden edit\n").expect("edit");
    let assume_unchanged = index_flag_modified(&developer, &head, "assume-unchanged");
    assert_eq!((clean, assume_unchanged), ((true, Vec::new()), (true, vec!["source.txt".to_owned()])));
}

#[test]
fn a_present_skip_worktree_edit_is_a_tracked_difference() {
    let (_dirs, developer, head) = index_flag_checkout();
    git(&developer, &["update-index", "--skip-worktree", "source.txt"]);
    std::fs::write(developer.join("source.txt"), "hidden edit\n").expect("edit");
    assert_eq!(index_flag_modified(&developer, &head, "skip-worktree"), (true, vec!["source.txt".to_owned()]));
}

#[test]
fn an_absent_sparse_skip_worktree_path_is_no_edit() {
    let (_dirs, developer, head) = index_flag_checkout();
    git(&developer, &["update-index", "--skip-worktree", "sparse.txt"]);
    std::fs::remove_file(developer.join("sparse.txt")).expect("sparse removal");
    assert_eq!(index_flag_modified(&developer, &head, "sparse"), (true, Vec::new()));
}

/// What a staged record rests on, read back from the run root by name: each
/// report and each proof member the run wrote.
struct RunFiles(PathBuf);

impl evidence_client::qualification::Availability for RunFiles {
    fn report(&self, _: &evidence_client::contracts::Observation, report: &evidence_client::contracts::ReportReference) -> Retained {
        self.read(&report.path)
    }
    fn proof(&self, _: &evidence_client::contracts::Observation, _: evidence_client::qualification::ProofFile) -> Retained {
        Retained::Unchecked
    }
    fn supplemental(&self, _: &evidence_client::contracts::Observation, reference: &evidence_client::contracts::SupplementalRef) -> Retained {
        self.read(&reference.name)
    }
}

impl RunFiles {
    fn read(&self, name: &str) -> Retained {
        std::fs::read(self.0.join(name)).map_or(Retained::Unretained { holder: "nobody".into() }, Retained::Bytes)
    }
}

/// Captures one passing `alpha` L1 run from a checkout `isolation`
/// describes, with or without its expected listing, and decides the staged
/// record under the version-11 plan.
fn captured_and_decided(isolation: Isolation, listing: bool) -> (Finished, CellRecord, VerificationResult) {
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, alpha());
    begin.isolation = isolation;
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    if !listing {
        std::fs::remove_file(dirs.path("run").join("alpha-L1.expected.json")).expect("the listing step failed");
    }
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs).expect("finished");
    let record = only_record(&finished);
    let result = crate::execution::decide_v11(crate::execution::record_candidates(&record), &RunFiles(dirs.path("run")));
    (finished, record, result)
}

#[test]
fn an_unavailable_listing_leaves_a_captured_pass_unproved_through_record_and_qualification() {
    let target = cell("alpha", ENVIRONMENT, "L1");
    let accepted = |result: &VerificationResult| result.accepted_evidence.iter().any(|accepted| accepted.cell == target);
    let reasons = |result: &VerificationResult| {
        result.decisions.iter().find(|decision| decision.cell == target).expect("decided").reasons.clone()
    };

    let (finished, record, result) = captured_and_decided(Isolation::DisposableCheckout, true);
    assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
    assert_eq!(record.attempt_proofs().len(), 1);
    assert!(accepted(&result), "the control qualifies: {:?}", reasons(&result));

    for isolation in [Isolation::Shared, Isolation::DisposableCheckout] {
        let (finished, record, result) = captured_and_decided(isolation, false);
        assert!(!finished.reusable, "{isolation:?}: an attempt with an unproved observation earns no reuse");
        assert!(finished.unproved.iter().any(|line| line.contains("no expected listing")), "{:?}", finished.unproved);
        assert_eq!(finished.test, TestOutcome::Passed, "the tests passed; the missing proof is what refuses it");
        assert!(record.attempt_proofs().is_empty(), "{isolation:?}");
        assert!(!accepted(&result), "{isolation:?}: {result:?}");
        assert!(
            reasons(&result).iter().any(|reason| reason.starts_with("execution-unproved: ")),
            "{isolation:?}: {:?}",
            reasons(&result)
        );
    }
}

/// The changed-fixture reader the v11 plan narrows alpha's ubuntu L1 to.
const READER: &str = "test(=reads_the_changed_fixture)";

/// Keeps the v11 plan's narrowed alpha ubuntu L1 reader, which
/// [`crate::execution::v11_plan_document`] strips by default.
fn narrowed_alpha(plan: &mut Value) {
    for list in ["cells", "reporting_requirements"] {
        for row in plan[list].as_array_mut().expect("rows") {
            if row["package"] == "alpha" && row["environment"] == ENVIRONMENT && row["gate"] == "L1" {
                let owner = if list == "cells" { row } else { &mut row["coverage"] };
                owner["test_filter"] = json!(READER);
            }
        }
    }
}

/// Captures one passing L1 run of each `(package, filter)` in one session,
/// the run binding that filter, under the v11 plan with alpha narrowed;
/// finishes it and decides every staged record. Each observation carries
/// its planned filter, as `record_cells` writes it from the plan.
fn captured_selection(selected: &[(&str, Option<&str>)]) -> (Finished, VerificationResult) {
    let dirs = Dirs::new();
    let l1 = |package: &str| cell(package, ENVIRONMENT, "L1");
    let mut begin = begin_request(&dirs, HEAD, selected.iter().map(|(package, _)| l1(package)).collect());
    begin.plan = serde_json::to_vec(&crate::execution::v11_plan_document(narrowed_alpha)).expect("plan");
    begin.filters = selected.iter().filter_map(|(package, filter)| filter.map(|filter| (l1(package), filter.to_owned()))).collect();
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let mut observations = Vec::new();
    for (package, _) in selected {
        let report = report_bytes(package);
        dirs.write_run(&format!("{package}-L1.xml"), &report);
        dirs.write_run(&format!("{package}-L1.expected.json"), format!(r#"{{"tests":["{package}::works"]}}"#).as_bytes());
        let planned = (*package == "alpha").then_some(READER);
        observations.push(observation(&Observed { filter: planned, ..Observed::new(package, "pass", &report) }));
    }
    let request = finish_request(&dirs, &session, Some(collection_at(HEAD, TREE, &observations)));
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
    let candidates = finished
        .bundle
        .manifest()
        .targets
        .iter()
        .flat_map(|target| crate::execution::record_candidates(&finished.bundle.record(target).expect("staged record")))
        .collect();
    let result = crate::execution::decide_v11_with(narrowed_alpha, candidates, &RunFiles(dirs.path("run")));
    (finished, result)
}

/// The filter each finished proof records, by its cell's package.
fn proved_filters(finished: &Finished) -> BTreeMap<String, Option<String>> {
    finished
        .proofs
        .values()
        .map(|proof| {
            let Selection::Tests { filter, .. } = &proof.coverage.selection else { panic!("a test selection") };
            (proof.binding.cell.package.clone(), filter.clone().map(|filter| filter.expression))
        })
        .collect()
}

fn decided(result: &VerificationResult, package: &str) -> evidence_client::CellDecision {
    result.decisions.iter().find(|decision| decision.cell == cell(package, ENVIRONMENT, "L1")).expect("decided").clone()
}

#[test]
fn a_captured_narrowed_reader_proves_its_planned_filter_and_qualifies() {
    let (finished, result) = captured_selection(&[("alpha", Some(READER))]);
    assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
    assert_eq!(proved_filters(&finished), BTreeMap::from([("alpha".to_owned(), Some(READER.to_owned()))]));
    let alpha = decided(&result, "alpha");
    assert_eq!(alpha.state, CellState::Accepted, "{:?}", alpha.reasons);
}

/// One capture of a narrowed reader beside a whole-tier cell: each proof
/// states its own cell's selection, and both qualify.
#[test]
fn one_capture_of_differently_selected_cells_proves_each_cells_own_filter() {
    let (finished, result) = captured_selection(&[("alpha", Some(READER)), ("schematic-gen", None)]);
    assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
    assert_eq!(
        proved_filters(&finished),
        BTreeMap::from([("alpha".to_owned(), Some(READER.to_owned())), ("schematic-gen".to_owned(), None)])
    );
    for package in ["alpha", "schematic-gen"] {
        let decision = decided(&result, package);
        assert_eq!(decision.state, CellState::Accepted, "{package}: {:?}", decision.reasons);
    }
}

/// The control: a cell run with another selection than its plan's is
/// smoke before launch, its proof records what actually ran, and the
/// verifier refuses that cell, whichever way the selection differs.
#[test]
fn a_cell_captured_with_another_selection_than_planned_is_smoke_and_refused() {
    for (package, filter) in [("alpha", None), ("schematic-gen", Some(READER))] {
        let (finished, result) = captured_selection(&[(package, filter)]);
        assert!(!finished.reusable, "{package}");
        assert_eq!(proved_filters(&finished)[package], filter.map(str::to_owned), "the proof states the run's selection");
        let decision = decided(&result, package);
        assert_ne!(decision.state, CellState::Accepted, "{package}");
        assert!(decision.reasons.iter().any(|reason| reason.starts_with("execution-filter: ")), "{package}: {:?}", decision.reasons);
    }
}

#[test]
fn an_accidental_ignored_input_is_refused_and_a_declared_build_output_accepted() {
    let dirs = Dirs::new();
    let checkout = dirs.path("repo");
    let head = repository(&checkout);
    std::fs::create_dir_all(checkout.join("target/debug")).expect("target");
    std::fs::write(checkout.join("target/debug/alpha"), b"binary").expect("target");
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = checkout.clone();
    let declared = capture::begin(&request, &GitCheckout, &Linux).expect("declared output");
    assert!(declared.reusable(), "target/ is declared: {:?}", declared.document().smoke);

    std::fs::write(checkout.join("generated.log"), b"stray input").expect("stray");
    request.staging = dirs.path("staging-2");
    let stray = capture::begin(&request, &GitCheckout, &Linux).expect("smoke");
    assert_eq!(stray.document().before.ignored, CheckOutcome::Fail);
    assert_eq!(codes(&stray), [SmokeCode::DirtyCheckout]);
    assert!(stray.document().smoke[0].detail.contains("generated.log"), "{:?}", stray.document().smoke);

    request.outputs = Vec::new();
    request.staging = dirs.path("staging-3");
    std::fs::remove_file(checkout.join("generated.log")).expect("cleanup");
    let undeclared = capture::begin(&request, &GitCheckout, &Linux).expect("smoke");
    assert_eq!(undeclared.document().before.ignored, CheckOutcome::Fail, "an undeclared target/ is contamination");
}

/// A declared output covers its own directory, never a same-named one
/// nested elsewhere: a companion's `tools/test-audit/node_modules` is
/// contamination under a root `node_modules` declaration, and generated
/// output once its exact directory is declared.
#[test]
fn a_nested_dependency_directory_is_accepted_only_when_declared_by_its_exact_path() {
    let dirs = Dirs::new();
    let checkout = dirs.path("repo");
    let head = repository(&checkout);
    std::fs::write(checkout.join(".git/info/exclude"), "node_modules/\n").expect("exclude");
    for install in ["node_modules", "tools/test-audit/node_modules"] {
        std::fs::create_dir_all(checkout.join(install)).expect("install");
        std::fs::write(checkout.join(install).join("x.js"), b"dependency").expect("install");
    }
    let mut request = begin_request(&dirs, &head, alpha());
    request.checkout = checkout.clone();
    request.outputs = vec!["target".into(), "node_modules".into()];
    let root_only = capture::begin(&request, &GitCheckout, &Linux).expect("smoke");
    assert_eq!(root_only.document().before.ignored, CheckOutcome::Fail);
    assert_eq!(codes(&root_only), [SmokeCode::DirtyCheckout]);
    assert!(
        root_only.document().smoke[0].detail.contains("tools/test-audit/node_modules"),
        "{:?}",
        root_only.document().smoke
    );

    request.outputs.push("tools/test-audit/node_modules".into());
    request.staging = dirs.path("staging-2");
    let exact = capture::begin(&request, &GitCheckout, &Linux).expect("declared output");
    assert!(exact.reusable(), "the nested install is declared: {:?}", exact.document().smoke);
}

// --- finish ------------------------------------------------------------------

#[test]
fn a_changed_session_document_is_refused() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let path = dirs.path("staging").join(capture::SESSION_FILE);
    let original = std::fs::read_to_string(&path).expect("session");
    std::fs::write(&path, original.replace("\"mode\":\"native\"", "\"mode\":\"archive\"")).expect("tamper");

    let error = finish_with(&finish_request(&dirs, &session, Some(collection.clone())), &Scripted::new(&[clean()]), &dirs)
        .expect_err("refused");
    assert!(error.to_string().contains("changed after capture begin"), "{error}");
    std::fs::write(&path, original).expect("restore");
    let mut request = finish_request(&dirs, &session, Some(collection));
    request.session = "0".repeat(64);
    assert!(finish_with(&request, &Scripted::new(&[clean()]), &dirs).is_err(), "another session's identity");
}

/// Reads a file, then rewrites it as a concurrent writer would.
struct TamperAfterRead;

#[async_trait]
impl LocalBytes for TamperAfterRead {
    async fn read(&self, path: &Path, limit: u64) -> Result<Option<Vec<u8>>, EvidenceError> {
        let bytes = NativeFiles.read(path, limit).await?;
        if bytes.is_some() {
            std::fs::write(path, b"<testsuites tampered=\"after the copy\"/>").expect("tamper");
        }
        Ok(bytes)
    }
}

#[test]
fn a_member_changed_after_its_copy_is_never_read_again_and_a_mismatched_one_is_unavailable() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    let report = report_bytes("alpha");
    let finished = ready(capture::finish(
        &finish_request(&dirs, &session, Some(collection)),
        &Scripted::new(&[clean()]),
        &EmptyTree,
        &TamperAfterRead,
        &dirs.store(),
    ))
    .expect("finished");
    assert_ne!(std::fs::read(dirs.path("run/alpha-L1.xml")).expect("source"), report, "the source was rewritten");
    let record = only_record(&finished);
    let id = id_of(&observed);
    let attachment = record
        .attachments_of(&id)
        .into_iter()
        .find(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .expect("report attachment");
    let Availability::Available(blob) = &attachment.availability else {
        panic!("the validated copy is the one recorded: {attachment:?}");
    };
    assert!(blob.matches(&report));
    assert_eq!(finished.bundle.member(&evidence_client::pending::MemberRef::of(&report)).expect("member"), report);

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    dirs.write_run("alpha-L1.xml", b"<testsuites other=\"bytes\"/>");
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs).expect("finished");
    let record = only_record(&finished);
    let id = id_of(&observed);
    let attachment = record
        .attachments_of(&id)
        .into_iter()
        .find(|attachment| attachment.reference_kind == ReferenceKind::Report)
        .expect("report attachment");
    assert!(matches!(attachment.availability, Availability::Unavailable { .. }), "{attachment:?}");
    assert!(record.proof_blobs(&id_of(&observed)).is_none(), "a pass without its report bytes proves nothing");
}

fn failing_lint(head: &str, tree: &str) -> (CommandObservation, Vec<u8>) {
    let status = format!(r#"{{"package":"alpha","job":"lint","environment":"{ENVIRONMENT}","result":"failure"}}"#).into_bytes();
    let body = CommandObservationBody {
        repository_id: RepositoryContext::rusty_biscuit().repository_id,
        environment: ENVIRONMENT.into(),
        head: head.into(),
        tree: tree.into(),
        run: CommandRun { workflow: "local".into(), run_id: "capture-1".into(), attempt: 1 },
        package: "alpha".into(),
        gate: "lint".into(),
        gate_input_identity: "a".repeat(64),
        invocation: Invocation { command: "lint".into(), target_kinds: Vec::new(), dependents: Vec::new(), companions: Vec::new() },
        outcome: "fail".into(),
        status: ArtifactRef { reference: "lint-status.json".into(), sha256: biscuit_hash::sha256_hash_bytes(&status), bytes: status.len() as u64 },
        completion: None,
        retry_of: None,
    };
    (CommandObservation::new(body).expect("observation"), status)
}

#[test]
fn failed_cancelled_and_incomplete_attempts_are_retained_and_never_pass() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", b"{}");
    let failed = observation(&Observed::new("alpha", "fail", &report));
    let mut request = finish_request(&dirs, &session, Some(collection_at(HEAD, TREE, &[failed])));
    request.outcome = AttemptOutcome::Failed;
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a failure is recorded");
    assert_eq!(finished.test, TestOutcome::Failed);
    assert!(!finished.reusable);
    assert!(dirs.store().bundle(finished.bundle.id()).expect("readable").is_some(), "retained for replay");

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    let mut request = finish_request(&dirs, &session, Some(collection));
    request.outcome = AttemptOutcome::Cancelled;
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a cancelled run is recorded");
    assert_eq!(finished.test, TestOutcome::Incomplete, "a cancelled run never reports a pass");
    assert!(!finished.reusable);
    assert_eq!(finished.after.head, CheckOutcome::Unchecked);
    assert!(!only_record(&finished).attempt_proof(&id_of(&observed)).expect("proof").checkout.admits_pass());

    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, vec![cell("alpha", ENVIRONMENT, "lint")]);
    begin.outputs = Vec::new();
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (lint, status) = failing_lint(HEAD, TREE);
    dirs.write_run("lint-status.json", &status);
    let mut request = finish_request(&dirs, &session, None);
    request.commands = vec![CommandCapture { observation: lint.canonical().into_bytes(), argv: vec!["just".into(), "lint".into()], build: None }];
    request.outcome = AttemptOutcome::Failed;
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a lint with no completion is recorded");
    let record = only_record(&finished);
    assert_eq!(record.command_groups()[0].observations()[0].body().completion, None);
    let proof = record.attempt_proof(lint.id()).expect("the command attempt's proof");
    assert_eq!(proof.binding.original, OriginalContext::Run(lint.body().run.clone()));
    assert_eq!(proof.coverage.selection, Selection::Command { argv: vec!["just".into(), "lint".into()], target_kinds: Vec::new() });
    assert_eq!(proof.execution.tools.nextest, None);
}

#[test]
fn finish_leaves_out_results_outside_the_plan_and_refuses_a_planned_cell_it_did_not_bind() {
    for writes in [ProofWrites::AttemptProof, ProofWrites::Legacy] {
        let dirs = Dirs::new();
        let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
        let (passed, _) = passing_run(&dirs, HEAD, TREE);
        let report = report_bytes("gamma");
        let other = |package: &str, filter| observation(&Observed { filter, ..Observed::new(package, "pass", &report) });

        let mut request = finish_request(&dirs, &session, Some(collection_at(HEAD, TREE, &[passed.clone(), other("gamma", None)])));
        request.writes = writes;
        let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
        assert_eq!(finished.outside_plan, [cell("gamma", ENVIRONMENT, "L1")]);
        assert_eq!(finished.test, TestOutcome::Passed);
        assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
        assert_eq!(finished.proofs.keys().collect::<Vec<_>>(), [&id_of(&passed)], "no proof is made for it");
        assert_eq!(only_record(&finished).header().cell, alpha()[0]);

        let mut request = finish_request(&dirs, &session, Some(collection_at(HEAD, TREE, &[passed, other("beta", Some(NARROWED))])));
        request.writes = writes;
        let error = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect_err("beta is planned").to_string();
        assert!(error.contains("which the capture did not select"), "{error}");
    }
}

#[test]
fn legacy_writes_stage_exactly_what_recording_stages_today() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let mut request = finish_request(&dirs, &session, Some(collection.clone()));
    request.writes = ProofWrites::default();
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
    assert_eq!(finished.writes, ProofWrites::Legacy, "legacy is the default");

    let direct = Dirs::new();
    let plan = session.plan().clone();
    let today = recording::RecordingRequest {
        context: RepositoryContext::rusty_biscuit(),
        scope: Scope::PullRequest(7),
        source: crate::recording::source(),
        plan,
        collection,
        run_root: dirs.path("run"),
    };
    let recorded = ready(recording::record(&today, &EmptyTree, &NativeFiles, &direct.store())).expect("recorded");
    assert_eq!(finished.bundle.id(), recorded.bundle.id(), "the same manifest, byte for byte");
    assert_eq!(finished.bundle.manifest(), recorded.bundle.manifest());
    for member in &recorded.bundle.manifest().members {
        assert_eq!(finished.bundle.member(member).expect("member"), recorded.bundle.member(member).expect("member"));
    }
    assert_eq!(only_record(&finished).generation(), 1);
}

#[test]
fn attempt_proof_writes_key_each_proof_by_its_original_id_and_bind_the_original_context() {
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, alpha());
    begin.predecessors = vec!["e".repeat(64)];
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (observed, collection) = passing_run(&dirs, HEAD, TREE);
    dirs.write_run("browser.json", br#"{"suite":"alpha-browser","passed":true}"#);
    let mut request = finish_request(&dirs, &session, Some(collection.clone()));
    request.companions = vec![CompanionOutcome {
        package: "alpha".into(),
        gate: "L1".into(),
        name: "browser".into(),
        outcome: "pass".into(),
        reports: vec!["browser.json".into()],
    }];
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");

    let record = only_record(&finished);
    let id = id_of(&observed);
    assert_eq!(record.generation(), 2);
    assert_eq!(record.attempt_proofs().keys().collect::<Vec<_>>(), [&id]);
    let proof = record.attempt_proof(&id).expect("proof");
    let collection_id = record.groups()[0].collection_id().to_owned();
    assert_eq!(proof.binding.cell, cell("alpha", ENVIRONMENT, "L1"));
    assert_eq!((proof.binding.head.as_str(), proof.binding.tree.as_str()), (HEAD, TREE));
    assert_eq!(proof.binding.original, OriginalContext::Collection(collection_id));
    assert!(proof.checkout.admits_pass());
    assert_eq!(proof.execution.platform.target.as_deref(), Some("x86_64-unknown-linux-gnu"));
    assert_eq!(proof.execution.build.as_ref().unwrap().features, Vec::<String>::new());
    assert_eq!(proof.coverage.selection, Selection::Tests { filter: None, listing: "alpha-L1.expected.json".into() });
    assert_eq!(proof.coverage.companions[0].references, ["browser.json"]);
    let blobs = record.supplemental_blobs(&id).expect("every proof member is retrievable");
    assert_eq!(blobs.len(), 2, "the listing and the companion report");
    for blob in blobs {
        let member = evidence_client::pending::MemberRef { sha256: blob.sha256.clone(), bytes: blob.bytes };
        assert!(finished.bundle.member(&member).is_ok(), "{} is staged", blob.sha256);
    }
    assert_eq!(finished.proofs[&id], *proof, "what is returned is what is staged");

    let predecessor = "e".repeat(64);
    let (lint, status) = failing_lint(HEAD, TREE);
    let retrying = CommandObservation::new(CommandObservationBody { retry_of: Some(predecessor.clone()), ..lint.body().clone() })
        .expect("a retry");
    for bound in [false, true] {
        let dirs = Dirs::new();
        let mut begin = begin_request(&dirs, HEAD, vec![cell("alpha", ENVIRONMENT, "lint")]);
        if bound {
            begin.predecessors = vec![predecessor.clone()];
        }
        let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
        dirs.write_run("lint-status.json", &status);
        let mut request = finish_request(&dirs, &session, None);
        request.commands = vec![CommandCapture { observation: retrying.canonical().into_bytes(), argv: vec!["just".into(), "lint".into()], build: None }];
        let error = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect_err("not recordable");
        assert!(
            error.to_string().contains("nor the predecessor of a carried chain of its cell"),
            "bound or not, a command observation of a later run carries what it retries: {error}"
        );
    }

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", b"{}");
    let first = observation(&Observed::new("alpha", "fail", &report));
    let mut retry = observation(&Observed { run: "run2", ..Observed::new("alpha", "pass", &report) });
    retry["retry_of"] = json!(id_of(&first));
    retry.as_object_mut().expect("object").remove("observation_id");
    let body = crate::recording::lossless(&retry).as_object().expect("object").clone();
    retry["observation_id"] = evidence_client::canonical::observation_identity(&body).into();
    let collection = collection_at(HEAD, TREE, &[first.clone(), retry.clone()]);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs)
        .expect("a retry within the run needs no declared predecessor");
    let record = only_record(&finished);
    assert!(record.attempt_proof(&id_of(&first)).is_some() && record.attempt_proof(&id_of(&retry)).is_some());
}

#[test]
fn an_archive_capture_records_its_verdict_and_a_native_one_refuses_any() {
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, vec![cell("alpha", "wsl2-ubuntu", "L1")]);
    begin.mode = ExecutionMode::Archive;
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Wsl2).expect("begun");
    assert!(session.reusable(), "{:?}", session.document().smoke);
    let report = report_bytes("alpha");
    dirs.write_run("alpha-L1.xml", &report);
    dirs.write_run("alpha-L1.expected.json", b"{}");
    let observed = observation(&Observed::new("alpha", "pass", &report));
    let text = String::from_utf8(collection_at(HEAD, TREE, std::slice::from_ref(&observed))).expect("text");
    let collection = text.replace(&format!("\"environment\":\"{ENVIRONMENT}\""), "\"environment\":\"wsl2-ubuntu\"").into_bytes();
    let mut request = finish_request(&dirs, &session, Some(collection.clone()));
    let error = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect_err("no verdict");
    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    request.archive = Some(ArchiveProof { verdict: ArchiveVerdict::Verified, build_key: "a1b2".into(), archive_sha256: "f".repeat(64) });
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
    let proof = finished.proofs.values().next().expect("proof");
    assert_eq!(proof.execution.archive.as_ref().map(|archive| archive.verdict), Some(ArchiveVerdict::Verified));
    assert!(proof.execution.platform.wsl2);

    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let mut request = finish_request(&dirs, &session, Some(collection));
    request.archive = Some(ArchiveProof { verdict: ArchiveVerdict::Verified, build_key: "a1b2".into(), archive_sha256: "f".repeat(64) });
    assert!(matches!(finish_with(&request, &Scripted::new(&[clean()]), &dirs), Err(EvidenceError::InvalidInput(_))));
}

struct Wsl2;

impl HostFacts for Wsl2 {
    fn platform(&self) -> Result<HostPlatform, EvidenceError> {
        HostPlatform::new("linux", true, "x86_64")
    }
}

#[test]
fn no_home_path_environment_variable_or_credential_reaches_a_proof_or_a_staged_member() {
    let dirs = Dirs::new();
    let session = capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let (_, collection) = passing_run(&dirs, HEAD, TREE);
    let finished = finish_with(&finish_request(&dirs, &session, Some(collection)), &Scripted::new(&[clean()]), &dirs).expect("finished");

    let mut forbidden: Vec<String> = vec![dirs.temp.path().display().to_string()];
    if let Ok(real) = std::fs::canonicalize(dirs.temp.path()) {
        forbidden.push(real.display().to_string());
    }
    if let Some(home) = std::env::home_dir() {
        forbidden.push(home.display().to_string());
    }
    forbidden.extend(["GITHUB_TOKEN", "AWS_", "EVIDENCE_", "BISCUIT_CI_", "secret_access_key"].map(str::to_owned));
    let mut staged = Vec::new();
    for member in &finished.bundle.manifest().members {
        staged.push(String::from_utf8_lossy(&finished.bundle.member(member).expect("member")).into_owned());
    }
    for text in &staged {
        for needle in &forbidden {
            assert!(!text.contains(needle.as_str()), "a staged member names {needle:?}: {text}");
        }
    }
    assert!(staged.iter().any(|text| text.contains("\"attempt_proofs\"")), "the proofs are among the members checked");
}

// --- session document robustness ---------------------------------------------

#[test]
fn the_session_reader_refuses_absent_null_wrong_type_and_empty_load_bearing_fields() {
    let dirs = Dirs::new();
    capture::begin(&begin_request(&dirs, HEAD, alpha()), &Scripted::new(&[clean()]), &Linux).expect("begun");
    let bytes = std::fs::read(dirs.path("staging").join(capture::SESSION_FILE)).expect("session");
    let valid: Value = serde_json::from_slice(&bytes).expect("json");
    assert!(SessionDocument::load(&bytes).is_ok());

    let load = |value: &Value| SessionDocument::load(value.to_string().as_bytes());
    let required = [
        "kind", "schema_version", "plan_sha256", "head", "tree", "cells", "mode", "predecessors", "isolation", "checkout",
        "outputs", "before", "host", "smoke",
    ];
    for field in required {
        let mut absent = valid.clone();
        absent.as_object_mut().expect("object").remove(field);
        assert!(load(&absent).is_err(), "absent {field}");
        let mut null = valid.clone();
        null[field] = Value::Null;
        assert!(load(&null).is_err(), "null {field}");
        let mut wrong = valid.clone();
        wrong[field] = if valid[field].is_number() { json!("7") } else { json!(7) };
        assert!(load(&wrong).is_err(), "wrong type {field}");
    }
    for (field, empty) in [
        ("plan_sha256", json!("")),
        ("head", json!("")),
        ("tree", json!("")),
        ("cells", json!([])),
        ("mode", json!("")),
        ("isolation", json!("")),
        ("checkout", json!("")),
        ("before", json!({})),
        ("host", json!({})),
    ] {
        let mut changed = valid.clone();
        changed[field] = empty;
        assert!(load(&changed).is_err(), "empty {field}");
    }
    for (field, value) in [("filter", json!(null)), ("filter", json!("")), ("features", json!(1)), ("unknown", json!(true))] {
        let mut changed = valid.clone();
        changed[field] = value.clone();
        assert!(load(&changed).is_err(), "{field} = {value}");
    }
    // A kind says why a filter selects what it does, at either level; the
    // kind every earlier session meant is left out.
    for (filter, kind, valid_kind) in [
        (Some(NARROWED), json!("test-code"), true),
        (Some(NARROWED), json!("test-input"), true),
        (Some(NARROWED), json!("Test-Code"), false),
        (Some(NARROWED), json!(""), false),
        (Some(NARROWED), json!(null), false),
        (Some(NARROWED), json!(1), false),
        (None, json!("test-code"), false),
    ] {
        let mut changed = valid.clone();
        if let Some(filter) = filter {
            changed["filter"] = json!(filter);
        }
        changed["filter_kind"] = kind.clone();
        let loaded = load(&changed);
        assert_eq!(loaded.is_ok(), valid_kind, "filter {filter:?}, kind {kind}: {loaded:?}");
    }
    // A per-cell filter is one form of one selection: never null or empty,
    // never beside a top-level one, and never a shared filter spelled per
    // cell, so a session has one canonical spelling.
    for (top, own) in [(None, json!(null)), (None, json!("")), (Some(NARROWED), json!(NARROWED)), (None, json!(NARROWED))] {
        let mut changed = valid.clone();
        if let Some(top) = top {
            changed["filter"] = json!(top);
        }
        changed["cells"][0]["filter"] = own.clone();
        assert!(load(&changed).is_err(), "top {top:?}, cell {own}");
    }
    let mut later = valid.clone();
    later["schema_version"] = json!(2);
    assert!(matches!(load(&later), Err(evidence_client::contracts::DocumentError::Incompatible { .. })));

    let text = String::from_utf8(bytes.clone()).expect("text");
    let duplicate = text.replacen("{", &format!("{{\"head\":\"{HEAD}\","), 1);
    assert!(SessionDocument::load(duplicate.as_bytes()).is_err(), "a duplicate key");
    let trailing = format!("{text} {{}}");
    assert!(SessionDocument::load(trailing.as_bytes()).is_err(), "trailing content");
}

// --- Local commands and companions --------------------------------------------

/// Gives `alpha`'s ubuntu `gate` cell, and its reporting requirement, the
/// one companion suite `frontend` in place of any other.
fn owing_frontend(gate: &'static str) -> impl Fn(&mut Value) {
    move |plan: &mut Value| {
        for row in plan["cells"].as_array_mut().expect("cells") {
            if row["package"] == "alpha" && row["environment"] == ENVIRONMENT && row["gate"] == gate {
                row["companions"] = json!([{"counts": null, "counts_reason": "fixture", "environment": ENVIRONMENT,
                    "name": "frontend", "recipe": "just frontend"}]);
            }
        }
        for row in plan["reporting_requirements"].as_array_mut().expect("requirements") {
            if row["package"] == "alpha" && row["environment"] == ENVIRONMENT && row["gate"] == gate {
                row["coverage"]["companions"] = json!(["frontend"]);
            }
        }
    }
}

/// `companion_suites.py --out` for one passing or failing `frontend` run.
fn frontend_results(outcome: &str) -> Vec<u8> {
    json!({"frontend": {"outcome": outcome, "duration_s": 3, "counts": null}}).to_string().into_bytes()
}

fn write_members(dirs: &Dirs, members: &[(String, Vec<u8>)]) {
    for (name, bytes) in members {
        let path = dirs.path("run").join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("member dir");
        std::fs::write(path, bytes).expect("member");
    }
}

/// A hook test cell owing a companion suite: its activity, citing the
/// public companion record, qualifies the pass; without it the capture says
/// the cell is unproved and the verifier refuses it.
#[test]
fn a_companion_bearing_test_cell_qualifies_with_its_companions_and_is_refused_without_them() {
    let target = cell("alpha", ENVIRONMENT, "L1");
    let run = |companions: Option<&str>| {
        let dirs = Dirs::new();
        let mut begin = begin_request(&dirs, HEAD, alpha());
        begin.plan = serde_json::to_vec(&crate::execution::v11_plan_document(owing_frontend("L1"))).expect("plan");
        let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
        let (_, collection) = passing_run(&dirs, HEAD, TREE);
        let mut request = finish_request(&dirs, &session, Some(collection));
        if let Some(outcome) = companions {
            let (activities, record) = capture::local_companions(&session, &target, &frontend_results(outcome)).expect("projected");
            write_members(&dirs, std::slice::from_ref(&record));
            request.companions = activities;
        }
        let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
        let record = only_record(&finished);
        let result = crate::execution::decide_v11_with(
            owing_frontend("L1"),
            crate::execution::record_candidates(&record),
            &RunFiles(dirs.path("run")),
        );
        let decision = result.decisions.iter().find(|decision| decision.cell == target).expect("decided").clone();
        (finished, decision)
    };

    let (finished, decision) = run(Some("success"));
    assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
    let proof = finished.proofs.values().next().expect("proof");
    assert_eq!(proof.coverage.companions[0].references, ["companions-alpha-L1-ubuntu-latest.json"]);
    assert_eq!(decision.state, CellState::Accepted, "{:?}", decision.reasons);

    for companions in [None, Some("failure")] {
        let (finished, decision) = run(companions);
        assert!(!finished.reusable, "{companions:?}");
        assert_ne!(decision.state, CellState::Accepted, "{companions:?}");
        assert!(decision.reasons.iter().any(|reason| reason.starts_with("execution-companions: ")), "{:?}", decision.reasons);
        if companions.is_none() {
            assert!(
                finished.unproved.iter().any(|line| line.contains("requires companion suite frontend")),
                "{:?}",
                finished.unproved
            );
        }
    }
}

/// The two companion records the planner attaches to `test-toolkit`'s
/// `ubuntu-latest` L1 cell, as `ci_planner::policy::companion_records` writes
/// them for the registry's `test-audit-*` suites (here on `alpha`).
fn owing_test_audit(plan: &mut Value) {
    for row in plan["cells"].as_array_mut().expect("cells") {
        if row["package"] == "alpha" && row["environment"] == ENVIRONMENT && row["gate"] == "L1" {
            row["companions"] = json!([
                {"counts": null, "counts_reason": "typecheck gate reports no test counts", "environment": ENVIRONMENT,
                 "name": "test-audit-typecheck", "recipe": "pnpm --dir tools/test-audit typecheck"},
                {"counts": "vitest", "counts_args": "--reporter=json --outputFile={out}", "environment": ENVIRONMENT,
                 "name": "test-audit-vitest", "recipe": "pnpm --dir tools/test-audit test"},
            ]);
        }
    }
    for row in plan["reporting_requirements"].as_array_mut().expect("requirements") {
        if row["package"] == "alpha" && row["environment"] == ENVIRONMENT && row["gate"] == "L1" {
            row["coverage"]["companions"] = json!(["test-audit-typecheck", "test-audit-vitest"]);
        }
    }
}

/// The shared producer path of the hook and a rig leg: the results document
/// `companion_suites.py` staged for the registry's test-audit suites
/// (`staged_companions`), carried into the capture and judged by the
/// verifier. Both recorded passes qualify; a suite the producer did not run,
/// or no staged results at all, leave the cell unproved and refused.
#[test]
fn staged_registry_companions_qualify_only_when_every_planned_suite_passed() {
    let target = cell("alpha", ENVIRONMENT, "L1");
    let typecheck = json!({"outcome": "success", "duration_s": 4.2, "reason": "typecheck gate reports no test counts"});
    let vitest = json!({"outcome": "success", "duration_s": 2.0,
        "counts": {"total": 4, "passed": 4, "failed": 0, "skipped": 0, "errored": 0}});
    let run = |results: Option<Value>| {
        let dirs = Dirs::new();
        let mut begin = begin_request(&dirs, HEAD, alpha());
        begin.plan = serde_json::to_vec(&crate::execution::v11_plan_document(owing_test_audit)).expect("plan");
        let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
        let (_, collection) = passing_run(&dirs, HEAD, TREE);
        let staged = dirs.path("evidence").join("companions").join("alpha-L1.json");
        if let Some(results) = &results {
            std::fs::create_dir_all(staged.parent().expect("parent")).expect("dir");
            std::fs::write(&staged, results.to_string()).expect("results");
        }
        let mut request = finish_request(&dirs, &session, Some(collection));
        request.companions = capture::staged_companions(&session, &target, std::slice::from_ref(&staged), &dirs.path("run")).expect("staged");
        let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
        let record = only_record(&finished);
        let result = crate::execution::decide_v11_with(
            owing_test_audit,
            crate::execution::record_candidates(&record),
            &RunFiles(dirs.path("run")),
        );
        let decision = result.decisions.iter().find(|decision| decision.cell == target).expect("decided").clone();
        (request.companions.len(), finished, decision)
    };

    let (activities, finished, decision) =
        run(Some(json!({"test-audit-typecheck": typecheck, "test-audit-vitest": vitest})));
    assert_eq!(activities, 2);
    assert!(finished.reusable && finished.unproved.is_empty(), "{:?}", finished.unproved);
    assert_eq!(decision.state, CellState::Accepted, "{:?}", decision.reasons);

    for (label, results) in [("one suite unrun", Some(json!({"test-audit-vitest": vitest}))), ("nothing staged", None)] {
        let (_, finished, decision) = run(results);
        assert!(!finished.reusable, "{label}");
        assert!(
            finished.unproved.iter().any(|line| line.contains("requires companion suite test-audit-typecheck")),
            "{label}: {:?}",
            finished.unproved
        );
        assert_ne!(decision.state, CellState::Accepted, "{label}");
        assert!(decision.reasons.iter().any(|reason| reason.starts_with("execution-companions: ")), "{label}: {:?}", decision.reasons);
    }
}

/// A cell's ordinary suites and its maintenance attachments are staged in
/// two documents, and one record holds both. A suite in both is refused.
#[test]
fn companions_staged_in_two_documents_are_recorded_together() {
    let target = cell("alpha", ENVIRONMENT, "L1");
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, alpha());
    begin.plan = serde_json::to_vec(&crate::execution::v11_plan_document(owing_test_audit)).expect("plan");
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let place = |name: &str, suite: &str| {
        let path = dirs.path("evidence").join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(&path, json!({suite: {"outcome": "success", "duration_s": 1.0}}).to_string()).expect("results");
        path
    };
    let ordinary = place("companions/alpha-L1.json", "test-audit-typecheck");
    let attached = place("companions/L1/alpha/companions.json", "test-audit-vitest");
    let absent = dirs.path("evidence").join("companions/none.json");

    let both = capture::staged_companions(&session, &target, &[ordinary.clone(), absent, attached], &dirs.path("run")).expect("staged");
    let mut names: Vec<&str> = both.iter().map(|companion| companion.name.as_str()).collect();
    names.sort_unstable();
    assert_eq!(names, ["test-audit-typecheck", "test-audit-vitest"]);
    assert!(both.iter().all(|companion| companion.outcome == "pass" && companion.reports == both[0].reports));

    let twice = capture::staged_companions(&session, &target, &[ordinary.clone(), ordinary], &dirs.path("run"));
    assert!(twice.is_err_and(|error| error.to_string().contains("recorded twice")));
}

/// A hook lint cell run inside the capture: its local command observation,
/// built by `local_command` from `ci-local`'s status and `completion.py`'s
/// record, qualifies through the command decision with its companion, and
/// leaves the companion to execute without it.
#[test]
fn a_hook_lint_cell_qualifies_through_the_command_decision_with_its_companions() {
    use evidence_client::qualification::{CommandArtifacts, CommandPolicy, Plan, resolve_command_proofs};
    use std::collections::BTreeMap;

    let target = cell("alpha", ENVIRONMENT, "lint");
    let plan_document = crate::execution::v11_plan_document(owing_frontend("lint"));
    let run = |companions: bool| {
        let dirs = Dirs::new();
        let mut begin = begin_request(&dirs, HEAD, vec![target.clone()]);
        begin.plan = serde_json::to_vec(&plan_document).expect("plan");
        begin.outputs = Vec::new();
        let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
        let status = json!({"package": "alpha", "job": "lint", "environment": ENVIRONMENT, "result": "success"}).to_string();
        let completion = json!({
            "schema_version": 1, "package": "alpha", "environment": ENVIRONMENT, "gate": "lint", "complete": true,
            "head": HEAD, "run": session.id(), "attempt": 1, "reports": [],
            "companions": if companions { json!(["frontend"]) } else { json!([]) },
        })
        .to_string();
        let lint_build = ActualBuild { profile: "dev".into(), flags: vec!["-D".into(), "warnings".into()], ..build() };
        let local = ready(capture::local_command(
            &session,
            &RepositoryContext::rusty_biscuit(),
            &EmptyTree,
            &target,
            status.as_bytes(),
            Some(completion.as_bytes()),
            crate::execution::planned_argv(&target),
            Some(lint_build),
        ))
        .expect("a local command");
        write_members(&dirs, &local.members);
        let mut request = finish_request(&dirs, &session, None);
        request.commands = vec![local.capture.clone()];
        let mut supplemental = BTreeMap::new();
        if companions {
            let (activities, (name, bytes)) =
                capture::local_companions(&session, &target, &frontend_results("success")).expect("projected");
            write_members(&dirs, &[(name.clone(), bytes.clone())]);
            supplemental.insert(name, bytes);
            request.companions = activities;
        }
        let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("finished");
        // A command cell is staged under its gate-input identity and its tree.
        let target_record = &finished.bundle.manifest().targets[0];
        let record = finished.bundle.record(target_record).expect("staged record");
        let observation = record.command_groups()[0].observations()[0].clone();
        assert_eq!(observation.body().run.workflow, evidence_client::recording::staged::LOCAL_COMMAND_WORKFLOW);
        assert_eq!(observation.body().run.run_id, session.id(), "the capture session is the run");
        let proof = record.attempt_proof(observation.id()).expect("a proof").clone();
        assert_eq!((proof.execution.build.as_ref().unwrap().profile.as_str(), proof.execution.build.as_ref().unwrap().flags.as_slice()), ("dev", &["-D".to_owned(), "warnings".to_owned()][..]));
        let member = |name: &str| std::fs::read(dirs.path("run").join(name)).expect("member");
        let artifacts = BTreeMap::from([(
            observation.id().to_owned(),
            CommandArtifacts {
                status: Some(member(&observation.body().status.reference)),
                completion: Some(member(&observation.body().completion.as_ref().expect("a pass cites its completion").reference)),
                proof: Some(proof),
                supplemental,
            },
        )]);
        let groups = record.command_groups().to_vec();
        let plan = Plan::from_value(&crate::execution::lossless(&plan_document), "plan.json").expect("plan");
        let decided = ready(resolve_command_proofs(
            &plan,
            &ObjectId(HEAD.into()),
            &target,
            &groups,
            &artifacts,
            &EmptyTree,
            CommandPolicy::Scheduling,
        ))
        .expect("decided");
        (finished, decided)
    };

    let (finished, decided) = run(true);
    assert!(finished.unproved.is_empty(), "{:?}", finished.unproved);
    assert_eq!(decided.state, CellState::Accepted, "{:?}", decided.reasons);
    assert!(decided.remaining_companions.is_empty(), "{decided:?}");

    let (finished, decided) = run(false);
    assert!(finished.unproved.iter().any(|line| line.contains("requires companion suite frontend")), "{:?}", finished.unproved);
    assert_eq!(decided.state, CellState::Accepted, "Clippy is proved on its own: {:?}", decided.reasons);
    assert_eq!(decided.remaining_companions, ["frontend"]);
}

// --- deliberate retries across runs ------------------------------------------

/// `value` with its `observation_id` recomputed from its content.
fn reidentified(mut value: Value) -> Value {
    value.as_object_mut().expect("object").remove("observation_id");
    let body = crate::recording::lossless(&value).as_object().expect("object").clone();
    value["observation_id"] = evidence_client::canonical::observation_identity(&body).into();
    value
}

/// An `alpha` observation with the producer host a public submission
/// carries, as a rig leg stages it.
fn public_observation(outcome: &str, report: &[u8], retry_of: Option<&str>) -> Value {
    let mut value = observation(&Observed::new("alpha", outcome, report));
    value["producer"]["host"] = json!({"kernel": "public-inbox", "os": "Linux", "report_dir": "reports"});
    if let Some(predecessor) = retry_of {
        value["retry_of"] = json!(predecessor);
    }
    reidentified(value)
}

/// One captured `alpha` run in its own directories, recorded under `main/`:
/// its report and listing in its own run root, `predecessors` bound at
/// begin, and `retried` carried at finish.
fn main_run(
    dirs: &Dirs,
    report: &[u8],
    observations: &[Value],
    predecessors: Vec<String>,
    retried: Vec<recording::RetryChain>,
) -> Result<Finished, EvidenceError> {
    dirs.write_run("alpha-L1.xml", report);
    dirs.write_run("alpha-L1.expected.json", br#"{"tests":["alpha::works"]}"#);
    let mut begin = begin_request(dirs, HEAD, alpha());
    begin.predecessors = predecessors;
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let mut request = finish_request(dirs, &session, Some(collection_at(HEAD, TREE, observations)));
    request.scope = Scope::Main;
    request.reference = "refs/heads/main".into();
    request.retried = retried;
    finish_with(&request, &Scripted::new(&[clean()]), dirs)
}

fn json_of(observation: &evidence_client::contracts::Observation) -> Value {
    serde_json::from_slice(observation.canonical_bytes()).expect("an observation")
}

struct Recorded {
    store: std::sync::Arc<crate::common::memory::MemoryStore>,
    failure: Value,
    report: Vec<u8>,
}

/// A first, failing execution at [`HEAD`], appended to a fresh `main/`.
fn failed_first() -> Recorded {
    let store = std::sync::Arc::new(crate::common::memory::MemoryStore::new());
    let report = report_bytes("alpha");
    let failure = public_observation("fail", &report, None);
    let dirs = Dirs::new();
    let first = main_run(&dirs, &report, std::slice::from_ref(&failure), Vec::new(), Vec::new()).expect("the failure records");
    ready(crate::recording::client(store.clone()).append(&first.bundle)).expect("appended");
    Recorded { store, failure, report }
}

fn main_record(store: &crate::common::memory::MemoryStore) -> CellRecord {
    let context = RepositoryContext::rusty_biscuit();
    let inputs = evidence_client::keys::InputDescriptor::Tree(ObjectId(TREE.into()));
    ready(recording::read_record(store, &evidence_client::keys::Keys::new(&context), &Scope::Main, &cell("alpha", ENVIRONMENT, "L1"), &inputs))
        .expect("read")
        .expect("a main record")
}

fn chain_of(store: &crate::common::memory::MemoryStore, head: &str, predecessor: &str, filter: Option<&str>) -> Result<recording::RetryChain, EvidenceError> {
    ready(recording::recorded_retry_chain(
        store,
        &RepositoryContext::rusty_biscuit(),
        &Scope::Main,
        &cell("alpha", ENVIRONMENT, "L1"),
        &ObjectId(head.into()),
        &ObjectId(TREE.into()),
        predecessor,
        filter.map(crate::common::test_input).as_ref(),
    ))
}

/// Two separate executions at one commit: the second names the recorded
/// failure before it starts, carries its chain, and once both are stored
/// the retry clears the failure. An unlinked second pass is the control: a
/// matching cell key alone orders nothing.
#[test]
fn a_retry_in_a_later_run_carries_its_recorded_predecessor_and_clears_it() {
    let target = cell("alpha", ENVIRONMENT, "L1");
    let decided = |record: &CellRecord, run: &Dirs| {
        let result = crate::execution::decide_v11(crate::execution::record_candidates(record), &RunFiles(run.path("run")));
        result.decisions.iter().find(|decision| decision.cell == target).expect("decided").clone()
    };
    let context = RepositoryContext::rusty_biscuit();
    let (head, tree) = (ObjectId(HEAD.into()), ObjectId(TREE.into()));

    let Recorded { store, failure, report } = failed_first();
    let predecessor = ready(recording::recorded_retry_predecessor(store.as_ref(), &context, &Scope::Main, &target, &head, &tree))
        .expect("read")
        .expect("the failure is the predecessor");
    assert_eq!(predecessor, id_of(&failure));
    let chain = chain_of(&store, HEAD, &predecessor, None).expect("the chain is carried");
    assert_eq!(chain.observations().iter().map(json_of).collect::<Vec<_>>(), std::slice::from_ref(&failure), "byte for byte");
    assert!(chain.attachments().iter().all(|attachment| attachment.reference_kind != ReferenceKind::AttemptProofMember));

    let second = Dirs::new();
    let retry = public_observation("pass", &report, Some(&predecessor));
    let finished = main_run(&second, &report, &[failure.clone(), retry.clone()], vec![predecessor.clone()], vec![chain.clone()])
        .expect("a retry carrying its predecessor records");
    let staged = only_record(&finished);
    assert!(staged.attempt_proof(&id_of(&retry)).is_some(), "the retry is this run's and is proved");
    assert!(staged.attempt_proof(&predecessor).is_none(), "the predecessor keeps the proof of its own run");
    assert!(finished.unproved.is_empty(), "{:?}", finished.unproved);
    ready(crate::recording::client(store.clone()).append(&finished.bundle)).expect("appended");

    let stored = main_record(&store);
    assert_eq!(stored.groups().len(), 2, "the original group is untouched beside the retry's");
    assert!(stored.attempt_proof(&predecessor).is_some(), "the original proof stays bound to its own group");
    let accepted = decided(&stored, &second);
    assert_eq!(accepted.state, CellState::Accepted, "{:?}", accepted.reasons);
    assert_eq!(
        ready(recording::recorded_retry_predecessor(store.as_ref(), &context, &Scope::Main, &target, &head, &tree)).expect("read"),
        Some(id_of(&retry)),
        "the next retry names this one"
    );
    let retry_id = id_of(&retry);
    let kept: std::collections::BTreeSet<&str> = [predecessor.as_str(), retry_id.as_str()].into();
    stored.retain(&kept).expect("compaction keeps the retry with its predecessor and their evidence");

    let Recorded { store, failure, report } = failed_first();
    let unlinked = public_observation("pass", &report, None);
    let other = Dirs::new();
    let finished = main_run(&other, &report, &[unlinked], Vec::new(), Vec::new()).expect("an unlinked pass records");
    ready(crate::recording::client(store.clone()).append(&finished.bundle)).expect("appended");
    let conflicted = decided(&main_record(&store), &other);
    assert_eq!(conflicted.state, CellState::Rejected, "{conflicted:?}");
    assert!(conflicted.reasons.iter().any(|reason| reason.starts_with("conflicting-evidence")), "{:?}", conflicted.reasons);
    assert!(chain_of(&store, HEAD, &id_of(&failure), None).is_ok(), "the failure is still a retry's to clear");
}

/// The lint counterpart: every later run at the commit names the one failure
/// left and carries all before it, and a pass leaves none to replace.
#[test]
fn a_later_lint_carries_every_recorded_failure_it_replaces() {
    use evidence_client::qualification::Plan;
    let store = std::sync::Arc::new(crate::common::memory::MemoryStore::new());
    let (context, target) = (RepositoryContext::rusty_biscuit(), cell("alpha", ENVIRONMENT, "lint"));
    let plan = Plan::from_value(&evidence_client::canonical::load_strict(&plan_bytes(HEAD), 1 << 20).expect("json"), "plan").expect("a plan");
    let chain = |head: &str, survivors: &[String]| {
        let (head, tree) = (ObjectId(head.into()), ObjectId(TREE.into()));
        ready(recording::recorded_failure_chain(store.as_ref(), &EmptyTree, &context, &Scope::Main, &plan, &target, &head, &tree, survivors))
    };
    let run = |id: &str, retried: Option<recording::RetryChain>| {
        let dirs = Dirs::new();
        let (lint, status) = failing_lint(HEAD, TREE);
        let run = CommandRun { run_id: id.into(), ..lint.body().run.clone() };
        let own = CommandObservation::new(CommandObservationBody { run, ..lint.body().clone() }).expect("a lint").canonical().into_bytes();
        let observation = retried.as_ref().map_or(own.clone(), |chain| chain.link_command(&own).expect("linked").expect("the chain's cell"));
        let mut begin = begin_request(&dirs, HEAD, vec![target.clone()]);
        begin.predecessors = retried.iter().map(|chain| chain.predecessor().to_owned()).collect();
        let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
        dirs.write_run("lint-status.json", &status);
        let mut request = finish_request(&dirs, &session, None);
        request.scope = Scope::Main;
        request.reference = "refs/heads/main".into();
        request.commands = vec![CommandCapture { observation, argv: vec!["just".into(), "lint".into()], build: None }];
        request.retried = retried.into_iter().collect();
        let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("recorded");
        ready(crate::recording::client(store.clone()).append(&finished.bundle)).expect("appended");
        finished.proofs.keys().next().expect("the run's own proof").clone()
    };

    let first = run("capture-1", None);
    let second = run("capture-2", chain(HEAD, std::slice::from_ref(&first)).expect("read"));
    let found = chain(HEAD, std::slice::from_ref(&second)).expect("read").expect("a chain");
    assert_eq!(found.commands().iter().map(CommandObservation::id).collect::<Vec<_>>(), [&second, &first]);
    assert!(found.observations().is_empty() && found.link_collection(&collection_at(HEAD, TREE, &[])).expect("valid").is_none());

    let elsewhere = chain(&"9".repeat(40), std::slice::from_ref(&second)).expect("read");
    assert!(elsewhere.is_none(), "ancestry orders results of different commits");
    let third = run("capture-3", None);
    let error = chain(HEAD, &[second, third]).expect_err("one run replaces one failure");
    assert!(error.to_string().contains("2 unordered failures"), "{error}");
}

/// A predecessor whose evidence cannot be carried is refused before any
/// run (the producer then names none), and capture refuses a chain it did
/// not bind or a carried copy that is not the recorded bytes.
#[test]
fn a_retry_chain_is_refused_when_unavailable_of_another_context_or_altered() {
    let Recorded { store, failure, report } = failed_first();
    let predecessor = id_of(&failure);
    let refused = |result: Result<recording::RetryChain, EvidenceError>| result.expect_err("refused").to_string();

    assert!(refused(chain_of(&store, &"e".repeat(40), &predecessor, None)).contains("is not recorded"), "another head");
    assert!(refused(chain_of(&store, HEAD, &"e".repeat(64), None)).contains("is not recorded"), "an unknown ID");
    assert!(refused(chain_of(&store, HEAD, &predecessor, Some(NARROWED))).contains("test filter"), "other coverage");
    let empty = crate::common::memory::MemoryStore::new();
    assert!(refused(chain_of(&empty, HEAD, &predecessor, None)).contains("holds no record"));

    let chain = chain_of(&store, HEAD, &predecessor, None).expect("carried");
    let retry = public_observation("pass", &report, Some(&predecessor));
    let unbound = main_run(&Dirs::new(), &report, &[failure.clone(), retry.clone()], Vec::new(), vec![chain.clone()]);
    assert!(unbound.expect_err("unbound").to_string().contains("did not bind before launch"));
    let mut altered = failure.clone();
    altered["cell"]["duration_s"] = json!(36);
    let altered = reidentified(altered);
    let forged = public_observation("pass", &report, Some(&id_of(&altered)));
    let result = main_run(&Dirs::new(), &report, &[altered, forged], vec![predecessor.clone()], vec![chain.clone()]);
    assert!(result.expect_err("altered").to_string().contains("as it was recorded"));

    let blob = chain.attachments()[0].proof().expect("an available report").sha256.clone();
    let key = evidence_client::keys::Keys::new(&RepositoryContext::rusty_biscuit()).blob(&blob).expect("key").0;
    store.with(|objects| objects.remove(&key)).expect("the stored report");
    assert!(refused(chain_of(&store, HEAD, &predecessor, None)).contains("does not hold"), "a blob the store lost");

    // A predecessor whose producer metadata a public submission refuses
    // (here a hook host's own paths) is not carried.
    let store = std::sync::Arc::new(crate::common::memory::MemoryStore::new());
    let private = observation(&Observed::new("alpha", "fail", &report));
    let dirs = Dirs::new();
    let first = main_run(&dirs, &report, std::slice::from_ref(&private), Vec::new(), Vec::new()).expect("recorded");
    ready(crate::recording::client(store.clone()).append(&first.bundle)).expect("appended");
    assert!(refused(chain_of(&store, HEAD, &id_of(&private), None)).contains("cannot carry"));
}

/// A command retry within its own run is recorded beside its predecessor
/// and the command decision accepts the retry over the failure it names.
#[test]
fn a_command_retry_within_its_run_is_recorded_and_clears_its_failure() {
    use evidence_client::qualification::{CommandArtifacts, CommandPolicy, Plan, resolve_command_proofs};
    use std::collections::BTreeMap;

    let target = cell("alpha", ENVIRONMENT, "lint");
    let plan_document = crate::execution::v11_plan_document(owing_frontend("lint"));
    let dirs = Dirs::new();
    let mut begin = begin_request(&dirs, HEAD, vec![target.clone()]);
    begin.plan = serde_json::to_vec(&plan_document).expect("plan");
    begin.outputs = Vec::new();
    let session = capture::begin(&begin, &Scripted::new(&[clean()]), &Linux).expect("begun");
    let lint_build = ActualBuild { profile: "dev".into(), flags: vec!["-D".into(), "warnings".into()], ..build() };
    let local = |result: &str, completion: Option<&str>| {
        let status = json!({"package": "alpha", "job": "lint", "environment": ENVIRONMENT, "result": result}).to_string();
        ready(capture::local_command(
            &session,
            &RepositoryContext::rusty_biscuit(),
            &EmptyTree,
            &target,
            status.as_bytes(),
            completion.map(str::as_bytes),
            crate::execution::planned_argv(&target),
            Some(lint_build.clone()),
        ))
        .expect("a local command")
    };
    // Two executions of one cell in one run would cite one public status
    // name, so the failure cites its own.
    let (lint, status) = failing_lint(HEAD, TREE);
    let run = CommandRun { workflow: evidence_client::recording::staged::LOCAL_COMMAND_WORKFLOW.into(), run_id: session.id().into(), attempt: 1 };
    let completion = json!({
        "schema_version": 1, "package": "alpha", "environment": ENVIRONMENT, "gate": "lint", "complete": true,
        "head": HEAD, "run": session.id(), "attempt": 1, "reports": [],
    })
    .to_string();
    let passed = local("success", Some(&completion));
    let loaded = |bytes: &[u8]| evidence_client::canonical::load_strict(bytes, 1 << 20).expect("json").as_object().expect("object").clone();
    let mut body = loaded(&passed.capture.observation).without("observation_id");
    let identity = body.get("gate_input_identity").and_then(Json::as_str).expect("an identity").to_owned();
    let failed = CommandObservation::new(CommandObservationBody { run, gate_input_identity: identity, ..lint.body().clone() })
        .expect("the failure");
    dirs.write_run("lint-status.json", &status);
    // The pass, re-identified as the retry of the failure: an ID is the
    // identity of the canonical body without it.
    body.insert("retry_of", Json::string(failed.id()));
    let id = evidence_client::canonical::identity(&evidence_client::canonical::canonical(&Json::Object(body.clone())));
    body.insert("observation_id", Json::string(&id));
    let retry = evidence_client::canonical::canonical(&Json::Object(body));
    write_members(&dirs, &passed.members);
    let (activities, (name, bytes)) = capture::local_companions(&session, &target, &frontend_results("success")).expect("projected");
    write_members(&dirs, &[(name.clone(), bytes.clone())]);
    let mut request = finish_request(&dirs, &session, None);
    request.companions = activities;
    request.commands = vec![
        CommandCapture { observation: failed.canonical().into_bytes(), ..passed.capture.clone() },
        CommandCapture { observation: retry.into_bytes(), ..passed.capture.clone() },
    ];
    let finished = finish_with(&request, &Scripted::new(&[clean()]), &dirs).expect("a retry within the run records");
    let target_record = &finished.bundle.manifest().targets[0];
    let record = finished.bundle.record(target_record).expect("staged record");
    let groups = record.command_groups().to_vec();
    assert_eq!(groups.len(), 1, "one run");
    assert_eq!(groups[0].observations().len(), 2, "the retry keeps its predecessor");

    let member = |name: &str| std::fs::read(dirs.path("run").join(name)).expect("member");
    let artifacts: BTreeMap<String, CommandArtifacts> = groups[0]
        .observations()
        .iter()
        .map(|observation| {
            let body = observation.body();
            (observation.id().to_owned(), CommandArtifacts {
                status: Some(member(&body.status.reference)),
                completion: body.completion.as_ref().map(|completion| member(&completion.reference)),
                proof: record.attempt_proof(observation.id()).cloned(),
                supplemental: BTreeMap::from([(name.clone(), bytes.clone())]),
            })
        })
        .collect();
    let plan = Plan::from_value(&crate::execution::lossless(&plan_document), "plan.json").expect("plan");
    let decided = ready(resolve_command_proofs(&plan, &ObjectId(HEAD.into()), &target, &groups, &artifacts, &EmptyTree, CommandPolicy::Scheduling))
        .expect("decided");
    assert_eq!(decided.state, CellState::Accepted, "{:?}", decided.reasons);
}
