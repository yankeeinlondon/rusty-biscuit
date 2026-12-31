//! The apply step's bound evidence: the evidence client's `decision`
//! document read back into a [`VerificationResult`], and the receiver's own
//! binding of it to a selection and its planning context.
//!
//! The document is the one `evidence-client verify --output json` prints
//! (members in `evidence-client/docs/cli.md`). It is read strictly: closed
//! member sets, no duplicate keys, nothing after the document, and `kind`
//! and `schema_version` before any other member. Reading it proves only its
//! shape; [`apply_bound`] decides whether it answers this selection.

use std::collections::BTreeMap;

use evidence_client::canonical::{Json, Object, Problem, load_strict};
use evidence_client::contracts::{Fields, array, count, git_object, nested, one_of, positive, sha256, string};
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::PolicyDate;
use evidence_client::plan_contract::transport::PlanningContext;
use evidence_client::qualification::{BlockingEvidence, BlockingKind, EvidenceReference};
use evidence_client::{CellDecision, CellKey, CellState, RepositoryContext, Scope, VerificationResult};

use crate::admission::check_plan_against_context;
use crate::decisions::{VerificationContext, apply_evidence, validate_selection, verify_selection};
use crate::error::{PlanError, Result};
use crate::projection::legacy_scope_document;
use crate::request::Outcome;

use super::ADAPTER_INPUT_LIMIT;
use super::resolve::{check_header, joined};

const DECISION_KIND: &str = "decision";
const DECISION_VERSION: u64 = 1;
const STATES: &[&str] = &["accepted", "missing", "rejected", "unavailable"];
const BLOCKING_KINDS: &[&str] = &["failure", "conflict"];

/// A read `decision` document: what it claims to be bound to, and the
/// result.
#[derive(Debug, Clone)]
pub struct Verification {
    pub repository: RepositoryContext,
    pub scope: Scope,
    /// SHA-256 of the plan bytes the verifier was given.
    pub plan_sha256: String,
    pub head: ObjectId,
    /// The head's root tree.
    pub tree: ObjectId,
    /// `decisions`, `rejections`, `blocked`, `known_failures`,
    /// `blocking_evidence`, `policy_digest`, `rounds`, `decided_acceptance`,
    /// `head`, and `scope`; every other member is left at its default.
    pub result: VerificationResult,
}

/// A reader scope from its label: `main`, `prs/<N>` (no leading zero), or
/// `branches/<64 lowercase hex digits>`.
pub fn parse_scope(label: &str) -> Option<Scope> {
    if label == "main" {
        return Some(Scope::Main);
    }
    if let Some(number) = label.strip_prefix("prs/") {
        if number.starts_with('0') || !number.bytes().all(|byte| byte.is_ascii_digit()) {
            return None;
        }
        return number.parse().ok().filter(|number| *number > 0).map(Scope::PullRequest);
    }
    let digest = label.strip_prefix("branches/")?;
    (digest.len() == 64 && digest.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
        .then(|| Scope::Branch { digest: digest.to_owned() })
}

/// A problem spelled as the evidence client's readers spell theirs.
pub(super) fn invalid(pointer: &str, detail: &str) -> Vec<Problem> {
    vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} {detail}"))]
}

fn any_list(value: &Json, pointer: &str) -> std::result::Result<(), Vec<Problem>> {
    value.as_array().map(|_| ()).ok_or_else(|| invalid(pointer, "must be a list"))
}

fn object(value: &Json, pointer: &str) -> std::result::Result<Object, Vec<Problem>> {
    value.as_object().cloned().ok_or_else(|| invalid(pointer, "must be an object"))
}

fn cell_of(fields: &mut Fields<'_>) -> Option<CellKey> {
    let package = fields.required("package", string);
    let environment = fields.required("environment", string);
    let gate = fields.required("gate", string);
    Some(CellKey { package: package?, environment: environment?, gate: gate? })
}

fn references(value: &Json, pointer: &str) -> std::result::Result<Vec<EvidenceReference>, Vec<Problem>> {
    array(value, pointer, |value, pointer| {
        nested(value, pointer, "evidence reference", |fields| {
            let identifier = fields.required("identifier", string);
            let source = fields.required("source", string);
            Some(EvidenceReference { identifier: identifier?, source: source? })
        })
    })
}

fn blocking_members(fields: &mut Fields<'_>) -> Option<BlockingEvidence> {
    let kind = fields.required("kind", one_of(BLOCKING_KINDS));
    let reason = fields.required("reason", string);
    let references = fields.required("references", references);
    let kind = if kind? == "failure" { BlockingKind::Failure } else { BlockingKind::Conflict };
    Some(BlockingEvidence { kind, reason: reason?, references: references? })
}

fn read_cell(value: &Json, pointer: &str) -> std::result::Result<(CellDecision, Option<BlockingEvidence>), Vec<Problem>> {
    nested(value, pointer, "decision cell", |fields| {
        let cell = cell_of(fields);
        let state = fields.required("state", one_of(STATES));
        let reasons = fields.required("reasons", |value, pointer| array(value, pointer, string));
        let blocker = fields.nullable("blocker", string);
        let candidates = fields.required("candidates", |value, pointer| array(value, pointer, string));
        let evidence = fields.nullable("evidence", object);
        let blocking = fields.nullable("blocking_evidence", |value, pointer| {
            nested(value, pointer, "blocking evidence", blocking_members)
        });
        let state = match state?.as_str() {
            "accepted" => CellState::Accepted,
            "missing" => CellState::Missing,
            "rejected" => CellState::Rejected,
            _ => CellState::Unavailable,
        };
        let decision = CellDecision {
            cell: cell?,
            state,
            reasons: reasons?,
            evidence: evidence?,
            blocker: blocker?,
            candidates: candidates?,
        };
        Some((decision, blocking?))
    })
}

/// A list keyed by cell; a repeated cell is a problem.
fn keyed<T>(
    value: &Json,
    pointer: &str,
    read: impl Fn(&Json, &str) -> std::result::Result<(CellKey, T), Vec<Problem>>,
) -> std::result::Result<BTreeMap<CellKey, T>, Vec<Problem>> {
    let mut keyed = BTreeMap::new();
    let entries = array(value, pointer, |value, at| read(value, at).map(|entry| (at.to_owned(), entry)))?;
    for (at, (cell, entry)) in entries {
        if keyed.insert(cell, entry).is_some() {
            return Err(invalid(&at, "repeats a cell"));
        }
    }
    Ok(keyed)
}

/// Reads a `decision` document, naming `source` in the error.
///
/// # Errors
///
/// A runtime error naming `source` and every located problem; a document
/// whose per-cell `blocking_evidence` disagrees with its top-level list is
/// refused at `/cells`.
pub fn read_verification(source: &str, bytes: &[u8]) -> Result<Verification> {
    let refuse = |detail: String| PlanError::Runtime(format!("{source}: {detail}"));
    let value = load_strict(bytes, ADAPTER_INPUT_LIMIT).map_err(|problem| refuse(problem.to_string()))?;
    check_header(&value, DECISION_KIND, DECISION_VERSION).map_err(refuse)?;
    let mut fields = Fields::new(&value, "", "decision").map_err(|problems| refuse(joined(&problems)))?;
    fields.required("kind", string);
    fields.required("schema_version", positive);
    let repository = fields.required("repository", |value, pointer| {
        nested(value, pointer, "repository", |fields| {
            let segment = fields.required("segment", string);
            let repository_id = fields.required("id", positive);
            let full_name = fields.required("full_name", string);
            Some(RepositoryContext { segment: segment?, repository_id: repository_id?, full_name: full_name? })
        })
    });
    let scope = fields.required("scope", |value, pointer| {
        value.as_str().and_then(parse_scope).ok_or_else(|| invalid(pointer, "must be main, prs/<N>, or branches/<digest>"))
    });
    let plan_sha256 = fields.required("plan_sha256", sha256);
    fields.nullable("base", git_object);
    let head = fields.required("head", git_object);
    let tree = fields.required("tree", git_object);
    let policy_digest = fields.required("policy_digest", string);
    let rounds = fields.required("rounds", |value, pointer| {
        count(value, pointer).and_then(|rounds| u32::try_from(rounds).map_err(|_| invalid(pointer, "is out of range")))
    });
    fields.required("consulted", any_list);
    let cells = fields.required("cells", |value, pointer| array(value, pointer, read_cell));
    let accepted_policy = fields.required("accepted_policy", one_of(&["decided", "resolved"]));
    fields.required("accepted", any_list);
    let rejections = fields.required("rejections", |value, pointer| array(value, pointer, string));
    let blocked = fields.required("blocked", |value, pointer| {
        keyed(value, pointer, |value, pointer| {
            nested(value, pointer, "blocked cell", |fields| {
                let cell = cell_of(fields);
                let reason = fields.required("reason", string);
                Some((cell?, reason?))
            })
        })
    });
    let known_failures = fields.required("known_failures", |value, pointer| {
        keyed(value, pointer, |value, pointer| {
            let failure = object(value, pointer)?;
            let text = |name: &str| failure.get(name).and_then(Json::as_str).filter(|text| !text.is_empty());
            match (text("package"), text("environment"), text("gate")) {
                (Some(package), Some(environment), Some(gate)) => Ok((
                    CellKey { package: package.to_owned(), environment: environment.to_owned(), gate: gate.to_owned() },
                    failure.clone(),
                )),
                _ => Err(invalid(pointer, "must name its package, environment, and gate")),
            }
        })
    });
    let blocking_evidence = fields.required("blocking_evidence", |value, pointer| {
        keyed(value, pointer, |value, pointer| {
            nested(value, pointer, "blocking evidence", |fields| {
                let cell = cell_of(fields);
                let evidence = blocking_members(fields);
                Some((cell?, evidence?))
            })
        })
    });
    fields.finish().map_err(|error| refuse(error.to_string()))?;
    let incomplete = || refuse("the decision is incomplete".to_owned());
    let cells = cells.ok_or_else(incomplete)?;
    let blocking_evidence = blocking_evidence.ok_or_else(incomplete)?;
    for (index, (decision, blocking)) in cells.iter().enumerate() {
        if blocking.as_ref() != blocking_evidence.get(&decision.cell) {
            return Err(refuse(format!(
                "/cells/{index}/blocking_evidence: disagrees with the document's blocking_evidence list"
            )));
        }
    }
    let scope = scope.ok_or_else(incomplete)?;
    let head = ObjectId(head.ok_or_else(incomplete)?);
    let result = VerificationResult {
        decisions: cells.into_iter().map(|(decision, _)| decision).collect(),
        rejections: rejections.ok_or_else(incomplete)?,
        blocked: blocked.ok_or_else(incomplete)?,
        known_failures: known_failures.ok_or_else(incomplete)?,
        blocking_evidence,
        policy_digest: policy_digest.ok_or_else(incomplete)?,
        rounds: rounds.ok_or_else(incomplete)?,
        decided_acceptance: accepted_policy.ok_or_else(incomplete)? == "decided",
        head: Some(head.clone()),
        scope: Some(scope.clone()),
        ..VerificationResult::default()
    };
    Ok(Verification {
        repository: repository.ok_or_else(incomplete)?,
        scope,
        plan_sha256: plan_sha256.ok_or_else(incomplete)?,
        head,
        tree: ObjectId(tree.ok_or_else(incomplete)?),
        result,
    })
}

/// One bound evidence application.
#[derive(Debug, Clone, Copy)]
pub struct BoundApply<'a> {
    /// The pristine selection's exact bytes.
    pub selection: &'a [u8],
    /// The selection's planning context, as the context file holds it.
    /// `None` for a selection started from stored lists
    /// ([`crate::start`]), which has none: its own bytes, head, and event
    /// stand in for the context's.
    pub context: Option<&'a PlanningContext>,
    pub verification: &'a Verification,
    /// The scope the caller asked the verifier to read (`--scope`).
    pub scope: &'a Scope,
    /// Also overlay the verification's known failures and blocking
    /// dispositions (`--overlay-failures`): only for a `main`-scope
    /// post-merge selection. Without it they are dropped and their cells
    /// execute.
    pub overlay_failures: bool,
    /// `--plan-generation`: the generation the selection must be.
    pub plan_generation: Option<u32>,
    /// Print the applied plan instead of its legacy scope document.
    pub resolved_plan: bool,
    pub today: PolicyDate,
}

/// Applies a verification to a selection after binding it, receiver side:
///
/// 1. the selection validates ([`validate_selection`]), is the
///    `plan_generation` when one is given, and agrees with the context
///    ([`check_plan_against_context`]);
/// 2. the context is for this repository, and the document names this
///    repository, the selection's SHA-256, the context's head and tree, and
///    the requested scope;
/// 3. [`verify_selection`] binds the result to the selection, the context's
///    recomputed digest (without a context, the selection's), and the selection's cell list (one decision per
///    cell, in order) and checks the gate-input policy digest;
/// 4. [`apply_evidence`] applies it.
///
/// [`Outcome::stdout`] is the applied plan with `resolved_plan`, otherwise
/// its legacy scope document.
///
/// # Errors
///
/// A runtime error beginning `evidence-binding:` for a step 2 or 3 refusal
/// (and `--overlay-failures` outside a `main` post-merge selection), or
/// `scope-schema:` for another generation; otherwise as the steps.
pub fn apply_bound(input: &BoundApply<'_>) -> Result<Outcome> {
    let binding = |detail: String| PlanError::Runtime(format!("evidence-binding: {detail}"));
    let selection = validate_selection(input.selection, input.today)?;
    let generation = selection.plan().as_object().and_then(|plan| plan.get("schema_version")).and_then(Json::as_u64);
    if let Some(required) = input.plan_generation
        && generation != Some(u64::from(required))
    {
        return Err(PlanError::Runtime(format!(
            "scope-schema: the carried plan is version {}, this path requires {required}; resolve a fresh plan from \
             the admitted inputs",
            generation.map_or_else(|| "absent".to_owned(), |generation| generation.to_string())
        )));
    }
    let repository = RepositoryContext::rusty_biscuit();
    let stated = |name: &str| selection.plan().as_object().and_then(|plan| plan.get(name)).and_then(Json::as_str).unwrap_or_default();
    let (head, event, context_digest) = match input.context {
        Some(context) => {
            check_plan_against_context(selection.plan(), context)?;
            let digest = context
                .sha256()
                .map_err(|error| PlanError::Runtime(format!("the planning context is invalid: {error}")))?;
            if context.repository_id != repository.repository_id {
                return Err(binding(format!(
                    "the planning context is for repository {}; evidence is read for {}",
                    context.repository_id, repository.repository_id
                )));
            }
            (context.head.clone(), context.event.clone(), digest)
        }
        None => (ObjectId(stated("head").to_owned()), stated("event").to_owned(), selection.sha256().to_owned()),
    };
    let verification = input.verification;
    if verification.repository != repository {
        return Err(binding(format!("the verification is for repository {}", verification.repository.full_name)));
    }
    if verification.plan_sha256 != selection.sha256() {
        return Err(binding(format!(
            "the verification is of plan {}, not the selection {}",
            verification.plan_sha256,
            selection.sha256()
        )));
    }
    if verification.head != head {
        let whose = if input.context.is_some() { "the context's" } else { "the selection's" };
        return Err(binding(format!("the verification is of head {}, not {whose} {}", verification.head.0, head.0)));
    }
    if let Some(context) = input.context
        && verification.tree != context.tree
    {
        return Err(binding(format!("the verification is of tree {}, not the context's {}", verification.tree.0, context.tree.0)));
    }
    if verification.scope != *input.scope {
        return Err(binding(format!(
            "the verification read scope {}, not the requested {}",
            verification.scope.label(),
            input.scope.label()
        )));
    }
    let mut result = verification.result.clone();
    if input.overlay_failures {
        if *input.scope != Scope::Main || !matches!(event.as_str(), "push" | "workflow_dispatch") {
            return Err(binding(format!(
                "--overlay-failures needs a main-scope post-merge selection, not a {} plan read at {}",
                event,
                input.scope.label()
            )));
        }
    } else {
        // Dropping a verdict can only add work: each of these cells executes.
        result.known_failures.clear();
        result.blocking_evidence.clear();
    }
    let verification_context =
        VerificationContext { repository, scope: input.scope.clone(), head: head.clone(), context_digest };
    let decisions = verify_selection(&selection, &verification_context, &|_request| Ok(result.clone()))?;
    let mut outcome = apply_evidence(&selection, &verification_context, &decisions, input.today)?;
    if !input.resolved_plan {
        let plan = outcome.plan.as_object().ok_or_else(|| PlanError::runtime("the applied plan is not an object"))?;
        outcome.stdout = Json::Object(legacy_scope_document(plan)?);
    }
    Ok(outcome)
}
