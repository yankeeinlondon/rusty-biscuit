//! `EvidenceClient::evaluate`: candidate discovery in the bucket, then
//! [`super::decide`].
//!
//! Each consulted scope's indexes are listed once, the keys the request
//! probes are matched against the listing here, and only the ones that
//! exist are fetched, [`PARALLEL_READS`] at a time. A main reader consults
//! `main/`; a verified same-repository pull-request reader consults `main/`,
//! `prs/{number}/`, and its source branch's digest, and collects every
//! candidate before deciding, so a failure in its own prefix is never hidden
//! by a pass on main. The scopes are listed again before the result is
//! returned; a probed key whose version (or absence) differs reruns the
//! evaluation, at most [`FRESHNESS_ROUNDS`] times.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::{Future, poll_fn};

use futures_util::stream::{self, StreamExt, TryStreamExt};

use crate::canonical::{Json, Object};
use crate::client::Services;
use crate::contracts::{
    Attachment, CONTROL_DOCUMENT_LIMIT, CellIndex, CellRecord, CommandGroup, Document, DocumentError, ENVIRONMENTS,
    MEMBER_LIMIT, Observation, RECORD_SIZE_LIMIT, ReferenceKind, ReportReference, SupplementalRef,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::promotion::Forge;
use crate::provenance::DiscoveryBudget;
use crate::keys::{CellCoordinates, CellKey, InputDescriptor, Keys, RepositoryContext, Scope, branch_digest};
use crate::retention::scan::list_all;
use crate::storage::{ETag, ObjectBody, ObjectKey, ObjectStore};

use super::inbox::{InboxReader, InboxSnapshot, VerifiedInbox, parsed, references};
use super::plan::{Plan, PlannedCell};
use super::{
    Availability, Candidate, CandidateDocument, CellState, CommandArtifacts, CommandCandidates,
    ConsultedInboxRef, ConsultedVersion, ProofFile, QualifiedObservation, Resolution, Retained, Source,
    SourceAvailability, SourceOutage, SourceState, VerificationRequest, VerificationResult, decide_evaluation,
    decide_resolved, finish, read_at_own_revision,
};

/// Evaluation rounds before a result that keeps changing is unavailable.
pub const FRESHNESS_ROUNDS: u32 = 3;

/// Requests one evaluation has in flight at once.
const PARALLEL_READS: usize = 16;

/// Where a missing blob was expected, in a report-unavailable reason.
const STORE: &str = "the evidence store";

pub(crate) async fn evaluate(
    context: &RepositoryContext,
    services: &Services,
    request: &VerificationRequest,
) -> Result<VerificationResult, EvidenceError> {
    evaluate_sources(context, services.git.as_ref(), services.forge.as_ref(), Some(services.store.as_ref()), request, None).await
}

/// Evaluate attributed inbox and durable candidates through the same
/// resolver, in one freshness transaction per round:
///
/// 1. discover the complete eligible inbox snapshot (refs at their commits)
///    and verify its candidates;
/// 2. read every index (and legacy key) the request needs, recording each
///    version or absence;
/// 3. decide the combined candidates, original context established before
///    duplicates merge;
/// 4. relist the inbox and compare it with the snapshot of step 1;
/// 5. recheck every consulted version.
///
/// A change in step 4 or 5 runs another round, at most
/// [`FRESHNESS_ROUNDS`]. Reuse and reporting read the same returned round.
///
/// Without an inbox reader (anchors and release readiness, which require
/// durable evidence) churn in every round is an
/// [`EvidenceError::Unavailable`], as is any durable read failure. With
/// one, churn makes every cell unavailable, failures included, because no
/// round read them stably; a durable outage makes every cell no failure
/// blocks unavailable, and verified inbox failures stay visible. A missing durable capability (no bucket reader) is decided
/// as a durable outage: no inbox pass is credited without durable ordering,
/// and the source is reported `not-configured`. An inbox
/// that could not be listed in full makes every cell no failure blocks
/// unavailable; an inbox the reader is not configured for is reported, and
/// durable evidence alone is decided.
pub async fn evaluate_sources(
    context: &RepositoryContext,
    git: &dyn GitObjects,
    forge: &dyn Forge,
    store: Option<&dyn ObjectStore>,
    request: &VerificationRequest,
    inbox: Option<&dyn InboxReader>,
) -> Result<VerificationResult, EvidenceError> {
    if request.context() != context {
        return Err(EvidenceError::InvalidInput(format!(
            "the request is for repository {} ({}), and this client reads {} ({})",
            request.context().full_name,
            request.context().repository_id,
            context.full_name,
            context.repository_id
        )));
    }
    let not_configured = SourceState::Unavailable(SourceOutage::NotConfigured);
    let mut availability = SourceAvailability {
        durable: if store.is_some() { SourceState::Available } else { not_configured },
        inbox: if inbox.is_some() { SourceState::Available } else { not_configured },
    };
    if request.cells().is_empty() {
        return Ok(VerificationResult {
            policy_digest: crate::git_inputs::policy_digest().to_owned(),
            head: Some(request.head().clone()),
            scope: Some(request.scope().clone()),
            availability,
            ..VerificationResult::default()
        });
    }
    let evaluation = request.evaluation();
    let head = request.head();
    let Some(head_tree) = git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} is not a commit in this repository",
            head.0
        )));
    };
    let scopes = reader_scopes(forge, context, request.scope()).await?;
    let lookups = lookups(git, &evaluation, &head_tree).await?;
    let commands = evaluation.plan().generation().reports();
    let mut reader = store.map(|store| Reader {
        store, keys: Keys::new(context), context, blobs: HashMap::new(), commands, keep_attachments: false,
    });
    let mut indexes = Indexes::new(&Keys::new(context), scopes.iter().flat_map(|scope| lookups.iter().map(move |lookup| (scope, lookup))))?;
    let mut budget = DiscoveryBudget::default();
    for round in 1..=FRESHNESS_ROUNDS {
        if let Some(reader) = &mut reader {
            reader.blobs.clear();
        }
        let last = round == FRESHNESS_ROUNDS;
        let mut pending = Found::default();
        let mut diagnostics = Vec::new();
        let mut changed = false;
        let mut snapshot = BTreeSet::new();
        if let Some(inbox) = inbox {
            budget.begin_round()?;
            let batch = inbox.discover(&mut budget).await;
            changed = batch.changed;
            diagnostics = batch.diagnostics;
            snapshot = batch.snapshot;
            availability.inbox = batch.unavailable.map_or(SourceState::Available, SourceState::Unavailable);
            for candidate in batch.verified {
                match candidate.eligible(context, forge, git, &scopes, head).await {
                    Ok(true) => pending.add_inbox(&candidate, &lookups)?,
                    Ok(false) => diagnostics.push(format!("inbox-pending: {} is outside the eligible landed scope", candidate.submission.reference())),
                    Err(error) => diagnostics.push(format!("inbox-unavailable: {}: {error}", candidate.submission.reference())),
                }
            }
            if availability.inbox == SourceState::Unavailable(SourceOutage::ReadFailed) && !last {
                continue;
            }
        }
        let consulted_inbox: Vec<ConsultedInboxRef> = snapshot
            .iter()
            .map(|version| ConsultedInboxRef { reference: version.reference.clone(), commit: version.commit.clone() })
            .collect();
        let mut found = Found::default();
        let durable = async {
            let reader = reader.as_mut().ok_or_else(|| EvidenceError::Unavailable("no bucket reader is configured".to_owned()))?;
            indexes.list(reader.store).await?;
            let probed: Vec<(&Scope, &Lookup)> =
                scopes.iter().flat_map(|scope| lookups.iter().map(move |lookup| (scope, lookup))).collect();
            reader.read_indexes(&indexes, &probed, &mut found).await
        }.await;
        if let Err(error) = durable {
            if inbox.is_none() {
                return Err(error);
            }
            if changed && !last {
                continue;
            }
            if store.is_some() {
                availability.durable = SourceState::Unavailable(SourceOutage::ReadFailed);
            }
            diagnostics.push(format!("durable-evidence-unavailable: {error}"));
            let result = without_durable(&evaluation, git, pending, diagnostics, round).await?;
            return Ok(conclude(request, &evaluation, result, availability, consulted_inbox));
        }
        found.candidates.append(&mut pending.candidates);
        for (key, proof) in pending.retained {
            found.keep(key, proof);
        }
        // A durable copy of an inbox command observation is read first, so
        // its record revision is the locator, as for a test observation.
        for (cell, groups) in pending.commands.groups {
            add_command_groups(found.commands.groups.entry(cell).or_default(), &groups);
        }
        for (id, locator) in pending.commands.locators {
            found.commands.locators.entry(id).or_insert(locator);
        }
        for (id, artifacts) in pending.commands.artifacts {
            found.commands.artifacts.entry(id).or_insert(artifacts);
        }
        rank(&mut found.candidates, git).await?;
        merge_duplicates(&mut found.candidates);
        let mut result =
            decide_evaluation(&evaluation, &found.candidates, &found.commands, git, &found.availability()).await?;

        // Version-1 receipts: exact tree, whole environment, pass-only, and
        // read only for environments modern evidence left without a pass.
        let environments: BTreeSet<&str> = result
            .decisions
            .iter()
            .filter(|decision| decision.state != CellState::Accepted)
            .filter(|decision| {
                evaluation
                    .plan()
                    .cell(&decision.cell)
                    .is_some_and(|planned| planned.test_filter.is_none())
            })
            .map(|decision| decision.cell.environment.as_str())
            .collect();
        let reader = reader.as_mut().expect("durable reads established");
        let mut legacy_found = false;
        for environment in environments {
            match reader.read_legacy(environment, &head_tree, &evaluation, &mut found).await {
                Ok(read) => legacy_found |= read,
                Err(error) if inbox.is_none() => return Err(error),
                Err(error) => {
                    availability.durable = SourceState::Unavailable(SourceOutage::ReadFailed);
                    diagnostics.push(format!("durable-evidence-unavailable: {error}"));
                    let result = without_durable(&evaluation, git, found, diagnostics, round).await?;
                    return Ok(conclude(request, &evaluation, result, availability, consulted_inbox));
                }
            }
        }
        if legacy_found {
            rank(&mut found.candidates, git).await?;
            merge_duplicates(&mut found.candidates);
            result =
                decide_evaluation(&evaluation, &found.candidates, &found.commands, git, &found.availability()).await?;
        }
        apply_integrity(&mut result, &found.integrity);

        if let Some(inbox) = inbox
            && availability.inbox == SourceState::Available
        {
            match inbox.snapshot(&mut budget).await {
                None => {}
                Some(InboxSnapshot::Listed(now)) => changed |= now != snapshot,
                Some(InboxSnapshot::Unavailable(reason)) => {
                    diagnostics.push(format!("inbox-unavailable: the inbox could not be relisted: {reason}"));
                    availability.inbox = SourceState::Unavailable(SourceOutage::ReadFailed);
                    if !last {
                        continue;
                    }
                }
            }
        }
        let unchanged = match reader.unchanged(&indexes, &found.consulted).await {
            Ok(unchanged) => unchanged,
            Err(error) if inbox.is_none() => return Err(error),
            Err(error) => {
                availability.durable = SourceState::Unavailable(SourceOutage::ReadFailed);
                diagnostics.push(format!("durable-evidence-unavailable: {error}"));
                let result = without_durable(&evaluation, git, found, diagnostics, round).await?;
                return Ok(conclude(request, &evaluation, result, availability, consulted_inbox));
            }
        };
        let stable = unchanged && !changed;
        if !stable && !last {
            continue;
        }
        if !stable && inbox.is_none() {
            break;
        }
        result.rejections.extend(diagnostics);
        result.consulted = found
            .consulted
            .into_iter()
            .map(|(key, etag)| ConsultedVersion { key, etag })
            .collect();
        result.rounds = round;
        if !stable {
            let reason = format!(
                "freshness-exhausted: evidence changed while it was read in each of {FRESHNESS_ROUNDS} evaluation rounds"
            );
            if !unchanged {
                availability.durable = SourceState::Unavailable(SourceOutage::ChangedEveryRound);
            }
            if changed {
                availability.inbox = SourceState::Unavailable(SourceOutage::ChangedEveryRound);
            }
            unavailable(&mut result, &reason, false);
        } else if availability.inbox == SourceState::Unavailable(SourceOutage::ReadFailed) {
            let reason = "inbox-unavailable: the inbox could not be read in full, so a failure in it may be hidden".to_owned();
            unavailable(&mut result, &reason, true);
        }
        return Ok(conclude(request, &evaluation, result, availability, consulted_inbox));
    }
    Err(EvidenceError::Unavailable(format!(
        "evidence changed while it was read in each of {FRESHNESS_ROUNDS} evaluation rounds"
    )))
}

/// Marks unavailable every decision `keep_blocked` does not exempt: with it,
/// cells a stable finding already blocks keep that finding.
fn unavailable(result: &mut VerificationResult, reason: &str, keep_blocked: bool) {
    result.rejections.push(reason.to_owned());
    result.accepted_evidence.clear();
    for decision in &mut result.decisions {
        if keep_blocked && decision.blocker.is_some() {
            continue;
        }
        decision.state = CellState::Unavailable;
        decision.evidence = None;
        decision.blocker = Some(reason.to_owned());
        result.blocked.insert(decision.cell.clone(), reason.to_owned());
    }
    if !keep_blocked {
        result.failures.clear();
        result.conflicts.clear();
        result.known_failures.clear();
    }
}

fn conclude(
    request: &VerificationRequest,
    evaluation: &VerificationRequest,
    mut result: VerificationResult,
    availability: SourceAvailability,
    consulted_inbox: Vec<ConsultedInboxRef>,
) -> VerificationResult {
    result.availability = availability;
    result.consulted_inbox = consulted_inbox;
    finish(request, evaluation, result)
}

async fn without_durable(
    evaluation: &VerificationRequest, git: &dyn GitObjects, mut found: Found, diagnostics: Vec<String>, round: u32,
) -> Result<VerificationResult, EvidenceError> {
    found.candidates.retain_mut(|candidate| {
        if let Source::Inbox { durable_ordering, .. } = &mut candidate.source {
            *durable_ordering = false;
            true
        } else {
            false
        }
    });
    rank(&mut found.candidates, git).await?;
    // Missing durable ordering cannot prove a pending pass or allow it to
    // supersede verified failures. Failures do not depend on retained bytes.
    found.retained.clear();
    let commands = CommandCandidates { artifacts: BTreeMap::new(), ..std::mem::take(&mut found.commands) };
    let mut result = decide_evaluation(evaluation, &found.candidates, &commands, git, &found.availability()).await?;
    let reason = diagnostics.last().expect("durable availability diagnostic").clone();
    result.rejections.extend(diagnostics);
    for decision in &mut result.decisions {
        if decision.blocker.is_none() {
            decision.state = CellState::Unavailable;
            decision.blocker = Some(reason.clone());
            result.blocked.insert(decision.cell.clone(), reason.clone());
        }
    }
    result.rounds = round;
    Ok(result)
}

/// The prefixes a reader consults, after verifying a pull request's facts
/// with the forge rather than taking a branch name from the caller.
async fn reader_scopes(
    forge: &dyn Forge,
    context: &RepositoryContext,
    scope: &Scope,
) -> Result<Vec<Scope>, EvidenceError> {
    match scope {
        Scope::Main => Ok(vec![Scope::Main]),
        Scope::Branch { .. } => Ok(vec![Scope::Main, scope.clone()]),
        Scope::PullRequest(number) => {
            let Some(facts) = forge.pull_request(*number).await? else {
                return Err(EvidenceError::InvalidInput(format!(
                    "pull request {number} is unknown to the forge"
                )));
            };
            if facts.head_repository_id != context.repository_id {
                return Err(EvidenceError::InvalidInput(format!(
                    "pull request {number} comes from repository {}; evidence is read only for \
                     same-repository pull requests",
                    facts.head_repository_id
                )));
            }
            let branch = facts.head_ref.strip_prefix("refs/heads/").unwrap_or(&facts.head_ref);
            Ok(vec![
                Scope::Main,
                Scope::PullRequest(*number),
                Scope::Branch {
                    digest: branch_digest(facts.head_repository_id, branch),
                },
            ])
        }
    }
}

/// One index key to read in every consulted scope.
struct Lookup {
    /// The key's cell (a narrowed probe's environment may differ from the
    /// requested cell's).
    cell: CellKey,
    inputs: InputDescriptor,
    /// The requested cells the lookup serves.
    found_for: Vec<CellKey>,
}

/// The input keys evidence of the plan cell `planned`, observed at `head`
/// (whose root tree is `tree`), is stored under. Writers record under every
/// descriptor returned and readers probe every one, so the two can never
/// disagree about where a cell's evidence lives.
///
/// A cell has its gate-input identity first, when the plan declares a
/// closure and the identity is provable at `head`, and always its exact
/// tree. A narrowed cell has both with its filter, and only the tree when
/// its plan runs input tests once: that key is probed in every environment,
/// while a writer records under its own.
///
/// A maintenance-bearing cell's identity key is its
/// [`super::maintenance_gate_identity`], whether or not the plan declares
/// a closure, and its narrowed key is probed only in its own environment
/// ([`probes_every_environment`]).
///
/// # Errors
///
/// Only when `git` cannot answer; an unprovable identity omits the
/// identity key instead.
pub async fn input_descriptors(
    git: &dyn GitObjects,
    plan: &Plan,
    planned: &PlannedCell,
    head: &ObjectId,
    tree: &ObjectId,
) -> Result<Vec<InputDescriptor>, EvidenceError> {
    let cell = &planned.cell;
    if let Some(filter) = &planned.test_filter {
        let mut descriptors = Vec::with_capacity(2);
        if let Some(inputs) = plan.inputs_of(planned)
            && let InputIdentity::Proved(identity) = gate_input_identity(git, head, &inputs).await?
        {
            descriptors.push(InputDescriptor::narrowed_identity(filter, identity));
        }
        descriptors.push(InputDescriptor::narrowed(filter, tree.clone()));
        return Ok(descriptors);
    }
    let mut descriptors = Vec::with_capacity(2);
    if let Some(maintenance) = super::maintenance_gate_identity(git, plan, planned, head).await? {
        if let InputIdentity::Proved(identity) = maintenance {
            descriptors.push(InputDescriptor::Identity(identity));
        }
    } else if let Some(inputs) = plan.cell_inputs(&cell.package, &cell.gate)
        && let InputIdentity::Proved(identity) = gate_input_identity(git, head, &inputs).await?
    {
        descriptors.push(InputDescriptor::Identity(identity));
    }
    descriptors.push(InputDescriptor::Tree(tree.clone()));
    Ok(descriptors)
}

/// The lookups of each resolved cell: its [`input_descriptors`], with a
/// `test-input` key probed in all four environments, for a plan whose
/// input tests run once, unless the cell is maintenance-bearing.
async fn lookups(
    git: &dyn GitObjects,
    request: &VerificationRequest,
    head_tree: &ObjectId,
) -> Result<Vec<Lookup>, EvidenceError> {
    let mut by_key: BTreeMap<(CellKey, String), Lookup> = BTreeMap::new();
    let mut add = |cell: CellKey, inputs: InputDescriptor, found_for: &CellKey| -> Result<(), EvidenceError> {
        let segments = inputs.segments()?.join("/");
        let entry = by_key.entry((cell.clone(), segments)).or_insert_with(|| Lookup {
            cell,
            inputs,
            found_for: Vec::new(),
        });
        if !entry.found_for.contains(found_for) {
            entry.found_for.push(found_for.clone());
        }
        Ok(())
    };
    for wanted in request.resolved_cells() {
        let planned = request.plan().cell(&wanted).expect("resolved cells are plan cells");
        let descriptors =
            input_descriptors(git, request.plan(), planned, request.head(), head_tree).await?;
        for descriptor in descriptors {
            for environment in planned.evidence_environments() {
                let cell = CellKey { environment: environment.to_owned(), ..wanted.clone() };
                add(cell, descriptor.clone(), &wanted)?;
            }
        }
    }
    Ok(by_key.into_values().collect())
}

/// The index keys an evaluation probes, and which of them the last listing
/// found.
struct Indexes {
    /// Every probed key, by scope label.
    probed: BTreeMap<String, BTreeSet<ObjectKey>>,
    present: BTreeMap<ObjectKey, ETag>,
}

impl Indexes {
    fn new<'a>(keys: &Keys, probes: impl Iterator<Item = (&'a Scope, &'a Lookup)>) -> Result<Self, EvidenceError> {
        let mut probed: BTreeMap<String, BTreeSet<ObjectKey>> = BTreeMap::new();
        for (scope, lookup) in probes {
            probed.entry(scope.label()).or_default().insert(keys.cell_index(scope, &lookup.cell, &lookup.inputs)?);
        }
        Ok(Self { probed, present: BTreeMap::new() })
    }

    /// Lists each scope from the longest prefix its probed keys share, so a
    /// request for one package does not page through every other one.
    async fn versions(&self, store: &dyn ObjectStore) -> Result<BTreeMap<ObjectKey, ETag>, EvidenceError> {
        let prefixes: Vec<ObjectKey> = self.probed.values().filter_map(shared_prefix).collect();
        let listings = in_parallel(prefixes.iter().map(|prefix| list_all(store, prefix)).collect()).await?;
        Ok(listings
            .into_iter()
            .flatten()
            .filter(|meta| self.contains(&meta.key))
            .map(|meta| (meta.key, meta.etag))
            .collect())
    }

    async fn list(&mut self, store: &dyn ObjectStore) -> Result<(), EvidenceError> {
        self.present = self.versions(store).await?;
        Ok(())
    }

    fn contains(&self, key: &ObjectKey) -> bool {
        self.probed.values().any(|keys| keys.contains(key))
    }
}

/// The longest prefix every key of a sorted set shares.
fn shared_prefix(keys: &BTreeSet<ObjectKey>) -> Option<ObjectKey> {
    let (first, last) = (&keys.first()?.0, &keys.last()?.0);
    let shared = first.chars().zip(last.chars()).take_while(|(one, other)| one == other).map(|(shared, _)| shared);
    Some(ObjectKey(shared.collect()))
}

/// The outputs of `reads` in the order given, whatever order they complete
/// in, with at most [`PARALLEL_READS`] running. The error returned is the
/// first in that order.
async fn in_parallel<T, F>(reads: Vec<F>) -> Result<Vec<T>, EvidenceError>
where
    F: Future<Output = Result<T, EvidenceError>>,
{
    stream::iter(reads).buffered(PARALLEL_READS).try_collect().await
}

/// What a listed index led to.
enum IndexRead {
    /// Deleted since it was listed.
    Vanished,
    /// It or its revision exists and does not validate.
    Unreadable(ETag, String),
    Record { version: ETag, revision: ObjectKey, record: Box<CellRecord> },
}

/// What one round read.
#[derive(Default)]
struct Found {
    candidates: Vec<Candidate>,
    /// `(observation, reference kind, reference)` to retrieved bytes.
    retained: BTreeMap<(String, ReferenceKind, String), Retained>,
    consulted: BTreeMap<ObjectKey, Option<ETag>>,
    /// Records that exist and do not validate, by the cells they concern.
    integrity: Vec<(Vec<CellKey>, String)>,
    /// Command observations of a reporting plan's lint and check cells.
    commands: CommandCandidates,
    /// Every attachment of every observation read, by observation ID; kept
    /// only by a reader that returns verified bytes.
    attachments: BTreeMap<String, Vec<Attachment>>,
}

impl Found {
    fn add_inbox(&mut self, candidate: &VerifiedInbox, lookups: &[Lookup]) -> Result<(), EvidenceError> {
        let submission = &candidate.submission;
        let manifest = submission.manifest();
        let mut matched: BTreeMap<(&str, &str), Vec<CellKey>> = BTreeMap::new();
        for lookup in lookups {
            let inputs = lookup.inputs.segments()?.join("/");
            for cell in &manifest.cells {
                if cell.cell == lookup.cell && cell.inputs == inputs {
                    matched.entry((&cell.cell.package, &cell.cell.gate)).or_default().extend(lookup.found_for.iter().cloned());
                    let commanded: Vec<&CellKey> =
                        lookup.found_for.iter().filter(|cell| commanded(cell)).collect();
                    if commanded.is_empty() {
                        continue;
                    }
                    let (groups, artifacts) = super::inbox::command_candidates(submission, &cell.cell, &cell.inputs)?;
                    for observation in groups.iter().flat_map(CommandGroup::observations) {
                        let id = observation.id();
                        let locator = format!("inbox:{}@{}#{id}", submission.reference(), submission.commit().0);
                        self.commands.locators.entry(id.to_owned()).or_insert((locator, None));
                    }
                    for found_for in commanded {
                        add_command_groups(self.commands.groups.entry(found_for.clone()).or_default(), &groups);
                    }
                    for (id, supplied) in artifacts {
                        self.commands.artifacts.entry(id).or_insert(supplied);
                    }
                }
            }
        }
        if matched.is_empty() {
            return Ok(());
        }
        for member in &manifest.collections {
            let bytes = submission.collection(&member.sha256).expect("validated collection is present");
            if super::inbox::command(bytes)?.is_some() {
                continue;
            }
            let original = parsed(bytes)?;
            let mut observations = Vec::new();
            let mut targets = BTreeSet::new();
            let mut proofs = BTreeMap::new();
            for observation in original.observations() {
                let Some(cells) = matched.get(&(observation.package(), observation.gate())) else { continue };
                targets.extend(cells.iter().cloned());
                for (kind, reference, digest) in references(observation) {
                    if let Some(bytes) = submission.attachment(&digest) {
                        let key = if kind == ReferenceKind::Report { reference } else { String::new() };
                        self.keep((observation.id().to_owned(), kind, key), Retained::Bytes(bytes.to_vec()));
                    }
                }
                if let Some(proof) = manifest.attempt_proofs.as_ref().and_then(|proofs| proofs.get(observation.id())) {
                    for reference in &proof.coverage.references {
                        if let Some(bytes) = submission.attachment(&reference.sha256) {
                            let key = (observation.id().to_owned(), ReferenceKind::AttemptProofMember, reference.name.clone());
                            self.keep(key, Retained::Bytes(bytes.to_vec()));
                        }
                    }
                    proofs.insert(observation.id().to_owned(), proof.clone());
                }
                observations.push(Json::Object(observation.value().clone()));
            }
            if !observations.is_empty() {
                let mut document = original.value().clone();
                document.insert("observations", Json::Array(observations));
                self.candidates.push(Candidate {
                    environment: manifest.environment.clone(), commit: manifest.source.head.clone(), rank: 0,
                    source: Source::Inbox { reference: submission.reference().to_owned(), commit: submission.commit().clone(), durable_ordering: true },
                    document: CandidateDocument::Value(Json::Object(document)), found_for: targets.into_iter().collect(),
                    proofs,
                });
            }
        }
        Ok(())
    }

    fn availability(&self) -> StoredAvailability<'_> {
        StoredAvailability {
            retained: &self.retained,
        }
    }

    fn keep(&mut self, key: (String, ReferenceKind, String), retained: Retained) {
        let better = matches!(retained, Retained::Bytes(_));
        match self.retained.get(&key) {
            Some(Retained::Bytes(_)) => {}
            Some(_) if !better => {}
            _ => {
                self.retained.insert(key, retained);
            }
        }
    }
}

/// Adds each of `new` to `groups` unless a held group already holds all its
/// observations, and drops held groups it holds all of: the same run read
/// from the inbox and from a record is one group.
fn add_command_groups(groups: &mut Vec<CommandGroup>, new: &[CommandGroup]) {
    let ids = |group: &CommandGroup| group.observations().iter().map(|observation| observation.id().to_owned()).collect::<BTreeSet<_>>();
    for group in new {
        let added = ids(group);
        if groups.iter().any(|held| ids(held).is_superset(&added)) {
            continue;
        }
        groups.retain(|held| !added.is_superset(&ids(held)));
        groups.push(group.clone());
    }
}

/// Availability from verified blobs: a reference with no attachment, an
/// unavailable attachment, or a missing blob is unretained.
struct StoredAvailability<'a> {
    retained: &'a BTreeMap<(String, ReferenceKind, String), Retained>,
}

impl StoredAvailability<'_> {
    fn get(&self, observation: &str, kind: ReferenceKind, reference: &str) -> Retained {
        self.retained
            .get(&(observation.to_owned(), kind, reference.to_owned()))
            .cloned()
            .unwrap_or_else(|| Retained::Unretained {
                holder: STORE.to_owned(),
            })
    }
}

impl Availability for StoredAvailability<'_> {
    fn report(&self, observation: &Observation, report: &ReportReference) -> Retained {
        self.get(observation.id(), ReferenceKind::Report, &report.path)
    }

    fn proof(&self, observation: &Observation, file: ProofFile) -> Retained {
        let kind = match file {
            ProofFile::ExpectedListing => ReferenceKind::ExpectedListing,
            ProofFile::CompletionRecord => ReferenceKind::CompletionRecord,
        };
        self.get(observation.id(), kind, "")
    }

    fn supplemental(&self, observation: &Observation, reference: &SupplementalRef) -> Retained {
        self.get(observation.id(), ReferenceKind::AttemptProofMember, &reference.name)
    }
}

/// A complete pass: the only test observation whose blobs are fetched.
fn proves(observation: &Observation) -> bool {
    observation.run_completion() == "complete" && observation.completion() == "complete" && observation.outcome() == "pass"
}

/// Whether `cell` is a lint or check, decided from command observations.
fn commanded(cell: &CellKey) -> bool {
    cell.gate == "lint" || cell.gate == "check"
}

struct Reader<'a> {
    store: &'a dyn ObjectStore,
    keys: Keys,
    context: &'a RepositoryContext,
    /// Blobs read and verified in this evaluation, with the version read,
    /// by SHA-256; `None` when absent. Never kept beyond one evaluation.
    blobs: HashMap<String, Option<(ETag, Vec<u8>)>>,
    /// Whether command groups are read (a reporting plan's lint and check).
    commands: bool,
    /// Whether [`Found::attachments`] is filled.
    keep_attachments: bool,
}

/// A body read to its end, refused once it passes its limit.
async fn read_body(key: &ObjectKey, mut body: ObjectBody) -> Result<Vec<u8>, EvidenceError> {
    let mut bytes = Vec::new();
    while let Some(chunk) = poll_fn(|context| body.chunks.as_mut().poll_next(context)).await {
        bytes.extend_from_slice(&chunk?);
        if bytes.len() as u64 > body.limit {
            return Err(EvidenceError::Malformed {
                key: key.0.clone(),
                reason: format!("is larger than the {}-byte limit", body.limit),
            });
        }
    }
    Ok(bytes)
}

impl Reader<'_> {
    async fn get(&self, key: &ObjectKey, limit: u64) -> Result<Option<(ETag, Result<Vec<u8>, String>)>, EvidenceError> {
        let Some(body) = self.store.get(key, limit).await? else {
            return Ok(None);
        };
        let etag = body.meta.etag.clone();
        match read_body(key, body).await {
            Ok(bytes) => Ok(Some((etag, Ok(bytes)))),
            Err(EvidenceError::Malformed { reason, .. }) => Ok(Some((etag, Err(reason)))),
            Err(other) => Err(other),
        }
    }

    /// The records of `probed`'s indexes, added to `found` in the order
    /// given. A key `indexes` did not list is recorded as absent.
    async fn read_indexes(
        &mut self, indexes: &Indexes, probed: &[(&Scope, &Lookup)], found: &mut Found,
    ) -> Result<(), EvidenceError> {
        let mut present = Vec::new();
        for (scope, lookup) in probed {
            let key = self.keys.cell_index(scope, &lookup.cell, &lookup.inputs)?;
            if indexes.present.contains_key(&key) {
                present.push((key, *scope, *lookup));
            } else {
                found.consulted.insert(key, None);
            }
        }
        let reads = in_parallel(present.iter().map(|(key, scope, lookup)| self.read_index(key, scope, lookup)).collect()).await?;
        let digests: Vec<String> = reads
            .iter()
            .zip(&present)
            .filter_map(|(read, (_, _, lookup))| match read {
                IndexRead::Record { record, .. } => Some(self.proof_blobs(record, lookup)),
                _ => None,
            })
            .flatten()
            .collect();
        self.fetch_blobs(digests).await?;
        for (read, (key, _, lookup)) in reads.into_iter().zip(present) {
            let version = match read {
                IndexRead::Vanished => None,
                IndexRead::Unreadable(version, reason) => {
                    found.integrity.push((lookup.found_for.clone(), format!("malformed-record: {}: {reason}", key.0)));
                    Some(version)
                }
                IndexRead::Record { version, revision, record } => {
                    self.add_record(&record, &key, &revision, lookup, found).await?;
                    Some(version)
                }
            };
            found.consulted.insert(key, version);
        }
        Ok(())
    }

    async fn read_index(&self, key: &ObjectKey, scope: &Scope, lookup: &Lookup) -> Result<IndexRead, EvidenceError> {
        let Some((version, bytes)) = self.get(key, CONTROL_DOCUMENT_LIMIT as u64).await? else {
            return Ok(IndexRead::Vanished);
        };
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(reason) => return Ok(IndexRead::Unreadable(version, reason)),
        };
        let index = match CellIndex::load(&bytes) {
            Ok(index) => index,
            Err(error @ DocumentError::Incompatible { .. }) => return Err(error.into_stored_error(&key.0)),
            Err(error) => return Ok(IndexRead::Unreadable(version, error.to_string())),
        };
        let revision = match index.revision_key(&self.keys, scope, &lookup.cell, &lookup.inputs, key) {
            Ok(revision) => revision,
            Err(EvidenceError::Malformed { reason, .. }) => return Ok(IndexRead::Unreadable(version, reason)),
            Err(error) => return Err(error),
        };
        let bytes = match self.get(&revision, RECORD_SIZE_LIMIT as u64).await? {
            None => {
                return Ok(IndexRead::Unreadable(version, format!("names revision {}, which is absent", revision.0)));
            }
            Some((_, Err(reason))) => {
                return Ok(IndexRead::Unreadable(version, format!("revision {}: {reason}", revision.0)));
            }
            Some((_, Ok(bytes))) => bytes,
        };
        match index.verify_record(&bytes, self.context.repository_id, scope, &lookup.cell, &lookup.inputs) {
            Ok(record) => Ok(IndexRead::Record { version, revision, record: Box::new(record) }),
            Err(error @ DocumentError::Incompatible { .. }) => Err(error.into_stored_error(&revision.0)),
            Err(error) => Ok(IndexRead::Unreadable(version, format!("revision {}: {error}", revision.0))),
        }
    }

    /// The blobs [`Self::attach`] and [`Self::read_commands`] will ask for.
    fn proof_blobs(&self, record: &CellRecord, lookup: &Lookup) -> Vec<String> {
        let tests = record.groups().iter().flat_map(|group| group.observations()).filter(|observation| proves(observation));
        let mut blobs: Vec<String> = tests
            .flat_map(|observation| record.attachments_of(observation.id()))
            .filter(|attachment| {
                !matches!(attachment.reference_kind, ReferenceKind::CommandStatus | ReferenceKind::CommandCompletion)
            })
            .filter_map(|attachment| attachment.proof())
            .map(|blob| blob.sha256.clone())
            .collect();
        if self.commands && lookup.found_for.iter().any(commanded) {
            let commands = record.command_groups().iter().flat_map(|group| group.observations());
            blobs.extend(
                commands
                    .filter(|observation| observation.body().outcome == "pass")
                    .flat_map(|observation| record.attachments_of(observation.id()))
                    .filter_map(|attachment| attachment.proof())
                    .map(|blob| blob.sha256.clone()),
            );
        }
        blobs
    }

    /// Reads the blobs not yet read in this evaluation, each once.
    async fn fetch_blobs(&mut self, digests: impl IntoIterator<Item = String>) -> Result<(), EvidenceError> {
        let mut wanted = Vec::new();
        for digest in digests.into_iter().collect::<BTreeSet<_>>() {
            if !self.blobs.contains_key(&digest) {
                wanted.push(digest);
            }
        }
        let read = in_parallel(wanted.iter().map(|digest| self.read_blob(digest)).collect()).await?;
        self.blobs.extend(wanted.into_iter().zip(read));
        Ok(())
    }

    async fn add_record(
        &mut self, record: &CellRecord, key: &ObjectKey, revision: &ObjectKey, lookup: &Lookup, found: &mut Found,
    ) -> Result<(), EvidenceError> {
        let header = record.header();
        self.attach(record, found).await?;
        if self.keep_attachments {
            for observation in record.groups().iter().flat_map(|group| group.observations()) {
                let kept = found.attachments.entry(observation.id().to_owned()).or_default();
                for attachment in record.attachments_of(observation.id()) {
                    if !kept.contains(attachment) {
                        kept.push(attachment.clone());
                    }
                }
            }
        }
        if self.commands {
            self.read_commands(record, key, revision, lookup, found).await?;
        }
        for group in record.groups() {
            let mut collection = Object::new();
            collection
                .insert("schema_version", Json::uint(3))
                .insert("environment", Json::string(group.environment()))
                .insert("head", Json::string(group.head()))
                .insert("tree", Json::string(group.tree()))
                .insert(
                    "observations",
                    Json::Array(
                        group
                            .observations()
                            .iter()
                            .map(|observation| Json::Object(observation.value().clone()))
                            .collect(),
                    ),
                );
            let proofs = group
                .observations()
                .iter()
                .filter_map(|observation| {
                    record.attempt_proof(observation.id()).map(|proof| (observation.id().to_owned(), proof.clone()))
                })
                .collect();
            found.candidates.push(Candidate {
                environment: header.cell.environment.clone(),
                commit: ObjectId(group.head().to_owned()),
                rank: 0,
                source: Source::Record {
                    index_key: key.0.clone(),
                    revision: revision.0.clone(),
                },
                document: CandidateDocument::Value(Json::Object(collection)),
                found_for: lookup.found_for.clone(),
                proofs,
            });
        }
        Ok(())
    }

    /// Fetches the blobs a pass would rest on. Only complete passes are
    /// asked about; a failure stays visible without its bytes.
    async fn attach(&mut self, record: &CellRecord, found: &mut Found) -> Result<(), EvidenceError> {
        for group in record.groups() {
            for observation in group.observations() {
                if !proves(observation) {
                    continue;
                }
                for attachment in record.attachments_of(observation.id()) {
                    let reference = match attachment.reference_kind {
                        ReferenceKind::Report | ReferenceKind::AttemptProofMember => attachment.original_reference.clone(),
                        ReferenceKind::ExpectedListing | ReferenceKind::CompletionRecord => String::new(),
                        ReferenceKind::CommandStatus | ReferenceKind::CommandCompletion => continue,
                    };
                    let retained = match attachment.proof() {
                        None => Retained::Unretained {
                            holder: STORE.to_owned(),
                        },
                        Some(blob) => match self.blob(&blob.sha256).await? {
                            Some(bytes) => Retained::Bytes(bytes),
                            None => Retained::Unretained {
                                holder: STORE.to_owned(),
                            },
                        },
                    };
                    found.keep(
                        (observation.id().to_owned(), attachment.reference_kind, reference),
                        retained,
                    );
                }
            }
        }
        Ok(())
    }

    /// Collects the record's command groups for the lint and check cells
    /// the lookup serves, with the status, completion, proof, and proof
    /// members of each complete pass. A failure needs none of them.
    async fn read_commands(
        &mut self,
        record: &CellRecord,
        key: &ObjectKey,
        revision: &ObjectKey,
        lookup: &Lookup,
        found: &mut Found,
    ) -> Result<(), EvidenceError> {
        let cells: Vec<&CellKey> = lookup.found_for.iter().filter(|cell| commanded(cell)).collect();
        if cells.is_empty() {
            return Ok(());
        }
        for group in record.command_groups() {
            for cell in &cells {
                add_command_groups(found.commands.groups.entry((*cell).clone()).or_default(), std::slice::from_ref(group));
            }
            for observation in group.observations() {
                let id = observation.id();
                found
                    .commands
                    .locators
                    .entry(id.to_owned())
                    .or_insert_with(|| (format!("r2:{}#{id}", key.0), Some(revision.0.clone())));
                if observation.body().outcome != "pass" || found.commands.artifacts.contains_key(id) {
                    continue;
                }
                let mut artifacts = CommandArtifacts { proof: record.attempt_proof(id).cloned(), ..CommandArtifacts::default() };
                for attachment in record.attachments_of(id) {
                    let Some(blob) = attachment.proof() else { continue };
                    let Some(bytes) = self.blob(&blob.sha256).await? else { continue };
                    match attachment.reference_kind {
                        ReferenceKind::CommandStatus => artifacts.status = Some(bytes),
                        ReferenceKind::CommandCompletion => artifacts.completion = Some(bytes),
                        ReferenceKind::AttemptProofMember => {
                            artifacts.supplemental.insert(attachment.original_reference.clone(), bytes);
                        }
                        ReferenceKind::Report | ReferenceKind::ExpectedListing | ReferenceKind::CompletionRecord => {}
                    }
                }
                found.commands.artifacts.insert(id.to_owned(), artifacts);
            }
        }
        Ok(())
    }

    async fn blob(&mut self, sha256: &str) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.blob_version(sha256).await?.map(|(_, bytes)| bytes))
    }

    /// [`Self::blob`], with the version it was read at.
    async fn blob_version(&mut self, sha256: &str) -> Result<Option<(ETag, Vec<u8>)>, EvidenceError> {
        if let Some(known) = self.blobs.get(sha256) {
            return Ok(known.clone());
        }
        let read = self.read_blob(sha256).await?;
        self.blobs.insert(sha256.to_owned(), read.clone());
        Ok(read)
    }

    async fn read_blob(&self, sha256: &str) -> Result<Option<(ETag, Vec<u8>)>, EvidenceError> {
        let key = self.keys.blob(sha256)?;
        Ok(match self.get(&key, MEMBER_LIMIT as u64).await? {
            None | Some((_, Err(_))) => None,
            // The resolver checks these bytes against the observation's own
            // digest; a blob whose bytes are not its name proves nothing.
            Some((etag, Ok(bytes))) => (biscuit_hash::sha256_hash_bytes(&bytes) == sha256).then_some((etag, bytes)),
        })
    }

    /// Reads `legacy/<environment>/<tree>.json`; `true` when it exists.
    async fn read_legacy(
        &mut self,
        environment: &str,
        head_tree: &ObjectId,
        request: &VerificationRequest,
        found: &mut Found,
    ) -> Result<bool, EvidenceError> {
        let key = self.keys.legacy(environment, head_tree)?;
        let read = self.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await?;
        found
            .consulted
            .insert(key.clone(), read.as_ref().map(|(etag, _)| etag.clone()));
        let Some((_, bytes)) = read else {
            return Ok(false);
        };
        let found_for: Vec<CellKey> = request
            .cells()
            .iter()
            .filter(|cell| cell.environment == environment)
            .cloned()
            .collect();
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(reason) => {
                found.integrity.push((found_for, format!("malformed-record: {}: {reason}", key.0)));
                return Ok(false);
            }
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let commit = crate::canonical::load_strict(&bytes, CONTROL_DOCUMENT_LIMIT)
            .ok()
            .and_then(|value| value.as_object()?.get("head")?.as_str().map(str::to_owned))
            .map(ObjectId)
            .filter(|id| id.to_raw().is_some())
            .unwrap_or_else(|| ObjectId("0".repeat(40)));
        found.candidates.push(Candidate {
            environment: environment.to_owned(),
            commit,
            rank: 0,
            source: Source::Legacy { key: key.0.clone() },
            document: CandidateDocument::Text(text),
            found_for,
            proofs: BTreeMap::new(),
        });
        Ok(true)
    }

    /// Whether every probed index has the version (or absence) `indexes`
    /// listed before the round read it, and every other consulted key the
    /// version it was read at.
    ///
    /// The two listings are compared with each other: every index version is
    /// written once, so a key both report at one version held it when it was
    /// read. An index that was listed and then read as absent changed.
    async fn unchanged(
        &self, indexes: &Indexes, consulted: &BTreeMap<ObjectKey, Option<ETag>>,
    ) -> Result<bool, EvidenceError> {
        if indexes.present.keys().any(|key| consulted.get(key) == Some(&None)) {
            return Ok(false);
        }
        if indexes.versions(self.store).await? != indexes.present {
            return Ok(false);
        }
        let others: Vec<(&ObjectKey, &Option<ETag>)> = consulted.iter().filter(|(key, _)| !indexes.contains(key)).collect();
        let now = in_parallel(others.iter().map(|(key, _)| self.store.head(key)).collect()).await?;
        Ok(others.iter().zip(now).all(|((_, read), now)| **read == now.map(|meta| meta.etag)))
    }
}

/// Presentation ranks from ancestry alone: a candidate is ranked by how many
/// other candidate commits descend from it, so the newest come first.
/// Lookup order never matters: candidates are sorted by rank, then by a
/// stable textual key.
async fn rank(candidates: &mut [Candidate], git: &dyn GitObjects) -> Result<(), EvidenceError> {
    let commits: BTreeSet<ObjectId> = candidates.iter().map(|candidate| candidate.commit.clone()).collect();
    let mut ranks: BTreeMap<ObjectId, usize> = BTreeMap::new();
    for commit in &commits {
        let mut newer = 0;
        for other in &commits {
            if other != commit && git.is_ancestor(commit, other).await? == Some(true) {
                newer += 1;
            }
        }
        ranks.insert(commit.clone(), newer);
    }
    for candidate in candidates.iter_mut() {
        candidate.rank = ranks[&candidate.commit];
    }
    let environment = |name: &str| ENVIRONMENTS.iter().position(|known| *known == name);
    let location = |candidate: &Candidate| match &candidate.source {
        Source::Record { index_key, .. } => index_key.clone(),
        Source::Legacy { key } => key.clone(),
        Source::Inbox { reference, .. } => reference.clone(),
        Source::Note => String::new(),
    };
    candidates.sort_by(|left, right| {
        (left.rank, environment(&left.environment), location(left), &left.commit)
            .cmp(&(right.rank, environment(&right.environment), location(right), &right.commit))
    });
    Ok(())
}

/// Keeps the first of candidates that are one document on one commit in one
/// environment, with every cell any of them was found for. A writer records
/// a cell under each of its input descriptors, so a head whose tree and
/// gate-input identity both match finds the same group twice; the Python
/// read that note once, and counting it twice would repeat its rejections.
fn merge_duplicates(candidates: &mut Vec<Candidate>) {
    let mut kept: Vec<Candidate> = Vec::with_capacity(candidates.len());
    for candidate in candidates.drain(..) {
        let same = kept.iter_mut().find(|other| {
            other.environment == candidate.environment
                && other.commit == candidate.commit
                && other.document == candidate.document
        });
        match same {
            Some(other) => {
                for cell in candidate.found_for {
                    if !other.found_for.contains(&cell) {
                        other.found_for.push(cell);
                    }
                }
                for (id, proof) in candidate.proofs {
                    other.proofs.entry(id).or_insert(proof);
                }
            }
            None => kept.push(candidate),
        }
    }
    *candidates = kept;
}

/// A record that exists and does not validate may hide a newer failure, so
/// the cells it concerns are refused, with the integrity problem visible.
fn apply_integrity(result: &mut VerificationResult, integrity: &[(Vec<CellKey>, String)]) {
    for (cells, reason) in integrity {
        result.rejections.push(reason.clone());
        result.accepted_evidence.retain(|accepted| !cells.contains(&accepted.cell));
        result.known_failures.retain(|cell, _| !cells.contains(cell));
        for cell in cells {
            result.failures.remove(cell);
            result.conflicts.remove(cell);
            result.unreadable.insert(cell.clone());
        }
        for decision in &mut result.decisions {
            let l1 = CellKey {
                gate: "L1".to_owned(),
                ..decision.cell.clone()
            };
            let check_through_l1 = decision.cell.gate == "check" && cells.contains(&l1);
            if cells.contains(&decision.cell) || check_through_l1 {
                decision.state = CellState::Rejected;
                decision.evidence = None;
                decision.blocker = Some(reason.clone());
                result.blocked.insert(decision.cell.clone(), reason.clone());
                if !decision.reasons.contains(reason) {
                    decision.reasons.push(reason.clone());
                }
            }
        }
    }
}

/// What `EvidenceClient::observe_cells` read in one stable round: the
/// verified observations behind every decision, and the bytes they cite.
#[derive(Debug, Clone, PartialEq)]
pub struct ObservedCells {
    /// The decisions `evaluate` would return for the same request read as
    /// `main` with no inbox. [`VerificationResult::consulted`] holds every
    /// index and legacy key read, the retained ones included, with the
    /// version that was rechecked; [`VerificationResult::rounds`] counts the
    /// rounds run. A cell in [`VerificationResult::unreadable`] has a record
    /// that did not validate, so its observations below may be incomplete.
    pub result: VerificationResult,
    /// The resolution behind [`Self::result`], with
    /// [`Resolution::observations`] for every cell that had a qualifying
    /// candidate.
    pub resolution: Resolution,
    /// Report bytes by observation ID, each verified against the digest and
    /// length its observation cites. A report that is no longer retained
    /// (or whose bytes differ) is absent; its observation stays visible.
    pub reports: BTreeMap<String, Vec<VerifiedBytes>>,
    /// Expected-listing bytes by observation ID, each verified against the
    /// observation's `proof.expected_listing_digest`.
    pub listings: BTreeMap<String, VerifiedBytes>,
    /// One entry per requested retained index key, in request order. Their
    /// observations grant no coverage credit: they are never candidates of
    /// [`Self::resolution`].
    pub retained: Vec<RetainedRecord>,
}

/// Bytes read from a content-named blob and verified against what an
/// observation cites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedBytes {
    /// The blob key.
    pub key: ObjectKey,
    /// The reference as the observation spells it (a report path; empty for
    /// an expected listing).
    pub reference: String,
    pub bytes: Vec<u8>,
    /// The version read. A blob is named by its content, so the version is
    /// never rechecked: other bytes cannot appear under the same name.
    pub version: ETag,
}

/// A retained `main/` index key, read under the canonical identity (cell
/// and input key) its key spells, which may no longer be the identity the
/// evaluated head's inputs produce.
#[derive(Debug, Clone, PartialEq)]
pub struct RetainedRecord {
    pub index: ObjectKey,
    pub coordinates: CellCoordinates,
    /// Every observation of its current revision that validates at its own
    /// tested revision ([`read_at_own_revision`]), with origin `retained`.
    pub observations: Vec<QualifiedObservation>,
    /// Why the record, or some of its observations, could not be read:
    /// absence, an integrity problem, or a refused observation.
    pub problems: Vec<String>,
}

/// `EvidenceClient::observe_cells`: [`evaluate_sources`] for `main` with no
/// inbox, keeping the resolution and returning the verified bytes its
/// observations cite, plus each `retained` index key read on its own.
pub(crate) async fn observe(
    context: &RepositoryContext,
    services: &Services,
    request: &VerificationRequest,
    retained: &[ObjectKey],
) -> Result<ObservedCells, EvidenceError> {
    if request.context() != context {
        return Err(EvidenceError::InvalidInput(format!(
            "the request is for repository {} ({}), and this client reads {} ({})",
            request.context().full_name,
            request.context().repository_id,
            context.full_name,
            context.repository_id
        )));
    }
    if request.scope() != &Scope::Main {
        return Err(EvidenceError::InvalidInput(format!(
            "observations are read for main only, not {}",
            request.scope().label()
        )));
    }
    let keys = Keys::new(context);
    let mut retained_lookups = Vec::with_capacity(retained.len());
    for key in retained {
        let Some(coordinates) = keys.parse_index(key).filter(|coordinates| coordinates.scope == Scope::Main) else {
            return Err(EvidenceError::InvalidInput(format!(
                "{} is not a main/ cell index key of {}",
                key.0, context.full_name
            )));
        };
        let lookup = Lookup { cell: coordinates.cell.clone(), inputs: coordinates.inputs.clone(), found_for: Vec::new() };
        retained_lookups.push((key.clone(), coordinates, lookup));
    }
    let git = services.git.as_ref();
    let evaluation = request.evaluation();
    let head = request.head();
    let Some(head_tree) = git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} is not a commit in this repository",
            head.0
        )));
    };
    let lookups = lookups(git, &evaluation, &head_tree).await?;
    let retained_probes = retained_lookups.iter().map(|(_, _, lookup)| lookup);
    let mut indexes = Indexes::new(&keys, lookups.iter().chain(retained_probes).map(|lookup| (&Scope::Main, lookup)))?;
    let probed: Vec<(&Scope, &Lookup)> = lookups.iter().map(|lookup| (&Scope::Main, lookup)).collect();
    let mut reader = Reader {
        store: services.store.as_ref(),
        keys,
        context,
        blobs: HashMap::new(),
        commands: evaluation.plan().generation().reports(),
        keep_attachments: true,
    };
    for round in 1..=FRESHNESS_ROUNDS {
        reader.blobs.clear();
        let mut found = Found::default();
        indexes.list(reader.store).await?;
        reader.read_indexes(&indexes, &probed, &mut found).await?;
        rank(&mut found.candidates, git).await?;
        merge_duplicates(&mut found.candidates);
        let (mut result, mut resolution) =
            decide_resolved(&evaluation, &found.candidates, &found.commands, git, &found.availability(), true).await?;
        // Version-1 receipts, exactly as `evaluate_sources` reads them.
        let environments: BTreeSet<String> = result
            .decisions
            .iter()
            .filter(|decision| decision.state != CellState::Accepted)
            .filter(|decision| {
                evaluation.plan().cell(&decision.cell).is_some_and(|planned| planned.test_filter.is_none())
            })
            .map(|decision| decision.cell.environment.clone())
            .collect();
        let mut legacy_found = false;
        for environment in &environments {
            legacy_found |= reader.read_legacy(environment, &head_tree, &evaluation, &mut found).await?;
        }
        if legacy_found {
            rank(&mut found.candidates, git).await?;
            merge_duplicates(&mut found.candidates);
            (result, resolution) =
                decide_resolved(&evaluation, &found.candidates, &found.commands, git, &found.availability(), true)
                    .await?;
        }
        apply_integrity(&mut result, &found.integrity);
        let resolution = resolution.expect("a kept resolution");

        let mut records = Vec::with_capacity(retained_lookups.len());
        for (key, coordinates, lookup) in &retained_lookups {
            let mut held = Found::default();
            reader.read_indexes(&indexes, &[(&Scope::Main, lookup)], &mut held).await?;
            let mut problems: Vec<String> = held.integrity.iter().map(|(_, reason)| reason.clone()).collect();
            if held.consulted.get(key) == Some(&None) {
                problems.push(format!("retained-record-absent: {} no longer exists", key.0));
            }
            let mut observations: Vec<QualifiedObservation> = Vec::new();
            for candidate in &held.candidates {
                let (read, rejections) = read_at_own_revision(candidate, head, git, &held.availability()).await?;
                for observation in read {
                    if !observations.iter().any(|known| known.identifier == observation.identifier) {
                        observations.push(observation);
                    }
                }
                problems.extend(rejections.into_iter().map(|rejection| rejection.message));
            }
            found.consulted.extend(held.consulted);
            for (id, attachments) in held.attachments {
                let kept = found.attachments.entry(id).or_default();
                for attachment in attachments {
                    if !kept.contains(&attachment) {
                        kept.push(attachment);
                    }
                }
            }
            records.push(RetainedRecord { index: key.clone(), coordinates: coordinates.clone(), observations, problems });
        }

        let cited = resolution
            .observations
            .values()
            .flat_map(|cell| &cell.qualified)
            .chain(records.iter().flat_map(|record| &record.observations));
        let (reports, listings) = reader.verified_bytes(cited, &found.attachments).await?;

        if !reader.unchanged(&indexes, &found.consulted).await? {
            continue;
        }
        result.consulted = found.consulted.into_iter().map(|(key, etag)| ConsultedVersion { key, etag }).collect();
        result.rounds = round;
        let availability = SourceAvailability {
            durable: SourceState::Available,
            inbox: SourceState::Unavailable(SourceOutage::NotConfigured),
        };
        let result = conclude(request, &evaluation, result, availability, Vec::new());
        return Ok(ObservedCells { result, resolution, reports, listings, retained: records });
    }
    Err(EvidenceError::Unavailable(format!(
        "evidence changed while it was read in each of {FRESHNESS_ROUNDS} evaluation rounds"
    )))
}

impl Reader<'_> {
    /// The report and expected-listing bytes `observations` cite, each
    /// verified against the observation's own digest (and length, for a
    /// report). Only record-sourced observations have stored attachments.
    async fn verified_bytes<'a>(
        &mut self,
        observations: impl Iterator<Item = &'a QualifiedObservation>,
        attachments: &BTreeMap<String, Vec<Attachment>>,
    ) -> Result<(BTreeMap<String, Vec<VerifiedBytes>>, BTreeMap<String, VerifiedBytes>), EvidenceError> {
        let mut reports: BTreeMap<String, Vec<VerifiedBytes>> = BTreeMap::new();
        let mut listings = BTreeMap::new();
        let mut done = BTreeSet::new();
        for qualified in observations {
            let Some(observation) = &qualified.observation else { continue };
            if !matches!(qualified.source, Source::Record { .. }) || !done.insert(observation.id().to_owned()) {
                continue;
            }
            let cited = observation.reports();
            let listing_digest = observation
                .proof()
                .and_then(|proof| proof.get(ProofFile::ExpectedListing.field()))
                .and_then(Json::as_str);
            for attachment in attachments.get(observation.id()).into_iter().flatten() {
                let Some(blob) = attachment.proof() else { continue };
                let wanted = match attachment.reference_kind {
                    ReferenceKind::Report => cited
                        .iter()
                        .find(|report| report.path == attachment.original_reference)
                        .map(|report| (report.sha256.as_str(), report.bytes)),
                    ReferenceKind::ExpectedListing => listing_digest.map(|digest| (digest, None)),
                    _ => None,
                };
                let Some((digest, length)) = wanted else { continue };
                let Some((version, bytes)) = self.blob_version(&blob.sha256).await? else { continue };
                if biscuit_hash::sha256_hash_bytes(&bytes) != digest
                    || length.is_some_and(|length| length != bytes.len() as u64)
                {
                    continue;
                }
                let verified = VerifiedBytes {
                    key: self.keys.blob(&blob.sha256)?,
                    reference: attachment.original_reference.clone(),
                    bytes,
                    version,
                };
                if attachment.reference_kind == ReferenceKind::Report {
                    let held = reports.entry(observation.id().to_owned()).or_default();
                    if !held.iter().any(|known| known.reference == verified.reference) {
                        held.push(verified);
                    }
                } else {
                    listings.entry(observation.id().to_owned()).or_insert(verified);
                }
            }
        }
        Ok((reports, listings))
    }
}
