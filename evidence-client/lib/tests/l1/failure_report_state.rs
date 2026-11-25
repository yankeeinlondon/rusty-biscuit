//! The failure-report delivery state and proposal documents: byte-stable
//! round trips, the strict loader, load-bearing field shapes, and digests
//! that ignore the transient preview link. Also the shared fixtures of
//! `failure_report_delivery`.

use evidence_client::contracts::DocumentError;
use evidence_client::failure_reports::model::{
    CoverageVerdict, EnvironmentReport, EvidenceCitation, Finding, FindingKey, FindingKind, FindingStatus, LatestEvidence,
    ReportEnvironment, SlowMeasurement, Threshold, ThresholdState, UnverifiedWork,
};
use evidence_client::failure_reports::proposal::{
    ProposalArtifact, ProposalContext, ReportProposal, RunAttempt, Trigger, TriggerEvent, TriggerMode, semantic_comment_digest,
};
use evidence_client::failure_reports::render::ArtifactLink;
use evidence_client::failure_reports::state::{
    DeliveryState, Delivered, Episode, FindingRecord, Pending, Stage, episode_branch, parse_episode_branch, parse_finding_key,
};
use evidence_client::failure_reports::{BuildIdentity, ConsultedListing, FailureReportEvaluation, ReadSet, RetainedSource};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{CellKey, Keys};
use evidence_client::qualification::ConsultedVersion;
use evidence_client::storage::{ETag, ObjectKey};
use evidence_client::RepositoryContext;

pub(crate) const REPOSITORY: &str = "acme/widgets";
pub(crate) const DATE: &str = "2026-11-23";
const OLDER: &str = "89abcdef0123456789abcdef0123456789abcdef";

pub(crate) fn cell(environment: ReportEnvironment) -> CellKey {
    CellKey { package: "sniff".into(), environment: environment.environment().into(), gate: "L1".into() }
}

fn citation(run: u64) -> EvidenceCitation {
    EvidenceCitation {
        run_id: Some(run),
        attempt: Some(1),
        job_id: None,
        commit: Some(ObjectId(OLDER.into())),
        observation: Some(format!("obs-{run}")),
        key: Some("rb/runs/42/1/ci-post-merge-record.json".into()),
        digest: None,
    }
}

/// A test finding in `environment` with `status`.
pub(crate) fn finding(environment: ReportEnvironment, test: &str, status: FindingStatus) -> Finding {
    Finding {
        key: FindingKey::Test { cell: cell(environment), kind: FindingKind::TestFailure, binary: "sniff::l1".into(), test: test.into() },
        status,
        reason: "verified failing attempt".into(),
        impacted_cells: vec![cell(environment)],
        impacted_cells_omitted: 0,
        diagnostic: None,
        first_observed: vec![citation(42)],
        first_observed_gap: None,
        latest: Some(LatestEvidence { citation: citation(43), coverage: "whole tier".into(), decision: "failed".into() }),
        duration: None,
        resolved_by: if status == FindingStatus::Resolved { vec!["obs-44".into()] } else { Vec::new() },
        resolved_by_omitted: 0,
    }
}

/// One environment's report at `head`.
pub(crate) fn report(environment: ReportEnvironment, head: &ObjectId, findings: Vec<Finding>, verdict: CoverageVerdict) -> EnvironmentReport {
    EnvironmentReport {
        environment,
        repository: REPOSITORY.into(),
        evaluated_head: head.clone(),
        plan_digests: vec!["sha256:plan".into()],
        boundary: None,
        threshold: ThresholdState::Known(Threshold { seconds: 5.0, config_blob: ObjectId(OLDER.into()), commit: head.clone() }),
        findings,
        unverified: Vec::new(),
        required_cells: 4,
        proven_cells: 4,
        accepted_gaps: 0,
        verdict,
    }
}

/// A report with `failing` active test failures in `environment`.
pub(crate) fn failing(environment: ReportEnvironment, head: &ObjectId, failing: &[&str]) -> EnvironmentReport {
    let findings = failing.iter().map(|test| finding(environment, test, FindingStatus::Failing)).collect();
    report(environment, head, findings, if failing.is_empty() { CoverageVerdict::Green } else { CoverageVerdict::Active })
}

pub(crate) fn automatic() -> Trigger {
    Trigger {
        event: TriggerEvent::WorkflowRun,
        mode: TriggerMode::Automatic,
        ingestion: Some(RunAttempt { run_id: 700, attempt: 1 }),
        closed_pr: None,
    }
}

pub(crate) fn resume(closed_pr: u64) -> Trigger {
    Trigger { event: TriggerEvent::WorkflowDispatch, mode: TriggerMode::Resume, ingestion: None, closed_pr: Some(closed_pr) }
}

pub(crate) fn read_set() -> ReadSet {
    ReadSet {
        objects: vec![
            ConsultedVersion { key: ObjectKey("rb/main/sniff/windows-latest/L1/x.json".into()), etag: Some(ETag("\"e1\"".into())) },
            ConsultedVersion { key: ObjectKey("rb/main/sniff/wsl2-ubuntu/L1/y.json".into()), etag: None },
        ],
        listings: vec![ConsultedListing {
            prefix: ObjectKey("rb/runs/by-head/abc/".into()),
            objects: vec![(ObjectKey("rb/runs/by-head/abc/1/1/ref.json".into()), ETag("\"e2\"".into()))],
        }],
    }
}

/// The proposal of a complete evaluation of `reports` at `head`.
pub(crate) fn proposal(head: &ObjectId, reports: Vec<EnvironmentReport>, trigger: Trigger) -> ReportProposal {
    proposal_with(head, reports, trigger, 901, true)
}

/// The proposal of `reports` at `head`. An incomplete evaluation marks every
/// report the way reconciliation does: an `incomplete` verdict and the
/// interruption as unverified work.
pub(crate) fn proposal_with(head: &ObjectId, reports: Vec<EnvironmentReport>, trigger: Trigger, run_id: u64, complete: bool) -> ReportProposal {
    let reports = if complete { reports } else { reports.into_iter().map(interrupted).collect() };
    let evaluation = FailureReportEvaluation {
        head: head.clone(),
        reports,
        events: Vec::new(),
        read_set: read_set(),
        complete,
        rounds: 1,
    };
    proposal_of(&evaluation, trigger, run_id)
}

/// The run event an unfinished ingestion leaves, as unverified work.
pub(crate) const INTERRUPTION: &str = "ingestion did not finish its record set";

pub(crate) fn interrupted(mut report: EnvironmentReport) -> EnvironmentReport {
    report.verdict = CoverageVerdict::Incomplete;
    report.unverified.push(UnverifiedWork {
        subject: "run 42 attempt 2".into(),
        cells: Vec::new(),
        reason: INTERRUPTION.into(),
        source: Some(citation(42)),
    });
    report
}

pub(crate) fn proposal_of(evaluation: &FailureReportEvaluation, trigger: Trigger, run_id: u64) -> ReportProposal {
    let keys = Keys::new(&RepositoryContext::rusty_biscuit());
    let context = ProposalContext {
        repository: REPOSITORY.into(),
        repository_id: 77,
        trigger,
        evaluator: RunAttempt { run_id, attempt: 1 },
        artifact: ProposalArtifact { run_id, name: "os-failure-report-1".into(), artifact_id: None, expires: None },
        date: DATE.into(),
        secrets: Vec::new(),
        keys: &keys,
    };
    ReportProposal::build(evaluation, &context).expect("the proposal builds")
}

pub(crate) fn link(run_id: u64) -> ArtifactLink {
    ArtifactLink { run_id, artifact_id: run_id + 1, expires: "2026-12-23 10:00 UTC".into() }
}

fn head() -> ObjectId {
    ObjectId("0123456789abcdef0123456789abcdef01234567".into())
}

/// A state exercising every member: an episode with a suffix, a pending
/// delivery, history, a delivered comment, and a read set.
fn rich_state() -> DeliveryState {
    let environment = ReportEnvironment::Windows;
    let mut episode = Episode::reserved(environment, DATE, Some(2), head());
    episode.genesis = Some(ObjectId(OLDER.into()));
    episode.pull_request = Some(12);
    episode.body_digest = Some("a".repeat(64));
    let mut build = finding(environment, "x", FindingStatus::Failing);
    build.key = FindingKey::Build(BuildIdentity {
        producer: "ubuntu-latest".into(),
        package: "sniff|cli".into(),
        target: "x86_64\\linux".into(),
        profile: "dev".into(),
        stage: "compile".into(),
    });
    let history = vec![
        FindingRecord::from_finding(&finding(environment, "broken_test", FindingStatus::Failing), vec![RetainedSource::CellIndex(ObjectKey("rb/main/k.json".into()))], &head()),
        FindingRecord::from_finding(&finding(environment, "fixed_test", FindingStatus::Resolved), Vec::new(), &head()),
        FindingRecord::from_finding(&build, vec![run_record_source()], &head()),
    ];
    let mut state = DeliveryState::empty(environment);
    state.episode = Some(episode);
    state.pending = Some(Pending {
        stage: Stage::DraftVerified,
        evaluated_head: head(),
        spec_digest: "b".repeat(64),
        comment_digest: "c".repeat(64),
        history: history.clone(),
    });
    state.history = history;
    state.evaluated_head = Some(head());
    state.plan_digests = vec!["sha256:plan".into()];
    state.policy_digest = Some(ObjectId(OLDER.into()));
    state.consulted = read_set();
    state.delivered = Some(Delivered { evaluated_head: head(), comment_digest: "d".repeat(64), artifact: Some(link(5)) });
    state
}

#[test]
fn delivery_state_round_trips_byte_for_byte() {
    let state = rich_state();

    let bytes = state.to_bytes().expect("the state serializes");
    let read = DeliveryState::parse(&bytes).expect("the state loads");
    let again = read.to_bytes().expect("the state serializes again");

    assert_eq!(read, state);
    assert_eq!(again, bytes);
    assert!(bytes.ends_with(b"}\n"));
    let retained = read.retained();
    assert_eq!(retained.len(), 3);
    assert_eq!(retained[0].finding.key, state.history[0].key);
    assert_eq!(retained[0].sources, vec![RetainedSource::CellIndex(ObjectKey("rb/main/k.json".into()))]);
    assert_eq!(retained[2].sources, vec![run_record_source()], "a build keeps its run record across state");
    assert_eq!(retained[1].finding.status, FindingStatus::Resolved);
    assert_eq!(retained[1].finding.resolved_by, vec!["obs-44".to_owned()]);
}

/// A build finding's run record: run 42 attempt 1, admitted at [`head`].
fn run_record_source() -> RetainedSource {
    RetainedSource::RunRecord { key: ObjectKey("rb/runs/42/1/post-merge-record.json".into()), head: head() }
}

#[test]
fn a_build_citation_becomes_a_typed_run_record_source_through_proposal_and_state() {
    let keys = Keys::new(&RepositoryContext::rusty_biscuit());
    let record = keys.run_member(900, 1, "post-merge-record.json").expect("a record key");
    let mut build = finding(ReportEnvironment::Wsl2, "x", FindingStatus::Failing);
    build.key = FindingKey::Build(BuildIdentity {
        producer: "ubuntu-latest".into(),
        package: "sniff".into(),
        target: "x86_64-unknown-linux-gnu".into(),
        profile: "test".into(),
        stage: "compile".into(),
    });
    let cited = EvidenceCitation { run_id: Some(900), attempt: Some(1), job_id: None, commit: Some(head()), observation: None, key: Some(record.0.clone()), digest: None };
    build.latest = Some(LatestEvidence { citation: cited.clone(), coverage: "build".into(), decision: "compile-failed".into() });
    // A record key whose citation names another run, and one without its
    // admitted commit, cannot be reread, so neither becomes a source.
    build.first_observed = vec![
        cited.clone(),
        EvidenceCitation { run_id: Some(901), ..cited.clone() },
        EvidenceCitation { commit: None, ..cited.clone() },
    ];

    let proposed = proposal(&head(), vec![report(ReportEnvironment::Wsl2, &head(), vec![build], CoverageVerdict::Active)], automatic());
    let proposed = ReportProposal::parse(&proposed.to_bytes().expect("bytes")).expect("the proposal loads");
    let history = proposed.report(ReportEnvironment::Wsl2).expect("wsl2").history.clone();
    let mut state = rich_state();
    state.history = history.clone();
    state.pending.as_mut().expect("pending").history = history.clone();
    let read = DeliveryState::parse(&state.to_bytes().expect("bytes")).expect("the state loads");

    let expected = vec![RetainedSource::RunRecord { key: record, head: head() }];
    assert_eq!(history[0].sources, expected, "the proposal keeps the run record");
    assert_eq!(read.pending.as_ref().expect("pending").history[0].sources, expected, "so does the pending delivery");
    assert_eq!(read.retained()[0].sources, expected, "and the completed history the next evaluation carries");
}

#[test]
fn a_retained_source_of_an_unknown_form_is_refused_where_it_is() {
    let located = |edit: &dyn Fn(&mut serde_json::Value)| -> Vec<(String, String)> {
        let mut value = state_json();
        edit(&mut value);
        load(&value).err().map(|error| error.problems().iter().map(|problem| (problem.code.clone(), problem.pointer.clone())).collect()).unwrap_or_default()
    };
    let at = |code: &str, pointer: &str| (code.to_owned(), pointer.to_owned());

    assert!(located(&|_| {}).is_empty(), "the control, with a cell index and a run record, loads");
    assert_eq!(located(&|state| state["history"][0]["sources"][0] = "rb/main/k.json".into()), [at("invalid-field", "/history/0/sources/0")], "an untyped key");
    assert_eq!(located(&|state| state["history"][2]["sources"][0]["kind"] = "plan".into()), [at("invalid-field", "/history/2/sources/0/kind")]);
    assert_eq!(
        located(&|state| state["history"][2]["sources"][0]["key"] = "rb/runs/42/1/manifest.json".into()),
        [at("invalid-field", "/history/2/sources/0/key")],
        "a run record names the record member"
    );
    assert_eq!(
        located(&|state| state["pending"]["history"][2]["sources"][0]["key"] = "rb/runs/0/1/post-merge-record.json".into()),
        [at("invalid-field", "/pending/history/2/sources/0/key")],
        "run IDs are positive"
    );
    assert_eq!(
        located(&|state| drop(state["history"][2]["sources"][0].as_object_mut().expect("source").remove("head"))),
        [at("missing-field", "/history/2/sources/0/head")]
    );
    assert_eq!(located(&|state| state["history"][0]["sources"][0]["head"] = OLDER.into()), [at("unknown-field", "/history/0/sources/0/head")]);
}

#[test]
fn truncated_impacted_cells_and_resolving_ids_are_counted_not_silently_dropped() {
    let environment = ReportEnvironment::Wsl2;
    let mut build = finding(environment, "x", FindingStatus::Resolved);
    build.impacted_cells = (0..300).map(|n| CellKey { package: format!("p{n}"), environment: environment.environment().into(), gate: "L1".into() }).collect();
    build.resolved_by = (0..40).map(|n| format!("obs-{n}")).collect();

    let record = FindingRecord::from_finding(&build, Vec::new(), &head());
    let mut state = rich_state();
    state.history = vec![record.clone()];
    state.pending = None;
    state.episode = None;
    let read = DeliveryState::parse(&state.to_bytes().expect("bytes")).expect("the state loads");
    let retained = read.retained().remove(0).finding;
    let again = FindingRecord::from_finding(&retained, Vec::new(), &head());

    assert_eq!((record.impacted_cells.len(), record.impacted_cells_omitted), (256, 44));
    assert_eq!((record.resolved_by.len(), record.resolved_by_omitted), (32, 8));
    assert_eq!((retained.impacted_cells_omitted, retained.resolved_by_omitted), (44, 8), "the counts reach the next evaluation");
    assert_eq!((again.impacted_cells_omitted, again.resolved_by_omitted), (44, 8), "storing it again neither loses nor doubles them");
    assert_eq!(
        located_codes(|state| state["history"][0]["resolved_by_omitted"] = (-1).into(), &state),
        ["invalid-field"]
    );
}

fn located_codes(edit: impl FnOnce(&mut serde_json::Value), state: &DeliveryState) -> Vec<String> {
    let mut value: serde_json::Value = serde_json::from_slice(&state.to_bytes().expect("bytes")).expect("JSON");
    edit(&mut value);
    load(&value).err().map(|error| codes(&error)).unwrap_or_default()
}

fn codes(error: &DocumentError) -> Vec<String> {
    error.problems().iter().map(|problem| problem.code.clone()).collect()
}

fn state_json() -> serde_json::Value {
    serde_json::from_slice(&rich_state().to_bytes().expect("bytes")).expect("JSON")
}

fn load(value: &serde_json::Value) -> Result<DeliveryState, DocumentError> {
    DeliveryState::parse(serde_json::to_string(value).expect("text").as_bytes())
}

#[test]
fn delivery_state_loader_refuses_malformed_documents() {
    let text = String::from_utf8(rich_state().to_bytes().expect("bytes")).expect("UTF-8");

    let duplicate = text.replacen("{\"boundary\":null,", "{\"boundary\":null,\"boundary\":null,", 1);
    let trailing = format!("{text}{{}}");
    let mut future = state_json();
    future["schema_version"] = 2.into();
    let mut unknown = state_json();
    unknown["note"] = "hello".into();

    let duplicate = DeliveryState::parse(duplicate.as_bytes()).expect_err("a duplicate key is refused");
    let trailing = DeliveryState::parse(trailing.as_bytes()).expect_err("trailing content is refused");
    let future = load(&future).expect_err("an unknown version is refused");
    let unknown = load(&unknown).expect_err("an unknown field is refused");

    assert_eq!(codes(&duplicate), ["duplicate-key"]);
    assert_eq!(codes(&trailing), ["trailing-content"]);
    assert!(matches!(future, DocumentError::Incompatible { supported: 1, .. }), "{future:?}");
    assert_eq!(codes(&unknown), ["unknown-field"]);
}

/// Edits one member of the document, then returns the loader's problem
/// codes (empty when it loads).
fn shape(edit: impl FnOnce(&mut serde_json::Value)) -> Vec<String> {
    let mut value = state_json();
    edit(&mut value);
    load(&value).err().map(|error| codes(&error)).unwrap_or_default()
}

#[test]
fn delivery_state_load_bearing_fields_distinguish_absent_null_and_wrong_types() {
    let stage = |value: Option<serde_json::Value>| {
        shape(|state| match value {
            Some(value) => state["pending"]["stage"] = value,
            None => drop(state["pending"].as_object_mut().expect("pending").remove("stage")),
        })
    };
    assert_eq!(stage(None), ["missing-field"]);
    assert_eq!(stage(Some(serde_json::Value::Null)), ["null-field"]);
    assert_eq!(stage(Some(3.into())), ["invalid-field"]);
    assert_eq!(stage(Some("".into())), ["invalid-field"]);
    assert_eq!(stage(Some("complete".into())), ["invalid-field"], "completion is never a stored pending stage");
    assert!(stage(Some("draft-verified".into())).is_empty());

    for member in ["suffix", "pull_request"] {
        let episode = |value: Option<serde_json::Value>| {
            shape(|state| match value {
                Some(value) => state["episode"][member] = value,
                None => drop(state["episode"].as_object_mut().expect("episode").remove(member)),
            })
        };
        assert_eq!(episode(None), ["missing-field"], "{member} absent");
        assert_eq!(episode(Some("".into())), ["invalid-field"], "{member} empty");
        assert_eq!(episode(Some("2".into())), ["invalid-field"], "{member} as a string");
        assert_eq!(episode(Some((-1).into())), ["invalid-field"], "{member} negative");
    }
    assert_eq!(
        shape(|state| state["episode"]["pull_request"] = serde_json::Value::Null),
        ["integrity"],
        "a draft-verified delivery needs its pull request"
    );
    assert_eq!(shape(|state| state["episode"]["suffix"] = 1.into()), ["invalid-field"], "suffixes start at 2");
    assert_eq!(shape(|state| state["episode"]["suffix"] = serde_json::Value::Null), ["integrity"], "the branch spells the suffix");
}

/// A measurement of `seconds` with `outcome`, judged at a 5 s threshold.
fn measured(seconds: f64, outcome: &str, reclassified: Option<&str>) -> SlowMeasurement {
    SlowMeasurement {
        seconds,
        threshold: Threshold { seconds: 5.0, config_blob: ObjectId(OLDER.into()), commit: head() },
        outcome: outcome.into(),
        reclassified: reclassified.map(Into::into),
    }
}

/// Findings in history order: a slow passing test, a failed-and-slow test's
/// failure, and an ordinary failure with no timing.
fn measured_findings() -> Vec<Finding> {
    let environment = ReportEnvironment::Windows;
    let mut slow = finding(environment, "slow_test", FindingStatus::Slow);
    slow.key = FindingKey::Test { cell: cell(environment), kind: FindingKind::SlowTest, binary: "sniff::l1".into(), test: "slow_test".into() };
    slow.duration = Some(measured(7.25, "passed", Some("the threshold changed from 10 s to 5 s")));
    let mut failed_and_slow = finding(environment, "broken_test", FindingStatus::Failing);
    failed_and_slow.duration = Some(measured(6.5, "failed", None));
    vec![slow, failed_and_slow, finding(environment, "plain_test", FindingStatus::Failing)]
}

/// [`rich_state`] whose completed and pending history are [`measured_findings`].
fn measured_state() -> DeliveryState {
    let history: Vec<FindingRecord> = measured_findings().iter().map(|finding| FindingRecord::from_finding(finding, Vec::new(), &head())).collect();
    let mut state = rich_state();
    state.pending.as_mut().expect("pending").history = history.clone();
    state.history = history;
    state
}

#[test]
fn slow_measurements_survive_the_state_and_proposal_round_trips() {
    let findings = measured_findings();
    let state = measured_state();
    let durations = |findings: &[Finding]| findings.iter().map(|finding| finding.duration.clone()).collect::<Vec<_>>();

    let bytes = state.to_bytes().expect("the state serializes");
    let read = DeliveryState::parse(&bytes).expect("the state loads");
    let proposed = proposal(&head(), vec![report(ReportEnvironment::Windows, &head(), findings.clone(), CoverageVerdict::Active)], automatic());
    let proposed = ReportProposal::parse(&proposed.to_bytes().expect("bytes")).expect("the proposal loads");

    assert_eq!(read, state);
    assert_eq!(read.to_bytes().expect("bytes"), bytes, "the stored seconds are byte-stable");
    let restored: Vec<Finding> = read.retained().into_iter().map(|retained| retained.finding).collect();
    assert_eq!(durations(&restored), durations(&findings), "slow, failed-and-slow, and untimed findings keep exactly their timing");
    assert!(restored[2].duration.is_none(), "an untimed failure gains no timing");
    let pending: Vec<_> = read.pending.as_ref().expect("pending").history.iter().map(|record| record.duration.clone()).collect();
    assert_eq!(pending, durations(&findings), "the pending delivery's history keeps them too");
    let history = &proposed.report(ReportEnvironment::Windows).expect("windows").history;
    assert_eq!(history.iter().map(|record| record.duration.clone()).collect::<Vec<_>>(), durations(&findings));
}

#[test]
fn a_stored_measurement_distinguishes_absent_null_wrong_types_and_invalid_seconds() {
    let located = |edit: &dyn Fn(&mut serde_json::Value)| -> Vec<(String, String)> {
        let mut value = serde_json::from_slice(&measured_state().to_bytes().expect("bytes")).expect("JSON");
        edit(&mut value);
        load(&value).err().map(|error| error.problems().iter().map(|problem| (problem.code.clone(), problem.pointer.clone())).collect()).unwrap_or_default()
    };
    let at = |pointer: &str| ("invalid-field".to_owned(), pointer.to_owned());

    assert!(located(&|_| {}).is_empty(), "the control loads");
    assert!(located(&|state| state["history"][0]["duration"] = serde_json::Value::Null).is_empty(), "null is no measurement");
    let mut nulled = serde_json::from_slice::<serde_json::Value>(&measured_state().to_bytes().expect("bytes")).expect("JSON");
    nulled["history"][0]["duration"] = serde_json::Value::Null;
    assert!(load(&nulled).expect("loads").history[0].duration.is_none());
    assert_eq!(
        located(&|state| drop(state["history"][0].as_object_mut().expect("record").remove("duration"))),
        [("missing-field".to_owned(), "/history/0/duration".to_owned())]
    );
    assert_eq!(located(&|state| state["history"][0]["duration"]["seconds"] = "7".into()), [at("/history/0/duration/seconds")]);
    assert_eq!(located(&|state| state["history"][0]["duration"] = 7.into()), [at("/history/0/duration")]);
    assert_eq!(located(&|state| state["history"][1]["duration"]["seconds"] = (-1.5).into()), [at("/history/1/duration/seconds")]);
    assert_eq!(
        located(&|state| state["pending"]["history"][0]["duration"]["threshold"]["seconds"] = (-5).into()),
        [at("/pending/history/0/duration/threshold/seconds")]
    );
    assert_eq!(located(&|state| state["history"][0]["duration"]["outcome"] = "skipped".into()), [at("/history/0/duration/outcome")]);
    assert_eq!(located(&|state| state["history"][0]["duration"]["threshold"]["config_blob"] = "5s".into()), [at("/history/0/duration/threshold/config_blob")]);
    assert_eq!(
        located(&|state| state["history"][0]["duration"]["threshold"]["revision"] = 1.into()),
        [("unknown-field".to_owned(), "/history/0/duration/threshold/revision".to_owned())]
    );

    // JSON has no infinity token, but an overflowing exponent reads as one;
    // the strict loader refuses it before the field reader runs.
    let text = String::from_utf8(measured_state().to_bytes().expect("bytes")).expect("UTF-8");
    let overflow = text.replacen("\"seconds\":7.25", "\"seconds\":1e999", 1);
    assert_ne!(overflow, text, "the fixture spells the measured seconds");
    let error = DeliveryState::parse(overflow.as_bytes()).expect_err("non-finite seconds are refused");
    let problems: Vec<_> = error.problems().iter().map(|problem| (problem.code.as_str(), problem.pointer.as_str())).collect();
    assert_eq!(problems, [("nonfinite-number", "/history/0/duration/seconds")]);
}

#[test]
fn a_measurement_the_reader_would_refuse_is_never_written() {
    let mut state = measured_state();
    state.history[1].duration.as_mut().expect("duration").seconds = f64::NAN;

    let error = state.to_bytes().expect_err("a non-finite measurement is not written");

    assert_eq!(error.problems().iter().map(|problem| problem.pointer.as_str()).collect::<Vec<_>>(), ["/history/1/duration"]);
}

#[test]
fn finding_keys_and_episode_names_parse_back_exactly() {
    let key = FindingKey::Build(BuildIdentity {
        producer: "a|b".into(),
        package: "c\\d".into(),
        target: "t".into(),
        profile: "p".into(),
        stage: "s".into(),
    });

    assert_eq!(parse_finding_key(&key.stable()), Some(key));
    assert_eq!(parse_finding_key("cell-failure|a|b"), None);
    assert_eq!(parse_finding_key("test-failure|a|b|c|d|e\\x"), None);
    let branch = episode_branch(ReportEnvironment::Wsl2, DATE, Some(3));
    assert_eq!(branch, "ci/os-failures/wsl2/2026-11-23-3");
    assert_eq!(parse_episode_branch(ReportEnvironment::Wsl2, &branch), Some((DATE.into(), Some(3))));
    assert_eq!(parse_episode_branch(ReportEnvironment::Wsl2, "ci/os-failures/wsl2/2026-11-23-1"), None);
    assert_eq!(parse_episode_branch(ReportEnvironment::Windows, &branch), None);
}

#[test]
fn proposal_round_trips_and_its_digest_is_stable() {
    let head = head();
    let reports = || vec![failing(ReportEnvironment::Windows, &head, &["broken_test"]), failing(ReportEnvironment::Wsl2, &head, &[])];

    let first = proposal(&head, reports(), automatic());
    let second = proposal(&head, reports(), automatic());
    let bytes = first.to_bytes().expect("bytes");
    let read = ReportProposal::parse(&bytes).expect("the proposal loads");
    let changed = proposal(&head, vec![failing(ReportEnvironment::Windows, &head, &["other_test"])], automatic());

    assert_eq!(read, first);
    assert_eq!(read.to_bytes().expect("bytes"), bytes);
    assert_eq!(first.content_digest().expect("digest"), second.content_digest().expect("digest"));
    assert_ne!(first.content_digest().expect("digest"), changed.content_digest().expect("digest"));
    assert_eq!(first.report(ReportEnvironment::Windows).expect("windows").active, 1);
    assert_eq!(first.report(ReportEnvironment::Wsl2).expect("wsl2").active, 0);
}

#[test]
fn an_incomplete_evaluation_proposes_each_environment_with_its_own_completeness() {
    // Windows was read completely and has a verified failure; WSL2 was
    // interrupted but still verified one. The evaluation as a whole is
    // incomplete, which decides nothing for either report.
    let head = head();
    let evaluation = FailureReportEvaluation {
        head: head.clone(),
        reports: vec![
            failing(ReportEnvironment::Windows, &head, &["windows_test"]),
            interrupted(failing(ReportEnvironment::Wsl2, &head, &["wsl2_test"])),
        ],
        events: Vec::new(),
        read_set: read_set(),
        complete: false,
        rounds: 1,
    };

    let proposal = proposal_of(&evaluation, automatic(), 901);
    let read = ReportProposal::parse(&proposal.to_bytes().expect("bytes")).expect("the publish job reads it");

    assert_eq!(read, proposal);
    let windows = read.report(ReportEnvironment::Windows).expect("windows");
    let wsl2 = read.report(ReportEnvironment::Wsl2).expect("wsl2");
    assert_eq!((windows.verdict, windows.active), (CoverageVerdict::Active, 1));
    assert!(!windows.comment.contains("not read completely"), "{}", windows.comment);
    assert_eq!((wsl2.verdict, wsl2.active), (CoverageVerdict::Incomplete, 1));
    assert_eq!(wsl2.history.len(), 1, "the verified finding is kept");
    for text in [&wsl2.comment, &wsl2.spec] {
        assert!(text.contains("Coverage was not read completely") && text.contains(INTERRUPTION), "{text}");
        assert!(text.contains("wsl2_test") && !text.contains("is green") && !text.contains("no active findings"), "{text}");
    }
}

#[test]
fn findings_carried_forward_without_a_plan_are_not_established() {
    // An evaluation that read no plan keeps retained findings unchanged and
    // records no plan digest: they are shown, but are not new decisions.
    let head = head();
    let mut carried = interrupted(failing(ReportEnvironment::Windows, &head, &["broken_test"]));
    carried.plan_digests.clear();

    let proposal = proposal(&head, vec![carried], automatic());
    let report = proposal.report(ReportEnvironment::Windows).expect("windows");

    assert_eq!((report.verdict, report.active), (CoverageVerdict::Incomplete, 0));
    assert!(report.comment.contains("broken_test"), "prior findings stay visible: {}", report.comment);
    assert_eq!(report.history[0].status, FindingStatus::Failing, "prior findings stay intact");
}

#[test]
fn comment_digests_ignore_the_transient_artifact_link() {
    let head = head();
    let windows = || vec![failing(ReportEnvironment::Windows, &head, &["broken_test"])];
    let one = proposal_with(&head, windows(), automatic(), 901, true);
    let other = proposal_with(&head, windows(), automatic(), 902, true);
    let report = one.report(ReportEnvironment::Windows).expect("windows");

    let posted_one = report.comment_with(REPOSITORY, Some(&link(901)));
    let posted_other = report.comment_with(REPOSITORY, Some(&link(902)));

    assert_ne!(one.content_digest().expect("digest"), other.content_digest().expect("digest"));
    assert_eq!(report.comment_digest(), other.report(ReportEnvironment::Windows).expect("windows").comment_digest());
    assert_ne!(posted_one, posted_other);
    assert!(posted_one.contains("/actions/runs/901/artifacts/902"), "{posted_one}");
    assert_eq!(semantic_comment_digest(&posted_one), report.comment_digest());
    assert_eq!(semantic_comment_digest(&posted_other), report.comment_digest());
}

#[test]
fn the_episode_spec_names_the_reserved_date_and_suffix() {
    let head = head();
    let proposal = proposal(&head, vec![failing(ReportEnvironment::Wsl2, &head, &["broken_test"])], automatic());
    let report = proposal.report(ReportEnvironment::Wsl2).expect("wsl2");

    let spec = report.episode_spec("2026-11-24", Some(2)).expect("generated frontmatter");

    assert!(spec.starts_with("---\nkind: fix\nname: wsl2-failures-2\ndate: 2026-11-24\nstatus: draft-spec\n"), "{spec}");
    assert_eq!(spec.matches("\ndate: ").count(), 1);
    assert_eq!(spec.split_once("\n---\n").map(|(_, body)| body), report.spec.split_once("\n---\n").map(|(_, body)| body));
}

#[test]
fn a_resume_proposal_names_exactly_one_environment() {
    let head = head();
    let evaluation = FailureReportEvaluation {
        head: head.clone(),
        reports: vec![failing(ReportEnvironment::Windows, &head, &["a"]), failing(ReportEnvironment::Wsl2, &head, &["b"])],
        events: Vec::new(),
        read_set: ReadSet::default(),
        complete: true,
        rounds: 1,
    };
    let keys = Keys::new(&RepositoryContext::rusty_biscuit());
    let context = ProposalContext {
        repository: REPOSITORY.into(),
        repository_id: 77,
        trigger: resume(12),
        evaluator: RunAttempt { run_id: 1, attempt: 1 },
        artifact: ProposalArtifact { run_id: 1, name: "a".into(), artifact_id: None, expires: None },
        date: DATE.into(),
        secrets: Vec::new(),
        keys: &keys,
    };

    let refused = ReportProposal::build(&evaluation, &context).expect_err("a two-environment resume is refused");

    assert!(refused.problems().iter().any(|problem| problem.pointer == "/reports"), "{refused}");
}
