//! Shared builders for the run-record contracts, so the producer, importer,
//! and reporter tests exercise the same edge cases. Built only with the
//! `test-fixtures` feature.
//!
//! The byte fixtures are the frozen files under
//! `scripts/ci/fixtures/run-records/`, which `post_merge_report.py`'s own
//! tests produce from the real planner's output; everything else is built
//! from them by one edit, so a fixture can never drift from a real record.

use super::contracts::{
    ArchiveIdentity, AttemptBinding, BuildClassification, BuildDiagnostic, IngestionRun, IngestionSource,
    MemberReceipt, PostMergeRecord, RECEIPT_MEMBERS, RunRecordManifest, RunRecordReceipt, RunRecordReference,
    RunRecordStart, SourceRun, StoredMember, INGESTION_WORKFLOW_PATH,
};
use super::{Admission, ScopedMode};
use crate::contracts::Document;

/// `admission-v1.json`: run 900 attempt 1, admitting `2222…` from `1111…`.
pub const ADMISSION_V1: &[u8] = include_bytes!("../../../../scripts/ci/fixtures/run-records/admission-v1.json");
/// `post-merge-record-v1.json`: the version-1 record of the mixed plan.
pub const RECORD_V1: &[u8] = include_bytes!("../../../../scripts/ci/fixtures/run-records/post-merge-record-v1.json");
/// `post-merge-record-v2.json`: the same attempt with classified builds.
pub const RECORD_V2: &[u8] = include_bytes!("../../../../scripts/ci/fixtures/run-records/post-merge-record-v2.json");
/// The mixed plan the two records cite by digest.
pub const PLAN_MIXED: &[u8] = include_bytes!("../../../../scripts/ci/fixtures/run-records/plan-push-mixed.json");

/// The frozen admission, parsed.
pub fn admission() -> Admission {
    Admission::parse(ADMISSION_V1, "admission-v1.json").expect("the frozen admission validates")
}

/// An admission of `run_id`/`attempt` at `admitted_head`, otherwise the
/// frozen one, and its canonical bytes.
pub fn admission_of(run_id: u64, attempt: u64, admitted_head: &str) -> (Admission, Vec<u8>) {
    let admission = Admission { run_id, attempt, admitted_head: admitted_head.to_owned(), ..admission() };
    let bytes = admission.to_canonical().expect("a valid admission").into_bytes();
    (admission, bytes)
}

/// The frozen version-2 record, parsed.
pub fn record_v2() -> PostMergeRecord {
    PostMergeRecord::parse(RECORD_V2, "post-merge-record-v2.json").expect("the frozen record validates")
}

/// The version-2 record rebound to `admission` (run, attempt, heads), with
/// `plan_sha256` as its plan; `None` records a pre-planning failure with
/// `scope-failed` and observes nothing.
pub fn record_for(admission: &Admission, plan_sha256: Option<&str>) -> PostMergeRecord {
    let mut record = record_v2();
    record.admission.run_id = admission.run_id;
    record.admission.source_attempt = admission.attempt;
    record.admission.mode = admission.mode;
    record.admission.triggering_head = admission.triggering_head.clone();
    record.admission.admitted_head = admission.admitted_head.clone();
    record.github.run_id = admission.run_id;
    record.github.attempt = admission.attempt;
    match plan_sha256 {
        Some(digest) => record.plan_sha256 = Some(digest.to_owned()),
        None => {
            record.plan_sha256 = None;
            record.scope_attempt = None;
            record.plan_unavailable_reason = Some("scope-failed".to_owned());
            record.environments.clear();
            record.cells.clear();
            record.builds.clear();
        }
    }
    record
}

/// A compiler error diagnostic.
pub fn compiler_error(code: &str, text: &str) -> BuildDiagnostic {
    BuildDiagnostic {
        failure_class: "compiler-error".to_owned(),
        compiler_code: Some(code.to_owned()),
        text: Some(text.to_owned()),
    }
}

/// `record` with its Linux build of `package` (the archive WSL2 consumes)
/// failed at compile with `diagnostic`.
pub fn with_linux_compile_failure(mut record: PostMergeRecord, package: &str, diagnostic: BuildDiagnostic) -> PostMergeRecord {
    let row = record
        .builds
        .iter_mut()
        .find(|row| row.package == package && row.producer == "ubuntu-latest")
        .expect("the record plans a Linux build of the package");
    row.result = Some("failure".to_owned());
    row.stage = Some("compile".to_owned());
    row.job_conclusion = Some("failure".to_owned());
    let classified = row.classification.as_mut().expect("a version-2 row");
    classified.outcome = "compile-failed".to_owned();
    classified.completed_stages = vec!["preflight".to_owned(), "setup".to_owned()];
    classified.archive = None;
    classified.diagnostic = Some(diagnostic);
    record
}

/// A producer's classification of a built archive.
pub fn classification_built(package: &str, key: &str, producer: &str, artifact: &str) -> BuildClassification {
    BuildClassification {
        package: package.to_owned(),
        key: key.to_owned(),
        producer: producer.to_owned(),
        artifact: artifact.to_owned(),
        outcome: "built".to_owned(),
        stage: None,
        completed_stages: ["preflight", "setup", "compile", "archive", "manifest"].map(str::to_owned).to_vec(),
        archive: Some(ArchiveIdentity { realized_digest: key.to_owned(), archive_blake3: "b".repeat(64) }),
        diagnostic: None,
    }
}

/// A producer's classification of a compile failure.
pub fn classification_compile_failed(
    package: &str, key: &str, producer: &str, artifact: &str, diagnostic: BuildDiagnostic,
) -> BuildClassification {
    BuildClassification {
        outcome: "compile-failed".to_owned(),
        stage: Some("compile".to_owned()),
        completed_stages: vec!["preflight".to_owned(), "setup".to_owned()],
        archive: None,
        diagnostic: Some(diagnostic),
        ..classification_built(package, key, producer, artifact)
    }
}

/// The binding of `admission`'s exact bytes.
pub fn binding(repository_id: u64, admission: &Admission, admission_bytes: &[u8]) -> AttemptBinding {
    AttemptBinding {
        repository_id,
        admitted_head: admission.admitted_head.clone(),
        run_id: admission.run_id,
        attempt: admission.attempt,
        admission_sha256: biscuit_hash::sha256_hash_bytes(admission_bytes),
    }
}

/// The manifest of a finished set.
pub fn manifest(
    repository_id: u64, admission: &Admission, admission_bytes: &[u8], record: &PostMergeRecord, record_bytes: &[u8],
) -> RunRecordManifest {
    RunRecordManifest {
        binding: binding(repository_id, admission, admission_bytes),
        repository: admission.repository.clone(),
        triggering_head: admission.triggering_head.clone(),
        mode: admission.mode,
        admission: StoredMember::of(admission_bytes, 1),
        record: StoredMember::of(record_bytes, u64::from(record.generation)),
        plan_sha256: record.plan_sha256.clone(),
        plan_unavailable_reason: record.plan_unavailable_reason.clone(),
    }
}

/// The start marker of `binding`.
pub fn start(binding: &AttemptBinding) -> RunRecordStart {
    RunRecordStart { binding: binding.clone() }
}

/// The final reference over `manifest_bytes`.
pub fn reference(binding: &AttemptBinding, manifest_bytes: &[u8]) -> RunRecordReference {
    RunRecordReference { binding: binding.clone(), manifest_sha256: biscuit_hash::sha256_hash_bytes(manifest_bytes) }
}

/// A receipt with every member stored under `digest`.
pub fn receipt_complete(repository_id: u64, admission: &Admission, digest: &str) -> RunRecordReceipt {
    RunRecordReceipt {
        repository_id,
        run_id: admission.run_id,
        attempt: admission.attempt,
        state: "complete".to_owned(),
        admitted_head: Some(admission.admitted_head.clone()),
        members: RECEIPT_MEMBERS
            .iter()
            .map(|member| MemberReceipt {
                member: (*member).to_owned(),
                state: "stored".to_owned(),
                sha256: Some(digest.to_owned()),
                reason: None,
            })
            .collect(),
        reasons: Vec::new(),
    }
}

/// The ingestion source receipt of a successful ingestion of `admission`
/// by ingestion run `ingestion_run` attempt 1.
pub fn ingestion_source(repository_id: u64, admission: &Admission, ingestion_run: u64) -> IngestionSource {
    IngestionSource {
        repository_id,
        repository: admission.repository.clone(),
        ingestion: IngestionRun {
            run_id: ingestion_run,
            attempt: 1,
            workflow_path: INGESTION_WORKFLOW_PATH.to_owned(),
            event: "workflow_run".to_owned(),
        },
        source: SourceRun {
            workflow_path: admission.workflow_path.clone(),
            run_id: admission.run_id,
            attempt: admission.attempt,
            event: admission.mode.event().to_owned(),
            head_sha: admission.triggering_head.clone(),
            head_branch: "main".to_owned(),
        },
        mode: match admission.mode {
            ScopedMode::Push => "push",
            ScopedMode::Recheck => "recheck",
        }
        .to_owned(),
        mode_proof: Some("admission".to_owned()),
        admission_state: "admitted".to_owned(),
        admitted_head: Some(admission.admitted_head.clone()),
        ingest_outcome: "success".to_owned(),
        certify_outcome: "success".to_owned(),
        receipt: None,
    }
}
