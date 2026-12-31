//! Attempt-bound records of a scoped `main` request (a push, or a manual
//! re-check): the admission `ci.yml` uploads before it reads any evidence,
//! the binding beside each attempt-bound artifact, and the exact-attempt job
//! facts that decide whether an earlier attempt's artifact may stand in for
//! the current attempt's.
//!
//! Both documents follow the strict [`Document`] rules: `kind`, then
//! `schema_version` (a different version is refused before any field is
//! read), unknown fields refused, `null` distinct from absent. Every GitHub
//! value comes from GitHub's own responses through [`RunArtifacts`]; an
//! artifact's claims are checked against them, never trusted.

pub mod contracts;
#[cfg(feature = "test-fixtures")]
pub mod fixtures;
pub mod source;
pub mod storage;

use std::collections::{BTreeMap, BTreeSet};

use crate::canonical::{Json, Object, Problem, canonical, child_pointer};
use crate::contracts::{
    CONTROL_DOCUMENT_LIMIT, Document, DocumentError, Fields, git_object, one_of, positive, sha256, string,
};
use crate::git_inputs::{GitObjects, ObjectId};
use crate::hosted::{
    self, ArtifactFacts, IngestFailure, MAIN_BRANCH, MAX_PAGES, PAGE_SIZE, RunArtifacts, RunFacts, WORKFLOW_PATH,
};
use crate::keys::RepositoryContext;
use crate::provenance::activity_seconds;

/// The logical artifact holding [`ADMISSION_MEMBER`]; physically
/// [`attempt_artifact`]`(ADMISSION_ARTIFACT, attempt)`.
pub const ADMISSION_ARTIFACT: &str = "ci-admission";
pub const ADMISSION_MEMBER: &str = "admission.json";
/// The display name of the `validation` job, which uploads the admission.
pub const ADMISSION_JOB: &str = "Admit CI request";
/// The sibling member that binds an attempt-bound artifact's other members.
pub const BINDING_MEMBER: &str = "binding.json";

const WORKFLOWS: &[&str] = &[WORKFLOW_PATH];
const EVENTS: &[&str] = &["push", "workflow_dispatch"];
const MODES: &[&str] = &["push", "recheck"];

/// The physical name of `logical` uploaded by `attempt`.
pub fn attempt_artifact(logical: &str, attempt: u64) -> String {
    format!("{logical}-{attempt}")
}

fn invalid(pointer: &str, detail: impl std::fmt::Display) -> Vec<Problem> {
    vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} {detail}"))]
}

/// `owner/name`: two non-empty segments without whitespace.
fn repository_name(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    let text = value.as_str().unwrap_or_default();
    let well_formed = text.split_once('/').is_some_and(|(owner, name)| {
        !owner.is_empty() && !name.is_empty() && !name.contains('/')
    }) && !text.chars().any(char::is_whitespace);
    if well_formed {
        Ok(text.to_owned())
    } else {
        Err(invalid(pointer, format_args!("must be owner/name, not {}", canonical(value))))
    }
}

/// A UTC RFC 3339 instant ending in `Z`, with optional fractional seconds.
fn utc_timestamp(value: &Json, pointer: &str) -> Result<String, Vec<Problem>> {
    match value.as_str() {
        Some(text) if activity_seconds(text).is_some() => Ok(text.to_owned()),
        _ => Err(invalid(pointer, format_args!("must be a UTC RFC 3339 time ending in Z, not {}", canonical(value)))),
    }
}

/// `source` and the located problems, or the version refusal located at
/// `/schema_version`.
fn located(source: &str, error: &DocumentError) -> String {
    match error {
        DocumentError::Incompatible { .. } => format!("{source}: /schema_version: {error}"),
        DocumentError::Invalid(_) => format!("{source}: {error}"),
    }
}

// --- admission ---------------------------------------------------------------

/// How a scoped request was admitted. Each mode is admitted by exactly one
/// GitHub event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScopedMode {
    Push,
    Recheck,
}

impl ScopedMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Recheck => "recheck",
        }
    }

    /// The GitHub event that admits this mode.
    pub fn event(self) -> &'static str {
        match self {
            Self::Push => "push",
            Self::Recheck => "workflow_dispatch",
        }
    }
}

/// `admission.json` (`ci_admission` version 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    /// `owner/name`.
    pub repository: String,
    pub repository_id: u64,
    pub workflow_path: String,
    pub run_id: u64,
    /// The attempt that wrote this admission.
    pub attempt: u64,
    /// Also fixes `event` ([`ScopedMode::event`]).
    pub mode: ScopedMode,
    /// GitHub's head of the run, which `main` may have passed by the time
    /// the request was admitted.
    pub triggering_head: String,
    /// `main`'s tip when the request was admitted: the commit the request
    /// tests.
    pub admitted_head: String,
    pub admitted_at: String,
}

impl Document for Admission {
    const KIND: &'static str = "ci_admission";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository = fields.required("repository", repository_name);
        let repository_id = fields.required("repository_id", positive);
        let workflow_path = fields.required("workflow_path", one_of(WORKFLOWS));
        let run_id = fields.required("run_id", positive);
        let attempt = fields.required("attempt", positive);
        let event = fields.required("event", one_of(EVENTS));
        let mode = fields.required("mode", one_of(MODES));
        let triggering_head = fields.required("triggering_head", git_object);
        let admitted_head = fields.required("admitted_head", git_object);
        let admitted_at = fields.required("admitted_at", utc_timestamp);
        let mode = match mode.as_deref() {
            Some("push") => Some(ScopedMode::Push),
            Some(_) => Some(ScopedMode::Recheck),
            None => None,
        };
        if let (Some(event), Some(mode)) = (&event, mode)
            && mode.event() != event
        {
            fields.problem(
                "mode",
                "invalid-field",
                format_args!("is '{}', but a {event} request is admitted as '{}'", mode.as_str(), pairing(event)),
            );
            return None;
        }
        Some(Self {
            repository: repository?,
            repository_id: repository_id?,
            workflow_path: workflow_path?,
            run_id: run_id?,
            attempt: attempt?,
            mode: mode?,
            triggering_head: triggering_head?,
            admitted_head: admitted_head?,
            admitted_at: admitted_at?,
        })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        body.insert("repository", Json::string(&self.repository))
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("workflow_path", Json::string(&self.workflow_path))
            .insert("run_id", Json::uint(self.run_id))
            .insert("attempt", Json::uint(self.attempt))
            .insert("event", Json::string(self.mode.event()))
            .insert("mode", Json::string(self.mode.as_str()))
            .insert("triggering_head", Json::string(&self.triggering_head))
            .insert("admitted_head", Json::string(&self.admitted_head))
            .insert("admitted_at", Json::string(&self.admitted_at));
        body
    }
}

fn pairing(event: &str) -> &'static str {
    if event == "push" { "push" } else { "recheck" }
}

impl Admission {
    /// Loads `admission.json`; `source` names it in every error.
    ///
    /// # Errors
    ///
    /// A loader problem, a wrong `kind` or version, or every field problem,
    /// each located by pointer.
    pub fn parse(bytes: &[u8], source: &str) -> Result<Self, String> {
        Self::load(bytes).map_err(|error| located(source, &error))
    }

    pub fn event(&self) -> &'static str {
        self.mode.event()
    }

    /// Whether GitHub's facts of the attempt that wrote this admission
    /// (`run`) describe the request it claims: this repository and not a
    /// fork, `ci.yml` on `main`, the paired event, the same run and
    /// attempt, and the same triggering head.
    ///
    /// # Errors
    ///
    /// The first mismatch.
    pub fn check_run(&self, run: &RunFacts, context: &RepositoryContext) -> Result<(), String> {
        let mismatch = |what: &str, claimed: &dyn std::fmt::Display, actual: &dyn std::fmt::Display| {
            Err(format!("the admission's {what} is {claimed}, GitHub's is {actual}"))
        };
        if self.repository != context.full_name {
            return mismatch("repository", &self.repository, &context.full_name);
        }
        if self.repository_id != context.repository_id || run.repository_id != context.repository_id {
            return Err(format!(
                "the admission names repository {} and GitHub runs it in {}, not this repository {}",
                self.repository_id, run.repository_id, context.repository_id
            ));
        }
        if run.head_repository_id != run.repository_id {
            return Err(format!("run {} is from fork repository {}; a fork is never admitted", run.id, run.head_repository_id));
        }
        if self.workflow_path != run.path {
            return mismatch("workflow", &self.workflow_path, &run.path);
        }
        if run.head_branch != MAIN_BRANCH {
            return Err(format!("run {} is on branch {}; only {MAIN_BRANCH} is admitted", run.id, run.head_branch));
        }
        if self.event() != run.event {
            return mismatch("event", &self.event(), &run.event);
        }
        if self.run_id != run.id {
            return mismatch("run", &self.run_id, &run.id);
        }
        if self.attempt != run.attempt {
            return mismatch("attempt", &self.attempt, &run.attempt);
        }
        if self.triggering_head != run.head_sha {
            return mismatch("triggering head", &self.triggering_head, &run.head_sha);
        }
        Ok(())
    }
}

/// An admission bound to GitHub's facts and to `main`'s verified history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedAdmission {
    pub admission: Admission,
    /// `main`'s tip as GitHub reported it during verification.
    pub main_tip: ObjectId,
    /// The admitted head's tree, as GitHub reports it and the local objects
    /// agree.
    pub tree: ObjectId,
}

/// Binds `admission` to `run` (GitHub's facts of the attempt that wrote it)
/// and to `main`: triggering head, then admitted head, then `main`'s current
/// tip, each an ancestor of the next in the local objects, and the admitted
/// head's GitHub tree. With `plan_head`, the plan must test the admitted
/// head.
///
/// # Errors
///
/// `Refused` for any mismatch or unverifiable ancestry, `Unlisted` when
/// GitHub cannot be read, `Git` when the local objects cannot.
pub async fn verify_admission(
    source: &dyn RunArtifacts,
    git: &dyn GitObjects,
    context: &RepositoryContext,
    admission: &Admission,
    run: &RunFacts,
    plan_head: Option<&str>,
) -> Result<VerifiedAdmission, IngestFailure> {
    let refuse = |reason: String| IngestFailure::Refused(format!("admission of run {}: {reason}", run.id));
    admission.check_run(run, context).map_err(refuse)?;
    if let Some(planned) = plan_head
        && planned != admission.admitted_head
    {
        return Err(refuse(format!(
            "the plan tests {planned}, but the request admitted {}",
            admission.admitted_head
        )));
    }
    let tip = hosted::main_tip(source).await?;
    let trigger = ObjectId(admission.triggering_head.clone());
    let tree = hosted::tested_head(source, git, &trigger, Some(&tip), &admission.admitted_head).await?.map_err(refuse)?;
    Ok(VerifiedAdmission { admission: admission.clone(), main_tip: tip, tree })
}

/// Reads and verifies run `run_id`'s admission as attempt `attempt` sees it:
/// the attempt's own `ci-admission-<attempt>`, or the one a retained
/// [`ADMISSION_JOB`] uploaded in an earlier attempt, checked against that
/// attempt's GitHub facts.
///
/// # Errors
///
/// As [`verify_admission`]; `Refused` also when no admission is available
/// under [`select_artifact`] or its member does not validate.
pub async fn read_admission(
    source: &dyn RunArtifacts,
    git: &dyn GitObjects,
    context: &RepositoryContext,
    run_id: u64,
    attempt: u64,
    plan_head: Option<&str>,
) -> Result<VerifiedAdmission, IngestFailure> {
    let member = admission_member(source, run_id, attempt).await.map_err(|failure| match failure {
        AdmissionRead::NotAdmitted(reason) => IngestFailure::Refused(format!("admission of run {run_id}: {reason}")),
        AdmissionRead::Failed(failure) => failure,
    })?;
    verify_admission(source, git, context, &member.admission, &member.written_by, plan_head).await
}

/// The admission member attempt `attempt` reads, before any check against
/// `main`: its exact bytes, the document they hold, and GitHub's facts of the
/// attempt that uploaded it (an earlier one when its job was retained).
#[derive(Debug, Clone)]
pub struct AdmissionMember {
    pub bytes: Vec<u8>,
    pub admission: Admission,
    pub written_by: RunFacts,
}

/// Why [`admission_member`] found no admission.
#[derive(Debug)]
pub enum AdmissionRead {
    /// [`select_artifact`] allows no admission artifact for the attempt: it
    /// admitted nothing (cancelled or failed before admission), or its
    /// upload is gone.
    NotAdmitted(String),
    /// GitHub could not be read (`Unlisted`), or the selected artifact holds
    /// no valid admission (`Refused`).
    Failed(IngestFailure),
}

/// Selects and loads the admission attempt `attempt` of run `run_id` reads,
/// as [`read_admission`] does, without verifying it.
///
/// # Errors
///
/// [`AdmissionRead`].
pub async fn admission_member(source: &dyn RunArtifacts, run_id: u64, attempt: u64) -> Result<AdmissionMember, AdmissionRead> {
    let refuse = |reason: String| AdmissionRead::Failed(IngestFailure::Refused(format!("admission of run {run_id}: {reason}")));
    let run = attempt_facts(source, run_id, attempt).await.map_err(AdmissionRead::Failed)?;
    let jobs = list_attempt_jobs(source, run_id, attempt).await.map_err(|reason| AdmissionRead::Failed(IngestFailure::Unlisted(reason)))?;
    let listing = hosted::list_artifacts(source, run_id).await.map_err(|reason| AdmissionRead::Failed(IngestFailure::Unlisted(reason)))?;
    let (artifact, written_by) = match select_artifact(&run, &jobs, &listing, ADMISSION_ARTIFACT, Producer::Name(ADMISSION_JOB)) {
        Selection::Current(artifact) => (artifact, run),
        Selection::Retained { artifact, source_attempt } => {
            (artifact, attempt_facts(source, run_id, source_attempt).await.map_err(AdmissionRead::Failed)?)
        }
        Selection::Unavailable(reason) => return Err(AdmissionRead::NotAdmitted(reason)),
    };
    let members = hosted::artifact_members(source, &artifact, CONTROL_DOCUMENT_LIMIT).await.map_err(refuse)?;
    let label = format!("{}/{ADMISSION_MEMBER}", artifact.name);
    let bytes = members.get(ADMISSION_MEMBER).ok_or_else(|| refuse(format!("{} holds no {ADMISSION_MEMBER}", artifact.name)))?;
    let admission = Admission::parse(bytes, &label).map_err(refuse)?;
    Ok(AdmissionMember { bytes: bytes.clone(), admission, written_by })
}

/// GitHub's facts of exactly `attempt`.
pub(crate) async fn attempt_facts(source: &dyn RunArtifacts, run_id: u64, attempt: u64) -> Result<RunFacts, IngestFailure> {
    let label = format!("/actions/runs/{run_id}/attempts/{attempt}");
    let body = source.run(run_id, Some(attempt)).await.map_err(|error| IngestFailure::Unlisted(error.to_string()))?;
    let run = RunFacts::parse(&body, &label).map_err(IngestFailure::Unlisted)?;
    if run.id != run_id || run.attempt != attempt {
        return Err(IngestFailure::Refused(format!(
            "GitHub answered {label} with run {} attempt {}",
            run.id, run.attempt
        )));
    }
    Ok(run)
}

// --- artifact binding --------------------------------------------------------

/// `binding.json` (`ci_artifact_binding` version 1): which request, attempt,
/// and plan an artifact's members belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactBinding {
    pub run_id: u64,
    /// The attempt that uploaded the artifact.
    pub source_attempt: u64,
    pub admitted_head: String,
    /// SHA-256 of the exact resolved-plan bytes.
    pub plan_sha256: String,
    /// The logical artifact name.
    pub artifact: String,
    /// `None` is an explicit `null`: the artifact belongs to no area.
    pub area: Option<String>,
    /// `None` is an explicit `null`: no producer job is named.
    pub producer_job_id: Option<u64>,
    /// Member name to SHA-256. Never lists [`BINDING_MEMBER`]; lists every
    /// JSON member of the archive.
    pub members: BTreeMap<String, String>,
}

/// What a binding must say to be accepted for one selected artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BindingExpectation<'a> {
    pub run_id: u64,
    pub source_attempt: u64,
    pub admitted_head: &'a str,
    /// SHA-256 of the exact resolved-plan bytes the request planned.
    pub plan_sha256: &'a str,
    pub artifact: &'a str,
}

fn member_digests(value: &Json, pointer: &str) -> Result<BTreeMap<String, String>, Vec<Problem>> {
    let Some(object) = value.as_object() else {
        return Err(invalid(pointer, format_args!("must be an object of member digests, not {}", canonical(value))));
    };
    if object.is_empty() {
        return Err(invalid(pointer, "must name at least one member"));
    }
    let mut members = BTreeMap::new();
    let mut problems = Vec::new();
    for (name, digest) in object.iter() {
        let name = name.to_string_lossy();
        let at = child_pointer(pointer, &name);
        if name.is_empty() || name == BINDING_MEMBER {
            problems.extend(invalid(&at, format_args!("is not a member a binding can list")));
            continue;
        }
        match sha256(digest, &at) {
            Ok(digest) => {
                members.insert(name, digest);
            }
            Err(found) => problems.extend(found),
        }
    }
    if problems.is_empty() { Ok(members) } else { Err(problems) }
}

impl Document for ArtifactBinding {
    const KIND: &'static str = "ci_artifact_binding";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let run_id = fields.required("run_id", positive);
        let source_attempt = fields.required("source_attempt", positive);
        let admitted_head = fields.required("admitted_head", git_object);
        let plan_sha256 = fields.required("plan_sha256", sha256);
        let artifact = fields.required("artifact", string);
        let area = fields.nullable("area", string);
        let producer_job_id = fields.nullable("producer_job_id", positive);
        let members = fields.required("members", member_digests);
        Some(Self {
            run_id: run_id?,
            source_attempt: source_attempt?,
            admitted_head: admitted_head?,
            plan_sha256: plan_sha256?,
            artifact: artifact?,
            area: area?,
            producer_job_id: producer_job_id?,
            members: members?,
        })
    }

    fn body(&self) -> Object {
        let mut members = Object::new();
        for (name, digest) in &self.members {
            members.insert(name, Json::string(digest));
        }
        let mut body = Object::new();
        body.insert("run_id", Json::uint(self.run_id))
            .insert("source_attempt", Json::uint(self.source_attempt))
            .insert("admitted_head", Json::string(&self.admitted_head))
            .insert("plan_sha256", Json::string(&self.plan_sha256))
            .insert("artifact", Json::string(&self.artifact))
            .insert("area", self.area.as_deref().map_or(Json::Null, Json::string))
            .insert("producer_job_id", self.producer_job_id.map_or(Json::Null, Json::uint))
            .insert("members", Json::Object(members));
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        if self.members.is_empty() || self.members.keys().any(|name| name.is_empty() || name == BINDING_MEMBER) {
            invalid("/members", "must name at least one member and never the binding itself")
        } else {
            Vec::new()
        }
    }
}

impl ArtifactBinding {
    /// Loads `binding.json`; `source` names it in every error.
    ///
    /// # Errors
    ///
    /// As [`Admission::parse`].
    pub fn parse(bytes: &[u8], source: &str) -> Result<Self, String> {
        Self::load(bytes).map_err(|error| located(source, &error))
    }

    /// # Errors
    ///
    /// The first identity in which the binding differs from `expected`.
    pub fn check(&self, expected: &BindingExpectation<'_>, source: &str) -> Result<(), String> {
        let claims: [(&str, String, String); 5] = [
            ("run_id", self.run_id.to_string(), expected.run_id.to_string()),
            ("source_attempt", self.source_attempt.to_string(), expected.source_attempt.to_string()),
            ("admitted_head", self.admitted_head.clone(), expected.admitted_head.to_owned()),
            ("plan_sha256", self.plan_sha256.clone(), expected.plan_sha256.to_owned()),
            ("artifact", self.artifact.clone(), expected.artifact.to_owned()),
        ];
        for (name, claimed, wanted) in claims {
            if claimed != wanted {
                return Err(format!("{source}: /{name} is {claimed}, this request's is {wanted}"));
            }
        }
        Ok(())
    }

    /// Whether `members` (the whole archive) is exactly what the binding
    /// lists: each listed member present with its digest, and no JSON
    /// member besides [`BINDING_MEMBER`] unlisted.
    ///
    /// # Errors
    ///
    /// Every missing, altered, and unlisted member.
    pub fn check_members(&self, members: &BTreeMap<String, Vec<u8>>, source: &str) -> Result<(), String> {
        let mut problems = Vec::new();
        for (name, digest) in &self.members {
            match members.get(name) {
                None => problems.push(format!("{name} is listed but absent")),
                Some(bytes) if biscuit_hash::sha256_hash_bytes(bytes) != *digest => {
                    problems.push(format!("{name} does not have its listed SHA-256"));
                }
                Some(_) => {}
            }
        }
        let unlisted: BTreeSet<&String> = members
            .keys()
            .filter(|name| name.ends_with(".json") && name.as_str() != BINDING_MEMBER && !self.members.contains_key(*name))
            .collect();
        problems.extend(unlisted.into_iter().map(|name| format!("{name} is not listed by the binding")));
        if problems.is_empty() { Ok(()) } else { Err(format!("{source}: {}", problems.join("; "))) }
    }
}

/// The binding of one downloaded artifact's `members`, accepted only when it
/// matches `expected` and lists the members exactly.
///
/// # Errors
///
/// A missing or invalid [`BINDING_MEMBER`], or the first failed check.
pub fn bound_members(
    members: &BTreeMap<String, Vec<u8>>, artifact: &str, expected: &BindingExpectation<'_>,
) -> Result<ArtifactBinding, String> {
    let source = format!("{artifact}/{BINDING_MEMBER}");
    let bytes = members.get(BINDING_MEMBER).ok_or_else(|| format!("{artifact}: holds no {BINDING_MEMBER}"))?;
    let binding = ArtifactBinding::parse(bytes, &source)?;
    binding.check(expected, &source)?;
    binding.check_members(members, artifact)?;
    Ok(binding)
}

/// Whether the producer job `binding` names stands behind an upload from
/// `source_attempt`, as the exact-attempt listing `jobs` of `attempt` sees
/// it: the job must be listed and have last run in `source_attempt`. A
/// binding naming no job is accepted only from `attempt` itself.
///
/// # Errors
///
/// Why upload `name` cannot be attributed to its producer.
pub(crate) fn bound_producer(
    binding: &ArtifactBinding, source_attempt: u64, jobs: &[JobFacts], attempt: u64, name: &str,
) -> Result<(), String> {
    match binding.producer_job_id {
        Some(id) => match jobs.iter().find(|job| job.id == id) {
            Some(job) if job.run_attempt == source_attempt => Ok(()),
            Some(job) => Err(format!(
                "{name}: its producer job {id} last ran in attempt {}, not the binding's attempt {source_attempt}",
                job.run_attempt
            )),
            None => Err(format!("{name}: attempt {attempt} lists no producer job {id}; that job ran again or is foreign")),
        },
        None if source_attempt == attempt => Ok(()),
        None => Err(format!("{name}: names no producer job and was uploaded by an earlier attempt {source_attempt}")),
    }
}

// --- exact-attempt jobs ------------------------------------------------------

/// One step of a job, as GitHub reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepFacts {
    pub number: u64,
    pub name: String,
    pub status: String,
    /// `None` is GitHub's explicit `null` (the step has not finished).
    pub conclusion: Option<String>,
}

/// One job of an exact attempt, as GitHub reports it. Each `Option` is an
/// explicit `null` in GitHub's answer; an absent field is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobFacts {
    pub id: u64,
    pub name: String,
    /// The attempt the job last ran in: earlier than the listed attempt
    /// when the job was retained from it.
    pub run_attempt: u64,
    pub status: String,
    pub conclusion: Option<String>,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub html_url: Option<String>,
    /// `None` when GitHub omits `steps`; an explicit `null` is refused.
    pub steps: Option<Vec<StepFacts>>,
}

/// A member that must be present and is `null` or a non-empty string
/// `accept` admits.
fn nullable_text(
    object: &Object, source: &str, pointer: &str, name: &str, accept: fn(&str) -> bool, what: &str,
) -> Result<Option<String>, String> {
    let at = format!("{pointer}/{name}");
    match object.get(name) {
        None => Err(hosted::shape(source, &at, "is absent")),
        Some(Json::Null) => Ok(None),
        Some(value) => match value.as_str() {
            Some(text) if !text.is_empty() && accept(text) => Ok(Some(text.to_owned())),
            _ => Err(hosted::shape(source, &at, &format!("must be null or {what}"))),
        },
    }
}

fn any_text(_: &str) -> bool {
    true
}

fn is_timestamp(text: &str) -> bool {
    activity_seconds(text).is_some()
}

impl StepFacts {
    fn parse(value: &Json, source: &str, pointer: &str) -> Result<Self, String> {
        let step = value.as_object().ok_or_else(|| hosted::shape(source, pointer, "must be an object"))?;
        Ok(Self {
            number: hosted::id_at(step, source, pointer, "number")?,
            name: hosted::text_at(step, source, pointer, "name")?,
            status: hosted::text_at(step, source, pointer, "status")?,
            conclusion: nullable_text(step, source, pointer, "conclusion", any_text, "a non-empty string")?,
        })
    }
}

impl JobFacts {
    /// # Errors
    ///
    /// A located message for any absent, wrongly typed, or (where GitHub
    /// never writes one) null field.
    pub fn parse(value: &Json, source: &str, pointer: &str) -> Result<Self, String> {
        let job = value.as_object().ok_or_else(|| hosted::shape(source, pointer, "must be an object"))?;
        let steps = match job.get("steps") {
            None => None,
            Some(Json::Null) => return Err(hosted::shape(source, &format!("{pointer}/steps"), "is null")),
            Some(value) => {
                let items = value.as_array().ok_or_else(|| hosted::shape(source, &format!("{pointer}/steps"), "must be a list"))?;
                let steps = items
                    .iter()
                    .enumerate()
                    .map(|(index, step)| StepFacts::parse(step, source, &format!("{pointer}/steps/{index}")))
                    .collect::<Result<Vec<_>, _>>()?;
                Some(steps)
            }
        };
        Ok(Self {
            id: hosted::id_at(job, source, pointer, "id")?,
            name: hosted::text_at(job, source, pointer, "name")?,
            run_attempt: hosted::id_at(job, source, pointer, "run_attempt")?,
            status: hosted::text_at(job, source, pointer, "status")?,
            conclusion: nullable_text(job, source, pointer, "conclusion", any_text, "a non-empty string")?,
            started_at: nullable_text(job, source, pointer, "started_at", is_timestamp, "a UTC time ending in Z")?,
            completed_at: nullable_text(job, source, pointer, "completed_at", is_timestamp, "a UTC time ending in Z")?,
            html_url: nullable_text(job, source, pointer, "html_url", any_text, "a non-empty string")?,
            steps,
        })
    }
}

/// Every job of exactly `attempt` of `run`, page by page, up to
/// [`MAX_PAGES`]. The listing must be complete (`total_count` jobs), name
/// each job once, and name no job from a later attempt.
///
/// # Errors
///
/// A located message when a page cannot be read or is malformed, or the
/// listing is incomplete or inconsistent.
pub async fn list_attempt_jobs(source: &dyn RunArtifacts, run: u64, attempt: u64) -> Result<Vec<JobFacts>, String> {
    let mut found: Vec<JobFacts> = Vec::new();
    for page in 1..=MAX_PAGES {
        let label = format!("/actions/runs/{run}/attempts/{attempt}/jobs page {page}");
        let body = source.attempt_jobs_page(run, attempt, page).await.map_err(|error| error.to_string())?;
        let root = hosted::root(&body, &label)?;
        let total = hosted::field(root, &label, "", "total_count")?
            .as_u64()
            .ok_or_else(|| hosted::shape(&label, "/total_count", "must be a non-negative integer"))?;
        let batch = hosted::field(root, &label, "", "jobs")?
            .as_array()
            .ok_or_else(|| hosted::shape(&label, "/jobs", "must be a list"))?;
        if batch.len() > PAGE_SIZE {
            return Err(hosted::shape(&label, "/jobs", &format!("holds more than {PAGE_SIZE} jobs")));
        }
        for (index, job) in batch.iter().enumerate() {
            let pointer = format!("/jobs/{index}");
            let job = JobFacts::parse(job, &label, &pointer)?;
            if job.run_attempt > attempt {
                return Err(hosted::shape(&label, &format!("{pointer}/run_attempt"), &format!("is after attempt {attempt}")));
            }
            if found.iter().any(|seen| seen.id == job.id) {
                return Err(hosted::shape(&label, &format!("{pointer}/id"), "repeats a listed job"));
            }
            found.push(job);
        }
        if batch.len() < PAGE_SIZE {
            if total != found.len() as u64 {
                return Err(hosted::shape(&label, "/total_count", &format!("is {total}, but {} jobs are listed", found.len())));
            }
            return Ok(found);
        }
    }
    Err(format!("run {run} attempt {attempt} has more than {} jobs", MAX_PAGES * PAGE_SIZE))
}

// --- artifact selection ------------------------------------------------------

/// The job that uploads an artifact, by display name or, from a binding's
/// `producer_job_id`, by job ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Producer<'a> {
    Name(&'a str),
    JobId(u64),
}

impl Producer<'_> {
    fn describe(self) -> String {
        match self {
            Self::Name(name) => format!("job named '{name}'"),
            Self::JobId(id) => format!("job {id}"),
        }
    }
}

/// Which physical artifact stands for a logical one in the current attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// Uploaded by the current attempt.
    Current(ArtifactFacts),
    /// Uploaded by `source_attempt`, whose producing job the current attempt
    /// retained. Accept its bytes only after [`bound_members`] matches the
    /// same admitted head and plan.
    Retained { artifact: ArtifactFacts, source_attempt: u64 },
    /// No artifact may stand for it; the reason says why. Never filled from
    /// an older attempt.
    Unavailable(String),
}

/// The attempt `name` was uploaded by, when it is `<logical>-<attempt>`.
pub(crate) fn uploaded_by(name: &str, logical: &str) -> Option<u64> {
    let digits = name.strip_prefix(logical)?.strip_prefix('-')?;
    let canonical = !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit()) && !digits.starts_with('0');
    canonical.then(|| digits.parse().ok()).flatten()
}

/// The physical artifact of `logical` that the current attempt (`run`, with
/// its exact-attempt `jobs`) may read from `listing` (the run's artifacts).
///
/// The producing job decides: when it ran in the current attempt only
/// `<logical>-<current>` qualifies, so an earlier attempt's upload never
/// fills a rerun job's missing output; when it was retained from attempt
/// `k`, only `<logical>-<k>` qualifies. A missing or ambiguous job, an
/// ambiguous, expired, or foreign candidate, or an upload by an attempt after
/// its job's (and no later than the current attempt) makes the artifact
/// unavailable. Uploads of attempts after the current one are ignored.
pub fn select_artifact(
    run: &RunFacts, jobs: &[JobFacts], listing: &[ArtifactFacts], logical: &str, producer: Producer<'_>,
) -> Selection {
    let unavailable = |reason: String| Selection::Unavailable(format!("{logical}: {reason}"));
    let producing: Vec<&JobFacts> = jobs
        .iter()
        .filter(|job| match producer {
            Producer::Name(name) => job.name == name,
            Producer::JobId(id) => job.id == id,
        })
        .collect();
    let job = match producing.as_slice() {
        [job] => *job,
        [] => return unavailable(format!("attempt {} lists no {}", run.attempt, producer.describe())),
        _ => return unavailable(format!("attempt {} lists more than one {}", run.attempt, producer.describe())),
    };
    let source = job.run_attempt;
    let mut chosen = Vec::new();
    for artifact in listing {
        let Some(uploaded) = uploaded_by(&artifact.name, logical) else { continue };
        // A later attempt's upload is that attempt's own business: reading
        // attempt 1 after attempt 2 ran lists `-2` beside `-1`.
        if uploaded > run.attempt {
            continue;
        }
        if artifact.run_id != run.id || artifact.head_sha != run.head_sha {
            return unavailable(format!("{} is listed under another run or head", artifact.name));
        }
        if uploaded > source {
            return unavailable(format!(
                "{} is newer than its producer's attempt {source}; the job facts and artifacts disagree",
                artifact.name
            ));
        }
        if uploaded == source {
            chosen.push(artifact);
        }
    }
    let name = attempt_artifact(logical, source);
    match chosen.as_slice() {
        [] if source == run.attempt => unavailable(format!(
            "the producer ran again in attempt {source} and {name} is missing; an earlier attempt's upload is stale"
        )),
        [] => unavailable(format!("the producer was retained from attempt {source}, but {name} is not listed")),
        [artifact] if artifact.expired => unavailable(format!("{name} has expired")),
        [artifact] if source == run.attempt => Selection::Current((*artifact).clone()),
        [artifact] => Selection::Retained { artifact: (*artifact).clone(), source_attempt: source },
        _ => unavailable(format!("{name} is listed more than once")),
    }
}
