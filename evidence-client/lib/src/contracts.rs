//! Validated evidence documents and the generations this client reads and
//! writes.
//!
//! - The original generations (collection 3, receipt 2, completion record 1,
//!   expected listing 2) keep their Python validators' exact problem
//!   strings, historical quirks included: [`validate_collection`],
//!   [`validate_receipt`], [`adapt_receipt`], and the proof checks.
//! - The documents introduced with R2 storage ([`CellRecord`],
//!   [`CellIndex`], [`MainPointer`], [`AttachmentManifest`], the
//!   [`CommandObservation`] member, and retention's [`SweepManifest`],
//!   [`SweepPointer`], [`StoredCertificate`], and [`InventoryPage`]) are
//!   strict: their `kind` and `schema_version` are read first, unknown
//!   fields are refused, and nothing load-bearing has a default. [`Document`] is the shared
//!   machinery later documents reuse.
//!
//! The existing generations are owned by `scripts/ci/schema.py` and
//! `scripts/ci-rollup.rs` until their readers move here; the `l1` suite fails
//! if this table and theirs disagree. `docs/cicd/schema-versions.md` lists the
//! same numbers for humans, and `evidence-client/docs/contracts.md` describes
//! the documents.

mod adapter;
mod anchor_envelope;
mod attachment;
mod attempt_proof;
mod cell_record;
mod command;
mod command_record;
mod cutover_state;
mod document;
mod maintenance;
mod migration_journal;
mod original;
mod parse;
mod pointers;
mod promotion_boundary;
mod proofs;
mod release_manifest;
mod test_filter;

pub use anchor_envelope::*;
pub use cutover_state::*;
pub use migration_journal::*;
pub use promotion_boundary::*;
pub use release_manifest::*;
pub use adapter::{
    AdaptedReceipt, AdapterOptions, HostReportReader, ReportReadFailure, ReportReader,
    UNRETAINED_REPORT_SHA256, adapt_receipt, adapt_receipt_retaining, adapt_receipt_with,
};
pub use attachment::{
    Attachment, AttachmentManifest, Availability, BlobRef, ReferenceKind, blob_key,
};
pub use attempt_proof::{
    ATTEMPT_PROOF_KIND, ArchiveProof, ArchiveVerdict, AttemptProof, BuildSettings, CheckOutcome,
    CheckoutChecks, CheckoutProof, CompanionActivity, CoverageProof, ExecutionMode, ExecutionProof,
    Isolation, OPERATING_SYSTEMS, OriginalContext, Platform, ProofBinding, Selection, SupplementalRef,
    ToolVersion, Tools,
};
pub use cell_record::{
    CellRecord, CellRecordHeader, CollectionGroup, FIRST_GENERATION, PROOF_GENERATION,
};
pub(crate) use cell_record::{ProofSubject, merge_proof, read_proofs, subject_problems};
pub(crate) use document::{header, problem};
pub use command::{
    ArtifactRef, COMMAND_GATES, CommandGroup, CommandObservation, CommandObservationBody,
    CommandRun, Companion, Invocation, command_artifact_problems,
};
pub use command_record::{
    COMMAND_COLLECTION_SCHEMA_VERSION, COMMAND_COLLECTION_SIZE_LIMIT, CommandRecord, parse_note_collection,
};
pub use document::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, Fields, RECORD_SIZE_LIMIT, array, count,
    git_object, hex_identity, nested, one_of, positive, sha256, sorted_strings, string,
};
pub use maintenance::{
    CertifiedRequest, InventoryEntry, InventoryPage, LookupCounts, PageRef, PlanByteCounts, PlanCoverage,
    PlanSupersession, PlanSupersessionPage, StoredCertificate, SweepManifest, SweepPlans, SweepPointer,
};
pub use original::{
    CARGO_REPORTS, COLLECTION_SCHEMA_VERSION, COLLECTION_SIZE_LIMIT, COMPLETIONS, ENVIRONMENTS,
    BUILD_GATES, FAILURE_DETAIL_LIMIT, FILTER_KINDS, GATES, LEGACY_RECEIPT_SCHEMA_VERSION, OUTCOMES, PRODUCER_KINDS,
    RECEIPT_SCHEMA_VERSION, REPORT_STORES, receipt_cell_problems, validate_collection,
    validate_observation, validate_receipt,
};
pub use parse::{Observation, ParsedCollection, ReportReference, parse_collection, parse_receipt};
pub use test_filter::{FilterKind, TestFilter, narrows};
pub(crate) use test_filter::spell;
pub use pointers::{CellIndex, MainPointer};
pub use proofs::{
    COMPLETION_RECORD_SCHEMA_VERSION, EXPECTED_MANIFEST_SCHEMA_VERSION, MEMBER_LIMIT, ProofCell,
    ProofKind, completion_binding_problems, expected_manifest_problems, proof_problems,
    validate_completion_record,
};

/// A document family and the one `schema_version` this client accepts for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generation {
    pub kind: &'static str,
    pub version: u32,
}

/// The plan generation the planner writes
/// (`schema.py::RESOLVED_PLAN_SCHEMA_VERSION`). Versions 14 and 15 are 12 and
/// 13 plus the change-aware members: `filter_kind` and `selectors` beside a
/// `test_filter`, `input_exclusions` and `input_additions` beside
/// `input_paths`, `reductions`, and a lint cell's `clippy_evidence`.
pub const RESOLVED_PLAN_SCHEMA_VERSION: u32 = 14;

/// The plan generation that carries the reporting facts
/// (`schema.py::REPORTING_PLAN_SCHEMA_VERSION`). The highest this client
/// reads, so it is the `resolved-plan` generation [`EXISTING`] advertises: a
/// pin that advertises it can read every plan the planner may be switched to
/// write.
pub const REPORTING_PLAN_SCHEMA_VERSION: u32 = 15;

/// The generation [`RESOLVED_PLAN_SCHEMA_VERSION`] succeeds
/// (`schema.py::PREDECESSOR_PLAN_SCHEMA_VERSION`): still read, and written on
/// request, but it never carries a change-aware member. Versions 12 and 13
/// are 10 and 11 plus the maintenance shapes: a companion-only L1 cell,
/// `maintenance` companion attachments, `cargo_gap`, and coverage
/// `components` and `component_coverage`.
pub const PREDECESSOR_PLAN_SCHEMA_VERSION: u32 = 12;

/// The generation [`REPORTING_PLAN_SCHEMA_VERSION`] succeeds
/// (`schema.py::PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION`), read and written
/// on the same terms as [`PREDECESSOR_PLAN_SCHEMA_VERSION`].
pub const PREDECESSOR_REPORTING_PLAN_SCHEMA_VERSION: u32 = 13;

/// The generation before [`PREDECESSOR_PLAN_SCHEMA_VERSION`]
/// (`schema.py::EARLIER_PLAN_SCHEMA_VERSION`): still read, and written on
/// request, without a maintenance shape or a change-aware member.
pub const EARLIER_PLAN_SCHEMA_VERSION: u32 = 10;

/// The reporting generation paired with [`EARLIER_PLAN_SCHEMA_VERSION`]
/// (`schema.py::EARLIER_REPORTING_PLAN_SCHEMA_VERSION`).
pub const EARLIER_REPORTING_PLAN_SCHEMA_VERSION: u32 = 11;

/// The stored generation that carried the reporting arrays before version 11
/// (`schema.py::HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION`). Read as history,
/// never written.
pub const HISTORICAL_REPORTING_PLAN_SCHEMA_VERSION: u32 = 9;

/// Existing generations, unchanged by the move to R2.
pub const EXISTING: &[Generation] = &[
    Generation {
        kind: "collection",
        version: 3,
    },
    Generation {
        kind: "receipt",
        version: 2,
    },
    // The version-1 receipt is read for legacy import, never written.
    Generation {
        kind: "legacy-receipt",
        version: 1,
    },
    Generation {
        kind: "scope-receipt",
        version: 1,
    },
    // Version 2 adds component coverage entries; version 1 is still read as
    // stored proof (`HISTORICAL_CERTIFICATION_SCHEMA_VERSIONS`).
    Generation {
        kind: "certification",
        version: 2,
    },
    Generation {
        kind: "expected-listing",
        version: 2,
    },
    Generation {
        kind: "completion",
        version: 1,
    },
    Generation {
        kind: "resolved-plan",
        version: REPORTING_PLAN_SCHEMA_VERSION,
    },
    Generation {
        kind: "results",
        version: 5,
    },
];

/// Documents introduced with R2 storage. Each carries `kind` and
/// `schema_version`, and a reader refuses an unknown version before reading
/// any other field.
pub const INTRODUCED: &[Generation] = &[
    // Read at 1 and 2; new records are still written at 1 unless they carry
    // attempt proofs.
    Generation {
        kind: "cell_record",
        version: 2,
    },
    Generation {
        kind: "attempt_proof",
        version: 1,
    },
    Generation {
        kind: "cell_index",
        version: 2,
    },
    Generation {
        kind: "main_pointer",
        version: 2,
    },
    Generation {
        kind: "attachment_manifest",
        version: 1,
    },
    Generation {
        kind: "promotion_boundary",
        version: 1,
    },
    Generation {
        kind: "anchor_envelope",
        version: 1,
    },
    Generation { kind: "release-proposal", version: 1 },
    Generation { kind: "release-selector", version: 1 },
    Generation {
        kind: "release_manifest",
        version: 2,
    },
    Generation {
        kind: "publication_result",
        version: 1,
    },
    Generation {
        kind: "release_request",
        version: 1,
    },
    Generation {
        kind: "release_readiness",
        version: 1,
    },
    Generation {
        kind: "release_authorization",
        version: 1,
    },
    Generation {
        kind: "publication_record",
        version: 1,
    },
    // Read at 1 and 2; version 2 adds a sweep's plan coverage.
    Generation {
        kind: "retention_certificate",
        version: 2,
    },
    // Read at 1, 2, and 3; version 3 carries what the sweep found under
    // `plans/`. A version-2 pointer names a version-2 or version-3 manifest.
    Generation {
        kind: "sweep_manifest",
        version: 3,
    },
    Generation {
        kind: "sweep_pointer",
        version: 2,
    },
    Generation {
        kind: "inventory_page",
        version: 1,
    },
    Generation {
        kind: "plan_supersession_page",
        version: 1,
    },
    // Read at 1 and 2; a submission is written at 1 unless its records
    // carry attempt proofs.
    Generation {
        kind: "inbox_submission",
        version: 2,
    },
    Generation {
        kind: "inbox_ingestion",
        version: 1,
    },
    Generation {
        kind: "inbox_refusal",
        version: 1,
    },
    Generation {
        kind: "pending_bundle",
        version: 1,
    },
    Generation {
        kind: "pending_acknowledgments",
        version: 1,
    },
    Generation {
        kind: "evidence_client_config",
        version: 1,
    },
    Generation {
        kind: "migration_journal",
        version: 1,
    },
    Generation {
        kind: "authority_cache",
        version: 1,
    },
    Generation {
        kind: "cutover_reading",
        version: 1,
    },
    Generation {
        kind: "cutover_state",
        version: 1,
    },
    Generation {
        kind: "command_observation",
        version: 1,
    },
    // Read at 1 and 2; `hosted emit` writes 1 unless asked for 2.
    Generation {
        kind: "hosted_observation_envelope",
        version: 2,
    },
    Generation {
        kind: "decision",
        version: 1,
    },
    Generation {
        kind: "pin",
        version: 1,
    },
    Generation {
        kind: "compatibility",
        version: 1,
    },
    // CI attempt records (`run_records`), written by `ci.yml`'s jobs.
    Generation {
        kind: "ci_admission",
        version: 1,
    },
    Generation {
        kind: "ci_artifact_binding",
        version: 1,
    },
    // The scoped request's run record (`post_merge_report.py`), read at 1
    // and 2 by protected ingestion (`run_records::contracts`).
    Generation {
        kind: "ci_post_merge_record",
        version: 2,
    },
    // A build producer's `build-classification.json`, beside its v1 status.
    Generation {
        kind: "ci_build_classification",
        version: 1,
    },
    // The stored run-record set under `rb/runs/` and its admitted-commit
    // index, written only by protected ingestion.
    Generation {
        kind: "ci_run_record_manifest",
        version: 1,
    },
    Generation {
        kind: "ci_run_record_start",
        version: 1,
    },
    Generation {
        kind: "ci_run_record_ref",
        version: 1,
    },
    // What one ingestion stored for an attempt, and which attempt an
    // ingestion run read (the ingestion workflow's source receipt).
    Generation {
        kind: "ci_run_record_receipt",
        version: 1,
    },
    Generation {
        kind: "ci_ingestion_source",
        version: 1,
    },
    // An area slice's `coverage-proof.json`, written by `ci-rollup` and read
    // by protected certification (`anchors::evaluate`).
    Generation {
        kind: "ci_slice_proof",
        version: 1,
    },
    // One environment's failure-report delivery state on `ci/report-state`,
    // and the proposal the reporter's evaluation hands to its publisher
    // (`failure_reports::{state, proposal}`).
    Generation {
        kind: "ci_failure_report_state",
        version: 1,
    },
    Generation {
        kind: "ci_failure_report_proposal",
        version: 1,
    },
    // Plan transport (`plan_contract::transport`): the planning context a
    // lookup is keyed by, the lookup record (`plan_context`) at
    // `plans/context/sha256/`, its conflict marker, and the planner's
    // compatibility report.
    Generation {
        kind: "ci_planning_context",
        version: 1,
    },
    Generation {
        kind: "plan_selection_claim",
        version: 1,
    },
    Generation {
        kind: "plan_context",
        version: 1,
    },
    Generation {
        kind: "plan_conflict",
        version: 1,
    },
    // The one list of tests of a pushed commit, at `plans/commits/`.
    Generation {
        kind: "commit_plan",
        version: 1,
    },
    // The commit of `main` a system has nothing open before, at `complete/`,
    // and the open entries `open-work read` writes for the planner.
    Generation {
        kind: "complete_through",
        version: 1,
    },
    Generation {
        kind: crate::open_work::OPEN_WORK_KIND,
        version: crate::open_work::OPEN_WORK_SCHEMA_VERSION,
    },
    Generation {
        kind: "ci_planner_compatibility",
        version: 1,
    },
    // The lookup snapshot file `evidence-client plan candidates` writes and
    // `ci-planner resolve --candidates` reads.
    Generation {
        kind: crate::plan_contract::transport::LOOKUP_SNAPSHOT_KIND,
        version: 1,
    },
    // `anchors certify --run-id … --attempt …`'s `outcome.json`, which this
    // client writes and the ingestion workflow reads.
    Generation {
        kind: crate::anchors::OUTCOME_KIND,
        version: crate::anchors::OUTCOME_SCHEMA_VERSION as u32,
    },
];

/// The generation of `kind`, if this client knows it.
pub fn generation(kind: &str) -> Option<Generation> {
    EXISTING
        .iter()
        .chain(INTRODUCED)
        .find(|generation| generation.kind == kind)
        .copied()
}
