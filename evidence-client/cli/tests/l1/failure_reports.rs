//! L1: `failure-report preview` refuses before any read, and writes nothing,
//! when its arguments are invalid, the authority is not `r2`, or no store
//! credential is configured. The workflow commands (`evaluate`,
//! `check-publication`, `publish`) refuse an untrusted event, a tampered
//! proposal, a disabled reporter, and a missing credential the same way.
//! Evaluation and delivery themselves are covered by the library's
//! `failure_report*` tests.

use std::path::PathBuf;
use std::process::{Command, Output};

use serde_json::Value;

const HEAD: &str = "3333333333333333333333333333333333333333";

const STORE_VARIABLES: [&str; 8] = [
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
    "EVIDENCE_R2_ENDPOINT",
    "EVIDENCE_R2_BUCKET",
    "EVIDENCE_R2_ACCESS_KEY_ID",
    "EVIDENCE_R2_SECRET_ACCESS_KEY",
];

/// A private HOME and an empty `out` path; no store is configured and
/// GitHub is unreachable.
struct Fixture {
    dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self { dir: tempfile::tempdir().expect("tempdir") }
    }

    fn out(&self) -> PathBuf {
        self.dir.path().join("out")
    }

    fn run(&self, args: &[&str]) -> Output {
        let out = self.out();
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command
            .current_dir(self.dir.path())
            .env("HTTPS_PROXY", crate::common::offline_proxy())
            .env("https_proxy", crate::common::offline_proxy())
            .env("NO_PROXY", "")
            .env("no_proxy", "")
            .env("HOME", self.dir.path())
            .env("USERPROFILE", self.dir.path())
            .env_remove("GITHUB_ACTIONS")
            .args(["failure-report", "preview", "--repo"])
            .arg(self.dir.path())
            .arg("--out")
            .arg(&out)
            .args(args);
        for name in STORE_VARIABLES {
            command.env_remove(name);
        }
        command.output().expect("run evidence-client")
    }
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// One refused argument: `(args, the flag the error names)`.
macro_rules! refused_arguments {
    ($($name:ident: $args:expr => $flag:literal;)*) => {$(
        #[test]
        fn $name() {
            let fixture = Fixture::new();

            let output = fixture.run(&$args);

            assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
            assert!(stderr(&output).contains($flag), "{}", stderr(&output));
            assert!(output.stdout.is_empty());
            assert!(!fixture.out().exists(), "nothing is written");
        }
    )*};
}

refused_arguments! {
    an_abbreviated_head_is_refused_with_its_flag: ["--head", "333333"] => "--head";
    an_unknown_environment_is_refused_with_its_flag: ["--head", HEAD, "--environment", "macos-latest"] => "--environment";
}

#[test]
fn a_paused_authority_stops_before_any_report_read_and_writes_nothing() {
    let fixture = Fixture::new();

    let output = fixture.run(&["--head", HEAD, "--environment", "wsl2", "--output", "json"]);

    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    let value: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    let message = value["error"]["message"].as_str().expect("a message");
    assert!(message.contains("failure-report preview refused") && message.contains("authority is paused"), "{message}");
    assert!(!fixture.out().exists(), "nothing is written");
}

/// A cached `r2` reading passes the authority check offline, so the next
/// refusal is the missing store credential. Unix only: the cache must be
/// private, which on Windows needs a protected DACL this test cannot set.
#[cfg(unix)]
#[test]
fn a_missing_store_credential_is_named_and_nothing_is_written() {
    use std::io::Write as _;
    use std::os::unix::fs::OpenOptionsExt as _;

    let fixture = Fixture::new();
    let directory = fixture.dir.path().join(".rusty-biscuit/evidence-client");
    std::fs::create_dir_all(&directory).expect("config directory");
    let cache = serde_json::json!({
        "kind": "authority_cache", "schema_version": 1, "repository_id": 1_131_837_348_u64,
        "commit": HEAD, "state": "r2", "reason": "fixture",
    });
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(directory.join("authority.json"))
        .and_then(|mut file| file.write_all(cache.to_string().as_bytes()))
        .expect("authority cache");

    let output = fixture.run(&["--head", HEAD]);

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("no evidence store is configured") && stderr(&output).contains("EVIDENCE_R2_"), "{}", stderr(&output));
    assert!(!fixture.out().exists(), "nothing is written");
}

// --- the reporter workflow commands -----------------------------------------------

use evidence_client::failure_reports::proposal::{ProposalArtifact, ProposalContext, ReportProposal, RunAttempt, Trigger, TriggerEvent, TriggerMode};
use evidence_client::failure_reports::{CoverageVerdict, EnvironmentReport, FailureReportEvaluation, ReadSet, ReportEnvironment, ThresholdState};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{Keys, RepositoryContext};

const REPOSITORY: &str = "yankeeinlondon/rusty-biscuit";

/// Every variable the workflow commands read; each run starts with none.
const WORKFLOW_VARIABLES: [&str; 12] = [
    "GITHUB_ACTIONS",
    "GITHUB_REPOSITORY",
    "GITHUB_EVENT_NAME",
    "GITHUB_EVENT_PATH",
    "GITHUB_RUN_ID",
    "GITHUB_RUN_ATTEMPT",
    "GITHUB_TOKEN",
    "GH_TOKEN",
    "GITHUB_API_URL",
    "OS_FAILURE_REPORTS_ENABLED",
    "OS_FAILURE_REPORTS_APP_TOKEN",
    "OS_FAILURE_REPORTS_BOT_LOGIN",
];

/// A private HOME holding an event file and, for publication, a proposal;
/// GitHub and the store are unreachable.
struct Workflow {
    dir: tempfile::TempDir,
}

impl Workflow {
    fn new(event: &Value) -> Self {
        let workflow = Self { dir: tempfile::tempdir().expect("tempdir") };
        std::fs::write(workflow.event(), event.to_string()).expect("event file");
        workflow
    }

    fn event(&self) -> PathBuf {
        self.dir.path().join("event.json")
    }

    fn out(&self) -> PathBuf {
        self.dir.path().join("out")
    }

    fn proposal(&self) -> PathBuf {
        self.dir.path().join("artifact").join("proposal.json")
    }

    /// Writes `proposal` and its digest as `evaluate` does; `digest`
    /// overrides the digest file.
    fn with_proposal(self, proposal: &ReportProposal, digest: Option<&str>) -> Self {
        std::fs::create_dir_all(self.proposal().parent().expect("a parent")).expect("artifact dir");
        std::fs::write(self.proposal(), proposal.to_bytes().expect("bytes")).expect("proposal");
        let digest = digest.map_or_else(|| proposal.content_digest().expect("digest"), str::to_owned);
        std::fs::write(self.proposal().with_file_name("proposal.sha256"), format!("{digest}\n")).expect("digest");
        self
    }

    /// The names under the workflow's directory, so a test can show nothing
    /// was written.
    fn written(&self) -> Vec<String> {
        let mut names = Vec::new();
        for entry in walk(self.dir.path()) {
            names.push(entry.strip_prefix(self.dir.path()).expect("inside").to_string_lossy().replace('\\', "/"));
        }
        names.sort();
        names
    }

    fn run(&self, event_name: &str, args: &[&str], variables: &[(&str, &str)]) -> Output {
        let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
        command
            .current_dir(self.dir.path())
            .env("HTTPS_PROXY", crate::common::offline_proxy())
            .env("https_proxy", crate::common::offline_proxy())
            .env("NO_PROXY", "")
            .env("no_proxy", "")
            .env("HOME", self.dir.path())
            .env("USERPROFILE", self.dir.path());
        for name in STORE_VARIABLES.iter().chain(&WORKFLOW_VARIABLES) {
            command.env_remove(name);
        }
        command
            .env("GITHUB_REPOSITORY", REPOSITORY)
            .env("GITHUB_EVENT_NAME", event_name)
            .env("GITHUB_EVENT_PATH", self.event())
            .env("GITHUB_RUN_ID", "900")
            .env("GITHUB_RUN_ATTEMPT", "1")
            .env("GITHUB_TOKEN", "workflow-token")
            .env("OS_FAILURE_REPORTS_BOT_LOGIN", "os-failure-reports[bot]")
            .args(["failure-report"])
            .args(args);
        for (name, value) in variables {
            command.env(name, value);
        }
        command.output().expect("run evidence-client")
    }

    fn evaluate(&self, event_name: &str) -> Output {
        let (event, repo, out) = (self.event(), self.dir.path().to_path_buf(), self.out());
        let args = ["evaluate", "--event-file", path(&event), "--repo", path(&repo), "--out", path(&out), "--output", "json"];
        self.run(event_name, &args, &[])
    }

    fn publication(&self, command: &str, variables: &[(&str, &str)]) -> Output {
        let proposal = self.proposal();
        self.run("workflow_dispatch", &[command, "--proposal", path(&proposal), "--output", "json"], variables)
    }
}

fn path(path: &std::path::Path) -> &str {
    path.to_str().expect("a UTF-8 temporary path")
}

fn walk(directory: &std::path::Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(directory).expect("read dir") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            found.extend(walk(&path));
        } else {
            found.push(path);
        }
    }
    found
}

fn dispatch(inputs: Value) -> Value {
    serde_json::json!({"ref": "refs/heads/main", "repository": {"full_name": REPOSITORY}, "inputs": inputs})
}

fn reconcile_inputs() -> Value {
    serde_json::json!({"mode": "reconcile", "environment": "all", "head": "", "closed_pr": ""})
}

fn completed_ingestion(head_repository: &str, path: &str) -> Value {
    serde_json::json!({
        "action": "completed",
        "workflow_run": {
            "id": 700, "run_attempt": 1, "path": path,
            "repository": {"id": 1_131_837_348_u64, "full_name": REPOSITORY},
            "head_repository": {"full_name": head_repository},
        },
    })
}

/// One refused event: `(event name, payload, what the error names)`.
macro_rules! refused_events {
    ($($name:ident: $event_name:literal, $event:expr => $named:literal;)*) => {$(
        #[test]
        fn $name() {
            let workflow = Workflow::new(&$event);

            let output = workflow.evaluate($event_name);

            assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
            assert!(stderr(&output).contains($named), "{}", stderr(&output));
            assert!(output.stdout.is_empty());
            assert_eq!(workflow.written(), ["event.json"], "nothing is written");
        }
    )*};
}

refused_events! {
    evaluate_refuses_an_ingestion_run_from_a_fork:
        "workflow_run", completed_ingestion("fork/rusty-biscuit", ".github/workflows/evidence-ingest.yml") => "/workflow_run/head_repository/full_name";
    evaluate_refuses_a_run_of_another_workflow:
        "workflow_run", completed_ingestion(REPOSITORY, ".github/workflows/ci.yml") => "/workflow_run/path";
    evaluate_refuses_a_dispatch_off_main:
        "workflow_dispatch", serde_json::json!({"ref": "refs/heads/feature", "repository": {"full_name": REPOSITORY}, "inputs": reconcile_inputs()}) => "refs/heads/main only";
    evaluate_refuses_a_resume_without_its_closed_pull_request:
        "workflow_dispatch", dispatch(serde_json::json!({"mode": "resume", "environment": "wsl2-ubuntu", "closed_pr": ""})) => "closed_pr";
    evaluate_refuses_a_resume_of_every_environment:
        "workflow_dispatch", dispatch(serde_json::json!({"mode": "resume", "environment": "all", "closed_pr": "12"})) => "one environment";
    evaluate_refuses_a_head_outside_a_preview:
        "workflow_dispatch", dispatch(serde_json::json!({"mode": "reconcile", "environment": "all", "head": HEAD})) => "preview only";
    evaluate_refuses_an_unknown_input:
        "workflow_dispatch", dispatch(serde_json::json!({"mode": "reconcile", "ref": "x"})) => "/inputs/ref";
}

#[test]
fn evaluate_accepts_a_valid_dispatch_and_then_stops_at_a_paused_authority() {
    let workflow = Workflow::new(&dispatch(reconcile_inputs()));

    let output = workflow.evaluate("workflow_dispatch");

    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    let value: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    let message = value["error"]["message"].as_str().expect("a message");
    assert!(message.contains("failure-report evaluate refused"), "{message}");
    assert_eq!(workflow.written(), ["event.json"], "nothing is written");
}

fn proposal(trigger: Trigger, environments: &[ReportEnvironment]) -> ReportProposal {
    let head = ObjectId(HEAD.into());
    let reports = environments
        .iter()
        .map(|environment| EnvironmentReport {
            environment: *environment,
            repository: REPOSITORY.into(),
            evaluated_head: head.clone(),
            plan_digests: Vec::new(),
            boundary: None,
            threshold: ThresholdState::Unavailable { location: ".config/nextest.toml".into(), reason: "fixture".into() },
            findings: Vec::new(),
            unverified: Vec::new(),
            required_cells: 0,
            proven_cells: 0,
            accepted_gaps: 0,
            verdict: CoverageVerdict::Green,
        })
        .collect();
    let evaluation = FailureReportEvaluation { head, reports, events: Vec::new(), read_set: ReadSet::default(), complete: true, rounds: 1 };
    let context = RepositoryContext::rusty_biscuit();
    let keys = Keys::new(&context);
    let proposal_context = ProposalContext {
        repository: REPOSITORY.into(),
        repository_id: context.repository_id,
        trigger,
        evaluator: RunAttempt { run_id: 900, attempt: 1 },
        artifact: ProposalArtifact { run_id: 900, name: "os-failure-report-1".into(), artifact_id: None, expires: None },
        date: "2026-11-23".into(),
        secrets: Vec::new(),
        keys: &keys,
    };
    ReportProposal::build(&evaluation, &proposal_context).expect("the proposal builds")
}

fn reconcile() -> ReportProposal {
    let trigger = Trigger { event: TriggerEvent::WorkflowDispatch, mode: TriggerMode::Reconcile, ingestion: None, closed_pr: None };
    proposal(trigger, &ReportEnvironment::ALL)
}

fn json_output(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("one JSON value ({error}): {}", stderr(output)))
}

const PUBLICATION_FILES: [&str; 3] = ["artifact/proposal.json", "artifact/proposal.sha256", "event.json"];

#[test]
fn check_publication_of_a_valid_enabled_proposal_reaches_the_live_authority() {
    let workflow = Workflow::new(&dispatch(reconcile_inputs())).with_proposal(&reconcile(), None);

    let output = workflow.publication("check-publication", &[("OS_FAILURE_REPORTS_ENABLED", "true")]);

    assert_eq!(output.status.code(), Some(7), "{}", stderr(&output));
    let message = json_output(&output)["error"]["message"].as_str().expect("a message").to_owned();
    assert!(message.contains("failure-report check-publication refused"), "{message}");
    assert_eq!(workflow.written(), PUBLICATION_FILES);
}

#[test]
fn check_publication_refuses_a_proposal_whose_digest_does_not_match() {
    let workflow = Workflow::new(&dispatch(reconcile_inputs())).with_proposal(&reconcile(), Some(&"0".repeat(64)));

    let output = workflow.publication("check-publication", &[("OS_FAILURE_REPORTS_ENABLED", "true")]);

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let value = json_output(&output);
    assert_eq!(value["may_publish"], false);
    assert!(value["reasons"][0].as_str().expect("a reason").contains("canonical digest"), "{value}");
    assert_eq!(workflow.written(), PUBLICATION_FILES);
}

#[test]
fn check_publication_exits_3_when_publication_is_not_enabled() {
    for enabled in [None, Some("false")] {
        let workflow = Workflow::new(&dispatch(reconcile_inputs())).with_proposal(&reconcile(), None);
        let variables: Vec<(&str, &str)> = enabled.map(|value| ("OS_FAILURE_REPORTS_ENABLED", value)).into_iter().collect();

        let output = workflow.publication("check-publication", &variables);

        assert_eq!(output.status.code(), Some(3), "{enabled:?}: {}", stderr(&output));
        assert_eq!(json_output(&output)["disabled"], true);
        assert_eq!(workflow.written(), PUBLICATION_FILES);
    }
}

#[test]
fn check_publication_refuses_a_disabled_resume_instead_of_dropping_it() {
    let inputs = serde_json::json!({"mode": "resume", "environment": "windows-latest", "head": "", "closed_pr": "12"});
    let trigger = Trigger { event: TriggerEvent::WorkflowDispatch, mode: TriggerMode::Resume, ingestion: None, closed_pr: Some(12) };
    let workflow = Workflow::new(&dispatch(inputs)).with_proposal(&proposal(trigger, &[ReportEnvironment::Windows]), None);

    let output = workflow.publication("check-publication", &[]);

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    let value = json_output(&output);
    assert_eq!(value["disabled"], false);
    assert!(value["reasons"][0].as_str().expect("a reason").contains("OS_FAILURE_REPORTS_ENABLED"), "{value}");
}

#[test]
fn check_publication_refuses_a_proposal_from_another_mode() {
    let workflow = Workflow::new(&dispatch(reconcile_inputs())).with_proposal(&reconcile(), None);
    std::fs::write(workflow.event(), dispatch(serde_json::json!({"mode": "preview"})).to_string()).expect("event");

    let output = workflow.publication("check-publication", &[("OS_FAILURE_REPORTS_ENABLED", "true")]);

    assert_eq!(output.status.code(), Some(1), "{}", stderr(&output));
    assert!(json_output(&output)["reasons"][0].as_str().expect("a reason").contains("never publishes"));
}

#[test]
fn publish_without_the_app_token_names_the_missing_variable_and_writes_nothing() {
    let workflow = Workflow::new(&dispatch(reconcile_inputs())).with_proposal(&reconcile(), None);

    let output = workflow.publication("publish", &[("OS_FAILURE_REPORTS_ENABLED", "true")]);

    assert_eq!(output.status.code(), Some(2), "{}", stderr(&output));
    assert!(stderr(&output).contains("OS_FAILURE_REPORTS_APP_TOKEN is not set"), "{}", stderr(&output));
    assert_eq!(workflow.written(), PUBLICATION_FILES);
}
