//! Historical schedule-only recovery context. This does not certify cells.

use std::collections::BTreeSet;

use crate::canonical::Json;
use crate::error::EvidenceError;
use crate::git_inputs::{GitObjects, ObjectId};
use crate::hosted::{ArtifactFacts, RunArtifacts, RunFacts, list_artifacts};
use crate::keys::RepositoryContext;
use crate::actions_api::ActionsApi;

use super::{EnvironmentPolicy, JOBS_MAX_PAGES, JOBS_PAGE_SIZE, WORKFLOW_PATH, legacy_audits_passed};

/// The environment table a historical run is read against, at that run's
/// own revision.
pub const ENVIRONMENTS_PATH: &str = ".github/ci/environments.json";

/// Historical run whose own policy and audits can explain its scope.
#[derive(Debug)]
pub struct HistoricalAnchor {
    pub head: ObjectId,
    pub run_id: u64,
    pub environments: Vec<String>,
}

/// Search bounded schedule history. Any certification artifact for one of
/// the run's scheduled environments rules out the legacy audit path.
pub async fn historical_anchors(
    api: &dyn ActionsApi, artifacts: &dyn RunArtifacts, git: &dyn GitObjects,
    repository: &RepositoryContext, head: &ObjectId,
) -> Result<Vec<HistoricalAnchor>, EvidenceError> {
    let mut found = Vec::new();
    let mut seen = BTreeSet::new();
    let mut credited = BTreeSet::new();
    for page in 1..=JOBS_MAX_PAGES {
        let endpoint = format!("repos/{}/actions/workflows/ci.yml/runs?event=schedule&branch=main&status=success&per_page={JOBS_PAGE_SIZE}&page={page}", repository.full_name);
        let listing = api.get(&endpoint).await?;
        let runs = listing.as_object().and_then(|root| root.get("workflow_runs")).and_then(Json::as_array)
            .ok_or_else(|| EvidenceError::Malformed { key: endpoint.clone(), reason: "/workflow_runs must be a list".to_owned() })?;
        for (index, item) in runs.iter().enumerate() {
            let location = format!("{endpoint} /workflow_runs/{index}");
            let run = RunFacts::parse(item, &location).map_err(EvidenceError::InvalidInput)?;
            if !seen.insert(run.id) {
                return Err(EvidenceError::Unavailable("historical run pagination repeated a run".to_owned()));
            }
            if run.path != WORKFLOW_PATH || run.event != "schedule" || run.status != "completed"
                || run.head_branch != "main" || run.repository_id != repository.repository_id
                || run.head_repository_id != repository.repository_id
                || item.as_object().and_then(|run| run.get("conclusion")).and_then(Json::as_str) != Some("success")
            {
                continue;
            }
            let revision = ObjectId(run.head_sha);
            if revision.to_raw().is_none() || git.is_ancestor(&revision, head).await? != Some(true) {
                continue;
            }
            let Some(entry) = git.tree_entry(&revision, ENVIRONMENTS_PATH).await? else {
                continue;
            };
            if !entry.mode.starts_with("100") {
                continue;
            }
            let Some(bytes) = git.blob(&entry.id).await? else { continue };
            let then = EnvironmentPolicy::table(&bytes, &format!("{}:{ENVIRONMENTS_PATH}", revision.0))?;
            let scheduled: Vec<_> = then.into_iter().filter(EnvironmentPolicy::is_scheduled).map(|row| row.name).collect();
            let artifact_list = list_artifacts(artifacts, run.id).await.map_err(EvidenceError::Unavailable)?;
            if artifact_list.iter().any(|artifact| has_certification(artifact, &scheduled))
                || !legacy_audits_passed(api, &repository.full_name, run.id).await?
            {
                continue;
            }
            let environments: Vec<_> = scheduled.into_iter().filter(|name| credited.insert(name.clone())).collect();
            if !environments.is_empty() {
                found.push(HistoricalAnchor { head: revision, run_id: run.id, environments });
            }
        }
        if runs.len() < JOBS_PAGE_SIZE {
            return Ok(found);
        }
    }
    Err(EvidenceError::Unavailable("historical schedule pagination is incomplete".to_owned()))
}

fn has_certification(artifact: &ArtifactFacts, environments: &[String]) -> bool {
    environments.iter().any(|environment| {
        artifact.name.strip_prefix("ci-coverage-v")
            .and_then(|rest| rest.split_once('-'))
            .is_some_and(|(_, rest)| rest.starts_with(&format!("{environment}-")))
    })
}
