//! The `decision` document (version 1) `evidence-client verify` prints and
//! `ci-push` builds in-process, and the projections whose shapes are the
//! Python verifier's (`local_evidence.py verify --cells`).
//!
//! The document's members are listed in `evidence-client/docs/cli.md`.

use crate::canonical::{Json, Object, canonical};
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, RepositoryContext};

use super::{BlockingEvidence, CellState, VerificationRequest, VerificationResult};

/// The `decision` generation this client writes.
pub const DECISION_SCHEMA_VERSION: u64 = 1;

/// What a decision is bound to beyond its request: the exact plan bytes, the
/// comparison base the caller named, and the head's root tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecisionBinding {
    /// Lowercase SHA-256 of the plan bytes the request was built from.
    pub plan_sha256: String,
    /// `None` for an all-zero (or absent) comparison base.
    pub base: Option<ObjectId>,
    pub tree: ObjectId,
}

impl CellState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Accepted => "accepted",
            Self::Missing => "missing",
            Self::Rejected => "rejected",
            Self::Unavailable => "unavailable",
        }
    }
}

/// The decision document of one evaluation.
pub fn decision_document(
    context: &RepositoryContext,
    request: &VerificationRequest,
    result: &VerificationResult,
    binding: &DecisionBinding,
) -> Json {
    let mut repository = Object::new();
    repository
        .insert("segment", Json::string(&context.segment))
        .insert("id", Json::uint(context.repository_id))
        .insert("full_name", Json::string(&context.full_name));
    let consulted = result
        .consulted
        .iter()
        .map(|version| {
            let mut entry = Object::new();
            entry
                .insert("key", Json::string(&version.key.0))
                .insert("etag", version.etag.as_ref().map_or(Json::Null, |etag| Json::string(&etag.0)));
            Json::Object(entry)
        })
        .collect();
    let cells = result
        .decisions
        .iter()
        .map(|decision| {
            let mut entry = cell_object(&decision.cell);
            entry
                .insert("state", decision.state.as_str())
                .insert("reasons", strings(&decision.reasons))
                .insert("blocker", decision.blocker.as_deref().map_or(Json::Null, Json::string))
                .insert("candidates", strings(&decision.candidates))
                .insert("evidence", decision.evidence.clone().map_or(Json::Null, Json::Object))
                .insert(
                    "blocking_evidence",
                    result.blocking_evidence.get(&decision.cell).map_or(Json::Null, |evidence| Json::Object(blocking_object(evidence, Object::new()))),
                );
            Json::Object(entry)
        })
        .collect();
    let mut document = Object::new();
    document
        .insert("kind", "decision")
        .insert("schema_version", Json::uint(DECISION_SCHEMA_VERSION))
        .insert("repository", Json::Object(repository))
        .insert("scope", Json::string(&request.scope().label()))
        .insert("plan_sha256", Json::string(&binding.plan_sha256))
        .insert("base", binding.base.as_ref().map_or(Json::Null, |base| Json::string(&base.0)))
        .insert("head", Json::string(&request.head().0))
        .insert("tree", Json::string(&binding.tree.0))
        .insert("policy_digest", Json::string(&result.policy_digest))
        .insert("rounds", Json::uint(u64::from(result.rounds)))
        .insert("consulted", Json::Array(consulted))
        .insert("cells", Json::Array(cells))
        .insert("accepted_policy", if result.decided_acceptance { "decided" } else { "resolved" })
        .insert("accepted", accepted_json(result))
        .insert("rejections", rejections_json(result))
        .insert("blocked", blocked_json(result))
        .insert("known_failures", Json::Array(result.known_failures.values().cloned().map(Json::Object).collect()))
        .insert("blocking_evidence", blocking_evidence_json(result));
    Json::Object(document)
}

/// The blocking evidence of every requested cell as a list of
/// `{package, environment, gate, kind, reason, references}`, sorted and
/// unique by cell key.
pub fn blocking_evidence_json(result: &VerificationResult) -> Json {
    Json::Array(
        result
            .blocking_evidence
            .iter()
            .map(|(cell, evidence)| Json::Object(blocking_object(evidence, cell_object(cell))))
            .collect(),
    )
}

fn blocking_object(evidence: &BlockingEvidence, mut entry: Object) -> Object {
    let references = evidence
        .references
        .iter()
        .map(|reference| {
            let mut entry = Object::new();
            entry
                .insert("identifier", Json::string(&reference.identifier))
                .insert("source", Json::string(&reference.source));
            Json::Object(entry)
        })
        .collect();
    entry
        .insert("kind", evidence.kind.as_str())
        .insert("reason", Json::string(&evidence.reason))
        .insert("references", Json::Array(references));
    entry
}

/// The accepted-cells array the planner overlays.
///
/// Without [`VerificationResult::decided_acceptance`] it is what `verify
/// --cells` printed: every resolved cell's accepted entry, in key order,
/// with no plan policy applied (the planner applies its own, including the
/// check-by-L1 substitution). With it (a reporting plan), it is the
/// evidence of every accepted decision, in request order: the final
/// per-cell answer, including accepted lint and check cells, which the
/// planner applies as given.
pub fn accepted_json(result: &VerificationResult) -> Json {
    if result.decided_acceptance {
        return Json::Array(
            result
                .decisions
                .iter()
                .filter(|decision| decision.state == CellState::Accepted)
                .map(|decision| Json::Object(decision.evidence.clone().expect("an accepted decision carries its evidence")))
                .collect(),
        );
    }
    Json::Array(result.accepted_evidence.iter().map(|accepted| Json::Object(accepted.entry.clone())).collect())
}

/// The list `verify --rejections` wrote.
pub fn rejections_json(result: &VerificationResult) -> Json {
    strings(&result.rejections)
}

/// `blocking_evidence`'s map as a list of
/// `{package, environment, gate, reason}`, sorted by cell key (JSON has no
/// tuple keys).
pub fn blocked_json(result: &VerificationResult) -> Json {
    Json::Array(
        result
            .blocked
            .iter()
            .map(|(cell, reason)| {
                let mut entry = cell_object(cell);
                entry.insert("reason", Json::string(reason));
                Json::Object(entry)
            })
            .collect(),
    )
}

/// The `--rejections` file's bytes: Python's `json.dumps(rejections,
/// indent=0)`.
pub fn rejections_file_text(result: &VerificationResult) -> String {
    if result.rejections.is_empty() {
        return "[]".to_owned();
    }
    let items: Vec<String> = result.rejections.iter().map(|text| canonical(&Json::string(text))).collect();
    format!("[\n{}\n]", items.join(",\n"))
}

/// The stdout of `verify --cells` without its newline: Python's
/// `json.dumps(accepted, separators=(",", ":"))`, members in their stored
/// order.
pub fn accepted_text(result: &VerificationResult) -> String {
    let mut text = String::new();
    compact(&mut text, &accepted_json(result));
    text
}

fn compact(text: &mut String, value: &Json) {
    match value {
        Json::Array(items) => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                compact(text, item);
            }
            text.push(']');
        }
        Json::Object(object) => {
            text.push('{');
            for (index, (key, member)) in object.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                text.push_str(&canonical(&Json::String(key.clone())));
                text.push(':');
                compact(text, member);
            }
            text.push('}');
        }
        leaf => text.push_str(&canonical(leaf)),
    }
}

fn cell_object(cell: &CellKey) -> Object {
    let mut entry = Object::new();
    entry
        .insert("package", Json::string(&cell.package))
        .insert("environment", Json::string(&cell.environment))
        .insert("gate", Json::string(&cell.gate));
    entry
}

fn strings(items: &[String]) -> Json {
    Json::Array(items.iter().map(|item| Json::string(item)).collect())
}
