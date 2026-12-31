//! The report proposal (`ci_failure_report_proposal` version 1,
//! `proposal.json`): what a trusted evaluation decided to publish, handed
//! from the read-only evaluation job to the publication job.
//!
//! A proposal carries the rendered text, not the evidence: the generated
//! spec template, the comment without its preview link, and the finding
//! history to persist, plus every input version the evaluation read so the
//! publisher can refuse a proposal whose inputs moved. The preview artifact
//! is uploaded after the proposal is written, so the comment holds the
//! no-link line and delivery substitutes the uploaded link; the link never
//! takes part in semantic equality ([`semantic_comment_digest`]).

use std::collections::BTreeSet;

use crate::canonical::{Json, Object, Problem, child_pointer};
use crate::contracts::{Document, DocumentError, Fields, array, count, nested, one_of, positive, string};
use crate::git_inputs::ObjectId;
use crate::keys::Keys;

use super::model::{CoverageVerdict, ReportEnvironment, ThresholdState};
use super::reconcile::{FailureReportEvaluation, ReadSet, RetainedSource};
use super::render::{self, ArtifactLink, COMMENT_MAX_BYTES, RenderContext};
use super::state::{
    FindingRecord, MAX_FINDINGS, findings, invalid, is_date, measurement_problems, object_id, optional_id, read_set, text,
    write_findings, write_read_set,
};

/// The proposal's file name in the evaluation artifact.
pub const PROPOSAL_FILE: &str = "proposal.json";
/// The byte bound of one generated spec.
pub const SPEC_MAX_BYTES: usize = 1024 * 1024;

/// Every comment line naming the preview artifact starts with this.
const ARTIFACT_LINE_PREFIX: &str = "- Preview artifact:";

/// What woke the reporter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerEvent {
    /// `Evidence ingestion` completed.
    WorkflowRun,
    /// A person dispatched the reporter.
    WorkflowDispatch,
}

impl TriggerEvent {
    const NAMES: &'static [&'static str] = &["workflow_run", "workflow_dispatch"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::WorkflowRun => "workflow_run",
            Self::WorkflowDispatch => "workflow_dispatch",
        }
    }
}

/// How the reporter was asked to publish.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerMode {
    /// After an ingestion completed.
    Automatic,
    /// A dispatched re-evaluation of current `main`.
    Reconcile,
    /// A dispatched release of one environment's suppression.
    Resume,
}

impl TriggerMode {
    const NAMES: &'static [&'static str] = &["automatic", "reconcile", "resume"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Reconcile => "reconcile",
            Self::Resume => "resume",
        }
    }
}

/// A workflow run attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunAttempt {
    pub run_id: u64,
    pub attempt: u64,
}

/// The event and mode behind a proposal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    pub event: TriggerEvent,
    pub mode: TriggerMode,
    /// The ingestion run that woke an automatic evaluation.
    pub ingestion: Option<RunAttempt>,
    /// The closed pull request a resume names.
    pub closed_pr: Option<u64>,
}

/// The evaluation's preview artifact. Its ID is known only after upload,
/// which happens after the proposal is written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalArtifact {
    pub run_id: u64,
    pub name: String,
    pub artifact_id: Option<u64>,
    pub expires: Option<String>,
}

/// One environment's proposed report.
#[derive(Debug, Clone, PartialEq)]
pub struct ProposedReport {
    pub environment: ReportEnvironment,
    /// `incomplete` when this environment's coverage was not read
    /// completely; its comment and spec then say so and name the
    /// interruptions. Completeness never decides whether a report publishes.
    pub verdict: CoverageVerdict,
    /// Active findings this evaluation established
    /// ([`super::model::EnvironmentReport::established_active`]); delivery opens a new
    /// episode only when positive.
    pub active: u64,
    /// The generated spec, rendered with the evaluation date and no suffix;
    /// [`Self::episode_spec`] gives the bytes for a reserved episode.
    pub spec: String,
    /// The comment with the no-link preview line.
    pub comment: String,
    pub history: Vec<FindingRecord>,
    pub plan_digests: Vec<String>,
    pub policy_digest: Option<ObjectId>,
    pub boundary: Option<ObjectId>,
}

impl ProposedReport {
    /// SHA-256 of the comment's semantic content.
    pub fn comment_digest(&self) -> String {
        semantic_comment_digest(&self.comment)
    }

    /// The spec for the episode reserved at `date` with `suffix`: the
    /// template with its frontmatter `name` and `date` rewritten. `None` when
    /// the template does not have the generated frontmatter.
    pub fn episode_spec(&self, date: &str, suffix: Option<u32>) -> Option<String> {
        let rest = self.spec.strip_prefix("---\n")?;
        let end = rest.find("\n---\n")?;
        let (frontmatter, body) = rest.split_at(end);
        let name = format!("name: {}-failures", self.environment.slug());
        let mut lines: Vec<String> = Vec::new();
        let mut named = false;
        for line in frontmatter.split('\n') {
            if line == name && !named {
                named = true;
                lines.push(format!("{name}{}", suffix.map(|number| format!("-{number}")).unwrap_or_default()));
                lines.push(format!("date: {date}"));
            } else if !line.starts_with("date: ") {
                lines.push(line.to_owned());
            }
        }
        named.then(|| format!("---\n{}{body}", lines.join("\n")))
    }

    /// The comment to post: the proposal's comment with `artifact`'s link in
    /// place of the no-link line.
    pub fn comment_with(&self, repository: &str, artifact: Option<&ArtifactLink>) -> String {
        replace_artifact_line(&self.comment, &artifact_line(repository, artifact))
    }
}

/// SHA-256 of a comment body with its preview line replaced by the no-link
/// line, so two comments that differ only in the transient artifact link
/// have the same digest.
pub fn semantic_comment_digest(body: &str) -> String {
    let neutral = replace_artifact_line(body, &artifact_line("", None));
    biscuit_hash::sha256_hash_bytes(neutral.as_bytes())
}

/// The preview line [`render::comment_body`] writes for `artifact`, newline
/// included.
fn artifact_line(repository: &str, artifact: Option<&ArtifactLink>) -> String {
    render::artifact_line(&RenderContext { repository: repository.to_owned(), artifact: artifact.cloned(), ..RenderContext::default() })
}

/// `body` with its first preview line replaced by `line`.
fn replace_artifact_line(body: &str, line: &str) -> String {
    let mut out = String::with_capacity(body.len() + line.len());
    let mut replaced = false;
    for current in body.split_inclusive('\n') {
        if !replaced && current.starts_with(ARTIFACT_LINE_PREFIX) {
            out.push_str(line);
            replaced = true;
        } else {
            out.push_str(current);
        }
    }
    out
}

/// `ci_failure_report_proposal` version 1.
#[derive(Debug, Clone, PartialEq)]
pub struct ReportProposal {
    /// `owner/name`.
    pub repository: String,
    pub repository_id: u64,
    pub trigger: Trigger,
    /// The reporter run that evaluated, whose artifact holds this proposal.
    pub evaluator: RunAttempt,
    /// The pinned `main` head.
    pub evaluated_head: ObjectId,
    /// At most one per environment.
    pub reports: Vec<ProposedReport>,
    /// Every mutable input the evaluation consulted.
    pub read_set: ReadSet,
    pub artifact: ProposalArtifact,
}

/// What [`ReportProposal::build`] needs beyond the evaluation.
#[derive(Debug, Clone)]
pub struct ProposalContext<'a> {
    pub repository: String,
    pub repository_id: u64,
    pub trigger: Trigger,
    pub evaluator: RunAttempt,
    pub artifact: ProposalArtifact,
    /// UTC `YYYY-MM-DD` of this evaluation, the date a new episode reserves.
    pub date: String,
    /// Values redacted from every rendered string.
    pub secrets: Vec<String>,
    /// Recognizes the `main/` cell index keys and run records a finding's
    /// evidence came from.
    pub keys: &'a Keys,
}

impl ReportProposal {
    /// Renders `evaluation` into a proposal, one report per environment. An
    /// incomplete environment still proposes its verified findings, marked
    /// incomplete; the evaluation-wide `complete` flag is not consulted.
    ///
    /// # Errors
    ///
    /// The proposal breaks an invariant (for example, a resume over more
    /// than one environment) or is larger than [`Self::MAX_BYTES`].
    pub fn build(evaluation: &FailureReportEvaluation, context: &ProposalContext<'_>) -> Result<Self, DocumentError> {
        let render = RenderContext {
            repository: context.repository.clone(),
            date: context.date.clone(),
            suffix: None,
            artifact: None,
            secrets: context.secrets.clone(),
        };
        let reports = evaluation
            .reports
            .iter()
            .map(|report| {
                let mut history: Vec<FindingRecord> = report
                    .findings
                    .iter()
                    .map(|finding| {
                        let cited = finding.latest.iter().map(|latest| &latest.citation).chain(&finding.first_observed);
                        let sources = cited.filter_map(|citation| RetainedSource::of_citation(citation, context.keys)).collect();
                        FindingRecord::from_finding(finding, sources, &evaluation.head)
                    })
                    .collect();
                // Findings are sorted active first, so the bound drops
                // settled history before active work.
                history.truncate(MAX_FINDINGS);
                ProposedReport {
                    environment: report.environment,
                    verdict: report.verdict,
                    active: report.established_active().count() as u64,
                    spec: render::fix_spec(report, &render),
                    comment: render::comment_body(report, &render),
                    history,
                    plan_digests: report.plan_digests.clone(),
                    policy_digest: match &report.threshold {
                        ThresholdState::Known(threshold) => Some(threshold.config_blob.clone()),
                        ThresholdState::Unavailable { .. } => None,
                    },
                    boundary: report.boundary.clone(),
                }
            })
            .collect();
        let proposal = Self {
            repository: context.repository.clone(),
            repository_id: context.repository_id,
            trigger: context.trigger.clone(),
            evaluator: context.evaluator,
            evaluated_head: evaluation.head.clone(),
            reports,
            read_set: evaluation.read_set.clone(),
            artifact: context.artifact.clone(),
        };
        proposal.to_canonical()?;
        Ok(proposal)
    }

    /// Loads `proposal.json`.
    ///
    /// # Errors
    ///
    /// Every located problem, or an incompatible version.
    pub fn parse(bytes: &[u8]) -> Result<Self, DocumentError> {
        Self::load(bytes)
    }

    /// Canonical JSON and a trailing newline.
    ///
    /// # Errors
    ///
    /// An invariant problem, or `document-too-large`.
    pub fn to_bytes(&self) -> Result<Vec<u8>, DocumentError> {
        let mut text = self.to_canonical()?;
        text.push('\n');
        Ok(text.into_bytes())
    }

    /// SHA-256 of the canonical document, which binds the publisher to the
    /// exact proposal the evaluation wrote.
    ///
    /// # Errors
    ///
    /// As [`Self::to_bytes`].
    pub fn content_digest(&self) -> Result<String, DocumentError> {
        self.digest().map(|(digest, _)| digest)
    }

    /// The proposed report for `environment`.
    pub fn report(&self, environment: ReportEnvironment) -> Option<&ProposedReport> {
        self.reports.iter().find(|report| report.environment == environment)
    }
}

const ENVIRONMENT_NAMES: &[&str] = &["windows-latest", "wsl2-ubuntu"];
const VERDICT_NAMES: &[&str] = &["green", "scope-clear", "active", "incomplete"];

fn run_attempt(value: &Json, at: &str) -> Result<RunAttempt, Vec<Problem>> {
    nested(value, at, "run attempt", |run| {
        let run_id = run.required("run_id", positive);
        let attempt = run.required("attempt", positive);
        Some(RunAttempt { run_id: run_id?, attempt: attempt? })
    })
}

fn write_run_attempt(run: RunAttempt) -> Json {
    let mut object = Object::new();
    object.insert("run_id", Json::uint(run.run_id)).insert("attempt", Json::uint(run.attempt));
    Json::Object(object)
}

fn bounded(limit: usize) -> impl Fn(&Json, &str) -> Result<String, Vec<Problem>> {
    move |value, at| {
        let text = string(value, at)?;
        if text.len() > limit {
            return Err(invalid(at, format_args!("is longer than {limit} bytes")));
        }
        Ok(text)
    }
}

fn read_report(report: &mut Fields<'_>) -> Option<ProposedReport> {
    let environment = report.required("environment", |value, at| {
        let name = one_of(ENVIRONMENT_NAMES)(value, at)?;
        ReportEnvironment::parse(&name).ok_or_else(Vec::new)
    });
    let verdict = report.required("verdict", |value, at| {
        let name = one_of(VERDICT_NAMES)(value, at)?;
        Ok(match name.as_str() {
            "green" => CoverageVerdict::Green,
            "scope-clear" => CoverageVerdict::ScopeClear,
            "active" => CoverageVerdict::Active,
            _ => CoverageVerdict::Incomplete,
        })
    });
    let active = report.required("active", count);
    let spec = report.required("spec", bounded(SPEC_MAX_BYTES));
    let comment = report.required("comment", bounded(COMMENT_MAX_BYTES));
    let history = report.required("history", findings);
    let plan_digests = report.required("plan_digests", |value, at| array(value, at, text));
    let policy_digest = report.nullable("policy_digest", object_id);
    let boundary = report.nullable("boundary", object_id);
    Some(ProposedReport {
        environment: environment?,
        verdict: verdict?,
        active: active?,
        spec: spec?,
        comment: comment?,
        history: history?,
        plan_digests: plan_digests?,
        policy_digest: policy_digest?,
        boundary: boundary?,
    })
}

fn write_report(report: &ProposedReport) -> Json {
    let mut object = Object::new();
    object
        .insert("environment", report.environment.environment())
        .insert("verdict", report.verdict.as_str())
        .insert("active", Json::uint(report.active))
        .insert("spec", report.spec.as_str())
        .insert("comment", report.comment.as_str())
        .insert("history", write_findings(&report.history))
        .insert("plan_digests", Json::Array(report.plan_digests.iter().map(|digest| Json::string(digest)).collect()))
        .insert("policy_digest", optional_id(report.policy_digest.as_ref()))
        .insert("boundary", optional_id(report.boundary.as_ref()));
    Json::Object(object)
}

impl Document for ReportProposal {
    const KIND: &'static str = "ci_failure_report_proposal";
    const MAX_BYTES: usize = 4 * 1024 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let repository = fields.required("repository", |value, at| {
            let name = string(value, at)?;
            let valid = name.split_once('/').is_some_and(|(owner, repo)| {
                let part = |text: &str| {
                    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.'))
                };
                part(owner) && part(repo)
            });
            if valid { Ok(name) } else { Err(invalid(at, "must be an owner/name repository")) }
        });
        let repository_id = fields.required("repository_id", positive);
        let trigger = fields.required("trigger", |value, at| {
            nested(value, at, "trigger", |trigger| {
                let event = trigger.required("event", one_of(TriggerEvent::NAMES));
                let mode = trigger.required("mode", one_of(TriggerMode::NAMES));
                let ingestion = trigger.nullable("ingestion", run_attempt);
                let closed_pr = trigger.nullable("closed_pr", positive);
                Some(Trigger {
                    event: if event? == "workflow_run" { TriggerEvent::WorkflowRun } else { TriggerEvent::WorkflowDispatch },
                    mode: match mode?.as_str() {
                        "automatic" => TriggerMode::Automatic,
                        "reconcile" => TriggerMode::Reconcile,
                        _ => TriggerMode::Resume,
                    },
                    ingestion: ingestion?,
                    closed_pr: closed_pr?,
                })
            })
        });
        let evaluator = fields.required("evaluator", run_attempt);
        let evaluated_head = fields.required("evaluated_head", object_id);
        let reports =
            fields.required("reports", |value, at| array(value, at, |value, at| nested(value, at, "proposed report", read_report)));
        let read_set = fields.required("read_set", read_set);
        let artifact = fields.required("artifact", |value, at| {
            nested(value, at, "artifact", |artifact| {
                let run_id = artifact.required("run_id", positive);
                let name = artifact.required("name", text);
                let artifact_id = artifact.nullable("artifact_id", positive);
                let expires = artifact.nullable("expires", text);
                Some(ProposalArtifact { run_id: run_id?, name: name?, artifact_id: artifact_id?, expires: expires? })
            })
        });
        Some(Self {
            repository: repository?,
            repository_id: repository_id?,
            trigger: trigger?,
            evaluator: evaluator?,
            evaluated_head: evaluated_head?,
            reports: reports?,
            read_set: read_set?,
            artifact: artifact?,
        })
    }

    fn body(&self) -> Object {
        let mut trigger = Object::new();
        trigger
            .insert("event", self.trigger.event.as_str())
            .insert("mode", self.trigger.mode.as_str())
            .insert("ingestion", self.trigger.ingestion.map_or(Json::Null, write_run_attempt))
            .insert("closed_pr", self.trigger.closed_pr.map_or(Json::Null, Json::uint));
        let mut artifact = Object::new();
        artifact
            .insert("run_id", Json::uint(self.artifact.run_id))
            .insert("name", self.artifact.name.as_str())
            .insert("artifact_id", self.artifact.artifact_id.map_or(Json::Null, Json::uint))
            .insert("expires", self.artifact.expires.as_deref().map_or(Json::Null, Json::string));
        let mut body = Object::new();
        body.insert("repository", self.repository.as_str())
            .insert("repository_id", Json::uint(self.repository_id))
            .insert("trigger", Json::Object(trigger))
            .insert("evaluator", write_run_attempt(self.evaluator))
            .insert("evaluated_head", self.evaluated_head.0.as_str())
            .insert("reports", Json::Array(self.reports.iter().map(write_report).collect()))
            .insert("read_set", write_read_set(&self.read_set))
            .insert("artifact", Json::Object(artifact));
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut add = |pointer: &str, detail: String| {
            problems.push(Problem::new("integrity", pointer, format!("integrity: {pointer} {detail}")));
        };
        let trigger = &self.trigger;
        let automatic = trigger.event == TriggerEvent::WorkflowRun;
        if automatic != (trigger.mode == TriggerMode::Automatic) || automatic != trigger.ingestion.is_some() {
            add("/trigger", "pairs a workflow_run with automatic mode and an ingestion run, and nothing else".to_owned());
        }
        if (trigger.mode == TriggerMode::Resume) != trigger.closed_pr.is_some() {
            add("/trigger/closed_pr", "is required for a resume and only for a resume".to_owned());
        }
        if trigger.mode == TriggerMode::Resume && self.reports.len() != 1 {
            add("/reports", "must hold exactly one environment for a resume".to_owned());
        }
        let unique: BTreeSet<ReportEnvironment> = self.reports.iter().map(|report| report.environment).collect();
        if unique.len() != self.reports.len() || self.reports.is_empty() {
            add("/reports", "must name each environment at most once, and at least one".to_owned());
        }
        let placeholder = artifact_line("", None);
        for (index, report) in self.reports.iter().enumerate() {
            let at = child_pointer("/reports", &index.to_string());
            let lines: Vec<&str> =
                report.comment.split_inclusive('\n').filter(|line| line.starts_with(ARTIFACT_LINE_PREFIX)).collect();
            if !report.comment.starts_with(&render::comment_marker(report.environment)) || lines.first() != Some(&placeholder.as_str()) {
                add(&at, "has a comment without its environment's marker and the no-link preview line".to_owned());
            }
            if report.episode_spec("2000-01-01", None).is_none() {
                add(&at, "has a spec without the generated frontmatter".to_owned());
            }
            if report.history.len() > MAX_FINDINGS {
                add(&at, format!("holds more than {MAX_FINDINGS} findings"));
            }
            if let Some(date) = report.spec.lines().find_map(|line| line.strip_prefix("date: "))
                && !is_date(date)
            {
                add(&at, "has a spec dated with something other than YYYY-MM-DD".to_owned());
            }
        }
        for (index, report) in self.reports.iter().enumerate() {
            problems.extend(measurement_problems(&report.history, &child_pointer(&child_pointer("/reports", &index.to_string()), "history")));
        }
        problems
    }
}
