//! The run-record documents: what protected ingestion stores for each
//! admitted attempt of a scoped `main` request, what it reports about that
//! attempt, and the two producer documents those records are built from.
//!
//! - [`PostMergeRecord`] (`ci_post_merge_record`, read at 1 and 2): the
//!   record `ci.yml`'s `post-merge-record` job writes. Version 2 adds, to
//!   each build row, the exact producer job, a classified outcome, the
//!   completed stages, the verified archive identity, and a structured
//!   diagnostic ([`BuildClassification`]). A version-1 row proves only what
//!   its fields say: an interrupted build at most, never a built archive.
//! - [`BuildClassification`] (`ci_build_classification` 1): the producer's
//!   own account of one planned build, beside `build-status.json` in the
//!   bound build-status artifact. The status document keeps version 1.
//! - [`RunRecordManifest`], [`RunRecordStart`], [`RunRecordReference`]
//!   (`ci_run_record_manifest`, `ci_run_record_start`, `ci_run_record_ref`,
//!   all 1): the stored set under `rb/runs/` and its admitted-commit index
//!   (see [`crate::keys::Keys::run_member`]).
//! - [`RunRecordReceipt`] (`ci_run_record_receipt` 1): what one ingestion
//!   stored, and why anything is missing. [`IngestionSource`]
//!   (`ci_ingestion_source` 1): which CI attempt an ingestion run read,
//!   published by the ingestion workflow whether or not it wrote anything.
//!
//! Every document follows the strict [`Document`] rules: `kind`, then
//! `schema_version`, unknown fields refused, `null` distinct from absent.
//! Version history is in `docs/cicd/schema-versions.md`.

use std::collections::BTreeSet;

use crate::canonical::{Json, Number, Object, Problem, canonical};
use crate::contracts::{
    ANCHOR_MODES, ANCHOR_REASONS, ANCHOR_SOURCE_KINDS, CONTROL_DOCUMENT_LIMIT, Document, Fields, array, count,
    git_object, nested, one_of, positive, sha256, string,
};
use crate::provenance::activity_seconds;

use super::ScopedMode;

/// `post_merge_report.py::RECORD_ARTIFACT`: the logical artifact holding
/// [`RECORD_MEMBER`].
pub const RECORD_ARTIFACT: &str = "ci-post-merge-record";
/// `post_merge_report.py::RECORD_MEMBER`.
pub const RECORD_MEMBER: &str = "post-merge-record.json";
/// The stored manifest of one attempt's run records.
pub const MANIFEST_MEMBER: &str = "manifest.json";
/// The admitted-commit index entry written before any record.
pub const START_MEMBER: &str = "started.json";
/// The admitted-commit index entry written last, over a finished set.
pub const REFERENCE_MEMBER: &str = "ref.json";
/// The member of the ingestion workflow's `ci-ingestion-source-<attempt>`.
pub const SOURCE_MEMBER: &str = "source.json";
/// The logical artifact the ingestion workflow's receipt job uploads.
pub const SOURCE_ARTIFACT: &str = "ci-ingestion-source";
/// The member beside `build-status.json` in a build-status artifact.
pub const CLASSIFICATION_MEMBER: &str = "build-classification.json";
/// The ingestion workflow, as GitHub spells its path.
pub const INGESTION_WORKFLOW_PATH: &str = ".github/workflows/evidence-ingest.yml";

/// `post_merge_report.py::DISPOSITIONS`.
pub const DISPOSITIONS: &[&str] = &["proven", "failed", "conflict", "unproved", "unavailable", "accepted-gap"];
/// `post_merge_report.py::PROVENANCES`.
pub const PROVENANCES: &[&str] = &["inherited", "reused", "executed"];
/// `post_merge_report.py::FAILURE_CLASSES`: why a cell did not prove itself.
pub const CELL_FAILURE_CLASSES: &[&str] =
    &["test-failure", "build-failure", "shared-producer-failure", "not-executed", "incomplete-publication"];
/// `post_merge_report.py::PLAN_UNAVAILABLE_REASONS`.
pub const PLAN_UNAVAILABLE_REASONS: &[&str] = &[
    "scope-not-listed",
    "scope-skipped",
    "scope-cancelled",
    "scope-failed",
    "scope-incomplete",
    "plan-artifact-unavailable",
];
/// `post_merge_report.py::BUILD_RESULTS` (`build_status.RESULTS`).
pub const BUILD_RESULTS: &[&str] = &["success", "failure", "cancelled"];
/// The environments whose first job start the record's latency times.
const LATENCY_ENVIRONMENTS: &[&str] = &["windows-latest", "wsl2-ubuntu"];

/// The stages of one planned build, in the order a producer passes them.
/// `compile` covers examples, the Nextest archive's primary targets, and
/// sidecars; `archive` the inventory, includes, and checksum; `manifest`
/// the written manifest; `upload` the workflow's artifact upload.
pub const BUILD_STAGES: &[&str] = &["preflight", "setup", "compile", "archive", "manifest", "upload"];
/// A build row's classified outcome in a version-2 record.
pub const BUILD_OUTCOMES: &[&str] = &["built", "compatible-reuse", "compile-failed", "infrastructure", "unavailable"];
/// What a producer may claim for its own build: reuse and unavailability are
/// the record writer's conclusions, never the producer's.
pub const PRODUCER_OUTCOMES: &[&str] = &["built", "compile-failed", "infrastructure"];
/// A build diagnostic's class. Only `compiler-error` and `linker-error`
/// (a structured compiler or linker message) make a compile failure; a build
/// stage that ended without one is `build-interrupted`.
pub const DIAGNOSTIC_CLASSES: &[&str] = &[
    "compiler-error",
    "linker-error",
    "build-interrupted",
    "preflight-refused",
    "setup-failed",
    "archive-failed",
    "manifest-failed",
    "upload-failed",
    "cancelled",
];
/// The classes that establish a compile failure.
pub const COMPILE_FAILURE_CLASSES: &[&str] = &["compiler-error", "linker-error"];
/// A diagnostic excerpt's bounds, after sanitization.
pub const DIAGNOSTIC_MAX_BYTES: usize = 4096;
pub const DIAGNOSTIC_MAX_LINES: usize = 20;

/// The receipt's verdict on one attempt's stored set.
pub const RECEIPT_STATES: &[&str] = &["complete", "incomplete", "not-admitted", "refused"];
/// One member's state in a receipt. `absent` is the plan of an attempt that
/// failed before planning, with the record's located reason.
pub const MEMBER_STATES: &[&str] = &["stored", "missing", "invalid", "unavailable", "absent"];
/// The members a receipt accounts for, in write order.
pub const RECEIPT_MEMBERS: &[&str] = &["started", "admission", "record", "plan", "manifest", "reference"];
/// GitHub's job conclusions, as a receipt reports a job it depends on.
pub const JOB_OUTCOMES: &[&str] = &["success", "failure", "cancelled", "skipped", "unknown"];
/// How an ingestion's source mode was proved.
pub const MODE_PROOFS: &[&str] = &["admission", "job-marker"];
pub const SOURCE_MODES: &[&str] = &["push", "recheck", "unknown"];
pub const ADMISSION_STATES: &[&str] = &["admitted", "absent", "invalid", "unavailable"];
const INGESTION_EVENTS: &[&str] = &["workflow_run", "workflow_dispatch"];
const SCOPED_EVENTS: &[&str] = &["push", "workflow_dispatch"];
const SCOPED_MODES: &[&str] = &["push", "recheck"];

fn invalid(pointer: &str, detail: impl std::fmt::Display) -> Vec<Problem> {
    vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} {detail}"))]
}

fn nullable_json(value: Option<&str>) -> Json {
    value.map_or(Json::Null, Json::string)
}

fn nullable_uint(value: Option<u64>) -> Json {
    value.map_or(Json::Null, Json::uint)
}

fn boolean(value: &Json, pointer: &str) -> Result<bool, Vec<Problem>> {
    value.as_bool().ok_or_else(|| invalid(pointer, format_args!("must be a boolean, not {}", canonical(value))))
}

/// `owner/name`.
fn repository(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    let text = value.as_str().unwrap_or_default();
    let ok = text.split_once('/').is_some_and(|(owner, name)| !owner.is_empty() && !name.is_empty() && !name.contains('/'))
        && !text.chars().any(char::is_whitespace);
    if ok { Ok(text.to_owned()) } else { Err(invalid(pointer, format_args!("must be owner/name, not {}", canonical(value)))) }
}

fn instant(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if activity_seconds(text).is_some() => Ok(text.to_owned()),
        _ => Err(invalid(pointer, format_args!("must be a UTC RFC 3339 time ending in Z, not {}", canonical(value)))),
    }
}

/// Any JSON integer, negative included (never a float or a boolean).
fn integer(value: &Json, pointer: &str) -> Result<i64, Vec<Problem>> {
    value
        .as_number()
        .and_then(Number::integer_text)
        .and_then(|text| text.parse::<i64>().ok())
        .ok_or_else(|| invalid(pointer, format_args!("must be an integer, not {}", canonical(value))))
}

fn lower_hex(value: &Json, pointer: &str, length: usize) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if text.len() == length && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')) => {
            Ok(text.to_owned())
        }
        _ => Err(invalid(pointer, format_args!("must be {length} lowercase hex digits, not {}", canonical(value)))),
    }
}

/// A list of [`BUILD_STAGES`] in their canonical order, each once.
fn stages(value: &Json, pointer: &str) -> Result<Vec<String>, Vec<Problem>> {
    let items = array(value, pointer, one_of(BUILD_STAGES))?;
    let positions: Vec<usize> =
        items.iter().map(|stage| BUILD_STAGES.iter().position(|known| known == stage).unwrap_or(usize::MAX)).collect();
    if positions.windows(2).any(|pair| pair[0] >= pair[1]) {
        return Err(invalid(pointer, "must list each stage once, in the order a producer passes them"));
    }
    Ok(items)
}

// --- shared pieces -------------------------------------------------------------

/// `{package, environment, gate}` as a record spells a cell.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RecordCell {
    pub package: String,
    pub environment: String,
    pub gate: String,
}

impl RecordCell {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "cell key", |fields| {
            let package = fields.required("package", string);
            let environment = fields.required("environment", string);
            let gate = fields.required("gate", string);
            Some(Self { package: package?, environment: environment?, gate: gate? })
        })
    }

    fn body(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("package", Json::string(&self.package))
            .insert("environment", Json::string(&self.environment))
            .insert("gate", Json::string(&self.gate));
        Json::Object(object)
    }
}

/// A verified archive: the manifest's realized digest and the archive file's
/// BLAKE3, as `scripts/ci-build-archive.rs` writes them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArchiveIdentity {
    /// `Manifest::digest`: 16 lowercase hex digits.
    pub realized_digest: String,
    /// `Manifest::archive.blake3`: 64 lowercase hex digits.
    pub archive_blake3: String,
}

impl ArchiveIdentity {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "archive identity", |fields| {
            let realized_digest = fields.required("realized_digest", |value, at| lower_hex(value, at, 16));
            let archive_blake3 = fields.required("archive_blake3", |value, at| lower_hex(value, at, 64));
            Some(Self { realized_digest: realized_digest?, archive_blake3: archive_blake3? })
        })
    }

    fn body(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("realized_digest", Json::string(&self.realized_digest))
            .insert("archive_blake3", Json::string(&self.archive_blake3));
        Json::Object(object)
    }
}

/// A bounded build diagnostic. `text` is already sanitized: at most
/// [`DIAGNOSTIC_MAX_LINES`] lines and [`DIAGNOSTIC_MAX_BYTES`] bytes, with
/// no control character but a newline or tab, so no terminal sequence
/// survives into a record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildDiagnostic {
    pub failure_class: String,
    /// A rustc error code such as `E0308`, when the compiler gave one.
    pub compiler_code: Option<String>,
    /// `None` when no bounded text could be kept; the class still stands.
    pub text: Option<String>,
}

/// Whether `text` is within the diagnostic bounds and free of control
/// characters other than newline and tab.
pub fn is_bounded_text(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= DIAGNOSTIC_MAX_BYTES
        && text.split('\n').count() <= DIAGNOSTIC_MAX_LINES
        && !text.chars().any(|character| character.is_control() && character != '\n' && character != '\t')
}

fn compiler_code(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text)
            if (5..=16).contains(&text.len())
                && text.starts_with(|first: char| first.is_ascii_uppercase())
                && text.bytes().all(|byte| byte.is_ascii_alphanumeric()) =>
        {
            Ok(text.to_owned())
        }
        _ => Err(invalid(pointer, format_args!("must be a compiler error code such as E0308, not {}", canonical(value)))),
    }
}

fn bounded_text(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if is_bounded_text(text) => Ok(text.to_owned()),
        _ => Err(invalid(
            pointer,
            format_args!(
                "must be non-empty sanitized text of at most {DIAGNOSTIC_MAX_LINES} lines and {DIAGNOSTIC_MAX_BYTES} bytes"
            ),
        )),
    }
}

impl BuildDiagnostic {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "build diagnostic", |fields| {
            let failure_class = fields.required("failure_class", one_of(DIAGNOSTIC_CLASSES));
            let compiler_code = fields.nullable("compiler_code", compiler_code);
            let text = fields.nullable("text", bounded_text);
            Some(Self { failure_class: failure_class?, compiler_code: compiler_code?, text: text? })
        })
    }

    fn body(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("failure_class", Json::string(&self.failure_class))
            .insert("compiler_code", nullable_json(self.compiler_code.as_deref()))
            .insert("text", nullable_json(self.text.as_deref()));
        Json::Object(object)
    }

    /// Whether this diagnostic establishes a compile failure.
    pub fn is_compile_failure(&self) -> bool {
        COMPILE_FAILURE_CLASSES.contains(&self.failure_class.as_str())
    }
}

/// The invariants shared by a producer's classification and a version-2
/// build row: an archive exactly for a finished build, a compile diagnostic
/// exactly for a compile failure.
fn outcome_problems(
    outcome: &str, stage: Option<&str>, completed: &[String], archive: Option<&ArchiveIdentity>,
    diagnostic: Option<&BuildDiagnostic>, at: &str,
) -> Vec<Problem> {
    let mut problems = Vec::new();
    let finished = matches!(outcome, "built" | "compatible-reuse");
    let compiled = completed.iter().any(|stage| stage == "compile");
    if finished != archive.is_some() {
        problems.extend(invalid(&format!("{at}/archive"), format_args!("is given exactly when the outcome is built or compatible-reuse, not {outcome}")));
    }
    if finished && !compiled {
        problems.extend(invalid(&format!("{at}/completed_stages"), "must include compile for a finished build"));
    }
    if finished && diagnostic.is_some() {
        problems.extend(invalid(&format!("{at}/diagnostic"), "is null for a finished build"));
    }
    match (outcome, diagnostic) {
        ("compile-failed", Some(found)) if !found.is_compile_failure() => {
            problems.extend(invalid(&format!("{at}/diagnostic/failure_class"), "must be a compiler or linker error for a compile failure"));
        }
        ("compile-failed", None) => problems.extend(invalid(&format!("{at}/diagnostic"), "is required for a compile failure")),
        ("compile-failed", Some(_)) if compiled || stage.is_some_and(|stage| stage != "compile") => {
            problems.extend(invalid(&format!("{at}/stage"), "a compile failure stops at compile and never completes it"));
        }
        ("infrastructure", Some(found)) if found.is_compile_failure() => {
            problems.extend(invalid(&format!("{at}/diagnostic/failure_class"), "a structured compiler error is a compile failure, not infrastructure"));
        }
        ("infrastructure", None) => problems.extend(invalid(&format!("{at}/diagnostic"), "is required for an infrastructure failure")),
        _ => {}
    }
    if let Some(stage) = stage
        && completed.iter().any(|done| done == stage)
    {
        problems.extend(invalid(&format!("{at}/stage"), "names a stage the build also completed"));
    }
    problems
}

// --- build-classification.json -------------------------------------------------

/// `build-classification.json` (`ci_build_classification` version 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildClassification {
    pub package: String,
    pub key: String,
    pub producer: String,
    pub artifact: String,
    /// One of [`PRODUCER_OUTCOMES`].
    pub outcome: String,
    /// The stage that failed; `None` for a built archive.
    pub stage: Option<String>,
    pub completed_stages: Vec<String>,
    pub archive: Option<ArchiveIdentity>,
    pub diagnostic: Option<BuildDiagnostic>,
}

impl Document for BuildClassification {
    const KIND: &'static str = "ci_build_classification";
    const MAX_BYTES: usize = 64 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let package = fields.required("package", string);
        let key = fields.required("key", string);
        let producer = fields.required("producer", string);
        let artifact = fields.required("artifact", string);
        let outcome = fields.required("outcome", one_of(PRODUCER_OUTCOMES));
        let stage = fields.nullable("stage", one_of(BUILD_STAGES));
        let completed_stages = fields.required("completed_stages", stages);
        let archive = fields.nullable("archive", ArchiveIdentity::read);
        let diagnostic = fields.nullable("diagnostic", BuildDiagnostic::read);
        Some(Self {
            package: package?,
            key: key?,
            producer: producer?,
            artifact: artifact?,
            outcome: outcome?,
            stage: stage?,
            completed_stages: completed_stages?,
            archive: archive?,
            diagnostic: diagnostic?,
        })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        body.insert("package", Json::string(&self.package))
            .insert("key", Json::string(&self.key))
            .insert("producer", Json::string(&self.producer))
            .insert("artifact", Json::string(&self.artifact))
            .insert("outcome", Json::string(&self.outcome))
            .insert("stage", nullable_json(self.stage.as_deref()))
            .insert("completed_stages", Json::Array(self.completed_stages.iter().map(|stage| Json::string(stage)).collect()))
            .insert("archive", self.archive.as_ref().map_or(Json::Null, ArchiveIdentity::body))
            .insert("diagnostic", self.diagnostic.as_ref().map_or(Json::Null, BuildDiagnostic::body));
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = outcome_problems(
            &self.outcome,
            self.stage.as_deref(),
            &self.completed_stages,
            self.archive.as_ref(),
            self.diagnostic.as_ref(),
            "",
        );
        if (self.outcome == "built") == self.stage.is_some() {
            problems.extend(invalid("/stage", "is null exactly when the archive was built"));
        }
        problems
    }
}

impl BuildClassification {
    /// # Errors
    ///
    /// A located message naming `source`.
    pub fn parse(bytes: &[u8], source: &str) -> Result<Self, String> {
        Self::load(bytes).map_err(|error| format!("{source}: {error}"))
    }
}

// --- post-merge-record.json ----------------------------------------------------

/// The record's `admission` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordAdmission {
    pub repository: String,
    pub run_id: u64,
    /// The attempt whose admission this attempt kept.
    pub source_attempt: u64,
    pub mode: ScopedMode,
    pub triggering_head: String,
    pub admitted_head: String,
    pub admitted_at: String,
}

/// The record's `github` block: GitHub's facts of the attempt that wrote it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordGithub {
    pub run_id: u64,
    pub attempt: u64,
    pub status: String,
    pub conclusion: Option<String>,
    pub created_at: String,
    pub run_started_at: String,
    pub html_url: String,
}

/// One coverage anchor's environment row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordEnvironment {
    pub environment: String,
    pub mode: String,
    pub anchor: Option<String>,
    pub reason: String,
    pub source_kind: String,
    pub source_run_id: Option<u64>,
    pub source_head: Option<String>,
    /// The worst cell disposition ([`DISPOSITIONS`]).
    pub coverage: String,
    /// A count per disposition, in [`DISPOSITIONS`] order.
    pub counts: Vec<u64>,
}

/// One planned or inherited cell as the attempt observed it.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordCellRow {
    pub cell: RecordCell,
    pub narrowed: bool,
    pub disposition: String,
    pub provenance: Option<String>,
    pub failure_class: Option<String>,
    /// Real test identities from the slice, never empty when present.
    pub failed_tests: Option<Vec<String>>,
    pub source_attempt: Option<u64>,
    /// The evidence references, as validated (`failure`, `conflict`,
    /// `reuse`, or `anchor` objects).
    pub evidence: Vec<Json>,
    pub job_url: Option<String>,
    pub detail: Option<String>,
}

/// The version-2 extension of a build row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildRowClassification {
    /// The exact producer job, when one is attributed.
    pub job_id: Option<u64>,
    /// One of [`BUILD_OUTCOMES`].
    pub outcome: String,
    pub completed_stages: Vec<String>,
    pub archive: Option<ArchiveIdentity>,
    pub diagnostic: Option<BuildDiagnostic>,
}

/// One planned build as the attempt observed it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordBuildRow {
    pub package: String,
    pub key: String,
    pub artifact: String,
    /// The actual producer environment (`ubuntu-latest` for WSL2's archive).
    pub producer: String,
    pub target: String,
    pub profile: String,
    /// The owner's reported status stage, `None` when unknown. In version 1
    /// a `compile` stage may label any producer error, so it proves an
    /// interrupted build only.
    pub stage: Option<String>,
    pub result: Option<String>,
    pub job_conclusion: Option<String>,
    pub job_url: Option<String>,
    pub source_attempt: Option<u64>,
    pub detail: Option<String>,
    pub affected_cells: Vec<RecordCell>,
    /// `None` in a version-1 record.
    pub classification: Option<BuildRowClassification>,
}

impl RecordBuildRow {
    /// Whether this row proves the build's output exists: a version-2
    /// `built` or `compatible-reuse` row with its archive identity and a
    /// completed compile stage. A version-1 row never does.
    pub fn proves_build(&self) -> bool {
        self.classification.as_ref().is_some_and(|row| {
            matches!(row.outcome.as_str(), "built" | "compatible-reuse")
                && row.archive.is_some()
                && row.completed_stages.iter().any(|stage| stage == "compile")
        })
    }

    /// The structured compile failure this row establishes, if any. A
    /// version-1 row never establishes one.
    pub fn compile_failure(&self) -> Option<&BuildDiagnostic> {
        let row = self.classification.as_ref()?;
        (row.outcome == "compile-failed").then_some(row.diagnostic.as_ref()).flatten().filter(|found| found.is_compile_failure())
    }

    /// Whether the build stopped without a verified outcome: any failed or
    /// cancelled version-1 row, or a version-2 `infrastructure` or
    /// `unavailable` row.
    pub fn interrupted(&self) -> bool {
        match &self.classification {
            Some(row) => matches!(row.outcome.as_str(), "infrastructure" | "unavailable"),
            None => self.result.as_deref() != Some("success") || self.job_conclusion.as_deref() != Some("success"),
        }
    }
}

/// `latency`: observed request-to-start timing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordLatency {
    pub request_observed_at: String,
    pub admitted_at: String,
    pub first_os_start_at: Option<String>,
    pub first_os_start_environment: Option<String>,
    pub first_os_start_job_url: Option<String>,
    pub push_to_first_start_seconds: Option<i64>,
}

/// `post-merge-record.json` (`ci_post_merge_record`, read at 1 and 2).
#[derive(Debug, Clone, PartialEq)]
pub struct PostMergeRecord {
    /// The wire version: 1 or 2.
    pub generation: u32,
    pub admission: RecordAdmission,
    pub github: RecordGithub,
    pub plan_sha256: Option<String>,
    pub scope_attempt: Option<u64>,
    pub plan_unavailable_reason: Option<String>,
    pub environments: Vec<RecordEnvironment>,
    pub cells: Vec<RecordCellRow>,
    pub builds: Vec<RecordBuildRow>,
    pub latency: RecordLatency,
}

fn read_record_admission(value: &Json, pointer: &str) -> Result<RecordAdmission, Vec<Problem>> {
    nested(value, pointer, "record admission", |fields| {
        let repository = fields.required("repository", repository);
        let run_id = fields.required("run_id", positive);
        let source_attempt = fields.required("source_attempt", positive);
        let event = fields.required("event", one_of(SCOPED_EVENTS));
        let mode = fields.required("mode", one_of(SCOPED_MODES));
        let triggering_head = fields.required("triggering_head", git_object);
        let admitted_head = fields.required("admitted_head", git_object);
        let admitted_at = fields.required("admitted_at", instant);
        let mode = match mode.as_deref() {
            Some("push") => Some(ScopedMode::Push),
            Some(_) => Some(ScopedMode::Recheck),
            None => None,
        };
        if let (Some(event), Some(mode)) = (&event, mode)
            && mode.event() != event
        {
            fields.problem("mode", "invalid-field", format_args!("is '{}', which a {event} request is never admitted as", mode.as_str()));
            return None;
        }
        Some(RecordAdmission {
            repository: repository?,
            run_id: run_id?,
            source_attempt: source_attempt?,
            mode: mode?,
            triggering_head: triggering_head?,
            admitted_head: admitted_head?,
            admitted_at: admitted_at?,
        })
    })
}

fn read_record_github(value: &Json, pointer: &str) -> Result<RecordGithub, Vec<Problem>> {
    nested(value, pointer, "record github", |fields| {
        let run_id = fields.required("run_id", positive);
        let attempt = fields.required("attempt", positive);
        let status = fields.required("status", string);
        let conclusion = fields.nullable("conclusion", string);
        let created_at = fields.required("created_at", instant);
        let run_started_at = fields.required("run_started_at", instant);
        let html_url = fields.required("html_url", string);
        Some(RecordGithub {
            run_id: run_id?,
            attempt: attempt?,
            status: status?,
            conclusion: conclusion?,
            created_at: created_at?,
            run_started_at: run_started_at?,
            html_url: html_url?,
        })
    })
}

fn anchor_reasons() -> &'static [&'static str] {
    const REASONS: [&str; ANCHOR_REASONS.len()] = {
        let mut reasons = [""; ANCHOR_REASONS.len()];
        let mut index = 0;
        while index < ANCHOR_REASONS.len() {
            reasons[index] = ANCHOR_REASONS[index].0;
            index += 1;
        }
        reasons
    };
    &REASONS
}

fn read_counts(value: &Json, pointer: &str) -> Result<Vec<u64>, Vec<Problem>> {
    nested(value, pointer, "disposition counts", |fields| {
        let counts: Vec<Option<u64>> = DISPOSITIONS.iter().map(|name| fields.required(name, count)).collect();
        counts.into_iter().collect()
    })
}

fn read_environment(value: &Json, pointer: &str) -> Result<RecordEnvironment, Vec<Problem>> {
    nested(value, pointer, "environment row", |fields| {
        let environment = fields.required("environment", string);
        let mode = fields.required("mode", one_of(ANCHOR_MODES));
        let anchor = fields.nullable("anchor", git_object);
        let reason = fields.required("reason", one_of(anchor_reasons()));
        let source = fields.required("source", |value, at| {
            nested(value, at, "anchor source", |source| {
                let kind = source.required("kind", one_of(ANCHOR_SOURCE_KINDS));
                let run_id = source.nullable("run_id", positive);
                let head = source.nullable("head", git_object);
                Some((kind?, run_id?, head?))
            })
        });
        let coverage = fields.required("coverage", one_of(DISPOSITIONS));
        let counts = fields.required("counts", read_counts);
        let (source_kind, source_run_id, source_head) = source?;
        Some(RecordEnvironment {
            environment: environment?,
            mode: mode?,
            anchor: anchor?,
            reason: reason?,
            source_kind,
            source_run_id,
            source_head,
            coverage: coverage?,
            counts: counts?,
        })
    })
}

/// One evidence reference: its `kind` selects the closed member set.
fn read_evidence(value: &Json, pointer: &str) -> Result<Json, Vec<Problem>> {
    let kind = value.as_object().and_then(|object| object.get("kind")).and_then(Json::as_str);
    let checked = nested(value, pointer, "evidence reference", |fields| match kind {
        Some("failure" | "conflict") => {
            let found = [
                fields.required("kind", string),
                fields.required("identifier", string),
                fields.required("source", string),
                fields.required("reason", string),
            ];
            found.into_iter().all(|field| field.is_some()).then_some(())
        }
        Some("reuse") => {
            let kind = fields.required("kind", string);
            let origin = fields.required("origin", string);
            // The plan's locator, copied as written; `null` when it had none.
            let locator = fields.nullable("locator", |value, _| Ok(value.clone()));
            (kind.is_some() && origin.is_some() && locator.is_some()).then_some(())
        }
        Some("anchor") => {
            let kind = fields.required("kind", string);
            let anchor = fields.nullable("anchor", git_object);
            let source_kind = fields.required("source_kind", string);
            let source_run_id = fields.nullable("source_run_id", positive);
            (kind.is_some() && anchor.is_some() && source_kind.is_some() && source_run_id.is_some()).then_some(())
        }
        _ => {
            fields.problem("kind", "invalid-field", "must be failure, conflict, reuse, or anchor");
            None
        }
    });
    checked.map(|()| value.clone())
}

fn read_cell_row(value: &Json, pointer: &str) -> Result<RecordCellRow, Vec<Problem>> {
    nested(value, pointer, "cell row", |fields| {
        let package = fields.required("package", string);
        let environment = fields.required("environment", string);
        let gate = fields.required("gate", string);
        let narrowed = fields.required("narrowed", boolean);
        let disposition = fields.required("disposition", one_of(DISPOSITIONS));
        let provenance = fields.nullable("provenance", one_of(PROVENANCES));
        let failure_class = fields.nullable("failure_class", one_of(CELL_FAILURE_CLASSES));
        let failed_tests = fields.nullable("failed_tests", |value, at| {
            let tests = array(value, at, string)?;
            if tests.is_empty() { Err(invalid(at, "is null rather than an empty list")) } else { Ok(tests) }
        });
        let source_attempt = fields.nullable("source_attempt", positive);
        let evidence = fields.required("evidence", |value, at| array(value, at, read_evidence));
        let job_url = fields.nullable("job_url", string);
        let detail = fields.nullable("detail", string);
        Some(RecordCellRow {
            cell: RecordCell { package: package?, environment: environment?, gate: gate? },
            narrowed: narrowed?,
            disposition: disposition?,
            provenance: provenance?,
            failure_class: failure_class?,
            failed_tests: failed_tests?,
            source_attempt: source_attempt?,
            evidence: evidence?,
            job_url: job_url?,
            detail: detail?,
        })
    })
}

fn read_build_row(value: &Json, pointer: &str, generation: u32) -> Result<RecordBuildRow, Vec<Problem>> {
    nested(value, pointer, "build row", |fields| {
        let package = fields.required("package", string);
        let key = fields.required("key", string);
        let artifact = fields.required("artifact", string);
        let producer = fields.required("producer", string);
        let target = fields.required("target", string);
        let profile = fields.required("profile", string);
        let stage = fields.nullable("stage", string);
        let result = fields.nullable("result", one_of(BUILD_RESULTS));
        let job_conclusion = fields.nullable("job_conclusion", string);
        let job_url = fields.nullable("job_url", string);
        let source_attempt = fields.nullable("source_attempt", positive);
        let detail = fields.nullable("detail", string);
        let affected_cells = fields.required("affected_cells", |value, at| array(value, at, RecordCell::read));
        let classification = if generation >= 2 {
            let job_id = fields.nullable("job_id", positive);
            let outcome = fields.required("outcome", one_of(BUILD_OUTCOMES));
            let completed_stages = fields.required("completed_stages", stages);
            let archive = fields.nullable("archive", ArchiveIdentity::read);
            let diagnostic = fields.nullable("diagnostic", BuildDiagnostic::read);
            Some(BuildRowClassification {
                job_id: job_id?,
                outcome: outcome?,
                completed_stages: completed_stages?,
                archive: archive?,
                diagnostic: diagnostic?,
            })
        } else {
            None
        };
        Some(RecordBuildRow {
            package: package?,
            key: key?,
            artifact: artifact?,
            producer: producer?,
            target: target?,
            profile: profile?,
            stage: stage?,
            result: result?,
            job_conclusion: job_conclusion?,
            job_url: job_url?,
            source_attempt: source_attempt?,
            detail: detail?,
            affected_cells: affected_cells?,
            classification,
        })
    })
}

fn read_latency(value: &Json, pointer: &str) -> Result<RecordLatency, Vec<Problem>> {
    nested(value, pointer, "latency", |fields| {
        let request_observed_at = fields.required("request_observed_at", instant);
        let admitted_at = fields.required("admitted_at", instant);
        let first_os_start_at = fields.nullable("first_os_start_at", instant);
        let first_os_start_environment = fields.nullable("first_os_start_environment", one_of(LATENCY_ENVIRONMENTS));
        let first_os_start_job_url = fields.nullable("first_os_start_job_url", string);
        let push_to_first_start_seconds = fields.nullable("push_to_first_start_seconds", integer);
        Some(RecordLatency {
            request_observed_at: request_observed_at?,
            admitted_at: admitted_at?,
            first_os_start_at: first_os_start_at?,
            first_os_start_environment: first_os_start_environment?,
            first_os_start_job_url: first_os_start_job_url?,
            push_to_first_start_seconds: push_to_first_start_seconds?,
        })
    })
}

impl Document for PostMergeRecord {
    const KIND: &'static str = "ci_post_merge_record";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;
    const READS_V1: bool = true;

    fn schema_version(&self) -> u32 {
        self.generation
    }

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let generation = fields.schema_version().and_then(|version| u32::try_from(version).ok()).unwrap_or(0);
        let admission = fields.required("admission", read_record_admission);
        let github = fields.required("github", read_record_github);
        let plan_sha256 = fields.nullable("plan_sha256", sha256);
        let scope_attempt = fields.nullable("scope_attempt", positive);
        let plan_unavailable_reason = fields.nullable("plan_unavailable_reason", one_of(PLAN_UNAVAILABLE_REASONS));
        let environments = fields.required("environments", |value, at| array(value, at, read_environment));
        let cells = fields.required("cells", |value, at| array(value, at, read_cell_row));
        let builds = fields.required("builds", |value, at| array(value, at, |row, pointer| read_build_row(row, pointer, generation)));
        let latency = fields.required("latency", read_latency);
        Some(Self {
            generation,
            admission: admission?,
            github: github?,
            plan_sha256: plan_sha256?,
            scope_attempt: scope_attempt?,
            plan_unavailable_reason: plan_unavailable_reason?,
            environments: environments?,
            cells: cells?,
            builds: builds?,
            latency: latency?,
        })
    }

    fn body(&self) -> Object {
        let admission = {
            let row = &self.admission;
            let mut object = Object::new();
            object
                .insert("repository", Json::string(&row.repository))
                .insert("run_id", Json::uint(row.run_id))
                .insert("source_attempt", Json::uint(row.source_attempt))
                .insert("event", Json::string(row.mode.event()))
                .insert("mode", Json::string(row.mode.as_str()))
                .insert("triggering_head", Json::string(&row.triggering_head))
                .insert("admitted_head", Json::string(&row.admitted_head))
                .insert("admitted_at", Json::string(&row.admitted_at));
            object
        };
        let github = {
            let row = &self.github;
            let mut object = Object::new();
            object
                .insert("run_id", Json::uint(row.run_id))
                .insert("attempt", Json::uint(row.attempt))
                .insert("status", Json::string(&row.status))
                .insert("conclusion", nullable_json(row.conclusion.as_deref()))
                .insert("created_at", Json::string(&row.created_at))
                .insert("run_started_at", Json::string(&row.run_started_at))
                .insert("html_url", Json::string(&row.html_url));
            object
        };
        let environments = self
            .environments
            .iter()
            .map(|row| {
                let mut source = Object::new();
                source
                    .insert("kind", Json::string(&row.source_kind))
                    .insert("run_id", nullable_uint(row.source_run_id))
                    .insert("head", nullable_json(row.source_head.as_deref()));
                let mut counts = Object::new();
                for (name, count) in DISPOSITIONS.iter().zip(&row.counts) {
                    counts.insert(name, Json::uint(*count));
                }
                let mut object = Object::new();
                object
                    .insert("environment", Json::string(&row.environment))
                    .insert("mode", Json::string(&row.mode))
                    .insert("anchor", nullable_json(row.anchor.as_deref()))
                    .insert("reason", Json::string(&row.reason))
                    .insert("source", Json::Object(source))
                    .insert("coverage", Json::string(&row.coverage))
                    .insert("counts", Json::Object(counts));
                Json::Object(object)
            })
            .collect();
        let cells = self
            .cells
            .iter()
            .map(|row| {
                let mut object = Object::new();
                object
                    .insert("package", Json::string(&row.cell.package))
                    .insert("environment", Json::string(&row.cell.environment))
                    .insert("gate", Json::string(&row.cell.gate))
                    .insert("narrowed", Json::Bool(row.narrowed))
                    .insert("disposition", Json::string(&row.disposition))
                    .insert("provenance", nullable_json(row.provenance.as_deref()))
                    .insert("failure_class", nullable_json(row.failure_class.as_deref()))
                    .insert(
                        "failed_tests",
                        row.failed_tests
                            .as_ref()
                            .map_or(Json::Null, |tests| Json::Array(tests.iter().map(|test| Json::string(test)).collect())),
                    )
                    .insert("source_attempt", nullable_uint(row.source_attempt))
                    .insert("evidence", Json::Array(row.evidence.clone()))
                    .insert("job_url", nullable_json(row.job_url.as_deref()))
                    .insert("detail", nullable_json(row.detail.as_deref()));
                Json::Object(object)
            })
            .collect();
        let builds = self
            .builds
            .iter()
            .map(|row| {
                let mut object = Object::new();
                object
                    .insert("package", Json::string(&row.package))
                    .insert("key", Json::string(&row.key))
                    .insert("artifact", Json::string(&row.artifact))
                    .insert("producer", Json::string(&row.producer))
                    .insert("target", Json::string(&row.target))
                    .insert("profile", Json::string(&row.profile))
                    .insert("stage", nullable_json(row.stage.as_deref()))
                    .insert("result", nullable_json(row.result.as_deref()))
                    .insert("job_conclusion", nullable_json(row.job_conclusion.as_deref()))
                    .insert("job_url", nullable_json(row.job_url.as_deref()))
                    .insert("source_attempt", nullable_uint(row.source_attempt))
                    .insert("detail", nullable_json(row.detail.as_deref()))
                    .insert("affected_cells", Json::Array(row.affected_cells.iter().map(RecordCell::body).collect()));
                if let Some(classified) = &row.classification {
                    object
                        .insert("job_id", nullable_uint(classified.job_id))
                        .insert("outcome", Json::string(&classified.outcome))
                        .insert(
                            "completed_stages",
                            Json::Array(classified.completed_stages.iter().map(|stage| Json::string(stage)).collect()),
                        )
                        .insert("archive", classified.archive.as_ref().map_or(Json::Null, ArchiveIdentity::body))
                        .insert("diagnostic", classified.diagnostic.as_ref().map_or(Json::Null, BuildDiagnostic::body));
                }
                Json::Object(object)
            })
            .collect();
        let latency = {
            let row = &self.latency;
            let mut object = Object::new();
            object
                .insert("request_observed_at", Json::string(&row.request_observed_at))
                .insert("admitted_at", Json::string(&row.admitted_at))
                .insert("first_os_start_at", nullable_json(row.first_os_start_at.as_deref()))
                .insert("first_os_start_environment", nullable_json(row.first_os_start_environment.as_deref()))
                .insert("first_os_start_job_url", nullable_json(row.first_os_start_job_url.as_deref()))
                .insert(
                    "push_to_first_start_seconds",
                    row.push_to_first_start_seconds
                        .map_or(Json::Null, |seconds| Json::Number(Number::parse(&seconds.to_string()).expect("an integer lexeme"))),
                );
            object
        };
        let mut body = Object::new();
        body.insert("admission", Json::Object(admission))
            .insert("github", Json::Object(github))
            .insert("plan_sha256", nullable_json(self.plan_sha256.as_deref()))
            .insert("scope_attempt", nullable_uint(self.scope_attempt))
            .insert("plan_unavailable_reason", nullable_json(self.plan_unavailable_reason.as_deref()))
            .insert("environments", Json::Array(environments))
            .insert("cells", Json::Array(cells))
            .insert("builds", Json::Array(builds))
            .insert("latency", Json::Object(latency));
        body
    }

    /// `post_merge_report.py::record_problems`' cross-field rules, plus the
    /// version-2 build-row rules and one row per planned build.
    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.generation != 1 && self.generation != 2 {
            problems.extend(invalid("/schema_version", "must be 1 or 2"));
        }
        if self.plan_sha256.is_some() != self.scope_attempt.is_some() {
            problems.extend(invalid("/scope_attempt", "is given exactly when /plan_sha256 is"));
        }
        if self.plan_sha256.is_some() == self.plan_unavailable_reason.is_some() {
            problems.extend(invalid("/plan_unavailable_reason", "is given exactly when no plan is recorded"));
        }
        if self.plan_sha256.is_none() && !(self.cells.is_empty() && self.builds.is_empty() && self.environments.is_empty()) {
            problems.extend(invalid("/cells", "a record without a plan observes no cell, build, or environment"));
        }
        let mut cells = BTreeSet::new();
        for row in &self.cells {
            if !cells.insert(&row.cell) {
                problems.extend(invalid("/cells", "names a cell more than once"));
                break;
            }
        }
        let mut builds = BTreeSet::new();
        for (index, row) in self.builds.iter().enumerate() {
            let at = format!("/builds/{index}");
            if !builds.insert((&row.package, &row.producer, &row.key)) {
                problems.extend(invalid(&at, "repeats a planned build"));
            }
            if let Some(classified) = &row.classification {
                problems.extend(outcome_problems(
                    &classified.outcome,
                    None,
                    &classified.completed_stages,
                    classified.archive.as_ref(),
                    classified.diagnostic.as_ref(),
                    &at,
                ));
                if classified.outcome == "built" && row.result.as_deref() != Some("success") {
                    problems.extend(invalid(&format!("{at}/outcome"), "is built only over a successful status"));
                }
            }
        }
        if self.admission.run_id != self.github.run_id {
            problems.extend(invalid("/github/run_id", "is not the admission's run"));
        }
        if self.admission.source_attempt > self.github.attempt {
            problems.extend(invalid("/admission/source_attempt", "is after the attempt that wrote the record"));
        }
        problems
    }
}

impl PostMergeRecord {
    /// Loads `post-merge-record.json` at version 1 or 2; `source` names it in
    /// every error.
    ///
    /// # Errors
    ///
    /// A loader problem, a wrong `kind`, any other version, or every field
    /// problem, each located by pointer.
    pub fn parse(bytes: &[u8], source: &str) -> Result<Self, String> {
        Self::load(bytes).map_err(|error| format!("{source}: {error}"))
    }

    /// The planned builds that blocked a cell of `environment`, by the
    /// cells they feed: a Linux archive appears for WSL2 only when it fed a
    /// WSL2 cell.
    pub fn builds_for(&self, environment: &str) -> impl Iterator<Item = &RecordBuildRow> {
        self.builds.iter().filter(move |row| row.affected_cells.iter().any(|cell| cell.environment == environment))
    }
}

// --- the stored set ------------------------------------------------------------

/// One validated member of a stored attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredMember {
    pub sha256: String,
    pub bytes: u64,
    pub schema_version: u64,
}

impl StoredMember {
    fn read(value: &Json, pointer: &str) -> Result<Self, Vec<Problem>> {
        nested(value, pointer, "stored member", |fields| {
            let sha256 = fields.required("sha256", sha256);
            let bytes = fields.required("bytes", positive);
            let schema_version = fields.required("schema_version", positive);
            Some(Self { sha256: sha256?, bytes: bytes?, schema_version: schema_version? })
        })
    }

    /// The member of exactly `bytes`.
    pub fn of(bytes: &[u8], schema_version: u64) -> Self {
        Self { sha256: biscuit_hash::sha256_hash_bytes(bytes), bytes: bytes.len() as u64, schema_version }
    }

    fn body(&self) -> Json {
        let mut object = Object::new();
        object
            .insert("sha256", Json::string(&self.sha256))
            .insert("bytes", Json::uint(self.bytes))
            .insert("schema_version", Json::uint(self.schema_version));
        Json::Object(object)
    }
}

/// The run facts every stored document repeats, so a key and its contents
/// can never disagree unnoticed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttemptBinding {
    pub repository_id: u64,
    pub admitted_head: String,
    pub run_id: u64,
    pub attempt: u64,
    /// SHA-256 of the stored `admission.json` bytes.
    pub admission_sha256: String,
}

impl AttemptBinding {
    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let admitted_head = fields.required("admitted_head", git_object);
        let run_id = fields.required("run_id", positive);
        let attempt = fields.required("attempt", positive);
        let admission_sha256 = fields.required("admission_sha256", sha256);
        Some(Self {
            repository_id: repository_id?,
            admitted_head: admitted_head?,
            run_id: run_id?,
            attempt: attempt?,
            admission_sha256: admission_sha256?,
        })
    }

    fn insert_into(&self, body: &mut Object) {
        body.insert("repository_id", Json::uint(self.repository_id))
            .insert("admitted_head", Json::string(&self.admitted_head))
            .insert("run_id", Json::uint(self.run_id))
            .insert("attempt", Json::uint(self.attempt))
            .insert("admission_sha256", Json::string(&self.admission_sha256));
    }
}

/// `manifest.json` (`ci_run_record_manifest` version 1): the finished set of
/// one attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecordManifest {
    pub binding: AttemptBinding,
    pub repository: String,
    pub triggering_head: String,
    pub mode: ScopedMode,
    /// The stored `admission.json` (its digest is the binding's).
    pub admission: StoredMember,
    /// The stored `post-merge-record.json`, at its own schema version.
    pub record: StoredMember,
    /// The content-addressed plan the record cites, stored and validated.
    pub plan_sha256: Option<String>,
    /// Why there is no plan: the record's located `plan_unavailable_reason`.
    pub plan_unavailable_reason: Option<String>,
}

impl Document for RunRecordManifest {
    const KIND: &'static str = "ci_run_record_manifest";
    const MAX_BYTES: usize = 16 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let binding = AttemptBinding::read(fields);
        let repository = fields.required("repository", repository);
        let triggering_head = fields.required("triggering_head", git_object);
        let event = fields.required("event", one_of(SCOPED_EVENTS));
        let mode = fields.required("mode", one_of(SCOPED_MODES));
        let admission = fields.required("admission", StoredMember::read);
        let record = fields.required("record", StoredMember::read);
        let plan_sha256 = fields.nullable("plan_sha256", sha256);
        let plan_unavailable_reason = fields.nullable("plan_unavailable_reason", one_of(PLAN_UNAVAILABLE_REASONS));
        let mode = match (event.as_deref(), mode.as_deref()) {
            (Some("push"), Some("push")) => Some(ScopedMode::Push),
            (Some("workflow_dispatch"), Some("recheck")) => Some(ScopedMode::Recheck),
            (Some(_), Some(_)) => {
                fields.problem("mode", "invalid-field", "does not pair with the event");
                None
            }
            _ => None,
        };
        Some(Self {
            binding: binding?,
            repository: repository?,
            triggering_head: triggering_head?,
            mode: mode?,
            admission: admission?,
            record: record?,
            plan_sha256: plan_sha256?,
            plan_unavailable_reason: plan_unavailable_reason?,
        })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        self.binding.insert_into(&mut body);
        body.insert("repository", Json::string(&self.repository))
            .insert("triggering_head", Json::string(&self.triggering_head))
            .insert("event", Json::string(self.mode.event()))
            .insert("mode", Json::string(self.mode.as_str()))
            .insert("admission", self.admission.body())
            .insert("record", self.record.body())
            .insert("plan_sha256", nullable_json(self.plan_sha256.as_deref()))
            .insert("plan_unavailable_reason", nullable_json(self.plan_unavailable_reason.as_deref()));
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if self.plan_sha256.is_some() == self.plan_unavailable_reason.is_some() {
            problems.extend(invalid("/plan_unavailable_reason", "is given exactly when no plan is stored"));
        }
        if self.admission.sha256 != self.binding.admission_sha256 {
            problems.extend(invalid("/admission/sha256", "is not the binding's admission_sha256"));
        }
        if self.admission.schema_version != 1 {
            problems.extend(invalid("/admission/schema_version", "must be 1"));
        }
        if !matches!(self.record.schema_version, 1 | 2) {
            problems.extend(invalid("/record/schema_version", "must be 1 or 2"));
        }
        problems
    }
}

/// `started.json` (`ci_run_record_start` version 1): written after the
/// admission validates and before any record, so an interrupted ingestion
/// is visible under its admitted commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecordStart {
    pub binding: AttemptBinding,
}

impl Document for RunRecordStart {
    const KIND: &'static str = "ci_run_record_start";
    const MAX_BYTES: usize = 4 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        Some(Self { binding: AttemptBinding::read(fields)? })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        self.binding.insert_into(&mut body);
        body
    }
}

/// `ref.json` (`ci_run_record_ref` version 1): written last, only over a
/// finished and validated set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecordReference {
    pub binding: AttemptBinding,
    /// SHA-256 of the stored `manifest.json` bytes.
    pub manifest_sha256: String,
}

impl Document for RunRecordReference {
    const KIND: &'static str = "ci_run_record_ref";
    const MAX_BYTES: usize = 4 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let binding = AttemptBinding::read(fields);
        let manifest_sha256 = fields.required("manifest_sha256", sha256);
        Some(Self { binding: binding?, manifest_sha256: manifest_sha256? })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        self.binding.insert_into(&mut body);
        body.insert("manifest_sha256", Json::string(&self.manifest_sha256));
        body
    }
}

// --- receipts ------------------------------------------------------------------

/// One member's state in a [`RunRecordReceipt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberReceipt {
    /// One of [`RECEIPT_MEMBERS`].
    pub member: String,
    /// One of [`MEMBER_STATES`].
    pub state: String,
    /// The stored bytes' SHA-256, exactly when `state` is `stored`.
    pub sha256: Option<String>,
    /// Why it is not stored; `None` exactly when it is.
    pub reason: Option<String>,
}

fn read_member_receipt(value: &Json, pointer: &str) -> Result<MemberReceipt, Vec<Problem>> {
    nested(value, pointer, "member receipt", |fields| {
        let member = fields.required("member", one_of(RECEIPT_MEMBERS));
        let state = fields.required("state", one_of(MEMBER_STATES));
        let sha256 = fields.nullable("sha256", sha256);
        let reason = fields.nullable("reason", string);
        Some(MemberReceipt { member: member?, state: state?, sha256: sha256?, reason: reason? })
    })
}

/// `ci_run_record_receipt` (version 1): what one ingestion stored for one
/// attempt, written by `hosted ingest --source-receipt-out`. Never stored
/// in R2; the ingestion workflow keeps it as an artifact and cites it in
/// [`IngestionSource`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunRecordReceipt {
    pub repository_id: u64,
    pub run_id: u64,
    pub attempt: u64,
    /// One of [`RECEIPT_STATES`].
    pub state: String,
    /// `None` when nothing was admitted or the admission did not validate.
    pub admitted_head: Option<String>,
    /// One entry per [`RECEIPT_MEMBERS`], in that order.
    pub members: Vec<MemberReceipt>,
    /// Attempt-level reasons (a refusal, a missing admission).
    pub reasons: Vec<String>,
}

impl Document for RunRecordReceipt {
    const KIND: &'static str = "ci_run_record_receipt";
    const MAX_BYTES: usize = 64 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let run_id = fields.required("run_id", positive);
        let attempt = fields.required("attempt", positive);
        let state = fields.required("state", one_of(RECEIPT_STATES));
        let admitted_head = fields.nullable("admitted_head", git_object);
        let members = fields.required("members", |value, at| array(value, at, read_member_receipt));
        let reasons = fields.required("reasons", |value, at| array(value, at, string));
        Some(Self {
            repository_id: repository_id?,
            run_id: run_id?,
            attempt: attempt?,
            state: state?,
            admitted_head: admitted_head?,
            members: members?,
            reasons: reasons?,
        })
    }

    fn body(&self) -> Object {
        let members = self
            .members
            .iter()
            .map(|entry| {
                let mut object = Object::new();
                object
                    .insert("member", Json::string(&entry.member))
                    .insert("state", Json::string(&entry.state))
                    .insert("sha256", nullable_json(entry.sha256.as_deref()))
                    .insert("reason", nullable_json(entry.reason.as_deref()));
                Json::Object(object)
            })
            .collect();
        let mut body = Object::new();
        body.insert("repository_id", Json::uint(self.repository_id))
            .insert("run_id", Json::uint(self.run_id))
            .insert("attempt", Json::uint(self.attempt))
            .insert("state", Json::string(&self.state))
            .insert("admitted_head", nullable_json(self.admitted_head.as_deref()))
            .insert("members", Json::Array(members))
            .insert("reasons", Json::Array(self.reasons.iter().map(|reason| Json::string(reason)).collect()));
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let names: Vec<&str> = self.members.iter().map(|entry| entry.member.as_str()).collect();
        if names != RECEIPT_MEMBERS {
            problems.extend(invalid("/members", format_args!("must account for {RECEIPT_MEMBERS:?}, in that order")));
        }
        for (index, entry) in self.members.iter().enumerate() {
            let stored = entry.state == "stored";
            if stored != entry.sha256.is_some() || stored == entry.reason.is_some() {
                problems.extend(invalid(&format!("/members/{index}"), "has a digest exactly when stored, and a reason otherwise"));
            }
            if entry.state == "absent" && entry.member != "plan" {
                problems.extend(invalid(&format!("/members/{index}/state"), "only the plan can be absent"));
            }
        }
        let all_done = self.members.iter().all(|entry| matches!(entry.state.as_str(), "stored" | "absent"));
        match self.state.as_str() {
            "complete" if !all_done || self.admitted_head.is_none() => {
                problems.extend(invalid("/state", "is complete only with an admitted head and every member stored"));
            }
            "incomplete" if all_done || self.admitted_head.is_none() => {
                problems.extend(invalid("/state", "is incomplete only for an admitted attempt with a member missing"));
            }
            "not-admitted" | "refused" if self.reasons.is_empty() => {
                problems.extend(invalid("/reasons", "must say why the attempt was not stored"));
            }
            "not-admitted" if self.admitted_head.is_some() => {
                problems.extend(invalid("/admitted_head", "is null for an attempt that admitted nothing"));
            }
            _ => {}
        }
        problems
    }
}

/// GitHub's facts of the CI attempt an ingestion run read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceRun {
    pub workflow_path: String,
    pub run_id: u64,
    pub attempt: u64,
    /// The actual GitHub event.
    pub event: String,
    pub head_sha: String,
    pub head_branch: String,
}

/// The ingestion run that published the receipt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestionRun {
    pub run_id: u64,
    pub attempt: u64,
    pub workflow_path: String,
    pub event: String,
}

/// `source.json` (`ci_ingestion_source` version 1), the only member of
/// `ci-ingestion-source-<ingestion attempt>`: which CI attempt this
/// ingestion run read, how its scoped mode was proved, and how the
/// protected jobs ended. Published whether or not anything reached R2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IngestionSource {
    pub repository_id: u64,
    pub repository: String,
    pub ingestion: IngestionRun,
    pub source: SourceRun,
    /// One of [`SOURCE_MODES`].
    pub mode: String,
    /// One of [`MODE_PROOFS`]; `None` exactly when `mode` is `unknown`.
    pub mode_proof: Option<String>,
    /// One of [`ADMISSION_STATES`].
    pub admission_state: String,
    pub admitted_head: Option<String>,
    /// The protected `ingest` and `certify` jobs' conclusions.
    pub ingest_outcome: String,
    pub certify_outcome: String,
    /// The [`RunRecordReceipt`] the ingest job left, by digest and state.
    pub receipt: Option<(String, String)>,
}

impl Document for IngestionSource {
    const KIND: &'static str = "ci_ingestion_source";
    const MAX_BYTES: usize = 16 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository_id = fields.required("repository_id", positive);
        let repository = fields.required("repository", repository);
        let ingestion = fields.required("ingestion", |value, at| {
            nested(value, at, "ingestion run", |run| {
                let run_id = run.required("run_id", positive);
                let attempt = run.required("attempt", positive);
                let workflow_path = run.required("workflow_path", one_of(&[INGESTION_WORKFLOW_PATH]));
                let event = run.required("event", one_of(INGESTION_EVENTS));
                Some(IngestionRun { run_id: run_id?, attempt: attempt?, workflow_path: workflow_path?, event: event? })
            })
        });
        let source = fields.required("source", |value, at| {
            nested(value, at, "source run", |run| {
                let workflow_path = run.required("workflow_path", string);
                let run_id = run.required("run_id", positive);
                let attempt = run.required("attempt", positive);
                let event = run.required("event", string);
                let head_sha = run.required("head_sha", git_object);
                let head_branch = run.required("head_branch", string);
                Some(SourceRun {
                    workflow_path: workflow_path?,
                    run_id: run_id?,
                    attempt: attempt?,
                    event: event?,
                    head_sha: head_sha?,
                    head_branch: head_branch?,
                })
            })
        });
        let mode = fields.required("mode", one_of(SOURCE_MODES));
        let mode_proof = fields.nullable("mode_proof", one_of(MODE_PROOFS));
        let admission_state = fields.required("admission_state", one_of(ADMISSION_STATES));
        let admitted_head = fields.nullable("admitted_head", git_object);
        let ingest_outcome = fields.required("ingest_outcome", one_of(JOB_OUTCOMES));
        let certify_outcome = fields.required("certify_outcome", one_of(JOB_OUTCOMES));
        let receipt = fields.nullable("receipt", |value, at| {
            nested(value, at, "receipt citation", |cited| {
                let digest = cited.required("sha256", sha256);
                let state = cited.required("state", one_of(RECEIPT_STATES));
                Some((digest?, state?))
            })
        });
        Some(Self {
            repository_id: repository_id?,
            repository: repository?,
            ingestion: ingestion?,
            source: source?,
            mode: mode?,
            mode_proof: mode_proof?,
            admission_state: admission_state?,
            admitted_head: admitted_head?,
            ingest_outcome: ingest_outcome?,
            certify_outcome: certify_outcome?,
            receipt: receipt?,
        })
    }

    fn body(&self) -> Object {
        let mut ingestion = Object::new();
        ingestion
            .insert("run_id", Json::uint(self.ingestion.run_id))
            .insert("attempt", Json::uint(self.ingestion.attempt))
            .insert("workflow_path", Json::string(&self.ingestion.workflow_path))
            .insert("event", Json::string(&self.ingestion.event));
        let mut source = Object::new();
        source
            .insert("workflow_path", Json::string(&self.source.workflow_path))
            .insert("run_id", Json::uint(self.source.run_id))
            .insert("attempt", Json::uint(self.source.attempt))
            .insert("event", Json::string(&self.source.event))
            .insert("head_sha", Json::string(&self.source.head_sha))
            .insert("head_branch", Json::string(&self.source.head_branch));
        let receipt = self.receipt.as_ref().map_or(Json::Null, |(digest, state)| {
            let mut object = Object::new();
            object.insert("sha256", Json::string(digest)).insert("state", Json::string(state));
            Json::Object(object)
        });
        let mut body = Object::new();
        body.insert("repository_id", Json::uint(self.repository_id))
            .insert("repository", Json::string(&self.repository))
            .insert("ingestion", Json::Object(ingestion))
            .insert("source", Json::Object(source))
            .insert("mode", Json::string(&self.mode))
            .insert("mode_proof", nullable_json(self.mode_proof.as_deref()))
            .insert("admission_state", Json::string(&self.admission_state))
            .insert("admitted_head", nullable_json(self.admitted_head.as_deref()))
            .insert("ingest_outcome", Json::string(&self.ingest_outcome))
            .insert("certify_outcome", Json::string(&self.certify_outcome))
            .insert("receipt", receipt);
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        if (self.mode == "unknown") != self.mode_proof.is_none() {
            problems.extend(invalid("/mode_proof", "is null exactly when the mode is unknown"));
        }
        if self.mode_proof.as_deref() == Some("admission") && self.admission_state != "admitted" {
            problems.extend(invalid("/mode_proof", "can be the admission only for an admitted attempt"));
        }
        if (self.admission_state == "admitted") != self.admitted_head.is_some() {
            problems.extend(invalid("/admitted_head", "is given exactly when the attempt was admitted"));
        }
        let paired = match self.mode.as_str() {
            "push" => self.source.event == "push",
            "recheck" => self.source.event == "workflow_dispatch",
            _ => true,
        };
        if !paired {
            problems.extend(invalid("/mode", format_args!("does not pair with the source event {}", self.source.event)));
        }
        problems
    }
}

impl IngestionSource {
    /// Whether this receipt attributes its ingestion run to a reportable
    /// source: this repository's `ci.yml` on `main`, a proved `push` or
    /// `recheck` mode, and the exact ingestion run that published it.
    ///
    /// # Errors
    ///
    /// Why the run cannot be attributed; the caller keeps prior findings.
    pub fn attribute(&self, repository_id: u64, ingestion_run: u64, ingestion_attempt: u64) -> Result<(), String> {
        if self.repository_id != repository_id {
            return Err(format!("the receipt names repository {}, not {repository_id}", self.repository_id));
        }
        if self.ingestion.run_id != ingestion_run || self.ingestion.attempt != ingestion_attempt {
            return Err(format!(
                "the receipt was published by ingestion run {} attempt {}, not {ingestion_run} attempt {ingestion_attempt}",
                self.ingestion.run_id, self.ingestion.attempt
            ));
        }
        if self.source.workflow_path != crate::hosted::WORKFLOW_PATH || self.source.head_branch != crate::hosted::MAIN_BRANCH {
            return Err(format!(
                "the source is {} on {}, not a {} run on {}",
                self.source.workflow_path,
                self.source.head_branch,
                crate::hosted::WORKFLOW_PATH,
                crate::hosted::MAIN_BRANCH
            ));
        }
        if self.mode == "unknown" {
            return Err("the source's scoped mode is not proved by its admission or job marker".to_owned());
        }
        Ok(())
    }
}
