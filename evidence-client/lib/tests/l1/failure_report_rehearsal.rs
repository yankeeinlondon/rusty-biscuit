//! The credential-free end-to-end rehearsal of failure reports for both
//! environments: evidence written to the fixture store and Git history the
//! way its producers write it, the public evaluation seeded with the
//! findings the delivery state retains, the proposal carried between the
//! workflow's jobs as bytes, and delivery to the in-memory forge. Also
//! adversarial diagnostic text through that whole path.

use async_trait::async_trait;
use evidence_client::failure_reports::fake_forge::FakeReportForge;
use evidence_client::failure_reports::model::{CoverageVerdict, FindingKind, FindingStatus, ReportEnvironment};
use evidence_client::failure_reports::render::{ArtifactLink, RenderContext, comment_marker, job_summary, preview_command};
use evidence_client::failure_reports::state::{DeliveryState, STATE_BRANCH, state_path};
use evidence_client::failure_reports::{
    DeliveryOutcome, DeliveryRequest, DeliveryResult, FailureReportEvaluation, FailureReportRequest, Identities, ProposalArtifact,
    ProposalContext, ReportProposal, Revalidate, RunAttempt, Step, Trigger, TriggerEvent, TriggerMode, deliver, load_state,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::run_records::fixtures;
use evidence_client::run_records::storage::{AdmissionSource, AttemptSource, MemberSource, store_attempt};
use evidence_client::run_records::VerifiedAdmission;
use serde_json::json;

use crate::common::ready;
use crate::failure_reports::{
    BROKEN, LINUX, OTHER, WINDOWS, WSL2, World, admit, alpha_plan, build_row, commit, context, evaluate_with, hosted, id, junit,
    keys, listed_pass, observation, publish, report, statuses, test_key, tree, world_through,
};

const APP: &str = "os-failure-reports[bot]";
const DATE: &str = "2026-11-23";
const ENVIRONMENTS: [(&str, ReportEnvironment); 2] = [(WINDOWS, ReportEnvironment::Windows), (WSL2, ReportEnvironment::Wsl2)];

struct Allow;

#[async_trait]
impl Revalidate for Allow {
    async fn before(&self, _: ReportEnvironment, _: Step) -> Result<(), String> {
        Ok(())
    }
}

/// One reporter run: what it evaluated, the proposal the publish job read,
/// and one delivery outcome per environment (none when nothing may
/// publish).
struct Run {
    evaluation: FailureReportEvaluation,
    proposal: ReportProposal,
    outcomes: Vec<DeliveryOutcome>,
}

impl Run {
    fn outcome(&self, environment: ReportEnvironment) -> &DeliveryOutcome {
        self.outcomes.iter().find(|outcome| outcome.environment == environment).expect("an outcome")
    }
}

/// Reporter run `evaluator` woken by ingestion run `ingestion` attempt 1:
/// evaluates `head` with every finding the trusted delivery state retains,
/// writes and rereads the proposal, then delivers each environment with
/// this run's preview link.
fn reporter_run(world: &World, forge: &FakeReportForge, head: u8, ingestion: u64, evaluator: u64, secrets: &[&str]) -> Run {
    let identities = Identities::new(APP);
    let mut retained = Vec::new();
    for (_, environment) in ENVIRONMENTS {
        if let Some(state) = ready(load_state(forge, &identities, environment)).expect("the state is trusted") {
            retained.extend(state.retained());
        }
    }
    let evaluation = evaluate_with(world, &FailureReportRequest { retained, ..FailureReportRequest::new(id(head)) });
    let keys = keys();
    let proposal_context = ProposalContext {
        repository: context().full_name,
        repository_id: context().repository_id,
        trigger: Trigger {
            event: TriggerEvent::WorkflowRun,
            mode: TriggerMode::Automatic,
            ingestion: Some(RunAttempt { run_id: ingestion, attempt: 1 }),
            closed_pr: None,
        },
        evaluator: RunAttempt { run_id: evaluator, attempt: 1 },
        artifact: ProposalArtifact { run_id: evaluator, name: "os-failure-report-1".into(), artifact_id: None, expires: None },
        date: DATE.into(),
        secrets: secrets.iter().map(|secret| (*secret).to_owned()).collect(),
        keys: &keys,
    };
    let written = ReportProposal::build(&evaluation, &proposal_context).expect("the proposal builds");
    let proposal = ReportProposal::parse(&written.to_bytes().expect("bytes")).expect("the publish job reads what evaluate wrote");
    assert_eq!(proposal, written);
    let artifact = ArtifactLink { run_id: evaluator, artifact_id: evaluator + 1, expires: "2026-12-23 10:00 UTC".into() };
    let outcomes = ENVIRONMENTS
        .iter()
        .map(|(_, environment)| {
            let request = DeliveryRequest {
                proposal: &proposal,
                environment: *environment,
                identities: &identities,
                date: DATE.into(),
                artifact: Some(artifact.clone()),
            };
            ready(deliver(forge, &Allow, &request))
        })
        .collect();
    Run { evaluation, proposal, outcomes }
}

/// `alpha` on both environments at `C{at}`, run `run`: `failing` fails and
/// `passing` passes.
fn alpha_fails(world: &World, at: u8, run: u64, failing: &'static str, passing: &str) {
    for (environment, label) in [(WINDOWS, "w"), (WSL2, "l")] {
        let report = junit("alpha", &[(failing, "fail", "0.2"), (passing, "pass", "0.1")]);
        let observed = observation("alpha", environment, "fail", &format!("{label}{at}"), report, move |value| {
            hosted(run, 1)(value);
            value["cell"]["failed_tests"] = json!([format!("alpha::{failing}")]);
        });
        publish(world, "alpha", environment, at, None, &[&observed]);
    }
}

/// Run `run` attempt `attempt` at `C{at}` whose ingestion stopped after the
/// start marker: its record and plan never reached the store.
fn unfinished(world: &World, run: u64, attempt: u64, at: u8) {
    let (admission, bytes) = fixtures::admission_of(run, attempt, &commit(at));
    let source = AttemptSource {
        run_id: run,
        attempt,
        admission: AdmissionSource::Verified { bytes, admission: VerifiedAdmission { admission, main_tip: id(at), tree: ObjectId(tree(at)) } },
        record: MemberSource::Unavailable("the artifact download failed".to_owned()),
        plan: MemberSource::Unavailable("the artifact download failed".to_owned()),
    };
    assert_ne!(ready(store_attempt(world.store.as_ref(), &keys(), &source)).receipt.state, "complete");
}

fn state(forge: &FakeReportForge, environment: ReportEnvironment) -> DeliveryState {
    DeliveryState::parse(&forge.file(STATE_BRANCH, &state_path(environment)).expect("the state document")).expect("valid state")
}

/// The environment's one App-authored draft and its one workflow comment.
fn episode(forge: &FakeReportForge, environment: ReportEnvironment) -> (u64, String, String) {
    let recorded = state(forge, environment).episode.expect("an episode");
    let number = recorded.pull_request.expect("a pull request");
    let pull = forge.pull(number).expect("the draft");
    assert!(pull.draft && pull.author_login == APP && pull.head_ref == recorded.branch, "{pull:#?}");
    let comments = forge.comments_on(number);
    assert_eq!(comments.len(), 1, "{comments:#?}");
    assert_eq!((comments[0].author_login.as_str(), comments[0].author_id), ("github-actions[bot]", Some(41_898_282)));
    assert!(comments[0].body.starts_with(&comment_marker(environment)));
    (number, recorded.branch, comments[0].body.clone())
}

#[test]
fn failure_report_rehearsal_publishes_refreshes_hands_off_and_resolves_both_environments() {
    let world = world_through(4);
    let forge = FakeReportForge::new(APP);

    // 1. Run 900 at C2: `broken` fails on both environments.
    forge.advance_main_to(&id(2));
    admit(&world, 900, 1, 2, Some(&alpha_plan(2)), |_| {});
    alpha_fails(&world, 2, 900, BROKEN, OTHER);
    let first = reporter_run(&world, &forge, 2, 700, 7000, &[]);

    let mut episodes = Vec::new();
    for (name, environment) in ENVIRONMENTS {
        let outcome = first.outcome(environment);
        assert_eq!(outcome.result, DeliveryResult::Delivered, "{outcome:#?}");
        assert_eq!((outcome.writes.spec_commits, outcome.writes.drafts_created, outcome.writes.comments_created), (1, 1, 1));
        let (number, branch, comment) = episode(&forge, environment);
        assert!(comment.contains("tests::broken") && comment.contains("/actions/runs/7000/artifacts/7001"), "{comment}");
        let genesis = forge.commit_facts(&forge.head(&branch).expect("the branch")).expect("the spec commit");
        assert!(genesis.verified && genesis.author_login.as_deref() == Some(APP), "{genesis:?}");
        assert_eq!(genesis.parents, [id(2)], "{name}");
        episodes.push((environment, number, branch));
    }
    assert_eq!(forge.pulls().len(), 2, "one draft per environment");
    let published = forge.mutations();

    // 2. Run 901 at C3: `broken` passes and `other` fails. Only the comment
    // changes; no branch gains a commit.
    forge.advance_main_to(&id(3));
    admit(&world, 901, 1, 3, Some(&alpha_plan(3)), |_| {});
    alpha_fails(&world, 3, 901, OTHER, BROKEN);
    let heads: Vec<_> = episodes.iter().map(|(_, _, branch)| forge.head(branch)).collect();
    let changed = reporter_run(&world, &forge, 3, 701, 7010, &[]);

    for ((environment, _, branch), head) in episodes.iter().zip(&heads) {
        let outcome = changed.outcome(*environment);
        assert_eq!(outcome.result, DeliveryResult::Delivered, "{outcome:#?}");
        assert_eq!(outcome.writes.comments_updated, 1);
        assert_eq!(outcome.writes.refs_created + outcome.writes.spec_commits + outcome.writes.drafts_created + outcome.writes.comments_created, 0);
        assert_eq!(forge.head(branch), *head, "the report branch is never refreshed");
        let (_, _, comment) = episode(&forge, *environment);
        assert!(comment.contains("tests::other") && comment.contains("/actions/runs/7010/artifacts/7011"), "{comment}");
        let failing = test_key("alpha", environment.environment(), FindingKind::TestFailure, OTHER).stable();
        assert!(statuses(&report(&changed.evaluation, environment.environment())).contains(&(failing, FindingStatus::Failing)));
    }
    assert_eq!(forge.mutations().branch_commits, published.branch_commits);

    // 3. A developer takes over each report: a fix on the branch and an
    // edited description.
    let mut human = Vec::new();
    for (environment, number, branch) in &episodes {
        let commit = forge.push_commit(branch, "src/fix.rs", b"fn fixed() {}\n", "octocat", true);
        forge.edit_body(*number, &format!("I am fixing {environment} in this pull request.\n"));
        human.push((commit, forge.pull(*number).expect("pull").body, forge.file(branch, &state(&forge, *environment).episode.expect("episode").spec_path)));
    }

    // 4. Attempt 2 of run 901 stopped after its start marker: the
    // evaluation is incomplete. Each existing report's comment is refreshed
    // with the interruption and the findings that are still verified; no
    // branch or draft is written, and the summary says why.
    unfinished(&world, 901, 2, 3);
    let before = forge.mutations();
    let interrupted = reporter_run(&world, &forge, 3, 702, 7020, &[]);

    assert!(!interrupted.evaluation.complete);
    for ((environment, _, branch), head) in episodes.iter().zip(&heads) {
        let outcome = interrupted.outcome(*environment);
        assert_eq!(outcome.result, DeliveryResult::Delivered, "{outcome:#?}");
        assert_eq!(outcome.writes.comments_updated, 1);
        assert_eq!(outcome.writes.refs_created + outcome.writes.spec_commits + outcome.writes.drafts_created + outcome.writes.comments_created, 0);
        assert_ne!(forge.head(branch), *head, "the developer's commit is on the branch");
        let proposed = interrupted.proposal.report(*environment).expect("report");
        assert_eq!((proposed.verdict, proposed.active), (CoverageVerdict::Incomplete, 1));
        let (_, _, comment) = episode(&forge, *environment);
        assert!(comment.contains("Coverage was not read completely") && comment.contains("run 901 attempt 2"), "{comment}");
        assert!(comment.contains("tests::other") && !comment.contains("is green"), "{comment}");
        let failing = test_key("alpha", environment.environment(), FindingKind::TestFailure, OTHER).stable();
        assert!(state(&forge, *environment).history.iter().any(|record| record.key.stable() == failing && record.status == FindingStatus::Failing));
    }
    let after = forge.mutations();
    assert_eq!((after.branch_commits, after.drafts_created, after.comments_created), (before.branch_commits, before.drafts_created, before.comments_created));
    let ctx = RenderContext { repository: context().full_name, date: DATE.into(), ..RenderContext::default() };
    let summary = job_summary(&interrupted.evaluation.reports, &interrupted.evaluation.events, &ctx);
    assert!(summary.contains("run 901 attempt 2") && summary.contains("did not finish"), "{summary}");

    // 5. Replaying that ingestion finishes the attempt without another CI
    // run. Its record shows interrupted builds: the coverage interruption is
    // published, and only to the comment, since each report is handed off.
    admit(&world, 901, 2, 3, Some(&alpha_plan(3)), |record| {
        record.builds = vec![build_row("beta", WINDOWS, &[WINDOWS], "infrastructure"), build_row("beta", LINUX, &[LINUX, WSL2], "infrastructure")];
    });
    let repaired = reporter_run(&world, &forge, 3, 703, 7030, &[]);

    assert!(repaired.evaluation.complete, "{:?}", repaired.evaluation.events);
    for ((environment, number, branch), (commit, body, spec)) in episodes.iter().zip(&human) {
        let outcome = repaired.outcome(*environment);
        assert_eq!(outcome.result, DeliveryResult::Delivered, "{outcome:#?}");
        assert!(outcome.handoff.as_deref().is_some_and(|reason| reason.contains("description was edited")), "{outcome:#?}");
        assert_eq!((outcome.writes.comments_updated, outcome.writes.spec_commits + outcome.writes.drafts_created), (1, 0));
        assert!(!report(&repaired.evaluation, environment.environment()).unverified.is_empty());
        let (_, _, comment) = episode(&forge, *environment);
        assert!(comment.contains("build beta"), "the interruption is visible: {comment}");
        assert_eq!(forge.head(branch).as_ref(), Some(commit), "the developer's commit stays the head");
        assert_eq!(&forge.pull(*number).expect("pull").body, body, "the description is never rewritten");
        let spec_path = state(&forge, *environment).episode.expect("episode").spec_path;
        assert_eq!(&forge.file(branch, &spec_path), spec, "the spec and its human notes are untouched");
        assert_eq!(forge.file(branch, "src/fix.rs"), Some(b"fn fixed() {}\n".to_vec()));
    }

    // 6. Run 902 at C4 passes every test: zero active findings, shown in
    // the same comment.
    forge.advance_main_to(&id(4));
    admit(&world, 902, 1, 4, Some(&alpha_plan(4)), |_| {});
    for (environment, label) in [(WINDOWS, "w4"), (WSL2, "l4")] {
        let passing = listed_pass("alpha", environment, label, junit("alpha", &[(BROKEN, "pass", "0.2"), (OTHER, "pass", "0.1")]), &[BROKEN, OTHER]);
        publish(&world, "alpha", environment, 4, None, &[&passing]);
    }
    let resolved = reporter_run(&world, &forge, 4, 704, 7040, &[]);

    for (environment, _, _) in &episodes {
        let outcome = resolved.outcome(*environment);
        assert_eq!(outcome.result, DeliveryResult::Delivered, "{outcome:#?}");
        assert_eq!(resolved.proposal.report(*environment).expect("report").active, 0);
        assert_eq!(outcome.writes.comments_updated, 1);
        let current = report(&resolved.evaluation, environment.environment());
        assert!(current.findings.iter().all(|finding| finding.status == FindingStatus::Resolved), "{:#?}", current.findings);
        assert_ne!(current.verdict, CoverageVerdict::Active);
        let (_, _, comment) = episode(&forge, *environment);
        assert!(comment.contains(&preview_command(&current)), "{comment}");
    }
    let total = forge.mutations();
    assert_eq!((total.branch_commits, total.drafts_created, total.comments_created), (2, 2, 2), "{total:?}");
    assert_eq!(forge.pulls().len(), 2);
}

/// A diagnostic that would mention, link, hide, interpolate, run, or
/// restyle if rendered raw, plus a workflow secret.
const HOSTILE: &str = "@org/team see #123 <!-- hidden --> ${{ secrets.X }} $(rm -rf /) {{ ctx }} token s3cr3t-value-0042\n\
                       ::set-output name=x::y\n\
                       ```` fence\n\
                       \u{1b}[31mred\u{1b}[0m \u{1b}]8;;https://evil.example/\u{7}link\u{1b}]8;;\u{7} https://evil.example/x www.evil.example";
const HOSTILE_TEST: &str = "tests::evil_@org/team_#123_{{ctx}}";
const SECRET: &str = "s3cr3t-value-0042";

/// `text` outside its code fences: every fence closes, and no line of
/// prose could mention, link, hide, interpolate, or start a directive.
fn assert_inert(text: &str, what: &str) {
    assert!(!text.contains(['\u{1b}', '\u{7}']), "{what} carries a terminal control sequence");
    assert!(!text.contains(SECRET), "{what} carries the secret");
    let mut fence: Option<String> = None;
    let mut prose = String::new();
    for line in text.lines() {
        let run: String = line.chars().take_while(|c| *c == '`').collect();
        match &fence {
            Some(open) if line.trim_end() == open.as_str() => fence = None,
            Some(_) => {}
            None if run.len() >= 3 => fence = Some(run),
            None => {
                prose.push_str(line);
                prose.push('\n');
            }
        }
    }
    assert!(fence.is_none(), "{what} leaves a code fence open");
    for raw in ["${{", "{{", "$(", "@org", "#123", "<!-- hidden", "https://evil", "www.evil", "\n::"] {
        assert!(!prose.contains(raw), "{what} renders {raw:?} raw outside a fence:\n{prose}");
    }
    for (index, _) in prose.match_indices("<!--") {
        let marker = &prose[index..];
        assert!(
            ["<!-- os-failure-report:", "<!-- Generated once", "<!-- Human-owned"].iter().any(|known| marker.starts_with(known)),
            "{what} holds an HTML comment it did not write: {}",
            &marker[..marker.len().min(60)]
        );
    }
}

#[test]
fn adversarial_diagnostics_stay_inert_through_the_whole_proposal_path() {
    let world = world_through(3);
    let forge = FakeReportForge::new(APP);
    forge.advance_main_to(&id(3));
    admit(&world, 900, 1, 3, Some(&alpha_plan(3)), |_| {});
    for (environment, label) in [(WINDOWS, "w"), (WSL2, "l")] {
        let report = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<testsuites name=\"nextest-run\" tests=\"1\"><testsuite name=\"alpha::alpha\" tests=\"1\">\
             <testcase name=\"{HOSTILE_TEST}\" classname=\"alpha::alpha\" time=\"0.2\"><failure message=\"@org/team #123\"><![CDATA[{HOSTILE}]]></failure></testcase>\
             </testsuite></testsuites>\n"
        );
        let observed = observation("alpha", environment, "fail", label, report.into_bytes(), move |value| {
            hosted(900, 1)(value);
            value["cell"]["failed_tests"] = json!([format!("alpha::{HOSTILE_TEST}")]);
        });
        publish(&world, "alpha", environment, 3, None, &[&observed]);
    }

    let run = reporter_run(&world, &forge, 3, 700, 7000, &[SECRET]);

    let bytes = run.proposal.to_bytes().expect("bytes");
    assert!(!bytes.contains(&0x1b), "the proposal escapes control characters");
    for (_, environment) in ENVIRONMENTS {
        assert_eq!(run.outcome(environment).result, DeliveryResult::Delivered, "{:#?}", run.outcome(environment));
        let (_, branch, comment) = episode(&forge, environment);
        let spec_path = state(&forge, environment).episode.expect("episode").spec_path;
        let spec = String::from_utf8(forge.file(&branch, &spec_path).expect("the spec")).expect("UTF-8");
        assert!(spec.contains("rm -rf"), "the diagnostic reached the spec: {spec}");
        assert_inert(&comment, "the posted comment");
        assert_inert(&spec, "the committed spec");
        let pull = forge.pull(state(&forge, environment).episode.and_then(|episode| episode.pull_request).expect("pr")).expect("pull");
        assert_inert(&pull.body, "the draft body");
        assert_inert(&pull.title, "the draft title");
    }
    let ctx = RenderContext { repository: context().full_name, date: DATE.into(), secrets: vec![SECRET.into()], ..RenderContext::default() };
    assert_inert(&job_summary(&run.evaluation.reports, &run.evaluation.events, &ctx), "the run summary");
}
