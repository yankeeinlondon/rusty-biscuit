//! Structural checks of the proof documents an observation cites, and their
//! binding to the observation's cell and run.
//!
//! Ports of `schema.validate_completion_record` (all of it), the structural
//! part of `completion.manifest_problems`, and the cell/run binding of
//! `hosted_observations._completion_record` and `local_evidence._proof_problem`.
//! Plan selection (`selection_problems`, `declared_problems`), skip
//! approvals, and coverage acceptance need the resolved plan and are
//! qualification's. A proof that passes here is intact and bound; it is not a
//! coverage claim.

use crate::canonical::python::{is_blank, repr, repr_string};
use crate::canonical::{Json, JsonString, Object, Problem, load_strict};

use super::original::{ENVIRONMENTS, GATES, is_version, keys, member, sha};

pub const COMPLETION_RECORD_SCHEMA_VERSION: u64 = 1;
pub const EXPECTED_MANIFEST_SCHEMA_VERSION: u64 = 2;
/// `hosted_observations.MEMBER_LIMIT`: the largest report or proof member.
pub const MEMBER_LIMIT: usize = 64 * 1024 * 1024;

const COMPLETION_RECORD_FIELDS: &[(&str, bool)] = &[
    ("schema_version", true),
    ("package", true),
    ("environment", true),
    ("gate", true),
    ("complete", true),
    ("head", true),
    ("run", true),
    ("attempt", true),
    ("nextest_version", false),
    ("reports", true),
    ("build", false),
    ("gate_inputs", false),
    ("companions", false),
    ("backends", false),
];
const EXPECTED_MANIFEST_FIELDS: &[(&str, bool)] = &[
    ("schema_version", true),
    ("environment", true),
    ("tier", true),
    ("target", true),
    ("nextest_version", true),
    ("from_archive", true),
    ("selection", true),
    ("packages", true),
    ("backends", false),
    ("companion_suites", false),
];
const EXPECTED_PACKAGE_FIELDS: &[&str] = &["tests", "ignored", "excluded"];
/// `schema.BUILD_GATES`: the test tiers, whose completion record names a
/// nextest version.
const TEST_TIERS: &[&str] = &["L1", "L2", "browser"];

/// What a proof is bound to: the observation's cell, its collection context,
/// and its producer's run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProofCell {
    pub package: String,
    pub gate: String,
    pub environment: String,
    pub head: String,
    /// `proof.target`, the only toolchain identity an observation records.
    pub target: String,
    pub producer_kind: String,
    /// A hosted producer's `run_id` and `attempt`, which its completion record
    /// must repeat; `None` on a hosted cell matches no record.
    pub run_id: Option<String>,
    pub attempt: Option<u64>,
}

impl ProofCell {
    /// The binding of a validated observation in a collection whose context
    /// is `environment` and `head`.
    pub fn of(observation: &Object, environment: &str, head: &str) -> Self {
        let text =
            |value: Option<&Json>| value.and_then(Json::as_str).unwrap_or_default().to_owned();
        let cell = observation.get("cell").and_then(Json::as_object);
        let producer = observation.get("producer").and_then(Json::as_object);
        let proof = observation.get("proof").and_then(Json::as_object);
        Self {
            package: text(cell.and_then(|cell| cell.get("package"))),
            gate: text(cell.and_then(|cell| cell.get("gate"))),
            environment: environment.to_owned(),
            head: head.to_owned(),
            target: text(proof.and_then(|proof| proof.get("target"))),
            producer_kind: text(producer.and_then(|producer| producer.get("kind"))),
            run_id: producer
                .and_then(|producer| producer.get("run_id"))
                .and_then(Json::as_str)
                .map(str::to_owned),
            attempt: producer
                .and_then(|producer| producer.get("attempt"))
                .and_then(Json::as_u64),
        }
    }
}

/// `schema.validate_completion_record`: structure only. The version is read
/// before the field set.
pub fn validate_completion_record(document: &Json) -> Vec<Problem> {
    if let Some(record) = document.as_object()
        && let Some(version) = record.get("schema_version")
        && !is_version(Some(version), COMPLETION_RECORD_SCHEMA_VERSION)
    {
        return vec![Problem::coded(
            "/schema_version",
            format!(
                "completion-manifest-schema: completion record is version {}, this tool reads {COMPLETION_RECORD_SCHEMA_VERSION}",
                repr(Some(version))
            ),
        )];
    }
    let mut problems = keys(
        "completion record",
        Some(document),
        COMPLETION_RECORD_FIELDS,
        "",
        "completion-plan-unreadable",
    );
    let Some(record) = document.as_object().filter(|_| problems.is_empty()) else {
        return problems;
    };
    for name in ["run", "package"] {
        if !record
            .get(name)
            .and_then(Json::as_json_string)
            .is_some_and(|text| !text.is_empty())
        {
            problems.push(Problem::coded(
                &format!("/{name}"),
                format!("completion-plan-unreadable: completion record {name} must be a string"),
            ));
        }
    }
    let attempt = record
        .get("attempt")
        .and_then(Json::as_number)
        .and_then(|number| number.integer_text());
    if !attempt.is_some_and(|text| !text.starts_with('-') && text != "0") {
        problems.push(Problem::coded(
            "/attempt",
            "completion-plan-unreadable: completion record attempt must be a positive integer"
                .to_owned(),
        ));
    }
    problems.extend(member(
        "completion record environment",
        record.get("environment"),
        ENVIRONMENTS,
        "completion-cell-unknown",
        "/environment",
    ));
    problems.extend(member(
        "completion record gate",
        record.get("gate"),
        GATES,
        "completion-cell-unknown",
        "/gate",
    ));
    for found in sha("completion record head", record.get("head"), "/head") {
        problems.push(Problem::coded(
            &found.pointer,
            found
                .message
                .replacen("malformed-receipt", "completion-plan-unreadable", 1),
        ));
    }
    if record.get("complete") != Some(&Json::Bool(true)) {
        problems.push(Problem::coded(
            "/complete",
            "completion-plan-unreadable: a completion record exists only when validation succeeded, so `complete` must be true".to_owned(),
        ));
    }
    let reports = record.get("reports").and_then(Json::as_array);
    if !reports.is_some_and(|reports| {
        reports
            .iter()
            .all(|report| matches!(report, Json::String(_)))
    }) {
        problems.push(Problem::coded(
            "/reports",
            "completion-report-missing: completion record reports must be a list of strings"
                .to_owned(),
        ));
    }
    problems
}

/// A structurally valid record bound to `cell`. A `hosted` record binds as
/// `_completion_record` binds it: package, environment, gate, head, and the
/// run and attempt it records. Any other producer binds package,
/// environment, and gate only, as `local_evidence.py` checks a rig or seed
/// record: those runs prove each cell on whichever same-tree commit they ran
/// it on, so the record's head need not be the observation's.
pub fn completion_binding_problems(record: &Object, cell: &ProofCell) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut bind = |name: &str, expected: Json| {
        let found = record.get(name);
        let same = match (&expected, found) {
            (Json::Number(left), Some(Json::Number(right))) => {
                left.integer_text().is_some() && left.integer_text() == right.integer_text()
            }
            (left, right) => Some(left) == right,
        };
        if !same {
            problems.push(Problem::coded(
                &format!("/{name}"),
                format!(
                    "completion-cell-unknown: the completion record's {name} is {}, this cell's is {}; a record from another cell or run proves nothing here",
                    repr(found),
                    repr(Some(&expected))
                ),
            ));
        }
    };
    bind("package", Json::string(&cell.package));
    bind("environment", Json::string(&cell.environment));
    bind("gate", Json::string(&cell.gate));
    if cell.producer_kind == "hosted" {
        bind("head", Json::string(&cell.head));
        // A hosted observation always records both; one this cell could not
        // read (an attempt past `u64`) binds as `null`, which no valid
        // record matches, rather than being skipped.
        bind("run", cell.run_id.as_deref().map_or(Json::Null, Json::string));
        bind("attempt", cell.attempt.map_or(Json::Null, Json::uint));
    }
    if TEST_TIERS.contains(&cell.gate.as_str())
        && !record
            .get("nextest_version")
            .and_then(Json::as_json_string)
            .is_some_and(|text| !text.is_empty())
    {
        problems.push(Problem::coded(
            "/nextest_version",
            "completion-plan-unreadable: the completion record names no nextest version".to_owned(),
        ));
    }
    problems
}

/// The structural part of `completion.manifest_problems`. `target` binds to
/// the observation's `proof.target`.
pub fn expected_manifest_problems(manifest: &Json, cell: &ProofCell) -> Vec<Problem> {
    let Some(document) = manifest.as_object() else {
        return vec![Problem::coded(
            "",
            "completion-manifest-schema: the expected manifest must be an object".to_owned(),
        )];
    };
    let version = document.get("schema_version");
    if !is_version(version, EXPECTED_MANIFEST_SCHEMA_VERSION) {
        return vec![Problem::coded(
            "/schema_version",
            format!(
                "completion-manifest-schema: the expected manifest is schema_version {}; this tool reads {EXPECTED_MANIFEST_SCHEMA_VERSION}, which records the ignored and excluded identities an earlier version dropped",
                repr(version)
            ),
        )];
    }
    let mut problems: Vec<Problem> = EXPECTED_MANIFEST_FIELDS
        .iter()
        .filter(|(name, required)| *required && !document.contains(name))
        .map(|(name, _)| {
            Problem::coded(
                &format!("/{name}"),
                format!(
                    "completion-manifest-provenance: the expected manifest is missing '{name}'"
                ),
            )
        })
        .collect();
    for (name, _) in document.sorted() {
        if !EXPECTED_MANIFEST_FIELDS
            .iter()
            .any(|(known, _)| name == known)
        {
            let name = name.to_string_lossy();
            problems.push(Problem::coded(
                &crate::canonical::child_pointer("", &name),
                format!("completion-manifest-provenance: the expected manifest has unknown field '{name}'"),
            ));
        }
    }
    if !problems.is_empty() {
        return problems;
    }
    let quoted = |text: &str| repr_string(&JsonString::from(text));
    if document.get("target") != Some(&Json::string(&cell.target)) {
        problems.push(Problem::coded(
            "/target",
            format!(
                "completion-manifest-target: the expected manifest was listed on target {}, this cell executes {}; a cfg-compiled test set differs between targets, so the two are not comparable",
                repr(document.get("target")),
                quoted(&cell.target)
            ),
        ));
    }
    if document.get("environment") != Some(&Json::string(&cell.environment)) {
        problems.push(Problem::coded(
            "/environment",
            format!(
                "completion-manifest-provenance: the expected manifest names environment {}, the cell {}",
                repr(document.get("environment")),
                quoted(&cell.environment)
            ),
        ));
    }
    if document.get("tier") != Some(&Json::string(&cell.gate)) {
        problems.push(Problem::coded(
            "/tier",
            format!(
                "completion-manifest-provenance: the expected manifest names tier {}, the cell's gate is {}; an L1 report is never compared against another tier in a shared archive",
                repr(document.get("tier")),
                quoted(&cell.gate)
            ),
        ));
    }
    if document
        .get("nextest_version")
        .and_then(Json::as_json_string)
        .is_none_or(is_blank)
    {
        problems.push(Problem::coded(
            "/nextest_version",
            "completion-manifest-provenance: the expected manifest records no nextest_version, so a cross-host listing mismatch could not be seen".to_owned(),
        ));
    }
    let listing = document
        .get("packages")
        .and_then(Json::as_object)
        .and_then(|packages| packages.get(&cell.package));
    match listing {
        None => problems.push(Problem::coded(
            "/packages",
            format!(
                "completion-manifest-provenance: the expected manifest lists no identities for {}",
                cell.package
            ),
        )),
        Some(listing) => {
            for name in EXPECTED_PACKAGE_FIELDS {
                if !listing
                    .as_object()
                    .is_some_and(|listing| listing.contains(name))
                {
                    problems.push(Problem::coded(
                        &crate::canonical::child_pointer(&crate::canonical::child_pointer("/packages", &cell.package), name),
                        format!("completion-manifest-provenance: the expected manifest's {} listing is missing '{name}'", cell.package),
                    ));
                }
            }
        }
    }
    problems
}

/// Which proof document a set of bytes claims to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofKind {
    ExpectedListing,
    CompletionRecord,
}

/// Every structural reason `bytes` is not a usable `kind` proof for `cell`,
/// loaded with the strict loader under [`MEMBER_LIMIT`].
pub fn proof_problems(kind: ProofKind, bytes: &[u8], cell: &ProofCell) -> Vec<Problem> {
    let document = match load_strict(bytes, MEMBER_LIMIT) {
        Ok(document) => document,
        Err(found) => {
            let message = match kind {
                ProofKind::CompletionRecord => {
                    format!(
                        "completion-plan-unreadable: the completion record is not a strict JSON document ({})",
                        found.code
                    )
                }
                ProofKind::ExpectedListing => {
                    format!(
                        "completion-manifest-schema: the expected manifest is not a strict JSON document ({})",
                        found.code
                    )
                }
            };
            return vec![Problem::coded(&found.pointer, message)];
        }
    };
    match kind {
        ProofKind::ExpectedListing => expected_manifest_problems(&document, cell),
        ProofKind::CompletionRecord => {
            let problems = validate_completion_record(&document);
            match document.as_object() {
                Some(record) if problems.is_empty() => completion_binding_problems(record, cell),
                _ => problems,
            }
        }
    }
}
