//! The resolver: a port of `scripts/ci/local_evidence.py::{_resolve,
//! _read_note, _read_legacy, _read_collection, _report_problem,
//! _proof_problem, _plan_keys, _qualification, _observation_refusal,
//! _planned_features, _supersedes, _accepted_candidate, _accepted_cell,
//! _environment_mismatch, _revision_mismatch}` that produces the same
//! accepted entries and problem strings.
//!
//! Candidate *discovery* is not here: the note-era scan of annotated
//! ancestors is gone, and a caller hands in whatever it found (R2 point
//! lookups, or a test harness replaying notes). What survives unchanged is
//! qualification of each candidate and the order between attempts, which
//! comes only from Git ancestry, same-document retry links, and, between
//! record groups (in place of the link the note-era merge added), a later
//! attempt of the same hosted workflow run.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::canonical::python::{head as prefix, repr, repr_list, repr_string, str_of};
use crate::canonical::{Json, JsonString, Object, load_strict};
use crate::contracts::{
    AttemptProof, ExecutionMode, MEMBER_LIMIT, Observation, ParsedCollection, ReportReference,
    SupplementalRef, validate_receipt, FilterKind, TestFilter, narrows,
};
use crate::error::EvidenceError;
use crate::git_inputs::{CellInputs, GitObjects, InputIdentity, ObjectId, gate_input_identity};
use crate::keys::CellKey;

use super::execution::{Expectation, companion_only_refusal, test_refusal};
use super::lineage::HostedRun;
use super::plan::Plan;

const NOTES_PREFIX: &str = "refs/notes/ci-local";
/// `schema.UNRECORDED_MEASUREMENT`.
pub const UNRECORDED_MEASUREMENT: &str = "not recorded (v1 receipt)";

/// Where a candidate document was found. It decides how an accepted entry
/// names its evidence and how a problem names its document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// A Git note on `refs/notes/ci-local/<environment>`, attached to
    /// [`Candidate::commit`]: the note era, kept for parity and migration.
    Note,
    /// A verified immutable public inbox submission.
    Inbox { reference: String, commit: ObjectId, durable_ordering: bool },
    /// One collection group of an R2 cell record.
    Record { index_key: String, revision: String },
    /// An imported version-1 receipt at `legacy/<environment>/<tree>.json`.
    Legacy { key: String },
}

/// A document as the caller read it.
#[derive(Debug, Clone, PartialEq)]
pub enum CandidateDocument {
    /// Raw text, loaded strictly here so a malformed document is reported.
    Text(String),
    /// An already loaded document.
    Value(Json),
}

/// One document that may hold evidence for the requested cells.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// The environment the document was filed under (the notes ref, or the
    /// record key's environment), which a document must agree with.
    pub environment: String,
    /// The commit the document is attached to: a note's commit, or a record
    /// group's own original head.
    pub commit: ObjectId,
    /// Presentation order only: lower is newer. It sorts problems and picks
    /// which of several unordered passes is cited; it never decides which
    /// attempt supersedes another.
    pub rank: usize,
    pub source: Source,
    pub document: CandidateDocument,
    /// The requested cells the caller found this document under, so a
    /// document-level problem reaches their decisions. Empty for a scan.
    pub found_for: Vec<CellKey>,
    /// Attempt proofs of the document's observations, by observation ID.
    /// An observation without one is judged by its own fields alone.
    pub proofs: BTreeMap<String, AttemptProof>,
}

/// The proof document an observation's `proof` digest names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProofFile {
    ExpectedListing,
    CompletionRecord,
}

impl ProofFile {
    /// The `proof` member holding the digest.
    pub fn field(self) -> &'static str {
        match self {
            Self::ExpectedListing => "expected_listing_digest",
            Self::CompletionRecord => "completion_record_digest",
        }
    }

    /// `schema.PROOF_EXPECTED_FILE` / `PROOF_COMPLETION_FILE` for a cell.
    pub fn name(self, package: &str, gate: &str) -> String {
        match self {
            Self::ExpectedListing => format!("{package}-{gate}.expected.json"),
            Self::CompletionRecord => format!("{package}-{gate}.completion.json"),
        }
    }
}

/// What a caller could retrieve for one report or proof reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Retained {
    /// Bytes the caller read. The resolver checks them against the
    /// observation's own digest (and length, for a report).
    Bytes(Vec<u8>),
    /// The caller already checked these bytes against the original digest
    /// (the note era's artifact probe).
    Verified,
    /// The note era's acceptance of a directory on another host, which
    /// cannot be checked from here and was credited with its provenance.
    /// R2 evaluation never answers this: only verified bytes earn a pass.
    Unchecked,
    /// Nothing is retained; `holder` names where the bytes were expected.
    Unretained { holder: String },
    /// An artifact reference that cannot be retrieved.
    Unretrievable,
}

/// Report and proof availability. Asked only about a complete, passing
/// observation: a failure stays visible without any bytes.
pub trait Availability: Sync {
    fn report(&self, observation: &Observation, report: &ReportReference) -> Retained;
    /// `Unchecked` skips the proof check entirely, as the note era did for
    /// a producer whose proof it could not reach.
    fn proof(&self, observation: &Observation, file: ProofFile) -> Retained;
    /// The bytes an attempt proof cites. Without an answer a proof-bearing
    /// pass is refused, never credited.
    fn supplemental(&self, observation: &Observation, reference: &SupplementalRef) -> Retained {
        let _ = (observation, reference);
        Retained::Unretained { holder: "the evidence store".to_owned() }
    }
}

/// One problem string, and the cells whose decisions it concerns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rejection {
    /// Begins with a code from `schema.REJECTIONS` (or a storage code).
    pub message: String,
    pub cells: Vec<CellKey>,
}

/// A plan cell credited by a passing candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct AcceptedEvidence {
    pub cell: CellKey,
    /// The entry `verify_cells` returns: the cell result widened with
    /// `environment`, `origin`, `measurements`, and `evidence`.
    pub entry: Object,
    /// The observation ID, or the synthetic identifier of a receipt cell.
    pub identifier: String,
    pub origin: String,
    pub legacy: bool,
    pub test_filter: Option<TestFilter>,
    /// How the credited attempt executed, from its attempt proof; `None`
    /// for an attempt without one.
    pub execution: Option<ExecutionMode>,
}

/// Everything the resolver decided, before plan policy (reusability, the
/// check-covered-by-L1 rule) is applied per requested cell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Resolution {
    /// In cell-key order, as `verify_cells` returns them.
    pub accepted: Vec<AcceptedEvidence>,
    /// In the order `verify_cells` reports them.
    pub rejections: Vec<Rejection>,
    /// `blocking_evidence`: cells an unsuperseded failure, or results
    /// nothing orders, require to execute, with why.
    pub blocked: BTreeMap<CellKey, String>,
    pub known_failures: BTreeMap<CellKey, Object>,
    /// Identifiers of the candidates each cell considered, newest first.
    pub considered: BTreeMap<CellKey, Vec<String>>,
    /// The blocked cells whose survivors are unordered passes and failures.
    pub conflicts: BTreeSet<CellKey>,
    /// The blocked cells whose survivors all failed.
    pub failures: BTreeSet<CellKey>,
    /// The typed form of each [`Self::failures`] and [`Self::conflicts`]
    /// entry of [`Self::blocked`], with the same reason.
    pub blocking_evidence: BTreeMap<CellKey, BlockingEvidence>,
    /// Every cell with at least one qualifying candidate: those candidates
    /// before order reduction, and the ones no other supersedes. Every
    /// projection above is derived from these frontiers.
    pub observations: BTreeMap<CellKey, CellObservations>,
}

/// The hosted workflow run attempt that produced an observation, as hosted
/// ingestion verified it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostedAttempt {
    pub workflow: String,
    pub run_id: String,
    pub attempt: u64,
}

/// One candidate that qualified for a plan cell, pass or fail.
///
/// Qualification is the same as for pass credit (environment, revision,
/// input equivalence, plan features and backends, and, for a pass, verified
/// report and proof bytes); a refused candidate never appears here.
#[derive(Debug, Clone, PartialEq)]
pub struct QualifiedObservation {
    /// The plan cell it qualified for. A narrowed result may qualify for a
    /// cell of another environment than [`Self::environment`].
    pub cell: CellKey,
    /// The environment it ran on.
    pub environment: String,
    /// The observation ID, or the synthetic identifier of a receipt cell.
    pub identifier: String,
    /// `local` (exact tree, or narrowed), `prior-local` (an earlier commit
    /// with equal gate inputs), or `retained` (see `ObservedCells::retained`).
    pub origin: String,
    /// The recorded cell outcome (`pass` or `fail`).
    pub outcome: String,
    /// The tested commit.
    pub commit: ObjectId,
    /// Whether the tested tree is the evaluated head's tree.
    pub exact_tree: bool,
    /// Any non-empty `test_filter` narrows, including one that is not valid
    /// Unicode, which [`Self::test_filter`] cannot name.
    pub narrowed: bool,
    pub test_filter: Option<TestFilter>,
    pub source: Source,
    /// The locator an accepted entry's `evidence.ref` carries for it.
    pub reference: String,
    /// Every observation it retries through explicit `retry_of` links within
    /// its own document (the transitive chain), sorted by ID.
    pub retries: Vec<String>,
    pub hosted: Option<HostedAttempt>,
    /// How it executed, from its attempt proof; `None` without one.
    pub execution: Option<ExecutionMode>,
    /// A version-1 receipt's synthetic pass.
    pub legacy: bool,
    /// The recorded cell: counts, duration, failure fields, report name.
    pub cell_entry: Object,
    /// The validated observation; `None` for a receipt cell.
    pub observation: Option<Observation>,
}

/// A cell's qualifying candidates and the frontier ordering leaves.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CellObservations {
    /// In presentation order (newest first, then by identifier), which
    /// orders nothing.
    pub qualified: Vec<QualifiedObservation>,
    /// Positions in [`Self::qualified`] of the candidates no other
    /// supersedes. More than one survivor means nothing orders them.
    pub frontier: Vec<usize>,
}

impl CellObservations {
    /// The surviving candidates, in [`Self::qualified`] order.
    pub fn survivors(&self) -> impl Iterator<Item = &QualifiedObservation> {
        self.frontier.iter().map(|position| &self.qualified[*position])
    }
}

/// Why qualifying evidence blocks a cell: the only two dispositions that do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BlockingKind {
    /// Every surviving qualifying candidate failed.
    Failure,
    /// Surviving passes and failures that nothing orders.
    Conflict,
}

impl BlockingKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Failure => "failure",
            Self::Conflict => "conflict",
        }
    }
}

/// One surviving candidate behind a [`BlockingEvidence`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EvidenceReference {
    /// The full observation ID, or the synthetic identifier of a receipt
    /// cell.
    pub identifier: String,
    /// The locator an accepted entry's `evidence.ref` would carry for the
    /// same candidate.
    pub source: String,
}

/// A cell's typed blocking disposition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockingEvidence {
    pub kind: BlockingKind,
    /// The cell's `blocked` reason.
    pub reason: String,
    /// Nonempty and unique, in survivor order (`(rank, identifier)`).
    pub references: Vec<EvidenceReference>,
}

impl BlockingEvidence {
    /// `None` when no reference survives deduplication, so no blocking
    /// evidence is ever empty.
    pub fn new(kind: BlockingKind, reason: String, references: impl IntoIterator<Item = EvidenceReference>) -> Option<Self> {
        let mut seen = BTreeSet::new();
        let references: Vec<EvidenceReference> =
            references.into_iter().filter(|reference| seen.insert(reference.clone())).collect();
        (!references.is_empty()).then_some(Self { kind, reason, references })
    }
}

struct Entry {
    environment: String,
    commit: ObjectId,
    rank: usize,
    source: usize,
    exact_tree: String,
    cell: Object,
    observation: Option<Observation>,
    /// A receipt's `host`, for an accepted receipt cell.
    host: Option<Json>,
    legacy: bool,
    identifier: String,
    /// The transitive `retry_of` chain within its document, sorted.
    retries: Vec<String>,
    proof: Option<AttemptProof>,
}

impl Entry {
    fn text(&self, name: &str) -> &str {
        self.cell.get(name).and_then(Json::as_str).unwrap_or_default()
    }

    /// `bool(cell.get("test_filter"))`: any non-empty filter narrows, including
    /// one that is not valid Unicode, which [`Self::test_filter`] cannot name.
    fn is_narrowed(&self) -> bool {
        narrows(&self.cell)
    }

    /// The narrowing filter as text; `None` for a narrowed entry whose filter
    /// is not valid Unicode, which therefore stands in for no plan cell.
    fn test_filter(&self) -> Option<TestFilter> {
        TestFilter::of(&self.cell)
    }

    /// How a refusal names a narrowed entry's tests.
    fn narrowed_to(&self) -> &'static str {
        match self.test_filter().map(|filter| filter.kind) {
            Some(FilterKind::TestCode) => "the tests its change compiles",
            _ => "its test inputs",
        }
    }
}

struct Reader<'a> {
    head_tree: &'a ObjectId,
    wanted: &'a BTreeSet<CellKey>,
    git: &'a dyn GitObjects,
    availability: &'a dyn Availability,
    rejections: Vec<Rejection>,
}

/// Resolves `wanted` cells of `plan` at `head` among `candidates`.
///
/// Candidates are read in the order given (which orders the read-phase
/// problems); then each cell's qualifying candidates are resolved: one
/// supersedes another only by a retry link inside the same document, by a
/// later attempt of the same hosted workflow run at the same commit (between
/// record groups), or by strict Git ancestry. All-passing survivors credit
/// the cell; all-failing block it; a mix is `conflicting-evidence`. Every
/// cell's qualifying candidates and survivors are kept in
/// [`Resolution::observations`].
///
/// # Errors
///
/// [`EvidenceError::InvalidInput`] when `head` is not a commit `git` holds,
/// and any error `git` itself raises.
pub async fn resolve(
    plan: &Plan,
    head: &ObjectId,
    wanted: &BTreeSet<CellKey>,
    candidates: &[Candidate],
    git: &dyn GitObjects,
    availability: &dyn Availability,
) -> Result<Resolution, EvidenceError> {
    let Some(head_tree) = git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} does not resolve here, so no evidence about its cells can be read",
            prefix(&head.0, 9)
        )));
    };
    let mut reader = Reader {
        head_tree: &head_tree,
        wanted,
        git,
        availability,
        rejections: Vec::new(),
    };
    let mut entries = Vec::new();
    let mut seen: BTreeSet<(String, ObjectId, String)> = BTreeSet::new();
    for (index, candidate) in candidates.iter().enumerate() {
        for entry in reader.read(index, candidate).await? {
            // The same observation in two documents of one context is one
            // execution; crediting or failing it twice would be noise.
            let duplicate = entry.observation.is_some()
                && !seen.insert((
                    entry.identifier.clone(),
                    entry.commit.clone(),
                    entry.environment.clone(),
                ));
            if !duplicate {
                entries.push(entry);
            }
        }
    }
    let mut rejections = reader.rejections;

    let mut identities: HashMap<(ObjectId, CellInputs), InputIdentity> = HashMap::new();
    let mut maintenance: HashMap<CellKey, Option<InputIdentity>> = HashMap::new();
    let mut by_key: BTreeMap<CellKey, Vec<(usize, String, Option<String>)>> = BTreeMap::new();
    for (index, entry) in entries.iter().enumerate() {
        for (key, narrowed) in plan_keys(entry, plan, wanted) {
            let label = format!("{}/{}/{}", key.package, key.environment, key.gate);
            let exact = entry.exact_tree == head_tree.0;
            let expected = match maintenance.get(&key) {
                Some(expected) => expected.clone(),
                None => {
                    let planned = plan.cell(&key).expect("plan keys are plan cells");
                    let computed = super::maintenance_gate_identity(git, plan, planned, head).await?;
                    maintenance.insert(key.clone(), computed.clone());
                    computed
                }
            };
            let (origin, refusal) = match maintenance_refusal(entry, &key, expected.as_ref(), exact, &label) {
                Some(refused) => refused,
                None if expected.is_some() => qualify_proof(entry, &key, exact, plan, &label, availability),
                None => {
                    qualification(entry, &key, narrowed, exact, plan, head, &label, git, availability, &mut identities)
                        .await?
                }
            };
            by_key.entry(key).or_default().push((index, origin, refusal));
        }
    }

    let mut resolution = Resolution::default();
    let mut ancestry: HashMap<(ObjectId, ObjectId), bool> = HashMap::new();
    for (key, mut list) in by_key {
        list.sort_by(|left, right| {
            let (left, right) = (&entries[left.0], &entries[right.0]);
            (left.rank, &left.identifier).cmp(&(right.rank, &right.identifier))
        });
        resolution.considered.insert(
            key.clone(),
            list.iter().map(|(index, ..)| entries[*index].identifier.clone()).collect(),
        );
        let qualifying: Vec<&(usize, String, Option<String>)> =
            list.iter().filter(|(.., refusal)| refusal.is_none()).collect();
        let first_resolved = qualifying.iter().map(|(index, ..)| entries[*index].rank).min();
        for (index, _, refusal) in &list {
            if let Some(refusal) = refusal
                && first_resolved.is_none_or(|first| entries[*index].rank <= first)
            {
                rejections.push(Rejection {
                    message: refusal.clone(),
                    cells: vec![key.clone()],
                });
            }
        }
        if qualifying.is_empty() {
            continue;
        }
        let mut survivors = Vec::new();
        let mut frontier = Vec::new();
        for (position, entry) in qualifying.iter().enumerate() {
            let mut superseded = false;
            for (other_position, other) in qualifying.iter().enumerate() {
                if other_position != position
                    && supersedes(&entries[other.0], &entries[entry.0], candidates, git, &mut ancestry).await?
                {
                    superseded = true;
                    break;
                }
            }
            if !superseded {
                survivors.push(*entry);
                frontier.push(position);
            }
        }
        let qualified = qualifying
            .iter()
            .map(|(index, origin, _)| {
                let entry = &entries[*index];
                qualified_observation(entry, &candidates[entry.source], &key, origin, entry.exact_tree == head_tree.0)
            })
            .collect();
        resolution.observations.insert(key.clone(), CellObservations { qualified, frontier });
        let outcomes: BTreeSet<&str> = survivors
            .iter()
            .map(|(index, ..)| entries[*index].text("outcome"))
            .collect();
        let label = format!("{}/{}/{}", key.package, key.environment, key.gate);
        if outcomes.contains("pass") && outcomes.contains("fail") {
            rejections.push(Rejection {
                message: format!(
                    "conflicting-evidence: {label} has both passing and failing evidence for \
                     the same inputs and nothing orders them; it executes"
                ),
                cells: vec![key.clone()],
            });
            let reason = "passing and failing results for its inputs that nothing orders".to_owned();
            let references = survivor_references(&survivors, &entries, candidates);
            if let Some(evidence) = BlockingEvidence::new(BlockingKind::Conflict, reason.clone(), references) {
                resolution.blocking_evidence.insert(key.clone(), evidence);
            }
            resolution.conflicts.insert(key.clone());
            resolution.blocked.insert(key, reason);
            continue;
        }
        let (index, origin, _) = survivors[0];
        let entry = &entries[*index];
        if outcomes.contains("fail") {
            let reason = format!(
                "a later qualifying failure on {} ({}) that no passing retry supersedes",
                prefix(&entry.commit.0, 9),
                prefix(&entry.identifier, 12)
            );
            let candidate = &candidates[entry.source];
            if entry.observation.is_some() && matches!(candidate.source, Source::Record { .. } | Source::Inbox { .. }) {
                let mut evidence = accepted_entry(entry, candidate, &key, origin, entry.is_narrowed());
                evidence.insert("reason", reason.as_str());
                resolution.known_failures.insert(key.clone(), evidence);
            }
            let references = survivor_references(&survivors, &entries, candidates);
            if let Some(evidence) = BlockingEvidence::new(BlockingKind::Failure, reason.clone(), references) {
                resolution.blocking_evidence.insert(key.clone(), evidence);
            }
            resolution.failures.insert(key.clone());
            resolution.blocked.insert(key, reason);
            continue;
        }
        let narrowed = entry.is_narrowed();
        let candidate = &candidates[entry.source];
        resolution.accepted.push(AcceptedEvidence {
            entry: accepted_entry(entry, candidate, &key, origin, narrowed),
            cell: key,
            identifier: entry.identifier.clone(),
            origin: origin.clone(),
            legacy: entry.legacy,
            test_filter: entry.test_filter(),
            execution: entry.proof.as_ref().map(|proof| proof.execution.mode),
        });
    }
    resolution.rejections = rejections;
    Ok(resolution)
}

impl Reader<'_> {
    fn reject(&mut self, message: String, cells: Vec<CellKey>) {
        self.rejections.push(Rejection { message, cells });
    }

    async fn read(&mut self, source: usize, candidate: &Candidate) -> Result<Vec<Entry>, EvidenceError> {
        let environment = candidate.environment.as_str();
        let commit9 = prefix(&candidate.commit.0, 9).to_owned();
        let loaded;
        let document = match &candidate.document {
            CandidateDocument::Value(value) => value,
            CandidateDocument::Text(text) => match load_strict(text.as_bytes(), MEMBER_LIMIT) {
                Ok(value) => {
                    loaded = value;
                    &loaded
                }
                Err(problem) => {
                    self.reject(
                        format!(
                            "malformed-receipt: the {environment} note on {commit9} is not valid JSON ({})",
                            problem.message
                        ),
                        candidate.found_for.clone(),
                    );
                    return Ok(Vec::new());
                }
            },
        };
        let Some(object) = document.as_object() else {
            self.reject(
                format!("malformed-receipt: the {environment} note on {commit9} is not an object"),
                candidate.found_for.clone(),
            );
            return Ok(Vec::new());
        };
        let version = object.get("schema_version");
        if is_version(version, 1) {
            return Ok(self.read_legacy(source, candidate, object));
        }
        if is_version(version, 3) {
            return self.read_collection(source, candidate, document, object).await;
        }
        self.read_receipt(source, candidate, document, object).await
    }

    fn suffix(candidate: &Candidate) -> String {
        match &candidate.source {
            Source::Record { index_key, .. } => format!(" (record {index_key})"),
            Source::Inbox { reference, .. } => format!(" (inbox {reference})"),
            Source::Note | Source::Legacy { .. } => {
                format!(" (note on {})", prefix(&candidate.commit.0, 9))
            }
        }
    }

    async fn read_receipt(
        &mut self,
        source: usize,
        candidate: &Candidate,
        document: &Json,
        object: &Object,
    ) -> Result<Vec<Entry>, EvidenceError> {
        let problems = validate_receipt(document);
        let suffix = Self::suffix(candidate);
        let receipt_environment = str_of(object.get("environment"));
        let cells: Vec<&Object> = object
            .get("cells")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_object)
            .collect();
        let text = |cell: &Object, name: &str| {
            cell.get(name).and_then(Json::as_str).unwrap_or_default().to_owned()
        };
        if !problems.is_empty() {
            for problem in problems {
                self.reject(format!("{}{suffix}", problem.message), candidate.found_for.clone());
            }
            return Ok(Vec::new());
        }
        let completion = text(object, "completion");
        if completion != "complete" {
            self.reject(
                format!(
                    "incomplete-run: the {receipt_environment} run is {completion}; no cell of it is reusable{suffix}"
                ),
                candidate.found_for.clone(),
            );
            return Ok(Vec::new());
        }
        let mut terminal = Vec::new();
        let mut failures = Vec::new();
        for cell in &cells {
            let (package, gate) = (text(cell, "package"), text(cell, "gate"));
            let (cell_completion, outcome) = (text(cell, "completion"), text(cell, "outcome"));
            if cell_completion == "complete" && outcome == "pass" {
                terminal.push(*cell);
            } else if cell_completion == "complete" {
                failures.push(*cell);
                self.reject(
                    format!(
                        "failed-cell: {package}/{receipt_environment}/{gate} failed; failing evidence is diagnostic only{suffix}"
                    ),
                    candidate.found_for.clone(),
                );
            } else {
                self.reject(
                    format!(
                        "incomplete-run: {package}/{receipt_environment}/{gate} is {cell_completion}{suffix}"
                    ),
                    candidate.found_for.clone(),
                );
            }
        }
        terminal.extend(failures);
        if terminal.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(mismatch) = environment_mismatch(object, candidate) {
            self.reject(mismatch, candidate.found_for.clone());
            return Ok(Vec::new());
        }
        if let Some(mismatch) = revision_mismatch(object, candidate, self.git).await? {
            self.reject(mismatch, candidate.found_for.clone());
            return Ok(Vec::new());
        }
        Ok(terminal
            .into_iter()
            .map(|cell| {
                let filter = text(cell, "test_filter");
                let kind = if text(cell, "filter_kind") == "test-code" { "/test-code" } else { "" };
                Entry {
                    environment: candidate.environment.clone(),
                    commit: candidate.commit.clone(),
                    rank: candidate.rank,
                    source,
                    exact_tree: str_of(object.get("tree")),
                    identifier: format!(
                        "{}:{}:{}/{}/{filter}{kind}",
                        candidate.commit.0,
                        candidate.environment,
                        text(cell, "package"),
                        text(cell, "gate")
                    ),
                    cell: cell.clone(),
                    observation: None,
                    host: object.get("host").cloned(),
                    legacy: false,
                    retries: Vec::new(),
                    proof: None,
                }
            })
            .collect())
    }

    fn read_legacy(&mut self, source: usize, candidate: &Candidate, object: &Object) -> Vec<Entry> {
        let environment = candidate.environment.as_str();
        let claimed: Vec<CellKey> = self
            .wanted
            .iter()
            .filter(|key| key.environment == environment)
            .cloned()
            .collect();
        let mut concerned = candidate.found_for.clone();
        concerned.extend(claimed.iter().cloned());
        if let Some(mismatch) = environment_mismatch(object, candidate) {
            self.reject(mismatch, concerned);
            return Vec::new();
        }
        if object.get("tree").and_then(Json::as_str) != Some(self.head_tree.0.as_str()) {
            self.reject(
                format!(
                    "v1-not-equivalence-eligible: the {environment} version-1 receipt on {} \
                     tested tree {}, and a version-1 receipt is reusable only on exact tree identity",
                    prefix(&candidate.commit.0, 9),
                    prefix(&str_of(object.get("tree")), 9)
                ),
                concerned,
            );
            return Vec::new();
        }
        claimed
            .into_iter()
            .map(|key| {
                let mut cell = Object::new();
                cell.insert("package", Json::string(&key.package))
                    .insert("gate", Json::string(&key.gate))
                    .insert("outcome", "pass")
                    .insert("completion", "complete");
                Entry {
                    environment: candidate.environment.clone(),
                    commit: candidate.commit.clone(),
                    rank: candidate.rank,
                    source,
                    exact_tree: str_of(object.get("tree")),
                    identifier: format!(
                        "{}:{}:{}/{}/",
                        candidate.commit.0, candidate.environment, key.package, key.gate
                    ),
                    cell,
                    observation: None,
                    host: None,
                    legacy: true,
                    retries: Vec::new(),
                    proof: None,
                }
            })
            .collect()
    }

    async fn read_collection(
        &mut self,
        source: usize,
        candidate: &Candidate,
        document: &Json,
        object: &Object,
    ) -> Result<Vec<Entry>, EvidenceError> {
        let suffix = Self::suffix(candidate);
        let parsed = match ParsedCollection::from_value(document.clone()) {
            Ok(parsed) => parsed,
            Err(problems) => {
                let first = problems
                    .into_iter()
                    .next()
                    .map(|problem| problem.message)
                    .unwrap_or_default();
                self.reject(format!("{first}{suffix}"), candidate.found_for.clone());
                return Ok(Vec::new());
            }
        };
        if let Some(mismatch) = environment_mismatch(object, candidate) {
            self.reject(mismatch, candidate.found_for.clone());
            return Ok(Vec::new());
        }
        if let Some(mismatch) = revision_mismatch(object, candidate, self.git).await? {
            self.reject(mismatch, candidate.found_for.clone());
            return Ok(Vec::new());
        }
        let environment = candidate.environment.as_str();
        let links: HashMap<&str, Option<&str>> = parsed
            .observations()
            .iter()
            .map(|observation| (observation.id(), observation.retry_of()))
            .collect();
        let mut entries = Vec::new();
        for observation in parsed.observations() {
            let label = format!("{}/{environment}/{}", observation.package(), observation.gate());
            let mut concerned = candidate.found_for.clone();
            concerned.push(CellKey {
                package: observation.package().to_owned(),
                environment: environment.to_owned(),
                gate: observation.gate().to_owned(),
            });
            let id12 = prefix(observation.id(), 12);
            if observation.run_completion() != "complete" || observation.completion() != "complete" {
                let state = if observation.run_completion() == "complete" {
                    observation.completion()
                } else {
                    observation.run_completion()
                };
                self.reject(
                    format!("incomplete-run: {label} observation {id12} is {state}{suffix}"),
                    concerned,
                );
                continue;
            }
            if observation.outcome() == "pass" {
                if matches!(candidate.source, Source::Inbox { durable_ordering: false, .. }) {
                    continue;
                }
                let reason = match report_problem(observation, self.availability) {
                    Some(reason) => Some(reason),
                    None => proof_problem(observation, self.availability),
                };
                if let Some(reason) = reason {
                    self.reject(format!("{reason}{suffix}"), concerned);
                    continue;
                }
            } else {
                self.reject(
                    format!("failed-cell: {label} failed; failing evidence is diagnostic only"),
                    concerned,
                );
            }
            let mut retries = BTreeSet::new();
            let mut cursor = observation.retry_of();
            while let Some(id) = cursor {
                if !retries.insert(id.to_owned()) {
                    break;
                }
                cursor = links.get(id).copied().flatten();
            }
            let retries = retries.into_iter().collect();
            entries.push(Entry {
                environment: candidate.environment.clone(),
                commit: candidate.commit.clone(),
                rank: candidate.rank,
                source,
                exact_tree: str_of(object.get("tree")),
                cell: observation.cell().clone(),
                identifier: observation.id().to_owned(),
                observation: Some(observation.clone()),
                host: None,
                legacy: false,
                retries,
                proof: candidate.proofs.get(observation.id()).cloned(),
            });
        }
        Ok(entries)
    }
}

/// `schema.is_version`: an integer token equal to `expected`, never a
/// boolean or a float.
fn is_version(value: Option<&Json>, expected: u64) -> bool {
    value.and_then(Json::as_number).and_then(|number| number.integer_text())
        == Some(&*expected.to_string())
}

fn report_problem(observation: &Observation, availability: &dyn Availability) -> Option<String> {
    let label = format!(
        "{}/{} observation {}",
        observation.package(),
        observation.gate(),
        prefix(observation.id(), 12)
    );
    for report in observation.reports() {
        let path = repr_string(&JsonString::from(report.path.as_str()));
        match availability.report(observation, &report) {
            Retained::Verified | Retained::Unchecked => {}
            Retained::Unretrievable => {
                return Some(format!(
                    "observation-report-unavailable: {label} cites artifact {path}, which cannot be retrieved"
                ));
            }
            Retained::Unretained { holder } => {
                return Some(format!(
                    "observation-report-unavailable: {label} cites {path}, which {holder} no longer retains"
                ));
            }
            Retained::Bytes(content) => {
                if Some(content.len() as u64) != report.bytes
                    || biscuit_hash::sha256_hash_bytes(&content) != report.sha256
                {
                    return Some(format!(
                        "observation-report-unavailable: {label} cites {path}, whose bytes differ from the recorded digest"
                    ));
                }
            }
        }
    }
    None
}

fn proof_problem(observation: &Observation, availability: &dyn Availability) -> Option<String> {
    let proof = observation.proof()?;
    let (package, gate) = (observation.package(), observation.gate());
    let label = format!("{package}/{gate} observation {}", prefix(observation.id(), 12));
    for file in [ProofFile::ExpectedListing, ProofFile::CompletionRecord] {
        let field = file.field();
        let name = file.name(package, gate);
        let quoted = repr_string(&JsonString::from(name.as_str()));
        let content = match availability.proof(observation, file) {
            Retained::Unchecked => return None,
            Retained::Verified => continue,
            Retained::Unretained { holder } => {
                return Some(format!(
                    "observation-report-unavailable: {label} cites {quoted} as its {field}, which {holder} no longer retains"
                ));
            }
            Retained::Unretrievable => {
                return Some(format!(
                    "observation-report-unavailable: {label} cites {quoted} as its {field}, which cannot be retrieved"
                ));
            }
            Retained::Bytes(content) => content,
        };
        if proof.get(field).and_then(Json::as_str) != Some(&*biscuit_hash::sha256_hash_bytes(&content)) {
            return Some(format!(
                "observation-report-unavailable: {label} cites {quoted}, whose bytes differ from its {field}"
            ));
        }
        if file == ProofFile::CompletionRecord {
            let Ok(record) = load_strict(&content, MEMBER_LIMIT) else {
                return Some(format!(
                    "observation-proof-missing: {label} {quoted} is not a JSON document"
                ));
            };
            let certifies = record.as_object().is_some_and(|record| {
                record.get("complete") == Some(&Json::Bool(true))
                    && record.get("package").and_then(Json::as_str) == Some(package)
                    && record.get("gate").and_then(Json::as_str) == Some(gate)
            });
            if !certifies {
                return Some(format!(
                    "observation-proof-missing: {label} {quoted} does not certify this cell as complete"
                ));
            }
        }
    }
    None
}

fn environment_mismatch(document: &Object, candidate: &Candidate) -> Option<String> {
    let declared = document.get("environment");
    if declared.and_then(Json::as_str) == Some(candidate.environment.as_str()) {
        return None;
    }
    Some(format!(
        "environment-mismatch: the note on {} under {NOTES_PREFIX}/{} declares environment {}; \
         it is credited to neither",
        prefix(&candidate.commit.0, 9),
        candidate.environment,
        repr(declared)
    ))
}

async fn revision_mismatch(
    document: &Object,
    candidate: &Candidate,
    git: &dyn GitObjects,
) -> Result<Option<String>, EvidenceError> {
    let tree = git.commit_tree(&candidate.commit).await?;
    let head_matches = document.get("head").and_then(Json::as_str) == Some(candidate.commit.0.as_str());
    let tree_matches = tree.is_some_and(|tree| document.get("tree").and_then(Json::as_str) == Some(tree.0.as_str()));
    if head_matches && tree_matches {
        return Ok(None);
    }
    Ok(Some(format!(
        "revision-mismatch: the receipt on {} declares head {} and tree {}, which is not the \
         commit it is attached to",
        prefix(&candidate.commit.0, 9),
        prefix(&str_of(document.get("head")), 9),
        prefix(&str_of(document.get("tree")), 9)
    )))
}

/// `_plan_keys`: the plan cells a candidate may stand in for, and whether
/// it is narrowed. A narrowed result stands in only for a plan cell with
/// the identical package, gate, and filter (its kind included) that
/// [admits a run](super::plan::PlannedCell::admits_run_on) on its environment;
/// a maintenance cell is kept, to be refused by name.
fn plan_keys(entry: &Entry, plan: &Plan, wanted: &BTreeSet<CellKey>) -> Vec<(CellKey, bool)> {
    let (package, gate) = (entry.text("package"), entry.text("gate"));
    if entry.is_narrowed() {
        let Some(filter) = entry.test_filter() else {
            return Vec::new();
        };
        return plan
            .cells()
            .iter()
            .filter(|planned| {
                planned.test_filter.as_ref() == Some(&filter)
                    && (planned.admits_run_on(&entry.environment) || planned.maintenance_bearing())
                    && planned.cell.package == package
                    && planned.cell.gate == gate
                    && wanted.contains(&planned.cell)
            })
            .map(|planned| (planned.cell.clone(), true))
            .collect();
    }
    let key = CellKey {
        package: package.to_owned(),
        environment: entry.environment.clone(),
        gate: gate.to_owned(),
    };
    if wanted.contains(&key) {
        vec![(key, false)]
    } else {
        Vec::new()
    }
}

#[allow(clippy::too_many_arguments)]
async fn qualification(
    entry: &Entry,
    key: &CellKey,
    narrowed: bool,
    exact: bool,
    plan: &Plan,
    head: &ObjectId,
    label: &str,
    git: &dyn GitObjects,
    availability: &dyn Availability,
    identities: &mut HashMap<(ObjectId, CellInputs), InputIdentity>,
) -> Result<(String, Option<String>), EvidenceError> {
    let commit9 = prefix(&entry.commit.0, 9);
    let selected = plan.cell(key).filter(|_| narrowed);
    let exact_tree_only = narrowed && !selected.is_some_and(super::plan::PlannedCell::selected_tests_qualify_by_inputs);
    let origin = if exact_tree_only && !exact {
        return Ok((
            "local".to_owned(),
            Some(format!(
                "gate-inputs-changed: {label} was narrowed to {} on {commit9}, \
                 and a narrowed run proves only its exact tree",
                entry.narrowed_to()
            )),
        ));
    } else if exact {
        "local"
    } else {
        let (package, gate) = (entry.text("package"), entry.text("gate"));
        let inputs = selected.map_or_else(|| plan.cell_inputs(package, gate), |planned| plan.inputs_of(planned));
        let Some(inputs) = inputs else {
            return Ok((
                "prior-local".to_owned(),
                Some(format!(
                    "gate-inputs-changed: {label} was tested on {commit9}, and the plan {}, so \
                     equivalence with this head cannot be established",
                    if narrowed { "does not state every file its tests read" } else { "declares no build closure for it" }
                )),
            ));
        };
        let before = cached_identity(git, identities, &entry.commit, &inputs).await?;
        let after = cached_identity(git, identities, head, &inputs).await?;
        match (before, after) {
            (InputIdentity::Proved(before), InputIdentity::Proved(after)) => {
                if before != after {
                    return Ok((
                        "prior-local".to_owned(),
                        Some(format!(
                            "gate-inputs-changed: {label} was tested on {commit9}, whose gate \
                             inputs differ from this head's"
                        )),
                    ));
                }
            }
            (InputIdentity::Unproved(why), _) | (_, InputIdentity::Unproved(why)) => {
                return Ok((
                    "prior-local".to_owned(),
                    Some(format!(
                        "equivalence-unproved: {label} was tested on {commit9}, and its gate \
                         inputs cannot be compared with this head's: {why}"
                    )),
                ));
            }
        }
        "prior-local"
    };
    if let Some(observation) = &entry.observation
        && let Some(refusal) = observation_refusal(observation, key, plan, label)
    {
        return Ok((origin.to_owned(), Some(refusal)));
    }
    if entry.text("outcome") == "pass"
        && let Some(refusal) = execution_refusal(entry, key, plan, label, availability)
    {
        return Ok((origin.to_owned(), Some(refusal)));
    }
    Ok((origin.to_owned(), None))
}

/// Rule 9's binding of an entry to a cell, before its proof is judged:
/// `Some((origin, refusal))` when the entry and the cell disagree about
/// maintenance, `None` when the ordinary rules (no maintenance on either
/// side) or [`qualify_proof`] (an accepted binding) decide it.
///
/// `expected` is the cell's [`super::maintenance_gate_identity`] at the
/// head; `None` means the plan asks for ordinary work only. A maintenance
/// result never stands in for ordinary work, an ordinary result never for a
/// maintenance cell, and a maintenance result proves only its own
/// environment and its recorded identity, even on the exact tree. A
/// narrowed maintenance cell additionally needs the exact tree (its filter
/// was matched by [`plan_keys`]).
fn maintenance_refusal(
    entry: &Entry,
    key: &CellKey,
    expected: Option<&InputIdentity>,
    exact: bool,
    label: &str,
) -> Option<(String, Option<String>)> {
    let commit9 = prefix(&entry.commit.0, 9);
    let origin = if exact { "local" } else { "prior-local" }.to_owned();
    let report = entry.text("report");
    let recorded_maintenance = super::maintenance::is_maintenance_report(report);
    let refuse = |reason: String| Some((origin.clone(), Some(reason)));
    let Some(expected) = expected else {
        return recorded_maintenance.then(|| {
            (
                origin.clone(),
                Some(format!(
                    "maintenance-mismatch: {label} was tested on {commit9} by a maintenance run ({}), and the plan's \
                     cell asks for ordinary work that it does not prove",
                    repr_string(&JsonString::from(report))
                )),
            )
        });
    };
    if !recorded_maintenance {
        return refuse(format!(
            "maintenance-unproved: {label} was tested on {commit9} without its maintenance case results, so it \
             proves none of the cell's maintenance checks"
        ));
    }
    if entry.environment != key.environment {
        return refuse(format!(
            "maintenance-host: {label} is proved only by a run on {}, and this result ran on {}",
            key.environment, entry.environment
        ));
    }
    if entry.is_narrowed() && !exact {
        return refuse(format!(
            "gate-inputs-changed: {label} was narrowed to {} on {commit9}, and a narrowed run proves \
             only its exact tree",
            entry.narrowed_to()
        ));
    }
    match expected {
        InputIdentity::Proved(expected) if entry.text("gate_input_identity") == expected => None,
        InputIdentity::Proved(_) => refuse(format!(
            "gate-inputs-changed: {label} was tested on {commit9} with maintenance inputs or an invocation that \
             differ from this head's plan"
        )),
        InputIdentity::Unproved(why) => refuse(format!(
            "equivalence-unproved: {label} was tested on {commit9}, and its maintenance inputs cannot be read \
             at this head: {why}"
        )),
    }
}

/// The observation and execution checks every bound entry passes.
fn qualify_proof(
    entry: &Entry,
    key: &CellKey,
    exact: bool,
    plan: &Plan,
    label: &str,
    availability: &dyn Availability,
) -> (String, Option<String>) {
    let origin = if exact { "local" } else { "prior-local" }.to_owned();
    if let Some(observation) = &entry.observation
        && let Some(refusal) = observation_refusal(observation, key, plan, label)
    {
        return (origin, Some(refusal));
    }
    if entry.text("outcome") == "pass"
        && let Some(refusal) = execution_refusal(entry, key, plan, label, availability)
    {
        return (origin, Some(refusal));
    }
    (origin, None)
}

/// Why a passing entry's execution does not prove `key`, or `None`.
///
/// With an attempt proof, the proof is compared with the plan
/// ([`test_refusal`]). Without one (an observation no proof supplements, a
/// receipt, or a version-1 receipt) an older plan keeps the entry's earlier
/// standing, while a reporting plan leaves it unproved: no observation or
/// receipt field establishes checkout isolation or execution compatibility.
fn execution_refusal(
    entry: &Entry,
    key: &CellKey,
    plan: &Plan,
    label: &str,
    availability: &dyn Availability,
) -> Option<String> {
    let planned = plan.cell(key)?;
    let described = match &entry.observation {
        Some(observation) => format!("{label} observation {}", prefix(observation.id(), 12)),
        None if entry.legacy => format!("{label} version-1 receipt"),
        None => format!("{label} receipt"),
    };
    let (Some(proof), Some(observation)) = (&entry.proof, &entry.observation) else {
        if !plan.generation().reports() {
            return None;
        }
        if !planned.companions.is_empty() {
            let names: Vec<&str> = planned.companions.iter().map(|companion| companion.name.as_str()).collect();
            return Some(format!(
                "execution-companions: {described} carries no attempt proof of companion suite(s) {}",
                repr_list(&names)
            ));
        }
        return Some(format!(
            "execution-unproved: {described} carries no attempt proof, so it establishes neither checkout \
             isolation nor execution compatibility"
        ));
    };
    let expectation = Expectation { plan, planned, ran_on: &entry.environment, label: described };
    let available = |reference: &SupplementalRef| match availability.supplemental(observation, reference) {
        Retained::Bytes(bytes) => {
            bytes.len() as u64 == reference.bytes && biscuit_hash::sha256_hash_bytes(&bytes) == reference.sha256
        }
        Retained::Verified => true,
        Retained::Unchecked | Retained::Unretained { .. } | Retained::Unretrievable => false,
    };
    if planned.companions_only {
        return companion_only_refusal(proof, &expectation, &available);
    }
    test_refusal(proof, &expectation, &available)
}

async fn cached_identity(
    git: &dyn GitObjects,
    identities: &mut HashMap<(ObjectId, CellInputs), InputIdentity>,
    commit: &ObjectId,
    inputs: &CellInputs,
) -> Result<InputIdentity, EvidenceError> {
    let cache_key = (commit.clone(), inputs.clone());
    if let Some(found) = identities.get(&cache_key) {
        return Ok(found.clone());
    }
    let computed = gate_input_identity(git, commit, inputs).await?;
    identities.insert(cache_key, computed.clone());
    Ok(computed)
}

/// `local_evidence._observation_refusal`: why an observation does not
/// describe the work the plan cell `key` asks for (a backend it did not
/// prove, or other feature arguments), or `None`.
pub fn observation_refusal(
    observation: &Observation,
    key: &CellKey,
    plan: &Plan,
    label: &str,
) -> Option<String> {
    let planned = plan.cell(key)?;
    let id12 = prefix(observation.id(), 12);
    let proved: BTreeSet<&str> = observation
        .cell()
        .get("backends")
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_str)
        .collect();
    let missing: BTreeSet<&str> = planned
        .backends
        .iter()
        .map(String::as_str)
        .filter(|backend| !proved.contains(backend))
        .collect();
    if !missing.is_empty() {
        let missing: Vec<&str> = missing.into_iter().collect();
        return Some(format!(
            "incomplete-run: {label} observation {id12} did not prove backend(s) {}",
            repr_list(&missing)
        ));
    }
    let wanted = plan.planned_features(planned);
    let features = observation.value().get("features");
    let ran = features.map_or_else(|| Json::string(""), Clone::clone);
    if ran.as_str() != Some(wanted) {
        return Some(format!(
            "gate-inputs-changed: {label} observation {id12} ran with features {}, the plan's \
             cell uses {}",
            repr(Some(&ran)),
            repr_string(&JsonString::from(wanted))
        ));
    }
    None
}

/// What ordering reads of one candidate, whichever form holds it.
struct Comparable<'a> {
    commit: &'a ObjectId,
    environment: &'a str,
    identifier: &'a str,
    retries: &'a [String],
    recorded: bool,
    observation: Option<&'a Observation>,
    cell: &'a Object,
}

impl<'a> Comparable<'a> {
    fn of_entry(entry: &'a Entry, candidates: &[Candidate]) -> Self {
        Self {
            commit: &entry.commit,
            environment: &entry.environment,
            identifier: &entry.identifier,
            retries: &entry.retries,
            recorded: matches!(candidates[entry.source].source, Source::Record { .. }),
            observation: entry.observation.as_ref(),
            cell: &entry.cell,
        }
    }

    fn of_observation(observation: &'a QualifiedObservation) -> Self {
        Self {
            commit: &observation.commit,
            environment: &observation.environment,
            identifier: &observation.identifier,
            retries: &observation.retries,
            recorded: matches!(observation.source, Source::Record { .. }),
            observation: observation.observation.as_ref(),
            cell: &observation.cell_entry,
        }
    }
}

/// Whether `newer` supersedes `older` under the rule [`resolve`] applies:
/// an explicit retry link within one document, a later attempt of the same
/// hosted run between record groups of one commit, or strict Git ancestry
/// between different commits. Timestamps and presentation order never
/// order; missing ancestry objects order nothing.
///
/// # Errors
///
/// Any error `git` raises.
pub async fn observation_supersedes(
    newer: &QualifiedObservation,
    older: &QualifiedObservation,
    git: &dyn GitObjects,
) -> Result<bool, EvidenceError> {
    ordered(&Comparable::of_observation(newer), &Comparable::of_observation(older), git, &mut HashMap::new()).await
}

/// `_supersedes`: a retry link inside the same document of the same
/// environment, or strict Git ancestry between different commits. Missing
/// ancestry objects order nothing.
async fn supersedes(
    newer: &Entry,
    older: &Entry,
    candidates: &[Candidate],
    git: &dyn GitObjects,
    ancestry: &mut HashMap<(ObjectId, ObjectId), bool>,
) -> Result<bool, EvidenceError> {
    ordered(&Comparable::of_entry(newer, candidates), &Comparable::of_entry(older, candidates), git, ancestry).await
}

async fn ordered(
    newer: &Comparable<'_>,
    older: &Comparable<'_>,
    git: &dyn GitObjects,
    ancestry: &mut HashMap<(ObjectId, ObjectId), bool>,
) -> Result<bool, EvidenceError> {
    if newer.commit == older.commit {
        if newer.environment != older.environment {
            return Ok(false);
        }
        // The note era linked a re-run attempt to its predecessor with a
        // `retry_of` when the notes were merged (and left one published first
        // unordered); notes keep exactly that order. A record stores each
        // attempt as its own collection, so the resolver orders them.
        return Ok(newer.retries.iter().any(|id| id == older.identifier)
            || (newer.recorded && older.recorded && reruns(newer, older)));
    }
    let pair = (older.commit.clone(), newer.commit.clone());
    if let Some(known) = ancestry.get(&pair) {
        return Ok(*known);
    }
    let ordered = git.is_ancestor(older.commit, newer.commit).await? == Some(true);
    ancestry.insert(pair, ordered);
    Ok(ordered)
}

/// Whether `newer` is a later attempt of the hosted run that produced
/// `older`, with the same test filter ([`HostedRun::reruns`]).
fn reruns(newer: &Comparable<'_>, older: &Comparable<'_>) -> bool {
    let (Some(new), Some(old)) = (newer.observation, older.observation) else {
        return false;
    };
    let filter = |ordering: &Comparable<'_>| {
        ["test_filter", "filter_kind"].map(|name| ordering.cell.get(name).cloned())
    };
    match (HostedRun::of_observation(new), HostedRun::of_observation(old)) {
        (Some(new), Some(old)) => filter(newer) == filter(older) && new.reruns(&old),
        _ => false,
    }
}

fn qualified_observation(entry: &Entry, candidate: &Candidate, key: &CellKey, origin: &str, exact_tree: bool) -> QualifiedObservation {
    QualifiedObservation {
        cell: key.clone(),
        environment: entry.environment.clone(),
        identifier: entry.identifier.clone(),
        origin: origin.to_owned(),
        outcome: entry.text("outcome").to_owned(),
        commit: entry.commit.clone(),
        exact_tree,
        narrowed: entry.is_narrowed(),
        test_filter: entry.test_filter(),
        source: candidate.source.clone(),
        reference: evidence_ref(entry, candidate),
        retries: entry.retries.clone(),
        hosted: entry.observation.as_ref().and_then(HostedRun::of_observation).map(|run| HostedAttempt {
            workflow: run.workflow.to_owned(),
            run_id: run.run_id.to_owned(),
            attempt: run.attempt,
        }),
        execution: entry.proof.as_ref().map(|proof| proof.execution.mode),
        legacy: entry.legacy,
        cell_entry: entry.cell.clone(),
        observation: entry.observation.clone(),
    }
}

/// Reads `candidate` at its own tested revision and returns every
/// observation it holds that validates there, with the problems found.
///
/// The checks are the read phase of [`resolve`] (document shape, declared
/// environment, head and tree against Git, completeness, and for a pass its
/// report and proof bytes), but no plan is consulted: nothing returned here
/// qualifies for, or credits, any plan cell. `head` only decides
/// [`QualifiedObservation::exact_tree`]; [`QualifiedObservation::origin`]
/// is `retained` and [`QualifiedObservation::cell`] is the cell it ran as.
///
/// # Errors
///
/// [`EvidenceError::InvalidInput`] when `head` is not a commit `git` holds,
/// and any error `git` itself raises.
pub async fn read_at_own_revision(
    candidate: &Candidate,
    head: &ObjectId,
    git: &dyn GitObjects,
    availability: &dyn Availability,
) -> Result<(Vec<QualifiedObservation>, Vec<Rejection>), EvidenceError> {
    let Some(head_tree) = git.commit_tree(head).await? else {
        return Err(EvidenceError::InvalidInput(format!(
            "the head {} does not resolve here, so no evidence about its cells can be read",
            prefix(&head.0, 9)
        )));
    };
    // Only a version-1 receipt reads `wanted`; it names no observation, so
    // none is claimed for it.
    let wanted = BTreeSet::new();
    let mut reader = Reader { head_tree: &head_tree, wanted: &wanted, git, availability, rejections: Vec::new() };
    let entries = reader.read(0, candidate).await?;
    let mut seen = BTreeSet::new();
    let observations = entries
        .iter()
        .filter(|entry| entry.observation.is_some() && seen.insert(entry.identifier.clone()))
        .map(|entry| {
            let key = CellKey {
                package: entry.text("package").to_owned(),
                environment: entry.environment.clone(),
                gate: entry.text("gate").to_owned(),
            };
            qualified_observation(entry, candidate, &key, "retained", entry.exact_tree == head_tree.0)
        })
        .collect();
    Ok((observations, reader.rejections))
}

fn survivor_references(
    survivors: &[&(usize, String, Option<String>)],
    entries: &[Entry],
    candidates: &[Candidate],
) -> Vec<EvidenceReference> {
    survivors
        .iter()
        .map(|(index, ..)| {
            let entry = &entries[*index];
            EvidenceReference {
                identifier: entry.identifier.clone(),
                source: evidence_ref(entry, &candidates[entry.source]),
            }
        })
        .collect()
}

/// An accepted entry's `evidence.ref`.
fn evidence_ref(entry: &Entry, candidate: &Candidate) -> String {
    match &candidate.source {
        Source::Note => format!("{NOTES_PREFIX}/{}", entry.environment),
        Source::Record { index_key, .. } => format!("r2:{index_key}#{}", entry.identifier),
        Source::Legacy { key } => format!("r2:{key}"),
        Source::Inbox { reference, commit, .. } => format!("inbox:{reference}@{}#{}", commit.0, entry.identifier),
    }
}

fn accepted_entry(entry: &Entry, candidate: &Candidate, key: &CellKey, origin: &str, narrowed: bool) -> Object {
    let reference = evidence_ref(entry, candidate);
    if entry.legacy {
        let mut evidence = Object::new();
        evidence
            .insert("ref", Json::string(&reference))
            .insert("schema_version", Json::uint(1));
        let mut accepted = Object::new();
        accepted
            .insert("package", Json::string(&key.package))
            .insert("gate", Json::string(&key.gate))
            .insert("environment", Json::string(&key.environment))
            .insert("outcome", "pass")
            .insert("completion", "complete")
            .insert("origin", "local")
            .insert("measurements", UNRECORDED_MEASUREMENT)
            .insert("evidence", Json::Object(evidence));
        return accepted;
    }
    let counts = entry.cell.get("counts").and_then(Json::as_object);
    let count = |name: &str| str_of(counts.and_then(|counts| counts.get(name)));
    let mut measurements = format!(
        "{} test(s), {} failed, {}s",
        count("total"),
        count("failed"),
        str_of(entry.cell.get("duration_s"))
    );
    if narrowed {
        measurements.push_str(&format!(", narrowed, on {}", entry.environment));
    }
    let host = match &entry.observation {
        Some(observation) => observation.producer().get("host").cloned(),
        None => entry.host.clone(),
    };
    let mut evidence = Object::new();
    evidence
        .insert("ref", Json::string(&reference))
        .insert("commit", Json::string(&entry.commit.0))
        .insert("host", host.unwrap_or(Json::Null));
    if let Some(observation) = &entry.observation {
        evidence.insert("observation", Json::string(observation.id()));
    }
    match &candidate.source {
        Source::Record { revision, .. } => { evidence.insert("revision", Json::string(revision)); }
        Source::Inbox { reference, commit, .. } => {
            evidence.insert("inbox_ref", Json::string(reference)).insert("inbox_commit", Json::string(&commit.0));
        }
        _ => {}
    }
    let mut accepted = entry.cell.clone();
    accepted
        .insert("environment", Json::string(&key.environment))
        .insert("origin", Json::string(origin))
        .insert("measurements", Json::string(&measurements))
        .insert("evidence", Json::Object(evidence));
    accepted
}
