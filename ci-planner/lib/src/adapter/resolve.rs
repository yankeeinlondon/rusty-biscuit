//! The resolve step: the lookup snapshot file, and reuse or calculation of
//! the pristine selection.
//!
//! The snapshot file (`ci_planner_lookup_snapshot` version 1) carries what
//! a reader collected for one context key, so admission can run in a
//! process that holds no store credential. Its format and strict reader
//! live with the transport documents in `evidence_client`
//! ([`LookupSnapshot::to_canonical`], [`LookupSnapshot::from_value`]),
//! because `evidence-client plan candidates` writes it; this module adds
//! the planner's version check before reading it.

use evidence_client::canonical::{Json, Object, Problem, canonical, load_strict};
use evidence_client::plan_contract::canonical_plan;
use evidence_client::plan_contract::transport::{CandidateSource, LookupSnapshot, SelectionClaim};

use crate::admission::{Miss, Resolution, resolve_selection};
use crate::context::{PreparedContext, Unpublishable, selection_claim};
use crate::error::{PlanError, Result};
use crate::host::{Tools, Workspace};
use crate::projection::legacy_scope_document;
use crate::request::{Outcome, SelectRequest};

use super::ADAPTER_INPUT_LIMIT;

/// The snapshot file's `kind`.
pub const LOOKUP_SNAPSHOT_KIND: &str = evidence_client::plan_contract::transport::LOOKUP_SNAPSHOT_KIND;
/// The snapshot file generation this planner reads and writes.
pub const LOOKUP_SNAPSHOT_VERSION: u64 = 1;

/// Reads a lookup snapshot file: the context key it was collected for, and
/// the snapshot ([`LookupSnapshot::from_value`]).
///
/// # Errors
///
/// A runtime error naming `source` and every located problem.
pub fn read_lookup_snapshot(source: &str, bytes: &[u8]) -> Result<(String, LookupSnapshot)> {
    let refuse = |detail: String| PlanError::Runtime(format!("{source}: {detail}"));
    let value = load_strict(bytes, ADAPTER_INPUT_LIMIT).map_err(|problem| refuse(problem.to_string()))?;
    check_header(&value, LOOKUP_SNAPSHOT_KIND, LOOKUP_SNAPSHOT_VERSION).map_err(refuse)?;
    LookupSnapshot::from_value(&value).map_err(|error| refuse(error.to_string()))
}

/// The snapshot file for `snapshot`, collected for `context_sha256`, as
/// canonical text ([`LookupSnapshot::to_canonical`]).
///
/// # Errors
///
/// A runtime error when the snapshot breaks its contract.
pub fn lookup_snapshot_text(context_sha256: &str, snapshot: &LookupSnapshot) -> Result<String> {
    snapshot
        .to_canonical(context_sha256)
        .map_err(|error| PlanError::Runtime(format!("the lookup snapshot cannot be written: {error}")))
}

/// `kind`, then `schema_version`, before any other member.
pub(super) fn check_header(value: &Json, kind: &str, version: u64) -> std::result::Result<(), String> {
    let Some(object) = value.as_object() else {
        return Err(format!("(document): must be a {kind} object"));
    };
    match object.get("kind") {
        Some(found) if found.as_str() == Some(kind) => {}
        None => return Err(format!("/kind: is required: a {kind} names its kind")),
        Some(found) => return Err(format!("/kind: is {}, expected '{kind}'", canonical(found))),
    }
    match object.get("schema_version") {
        Some(found) if found.as_u64() == Some(version) => Ok(()),
        None => Err(format!("/schema_version: is required: a {kind} names its version")),
        Some(found) => Err(format!("incompatible {kind} version {}; this planner reads {version}", canonical(found))),
    }
}

pub(super) fn joined(problems: &[Problem]) -> String {
    problems.iter().map(Problem::to_string).collect::<Vec<_>>().join("; ")
}

/// What the resolve step decided, for its stderr line and `--status-out`.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolutionReport {
    /// The admitted candidate's source on a hit.
    pub source: Option<CandidateSource>,
    /// Why nothing was reused, on a miss.
    pub miss: Option<Miss>,
    pub context_sha256: Option<String>,
    /// SHA-256 of the pristine selection's canonical text.
    pub selection_sha256: String,
    /// Whether a claim was produced (a calculated, publishable selection).
    pub claim: bool,
    /// [`Outcome::withheld`] of a calculated selection.
    pub withheld: Option<Unpublishable>,
}

impl ResolutionReport {
    /// The one stderr line.
    pub fn line(&self) -> String {
        let withheld = self.withheld.map(|why| format!("; it is not shared ({})", why.code())).unwrap_or_default();
        let line = match (&self.source, &self.miss) {
            (Some(CandidateSource::Published { producer }), _) => {
                format!("ci-planner: selection reused from the {} {}", producer.kind.as_str(), producer.id)
            }
            (Some(CandidateSource::OpenSubmission { submission_id }), _) => {
                format!("ci-planner: selection reused from open submission {submission_id}")
            }
            (None, Some(miss)) => format!("ci-planner: selection calculated: {miss}"),
            (None, None) => "ci-planner: selection calculated".to_owned(),
        };
        format!("{line}{withheld}")
    }

    /// The status document (`ci_planner_resolution` version 1):
    /// `resolution` (`reused` or `calculated`), `miss` (`{code, detail}` or
    /// `null`), `source` (a snapshot source or `null`), `context_sha256`,
    /// `selection_sha256`, and `claim`.
    pub fn to_json(&self) -> Json {
        let miss = self.miss.as_ref().map_or(Json::Null, |miss| {
            let mut object = Object::new();
            object.insert("code", miss.code()).insert("detail", miss.to_string());
            Json::Object(object)
        });
        let mut document = Object::new();
        document
            .insert("kind", "ci_planner_resolution")
            .insert("schema_version", Json::uint(1))
            .insert("resolution", if self.source.is_some() { "reused" } else { "calculated" })
            .insert("miss", miss)
            .insert("source", self.source.as_ref().map_or(Json::Null, CandidateSource::to_json))
            .insert("context_sha256", self.context_sha256.as_deref())
            .insert("selection_sha256", self.selection_sha256.as_str())
            .insert("claim", self.claim);
        Json::Object(document)
    }
}

/// The resolve step's result.
#[derive(Debug, Clone, PartialEq)]
pub struct Resolved {
    /// The pristine selection as [`crate::select`] would return it for the
    /// request: on a hit, the candidate's plan (whose canonical text is the
    /// candidate's bytes) and the stdout `select` prints, with no
    /// diagnostics.
    pub outcome: Outcome,
    /// The claim to publish: only for a calculated selection under a
    /// publishable context.
    pub claim: Option<SelectionClaim>,
    pub report: ResolutionReport,
}

/// Reuses an admitted candidate of `snapshot` or calculates
/// ([`resolve_selection`]). A request without a snapshot is a miss of kind
/// `absent`; an unpublishable request ignores its snapshot.
///
/// # Errors
///
/// A runtime error when the snapshot was collected for another context key;
/// otherwise as [`resolve_selection`] and [`selection_claim`].
pub fn resolve(
    request: &SelectRequest,
    context: &PreparedContext,
    snapshot: Option<&(String, LookupSnapshot)>,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
) -> Result<Resolved> {
    let empty = LookupSnapshot::default();
    let candidates = match (context.sha256(), snapshot) {
        (Some(key), Some((collected, _))) if collected != key => {
            return Err(PlanError::Runtime(format!(
                "the lookup snapshot was collected for context {collected}, not this request's {key}"
            )));
        }
        (_, Some((_, snapshot))) => snapshot,
        (_, None) => &empty,
    };
    let context_sha256 = context.sha256().map(str::to_owned);
    match resolve_selection(request, context, candidates, workspace, tools)? {
        Resolution::Reused { selection, source } => {
            let plan = selection.plan().clone();
            let stdout = if request.resolved_plan {
                plan.clone()
            } else {
                let object = plan.as_object().ok_or_else(|| PlanError::runtime("the reused selection is not an object"))?;
                Json::Object(legacy_scope_document(object)?)
            };
            let report = ResolutionReport {
                source: Some(source),
                miss: None,
                context_sha256,
                selection_sha256: selection.sha256().to_owned(),
                claim: false,
                withheld: None,
            };
            Ok(Resolved {
                outcome: Outcome { plan, stdout, diagnostics: Vec::new(), exclusion_expiries: Vec::new(), withheld: None },
                claim: None,
                report,
            })
        }
        Resolution::Calculated { outcome, miss } => {
            let claim = selection_claim(context, &outcome)?;
            let report = ResolutionReport {
                source: None,
                miss: Some(miss),
                context_sha256,
                selection_sha256: crate::doc::identity(&canonical_plan(&outcome.plan)),
                claim: claim.is_some(),
                withheld: outcome.withheld,
            };
            Ok(Resolved { outcome, claim, report })
        }
    }
}
