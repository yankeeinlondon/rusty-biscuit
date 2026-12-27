//! `ci_push::run` end to end at its public boundary, with every session
//! boundary faked: the review ledger, the order of reviews, gates, and
//! publication, and every rule that blocks a push or withholds evidence.
//!
//! The fake planner answers with a fixture plan of the revision it is asked
//! about, the Python helpers answer the way the real ones do on success
//! (`verify` accepts nothing, `publish-receipt` publishes), the gates stage
//! what `just ci-local` stages, and each failure is injected one step at a
//! time. The validation receipt is recorded by the real recorder. Evidence application, the
//! planning context, and the selection claim run for real, over the frozen
//! environments table each reviewed tree carries.

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use chrono::NaiveDate;
use evidence_client::activation::{Capabilities, PinReading, decide};
use evidence_client::recording::capture::{CheckoutFacts, CheckoutInspector, HostFacts, HostPlatform};
use gix::ObjectId;
use rstest::rstest;

use crate::ci_push::git::{GitError, HeadIdentity, RemoteTipError};
use crate::ci_push::process::{CancelSignal, Completed, ProcessError, Termination};
use crate::ci_push::python::PythonSelectionError;
use crate::ci_push::worktree::{CleanupFailure, CreateError};
use crate::ci_push::{
    BlockReason, ContextSource, Diagnostic, EvidenceStore, PushMode, PushOutcome, PushRequest,
    PushServices, PushSession, ReviewStatus, SelectionPublication, SelectionSubmission, TreeSource,
    Validation, WithholdReason, run,
};

pub(super) const MACOS_EXECUTING: &str = include_str!("../../ci/fixtures/pre-push/plans/plan-macos-executing.json");
pub(super) const WSL_EXECUTING: &str = include_str!("../../ci/fixtures/pre-push/plans/plan-wsl-executing.json");
pub(super) const WSL_REUSED: &str = include_str!("../../ci/fixtures/pre-push/plans/plan-wsl-reused.json");
pub(super) const MACOS_COMPANION_ONLY: &str = include_str!("../../ci/fixtures/pre-push/plans/plan-macos-companion-only.json");
pub(super) const WSL_ABSENT: &str = include_str!("../../ci/fixtures/pre-push/plans/plan-wsl-absent.json");
pub(super) const TWO_OPEN: &str = include_str!("../../ci/fixtures/pre-push/pull-requests/two-open.json");
pub(super) const NONE_OPEN: &str = include_str!("../../ci/fixtures/pre-push/pull-requests/none.json");
/// The environments table a reviewed tree's planning context is prepared
/// from: the frozen reference table, with approvals that do not expire.
const ENVIRONMENTS: &str = include_str!("../../ci/fixtures/pre-push/policy/environments.json");

pub(super) const HEAD: &str = "1111111111111111111111111111111111111111";
pub(super) const OTHER: &str = "2222222222222222222222222222222222222222";
pub(super) const MAIN_TIP: &str = "3333333333333333333333333333333333333333";
pub(super) const BASE_TIP: &str = "4444444444444444444444444444444444444444";
pub(super) const ZERO: &str = "0000000000000000000000000000000000000000";
/// The root tree of every fake commit.
pub(super) const TREE: &str = "5555555555555555555555555555555555555555";
pub(super) const GITHUB: &str = "git@github.com:owner/repo.git";
pub(super) const ELSEWHERE: &str = "https://example.com/owner/repo.git";
pub(super) const ARGUMENTS: &[u8] = b"--deleted\0gone.rs\0--\0kept.rs\0";

pub(super) fn id(hex: &str) -> ObjectId {
    ObjectId::from_hex(hex.as_bytes()).unwrap()
}

fn status(code: i32) -> ExitStatus {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        ExitStatus::from_raw(code << 8)
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::ExitStatusExt;
        ExitStatus::from_raw(code as u32)
    }
}

fn exited(code: i32, stdout: impl Into<Vec<u8>>, stderr: &str) -> Completed {
    Completed {
        termination: Termination::Exited(status(code)),
        stdout: stdout.into(),
        stderr: stderr.as_bytes().to_vec(),
        incomplete: false,
    }
}

/// Every boundary the session crossed, in order.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Call {
    SelectPython,
    RemoteTip(String),
    EnsureCommit(ObjectId, String),
    ArgumentsFile(ObjectId, ObjectId),
    PullRequests(String, String),
    Materialize(ObjectId),
    Release,
    /// The planner's tree and request.
    Select { root: PathBuf, request: Box<ci_planner::SelectRequest> },
    /// The helper's script file name, its subcommand or first flag, and
    /// every argument.
    Python { script: String, cwd: PathBuf, args: Vec<String> },
    Submit(Box<SelectionSubmission>),
    Gates { cwd: PathBuf, selection: Vec<String>, variables: HashMap<String, String> },
}

/// A one-shot change to the checkout, made while a named session call runs:
/// an editor saving a file or another process checking out a commit.
#[derive(Debug, Clone, Copy)]
pub(super) enum Transition {
    Dirty,
    Head(ObjectId),
    UnreadableHead,
    UnreadableStatus,
}

/// What `gh pr list` answers.
pub(super) enum Gh {
    Missing,
    Fails(&'static str),
    Lists(&'static str),
}

/// What `just pre-push` does.
#[derive(Clone)]
pub(super) struct Gates {
    pub(super) code: i32,
    pub(super) manifest: bool,
    pub(super) plan: bool,
    pub(super) marker: bool,
    pub(super) signal: Option<CancelSignal>,
    pub(super) head_after: Option<ObjectId>,
    pub(super) dirty_after: bool,
    /// The gates leave an untracked file in the tree they ran in.
    pub(super) tree_dirtied: bool,
    pub(super) report: Option<(&'static str, &'static str)>,
    /// The `env` object `just ci-local` records in its build facts.
    pub(super) build_env: &'static str,
    /// Under proof staging, the gates also ran `alpha`'s lint and its
    /// `frontend` companion suite and recorded both as `just ci-local` does.
    pub(super) lint: bool,
    /// Under `lint`, the lint failed: a status and no completion record.
    pub(super) lint_fails: bool,
    /// Under proof staging, the gates also ran `alpha`'s check.
    pub(super) check: bool,
    /// Whether the host has `cargo-nextest`, so the build facts name it.
    pub(super) nextest: bool,
    /// The gates staged the results of a maintenance attachment of `alpha`'s
    /// lint cell.
    pub(super) lint_maintenance: bool,
    /// The plan the gates write in place of [`MACOS_EXECUTING`].
    pub(super) plan_document: Option<&'static str>,
    /// The gates staged a maintenance attachment's case results, as a
    /// companion-only cell does in place of a nextest report.
    pub(super) maintenance: bool,
    /// The manifest the gates stage in place of `alpha`'s one L1 record.
    pub(super) manifest_text: Option<&'static str>,
    /// Under `maintenance`, whether every staged case passed.
    pub(super) cases_pass: bool,
    /// Under `maintenance`, the runner staged its case listing and stopped
    /// before writing results.
    pub(super) results_missing: bool,
}

impl Default for Gates {
    fn default() -> Self {
        Gates {
            code: 0,
            manifest: true,
            plan: true,
            marker: false,
            signal: None,
            head_after: None,
            dirty_after: false,
            tree_dirtied: false,
            report: Some(("alpha-L1.xml", "<testsuites/>")),
            build_env: "{}",
            lint: false,
            lint_fails: false,
            check: false,
            nextest: true,
            lint_maintenance: false,
            plan_document: None,
            maintenance: false,
            manifest_text: None,
            cases_pass: true,
            results_missing: false,
        }
    }
}

/// The case listing and results the companion runner stages for `alpha`'s
/// maintenance-bearing `macos-latest` L1 cell of `plan`: its `sweep` suite's
/// two cases, the second failing unless `pass`.
fn stage_cases(reports: &Path, plan: &str, pass: bool) {
    use evidence_client::qualification::maintenance::{listing_path, results_path};
    let cell = evidence_client::CellKey { package: "alpha".into(), environment: "macos-latest".into(), gate: "L1".into() };
    let plan = evidence_client::qualification::Plan::from_bytes(plan.as_bytes(), "plan").unwrap();
    let identity = plan.cell(&cell).expect("a maintenance-bearing alpha cell").companions[0].identity.clone();
    let label = "alpha/macos-latest/L1";
    let second = if pass { "pass" } else { "fail" };
    let listing = serde_json::json!({"cell": label, "suites": {"sweep": {
        "identity": identity, "recipe": "bash scripts/sweep-tests.sh", "cases": ["space_above_floor", "space_at_floor"],
    }}});
    let results = serde_json::json!({"sweep": {
        "cell": label, "identity": identity, "outcome": if pass { "success" } else { "failure" }, "duration_s": 0.5,
        "counts": {"total": 2, "passed": if pass { 2 } else { 1 }, "failed": usize::from(!pass), "skipped": 0, "errored": 0},
        "cases": {"space_above_floor": {"outcome": "pass", "duration_s": 0.25}, "space_at_floor": {"outcome": second, "duration_s": 0.25}},
    }});
    for (member, value) in [(listing_path("alpha", "L1"), listing), (results_path("alpha", "L1"), results)] {
        let path = reports.join(member);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("{value}\n")).unwrap();
    }
}

/// What Git reports about a gate checkout: always the expected head and
/// [`TREE`], with an untracked file once the tree is dirtied.
#[derive(Default)]
pub(super) struct FakeCheckout {
    pub(super) dirty_before: AtomicBool,
    pub(super) dirty_after: AtomicBool,
    pub(super) inspections: AtomicUsize,
}

impl CheckoutInspector for FakeCheckout {
    fn inspect(
        &self, _checkout: &Path, expected: &evidence_client::git_inputs::ObjectId,
    ) -> Result<CheckoutFacts, evidence_client::EvidenceError> {
        let first = self.inspections.fetch_add(1, Ordering::SeqCst) == 0;
        let dirty = if first { &self.dirty_before } else { &self.dirty_after };
        let tree = evidence_client::git_inputs::ObjectId(TREE.to_owned());
        Ok(CheckoutFacts {
            head: Some(expected.clone()),
            tree: Some(tree.clone()),
            expected_tree: Some(tree),
            linked: true,
            untracked: if dirty.load(Ordering::SeqCst) { vec!["stray.txt".to_owned()] } else { Vec::new() },
            ..CheckoutFacts::default()
        })
    }
}

/// An Apple-silicon macOS host.
pub(super) struct FakeHost;

impl HostFacts for FakeHost {
    fn platform(&self) -> Result<HostPlatform, evidence_client::EvidenceError> {
        HostPlatform::new("macos", false, "aarch64")
    }
}

pub(super) struct Fake {
    _temp: tempfile::TempDir,
    pub(super) root: PathBuf,
    pub(super) home: PathBuf,
    pub(super) url: Option<String>,
    pub(super) head: ObjectId,
    pub(super) dirty: bool,
    pub(super) python_missing: bool,
    pub(super) tips: HashMap<String, ObjectId>,
    /// Commits `ensure_commit` cannot find.
    pub(super) missing: Vec<ObjectId>,
    pub(super) gh: Gh,
    /// What `gh pr list` answers for one head branch, in place of `gh`.
    pub(super) gh_by_branch: HashMap<String, &'static str>,
    /// The planner's plan per reviewed revision; MACOS_EXECUTING otherwise.
    pub(super) plans: HashMap<ObjectId, &'static str>,
    /// The planner's plan per `(base, revision)`, ahead of `plans`.
    pub(super) context_plans: HashMap<(ObjectId, ObjectId), &'static str>,
    /// `(step, nth occurrence from 1, exit code)`.
    pub(super) fail: Option<(&'static str, usize, i32)>,
    /// A signal arrives while this step runs.
    pub(super) signal_during: Option<(&'static str, CancelSignal)>,
    pub(super) gates: Gates,
    pub(super) environment: Option<&'static str>,
    pub(super) variables: HashMap<String, OsString>,
    pub(super) submit_fails: bool,
    /// What the planner says it could not decide for every host.
    pub(super) withheld: Option<ci_planner::context::Unpublishable>,
    /// `(call, change)`: applied once, during `select-python`, `render`, or
    /// `submit`.
    pub(super) transition: Option<(&'static str, Transition)>,
    pub(super) head_unreadable: bool,
    pub(super) status_unreadable: bool,
    /// The evidence store the host is configured for; none by default, so
    /// the Git-note path is authoritative.
    pub(super) store: EvidenceStore,
    pub(super) authority: evidence_client::migration::AuthorityReading,
    /// What the fake read from main's pin at the authority's commit; absent
    /// by default, which keeps every authority on the previous generations.
    pub(super) pin: PinReading,
    /// The generations the client advertises; this build's by default.
    pub(super) runtime: Capabilities,
    /// Under proof staging, the gates also stage `alpha`'s selected test
    /// listing, as `just ci-local` does.
    pub(super) public_listing: bool,
    /// The receipt each `publish-receipt` was handed.
    pub(super) published: Vec<Vec<u8>>,
    /// The command records each `publish-receipt` was given, if any.
    pub(super) published_commands: Vec<Vec<u8>>,
    /// The raw plan each `verify` was handed.
    pub(super) verified_plans: Vec<Vec<u8>>,
    pub(super) inbox_attempts: usize,
    pub(super) inbox_failure: bool,
    /// Every reviewed plan, as rendered.
    pub(super) reviewed: Vec<Vec<u8>>,
    pub(super) checkout: FakeCheckout,
    /// How many diagnostics had been emitted when the gates started.
    pub(super) emitted_before_gates: Option<usize>,
    cancelled: Cell<Option<CancelSignal>>,
    counts: HashMap<&'static str, usize>,
    worktrees: usize,
    pub(super) calls: Vec<Call>,
    pub(super) emitted: Vec<String>,
}

impl Fake {
    pub(super) fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("checkout");
        let home = temp.path().join("home");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        policy_tree(&root);
        let mut tips = HashMap::new();
        tips.insert("main".to_owned(), id(MAIN_TIP));
        let mut variables = HashMap::new();
        variables.insert(
            "BISCUIT_CI_CONSTRAINTS_DIR".to_owned(),
            temp.path().join("constraints").into_os_string(),
        );
        Fake {
            root,
            home,
            _temp: temp,
            url: Some(ELSEWHERE.to_owned()),
            head: id(HEAD),
            dirty: false,
            python_missing: false,
            tips,
            missing: Vec::new(),
            gh: Gh::Lists(NONE_OPEN),
            gh_by_branch: HashMap::new(),
            plans: HashMap::new(),
            context_plans: HashMap::new(),
            fail: None,
            signal_during: None,
            gates: Gates::default(),
            environment: Some("macos-latest"),
            variables,
            submit_fails: false,
            withheld: None,
            transition: None,
            head_unreadable: false,
            status_unreadable: false,
            store: EvidenceStore::Unconfigured,
            authority: super::bucket::reading("notes"),
            pin: PinReading::Absent,
            runtime: Capabilities::runtime(),
            public_listing: false,
            published: Vec::new(),
            published_commands: Vec::new(),
            verified_plans: Vec::new(),
            inbox_attempts: 0,
            inbox_failure: false,
            reviewed: Vec::new(),
            checkout: FakeCheckout::default(),
            emitted_before_gates: None,
            cancelled: Cell::new(None),
            counts: HashMap::new(),
            worktrees: 0,
            calls: Vec::new(),
            emitted: Vec::new(),
        }
    }

    pub(super) fn constraint(&self, name: &str, record: &str) {
        let directory = PathBuf::from(&self.variables["BISCUIT_CI_CONSTRAINTS_DIR"]);
        std::fs::create_dir_all(&directory).unwrap();
        std::fs::write(directory.join(name), record).unwrap();
    }

    pub(super) fn evidence_root(&self) -> PathBuf {
        self.home.join(".rusty-biscuit").join("ci-evidence")
    }

    /// The helper calls, as `script subcommand` labels.
    pub(super) fn helpers(&self) -> Vec<String> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                Call::Python { script, args, .. } => Some(format!("{script} {}", args[1])),
                _ => None,
            })
            .collect()
    }

    pub(super) fn gate_calls(&self) -> Vec<&Call> {
        self.calls.iter().filter(|call| matches!(call, Call::Gates { .. })).collect()
    }

    /// The planner requests, in order.
    pub(super) fn selections(&self) -> Vec<(&Path, &ci_planner::SelectRequest)> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                Call::Select { root, request } => Some((root.as_path(), request.as_ref())),
                _ => None,
            })
            .collect()
    }

    pub(super) fn submissions(&self) -> Vec<&SelectionSubmission> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                Call::Submit(submission) => Some(submission.as_ref()),
                _ => None,
            })
            .collect()
    }

    /// The first reviewed plan's `field`.
    pub(super) fn reviewed_field(&self, field: &str) -> serde_json::Value {
        let plan: serde_json::Value = serde_json::from_slice(&self.reviewed[0]).unwrap();
        plan[field].clone()
    }

    /// The one receipt `publish-receipt` was handed.
    pub(super) fn published_receipt(&self) -> serde_json::Value {
        let [receipt] = self.published.as_slice() else { panic!("{} receipts were published", self.published.len()) };
        serde_json::from_slice(receipt).unwrap()
    }

    pub(super) fn python_args(&self, label: &str) -> Vec<Vec<String>> {
        self.calls
            .iter()
            .filter_map(|call| match call {
                Call::Python { script, args, .. } if format!("{script} {}", args[1]) == label => {
                    Some(args.clone())
                }
                _ => None,
            })
            .collect()
    }

    fn transition(&mut self, call: &'static str) {
        match self.transition {
            Some((name, change)) if name == call => {
                self.transition = None;
                match change {
                    Transition::Dirty => self.dirty = true,
                    Transition::Head(head) => self.head = head,
                    Transition::UnreadableHead => self.head_unreadable = true,
                    Transition::UnreadableStatus => self.status_unreadable = true,
                }
            }
            _ => {}
        }
    }

    fn step(&mut self, step: &'static str) -> Option<i32> {
        let count = self.counts.entry(step).or_insert(0);
        *count += 1;
        if let Some((name, signal)) = self.signal_during {
            if name == step {
                self.cancelled.set(Some(signal));
            }
        }
        match self.fail {
            Some((name, nth, code)) if name == step && nth == *count => Some(code),
            _ => None,
        }
    }
}

/// `fixture` as the planner would select it for `request`: of the revision
/// and base asked about, in the generation asked for. A reporting-generation
/// plan gains the reporting view the planner derives from its cells.
pub(super) fn fixture_plan(
    fixture: &str, request: &ci_planner::SelectRequest,
) -> Result<evidence_client::canonical::Json, ci_planner::PlanError> {
    use ci_planner::selection::builds::{fresh_output_guards, requirement_row};
    use evidence_client::canonical::{Json, Object};

    let text = fixture
        .replace("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", &request.head)
        .replace("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa", &request.base);
    let mut plan = evidence_client::canonical::load_strict(text.as_bytes(), usize::MAX)
        .map_err(|problem| ci_planner::PlanError::runtime(format!("the plan is not JSON: {problem:?}")))?;
    let Json::Object(document) = &mut plan else { panic!("a fixture plan is an object") };
    if let Some(event) = &request.event {
        document.insert("event", Json::string(event));
    }
    let Some(generation) = request.plan_generation else {
        return Ok(plan);
    };
    let objects = |name: &str| -> Vec<Object> {
        document.get(name).and_then(Json::as_array).unwrap_or_default().iter().filter_map(Json::as_object).cloned().collect()
    };
    let (cells, packages, environments) = (objects("cells"), objects("packages"), objects("environments"));
    let named = |records: &[Object], key: &str, name: &str| -> Object {
        records.iter().find(|record| record.get(key).and_then(Json::as_str) == Some(name)).cloned().unwrap()
    };
    let field = |cell: &Object, key: &str| cell.get(key).and_then(Json::as_str).unwrap().to_owned();
    let mut rows = Vec::new();
    for cell in &cells {
        let (package, environment) = (field(cell, "package"), field(cell, "environment"));
        let row = requirement_row(cell, &named(&packages, "package", &package), &named(&environments, "name", &environment))?;
        rows.push(Json::Object(row));
    }
    // Every dispatch environment is in the reporting view.
    let mut view = environments.clone();
    view.sort_by_key(|record| field(record, "name"));
    let guards = fresh_output_guards(&cells, &packages, &environments)?;
    document.insert("schema_version", Json::from(u64::from(generation)));
    document.insert(
        "reporting_environments",
        Json::Array(view.into_iter().map(Json::Object).collect()),
    );
    document.insert("reporting_requirements", Json::Array(rows));
    document.insert("fresh_output_guards", Json::Array(guards.into_iter().map(Json::Object).collect()));
    Ok(plan)
}

#[test]
fn every_fixture_plan_meets_the_contract_with_and_without_reporting() {
    let today = evidence_client::plan_contract::PolicyDate::new(2026, 11, 10).unwrap();
    for fixture in [MACOS_EXECUTING, MACOS_COMPANION_ONLY, WSL_EXECUTING, WSL_REUSED, WSL_ABSENT] {
        for plan_generation in [None, Some(15)] {
            let request = ci_planner::SelectRequest {
                base: MAIN_TIP.to_owned(),
                head: HEAD.to_owned(),
                plan_generation,
                ..ci_planner::SelectRequest::default()
            };
            let plan = fixture_plan(fixture, &request).unwrap();
            let problems = evidence_client::plan_contract::validate_resolved_plan(&plan, today, false);
            assert!(problems.is_empty(), "{plan_generation:?}: {problems:#?}");
        }
    }
}

/// The policy files a reviewed tree carries.
fn policy_tree(root: &Path) {
    let directory = root.join(".github").join("ci");
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("environments.json"), ENVIRONMENTS).unwrap();
}

pub(super) fn value<'a>(args: &'a [String], flag: &str) -> &'a str {
    let at = args.iter().position(|arg| arg == flag).unwrap_or_else(|| panic!("no {flag} in {args:?}"));
    &args[at + 1]
}

impl PushSession for Fake {
    fn root(&self) -> &Path {
        &self.root
    }

    fn remote_url(&self) -> Option<&str> {
        self.url.as_deref()
    }

    fn head(&mut self) -> Result<HeadIdentity, GitError> {
        if self.head_unreadable {
            return Err(GitError::UnbornHead);
        }
        Ok(HeadIdentity {
            commit: self.head,
            branch: Some("refs/heads/feature".to_owned()),
        })
    }

    fn is_dirty(&mut self) -> Result<bool, GitError> {
        if self.status_unreadable {
            return Err(GitError::Read {
                operation: "status".to_owned(),
                message: "index locked".to_owned(),
            });
        }
        Ok(self.dirty)
    }

    fn select_python(&mut self) -> Result<(), PythonSelectionError> {
        self.calls.push(Call::SelectPython);
        self.transition("select-python");
        if self.python_missing {
            Err(PythonSelectionError::NoInterpreter(Vec::new()))
        } else {
            Ok(())
        }
    }

    fn remote_tip(&mut self, branch: &str) -> Result<ObjectId, RemoteTipError> {
        self.calls.push(Call::RemoteTip(branch.to_owned()));
        self.tips.get(branch).copied().ok_or_else(|| RemoteTipError::Unreadable {
            branch: branch.to_owned(),
            remote: "origin".to_owned(),
            url: self.url.clone().unwrap_or_default(),
        })
    }

    fn ensure_commit(&mut self, commit: ObjectId, branch: &str) -> Result<bool, RemoteTipError> {
        self.calls.push(Call::EnsureCommit(commit, branch.to_owned()));
        Ok(!self.missing.contains(&commit))
    }

    fn arguments_file(&mut self, base: ObjectId, head: ObjectId) -> Result<Vec<u8>, GitError> {
        self.calls.push(Call::ArgumentsFile(base, head));
        Ok(ARGUMENTS.to_vec())
    }

    fn list_pull_requests(&mut self, repository: &str, branch: &str) -> Result<Completed, ProcessError> {
        self.calls.push(Call::PullRequests(repository.to_owned(), branch.to_owned()));
        if let Some(json) = self.gh_by_branch.get(branch) {
            return Ok(exited(0, *json, ""));
        }
        match self.gh {
            Gh::Missing => Err(ProcessError {
                program: "gh".into(),
                source: std::io::ErrorKind::NotFound.into(),
            }),
            Gh::Fails(stderr) => Ok(exited(1, Vec::new(), stderr)),
            Gh::Lists(json) => Ok(exited(0, json, "")),
        }
    }

    fn materialize(&mut self, commit: ObjectId) -> Result<PathBuf, CreateError> {
        self.calls.push(Call::Materialize(commit));
        self.worktrees += 1;
        let path = self.root.parent().unwrap().join(format!("tree-{}", self.worktrees));
        std::fs::create_dir_all(&path).unwrap();
        policy_tree(&path);
        Ok(path)
    }

    fn release_tree(&mut self) -> Result<(), CleanupFailure> {
        self.calls.push(Call::Release);
        Ok(())
    }

    fn python(&mut self, cwd: &Path, args: &[OsString]) -> Result<Completed, ProcessError> {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string_lossy().into_owned()).collect();
        let script = Path::new(&args[0]).file_name().unwrap().to_string_lossy().into_owned();
        self.calls.push(Call::Python {
            script: script.clone(),
            cwd: cwd.to_owned(),
            args: args.clone(),
        });
        let step = match (script.as_str(), args[1].as_str()) {
            ("local_evidence.py", "verify") => "verify",
            ("observation_notes.py", "publish-receipt") => "publish-receipt",
            other => panic!("unexpected helper {other:?}"),
        };
        if let Some(code) = self.step(step) {
            return Ok(exited(code, Vec::new(), &format!("{step} refused")));
        }
        if let Some(signal) = self.cancelled.get() {
            return Ok(Completed {
                termination: Termination::Cancelled(signal),
                stdout: Vec::new(),
                stderr: Vec::new(),
                incomplete: false,
            });
        }
        let stdout: Vec<u8> = match step {
            "verify" => {
                self.verified_plans.push(std::fs::read(value(&args, "--plan")).unwrap());
                std::fs::write(value(&args, "--rejections"), "[]").unwrap();
                b"[]\n".to_vec()
            }
            _ => {
                if args.iter().any(|arg| arg == "--receipt") {
                    self.published.push(std::fs::read(value(&args, "--receipt")).unwrap());
                }
                if args.iter().any(|arg| arg == "--commands") {
                    self.published_commands.push(std::fs::read(value(&args, "--commands")).unwrap());
                }
                Vec::new()
            }
        };
        Ok(exited(0, stdout, ""))
    }

    fn tree_of(&mut self, _commit: ObjectId) -> Result<ObjectId, GitError> {
        Ok(id(TREE))
    }

    fn select_scope(
        &mut self, root: &Path, request: &ci_planner::SelectRequest,
    ) -> Result<ci_planner::Outcome, ci_planner::PlanError> {
        self.calls.push(Call::Select { root: root.to_owned(), request: Box::new(request.clone()) });
        if self.step("plan").is_some() {
            return Err(ci_planner::PlanError::runtime("plan refused"));
        }
        let head = id(&request.head);
        let base = id(&request.base);
        let plan = self
            .context_plans
            .get(&(base, head))
            .or_else(|| self.plans.get(&head))
            .copied()
            .unwrap_or(MACOS_EXECUTING);
        // The real planner plans the revision it is given.
        let plan = fixture_plan(plan, request)?;
        Ok(ci_planner::Outcome {
            stdout: plan.clone(),
            plan,
            diagnostics: Vec::new(),
            exclusion_expiries: Vec::new(),
            withheld: self.withheld,
        })
    }

    fn render_plan(&mut self, plan: &[u8]) -> anyhow::Result<String> {
        self.reviewed.push(plan.to_vec());
        self.transition("render");
        Ok(format!("(rendered {} bytes)", plan.len()))
    }

    fn submit_selection(
        &mut self, _: &tokio::runtime::Runtime, _remote: &str, submission: &SelectionSubmission,
    ) -> Result<String, evidence_client::EvidenceError> {
        self.calls.push(Call::Submit(Box::new(submission.clone())));
        self.transition("submit");
        if self.submit_fails {
            return Err(evidence_client::EvidenceError::Unavailable("the remote refused the inbox ref".to_owned()));
        }
        Ok(format!("refs/heads/evidence/inbox/selection@{}", "6".repeat(40)))
    }

    fn run_gates(
        &mut self,
        cwd: &Path,
        selection: &[String],
        variables: &[(OsString, OsString)],
        staging: &Path,
    ) -> Result<Completed, ProcessError> {
        let variables: HashMap<String, String> = variables
            .iter()
            .map(|(name, value)| (name.to_string_lossy().into_owned(), value.to_string_lossy().into_owned()))
            .collect();
        self.calls.push(Call::Gates {
            cwd: cwd.to_owned(),
            selection: selection.to_vec(),
            variables: variables.clone(),
        });
        self.emitted_before_gates = Some(self.emitted.len());
        assert!(staging.is_dir());
        let gates = self.gates.clone();
        let reports = PathBuf::from(&variables["BISCUIT_CI_REPORTS_OUT"]);
        if let Some((name, body)) = gates.report {
            std::fs::write(reports.join(name), body).unwrap();
        }
        std::fs::write(
            reports.join("build-facts.json"),
            format!(
                r#"{{"rust":"1.97.1","target":"aarch64-apple-darwin","nextest":"{}","profile":"test","lint_rustflags":"-D warnings","env":{}}}"#,
                if gates.nextest { "cargo-nextest 0.9.100" } else { "" },
                gates.build_env
            ),
        )
        .unwrap();
        if gates.tree_dirtied {
            self.checkout.dirty_after.store(true, Ordering::SeqCst);
        }
        if variables.contains_key("BISCUIT_CI_STAGE_PUBLIC_PROOF") && self.public_listing {
            let directory = reports.join("public-listings").join("L1");
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join("alpha.json"), r#"{
                "schema_version":2, "environment":"macos-latest", "tier":"L1",
                "target":"aarch64-apple-darwin", "nextest_version":"cargo-nextest 0.9.100",
                "from_archive":false, "selection":{"filter":"all()","profile":"default","test_args":""},
                "packages":{"alpha":{"tests":["alpha::suite::works"],"ignored":[],"excluded":[]}}
            }"#).unwrap();
        }
        // As `just ci-local`: a command is recorded only for a bound capture.
        let records_commands =
            ["BISCUIT_CI_STAGE_PUBLIC_PROOF", "BISCUIT_CI_RUN_ID"].iter().all(|name| variables.contains_key(*name));
        if gates.lint && records_commands {
            let commands = reports.join("commands").join("alpha-lint");
            std::fs::create_dir_all(&commands).unwrap();
            let result = if gates.lint_fails { "failure" } else { "success" };
            std::fs::write(
                commands.join("status.json"),
                format!(r#"{{"package":"alpha","job":"lint","environment":"macos-latest","result":"{result}"}}"#),
            )
            .unwrap();
            if !gates.lint_fails {
                std::fs::write(
                commands.join("completion.json"),
                format!(
                    r#"{{"schema_version":1,"package":"alpha","environment":"macos-latest","gate":"lint","complete":true,"head":"{}","run":"{}","attempt":1,"reports":[]}}"#,
                    self.head, variables["BISCUIT_CI_RUN_ID"]
                ),
                )
                .unwrap();
            }
            std::fs::write(commands.join("argv.json"), r#"["just","_lint","alpha"]"#).unwrap();
            std::fs::create_dir_all(reports.join("companions")).unwrap();
            std::fs::write(
                reports.join("companions").join("alpha-lint.json"),
                r#"{"frontend":{"outcome":"success","duration_s":2,"counts":null}}"#,
            )
            .unwrap();
        }
        if gates.check && records_commands {
            let commands = reports.join("commands").join("alpha-check");
            std::fs::create_dir_all(&commands).unwrap();
            for (name, text) in [
                ("status.json", r#"{"package":"alpha","job":"check","environment":"macos-latest","result":"success","dependents":[]}"#.to_owned()),
                ("argv.json", r#"["cargo","check","-p","alpha"]"#.to_owned()),
                ("completion.json", format!(
                    r#"{{"schema_version":1,"package":"alpha","environment":"macos-latest","gate":"check","complete":true,"head":"{}","run":"{}","attempt":1,"reports":[]}}"#,
                    self.head, variables["BISCUIT_CI_RUN_ID"]
                )),
            ] {
                std::fs::write(commands.join(name), text).unwrap();
            }
        }
        if gates.lint_maintenance {
            let directory = reports.join("companions").join("lint").join("alpha");
            std::fs::create_dir_all(&directory).unwrap();
            std::fs::write(directory.join("companions.json"), r#"{"syntax":{"outcome":"success","duration_s":0.1,"counts":null}}"#).unwrap();
        }
        if gates.manifest {
            let manifest = gates.manifest_text.map_or_else(
                || {
                    format!(
                        "{{\"tier\":\"L1\",\"package\":\"alpha\",\"xml\":\"alpha-L1.xml\",\"exit_code\":{},\"environment\":\"macos-latest\",\"duration_s\":3}}\n",
                        gates.code
                    )
                },
                str::to_owned,
            );
            std::fs::write(reports.join("manifest.jsonl"), manifest).unwrap();
        }
        if gates.maintenance {
            stage_cases(&reports, gates.plan_document.unwrap_or(MACOS_EXECUTING), gates.cases_pass);
            if gates.results_missing {
                let results = evidence_client::qualification::maintenance::results_path("alpha", "L1");
                std::fs::remove_file(reports.join(results)).unwrap();
            }
        }
        if gates.plan {
            std::fs::write(&variables["BISCUIT_CI_PLAN_OUT"], gates.plan_document.unwrap_or(MACOS_EXECUTING)).unwrap();
        }
        if gates.marker {
            std::fs::write(reports.join("interrupted"), "").unwrap();
        }
        if let Some(head) = gates.head_after {
            self.head = head;
        }
        if gates.dirty_after {
            self.dirty = true;
        }
        if let Some(signal) = gates.signal {
            self.cancelled.set(Some(signal));
            return Ok(Completed {
                termination: Termination::Cancelled(signal),
                stdout: Vec::new(),
                stderr: Vec::new(),
                incomplete: false,
            });
        }
        Ok(exited(gates.code, Vec::new(), ""))
    }

    fn environment(&mut self) -> Option<String> {
        self.environment.map(str::to_owned)
    }

    fn checkout_inspector(&self) -> &dyn CheckoutInspector {
        &self.checkout
    }

    fn host_facts(&self) -> &dyn HostFacts {
        &FakeHost
    }

    fn evidence_activation(
        &mut self, _: &tokio::runtime::Runtime,
    ) -> (evidence_client::migration::AuthorityReading, evidence_client::activation::Activation) {
        let activation = decide(self.authority.authority, &self.pin, &self.runtime);
        (self.authority.clone(), activation)
    }

    fn evidence_store(&mut self) -> EvidenceStore {
        self.store.clone()
    }

    fn evaluate_evidence(
        &mut self, runtime: &tokio::runtime::Runtime, git: &dyn evidence_client::GitObjects,
        store: &EvidenceStore, request: &evidence_client::VerificationRequest,
    ) -> Result<evidence_client::VerificationResult, evidence_client::EvidenceError> {
        let store = match store {
            EvidenceStore::Configured(store) => store.as_ref(),
            EvidenceStore::Invalid(problem) => return Err(evidence_client::EvidenceError::Unavailable(problem.clone())),
            EvidenceStore::Unconfigured => return Err(evidence_client::EvidenceError::Unavailable("no bucket read".to_owned())),
        };
        let forge = evidence_client::github::GitHubForge::from_env(&request.context().full_name, |_| None)?;
        runtime.block_on(evidence_client::qualification::evaluate_sources(request.context(), git, &forge, Some(store), request, None))
    }

    fn submit_evidence(
        &mut self, _: &tokio::runtime::Runtime, _: &str, _: &evidence_client::pending::PendingBundle,
    ) -> Result<String, evidence_client::EvidenceError> {
        self.inbox_attempts += 1;
        if self.inbox_failure {
            return Err(evidence_client::EvidenceError::Unavailable("fixture inbox transport".to_owned()));
        }
        Ok("refs/heads/evidence/inbox/fixture".to_owned())
    }

    fn evidence_git(
        &mut self,
    ) -> Result<std::sync::Arc<dyn evidence_client::GitObjects>, evidence_client::EvidenceError> {
        Ok(std::sync::Arc::new(super::bucket::FakeGit))
    }

    fn home(&self) -> Option<PathBuf> {
        Some(self.home.clone())
    }

    fn variable(&self, name: &str) -> Option<OsString> {
        self.variables.get(name).cloned()
    }

    fn today(&self) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 10).unwrap()
    }

    fn policy_today(&self) -> NaiveDate {
        self.today()
    }

    fn cancelled(&self) -> Option<CancelSignal> {
        self.cancelled.get()
    }

    fn emit(&mut self, diagnostic: &Diagnostic) {
        self.emitted.push(diagnostic.to_string());
    }
}

struct Services(Fake);

impl PushServices for Services {
    fn object_hash(&mut self, _cwd: &Path) -> anyhow::Result<gix::hash::Kind> {
        Ok(gix::hash::Kind::Sha1)
    }

    fn emit(&mut self, diagnostic: &Diagnostic) {
        self.0.emitted.push(diagnostic.to_string());
    }

    fn session(
        &mut self,
        _request: &PushRequest,
        body: &mut dyn FnMut(&mut dyn PushSession) -> anyhow::Result<()>,
    ) -> anyhow::Result<()> {
        body(&mut self.0)
    }
}

pub(super) fn push(fake: Fake, mode: &str, selection: Option<&str>, input: &str) -> (PushOutcome, Fake) {
    push_with(fake, Some(mode), selection, input)
}

/// [`push`] with the mode variable possibly unset.
pub(super) fn push_with(
    fake: Fake,
    mode: Option<&str>,
    selection: Option<&str>,
    input: &str,
) -> (PushOutcome, Fake) {
    let request = PushRequest {
        cwd: fake.root.clone(),
        remote_name: "origin".to_owned(),
        remote_url: fake.url.clone(),
        input: input.as_bytes().to_vec(),
        mode: mode.map(OsString::from),
        selection: selection.map(OsString::from),
    };
    let mut services = Services(fake);
    let outcome = run(request, &mut services).expect("no boundary failed");
    (outcome, services.0)
}

pub(super) fn line(local_ref: &str, local: &str, remote_ref: &str, remote: &str) -> String {
    format!("{local_ref} {local} {remote_ref} {remote}\n")
}

pub(super) fn feature(local: &str) -> String {
    line("refs/heads/feature", local, "refs/heads/feature", ZERO)
}

pub(super) fn main_push(remote: &str) -> String {
    line("refs/heads/main", HEAD, "refs/heads/main", remote)
}

pub(super) fn blocked(outcome: &PushOutcome) -> &BlockReason {
    outcome
        .diagnostics
        .iter()
        .find_map(|diagnostic| match diagnostic {
            Diagnostic::Blocked(reason) => Some(reason),
            _ => None,
        })
        .unwrap_or_else(|| panic!("not blocked: {:#?}", outcome.diagnostics))
}

pub(super) fn problem(outcome: &PushOutcome) -> String {
    match blocked(outcome) {
        BlockReason::Review { problem, .. } => problem.clone(),
        other => panic!("not a review failure: {other:?}"),
    }
}

pub(super) fn record(environment: &str, extra: &str) -> String {
    format!(
        "{{\"environment\": \"{environment}\", \"reason\": \"no {environment} here\", \"owner\": \"ken\", \"expiry\": \"2099-01-01\"{extra}}}"
    )
}

// ---------------------------------------------------------------- review --

#[test]
fn updates_are_reviewed_in_git_order_and_skipped_updates_are_not() {
    let input = [
        line("refs/tags/v1", OTHER, "refs/tags/v1", ZERO),
        feature(HEAD),
        line("(delete)", ZERO, "refs/heads/old", OTHER),
        line("refs/heads/second", OTHER, "refs/heads/second", ZERO),
    ]
    .concat();
    let (outcome, fake) = push(Fake::new(), "scope-only", None, &input);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let ledger: Vec<(usize, ObjectId, ContextSource)> = outcome
        .reviews
        .iter()
        .map(|review| (review.context.update, review.trigger, review.context.source.clone()))
        .collect();
    assert_eq!(
        ledger,
        [
            (1, id(HEAD), ContextSource::Provisional { incoming: false }),
            (3, id(OTHER), ContextSource::Provisional { incoming: false }),
        ]
    );
    assert!(outcome.reviews.iter().all(|review| review.status == ReviewStatus::Passed));
    assert_eq!(fake.selections().len(), 2);
    // Each update is planned against the remote's main with its own path set.
    assert_eq!(
        fake.calls.iter().filter(|call| matches!(call, Call::ArgumentsFile(..))).cloned().collect::<Vec<_>>(),
        [Call::ArgumentsFile(id(MAIN_TIP), id(HEAD)), Call::ArgumentsFile(id(MAIN_TIP), id(OTHER))]
    );
    let heads: Vec<&str> = fake.selections().iter().map(|(_, request)| request.head.as_str()).collect();
    assert_eq!(heads, [HEAD, OTHER]);
}

#[test]
fn a_push_to_main_is_compared_with_the_remote_previous_tip_and_starts_a_run() {
    let (outcome, fake) = push(Fake::new(), "auto", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let review = &outcome.reviews[0];
    assert_eq!(review.context.source, ContextSource::MainPush);
    assert_eq!(review.context.base, id(MAIN_TIP));
    assert!(fake.calls.contains(&Call::EnsureCommit(id(MAIN_TIP), "main".to_owned())));
    let (_, planner) = fake.selections()[0];
    assert_eq!(planner.event.as_deref(), Some("push"));
    assert_eq!(planner.base, MAIN_TIP);
    // Auto resolved to strict because the push starts a run.
    assert_eq!(outcome.gates.as_ref().unwrap().mode, PushMode::Strict);
}

#[test]
fn a_remote_main_tip_that_cannot_be_fetched_blocks() {
    let mut fake = Fake::new();
    fake.missing.push(id(MAIN_TIP));
    let (outcome, fake) = push(fake, "auto", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 2);
    assert!(problem(&outcome).contains("not available locally even after fetching origin"));
    assert!(fake.helpers().is_empty() && fake.selections().is_empty());
}

#[test]
fn a_branch_creating_push_of_main_plans_full_scope_and_its_gates_replan() {
    let (outcome, fake) = push(Fake::new(), "strict", None, &main_push(ZERO));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let (_, planner) = fake.selections()[0];
    assert!(planner.all);
    assert!(planner.files.is_empty() && planner.deleted.is_empty());
    assert!(!fake.calls.iter().any(|call| matches!(call, Call::ArgumentsFile(..))));
    // No receipt binds an all-zero base, and the gates replan rather than
    // consume the plan. The selection is still drafted (its context has an
    // unavailable base) and withheld here, as every anonymous one is.
    assert!(matches!(outcome.selection, SelectionPublication::Withheld(_)));
    assert_eq!(outcome.gates.as_ref().unwrap().plan_in, None);
    assert_eq!(
        outcome.validation,
        Some(Validation::Withheld(WithholdReason::NoReviewedComparison))
    );
}

#[test]
fn every_open_pull_request_is_reviewed_in_gh_order() {
    let mut fake = Fake::new();
    fake.url = Some(GITHUB.to_owned());
    fake.gh = Gh::Lists(TWO_OPEN);
    let bases: HashMap<String, ObjectId> = parse_two_open().into_iter().collect();
    for (branch, tip) in &bases {
        fake.tips.insert(branch.clone(), *tip);
    }
    let (outcome, fake) = push(fake, "auto", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(fake.calls.contains(&Call::PullRequests("owner/repo".to_owned(), "feature".to_owned())));
    let sources: Vec<ContextSource> = outcome.reviews.iter().map(|review| review.context.source.clone()).collect();
    let expected: Vec<ContextSource> = parse_two_open_numbers()
        .into_iter()
        .map(|(number, base_branch)| ContextSource::PullRequest {
            number,
            base_branch,
            incoming: false,
        })
        .collect();
    assert_eq!(sources, expected);
    // An open pull request starts a run, so auto gates strictly.
    assert_eq!(outcome.gates.as_ref().unwrap().mode, PushMode::Strict);
    // Every context is planned; one selection is drafted, for HEAD's first,
    // and an anonymous remote's is withheld.
    assert_eq!(fake.selections().len(), outcome.reviews.len());
    assert!(matches!(outcome.selection, SelectionPublication::Withheld(_)));
}

/// The fixture's `(number, base)` pairs, with a distinct tip per base.
fn parse_two_open_numbers() -> Vec<(u64, String)> {
    crate::ci_push::parse_pull_requests(TWO_OPEN.as_bytes(), "two-open.json")
        .unwrap()
        .into_iter()
        .map(|pull_request| (pull_request.number, pull_request.base_branch))
        .collect()
}

fn parse_two_open() -> Vec<(String, ObjectId)> {
    parse_two_open_numbers()
        .into_iter()
        .enumerate()
        .map(|(index, (_, base))| (base, id(&format!("{:x}", index + 5).repeat(40))))
        .collect()
}

#[test]
fn a_base_this_push_also_updates_is_reviewed_at_both_states() {
    let mut fake = Fake::new();
    fake.url = Some(GITHUB.to_owned());
    fake.gh = Gh::Lists(r#"[{"number": 7, "baseRefName": "develop"}]"#);
    fake.tips.insert("develop".to_owned(), id(BASE_TIP));
    let input = [feature(HEAD), line("refs/heads/develop", OTHER, "refs/heads/develop", BASE_TIP)].concat();
    let (outcome, _) = push(fake, "scope-only", None, &input);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let first: Vec<(ObjectId, ContextSource)> = outcome
        .reviews
        .iter()
        .filter(|review| review.context.update == 0)
        .map(|review| (review.context.base, review.context.source.clone()))
        .collect();
    let pull_request = |incoming| ContextSource::PullRequest {
        number: 7,
        base_branch: "develop".to_owned(),
        incoming,
    };
    assert_eq!(first, [(id(BASE_TIP), pull_request(false)), (id(OTHER), pull_request(true))]);
}

#[test]
fn a_base_created_by_the_same_push_has_only_its_incoming_state() {
    let mut fake = Fake::new();
    fake.url = Some(GITHUB.to_owned());
    fake.gh = Gh::Lists(r#"[{"number": 7, "baseRefName": "develop"}]"#);
    let input = [feature(HEAD), line("refs/heads/develop", OTHER, "refs/heads/develop", ZERO)].concat();
    let (outcome, _) = push(fake, "scope-only", None, &input);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].context.base, id(OTHER));
    assert_eq!(
        outcome.reviews[0].context.source,
        ContextSource::PullRequest {
            number: 7,
            base_branch: "develop".to_owned(),
            incoming: true
        }
    );
    assert_eq!(outcome.reviews.iter().filter(|review| review.context.update == 0).count(), 1);
}

#[test]
fn a_push_deleting_an_open_pull_requests_base_is_refused() {
    let mut fake = Fake::new();
    fake.url = Some(GITHUB.to_owned());
    fake.gh = Gh::Lists(r#"[{"number": 7, "baseRefName": "develop"}]"#);
    fake.tips.insert("develop".to_owned(), id(BASE_TIP));
    let input = [feature(HEAD), line("(delete)", ZERO, "refs/heads/develop", BASE_TIP)].concat();
    let (outcome, fake) = push(fake, "warn", None, &input);
    assert_eq!(outcome.exit_code, 2);
    let text = problem(&outcome);
    assert!(text.contains("pull request #7 into develop"), "{text}");
    assert!(text.contains("this push also deletes develop"), "{text}");
    assert!(fake.selections().is_empty() && fake.gate_calls().is_empty() && fake.submissions().is_empty());
}

#[rstest]
#[case::gh_missing(Gh::Missing, "`gh` is not installed")]
#[case::gh_fails(Gh::Fails("HTTP 401: Bad credentials\n(gh auth login)"), "failed with: HTTP 401: Bad credentials (gh auth login)")]
#[case::gh_unreadable(Gh::Lists(r#"{"number": 7}"#), "returned something ci-push could not read")]
#[case::gh_bad_number(Gh::Lists(r#"[{"number": 0, "baseRefName": "main"}]"#), "returned something ci-push could not read")]
fn a_pull_request_lookup_that_fails_blocks_every_mode(#[case] gh: Gh, #[case] expected: &str) {
    for mode in ["scope-only", "warn", "auto"] {
        let mut fake = Fake::new();
        fake.url = Some(GITHUB.to_owned());
        fake.gh = match &gh {
            Gh::Missing => Gh::Missing,
            Gh::Fails(text) => Gh::Fails(text),
            Gh::Lists(text) => Gh::Lists(text),
        };
        let (outcome, fake) = push(fake, mode, None, &feature(HEAD));
        assert_eq!(outcome.exit_code, 2, "{mode}");
        assert!(problem(&outcome).contains(expected), "{mode}: {}", problem(&outcome));
        if matches!(gh, Gh::Missing | Gh::Fails(_)) {
            assert!(problem(&outcome).contains("push with --no-verify"), "{mode}: {}", problem(&outcome));
        }
        assert!(fake.selections().is_empty() && fake.gate_calls().is_empty() && fake.submissions().is_empty());
    }
}

#[test]
fn an_unrecognized_github_url_fails_closed() {
    let mut fake = Fake::new();
    fake.url = Some("https://github.com/owner".to_owned());
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2);
    assert!(problem(&outcome).contains("names github.com in a form this hook does not read"));
    assert!(!fake.calls.iter().any(|call| matches!(call, Call::PullRequests(..))));
}

#[test]
fn a_non_github_remote_never_asks_gh_and_gets_a_provisional_plan() {
    let (outcome, fake) = push(Fake::new(), "auto", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0);
    assert!(!fake.calls.iter().any(|call| matches!(call, Call::PullRequests(..))));
    assert_eq!(outcome.reviews[0].context.source, ContextSource::Provisional { incoming: false });
    assert_eq!(outcome.reviews[0].context.base, id(MAIN_TIP));
    assert!(fake.emitted.iter().any(|line| line.contains(&format!(
        "provisional: no open pull request, since {ELSEWHERE} is not a GitHub remote"
    ))));
    assert!(matches!(outcome.selection, SelectionPublication::Withheld(_)));
    // A provisional plan starts no run: auto runs no gate.
    assert!(outcome.diagnostics.contains(&Diagnostic::NoGateRuns));
    assert!(fake.gate_calls().is_empty());
}

#[test]
fn a_github_branch_with_no_open_pull_request_gets_a_provisional_plan() {
    let mut fake = Fake::new();
    fake.url = Some(GITHUB.to_owned());
    let (outcome, fake) = push(fake, "auto", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(
        fake.calls.iter().filter(|call| matches!(call, Call::PullRequests(..))).collect::<Vec<_>>(),
        [&Call::PullRequests("owner/repo".to_owned(), "feature".to_owned())]
    );
    assert_eq!(outcome.reviews[0].context.source, ContextSource::Provisional { incoming: false });
    assert!(fake.emitted.iter().any(|line| line.contains(
        "provisional: no open pull request from feature on owner/repo; a pull request opened against main before main advances will run this plan"
    )));
    let (_, planner) = fake.selections()[0];
    assert_eq!((planner.base.as_str(), planner.head.as_str()), (MAIN_TIP, HEAD));
    assert!(outcome.diagnostics.contains(&Diagnostic::NoGateRuns));

    // The pull request opened next is the trigger, so the provisional plan
    // is constrained all the same.
    let mut fake = Fake::new();
    fake.url = Some(GITHUB.to_owned());
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", ""));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1);
    let BlockReason::Constraint { refusals, .. } = blocked(&outcome) else { panic!() };
    assert!(refusals[0].contains("no wsl2-ubuntu here"), "{refusals:?}");
    assert_eq!(outcome.selection, SelectionPublication::NotRecorded);
    assert!(fake.submissions().is_empty());
}

#[test]
fn a_provisional_base_that_cannot_be_read_blocks() {
    let mut fake = Fake::new();
    fake.tips.clear();
    let (outcome, _) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2);
    assert!(problem(&outcome).contains("provisional plan against the remote's main cannot be resolved"));
}

#[test]
fn the_planner_gets_the_committed_paths_and_no_constraint_store() {
    let (outcome, fake) = push(Fake::new(), "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0);
    let (root, planner) = fake.selections()[0];
    assert_eq!(root, crate::ci_push::planner::planned_root(&fake.root));
    assert_eq!(planner.event.as_deref(), Some("pull_request"));
    assert_eq!(planner.head, HEAD);
    assert!(!planner.all && planner.plan_generation.is_none());
    // The `--arguments-file` tail, as the planner read it.
    assert_eq!(planner.files, ["kept.rs"]);
    assert_eq!(planner.deleted, ["gone.rs"]);
    assert!(planner.constraints.is_none() && planner.prohibitions.is_empty());
    // The evidence verifier reads the plan the planner selected, and the
    // reviewed plan is it with no evidence applied.
    let verify = &fake.python_args("local_evidence.py verify")[0];
    assert!(value(verify, "--plan").ends_with("plan.json"), "{verify:?}");
    assert_eq!(fake.reviewed_field("head"), HEAD);
    assert_eq!(fake.reviewed_field("accepted_evidence"), serde_json::json!([]));
}


#[test]
fn a_planner_failure_blocks_naming_the_revision_and_its_error() {
    let mut fake = Fake::new();
    fake.fail = Some(("plan", 1, 3));
    let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2);
    let text = problem(&outcome);
    assert!(text.contains("the planner could not resolve the committed scope of 111111111 against 333333333"), "{text}");
    assert!(text.contains("plan refused"), "{text}");
    assert_eq!(outcome.reviews[0].status, ReviewStatus::Blocked);
    assert!(fake.helpers().is_empty() && fake.gate_calls().is_empty());
}

#[test]
fn a_verifier_failure_blocks_naming_the_revision_and_the_command() {
    let mut fake = Fake::new();
    fake.fail = Some(("verify", 1, 3));
    let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2);
    let text = problem(&outcome);
    assert!(text.contains("published evidence could not be verified against the resolved plan of 111111111"), "{text}");
    assert!(text.contains("exited with status 3") && text.contains("verify refused"), "{text}");
    assert!(text.contains("`python ") && text.contains(".py "), "{text}");
    assert_eq!(outcome.reviews[0].status, ReviewStatus::Blocked);
    assert!(fake.gate_calls().is_empty() && fake.reviewed.is_empty());
}

/// A plan the overlay refuses: one of its cells names no known execution.
const UNKNOWN_EXECUTION: &str = "\"execution\": \"elsewhere\"";

#[test]
fn an_evidence_application_failure_blocks_naming_the_revision() {
    let mut fake = Fake::new();
    let plan: &'static str = MACOS_EXECUTING.replacen("\"execution\": \"execute\"", UNKNOWN_EXECUTION, 1).leak();
    assert!(plan.contains(UNKNOWN_EXECUTION));
    fake.plans.insert(id(HEAD), plan);
    let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2);
    let text = problem(&outcome);
    assert!(text.contains("the verified evidence could not be applied to the resolved plan of 111111111"), "{text}");
    assert!(fake.gate_calls().is_empty() && fake.reviewed.is_empty());
}

#[test]
fn a_later_context_failure_publishes_nothing_and_runs_no_gate() {
    // HEAD's own context drafts a selection; the next update's review
    // fails, so neither the submission nor any gate may follow.
    let mut fake = Fake::new();
    fake.fail = Some(("verify", 2, 1));
    let input = [feature(HEAD), line("refs/heads/second", OTHER, "refs/heads/second", ZERO)].concat();
    let (outcome, fake) = push(fake, "strict", None, &input);
    assert_eq!(outcome.exit_code, 2);
    assert!(fake.submissions().is_empty());
    assert!(fake.gate_calls().is_empty());
    assert_eq!(outcome.selection, SelectionPublication::NotRecorded);
    let statuses: Vec<ReviewStatus> = outcome.reviews.iter().map(|review| review.status).collect();
    assert_eq!(statuses, [ReviewStatus::Passed, ReviewStatus::Blocked]);
    assert!(matches!(blocked(&outcome), BlockReason::Review { update: Some(update), .. } if update == "refs/heads/second -> refs/heads/second"));
}

#[test]
fn python_that_cannot_be_found_blocks_before_any_review() {
    let mut fake = Fake::new();
    fake.python_missing = true;
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 2);
    assert!(problem(&outcome).contains("need Python"));
    assert_eq!(fake.calls, [Call::SelectPython]);
}

#[rstest]
#[case::not_head(OTHER, false, "222222222 is not HEAD")]
#[case::dirty(HEAD, true, "the checkout has uncommitted changes")]
fn a_revision_that_is_not_the_clean_checkout_is_reviewed_in_a_temporary_tree(
    #[case] pushed: &str,
    #[case] dirty: bool,
    #[case] why: &str,
) {
    let mut fake = Fake::new();
    fake.dirty = dirty;
    let (outcome, fake) = push(fake, "scope-only", None, &feature(pushed));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].tree, TreeSource::Temporary);
    let tree = fake.root.parent().unwrap().join("tree-1");
    let (root, _) = fake.selections()[0];
    assert_eq!(root, crate::ci_push::planner::planned_root(&tree));
    let verify = fake.calls.iter().find_map(|call| match call {
        Call::Python { script, args, .. } if script == "local_evidence.py" => Some(args[0].clone()),
        _ => None,
    });
    assert!(Path::new(&verify.unwrap()).starts_with(&tree));
    // The tree is released after the update's last context.
    let position = |wanted: &Call| fake.calls.iter().position(|call| call == wanted).unwrap();
    assert!(position(&Call::Materialize(id(pushed))) < position(&Call::Release));
    assert!(fake.emitted.iter().any(|line| line.contains(why)));
}

#[test]
fn the_clean_checkout_is_planned_in_place() {
    let (outcome, fake) = push(Fake::new(), "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.reviews[0].tree, TreeSource::Checkout);
    assert!(!fake.calls.iter().any(|call| matches!(call, Call::Materialize(_) | Call::Release)));
}

/// The checkout changes after the push-start snapshot, while the
/// interpreter is selected: the committed tree is materialized from the
/// pushed commit, and that committed tree is what is planned.
#[rstest]
#[case::dirtied(Transition::Dirty, "the checkout has uncommitted changes")]
#[case::head_moved(Transition::Head(id(OTHER)), "HEAD moved off 111111111")]
#[case::unreadable_head(Transition::UnreadableHead, "HEAD cannot be read")]
#[case::unreadable_status(Transition::UnreadableStatus, "status cannot be read")]
fn a_checkout_that_changes_before_tree_selection_is_not_reused(#[case] change: Transition, #[case] why: &str) {
    let mut fake = Fake::new();
    fake.transition = Some(("select-python", change));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].trigger, id(HEAD));
    assert_eq!(outcome.reviews[0].tree, TreeSource::Temporary);
    assert!(fake.calls.contains(&Call::Materialize(id(HEAD))));
    let (root, planner) = fake.selections()[0];
    assert_eq!(root, crate::ci_push::planner::planned_root(&fake.root.parent().unwrap().join("tree-1")));
    assert_eq!(planner.head, HEAD);
    assert!(matches!(outcome.selection, SelectionPublication::Withheld(_)));
    assert!(fake.emitted.iter().any(|line| line.contains(why)), "{:#?}", fake.emitted);
}

#[test]
fn a_temporary_tree_is_released_when_its_review_fails() {
    let mut fake = Fake::new();
    fake.fail = Some(("verify", 1, 1));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(OTHER));
    assert_eq!(outcome.exit_code, 2);
    assert_eq!(fake.calls.last(), Some(&Call::Release));
}

#[test]
fn a_signal_during_review_blocks_with_its_status_and_runs_nothing_after() {
    let mut fake = Fake::new();
    fake.signal_during = Some(("verify", CancelSignal::Terminate));
    let (outcome, fake) = push(fake, "warn", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 143);
    assert_eq!(blocked(&outcome), &BlockReason::Interrupted { exit_code: 143 });
    assert!(fake.reviewed.is_empty(), "no plan is reviewed after the signal");
    assert!(fake.gate_calls().is_empty() && fake.submissions().is_empty());
}

// ----------------------------------------------------------- constraints --

#[rstest]
#[case::auto("auto")]
#[case::strict("strict")]
#[case::warn("warn")]
#[case::scope_only("scope-only")]
fn an_executing_prohibited_cell_blocks_every_mode(#[case] mode: &str) {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", ""));
    let (outcome, fake) = push(fake, mode, None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 1);
    match blocked(&outcome) {
        BlockReason::Constraint { update, refusals } => {
            assert_eq!(update, "refs/heads/main -> refs/heads/main");
            assert_eq!(refusals, &["wsl2-ubuntu: no wsl2-ubuntu here (set by ken, expires 2099-01-01)"]);
        }
        other => panic!("{other:?}"),
    }
    assert!(fake.gate_calls().is_empty() && fake.submissions().is_empty());
}

#[rstest]
#[case::reused(WSL_REUSED)]
#[case::absent(WSL_ABSENT)]
fn a_reused_or_absent_prohibited_environment_does_not_block(#[case] plan: &'static str) {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), plan);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", ""));
    let (outcome, fake) = push(fake, "strict", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(!outcome.diagnostics.iter().any(|diagnostic| matches!(diagnostic, Diagnostic::Blocked(_))));
    assert_eq!(fake.gate_calls().len(), 1, "the gates still run");
}

#[test]
fn an_expired_prohibition_is_reported_and_does_not_block() {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", "").replace("2099-01-01", "2026-11-09"));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0);
    assert!(fake.emitted.iter().any(|line| line.starts_with("ci-constraints: ignoring expired constraint")));
}

#[rstest]
#[case::remote_name("feature", 1)]
#[case::local_name("work", 1)]
#[case::another_branch("unrelated", 0)]
fn a_renamed_refspec_binds_a_record_under_either_branch_name(#[case] branch: &str, #[case] exit_code: u8) {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", &format!(", \"branch\": \"{branch}\"")));
    let input = line("refs/heads/work", HEAD, "refs/heads/feature", ZERO);
    let (outcome, fake) = push(fake, "scope-only", None, &input);
    assert_eq!(outcome.exit_code, exit_code, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].branches, ["feature", "work"]);
    assert!(fake.emitted.iter().any(|line| line.starts_with("Branch identity: feature (pushed from work;")));
}

#[rstest]
#[case::this_remote(ELSEWHERE, 1)]
#[case::another_remote("https://example.com/owner/other.git", 0)]
fn the_repository_identity_is_the_remote_being_pushed_to(#[case] repository: &str, #[case] exit_code: u8) {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), WSL_EXECUTING);
    fake.constraint("wsl.json", &record("wsl2-ubuntu", &format!(", \"repository\": \"{repository}\"")));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, exit_code, "{:#?}", outcome.diagnostics);
    assert!(fake.emitted.contains(&format!("Remote: origin ({ELSEWHERE})")));
}

#[test]
fn a_malformed_record_binds_and_names_its_field() {
    let fake = Fake::new();
    fake.constraint("bad.json", &record("wsl2-ubuntu", ", \"branch\": 7"));
    let (outcome, _) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 1);
    let BlockReason::Constraint { refusals, .. } = blocked(&outcome) else { panic!() };
    assert!(refusals[0].contains("bad.json") && refusals[0].contains("branch"), "{refusals:?}");
}

// ------------------------------------------------------------- selection --

#[test]
fn a_selection_is_submitted_after_every_review_and_before_auto_decides() {
    let input = [feature(HEAD), line("refs/heads/second", OTHER, "refs/heads/second", ZERO)].concat();
    let (outcome, fake) = push(publishing_fake(), "auto", None, &input);
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(matches!(&outcome.selection, SelectionPublication::Submitted { base, .. } if *base == id(MAIN_TIP)));
    let submitted = fake.calls.iter().position(|call| matches!(call, Call::Submit(_))).unwrap();
    let last_selection = fake.calls.iter().rposition(|call| matches!(call, Call::Select { .. })).unwrap();
    assert!(last_selection < submitted, "the submission waits for every review");
    assert!(fake.gate_calls().is_empty());
}

#[test]
fn scope_only_submits_heads_selection_built_from_its_claim() {
    let (outcome, fake) = push(publishing_fake(), "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let [submission] = fake.submissions()[..] else { panic!("{:#?}", fake.calls) };
    assert_eq!(submission.environment, "macos-latest");
    assert_eq!(submission.source.reference, "refs/heads/feature");
    assert_eq!(submission.source.head.0, HEAD);
    assert_eq!(submission.source.tree.0, TREE);
    assert_eq!(submission.source.repository_id, evidence_client::RepositoryContext::rusty_biscuit().repository_id);
    // The claim names the selection's own bytes and the context it planned.
    let claim = &submission.claim;
    assert_eq!(claim.selection_bytes, submission.selection.len() as u64);
    assert_eq!(claim.context.head.0, HEAD);
    assert_eq!(claim.context.base.as_ref().map(|base| base.0.as_str()), Some(MAIN_TIP));
    assert_eq!(claim.context.diff_kind, evidence_client::plan_contract::transport::DiffKind::Computed);
    assert_eq!(claim.context.integration_ref, "refs/heads/main");
    let selection: serde_json::Value = serde_json::from_slice(&submission.selection).unwrap();
    assert_eq!(selection["head"], HEAD);
    assert!(matches!(&outcome.selection, SelectionPublication::Submitted { locator, .. } if locator.starts_with("refs/heads/evidence/inbox/")));
    assert!(advised(&fake, "Submitted the selection of 111111111 (base 333333333) at refs/heads/evidence/inbox/"));
    assert!(fake.gate_calls().is_empty());
}

#[test]
fn an_unpublishable_context_submits_nothing_and_says_so_once() {
    // A remote that is not this repository plans an anonymous context.
    let mut fake = publishing_fake();
    fake.url = Some(ELSEWHERE.to_owned());
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(fake.submissions().is_empty());
    let said: Vec<&String> = fake.emitted.iter().filter(|line| line.starts_with("No selection is submitted for 111111111")).collect();
    assert_eq!(said.len(), 1, "{:#?}", fake.emitted);
    assert!(said[0].contains("its planning context is unpublishable (anonymous)"), "{said:?}");
    assert_eq!(outcome.selection, SelectionPublication::Withheld("its planning context is unpublishable (anonymous)".to_owned()));
}

#[test]
fn a_selection_another_host_might_narrow_is_not_submitted() {
    let mut fake = publishing_fake();
    fake.withheld = Some(ci_planner::context::Unpublishable::AnalysisUnavailable);
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(fake.submissions().is_empty());
    let why = "its selection may differ on another host (analysis-unavailable)";
    assert_eq!(outcome.selection, SelectionPublication::Withheld(why.to_owned()));
}

#[rstest]
#[case::notes(Fake::new(), "the evidence authority is notes")]
#[case::paused(paused_fake(), "evidence publication is paused")]
fn an_authority_that_ingests_no_submission_withholds_the_selection(#[case] mut fake: Fake, #[case] why: &str) {
    fake.url = Some(super::bucket::THIS_REPOSITORY.to_owned());
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(fake.submissions().is_empty());
    assert!(matches!(&outcome.selection, SelectionPublication::Withheld(reason) if reason.contains(why)), "{:?}", outcome.selection);
}

#[test]
fn a_dirty_checkout_still_submits_its_committed_selection() {
    let mut fake = publishing_fake();
    fake.dirty = true;
    let (outcome, _) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert!(matches!(&outcome.selection, SelectionPublication::Submitted { base, .. } if *base == id(MAIN_TIP)));
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::InitialDirty)));
}

/// The checkout is clean when it is chosen as the tree, then changes after
/// its selection ran (the render step follows it): the selection may hold
/// the edit, so it is not submitted as the commit's.
#[test]
fn a_checkout_that_changes_while_it_is_planned_in_place_submits_no_selection() {
    let mut fake = publishing_fake();
    fake.transition = Some(("render", Transition::Dirty));
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].tree, TreeSource::Checkout);
    assert!(fake.submissions().is_empty());
    assert_eq!(
        outcome.selection,
        SelectionPublication::Withheld(
            "the checkout changed while it was planned (the checkout has uncommitted changes)".to_owned()
        )
    );
}

#[test]
fn a_failed_submission_is_named_and_leaves_the_exit_code_alone() {
    let mut fake = publishing_fake();
    fake.submit_fails = true;
    let (outcome, fake) = push(fake, "scope-only", None, &feature(HEAD));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(matches!(&outcome.selection, SelectionPublication::Failed { message, .. } if message.contains("refused")));
    assert!(advised(&fake, "Selection SUBMISSION failed for 111111111"), "{:#?}", fake.emitted);
    assert!(!outcome.diagnostics.iter().any(|diagnostic| matches!(diagnostic, Diagnostic::Blocked(_))));
}

#[test]
fn a_failed_submission_still_feeds_the_reviewed_plan_to_the_gates() {
    let mut fake = publishing_fake();
    fake.submit_fails = true;
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert!(matches!(outcome.selection, SelectionPublication::Failed { .. }));
    assert!(outcome.gates.as_ref().unwrap().plan_in.is_some());
    assert_eq!(fake.gate_calls().len(), 1);
}

#[test]
fn no_session_call_writes_a_scope_note() {
    // The session has no note boundary at all; every Git write a push makes
    // is a submission through the inbox transport.
    let (_, fake) = push(publishing_fake(), "strict", None, &feature(HEAD));
    assert!(fake.calls.iter().all(|call| !format!("{call:?}").contains("ci-local/scope")));
    assert_eq!(fake.submissions().len(), 1);
}

/// A fake that pushes this repository under `r2` with writes enabled, so its
/// selection is published.
pub(super) fn publishing_fake() -> Fake {
    let mut fake = super::bucket::bucket_fake(&super::bucket::MemoryStore::with_state("r2"));
    fake.pin = PinReading::Read(Capabilities::runtime());
    fake
}

fn paused_fake() -> Fake {
    super::bucket::bucket_fake(&super::bucket::MemoryStore::with_state("paused"))
}

fn advised(fake: &Fake, needle: &str) -> bool {
    fake.emitted.iter().any(|line| line.contains(needle))
}

// ----------------------------------------------------------------- gates --

/// The checkout changes after the tree was chosen, while the plan is
/// rendered: the gates get no reviewed plan, so they replan, and validation
/// is withheld.
#[rstest]
#[case::dirtied(Transition::Dirty, WithholdReason::FinalDirty)]
#[case::unreadable_status(Transition::UnreadableStatus, WithholdReason::FinalDirty)]
#[case::head_moved(Transition::Head(id(OTHER)), WithholdReason::HeadChanged)]
#[case::unreadable_head(Transition::UnreadableHead, WithholdReason::HeadChanged)]
fn a_checkout_that_changes_before_the_gates_replans_and_publishes_no_validation(
    #[case] change: Transition,
    #[case] reason: WithholdReason,
) {
    let mut fake = Fake::new();
    fake.transition = Some(("render", change));
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    assert_eq!(outcome.reviews[0].tree, TreeSource::Checkout);
    assert!(!gate_variables(&fake).contains_key("BISCUIT_CI_PLAN_IN"), "the gates replan");
    assert_eq!(outcome.gates.as_ref().unwrap().plan_in, None);
    assert_eq!(outcome.validation, Some(Validation::Withheld(reason)));
    assert!(fake.published.is_empty());
}

fn gate_variables(fake: &Fake) -> HashMap<String, String> {
    match fake.gate_calls().as_slice() {
        [Call::Gates { variables, .. }] => variables.clone(),
        other => panic!("expected one gate run, got {other:?}"),
    }
}

#[test]
fn a_clean_head_feeds_its_reviewed_plan_to_the_gates_and_publishes_validation() {
    let (outcome, fake) = push(Fake::new(), "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0, "{:#?}", outcome.diagnostics);
    let variables = gate_variables(&fake);
    let review = &variables["BISCUIT_CI_PLAN_IN"];
    assert!(review.ends_with("review.json"), "{review}");
    for name in ["BISCUIT_CI_SCOPE_OUT", "BISCUIT_CI_PLAN_OUT", "BISCUIT_CI_REPORTS_OUT"] {
        assert!(variables.contains_key(name), "{name}");
    }
    // The receipt is recorded against the same context's raw plan and base.
    let receipt = fake.published_receipt();
    let raw = evidence_client::canonical::load_strict(&fake.verified_plans[0], usize::MAX).unwrap();
    let scope_identity = evidence_client::canonical::identity(&evidence_client::canonical::canonical(&raw));
    assert_eq!(receipt["scope_identity"], scope_identity.as_str());
    assert_eq!((receipt["base"].as_str(), receipt["head"].as_str(), receipt["tree"].as_str()), (Some(MAIN_TIP), Some(HEAD), Some(TREE)));
    assert_eq!(receipt["environment"], "macos-latest");
    let report_dir = fake.evidence_root().join(HEAD).join("macos-latest");
    assert_eq!(receipt["host"]["report_dir"], report_dir.to_string_lossy().as_ref());
    assert_eq!(receipt["cells"][0]["report"], "alpha-L1.xml");
    assert_eq!(
        outcome.validation,
        Some(Validation::Published {
            environment: "macos-latest".to_owned(),
            cells: Some(1),
            report_dir: report_dir.clone(),
        })
    );
    assert!(report_dir.join("alpha-L1.xml").is_file(), "reports are retained before the receipt");
    assert_eq!(outcome.diagnostics.last(), Some(&Diagnostic::GatesPassed));
}

#[rstest]
#[case::override_(Some(" alpha  beta "), false, WithholdReason::SelectionOverride)]
#[case::dirty(None, true, WithholdReason::InitialDirty)]
fn an_override_or_dirty_checkout_replans_and_publishes_no_validation(
    #[case] selection: Option<&str>,
    #[case] dirty: bool,
    #[case] reason: WithholdReason,
) {
    let mut fake = Fake::new();
    fake.dirty = dirty;
    let (outcome, fake) = push(fake, "strict", selection, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    let Call::Gates { selection: selectors, variables, .. } = fake.gate_calls()[0].clone() else { panic!() };
    assert!(!variables.contains_key("BISCUIT_CI_PLAN_IN"), "the gates replan");
    if selection.is_some() {
        assert_eq!(selectors, ["alpha", "beta"]);
    }
    assert_eq!(outcome.validation, Some(Validation::Withheld(reason)));
    assert!(fake.published.is_empty());
    // The override narrows the gates only, never the review.
    assert_eq!(fake.selections().len(), 1);
    assert!(fake.selections()[0].1.environments.is_empty() && fake.selections()[0].1.files == ["kept.rs"]);
}

#[test]
fn a_push_that_does_not_carry_head_reviews_its_revision_and_withholds_validation() {
    let input = line("refs/heads/main", OTHER, "refs/heads/main", MAIN_TIP);
    let (outcome, fake) = push(Fake::new(), "strict", None, &input);
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(outcome.reviews[0].trigger, id(OTHER));
    assert_eq!(outcome.selection, SelectionPublication::NotRecorded);
    assert!(!gate_variables(&fake).contains_key("BISCUIT_CI_PLAN_IN"));
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::OutgoingHeadMissing)));
}

#[test]
fn a_strict_failure_publishes_its_complete_evidence_then_blocks() {
    let mut fake = Fake::new();
    fake.gates.code = 3;
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 3);
    assert_eq!(blocked(&outcome), &BlockReason::GateFailed { exit_code: 3 });
    let verdict = fake.emitted.last().unwrap();
    assert!(verdict.contains("validation failed (exit 3)") && verdict.contains("--no-verify"), "{verdict}");
    assert_eq!(fake.python_args("observation_notes.py publish-receipt").len(), 1);
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })));
    // Publication comes before the verdict.
    let published = outcome.diagnostics.iter().position(|diagnostic| matches!(diagnostic, Diagnostic::Info(text) if text.starts_with("Published 1"))).unwrap();
    let verdict = outcome.diagnostics.iter().position(|diagnostic| matches!(diagnostic, Diagnostic::Blocked(_))).unwrap();
    assert!(published < verdict);
}

#[test]
fn warn_lets_an_ordinary_failure_through_and_still_publishes_it() {
    let mut fake = Fake::new();
    fake.gates.code = 1;
    let (outcome, _) = push(fake, "warn", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(outcome.diagnostics.last(), Some(&Diagnostic::WarnedFailure { exit_code: 1 }));
    assert!(outcome.diagnostics.last().unwrap().to_string().contains("--no-verify"));
    assert!(matches!(outcome.validation, Some(Validation::Published { .. })));
}

#[rstest]
#[case::gate_exit_130(Gates { code: 130, ..Gates::default() }, 130)]
#[case::interrupted_marker(Gates { code: 1, marker: true, ..Gates::default() }, 130)]
#[case::hook_signalled(Gates { signal: Some(CancelSignal::Hangup), ..Gates::default() }, 129)]
fn an_interrupted_run_blocks_even_in_warn_and_withholds_validation(#[case] gates: Gates, #[case] exit_code: u8) {
    for mode in ["warn", "strict"] {
        let mut fake = Fake::new();
        fake.gates = gates.clone();
        let (outcome, fake) = push(fake, mode, None, &main_push(MAIN_TIP));
        assert_eq!(outcome.exit_code, exit_code, "{mode}");
        assert_eq!(blocked(&outcome), &BlockReason::Interrupted { exit_code });
        assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::Interrupted)));
        assert!(fake.published.is_empty());
        assert!(!fake.evidence_root().exists(), "nothing is retained for an interrupted run");
    }
}

#[rstest]
#[case::tree_dirtied(Gates { tree_dirtied: true, ..Gates::default() }, WithholdReason::SnapshotChanged)]
#[case::no_plan(Gates { plan: false, ..Gates::default() }, WithholdReason::NoLocalPlan)]
#[case::no_manifest(Gates { manifest: false, ..Gates::default() }, WithholdReason::EmptyManifest)]
fn a_run_that_is_not_the_outgoing_trees_withholds_validation(#[case] gates: Gates, #[case] reason: WithholdReason) {
    let mut fake = Fake::new();
    fake.gates = gates;
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(outcome.validation, Some(Validation::Withheld(reason)));
    assert!(fake.published.is_empty());
    assert!(fake.emitted.iter().any(|line| line.starts_with("No validation receipt:")));
}

/// A companion-only cell runs no nextest and stages no manifest record: its
/// staged case results are the run, and the receipt names them. A failing
/// case is published as the cell's failure.
#[rstest]
#[case::passing(true, "pass")]
#[case::failing(false, "fail")]
fn a_companion_only_run_is_recorded_from_its_case_results(#[case] pass: bool, #[case] outcome: &str) {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), MACOS_COMPANION_ONLY);
    fake.gates = Gates {
        manifest: false, report: None, maintenance: true, cases_pass: pass, plan_document: Some(MACOS_COMPANION_ONLY),
        ..Gates::default()
    };
    let (pushed, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert!(matches!(pushed.validation, Some(Validation::Published { cells: Some(1), .. })), "{:#?}", pushed.diagnostics);
    let receipt = fake.published_receipt();
    let cell = &receipt["cells"][0];
    assert_eq!(cell["report"], "companions/L1/alpha/companions.json");
    assert_eq!((cell["outcome"].as_str(), cell["completion"].as_str()), (Some(outcome), Some("complete")));
    assert_eq!(cell["counts"]["total"], 2);
    assert!(cell.get("cargo_reports").is_none(), "a companion-only cell has no nextest report");
    let retained = fake.evidence_root().join(HEAD).join("macos-latest").join("companions/L1/alpha/companions.json");
    assert!(retained.is_file(), "the case results are retained before the receipt names them");
}

/// The case listing alone (the runner stopped before writing results)
/// records the companion-only cell `partial` and failing.
#[test]
fn a_companion_only_run_without_case_results_is_recorded_partial() {
    let mut fake = Fake::new();
    fake.plans.insert(id(HEAD), MACOS_COMPANION_ONLY);
    fake.gates = Gates {
        manifest: false, report: None, maintenance: true, plan_document: Some(MACOS_COMPANION_ONLY), ..Gates::default()
    };
    fake.gates.results_missing = true;
    let (pushed, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert!(matches!(pushed.validation, Some(Validation::Published { cells: Some(1), .. })), "{:#?}", pushed.diagnostics);
    let cell = &fake.published_receipt()["cells"][0];
    assert_eq!((cell["outcome"].as_str(), cell["completion"].as_str()), (Some("fail"), Some("partial")));
}

#[test]
fn a_host_without_a_ci_environment_withholds_validation() {
    let mut fake = Fake::new();
    fake.environment = None;
    let (outcome, _) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::UnsupportedOs)));
}

// -------------------------------------------------------------- evidence --

#[test]
fn retry_reports_overlay_the_durable_directory() {
    let fake = Fake::new();
    let report_dir = fake.evidence_root().join(HEAD).join("macos-latest");
    std::fs::create_dir_all(&report_dir).unwrap();
    std::fs::write(report_dir.join("reused-L2.xml"), "earlier").unwrap();
    let (outcome, _fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(std::fs::read_to_string(report_dir.join("reused-L2.xml")).unwrap(), "earlier");
    assert!(report_dir.join("alpha-L1.xml").is_file());
}

#[test]
fn a_relative_evidence_root_resolves_against_the_checkout() {
    let mut fake = Fake::new();
    fake.variables.insert("BISCUIT_CI_EVIDENCE_DIR".to_owned(), "evidence".into());
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    let expected = fake.root.join("evidence").join(HEAD).join("macos-latest");
    assert!(matches!(&outcome.validation, Some(Validation::Published { report_dir, .. }) if *report_dir == expected));
    assert!(expected.join("alpha-L1.xml").is_file());
}

#[test]
fn reports_that_cannot_be_retained_publish_no_receipt_and_stay_readable() {
    let mut fake = Fake::new();
    let blocker = fake.root.parent().unwrap().join("not-a-directory");
    std::fs::write(&blocker, "").unwrap();
    fake.variables.insert("BISCUIT_CI_EVIDENCE_DIR".to_owned(), blocker.into_os_string());
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    assert_eq!(outcome.validation, Some(Validation::Withheld(WithholdReason::ReportRetentionFailed)));
    assert!(fake.published.is_empty());
    let kept = fake
        .emitted
        .iter()
        .find_map(|line| line.strip_prefix("The run's staged reports remain at "))
        .map(|path| PathBuf::from(path.trim_end_matches('.')))
        .expect("the staging path is printed");
    assert!(kept.join("alpha-L1.xml").is_file());
    std::fs::remove_dir_all(kept.parent().unwrap()).unwrap();
}

#[rstest]
#[case::recorded_locally(("publish-receipt", 1, 4), "RecordedLocally")]
#[case::publish_failed(("publish-receipt", 1, 2), "PublishFailed")]
fn a_publication_failure_is_advisory_and_keeps_the_reports(
    #[case] fail: (&'static str, usize, i32),
    #[case] expected: &str,
) {
    let mut fake = Fake::new();
    fake.fail = Some(fail);
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    let validation = format!("{:?}", outcome.validation.unwrap());
    assert!(validation.starts_with(expected), "{validation}");
    assert!(fake.evidence_root().join(HEAD).join("macos-latest").join("alpha-L1.xml").is_file());
}

/// The recorder refuses a staging manifest it cannot read: no receipt is
/// published, the advisory names the refusal, and the reports stay retained.
#[test]
fn a_refused_recording_is_advisory_and_keeps_the_reports() {
    let mut fake = Fake::new();
    fake.gates.manifest_text = Some("{\"cell\": \"alpha\"}\n");
    let (outcome, fake) = push(fake, "strict", None, &main_push(MAIN_TIP));
    assert_eq!(outcome.exit_code, 0);
    let report_dir = fake.evidence_root().join(HEAD).join("macos-latest");
    assert_eq!(outcome.validation, Some(Validation::RecordFailed { report_dir: report_dir.clone() }));
    assert!(fake.published.is_empty());
    assert!(
        fake.emitted.iter().any(|line| line.contains("record-cells refused the staged reports") && line.contains("tier is absent")),
        "{:#?}",
        fake.emitted
    );
    assert!(report_dir.join("alpha-L1.xml").is_file());
}

#[test]
fn the_environment_follows_the_host_os() {
    use crate::ci_push::ci_environment;
    use sniff::os::OsType;
    assert_eq!(ci_environment(&OsType::MacOS, "24.0.0"), Some("macos-latest"));
    assert_eq!(ci_environment(&OsType::Windows, "10.0.26100"), Some("windows-latest"));
    assert_eq!(ci_environment(&OsType::Linux, "5.15.167.4-Microsoft-standard-WSL2"), Some("wsl2-ubuntu"));
    assert_eq!(ci_environment(&OsType::Linux, "6.8.0-45-generic"), Some("ubuntu-latest"));
    assert_eq!(ci_environment(&OsType::FreeBSD, "14.1"), None);
}
