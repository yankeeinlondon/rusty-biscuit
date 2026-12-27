//! Plan transport: the versioned documents that let one planner reuse a
//! selection another planner published.
//!
//! - [`PlanningContext`] (`ci_planning_context` version 1) is everything a
//!   selection depends on. Its canonical text's SHA-256 is the lookup key.
//! - [`SelectionClaim`] (`plan_selection_claim` version 1) is a producer's
//!   claim that a selection answers a context; an inbox submission carries
//!   one beside the selection bytes.
//! - [`PlanEnvelope`] (`plan_context` version 1) is the lookup record stored
//!   at `plans/context/sha256/<context-sha256>.json`. It names the selection
//!   bytes stored at `plans/sha256/<selection-sha256>` and carries what a
//!   reader needs that must not change the key: the policy evaluation date,
//!   the next policy boundary, the member exclusion expiries, and the
//!   producer's provenance.
//! - [`PlanConflict`] (`plan_conflict` version 1) is the immutable marker at
//!   `plans/conflicts/sha256/<context-sha256>.json` that disables reuse of a
//!   context once two eligible producers disagreed on its selection.
//! - [`CommitPlan`] (`commit_plan` version 1) is the record at
//!   `plans/commits/<commit>.json` naming the one list of tests computed for
//!   a pushed commit.
//! - [`PlannerCompatibility`] (`ci_planner_compatibility` version 1) is the
//!   report a pinned planner install is checked against.
//!
//! Every document is read strictly (see [`crate::contracts::Document`]): the
//! version is checked before any other field, unknown fields are refused,
//! and an explicit `null` is only accepted where the field is nullable.
//! Lookup records and conflict markers are bounded by [`LOOKUP_SIZE_LIMIT`],
//! the same 8 MiB bound as the selection bytes.
//!
//! The behavior is described in `evidence-client/docs/plan-transport.md`.

use crate::canonical::{Json, Object, Problem, canonical, identity};
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, Document, ENVIRONMENTS, Fields, array, generation, git_object, header,
    nested, one_of, positive, problem, sha256, sorted_strings, string,
};
use crate::git_inputs::ObjectId;
use crate::qualification::PLAN_SIZE_LIMIT;

use super::{PolicyDate, READABLE_PLAN_SCHEMA_VERSIONS};

/// The bound on a lookup record or conflict marker, the same as on the
/// selection bytes it names.
pub const LOOKUP_SIZE_LIMIT: usize = PLAN_SIZE_LIMIT;

/// The build-key contract this client's planner writes
/// (`biscuit_hash::planned_build_key`).
pub const BUILD_KEY_VERSION: u64 = 1;

/// The GitHub events a planning context may be for.
pub const CONTEXT_EVENTS: &[&str] = &["pull_request", "push", "schedule", "workflow_dispatch"];

/// The admitted request modes of a manual post-merge dispatch.
pub const REQUEST_MODES: &[&str] = &["recheck", "full"];

/// How the change a context plans was established. Each kind has its own
/// identity, so an explicit full-workspace request, a verified empty diff,
/// and a missing base never share a lookup key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiffKind {
    /// The committed diff between `base` and `head`, with at least one path.
    Computed,
    /// The committed diff between `base` and `head` is verified empty.
    Empty,
    /// An explicit full-workspace request; no diff selects anything.
    FullWorkspace,
    /// The base is unknown or unreadable, so the caller's conservative
    /// selection applies.
    UnavailableBase,
}

impl DiffKind {
    pub const ALL: &'static [&'static str] = &["computed", "empty", "full_workspace", "unavailable_base"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Computed => "computed",
            Self::Empty => "empty",
            Self::FullWorkspace => "full_workspace",
            Self::UnavailableBase => "unavailable_base",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "computed" => Some(Self::Computed),
            "empty" => Some(Self::Empty),
            "full_workspace" => Some(Self::FullWorkspace),
            "unavailable_base" => Some(Self::UnavailableBase),
            _ => None,
        }
    }
}

/// The complete change inventory of a committed diff: changed paths, deleted
/// paths, and rename sources, each sorted and de-duplicated.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChangeInventory {
    changed: Vec<String>,
    deleted: Vec<String>,
    renamed_from: Vec<String>,
}

impl ChangeInventory {
    /// The inventory of three path lists, in any order and with repeats.
    pub fn new(changed: &[String], deleted: &[String], renamed_from: &[String]) -> Self {
        let sorted = |paths: &[String]| {
            let mut paths = paths.to_vec();
            paths.sort();
            paths.dedup();
            paths
        };
        Self { changed: sorted(changed), deleted: sorted(deleted), renamed_from: sorted(renamed_from) }
    }

    #[allow(missing_docs)]
    pub fn changed(&self) -> &[String] {
        &self.changed
    }

    #[allow(missing_docs)]
    pub fn deleted(&self) -> &[String] {
        &self.deleted
    }

    #[allow(missing_docs)]
    pub fn renamed_from(&self) -> &[String] {
        &self.renamed_from
    }

    /// Whether every list is empty.
    pub fn is_empty(&self) -> bool {
        self.changed.is_empty() && self.deleted.is_empty() && self.renamed_from.is_empty()
    }

    /// SHA-256 of the canonical text of
    /// `{"changed": [...], "deleted": [...], "renamed_from": [...]}`: each
    /// list is tagged by its key, so moving a path from one list to another
    /// changes the digest.
    pub fn sha256(&self) -> String {
        let list = |paths: &[String]| Json::Array(paths.iter().map(|path| Json::string(path)).collect());
        let mut object = Object::new();
        object
            .insert("changed", list(&self.changed))
            .insert("deleted", list(&self.deleted))
            .insert("renamed_from", list(&self.renamed_from));
        identity(&canonical(&Json::Object(object)))
    }
}

/// Everything a selection depends on (`ci_planning_context` version 1).
///
/// The lookup key is [`PlanningContext::sha256`]. Producer provenance, the
/// evaluation date, and other metadata that must not split identical
/// selections live in [`PlanEnvelope`], outside the context.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanningContext {
    /// The forge's stable numeric repository ID.
    pub repository_id: u64,
    /// The full integration ref the change targets (`refs/heads/main`).
    pub integration_ref: String,
    /// `None` exactly when [`DiffKind::UnavailableBase`].
    pub base: Option<ObjectId>,
    pub head: ObjectId,
    /// `head`'s tree.
    pub tree: ObjectId,
    pub diff_kind: DiffKind,
    /// [`ChangeInventory::sha256`] of the committed diff; the empty
    /// inventory's digest for every kind but [`DiffKind::Computed`].
    pub change_inventory_sha256: String,
    pub event: String,
    /// The admitted manual request mode, or `None` for any other request.
    pub request_mode: Option<String>,
    pub full_workspace: bool,
    /// The `ci:all-os` override.
    pub all_environments: bool,
    /// An explicit environment subset (a seed), sorted; empty for none.
    pub environments: Vec<String>,
    /// SHA-256 of the verified whole-run proof that removed already proven
    /// environments, or `None` when no proof was used.
    pub whole_run_proof: Option<String>,
    /// The planner implementation and the policy inputs it read.
    pub planner_policy_sha256: String,
    /// The effective gap and skip approvals at the policy date.
    pub approval_state_sha256: String,
    /// SHA-256 of the post-merge anchor and inherited-coverage state, or
    /// `None` for a request that inherits nothing.
    pub post_merge_proof: Option<String>,
    pub resolved_plan_version: u32,
    pub build_key_version: u64,
}

impl PlanningContext {
    /// The lookup key: SHA-256 of the canonical text.
    ///
    /// # Errors
    ///
    /// An invariant problem.
    pub fn sha256(&self) -> Result<String, crate::contracts::DocumentError> {
        Ok(self.digest()?.0)
    }

    fn read_body(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let integration_ref = fields.required("integration_ref", string);
        let base = fields.nullable("base", git_object);
        let head = fields.required("head", git_object);
        let tree = fields.required("tree", git_object);
        let diff_kind = fields.required("diff_kind", one_of(DiffKind::ALL));
        let change_inventory_sha256 = fields.required("change_inventory_sha256", sha256);
        let event = fields.required("event", one_of(CONTEXT_EVENTS));
        let request_mode = fields.nullable("request_mode", one_of(REQUEST_MODES));
        let full_workspace = fields.required("full_workspace", boolean);
        let all_environments = fields.required("all_environments", boolean);
        let environments = fields.required("environments", sorted_strings);
        let whole_run_proof = fields.nullable("whole_run_proof", sha256);
        let planner_policy_sha256 = fields.required("planner_policy_sha256", sha256);
        let approval_state_sha256 = fields.required("approval_state_sha256", sha256);
        let post_merge_proof = fields.nullable("post_merge_proof", sha256);
        let resolved_plan_version = fields.required("resolved_plan_version", plan_version);
        let build_key_version = fields.required("build_key_version", positive);
        Some(Self {
            repository_id: repository_id?,
            integration_ref: integration_ref?,
            base: base?.map(ObjectId),
            head: ObjectId(head?),
            tree: ObjectId(tree?),
            diff_kind: DiffKind::parse(&diff_kind?)?,
            change_inventory_sha256: change_inventory_sha256?,
            event: event?,
            request_mode: request_mode?,
            full_workspace: full_workspace?,
            all_environments: all_environments?,
            environments: environments?,
            whole_run_proof: whole_run_proof?,
            planner_policy_sha256: planner_policy_sha256?,
            approval_state_sha256: approval_state_sha256?,
            post_merge_proof: post_merge_proof?,
            resolved_plan_version: resolved_plan_version?,
            build_key_version: build_key_version?,
        })
    }

    fn problems_at(&self, at: &str) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut require = |valid: bool, member: &str, detail: &str| {
            if !valid {
                problems.push(problem("invalid-field", &format!("{at}/{member}"), detail));
            }
        };
        require(self.repository_id > 0, "repository_id", "must be a positive repository ID");
        require(integration_ref(&self.integration_ref), "integration_ref", "must be a full branch ref");
        for (member, id) in [("head", Some(&self.head)), ("tree", Some(&self.tree)), ("base", self.base.as_ref())] {
            require(id.is_none_or(|id| id.to_raw().is_some()), member, "must be a full Git object ID");
        }
        require(
            (self.diff_kind == DiffKind::UnavailableBase) == self.base.is_none(),
            "base",
            "must be null exactly when diff_kind is unavailable_base",
        );
        require(
            (self.diff_kind == DiffKind::FullWorkspace) == self.full_workspace,
            "full_workspace",
            "must be true exactly when diff_kind is full_workspace",
        );
        let empty = ChangeInventory::default().sha256();
        require(
            (self.diff_kind == DiffKind::Computed) != (self.change_inventory_sha256 == empty),
            "change_inventory_sha256",
            "must be the empty inventory's digest unless diff_kind is computed, and only then name paths",
        );
        require(CONTEXT_EVENTS.contains(&self.event.as_str()), "event", "must be a known event");
        require(
            self.request_mode.as_deref().is_none_or(|mode| REQUEST_MODES.contains(&mode)),
            "request_mode",
            "must be a known request mode",
        );
        require(
            self.environments.windows(2).all(|pair| pair[0] < pair[1])
                && self.environments.iter().all(|name| ENVIRONMENTS.contains(&name.as_str())),
            "environments",
            "must be sorted, unique, known environments",
        );
        require(
            READABLE_PLAN_SCHEMA_VERSIONS.contains(&self.resolved_plan_version),
            "resolved_plan_version",
            "must be a readable resolved-plan generation",
        );
        require(self.build_key_version > 0, "build_key_version", "must be a positive version");
        problems
    }

    fn body_object(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("integration_ref", self.integration_ref.as_str())
            .insert("base", self.base.as_ref().map(|id| id.0.as_str()))
            .insert("head", self.head.0.as_str())
            .insert("tree", self.tree.0.as_str())
            .insert("diff_kind", self.diff_kind.as_str())
            .insert("change_inventory_sha256", self.change_inventory_sha256.as_str())
            .insert("event", self.event.as_str())
            .insert("request_mode", self.request_mode.as_deref())
            .insert("full_workspace", self.full_workspace)
            .insert("all_environments", self.all_environments)
            .insert("environments", Json::Array(self.environments.iter().map(|name| Json::string(name)).collect()))
            .insert("whole_run_proof", self.whole_run_proof.as_deref())
            .insert("planner_policy_sha256", self.planner_policy_sha256.as_str())
            .insert("approval_state_sha256", self.approval_state_sha256.as_str())
            .insert("post_merge_proof", self.post_merge_proof.as_deref())
            .insert("resolved_plan_version", Json::uint(u64::from(self.resolved_plan_version)))
            .insert("build_key_version", Json::uint(self.build_key_version));
        object
    }
}

impl Document for PlanningContext {
    const KIND: &'static str = "ci_planning_context";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        Self::read_body(fields)
    }

    fn body(&self) -> Object {
        self.body_object()
    }

    fn invariants(&self) -> Vec<Problem> {
        self.problems_at("")
    }
}

/// Who produced a published selection, as the protected writer verified it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Producer {
    pub kind: ProducerKind,
    /// The inbox submission ID (its manifest SHA-256), or the workflow run
    /// as `<run_id>/<attempt>`.
    pub id: String,
    /// Unix seconds: the inbox ref's creation or the workflow run's start,
    /// as the forge reported it. Retention measures supersession from it.
    pub started_at: u64,
}

/// The verified source of a published selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProducerKind {
    /// A host's selection-carrying inbox submission.
    InboxSubmission,
    /// A trusted default-branch workflow run's pristine-selection artifact.
    WorkflowRun,
}

impl ProducerKind {
    pub const ALL: &'static [&'static str] = &["inbox_submission", "workflow_run"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::InboxSubmission => "inbox_submission",
            Self::WorkflowRun => "workflow_run",
        }
    }
}

impl Producer {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "producer", |fields| {
            let kind = fields.required("kind", one_of(ProducerKind::ALL));
            let id = fields.required("id", string);
            let started_at = fields.required("started_at", positive);
            let kind = match kind?.as_str() {
                "inbox_submission" => ProducerKind::InboxSubmission,
                _ => ProducerKind::WorkflowRun,
            };
            Some(Self { kind, id: id?, started_at: started_at? })
        })
    }

    fn problems(&self, at: &str) -> Vec<Problem> {
        let valid = match self.kind {
            ProducerKind::InboxSubmission => lower_hex(&self.id, 64),
            ProducerKind::WorkflowRun => workflow_run_id(&self.id),
        };
        let mut problems = Vec::new();
        if !valid {
            problems.push(problem(
                "invalid-field",
                &format!("{at}/id"),
                "must be a submission SHA-256 or a <run_id>/<attempt> pair of positive integers",
            ));
        }
        if self.started_at == 0 {
            problems.push(problem("invalid-field", &format!("{at}/started_at"), "must be positive"));
        }
        problems
    }

    pub fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("kind", self.kind.as_str())
            .insert("id", self.id.as_str())
            .insert("started_at", Json::uint(self.started_at));
        Json::Object(object)
    }
}

/// A time-bounded member exclusion and the last day it is valid.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ExclusionExpiry {
    pub package: String,
    pub expiry: PolicyDate,
}

impl ExclusionExpiry {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "exclusion expiry", |fields| {
            let package = fields.required("package", string);
            let expiry = fields.required("expiry", date);
            Some(Self { package: package?, expiry: expiry? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object.insert("package", self.package.as_str()).insert("expiry", self.expiry.to_string());
        Json::Object(object)
    }
}

/// Why a lookup record cannot be used on a given date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StalePolicy {
    /// The date is at or past the record's next policy boundary.
    Boundary { boundary: PolicyDate },
    /// A member exclusion in the snapshot has expired.
    Exclusion { package: String, expiry: PolicyDate },
}

impl std::fmt::Display for StalePolicy {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Boundary { boundary } => write!(formatter, "the policy boundary {boundary} has passed"),
            Self::Exclusion { package, expiry } => {
                write!(formatter, "the exclusion of {package} expired after {expiry}")
            }
        }
    }
}

/// A producer's claim that a selection answers a context
/// (`plan_selection_claim` version 1): everything in the lookup record except
/// the producer, whose identity the protected writer derives. A
/// selection-carrying inbox submission holds one as an attachment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionClaim {
    pub context: PlanningContext,
    /// SHA-256 of the pristine selection's canonical bytes.
    pub selection_sha256: String,
    /// The selection's length in bytes.
    pub selection_bytes: u64,
    /// The trusted UTC date the approvals were evaluated on.
    pub policy_evaluated_on: PolicyDate,
    /// The earliest later date on which the effective approvals change: the
    /// day after the earliest expiry. `None` when nothing expires.
    pub next_policy_boundary: Option<PolicyDate>,
    /// Every time-bounded exclusion of every workspace member, selected or
    /// not, sorted by package.
    pub exclusion_expiries: Vec<ExclusionExpiry>,
}

impl SelectionClaim {
    /// The key the claim's lookup record is stored under.
    ///
    /// # Errors
    ///
    /// An invariant problem of the context.
    pub fn context_sha256(&self) -> Result<String, crate::contracts::DocumentError> {
        self.context.sha256()
    }

    /// Whether the claim's policy snapshot still holds on `today`: before
    /// its next boundary, with no exclusion expired. A same-state later date
    /// keeps both the key and the record.
    ///
    /// # Errors
    ///
    /// The first [`StalePolicy`] found.
    pub fn current_on(&self, today: PolicyDate) -> Result<(), StalePolicy> {
        if let Some(boundary) = self.next_policy_boundary
            && today >= boundary
        {
            return Err(StalePolicy::Boundary { boundary });
        }
        match self.exclusion_expiries.iter().find(|exclusion| exclusion.expiry < today) {
            Some(exclusion) => Err(StalePolicy::Exclusion {
                package: exclusion.package.clone(),
                expiry: exclusion.expiry,
            }),
            None => Ok(()),
        }
    }

    /// The lookup record the protected writer stores for this claim.
    pub fn publish(self, producer: Producer) -> PlanEnvelope {
        PlanEnvelope { claim: self, producer }
    }

    fn read_members(fields: &mut Fields<'_>) -> Option<Self> {
        let context = fields.required("context", |value, pointer| {
            let mut nested = header(value, PlanningContext::KIND, pointer).map_err(|error| match error {
                crate::contracts::DocumentError::Invalid(problems) => problems,
                incompatible => vec![problem("schema-version", pointer, incompatible)],
            })?;
            let context = PlanningContext::read_body(&mut nested);
            nested.finish_nested()?;
            context.ok_or_else(Vec::new)
        });
        let selection_sha256 = fields.required("selection_sha256", sha256);
        let selection_bytes = fields.required("selection_bytes", positive);
        let policy_evaluated_on = fields.required("policy_evaluated_on", date);
        let next_policy_boundary = fields.nullable("next_policy_boundary", date);
        let exclusion_expiries =
            fields.required("exclusion_expiries", |value, pointer| array(value, pointer, ExclusionExpiry::read));
        Some(Self {
            context: context?,
            selection_sha256: selection_sha256?,
            selection_bytes: selection_bytes?,
            policy_evaluated_on: policy_evaluated_on?,
            next_policy_boundary: next_policy_boundary?,
            exclusion_expiries: exclusion_expiries?,
        })
    }

    fn members(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("context", self.context.to_json())
            .insert("selection_sha256", self.selection_sha256.as_str())
            .insert("selection_bytes", Json::uint(self.selection_bytes))
            .insert("policy_evaluated_on", self.policy_evaluated_on.to_string())
            .insert("next_policy_boundary", self.next_policy_boundary.map(|date| date.to_string()))
            .insert(
                "exclusion_expiries",
                Json::Array(self.exclusion_expiries.iter().map(ExclusionExpiry::to_json).collect()),
            );
        object
    }

    fn problems(&self) -> Vec<Problem> {
        let mut problems = self.context.problems_at("/context");
        let mut require = |valid: bool, pointer: &str, detail: &str| {
            if !valid {
                problems.push(problem("invalid-field", pointer, detail));
            }
        };
        require(lower_hex(&self.selection_sha256, 64), "/selection_sha256", "must be a SHA-256 digest");
        require(
            (1..=PLAN_SIZE_LIMIT as u64).contains(&self.selection_bytes),
            "/selection_bytes",
            "must be 1 to 8 MiB",
        );
        require(
            self.next_policy_boundary.is_none_or(|boundary| boundary > self.policy_evaluated_on),
            "/next_policy_boundary",
            "must be after policy_evaluated_on",
        );
        require(
            self.exclusion_expiries.windows(2).all(|pair| pair[0].package < pair[1].package),
            "/exclusion_expiries",
            "must be sorted by unique package",
        );
        require(
            self.exclusion_expiries.iter().all(|exclusion| exclusion.expiry >= self.policy_evaluated_on),
            "/exclusion_expiries",
            "must not hold an exclusion already expired on policy_evaluated_on",
        );
        if let Some(earliest) = self.exclusion_expiries.iter().map(|exclusion| exclusion.expiry).min() {
            require(
                // An exclusion expiring on 9999-12-31 never expires, so it
                // bounds nothing.
                earliest.next_day().is_none_or(|limit| self.next_policy_boundary.is_some_and(|boundary| boundary <= limit)),
                "/next_policy_boundary",
                "must be no later than the day after the earliest exclusion expiry",
            );
        }
        problems
    }
}

impl Document for SelectionClaim {
    const KIND: &'static str = "plan_selection_claim";
    const MAX_BYTES: usize = LOOKUP_SIZE_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        Self::read_members(fields)
    }

    fn body(&self) -> Object {
        self.members()
    }

    fn invariants(&self) -> Vec<Problem> {
        self.problems()
    }
}

/// The lookup record (`plan_context` version 1), stored at
/// `plans/context/sha256/<context-sha256>.json`: a [`SelectionClaim`] and
/// the producer the protected writer verified. On the wire the claim's
/// members sit beside `producer`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanEnvelope {
    pub claim: SelectionClaim,
    pub producer: Producer,
}

impl PlanEnvelope {
    /// The key the record is stored under.
    ///
    /// # Errors
    ///
    /// An invariant problem of the context.
    pub fn context_sha256(&self) -> Result<String, crate::contracts::DocumentError> {
        self.claim.context_sha256()
    }

    /// [`SelectionClaim::current_on`] of the record's claim.
    ///
    /// # Errors
    ///
    /// The first [`StalePolicy`] found.
    pub fn current_on(&self, today: PolicyDate) -> Result<(), StalePolicy> {
        self.claim.current_on(today)
    }
}

impl Document for PlanEnvelope {
    const KIND: &'static str = "plan_context";
    const MAX_BYTES: usize = LOOKUP_SIZE_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let claim = SelectionClaim::read_members(fields);
        let producer = fields.required("producer", Producer::read);
        Some(Self { claim: claim?, producer: producer? })
    }

    fn body(&self) -> Object {
        let mut object = self.claim.members();
        object.insert("producer", self.producer.to_json());
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = self.claim.problems();
        problems.extend(self.producer.problems("/producer"));
        problems
    }
}

/// Where a lookup candidate came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CandidateSource {
    /// The protected writer's lookup record.
    Published { producer: Producer },
    /// An eligible open inbox submission, by its ID, validated by the shared
    /// inbox reader but not yet ingested.
    OpenSubmission { submission_id: String },
}

/// One selection a reader found for a context, before admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub source: CandidateSource,
    pub claim: SelectionClaim,
    /// The selection bytes the claim names, or `None` when they are absent
    /// from their source (a pruned or never-written object).
    pub selection: Option<Vec<u8>>,
}

/// Everything a reader collected for one context: every candidate from every
/// source it could read, the conflict marker, and the sources it could not
/// read. Admission refuses to reuse anything when a needed source is
/// unavailable, a marker exists, or two candidates disagree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LookupSnapshot {
    pub candidates: Vec<Candidate>,
    pub conflict: Option<PlanConflict>,
    /// One line per source that could not be read completely (a transient,
    /// authorization, or partial-listing error).
    pub unavailable: Vec<String>,
}

/// The `kind` of the lookup snapshot file: what a reader holding the store
/// credential collected for one context key, handed to a planner process
/// that holds none.
pub const LOOKUP_SNAPSHOT_KIND: &str = "ci_planner_lookup_snapshot";

/// The bound on a lookup snapshot file. It is larger than
/// [`LOOKUP_SIZE_LIMIT`] because it carries every candidate's selection
/// bytes; a snapshot past it is refused rather than truncated.
pub const LOOKUP_SNAPSHOT_SIZE_LIMIT: usize = 64 * 1024 * 1024;

impl LookupSnapshot {
    /// The snapshot file (`ci_planner_lookup_snapshot` version 1) for this
    /// snapshot, collected for `context_sha256`, as canonical text:
    ///
    /// ```json
    /// {"candidates":[{"claim":{…},"selection":"<canonical plan text>",
    ///   "source":{"kind":"published","producer":{"id":"123/1","kind":"workflow_run","started_at":1763510400}}}],
    ///  "conflict":null,"context_sha256":"<lookup key>","kind":"ci_planner_lookup_snapshot",
    ///  "schema_version":1,"unavailable":[]}
    /// ```
    ///
    /// An open submission's source is `{"kind":"open_submission",
    /// "submission_id":"<sha256>"}`, and `selection` is `null` when the
    /// bytes are absent from their source. `ci-planner resolve
    /// --candidates` reads this file.
    ///
    /// # Errors
    ///
    /// A claim or marker that breaks its contract, a key that is not a
    /// SHA-256, selection bytes that are not UTF-8 (they cannot be a
    /// canonical plan; a reader records such a selection as `null`), or
    /// text past [`LOOKUP_SNAPSHOT_SIZE_LIMIT`].
    pub fn to_canonical(&self, context_sha256: &str) -> Result<String, crate::contracts::DocumentError> {
        use crate::contracts::DocumentError;
        if sha256(&Json::string(context_sha256), "/context_sha256").is_err() {
            return Err(DocumentError::one("invalid-field", "/context_sha256", "must be a SHA-256 digest"));
        }
        let mut candidates = Vec::with_capacity(self.candidates.len());
        for (index, candidate) in self.candidates.iter().enumerate() {
            candidate.claim.to_canonical()?;
            let selection = match &candidate.selection {
                None => Json::Null,
                Some(bytes) => Json::string(std::str::from_utf8(bytes).map_err(|_| {
                    DocumentError::one("invalid-field", &format!("/candidates/{index}/selection"), "is not UTF-8")
                })?),
            };
            let mut entry = Object::new();
            entry
                .insert("source", candidate.source.to_json())
                .insert("claim", candidate.claim.to_json())
                .insert("selection", selection);
            candidates.push(Json::Object(entry));
        }
        let conflict = match &self.conflict {
            None => Json::Null,
            Some(conflict) => {
                conflict.to_canonical()?;
                conflict.to_json()
            }
        };
        let version = generation(LOOKUP_SNAPSHOT_KIND).map_or(0, |generation| generation.version);
        let mut document = Object::new();
        document
            .insert("kind", LOOKUP_SNAPSHOT_KIND)
            .insert("schema_version", Json::uint(u64::from(version)))
            .insert("context_sha256", context_sha256)
            .insert("candidates", Json::Array(candidates))
            .insert("conflict", conflict)
            .insert("unavailable", Json::Array(self.unavailable.iter().map(|line| Json::string(line)).collect()));
        let text = canonical(&Json::Object(document));
        if text.len() > LOOKUP_SNAPSHOT_SIZE_LIMIT {
            return Err(DocumentError::one(
                "document-too-large",
                "",
                format_args!(
                    "is {} canonical bytes, over the {LOOKUP_SNAPSHOT_SIZE_LIMIT}-byte limit for a {LOOKUP_SNAPSHOT_KIND}",
                    text.len()
                ),
            ));
        }
        Ok(text)
    }

    /// Reads a snapshot file of at most [`LOOKUP_SNAPSHOT_SIZE_LIMIT`]
    /// bytes: the context key it was collected for, and the snapshot.
    ///
    /// # Errors
    ///
    /// A loader problem, an incompatible version, or every field problem.
    pub fn load(bytes: &[u8]) -> Result<(String, Self), crate::contracts::DocumentError> {
        let value = crate::canonical::load_strict(bytes, LOOKUP_SNAPSHOT_SIZE_LIMIT)
            .map_err(|found| crate::contracts::DocumentError::Invalid(vec![found]))?;
        Self::from_value(&value)
    }

    /// [`Self::load`] of an already loaded document. Every nested claim and
    /// marker is read strictly, with its problems located under its member.
    ///
    /// # Errors
    ///
    /// As [`Self::load`], without the loader's problems.
    pub fn from_value(value: &Json) -> Result<(String, Self), crate::contracts::DocumentError> {
        let mut fields = header(value, LOOKUP_SNAPSHOT_KIND, "")?;
        let context_sha256 = fields.required("context_sha256", sha256);
        let candidates = fields.required("candidates", |value, pointer| array(value, pointer, Candidate::read));
        let conflict = fields.nullable("conflict", nested_document::<PlanConflict>);
        let unavailable = fields.required("unavailable", |value, pointer| array(value, pointer, string));
        fields.finish()?;
        let (Some(context_sha256), Some(candidates), Some(conflict), Some(unavailable)) =
            (context_sha256, candidates, conflict, unavailable)
        else {
            return Err(crate::contracts::DocumentError::Invalid(Vec::new()));
        };
        Ok((context_sha256, Self { candidates, conflict, unavailable }))
    }
}

impl Candidate {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "candidate", |fields| {
            let source = fields.required("source", CandidateSource::read);
            let claim = fields.required("claim", nested_document::<SelectionClaim>);
            let selection = fields.nullable("selection", |value, pointer| match value.as_str() {
                Some(text) => Ok(text.as_bytes().to_vec()),
                None => Err(vec![problem("invalid-field", pointer, "must be the selection's text or null")]),
            });
            Some(Self { source: source?, claim: claim?, selection: selection? })
        })
    }
}

impl CandidateSource {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "candidate source", |fields| {
            let kind = fields.required("kind", one_of(&["published", "open_submission"]));
            let producer = fields.optional("producer", Producer::read);
            let submission = fields.optional("submission_id", sha256);
            match (kind?.as_str(), producer?, submission?) {
                ("published", Some(producer), None) => Some(Self::Published { producer }),
                ("open_submission", None, Some(submission_id)) => Some(Self::OpenSubmission { submission_id }),
                ("published", ..) => {
                    fields.problem("producer", "invalid-field", "a published source names only its producer");
                    None
                }
                _ => {
                    fields.problem("submission_id", "invalid-field", "an open submission names only its submission_id");
                    None
                }
            }
        })
    }

    /// The source as the snapshot file spells it.
    pub fn to_json(&self) -> Json {
        let mut object = Object::new();
        match self {
            Self::Published { producer } => {
                object.insert("kind", "published").insert("producer", producer.to_json());
            }
            Self::OpenSubmission { submission_id } => {
                object.insert("kind", "open_submission").insert("submission_id", submission_id.as_str());
            }
        }
        Json::Object(object)
    }
}

/// A versioned document nested under `pointer`, its problems relocated there.
fn nested_document<T: Document>(value: &Json, pointer: &str) -> Result<T, Vec<Problem>> {
    T::from_value(value).map_err(|error| match error {
        crate::contracts::DocumentError::Invalid(problems) => problems
            .into_iter()
            .map(|found| Problem::new(&found.code, &format!("{pointer}{}", found.pointer), found.message))
            .collect(),
        incompatible => vec![Problem::new("schema-version", pointer, incompatible.to_string())],
    })
}

/// One side of a [`PlanConflict`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictingSelection {
    pub selection_sha256: String,
    pub producer: Producer,
}

impl ConflictingSelection {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "conflicting selection", |fields| {
            let selection_sha256 = fields.required("selection_sha256", sha256);
            let producer = fields.required("producer", Producer::read);
            Some(Self { selection_sha256: selection_sha256?, producer: producer? })
        })
    }

    fn to_json(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("selection_sha256", self.selection_sha256.as_str())
            .insert("producer", self.producer.to_json());
        Json::Object(object)
    }
}

/// The immutable conflict marker (`plan_conflict` version 1) at
/// `plans/conflicts/sha256/<context-sha256>.json`. Its presence disables
/// shared reuse of the context, whatever the lookup record says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanConflict {
    pub context_sha256: String,
    /// The selection the lookup record names.
    pub published: ConflictingSelection,
    /// The disagreeing selection.
    pub conflicting: ConflictingSelection,
    /// Unix seconds when the protected writer recorded the marker.
    pub recorded_at: u64,
}

impl Document for PlanConflict {
    const KIND: &'static str = "plan_conflict";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let context_sha256 = fields.required("context_sha256", sha256);
        let published = fields.required("published", ConflictingSelection::read);
        let conflicting = fields.required("conflicting", ConflictingSelection::read);
        let recorded_at = fields.required("recorded_at", positive);
        Some(Self {
            context_sha256: context_sha256?,
            published: published?,
            conflicting: conflicting?,
            recorded_at: recorded_at?,
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("context_sha256", self.context_sha256.as_str())
            .insert("published", self.published.to_json())
            .insert("conflicting", self.conflicting.to_json())
            .insert("recorded_at", Json::uint(self.recorded_at));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if !lower_hex(&self.context_sha256, 64) {
            problems.push(problem("invalid-field", "/context_sha256", "must be a SHA-256 digest"));
        }
        if self.published.selection_sha256 == self.conflicting.selection_sha256 {
            problems.push(problem("invalid-field", "/conflicting/selection_sha256", "must differ from the published selection"));
        }
        problems.extend(self.published.producer.problems("/published/producer"));
        problems.extend(self.conflicting.producer.problems("/conflicting/producer"));
        if self.recorded_at == 0 {
            problems.push(problem("invalid-field", "/recorded_at", "must be positive"));
        }
        problems
    }
}

/// The one list of tests of a pushed commit (`commit_plan` version 1), at
/// `plans/commits/<commit>.json`. Written create-only: a commit never has a
/// second list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitPlan {
    /// The commit the list was computed for.
    pub head: ObjectId,
    /// The resolved plan stored at `plans/sha256/<plan_sha256>`.
    pub plan_sha256: String,
    /// Unix seconds when it was stored.
    pub recorded_at: u64,
}

impl Document for CommitPlan {
    const KIND: &'static str = "commit_plan";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let head = fields.required("head", git_object);
        let plan_sha256 = fields.required("plan_sha256", sha256);
        let recorded_at = fields.required("recorded_at", positive);
        Some(Self { head: ObjectId(head?), plan_sha256: plan_sha256?, recorded_at: recorded_at? })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("head", self.head.0.as_str())
            .insert("plan_sha256", self.plan_sha256.as_str())
            .insert("recorded_at", Json::uint(self.recorded_at));
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if !lower_hex(&self.head.0, 40) {
            problems.push(problem("invalid-field", "/head", "must be a 40-digit lowercase commit ID"));
        }
        if !lower_hex(&self.plan_sha256, 64) {
            problems.push(problem("invalid-field", "/plan_sha256", "must be a SHA-256 digest"));
        }
        if self.recorded_at == 0 {
            problems.push(problem("invalid-field", "/recorded_at", "must be positive"));
        }
        problems
    }
}

/// The planner compatibility report (`ci_planner_compatibility` version 1),
/// printed by `ci-planner compatibility --json`. A pinned install is checked
/// against it before any plan is emitted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlannerCompatibility {
    /// The planner crate version.
    pub planner_version: String,
    /// Resolved-plan generations read, sorted.
    pub plan_read: Vec<u32>,
    /// Resolved-plan generations written, sorted.
    pub plan_write: Vec<u32>,
    pub plan_default_write: u32,
    pub context_version: u32,
    pub envelope_version: u32,
    pub conflict_version: u32,
    /// The `inbox_submission` generation read.
    pub inbox_protocol: u32,
    /// The gate-input policy document's `schema_version`.
    pub gate_input_policy_version: u64,
    /// SHA-256 of the gate-input policy embedded in this build.
    pub gate_input_policy_sha256: String,
    pub build_key_version: u64,
    /// The planner's embedded selection-code digest.
    pub implementation_sha256: String,
}

impl PlannerCompatibility {
    /// The report for a planner built against this client, with the
    /// planner's own version, written generations, and implementation digest.
    pub fn current(planner_version: &str, plan_write: &[u32], plan_default_write: u32, implementation_sha256: &str) -> Self {
        let version = |kind: &str| generation(kind).map_or(0, |found| found.version);
        let policy = crate::git_inputs::policy_digest().to_owned();
        let policy_version = crate::git_inputs::POLICY_SCHEMA_VERSION;
        let mut plan_read = READABLE_PLAN_SCHEMA_VERSIONS.to_vec();
        plan_read.sort_unstable();
        let mut plan_write = plan_write.to_vec();
        plan_write.sort_unstable();
        Self {
            planner_version: planner_version.to_owned(),
            plan_read,
            plan_write,
            plan_default_write,
            context_version: version(PlanningContext::KIND),
            envelope_version: version(PlanEnvelope::KIND),
            conflict_version: version(PlanConflict::KIND),
            inbox_protocol: version("inbox_submission"),
            gate_input_policy_version: policy_version,
            gate_input_policy_sha256: policy,
            build_key_version: BUILD_KEY_VERSION,
            implementation_sha256: implementation_sha256.to_owned(),
        }
    }
}

impl Document for PlannerCompatibility {
    const KIND: &'static str = "ci_planner_compatibility";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let planner_version = fields.required("planner_version", string);
        let plan_read = fields.required("plan_read", versions);
        let plan_write = fields.required("plan_write", versions);
        let plan_default_write = fields.required("plan_default_write", version32);
        let context_version = fields.required("context_version", version32);
        let envelope_version = fields.required("envelope_version", version32);
        let conflict_version = fields.required("conflict_version", version32);
        let inbox_protocol = fields.required("inbox_protocol", version32);
        let gate_input_policy_version = fields.required("gate_input_policy_version", positive);
        let gate_input_policy_sha256 = fields.required("gate_input_policy_sha256", sha256);
        let build_key_version = fields.required("build_key_version", positive);
        let implementation_sha256 = fields.required("implementation_sha256", sha256);
        Some(Self {
            planner_version: planner_version?,
            plan_read: plan_read?,
            plan_write: plan_write?,
            plan_default_write: plan_default_write?,
            context_version: context_version?,
            envelope_version: envelope_version?,
            conflict_version: conflict_version?,
            inbox_protocol: inbox_protocol?,
            gate_input_policy_version: gate_input_policy_version?,
            gate_input_policy_sha256: gate_input_policy_sha256?,
            build_key_version: build_key_version?,
            implementation_sha256: implementation_sha256?,
        })
    }

    fn body(&self) -> Object {
        let list = |items: &[u32]| Json::Array(items.iter().map(|item| Json::uint(u64::from(*item))).collect());
        let mut object = Object::new();
        object
            .insert("planner_version", self.planner_version.as_str())
            .insert("plan_read", list(&self.plan_read))
            .insert("plan_write", list(&self.plan_write))
            .insert("plan_default_write", Json::uint(u64::from(self.plan_default_write)))
            .insert("context_version", Json::uint(u64::from(self.context_version)))
            .insert("envelope_version", Json::uint(u64::from(self.envelope_version)))
            .insert("conflict_version", Json::uint(u64::from(self.conflict_version)))
            .insert("inbox_protocol", Json::uint(u64::from(self.inbox_protocol)))
            .insert("gate_input_policy_version", Json::uint(self.gate_input_policy_version))
            .insert("gate_input_policy_sha256", self.gate_input_policy_sha256.as_str())
            .insert("build_key_version", Json::uint(self.build_key_version))
            .insert("implementation_sha256", self.implementation_sha256.as_str());
        object
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut require = |valid: bool, pointer: &str, detail: &str| {
            if !valid {
                problems.push(problem("invalid-field", pointer, detail));
            }
        };
        let strictly_sorted = |items: &[u32]| !items.is_empty() && items.windows(2).all(|pair| pair[0] < pair[1]);
        require(strictly_sorted(&self.plan_read), "/plan_read", "must be a sorted, non-empty list of unique versions");
        require(strictly_sorted(&self.plan_write), "/plan_write", "must be a sorted, non-empty list of unique versions");
        require(
            self.plan_write.iter().all(|version| self.plan_read.contains(version)),
            "/plan_write",
            "must list only generations the planner also reads",
        );
        require(
            self.plan_write.contains(&self.plan_default_write),
            "/plan_default_write",
            "must be one of plan_write",
        );
        require(lower_hex(&self.implementation_sha256, 64), "/implementation_sha256", "must be a SHA-256 digest");
        require(lower_hex(&self.gate_input_policy_sha256, 64), "/gate_input_policy_sha256", "must be a SHA-256 digest");
        problems
    }
}

/// `true` or `false`; never a number or a string.
fn boolean(value: &Json, pointer: &str) -> Result<bool, Vec<Problem>> {
    value.as_bool().ok_or_else(|| vec![problem("invalid-field", pointer, "must be true or false")])
}

/// A `YYYY-MM-DD` calendar date.
fn date(value: &Json, pointer: &str) -> Result<PolicyDate, Vec<Problem>> {
    value
        .as_str()
        .and_then(PolicyDate::parse)
        .ok_or_else(|| vec![problem("invalid-field", pointer, "must be a YYYY-MM-DD date")])
}

fn plan_version(value: &Json, pointer: &str) -> Result<u32, Vec<Problem>> {
    match value.as_u64().and_then(|found| u32::try_from(found).ok()) {
        Some(found) if READABLE_PLAN_SCHEMA_VERSIONS.contains(&found) => Ok(found),
        _ => Err(vec![problem("invalid-field", pointer, "must be a readable resolved-plan generation")]),
    }
}

fn version32(value: &Json, pointer: &str) -> Result<u32, Vec<Problem>> {
    positive(value, pointer)?
        .try_into()
        .map_err(|_| vec![problem("invalid-field", pointer, "must be a version below 2^32")])
}

fn versions(value: &Json, pointer: &str) -> Result<Vec<u32>, Vec<Problem>> {
    array(value, pointer, version32)
}

fn lower_hex(text: &str, len: usize) -> bool {
    text.len() == len && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn integration_ref(reference: &str) -> bool {
    reference.starts_with("refs/heads/")
        && reference.split('/').all(|part| !part.is_empty())
        && gix::validate::reference::branch_name(reference.into()).is_ok()
}

fn workflow_run_id(id: &str) -> bool {
    let positive = |part: &str| !part.is_empty() && !part.starts_with('0') && part.bytes().all(|byte| byte.is_ascii_digit());
    matches!(id.split_once('/'), Some((run, attempt)) if positive(run) && positive(attempt))
}
