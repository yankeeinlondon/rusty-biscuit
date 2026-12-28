//! Whether recorded observations satisfy a planned cell: ancestry, retries,
//! input equivalence, and the per-cell decision projections.
//!
//! [`decide`] is the storage-independent entry point: given a
//! [`VerificationRequest`], the candidate documents a caller found, Git, and
//! report availability, it returns exactly one [`CellDecision`] per
//! requested cell. `EvidenceClient::evaluate` finds the candidates in R2
//! and calls it. See `evidence-client/docs/qualification.md`.

mod advisory;
mod commands;
mod decision;
mod execution;
mod inbox;

mod lineage;
mod lookup;
pub mod maintenance;
mod plan;
mod resolve;

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{Json, Object};
use crate::contracts::{CommandGroup, CommandRecord, ExecutionMode, spell};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::{CellKey, RepositoryContext, Scope};
use crate::storage::{ETag, ObjectKey};

pub use advisory::{ADVISORY_KIND, ADVISORY_SCHEMA_VERSION, Advisory, AdvisoryBinding, advisory_document};
pub use commands::{CommandArtifacts, CommandDecision, CommandPolicy, resolve_command_proofs};
pub use decision::{
    DECISION_SCHEMA_VERSION, DecisionBinding, accepted_json, accepted_text, blocked_json, blocking_evidence_json, decision_document,
    rejections_file_text, rejections_json,
};
pub use inbox::{InboxReader, InboxRefVersion, InboxRound, InboxSnapshot, VerifiedInbox, persist_inbox};

pub(crate) use lineage::with_retry_of;
pub use lineage::{merge_observations, retry_predecessor};
pub(crate) use lineage::HostedRun;
pub use lookup::{FRESHNESS_ROUNDS, ObservedCells, RetainedRecord, VerifiedBytes, evaluate_sources, input_descriptors};
pub(crate) use lookup::{evaluate, observe};
use execution::ARCHIVE_PATH_GUARD;
pub(crate) use execution::feature_list;
pub use maintenance::{MAINTENANCE_IDENTITY_DOMAIN, maintenance_gate_identity};
pub use plan::{
    MaintenanceAttachment, PLAN_SIZE_LIMIT, Plan, PlanGeneration, PlannedBuild, PlannedCell, PlannedCompanion, ReportingFacts,
};
pub use plan::environment::ExecutionContract;
pub use plan::reporting::{
    Coverage, CoverageGap, CoverageMode, FreshOutputGuard, Reporting, ReportingEnvironment, Requirement,
};
pub use resolve::{
    AcceptedEvidence, Availability, BlockingEvidence, BlockingKind, Candidate, CandidateDocument, CellObservations,
    EvidenceReference, HostedAttempt, ProofFile, QualifiedObservation, Rejection, Resolution, Retained, Source,
    UNRECORDED_MEASUREMENT, observation_refusal, observation_supersedes, read_at_own_revision, resolve,
};

/// What to evaluate: a validated plan, the cells of it to decide, and the
/// explicit repository, head, and reader scope. Nothing is inferred from the
/// current directory.
#[derive(Debug, Clone)]
pub struct VerificationRequest {
    context: RepositoryContext,
    scope: Scope,
    head: ObjectId,
    plan: Plan,
    cells: Vec<CellKey>,
}

impl VerificationRequest {
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] when `head` is not 40 lowercase hex
    /// digits, a branch scope's digest is not 64, a requested cell is not a
    /// plan cell, or a cell is requested twice. An empty `cells` is valid
    /// and evaluates to nothing.
    pub fn new(
        context: RepositoryContext,
        scope: Scope,
        head: ObjectId,
        plan: Plan,
        cells: Vec<CellKey>,
    ) -> Result<Self, EvidenceError> {
        if head.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput(format!(
                "the head {:?} is not a 40-digit lowercase commit ID",
                head.0
            )));
        }
        if let Scope::Branch { digest } = &scope
            && !(digest.len() == 64 && digest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
        {
            return Err(EvidenceError::InvalidInput(format!(
                "the branch digest {digest:?} is not 64 lowercase hex digits"
            )));
        }
        let mut seen = BTreeSet::new();
        for cell in &cells {
            if plan.cell(cell).is_none() {
                return Err(EvidenceError::InvalidInput(format!(
                    "the requested cell {}/{}/{} is not a cell of the plan",
                    cell.package, cell.environment, cell.gate
                )));
            }
            if !seen.insert(cell) {
                return Err(EvidenceError::InvalidInput(format!(
                    "the cell {}/{}/{} is requested twice",
                    cell.package, cell.environment, cell.gate
                )));
            }
        }
        Ok(Self {
            context,
            scope,
            head,
            plan,
            cells,
        })
    }

    /// A request from plan bytes; `source` names them in an error.
    ///
    /// # Errors
    ///
    /// As [`Plan::from_bytes`] and [`Self::new`].
    pub fn from_plan_bytes(
        context: RepositoryContext,
        scope: Scope,
        head: ObjectId,
        plan: &[u8],
        source: &str,
        cells: Vec<CellKey>,
    ) -> Result<Self, EvidenceError> {
        Self::new(context, scope, head, Plan::from_bytes(plan, source)?, cells)
    }

    /// A request for every cell of `plan`, in plan order.
    ///
    /// # Errors
    ///
    /// As [`Self::new`].
    pub fn every_cell(
        context: RepositoryContext,
        scope: Scope,
        head: ObjectId,
        plan: Plan,
    ) -> Result<Self, EvidenceError> {
        let cells = plan.cells().iter().map(|planned| planned.cell.clone()).collect();
        Self::new(context, scope, head, plan, cells)
    }

    pub fn context(&self) -> &RepositoryContext {
        &self.context
    }

    pub fn scope(&self) -> &Scope {
        &self.scope
    }

    pub fn head(&self) -> &ObjectId {
        &self.head
    }

    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    pub fn cells(&self) -> &[CellKey] {
        &self.cells
    }

    /// The request qualification evaluates: for a reporting plan, the
    /// requested cells followed by every requirement no dispatch cell
    /// covers, so reporting shares the dispatch evaluation's freshness
    /// window; otherwise the request itself.
    pub(crate) fn evaluation(&self) -> Self {
        if !self.plan.generation().reports() {
            return self.clone();
        }
        let plan = self.plan.evaluation_plan();
        let mut cells = self.cells.clone();
        cells.extend(plan.cells().iter().filter(|planned| planned.reporting_only).map(|planned| planned.cell.clone()));
        Self { plan, cells, ..self.clone() }
    }

    /// The cells resolution reads: the requested ones, plus the plan's L1
    /// cell beside each requested `check`, which may stand in for it.
    pub fn resolved_cells(&self) -> BTreeSet<CellKey> {
        let mut wanted: BTreeSet<CellKey> = self.cells.iter().cloned().collect();
        for cell in &self.cells {
            if cell.gate == "check" {
                let l1 = CellKey {
                    gate: "L1".to_owned(),
                    ..cell.clone()
                };
                if self.plan.cell(&l1).is_some() {
                    wanted.insert(l1);
                }
            }
        }
        wanted
    }
}

/// A cell's outcome. Only [`CellState::Accepted`] lets work be skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CellState {
    /// Qualifying passing evidence exists.
    Accepted,
    /// No qualifying evidence; the cell runs.
    Missing,
    /// Evidence exists and was refused (for example, a newer failure).
    Rejected,
    /// Evidence could not be read; the cell runs.
    Unavailable,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CellDecision {
    pub cell: CellKey,
    pub state: CellState,
    /// Every problem string concerning the cell, each beginning with its
    /// code, in the order the resolver reported them.
    pub reasons: Vec<String>,
    /// For an accepted cell, the entry `verify_cells` returns (for a check
    /// covered by its L1, `ci_planner::selection::cells::check_evidence`'s entry).
    /// For a missing lint cell whose Clippy is proved, the entry of that
    /// partial credit: its `outcome` is [`COMMAND_PASS`] and
    /// `remaining_companions` names what the cell still executes.
    pub evidence: Option<Object>,
    /// For a cell evidence requires to execute, why.
    pub blocker: Option<String>,
    /// The candidate identifiers the cell considered, newest first.
    pub candidates: Vec<String>,
}

/// One index or legacy key an evaluation read, and the version it saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsultedVersion {
    pub key: ObjectKey,
    /// `None` when the object was absent.
    pub etag: Option<ETag>,
}

/// One inbox ref an evaluation read, at the commit it named.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConsultedInboxRef {
    pub reference: String,
    pub commit: ObjectId,
}

/// Why a source contributed nothing an evaluation could rely on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceOutage {
    /// The reader holds no credential or reader for it.
    NotConfigured,
    /// A read failed.
    ReadFailed,
    /// Its versions changed in every freshness round.
    ChangedEveryRound,
}

impl SourceOutage {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NotConfigured => "not-configured",
            Self::ReadFailed => "read-failed",
            Self::ChangedEveryRound => "changed-every-round",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::NotConfigured, Self::ReadFailed, Self::ChangedEveryRound]
            .into_iter()
            .find(|outage| outage.as_str() == text)
    }
}

/// Whether a source was read in full in the returned round.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SourceState {
    #[default]
    Available,
    Unavailable(SourceOutage),
}

/// Availability per source, reported separately from cell outcomes so an
/// outage stays visible beside known failures.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SourceAvailability {
    /// The R2 evidence bucket.
    pub durable: SourceState,
    /// The Git inbox of open submissions.
    pub inbox: SourceState,
}

/// A requirement's typed outcome, decided from the same checked evaluation
/// as reuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Outcome {
    /// Qualifying passing evidence, contradicted by nothing.
    Passed,
    /// A qualifying failure no qualifying retry or descendant supersedes.
    Failed,
    /// Unordered passing and failing results.
    Conflict,
    /// No evidence that proves the requirement.
    Unproved,
    /// Evidence could not be read, or never stopped changing.
    Unavailable,
    /// A governed capability gap with no failure or conflict against it.
    AcceptedGap,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Passed => "passed",
            Self::Failed => "failed",
            Self::Conflict => "conflict",
            Self::Unproved => "unproved",
            Self::Unavailable => "unavailable",
            Self::AcceptedGap => "accepted-gap",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Passed, Self::Failed, Self::Conflict, Self::Unproved, Self::Unavailable, Self::AcceptedGap]
            .into_iter()
            .find(|outcome| outcome.as_str() == text)
    }
}

/// One requirement's outcome.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellOutcome {
    pub cell: CellKey,
    /// A dispatch cell of the plan; `false` for a reporting requirement the
    /// event does not dispatch, which is advisory only.
    pub dispatch: bool,
    pub outcome: Outcome,
    /// The code of the reason behind a non-passing outcome (`failed-cell`,
    /// `gate-inputs-changed`, …), never prose.
    pub reason: Option<String>,
}

/// Exactly one decision per requested cell, in request order, plus the
/// projections callers consume.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct VerificationResult {
    pub decisions: Vec<CellDecision>,
    /// `verify_cells`'s accepted entries for every resolved cell, in key
    /// order. A cell here is not reusable unless its decision is accepted.
    pub accepted_evidence: Vec<AcceptedEvidence>,
    /// `verify_cells`'s rejections, in order, including document problems
    /// that concern no requested cell.
    pub rejections: Vec<String>,
    /// `blocking_evidence`, which `ci_planner::selection::anchors::inherited_blockers` reads.
    pub blocked: BTreeMap<CellKey, String>,
    pub known_failures: BTreeMap<CellKey, Object>,
    /// The typed failure or conflict behind a requested cell's blocker.
    /// After [`finish`], every entry's cell has a decision whose blocker is
    /// that entry's reason and is in [`Self::failures`] or
    /// [`Self::conflicts`]; any other blocker (unavailability, integrity,
    /// churn) has none.
    pub blocking_evidence: BTreeMap<CellKey, BlockingEvidence>,
    /// `git_inputs::policy_digest()`: the gate-input policy decisions used.
    pub policy_digest: String,
    /// Every index and legacy key read, sorted by key, with the version seen.
    pub consulted: Vec<ConsultedVersion>,
    /// Evaluation rounds run; more than one means evidence changed while it
    /// was read.
    pub rounds: u32,
    /// The head evaluated; `None` only for a result built by hand.
    pub head: Option<ObjectId>,
    /// The reader scope evaluated; `None` only for a result built by hand.
    pub scope: Option<Scope>,
    /// Every inbox ref of the snapshot the returned round read and
    /// rechecked, sorted.
    pub consulted_inbox: Vec<ConsultedInboxRef>,
    pub availability: SourceAvailability,
    /// One outcome per requested cell, in request order, then one per
    /// reporting requirement no dispatch cell covers, in requirement order.
    pub outcomes: Vec<CellOutcome>,
    /// Cells a surviving failure blocks.
    pub failures: BTreeSet<CellKey>,
    /// Cells unordered passing and failing results block.
    pub conflicts: BTreeSet<CellKey>,
    /// Cells a record that exists and does not validate concerns.
    pub unreadable: BTreeSet<CellKey>,
    /// `true` when [`Self::accepted_evidence`]'s projection for callers is
    /// the final per-cell acceptance (a reporting plan, whose lint and check
    /// cells and check-by-L1 substitution are decided here); `false` when it
    /// is the resolution's entries, to which the planner applies its own
    /// cell policy.
    pub decided_acceptance: bool,
}

impl VerificationResult {
    pub fn accepted(&self) -> impl Iterator<Item = &CellDecision> {
        self.with_state(CellState::Accepted)
    }

    pub fn rejected(&self) -> impl Iterator<Item = &CellDecision> {
        self.with_state(CellState::Rejected)
    }

    fn with_state(&self, state: CellState) -> impl Iterator<Item = &CellDecision> {
        self.decisions
            .iter()
            .filter(move |decision| decision.state == state)
    }
}

/// Command observations a caller found for the requested lint and check
/// cells, with the bytes and proofs each acceptance rests on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CommandCandidates {
    /// By the requested cell they were found for.
    pub groups: BTreeMap<CellKey, Vec<CommandGroup>>,
    /// By observation ID.
    pub artifacts: BTreeMap<String, CommandArtifacts>,
    /// Where each observation was read (`r2:<index key>#<id>` or
    /// `inbox:<ref>@<commit>#<id>`), and its record revision, by ID.
    pub locators: BTreeMap<String, (String, Option<String>)>,
}

/// Decides every requested cell among `candidates`.
///
/// Resolution is the frozen note-era rule set ([`resolve`]); the plan's
/// policy is then applied per cell: a cell the plan marks not `reusable`
/// (lint, a check compiling unchanged dependents, a cell running companion
/// suites) is never accepted; a `check` cell is accepted only through the
/// package's passing per-cell L1 on the same environment; a narrowed cell
/// only through evidence of the same filter. A reporting plan's lint and
/// check cells are decided here instead ([`decide_with`]).
///
/// # Errors
///
/// As [`resolve`].
pub async fn decide(
    request: &VerificationRequest,
    candidates: &[Candidate],
    git: &dyn GitObjects,
    availability: &dyn Availability,
) -> Result<VerificationResult, EvidenceError> {
    decide_with(request, candidates, &CommandCandidates::default(), git, availability).await
}

/// [`decide`] with command candidates.
///
/// For a reporting plan every requested lint and check cell is decided in
/// Rust under [`CommandPolicy::Scheduling`]: a direct, fully proven command
/// pass is accepted; a check falls back to its package's passing, per-cell,
/// whole-tier L1 on the same environment only when that L1 compiled
/// natively and no direct check failure or conflict survives, and never for
/// a check that compiles dependents. A plan marks a cell it always executes
/// not reusable. Every reporting requirement no dispatch cell
/// covers is decided too, and reported only in
/// [`VerificationResult::outcomes`].
///
/// # Errors
///
/// As [`resolve`].
pub async fn decide_with(
    request: &VerificationRequest,
    candidates: &[Candidate],
    commands: &CommandCandidates,
    git: &dyn GitObjects,
    availability: &dyn Availability,
) -> Result<VerificationResult, EvidenceError> {
    let evaluation = request.evaluation();
    let result = decide_evaluation(&evaluation, candidates, commands, git, availability).await?;
    Ok(finish(request, &evaluation, result))
}

/// Decisions for every cell of an evaluation request, before [`finish`].
pub(crate) async fn decide_evaluation(
    evaluation: &VerificationRequest,
    candidates: &[Candidate],
    commands: &CommandCandidates,
    git: &dyn GitObjects,
    availability: &dyn Availability,
) -> Result<VerificationResult, EvidenceError> {
    Ok(decide_resolved(evaluation, candidates, commands, git, availability, false).await?.0)
}

/// [`decide_evaluation`], and with `keep` the resolution it projected.
pub(crate) async fn decide_resolved(
    evaluation: &VerificationRequest,
    candidates: &[Candidate],
    commands: &CommandCandidates,
    git: &dyn GitObjects,
    availability: &dyn Availability,
    keep: bool,
) -> Result<(VerificationResult, Option<Resolution>), EvidenceError> {
    let wanted = evaluation.resolved_cells();
    let resolution = resolve(evaluation.plan(), evaluation.head(), &wanted, candidates, git, availability).await?;
    let mut decided = BTreeMap::new();
    if evaluation.plan().generation().reports() {
        for cell in evaluation.cells().iter().filter(|cell| cell.gate == "lint" || cell.gate == "check") {
            let groups = commands.groups.get(cell).map_or(&[][..], Vec::as_slice);
            let decision = resolve_command_proofs(
                evaluation.plan(),
                evaluation.head(),
                cell,
                groups,
                &commands.artifacts,
                git,
                CommandPolicy::Scheduling,
            )
            .await?;
            decided.insert(cell.clone(), decision);
        }
    }
    let tree = git.commit_tree(evaluation.head()).await?;
    let kept = keep.then(|| resolution.clone());
    Ok((project_commands(evaluation, resolution, &Commands { decided, candidates: commands, tree }), kept))
}

/// The per-cell decisions `resolution` implies for `request`.
pub fn project(request: &VerificationRequest, resolution: Resolution) -> VerificationResult {
    let commands = Commands { decided: BTreeMap::new(), candidates: &CommandCandidates::default(), tree: None };
    let result = project_commands(request, resolution, &commands);
    finish(request, request, result)
}

struct Commands<'a> {
    decided: BTreeMap<CellKey, CommandDecision>,
    candidates: &'a CommandCandidates,
    tree: Option<ObjectId>,
}

fn project_commands(request: &VerificationRequest, resolution: Resolution, commands: &Commands<'_>) -> VerificationResult {
    let decisions: Vec<CellDecision> = request
        .cells()
        .iter()
        .map(|cell| match commands.decided.get(cell) {
            Some(command) => command_decision(request.plan(), cell, &resolution, command, commands),
            None => decision(request, cell, &resolution),
        })
        .collect();
    let mut rejections: Vec<String> = resolution.rejections.iter().map(|rejection| rejection.message.clone()).collect();
    let mut blocked = resolution.blocked;
    let mut failures = resolution.failures;
    let mut conflicts = resolution.conflicts;
    let mut blocking_evidence = resolution.blocking_evidence;
    for (cell, command) in &commands.decided {
        rejections.extend(command.reasons.iter().filter(|reason| !rejections.contains(reason)).cloned().collect::<Vec<_>>());
        if let Some((kind, reason)) = command_blocker(command) {
            match kind {
                BlockingKind::Conflict => conflicts.insert(cell.clone()),
                BlockingKind::Failure => failures.insert(cell.clone()),
            };
            blocked.insert(cell.clone(), reason.to_owned());
            match blocking_command(command, commands.candidates) {
                Some(evidence) => blocking_evidence.insert(cell.clone(), evidence),
                None => blocking_evidence.remove(cell),
            };
        }
    }
    VerificationResult {
        decisions,
        rejections,
        accepted_evidence: resolution.accepted,
        blocked,
        known_failures: resolution.known_failures,
        blocking_evidence,
        policy_digest: crate::git_inputs::policy_digest().to_owned(),
        failures,
        conflicts,
        decided_acceptance: request.plan().generation().reports(),
        ..VerificationResult::default()
    }
}

/// Binds `result`, decided for `evaluation`, to `request`: classifies every
/// evaluated cell's [`Outcome`], then keeps only the requested cells in the
/// dispatch projections (decisions, accepted entries, blockers, known
/// failures, blocking evidence).
pub(crate) fn finish(request: &VerificationRequest, evaluation: &VerificationRequest, mut result: VerificationResult) -> VerificationResult {
    result.head = Some(request.head().clone());
    result.scope = Some(request.scope().clone());
    result.outcomes = result
        .decisions
        .iter()
        .map(|decision| classify(evaluation.plan(), decision, &result))
        .collect();
    let requested: BTreeSet<&CellKey> = request.cells().iter().collect();
    let advisory: BTreeSet<CellKey> = evaluation
        .cells()
        .iter()
        .filter(|cell| !requested.contains(cell))
        .cloned()
        .collect();
    result.decisions.retain(|decision| !advisory.contains(&decision.cell));
    result.accepted_evidence.retain(|accepted| !advisory.contains(&accepted.cell));
    result.blocked.retain(|cell, _| !advisory.contains(cell));
    result.known_failures.retain(|cell, _| !advisory.contains(cell));
    let blockers: BTreeMap<&CellKey, &str> = result
        .decisions
        .iter()
        .filter_map(|decision| Some((&decision.cell, decision.blocker.as_deref()?)))
        .collect();
    let (failures, conflicts) = (&result.failures, &result.conflicts);
    result.blocking_evidence.retain(|cell, evidence| {
        blockers.get(cell) == Some(&evidence.reason.as_str()) && (failures.contains(cell) || conflicts.contains(cell))
    });
    result
}

/// The code a reason begins with, when it is a well-formed code.
fn code(reason: &str) -> Option<String> {
    let (code, _) = reason.split_once(':')?;
    let valid = !code.is_empty()
        && code.len() <= 64
        && code.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    valid.then(|| code.to_owned())
}

fn classify(plan: &Plan, decision: &CellDecision, result: &VerificationResult) -> CellOutcome {
    let cell = &decision.cell;
    let dispatch = plan.cell(cell).is_some_and(|planned| !planned.reporting_only);
    let outcome = |outcome: Outcome, reason: Option<String>| CellOutcome { cell: cell.clone(), dispatch, outcome, reason };
    if decision.state == CellState::Accepted {
        return outcome(Outcome::Passed, None);
    }
    if result.failures.contains(cell) {
        return outcome(Outcome::Failed, Some("failed-cell".to_owned()));
    }
    if result.conflicts.contains(cell) {
        return outcome(Outcome::Conflict, Some("conflicting-evidence".to_owned()));
    }
    if decision.state == CellState::Unavailable || result.unreadable.contains(cell) {
        let reason = decision.blocker.as_deref().and_then(code).unwrap_or_else(|| "evidence-unavailable".to_owned());
        return outcome(Outcome::Unavailable, Some(reason));
    }
    if plan.requirement(cell).is_some_and(Requirement::accepted_gap) {
        return outcome(Outcome::AcceptedGap, Some("accepted-gap".to_owned()));
    }
    let reason = decision.reasons.iter().rev().find_map(|reason| code(reason)).unwrap_or_else(|| "no-evidence".to_owned());
    outcome(Outcome::Unproved, Some(reason))
}

fn label(cell: &CellKey) -> String {
    format!("{}/{}/{}", cell.package, cell.environment, cell.gate)
}

/// Whether the cell owes a companion activity no recorded evidence can stand
/// in for (the archive-path scan of the checkout's full eligible tree).
fn owes_archive_path_guard(planned: &PlannedCell) -> bool {
    planned.companions.iter().any(|companion| companion.name == ARCHIVE_PATH_GUARD)
}

/// Why `command` requires its cell to execute, when it does.
fn command_blocker(command: &CommandDecision) -> Option<(BlockingKind, &'static str)> {
    if command.conflict {
        Some((BlockingKind::Conflict, "passing and failing command results for its inputs that nothing orders"))
    } else {
        command.failed.then_some((BlockingKind::Failure, "a qualifying command failure that no passing retry supersedes"))
    }
}

/// [`command_blocker`] with the evidence it rests on. A survivor without a
/// locator names no source, so it is not cited.
fn blocking_command(command: &CommandDecision, candidates: &CommandCandidates) -> Option<BlockingEvidence> {
    let (kind, reason) = command_blocker(command)?;
    let references = command.survivors.iter().filter_map(|identifier| {
        candidates
            .locators
            .get(identifier)
            .map(|(source, _)| EvidenceReference { identifier: identifier.clone(), source: source.clone() })
    });
    BlockingEvidence::new(kind, reason.to_owned(), references)
}

/// The `outcome` of a lint credit that leaves companion suites to execute.
/// It is not `pass`, so a reader that knows only whole-cell evidence runs the
/// cell in full.
pub const COMMAND_PASS: &str = "command-pass";

/// One lint cell of `plan` at `head`, decided from `records`: the command
/// records a caller read, each with the locator it was read from. This is the
/// decision [`decide_with`] makes for a reporting plan's lint cell, with the
/// evidence that blocks the cell when some does, for a caller whose evidence
/// is Git notes.
///
/// # Errors
///
/// `InvalidInput` when `cell` is not a lint cell of `plan`, a record is not
/// a valid group, or `head` is not a commit `git` holds.
pub async fn decide_lint(
    plan: &Plan,
    head: &ObjectId,
    cell: &CellKey,
    records: &[(CommandRecord, String)],
    git: &dyn GitObjects,
) -> Result<(CellDecision, Option<BlockingEvidence>), EvidenceError> {
    if cell.gate != "lint" {
        return Err(EvidenceError::InvalidInput(format!("{} is not a lint cell", label(cell))));
    }
    let mut candidates = CommandCandidates::default();
    let groups = candidates.groups.entry(cell.clone()).or_default();
    for (record, locator) in records {
        let observation = &record.observation;
        let group = CommandGroup::new(vec![observation.clone()]).map_err(|error| error.into_input_error("a command record"))?;
        if groups.contains(&group) {
            continue;
        }
        groups.push(group);
        let id = observation.id().to_owned();
        let member = |reference: &str| record.members.get(reference).map(|text| text.clone().into_bytes());
        let body = observation.body();
        candidates.artifacts.insert(id.clone(), CommandArtifacts {
            status: member(&body.status.reference),
            completion: body.completion.as_ref().and_then(|completion| member(&completion.reference)),
            proof: Some(record.proof.clone()),
            supplemental: record.members.iter().map(|(name, text)| (name.clone(), text.clone().into_bytes())).collect(),
        });
        candidates.locators.insert(id, (locator.clone(), None));
    }
    let command =
        resolve_command_proofs(plan, head, cell, &candidates.groups[cell], &candidates.artifacts, git, CommandPolicy::Scheduling)
            .await?;
    let tree = git.commit_tree(head).await?;
    let commands = Commands { decided: BTreeMap::new(), candidates: &candidates, tree };
    let blocking = blocking_command(&command, &candidates);
    Ok((command_decision(plan, cell, &Resolution::default(), &command, &commands), blocking))
}

/// A reporting plan's lint or check cell, decided from its direct command
/// resolution and, for a check, its L1.
fn command_decision(
    plan: &Plan,
    cell: &CellKey,
    resolution: &Resolution,
    command: &CommandDecision,
    commands: &Commands<'_>,
) -> CellDecision {
    let planned = plan.cell(cell).expect("a request names only plan cells");
    let label = label(cell);
    let mut reasons = command.reasons.clone();
    let blocker = command_blocker(command).map(|(_, reason)| reason.to_owned());
    let candidates: Vec<String> = commands
        .candidates
        .groups
        .get(cell)
        .into_iter()
        .flatten()
        .flat_map(|group| group.observations().iter().map(|observation| observation.id().to_owned()))
        .collect();
    let refuse = |mut reasons: Vec<String>, reason: Option<String>, blocker: Option<String>| {
        reasons.extend(reason);
        let state = if blocker.is_some() { CellState::Rejected } else { CellState::Missing };
        CellDecision { cell: cell.clone(), state, reasons, evidence: None, blocker, candidates: candidates.clone() }
    };
    if cell.gate == "check" && owes_archive_path_guard(planned) {
        return refuse(
            reasons,
            Some(format!(
                "not-reusable: {label} owes the {ARCHIVE_PATH_GUARD} companion, which no recorded run proves for this checkout; it executes"
            )),
            blocker,
        );
    }
    if cell.gate == "check" && !planned.dependents.is_empty() && !planned.reusable {
        return refuse(
            reasons,
            Some(format!(
                "not-reusable: {label} also compiles unchanged dependent(s) {}, which no recorded run builds; it executes",
                planned.dependents.join(", ")
            )),
            blocker,
        );
    }
    if blocker.is_some() {
        return refuse(reasons, None, blocker);
    }
    if cell.gate == "lint" && planned.companions_only && (!planned.reusable || !command.remaining_companions.is_empty()) {
        return refuse(
            reasons,
            Some(format!(
                "not-reusable: {label} runs only its companion suites, and no recorded run proves them all; it executes"
            )),
            None,
        );
    }
    if command.state == CellState::Accepted
        && let Some(observation) = &command.observation
    {
        if !command.remaining_companions.is_empty() {
            let names = &command.remaining_companions;
            reasons.push(format!(
                "partial-lint: {label}'s Clippy is proved, and it still executes companion suite(s) {}, which its evidence does not prove",
                names.join(", ")
            ));
            let mut evidence = command_evidence(cell, observation, commands);
            evidence
                .insert("outcome", COMMAND_PASS)
                .insert("remaining_companions", Json::Array(names.iter().map(|name| Json::string(name)).collect()));
            return CellDecision { cell: cell.clone(), state: CellState::Missing, reasons, evidence: Some(evidence), blocker: None, candidates };
        }
        return CellDecision {
            cell: cell.clone(),
            state: CellState::Accepted,
            reasons,
            evidence: Some(command_evidence(cell, observation, commands)),
            blocker: None,
            candidates,
        };
    }
    if cell.gate == "lint" {
        return refuse(reasons, Some(format!("missing-receipt: {label} has no qualifying passing command evidence")), None);
    }
    if !planned.dependents.is_empty() {
        reasons.push(format!(
            "check-not-covered: {label} also compiles unchanged dependent(s) {}, which no L1 builds",
            planned.dependents.join(", ")
        ));
        return refuse(reasons, None, None);
    }
    let l1 = CellKey { gate: "L1".to_owned(), ..cell.clone() };
    if let Some(reason) = companion_only_l1(plan, &l1, &label) {
        reasons.push(reason);
        return refuse(reasons, None, None);
    }
    let Some(l1_evidence) = resolution.accepted.iter().find(|accepted| accepted.cell == l1 && accepted.test_filter.is_none())
    else {
        reasons.push(format!(
            "check-not-covered: {label} has no passing per-cell L1 on {} to stand in for it",
            cell.environment
        ));
        return refuse(reasons, None, None);
    };
    if l1_evidence.legacy {
        reasons.push(format!(
            "check-not-covered: {label} is covered only by a version-1 receipt, which proves no particular package was built"
        ));
        return refuse(reasons, None, None);
    }
    match l1_evidence.execution {
        Some(ExecutionMode::Native) => {}
        Some(_) => {
            reasons.push(format!(
                "check-not-covered: {label}'s passing L1 ran from an archive, which compiled nothing on {}",
                cell.environment
            ));
            return refuse(reasons, None, None);
        }
        None => {
            reasons.push(format!(
                "check-not-covered: {label}'s passing L1 carries no attempt proof that it compiled natively on {}",
                cell.environment
            ));
            return refuse(reasons, None, None);
        }
    }
    CellDecision {
        cell: cell.clone(),
        state: CellState::Accepted,
        reasons,
        evidence: Some(check_evidence(cell, l1_evidence)),
        blocker: None,
        candidates: l1_candidates(resolution, &l1),
    }
}

/// A direct command acceptance: linked to its observation, with no test
/// counts.
fn command_evidence(cell: &CellKey, observation: &str, commands: &Commands<'_>) -> Object {
    let body = commands
        .candidates
        .groups
        .get(cell)
        .into_iter()
        .flatten()
        .flat_map(CommandGroup::observations)
        .find(|candidate| candidate.id() == observation)
        .map(|candidate| candidate.body().clone());
    let exact = body.as_ref().zip(commands.tree.as_ref()).is_some_and(|(body, tree)| body.tree == tree.0);
    let mut linked = Object::new();
    if let Some((reference, revision)) = commands.candidates.locators.get(observation) {
        linked.insert("ref", Json::string(reference));
        if let Some(revision) = revision {
            linked.insert("revision", Json::string(revision));
        }
    }
    if let Some(body) = &body {
        linked.insert("commit", Json::string(&body.head));
    }
    linked.insert("observation", Json::string(observation));
    let mut evidence = Object::new();
    evidence
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", Json::string(&cell.gate))
        .insert("origin", if exact { "local" } else { "prior-local" })
        .insert("outcome", "pass")
        .insert("completion", "complete")
        .insert("covered_by", "command")
        .insert(
            "measurements",
            Json::string(&format!("{} command passed on {}; no test counts", cell.gate, cell.environment)),
        )
        .insert("evidence", Json::Object(linked));
    evidence
}

fn decision(request: &VerificationRequest, cell: &CellKey, resolution: &Resolution) -> CellDecision {
    let planned = request
        .plan()
        .cell(cell)
        .expect("a request names only plan cells");
    let mut reasons: Vec<String> = Vec::new();
    for rejection in &resolution.rejections {
        if rejection.cells.contains(cell) && !reasons.contains(&rejection.message) {
            reasons.push(rejection.message.clone());
        }
    }
    let candidates = resolution.considered.get(cell).cloned().unwrap_or_default();
    let blocker = resolution.blocked.get(cell).cloned();
    let accepted = resolution.accepted.iter().find(|accepted| &accepted.cell == cell);
    let evidence_state = if blocker.is_some() || !reasons.is_empty() || !candidates.is_empty() {
        CellState::Rejected
    } else {
        CellState::Missing
    };
    let refuse = |reason: String, state: CellState| CellDecision {
        cell: cell.clone(),
        state,
        reasons: {
            let mut all = reasons.clone();
            all.push(reason);
            all
        },
        evidence: None,
        blocker: blocker.clone(),
        candidates: candidates.clone(),
    };
    let label = label(cell);

    if cell.gate == "check" {
        if !planned.dependents.is_empty() {
            return refuse(
                format!(
                    "not-reusable: {label} also compiles unchanged dependent(s) {}, which no \
                     recorded run builds; it executes",
                    planned.dependents.join(", ")
                ),
                CellState::Missing,
            );
        }
        if !planned.reusable {
            return refuse(not_reusable(&label), CellState::Missing);
        }
        let l1 = CellKey {
            gate: "L1".to_owned(),
            ..cell.clone()
        };
        if let Some(reason) = companion_only_l1(request.plan(), &l1, &label) {
            return refuse(reason, CellState::Missing);
        }
        let covering = resolution
            .accepted
            .iter()
            .find(|accepted| accepted.cell == l1)
            .filter(|accepted| accepted.test_filter.is_none());
        let Some(l1_evidence) = covering else {
            return refuse(
                format!(
                    "check-not-covered: {label} has no passing per-cell L1 on {} to stand in for it",
                    cell.environment
                ),
                CellState::Missing,
            );
        };
        if l1_evidence.legacy {
            return refuse(
                format!(
                    "check-not-covered: {label} is covered only by a version-1 receipt, which \
                     proves no particular package was built"
                ),
                CellState::Missing,
            );
        }
        return CellDecision {
            cell: cell.clone(),
            state: CellState::Accepted,
            reasons,
            evidence: Some(check_evidence(cell, l1_evidence)),
            blocker: None,
            candidates: l1_candidates(resolution, &l1),
        };
    }

    if request.plan().generation().reports() && owes_archive_path_guard(planned) {
        let state = if blocker.is_some() { CellState::Rejected } else { CellState::Missing };
        return refuse(
            format!(
                "not-reusable: {label} owes the {ARCHIVE_PATH_GUARD} companion, which no recorded run proves for this checkout; it executes"
            ),
            state,
        );
    }
    if !planned.reusable {
        let state = if blocker.is_some() {
            CellState::Rejected
        } else {
            CellState::Missing
        };
        return refuse(not_reusable(&label), state);
    }
    if planned.maintenance_bearing() && planned.has_ordinary_companion() {
        let state = if blocker.is_some() { CellState::Rejected } else { CellState::Missing };
        let names: Vec<&str> = planned
            .companions
            .iter()
            .filter(|companion| companion.maintenance.is_none())
            .map(|companion| companion.name.as_str())
            .collect();
        return refuse(
            format!(
                "not-reusable: {label} also runs companion suite(s) {}, which no recorded run proves; it executes",
                names.join(", ")
            ),
            state,
        );
    }
    if blocker.is_some() {
        return CellDecision {
            cell: cell.clone(),
            state: CellState::Rejected,
            reasons,
            evidence: None,
            blocker,
            candidates,
        };
    }
    let Some(accepted) = accepted else {
        return CellDecision {
            cell: cell.clone(),
            state: evidence_state,
            reasons,
            evidence: None,
            blocker: None,
            candidates,
        };
    };
    // `ci_planner::selection::cells::cell_evidence`: a narrowed cell and its evidence name
    // the same tests, on the exact tree where the plan's generation requires
    // it; whole-tier evidence never stands in for a narrowed cell, nor
    // narrowed evidence for a whole tier.
    match (&planned.test_filter, &accepted.test_filter) {
        (Some(wanted), found)
            if found.as_ref() != Some(wanted)
                || (accepted.origin != "local" && !planned.selected_tests_qualify_by_inputs()) =>
        {
            return refuse(
                format!(
                    "narrowed-mismatch: {label} is narrowed to {}, and evidence of another \
                     selection does not stand in for it",
                    spell(Some(wanted))
                ),
                CellState::Rejected,
            );
        }
        (None, Some(_)) => {
            return refuse(
                format!("narrowed-mismatch: {label} is a whole tier, and narrowed evidence does not stand in for it"),
                CellState::Rejected,
            );
        }
        _ => {}
    }
    CellDecision {
        cell: cell.clone(),
        state: CellState::Accepted,
        reasons,
        evidence: Some(accepted.entry.clone()),
        blocker: None,
        candidates,
    }
}

/// Why the plan's `l1` cannot stand in for its check: a companion-only L1
/// compiles nothing, so its result is no compile coverage.
fn companion_only_l1(plan: &Plan, l1: &CellKey, label: &str) -> Option<String> {
    plan.cell(l1).filter(|planned| planned.companions_only).map(|_| {
        format!(
            "check-not-covered: {label}'s L1 on {} runs only its maintenance checks, which compile nothing",
            l1.environment
        )
    })
}

fn not_reusable(label: &str) -> String {
    format!(
        "not-reusable: {label} is never satisfied from evidence (the plan marks it not \
         reusable); it executes"
    )
}

fn l1_candidates(resolution: &Resolution, l1: &CellKey) -> Vec<String> {
    resolution.considered.get(l1).cloned().unwrap_or_default()
}

/// `ci_planner::selection::cells::check_evidence`: the L1 acceptance, linked but carrying
/// none of its counts, so test counts never read as a check measurement.
fn check_evidence(cell: &CellKey, l1: &AcceptedEvidence) -> Object {
    let mut evidence = Object::new();
    evidence
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", "check")
        .insert("origin", Json::string(&l1.origin))
        .insert("outcome", "pass")
        .insert("covered_by", "L1")
        .insert(
            "measurements",
            Json::string(&format!(
                "compile-only; covered by the passing L1 on {}",
                cell.environment
            )),
        );
    if let Some(linked) = l1.entry.get("evidence") {
        evidence.insert("evidence", linked.clone());
    }
    evidence
}
