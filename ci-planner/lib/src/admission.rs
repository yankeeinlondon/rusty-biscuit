//! Lookup admission: whether a published or open-submission selection may
//! stand in for calculating one.
//!
//! [`admit`] judges a reader's [`LookupSnapshot`] for one
//! [`PreparedContext`]. It validates every candidate before choosing any, so a
//! bad remote candidate costs a recalculation, never a wrong reuse; every
//! refusal is a named [`Miss`]. [`resolve_selection`] is the one entry point
//! callers use: a hit returns the admitted [`Selection`] without calling any
//! [`Tools`] method, and a miss calculates through [`crate::select`] and
//! reports why. The behavior is described in `ci-planner/docs/plan-reuse.md`.

use std::collections::BTreeSet;
use std::fmt;

use evidence_client::plan_contract::transport::{
    Candidate, CandidateSource, ChangeInventory, DiffKind, LookupSnapshot, PlanningContext, StalePolicy,
};
use evidence_client::plan_contract::{PolicyDate, RESOLVED_PLAN_SCHEMA_VERSION};

use crate::context::{PreparedContext, Unpublishable};
use crate::decisions::{Selection, validate_selection};
use crate::doc::{Json, ObjectExt};
use crate::error::{PlanError, Result};
use crate::host::{Tools, Workspace};
use crate::request::{Outcome, SelectRequest};

/// The result of admission.
#[derive(Debug, Clone, PartialEq)]
pub enum Admission {
    /// Every candidate is valid and names one selection.
    Hit { selection: Selection, source: CandidateSource },
    Miss(Miss),
}

/// Why a request calculates its selection instead of reusing one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Miss {
    /// The request has no shared context.
    Unpublishable(Unpublishable),
    /// A push or an admitted `recheck` request always recalculates: its
    /// inherited coverage depends on current evidence.
    PostMergeFresh,
    /// No candidate exists for the context.
    Absent,
    /// A source could not be read completely; one line per source.
    Unavailable(Vec<String>),
    /// The context's conflict marker exists.
    Conflict,
    /// Candidates name different selections, sorted.
    Disagreement(Vec<String>),
    /// A candidate failed validation.
    Invalid { source: String, reason: String },
    /// A candidate's policy snapshot no longer holds.
    StalePolicy(StalePolicy),
}

impl Miss {
    /// A stable, kebab-case name.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Unpublishable(_) => "unpublishable",
            Self::PostMergeFresh => "post-merge-fresh",
            Self::Absent => "absent",
            Self::Unavailable(_) => "unavailable",
            Self::Conflict => "conflict",
            Self::Disagreement(_) => "disagreement",
            Self::Invalid { .. } => "invalid",
            Self::StalePolicy(_) => "stale-policy",
        }
    }
}

impl fmt::Display for Miss {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: ", self.code())?;
        match self {
            Self::Unpublishable(reason) => {
                write!(formatter, "the request ({}) calculates without shared lookup", reason.code())
            }
            Self::PostMergeFresh => formatter.write_str("post-merge selection is always recalculated"),
            Self::Absent => formatter.write_str("no selection is recorded for this context"),
            Self::Unavailable(sources) => write!(formatter, "could not read {}", sources.join("; ")),
            Self::Conflict => formatter.write_str("producers disagreed on this context; reuse is disabled"),
            Self::Disagreement(digests) => write!(formatter, "candidates name different selections: {}", digests.join(", ")),
            Self::Invalid { source, reason } => write!(formatter, "the candidate from {source} {reason}"),
            Self::StalePolicy(stale) => write!(formatter, "{stale}"),
        }
    }
}

/// Judges `snapshot` for `context` on `today`.
///
/// In order: an unpublishable context, a post-merge request (`push`, or a
/// `recheck` request mode), an unavailable source, a conflict marker, no
/// candidate, candidates naming different selections, then each candidate
/// in turn (its claim's context, its bytes' presence, length, and SHA-256,
/// its policy snapshot on `today`, the plan's validity on `today`, and the
/// plan against the context). A hit prefers a published candidate; every
/// candidate holds the same bytes by then.
pub fn admit(context: &PreparedContext, snapshot: &LookupSnapshot, today: PolicyDate) -> Admission {
    let (Some(shared), Some(key)) = (context.context(), context.sha256()) else {
        let reason = context.unpublishable().unwrap_or(Unpublishable::Anonymous);
        return Admission::Miss(Miss::Unpublishable(reason));
    };
    if shared.event == "push" || shared.request_mode.as_deref() == Some("recheck") {
        return Admission::Miss(Miss::PostMergeFresh);
    }
    if !snapshot.unavailable.is_empty() {
        return Admission::Miss(Miss::Unavailable(snapshot.unavailable.clone()));
    }
    if snapshot.conflict.is_some() {
        return Admission::Miss(Miss::Conflict);
    }
    if snapshot.candidates.is_empty() {
        return Admission::Miss(Miss::Absent);
    }
    let digests: BTreeSet<&str> =
        snapshot.candidates.iter().map(|candidate| candidate.claim.selection_sha256.as_str()).collect();
    if digests.len() > 1 {
        return Admission::Miss(Miss::Disagreement(digests.into_iter().map(str::to_owned).collect()));
    }
    let mut chosen: Option<(Selection, &CandidateSource)> = None;
    for candidate in &snapshot.candidates {
        let selection = match check_candidate(candidate, shared, key, today) {
            Ok(selection) => selection,
            Err(miss) => return Admission::Miss(miss),
        };
        let published = matches!(candidate.source, CandidateSource::Published { .. });
        if chosen.is_none() || published {
            chosen = Some((selection, &candidate.source));
        }
    }
    match chosen {
        Some((selection, source)) => Admission::Hit { selection, source: source.clone() },
        None => Admission::Miss(Miss::Absent),
    }
}

fn check_candidate(
    candidate: &Candidate,
    context: &PlanningContext,
    key: &str,
    today: PolicyDate,
) -> std::result::Result<Selection, Miss> {
    let invalid = |reason: String| Miss::Invalid { source: source_label(&candidate.source), reason };
    let claim = &candidate.claim;
    if claim.context != *context || claim.context.sha256().ok().as_deref() != Some(key) {
        return Err(invalid("claims another planning context".to_owned()));
    }
    let Some(bytes) = candidate.selection.as_deref() else {
        return Err(invalid(format!("names selection {}, whose bytes are missing", claim.selection_sha256)));
    };
    if bytes.len() as u64 != claim.selection_bytes {
        return Err(invalid(format!(
            "holds {} selection bytes; its claim names {}",
            bytes.len(),
            claim.selection_bytes
        )));
    }
    let found = biscuit_hash::sha256_hash_bytes(bytes);
    if found != claim.selection_sha256 {
        return Err(invalid(format!("holds selection {found}; its claim names {}", claim.selection_sha256)));
    }
    claim.current_on(today).map_err(Miss::StalePolicy)?;
    let selection = validate_selection(bytes, today).map_err(|error| invalid(format!("is refused: {error}")))?;
    check_plan_against_context(selection.plan(), context).map_err(|error| invalid(format!("is refused: {error}")))?;
    Ok(selection)
}

fn source_label(source: &CandidateSource) -> String {
    match source {
        CandidateSource::Published { producer } => format!("the {} {}", producer.kind.as_str(), producer.id),
        CandidateSource::OpenSubmission { submission_id } => format!("open submission {submission_id}"),
    }
}

/// Refuses a plan whose own fields contradict `context`:
///
/// | Plan field | Must be |
/// | --- | --- |
/// | `schema_version` | `resolved_plan_version` |
/// | `head` | `head` |
/// | `base` | `base`; the all-zero ID for an unavailable base; either for a full-workspace context |
/// | `event` | `event` (a plan without one never matches) |
/// | `full_scope`, `change_inventory.diff_available` | `true` and `false` for a full-workspace context |
/// | `release_scope`, `release_comparison` | absent: a release plan is never shared |
///
/// # Errors
///
/// A runtime error beginning `the selection contradicts its planning
/// context:` and naming the first field.
pub fn check_plan_against_context(plan: &Json, context: &PlanningContext) -> Result<()> {
    let contradiction = |detail: String| PlanError::Runtime(format!("the selection contradicts its planning context: {detail}"));
    let root = plan.as_object().ok_or_else(|| contradiction("the plan is not an object".to_owned()))?;
    let version = root.get("schema_version").and_then(Json::as_u64);
    if version != Some(u64::from(context.resolved_plan_version)) {
        return Err(contradiction(format!(
            "schema_version is {}, the context's resolved_plan_version {}",
            show(version),
            context.resolved_plan_version
        )));
    }
    let head = root.str_of("head");
    if head != Some(context.head.0.as_str()) {
        return Err(contradiction(format!("head is {}, the context's {}", show(head), context.head.0)));
    }
    let base = root.str_of("base");
    let base_matches = match (&context.base, context.diff_kind) {
        (None, _) => base == Some(crate::NULL_OID),
        (Some(expected), DiffKind::FullWorkspace) => base == Some(expected.0.as_str()) || base == Some(crate::NULL_OID),
        (Some(expected), _) => base == Some(expected.0.as_str()),
    };
    if !base_matches {
        let expected = context.base.as_ref().map_or(crate::NULL_OID, |base| base.0.as_str());
        return Err(contradiction(format!("base is {}, the context's {expected}", show(base))));
    }
    let event = root.str_of("event");
    if event != Some(context.event.as_str()) {
        return Err(contradiction(format!("event is {}, the context's {}", show(event), context.event)));
    }
    if context.full_workspace {
        if root.bool_of("full_scope") != Some(true) {
            return Err(contradiction("full_scope is not true for a full-workspace context".to_owned()));
        }
        let consulted = root.object_of("change_inventory").and_then(|inventory| inventory.bool_of("diff_available"));
        if consulted != Some(false) {
            return Err(contradiction("change_inventory consulted a diff for a full-workspace context".to_owned()));
        }
    }
    for field in ["release_scope", "release_comparison"] {
        if root.contains(field) {
            return Err(contradiction(format!("{field} is present; a release plan is never shared")));
        }
    }
    Ok(())
}

fn show<T: fmt::Display>(value: Option<T>) -> String {
    value.map_or_else(|| "absent".to_owned(), |value| value.to_string())
}

/// What [`resolve_selection`] produced.
#[derive(Debug, Clone, PartialEq)]
// One value per request: boxing would only add an indirection to every match.
#[allow(clippy::large_enum_variant)]
pub enum Resolution {
    /// An admitted selection; nothing was calculated.
    Reused { selection: Selection, source: CandidateSource },
    /// The selection [`crate::select`] calculated, and why nothing was reused.
    Calculated { outcome: Outcome, miss: Miss },
}

/// The selection for `request`: the admitted candidate on a hit, with no
/// [`Tools`] call at all (no Cargo metadata, compilation, or toolchain), or
/// [`crate::select`]'s outcome and the [`Miss`] on a miss. The policy date
/// is the context's.
///
/// # Errors
///
/// A usage error when `request` does not ask for what `context` binds (see
/// below); otherwise as [`crate::select`].
///
/// A publishable context requires the request's policy date, head, base,
/// event, full-workspace and all-environments flags, environment subset,
/// plan generation, whole-run proof presence, and (for a computed diff
/// without anchors) change lists to be the context's, and no evidence,
/// constraints, or release input, so a calculated selection is publishable
/// under the context. An unpublishable context checks only the policy date
/// and head.
pub fn resolve_selection(
    request: &SelectRequest,
    context: &PreparedContext,
    snapshot: &LookupSnapshot,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
) -> Result<Resolution> {
    check_request_against_context(request, context)?;
    match admit(context, snapshot, context.policy_date()) {
        Admission::Hit { selection, source } => Ok(Resolution::Reused { selection, source }),
        Admission::Miss(miss) => {
            let outcome = crate::select(request, workspace, tools)?;
            Ok(Resolution::Calculated { outcome, miss })
        }
    }
}

fn check_request_against_context(request: &SelectRequest, prepared: &PreparedContext) -> Result<()> {
    let mismatch = |field: &str| {
        Err(PlanError::Usage(format!("the selection request does not match its planning context: {field}")))
    };
    let fields = prepared.fields();
    if request.today != Some(prepared.policy_date()) {
        return mismatch("policy date");
    }
    if request.head != fields.head.0 {
        return mismatch("head");
    }
    let Some(context) = prepared.context() else {
        return Ok(());
    };
    let base_matches = match (&context.base, context.diff_kind) {
        (None, _) => request.base == crate::NULL_OID,
        (Some(base), DiffKind::FullWorkspace) => request.base == base.0 || request.base == crate::NULL_OID,
        (Some(base), _) => request.base == base.0,
    };
    if !base_matches {
        return mismatch("base");
    }
    if request.event.as_deref() != Some(context.event.as_str()) {
        return mismatch("event");
    }
    if request.all != context.full_workspace {
        return mismatch("full workspace");
    }
    if request.all_environments != context.all_environments {
        return mismatch("all environments");
    }
    let mut environments = request.environments.clone();
    environments.sort();
    environments.dedup();
    if environments != context.environments {
        return mismatch("environments");
    }
    if request.plan_generation.unwrap_or(RESOLVED_PLAN_SCHEMA_VERSION) != context.resolved_plan_version {
        return mismatch("resolved plan generation");
    }
    if request.proven_event.is_some() != context.whole_run_proof.is_some() {
        return mismatch("whole-run proof");
    }
    let anchored = request.anchors.is_some() || request.full_recovery_anchors.is_some();
    if context.diff_kind == DiffKind::Computed
        && !anchored
        && ChangeInventory::new(&request.files, &request.deleted, &request.renamed_from) != *prepared.inventory()
    {
        return mismatch("change inventory");
    }
    let evidence = request.accepted_cells.is_some()
        || !request.accepted_environments.is_empty()
        || request.evidence_rejections.is_some()
        || request.constraints.is_some()
        || !request.prohibitions.is_empty();
    if evidence {
        return mismatch("a shared selection is calculated without evidence or constraints");
    }
    if request.release_packages.is_some() || request.release_comparison.is_some() {
        return mismatch("a release request is never shared");
    }
    Ok(())
}
