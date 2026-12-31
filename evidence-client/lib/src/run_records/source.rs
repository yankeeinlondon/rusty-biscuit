//! The ingestion workflow's source receipt (`source.json`,
//! [`IngestionSource`]): which CI attempt an ingestion run read, built from
//! GitHub's run and artifact facts alone, so it can be published whether or
//! not the protected jobs reached the bucket.

use crate::contracts::Document;
use crate::hosted::{IngestFailure, RunArtifacts};
use crate::keys::RepositoryContext;

use super::contracts::{IngestionRun, IngestionSource, JOB_OUTCOMES, RunRecordReceipt, SourceRun};
use super::{AdmissionRead, admission_member, attempt_facts};

/// What the receipt job knows besides GitHub's facts.
#[derive(Debug, Clone)]
pub struct SourceRequest<'a> {
    pub ingestion: IngestionRun,
    /// The CI run and exact attempt the ingestion read.
    pub run_id: u64,
    pub attempt: u64,
    /// The protected `ingest` and `certify` jobs' results, each one of
    /// [`JOB_OUTCOMES`].
    pub ingest_outcome: &'a str,
    pub certify_outcome: &'a str,
    /// The exact bytes of the run-record receipt the ingest job left, when
    /// it left one.
    pub receipt: Option<&'a [u8]>,
}

/// The digest and state of `bytes`, a [`RunRecordReceipt`] of run `run_id`
/// attempt `attempt` in this repository.
///
/// # Errors
///
/// A located reason when the bytes do not validate or describe another
/// attempt.
pub fn cite_receipt(bytes: &[u8], context: &RepositoryContext, run_id: u64, attempt: u64) -> Result<(String, RunRecordReceipt), String> {
    let receipt = RunRecordReceipt::load(bytes).map_err(|error| format!("the run-record receipt: {error}"))?;
    if (receipt.repository_id, receipt.run_id, receipt.attempt) != (context.repository_id, run_id, attempt) {
        return Err(format!(
            "the run-record receipt is for repository {} run {} attempt {}, not repository {} run {run_id} attempt {attempt}",
            receipt.repository_id, receipt.run_id, receipt.attempt, context.repository_id
        ));
    }
    Ok((biscuit_hash::sha256_hash_bytes(bytes), receipt))
}

/// Builds and validates `source.json` for `request` from GitHub's facts of
/// the exact source attempt and the admission that attempt reads. The mode
/// is proved by an admission that matches GitHub's facts of the attempt
/// that wrote it; otherwise it is `unknown`.
///
/// # Errors
///
/// `Unlisted` when the attempt's facts cannot be read; `Refused` for a run
/// of another repository or a fork, an invalid receipt or job outcome, a
/// receipt whose admitted head contradicts the admission, or a document
/// that does not validate.
pub async fn source_receipt(github: &dyn RunArtifacts, context: &RepositoryContext, request: &SourceRequest<'_>) -> Result<IngestionSource, IngestFailure> {
    let refuse = |reason: String| IngestFailure::Refused(reason);
    for (job, outcome) in [("ingest", request.ingest_outcome), ("certify", request.certify_outcome)] {
        if !JOB_OUTCOMES.contains(&outcome) {
            return Err(refuse(format!("the {job} outcome {outcome:?} is not one of {JOB_OUTCOMES:?}")));
        }
    }
    let receipt = request
        .receipt
        .map(|bytes| cite_receipt(bytes, context, request.run_id, request.attempt))
        .transpose()
        .map_err(refuse)?;
    let run = attempt_facts(github, request.run_id, request.attempt).await?;
    if run.repository_id != context.repository_id || run.head_repository_id != context.repository_id {
        return Err(refuse(format!(
            "run {} belongs to repository {} with head repository {}, not this repository {}",
            run.id, run.repository_id, run.head_repository_id, context.repository_id
        )));
    }
    let (mode, mode_proof, admission_state, admitted_head) = match admission_member(github, request.run_id, request.attempt).await {
        Ok(member) => match member.admission.check_run(&member.written_by, context) {
            Ok(()) => (member.admission.mode.as_str(), Some("admission"), "admitted", Some(member.admission.admitted_head)),
            Err(_) => ("unknown", None, "invalid", None),
        },
        Err(AdmissionRead::NotAdmitted(_)) => ("unknown", None, "absent", None),
        Err(AdmissionRead::Failed(IngestFailure::Refused(_))) => ("unknown", None, "invalid", None),
        Err(AdmissionRead::Failed(_)) => ("unknown", None, "unavailable", None),
    };
    if let (Some((_, receipt)), Some(head)) = (&receipt, &admitted_head)
        && receipt.admitted_head.as_ref().is_some_and(|stored| stored != head)
    {
        return Err(refuse(format!("the run-record receipt names admitted head {:?}, but the admission admits {head}", receipt.admitted_head)));
    }
    let source = IngestionSource {
        repository_id: context.repository_id,
        repository: context.full_name.clone(),
        ingestion: request.ingestion.clone(),
        source: SourceRun {
            workflow_path: run.path,
            run_id: run.id,
            attempt: run.attempt,
            event: run.event,
            head_sha: run.head_sha,
            head_branch: run.head_branch,
        },
        mode: mode.to_owned(),
        mode_proof: mode_proof.map(str::to_owned),
        admission_state: admission_state.to_owned(),
        admitted_head,
        ingest_outcome: request.ingest_outcome.to_owned(),
        certify_outcome: request.certify_outcome.to_owned(),
        receipt: receipt.map(|(digest, receipt)| (digest, receipt.state)),
    };
    source.to_canonical().map_err(|error| refuse(format!("{}: {error}", IngestionSource::KIND)))?;
    Ok(source)
}
