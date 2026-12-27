//! What a push may publish: HEAD's pristine selection after a successful
//! review, and a validation receipt after a complete run of the gates on
//! exactly the outgoing tree.
//!
//! The two prove different things. The selection describes the committed tree
//! and never depends on the checkout, the gates, or evidence: it is the plan
//! the planner calculated before any reuse or local ban, submitted with its
//! claim as a selection-only inbox submission that carries no outcome.
//! Validation describes what the gates ran, so it is withheld (with its
//! reason printed) whenever the run may not have been the outgoing tree's or
//! may not have finished. A lint is evidence without a test, so a run that
//! executed no test still publishes its lints. Reports move to their durable
//! home before a receipt names them; publication failures are advisory,
//! because CI then calculates and executes itself.
//!
//! A reusable run is one the gates ran in a private worktree of HEAD under a
//! capture bound before launch ([`super::capture`]); that worktree, not the
//! developer checkout, must be the outgoing tree before and after the gates.
//!
//! The evidence authority decides where a validation receipt goes: the
//! environment's notes ref (`notes`, with the lints the gates ran), a pending bundle that is not uploaded
//! (`paused`), or a create-only public Git inbox submission (`r2`). Under
//! `paused` and `r2` the bundle is staged by `capture::finish`, in the
//! cell-record generation the push's activation selects; an activation that
//! refuses writes withholds the receipt instead. A selection is submitted
//! only under `r2` with an activation that writes, before any gate runs.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use evidence_client::canonical::{Json, load_strict};
use evidence_client::contracts::{
    AdapterOptions, COLLECTION_SIZE_LIMIT, COMMAND_COLLECTION_SIZE_LIMIT, CommandObservation, CommandRecord, HostReportReader,
    adapt_receipt_with, parse_receipt,
};
use evidence_client::keys::{Scope, branch_digest};
use evidence_client::pending::PendingBundle;
use evidence_client::qualification::ProofFile;
use evidence_client::recording::capture::{
    AttemptOutcome, CommandCapture, CompanionOutcome, FinishRequest, Finished, ProofWrites, Session,
};
use evidence_client::recording::public_staging;
use evidence_client::recording::staged::{RECORDABLE_GATES, staged_records};
use gix::ObjectId;
use sniff::os::OsType;

use super::bucket::{self, Authority};
use super::capture::{self, Capture};
use super::review::{FirstContext, PushReview, SelectionDraft};
use super::{Diagnostic, Flow, GateRun, HelperError, WithholdReason};

/// The staging subdirectory the gates write reports into.
pub(super) const REPORTS_DIRECTORY: &str = "reports";
/// `BISCUIT_CI_SCOPE_OUT` and `BISCUIT_CI_PLAN_OUT` of the gates.
pub(super) const GATE_SCOPE_FILE: &str = "gate-scope.json";
pub(super) const GATE_PLAN_FILE: &str = "gate-plan.json";
/// Where the gates leave each lint or check's `status.json`, completion
/// record, and `argv.json` (`<package>-<gate>/`), and each cell's companion
/// results (`<package>-<gate>.json`), inside the reports directory.
pub(super) const COMMANDS_DIRECTORY: &str = "commands";
pub(super) const COMPANIONS_DIRECTORY: &str = "companions";
/// Written by the gates when they were interrupted after staging reports.
pub(super) const INTERRUPTED_MARKER: &str = "interrupted";
/// The case listing (written before any case runs) and the case results the
/// companion runner stages for a maintenance attachment, under
/// `COMPANIONS_DIRECTORY/<gate>/<package>/` (`qualification::maintenance`'s
/// `listing_path` and `results_path`).
const MAINTENANCE_FILES: [&str; 2] = ["companions-expected.json", "companions.json"];
/// Overrides the durable evidence root (default `<home>/.rusty-biscuit/ci-evidence`).
pub const EVIDENCE_DIRECTORY_VARIABLE: &str = "BISCUIT_CI_EVIDENCE_DIR";

/// The fate of HEAD's pristine selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectionPublication {
    /// No HEAD context was reviewed, or the review was blocked.
    NotRecorded,
    /// Nothing was submitted, and why: an unpublishable planning context, an
    /// authority or activation that publishes nothing, or a host with no CI
    /// environment.
    Withheld(String),
    /// Submitted to the inbox at `locator` (`ref@commit`).
    Submitted { base: ObjectId, locator: String },
    /// The submission failed; CI plans itself.
    Failed { base: ObjectId, message: String },
}

/// One selection-only inbox submission: the claim, the selection bytes it
/// names, the source they were planned for, and the host's environment.
#[derive(Debug, Clone, PartialEq)]
pub struct SelectionSubmission {
    pub source: evidence_client::pending::SourceContext,
    pub environment: String,
    pub claim: evidence_client::plan_contract::transport::SelectionClaim,
    pub selection: Vec<u8>,
}

/// The fate of the validation receipt once the gates ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Validation {
    Withheld(WithholdReason),
    /// The staged test reports could not be recorded, or nothing of a run
    /// that staged only lints or checks could. A lint beside refused tests is
    /// still published.
    RecordFailed { report_dir: PathBuf },
    /// Recorded and published to the remote.
    Published {
        environment: String,
        /// The receipt's cells: 0 for a run of lints or checks alone, `None`
        /// when they could not be counted.
        cells: Option<usize>,
        report_dir: PathBuf,
    },
    /// Recorded locally; the remote did not take it (publish status 4).
    RecordedLocally { environment: String, report_dir: PathBuf },
    /// The observation could not be recorded.
    PublishFailed { report_dir: PathBuf },
    /// Evidence publication is paused: the run is staged as a pending
    /// bundle and not uploaded.
    Paused {
        environment: String,
        report_dir: PathBuf,
        bundle: PathBuf,
    },
}

/// The first nine hex digits, as the hook names commits.
pub fn short(id: ObjectId) -> String {
    let mut text = id.to_string();
    text.truncate(9);
    text
}

/// The CI environment of a host: macOS, native Windows, WSL2 (a Linux whose
/// kernel names Microsoft), or other Linux. `None` for any other OS.
pub fn ci_environment(os: &OsType, kernel: &str) -> Option<&'static str> {
    match os {
        OsType::MacOS => Some("macos-latest"),
        OsType::Windows => Some("windows-latest"),
        OsType::Linux if kernel.to_ascii_lowercase().contains("microsoft") => Some("wsl2-ubuntu"),
        OsType::Linux => Some("ubuntu-latest"),
        _ => None,
    }
}

/// Submits HEAD's pristine selection, if the review drafted one. Every
/// outcome is narrated; none blocks the push.
pub(super) fn publish_selection(flow: &mut Flow<'_, '_>, remote_name: &str, review: &PushReview) {
    let Some(draft) = &review.selection else {
        return;
    };
    let head = short(review.head);
    let ready = match draft {
        SelectionDraft::Withheld(reason) => return withhold_selection(flow, &head, reason.clone()),
        SelectionDraft::Ready(ready) => ready,
    };
    let refusal = match flow.bucket.authority() {
        Authority::Notes => Some("the evidence authority is notes, which ingests no inbox submission".to_owned()),
        Authority::Paused => Some(format!("evidence publication is paused ({})", flow.bucket.source())),
        Authority::R2 if !flow.bucket.activation().writes() => Some(
            "canonical main enables evidence generations this client does not write".to_owned(),
        ),
        Authority::R2 => None,
    };
    if let Some(reason) = refusal {
        return withhold_selection(flow, &head, reason);
    }
    let Some(environment) = flow.session.environment() else {
        return withhold_selection(flow, &head, "this host's operating system has no CI environment".to_owned());
    };
    let submission = SelectionSubmission {
        source: evidence_client::pending::SourceContext {
            repository_id: bucket::context().repository_id,
            reference: format!("refs/heads/{}", ready.branch),
            head: evidence_client::git_inputs::ObjectId(review.head.to_string()),
            tree: ready.tree.clone(),
        },
        environment,
        claim: ready.claim.clone(),
        selection: ready.selection.clone(),
    };
    let base = short(ready.base);
    flow.report.outcome.selection = match flow.bucket.submit_selection(&mut *flow.session, remote_name, &submission) {
        Ok(locator) => {
            flow.info(format!("Submitted the selection of {head} (base {base}) at {locator}."));
            SelectionPublication::Submitted { base: ready.base, locator }
        }
        Err(error) => {
            let message = error.to_string();
            flow.say(Diagnostic::Advisory(format!(
                "Selection SUBMISSION failed for {head} (calculated against {base}, not submitted to {remote_name}); CI will calculate scope itself. {message}"
            )));
            SelectionPublication::Failed { base: ready.base, message }
        }
    };
}

fn withhold_selection(flow: &mut Flow<'_, '_>, head: &str, reason: String) {
    flow.info(format!("No selection is submitted for {head}: {reason}."));
    flow.report.outcome.selection = SelectionPublication::Withheld(reason);
}

/// Decides, retains, records, and publishes the validation receipt of a
/// gate run. Returns `false` when the staged reports could not be retained,
/// so the caller keeps the staging directory for the developer to read.
pub(super) fn publish_validation(
    flow: &mut Flow<'_, '_>,
    remote_name: &str,
    review: &PushReview,
    gates: &GateRun,
    capture: &Capture,
    staging: &Path,
) -> bool {
    let reports = staging.join(REPORTS_DIRECTORY);
    let staged = Staged::read(&reports, flow.bucket.authority());
    if let Some(reason) = withhold_reason(flow, review, gates, capture, staging, &staged) {
        return withhold(flow, reason);
    }
    let Some(first) = &review.first else {
        return withhold(flow, WithholdReason::NoReviewedComparison);
    };
    let Some(environment) = flow.session.environment() else {
        return withhold(flow, WithholdReason::UnsupportedOs);
    };
    let authority = flow.bucket.authority();
    if authority != Authority::Notes {
        if let Err(reason) = destination(review, first) {
            return withhold(flow, reason);
        }
        if !flow.bucket.activation().writes() {
            return withhold(flow, WithholdReason::ActivationRefused);
        }
    }
    let session = match capture {
        Capture::Bound { root, session } => {
            if let Some(problem) = capture::checkout_problem(flow, root, session) {
                flow.say(Diagnostic::Advisory(format!("The private worktree {} changed {problem}.", root.display())));
                return withhold(flow, WithholdReason::SnapshotChanged);
            }
            session.as_ref()
        }
        Capture::Unavailable { reason, .. } => {
            flow.say(Diagnostic::Advisory(format!("No capture: {reason}.")));
            return withhold(flow, WithholdReason::CaptureUnavailable);
        }
        Capture::Smoke => return withhold(flow, WithholdReason::NoReviewedComparison),
    };
    let head = short(review.head);

    // The staging directory dies with this process, so the reports move to
    // their durable home first and the receipt names that location; a receipt
    // is never written for reports that are not there.
    let root = match evidence_root(flow) {
        Ok(root) => root,
        Err(problem) => {
            flow.say(Diagnostic::Advisory(format!(
                "Could not retain the staged reports: {problem}; no receipt is published."
            )));
            withhold(flow, WithholdReason::ReportRetentionFailed);
            return false;
        }
    };
    let report_dir = root.join(review.head.to_string()).join(&environment);
    if let Err(error) = std::fs::create_dir_all(&report_dir).and_then(|()| copy_tree(&reports, &report_dir)) {
        flow.say(Diagnostic::Advisory(format!(
            "Could not retain the staged reports under {} ({error}); no receipt is published.",
            report_dir.display()
        )));
        withhold(flow, WithholdReason::ReportRetentionFailed);
        return false;
    }

    let run = Run { session, gates, reports: &reports };
    // No prior receipt is merged: the note is a collection of observations,
    // and `observation_notes.py` unions this run into it after fetching the
    // remote ref itself.
    let receipt = if staged.tests {
        match record_receipt(flow, review, first, &environment, &report_dir, &reports) {
            Ok(bytes) => Tests::Recorded(Receipt::new(bytes)),
            Err(detail) => {
                flow.say(Diagnostic::Advisory(format!(
                    "No validation receipt for {head}: record-cells refused the staged reports. {detail}"
                )));
                Tests::Refused
            }
        }
    } else {
        Tests::None
    };
    let publication = Publication { head, environment, report_dir, remote: remote_name };
    let validation = match (&receipt, staged.commands) {
        (Tests::Refused, false) => Validation::RecordFailed { report_dir: publication.report_dir },
        _ if authority == Authority::Notes => publish_note(flow, review, first, &receipt, publication, &run, staging),
        _ => stage_bundle(flow, first, &receipt, publication, &run, &root),
    };
    flow.report.outcome.validation = Some(validation);
    true
}

/// The `notes` publication: the receipt, the lints, or both, unioned into
/// the environment's Git note by `observation_notes.py`.
fn publish_note(
    flow: &mut Flow<'_, '_>, review: &PushReview, first: &FirstContext, tests: &Tests, publication: Publication<'_>,
    run: &Run<'_>, staging: &Path,
) -> Validation {
    let Publication { head, environment, report_dir, remote } = publication;
    let script = flow.session.root().join("scripts").join("ci").join("observation_notes.py");
    let checkout = flow.session.root().to_path_buf();
    let mut publish: Vec<OsString> = vec![
        script.into(),
        "publish-receipt".into(),
        "--plan".into(),
        first.raw_plan.clone().into(),
        "--head".into(),
        review.head.to_string().into(),
        "--environment".into(),
        environment.clone().into(),
        "--remote".into(),
        remote.into(),
    ];
    if let Tests::Recorded(receipt) = tests {
        let path = staging.join("receipt.json");
        if let Err(error) = std::fs::write(&path, &receipt.bytes) {
            flow.say(Diagnostic::Advisory(format!("No validation receipt for {head}: cannot write {}: {error}", path.display())));
            return Validation::RecordFailed { report_dir };
        }
        publish.extend(["--receipt".into(), path.into()]);
    }
    let lints = note_lints(flow, first, run, staging);
    if lints.is_none() && !matches!(tests, Tests::Recorded(_)) {
        return Validation::RecordFailed { report_dir };
    }
    let count = lints.as_ref().map_or(0, |(_, count)| *count);
    if let Some((path, _)) = lints {
        publish.extend(["--commands".into(), path.into()]);
    }
    let (what, cells) = tests.describe(count, &environment);
    let published = match flow.helper(&checkout, &publish) {
        Ok(_) => {
            flow.info(format!(
                "Published {what} for {head} (base {}). Reports retained under {}.",
                short(first.base),
                report_dir.display()
            ));
            Validation::Published { environment, cells, report_dir: report_dir.clone() }
        }
        // `observation_notes.py`'s status for "recorded locally, not pushed".
        Err(HelperError::Failed { code: Some(4), .. }) => {
            flow.say(Diagnostic::Advisory(format!(
                "Local evidence recorded but could not be published; CI will retain {environment}."
            )));
            Validation::RecordedLocally { environment, report_dir: report_dir.clone() }
        }
        Err(error) => {
            let detail = match error {
                HelperError::Interrupted(code) => format!("it was interrupted (exit {code})"),
                HelperError::Failed { detail, .. } => detail,
            };
            flow.say(Diagnostic::Advisory(format!(
                "No validation receipt for {head}: the observation could not be recorded. {detail}"
            )));
            Validation::PublishFailed { report_dir: report_dir.clone() }
        }
    };
    match tests {
        Tests::Refused => Validation::RecordFailed { report_dir },
        _ => published,
    }
}

/// The file `publish-receipt --commands` reads, a command record of each lint
/// the gates ran, and how many it holds; `None` when they recorded none. The
/// records are the ones a bundle would hold, a failed lint's included, and the same proof decides
/// them. One that cannot be built is reported, and costs only the lints.
fn note_lints(flow: &mut Flow<'_, '_>, first: &FirstContext, run: &Run<'_>, staging: &Path) -> Option<(PathBuf, usize)> {
    let recorded = lint_records(flow, first, run, &staging.join("lints")).and_then(|records| {
        if records.is_empty() {
            return Ok(None);
        }
        let list = Json::Array(records.iter().map(CommandRecord::to_json).collect());
        let path = staging.join("lints.json");
        std::fs::write(&path, evidence_client::canonical::canonical(&list))
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        Ok(Some((path, records.len())))
    });
    recorded.unwrap_or_else(|detail| {
        flow.say(Diagnostic::Advisory(format!("No lint is recorded, so CI runs them: {detail}")));
        None
    })
}

fn lint_records(flow: &mut Flow<'_, '_>, first: &FirstContext, run: &Run<'_>, scratch: &Path) -> Result<Vec<CommandRecord>, String> {
    let run_root = scratch.join("members");
    std::fs::create_dir_all(&run_root).map_err(|error| format!("cannot create {}: {error}", run_root.display()))?;
    let (mut commands, mut companions) = local_activities(flow, run, &run_root, ProofWrites::AttemptProof);
    commands.retain(|(gate, _)| gate == "lint");
    companions.retain(|companion| companion.gate == "lint");
    if commands.is_empty() {
        return Ok(Vec::new());
    }
    let commands: Vec<CommandCapture> = commands.into_iter().map(|(_, command)| command).collect();
    let request = command_request(first, run, run_root.clone(), commands.clone(), companions, ProofWrites::AttemptProof)?;
    // The bundle `finish` stages is discarded with the push's staging
    // directory: under `notes` nothing submits it.
    let mut finished = flow.bucket.finish(&mut *flow.session, &request, scratch).map_err(|error| error.to_string())?;
    commands
        .iter()
        .map(|command| {
            let value = load_strict(&command.observation, COMMAND_COLLECTION_SIZE_LIMIT).map_err(|problem| problem.to_string())?;
            let observation = CommandObservation::read(&value, "").map_err(|problems| problems_text("a command observation", &problems))?;
            let proof = finished.proofs.remove(observation.id()).ok_or_else(|| format!("{} got no proof", observation.id()))?;
            let body = observation.body();
            let cited = std::iter::once(&body.status.reference)
                .chain(body.completion.as_ref().map(|completion| &completion.reference))
                .chain(proof.coverage.references.iter().map(|reference| &reference.name));
            let members = cited
                .map(|name| {
                    std::fs::read_to_string(run_root.join(name)).map(|text| (name.clone(), text)).map_err(|error| format!("{name}: {error}"))
                })
                .collect::<Result<_, _>>()?;
            Ok(CommandRecord { observation, proof, members })
        })
        .collect()
}

/// The capture's finish of `commands` alone, recorded under the pushed
/// branch's scope, with the tools and build settings the gates recorded.
fn command_request(
    first: &FirstContext, run: &Run<'_>, run_root: PathBuf, commands: Vec<CommandCapture>, companions: Vec<CompanionOutcome>,
    writes: ProofWrites,
) -> Result<FinishRequest, String> {
    let (tools, build) = capture::build_facts(run.reports, run.session, writes)?;
    let context = bucket::context();
    Ok(FinishRequest {
        staging: run.session.staging().to_path_buf(),
        session: run.session.id().to_owned(),
        scope: Scope::Branch { digest: branch_digest(context.repository_id, &first.branch) },
        reference: format!("refs/heads/{}", first.branch),
        context,
        collection: None,
        commands,
        run_root,
        outcome: attempt_outcome(run.gates),
        tools,
        build,
        archive: None,
        companions,
        writes,
        // A hook run retries nothing: a same-head attempt stays unordered.
        retried: Vec::new(),
    })
}

/// An interrupted run never gets here: it is withheld first.
fn attempt_outcome(gates: &GateRun) -> AttemptOutcome {
    if gates.exit_code == Some(0) { AttemptOutcome::Completed } else { AttemptOutcome::Failed }
}

/// The version-2 receipt of the run staged under `reports`, recorded
/// in-process by the evidence client's recorder (the one `evidence-client
/// record-cells` runs) against HEAD's first context: its raw plan and base,
/// this environment, and `report_dir`, which already retains the reports.
fn record_receipt(
    flow: &mut Flow<'_, '_>, review: &PushReview, first: &FirstContext, environment: &str, report_dir: &Path,
    reports: &Path,
) -> Result<Vec<u8>, String> {
    use evidence_client::git_inputs::ObjectId as Commit;
    use evidence_client::qualification::{PLAN_SIZE_LIMIT, Plan};
    use evidence_client::recording::staged::{ReceiptContext, ReceiptHost, host_description};

    let path = &first.raw_plan;
    let bytes = std::fs::read(path).map_err(|error| format!("cannot read {}: {error}", path.display()))?;
    let value = load_strict(&bytes, PLAN_SIZE_LIMIT).map_err(|problem| format!("{}: {problem}", path.display()))?;
    let plan = Plan::from_value(&value, &path.display().to_string()).map_err(|error| error.to_string())?;
    let tree = flow.session.tree_of(review.head).map_err(|error| error.to_string())?;
    let (base, head, tree) = (Commit(first.base.to_string()), Commit(review.head.to_string()), Commit(tree.to_string()));
    let context = ReceiptContext {
        plan_value: &value,
        plan: &plan,
        environment,
        base: &base,
        head: &head,
        tree: &tree,
        completion: "complete",
    };
    let (os, kernel) = host_description();
    let host = ReceiptHost { os, kernel, report_dir: report_dir.display().to_string() };
    flow.bucket.hook_receipt(&mut *flow.session, &context, &host, reports).map_err(|error| error.to_string())
}

/// Why the bucket path has no verified destination for this run. A
/// pre-push run records the pushed branch's scope of this repository: a
/// push to `main` has no scope yet, because `origin/main` cannot reach the
/// head before the push lands, and a branch scope named `main` is not one.
fn destination(review: &PushReview, first: &FirstContext) -> Result<(), WithholdReason> {
    if first.event == super::TriggerEvent::Push || first.branch == "main" {
        return Err(WithholdReason::MainDestination);
    }
    if !review.this_repository || first.branch.is_empty() {
        return Err(WithholdReason::UnverifiedDestination);
    }
    Ok(())
}

/// The captured run a bundle records.
struct Run<'a> {
    session: &'a Session,
    gates: &'a GateRun,
    /// The staged reports, where the gates wrote their build facts.
    reports: &'a Path,
}

/// A validation receipt [`record_receipt`] wrote.
struct Receipt {
    bytes: Vec<u8>,
    /// `None` when its cells could not be counted.
    cells: Option<usize>,
}

impl Receipt {
    fn new(bytes: Vec<u8>) -> Self {
        let cells = serde_json::from_slice::<serde_json::Value>(&bytes)
            .ok()
            .and_then(|receipt| receipt.get("cells").and_then(|cells| cells.as_array()).map(Vec::len));
        Self { bytes, cells }
    }
}

/// The test half of a run. Its lints and checks are recorded whatever this
/// is: a receipt with no cell is invalid, so a run without one has none.
enum Tests {
    /// The gates staged no test report.
    None,
    /// They did, and it could not be recorded; the reason was printed.
    Refused,
    Recorded(Receipt),
}

impl Tests {
    /// What a publication holds, for a message, and its receipt's cells.
    /// Without a receipt that is its `commands` lints and checks, which name
    /// the environment they ran on and not a cell of it.
    fn describe(&self, commands: usize, environment: &str) -> (String, Option<usize>) {
        match self {
            Tests::Recorded(receipt) => {
                let count = receipt.cells.map_or_else(|| "the".to_owned(), |cells| cells.to_string());
                (format!("{count} {environment} cell(s) of evidence"), receipt.cells)
            }
            Tests::None | Tests::Refused => (format!("{commands} {environment} lint or check result(s)"), Some(0)),
        }
    }
}

/// Where a run's evidence goes and what its messages name.
struct Publication<'a> {
    head: String,
    environment: String,
    report_dir: PathBuf,
    remote: &'a str,
}

/// The `paused` and `r2` publication: the receipt becomes the version-3
/// collection `observation_notes.py` would have written, `capture::finish`
/// stages it with the run's lints and checks as a pending bundle in the
/// evidence directory, and, under `r2` only, the bundle is submitted to the
/// public Git inbox.
///
/// A bundle is published whole, so when its tests cannot be staged or made
/// public, the lints and checks go into a second bundle of their own. It holds
/// an empty collection and no test cell, and the result returned is still
/// that of the tests.
fn stage_bundle(
    flow: &mut Flow<'_, '_>, first: &FirstContext, tests: &Tests, publication: Publication<'_>, run: &Run<'_>, root: &Path,
) -> Validation {
    let Publication { head, report_dir, .. } = &publication;
    let failed = || Validation::RecordFailed { report_dir: report_dir.clone() };
    let projected_dir = report_dir.join("public");
    let receipt = match tests {
        Tests::Recorded(receipt) => Some((receipt, project_receipt(&receipt.bytes, report_dir, &projected_dir))),
        Tests::None | Tests::Refused => None,
    };
    let run_root = match &receipt {
        Some((_, Err(_))) => report_dir.clone(),
        _ => projected_dir,
    };
    let writes = flow.bucket.activation().proof_writes();
    let (commands, companions) = local_activities(flow, run, &run_root, writes);
    let count = commands.len();
    let commands = commands.into_iter().map(|(_, command)| command).collect();
    let request = match command_request(first, run, run_root, commands, companions, writes) {
        Ok(request) => request,
        Err(detail) => {
            unstaged(flow, head, &detail);
            return failed();
        }
    };
    let home = flow.session.home().unwrap_or_default();
    let test_result = match receipt {
        None if matches!(tests, Tests::Refused) => Some(failed()),
        None => None,
        Some((receipt, projected)) => {
            let finished = test_collection(first, &receipt.bytes, home, projected.as_ref().ok(), &request.run_root)
                .and_then(|collection| finish_bundle(flow, &FinishRequest { collection: Some(collection), ..request.clone() }, root));
            match finished {
                Ok(finished) => {
                    let public = projected.and_then(|(_, listings)| {
                        public_staging::save_listings(finished.bundle.path(), &listings).map_err(|error| error.to_string())
                    });
                    let complete = public.is_ok() || flow.bucket.authority() == Authority::Paused;
                    let result = deliver(flow, &finished.bundle, public, tests.describe(count, &publication.environment), &publication);
                    if complete {
                        return result;
                    }
                    Some(result)
                }
                Err(detail) => {
                    unstaged(flow, head, &detail);
                    Some(failed())
                }
            }
        }
    };
    let commands_result = if count == 0 {
        failed()
    } else {
        match finish_bundle(flow, &request, root) {
            Ok(finished) => {
                deliver(flow, &finished.bundle, Ok(()), Tests::None.describe(count, &publication.environment), &publication)
            }
            Err(detail) => {
                unstaged(flow, head, &detail);
                failed()
            }
        }
    };
    test_result.unwrap_or(commands_result)
}

fn unstaged(flow: &mut Flow<'_, '_>, head: &str, detail: &str) {
    flow.say(Diagnostic::Advisory(format!(
        "No validation receipt for {head}: the run could not be staged as a pending bundle. {detail}"
    )));
}

fn finish_bundle(flow: &mut Flow<'_, '_>, request: &FinishRequest, root: &Path) -> Result<Finished, String> {
    let finished = flow.bucket.finish(&mut *flow.session, request, root).map_err(|error| error.to_string())?;
    if finished.writes == ProofWrites::AttemptProof && !finished.unproved.is_empty() {
        flow.info(finished.unproved.iter().map(|line| format!("capture: unproved: {line}")).collect::<Vec<_>>().join("\n"));
    }
    Ok(finished)
}

/// Submits a staged bundle, or under `paused` keeps it. `public` says why it
/// cannot be made public, if it cannot; `what` is [`Tests::describe`]'s.
fn deliver(
    flow: &mut Flow<'_, '_>, bundle: &PendingBundle, public: Result<(), String>, what: (String, Option<usize>),
    publication: &Publication<'_>,
) -> Validation {
    let Publication { head, environment, report_dir, remote } = publication;
    let (what, cells) = what;
    let path = bundle.path().to_path_buf();
    let (environment, report_dir) = (environment.clone(), report_dir.clone());
    if flow.bucket.authority() == Authority::Paused {
        flow.say(Diagnostic::Advisory(format!(
            "Evidence publication is paused ({}): {what} for {head} are retained locally as pending bundle {} and are not uploaded. Reports retained under {}.",
            flow.bucket.source(),
            path.display(),
            report_dir.display()
        )));
        return Validation::Paused { environment, report_dir, bundle: path };
    }
    let published =
        public.and_then(|()| flow.bucket.publish(&mut *flow.session, remote, bundle).map_err(|error| error.to_string()));
    match published {
        Ok(locator) => {
            flow.info(format!("Submitted {what} for {head} at {locator}. Reports retained under {}.", report_dir.display()));
            Validation::Published { environment, cells, report_dir }
        }
        Err(error) => {
            flow.say(Diagnostic::Advisory(format!(
                "Local evidence retained as pending bundle {}. Inbox submission failed ({error}); CI will retain {environment}. Retry with `evidence-client inbox submit --bundle {}`.",
                path.display(),
                bundle.id()
            )));
            Validation::RecordedLocally { environment, report_dir }
        }
    }
}

/// The receipt and listings the inbox may publish, projected from the
/// retained reports into `public`.
fn project_receipt(receipt: &[u8], report_dir: &Path, public: &Path) -> Result<(Json, public_staging::PublicListings), String> {
    let parsed = parse_receipt(receipt, COLLECTION_SIZE_LIMIT).map_err(|problems| problems_text("the receipt", &problems))?;
    let projected = public_staging::project_hook(&parsed, report_dir, public).map_err(|error| error.to_string())?;
    place_listings(public, &projected.1)?;
    Ok(projected)
}

/// Copies each selected listing to the name `capture::finish` reads in the
/// run root, so a test observation's proof cites the listing the gates ran
/// with; `save_listings` keeps the bundle's own copy.
fn place_listings(run_root: &Path, listings: &public_staging::PublicListings) -> Result<(), String> {
    for (cell, bytes) in &listings.selected {
        let path = run_root.join(ProofFile::ExpectedListing.name(&cell.package, &cell.gate));
        std::fs::write(&path, bytes).map_err(|error| format!("{}: {error}", path.display()))?;
    }
    Ok(())
}

/// The version-3 collection of `receipt`, adapted exactly as
/// `observation_notes.py publish-receipt` adapts a hook receipt: from its
/// public projection in `run_root` when there is one, else from the retained
/// reports.
fn test_collection(
    first: &FirstContext, receipt: &[u8], home: PathBuf, projected: Option<&(Json, public_staging::PublicListings)>,
    run_root: &Path,
) -> Result<Vec<u8>, String> {
    let plan = std::fs::read(&first.raw_plan).map_err(|error| format!("cannot read {}: {error}", first.raw_plan.display()))?;
    let options = AdapterOptions { package_features: hook_features(&plan), ..AdapterOptions::default() };
    let adapted = match projected {
        Some((receipt, _)) => adapt_receipt_with(receipt, &public_staging::PublicReports(run_root.to_path_buf()), &options),
        None => {
            let parsed = parse_receipt(receipt, COLLECTION_SIZE_LIMIT).map_err(|problems| problems_text("the receipt", &problems))?;
            adapt_receipt_with(&parsed, &HostReportReader::new(home), &options)
        }
    };
    adapted
        .map(|adapted| adapted.canonical.into_bytes())
        .map_err(|problems| problems_text("the receipt's collection", &problems))
}

/// The lint and check commands and the companion suites the gates recorded
/// for the session's cells (`just ci-local`'s [`COMMANDS_DIRECTORY`] and
/// [`COMPANIONS_DIRECTORY`]), with every public member they cite written
/// into `run_root`. Each command comes with its gate, and its observation
/// names the capture session as its run. One that cannot be recorded is
/// reported and left out, so its cell stays unproved instead of the whole run
/// going unrecorded.
fn local_activities(
    flow: &mut Flow<'_, '_>, run: &Run<'_>, run_root: &Path, writes: ProofWrites,
) -> (Vec<(String, CommandCapture)>, Vec<CompanionOutcome>) {
    let place = |name: &str, bytes: &[u8]| -> Result<(), String> {
        let path = run_root.join(name);
        path.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&path, bytes))
            .map_err(|error| format!("{}: {error}", path.display()))
    };
    let mut commands = Vec::new();
    let mut companions = Vec::new();
    let mut problems = Vec::new();
    for cell in &run.session.document().cells {
        let label = format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
        let name = format!("{}-{}", cell.package, cell.gate);
        let results = run.reports.join(COMPANIONS_DIRECTORY).join(format!("{name}.json"));
        match evidence_client::recording::capture::staged_companions(run.session, cell, &results, run_root) {
            Ok(outcomes) => companions.extend(outcomes),
            Err(error) => problems.push(format!("the companion suites of {label}: {error}")),
        }
        let directory = run.reports.join(COMMANDS_DIRECTORY).join(&name);
        let Ok(status) = std::fs::read(directory.join("status.json")) else { continue };
        let completion = std::fs::read(directory.join("completion.json")).ok();
        let recorded = std::fs::read(directory.join("argv.json"))
            .map_err(|error| format!("its argv: {error}"))
            .and_then(|bytes| serde_json::from_slice::<Vec<String>>(&bytes).map_err(|error| format!("its argv: {error}")))
            .and_then(|argv| Ok((argv, capture::command_build(run.reports, run.session, writes, &cell.gate)?)))
            .and_then(|(argv, build)| {
                flow.bucket
                    .local_command(&mut *flow.session, run.session, cell, &status, completion.as_deref(), argv, Some(build))
                    .map_err(|error| error.to_string())
            })
            .and_then(|local| {
                for (member, bytes) in &local.members {
                    place(member, bytes)?;
                }
                Ok(local.capture)
            });
        match recorded {
            Ok(command) => commands.push((cell.gate.clone(), command)),
            Err(problem) => problems.push(format!("the {} of {label}: {problem}", cell.gate)),
        }
    }
    if !problems.is_empty() {
        flow.say(Diagnostic::Advisory(format!(
            "Some activities are not recorded, so their cells stay unproved: {}.",
            problems.join("; ")
        )));
    }
    (commands, companions)
}

/// `observation_notes.hook_features`: each package's plan `test_args`, the
/// feature arguments its hook-run cells ran with.
fn hook_features(plan: &[u8]) -> Vec<(String, String)> {
    let Ok(plan) = serde_json::from_slice::<serde_json::Value>(plan) else {
        return Vec::new();
    };
    plan.get("packages")
        .and_then(serde_json::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|package| {
            let name = package.get("package")?.as_str()?;
            let arguments = package.get("test_args").and_then(serde_json::Value::as_str).unwrap_or_default();
            Some((name.to_owned(), arguments.to_owned()))
        })
        .collect()
}

fn problems_text(what: &str, problems: &[evidence_client::canonical::Problem]) -> String {
    let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
    format!("{what} is invalid: {}", problems.join("; "))
}

/// The first reason the gate run is not exact-tree, complete-run evidence
/// of the outgoing HEAD, checked in the order a developer can act on.
fn withhold_reason(
    flow: &mut Flow<'_, '_>,
    review: &PushReview,
    gates: &GateRun,
    capture: &Capture,
    staging: &Path,
    staged: &Staged,
) -> Option<WithholdReason> {
    let reports = staging.join(REPORTS_DIRECTORY);
    if gates.interrupted || reports.join(INTERRUPTED_MARKER).exists() {
        return Some(WithholdReason::Interrupted);
    }
    if !review.pushes_head {
        return Some(WithholdReason::OutgoingHeadMissing);
    }
    if !gates.selection.is_empty() {
        return Some(WithholdReason::SelectionOverride);
    }
    if review.initial_dirty {
        return Some(WithholdReason::InitialDirty);
    }
    // A run in a private worktree never read the checkout, so a checkout
    // edited or moved meanwhile does not touch it; the worktree's own
    // checks follow in `publish_validation`.
    if capture.private_root().is_none() {
        if flow.session.head().map(|head| head.commit).ok() != Some(review.head) {
            return Some(WithholdReason::HeadChanged);
        }
        if flow.session.is_dirty().unwrap_or(true) {
            return Some(WithholdReason::FinalDirty);
        }
    }
    if gates.incomplete {
        return Some(WithholdReason::Incomplete);
    }
    if gates.plan_in.is_none() {
        return Some(WithholdReason::NoReviewedComparison);
    }
    if !nonempty(&staging.join(GATE_PLAN_FILE)) {
        return Some(WithholdReason::NoLocalPlan);
    }
    if !staged.tests && !staged.commands {
        return Some(WithholdReason::EmptyManifest);
    }
    None
}

/// What the gates staged that can be recorded. Each half is evidence without
/// the other.
struct Staged {
    /// A result a receipt records, or a manifest the recorder must refuse.
    tests: bool,
    /// A lint or check result of a gate the authority carries.
    commands: bool,
}

impl Staged {
    fn read(reports: &Path, authority: Authority) -> Self {
        let records = staged_records(reports);
        let tests = !matches!(records, Ok(records) if records.is_empty()) || staged_maintenance_result(reports);
        // The directories are `<package>-<gate>`; a Git note carries lints alone.
        let commands = std::fs::read_dir(reports.join(COMMANDS_DIRECTORY)).into_iter().flatten().flatten().any(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let carried = name.ends_with("-lint") || (authority != Authority::Notes && name.ends_with("-check"));
            carried && nonempty(&entry.path().join("status.json"))
        });
        Self { tests, commands }
    }
}

/// Whether the gates staged a maintenance attachment's case listing or case
/// results (`companions/<gate>/<package>/`) for a gate a receipt records: the
/// whole report of a companion-only cell, which runs no nextest and stages no
/// manifest record. A lint cell's attachment is no test result.
/// A listing without results is a run that proves nothing, recorded as such.
fn staged_maintenance_result(reports: &Path) -> bool {
    let Ok(gates) = std::fs::read_dir(reports.join(COMPANIONS_DIRECTORY)) else {
        return false;
    };
    let recordable = |gate: &std::fs::DirEntry| RECORDABLE_GATES.iter().any(|known| gate.file_name() == *known);
    gates.flatten().filter(|gate| recordable(gate) && gate.path().is_dir()).any(|gate| {
        std::fs::read_dir(gate.path())
            .into_iter()
            .flatten()
            .flatten()
            .any(|package| MAINTENANCE_FILES.iter().any(|file| nonempty(&package.path().join(file))))
    })
}

fn withhold(flow: &mut Flow<'_, '_>, reason: WithholdReason) -> bool {
    flow.say(Diagnostic::Withheld(reason));
    flow.report.outcome.validation = Some(Validation::Withheld(reason));
    true
}

fn nonempty(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.len() > 0)
}

/// `BISCUIT_CI_EVIDENCE_DIR`, else `<home>/.rusty-biscuit/ci-evidence`; a
/// relative root is taken against the invoking checkout.
fn evidence_root(flow: &mut Flow<'_, '_>) -> Result<PathBuf, String> {
    let root = match flow
        .session
        .variable(EVIDENCE_DIRECTORY_VARIABLE)
        .filter(|value| !value.is_empty())
    {
        Some(value) => PathBuf::from(value),
        None => flow
            .session
            .home()
            .ok_or_else(|| {
                format!("no home directory is known and {EVIDENCE_DIRECTORY_VARIABLE} is not set")
            })?
            .join(".rusty-biscuit")
            .join("ci-evidence"),
    };
    Ok(if root.is_absolute() {
        root
    } else {
        flow.session.root().join(root)
    })
}

/// Copies `source`'s contents over `destination`, keeping what is already
/// there: a retry's reports overlay the reports of reused cells.
fn copy_tree(source: &Path, destination: &Path) -> std::io::Result<()> {
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = destination.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            std::fs::create_dir_all(&target)?;
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}
