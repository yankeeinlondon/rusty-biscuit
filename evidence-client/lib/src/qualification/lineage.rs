//! Retry lineage as the note-era writer recorded it:
//! `scripts/ci/observation_notes.py::{merge_observations, retry_predecessor}`.
//!
//! Lineage is never inferred from arrival order. The one link a merge adds
//! is execution identity: a hosted re-run attempt names the earlier attempt
//! of the same workflow run and cell. Every other retry carries the
//! `retry_of` its producer captured before it executed, which is what
//! [`retry_predecessor`] answers.
//!
//! The R2 path keeps each attempt's collection as it was uploaded, so the
//! same execution identity orders stored attempts at qualification instead:
//! [`HostedRun::reruns`] is the one rule the resolver (behind planning,
//! certification, and release), command resolution, and retention apply.

use std::cmp::Ordering;

use crate::canonical::python::{PyNumber, head};
use crate::canonical::{Json, Object, observation_identity};
use crate::contracts::{FilterKind, Observation};

/// Python `==` over loaded JSON: dicts ignore member order, and numbers
/// compare by value across int, float, and bool (`1 == 1.0 == True`).
fn python_equal(left: &Json, right: &Json) -> bool {
    match (left, right) {
        (Json::Null, Json::Null) => true,
        (Json::String(left), Json::String(right)) => left == right,
        (Json::Bool(_) | Json::Number(_), Json::Bool(_) | Json::Number(_)) => {
            match (PyNumber::of(Some(left)), PyNumber::of(Some(right))) {
                (Some(left), Some(right)) => left.equals(&right),
                _ => false,
            }
        }
        (Json::Array(left), Json::Array(right)) => {
            left.len() == right.len() && left.iter().zip(right).all(|(left, right)| python_equal(left, right))
        }
        (Json::Object(left), Json::Object(right)) => objects_equal(left, right),
        _ => false,
    }
}

fn objects_equal(left: &Object, right: &Object) -> bool {
    left.len() == right.len()
        && left.iter().all(|(key, value)| {
            right
                .iter()
                .find(|(other, _)| *other == key)
                .is_some_and(|(_, other)| python_equal(value, other))
        })
}

fn text<'a>(object: &'a Object, name: &str) -> Option<&'a str> {
    object.get(name).and_then(Json::as_str)
}

fn producer(observation: &Object) -> Option<&Object> {
    observation.get("producer").and_then(Json::as_object)
}

/// The run a hosted producer names: the workflow, run ID, and attempt that
/// hosted ingestion verified against the run it read the evidence from. A
/// public inbox submission can carry none (it refuses a test observation of
/// a `hosted` producer and a command observation of any workflow but the
/// local capture's), so these fields cannot be claimed by a submission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct HostedRun<'a> {
    pub(crate) workflow: &'a str,
    pub(crate) run_id: &'a str,
    pub(crate) attempt: u64,
}

impl<'a> HostedRun<'a> {
    /// The run of a test observation whose producer kind is `hosted`.
    pub(crate) fn of_observation(observation: &'a Observation) -> Option<Self> {
        let producer = observation.producer();
        if text(producer, "kind") != Some("hosted") {
            return None;
        }
        Some(Self {
            workflow: text(producer, "workflow")?,
            run_id: text(producer, "run_id")?,
            attempt: producer.get("attempt").and_then(Json::as_u64)?,
        })
    }

    /// The run of a command observation hosted ingestion built.
    pub(crate) fn of_command(body: &'a crate::contracts::CommandObservationBody) -> Option<Self> {
        (body.run.workflow == crate::hosted::WORKFLOW_PATH).then_some(Self {
            workflow: &body.run.workflow,
            run_id: &body.run.run_id,
            attempt: body.run.attempt,
        })
    }

    /// Whether this is a strictly later attempt of `older`'s workflow run.
    ///
    /// A re-run attempt executes the same run again, so for two observations
    /// of one cell (package, environment, gate, test filter) at one commit
    /// the later attempt supersedes the earlier one, pass or fail. The
    /// caller establishes the shared cell and commit. Different runs, or
    /// equal attempts, stay unordered.
    pub(crate) fn reruns(&self, older: &Self) -> bool {
        (self.workflow, self.run_id) == (older.workflow, older.run_id) && self.attempt > older.attempt
    }
}

/// `producer.get("attempt", 0)` as a number Python can order.
fn attempt(observation: &Object) -> f64 {
    producer(observation)
        .and_then(|producer| PyNumber::of(producer.get("attempt")))
        .and_then(|number| number.to_f64())
        .unwrap_or(0.0)
}

/// `(package, gate, test_filter, filter_kind)` with an absent filter as `""`
/// and an absent kind as the `test-input` it means.
fn cell_identity(observation: &Object) -> (Option<&str>, Option<&str>, &str, &str) {
    let cell = observation.get("cell").and_then(Json::as_object);
    (
        cell.and_then(|cell| text(cell, "package")),
        cell.and_then(|cell| text(cell, "gate")),
        cell.and_then(|cell| text(cell, "test_filter")).unwrap_or(""),
        cell.and_then(|cell| text(cell, "filter_kind")).unwrap_or(FilterKind::TestInput.as_str()),
    )
}

fn same_run(left: &Object, right: &Object) -> bool {
    let strip = |object: &Object| object.without("observation_id").without("retry_of");
    objects_equal(&strip(left), &strip(right))
}

fn optional_equal(left: Option<&Json>, right: Option<&Json>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => python_equal(left, right),
        _ => false,
    }
}

fn hosted_predecessor<'a>(observation: &Object, merged: &'a [Object]) -> Option<&'a str> {
    let own = producer(observation)?;
    if text(own, "kind") != Some("hosted") {
        return None;
    }
    let cell = cell_identity(observation);
    merged
        .iter()
        .filter(|other| {
            let Some(theirs) = producer(other) else {
                return false;
            };
            text(theirs, "kind") == Some("hosted")
                && cell_identity(other) == cell
                && optional_equal(theirs.get("workflow"), own.get("workflow"))
                && optional_equal(theirs.get("run_id"), own.get("run_id"))
                && attempt(other) < attempt(observation)
        })
        .max_by(|left, right| {
            attempt(left)
                .partial_cmp(&attempt(right))
                .unwrap_or(Ordering::Equal)
                .then_with(|| text(left, "observation_id").cmp(&text(right, "observation_id")))
        })
        .and_then(|found| text(found, "observation_id"))
}

/// `observation` re-identified as the retry of `predecessor`.
pub(crate) fn with_retry_of(observation: &Object, predecessor: &str) -> Object {
    let mut body = observation.without("observation_id");
    body.insert("retry_of", Json::string(predecessor));
    let mut identified = Object::new();
    identified.insert("observation_id", Json::string(&observation_identity(&body)));
    for (key, value) in body.iter() {
        identified.insert(&key.to_string_lossy(), value.clone());
    }
    identified
}

/// The union of two observation lists, sorted by ID.
///
/// The same ID twice is one entry; a republication identical apart from
/// its ID and retry link is dropped; a hosted re-run attempt without its
/// own `retry_of` is linked to the highest earlier attempt of its run and
/// cell (which gives it a new ID).
///
/// # Errors
///
/// `observation <id12> exists with different content` when one ID names two
/// different observations.
pub fn merge_observations(existing: &[Object], new: &[Object]) -> Result<Vec<Object>, String> {
    let mut merged: Vec<Object> = Vec::new();
    for observation in existing {
        let id = text(observation, "observation_id");
        match merged.iter_mut().find(|known| text(known, "observation_id") == id) {
            Some(known) => *known = observation.clone(),
            None => merged.push(observation.clone()),
        }
    }
    let mut ordered: Vec<&Object> = new.iter().collect();
    ordered.sort_by(|left, right| attempt(left).partial_cmp(&attempt(right)).unwrap_or(Ordering::Equal));
    for observation in ordered {
        let id = text(observation, "observation_id");
        if let Some(known) = merged.iter().find(|known| text(known, "observation_id") == id) {
            if !objects_equal(known, observation) {
                return Err(format!(
                    "observation {} exists with different content",
                    head(id.unwrap_or_default(), 12)
                ));
            }
            continue;
        }
        if merged.iter().any(|other| same_run(observation, other)) {
            continue;
        }
        let mut observation = observation.clone();
        if !observation.contains("retry_of")
            && let Some(predecessor) = hosted_predecessor(&observation, &merged).map(str::to_owned)
        {
            observation = with_retry_of(&observation, &predecessor);
        }
        let id = text(&observation, "observation_id").map(str::to_owned);
        match merged
            .iter_mut()
            .find(|known| text(known, "observation_id").map(str::to_owned) == id)
        {
            Some(known) => *known = observation,
            None => merged.push(observation),
        }
    }
    merged.sort_by(|left, right| text(left, "observation_id").cmp(&text(right, "observation_id")));
    Ok(merged)
}

/// The observation a run of `{package, gate}` starting now retries: the
/// cell's one unsuperseded whole-tier observation in its collection, or
/// `None` when there are none or several (which are themselves unordered).
pub fn retry_predecessor(observations: &[Observation], package: &str, gate: &str) -> Option<String> {
    let peers: Vec<&Observation> = observations
        .iter()
        .filter(|observation| {
            observation.package() == package
                && observation.gate() == gate
                && observation
                    .cell()
                    .get("test_filter")
                    .and_then(Json::as_json_string)
                    .is_none_or(|filter| filter.is_empty())
        })
        .collect();
    let retried: Vec<Option<&str>> = peers.iter().map(|observation| observation.retry_of()).collect();
    let heads: Vec<&str> = peers
        .iter()
        .map(|observation| observation.id())
        .filter(|id| !retried.contains(&Some(*id)))
        .collect();
    match heads.as_slice() {
        [only] => Some((*only).to_owned()),
        _ => None,
    }
}
