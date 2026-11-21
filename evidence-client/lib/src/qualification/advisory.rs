//! The `ci-evidence-advisory` document (version 1): what one checked
//! evaluation says about every requirement of a version-9 plan, for the
//! advisory report.
//!
//! It is built only from validated decision data ([`VerificationResult`]):
//! the evaluated head and scope, each source's availability, the consulted
//! index versions and inbox refs, and one typed outcome per requirement.
//! Reasons are codes, never prose, so no error text, local path, or
//! credential can reach it; refs, keys, and ETags are refused unless they
//! are plain spellings. The reader is strict: a closed field set, strict
//! JSON, and the exact requirement set of the plan it is bound to. Field
//! rules are in `evidence-client/docs/contracts.md#ci-evidence-advisory`.

use std::collections::BTreeSet;

use crate::canonical::{Json, Object, Problem, child_pointer, index_pointer, load_strict};
use crate::contracts::{ENVIRONMENTS, GATES};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::keys::{CellKey, Scope};
use crate::storage::{ETag, ObjectKey};

use super::plan::{PLAN_SIZE_LIMIT, Plan, PlanGeneration};
use super::{
    CellOutcome, ConsultedInboxRef, ConsultedVersion, FRESHNESS_ROUNDS, Outcome, SourceAvailability,
    SourceOutage, SourceState, VerificationResult,
};

/// The advisory document's `kind`.
pub const ADVISORY_KIND: &str = "ci-evidence-advisory";
/// The advisory generation this client writes and reads.
pub const ADVISORY_SCHEMA_VERSION: u64 = 1;

/// The plan bytes and head an advisory is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvisoryBinding {
    /// Lowercase SHA-256 of the plan bytes.
    pub plan_sha256: String,
    /// The evaluated head.
    pub head: ObjectId,
}

/// A validated advisory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advisory {
    pub binding: AdvisoryBinding,
    /// `main`, `prs/<number>`, or `branches/<digest>`.
    pub scope: String,
    pub rounds: u32,
    pub availability: SourceAvailability,
    /// Sorted by key, unique; a recorded absence has no ETag.
    pub consulted: Vec<ConsultedVersion>,
    /// Sorted by ref, unique.
    pub consulted_inbox: Vec<ConsultedInboxRef>,
    /// Dispatch cells in plan order, then the plan's other requirements in
    /// requirement order.
    pub outcomes: Vec<CellOutcome>,
}

const ROOT_FIELDS: &[&str] = &[
    "kind",
    "schema_version",
    "plan_sha256",
    "head",
    "scope",
    "rounds",
    "sources",
    "consulted",
    "outcomes",
];
const SOURCE_FIELDS: &[&str] = &["state", "reason"];
const SOURCES: &[&str] = &["durable", "inbox"];
const CONSULTED_FIELDS: &[&str] = &["indexes", "inbox"];
const INDEX_FIELDS: &[&str] = &["key", "etag"];
const INBOX_FIELDS: &[&str] = &["ref", "commit"];
const OUTCOME_FIELDS: &[&str] = &["package", "environment", "gate", "dispatch", "outcome", "reason"];

fn hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn plain(text: &str, limit: usize, extra: &[u8]) -> bool {
    !text.is_empty()
        && text.len() <= limit
        && !text.contains("..")
        && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || extra.contains(&byte))
}

fn safe_ref(text: &str) -> bool {
    text.starts_with("refs/") && !text.contains("//") && plain(text, 255, b"._/-")
}

fn safe_key(text: &str) -> bool {
    plain(text, 1024, b"._/=%-")
}

fn safe_etag(text: &str) -> bool {
    plain(text, 256, b"\"/:._+=-")
}

/// A reason code: lowercase words joined by hyphens.
fn safe_code(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= 64
        && !text.starts_with('-')
        && !text.ends_with('-')
        && text.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn safe_scope(text: &str) -> bool {
    text == "main"
        || text.strip_prefix("prs/").is_some_and(|number| {
            !number.is_empty() && !number.starts_with('0') && number.bytes().all(|byte| byte.is_ascii_digit())
        })
        || text.strip_prefix("branches/").is_some_and(|digest| hex(digest, 64))
}

fn invalid(source: &str, problems: &[Problem]) -> EvidenceError {
    let joined: Vec<String> = problems.iter().map(Problem::to_string).collect();
    EvidenceError::InvalidInput(format!("{source}: {}", joined.join("; ")))
}

fn problem(problems: &mut Vec<Problem>, pointer: &str, detail: &str) {
    problems.push(Problem::new("invalid-advisory", pointer, format!("invalid-advisory: {detail}")));
}

/// The plan cells an advisory must report, dispatch cells first.
fn expected_cells(plan: &Plan) -> Result<Vec<(CellKey, bool)>, String> {
    if plan.generation() != PlanGeneration::V9 {
        return Err(format!(
            "a version {} plan states no reporting requirements, so it has no advisory",
            plan.generation().number()
        ));
    }
    let evaluation = plan.evaluation_plan();
    Ok(evaluation.cells().iter().map(|planned| (planned.cell.clone(), !planned.reporting_only)).collect())
}

impl Advisory {
    /// The advisory of `result`, an evaluation of every cell of `plan`.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] when `plan` is not version 9, the
    /// result was evaluated for another head or for other cells, or a
    /// consulted ref, key, or ETag is not a plain spelling.
    pub fn from_result(
        result: &VerificationResult,
        plan: &Plan,
        binding: AdvisoryBinding,
    ) -> Result<Self, EvidenceError> {
        let refuse = |detail: String| EvidenceError::InvalidInput(format!("the advisory cannot be written: {detail}"));
        let expected = expected_cells(plan).map_err(refuse)?;
        if result.head.as_ref() != Some(&binding.head) {
            return Err(refuse(format!("the evaluation is not of head {}", binding.head.0)));
        }
        let scope = result.scope.as_ref().map(Scope::label).ok_or_else(|| refuse("the evaluation names no scope".to_owned()))?;
        let reported: Vec<(CellKey, bool)> =
            result.outcomes.iter().map(|outcome| (outcome.cell.clone(), outcome.dispatch)).collect();
        if reported != expected {
            return Err(refuse("the evaluation's outcomes are not one per requirement of the plan".to_owned()));
        }
        let advisory = Self {
            binding,
            scope,
            rounds: result.rounds,
            availability: result.availability,
            consulted: result.consulted.clone(),
            consulted_inbox: result.consulted_inbox.clone(),
            outcomes: result.outcomes.clone(),
        };
        let mut problems = Vec::new();
        Self::read(&advisory.to_json(), plan, &advisory.binding, &mut problems);
        match problems.first() {
            None => Ok(advisory),
            Some(first) => Err(refuse(first.to_string())),
        }
    }

    /// The document's JSON value.
    pub fn to_json(&self) -> Json {
        let source = |state: SourceState| {
            let mut entry = Object::new();
            match state {
                SourceState::Available => entry.insert("state", "available").insert("reason", Json::Null),
                SourceState::Unavailable(outage) => {
                    entry.insert("state", "unavailable").insert("reason", outage.as_str())
                }
            };
            Json::Object(entry)
        };
        let mut sources = Object::new();
        sources.insert("durable", source(self.availability.durable)).insert("inbox", source(self.availability.inbox));
        let indexes = self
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
        let inbox = self
            .consulted_inbox
            .iter()
            .map(|version| {
                let mut entry = Object::new();
                entry.insert("ref", Json::string(&version.reference)).insert("commit", Json::string(&version.commit.0));
                Json::Object(entry)
            })
            .collect();
        let mut consulted = Object::new();
        consulted.insert("indexes", Json::Array(indexes)).insert("inbox", Json::Array(inbox));
        let outcomes = self
            .outcomes
            .iter()
            .map(|outcome| {
                let mut entry = Object::new();
                entry
                    .insert("package", Json::string(&outcome.cell.package))
                    .insert("environment", Json::string(&outcome.cell.environment))
                    .insert("gate", Json::string(&outcome.cell.gate))
                    .insert("dispatch", Json::Bool(outcome.dispatch))
                    .insert("outcome", outcome.outcome.as_str())
                    .insert("reason", outcome.reason.as_deref().map_or(Json::Null, Json::string));
                Json::Object(entry)
            })
            .collect();
        let mut document = Object::new();
        document
            .insert("kind", ADVISORY_KIND)
            .insert("schema_version", Json::uint(ADVISORY_SCHEMA_VERSION))
            .insert("plan_sha256", Json::string(&self.binding.plan_sha256))
            .insert("head", Json::string(&self.binding.head.0))
            .insert("scope", Json::string(&self.scope))
            .insert("rounds", Json::uint(u64::from(self.rounds)))
            .insert("sources", Json::Object(sources))
            .insert("consulted", Json::Object(consulted))
            .insert("outcomes", Json::Array(outcomes));
        Json::Object(document)
    }

    /// Loads and validates advisory bytes bound to `binding` against the
    /// version-9 `plan` they report on. `source` names the file in an error.
    ///
    /// # Errors
    ///
    /// [`EvidenceError::InvalidInput`] listing every located problem.
    pub fn from_bytes(bytes: &[u8], source: &str, plan: &Plan, binding: &AdvisoryBinding) -> Result<Self, EvidenceError> {
        let value = load_strict(bytes, PLAN_SIZE_LIMIT).map_err(|problem| invalid(source, &[problem]))?;
        let mut problems = Vec::new();
        match Self::read(&value, plan, binding, &mut problems) {
            Some(advisory) if problems.is_empty() => Ok(advisory),
            _ => Err(invalid(source, &problems)),
        }
    }

    fn read(value: &Json, plan: &Plan, binding: &AdvisoryBinding, problems: &mut Vec<Problem>) -> Option<Self> {
        let Some(root) = value.as_object() else {
            problem(problems, "", "the advisory must be a JSON object");
            return None;
        };
        closed(root, "", ROOT_FIELDS, problems);
        if root.get("kind").and_then(Json::as_str) != Some(ADVISORY_KIND) {
            problem(problems, "/kind", &format!("must be {ADVISORY_KIND:?}"));
        }
        match root.get("schema_version").and_then(Json::as_u64) {
            Some(ADVISORY_SCHEMA_VERSION) => {}
            _ => problem(problems, "/schema_version", &format!("must be the integer {ADVISORY_SCHEMA_VERSION}")),
        }
        let plan_sha256 = text(root, "", "plan_sha256", problems, |text| hex(text, 64), "64 lowercase hex digits");
        let head = text(root, "", "head", problems, |text| hex(text, 40), "a 40-digit lowercase commit ID");
        if plan_sha256.as_deref().is_some_and(|digest| digest != binding.plan_sha256) {
            problem(problems, "/plan_sha256", "is bound to other plan bytes than the plan read");
        }
        if head.as_deref().is_some_and(|head| head != binding.head.0) {
            problem(problems, "/head", &format!("is bound to another plan head than {}", binding.head.0));
        }
        let scope = text(root, "", "scope", problems, safe_scope, "main, prs/<number>, or branches/<digest>");
        let rounds = match root.get("rounds").and_then(Json::as_u64) {
            Some(rounds) if rounds <= u64::from(FRESHNESS_ROUNDS) => Some(rounds as u32),
            _ => {
                problem(problems, "/rounds", &format!("must be an integer from 0 to {FRESHNESS_ROUNDS}"));
                None
            }
        };
        let availability = read_sources(root.get("sources"), problems);
        let (consulted, consulted_inbox) = read_consulted(root.get("consulted"), problems);
        let outcomes = read_outcomes(root.get("outcomes"), plan, problems);
        Some(Self {
            binding: AdvisoryBinding { plan_sha256: plan_sha256?, head: ObjectId(head?) },
            scope: scope?,
            rounds: rounds?,
            availability: availability?,
            consulted: consulted?,
            consulted_inbox: consulted_inbox?,
            outcomes: outcomes?,
        })
    }
}

/// Every unexpected member and every missing one; all fields are required.
fn closed(object: &Object, pointer: &str, fields: &[&str], problems: &mut Vec<Problem>) {
    for name in fields {
        if !object.contains(name) {
            problem(problems, &child_pointer(pointer, name), "is required");
        }
    }
    for (key, _) in object.iter() {
        if !key.as_str().is_some_and(|key| fields.contains(&key)) {
            problem(problems, pointer, &format!("has unknown field {:?}", key.to_string_lossy()));
        }
    }
}

/// A present string member satisfying `valid`; a missing one is reported by
/// [`closed`].
fn text(
    object: &Object,
    pointer: &str,
    name: &str,
    problems: &mut Vec<Problem>,
    valid: impl Fn(&str) -> bool,
    spelling: &str,
) -> Option<String> {
    let value = object.get(name)?;
    match value.as_str() {
        Some(text) if valid(text) => Some(text.to_owned()),
        _ => {
            problem(problems, &child_pointer(pointer, name), &format!("must be {spelling}"));
            None
        }
    }
}

/// A present object member.
fn object<'a>(value: Option<&'a Json>, pointer: &str, problems: &mut Vec<Problem>) -> Option<&'a Object> {
    let value = value?;
    let object = value.as_object();
    if object.is_none() {
        problem(problems, pointer, "must be an object");
    }
    object
}

/// A present array member's objects; `None` when it or any member is not an
/// object (each such member reported).
fn objects<'a>(value: Option<&'a Json>, pointer: &str, problems: &mut Vec<Problem>) -> Option<Vec<(String, &'a Object)>> {
    let value = value?;
    let Some(items) = value.as_array() else {
        problem(problems, pointer, "must be a list");
        return None;
    };
    let mut all = Some(Vec::with_capacity(items.len()));
    for (index, item) in items.iter().enumerate() {
        let at = index_pointer(pointer, index);
        match (item.as_object(), all.as_mut()) {
            (Some(object), Some(all)) => all.push((at, object)),
            (Some(_), None) => {}
            (None, _) => {
                problem(problems, &at, "must be an object");
                all = None;
            }
        }
    }
    all
}

fn read_sources(value: Option<&Json>, problems: &mut Vec<Problem>) -> Option<SourceAvailability> {
    let sources = object(value, "/sources", problems)?;
    closed(sources, "/sources", SOURCES, problems);
    let mut read = |name: &str| -> Option<SourceState> {
        let at = child_pointer("/sources", name);
        let source = object(sources.get(name), &at, problems)?;
        closed(source, &at, SOURCE_FIELDS, problems);
        let state = source.get("state")?;
        let reason = source.get("reason")?;
        match (state.as_str(), reason) {
            (Some("available"), Json::Null) => Some(SourceState::Available),
            (Some("available"), _) => {
                problem(problems, &child_pointer(&at, "reason"), "must be null for an available source");
                None
            }
            (Some("unavailable"), reason) => match reason.as_str().and_then(SourceOutage::parse) {
                Some(outage) => Some(SourceState::Unavailable(outage)),
                None => {
                    problem(
                        problems,
                        &child_pointer(&at, "reason"),
                        "must be not-configured, read-failed, or changed-every-round for an unavailable source",
                    );
                    None
                }
            },
            _ => {
                problem(problems, &child_pointer(&at, "state"), "must be available or unavailable");
                None
            }
        }
    };
    let durable = read("durable");
    let inbox = read("inbox");
    Some(SourceAvailability { durable: durable?, inbox: inbox? })
}

#[allow(clippy::type_complexity)]
fn read_consulted(
    value: Option<&Json>,
    problems: &mut Vec<Problem>,
) -> (Option<Vec<ConsultedVersion>>, Option<Vec<ConsultedInboxRef>>) {
    let Some(consulted) = object(value, "/consulted", problems) else {
        return (None, None);
    };
    closed(consulted, "/consulted", CONSULTED_FIELDS, problems);
    let indexes = objects(consulted.get("indexes"), "/consulted/indexes", problems).and_then(|entries| {
        let mut all = Some(Vec::with_capacity(entries.len()));
        let mut keys = Vec::with_capacity(entries.len());
        for (at, entry) in entries {
            closed(entry, &at, INDEX_FIELDS, problems);
            let key = text(entry, &at, "key", problems, safe_key, "a plain object key");
            let etag = match entry.get("etag") {
                None => None,
                Some(Json::Null) => Some(None),
                Some(Json::String(_)) => {
                    text(entry, &at, "etag", problems, safe_etag, "a plain ETag, or null for an absent object").map(Some)
                }
                Some(_) => {
                    problem(problems, &child_pointer(&at, "etag"), "must be a plain ETag, or null for an absent object");
                    None
                }
            };
            if let Some(key) = &key {
                keys.push(key.clone());
            }
            match (key, etag, all.as_mut()) {
                (Some(key), Some(etag), Some(all)) => {
                    all.push(ConsultedVersion { key: ObjectKey(key), etag: etag.map(ETag) });
                }
                _ => all = None,
            }
        }
        sorted_unique("/consulted/indexes", &keys, "key", problems);
        all
    });
    let inbox = objects(consulted.get("inbox"), "/consulted/inbox", problems).and_then(|entries| {
        let mut all = Some(Vec::with_capacity(entries.len()));
        let mut refs = Vec::with_capacity(entries.len());
        for (at, entry) in entries {
            closed(entry, &at, INBOX_FIELDS, problems);
            let reference = text(entry, &at, "ref", problems, safe_ref, "a plain refs/… name");
            let commit = text(entry, &at, "commit", problems, |text| hex(text, 40), "a 40-digit lowercase commit ID");
            if let Some(reference) = &reference {
                refs.push(reference.clone());
            }
            match (reference, commit, all.as_mut()) {
                (Some(reference), Some(commit), Some(all)) => {
                    all.push(ConsultedInboxRef { reference, commit: ObjectId(commit) });
                }
                _ => all = None,
            }
        }
        sorted_unique("/consulted/inbox", &refs, "ref", problems);
        all
    });
    (indexes, inbox)
}

fn sorted_unique<T: Ord + std::fmt::Debug>(pointer: &str, keys: &[T], what: &str, problems: &mut Vec<Problem>) {
    let mut seen = BTreeSet::new();
    for key in keys {
        if !seen.insert(key) {
            problem(problems, pointer, &format!("names {what} {key:?} twice"));
        }
    }
    if keys.windows(2).any(|pair| pair[0] > pair[1]) {
        problem(problems, pointer, &format!("must be sorted by {what}"));
    }
}

fn read_outcomes(value: Option<&Json>, plan: &Plan, problems: &mut Vec<Problem>) -> Option<Vec<CellOutcome>> {
    let entries = objects(value, "/outcomes", problems)?;
    let expected = match expected_cells(plan) {
        Ok(expected) => expected,
        Err(reason) => {
            problem(problems, "/outcomes", &reason);
            return None;
        }
    };
    let mut all = Some(Vec::with_capacity(entries.len()));
    for (at, entry) in entries {
        closed(entry, &at, OUTCOME_FIELDS, problems);
        let package = text(entry, &at, "package", problems, |text| !text.is_empty(), "a package name");
        let environment = text(entry, &at, "environment", problems, |text| ENVIRONMENTS.contains(&text), "a known environment");
        let gate = text(entry, &at, "gate", problems, |text| GATES.contains(&text), "a known gate");
        let dispatch = match entry.get("dispatch") {
            None => None,
            Some(Json::Bool(flag)) => Some(*flag),
            Some(_) => {
                problem(problems, &child_pointer(&at, "dispatch"), "must be a boolean");
                None
            }
        };
        let outcome = match entry.get("outcome") {
            None => None,
            Some(value) => {
                let parsed = value.as_str().and_then(Outcome::parse);
                if parsed.is_none() {
                    problem(
                        problems,
                        &child_pointer(&at, "outcome"),
                        "must be passed, failed, conflict, unproved, unavailable, or accepted-gap",
                    );
                }
                parsed
            }
        };
        let reason = match (outcome, entry.get("reason")) {
            (_, None) => None,
            (Some(Outcome::Passed), Some(Json::Null)) => Some(None),
            (Some(Outcome::Passed), Some(_)) => {
                problem(problems, &child_pointer(&at, "reason"), "must be null for a passed outcome");
                None
            }
            (_, Some(Json::String(_))) => text(entry, &at, "reason", problems, safe_code, "a reason code").map(Some),
            (_, Some(_)) => {
                problem(problems, &child_pointer(&at, "reason"), "must be a reason code for an outcome that did not pass");
                None
            }
        };
        match (package, environment, gate, dispatch, outcome, reason, all.as_mut()) {
            (Some(package), Some(environment), Some(gate), Some(dispatch), Some(outcome), Some(reason), Some(all)) => {
                all.push(CellOutcome { cell: CellKey { package, environment, gate }, dispatch, outcome, reason });
            }
            _ => all = None,
        }
    }
    let all = all?;
    let label = |cell: &CellKey| format!("{}/{}/{}", cell.package, cell.environment, cell.gate);
    let mut seen = BTreeSet::new();
    for (index, outcome) in all.iter().enumerate() {
        let at = index_pointer("/outcomes", index);
        if !seen.insert(&outcome.cell) {
            problem(problems, &at, &format!("reports {} twice", label(&outcome.cell)));
            continue;
        }
        match expected.iter().find(|(cell, _)| cell == &outcome.cell) {
            None => problem(problems, &at, &format!("reports {}, which is no requirement of the plan", label(&outcome.cell))),
            Some((_, dispatch)) if *dispatch != outcome.dispatch => {
                problem(problems, &child_pointer(&at, "dispatch"), "differs from whether the plan dispatches the cell");
            }
            Some(_) => {}
        }
    }
    for (cell, _) in &expected {
        if !seen.contains(cell) {
            problem(problems, "/outcomes", &format!("omits the requirement {}", label(cell)));
        }
    }
    let reported: Vec<&CellKey> = all.iter().map(|outcome| &outcome.cell).collect();
    let ordered: Vec<&CellKey> = expected.iter().map(|(cell, _)| cell).filter(|cell| seen.contains(cell)).collect();
    if reported.len() == ordered.len() && reported != ordered {
        problem(problems, "/outcomes", "must list dispatch cells in plan order, then the other requirements in requirement order");
    }
    Some(all)
}

/// [`Advisory::from_result`] as its document.
///
/// # Errors
///
/// As [`Advisory::from_result`].
pub fn advisory_document(result: &VerificationResult, plan: &Plan, binding: AdvisoryBinding) -> Result<Json, EvidenceError> {
    Ok(Advisory::from_result(result, plan, binding)?.to_json())
}
