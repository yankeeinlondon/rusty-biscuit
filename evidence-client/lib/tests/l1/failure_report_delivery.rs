//! Failure-report delivery against the in-memory forge: the first
//! publication, idempotent repeats, comment-only refreshes, lost responses
//! at every outward mutation, concurrent writers, refused and unsigned
//! writes, developer handoff, closure, resume, merge, and state recovery.

use async_trait::async_trait;
use evidence_client::failure_reports::fake_forge::{FakeReportForge, Fault, Op};
use evidence_client::failure_reports::model::{CoverageVerdict, FindingStatus, ReportEnvironment};
use evidence_client::failure_reports::proposal::ReportProposal;
use evidence_client::failure_reports::render::comment_marker;
use evidence_client::failure_reports::state::{DeliveryState, EpisodeEnd, ResumeState, STATE_BRANCH, Stage, state_path};
use evidence_client::failure_reports::{
    DeliveryOutcome, DeliveryRequest, DeliveryResult, Identities, PullState, ReportForge, Revalidate, Step, deliver, load_state,
};

use crate::failure_report_state::{DATE, INTERRUPTION, automatic, failing, finding, link, proposal, proposal_with, report, resume};

const APP: &str = "os-failure-reports[bot]";
const WINDOWS: ReportEnvironment = ReportEnvironment::Windows;

struct Allow;

#[async_trait]
impl Revalidate for Allow {
    async fn before(&self, _: ReportEnvironment, _: Step) -> Result<(), String> {
        Ok(())
    }
}

/// Refuses publication before `0`.
struct Deny(Step);

#[async_trait]
impl Revalidate for Deny {
    async fn before(&self, _: ReportEnvironment, step: Step) -> Result<(), String> {
        if step == self.0 { Err("main moved".into()) } else { Ok(()) }
    }
}

fn run_with(forge: &FakeReportForge, revalidate: &dyn Revalidate, proposal: &ReportProposal, run_id: u64) -> DeliveryOutcome {
    let identities = Identities::new(APP);
    let request = DeliveryRequest {
        proposal,
        environment: proposal.reports[0].environment,
        identities: &identities,
        date: DATE.into(),
        artifact: Some(link(run_id)),
    };
    let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");
    runtime.block_on(deliver(forge, revalidate, &request))
}

fn run(forge: &FakeReportForge, proposal: &ReportProposal) -> DeliveryOutcome {
    run_with(forge, &Allow, proposal, 901)
}

/// A proposal of `tests` failing on Windows at the forge's current main.
fn windows(forge: &FakeReportForge, tests: &[&str]) -> ReportProposal {
    let head = forge.main();
    proposal(&head, vec![failing(WINDOWS, &head, tests)], automatic())
}

fn state(forge: &FakeReportForge) -> DeliveryState {
    DeliveryState::parse(&forge.file(STATE_BRANCH, &state_path(WINDOWS)).expect("the state document exists")).expect("valid state")
}

/// Every state branch commit but its base is an App-signed update of one
/// state document; returns their messages, oldest first.
fn state_messages(forge: &FakeReportForge) -> Vec<String> {
    let is_state_path = |path: &String| path.ends_with(".json") && !path.contains('/');
    let mut messages: Vec<String> = Vec::new();
    for commit in forge.history(STATE_BRANCH).iter().take_while(|commit| commit.changed_paths.iter().any(is_state_path)) {
        assert!(commit.verified, "{commit:?}");
        assert_eq!(commit.author_login.as_deref(), Some(APP));
        assert_eq!(commit.changed_paths.len(), 1, "{commit:?}");
        messages.push(commit.message.clone());
    }
    messages.reverse();
    messages
}

fn assert_delivered(outcome: &DeliveryOutcome) {
    assert_eq!(outcome.result, DeliveryResult::Delivered, "{outcome:#?}");
    assert_eq!(outcome.stage, Some(Stage::Complete), "{outcome:#?}");
}

/// The one report pull request and its one marked comment.
fn one_report(forge: &FakeReportForge) -> (u64, String) {
    let pulls = forge.pulls();
    assert_eq!(pulls.len(), 1, "{pulls:#?}");
    let comments = forge.comments_on(pulls[0].number);
    assert_eq!(comments.len(), 1, "{comments:#?}");
    (pulls[0].number, comments[0].body.clone())
}

fn published(forge: &FakeReportForge) -> ReportProposal {
    let proposal = windows(forge, &["broken_test"]);
    assert_delivered(&run(forge, &proposal));
    proposal
}

#[test]
fn first_publication_reserves_then_writes_spec_draft_and_comment() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    let report = proposal.report(WINDOWS).expect("windows");

    let outcome = run(&forge, &proposal);

    assert_delivered(&outcome);
    let writes = outcome.writes;
    assert_eq!((writes.refs_created, writes.state_commits, writes.spec_commits), (2, 5, 1));
    assert_eq!((writes.drafts_created, writes.comments_created, writes.comments_updated), (1, 1, 0));
    assert_eq!(forge.mutations().total(), writes.total());
    let messages = state_messages(&forge);
    let expected = ["reserve", "verified spec", "draft pull request", "record comment", "complete"];
    assert_eq!(messages.len(), expected.len(), "{messages:#?}");
    for (message, step) in messages.iter().zip(expected) {
        assert!(message.contains(step), "{message} should {step}");
    }
    let state = state(&forge);
    let episode = state.episode.clone().expect("an episode");
    assert_eq!(episode.branch, "ci/os-failures/windows/2026-11-23");
    assert_eq!(episode.spec_path, "fixes/2026-11-23-windows-failures/spec.md");
    assert_eq!(episode.base, proposal.evaluated_head);
    assert!(state.pending.is_none());
    assert_eq!(state.history, report.history);
    assert_eq!(state.delivered.as_ref().map(|delivered| delivered.comment_digest.clone()), Some(report.comment_digest()));
    assert_eq!(state.delivered.and_then(|delivered| delivered.artifact), Some(link(901)));
    let genesis = forge.commit_facts(&episode.genesis.expect("genesis")).expect("the genesis commit");
    assert!(genesis.verified && genesis.author_login.as_deref() == Some(APP));
    assert_eq!(genesis.changed_paths, std::slice::from_ref(&episode.spec_path));
    assert_eq!(forge.head(&episode.branch), Some(genesis.oid));
    assert_eq!(
        forge.file(&episode.branch, &episode.spec_path).map(String::from_utf8),
        Some(Ok(report.episode_spec(DATE, None).expect("spec")))
    );
    let (number, body) = one_report(&forge);
    let pull = forge.pull(number).expect("the draft");
    assert!(pull.draft && pull.author_login == APP && pull.base_ref == "main");
    assert!(body.starts_with(&comment_marker(WINDOWS)));
    assert!(body.contains("/actions/runs/901/artifacts/902"), "{body}");
    assert_eq!(forge.comments_on(number)[0].author_login, "github-actions[bot]");
}

#[test]
fn a_repeated_completed_delivery_writes_nothing_and_keeps_the_posted_link() {
    let forge = FakeReportForge::new(APP);
    let proposal = published(&forge);
    let before = forge.mutations();
    let (_, body) = one_report(&forge);

    let again = run(&forge, &proposal);
    let later_run = run_with(&forge, &Allow, &proposal, 950);

    for outcome in [again, later_run] {
        assert_eq!(outcome.result, DeliveryResult::Unchanged, "{outcome:#?}");
        assert_eq!(outcome.writes.total(), 0);
    }
    assert_eq!(forge.mutations(), before);
    assert_eq!(one_report(&forge).1, body, "the posted artifact link is kept");
}

#[test]
fn changed_findings_update_only_the_comment() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let branch = state(&forge).episode.expect("episode").branch;
    let head = forge.head(&branch);
    let changed = windows(&forge, &["broken_test", "new_test"]);

    let outcome = run(&forge, &changed);

    assert_delivered(&outcome);
    let writes = outcome.writes;
    assert_eq!((writes.comments_updated, writes.state_commits), (1, 3));
    assert_eq!(writes.refs_created + writes.spec_commits + writes.drafts_created + writes.comments_created, 0);
    assert_eq!(forge.head(&branch), head, "the report branch is never refreshed");
    assert!(one_report(&forge).1.contains("new_test"));
    assert_eq!(state(&forge).history, changed.report(WINDOWS).expect("windows").history);
}

#[test]
fn an_open_episode_publishes_status_with_zero_active_findings() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let head = forge.main();
    let resolved = report(WINDOWS, &head, vec![finding(WINDOWS, "broken_test", FindingStatus::Resolved)], CoverageVerdict::Green);
    let incomplete = report(WINDOWS, &head, Vec::new(), CoverageVerdict::Incomplete);

    let resolution = run(&forge, &proposal(&head, vec![resolved], automatic()));
    let coverage = run(&forge, &proposal(&head, vec![incomplete], automatic()));

    for outcome in [resolution, coverage] {
        assert_delivered(&outcome);
        assert_eq!(outcome.writes.comments_updated, 1);
        assert_eq!(outcome.writes.drafts_created, 0);
    }
    assert_eq!(forge.pulls().len(), 1);
}

#[test]
fn incomplete_coverage_alone_never_opens_a_report() {
    let forge = FakeReportForge::new(APP);
    let head = forge.main();
    let incomplete = proposal(&head, vec![report(WINDOWS, &head, Vec::new(), CoverageVerdict::Incomplete)], automatic());

    let outcome = run(&forge, &incomplete);

    assert_eq!(outcome.result, DeliveryResult::SummaryOnly);
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("incomplete coverage alone")), "{outcome:#?}");
    assert_eq!(forge.mutations().total(), 0);
    assert!(forge.head(STATE_BRANCH).is_none(), "a run that writes nothing creates no state branch");
}

#[test]
fn a_lost_response_at_each_outward_mutation_converges_on_one_report() {
    // The first publication's mutations in order: the state branch, the
    // reservation, the report branch, the spec, its record, the draft, its
    // record, the comment, its record, and completion.
    let points = [
        (Op::CreateRef, 1),
        (Op::CommitOnBranch, 1),
        (Op::CreateRef, 2),
        (Op::CommitOnBranch, 2),
        (Op::CommitOnBranch, 3),
        (Op::CreateDraft, 1),
        (Op::CommitOnBranch, 4),
        (Op::CreateComment, 1),
        (Op::CommitOnBranch, 5),
        (Op::CommitOnBranch, 6),
    ];
    for (op, nth) in points {
        for fault in [Fault::LoseResponse, Fault::DropRequest] {
            let forge = FakeReportForge::new(APP);
            let proposal = windows(&forge, &["broken_test"]);
            forge.fail(op, nth, fault.clone());

            let first = run(&forge, &proposal);
            let second = run(&forge, &proposal);

            let context = format!("{fault:?} at {op:?} #{nth}: {first:#?} then {second:#?}");
            assert!(matches!(first.result, DeliveryResult::Delivered | DeliveryResult::Stopped), "{context}");
            assert!(matches!(second.result, DeliveryResult::Delivered | DeliveryResult::Unchanged), "{context}");
            one_report(&forge);
            let mutations = forge.mutations();
            assert_eq!((mutations.branch_commits, mutations.drafts_created, mutations.comments_created), (1, 1, 1), "{context}");
            assert!(state(&forge).pending.is_none(), "{context}");
            state_messages(&forge);
        }
    }
}

/// An App-signed update of the other environment's document: a
/// concurrent publisher's state CAS.
fn concurrent_writer(forge: &FakeReportForge, round: u32) {
    forge.push_commit(STATE_BRANCH, &state_path(ReportEnvironment::Wsl2), format!("{round}").as_bytes(), APP, true);
}

#[test]
fn a_concurrent_state_writer_restarts_the_round() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    forge.before(Op::CommitOnBranch, 1, |forge| concurrent_writer(forge, 1));

    let outcome = run(&forge, &proposal);

    assert_delivered(&outcome);
    assert_eq!(outcome.rounds, 2);
    assert_eq!(forge.file(STATE_BRANCH, &state_path(ReportEnvironment::Wsl2)), Some(b"1".to_vec()));
    one_report(&forge);
}

#[test]
fn state_conflicts_stop_after_two_rounds_and_keep_the_pending_delivery() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    // #1 reserves and #2 is the spec commit; both rounds' spec records lose.
    forge.before(Op::CommitOnBranch, 3, |forge| concurrent_writer(forge, 1));
    forge.before(Op::CommitOnBranch, 4, |forge| concurrent_writer(forge, 2));

    let capped = run(&forge, &proposal);
    let pending = state(&forge).pending.expect("the pending delivery is kept");
    let resumed = run(&forge, &proposal);

    assert_eq!(capped.result, DeliveryResult::Stopped, "{capped:#?}");
    assert_eq!(capped.rounds, 2);
    assert_eq!(pending.stage, Stage::Reserved);
    assert_delivered(&resumed);
    assert_eq!(forge.mutations().branch_commits, 1, "the spec is written once");
    one_report(&forge);
}

#[test]
fn an_unsigned_or_foreign_state_commit_is_never_trusted() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let current = forge.file(STATE_BRANCH, &state_path(WINDOWS)).expect("state");
    let mut tampered = current.clone();
    tampered.insert(tampered.len() - 1, b' ');
    forge.push_commit(STATE_BRANCH, &state_path(WINDOWS), &tampered, APP, false);
    let before = forge.mutations();

    let outcome = run(&forge, &windows(&forge, &["broken_test", "new_test"]));

    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("not an App-signed")), "{outcome:#?}");
    assert_eq!(forge.mutations(), before);
}

#[test]
fn unsigned_app_writes_never_authorize_the_next_mutation() {
    let forge = FakeReportForge::new(APP);
    forge.sign_app_commits(false);

    let outcome = run(&forge, &windows(&forge, &["broken_test"]));

    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert_eq!(outcome.failed_step, Some(Step::StateUpdate));
    assert!(forge.branches_named("ci/os-failures/").is_empty());
    assert!(forge.pulls().is_empty());
}

#[test]
fn a_foreign_commit_on_the_reserved_branch_stops_before_the_spec() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    forge.before(Op::CommitOnBranch, 2, |forge| {
        forge.push_commit("ci/os-failures/windows/2026-11-23", "notes.md", b"mine", "octocat", true);
    });

    let outcome = run(&forge, &proposal);

    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("not the App's signed spec commit")), "{outcome:#?}");
    assert_eq!(forge.mutations().branch_commits, 0);
    assert!(forge.pulls().is_empty());
    assert_eq!(state(&forge).pending.map(|pending| pending.stage), Some(Stage::Reserved));
}

#[test]
fn developer_work_hands_off_the_episode_and_is_never_overwritten() {
    type Act = fn(&FakeReportForge, u64, &str);
    let cases: [(&str, Act); 3] = [
        ("commit", |forge, _, branch| {
            forge.push_commit(branch, "src/fix.rs", b"fn fixed() {}", "octocat", true);
        }),
        ("ready", |forge, number, _| forge.mark_ready(number)),
        ("edited", |forge, number, _| forge.edit_body(number, "I'm on it")),
    ];
    for (expected, act) in cases {
        let forge = FakeReportForge::new(APP);
        published(&forge);
        let episode = state(&forge).episode.expect("episode");
        let number = episode.pull_request.expect("pull request");
        act(&forge, number, &episode.branch);
        let branch_head = forge.head(&episode.branch);
        let body = forge.pull(number).expect("pull").body;

        let outcome = run(&forge, &windows(&forge, &["broken_test", "new_test"]));
        let later = run(&forge, &windows(&forge, &["new_test"]));

        assert_delivered(&outcome);
        assert!(outcome.handoff.as_deref().is_some_and(|reason| reason.contains(expected)), "{expected}: {outcome:#?}");
        assert_eq!(later.handoff, outcome.handoff, "{expected}: the handoff is sticky");
        assert_eq!((outcome.writes.comments_updated, later.writes.comments_updated), (1, 1), "{expected}");
        assert_eq!(forge.head(&episode.branch), branch_head, "{expected}");
        assert_eq!(forge.pull(number).expect("pull").body, body, "{expected}");
        assert_eq!(forge.mutations().branch_commits, 1, "{expected}");
        assert_eq!(forge.pulls().len(), 1, "{expected}");
    }
}

#[test]
fn a_closed_pull_request_suppresses_replacements_until_a_matching_resume() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let closed = state(&forge).episode.and_then(|episode| episode.pull_request).expect("pull request");
    forge.close(closed);
    let head = forge.main();
    let resume_with = |number: u64| proposal(&head, vec![failing(WINDOWS, &head, &["broken_test"])], resume(number));

    let suppressed = run(&forge, &windows(&forge, &["broken_test"]));
    let writes_after_suppression = forge.mutations();
    let mismatched = run(&forge, &resume_with(closed + 1));
    let matching = run(&forge, &resume_with(closed));

    assert_eq!(suppressed.result, DeliveryResult::SummaryOnly, "{suppressed:#?}");
    assert_eq!(suppressed.suppressed_by, Some(closed));
    assert_eq!(suppressed.writes.state_commits, 1, "the suppression is persisted");
    assert_eq!(mismatched.result, DeliveryResult::SummaryOnly, "{mismatched:#?}");
    assert_eq!(forge.mutations().total() - writes_after_suppression.total(), matching.writes.total(), "a mismatched resume writes nothing");
    assert_delivered(&matching);
    let state = state(&forge);
    let episode = state.episode.expect("the new episode");
    assert_eq!(episode.branch, "ci/os-failures/windows/2026-11-23-2");
    assert_eq!(episode.spec_path, "fixes/2026-11-23-windows-failures-2/spec.md");
    assert_eq!(state.resume.map(|resume| (resume.closed_pr, resume.state)), Some((closed, ResumeState::Consumed)));
    let messages = state_messages(&forge);
    let consumed = messages.iter().position(|message| message.contains("consume the resume")).expect("consumed");
    let reserved = messages.iter().rposition(|message| message.contains("reserve")).expect("reserved");
    assert!(consumed < reserved, "{messages:#?}");
    assert_eq!(forge.pull(closed).map(|pull| pull.state), Some(PullState::Closed), "the closed pull request is never reopened");
    assert_eq!(forge.pulls().len(), 2);
}

#[test]
fn a_resume_without_actionable_work_is_saved_until_findings_return() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let closed = state(&forge).episode.and_then(|episode| episode.pull_request).expect("pull request");
    forge.close(closed);
    let head = forge.main();
    let quiet = proposal(&head, vec![failing(WINDOWS, &head, &[])], resume(closed));

    let saved = run(&forge, &quiet);
    let pending = state(&forge).resume;
    let opened = run(&forge, &windows(&forge, &["broken_test"]));

    assert_eq!(saved.result, DeliveryResult::SummaryOnly, "{saved:#?}");
    assert_eq!(pending.map(|resume| resume.state), Some(ResumeState::Pending));
    assert_delivered(&opened);
    assert_eq!(forge.pulls().len(), 2);
}

#[test]
fn a_merge_ends_the_episode_and_a_regression_opens_a_new_one() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let merged = state(&forge).episode.and_then(|episode| episode.pull_request).expect("pull request");
    forge.merge(merged);

    let clean = run(&forge, &windows(&forge, &[]));
    let ended = state(&forge).episode.and_then(|episode| episode.end);
    let regression = run(&forge, &windows(&forge, &["broken_again"]));

    assert_eq!(clean.result, DeliveryResult::SummaryOnly, "{clean:#?}");
    assert_eq!(ended, Some(EpisodeEnd::Merged));
    assert_delivered(&regression);
    let state = state(&forge);
    assert_eq!(state.episode.map(|episode| episode.branch), Some("ci/os-failures/windows/2026-11-23-2".into()));
    assert!(state.suppression.is_none());
    assert_eq!(forge.pulls().len(), 2);
}

#[test]
fn a_lost_state_behind_a_published_report_stops_before_replacing_its_history() {
    let forge = FakeReportForge::new(APP);
    let first = published(&forge);
    let (number, posted) = one_report(&forge);
    let saved = forge.head(STATE_BRANCH).expect("the state branch");
    forge.delete_branch(STATE_BRANCH);
    let before = forge.mutations();

    let stopped = run(&forge, &windows(&forge, &["new_test"]));

    assert_eq!(stopped.result, DeliveryResult::Stopped, "{stopped:#?}");
    let reason = stopped.reason.as_deref().unwrap_or_default();
    assert!(reason.contains(&format!("#{number}")) && reason.contains(&format!("Restore {STATE_BRANCH}")), "{reason}");
    assert_eq!(forge.mutations(), before, "nothing is written");
    assert_eq!(one_report(&forge), (number, posted), "the published history is untouched");

    // The documented recovery: the restored branch is trusted again, its
    // history is what the next evaluation rereads, and the same report is
    // refreshed.
    let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");
    runtime.block_on(forge.create_ref(STATE_BRANCH, &saved)).expect("restore the state branch");
    let restored = runtime.block_on(load_state(&forge, &Identities::new(APP), WINDOWS)).expect("trusted").expect("present");
    assert_eq!(restored.history, first.report(WINDOWS).expect("windows").history);
    let refreshed = run(&forge, &windows(&forge, &["broken_test", "new_test"]));
    assert_delivered(&refreshed);
    assert_eq!(refreshed.pull_request, Some(number));
    assert_eq!((refreshed.writes.drafts_created, refreshed.writes.spec_commits, refreshed.writes.comments_updated), (0, 0, 1));
    one_report(&forge);
    assert!(!state_messages(&forge).iter().any(|message| message.contains("reconstruct")));
}

#[test]
fn a_closed_report_whose_branch_and_state_are_gone_stays_suppressed_until_resumed() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let episode = state(&forge).episode.expect("episode");
    let closed = episode.pull_request.expect("pull request");
    forge.close(closed);
    assert_eq!(run(&forge, &windows(&forge, &["broken_test"])).suppressed_by, Some(closed));
    forge.delete_branch(&episode.branch);
    forge.delete_branch(STATE_BRANCH);

    let automatic = run(&forge, &windows(&forge, &["broken_test"]));

    assert_eq!(automatic.result, DeliveryResult::SummaryOnly, "{automatic:#?}");
    assert_eq!(automatic.suppressed_by, Some(closed));
    assert_eq!((automatic.writes.drafts_created, automatic.writes.spec_commits), (0, 0));
    assert_eq!(forge.pulls().len(), 1, "no replacement draft");
    assert!(state_messages(&forge)[0].contains("reconstruct"));
    assert_eq!(state(&forge).suppression.map(|found| found.closed_pr), Some(closed));

    let head = forge.main();
    let resumed = run(&forge, &proposal(&head, vec![failing(WINDOWS, &head, &["broken_test"])], resume(closed)));
    assert_delivered(&resumed);
    assert_eq!(resumed.branch.as_deref(), Some("ci/os-failures/windows/2026-11-23-2"));
    assert_eq!(forge.pulls().len(), 2);
}

#[test]
fn a_merged_report_whose_branch_and_state_are_gone_permits_a_new_report() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let episode = state(&forge).episode.expect("episode");
    forge.merge(episode.pull_request.expect("pull request"));
    forge.delete_branch(&episode.branch);
    forge.delete_branch(STATE_BRANCH);

    let regression = run(&forge, &windows(&forge, &["broken_again"]));

    assert_delivered(&regression);
    assert_eq!(regression.suppressed_by, None);
    assert_eq!(regression.branch.as_deref(), Some("ci/os-failures/windows/2026-11-23-2"), "the merged name is never reused");
    assert_eq!(forge.pulls().len(), 2);
    assert!(state_messages(&forge)[0].contains("reconstruct"));
}

#[test]
fn a_foreign_pull_request_on_a_deleted_report_branch_opens_nothing_without_state() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let episode = state(&forge).episode.expect("episode");
    forge.close(episode.pull_request.expect("pull request"));
    forge.open_pull("ci/os-failures/windows/2026-11-20", "octocat", false, "not the App's");
    forge.delete_branch(&episode.branch);
    forge.delete_branch(STATE_BRANCH);
    let before = forge.mutations();

    let outcome = run(&forge, &windows(&forge, &["broken_test"]));

    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("octocat") && reason.contains("no new episode")), "{outcome:#?}");
    assert_eq!(forge.mutations(), before);
}

#[test]
fn an_ambiguous_episode_without_state_opens_nothing() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let branch = state(&forge).episode.expect("episode").branch;
    forge.delete_branch(STATE_BRANCH);
    forge.open_pull(&branch, "octocat", false, "my own pull request");
    let before = forge.mutations();

    let outcome = run(&forge, &windows(&forge, &["broken_test"]));

    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("no new episode")), "{outcome:#?}");
    assert_eq!(forge.mutations(), before);
}

#[test]
fn a_refused_write_keeps_the_pending_delivery_and_names_the_step() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    forge.fail(Op::CommitOnBranch, 2, Fault::Refuse("commits must have verified signatures".into()));

    let refused = run(&forge, &proposal);
    let pending = state(&forge).pending.map(|pending| pending.stage);
    let retried = run(&forge, &proposal);

    assert_eq!(refused.result, DeliveryResult::Stopped, "{refused:#?}");
    assert_eq!(refused.failed_step, Some(Step::SpecCommit));
    assert!(refused.reason.as_deref().is_some_and(|reason| reason.contains("verified signatures")), "{refused:#?}");
    assert_eq!(pending, Some(Stage::Reserved));
    assert_delivered(&retried);
    one_report(&forge);
}

#[test]
fn a_failed_revalidation_stops_before_the_write() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);

    let before_anything = run_with(&forge, &Deny(Step::Bootstrap), &proposal, 901);
    let before_draft = run_with(&forge, &Deny(Step::CreateDraft), &proposal, 901);

    assert_eq!(before_anything.failed_step, Some(Step::Bootstrap));
    assert_eq!(before_anything.writes.total(), 0);
    assert_eq!(before_draft.result, DeliveryResult::Stopped, "{before_draft:#?}");
    assert_eq!(before_draft.failed_step, Some(Step::CreateDraft));
    assert_eq!(forge.calls(Op::CreateDraft), 0);
    assert_eq!(state(&forge).pending.map(|pending| pending.stage), Some(Stage::SpecVerified));
}

/// An incomplete Windows proposal at the forge's main: `broken_test`
/// awaiting verification and `failing` verified.
fn partial(forge: &FakeReportForge, failing_tests: &[&str]) -> ReportProposal {
    let head = forge.main();
    let mut partial = failing(WINDOWS, &head, failing_tests);
    let mut awaiting = finding(WINDOWS, "broken_test", FindingStatus::Unverified);
    awaiting.reason = "awaiting verification: no qualifying observation of its cell was read".into();
    partial.findings.push(awaiting);
    proposal_with(&head, vec![partial], automatic(), 901, false)
}

#[test]
fn an_incomplete_update_refreshes_the_open_report_and_keeps_unresolved_history() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let branch = state(&forge).episode.expect("episode").branch;
    let head = forge.head(&branch);
    let update = partial(&forge, &["new_failure"]);

    let outcome = run(&forge, &update);
    let repeated = run(&forge, &update);

    assert_delivered(&outcome);
    assert_eq!((outcome.writes.comments_updated, outcome.writes.comments_created, outcome.writes.drafts_created), (1, 0, 0));
    assert_eq!(forge.head(&branch), head, "the report branch is never refreshed");
    let (_, body) = one_report(&forge);
    assert!(body.contains("new_failure") && body.contains("broken_test"), "{body}");
    assert!(body.contains("Coverage was not read completely") && body.contains(INTERRUPTION), "{body}");
    let history = state(&forge).history;
    assert_eq!(history, update.report(WINDOWS).expect("windows").history);
    let statuses: Vec<_> = history.iter().map(|record| record.status).collect();
    assert!(statuses.contains(&FindingStatus::Unverified) && !statuses.contains(&FindingStatus::Resolved), "{statuses:?}");
    assert_eq!(repeated.result, DeliveryResult::Unchanged, "an identical incomplete update is skipped: {repeated:#?}");
    assert_eq!(repeated.writes.total(), 0);
}

#[test]
fn a_verified_failure_opens_a_report_despite_missing_coverage() {
    let forge = FakeReportForge::new(APP);
    let update = partial(&forge, &["new_failure"]);

    let outcome = run(&forge, &update);

    assert_delivered(&outcome);
    let (number, body) = one_report(&forge);
    assert!(forge.pull(number).expect("the draft").draft);
    assert!(body.contains("new_failure") && body.contains("Coverage was not read completely") && body.contains(INTERRUPTION), "{body}");
    let episode = state(&forge).episode.expect("episode");
    let spec = String::from_utf8(forge.file(&episode.branch, &episode.spec_path).expect("the spec")).expect("UTF-8");
    assert!(spec.contains("Coverage was not read completely") && spec.contains(INTERRUPTION), "{spec}");
}

#[test]
fn incomplete_coverage_without_an_established_finding_never_opens_a_report() {
    // Nothing active, and a carried-forward failure from an evaluation that
    // read no plan: neither is a new decision.
    let forge = FakeReportForge::new(APP);
    let head = forge.main();
    let mut carried = failing(WINDOWS, &head, &["old_failure"]);
    carried.plan_digests.clear();
    let proposals = [
        proposal_with(&head, vec![failing(WINDOWS, &head, &[])], automatic(), 901, false),
        proposal_with(&head, vec![carried], automatic(), 901, false),
    ];

    for proposal in &proposals {
        let outcome = run(&forge, proposal);

        assert_eq!(outcome.result, DeliveryResult::SummaryOnly, "{outcome:#?}");
        assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("incomplete coverage alone")), "{outcome:#?}");
    }
    assert_eq!(forge.mutations().total(), 0);
}

#[test]
fn an_incomplete_update_is_still_refused_when_its_inputs_changed() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let before = forge.mutations();
    let update = partial(&forge, &["new_failure"]);

    let outcome = run_with(&forge, &Deny(Step::StateUpdate), &update, 901);

    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert_eq!(outcome.failed_step, Some(Step::StateUpdate));
    assert_eq!(forge.mutations(), before);
    assert!(!one_report(&forge).1.contains("new_failure"));
}

// --- recovery races ------------------------------------------------------------

/// Runs a delivery to completion without a runtime: the in-memory forge
/// never suspends, so a hook can deliver as a second publisher in the
/// middle of the first one's call.
fn deliver_now(forge: &FakeReportForge, proposal: &ReportProposal, run_id: u64) -> DeliveryOutcome {
    use std::future::Future as _;
    let identities = Identities::new(APP);
    let request =
        DeliveryRequest { proposal, environment: WINDOWS, identities: &identities, date: DATE.into(), artifact: Some(link(run_id)) };
    let mut future = std::pin::pin!(deliver(forge, &Allow, &request));
    match future.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) {
        std::task::Poll::Ready(outcome) => outcome,
        std::task::Poll::Pending => panic!("the in-memory forge suspended"),
    }
}

/// [`Revalidate`] as the publish command applies it to `main`: publication
/// stops once `main` is not the evaluated head.
struct MainIs<'a>(&'a FakeReportForge, evidence_client::git_inputs::ObjectId);

#[async_trait]
impl Revalidate for MainIs<'_> {
    async fn before(&self, _: ReportEnvironment, _: Step) -> Result<(), String> {
        if self.0.main() == self.1 { Ok(()) } else { Err(format!("main moved from {}", self.1.0)) }
    }
}

/// The App's draft, its one workflow comment, one spec commit, and no
/// pending delivery.
fn assert_one_episode(forge: &FakeReportForge, context: &str) {
    let (number, _) = one_report(forge);
    let pull = forge.pull(number).expect("pull");
    assert!(pull.draft && pull.author_login == APP, "{context}: {pull:#?}");
    let comment = &forge.comments_on(number)[0];
    assert_eq!((comment.author_login.as_str(), comment.author_id), ("github-actions[bot]", Some(41_898_282)), "{context}");
    let mutations = forge.mutations();
    assert_eq!((mutations.branch_commits, mutations.drafts_created, mutations.comments_created), (1, 1, 1), "{context}: {mutations:?}");
    assert!(state(forge).pending.is_none(), "{context}");
    state_messages(forge);
}

/// Publisher A delivers the report while a second wakeup (B) publishes the
/// same report in full just before A's `nth` call of `op`. Returns B's
/// outcome, A's, and a later run's.
fn race(op: Op, nth: u32) -> (FakeReportForge, DeliveryOutcome, DeliveryOutcome, DeliveryOutcome) {
    let forge = FakeReportForge::new(APP);
    let first = windows(&forge, &["broken_test"]);
    let second = proposal_with(&forge.main(), vec![failing(WINDOWS, &forge.main(), &["broken_test"])], automatic(), 902, true);
    let competing: std::sync::Arc<std::sync::Mutex<Option<DeliveryOutcome>>> = Default::default();
    let slot = competing.clone();
    forge.before(op, nth, move |forge| *slot.lock().expect("slot") = Some(deliver_now(forge, &second, 902)));

    let outcome = run(&forge, &first);
    let settled = run(&forge, &first);

    let competing = competing.lock().expect("slot").take().expect("the competing publisher ran");
    (forge, competing, outcome, settled)
}

#[test]
fn competing_publishers_of_one_environment_converge_on_one_draft_and_comment() {
    // Every write GitHub serializes: the state and report branches by
    // compare-and-swap or create-only refs, the draft by its head branch.
    let points = [
        (Op::CreateRef, 1),
        (Op::CommitOnBranch, 1),
        (Op::CreateRef, 2),
        (Op::CommitOnBranch, 2),
        (Op::CommitOnBranch, 3),
        (Op::CreateDraft, 1),
        (Op::CommitOnBranch, 4),
        (Op::CommitOnBranch, 5),
        (Op::CommitOnBranch, 6),
    ];
    for (op, nth) in points {
        let (forge, competing, outcome, settled) = race(op, nth);

        let context = format!("before {op:?} #{nth}: {competing:#?} raced {outcome:#?}");
        assert_eq!(competing.result, DeliveryResult::Delivered, "{context}");
        assert!(matches!(outcome.result, DeliveryResult::Delivered | DeliveryResult::Unchanged | DeliveryResult::Stopped), "{context}");
        assert_eq!(settled.result, DeliveryResult::Unchanged, "{context}");
        assert_one_episode(&forge, &context);
    }
}

#[test]
fn a_duplicate_marked_comment_from_an_unserialized_publisher_stops_delivery_visibly() {
    // GitHub has no compare-and-swap for comments; the workflow's single
    // concurrency group is what keeps two publishers out of this window. If
    // they meet in it anyway, delivery stops and writes nothing more rather
    // than pick one.
    let (forge, competing, outcome, settled) = race(Op::CreateComment, 1);

    assert_eq!(competing.result, DeliveryResult::Delivered, "{competing:#?}");
    for stopped in [&outcome, &settled] {
        assert_eq!(stopped.result, DeliveryResult::Stopped, "{stopped:#?}");
        assert!(stopped.reason.as_deref().is_some_and(|reason| reason.contains("ambiguous")), "{stopped:#?}");
    }
    assert_eq!(settled.writes.total(), 0);
    let mutations = forge.mutations();
    assert_eq!((mutations.drafts_created, mutations.comments_created, mutations.comments_updated), (1, 2, 0), "{mutations:?}");
}

#[test]
fn a_stale_proposal_never_opens_or_regresses_a_report() {
    let forge = FakeReportForge::new(APP);
    let older = windows(&forge, &["broken_test"]);
    forge.advance_main("src/lib.rs", b"pub fn changed() {}");

    let refused = run(&forge, &older);

    assert_eq!(refused.result, DeliveryResult::Stopped, "{refused:#?}");
    assert!(refused.reason.as_deref().is_some_and(|reason| reason.contains("stale")), "{refused:#?}");
    assert_eq!(forge.mutations().total(), 0, "a stale proposal opens nothing");

    let newer = windows(&forge, &["broken_test", "new_test"]);
    assert_delivered(&run_with(&forge, &MainIs(&forge, newer.evaluated_head.clone()), &newer, 901));
    let (_, published) = one_report(&forge);
    let before = forge.mutations();

    let regressed = run_with(&forge, &MainIs(&forge, older.evaluated_head.clone()), &older, 903);

    assert_eq!(regressed.result, DeliveryResult::Stopped, "{regressed:#?}");
    assert_eq!(regressed.failed_step, Some(Step::StateUpdate));
    assert_eq!(forge.mutations(), before, "the older proposal writes nothing");
    assert_eq!(one_report(&forge).1, published);
    assert_eq!(state(&forge).delivered.map(|delivered| delivered.evaluated_head), Some(newer.evaluated_head));
}

#[test]
fn a_refused_write_at_each_outward_mutation_names_its_step_and_retries_cleanly() {
    let points = [
        (Op::CreateRef, 1, Step::Bootstrap),
        (Op::CommitOnBranch, 1, Step::StateUpdate),
        (Op::CreateRef, 2, Step::CreateRef),
        (Op::CreateDraft, 1, Step::CreateDraft),
        (Op::CreateComment, 1, Step::CreateComment),
        (Op::CommitOnBranch, 6, Step::StateUpdate),
    ];
    for (op, nth, step) in points {
        let forge = FakeReportForge::new(APP);
        let proposal = windows(&forge, &["broken_test"]);
        forge.fail(op, nth, Fault::Refuse("Resource not accessible by integration".into()));

        let refused = run(&forge, &proposal);
        let retried = run(&forge, &proposal);

        let context = format!("{op:?} #{nth}: {refused:#?}");
        assert_eq!(refused.result, DeliveryResult::Stopped, "{context}");
        assert_eq!(refused.failed_step, Some(step), "{context}");
        assert!(refused.reason.as_deref().is_some_and(|reason| reason.contains("not accessible")), "{context}");
        assert_delivered(&retried);
        assert_one_episode(&forge, &context);
    }
}

#[test]
fn a_lost_response_during_a_refresh_converges_on_the_one_comment() {
    // After the first publication's six commits: the refresh intent, the
    // comment update, its record, and completion.
    let points = [(Op::CommitOnBranch, 7), (Op::UpdateComment, 1), (Op::CommitOnBranch, 8), (Op::CommitOnBranch, 9)];
    for (op, nth) in points {
        for fault in [Fault::LoseResponse, Fault::DropRequest] {
            let forge = FakeReportForge::new(APP);
            published(&forge);
            let changed = windows(&forge, &["broken_test", "new_test"]);
            forge.fail(op, nth, fault.clone());

            let first = run(&forge, &changed);
            let second = run(&forge, &changed);

            let context = format!("{fault:?} at {op:?} #{nth}: {first:#?} then {second:#?}");
            assert!(matches!(second.result, DeliveryResult::Delivered | DeliveryResult::Unchanged), "{context}");
            assert_one_episode(&forge, &context);
            assert!(one_report(&forge).1.contains("new_test"), "{context}");
            assert_eq!(state(&forge).history, changed.report(WINDOWS).expect("windows").history, "{context}");
        }
    }
}

#[test]
fn a_state_lost_between_the_draft_and_its_comment_is_rebuilt_and_comments_once() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    forge.fail(Op::CreateComment, 1, Fault::Refuse("secondary rate limit".into()));
    let stopped = run(&forge, &proposal);
    assert_eq!(stopped.failed_step, Some(Step::CreateComment), "{stopped:#?}");
    forge.delete_branch(STATE_BRANCH);

    let rebuilt = run(&forge, &proposal);

    assert_delivered(&rebuilt);
    assert_eq!((rebuilt.writes.drafts_created, rebuilt.writes.spec_commits, rebuilt.writes.comments_created), (0, 0, 1));
    assert_one_episode(&forge, "rebuilt");
    assert!(state_messages(&forge)[0].contains("reconstruct"));
}

#[test]
fn a_rebuilt_episode_still_sees_a_description_edited_before_the_state_was_lost() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    forge.fail(Op::CreateComment, 1, Fault::Refuse("secondary rate limit".into()));
    run(&forge, &proposal);
    let number = forge.pulls()[0].number;
    forge.edit_body(number, "I am fixing this by hand");
    forge.delete_branch(STATE_BRANCH);

    let rebuilt = run(&forge, &proposal);

    assert_delivered(&rebuilt);
    assert_eq!(rebuilt.handoff.as_deref(), Some("the pull request description was edited"), "{rebuilt:#?}");
}

#[test]
fn unexpected_ref_content_stops_before_any_write() {
    // `main` already holds a state path, so the state branch cannot start
    // from it.
    let forge = FakeReportForge::new(APP);
    forge.advance_main(&state_path(WINDOWS), b"{}");
    let outcome = run(&forge, &windows(&forge, &["broken_test"]));
    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("cannot be created")), "{outcome:#?}");
    assert_eq!(forge.mutations().total(), 0);

    // An App-signed state commit whose document does not validate.
    let forge = FakeReportForge::new(APP);
    published(&forge);
    forge.push_commit(STATE_BRANCH, &state_path(WINDOWS), b"{\"kind\": \"ci_failure_report_state\"}\n", APP, true);
    let before = forge.mutations();
    let outcome = run(&forge, &windows(&forge, &["broken_test", "new_test"]));
    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("does not validate")), "{outcome:#?}");
    assert_eq!(forge.mutations(), before);

    // Another account's pull request of the reserved branch before the
    // draft makes the episode ambiguous.
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    forge.before(Op::CreateDraft, 1, |forge| {
        forge.open_pull("ci/os-failures/windows/2026-11-23", "octocat", true, "mine");
    });
    forge.fail(Op::CreateDraft, 1, Fault::DropRequest);
    let outcome = run(&forge, &proposal);
    assert_eq!(outcome.result, DeliveryResult::Stopped, "{outcome:#?}");
    assert!(outcome.reason.as_deref().is_some_and(|reason| reason.contains("ambiguous")), "{outcome:#?}");
    assert_eq!(forge.mutations().drafts_created, 0);
    assert_eq!(state(&forge).pending.map(|pending| pending.stage), Some(Stage::SpecVerified));
}

#[test]
fn spoofed_marked_comments_are_ignored_and_left_untouched() {
    let forge = FakeReportForge::new(APP);
    let proposal = windows(&forge, &["broken_test"]);
    let spoof = format!("{}\nall clear", comment_marker(WINDOWS));
    // A person, and an account claiming the workflow login under another
    // user ID, each post a marked comment as soon as the draft exists.
    let spoofed = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let ids = spoofed.clone();
    let body = spoof.clone();
    forge.before(Op::Comments, 1, move |forge| {
        let number = forge.pulls()[0].number;
        let mut ids = ids.lock().expect("ids");
        ids.push(forge.add_comment(number, "octocat", Some(1), &body));
        ids.push(forge.add_comment(number, "github-actions[bot]", Some(7), &body));
        ids.push(forge.add_comment(number, "octocat", Some(1), "my notes"));
    });

    let first = run(&forge, &proposal);
    let refreshed = run(&forge, &windows(&forge, &["broken_test", "new_test"]));

    assert_delivered(&first);
    assert_delivered(&refreshed);
    let number = forge.pulls()[0].number;
    let comments = forge.comments_on(number);
    let ours: Vec<_> = comments.iter().filter(|comment| comment.author_id == Some(41_898_282)).collect();
    assert_eq!(ours.len(), 1, "{comments:#?}");
    assert!(ours[0].body.contains("new_test"));
    assert_eq!(forge.mutations().comments_created, 1);
    for id in spoofed.lock().expect("ids").iter() {
        let comment = comments.iter().find(|comment| comment.id == *id).expect("kept");
        assert!(comment.body == spoof || comment.body == "my notes", "{comment:#?}");
    }
}

#[test]
fn a_resumed_episode_that_merges_ends_and_a_regression_opens_the_next() {
    let forge = FakeReportForge::new(APP);
    published(&forge);
    let closed = state(&forge).episode.and_then(|episode| episode.pull_request).expect("pull request");
    forge.close(closed);
    let head = forge.main();
    assert_delivered(&run(&forge, &proposal(&head, vec![failing(WINDOWS, &head, &["broken_test"])], resume(closed))));
    let resumed = state(&forge).episode.and_then(|episode| episode.pull_request).expect("the resumed report");
    forge.merge(resumed);

    let clean = run(&forge, &windows(&forge, &[]));
    let regression = run(&forge, &windows(&forge, &["broken_again"]));

    assert_eq!(clean.result, DeliveryResult::SummaryOnly, "{clean:#?}");
    assert_delivered(&regression);
    let state = state(&forge);
    assert_eq!(state.episode.map(|episode| episode.branch), Some("ci/os-failures/windows/2026-11-23-3".into()));
    assert!(state.suppression.is_none(), "a merge never suppresses");
    let pulls = forge.pulls();
    assert_eq!(pulls.iter().map(|pull| (pull.state, pull.merged)).collect::<Vec<_>>(), [
        (PullState::Closed, false),
        (PullState::Closed, true),
        (PullState::Open, false)
    ]);
}

#[test]
fn an_unchanged_report_with_an_expired_preview_link_writes_nothing_and_keeps_regeneration() {
    let forge = FakeReportForge::new(APP);
    let proposal = published(&forge);
    let (_, posted) = one_report(&forge);
    let before = forge.mutations();
    let identities = Identities::new(APP);
    // The later run's own artifact could not be linked, and the posted
    // link's artifact has since expired.
    let request = DeliveryRequest { proposal: &proposal, environment: WINDOWS, identities: &identities, date: DATE.into(), artifact: None };
    let runtime = tokio::runtime::Builder::new_current_thread().build().expect("runtime");

    let outcome = runtime.block_on(deliver(&forge, &Allow, &request));

    assert_eq!(outcome.result, DeliveryResult::Unchanged, "{outcome:#?}");
    assert_eq!(forge.mutations(), before);
    let (_, body) = one_report(&forge);
    assert_eq!(body, posted, "the old link stays");
    let command = format!("evidence-client failure-report preview --head {} --environment windows-latest --out <dir>", proposal.evaluated_head.0);
    assert!(body.contains(&command), "local regeneration stays available: {body}");
}
