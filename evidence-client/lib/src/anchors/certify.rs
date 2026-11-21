//! What one environment of a finished run certifies: a port of
//! `reuse_validation.py::{certification_document, count_audits, run_jobs,
//! certify}` and `schema.{policy_digest, certification_name}`.

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{Json, Object, canonical, identity, load_strict};
use crate::contracts::{CERTIFICATION_SCHEMA_VERSION, Certification, ContractCell, ENVIRONMENTS, EVENTS};
use crate::error::EvidenceError;
use crate::qualification::{PLAN_SIZE_LIMIT, Plan};
use crate::reuse::ActionsApi;

/// The workflow every certification names (`reuse_validation.WORKFLOW_PATH`).
pub const WORKFLOW_PATH: &str = ".github/workflows/ci.yml";
/// `schema.COVERAGE_POLICY_VERSION`: a certification below this earns no
/// anchor.
pub const COVERAGE_POLICY_VERSION: u64 = 1;
/// Main pushes and re-checks certify coverage. Historical scheduled runs
/// remain readable for recovery.
pub const CERTIFICATION_EVENTS: &[&str] = &["push", "schedule", "workflow_dispatch"];
/// Jobs read per page when a run's audits are counted.
pub const JOBS_PAGE_SIZE: usize = 100;
/// Pages read before a run's job list is too long to prove complete.
pub const JOBS_MAX_PAGES: usize = 6;

/// One row of `.github/ci/environments.json` as far as coverage policy reads
/// it: the name and the events that schedule it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvironmentPolicy {
    pub name: String,
    /// The scheduling events; empty means every event, as an absent or
    /// empty `events` does in the table.
    pub events: Vec<String>,
}

impl EnvironmentPolicy {
    pub fn new(name: &str, events: &[&str]) -> Self {
        Self { name: name.to_owned(), events: events.iter().map(|event| (*event).to_owned()).collect() }
    }

    fn effective_events(&self) -> Vec<String> {
        let mut events = if self.events.is_empty() {
            EVENTS.iter().map(|event| (*event).to_owned()).collect()
        } else {
            self.events.clone()
        };
        events.sort();
        events
    }

    /// Whether a `schedule` event plans cells for this environment.
    pub fn is_scheduled(&self) -> bool {
        self.plans_for("schedule")
    }

    /// Whether `event` plans cells for this environment.
    pub fn plans_for(&self, event: &str) -> bool {
        self.effective_events().iter().any(|scheduled| scheduled == event)
    }

    /// The rows of an `environments.json` document (`source` names it in
    /// errors), in table order. Only `name` and `events` are read: a missing
    /// or empty `events` means every event, as in the table.
    ///
    /// # Errors
    ///
    /// `InvalidInput` unless the document is an object whose `environments`
    /// is a list of objects, each with a known, unique `name` and an absent,
    /// `null`, or string-list `events` naming known events.
    pub fn table(bytes: &[u8], source: &str) -> Result<Vec<Self>, EvidenceError> {
        let invalid = |detail: String| EvidenceError::InvalidInput(format!("{source}: {detail}"));
        let value = load_strict(bytes, PLAN_SIZE_LIMIT).map_err(|problem| invalid(problem.to_string()))?;
        let rows = value
            .as_object()
            .and_then(|root| root.get("environments"))
            .and_then(Json::as_array)
            .ok_or_else(|| invalid("/environments must be a list".to_owned()))?;
        let mut seen = BTreeSet::new();
        let mut table = Vec::with_capacity(rows.len());
        for (index, row) in rows.iter().enumerate() {
            let row = row.as_object().ok_or_else(|| invalid(format!("/environments/{index} must be an object")))?;
            let name = row
                .get("name")
                .and_then(Json::as_str)
                .filter(|name| ENVIRONMENTS.contains(name))
                .ok_or_else(|| invalid(format!("/environments/{index}/name must be a known environment")))?;
            if !seen.insert(name.to_owned()) {
                return Err(invalid(format!("/environments/{index}/name repeats {name}")));
            }
            let events = match row.get("events") {
                None | Some(Json::Null) => Vec::new(),
                Some(events) => events
                    .as_array()
                    .ok_or_else(|| invalid(format!("/environments/{index}/events must be a list")))?
                    .iter()
                    .map(|event| {
                        event
                            .as_str()
                            .filter(|event| EVENTS.contains(event))
                            .map(str::to_owned)
                            .ok_or_else(|| invalid(format!("/environments/{index}/events holds an unknown event")))
                    })
                    .collect::<Result<_, _>>()?,
            };
            table.push(Self { name: name.to_owned(), events });
        }
        Ok(table)
    }

    /// `schema.policy_digest`: the identity of the name and the sorted
    /// scheduling events. Capabilities and runners are not part of it, so
    /// they can change without invalidating a certification.
    pub fn digest(&self) -> String {
        let mut object = Object::new();
        object.insert("name", Json::string(&self.name)).insert(
            "events",
            Json::Array(self.effective_events().iter().map(|event| Json::string(event)).collect()),
        );
        identity(&canonical(&Json::Object(object)))
    }
}

/// The run a certification describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFacts {
    pub run_id: u64,
    pub attempt: u64,
    pub head: String,
    pub tree: String,
}

fn invalid(detail: impl Into<String>) -> EvidenceError {
    EvidenceError::InvalidInput(detail.into())
}

/// Python truthiness of an optional member.
fn truthy(value: Option<&Json>) -> bool {
    match value {
        None | Some(Json::Null) | Some(Json::Bool(false)) => false,
        Some(Json::Bool(true)) => true,
        Some(Json::String(text)) => !text.is_empty(),
        Some(Json::Number(number)) => number.as_f64() != 0.0,
        Some(Json::Array(items)) => !items.is_empty(),
        Some(Json::Object(object)) => !object.is_empty(),
    }
}

fn member<'a>(object: &'a Object, name: &str, what: &str) -> Result<&'a Json, EvidenceError> {
    object.get(name).ok_or_else(|| invalid(format!("{what} has no '{name}'")))
}

fn text<'a>(object: &'a Object, name: &str, what: &str) -> Result<&'a str, EvidenceError> {
    member(object, name, what)?.as_str().ok_or_else(|| invalid(format!("{what} '{name}' is not a string")))
}

fn objects<'a>(value: &'a Json, what: &str) -> Result<Vec<&'a Object>, EvidenceError> {
    value
        .as_array()
        .ok_or_else(|| invalid(format!("{what} is not a list")))?
        .iter()
        .map(|item| item.as_object().ok_or_else(|| invalid(format!("{what} holds a non-object"))))
        .collect()
}

fn pair(object: &Object, what: &str) -> Result<(String, String), EvidenceError> {
    Ok((text(object, "package", what)?.to_owned(), text(object, "gate", what)?.to_owned()))
}

/// [`certification_document_for`] a `schedule` run, as the frozen
/// verifier wrote every certification.
///
/// # Errors
///
/// As [`certification_document_for`].
pub fn certification_document(
    plan: &Json,
    environment: &str,
    run: &RunFacts,
    table: &[EnvironmentPolicy],
    audits: (u64, u64),
    gate_passed: bool,
) -> Result<Json, EvidenceError> {
    certification_document_for(plan, environment, run, "schedule", table, audits, gate_passed)
}

/// The certification `environment` of a finished `event` run earns, as
/// `reuse_validation.certification_document` builds it.
///
/// `covered_cells` is what the environment is proven for after this run:
/// the cells it executed or reused plus the cells its anchor covered and
/// this plan did not reselect, each with the contract the plan's anchor
/// requires of it. Accepted gaps are counted but cover nothing. A reopened
/// cell is covered only as this run executed it.
///
/// # Errors
///
/// `InvalidInput` for an `event` outside [`CERTIFICATION_EVENTS`]; with the
/// Python's message when the plan carries no anchor
/// for `environment`, the environment is not in `table`, a covered cell has
/// no whole-cell contract (none recorded, or narrowed by a `test_filter`),
/// or the anchor both inherits and reopens a cell; and for a plan missing a
/// field the Python reads.
pub fn certification_document_for(
    plan: &Json,
    environment: &str,
    run: &RunFacts,
    event: &str,
    table: &[EnvironmentPolicy],
    audits: (u64, u64),
    gate_passed: bool,
) -> Result<Json, EvidenceError> {
    if !CERTIFICATION_EVENTS.contains(&event) {
        return Err(invalid(format!(
            "a {event} run cannot certify coverage; only {} runs do",
            CERTIFICATION_EVENTS.join(" and ")
        )));
    }
    let root = plan.as_object().ok_or_else(|| invalid("the plan is not an object"))?;
    let anchors = match root.get("coverage_anchors") {
        Some(value) if truthy(Some(value)) => objects(value, "coverage_anchors")?,
        _ => Vec::new(),
    };
    let mut mine = None;
    for anchor in &anchors {
        if text(anchor, "environment", "a coverage anchor")? == environment {
            mine = Some(*anchor);
            break;
        }
    }
    let mine = mine.ok_or_else(|| invalid(format!("the plan carries no coverage anchor for {environment}")))?;
    let record = table
        .iter()
        .find(|entry| entry.name == environment)
        .ok_or_else(|| invalid(format!("environment '{environment}' is not in the table")))?;
    let mut contracts = BTreeMap::new();
    for cell in objects(member(mine, "required_cells", "the anchor")?, "required_cells")? {
        contracts.insert(pair(cell, "a required cell")?, text(cell, "contract", "a required cell")?.to_owned());
    }
    let contracted = |package: &str, gate: &str, narrowed: bool| -> Result<ContractCell, EvidenceError> {
        match contracts.get(&(package.to_owned(), gate.to_owned())) {
            Some(contract) if !narrowed => Ok(ContractCell {
                package: package.to_owned(),
                gate: gate.to_owned(),
                contract: contract.clone(),
            }),
            _ => Err(invalid(format!(
                "{package}/{gate} on {environment} has no whole-cell coverage contract in the plan; it cannot be certified as covered"
            ))),
        }
    };
    let mut known_failure = false;
    let (mut executing, mut reused, mut gaps) = (Vec::new(), Vec::new(), 0_u64);
    for cell in objects(member(root, "cells", "the plan")?, "cells")? {
        if text(cell, "environment", "a plan cell")? != environment {
            continue;
        }
        let narrowed = truthy(cell.get("test_filter"));
        let (package, gate) = pair(cell, "a plan cell")?;
        let state = text(cell, "state", "a plan cell")?;
        if state == "known-failure" {
            known_failure = true;
        } else if state == "accepted-gap" {
            gaps += 1;
        } else if text(cell, "execution", "a plan cell")? == "execute" {
            executing.push(contracted(&package, &gate, narrowed)?);
        } else if state == "reused" {
            reused.push(contracted(&package, &gate, narrowed)?);
        }
    }
    let reopened = objects(member(mine, "reopened_cells", "the anchor")?, "reopened_cells")?
        .into_iter()
        .map(|cell| pair(cell, "a reopened cell"))
        .collect::<Result<Vec<_>, _>>()?;
    let inherited_cells = objects(member(mine, "inherited_cells", "the anchor")?, "inherited_cells")?;
    let mut inherited = Vec::new();
    for cell in &inherited_cells {
        if reopened.contains(&pair(cell, "an inherited cell")?) {
            return Err(invalid(format!(
                "the plan both inherits and reopens a cell on {environment}; a reopened cell is covered only by this run's own result"
            )));
        }
    }
    for cell in &inherited_cells {
        let (package, gate) = pair(cell, "an inherited cell")?;
        inherited.push(contracted(&package, &gate, false)?);
    }
    let mut covered = BTreeMap::new();
    for cell in executing.iter().chain(&reused).chain(&inherited) {
        covered.insert((cell.package.clone(), cell.gate.clone()), cell.clone());
    }

    let mut sorted_anchors = anchors.clone();
    let mut keyed = Vec::new();
    for anchor in sorted_anchors.drain(..) {
        keyed.push((text(anchor, "environment", "a coverage anchor")?.to_owned(), anchor));
    }
    keyed.sort_by(|left, right| left.0.cmp(&right.0));
    let anchors_used: Vec<Json> =
        keyed.into_iter().map(|(_, anchor)| Json::Object(anchor.without("required_cells"))).collect();
    let (required, passed) = audits;
    let mut counts = Object::new();
    counts
        .insert("executing", Json::uint(executing.len() as u64))
        .insert("reused", Json::uint(reused.len() as u64))
        .insert("accepted_gap", Json::uint(gaps))
        .insert("inherited", Json::uint(inherited_cells.len() as u64));
    let mut audit_counts = Object::new();
    audit_counts.insert("required", Json::uint(required)).insert("passed", Json::uint(passed));
    let mut document = Object::new();
    document
        .insert("schema_version", Json::uint(CERTIFICATION_SCHEMA_VERSION))
        .insert("run_id", Json::uint(run.run_id))
        .insert("attempt", Json::uint(run.attempt))
        .insert("workflow_path", WORKFLOW_PATH)
        .insert("event", event)
        .insert("head", Json::string(&run.head))
        .insert("tree", Json::string(&run.tree))
        .insert("environment", environment)
        .insert("coverage_policy_version", Json::uint(COVERAGE_POLICY_VERSION))
        .insert("environments_digest", Json::string(&record.digest()))
        .insert("plan_identity", Json::string(&identity(&canonical(plan))))
        .insert("anchors_used", Json::Array(anchors_used))
        .insert("certified", Json::Bool(gate_passed && required == passed && !known_failure))
        .insert("cells", counts)
        .insert("covered_cells", Json::Array(covered.values().map(contract_json).collect()))
        .insert("audits", audit_counts);
    Ok(Json::Object(document))
}

pub(crate) fn contract_json(cell: &ContractCell) -> Json {
    let mut object = Object::new();
    object
        .insert("package", Json::string(&cell.package))
        .insert("gate", Json::string(&cell.gate))
        .insert("contract", Json::string(&cell.contract));
    Json::Object(object)
}

/// Whether a job name is an area's audit: `coverage-audit` (historical) or
/// `Check required results`, alone or after a `/ ` prefix.
fn is_audit(name: &str) -> bool {
    ["coverage-audit", "Check required results"].iter().any(|audit| {
        name.strip_suffix(audit).is_some_and(|prefix| prefix.is_empty() || prefix.ends_with("/ "))
    })
}

/// `reuse_validation.count_audits`: `(required, passed)` for a finished
/// run's jobs. Only an audit job that concluded `success` counts, so a
/// skipped or canceled audit leaves the run uncertified.
pub fn count_audits(jobs: &[Json], required: u64) -> (u64, u64) {
    let passed = jobs
        .iter()
        // A job that is not an object cannot be a passed audit; skipping it
        // can only leave the run uncertified.
        .filter_map(Json::as_object)
        .filter(|job| job.get("name").and_then(Json::as_str).is_some_and(is_audit))
        .filter(|job| job.get("conclusion").and_then(Json::as_str) == Some("success"))
        .count();
    (required, passed as u64)
}

/// `schema.certification_name`: the artifact name a certification is
/// uploaded under, `ci-coverage-v1-<environment>-<head>-<digest[..16]>`.
///
/// # Errors
///
/// `InvalidInput` for an unknown environment, a head that is not a full
/// lowercase commit ID, or a digest that is not 16 to 64 lowercase hex
/// digits.
pub fn certification_name(environment: &str, head: &str, digest: &str) -> Result<String, EvidenceError> {
    let hex = |text: &str| text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'));
    if !ENVIRONMENTS.contains(&environment) {
        return Err(invalid(format!("unknown environment '{environment}'")));
    }
    if head.len() != 40 || !hex(head) || !(16..=64).contains(&digest.len()) || !hex(digest) {
        return Err(invalid("certification name requires a full Git object ID and a policy digest"));
    }
    Ok(format!("ci-coverage-v{CERTIFICATION_SCHEMA_VERSION}-{environment}-{head}-{}", &digest[..16]))
}

/// `reuse_validation.run_jobs`: every latest-attempt job of run `run_id`.
///
/// # Errors
///
/// `Malformed` for an answer without a `jobs` list; `Unavailable` when the
/// run has more than [`JOBS_MAX_PAGES`] pages of jobs, so the audit count
/// cannot be proven complete; the API's own errors.
pub async fn run_jobs(api: &dyn ActionsApi, repo: &str, run_id: u64) -> Result<Vec<Json>, EvidenceError> {
    read_jobs(api, &format!("repos/{repo}/actions/runs/{run_id}/jobs?filter=latest&")).await
}

/// Read one exact attempt even if a retry has since changed the latest one.
pub async fn attempt_jobs(
    api: &dyn ActionsApi, repo: &str, run_id: u64, attempt: u64,
) -> Result<Vec<Json>, EvidenceError> {
    read_jobs(api, &format!("repos/{repo}/actions/runs/{run_id}/attempts/{attempt}/jobs?")).await
}

async fn read_jobs(api: &dyn ActionsApi, endpoint: &str) -> Result<Vec<Json>, EvidenceError> {
    let mut jobs = Vec::new();
    for page in 1..=JOBS_MAX_PAGES {
        let endpoint = format!("{endpoint}per_page={JOBS_PAGE_SIZE}&page={page}");
        let answer = api.get(&endpoint).await?;
        let batch = answer
            .as_object()
            .and_then(|root| root.get("jobs"))
            .and_then(Json::as_array)
            .ok_or_else(|| EvidenceError::Malformed { key: endpoint.clone(), reason: "has no jobs list".to_owned() })?;
        if batch.len() > JOBS_PAGE_SIZE {
            return Err(EvidenceError::Malformed { key: endpoint, reason: "oversized jobs page".to_owned() });
        }
        jobs.extend(batch.iter().cloned());
        if batch.len() < JOBS_PAGE_SIZE {
            if let Some(total) = answer.as_object().and_then(|root| root.get("total_count"))
                && total.as_u64() != Some(jobs.len() as u64)
            {
                return Err(EvidenceError::Malformed { key: endpoint, reason: "nonterminal jobs listing".to_owned() });
            }
            return Ok(jobs);
        }
    }
    Err(EvidenceError::Unavailable("the run has more jobs than the audit count can prove complete".to_owned()))
}

/// One environment's certification of a finished run, ready to upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificationArtifact {
    pub environment: String,
    /// The artifact name ([`certification_name`]).
    pub name: String,
    pub certified: bool,
    /// The canonical `certification.json` bytes.
    pub bytes: Vec<u8>,
}

/// `reuse_validation.certify` without its file writes: one certification
/// per coverage anchor of the plan, in plan order. `jobs` is the run's job
/// list ([`run_jobs`]); one audit is required per area with a scheduled
/// gate.
///
/// # Errors
///
/// `InvalidInput` for a plan that does not validate or lacks a member this
/// reads, an `event` outside [`CERTIFICATION_EVENTS`], and every error of
/// [`certification_document_for`]; `Integrity` if a built certification
/// does not validate.
pub fn certify_run(
    plan_bytes: &[u8],
    source: &str,
    run: &RunFacts,
    event: &str,
    table: &[EnvironmentPolicy],
    jobs: &[Json],
    gate_passed: bool,
) -> Result<Vec<CertificationArtifact>, EvidenceError> {
    certify_plan_with(plan_bytes, source, run, event, table, |_, required, _| {
        (count_audits(jobs, required), gate_passed)
    })
}

/// Certify a provider-validated post-merge plan by environment. The named
/// attempt's CI gate must be terminal; a failure in another environment
/// cannot erase completed cells, which are verified again against R2.
pub fn certify_protected_run(
    plan_bytes: &[u8], source: &str, run: &RunFacts, event: &str,
    table: &[EnvironmentPolicy], jobs: &[Json], witnessed: &BTreeSet<crate::keys::CellKey>,
) -> Result<Vec<CertificationArtifact>, EvidenceError> {
    let mut by_name = BTreeMap::<&str, Vec<&str>>::new();
    for (index, job) in jobs.iter().enumerate() {
        let at = format!("run {} /jobs/{index}", run.run_id);
        let job = job.as_object().ok_or_else(|| invalid(format!("{at} must be an object")))?;
        let name = text(job, "name", &at)?;
        let conclusion = text(job, "conclusion", &at)?;
        by_name.entry(name).or_default().push(conclusion);
    }
    let gate = by_name.get("ci-gate").map(Vec::as_slice);
    certify_plan_with(plan_bytes, source, run, event, table, |environment, required, root| {
        if gate == Some(&["success"][..]) {
            return (count_audits(jobs, required), true);
        }
        if gate != Some(&["failure"][..]) {
            return ((required, 0), false);
        }
        // Failed area audits may follow a producer in another environment.
        // Require actual attempts for every scheduled audit, no failed
        // prerequisite outside the area/build matrix, and a successful
        // producer for every executed cell of this environment.
        let audits = by_name.iter().filter(|(name, _)| is_audit(name)).count() as u64;
        let all_audits_reported = audits == required && by_name.iter().filter(|(name, _)| is_audit(name))
            .all(|(_, result)| matches!(result.as_slice(), ["success" | "failure"]));
        let global_prerequisites = by_name.iter().all(|(name, conclusions)| {
            *name == "ci-gate" || name.starts_with("area-ci (") || name.starts_with("build (")
                || name.starts_with("Check runner prerequisites") || name.contains("(advisory)")
                || conclusions.iter().all(|result| matches!(*result, "success" | "skipped" | "neutral"))
        });
        let verified = all_audits_reported && global_prerequisites
            && executed_jobs_passed(root, environment, &by_name, witnessed);
        ((required, if verified { required } else { 0 }), verified)
    })
}

fn executed_jobs_passed(
    root: &Object, environment: &str, jobs: &BTreeMap<&str, Vec<&str>>, witnessed: &BTreeSet<crate::keys::CellKey>,
) -> bool {
    let Some(cells) = root.get("cells").and_then(Json::as_array) else { return false };
    cells.iter().filter_map(Json::as_object).filter(|cell| {
        cell.get("environment").and_then(Json::as_str) == Some(environment)
            && cell.get("execution").and_then(Json::as_str) == Some("execute")
    }).all(|cell| {
        let (Some(package), Some(gate)) = (
            cell.get("package").and_then(Json::as_str),
            cell.get("gate").and_then(Json::as_str),
        ) else { return false };
        let key = crate::keys::CellKey { package: package.to_owned(), gate: gate.to_owned(), environment: environment.to_owned() };
        if !witnessed.contains(&key) {
            return false;
        }
        let row = format!("{package}, {gate}, {environment}, ");
        let mut matches = jobs.iter().filter(|(name, _)| {
            let mut segments = name.rsplit(" / ");
            let leaf = segments.next().unwrap_or("");
            let producer = if leaf == "Run guest tests" { segments.next().unwrap_or("") } else { leaf };
            producer.split_once(" (").is_some_and(|(_, coordinates)| coordinates.starts_with(&row))
        });
        matches.next().is_some_and(|(_, result)| result.as_slice() == ["success"]) && matches.next().is_none()
    })
}

fn certify_plan_with(
    plan_bytes: &[u8], source: &str, run: &RunFacts, event: &str, table: &[EnvironmentPolicy],
    completion: impl Fn(&str, u64, &Object) -> ((u64, u64), bool),
) -> Result<Vec<CertificationArtifact>, EvidenceError> {
    Plan::from_bytes(plan_bytes, source)?;
    let plan = load_strict(plan_bytes, PLAN_SIZE_LIMIT).map_err(|problem| invalid(format!("{source}: {problem}")))?;
    let root = plan.as_object().ok_or_else(|| invalid(format!("{source}: the plan is not an object")))?;
    let mut areas = BTreeSet::new();
    for (index, package) in objects(member(root, "packages", source)?, &format!("{source}: packages"))?.into_iter().enumerate() {
        let what = format!("{source}: /packages/{index}");
        let gates = member(package, "gates", &what)?.as_array().ok_or_else(|| invalid(format!("{what}/gates is not a list")))?;
        if !gates.is_empty() {
            areas.insert(text(package, "area", &what)?.to_owned());
        }
    }
    let anchors = match root.get("coverage_anchors") {
        Some(value) if truthy(Some(value)) => objects(value, "coverage_anchors")?,
        _ => Vec::new(),
    };
    let mut artifacts = Vec::with_capacity(anchors.len());
    for anchor in anchors {
        let environment = text(anchor, "environment", "a coverage anchor")?;
        let (audits, gate_passed) = completion(environment, areas.len() as u64, root);
        let document = certification_document_for(&plan, environment, run, event, table, audits, gate_passed)?;
        let bytes = canonical(&document).into_bytes();
        let parsed = Certification::parse(&bytes).map_err(|problems| {
            EvidenceError::Integrity(format!("built an invalid certification: {}", problems.join("; ")))
        })?;
        artifacts.push(CertificationArtifact {
            environment: environment.to_owned(),
            name: certification_name(environment, &run.head, &parsed.environments_digest)?,
            certified: parsed.certified,
            bytes,
        });
    }
    Ok(artifacts)
}

/// A historical scheduled run predating certification needs at least one
/// actual area audit, and every audit must have passed.
pub async fn legacy_audits_passed(api: &dyn ActionsApi, repo: &str, run_id: u64) -> Result<bool, EvidenceError> {
    let jobs = run_jobs(api, repo, run_id).await?;
    let mut count = 0;
    let mut all_passed = true;
    for (index, job) in jobs.iter().enumerate() {
        let location = format!("run {run_id} /jobs/{index}");
        let job = job.as_object().ok_or_else(|| invalid(format!("{location} must be an object")))?;
        if is_audit(text(job, "name", &location)?) {
            count += 1;
            all_passed &= text(job, "conclusion", &location)? == "success";
        }
    }
    Ok(count > 0 && all_passed)
}
