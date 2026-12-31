//! Finding the admitted attempts a failure report reads (plan Rule 7).
//!
//! Discovery starts at the pinned tip's admitted-commit index
//! (`rb/runs/by-head/<tip>/`), whose finished attempts supply the plans.
//! Each plan's coverage anchor for a report environment bounds how far back
//! earlier attempts are read:
//!
//! - **incremental** (a recorded boundary commit): every commit reachable from
//!   the tip that is not an ancestor of the boundary, plus the boundary
//!   itself, has its own index prefix listed;
//! - **full recovery** (no boundary): the whole sparse `by-head/` index is
//!   listed once and only entries whose head is a verified ancestor of the
//!   tip are kept.
//!
//! Every listing is kept with the versions it returned, empty ones included,
//! so the caller can recheck it. A listing or read that fails, an unfinished
//! or invalid attempt, a walk that exceeds [`MAX_WALK_COMMITS`], or history
//! Git cannot answer makes discovery incomplete; it never shrinks into a
//! smaller "complete" answer.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::canonical::{Json, load_strict};
use crate::git_inputs::{GitObjects, ObjectId};
use crate::keys::Keys;
use crate::qualification::{PLAN_SIZE_LIMIT, Plan};
use crate::retention::scan::list_all;
use crate::run_records::storage::{StoredAttempt, read_attempt};
use crate::storage::{ETag, ObjectKey, ObjectStore};

use super::model::{EvidenceCitation, ReportEnvironment, RunEvent};

/// The most commits an incremental ancestry walk visits before discovery is
/// declared incomplete. A post-merge boundary is normally a handful of
/// commits behind the tip; a walk this long means the boundary is wrong or
/// history is being read past a very old anchor.
pub const MAX_WALK_COMMITS: usize = 512;

/// One prefix listing and every object it returned with its version. An
/// empty `objects` is a verified empty prefix, which is distinct from a
/// listing that could not be completed (that is never recorded here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsultedListing {
    pub prefix: ObjectKey,
    pub objects: Vec<(ObjectKey, ETag)>,
}

/// One attempt read under an admitted commit's index.
#[derive(Debug, Clone)]
pub(crate) struct Attempt {
    pub head: ObjectId,
    pub run_id: u64,
    pub attempt: u64,
    pub stored: StoredAttempt,
}

/// A validated plan of a finished attempt at the tip.
#[derive(Debug, Clone)]
pub(crate) struct TipPlan {
    pub run_id: u64,
    pub attempt: u64,
    pub digest: String,
    pub plan: Plan,
    pub json: Json,
}

/// A plan's coverage-anchor row for one environment, as reconciliation
/// reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AnchorRow {
    /// The recorded boundary commit; `None` for full recovery.
    pub boundary: Option<ObjectId>,
    pub required: Vec<(String, String)>,
    pub inherited: Vec<(String, String)>,
}

impl AnchorRow {
    /// The plan's one `coverage_anchors` row for `environment`.
    ///
    /// # Errors
    ///
    /// A located reason when the plan carries no or several rows, or a row
    /// field has the wrong shape; nothing of such a row is used.
    pub(crate) fn of(plan: &Json, environment: &str) -> Result<Self, String> {
        let located = |detail: &str| format!("coverage_anchors[{environment}]: {detail}");
        let rows: Vec<_> = plan
            .as_object()
            .and_then(|root| root.get("coverage_anchors"))
            .and_then(Json::as_array)
            .ok_or_else(|| "the plan has no /coverage_anchors list".to_owned())?
            .iter()
            .filter(|row| row.as_object().and_then(|row| row.get("environment")).and_then(Json::as_str) == Some(environment))
            .collect();
        let [row] = rows.as_slice() else {
            return Err(located(&format!("the plan carries {} rows; exactly one is required", rows.len())));
        };
        let row = row.as_object().ok_or_else(|| located("the row is not an object"))?;
        let boundary = match (row.get("mode").and_then(Json::as_str), row.get("anchor")) {
            (Some("full"), _) => None,
            (Some("incremental"), Some(anchor)) => match anchor.as_str().map(|text| ObjectId(text.to_owned())) {
                Some(id) if id.to_raw().is_some() => Some(id),
                _ => return Err(located("/anchor of an incremental row must be a 40-digit commit ID")),
            },
            (Some("incremental"), None) => return Err(located("an incremental row has no /anchor")),
            _ => return Err(located("/mode must be full or incremental")),
        };
        let cells = |name: &str| -> Result<Vec<(String, String)>, String> {
            let list = row.get(name).and_then(Json::as_array).ok_or_else(|| located(&format!("/{name} must be a list")))?;
            list.iter()
                .enumerate()
                .map(|(index, cell)| {
                    let cell = cell.as_object();
                    let field = |field: &str| cell.and_then(|cell| cell.get(field)).and_then(Json::as_str).filter(|text| !text.is_empty());
                    match (field("package"), field("gate")) {
                        (Some(package), Some(gate)) => Ok((package.to_owned(), gate.to_owned())),
                        _ => Err(located(&format!("/{name}/{index} needs a package and a gate"))),
                    }
                })
                .collect()
        };
        Ok(Self { boundary, required: cells("required_cells")?, inherited: cells("inherited_cells")? })
    }
}

/// Everything one discovery pass found.
#[derive(Debug, Clone, Default)]
pub(crate) struct Discovery {
    /// Attempts admitted at the tip, then earlier ones, each once.
    pub attempts: Vec<Attempt>,
    pub plans: Vec<TipPlan>,
    pub listings: Vec<ConsultedListing>,
    pub events: Vec<RunEvent>,
    pub complete: bool,
    /// The events that made discovery incomplete, a subset of `events`.
    pub interruptions: Vec<RunEvent>,
}

impl Discovery {
    fn incomplete(&mut self, subject: &str, detail: String, source: Option<EvidenceCitation>) {
        self.complete = false;
        let event = RunEvent { subject: subject.to_owned(), detail, source };
        self.interruptions.push(event.clone());
        self.events.push(event);
    }
}

/// Lists `prefix` completely with every object's version.
pub(crate) async fn listing(store: &dyn ObjectStore, prefix: &ObjectKey) -> Result<ConsultedListing, String> {
    let mut objects: Vec<(ObjectKey, ETag)> =
        list_all(store, prefix).await.map_err(|error| format!("{}: {error}", prefix.0))?.into_iter().map(|meta| (meta.key, meta.etag)).collect();
    objects.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(ConsultedListing { prefix: prefix.clone(), objects })
}

/// Lists every recorded listing again; `Ok(false)` when any changed.
pub(crate) async fn unchanged(store: &dyn ObjectStore, listings: &[ConsultedListing]) -> Result<bool, String> {
    for recorded in listings {
        if listing(store, &recorded.prefix).await? != *recorded {
            return Ok(false);
        }
    }
    Ok(true)
}

fn citation(keys: &Keys, run_id: u64, attempt: u64, head: &ObjectId) -> EvidenceCitation {
    EvidenceCitation {
        run_id: Some(run_id),
        attempt: Some(attempt),
        commit: Some(head.clone()),
        key: keys.run_index_prefix(Some(head)).ok().map(|prefix| format!("{}{run_id}/{attempt}/", prefix.0)),
        ..EvidenceCitation::default()
    }
}

/// Runs discovery for `tip` and the report `environments`.
pub(crate) async fn discover(
    store: &dyn ObjectStore,
    git: &dyn GitObjects,
    keys: &Keys,
    tip: &ObjectId,
    environments: &[ReportEnvironment],
) -> Discovery {
    let mut found = Discovery { complete: true, ..Discovery::default() };
    let tip_prefix = match keys.run_index_prefix(Some(tip)) {
        Ok(prefix) => prefix,
        Err(error) => {
            found.incomplete("discovery", error.to_string(), None);
            return found;
        }
    };
    let entries = match listing(store, &tip_prefix).await {
        Ok(listed) => {
            let entries = index_entries(keys, &listed, Some(tip), &mut found);
            found.listings.push(listed);
            entries
        }
        Err(reason) => {
            found.incomplete("discovery", format!("the tip's admitted-commit index could not be listed: {reason}"), None);
            return found;
        }
    };
    for (head, run_id, attempt) in entries {
        read_one(store, keys, &head, run_id, attempt, true, &mut found).await;
    }
    if found.plans.is_empty() {
        return found;
    }

    // The ancestry each plan's anchor bounds.
    let mut boundaries = BTreeSet::new();
    let mut full = false;
    for plan in &found.plans {
        for environment in environments {
            match AnchorRow::of(&plan.json, environment.environment()) {
                Ok(AnchorRow { boundary: Some(boundary), .. }) => {
                    boundaries.insert(boundary);
                }
                Ok(AnchorRow { boundary: None, .. }) => full = true,
                // The obligation side reports the row; history is read in full.
                Err(_) => full = true,
            }
        }
    }
    let mut earlier: BTreeSet<(ObjectId, u64, u64)> = BTreeSet::new();
    let mut commits: BTreeSet<ObjectId> = BTreeSet::new();
    for boundary in &boundaries {
        match walk(git, tip, boundary).await {
            Ok(walked) => commits.extend(walked),
            Err(reason) => found.incomplete("discovery", reason, None),
        }
    }
    commits.remove(tip);
    for commit in &commits {
        let Ok(prefix) = keys.run_index_prefix(Some(commit)) else { continue };
        match listing(store, &prefix).await {
            Ok(listed) => {
                earlier.extend(index_entries(keys, &listed, Some(commit), &mut found));
                found.listings.push(listed);
            }
            Err(reason) => found.incomplete("discovery", format!("an earlier admitted-commit index could not be listed: {reason}"), None),
        }
    }
    if full {
        match keys.run_index_prefix(None) {
            Ok(root) => match listing(store, &root).await {
                Ok(listed) => {
                    let mut ancestry: BTreeMap<ObjectId, Option<bool>> = BTreeMap::new();
                    for (head, run_id, attempt) in index_entries(keys, &listed, None, &mut found) {
                        if head == *tip {
                            continue;
                        }
                        let verdict = match ancestry.get(&head) {
                            Some(verdict) => *verdict,
                            None => {
                                let verdict = git.is_ancestor(&head, tip).await.unwrap_or(None);
                                ancestry.insert(head.clone(), verdict);
                                if verdict.is_none() {
                                    found.incomplete(
                                        "discovery",
                                        format!("Git cannot tell whether admitted head {} is an ancestor of the tip", head.0),
                                        None,
                                    );
                                }
                                verdict
                            }
                        };
                        if verdict == Some(true) {
                            earlier.insert((head, run_id, attempt));
                        }
                    }
                    found.listings.push(listed);
                }
                Err(reason) => found.incomplete("discovery", format!("the admitted-commit index could not be listed: {reason}"), None),
            },
            Err(error) => found.incomplete("discovery", error.to_string(), None),
        }
    }
    for (head, run_id, attempt) in earlier {
        read_one(store, keys, &head, run_id, attempt, false, &mut found).await;
    }
    found
}

/// The `(head, run, attempt)` entries of a listing. A key that is not an
/// index entry this client writes, or (with `head`) names another head,
/// makes discovery incomplete.
fn index_entries(keys: &Keys, listed: &ConsultedListing, head: Option<&ObjectId>, found: &mut Discovery) -> BTreeSet<(ObjectId, u64, u64)> {
    let mut entries = BTreeSet::new();
    for (key, _) in &listed.objects {
        match keys.parse_run_index(key) {
            Some((listed_head, run_id, attempt, _)) if head.is_none_or(|head| *head == listed_head) => {
                entries.insert((listed_head, run_id, attempt));
            }
            _ => found.incomplete("discovery", format!("{} is not an admitted-commit index entry", key.0), None),
        }
    }
    entries
}

async fn read_one(store: &dyn ObjectStore, keys: &Keys, head: &ObjectId, run_id: u64, attempt: u64, at_tip: bool, found: &mut Discovery) {
    let source = Some(citation(keys, run_id, attempt, head));
    let subject = format!("run {run_id} attempt {attempt}");
    let stored = match read_attempt(store, keys, head, run_id, attempt).await {
        Ok(stored) => stored,
        Err(error) => {
            found.incomplete(&subject, format!("its run records could not be read: {error}"), source);
            return;
        }
    };
    match &stored {
        StoredAttempt::Absent => {
            found.incomplete(&subject, "it was listed, but neither index entry could be read".to_owned(), source);
        }
        StoredAttempt::Invalid(problems) => {
            found.incomplete(&subject, format!("its stored run records do not verify: {}", problems.join("; ")), source);
        }
        StoredAttempt::Unfinished(unfinished) => {
            found.incomplete(&subject, format!("ingestion did not finish its record set: {}", unfinished.problems.join("; ")), source);
        }
        StoredAttempt::Finished(finished) => match (&finished.plan, &finished.manifest.plan_sha256) {
            (Some(bytes), Some(digest)) if at_tip => {
                let source_name = format!("plan {digest}");
                match (Plan::from_bytes(bytes, &source_name), load_strict(bytes, PLAN_SIZE_LIMIT)) {
                    (Ok(plan), Ok(json)) => {
                        found.plans.push(TipPlan { run_id, attempt, digest: digest.clone(), plan, json });
                    }
                    (Err(error), _) => found.incomplete(&subject, format!("its plan does not validate: {error}"), source),
                    (_, Err(problem)) => found.incomplete(&subject, format!("its plan does not load: {problem}"), source),
                }
            }
            (None, _) => {
                let reason = finished.manifest.plan_unavailable_reason.as_deref().unwrap_or("no reason recorded");
                found.events.push(RunEvent {
                    subject,
                    detail: format!("the attempt ended before planning ({reason}); it proves no coverage"),
                    source,
                });
            }
            _ => {}
        },
    }
    found.attempts.push(Attempt { head: head.clone(), run_id, attempt, stored });
}

/// The commits reachable from `tip` that are not ancestors of `boundary`,
/// plus `boundary` itself.
///
/// # Errors
///
/// Why the walk could not be completed: the boundary is not a verified
/// ancestor of the tip, history is unavailable, or the walk exceeded
/// [`MAX_WALK_COMMITS`].
pub(crate) async fn walk(git: &dyn GitObjects, tip: &ObjectId, boundary: &ObjectId) -> Result<Vec<ObjectId>, String> {
    match git.is_ancestor(boundary, tip).await {
        Ok(Some(true)) => {}
        Ok(Some(false)) => return Err(format!("the coverage boundary {} is not an ancestor of the tip {}", boundary.0, tip.0)),
        Ok(None) | Err(_) => return Err(format!("Git cannot tell whether the coverage boundary {} is an ancestor of the tip", boundary.0)),
    }
    let mut seen = BTreeSet::from([tip.clone()]);
    let mut queue = VecDeque::from([tip.clone()]);
    let mut walked = Vec::new();
    while let Some(commit) = queue.pop_front() {
        if walked.len() >= MAX_WALK_COMMITS {
            return Err(format!("more than {MAX_WALK_COMMITS} commits lie between the tip and the coverage boundary {}", boundary.0));
        }
        if commit == *boundary {
            walked.push(commit);
            continue;
        }
        match git.is_ancestor(&commit, boundary).await {
            Ok(Some(true)) => continue,
            Ok(Some(false)) => {}
            Ok(None) | Err(_) => return Err(format!("Git cannot tell whether {} is an ancestor of the coverage boundary", commit.0)),
        }
        let parents = match git.commit_parents(&commit).await {
            Ok(Some(parents)) => parents,
            Ok(None) | Err(_) => return Err(format!("the history of {} is not available", commit.0)),
        };
        walked.push(commit);
        for parent in parents {
            if seen.insert(parent.clone()) {
                queue.push_back(parent);
            }
        }
    }
    Ok(walked)
}
