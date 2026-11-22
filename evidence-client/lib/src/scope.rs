//! Scope receipts on `refs/notes/ci-local/scope`: what the planner selected
//! for one exact `{base, head, tree}`, which CI takes as its plan on an exact
//! match and otherwise recomputes.
//!
//! A port of `scripts/ci/local_evidence.py::{record_scope, verify_scope}`
//! whose receipt bytes and miss reasons are the Python's for the same
//! inputs. Scope is not R2 evidence: the receipt stays a Git note, read here
//! through [`GitObjects`] and [`Revisions`] and never written (publication is
//! `ci-push`'s Git transport). See `evidence-client/docs/scope.md`.

use async_trait::async_trait;

use crate::canonical::python::{PyNumber, head as prefix, repr, str_of};
use crate::canonical::{Json, Object, canonical, load_strict};
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, GixObjects, ObjectId};
use crate::qualification::{PLAN_SIZE_LIMIT, Plan};

/// The one note ref scope receipts live on, for every host.
pub const SCOPE_NOTES_REF: &str = "refs/notes/ci-local/scope";
/// `schema.SCOPE_RECEIPT_SCHEMA_VERSION`.
pub const SCOPE_RECEIPT_SCHEMA_VERSION: u64 = 1;
/// The plan generation the planner writes.
pub const RESOLVED_PLAN_SCHEMA_VERSION: u64 = crate::contracts::RESOLVED_PLAN_SCHEMA_VERSION as u64;
/// The plan generation that carries the reporting facts.
pub const REPORTING_PLAN_SCHEMA_VERSION: u64 = crate::contracts::REPORTING_PLAN_SCHEMA_VERSION as u64;

/// `schema.HISTORICAL_PLAN_SCHEMA_VERSIONS`: generations a receipt may carry
/// only as stored history. Each carries the retired `archive_guard`; a
/// current path recalculates rather than replaying one ([`current_scope`]).
pub const HISTORICAL_PLAN_SCHEMA_VERSIONS: &[u64] = &[7, 8, 9];
/// `schema.HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION`: the historical
/// generation that carries [`REPORTING_PLAN_FIELDS`].
const HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION: u64 = crate::contracts::HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION as u64;
/// `schema.SCOPE_REJECTIONS`: the code every miss reason begins with.
pub const SCOPE_REJECTIONS: &[&str] = &[
    "scope-missing",
    "scope-schema",
    "scope-head-mismatch",
    "scope-tree-mismatch",
    "scope-base-mismatch",
    "scope-event-mismatch",
    "scope-malformed",
];
/// `schema.EVENTS`: the values `--event` accepts.
pub const EVENTS: &[&str] = &["pull_request", "push", "schedule", "workflow_dispatch"];

/// The largest note or scope projection read.
const DOCUMENT_LIMIT: usize = PLAN_SIZE_LIMIT;

type Fields = &'static [(&'static str, bool)];

const SCOPE_RECEIPT_FIELDS: Fields = &[
    ("schema_version", true),
    ("base", true),
    ("head", true),
    ("tree", true),
    ("plan_schema_version", true),
    ("plan", true),
    ("scope", true),
];

const SCOPE_PROJECTION_FIELDS: &[&str] = &[
    "packages",
    "areas",
    "scheduled_areas",
    "area_rows",
    "area_slugs",
    "source_packages",
    "reverse_dependencies",
    "full_scope",
    "full_scope_gates",
    "change_class",
    "preflight_os",
    "preflight_reason",
    "policy",
    "build_owners",
    "build_slices",
    "build_artifacts",
    "build_runners",
    "job_estimate",
    "flags",
];

const RESOLVED_PLAN_FIELDS: Fields = &[
    ("schema_version", true),
    ("base", true),
    ("head", true),
    ("change_class", true),
    ("change_inventory", true),
    ("full_scope", true),
    ("full_scope_gates", true),
    ("areas", true),
    ("packages", true),
    ("source_packages", true),
    ("reverse_dependencies", true),
    ("environments", true),
    ("cells", true),
    ("builds", true),
    ("accepted_evidence", true),
    ("skip_policy", true),
    ("rows", false),
    ("evidence_rejections", false),
    ("policy_gaps", true),
    ("prohibited_cells", true),
    ("job_estimate", true),
    ("preflight_os", true),
    ("preflight_reason", true),
    ("flags", true),
    ("event", false),
    ("rust_toolchain", false),
    ("deferred_environments", false),
    ("proven_environments", false),
    ("producing_environments", false),
    ("coverage_anchors", false),
    ("release_scope", false),
    ("release_comparison", false),
];

/// `schema.REPORTING_PLAN_FIELDS`: required in a version 11 or historical 9
/// plan, refused in any other.
const REPORTING_PLAN_FIELDS: Fields = &[
    ("reporting_environments", true),
    ("reporting_requirements", true),
    ("fresh_output_guards", true),
];

/// `schema.HISTORICAL_PLAN_FIELDS`: required in a historical generation and
/// never interpreted (the retired archive-path guard scan scope).
const HISTORICAL_PLAN_FIELDS: Fields = &[("archive_guard", true)];

/// Revision names to object IDs, as `git rev-parse --verify` answers them.
#[async_trait]
pub trait Revisions: Send + Sync {
    /// `Ok(None)` when `name` names nothing.
    async fn resolve(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError>;
}

#[async_trait]
impl Revisions for GixObjects {
    async fn resolve(&self, name: &str) -> Result<Option<ObjectId>, EvidenceError> {
        GixObjects::resolve(self, name)
    }
}

/// A receipt `verify_scope` accepted.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopeReceipt {
    document: Object,
}

impl ScopeReceipt {
    /// The generation checked against the current planner before replay.
    pub fn plan_generation(&self) -> u64 {
        self.document.get("plan_schema_version").and_then(Json::as_u64)
            .expect("a verified receipt carries its plan generation")
    }

    /// The `--plan-out` bytes: the carried plan's canonical JSON.
    pub fn plan_text(&self) -> String {
        canonical(self.document.get("plan").expect("a verified receipt carries a plan"))
    }

    /// The `--scope-out` bytes: the carried scope projection's canonical
    /// JSON.
    ///
    /// The Python re-projects the carried plan here
    /// (`affected_scope.legacy_scope_document`). That projection is planner
    /// code, so it is not recomputed in Rust; the receipt's projection was
    /// written by the same planner run as its plan, at the same tree the
    /// receipt is bound to, so the two agree for every receipt the hook
    /// records.
    pub fn scope_text(&self) -> String {
        canonical(self.document.get("scope").expect("a verified receipt carries a scope"))
    }

    pub fn document(&self) -> &Object {
        &self.document
    }
}

/// What `verify_scope` decided.
#[derive(Debug, Clone, PartialEq)]
pub enum ScopeVerification {
    Hit(ScopeReceipt),
    /// The reason, beginning with a code from [`SCOPE_REJECTIONS`].
    Miss(String),
}

/// What a current execution path reads from a replayed plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanNeed {
    /// The dispatch view: a version 10 or 11 plan serves.
    Dispatch,
    /// The pre-reuse requirements or guard selection: only version 11 states
    /// them.
    Reporting,
}

/// Whether a current execution path may replay a verified receipt.
#[derive(Debug, Clone, PartialEq)]
pub enum CurrentScope {
    Replay(ScopeReceipt),
    /// A valid receipt whose plan generation cannot serve the path: a
    /// `scope-schema` miss, after which the caller resolves a fresh canonical
    /// plan from the admitted inputs. Never answered from the old plan.
    Recalculate { generation: u64, reason: String },
    /// Any other miss, beginning with a code from [`SCOPE_REJECTIONS`].
    Miss(String),
}

/// Admits `verification` for a current path needing `need`.
pub fn current_scope(verification: ScopeVerification, need: PlanNeed) -> CurrentScope {
    let receipt = match verification {
        ScopeVerification::Hit(receipt) => receipt,
        ScopeVerification::Miss(reason) => return CurrentScope::Miss(reason),
    };
    let generation = receipt.plan_generation();
    let serves = match need {
        PlanNeed::Dispatch => matches!(generation, RESOLVED_PLAN_SCHEMA_VERSION | REPORTING_PLAN_SCHEMA_VERSION),
        PlanNeed::Reporting => generation == REPORTING_PLAN_SCHEMA_VERSION,
    };
    if serves {
        return CurrentScope::Replay(receipt);
    }
    let reads = match need {
        PlanNeed::Dispatch => format!("{RESOLVED_PLAN_SCHEMA_VERSION} and {REPORTING_PLAN_SCHEMA_VERSION}"),
        PlanNeed::Reporting => format!("{REPORTING_PLAN_SCHEMA_VERSION} for its reporting facts"),
    };
    CurrentScope::Recalculate {
        generation,
        reason: format!("scope-schema: scope receipt carries a version {generation} plan, this tool reads {reads}"),
    }
}

/// The scope receipt for one committed `base..head`, as canonical text
/// (what `scope-record` prints before its newline).
///
/// `plan` and `scope` are the bytes of the resolved plan and of its legacy
/// scope projection; `*_source` name them in an error.
///
/// # Errors
///
/// [`EvidenceError::InvalidInput`] when `base` or `head` does not resolve,
/// `head` is not a commit, either document does not load as a JSON object,
/// or the assembled receipt does not validate. Nothing is written.
#[allow(clippy::too_many_arguments)]
pub async fn record_scope(
    git: &dyn GitObjects,
    revisions: &dyn Revisions,
    plan: &[u8],
    plan_source: &str,
    scope: &[u8],
    scope_source: &str,
    base: &str,
    head: &str,
) -> Result<String, EvidenceError> {
    let unresolved = |name: &str| EvidenceError::InvalidInput(format!("the revision {name:?} does not resolve"));
    let head_sha = revisions.resolve(head).await?.ok_or_else(|| unresolved(head))?;
    let base_sha = revisions.resolve(base).await?.ok_or_else(|| unresolved(base))?;
    let tree = git.commit_tree(&head_sha).await?.ok_or_else(|| {
        EvidenceError::InvalidInput(format!("the head {} is not a commit in this repository", head_sha.0))
    })?;
    let plan = load_object(plan, plan_source, "the resolved plan must be a JSON object")?;
    let scope = load_object(scope, scope_source, "scope must be a JSON object")?;
    let mut document = Object::new();
    document
        .insert("schema_version", Json::uint(SCOPE_RECEIPT_SCHEMA_VERSION))
        .insert("base", Json::string(&base_sha.0))
        .insert("head", Json::string(&head_sha.0))
        .insert("tree", Json::string(&tree.0))
        .insert("plan_schema_version", plan.get("schema_version").cloned().unwrap_or(Json::Null))
        .insert("plan", Json::Object(plan))
        .insert("scope", Json::Object(scope));
    let document = Json::Object(document);
    if let Some(problem) = validate_scope_receipt(&document).into_iter().next() {
        return Err(EvidenceError::InvalidInput(format!("the assembled scope receipt is invalid: {problem}")));
    }
    Ok(canonical(&document))
}

/// The scope receipt that binds exactly `{base, head, head tree}`, or why
/// not.
///
/// Read from `head`'s note only: an older commit's note never stands in.
/// Checked in the Python's order: resolution, note presence, JSON, schema,
/// head, tree, base, `event`, then structure. Every failure, a Git error
/// included, is a miss, so the caller calculates scope itself.
pub async fn verify_scope(
    git: &dyn GitObjects,
    revisions: &dyn Revisions,
    base: &str,
    head: &str,
    event: Option<&str>,
) -> ScopeVerification {
    let miss = |reason: String| ScopeVerification::Miss(reason);
    let resolved = async {
        let head_sha = revisions.resolve(head).await.ok().flatten()?;
        let tree = git.commit_tree(&head_sha).await.ok().flatten()?;
        let base_sha = revisions.resolve(base).await.ok().flatten()?;
        Some((head_sha, tree, base_sha))
    };
    let Some((head_sha, tree, base_sha)) = resolved.await else {
        return miss("scope-missing: the base/head pair does not resolve in this repository".to_owned());
    };
    let short = prefix(&head_sha.0, 9).to_owned();
    let note = read_note(git, revisions, &head_sha).await;
    let Some(note) = note.filter(|note| !note.is_empty()) else {
        return miss(format!("scope-missing: no scope receipt on {short} under {SCOPE_NOTES_REF}"));
    };
    let Ok(document) = load_strict(note.as_bytes(), DOCUMENT_LIMIT) else {
        return miss(format!("scope-malformed: the scope note on {short} is not JSON"));
    };
    let Some(object) = document.as_object() else {
        return miss(format!("scope-malformed: the scope note on {short} is not an object"));
    };
    if !equals_int(object.get("schema_version"), SCOPE_RECEIPT_SCHEMA_VERSION) {
        return miss(format!(
            "scope-schema: the scope note on {short} is version {}, this tool reads {SCOPE_RECEIPT_SCHEMA_VERSION}",
            repr(object.get("schema_version"))
        ));
    }
    for (field, expected, code) in [
        ("head", &head_sha, "scope-head-mismatch"),
        ("tree", &tree, "scope-tree-mismatch"),
        ("base", &base_sha, "scope-base-mismatch"),
    ] {
        let declared = object.get(field);
        if declared.and_then(Json::as_str) != Some(expected.0.as_str()) {
            return miss(format!(
                "{code}: the scope note on {short} declares {field} {}, the event's is {}",
                prefix(&str_of(declared), 9),
                prefix(&expected.0, 9)
            ));
        }
    }
    if object.get("plan").and_then(Json::as_object).is_some_and(|plan| plan.get("release_comparison").is_some()) {
        return miss("scope-malformed: a release comparison must be recalculated by the trusted planner".into());
    }
    if let Some(event) = event {
        let planned = object.get("plan").and_then(Json::as_object).and_then(|plan| plan.get("event"));
        if planned.and_then(Json::as_str) != Some(event) {
            return miss(format!(
                "scope-event-mismatch: the scope note on {short} was planned for event {}, this run is {}",
                repr(planned),
                repr(Some(&Json::string(event)))
            ));
        }
    }
    if let Some(problem) = validate_scope_receipt(&document).into_iter().next() {
        return miss(problem);
    }
    ScopeVerification::Hit(ScopeReceipt { document: object.clone() })
}

/// `schema.validate_scope_receipt`: every reason `document` is not a valid
/// scope receipt, each beginning with a code from [`SCOPE_REJECTIONS`].
///
/// Of `schema.validate_resolved_plan` only the version, field set, and
/// base/head checks are ported; the rest of the carried plan is checked by
/// [`Plan::from_value`], the reading qualification itself relies on.
pub fn validate_scope_receipt(document: &Json) -> Vec<String> {
    let mut problems = keys("scope receipt", Some(document), SCOPE_RECEIPT_FIELDS, "scope-malformed");
    if !problems.is_empty() {
        return problems;
    }
    let object = document.as_object().expect("keys proved an object");
    let field = |name: &str| object.get(name).expect("keys proved the field");
    if !equals_int(Some(field("schema_version")), SCOPE_RECEIPT_SCHEMA_VERSION) {
        return vec![format!(
            "scope-schema: scope receipt is version {}, this tool reads {SCOPE_RECEIPT_SCHEMA_VERSION}",
            repr(Some(field("schema_version")))
        )];
    }
    let generation = field("plan_schema_version").as_u64();
    let admitted = generation.is_some_and(|generation| {
        matches!(generation, RESOLVED_PLAN_SCHEMA_VERSION | REPORTING_PLAN_SCHEMA_VERSION)
            || HISTORICAL_PLAN_SCHEMA_VERSIONS.contains(&generation)
    });
    if !admitted {
        return vec![format!(
            "scope-schema: scope receipt carries a version {} plan, this tool reads \
             {RESOLVED_PLAN_SCHEMA_VERSION} and {REPORTING_PLAN_SCHEMA_VERSION}",
            repr(Some(field("plan_schema_version")))
        )];
    }
    for name in ["base", "head", "tree"] {
        problems.extend(
            sha(&format!("scope receipt {name}"), Some(field(name)))
                .map(|problem| problem.replacen("malformed-receipt", "scope-malformed", 1)),
        );
    }
    let plan = field("plan");
    if let Some(problem) = plan_problems(plan, generation.expect("a supported generation")).into_iter().next() {
        problems.push(format!("scope-malformed: the carried plan is invalid: {problem}"));
        return problems;
    }
    let plan = plan.as_object().expect("a valid plan is an object");
    for name in ["base", "head"] {
        if !python_equal(plan.get(name), object.get(name)) {
            problems.push(format!(
                "scope-malformed: the carried plan names {name} {}, the receipt {}",
                prefix(&str_of(plan.get(name)), 9),
                prefix(&str_of(object.get(name)), 9)
            ));
        }
    }
    let Some(scope) = field("scope").as_object() else {
        problems.push("scope-malformed: scope receipt scope must be an object".to_owned());
        return problems;
    };
    for name in SCOPE_PROJECTION_FIELDS {
        if !scope.contains(name) {
            problems.push(format!("scope-malformed: the carried scope projection lacks '{name}'"));
        }
    }
    if problems.is_empty() {
        // A reporting-only package holds no dispatch work, so no projection names it.
        let planned: Vec<Json> = plan
            .get("packages")
            .and_then(Json::as_array)
            .unwrap_or(&[])
            .iter()
            .filter(|entry| {
                entry.as_object().and_then(|entry| entry.get("reporting_only")).and_then(Json::as_bool) != Some(true)
            })
            .map(|entry| entry.as_object().and_then(|entry| entry.get("package")).cloned().unwrap_or(Json::Null))
            .collect();
        if !python_equal(scope.get("packages"), Some(&Json::Array(planned))) {
            problems.push(
                "scope-malformed: the carried scope projection names other packages than the carried plan"
                    .to_owned(),
            );
        }
    }
    problems
}

/// The ported head of `schema.validate_resolved_plan`, then the
/// qualification reading of the plan.
fn plan_problems(plan: &Json, generation: u64) -> Vec<String> {
    if let Some(version) = plan.as_object().and_then(|plan| plan.get("schema_version"))
        && !equals_int(Some(version), generation)
    {
        return vec![format!(
            "unknown-schema-version: resolved plan is version {}, the receipt declares generation {generation}",
            repr(Some(version))
        )];
    }
    let reporting = matches!(generation, REPORTING_PLAN_SCHEMA_VERSION | HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION);
    let historical = HISTORICAL_PLAN_SCHEMA_VERSIONS.contains(&generation);
    if let Some(object) = plan.as_object()
        && !reporting
    {
        let carried: Vec<String> = REPORTING_PLAN_FIELDS
            .iter()
            .filter(|(name, _)| object.contains(name))
            .map(|(name, _)| format!("'{name}'"))
            .collect();
        if !carried.is_empty() {
            return vec![format!(
                "malformed-receipt: resolved plan version {} carries {}, which only version \
                 {REPORTING_PLAN_SCHEMA_VERSION} defines",
                repr(object.get("schema_version")),
                carried.join(", ")
            )];
        }
    }
    let fields: Vec<(&str, bool)> = RESOLVED_PLAN_FIELDS
        .iter()
        .chain(if reporting { REPORTING_PLAN_FIELDS } else { &[] })
        .chain(if historical { HISTORICAL_PLAN_FIELDS } else { &[] })
        .copied()
        .collect();
    let mut problems = keys("resolved plan", Some(plan), &fields, "malformed-receipt");
    if !problems.is_empty() {
        return problems;
    }
    let object = plan.as_object().expect("keys proved an object");
    for name in ["base", "head"] {
        problems.extend(sha(&format!("resolved plan {name}"), object.get(name)));
    }
    if let Err(error) = Plan::from_value(plan, "the carried plan") {
        problems.push(error.to_string());
    }
    problems
}

/// The note blob on `commit` under [`SCOPE_NOTES_REF`], with the Python's
/// `str.strip()` applied; `None` when there is none or Git cannot answer.
async fn read_note(git: &dyn GitObjects, revisions: &dyn Revisions, commit: &ObjectId) -> Option<String> {
    let notes = revisions.resolve(SCOPE_NOTES_REF).await.ok().flatten()?;
    let mut tree = git.commit_tree(&notes).await.ok().flatten()?;
    let mut rest = commit.0.as_str();
    // Notes trees fan out into two-hex-digit directories as they grow.
    loop {
        let entries = git.tree(&tree).await.ok().flatten()?;
        let mut next = None;
        for entry in entries {
            let Ok(name) = std::str::from_utf8(&entry.name) else { continue };
            if !entry.is_tree() && name == rest {
                let bytes = git.blob(&entry.id).await.ok().flatten()?;
                let text = String::from_utf8_lossy(&bytes);
                return Some(text.trim_matches(crate::canonical::python::is_python_space).to_owned());
            }
            if entry.is_tree() && name.len() == 2 && rest.len() > 2 && rest.starts_with(name) {
                next = Some((entry.id, name.len()));
            }
        }
        let (id, consumed) = next?;
        tree = id;
        rest = &rest[consumed..];
    }
}

fn load_object(bytes: &[u8], source: &str, not_object: &str) -> Result<Object, EvidenceError> {
    let value = load_strict(bytes, DOCUMENT_LIMIT)
        .map_err(|problem| EvidenceError::InvalidInput(format!("{source}: {problem}")))?;
    match value {
        Json::Object(object) => Ok(object),
        _ => Err(EvidenceError::InvalidInput(format!("{source}: {not_object}"))),
    }
}

/// Python `value == expected` for an integer `expected`: `1`, `1.0`, and
/// `True` all equal `1`.
fn equals_int(value: Option<&Json>, expected: u64) -> bool {
    PyNumber::of(value).is_some_and(|number| number.equals(&PyNumber::Int(expected.to_string())))
}

/// Python `==` over loaded JSON values; an absent member is `None`.
fn python_equal(left: Option<&Json>, right: Option<&Json>) -> bool {
    match (left, right) {
        (None | Some(Json::Null), None | Some(Json::Null)) => true,
        (Some(Json::String(left)), Some(Json::String(right))) => left == right,
        (Some(Json::Array(left)), Some(Json::Array(right))) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| python_equal(Some(left), Some(right)))
        }
        (Some(Json::Object(left)), Some(Json::Object(right))) => {
            left.len() == right.len()
                && left.iter().all(|(key, value)| {
                    right.iter().any(|(other, found)| other == key && python_equal(Some(value), Some(found)))
                })
        }
        (left, right) => match (PyNumber::of(left), PyNumber::of(right)) {
            (Some(left), Some(right)) => left.equals(&right),
            _ => false,
        },
    }
}

/// `schema._keys`.
fn keys(where_: &str, value: Option<&Json>, fields: &[(&str, bool)], code: &str) -> Vec<String> {
    let Some(object) = value.and_then(Json::as_object) else {
        return vec![format!("{code}: {where_} must be an object")];
    };
    let mut problems: Vec<String> = fields
        .iter()
        .filter(|(name, required)| *required && !object.contains(name))
        .map(|(name, _)| format!("{code}: {where_} is missing required field '{name}'"))
        .collect();
    for (name, _) in object.sorted() {
        if !fields.iter().any(|(known, _)| name == known) {
            problems.push(format!("{code}: {where_} has unknown field '{}'", name.to_string_lossy()));
        }
    }
    problems
}

/// `schema._sha`.
fn sha(where_: &str, value: Option<&Json>) -> Option<String> {
    let full = value
        .and_then(Json::as_str)
        .is_some_and(|text| text.len() == 40 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')));
    (!full).then(|| format!("malformed-receipt: {where_} is not a full Git object ID: {}", repr(value)))
}
