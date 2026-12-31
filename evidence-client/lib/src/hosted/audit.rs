//! Durable admission and outcome reports of verified CI attempts.

use std::collections::BTreeMap;

use bytes::Bytes;

use crate::canonical::{Json, Object, canonical};
use crate::contracts::{CONTROL_DOCUMENT_LIMIT, ENVIRONMENTS};
use crate::error::EvidenceError;
use crate::keys::{Keys, RepositoryContext};
use crate::retention::scan::put_content_named;
use crate::storage::{ObjectKey, ObjectStore};

use super::Collected;

/// Record admission and producer outcomes even when no report was uploaded.
/// A replay can add details without overwriting earlier receipts.
pub async fn record_audit(
    store: &dyn ObjectStore, context: &RepositoryContext, collected: &Collected,
    jobs: &[Json], outcome: &Object,
) -> Result<ObjectKey, EvidenceError> {
    if collected.run.repository_id != context.repository_id {
        return Err(EvidenceError::InvalidInput("hosted audit names another repository".to_owned()));
    }
    let mut environments: BTreeMap<&str, Vec<Json>> = BTreeMap::new();
    for cell in collected.plan.iter().flat_map(|plan| plan.cells()) {
        environments.entry(&cell.cell.environment).or_default();
    }
    for job in jobs {
        if let Some(environment) = job.as_object().and_then(|job| job.get("name")).and_then(Json::as_str)
            .and_then(job_environment)
        {
            environments.entry(environment).or_default().push(job.clone());
        }
    }
    let mut environment_values = Object::new();
    for (name, jobs) in environments {
        environment_values.insert(name, Json::Array(jobs));
    }
    let keys = Keys::new(context);
    let plan_digest = match &collected.plan_bytes {
        Some(plan) => Json::string(&crate::storage::plans::put_plan(store, &keys, plan).await?),
        None => Json::Null,
    };
    let run = &collected.run;
    let mut audit = Object::new();
    audit.insert("kind", "hosted_run_audit")
        .insert("schema_version", Json::uint(1))
        .insert("repository_id", Json::uint(context.repository_id))
        .insert("run_id", Json::uint(run.id))
        .insert("attempt", Json::uint(run.attempt))
        .insert("event", run.event.as_str())
        .insert("triggering_head", run.head_sha.as_str())
        .insert("admitted_head", collected.head.as_str())
        .insert("admitted_tree", collected.tree.0.as_str())
        .insert("plan_present", Json::Bool(collected.plan.is_some()))
        .insert("plan_sha256", plan_digest)
        .insert("environments", environment_values)
        .insert("jobs", Json::Array(jobs.to_vec()))
        .insert("ingestion", outcome.clone());
    let bytes = canonical(&Json::Object(audit));
    let digest = biscuit_hash::sha256_hash_bytes(bytes.as_bytes());
    let prefix = keys.area("runs")?;
    let key = ObjectKey(format!("{}{}/{}/audit/{digest}.json", prefix.0, run.id, run.attempt));
    if bytes.len() > CONTROL_DOCUMENT_LIMIT {
        return Err(EvidenceError::InvalidInput("hosted run audit exceeds the control-document limit".to_owned()));
    }
    put_content_named(store, &key, Bytes::from(bytes), CONTROL_DOCUMENT_LIMIT).await?;
    Ok(key)
}

fn job_environment(name: &str) -> Option<&'static str> {
    ENVIRONMENTS.iter().copied().find(|environment| {
        name.contains(&format!(", {environment}, ")) || name.ends_with(&format!("({environment})"))
    })
}
