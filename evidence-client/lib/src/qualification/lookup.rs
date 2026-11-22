//! `EvidenceClient::evaluate`: candidate discovery by R2 point lookups,
//! then [`super::decide`].
//!
//! Every read is a point `get` or `head`; nothing lists. A main reader
//! consults `main/`; a verified same-repository pull-request reader
//! consults `main/`, `prs/{number}/`, and its source branch's digest, and
//! collects every candidate before deciding, so a failure in its own prefix
//! is never hidden by a pass on main. Each index's version (or absence) is
//! recorded and rechecked before the result is returned; a change reruns
//! the evaluation, at most [`FRESHNESS_ROUNDS`] times.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::poll_fn;

use crate::canonical::{Json, Object};
use crate::client::Services;
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, CellIndex, CellRecord, CommandGroup, Document, DocumentError, ENVIRONMENTS,
    MEMBER_LIMIT, Observation, RECORD_SIZE_LIMIT, ReferenceKind, ReportReference, SupplementalRef,
};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::promotion::Forge;
use crate::provenance::DiscoveryBudget;
use crate::keys::{CellKey, InputDescriptor, Keys, RepositoryContext, Scope, branch_digest};
use crate::storage::{ETag, ObjectBody, ObjectKey, ObjectStore};

use super::inbox::{InboxReader, InboxSnapshot, VerifiedInbox, parsed, references};
use super::plan::{Plan, PlanGeneration, PlannedCell};
use super::{
    Availability, Candidate, CandidateDocument, CellState, CommandArtifacts, CommandCandidates,
    ConsultedInboxRef, ConsultedVersion, ProofFile, Retained, Source, SourceAvailability, SourceOutage,
    SourceState, VerificationRequest, VerificationResult, decide_evaluation, finish,
};

/// Evaluation rounds before a result that keeps changing is unavailable.
pub const FRESHNESS_ROUNDS: u32 = 3;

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
    let commands = evaluation.plan().generation() == PlanGeneration::V9;
    let mut reader = store.map(|store| Reader {
        store, keys: Keys::new(context), context, blobs: HashMap::new(), commands,
    });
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
            for scope in &scopes {
                for lookup in &lookups {
                    reader.read_index(scope, lookup, &mut found).await?;
                }
            }
            Ok::<_, EvidenceError>(())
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
        let unchanged = match reader.unchanged(&found.consulted).await {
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
/// A narrowed cell has exactly its filter and tree. Any other cell has its
/// gate-input identity first, when the plan declares a closure and the
/// identity is provable at `head`, and always its exact tree. A narrowed
/// key does not name an environment: a reader probes it in every
/// environment, while a writer records under its own.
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
        return Ok(vec![InputDescriptor::narrowed(filter, tree.clone())]);
    }
    let mut descriptors = Vec::with_capacity(2);
    if let Some(paths) = plan.input_paths(&cell.package, &cell.gate)
        && let InputIdentity::Proved(identity) =
            gate_input_identity(git, head, &paths, Some(&cell.gate)).await?
    {
        descriptors.push(InputDescriptor::Identity(identity));
    }
    descriptors.push(InputDescriptor::Tree(tree.clone()));
    Ok(descriptors)
}

/// The lookups of each resolved cell: its [`input_descriptors`], with a
/// narrowed key probed in all four environments.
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
            if matches!(descriptor, InputDescriptor::Narrowed { .. }) {
                for environment in ENVIRONMENTS {
                    let cell = CellKey {
                        environment: (*environment).to_owned(),
                        ..wanted.clone()
                    };
                    add(cell, descriptor.clone(), &wanted)?;
                }
            } else {
                add(wanted.clone(), descriptor, &wanted)?;
            }
        }
    }
    Ok(by_key.into_values().collect())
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
    /// Command observations of a version-9 plan's lint and check cells.
    commands: CommandCandidates,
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
                        lookup.found_for.iter().filter(|cell| cell.gate == "lint" || cell.gate == "check").collect();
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

struct Reader<'a> {
    store: &'a dyn ObjectStore,
    keys: Keys,
    context: &'a RepositoryContext,
    /// Blobs read and verified in this evaluation, by SHA-256; `None` when
    /// absent. Never kept beyond one evaluation.
    blobs: HashMap<String, Option<Vec<u8>>>,
    /// Whether command groups are read (a version-9 plan's lint and check).
    commands: bool,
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

    async fn read_index(&mut self, scope: &Scope, lookup: &Lookup, found: &mut Found) -> Result<(), EvidenceError> {
        let key = self.keys.cell_index(scope, &lookup.cell, &lookup.inputs)?;
        let integrity = |found: &mut Found, reason: String| {
            found
                .integrity
                .push((lookup.found_for.clone(), format!("malformed-record: {}: {reason}", key.0)));
        };
        let read = self.get(&key, CONTROL_DOCUMENT_LIMIT as u64).await?;
        found
            .consulted
            .insert(key.clone(), read.as_ref().map(|(etag, _)| etag.clone()));
        let Some((_, bytes)) = read else {
            return Ok(());
        };
        let bytes = match bytes {
            Ok(bytes) => bytes,
            Err(reason) => {
                integrity(found, reason);
                return Ok(());
            }
        };
        let index = match CellIndex::load(&bytes) {
            Ok(index) => index,
            Err(error @ DocumentError::Incompatible { .. }) => return Err(error.into_stored_error(&key.0)),
            Err(error) => {
                integrity(found, error.to_string());
                return Ok(());
            }
        };
        let expected = match index.revision_key(&self.keys, scope, &lookup.cell, &lookup.inputs, &key) {
            Ok(revision) => revision,
            Err(EvidenceError::Malformed { reason, .. }) => {
                integrity(found, reason);
                return Ok(());
            }
            Err(error) => return Err(error),
        };
        let revision = match self.get(&expected, RECORD_SIZE_LIMIT as u64).await? {
            None => {
                integrity(found, format!("names revision {}, which is absent", expected.0));
                return Ok(());
            }
            Some((_, Err(reason))) => {
                integrity(found, format!("revision {}: {reason}", expected.0));
                return Ok(());
            }
            Some((_, Ok(bytes))) => bytes,
        };
        let record = match index.verify_record(&revision, self.context.repository_id, scope, &lookup.cell, &lookup.inputs) {
            Ok(record) => record,
            Err(error @ DocumentError::Incompatible { .. }) => return Err(error.into_stored_error(&expected.0)),
            Err(error) => {
                integrity(found, format!("revision {}: {error}", expected.0));
                return Ok(());
            }
        };
        let header = record.header();
        self.attach(&record, found).await?;
        if self.commands {
            self.read_commands(&record, &key, &expected, lookup, found).await?;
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
                    revision: expected.0.clone(),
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
                let complete = observation.run_completion() == "complete" && observation.completion() == "complete";
                if !complete || observation.outcome() != "pass" {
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
        let cells: Vec<&CellKey> =
            lookup.found_for.iter().filter(|cell| cell.gate == "lint" || cell.gate == "check").collect();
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
        if let Some(known) = self.blobs.get(sha256) {
            return Ok(known.clone());
        }
        let key = self.keys.blob(sha256)?;
        let bytes = match self.get(&key, MEMBER_LIMIT as u64).await? {
            None | Some((_, Err(_))) => None,
            // The resolver checks these bytes against the observation's own
            // digest; a blob whose bytes are not its name proves nothing.
            Some((_, Ok(bytes))) => (biscuit_hash::sha256_hash_bytes(&bytes) == sha256).then_some(bytes),
        };
        self.blobs.insert(sha256.to_owned(), bytes.clone());
        Ok(bytes)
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

    /// Whether every consulted key still has the version it was read at.
    async fn unchanged(&self, consulted: &BTreeMap<ObjectKey, Option<ETag>>) -> Result<bool, EvidenceError> {
        for (key, etag) in consulted {
            let now = self.store.head(key).await?.map(|meta| meta.etag);
            if &now != etag {
                return Ok(false);
            }
        }
        Ok(true)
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
