//! The coverage certification (version 2, reading version 1 as history) and
//! the `anchor_envelope` (version 1) that stores one at
//! `rb/anchors/<environment>.json`.
//!
//! The certification is the document `reuse_validation.py certify` writes;
//! [`Certification::parse`] is a port of `schema.validate_certification`,
//! problem codes included. The envelope keeps the certification's exact
//! bytes as a string, so the stored proof is byte-for-byte the one the run
//! produced, and binds it to the content-addressed plan it cites and to the
//! evidence identities that qualified its covered cells. See
//! `evidence-client/docs/anchors.md`.

use std::collections::BTreeSet;

use crate::canonical::python::repr;
use crate::canonical::{Json, Object, Problem, load_strict};

use super::document::{
    CONTROL_DOCUMENT_LIMIT, Document, Fields, array, git_object, nested, one_of, problem, sha256,
    string,
};
use super::original::{ENVIRONMENTS, GATES, is_git_sha, is_sha256};

/// `schema.CERTIFICATION_SCHEMA_VERSION`: the generation written. Version 2
/// lets a covered entry carry `components`, so a certification relies on a
/// component's digest rather than a whole-cell one.
pub const CERTIFICATION_SCHEMA_VERSION: u64 = 2;
/// `schema.HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS`: generations still read
/// as stored proof. Their covered entries are whole-cell digests only.
pub const HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS: &[u64] = &[1];
/// `schema.EVENTS`.
pub const EVENTS: &[&str] = &["pull_request", "push", "schedule", "workflow_dispatch"];
/// `schema.ANCHOR_MODES`.
pub const ANCHOR_MODES: &[&str] = &["incremental", "full"];
/// `schema.ANCHOR_SOURCE_KINDS`.
pub const ANCHOR_SOURCE_KINDS: &[&str] = &["nightly-certified", "nightly-legacy", "none"];
/// `schema.ANCHOR_REASON_SHAPES`: each reason and the `(mode, source kind)`
/// it implies.
pub const ANCHOR_REASONS: &[(&str, &str, &str)] = &[
    ("bootstrap-no-run", "full", "none"),
    ("api-failure", "full", "none"),
    ("search-exhausted", "full", "none"),
    ("policy-uncertified", "full", "none"),
    ("no-qualifying-ancestor", "full", "none"),
    ("certified-ancestor", "incremental", "nightly-certified"),
    ("legacy-wsl2-ancestor", "incremental", "nightly-legacy"),
    ("open-work", "incremental", "none"),
];

const CERTIFICATION_FIELDS: &[&str] = &[
    "schema_version",
    "run_id",
    "attempt",
    "workflow_path",
    "event",
    "head",
    "tree",
    "environment",
    "coverage_policy_version",
    "environments_digest",
    "plan_identity",
    "anchors_used",
    "certified",
    "cells",
    "covered_cells",
    "audits",
];
const CERTIFICATION_ANCHOR_FIELDS: &[&str] = &[
    "environment",
    "mode",
    "anchor",
    "reason",
    "source",
    "policy_delta",
    "inherited_cells",
    "reopened_cells",
];
const CELL_COUNTS: &[&str] = &["executing", "reused", "accepted_gap", "inherited"];

/// One `{package, gate, contract}` entry: a cell and the planner's
/// `coverage_contract` digest for what it must prove.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ContractCell {
    pub package: String,
    pub gate: String,
    /// The whole-cell digest, or the aggregate of `components`.
    pub contract: String,
    /// The component digests of a maintenance-bearing cell; `None` for a
    /// legacy whole-cell entry.
    pub components: Option<crate::plan_contract::coverage::ComponentDigests>,
}

/// A validated version-1 or version-2 coverage certification.
#[derive(Debug, Clone, PartialEq)]
pub struct Certification {
    pub schema_version: u64,
    pub run_id: u64,
    pub attempt: u64,
    pub workflow_path: String,
    pub event: String,
    pub head: String,
    pub tree: String,
    pub environment: String,
    pub coverage_policy_version: u64,
    pub environments_digest: String,
    pub plan_identity: String,
    /// `anchors_used`, as written: the plan's anchors without their
    /// `required_cells`.
    pub anchors_used: Vec<Json>,
    pub certified: bool,
    /// `cells`: `executing`, `reused`, `accepted_gap`, `inherited`.
    pub counts: [u64; 4],
    pub covered_cells: Vec<ContractCell>,
    /// `audits`: `(required, passed)`.
    pub audits: (u64, u64),
}

impl Certification {
    /// Loads `bytes` strictly (duplicate keys, trailing content, and the
    /// other loader refusals included) and validates them as
    /// `schema.validate_certification` does.
    ///
    /// # Errors
    ///
    /// Every problem, each beginning with its code; an unsupported version
    /// is reported alone (`unknown-schema-version`).
    pub fn parse(bytes: &[u8]) -> Result<Self, Vec<String>> {
        let value = load_strict(bytes, CONTROL_DOCUMENT_LIMIT).map_err(|found| vec![found.to_string()])?;
        Self::from_value(&value)
    }

    /// As [`Self::parse`], for a loaded value.
    ///
    /// # Errors
    ///
    /// As [`Self::parse`].
    pub fn from_value(value: &Json) -> Result<Self, Vec<String>> {
        let problems = certification_problems(value);
        if !problems.is_empty() {
            return Err(problems);
        }
        let object = value.as_object().expect("validated as an object");
        let text = |name: &str| object.get(name).and_then(Json::as_str).expect("validated string").to_owned();
        let number = |name: &str| object.get(name).and_then(Json::as_u64).expect("validated integer");
        let counts = object.get("cells").and_then(Json::as_object).expect("validated counts");
        let audits = object.get("audits").and_then(Json::as_object).expect("validated audits");
        let count = |of: &Object, name: &str| of.get(name).and_then(Json::as_u64).expect("validated count");
        Ok(Self {
            schema_version: number("schema_version"),
            run_id: number("run_id"),
            attempt: number("attempt"),
            workflow_path: text("workflow_path"),
            event: text("event"),
            head: text("head"),
            tree: text("tree"),
            environment: text("environment"),
            coverage_policy_version: number("coverage_policy_version"),
            environments_digest: text("environments_digest"),
            plan_identity: text("plan_identity"),
            anchors_used: object.get("anchors_used").and_then(Json::as_array).expect("validated list").to_vec(),
            certified: object.get("certified").and_then(Json::as_bool).expect("validated boolean"),
            counts: [
                count(counts, "executing"),
                count(counts, "reused"),
                count(counts, "accepted_gap"),
                count(counts, "inherited"),
            ],
            covered_cells: contract_cells(object.get("covered_cells").expect("validated list")),
            audits: (count(audits, "required"), count(audits, "passed")),
        })
    }
}

/// The `{package, gate, contract}` cells of an already validated list.
fn contract_cells(value: &Json) -> Vec<ContractCell> {
    let text = |cell: &Object, name: &str| {
        cell.get(name).and_then(Json::as_str).expect("a validated contract cell").to_owned()
    };
    value
        .as_array()
        .expect("a validated list")
        .iter()
        .map(|cell| {
            let cell = cell.as_object().expect("a validated contract cell");
            ContractCell {
                package: text(cell, "package"),
                gate: text(cell, "gate"),
                contract: text(cell, "contract"),
                components: crate::plan_contract::coverage::entry_components("", cell).expect("validated components"),
            }
        })
        .collect()
}

fn malformed(text: String) -> String {
    format!("malformed-receipt: {text}")
}

/// `schema._keys` with the original code.
fn keys(where_: &str, value: &Json, fields: &[&str]) -> Vec<String> {
    let Some(object) = value.as_object() else {
        return vec![malformed(format!("{where_} must be an object"))];
    };
    let mut problems: Vec<String> = fields
        .iter()
        .filter(|name| !object.contains(name))
        .map(|name| malformed(format!("{where_} is missing required field '{name}'")))
        .collect();
    for (name, _) in object.sorted() {
        let name = name.to_string_lossy();
        if !fields.contains(&name.as_str()) {
            problems.push(malformed(format!("{where_} has unknown field '{name}'")));
        }
    }
    problems
}

fn member(where_: &str, value: &Json, allowed: &[&str], code: &str) -> Vec<String> {
    if value.as_str().is_some_and(|text| allowed.contains(&text)) {
        Vec::new()
    } else {
        vec![format!("{code}: {where_} is {}, expected one of {allowed:?}", repr(Some(value)))]
    }
}

fn sha(where_: &str, value: &Json) -> Vec<String> {
    if value.as_str().is_some_and(is_git_sha) {
        Vec::new()
    } else {
        vec![malformed(format!("{where_} is not a full Git object ID: {}", repr(Some(value))))]
    }
}

fn hex_digest(value: &Json) -> bool {
    value
        .as_str()
        .is_some_and(|text| (16..=64).contains(&text.len()) && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
}

/// `type(value) is int and value >= 1`.
fn positive(value: &Json) -> bool {
    value.as_u64().is_some_and(|number| number >= 1)
}

/// `schema._contract_cells`; `components` admits a component map on an entry.
fn contract_cell_problems(where_: &str, cells: &Json, components: bool) -> Vec<String> {
    let Some(items) = cells.as_array() else {
        return vec![malformed(format!("{where_} must be a list"))];
    };
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for cell in items {
        let shaped = cell.as_object().and_then(|object| {
            let names: BTreeSet<String> = object.iter().map(|(name, _)| name.to_string_lossy()).collect();
            let mut expected: BTreeSet<String> = ["package", "gate", "contract"].map(str::to_owned).into();
            if components && object.contains("components") {
                expected.insert("components".to_owned());
            }
            let package = object.get("package")?.as_str().filter(|text| !text.is_empty())?;
            let gate = object.get("gate")?.as_str().filter(|gate| GATES.contains(gate))?;
            let contract = object.get("contract")?.as_str().filter(|text| is_sha256(text))?;
            (names == expected && object.len() == expected.len()).then(|| (package.to_owned(), gate.to_owned(), contract))
        });
        let Some((package, gate, _)) = shaped else {
            problems.push(malformed(format!(
                "{where_} entries are exactly {{package, gate, contract}} with a known gate and a coverage contract digest"
            )));
            return problems;
        };
        let object = cell.as_object().expect("shaped");
        if let Err(problem) = crate::plan_contract::coverage::entry_components(&format!("{where_} {package}/{gate}"), object) {
            problems.push(problem);
            return problems;
        }
        if !seen.insert((package.clone(), gate.clone())) {
            problems.push(malformed(format!("{where_} repeats {package}/{gate}")));
        }
    }
    problems
}

/// `schema._coverage_anchor` with `CERTIFICATION_ANCHOR_FIELDS`.
fn coverage_anchor_problems(where_: &str, entry: &Json) -> Vec<String> {
    let mut problems = keys(where_, entry, CERTIFICATION_ANCHOR_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let object = entry.as_object().expect("checked by keys");
    let field = |name: &str| object.get(name).expect("checked by keys");
    problems.extend(member(&format!("{where_} environment"), field("environment"), ENVIRONMENTS, "unknown-environment"));
    problems.extend(member(&format!("{where_} mode"), field("mode"), ANCHOR_MODES, "malformed-receipt"));
    let reasons: Vec<&str> = ANCHOR_REASONS.iter().map(|(reason, _, _)| *reason).collect();
    problems.extend(member(&format!("{where_} reason"), field("reason"), &reasons, "malformed-receipt"));
    let source = field("source");
    let source_problems = keys(&format!("{where_} source"), source, &["kind", "run_id", "head"]);
    let source_complete = source_problems.is_empty();
    problems.extend(source_problems);
    let source_kind = source.as_object().and_then(|source| source.get("kind")).and_then(Json::as_str);
    if source_complete {
        let source = source.as_object().expect("checked by keys");
        let kind = source.get("kind").expect("checked");
        problems.extend(member(&format!("{where_} source kind"), kind, ANCHOR_SOURCE_KINDS, "malformed-receipt"));
        if kind.as_str() != Some("none") {
            if !positive(source.get("run_id").expect("checked")) {
                problems.push(malformed(format!("{where_} source run_id must be a positive integer")));
            }
            problems.extend(sha(&format!("{where_} source head"), source.get("head").expect("checked")));
        } else if source.get("run_id") != Some(&Json::Null) || source.get("head") != Some(&Json::Null) {
            problems.push(malformed(format!(
                "{where_} source of kind 'none' carries neither a run_id nor a head"
            )));
        }
    }
    let mode = field("mode").as_str();
    if mode == Some("full") {
        if field("anchor") != &Json::Null {
            problems.push(malformed(format!("{where_} is a full-scope fallback and cannot carry an anchor")));
        }
    } else {
        problems.extend(sha(&format!("{where_} anchor"), field("anchor")));
    }
    if let Some(&(reason, implied_mode, implied_kind)) =
        ANCHOR_REASONS.iter().find(|(reason, _, _)| Some(*reason) == field("reason").as_str())
    {
        if mode != Some(implied_mode) {
            problems.push(malformed(format!(
                "{where_} reason '{reason}' implies mode '{implied_mode}', not {}",
                repr(Some(field("mode")))
            )));
        }
        if source.as_object().is_some() && source_kind != Some(implied_kind) {
            problems.push(malformed(format!(
                "{where_} reason '{reason}' implies a '{implied_kind}' source, not {}",
                repr(source.as_object().and_then(|source| source.get("kind")))
            )));
        }
    }
    for name in ["policy_delta", "inherited_cells", "reopened_cells"] {
        let Some(cells) = field(name).as_array() else {
            problems.push(malformed(format!("{where_} {name} must be a list")));
            continue;
        };
        let well_formed = cells.iter().all(|cell| {
            cell.as_object().is_some_and(|cell| {
                cell.len() == 2
                    && cell.get("package").and_then(Json::as_str).is_some()
                    && cell.get("gate").and_then(Json::as_str).is_some_and(|gate| GATES.contains(&gate))
            })
        });
        if !well_formed {
            problems.push(malformed(format!(
                "{where_} {name} entries are exactly {{package, gate}} with a known gate"
            )));
        }
    }
    let nonempty = |name: &str| field(name).as_array().is_some_and(|cells| !cells.is_empty());
    if mode == Some("full") && nonempty("inherited_cells") {
        problems.push(malformed(format!("{where_} is a full-scope fallback and inherits no cells")));
    }
    if mode == Some("full") && nonempty("reopened_cells") {
        problems.push(malformed(format!("{where_} is a full-scope fallback and reopens no cells")));
    }
    if let (Some(inherited), Some(reopened)) = (field("inherited_cells").as_array(), field("reopened_cells").as_array()) {
        let key = |cell: &Json| {
            cell.as_object()
                .map(|cell| (cell.get("package").cloned(), cell.get("gate").cloned()))
        };
        let inherited: Vec<_> = inherited.iter().filter_map(key).collect();
        if reopened.iter().filter_map(key).any(|cell| inherited.contains(&cell)) {
            problems.push(malformed(format!("{where_} both inherits and reopens a cell")));
        }
    }
    problems
}

/// `schema.validate_certification`.
fn certification_problems(document: &Json) -> Vec<String> {
    let version = document.as_object().and_then(|object| object.get("schema_version"));
    if let Some(version) = version
        && !version.as_u64().is_some_and(|version| {
            version == CERTIFICATION_SCHEMA_VERSION || HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS.contains(&version)
        })
    {
        return vec![format!(
            "unknown-schema-version: coverage certification is version {}, this tool reads {CERTIFICATION_SCHEMA_VERSION}",
            repr(Some(version))
        )];
    }
    let mut problems = keys("coverage certification", document, CERTIFICATION_FIELDS);
    if !problems.is_empty() {
        return problems;
    }
    let object = document.as_object().expect("checked by keys");
    let field = |name: &str| object.get(name).expect("checked by keys");
    for name in ["run_id", "attempt"] {
        if !positive(field(name)) {
            problems.push(malformed(format!("coverage certification {name} must be a positive integer")));
        }
    }
    if field("workflow_path").as_str().is_none_or(str::is_empty) {
        problems.push(malformed("coverage certification workflow_path must be a non-empty string".to_owned()));
    }
    problems.extend(member("coverage certification event", field("event"), EVENTS, "malformed-receipt"));
    for name in ["head", "tree"] {
        problems.extend(sha(&format!("coverage certification {name}"), field(name)));
    }
    problems.extend(member(
        "coverage certification environment",
        field("environment"),
        ENVIRONMENTS,
        "unknown-environment",
    ));
    if !positive(field("coverage_policy_version")) {
        problems.push(malformed(
            "coverage certification coverage_policy_version must be a positive integer".to_owned(),
        ));
    }
    for name in ["environments_digest", "plan_identity"] {
        if !hex_digest(field(name)) {
            problems.push(malformed(format!("coverage certification {name} must be a hex digest")));
        }
    }
    match field("anchors_used").as_array() {
        Some(anchors) if !anchors.is_empty() => {
            for entry in anchors {
                problems.extend(coverage_anchor_problems("coverage certification anchors_used entry", entry));
            }
        }
        _ => problems.push(malformed("coverage certification anchors_used must be a non-empty list".to_owned())),
    }
    let certified = field("certified").as_bool();
    if certified.is_none() {
        problems.push(malformed("coverage certification certified must be a boolean".to_owned()));
    }
    let counts = field("cells");
    problems.extend(keys("coverage certification cells", counts, CELL_COUNTS));
    if let Some(counts) = counts.as_object() {
        for name in CELL_COUNTS {
            if counts.get(name).is_some_and(|value| value.as_u64().is_none()) {
                problems.push(malformed(format!(
                    "coverage certification cells {name} must be a non-negative integer"
                )));
            }
        }
    }
    let covered = field("covered_cells");
    let current = version.and_then(Json::as_u64) == Some(CERTIFICATION_SCHEMA_VERSION);
    let shape = contract_cell_problems("coverage certification covered_cells", covered, current);
    let shaped = shape.is_empty();
    problems.extend(shape);
    if shaped && let Some(counts) = counts.as_object() {
        let values: Option<Vec<u64>> = CELL_COUNTS.iter().map(|name| counts.get(name).and_then(Json::as_u64)).collect();
        if let Some(values) = values {
            let proven = values[0] + values[1] + values[3];
            let listed = covered.as_array().map_or(0, <[Json]>::len) as u64;
            if listed != proven {
                problems.push(malformed(format!(
                    "coverage certification covered_cells lists {listed} cells but cells executing + reused + inherited is {proven}"
                )));
            }
        }
    }
    let audits = field("audits");
    let audit_shape = keys("coverage certification audits", audits, &["required", "passed"]);
    let audits_complete = audit_shape.is_empty();
    problems.extend(audit_shape);
    if audits_complete {
        let audits = audits.as_object().expect("checked by keys");
        let required = audits.get("required").and_then(Json::as_u64);
        let passed = audits.get("passed").and_then(Json::as_u64);
        match (required, passed) {
            (Some(required), Some(passed)) => {
                if certified == Some(true) && passed != required {
                    problems.push(malformed(format!(
                        "coverage certification is certified but {passed} of {required} required audits passed"
                    )));
                }
            }
            _ => problems.push(malformed("coverage certification audits must be non-negative integers".to_owned())),
        }
    }
    problems
}

/// One covered cell's qualifying evidence: the observation ID (or receipt
/// identifier) evaluation accepted for it at the certified head.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CitedEvidence {
    pub package: String,
    pub gate: String,
    pub identifier: String,
}

/// `rb/anchors/<environment>.json`: one environment's certified coverage
/// boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct AnchorEnvelope {
    pub environment: String,
    /// The certified head; the certification's own `head`.
    pub head: String,
    /// The certification's exact bytes, as UTF-8 text.
    pub certification: String,
    /// SHA-256 of [`Self::certification`]'s bytes.
    pub certification_sha256: String,
    /// The digest naming the cited plan at `rb/plans/sha256/<digest>`.
    pub plan_sha256: String,
    /// Sorted by `(package, gate)`, one entry per cell.
    pub evidence: Vec<CitedEvidence>,
}

impl AnchorEnvelope {
    /// The certification the envelope holds. Valid for any envelope that
    /// loaded or was written, since its invariants parse it.
    ///
    /// # Errors
    ///
    /// The certification's problems, for an envelope built by hand.
    pub fn certification(&self) -> Result<Certification, Vec<String>> {
        Certification::parse(self.certification.as_bytes())
    }
}

fn cited(value: &Json, pointer: &str) -> Result<CitedEvidence, Vec<Problem>> {
    nested(value, pointer, "cited evidence", |fields| {
        let package = fields.required("package", string);
        let gate = fields.required("gate", one_of(GATES));
        let identifier = fields.required("identifier", string);
        Some(CitedEvidence { package: package?, gate: gate?, identifier: identifier? })
    })
}

impl Document for AnchorEnvelope {
    const KIND: &'static str = "anchor_envelope";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let environment = fields.required("environment", one_of(ENVIRONMENTS));
        let head = fields.required("head", git_object);
        let certification = fields.required("certification", string);
        let certification_sha256 = fields.required("certification_sha256", sha256);
        let plan_sha256 = fields.required("plan_sha256", sha256);
        let evidence = fields.required("evidence", |value, pointer| array(value, pointer, cited));
        Some(Self {
            environment: environment?,
            head: head?,
            certification: certification?,
            certification_sha256: certification_sha256?,
            plan_sha256: plan_sha256?,
            evidence: evidence?,
        })
    }

    fn body(&self) -> Object {
        let evidence = self
            .evidence
            .iter()
            .map(|entry| {
                let mut object = Object::new();
                object
                    .insert("package", Json::string(&entry.package))
                    .insert("gate", Json::string(&entry.gate))
                    .insert("identifier", Json::string(&entry.identifier));
                Json::Object(object)
            })
            .collect();
        let mut object = Object::new();
        object
            .insert("environment", Json::string(&self.environment))
            .insert("head", Json::string(&self.head))
            .insert("certification", Json::string(&self.certification))
            .insert("certification_sha256", Json::string(&self.certification_sha256))
            .insert("plan_sha256", Json::string(&self.plan_sha256))
            .insert("evidence", Json::Array(evidence));
        object
    }

    /// The certification parses, is certified with every audit passed,
    /// names this envelope's environment and head, and hashes to
    /// `certification_sha256`; every cited cell is a covered cell, once.
    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if biscuit_hash::sha256_hash_bytes(self.certification.as_bytes()) != self.certification_sha256 {
            problems.push(problem("integrity", "/certification_sha256", "is not the SHA-256 of the certification's bytes"));
        }
        let certification = match self.certification() {
            Ok(certification) => certification,
            Err(found) => {
                problems.push(problem(
                    "invalid-certification",
                    "/certification",
                    format_args!("is not a valid coverage certification: {}", found.join("; ")),
                ));
                return problems;
            }
        };
        if certification.environment != self.environment {
            problems.push(problem("invalid-field", "/certification", "certifies another environment than the envelope's"));
        }
        if certification.head != self.head {
            problems.push(problem("invalid-field", "/head", "is not the certification's head"));
        }
        if !certification.certified || certification.audits.0 != certification.audits.1 {
            problems.push(problem(
                "not-certified",
                "/certification",
                "is not certified with every required audit passed; it cannot anchor coverage",
            ));
        }
        if self.evidence.windows(2).any(|pair| (&pair[0].package, &pair[0].gate) >= (&pair[1].package, &pair[1].gate)) {
            problems.push(problem("invalid-field", "/evidence", "must be sorted by package and gate, one entry per cell"));
        }
        let covered: BTreeSet<(&str, &str)> =
            certification.covered_cells.iter().map(|cell| (cell.package.as_str(), cell.gate.as_str())).collect();
        if self.evidence.iter().any(|entry| !covered.contains(&(entry.package.as_str(), entry.gate.as_str()))) {
            problems.push(problem("invalid-field", "/evidence", "cites a cell the certification does not cover"));
        }
        problems
    }
}
