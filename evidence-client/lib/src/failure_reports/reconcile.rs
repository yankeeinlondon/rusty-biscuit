//! Reconciling the pinned tip's verified evidence into one report per
//! environment: [`EvidenceClient::evaluate_failure_report`].
//!
//! The rules (plan Rules 5–10) and the order they are applied in are in
//! `evidence-client/docs/failure-reports.md`. In short:
//!
//! 1. [`super::discovery`] finds the tip's attempts and plans and the earlier
//!    attempts within each plan's coverage boundary.
//! 2. Obligations are the union of every tip plan's canonical required
//!    cells and planned cells; inherited cells are proven only through the
//!    plan's cited, durable certification.
//! 3. `observe_cells` supplies the qualified observations of each plan;
//!    per-test and per-cell frontiers are computed over their union with
//!    `observation_supersedes`, the only ordering rule.
//! 4. Build rows of the run records give build findings and interruptions;
//!    record cell rows give coverage interruptions.
//! 5. Retained findings are carried forward, resolved, or left awaiting
//!    verification; nothing a scoped plan omits resolves anything. The run
//!    records an open build finding cites are reread by key even outside
//!    the boundary, as history that establishes nothing by itself.
//!
//! The whole round, including the recheck of every listing it used, runs
//! under a deadline; a listing that changed reruns the round, at most
//! [`ROUNDS`] times.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use crate::EvidenceClient;
use crate::anchors::{CitationUnverified, CitedCertification, CoverageCitation, ENVIRONMENTS_PATH, EnvironmentPolicy};
use crate::canonical::{Json, load_strict};
use crate::contracts::{FilterKind, TestFilter};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, Keys, Scope};
use crate::plan_contract::selectors::selects;
use crate::qualification::{
    ConsultedVersion, ObservedCells, QualifiedObservation, ReportingFacts, RetainedRecord, Source, VerificationRequest,
    VerifiedBytes, observation_supersedes,
};
use crate::run_records::contracts::{RECORD_MEMBER, REFERENCE_MEMBER, RecordBuildRow};
use crate::run_records::storage::{FinishedAttempt, StoredAttempt, read_attempt};
use crate::storage::ObjectKey;

use super::discovery::{AnchorRow, Attempt, ConsultedListing, Discovery, TipPlan, discover, unchanged};
use super::junit::{TestCase, TestOutcome, parse_nextest_report};
use super::model::{
    BuildIdentity, CoverageVerdict, Diagnostic, EnvironmentReport, EvidenceCitation, Finding, FindingKey, FindingKind,
    FindingStatus, LatestEvidence, ReportEnvironment, RunEvent, SlowMeasurement, ThresholdState, UnverifiedWork,
};
use super::threshold::{NEXTEST_CONFIG, is_slow, threshold_at};

/// The deadline of one evaluation round, recheck included.
pub const ROUND_DEADLINE: Duration = Duration::from_secs(5 * 60);
/// Complete rounds run before an evaluation whose inputs keep changing is
/// finished as incomplete.
pub const ROUNDS: u32 = 2;

/// A finding from an earlier evaluation (the delivery state), carried into
/// this one. It grants no coverage credit.
#[derive(Debug, Clone, PartialEq)]
pub struct RetainedFinding {
    pub environment: ReportEnvironment,
    pub finding: Finding,
    /// Where its evidence is stored, reread by point lookup even after the
    /// cell's inputs (and so its key) changed or the attempt left the
    /// current coverage boundary.
    pub sources: Vec<RetainedSource>,
}

/// One stored piece of evidence a retained finding came from.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetainedSource {
    /// A `main/` cell index key: test and cell findings.
    CellIndex(ObjectKey),
    /// A run attempt's `post-merge-record.json` member key
    /// (`rb/runs/<run_id>/<attempt>/…`) and the commit the attempt was
    /// admitted at, which locates the admitted-commit index entry the
    /// attempt is verified through: build findings.
    RunRecord { key: ObjectKey, head: ObjectId },
}

impl RetainedSource {
    /// The source a citation names, when its key is one a later evaluation
    /// can reread: a `main/` cell index, or a run record whose run, attempt,
    /// and admitted commit the citation also names.
    pub fn of_citation(citation: &EvidenceCitation, keys: &Keys) -> Option<Self> {
        let key = ObjectKey(citation.key.clone()?);
        if keys.parse_index(&key).is_some_and(|coordinates| coordinates.scope == Scope::Main) {
            return Some(Self::CellIndex(key));
        }
        let (run_id, attempt, member) = keys.parse_run_member(&key)?;
        (member == RECORD_MEMBER && citation.run_id == Some(run_id) && citation.attempt == Some(attempt))
            .then(|| citation.commit.clone())
            .flatten()
            .map(|head| Self::RunRecord { key, head })
    }

    /// The run, attempt, and admitted commit of a run-record source.
    fn run_attempt(&self, keys: &Keys) -> Option<(ObjectId, u64, u64)> {
        match self {
            Self::CellIndex(_) => None,
            Self::RunRecord { key, head } => keys.parse_run_member(key).map(|(run_id, attempt, _)| (head.clone(), run_id, attempt)),
        }
    }
}

/// What to reconcile.
#[derive(Debug, Clone, PartialEq)]
pub struct FailureReportRequest {
    /// The pinned `main` head.
    pub head: ObjectId,
    /// Each at most once; [`Self::new`] selects both.
    pub environments: Vec<ReportEnvironment>,
    pub retained: Vec<RetainedFinding>,
    /// Per round; [`ROUND_DEADLINE`] unless a caller (a test) sets another.
    pub round_deadline: Duration,
}

impl FailureReportRequest {
    /// Both environments, no retained findings, the standard deadline.
    pub fn new(head: ObjectId) -> Self {
        Self { head, environments: ReportEnvironment::ALL.to_vec(), retained: Vec::new(), round_deadline: ROUND_DEADLINE }
    }

    fn validate(&self, keys: &Keys) -> Result<(), EvidenceError> {
        if self.head.to_raw().is_none() || self.head.0.bytes().any(|byte| byte.is_ascii_uppercase()) {
            return Err(EvidenceError::InvalidInput(format!("the head {:?} is not a 40-digit lowercase commit ID", self.head.0)));
        }
        let unique: BTreeSet<_> = self.environments.iter().collect();
        if self.environments.is_empty() || unique.len() != self.environments.len() {
            return Err(EvidenceError::InvalidInput("name each report environment once, and at least one".to_owned()));
        }
        for retained in &self.retained {
            for source in &retained.sources {
                let problem = match source {
                    RetainedSource::CellIndex(key) => keys
                        .parse_index(key)
                        .is_none_or(|coordinates| coordinates.scope != Scope::Main)
                        .then(|| format!("{} is not a main/ cell index key", key.0)),
                    RetainedSource::RunRecord { key, head } => match keys.parse_run_member(key) {
                        Some((run_id, attempt, member)) if member == RECORD_MEMBER => {
                            keys.run_index(head, run_id, attempt, REFERENCE_MEMBER).err().map(|error| format!("{}: {error}", key.0))
                        }
                        _ => Some(format!("{} is not a run-record key of this repository", key.0)),
                    },
                };
                if let Some(problem) = problem {
                    return Err(EvidenceError::InvalidInput(format!("retained finding {}: {problem}", retained.finding.key.stable())));
                }
            }
        }
        Ok(())
    }
}

/// Every mutable input an evaluation consulted, with the version it saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReadSet {
    /// Cell indexes and legacy keys `observe_cells` read and rechecked,
    /// absent ones with no version, and the admitted-commit index entry
    /// (`ref.json`) of each run attempt reread for a retained finding outside
    /// the listed prefixes. Run-record members are bound by digest to their
    /// index entry, so only the entry is recorded: in [`Self::listings`] for
    /// a discovered attempt, here for a reread one.
    pub objects: Vec<ConsultedVersion>,
    /// Every admitted-commit index listing used, empty ones included.
    pub listings: Vec<ConsultedListing>,
}

impl ReadSet {
    /// Whether every consulted object still has the version it was read at
    /// (an absent one is still absent) and every listing lists the same
    /// objects and versions.
    ///
    /// # Errors
    ///
    /// `Unavailable` when an object or listing could not be read again.
    pub async fn unchanged(&self, store: &dyn crate::ObjectStore) -> Result<bool, EvidenceError> {
        for version in &self.objects {
            if store.head(&version.key).await?.map(|meta| meta.etag) != version.etag {
                return Ok(false);
            }
        }
        unchanged(store, &self.listings).await.map_err(EvidenceError::Unavailable)
    }
}

/// The reconciled result at one pinned head.
#[derive(Debug, Clone, PartialEq)]
pub struct FailureReportEvaluation {
    pub head: ObjectId,
    /// One per requested environment, in request order.
    pub reports: Vec<EnvironmentReport>,
    /// Discovery problems, attempts without a plan, and evaluation limits.
    pub events: Vec<RunEvent>,
    pub read_set: ReadSet,
    /// Whether discovery and every read completed in a stable round. An
    /// incomplete evaluation still reports its verified subset; each report
    /// carries its own incompleteness (an `incomplete` verdict and the
    /// interruptions as unverified work), which is what publication reads.
    pub complete: bool,
    pub rounds: u32,
}

impl EvidenceClient {
    /// Reconciles the verified evidence at `request.head` into one
    /// [`EnvironmentReport`] per environment. Read-only: nothing is written
    /// to the bucket, Git, or GitHub. See
    /// `evidence-client/docs/failure-reports.md`.
    ///
    /// # Errors
    ///
    /// `InvalidInput` for a malformed request or a head Git does not hold,
    /// before any bucket read. Storage problems are not errors: they make
    /// the evaluation incomplete and are named in its events.
    pub async fn evaluate_failure_report(&self, request: &FailureReportRequest) -> Result<FailureReportEvaluation, EvidenceError> {
        let keys = Keys::new(&self.context);
        request.validate(&keys)?;
        if self.services.git.commit_tree(&request.head).await?.is_none() {
            return Err(EvidenceError::InvalidInput(format!("the head {} is not a commit in this repository", request.head.0)));
        }
        let store = self.services.store.as_ref();
        let mut last = None;
        for round in 1..=ROUNDS {
            let attempt = tokio::time::timeout(request.round_deadline, async {
                let evaluation = self.reconcile_round(request, &keys).await;
                let stable = unchanged(store, &evaluation.read_set.listings).await;
                (evaluation, stable)
            })
            .await;
            match attempt {
                Err(_) => {
                    let threshold = ThresholdState::Unavailable {
                        location: NEXTEST_CONFIG.to_owned(),
                        reason: "not read: the evaluation round ran out of time".to_owned(),
                    };
                    let mut evaluation =
                        self.preserved(request, threshold, "the evaluation round ran out of time, so nothing was concluded about the evaluated head");
                    evaluation.rounds = round;
                    evaluation.events.push(RunEvent {
                        subject: "evaluation".to_owned(),
                        detail: format!(
                            "round {round} did not finish within its {} s deadline; nothing is concluded",
                            request.round_deadline.as_secs_f64()
                        ),
                        source: None,
                    });
                    return Ok(evaluation);
                }
                Ok((mut evaluation, Ok(true))) => {
                    evaluation.rounds = round;
                    return Ok(evaluation);
                }
                Ok((mut evaluation, Ok(false))) => {
                    evaluation.rounds = round;
                    last = Some(evaluation);
                }
                Ok((mut evaluation, Err(reason))) => {
                    evaluation.rounds = round;
                    mark_incomplete(&mut evaluation, format!("a listing could not be rechecked: {reason}"));
                    return Ok(evaluation);
                }
            }
        }
        let mut evaluation = last.expect("at least one round ran");
        mark_incomplete(
            &mut evaluation,
            format!("the admitted-commit index changed in each of {ROUNDS} rounds; the last round's verified subset is reported"),
        );
        Ok(evaluation)
    }

    /// Retained findings only, unchanged, every environment incomplete, with
    /// `reason` as its one unverified work item. Records no plan digest, which
    /// is what keeps these earlier decisions from opening a new report (see
    /// [`EnvironmentReport::established_active`]).
    fn preserved(&self, request: &FailureReportRequest, threshold: ThresholdState, reason: &str) -> FailureReportEvaluation {
        let reports = request
            .environments
            .iter()
            .map(|environment| {
                let findings = sorted(retained_of(request, *environment).map(|retained| retained.finding.clone()).collect());
                EnvironmentReport {
                    environment: *environment,
                    repository: self.context.full_name.clone(),
                    evaluated_head: request.head.clone(),
                    plan_digests: Vec::new(),
                    boundary: None,
                    threshold: threshold.clone(),
                    findings,
                    unverified: vec![UnverifiedWork {
                        subject: format!("{} coverage", environment.title()),
                        cells: Vec::new(),
                        reason: reason.to_owned(),
                        source: None,
                    }],
                    required_cells: 0,
                    proven_cells: 0,
                    accepted_gaps: 0,
                    verdict: CoverageVerdict::Incomplete,
                }
            })
            .collect();
        FailureReportEvaluation {
            head: request.head.clone(),
            reports,
            events: Vec::new(),
            read_set: ReadSet::default(),
            complete: false,
            rounds: 0,
        }
    }

    async fn reconcile_round(&self, request: &FailureReportRequest, keys: &Keys) -> FailureReportEvaluation {
        let store = self.services.store.as_ref();
        let git = self.services.git.as_ref();
        let head = &request.head;
        let discovery = discover(store, git, keys, head, &request.environments).await;
        let threshold = threshold(git, head).await;
        let mut events = discovery.events.clone();
        let mut complete = discovery.complete;
        let mut interruptions = discovery.interruptions.clone();

        if discovery.plans.is_empty() {
            events.push(RunEvent {
                subject: "evaluated head".to_owned(),
                detail: format!(
                    "no finished attempt admitted at {} carries a validated plan; nothing is concluded about it",
                    head.0
                ),
                source: None,
            });
            let mut evaluation =
                self.preserved(request, threshold, "no trustworthy plan was read for the evaluated head, so its coverage is unknown");
            evaluation.events = events;
            evaluation.read_set.listings = discovery.listings;
            return evaluation;
        }

        let mut retained_keys: Vec<ObjectKey> = Vec::new();
        for source in request.retained.iter().flat_map(|retained| &retained.sources) {
            if let RetainedSource::CellIndex(key) = source
                && !retained_keys.contains(key)
            {
                retained_keys.push(key.clone());
            }
        }
        let mut evidence = Evidence::default();
        let mut consulted: BTreeMap<ObjectKey, ConsultedVersion> = BTreeMap::new();
        for (index, plan) in discovery.plans.iter().enumerate() {
            let observed = match VerificationRequest::every_cell(self.context.clone(), Scope::Main, head.clone(), plan.plan.clone()) {
                Ok(verification) => self.observe_cells(&verification, if index == 0 { &retained_keys } else { &[] }).await,
                Err(error) => Err(error),
            };
            match observed {
                Ok(observed) => {
                    for read in &observed.result.consulted {
                        consulted.insert(read.key.clone(), read.clone());
                    }
                    evidence.absorb(observed);
                }
                Err(error) => {
                    complete = false;
                    let event = RunEvent {
                        subject: format!("plan {}", plan.digest),
                        detail: format!("its evidence could not be read: {error}"),
                        source: Some(EvidenceCitation {
                            run_id: Some(plan.run_id),
                            attempt: Some(plan.attempt),
                            digest: Some(plan.digest.clone()),
                            ..EvidenceCitation::default()
                        }),
                    };
                    interruptions.push(event.clone());
                    events.push(event);
                }
            }
        }
        let reread = self.reread(request, keys, &discovery, &mut consulted).await;
        // A cited record that cannot be reread interrupts the report of the
        // finding's environment only.
        let read_completely = complete;
        let reread_interruptions = reread.interruptions();
        for (_, event) in &reread_interruptions {
            complete = false;
            if !events.contains(event) {
                events.push(event.clone());
            }
        }
        let policies = policies(git, head).await;
        let mut reports = Vec::new();
        for environment in &request.environments {
            let mut builder = Builder {
                client: self,
                keys,
                head,
                environment: *environment,
                discovery: &discovery,
                evidence: &evidence,
                reread: &reread,
                threshold: &threshold,
                policies: &policies,
                order: Order { git, cache: BTreeMap::new() },
                parsed: BTreeMap::new(),
                findings: BTreeMap::new(),
                work: BTreeMap::new(),
            };
            let retained: Vec<&RetainedFinding> = retained_of(request, *environment).collect();
            let mut report = builder.build(&retained).await;
            if !read_completely {
                interrupted(&mut report, &interruptions);
            }
            let own: Vec<RunEvent> =
                reread_interruptions.iter().filter(|(at, _)| at == environment).map(|(_, event)| event.clone()).collect();
            if !own.is_empty() {
                interrupted(&mut report, &own);
            }
            reports.push(report);
        }
        FailureReportEvaluation {
            head: head.clone(),
            reports,
            events,
            read_set: ReadSet { objects: consulted.into_values().collect(), listings: discovery.listings.clone() },
            complete,
            rounds: 0,
        }
    }
}

impl EvidenceClient {
    /// Rereads, by point lookup, every run record an unresolved retained
    /// build finding cites that discovery did not find within the current
    /// boundary (plan Rule 7: "keeps reading older records cited by
    /// unresolved findings"). Each attempt is verified as discovery verifies
    /// one (`read_attempt`: bindings, digests, schemas), its admitted commit
    /// must be an ancestor of the evaluated head, and its record must carry
    /// this finding's compile failure for the finding's environment. Its
    /// index entry's version joins `consulted`, so publication rechecks it.
    async fn reread(
        &self,
        request: &FailureReportRequest,
        keys: &Keys,
        discovery: &Discovery,
        consulted: &mut BTreeMap<ObjectKey, ConsultedVersion>,
    ) -> Reread {
        let store = self.services.store.as_ref();
        let git = self.services.git.as_ref();
        let discovered: BTreeSet<(ObjectId, u64, u64)> =
            discovery.attempts.iter().map(|attempt| (attempt.head.clone(), attempt.run_id, attempt.attempt)).collect();
        let mut read: BTreeMap<(ObjectId, u64, u64), Result<Attempt, String>> = BTreeMap::new();
        let mut reread = Reread::default();
        for retained in &request.retained {
            let FindingKey::Build(identity) = &retained.finding.key else { continue };
            if matches!(retained.finding.status, FindingStatus::Resolved | FindingStatus::NoLongerApplicable) {
                continue;
            }
            let mut sources = Vec::new();
            for coordinates in retained.sources.iter().filter_map(|source| source.run_attempt(keys)) {
                if sources.iter().any(|source: &RereadSource| source.coordinates == coordinates) {
                    continue;
                }
                let outcome = if discovered.contains(&coordinates) {
                    RereadOutcome::Discovered
                } else {
                    let attempt = match read.get(&coordinates) {
                        Some(attempt) => attempt.clone(),
                        None => {
                            let attempt = self.reread_attempt(store, git, keys, &request.head, &coordinates, consulted).await;
                            read.insert(coordinates.clone(), attempt.clone());
                            attempt
                        }
                    };
                    match attempt {
                        Err(problem) => RereadOutcome::Unusable(problem),
                        Ok(attempt) => match applicable(&attempt, identity, retained.environment) {
                            Some(row) => RereadOutcome::Read { attempt, row: Box::new(row) },
                            None => RereadOutcome::Unusable(format!(
                                "its run record carries no compile failure of {} for {} on {} feeding {}",
                                identity.package,
                                identity.target,
                                identity.producer,
                                retained.environment.environment()
                            )),
                        },
                    }
                };
                sources.push(RereadSource { coordinates, outcome });
            }
            reread.findings.insert((retained.environment, retained.finding.key.clone()), sources);
        }
        reread
    }

    async fn reread_attempt(
        &self,
        store: &dyn crate::ObjectStore,
        git: &dyn GitObjects,
        keys: &Keys,
        tip: &ObjectId,
        (head, run_id, attempt): &(ObjectId, u64, u64),
        consulted: &mut BTreeMap<ObjectKey, ConsultedVersion>,
    ) -> Result<Attempt, String> {
        match git.is_ancestor(head, tip).await {
            Ok(Some(true)) => {}
            Ok(Some(false)) => return Err(format!("its admitted commit {} is not an ancestor of the evaluated head", head.0)),
            Ok(None) | Err(_) => return Err(format!("Git cannot tell whether its admitted commit {} is an ancestor of the evaluated head", head.0)),
        }
        let entry = keys.run_index(head, *run_id, *attempt, REFERENCE_MEMBER).map_err(|error| error.to_string())?;
        // The version is taken before the read, so a change in between
        // fails the publication recheck instead of passing it.
        let etag = store.head(&entry).await.map_err(|error| format!("{}: {error}", entry.0))?.map(|meta| meta.etag);
        consulted.insert(entry.clone(), ConsultedVersion { key: entry, etag });
        match read_attempt(store, keys, head, *run_id, *attempt).await {
            Ok(StoredAttempt::Finished(finished)) => {
                Ok(Attempt { head: head.clone(), run_id: *run_id, attempt: *attempt, stored: StoredAttempt::Finished(finished) })
            }
            Ok(StoredAttempt::Absent) => Err("its run records are no longer stored".to_owned()),
            Ok(StoredAttempt::Invalid(problems)) => Err(format!("its stored run records do not verify: {}", problems.join("; "))),
            Ok(StoredAttempt::Unfinished(unfinished)) => {
                Err(format!("ingestion did not finish its record set: {}", unfinished.problems.join("; ")))
            }
            Err(error) => Err(format!("its run records could not be read: {error}")),
        }
    }
}

/// The compile-failure row of `identity` feeding `environment` in a
/// finished attempt's record, if it carries one.
fn applicable(attempt: &Attempt, identity: &BuildIdentity, environment: ReportEnvironment) -> Option<RecordBuildRow> {
    let StoredAttempt::Finished(finished) = &attempt.stored else { return None };
    finished
        .record
        .builds_for(environment.environment())
        .find(|row| {
            row.producer == identity.producer
                && row.package == identity.package
                && row.target == identity.target
                && row.profile == identity.profile
                && row.compile_failure().is_some()
        })
        .cloned()
}

/// The run records retained build findings cite, reread outside discovery.
#[derive(Default)]
struct Reread {
    /// By `(environment, finding)`, each cited attempt once.
    findings: BTreeMap<(ReportEnvironment, FindingKey), Vec<RereadSource>>,
}

impl Reread {
    fn sources(&self, environment: ReportEnvironment, key: &FindingKey) -> &[RereadSource] {
        self.findings.get(&(environment, key.clone())).map_or(&[], Vec::as_slice)
    }

    /// One interruption per environment and cited attempt that could not be
    /// used, each once.
    fn interruptions(&self) -> Vec<(ReportEnvironment, RunEvent)> {
        let mut events: Vec<(ReportEnvironment, RunEvent)> = Vec::new();
        for ((environment, key), sources) in &self.findings {
            for source in sources {
                let RereadOutcome::Unusable(problem) = &source.outcome else { continue };
                let (head, run_id, attempt) = &source.coordinates;
                let event = RunEvent {
                    subject: format!("run {run_id} attempt {attempt}"),
                    detail: format!(
                        "the {} finding {} cites this attempt's run record, which could not be reread: {problem}",
                        environment.title(),
                        key.stable()
                    ),
                    source: Some(EvidenceCitation {
                        run_id: Some(*run_id),
                        attempt: Some(*attempt),
                        commit: Some(head.clone()),
                        ..EvidenceCitation::default()
                    }),
                };
                if !events.contains(&(*environment, event.clone())) {
                    events.push((*environment, event));
                }
            }
        }
        events
    }
}

struct RereadSource {
    /// `(admitted commit, run, attempt)`, which orders it against later
    /// builds whether or not it could be read.
    coordinates: (ObjectId, u64, u64),
    outcome: RereadOutcome,
}

enum RereadOutcome {
    /// Discovery found it in the current boundary; its rows are read there.
    Discovered,
    /// Verified, with the finding's compile-failure row. History and
    /// context only: it establishes nothing at the evaluated head.
    Read { attempt: Attempt, row: Box<RecordBuildRow> },
    /// Why it could not be used.
    Unusable(String),
}

fn retained_of(request: &FailureReportRequest, environment: ReportEnvironment) -> impl Iterator<Item = &RetainedFinding> {
    request.retained.iter().filter(move |retained| retained.environment == environment)
}

fn mark_incomplete(evaluation: &mut FailureReportEvaluation, detail: String) {
    evaluation.complete = false;
    let event = RunEvent { subject: "evaluation".to_owned(), detail, source: None };
    for report in &mut evaluation.reports {
        interrupted(report, std::slice::from_ref(&event));
    }
    evaluation.events.push(event);
}

/// Marks `report` incomplete and lists each interruption as unverified work,
/// so a published report, not only the run summary, names what was not read.
/// The report's findings are left as reconciled: nothing is resolved or
/// re-established by the interruption.
fn interrupted(report: &mut EnvironmentReport, interruptions: &[RunEvent]) {
    report.verdict = CoverageVerdict::Incomplete;
    for event in interruptions {
        let work = UnverifiedWork { subject: event.subject.clone(), cells: Vec::new(), reason: event.detail.clone(), source: event.source.clone() };
        if !report.unverified.contains(&work) {
            report.unverified.push(work);
        }
    }
}

fn sorted(mut findings: Vec<Finding>) -> Vec<Finding> {
    findings.sort_by(|left, right| (left.status, &left.key).cmp(&(right.status, &right.key)));
    findings
}

/// The slow threshold at `head`, read as a Git blob.
async fn threshold(git: &dyn GitObjects, head: &ObjectId) -> ThresholdState {
    let unavailable = |reason: String| ThresholdState::Unavailable { location: NEXTEST_CONFIG.to_owned(), reason };
    let entry = match git.tree_entry(head, NEXTEST_CONFIG).await {
        Ok(Some(entry)) if entry.kind == "blob" => entry,
        Ok(_) => return unavailable(format!("not a file at {}", head.0)),
        Err(error) => return unavailable(error.to_string()),
    };
    match git.blob(&entry.id).await {
        Ok(Some(bytes)) => match String::from_utf8(bytes) {
            Ok(text) => threshold_at(&text, entry.id, head.clone()),
            Err(_) => unavailable("not UTF-8 text".to_owned()),
        },
        Ok(None) => unavailable(format!("blob {} is not readable", entry.id.0)),
        Err(error) => unavailable(error.to_string()),
    }
}

/// The environment table at `head`, which a cited certification must bind.
async fn policies(git: &dyn GitObjects, head: &ObjectId) -> Result<Vec<EnvironmentPolicy>, String> {
    let entry = git
        .tree_entry(head, ENVIRONMENTS_PATH)
        .await
        .map_err(|error| error.to_string())?
        .filter(|entry| entry.kind == "blob")
        .ok_or_else(|| format!("{ENVIRONMENTS_PATH} is not a file at {}", head.0))?;
    let bytes = git
        .blob(&entry.id)
        .await
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("{ENVIRONMENTS_PATH}: blob {} is not readable", entry.id.0))?;
    EnvironmentPolicy::table(&bytes, &format!("{}:{ENVIRONMENTS_PATH}", head.0)).map_err(|error| error.to_string())
}

// --- evidence ------------------------------------------------------------------

/// The union of every plan's observations.
#[derive(Default)]
struct Evidence {
    /// Every qualified observation per cell, each identifier once.
    cells: BTreeMap<CellKey, Vec<QualifiedObservation>>,
    reports: BTreeMap<String, Vec<VerifiedBytes>>,
    listings: BTreeMap<String, VerifiedBytes>,
    retained: Vec<RetainedRecord>,
    /// The first reason of each cell decision that did not accept.
    reasons: BTreeMap<CellKey, String>,
}

impl Evidence {
    fn absorb(&mut self, observed: ObservedCells) {
        for (cell, observations) in observed.resolution.observations {
            let known = self.cells.entry(cell).or_default();
            for observation in observations.qualified {
                if !known.iter().any(|existing| existing.identifier == observation.identifier) {
                    known.push(observation);
                }
            }
        }
        for decision in observed.result.decisions {
            if let Some(reason) = decision.blocker.or_else(|| decision.reasons.into_iter().next()) {
                self.reasons.entry(decision.cell).or_insert(reason);
            }
        }
        self.reports.extend(observed.reports);
        self.listings.extend(observed.listings);
        self.retained.extend(observed.retained);
    }
}

/// What an observation's reports say.
#[derive(Debug, Clone)]
enum ReportRead {
    /// No verified report bytes are retained.
    Missing,
    /// A report did not read; nothing is concluded from it.
    Invalid(String),
    Cases(Vec<(TestCase, EvidenceCitation)>),
}

/// The verifier's ordering, cached.
struct Order<'a> {
    git: &'a dyn GitObjects,
    cache: BTreeMap<(String, String), bool>,
}

impl Order<'_> {
    /// Whether `newer` supersedes `older`. A question Git cannot answer
    /// orders nothing.
    async fn after(&mut self, newer: &QualifiedObservation, older: &QualifiedObservation) -> bool {
        if newer.identifier == older.identifier {
            return false;
        }
        let key = (newer.identifier.clone(), older.identifier.clone());
        if let Some(answer) = self.cache.get(&key) {
            return *answer;
        }
        let answer = observation_supersedes(newer, older, self.git).await.unwrap_or(false);
        self.cache.insert(key, answer);
        answer
    }

    /// The members nothing in `set` supersedes.
    async fn frontier<'o>(&mut self, set: &[&'o QualifiedObservation]) -> Vec<&'o QualifiedObservation> {
        let mut survivors = Vec::new();
        for candidate in set {
            let mut superseded = false;
            for other in set {
                if self.after(other, candidate).await {
                    superseded = true;
                    break;
                }
            }
            if !superseded {
                survivors.push(*candidate);
            }
        }
        survivors
    }

    /// The members that supersede nothing in `set`: the earliest, unordered
    /// among themselves.
    async fn earliest<'o>(&mut self, set: &[&'o QualifiedObservation]) -> Vec<&'o QualifiedObservation> {
        let mut earliest = Vec::new();
        for candidate in set {
            let mut later = false;
            for other in set {
                if self.after(candidate, other).await {
                    later = true;
                    break;
                }
            }
            if !later {
                earliest.push(*candidate);
            }
        }
        earliest
    }
}

fn observation_citation(observation: &QualifiedObservation) -> EvidenceCitation {
    EvidenceCitation {
        run_id: observation.hosted.as_ref().and_then(|hosted| hosted.run_id.parse().ok()),
        attempt: observation.hosted.as_ref().map(|hosted| hosted.attempt),
        job_id: None,
        commit: Some(observation.commit.clone()),
        observation: Some(observation.identifier.clone()),
        key: match &observation.source {
            Source::Record { index_key, .. } => Some(index_key.clone()),
            Source::Legacy { key } => Some(key.clone()),
            _ => None,
        },
        digest: None,
    }
}

fn coverage_text(observation: &QualifiedObservation) -> String {
    match (&observation.test_filter, observation.narrowed) {
        (Some(filter), _) => match filter.kind {
            FilterKind::TestInput => format!("narrowed to {}", filter.expression),
            FilterKind::TestCode => format!("narrowed to {} ({})", filter.expression, filter.kind.as_str()),
        },
        (None, true) => "narrowed (unreadable filter)".to_owned(),
        (None, false) => "whole tier".to_owned(),
    }
}

/// Whether a narrowing filter names `test` of `binary`: a union of exact
/// `test(=NAME)` terms, or an expression derived from a plan's selectors. Any
/// other expression names none.
pub(crate) fn filter_names(filter: &str, binary: &str, test: &str) -> bool {
    if selects(filter, binary, test) {
        return true;
    }
    filter.split('|').any(|term| term.trim().strip_prefix("test(=").and_then(|rest| rest.strip_suffix(')')) == Some(test))
}

/// The `{binary}::{test}` identities an expected listing names for
/// `package`; `Err` when the listing does not read.
fn listed_tests(bytes: &[u8], package: &str) -> Result<BTreeSet<String>, String> {
    let value = load_strict(bytes, 16 << 20).map_err(|problem| problem.to_string())?;
    let tests = value
        .as_object()
        .and_then(|root| root.get("packages"))
        .and_then(Json::as_object)
        .and_then(|packages| packages.get(package))
        .and_then(Json::as_object)
        .and_then(|listing| listing.get("tests"))
        .and_then(Json::as_array)
        .ok_or_else(|| format!("/packages/{package}/tests must be a list"))?;
    tests
        .iter()
        .enumerate()
        .map(|(index, test)| {
            test.as_str().map(str::to_owned).ok_or_else(|| format!("/packages/{package}/tests/{index} must be a string"))
        })
        .collect()
}

/// One test's state across the observations that cover it.
struct TestState<'o> {
    /// `(observation, case)` for each frontier member with an outcome.
    frontier: Vec<(&'o QualifiedObservation, Option<TestCase>)>,
    /// Every covering observation in which the test failed.
    failures: Vec<&'o QualifiedObservation>,
    /// `(observation, seconds, outcome)` of every completed measurement.
    measurements: Vec<(&'o QualifiedObservation, f64, TestOutcome)>,
}

struct Builder<'a> {
    client: &'a EvidenceClient,
    keys: &'a Keys,
    head: &'a ObjectId,
    environment: ReportEnvironment,
    discovery: &'a Discovery,
    evidence: &'a Evidence,
    reread: &'a Reread,
    threshold: &'a ThresholdState,
    policies: &'a Result<Vec<EnvironmentPolicy>, String>,
    order: Order<'a>,
    parsed: BTreeMap<String, ReportRead>,
    findings: BTreeMap<FindingKey, Finding>,
    work: BTreeMap<String, UnverifiedWork>,
}

/// What reconciliation owes one cell of the environment.
#[derive(Default)]
struct Obligation {
    required: bool,
    /// Each coverage that must be proven: `None` for the whole tier.
    coverages: BTreeSet<Option<TestFilter>>,
    accepted_gap: bool,
    /// Plans (by index) that inherit the cell.
    inherited: Vec<usize>,
}

fn cell_label(cell: &CellKey) -> String {
    format!("{} / {} / {}", cell.package, cell.environment, cell.gate)
}

impl<'a> Builder<'a> {
    fn env(&self) -> &'static str {
        self.environment.environment()
    }

    fn add_work(&mut self, subject: String, cells: Vec<CellKey>, reason: String, source: Option<EvidenceCitation>) {
        self.work.entry(subject.clone()).or_insert(UnverifiedWork { subject, cells, reason, source });
    }

    async fn build(&mut self, retained: &[&RetainedFinding]) -> EnvironmentReport {
        let obligations = self.obligations();
        let inherited_ok = self.inherited(&obligations).await;
        let proven_by_evidence = self.evidence_findings(retained).await;
        self.builds(retained).await;
        let row_reasons = self.record_rows();
        self.retained(retained).await;

        let mut required_cells = 0;
        let mut proven_cells = 0;
        let mut accepted_gaps = 0;
        for (cell, obligation) in &obligations {
            let proven = if obligation.accepted_gap {
                false
            } else if obligation.required && inherited_ok.contains(cell) && obligation.coverages.iter().all(Option::is_none) {
                true
            } else {
                !obligation.coverages.is_empty()
                    && obligation.coverages.iter().all(|coverage| proven_by_evidence.contains(&(cell.clone(), coverage.clone())))
            };
            if obligation.required {
                required_cells += 1;
                if obligation.accepted_gap {
                    accepted_gaps += 1;
                } else if proven {
                    proven_cells += 1;
                }
            }
            if proven || obligation.accepted_gap || self.has_open_finding(cell) {
                continue;
            }
            let (reason, source) = row_reasons
                .get(cell)
                .cloned()
                .or_else(|| self.evidence.reasons.get(cell).map(|reason| (format!("not proven: {reason}"), None)))
                .unwrap_or_else(|| ("not proven: no qualifying evidence was read".to_owned(), None));
            self.add_work(cell_label(cell), vec![cell.clone()], reason, source);
        }
        // Interruptions of cells no obligation names stay visible too.
        for (cell, (reason, source)) in row_reasons {
            if !obligations.contains_key(&cell) && !self.has_open_finding(&cell) {
                self.add_work(cell_label(&cell), vec![cell], reason, source);
            }
        }

        let findings = sorted(std::mem::take(&mut self.findings).into_values().collect());
        let unverified: Vec<UnverifiedWork> = std::mem::take(&mut self.work).into_values().collect();
        let active = findings.iter().any(|finding| finding.status.is_active());
        let green = required_cells > 0
            && proven_cells == required_cells
            && accepted_gaps == 0
            && unverified.is_empty()
            && findings.iter().all(|finding| finding.status != FindingStatus::Unverified)
            && matches!(self.threshold, ThresholdState::Known(_));
        let verdict = if active {
            CoverageVerdict::Active
        } else if green {
            CoverageVerdict::Green
        } else {
            CoverageVerdict::ScopeClear
        };
        let boundary = self
            .discovery
            .plans
            .iter()
            .find_map(|plan| AnchorRow::of(&plan.json, self.env()).ok().and_then(|row| row.boundary));
        EnvironmentReport {
            environment: self.environment,
            repository: self.client.context.full_name.clone(),
            evaluated_head: self.head.clone(),
            plan_digests: self.discovery.plans.iter().map(|plan| plan.digest.clone()).collect(),
            boundary,
            threshold: self.threshold.clone(),
            findings,
            unverified,
            required_cells,
            proven_cells,
            accepted_gaps,
            verdict,
        }
    }

    fn has_open_finding(&self, cell: &CellKey) -> bool {
        self.findings.values().any(|finding| {
            matches!(finding.status, FindingStatus::Failing | FindingStatus::Conflicting | FindingStatus::Unverified)
                && (finding.impacted_cells.contains(cell)
                    || matches!(&finding.key, FindingKey::Test { cell: key, .. } | FindingKey::Cell { cell: key } if key == cell))
        })
    }

    // --- obligations ---------------------------------------------------------

    fn obligations(&mut self) -> BTreeMap<CellKey, Obligation> {
        let env = self.env();
        let cell = |package: &str, gate: &str| CellKey { package: package.to_owned(), environment: env.to_owned(), gate: gate.to_owned() };
        let mut obligations: BTreeMap<CellKey, Obligation> = BTreeMap::new();
        let plans: &[TipPlan] = &self.discovery.plans;
        for (index, plan) in plans.iter().enumerate() {
            match AnchorRow::of(&plan.json, env) {
                Ok(row) => {
                    for (package, gate) in &row.required {
                        let obligation = obligations.entry(cell(package, gate)).or_default();
                        obligation.required = true;
                        if !row.inherited.contains(&(package.clone(), gate.clone())) {
                            obligation.coverages.insert(None);
                        }
                    }
                    for (package, gate) in &row.inherited {
                        let obligation = obligations.entry(cell(package, gate)).or_default();
                        obligation.required = true;
                        obligation.inherited.push(index);
                    }
                }
                Err(reason) => self.add_work(
                    format!("{} coverage of plan {}", self.environment.title(), plan.digest),
                    Vec::new(),
                    format!("the canonical required cells are unknown: {reason}"),
                    Some(EvidenceCitation { run_id: Some(plan.run_id), attempt: Some(plan.attempt), digest: Some(plan.digest.clone()), ..EvidenceCitation::default() }),
                ),
            }
            if let ReportingFacts::Known(reporting) = plan.plan.reporting() {
                for requirement in reporting.requirements().iter().filter(|row| row.cell.environment == env) {
                    let obligation = obligations.entry(requirement.cell.clone()).or_default();
                    obligation.required = true;
                    obligation.coverages.insert(requirement.coverage.test_filter.clone());
                    obligation.accepted_gap |= requirement.accepted_gap();
                }
            }
            for planned in plan.plan.cells().iter().filter(|planned| planned.cell.environment == env) {
                obligations.entry(planned.cell.clone()).or_default().coverages.insert(planned.test_filter.clone());
            }
            let raw_cells = plan.json.as_object().and_then(|root| root.get("cells")).and_then(Json::as_array);
            for raw in raw_cells.into_iter().flatten().filter_map(Json::as_object) {
                let text = |name: &str| raw.get(name).and_then(Json::as_str);
                if text("environment") == Some(env)
                    && text("state") == Some("accepted-gap")
                    && let (Some(package), Some(gate)) = (text("package"), text("gate"))
                {
                    obligations.entry(cell(package, gate)).or_default().accepted_gap = true;
                }
            }
        }
        obligations
    }

    /// The inherited cells a plan's cited certification verifiably covers.
    async fn inherited(&mut self, obligations: &BTreeMap<CellKey, Obligation>) -> BTreeSet<CellKey> {
        let env = self.env();
        let mut proven = BTreeSet::new();
        for (index, plan) in self.discovery.plans.iter().enumerate() {
            let cells: Vec<&CellKey> = obligations.iter().filter(|(_, obligation)| obligation.inherited.contains(&index)).map(|(cell, _)| cell).collect();
            if cells.is_empty() {
                continue;
            }
            let verdict: Result<BTreeSet<(String, String)>, String> = match CoverageCitation::from_plan(&plan.json, env) {
                Err(reason) => Err(reason),
                Ok(None) => Err("the plan inherits these cells but records no certification to inherit them from".to_owned()),
                Ok(Some(citation)) => match self.policies.as_ref().map(|table| table.iter().find(|policy| policy.name == env)) {
                    Err(reason) => Err(format!("the environment policy is unreadable: {reason}")),
                    Ok(None) => Err(format!("{ENVIRONMENTS_PATH} at the evaluated head has no {env} row")),
                    Ok(Some(policy)) => match self.client.cited_certification(&citation, policy, self.head).await {
                        CitedCertification::Verified(verified) => {
                            Ok(verified.covered_cells().iter().map(|cell| (cell.package.clone(), cell.gate.clone())).collect())
                        }
                        CitedCertification::Unverified(reason) => Err(format!("the cited certification is unverified: {}", describe_unverified(&reason))),
                        CitedCertification::Unavailable(reason) => Err(format!("the cited certification could not be read: {reason}")),
                    },
                },
            };
            let source = Some(EvidenceCitation { run_id: Some(plan.run_id), attempt: Some(plan.attempt), digest: Some(plan.digest.clone()), ..EvidenceCitation::default() });
            for cell in cells {
                match &verdict {
                    Ok(covered) if covered.contains(&(cell.package.clone(), cell.gate.clone())) => {
                        proven.insert(cell.clone());
                    }
                    Ok(_) => self.add_work(cell_label(cell), vec![cell.clone()], "inherited, but the cited certification does not cover it".to_owned(), source.clone()),
                    Err(reason) => self.add_work(cell_label(cell), vec![cell.clone()], format!("inherited coverage is unverified: {reason}"), source.clone()),
                }
            }
        }
        proven
    }

    // --- cell and test evidence ----------------------------------------------

    async fn read(&mut self, observation: &QualifiedObservation) -> ReportRead {
        if let Some(read) = self.parsed.get(&observation.identifier) {
            return read.clone();
        }
        let read = match self.evidence.reports.get(&observation.identifier) {
            None => ReportRead::Missing,
            Some(reports) if reports.is_empty() => ReportRead::Missing,
            Some(reports) => {
                let mut cases = Vec::new();
                let mut invalid = None;
                for report in reports {
                    let mut source = observation_citation(observation);
                    source.key = Some(report.key.0.clone());
                    source.digest = Some(biscuit_hash::sha256_hash_bytes(&report.bytes));
                    match parse_nextest_report(&report.bytes) {
                        Ok(parsed) => cases.extend(parsed.cases.into_iter().map(|case| (case, source.clone()))),
                        Err(error) => {
                            invalid = Some(format!("report {} ({}): {error}", report.reference, report.key.0));
                            break;
                        }
                    }
                }
                match invalid {
                    Some(reason) => ReportRead::Invalid(reason),
                    None => ReportRead::Cases(cases),
                }
            }
        };
        self.parsed.insert(observation.identifier.clone(), read.clone());
        read
    }

    fn observations(&self, cell: &CellKey) -> &'a [QualifiedObservation] {
        self.evidence.cells.get(cell).map_or(&[], Vec::as_slice)
    }

    /// The observations of `cell` with this coverage: the whole tier, or the
    /// whole tier plus those narrowed to exactly `filter`.
    fn group(&self, cell: &CellKey, filter: Option<&TestFilter>) -> Vec<&'a QualifiedObservation> {
        self.observations(cell)
            .iter()
            .filter(|observation| !observation.narrowed || (filter.is_some() && observation.test_filter.as_ref() == filter))
            .collect()
    }

    async fn test_state(&mut self, cell: &CellKey, binary: &str, name: &str) -> TestState<'a> {
        let mut outcomes: Vec<(&'a QualifiedObservation, Option<TestCase>)> = Vec::new();
        let mut failures = Vec::new();
        let mut measurements = Vec::new();
        for observation in self.observations(cell) {
            let covers = !observation.narrowed || observation.test_filter.as_ref().is_some_and(|filter| filter_names(&filter.expression, binary, name));
            if !covers {
                continue;
            }
            match self.read(observation).await {
                ReportRead::Cases(cases) => {
                    let Some((case, _)) = cases.into_iter().find(|(case, _)| case.binary == binary && case.name == name) else {
                        continue;
                    };
                    if case.outcome == TestOutcome::Failed {
                        failures.push(observation);
                    }
                    if let (Some(seconds), TestOutcome::Passed | TestOutcome::Failed) = (case.duration, case.outcome) {
                        measurements.push((observation, seconds, case.outcome));
                    }
                    if case.outcome != TestOutcome::Skipped {
                        outcomes.push((observation, Some(case)));
                    }
                }
                // A pass whose report is gone still passed every test it covers.
                ReportRead::Missing if observation.outcome == "pass" => outcomes.push((observation, None)),
                _ => {}
            }
        }
        let members: Vec<&QualifiedObservation> = outcomes.iter().map(|(observation, _)| *observation).collect();
        let survivors = self.order.frontier(&members).await;
        let frontier = outcomes.into_iter().filter(|(observation, _)| survivors.iter().any(|survivor| survivor.identifier == observation.identifier)).collect();
        TestState { frontier, failures, measurements }
    }

    fn case_failed(entry: &(&QualifiedObservation, Option<TestCase>)) -> bool {
        entry.1.as_ref().is_some_and(|case| case.outcome == TestOutcome::Failed)
    }

    /// Findings from the qualified observations; returns every proven
    /// `(cell, coverage)`.
    async fn evidence_findings(&mut self, retained: &[&RetainedFinding]) -> BTreeSet<(CellKey, Option<TestFilter>)> {
        let env = self.env();
        let cells: Vec<CellKey> = self.evidence.cells.keys().filter(|cell| cell.environment == env).cloned().collect();
        let mut proven = BTreeSet::new();
        for cell in cells {
            let observations = self.observations(&cell);
            let mut filters: BTreeSet<Option<TestFilter>> = BTreeSet::from([None]);
            filters.extend(observations.iter().filter(|observation| observation.narrowed).filter_map(|observation| observation.test_filter.clone().map(Some)));
            let mut tests: BTreeSet<(String, String)> = BTreeSet::new();
            for filter in &filters {
                let group = self.group(&cell, filter.as_ref());
                let frontier = self.order.frontier(&group).await;
                if !frontier.is_empty() && frontier.iter().all(|observation| observation.outcome == "pass") {
                    proven.insert((cell.clone(), filter.clone()));
                }
                let conflicting = frontier.iter().any(|observation| observation.outcome == "pass");
                for failure in frontier.iter().filter(|observation| observation.outcome != "pass") {
                    let read = self.read(failure).await;
                    let identified = matches!(&read, ReportRead::Cases(cases) if cases.iter().any(|(case, _)| case.outcome == TestOutcome::Failed));
                    if !identified {
                        let why = match &read {
                            ReportRead::Missing => "its report is not retained".to_owned(),
                            ReportRead::Invalid(reason) => format!("its report does not read ({reason})"),
                            ReportRead::Cases(_) => "its report names no failed test".to_owned(),
                        };
                        self.cell_finding(&cell, failure, conflicting, &why, &group).await;
                    }
                }
            }
            for observation in observations {
                match self.read(observation).await {
                    ReportRead::Cases(cases) => tests.extend(cases.into_iter().map(|(case, _)| (case.binary, case.name))),
                    ReportRead::Invalid(reason) if observation.outcome == "pass" => self.add_work(
                        format!("timings of {}", cell_label(&cell)),
                        vec![cell.clone()],
                        format!("a passing observation's report does not read, so its timings are unverified: {reason}"),
                        Some(observation_citation(observation)),
                    ),
                    _ => {}
                }
            }
            for retained in retained {
                if let FindingKey::Test { cell: key, binary, test, .. } = &retained.finding.key
                    && *key == cell
                {
                    tests.insert((binary.clone(), test.clone()));
                }
            }
            for (binary, name) in tests {
                let state = self.test_state(&cell, &binary, &name).await;
                self.test_findings(&cell, &binary, &name, &state, retained).await;
            }
        }
        proven
    }

    async fn cell_finding(&mut self, cell: &CellKey, failure: &QualifiedObservation, conflicting: bool, why: &str, group: &[&QualifiedObservation]) {
        let key = FindingKey::Cell { cell: cell.clone() };
        let failures: Vec<&QualifiedObservation> = group.iter().copied().filter(|observation| observation.outcome != "pass").collect();
        let earliest = self.order.earliest(&failures).await;
        let status = if conflicting { FindingStatus::Conflicting } else { FindingStatus::Failing };
        let reason = format!(
            "{} the cell failed, and the test is unknown: {why}",
            if conflicting { "unordered passing and failing evidence:" } else { "every surviving observation failed;" }
        );
        let finding = Finding {
            key: key.clone(),
            status,
            reason,
            impacted_cells: vec![cell.clone()],
            impacted_cells_omitted: 0,
            diagnostic: None,
            first_observed: earliest.iter().map(|observation| observation_citation(observation)).collect(),
            first_observed_gap: gap(&earliest),
            latest: Some(LatestEvidence {
                citation: observation_citation(failure),
                coverage: coverage_text(failure),
                decision: status.as_str().to_owned(),
            }),
            duration: None,
            resolved_by: Vec::new(),
            resolved_by_omitted: 0,
        };
        match self.findings.get_mut(&key) {
            Some(existing) if existing.status == FindingStatus::Failing && conflicting => *existing = finding,
            Some(_) => {}
            None => {
                self.findings.insert(key, finding);
            }
        }
    }

    async fn test_findings(&mut self, cell: &CellKey, binary: &str, name: &str, state: &TestState<'a>, retained: &[&RetainedFinding]) {
        let failing: Vec<_> = state.frontier.iter().filter(|entry| Self::case_failed(entry)).collect();
        let passing: Vec<&QualifiedObservation> = state.frontier.iter().filter(|entry| !Self::case_failed(entry)).map(|(observation, _)| *observation).collect();
        let slow_measurement = self.slow(cell, binary, name, state, retained).await;

        if let Some(latest) = failing.first() {
            let status = if passing.is_empty() { FindingStatus::Failing } else { FindingStatus::Conflicting };
            let earliest = self.order.earliest(&state.failures).await;
            let case = latest.1.as_ref().expect("a failing entry has its case");
            let diagnostic_source = match self.read(latest.0).await {
                ReportRead::Cases(cases) => cases.into_iter().find(|(found, _)| found.binary == binary && found.name == name).map(|(_, source)| source),
                _ => None,
            };
            let key = FindingKey::Test { cell: cell.clone(), kind: FindingKind::TestFailure, binary: binary.to_owned(), test: name.to_owned() };
            let duration = match (self.threshold, case.duration) {
                (ThresholdState::Known(threshold), Some(seconds)) if is_slow(seconds, threshold) => {
                    Some(SlowMeasurement { seconds, threshold: threshold.clone(), outcome: "failed".to_owned(), reclassified: None })
                }
                _ => None,
            };
            self.findings.insert(key.clone(), Finding {
                key,
                status,
                reason: if passing.is_empty() {
                    "every surviving observation that covers the test failed it".to_owned()
                } else {
                    "observations that cover the test pass and fail it, and nothing orders them".to_owned()
                },
                impacted_cells: vec![cell.clone()],
                impacted_cells_omitted: 0,
                diagnostic: Some(Diagnostic {
                    failure_class: Some("test-failure".to_owned()),
                    compiler_code: None,
                    text: case.failure.clone(),
                    source: diagnostic_source,
                }),
                first_observed: earliest.iter().map(|observation| observation_citation(observation)).collect(),
                first_observed_gap: gap(&earliest),
                latest: Some(LatestEvidence {
                    citation: observation_citation(latest.0),
                    coverage: coverage_text(latest.0),
                    decision: status.as_str().to_owned(),
                }),
                duration,
                resolved_by: Vec::new(),
                resolved_by_omitted: 0,
            });
        } else if !passing.is_empty() {
            let key = FindingKey::Test { cell: cell.clone(), kind: FindingKind::TestFailure, binary: binary.to_owned(), test: name.to_owned() };
            if let Some(previous) = retained.iter().find(|retained| retained.finding.key == key && retained.finding.status != FindingStatus::Resolved && retained.finding.status != FindingStatus::NoLongerApplicable) {
                let mut finding = previous.finding.clone();
                if let Some(held) = self.unordered_retained(cell, binary, name, &previous.finding, &passing).await {
                    finding.status = FindingStatus::Unverified;
                    finding.reason = format!("awaiting verification: {held}, and no current observation that passes the test is ordered after it");
                } else {
                    finding.status = FindingStatus::Resolved;
                    finding.reason = "a qualifying current observation that covers the test passes it".to_owned();
                    finding.resolved_by = passing.iter().map(|observation| observation.identifier.clone()).collect();
                    finding.resolved_by_omitted = 0;
                    finding.latest = Some(LatestEvidence {
                        citation: observation_citation(passing[0]),
                        coverage: coverage_text(passing[0]),
                        decision: "passed".to_owned(),
                    });
                }
                self.findings.insert(key, finding);
            }
        }
        if let Some(finding) = slow_measurement {
            self.findings.insert(finding.key.clone(), finding);
        }
    }

    /// Why a retained test finding cannot be cleared by `later`: an adverse
    /// observation it cites (its latest or first-observed evidence) whose
    /// case this evaluation cannot reread, and that no member of `later` is
    /// ordered after. An observation still in the collection is ordered by
    /// [`Order::after`]; one that left it only through its cited commit, by
    /// the same rule restricted to what a citation records: an explicit
    /// retry link at that commit, or strict descent from it. A cited
    /// observation whose report still names the test is already decided by
    /// the frontier and measurements, and a finding that cites no
    /// observation (an older state) holds nothing.
    async fn unordered_retained(&mut self, cell: &CellKey, binary: &str, name: &str, previous: &Finding, later: &[&'a QualifiedObservation]) -> Option<String> {
        let citations = previous.latest.iter().map(|latest| &latest.citation).chain(&previous.first_observed);
        let mut seen = BTreeSet::new();
        for citation in citations {
            let Some(id) = citation.observation.as_deref() else { continue };
            if !seen.insert(id) {
                continue;
            }
            let held = match self.observations(cell).iter().find(|observation| observation.identifier == id) {
                Some(observation) => {
                    let why = match self.read(observation).await {
                        ReportRead::Cases(cases) if cases.iter().any(|(case, _)| case.binary == binary && case.name == name) => continue,
                        ReportRead::Cases(_) => "no longer names the test",
                        ReportRead::Missing => "is not retained",
                        ReportRead::Invalid(_) => "does not read",
                    };
                    let mut ordered = false;
                    for newer in later {
                        if self.order.after(newer, observation).await {
                            ordered = true;
                            break;
                        }
                    }
                    (!ordered).then(|| format!("the report of observation {id} {why}"))
                }
                None => (!self.cited_superseded(citation, id, later).await)
                    .then(|| format!("observation {id} is no longer among the qualifying observations")),
            };
            if held.is_some() {
                return held;
            }
        }
        None
    }

    /// Whether a member of `later` is ordered after the cited observation
    /// `id`, which has left the collection: an explicit retry link at the
    /// cited commit, or strict descent from it. Without a cited commit,
    /// nothing is.
    async fn cited_superseded(&self, citation: &EvidenceCitation, id: &str, later: &[&QualifiedObservation]) -> bool {
        let Some(commit) = &citation.commit else { return false };
        for newer in later {
            let ordered = if newer.commit == *commit {
                newer.retries.iter().any(|retried| retried == id)
            } else {
                self.order.git.is_ancestor(commit, &newer.commit).await.ok().flatten() == Some(true)
            };
            if ordered {
                return true;
            }
        }
        false
    }

    /// Why a retained cell finding cannot be cleared by the passing
    /// whole-tier `frontier`: an observation it cites that has left the
    /// collection and that no frontier member is ordered after. A cited
    /// observation still in the collection is already decided by the
    /// frontier.
    async fn unordered_cell(&self, cell: &CellKey, previous: &Finding, frontier: &[&QualifiedObservation]) -> Option<String> {
        let citations = previous.latest.iter().map(|latest| &latest.citation).chain(&previous.first_observed);
        for citation in citations {
            let Some(id) = citation.observation.as_deref() else { continue };
            if self.observations(cell).iter().any(|observation| observation.identifier == id) {
                continue;
            }
            if !self.cited_superseded(citation, id, frontier).await {
                return Some(format!(
                    "observation {id} is no longer among the qualifying observations, and no current passing observation of the cell is ordered after it"
                ));
            }
        }
        None
    }

    /// The slow finding of one test, if the threshold is known and timing
    /// decides one.
    async fn slow(&mut self, cell: &CellKey, binary: &str, name: &str, state: &TestState<'a>, retained: &[&RetainedFinding]) -> Option<Finding> {
        let ThresholdState::Known(threshold) = self.threshold else { return None };
        let key = FindingKey::Test { cell: cell.clone(), kind: FindingKind::SlowTest, binary: binary.to_owned(), test: name.to_owned() };
        let previous = retained.iter().find(|retained| retained.finding.key == key).map(|retained| &retained.finding);
        let previous_threshold = previous.and_then(|finding| finding.duration.as_ref()).map(|duration| duration.threshold.seconds);
        let reclassified = previous_threshold
            .filter(|seconds| (seconds - threshold.seconds).abs() > f64::EPSILON)
            .map(|seconds| format!("the threshold changed from {seconds} s to {} s", threshold.seconds));
        let slow: Vec<_> = state.measurements.iter().filter(|(_, seconds, _)| is_slow(*seconds, threshold)).collect();
        let fast: Vec<_> = state.measurements.iter().filter(|(_, seconds, _)| !is_slow(*seconds, threshold)).collect();
        let mut open = Vec::new();
        for measurement in &slow {
            let mut cleared = false;
            for later in &fast {
                if self.order.after(later.0, measurement.0).await {
                    cleared = true;
                    break;
                }
            }
            if !cleared {
                open.push(*measurement);
            }
        }
        let measured = |(observation, seconds, outcome): &(&QualifiedObservation, f64, TestOutcome), reclassified: Option<String>| {
            (
                SlowMeasurement {
                    seconds: *seconds,
                    threshold: threshold.clone(),
                    outcome: if *outcome == TestOutcome::Failed { "failed" } else { "passed" }.to_owned(),
                    reclassified,
                },
                LatestEvidence { citation: observation_citation(observation), coverage: coverage_text(observation), decision: "measured".to_owned() },
            )
        };
        if let Some(longest) = open.iter().max_by(|left, right| left.1.total_cmp(&right.1)) {
            let slow_observations: Vec<&QualifiedObservation> = slow.iter().map(|(observation, _, _)| *observation).collect();
            let earliest = self.order.earliest(&slow_observations).await;
            let (duration, latest) = measured(longest, reclassified);
            let straddling = !fast.is_empty();
            return Some(Finding {
                key,
                status: FindingStatus::Slow,
                reason: format!(
                    "measured {} s, at or above the {} s threshold{}",
                    longest.1,
                    threshold.seconds,
                    if straddling { "; measurements below it exist, but none is ordered after this one" } else { "" }
                ),
                impacted_cells: vec![cell.clone()],
                impacted_cells_omitted: 0,
                diagnostic: None,
                first_observed: previous
                    .filter(|finding| !finding.first_observed.is_empty())
                    .map_or_else(|| earliest.iter().map(|observation| observation_citation(observation)).collect(), |finding| finding.first_observed.clone()),
                first_observed_gap: previous.map_or_else(|| gap(&earliest), |finding| finding.first_observed_gap.clone()),
                latest: Some(latest),
                duration: Some(duration),
                resolved_by: Vec::new(),
                resolved_by_omitted: 0,
            });
        }
        let previous = previous.filter(|finding| finding.status != FindingStatus::Resolved && finding.status != FindingStatus::NoLongerApplicable)?;
        let below = fast.iter().max_by(|left, right| left.1.total_cmp(&right.1))?;
        let mut finding = previous.clone();
        let later: Vec<&QualifiedObservation> = fast.iter().map(|(observation, _, _)| *observation).collect();
        if let Some(held) = self.unordered_retained(cell, binary, name, previous, &later).await {
            finding.status = FindingStatus::Unverified;
            finding.reason = format!(
                "awaiting verification: {held}, and no current measurement below the {} s threshold is ordered after it",
                threshold.seconds
            );
            return Some(finding);
        }
        let (duration, latest) = measured(below, reclassified.clone());
        finding.status = FindingStatus::Resolved;
        finding.reason = match &reclassified {
            Some(change) => format!("reclassified: {change}; the current measurement of {} s is below it", below.1),
            None => format!("a current measurement of {} s is below the {} s threshold", below.1, threshold.seconds),
        };
        finding.resolved_by = fast.iter().map(|(observation, _, _)| observation.identifier.clone()).collect();
        finding.resolved_by_omitted = 0;
        finding.duration = Some(duration);
        finding.latest = Some(latest);
        Some(finding)
    }

    // --- builds and run-record rows --------------------------------------------

    fn finished(&self) -> impl Iterator<Item = (&'a Attempt, &'a FinishedAttempt)> {
        self.discovery.attempts.iter().filter_map(|attempt| match &attempt.stored {
            StoredAttempt::Finished(finished) => Some((attempt, finished.as_ref())),
            _ => None,
        })
    }

    fn record_citation(&self, attempt: &Attempt, job_url: Option<&str>) -> EvidenceCitation {
        EvidenceCitation {
            run_id: Some(attempt.run_id),
            attempt: Some(attempt.attempt),
            job_id: job_url.and_then(|url| self.job_id(url, attempt.run_id)),
            commit: Some(attempt.head.clone()),
            observation: None,
            key: self.keys.run_member(attempt.run_id, attempt.attempt, crate::run_records::contracts::RECORD_MEMBER).ok().map(|key| key.0),
            digest: None,
        }
    }

    /// A job ID only from a job URL of this repository's own run.
    fn job_id(&self, url: &str, run_id: u64) -> Option<u64> {
        let prefix = format!("https://github.com/{}/actions/runs/{run_id}/job/", self.client.context.full_name);
        let job = url.strip_prefix(&prefix)?;
        (!job.is_empty() && job.bytes().all(|byte| byte.is_ascii_digit())).then(|| job.parse().ok()).flatten().filter(|id| *id > 0)
    }

    async fn build_after(&self, later: &Attempt, earlier: &Attempt) -> bool {
        self.ordered_after(later, (&earlier.head, earlier.run_id, earlier.attempt)).await
    }

    /// Whether `later` is ordered after the attempt `(head, run, attempt)`:
    /// a later attempt of the same run, or an attempt at a descendant commit.
    async fn ordered_after(&self, later: &Attempt, (head, run_id, attempt): (&ObjectId, u64, u64)) -> bool {
        if later.head == *head {
            return later.run_id == run_id && later.attempt > attempt;
        }
        self.order.git.is_ancestor(head, &later.head).await.ok().flatten() == Some(true)
    }

    async fn builds(&mut self, retained: &[&RetainedFinding]) {
        let env = self.env();
        let mut rows: BTreeMap<BuildIdentity, Vec<(&'a Attempt, &'a RecordBuildRow)>> = BTreeMap::new();
        for (attempt, finished) in self.finished() {
            for row in finished.record.builds_for(env) {
                let identity = BuildIdentity {
                    producer: row.producer.clone(),
                    package: row.package.clone(),
                    target: row.target.clone(),
                    profile: row.profile.clone(),
                    stage: "compile".to_owned(),
                };
                rows.entry(identity).or_default().push((attempt, row));
            }
        }
        for retained in retained {
            if let FindingKey::Build(identity) = &retained.finding.key {
                rows.entry(identity.clone()).or_default();
            }
        }
        for (identity, rows) in rows {
            let key = FindingKey::Build(identity.clone());
            let failures: Vec<_> = rows.iter().filter(|(_, row)| row.compile_failure().is_some()).collect();
            let proofs: Vec<_> = rows.iter().filter(|(_, row)| row.proves_build()).collect();
            let mut open = Vec::new();
            for failure in &failures {
                let mut superseded = false;
                for proof in &proofs {
                    if self.build_after(proof.0, failure.0).await {
                        superseded = true;
                        break;
                    }
                }
                if !superseded {
                    open.push(*failure);
                }
            }
            let mut earliest = Vec::new();
            for failure in &failures {
                let mut later = false;
                for other in &failures {
                    if !std::ptr::eq(*other, *failure) && self.build_after(failure.0, other.0).await {
                        later = true;
                        break;
                    }
                }
                if !later {
                    earliest.push(*failure);
                }
            }
            let impacted = |rows: &[&(&Attempt, &RecordBuildRow)]| -> Vec<CellKey> {
                let mut cells: BTreeSet<CellKey> = BTreeSet::new();
                for (_, row) in rows {
                    for cell in row.affected_cells.iter().filter(|cell| cell.environment == env) {
                        cells.insert(CellKey { package: cell.package.clone(), environment: cell.environment.clone(), gate: cell.gate.clone() });
                    }
                }
                cells.into_iter().collect()
            };
            let previous = retained.iter().find(|retained| retained.finding.key == key).map(|retained| &retained.finding);
            if let Some((attempt, row)) = open.iter().max_by_key(|(attempt, _)| attempt.head == *self.head) {
                let diagnostic = row.compile_failure().expect("an open failure is a compile failure");
                let source = self.record_citation(attempt, row.job_url.as_deref());
                let first_observed: Vec<EvidenceCitation> = earliest.iter().map(|(attempt, row)| self.record_citation(attempt, row.job_url.as_deref())).collect();
                self.findings.insert(key.clone(), Finding {
                    key,
                    status: FindingStatus::Failing,
                    reason: format!("{} failed to compile for {} on {}, and no later attempt built it", identity.package, identity.target, identity.producer),
                    impacted_cells: impacted(&open),
                    impacted_cells_omitted: 0,
                    diagnostic: Some(Diagnostic {
                        failure_class: Some(diagnostic.failure_class.clone()),
                        compiler_code: diagnostic.compiler_code.clone(),
                        text: diagnostic.text.clone(),
                        source: Some(source.clone()),
                    }),
                    first_observed: previous.filter(|finding| !finding.first_observed.is_empty()).map_or(first_observed, |finding| finding.first_observed.clone()),
                    first_observed_gap: previous.and_then(|finding| finding.first_observed_gap.clone()),
                    latest: Some(LatestEvidence { citation: source, coverage: "build".to_owned(), decision: "compile-failed".to_owned() }),
                    duration: None,
                    resolved_by: Vec::new(),
                    resolved_by_omitted: 0,
                });
                continue;
            }
            // A retained failure is resolved only by a proof ordered after
            // every attempt it cites, read or not; one that cites none (an
            // older state) by any proof, preferring the tip's.
            let cited = self.reread.sources(self.environment, &key);
            let mut later_proofs = Vec::new();
            for proof in &proofs {
                let mut after_all = true;
                for source in cited {
                    let (head, run_id, attempt) = &source.coordinates;
                    if !self.ordered_after(proof.0, (head, *run_id, *attempt)).await {
                        after_all = false;
                        break;
                    }
                }
                if after_all {
                    later_proofs.push(*proof);
                }
            }
            if let Some(previous) = previous.filter(|finding| !matches!(finding.status, FindingStatus::Resolved | FindingStatus::NoLongerApplicable))
                && let Some((attempt, row)) =
                    later_proofs.iter().find(|(attempt, _)| attempt.head == *self.head).or_else(|| later_proofs.first()).copied()
            {
                let mut finding = previous.clone();
                finding.status = FindingStatus::Resolved;
                finding.reason = format!("run {} attempt {} built it ({})", attempt.run_id, attempt.attempt, row.classification.as_ref().map_or("built", |row| row.outcome.as_str()));
                finding.resolved_by = vec![format!("run {} attempt {}", attempt.run_id, attempt.attempt)];
                finding.resolved_by_omitted = 0;
                finding.latest = Some(LatestEvidence {
                    citation: self.record_citation(attempt, row.job_url.as_deref()),
                    coverage: "build".to_owned(),
                    decision: "built".to_owned(),
                });
                self.findings.insert(key, finding);
                continue;
            }
            // Interruptions at the tip that nothing at the tip proved.
            let tip_proved = proofs.iter().any(|(attempt, _)| attempt.head == *self.head);
            for (attempt, row) in rows.iter().filter(|(attempt, row)| attempt.head == *self.head && row.interrupted()) {
                if tip_proved {
                    break;
                }
                let outcome = row.classification.as_ref().map_or_else(
                    || format!("a version-1 row with result {} proves no outcome", row.result.as_deref().unwrap_or("unknown")),
                    |classified| format!("outcome {}", classified.outcome),
                );
                self.add_work(
                    format!("build {} for {} on {}", identity.package, identity.target, identity.producer),
                    impacted(&[&(*attempt, *row)]),
                    format!("the build was interrupted ({outcome}); it is not a compile failure"),
                    Some(self.record_citation(attempt, row.job_url.as_deref())),
                );
            }
        }
    }

    /// Coverage interruptions from the tip attempts' record cell rows, by
    /// cell.
    fn record_rows(&self) -> BTreeMap<CellKey, (String, Option<EvidenceCitation>)> {
        let env = self.env();
        let mut reasons = BTreeMap::new();
        for (attempt, finished) in self.finished().filter(|(attempt, _)| attempt.head == *self.head) {
            for row in finished.record.cells.iter().filter(|row| row.cell.environment == env) {
                let cell = CellKey { package: row.cell.package.clone(), environment: row.cell.environment.clone(), gate: row.cell.gate.clone() };
                let claimed_failure = matches!(row.disposition.as_str(), "failed" | "conflict") && !self.evidence.cells.contains_key(&cell);
                if !(matches!(row.disposition.as_str(), "unproved" | "unavailable") || claimed_failure) {
                    continue;
                }
                let mut reason = format!("the run record reports {}", row.disposition);
                if let Some(class) = &row.failure_class {
                    reason.push_str(&format!(" ({class})"));
                }
                if claimed_failure {
                    reason.push_str(", but no qualifying observation of it could be read");
                }
                if let Some(detail) = &row.detail {
                    reason.push_str(&format!(": {detail}"));
                }
                reasons.entry(cell).or_insert((reason, Some(self.record_citation(attempt, row.job_url.as_deref()))));
            }
        }
        reasons
    }

    // --- retained findings ------------------------------------------------------

    async fn retained(&mut self, retained: &[&RetainedFinding]) {
        for retained in retained {
            let previous = &retained.finding;
            if let Some(current) = self.findings.get_mut(&previous.key) {
                if current.status.is_active() && !previous.first_observed.is_empty() {
                    current.first_observed = previous.first_observed.clone();
                    current.first_observed_gap = previous.first_observed_gap.clone();
                }
                continue;
            }
            if matches!(previous.status, FindingStatus::Resolved | FindingStatus::NoLongerApplicable) {
                self.findings.insert(previous.key.clone(), previous.clone());
                continue;
            }
            let mut held = None;
            let decided = match &previous.key {
                // Removal is a property of the test identity, so it decides
                // a slow finding exactly as it decides a failing one.
                FindingKey::Test { cell, binary, test, .. } => self.removed(cell, binary, test).await,
                FindingKey::Cell { cell } => {
                    let whole = self.group(cell, None);
                    let frontier = self.order.frontier(&whole).await;
                    if frontier.is_empty() || frontier.iter().any(|observation| observation.outcome != "pass") {
                        None
                    } else if let Some(why) = self.unordered_cell(cell, previous, &frontier).await {
                        held = Some(why);
                        None
                    } else {
                        Some((
                            FindingStatus::Resolved,
                            "a qualifying whole-tier observation of the cell passes".to_owned(),
                            frontier.iter().map(|observation| observation.identifier.clone()).collect(),
                        ))
                    }
                }
                FindingKey::Build(_) => self.build_removed(previous),
            };
            let mut finding = previous.clone();
            match decided {
                Some((status, reason, resolved_by)) => {
                    finding.status = status;
                    finding.reason = reason;
                    finding.resolved_by = resolved_by;
                    finding.resolved_by_omitted = 0;
                }
                None => {
                    finding.status = FindingStatus::Unverified;
                    finding.reason = format!("awaiting verification: {}", held.unwrap_or_else(|| self.awaiting(previous)));
                    if finding.diagnostic.is_none() {
                        finding.diagnostic = self.reread_diagnostic(previous);
                    }
                }
            }
            self.findings.insert(previous.key.clone(), finding);
        }
    }

    fn awaiting(&self, finding: &Finding) -> String {
        let cell = match &finding.key {
            FindingKey::Test { cell, .. } | FindingKey::Cell { cell } => Some(cell),
            FindingKey::Build(_) => return self.awaiting_build(finding),
        };
        if let (FindingKey::Test { kind: FindingKind::SlowTest, .. }, ThresholdState::Unavailable { location, reason }) = (&finding.key, self.threshold) {
            return format!("the slow threshold is unavailable at {location} ({reason})");
        }
        let gone = self
            .evidence
            .retained
            .iter()
            .filter(|record| finding.latest.as_ref().and_then(|latest| latest.citation.key.as_deref()) == Some(record.index.0.as_str()))
            .flat_map(|record| record.problems.iter())
            .next();
        match (cell, gone) {
            (_, Some(problem)) => format!("no current qualifying evidence decides it, and its original record reports: {problem}"),
            (Some(cell), None) if !self.evidence.cells.contains_key(cell) => "no applicable current evidence covers it".to_owned(),
            _ => "no comparable current evidence decides it".to_owned(),
        }
    }

    /// Why a retained build stays unverified: what its cited run records
    /// say, and that none of them is current evidence.
    fn awaiting_build(&self, finding: &Finding) -> String {
        let sources = self.reread.sources(self.environment, &finding.key);
        let mut reason = if let Some(problem) = sources.iter().find_map(|source| match &source.outcome {
            RereadOutcome::Unusable(problem) => Some(format!("run {} attempt {}: {problem}", source.coordinates.1, source.coordinates.2)),
            _ => None,
        }) {
            format!("no later attempt within the current coverage boundary built it, and its original run record could not be reread ({problem})")
        } else if let Some((run_id, attempt)) = sources.iter().find_map(|source| match &source.outcome {
            RereadOutcome::Read { attempt, .. } => Some((attempt.run_id, attempt.attempt)),
            _ => None,
        }) {
            format!(
                "no attempt within the current coverage boundary built or failed it; its original run record (run {run_id} attempt {attempt}) was reread and still reports the compile failure, which is history, not evidence at the evaluated head"
            )
        } else {
            "no comparable current evidence decides it".to_owned()
        };
        if finding.impacted_cells_omitted > 0 && self.listed_consumers_unrequired(finding) {
            reason.push_str(&format!(
                "; removal is not proven, because {} of its impacted cells were not retained",
                finding.impacted_cells_omitted
            ));
        }
        reason
    }

    /// The diagnostic of the newest compile failure a reread run record of
    /// `finding` carries; delivery state stores no diagnostic text.
    fn reread_diagnostic(&self, finding: &Finding) -> Option<Diagnostic> {
        let latest = finding.latest.as_ref().and_then(|latest| latest.citation.run_id.zip(latest.citation.attempt));
        let read: Vec<(&Attempt, &RecordBuildRow)> = self
            .reread
            .sources(self.environment, &finding.key)
            .iter()
            .filter_map(|source| match &source.outcome {
                RereadOutcome::Read { attempt, row } => Some((attempt, row.as_ref())),
                _ => None,
            })
            .collect();
        let (attempt, row) = read.iter().find(|(attempt, _)| Some((attempt.run_id, attempt.attempt)) == latest).or_else(|| read.first())?;
        let diagnostic = row.compile_failure()?;
        Some(Diagnostic {
            failure_class: Some(diagnostic.failure_class.clone()),
            compiler_code: diagnostic.compiler_code.clone(),
            text: diagnostic.text.clone(),
            source: Some(self.record_citation(attempt, row.job_url.as_deref())),
        })
    }

    /// A retained test finding, failing or slow, the current whole tier
    /// proves removed.
    async fn removed(&mut self, cell: &CellKey, binary: &str, test: &str) -> Option<(FindingStatus, String, Vec<String>)> {
        let whole = self.group(cell, None);
        let frontier = self.order.frontier(&whole).await;
        if frontier.is_empty() || frontier.iter().any(|observation| observation.outcome != "pass") {
            return None;
        }
        let identity = format!("{binary}::{test}");
        let mut by = Vec::new();
        for observation in &frontier {
            let listing = self.evidence.listings.get(&observation.identifier)?;
            let listed = listed_tests(&listing.bytes, &cell.package).ok()?;
            if listed.contains(&identity) {
                return None;
            }
            by.push(observation.identifier.clone());
        }
        Some((FindingStatus::NoLongerApplicable, "the verified whole-tier expected listing no longer names the test".to_owned(), by))
    }

    /// A retained build every one of whose consumer cells canonical
    /// coverage no longer requires. A list truncated by delivery state
    /// proves nothing about the cells it dropped, so it never proves removal.
    fn build_removed(&self, finding: &Finding) -> Option<(FindingStatus, String, Vec<String>)> {
        if finding.impacted_cells_omitted > 0 || !self.listed_consumers_unrequired(finding) {
            return None;
        }
        Some((
            FindingStatus::NoLongerApplicable,
            "canonical coverage no longer requires any cell that consumed this build".to_owned(),
            Vec::new(),
        ))
    }
}

impl Builder<'_> {
    /// Whether every plan reads and requires none of the impacted cells the
    /// finding lists (false for an empty list).
    fn listed_consumers_unrequired(&self, finding: &Finding) -> bool {
        if finding.impacted_cells.is_empty() {
            return false;
        }
        self.discovery.plans.iter().all(|plan| {
            AnchorRow::of(&plan.json, self.env()).is_ok_and(|row| {
                !finding.impacted_cells.iter().any(|cell| row.required.contains(&(cell.package.clone(), cell.gate.clone())))
            })
        })
    }
}

/// Why the earliest observations may not be the first.
fn gap(earliest: &[&QualifiedObservation]) -> Option<String> {
    earliest.iter().any(|observation| observation.origin == "prior-local").then(|| {
        "the earliest observation qualified through equal inputs at an earlier commit; earlier attempts may have been removed by retention".to_owned()
    })
}

fn describe_unverified(reason: &CitationUnverified) -> String {
    match reason {
        CitationUnverified::Absent => "no durable certification and no anchor pointer is stored".to_owned(),
        CitationUnverified::Moved { current_certification_sha256, .. } => format!(
            "the anchor pointer has moved to certification {current_certification_sha256}, and no durable copy of the cited one is stored"
        ),
        CitationUnverified::DigestMismatch => "the stored bytes are not the cited certification".to_owned(),
        CitationUnverified::Invalid(detail) => format!("it does not validate: {detail}"),
        CitationUnverified::Binding(problems) => format!("it does not bind to the environment: {}", problems.join("; ")),
        CitationUnverified::NotCertified => "it is not a passing certification".to_owned(),
        CitationUnverified::PlanMissing => "its plan is not stored".to_owned(),
        CitationUnverified::PlanMismatch => "its plan is not the one it certified".to_owned(),
        CitationUnverified::NotAncestor { certified } => format!("the certified head {} is not an ancestor of the evaluated head", certified.0),
        CitationUnverified::AncestryUnknown { certified } => format!("Git cannot tell whether {} is an ancestor of the evaluated head", certified.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_contract::selectors::{Selector, selector_filter};

    #[test]
    fn a_narrowing_covers_only_the_tests_either_filter_form_names() {
        let derived = selector_filter(&[Selector::family("a::l2", "cases"), Selector::exact("a::l2", "one")]);
        for (filter, binary, test, covered) in [
            ("test(=one) | test(=two)", "a::l1", "two", true),
            ("test(=one) | test(=two)", "a::l1", "three", false),
            (derived.as_str(), "a::l2", "one", true),
            (derived.as_str(), "a::l2", "cases::case_1", true),
            (derived.as_str(), "a::l1", "one", false),
            (derived.as_str(), "a::l2", "two", false),
            // What it selects is unknown, so it covers no test's failure.
            ("test(/one/)", "a::l1", "one", false),
        ] {
            assert_eq!(filter_names(filter, binary, test), covered, "{filter}: {binary} {test}");
        }
    }
}
