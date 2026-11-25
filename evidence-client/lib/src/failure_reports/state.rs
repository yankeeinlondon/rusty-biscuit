//! The delivery state of one environment's failure report
//! (`ci_failure_report_state` version 1): which episode is open, how far its
//! delivery got, what was last published, and the finding history the next
//! evaluation carries forward.
//!
//! One document per environment lives at the root of [`STATE_BRANCH`]
//! (`windows-latest.json`, `wsl2-ubuntu.json`), written only by signed
//! expected-head commits of the reporting App (see [`super::delivery`]).
//! The document is strict like every evidence document: `kind` and
//! `schema_version` first, unknown fields refused, `null` distinct from
//! absent, and every list bounded so a document can never grow past
//! [`DeliveryState::MAX_BYTES`]. Diagnostic text is never stored; evidence
//! stays where it was recorded and is cited by key and digest.

use std::collections::BTreeSet;

use crate::canonical::python::{Infinity, float_repr};
use crate::canonical::{Json, Number, Object, Problem, child_pointer};
use crate::contracts::{Document, DocumentError, Fields, array, count, git_object, nested, one_of, positive, sha256, string};
use crate::run_records::contracts::RECORD_MEMBER;
use crate::git_inputs::ObjectId;
use crate::keys::CellKey;
use crate::qualification::ConsultedVersion;
use crate::storage::{ETag, ObjectKey};

use super::discovery::ConsultedListing;
use super::model::{
    EvidenceCitation, Finding, FindingKey, FindingKind, FindingStatus, LatestEvidence, ReportEnvironment, SlowMeasurement, Threshold,
};
use super::reconcile::{ReadSet, RetainedFinding, RetainedSource};
use super::render::ArtifactLink;

/// The dedicated branch holding one state document per environment.
pub const STATE_BRANCH: &str = "ci/report-state";
/// The branch every report is based on and proposed against.
pub const MAIN_BRANCH: &str = "main";

/// The most findings one state document retains.
pub const MAX_FINDINGS: usize = 512;
/// The most earliest-attempt citations retained per finding.
pub const MAX_CITATIONS: usize = 16;
/// The most resolving observation IDs retained per finding.
pub const MAX_RESOLVED_BY: usize = 32;
/// The most impacted cells retained per finding.
pub const MAX_IMPACTED_CELLS: usize = 256;
/// The most evidence sources (cell index keys and run records) retained per
/// finding.
pub const MAX_SOURCES: usize = 32;
/// The byte bound of one stored text (a reason, a citation member).
pub const MAX_TEXT_BYTES: usize = 1024;
/// The largest episode suffix tried before reservation gives up.
pub const MAX_SUFFIX: u32 = 99;

/// The state document's path on [`STATE_BRANCH`].
pub fn state_path(environment: ReportEnvironment) -> String {
    format!("{}.json", environment.environment())
}

/// `ci/os-failures/{os}/{date}[-N]`.
pub fn episode_branch(environment: ReportEnvironment, date: &str, suffix: Option<u32>) -> String {
    format!("ci/os-failures/{}/{date}{}", environment.slug(), suffix_text(suffix))
}

/// `fixes/{date}-{os}-failures[-N]/spec.md`.
pub fn episode_spec_path(environment: ReportEnvironment, date: &str, suffix: Option<u32>) -> String {
    format!("fixes/{}/spec.md", episode_name(environment, date, suffix))
}

/// The fix directory name, `{date}-{os}-failures[-N]`.
pub fn episode_name(environment: ReportEnvironment, date: &str, suffix: Option<u32>) -> String {
    format!("{date}-{}-failures{}", environment.slug(), suffix_text(suffix))
}

/// The date and suffix an episode branch name spells, if it is one.
pub fn parse_episode_branch(environment: ReportEnvironment, branch: &str) -> Option<(String, Option<u32>)> {
    let rest = branch.strip_prefix(&format!("ci/os-failures/{}/", environment.slug()))?;
    let (date, suffix) = match rest.get(10..) {
        Some("") => (rest, None),
        Some(tail) => {
            let digits = tail.strip_prefix('-')?;
            let number: u32 = digits.parse().ok().filter(|number| *number >= 2)?;
            (number.to_string() == digits).then_some(())?;
            (&rest[..10], Some(number))
        }
        None => return None,
    };
    is_date(date).then(|| (date.to_owned(), suffix))
}

fn suffix_text(suffix: Option<u32>) -> String {
    suffix.map(|number| format!("-{number}")).unwrap_or_default()
}

/// `YYYY-MM-DD` with a plausible month and day.
pub fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| text.get(range).filter(|part| part.bytes().all(|byte| byte.is_ascii_digit()));
    let (Some(_), Some(month), Some(day)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return false;
    };
    matches!(month.parse::<u8>(), Ok(1..=12)) && matches!(day.parse::<u8>(), Ok(1..=31))
}

/// A delivery's pending intent: the verified boundary it last reached.
/// Ordered; a stage implies every earlier one was verified.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage {
    /// The episode name and base are saved; nothing outward is verified.
    Reserved,
    /// The signed genesis commit holding the spec is on the report branch.
    SpecVerified,
    /// The App's draft pull request exists.
    DraftVerified,
    /// The marked comment holds the intended content.
    CommentVerified,
    /// Delivery finished: the state holds no pending intent. Never stored.
    Complete,
}

impl Stage {
    /// The stages a stored pending intent may name.
    pub const STORED: &'static [&'static str] = &["reserved", "spec-verified", "draft-verified", "comment-verified"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Reserved => "reserved",
            Self::SpecVerified => "spec-verified",
            Self::DraftVerified => "draft-verified",
            Self::CommentVerified => "comment-verified",
            Self::Complete => "complete",
        }
    }

    fn parse(text: &str) -> Option<Self> {
        [Self::Reserved, Self::SpecVerified, Self::DraftVerified, Self::CommentVerified, Self::Complete]
            .into_iter()
            .find(|stage| stage.as_str() == text)
    }
}

impl std::fmt::Display for Stage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

/// How an episode's pull request ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EpisodeEnd {
    Merged,
    /// Closed without merging: replacements are suppressed until a matching
    /// resume.
    Closed,
}

impl EpisodeEnd {
    const NAMES: &'static [&'static str] = &["merged", "closed"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Merged => "merged",
            Self::Closed => "closed",
        }
    }
}

/// One report episode: a reserved branch and spec path, and the pull
/// request and comment delivery created for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Episode {
    /// UTC date of the first publication attempt.
    pub date: String,
    /// `None` for the first episode of a date; otherwise at least 2.
    pub suffix: Option<u32>,
    /// Always [`episode_branch`] of the date and suffix.
    pub branch: String,
    /// Always [`episode_spec_path`] of the date and suffix.
    pub spec_path: String,
    /// The `main` commit the branch was reserved at.
    pub base: ObjectId,
    /// The App-signed commit that wrote the spec, once verified.
    pub genesis: Option<ObjectId>,
    pub pull_request: Option<u64>,
    /// SHA-256 of the draft body as created; a different live body is a
    /// developer edit.
    pub body_digest: Option<String>,
    /// The marked workflow comment's ID.
    pub comment: Option<u64>,
    /// Why a developer took over the branch. Sticky: once set, never cleared
    /// for this episode.
    pub handoff: Option<String>,
    /// `None` while the pull request is open (or not yet created).
    pub end: Option<EpisodeEnd>,
}

impl Episode {
    /// A freshly reserved episode.
    pub fn reserved(environment: ReportEnvironment, date: &str, suffix: Option<u32>, base: ObjectId) -> Self {
        Self {
            date: date.to_owned(),
            suffix,
            branch: episode_branch(environment, date, suffix),
            spec_path: episode_spec_path(environment, date, suffix),
            base,
            genesis: None,
            pull_request: None,
            body_digest: None,
            comment: None,
            handoff: None,
            end: None,
        }
    }

    pub fn is_open(&self) -> bool {
        self.end.is_none()
    }
}

/// A closed-unmerged pull request that suppresses replacement episodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suppression {
    pub closed_pr: u64,
}

/// Whether a resume request still waits for actionable work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResumeState {
    /// Saved without actionable work; the next actionable evaluation uses it.
    Pending,
    /// Released suppression for one new episode.
    Consumed,
}

impl ResumeState {
    const NAMES: &'static [&'static str] = &["pending", "consumed"];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Consumed => "consumed",
        }
    }
}

/// An explicit resume naming the closed pull request it releases.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resume {
    pub closed_pr: u64,
    pub state: ResumeState,
}

/// A delivery in progress. Saved before the first outward write of each
/// step, so a restarted run can find what it may already have written.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// Never [`Stage::Complete`].
    pub stage: Stage,
    pub evaluated_head: ObjectId,
    /// SHA-256 of the episode's spec bytes.
    pub spec_digest: String,
    /// SHA-256 of the comment's semantic content (see
    /// [`super::proposal::semantic_comment_digest`]).
    pub comment_digest: String,
    /// The finding history saved when this delivery completes.
    pub history: Vec<FindingRecord>,
}

/// What the last completed delivery published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivered {
    pub evaluated_head: ObjectId,
    pub comment_digest: String,
    /// The preview link the comment currently carries; kept while the
    /// semantic content is unchanged.
    pub artifact: Option<ArtifactLink>,
}

/// One finding as retained between evaluations: identity, status, timing,
/// and evidence references, never diagnostic text.
#[derive(Debug, Clone, PartialEq)]
pub struct FindingRecord {
    pub key: FindingKey,
    pub status: FindingStatus,
    pub reason: String,
    /// At most [`MAX_IMPACTED_CELLS`]; the rest are counted in
    /// `impacted_cells_omitted`.
    pub impacted_cells: Vec<CellKey>,
    pub impacted_cells_omitted: u64,
    /// The minimal earliest attempt set, at most [`MAX_CITATIONS`].
    pub first_observed: Vec<EvidenceCitation>,
    pub first_observed_gap: Option<String>,
    pub latest: Option<LatestEvidence>,
    /// The slow measurement and the threshold it was judged by. A later
    /// evaluation compares this threshold with its own to explain a
    /// reclassification, so it must survive when the report bytes do not.
    pub duration: Option<SlowMeasurement>,
    /// At most [`MAX_RESOLVED_BY`]; the rest are counted in
    /// `resolved_by_omitted`.
    pub resolved_by: Vec<String>,
    pub resolved_by_omitted: u64,
    /// Where the evidence is stored: `main/` cell index keys and the run
    /// records of builds, reread by point lookup while the finding is open.
    pub sources: Vec<RetainedSource>,
    /// The evaluated head the finding was last reported at.
    pub last_seen: ObjectId,
}

impl FindingRecord {
    /// Bounds `finding` to what state retains. Truncated earliest attempts
    /// are named in the gap, and truncated impacted cells and resolving IDs
    /// are counted, so a reader knows a list is not complete.
    pub fn from_finding(finding: &Finding, sources: Vec<RetainedSource>, head: &ObjectId) -> Self {
        let mut first_observed = finding.first_observed.clone();
        let mut gap = finding.first_observed_gap.clone();
        if first_observed.len() > MAX_CITATIONS {
            let omitted = first_observed.len() - MAX_CITATIONS;
            first_observed.truncate(MAX_CITATIONS);
            let note = format!("{omitted} more earliest attempts are not retained");
            gap = Some(match gap {
                Some(gap) => format!("{gap}; {note}"),
                None => note,
            });
        }
        let mut sources = sources;
        sources.sort();
        sources.dedup();
        sources.truncate(MAX_SOURCES);
        Self {
            key: finding.key.clone(),
            status: finding.status,
            reason: bounded_text(&finding.reason),
            impacted_cells: finding.impacted_cells.iter().take(MAX_IMPACTED_CELLS).cloned().collect(),
            impacted_cells_omitted: finding.impacted_cells_omitted + omitted(finding.impacted_cells.len(), MAX_IMPACTED_CELLS),
            first_observed: first_observed.iter().map(bounded_citation).collect(),
            first_observed_gap: gap.map(|gap| bounded_text(&gap)),
            latest: finding.latest.as_ref().map(|latest| LatestEvidence {
                citation: bounded_citation(&latest.citation),
                coverage: bounded_text(&latest.coverage),
                decision: bounded_text(&latest.decision),
            }),
            duration: finding.duration.as_ref().map(|duration| SlowMeasurement {
                outcome: bounded_text(&duration.outcome),
                reclassified: duration.reclassified.as_deref().map(bounded_text),
                ..duration.clone()
            }),
            resolved_by: finding.resolved_by.iter().take(MAX_RESOLVED_BY).map(|id| bounded_text(id)).collect(),
            resolved_by_omitted: finding.resolved_by_omitted + omitted(finding.resolved_by.len(), MAX_RESOLVED_BY),
            sources,
            last_seen: head.clone(),
        }
    }

    /// The finding the next evaluation carries forward.
    pub fn to_retained(&self, environment: ReportEnvironment) -> RetainedFinding {
        RetainedFinding {
            environment,
            finding: Finding {
                key: self.key.clone(),
                status: self.status,
                reason: self.reason.clone(),
                impacted_cells: self.impacted_cells.clone(),
                impacted_cells_omitted: self.impacted_cells_omitted,
                diagnostic: None,
                first_observed: self.first_observed.clone(),
                first_observed_gap: self.first_observed_gap.clone(),
                latest: self.latest.clone(),
                duration: self.duration.clone(),
                resolved_by: self.resolved_by.clone(),
                resolved_by_omitted: self.resolved_by_omitted,
            },
            sources: self.sources.clone(),
        }
    }
}

fn omitted(length: usize, bound: usize) -> u64 {
    length.saturating_sub(bound) as u64
}

fn bounded_text(text: &str) -> String {
    if text.len() <= MAX_TEXT_BYTES {
        return text.to_owned();
    }
    let mut end = MAX_TEXT_BYTES - '…'.len_utf8();
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

fn bounded_citation(citation: &EvidenceCitation) -> EvidenceCitation {
    EvidenceCitation {
        observation: citation.observation.as_deref().map(bounded_text),
        key: citation.key.as_deref().map(bounded_text),
        digest: citation.digest.as_deref().map(bounded_text),
        ..citation.clone()
    }
}

/// `ci_failure_report_state` version 1: one environment's delivery state.
#[derive(Debug, Clone, PartialEq)]
pub struct DeliveryState {
    pub environment: ReportEnvironment,
    /// The current or most recent episode.
    pub episode: Option<Episode>,
    pub suppression: Option<Suppression>,
    pub resume: Option<Resume>,
    /// The finding history of the last completed delivery.
    pub history: Vec<FindingRecord>,
    /// The evaluation facts of the last completed delivery.
    pub evaluated_head: Option<ObjectId>,
    pub plan_digests: Vec<String>,
    /// The slow-threshold configuration blob in force.
    pub policy_digest: Option<ObjectId>,
    pub boundary: Option<ObjectId>,
    pub consulted: ReadSet,
    pub pending: Option<Pending>,
    pub delivered: Option<Delivered>,
}

impl DeliveryState {
    /// The state of an environment that has never been delivered.
    pub fn empty(environment: ReportEnvironment) -> Self {
        Self {
            environment,
            episode: None,
            suppression: None,
            resume: None,
            history: Vec::new(),
            evaluated_head: None,
            plan_digests: Vec::new(),
            policy_digest: None,
            boundary: None,
            consulted: ReadSet::default(),
            pending: None,
            delivered: None,
        }
    }

    /// Loads a stored document.
    ///
    /// # Errors
    ///
    /// Every located problem, or an incompatible version.
    pub fn parse(bytes: &[u8]) -> Result<Self, DocumentError> {
        Self::load(bytes)
    }

    /// The stored bytes: canonical JSON and a trailing newline, so a
    /// document read and written again is byte-for-byte unchanged.
    ///
    /// # Errors
    ///
    /// An invariant problem, or `document-too-large`.
    pub fn to_bytes(&self) -> Result<Vec<u8>, DocumentError> {
        let mut text = self.to_canonical()?;
        text.push('\n');
        Ok(text.into_bytes())
    }

    /// The history as findings the next evaluation carries forward
    /// ([`super::FailureReportRequest::retained`]).
    pub fn retained(&self) -> Vec<RetainedFinding> {
        self.history.iter().map(|record| record.to_retained(self.environment)).collect()
    }

    /// The open episode, if any.
    pub fn open_episode(&self) -> Option<&Episode> {
        self.episode.as_ref().filter(|episode| episode.is_open())
    }
}

const ENVIRONMENT_NAMES: &[&str] = &["windows-latest", "wsl2-ubuntu"];
const STATUS_NAMES: &[&str] = &["failing", "conflicting", "slow", "resolved", "no-longer-applicable", "unverified"];

impl Document for DeliveryState {
    const KIND: &'static str = "ci_failure_report_state";
    const MAX_BYTES: usize = 1024 * 1024;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let environment = fields.required("environment", environment);
        let episode = fields.nullable("episode", |value, at| nested(value, at, "episode", read_episode));
        let suppression = fields.nullable("suppression", |value, at| {
            nested(value, at, "suppression", |suppression| {
                Some(Suppression { closed_pr: suppression.required("closed_pr", positive)? })
            })
        });
        let resume = fields.nullable("resume", |value, at| {
            nested(value, at, "resume", |resume| {
                let closed_pr = resume.required("closed_pr", positive);
                let state = resume.required("state", one_of(ResumeState::NAMES));
                let state = match state?.as_str() {
                    "pending" => ResumeState::Pending,
                    _ => ResumeState::Consumed,
                };
                Some(Resume { closed_pr: closed_pr?, state })
            })
        });
        let history = fields.required("history", findings);
        let evaluated_head = fields.nullable("evaluated_head", object_id);
        let plan_digests = fields.required("plan_digests", |value, at| array(value, at, text));
        let policy_digest = fields.nullable("policy_digest", object_id);
        let boundary = fields.nullable("boundary", object_id);
        let consulted = fields.required("consulted", read_set);
        let pending = fields.nullable("pending", |value, at| nested(value, at, "pending delivery", read_pending));
        let delivered = fields.nullable("delivered", |value, at| {
            nested(value, at, "delivered report", |delivered| {
                let evaluated_head = delivered.required("evaluated_head", object_id);
                let comment_digest = delivered.required("comment_digest", sha256);
                let artifact = delivered.nullable("artifact", artifact_link);
                Some(Delivered { evaluated_head: evaluated_head?, comment_digest: comment_digest?, artifact: artifact? })
            })
        });
        Some(Self {
            environment: environment?,
            episode: episode?,
            suppression: suppression?,
            resume: resume?,
            history: history?,
            evaluated_head: evaluated_head?,
            plan_digests: plan_digests?,
            policy_digest: policy_digest?,
            boundary: boundary?,
            consulted: consulted?,
            pending: pending?,
            delivered: delivered?,
        })
    }

    fn body(&self) -> Object {
        let mut body = Object::new();
        body.insert("environment", self.environment.environment())
            .insert("episode", self.episode.as_ref().map_or(Json::Null, write_episode))
            .insert(
                "suppression",
                self.suppression.as_ref().map_or(Json::Null, |suppression| {
                    let mut object = Object::new();
                    object.insert("closed_pr", Json::uint(suppression.closed_pr));
                    Json::Object(object)
                }),
            )
            .insert(
                "resume",
                self.resume.as_ref().map_or(Json::Null, |resume| {
                    let mut object = Object::new();
                    object.insert("closed_pr", Json::uint(resume.closed_pr)).insert("state", resume.state.as_str());
                    Json::Object(object)
                }),
            )
            .insert("history", write_findings(&self.history))
            .insert("evaluated_head", optional_id(self.evaluated_head.as_ref()))
            .insert("plan_digests", Json::Array(self.plan_digests.iter().map(|digest| Json::string(digest)).collect()))
            .insert("policy_digest", optional_id(self.policy_digest.as_ref()))
            .insert("boundary", optional_id(self.boundary.as_ref()))
            .insert("consulted", write_read_set(&self.consulted))
            .insert("pending", self.pending.as_ref().map_or(Json::Null, write_pending))
            .insert(
                "delivered",
                self.delivered.as_ref().map_or(Json::Null, |delivered| {
                    let mut object = Object::new();
                    object
                        .insert("evaluated_head", delivered.evaluated_head.0.as_str())
                        .insert("comment_digest", delivered.comment_digest.as_str())
                        .insert("artifact", delivered.artifact.as_ref().map_or(Json::Null, write_artifact_link));
                    Json::Object(object)
                }),
            );
        body
    }

    fn invariants(&self) -> Vec<Problem> {
        let mut problems = Vec::new();
        let mut add = |name: &str, detail: &str| {
            problems.push(Problem::new("integrity", &child_pointer("", name), format!("integrity: /{name} {detail}")));
        };
        if let Some(episode) = &self.episode {
            if episode.branch != episode_branch(self.environment, &episode.date, episode.suffix)
                || episode.spec_path != episode_spec_path(self.environment, &episode.date, episode.suffix)
            {
                add("episode", "names a branch or spec path that its date and suffix do not spell");
            }
            if episode.is_open() && self.pending.is_none() && (episode.genesis.is_none() || episode.pull_request.is_none() || episode.comment.is_none())
            {
                add("episode", "is open without a pending delivery but lacks its genesis, pull request, or comment");
            }
            if episode.handoff.is_some() && episode.pull_request.is_none() {
                add("episode", "records a handoff without a pull request");
            }
        }
        if let Some(pending) = &self.pending {
            match self.open_episode() {
                None => add("pending", "requires an open episode"),
                Some(episode) => {
                    let missing = (pending.stage >= Stage::SpecVerified && episode.genesis.is_none())
                        || (pending.stage >= Stage::DraftVerified && episode.pull_request.is_none())
                        || (pending.stage >= Stage::CommentVerified && episode.comment.is_none());
                    if missing {
                        add("pending", "names a stage whose verified result the episode does not record");
                    }
                }
            }
            if pending.history.len() > MAX_FINDINGS {
                add("pending", "holds more findings than a state document retains");
            }
        }
        if let Some(suppression) = &self.suppression {
            let matches = self
                .episode
                .as_ref()
                .is_some_and(|episode| episode.end == Some(EpisodeEnd::Closed) && episode.pull_request == Some(suppression.closed_pr));
            if !matches {
                add("suppression", "must name the closed pull request of the recorded episode");
            }
        }
        if let Some(Resume { closed_pr, state: ResumeState::Pending }) = &self.resume
            && self.suppression.as_ref().is_none_or(|suppression| suppression.closed_pr != *closed_pr)
        {
            add("resume", "is pending for a pull request that does not suppress this environment");
        }
        if self.history.len() > MAX_FINDINGS {
            add("history", "holds more findings than a state document retains");
        }
        let unique: BTreeSet<String> = self.history.iter().map(|record| record.key.stable()).collect();
        if unique.len() != self.history.len() {
            add("history", "names a finding twice");
        }
        problems.extend(measurement_problems(&self.history, "/history"));
        if let Some(pending) = &self.pending {
            problems.extend(measurement_problems(&pending.history, "/pending/history"));
        }
        problems
    }
}

fn environment(value: &Json, at: &str) -> Result<ReportEnvironment, Vec<Problem>> {
    let name = one_of(ENVIRONMENT_NAMES)(value, at)?;
    ReportEnvironment::parse(&name).ok_or_else(Vec::new)
}

fn read_episode(episode: &mut Fields<'_>) -> Option<Episode> {
    let date = episode.required("date", |value, at| {
        let text = string(value, at)?;
        if is_date(&text) { Ok(text) } else { Err(invalid(at, "must be a YYYY-MM-DD date")) }
    });
    let suffix = episode.nullable("suffix", episode_suffix);
    let branch = episode.required("branch", text);
    let spec_path = episode.required("spec_path", text);
    let base = episode.required("base", object_id);
    let genesis = episode.nullable("genesis", object_id);
    let pull_request = episode.nullable("pull_request", positive);
    let body_digest = episode.nullable("body_digest", sha256);
    let comment = episode.nullable("comment", positive);
    let handoff = episode.nullable("handoff", text);
    let end = episode.nullable("end", one_of(EpisodeEnd::NAMES));
    Some(Episode {
        date: date?,
        suffix: suffix?,
        branch: branch?,
        spec_path: spec_path?,
        base: base?,
        genesis: genesis?,
        pull_request: pull_request?,
        body_digest: body_digest?,
        comment: comment?,
        handoff: handoff?,
        end: end?.map(|end| if end == "merged" { EpisodeEnd::Merged } else { EpisodeEnd::Closed }),
    })
}

fn episode_suffix(value: &Json, at: &str) -> Result<u32, Vec<Problem>> {
    match value.as_u64() {
        Some(number @ 2..) if number <= u64::from(MAX_SUFFIX) => Ok(number as u32),
        _ => Err(invalid(at, format_args!("must be an integer from 2 to {MAX_SUFFIX}"))),
    }
}

fn write_episode(episode: &Episode) -> Json {
    let mut object = Object::new();
    object
        .insert("date", episode.date.as_str())
        .insert("suffix", episode.suffix.map_or(Json::Null, |suffix| Json::uint(u64::from(suffix))))
        .insert("branch", episode.branch.as_str())
        .insert("spec_path", episode.spec_path.as_str())
        .insert("base", episode.base.0.as_str())
        .insert("genesis", optional_id(episode.genesis.as_ref()))
        .insert("pull_request", episode.pull_request.map_or(Json::Null, Json::uint))
        .insert("body_digest", episode.body_digest.as_deref().map_or(Json::Null, Json::string))
        .insert("comment", episode.comment.map_or(Json::Null, Json::uint))
        .insert("handoff", episode.handoff.as_deref().map_or(Json::Null, Json::string))
        .insert("end", episode.end.map_or(Json::Null, |end| Json::string(end.as_str())));
    Json::Object(object)
}

fn read_pending(pending: &mut Fields<'_>) -> Option<Pending> {
    let stage = pending.required("stage", one_of(Stage::STORED));
    let evaluated_head = pending.required("evaluated_head", object_id);
    let spec_digest = pending.required("spec_digest", sha256);
    let comment_digest = pending.required("comment_digest", sha256);
    let history = pending.required("history", findings);
    Some(Pending {
        stage: Stage::parse(&stage?)?,
        evaluated_head: evaluated_head?,
        spec_digest: spec_digest?,
        comment_digest: comment_digest?,
        history: history?,
    })
}

fn write_pending(pending: &Pending) -> Json {
    let mut object = Object::new();
    object
        .insert("stage", pending.stage.as_str())
        .insert("evaluated_head", pending.evaluated_head.0.as_str())
        .insert("spec_digest", pending.spec_digest.as_str())
        .insert("comment_digest", pending.comment_digest.as_str())
        .insert("history", write_findings(&pending.history));
    Json::Object(object)
}

// --- shared readers and writers (also used by `proposal`) -------------------

pub(super) fn invalid(at: &str, detail: impl std::fmt::Display) -> Vec<Problem> {
    vec![Problem::new("invalid-field", at, format!("invalid-field: {at} {detail}"))]
}

/// A non-empty string of at most [`MAX_TEXT_BYTES`].
pub(super) fn text(value: &Json, at: &str) -> Result<String, Vec<Problem>> {
    let text = string(value, at)?;
    if text.len() > MAX_TEXT_BYTES {
        return Err(invalid(at, format_args!("is longer than {MAX_TEXT_BYTES} bytes")));
    }
    Ok(text)
}

pub(super) fn object_id(value: &Json, at: &str) -> Result<ObjectId, Vec<Problem>> {
    git_object(value, at).map(ObjectId)
}

pub(super) fn optional_id(id: Option<&ObjectId>) -> Json {
    id.map_or(Json::Null, |id| Json::string(&id.0))
}

pub(super) fn artifact_link(value: &Json, at: &str) -> Result<ArtifactLink, Vec<Problem>> {
    nested(value, at, "artifact link", |link| {
        let run_id = link.required("run_id", positive);
        let artifact_id = link.required("artifact_id", positive);
        let expires = link.required("expires", text);
        Some(ArtifactLink { run_id: run_id?, artifact_id: artifact_id?, expires: expires? })
    })
}

pub(super) fn write_artifact_link(link: &ArtifactLink) -> Json {
    let mut object = Object::new();
    object
        .insert("run_id", Json::uint(link.run_id))
        .insert("artifact_id", Json::uint(link.artifact_id))
        .insert("expires", link.expires.as_str());
    Json::Object(object)
}

pub(super) fn findings(value: &Json, at: &str) -> Result<Vec<FindingRecord>, Vec<Problem>> {
    let records = array(value, at, |value, at| nested(value, at, "finding", read_finding))?;
    if records.len() > MAX_FINDINGS {
        return Err(invalid(at, format_args!("holds more than {MAX_FINDINGS} findings")));
    }
    Ok(records)
}

pub(super) fn write_findings(records: &[FindingRecord]) -> Json {
    Json::Array(records.iter().map(write_finding).collect())
}

fn bounded_list<'a, T>(
    limit: usize,
    read: impl FnMut(&'a Json, &str) -> Result<T, Vec<Problem>>,
) -> impl FnOnce(&'a Json, &str) -> Result<Vec<T>, Vec<Problem>> {
    move |value, at| {
        let items = array(value, at, read)?;
        if items.len() > limit {
            return Err(invalid(at, format_args!("holds more than {limit} entries")));
        }
        Ok(items)
    }
}

fn read_finding(record: &mut Fields<'_>) -> Option<FindingRecord> {
    let key = record.required("key", |value, at| {
        let stable = string(value, at)?;
        parse_finding_key(&stable).ok_or_else(|| invalid(at, "is not a stable finding key"))
    });
    let status = record.required("status", |value, at| {
        let name = one_of(STATUS_NAMES)(value, at)?;
        status_named(&name).ok_or_else(Vec::new)
    });
    let reason = record.required("reason", text);
    let impacted_cells = record.required("impacted_cells", bounded_list(MAX_IMPACTED_CELLS, cell_key));
    let impacted_cells_omitted = record.required("impacted_cells_omitted", count);
    let first_observed = record.required("first_observed", bounded_list(MAX_CITATIONS, citation));
    let first_observed_gap = record.nullable("first_observed_gap", text);
    let latest = record.nullable("latest", |value, at| {
        nested(value, at, "latest evidence", |latest| {
            let citation = latest.required("citation", citation);
            let coverage = latest.required("coverage", text);
            let decision = latest.required("decision", text);
            Some(LatestEvidence { citation: citation?, coverage: coverage?, decision: decision? })
        })
    });
    let duration = record.nullable("duration", |value, at| nested(value, at, "slow measurement", read_measurement));
    let resolved_by = record.required("resolved_by", bounded_list(MAX_RESOLVED_BY, text));
    let resolved_by_omitted = record.required("resolved_by_omitted", count);
    let sources = record.required("sources", bounded_list(MAX_SOURCES, retained_source));
    let last_seen = record.required("last_seen", object_id);
    Some(FindingRecord {
        key: key?,
        status: status?,
        reason: reason?,
        impacted_cells: impacted_cells?,
        impacted_cells_omitted: impacted_cells_omitted?,
        first_observed: first_observed?,
        first_observed_gap: first_observed_gap?,
        latest: latest?,
        duration: duration?,
        resolved_by: resolved_by?,
        resolved_by_omitted: resolved_by_omitted?,
        sources: sources?,
        last_seen: last_seen?,
    })
}

fn write_finding(record: &FindingRecord) -> Json {
    let mut object = Object::new();
    object
        .insert("key", record.key.stable().as_str())
        .insert("status", record.status.as_str())
        .insert("reason", record.reason.as_str())
        .insert("impacted_cells", Json::Array(record.impacted_cells.iter().map(write_cell_key).collect()))
        .insert("impacted_cells_omitted", Json::uint(record.impacted_cells_omitted))
        .insert("first_observed", Json::Array(record.first_observed.iter().map(write_citation).collect()))
        .insert("first_observed_gap", record.first_observed_gap.as_deref().map_or(Json::Null, Json::string))
        .insert(
            "latest",
            record.latest.as_ref().map_or(Json::Null, |latest| {
                let mut object = Object::new();
                object
                    .insert("citation", write_citation(&latest.citation))
                    .insert("coverage", latest.coverage.as_str())
                    .insert("decision", latest.decision.as_str());
                Json::Object(object)
            }),
        )
        .insert("duration", record.duration.as_ref().map_or(Json::Null, write_measurement))
        .insert("resolved_by", Json::Array(record.resolved_by.iter().map(|id| Json::string(id)).collect()))
        .insert("resolved_by_omitted", Json::uint(record.resolved_by_omitted))
        .insert("sources", Json::Array(record.sources.iter().map(write_retained_source).collect()))
        .insert("last_seen", record.last_seen.0.as_str());
    Json::Object(object)
}

/// The source kinds a finding record may name.
const SOURCE_KINDS: &[&str] = &["cell-index", "run-record"];

/// One retained source: `{kind: "cell-index", key}` or
/// `{kind: "run-record", key, head}`. A run-record key must spell
/// `…/runs/<run_id>/<attempt>/post-merge-record.json` with positive IDs;
/// whether a key belongs to this repository's layout is checked against
/// its [`crate::keys::Keys`] by the evaluation request.
fn retained_source(value: &Json, at: &str) -> Result<RetainedSource, Vec<Problem>> {
    nested(value, at, "retained source", |source| {
        let kind = source.required("kind", one_of(SOURCE_KINDS));
        let key = source.required("key", text);
        match kind.as_deref() {
            Some("cell-index") => return Some(RetainedSource::CellIndex(ObjectKey(key?))),
            Some(_) => {}
            // An unknown kind is the problem; its other members are not.
            None => {
                source.optional("head", |_, _| Ok(()));
                return None;
            }
        }
        let head = source.required("head", object_id);
        let key = key?;
        if !is_run_record_key(&key) {
            source.problem("key", "invalid-field", format_args!("is not a run-record key ending in runs/<run_id>/<attempt>/{RECORD_MEMBER}"));
            return None;
        }
        Some(RetainedSource::RunRecord { key: ObjectKey(key), head: head? })
    })
}

fn is_run_record_key(key: &str) -> bool {
    let segments: Vec<&str> = key.rsplitn(5, '/').collect();
    let id = |text: &str| text.parse::<u64>().is_ok_and(|number| number > 0 && number.to_string() == text);
    matches!(segments.as_slice(), [member, attempt, run_id, "runs", _] if *member == RECORD_MEMBER && id(attempt) && id(run_id))
}

fn write_retained_source(source: &RetainedSource) -> Json {
    let mut object = Object::new();
    match source {
        RetainedSource::CellIndex(key) => {
            object.insert("kind", "cell-index").insert("key", key.0.as_str());
        }
        RetainedSource::RunRecord { key, head } => {
            object.insert("kind", "run-record").insert("key", key.0.as_str()).insert("head", head.0.as_str());
        }
    }
    Json::Object(object)
}

/// The outcomes a stored measurement may name; reconciliation writes no other.
const MEASURED_OUTCOMES: &[&str] = &["passed", "failed"];

fn read_measurement(measurement: &mut Fields<'_>) -> Option<SlowMeasurement> {
    let seconds = measurement.required("seconds", duration_seconds);
    let threshold = measurement.required("threshold", |value, at| {
        nested(value, at, "slow threshold", |threshold| {
            let seconds = threshold.required("seconds", duration_seconds);
            let config_blob = threshold.required("config_blob", object_id);
            let commit = threshold.required("commit", object_id);
            Some(Threshold { seconds: seconds?, config_blob: config_blob?, commit: commit? })
        })
    });
    let outcome = measurement.required("outcome", one_of(MEASURED_OUTCOMES));
    let reclassified = measurement.nullable("reclassified", text);
    Some(SlowMeasurement { seconds: seconds?, threshold: threshold?, outcome: outcome?, reclassified: reclassified? })
}

/// A finite, non-negative number of seconds. An integer token is accepted;
/// the writer always spells the value as a float.
fn duration_seconds(value: &Json, at: &str) -> Result<f64, Vec<Problem>> {
    match value.as_number().map(Number::as_f64) {
        Some(seconds) if finite_seconds(seconds) => Ok(seconds),
        _ => Err(invalid(at, "must be a finite, non-negative number of seconds")),
    }
}

fn finite_seconds(seconds: f64) -> bool {
    seconds.is_finite() && seconds >= 0.0
}

/// `null` only for a value [`measurement_problems`] refuses before writing.
fn write_seconds(seconds: f64) -> Json {
    Number::parse(&float_repr(seconds, Infinity::Json)).map_or(Json::Null, Json::Number)
}

/// An `integrity` problem for each record in `records` (at `at`) whose
/// measurement the reader would refuse, so a document is never written that
/// cannot be read back.
pub(super) fn measurement_problems(records: &[FindingRecord], at: &str) -> Vec<Problem> {
    records
        .iter()
        .enumerate()
        .filter(|(_, record)| {
            record.duration.as_ref().is_some_and(|duration| {
                !finite_seconds(duration.seconds)
                    || !finite_seconds(duration.threshold.seconds)
                    || !MEASURED_OUTCOMES.contains(&duration.outcome.as_str())
            })
        })
        .map(|(index, _)| {
            let pointer = child_pointer(&child_pointer(at, &index.to_string()), "duration");
            Problem::new(
                "integrity",
                &pointer,
                format!("integrity: {pointer} needs finite, non-negative seconds and a passed or failed outcome"),
            )
        })
        .collect()
}

fn write_measurement(measurement: &SlowMeasurement) -> Json {
    let mut threshold = Object::new();
    threshold
        .insert("seconds", write_seconds(measurement.threshold.seconds))
        .insert("config_blob", measurement.threshold.config_blob.0.as_str())
        .insert("commit", measurement.threshold.commit.0.as_str());
    let mut object = Object::new();
    object
        .insert("seconds", write_seconds(measurement.seconds))
        .insert("threshold", Json::Object(threshold))
        .insert("outcome", measurement.outcome.as_str())
        .insert("reclassified", measurement.reclassified.as_deref().map_or(Json::Null, Json::string));
    Json::Object(object)
}

fn status_named(name: &str) -> Option<FindingStatus> {
    [
        FindingStatus::Failing,
        FindingStatus::Conflicting,
        FindingStatus::Slow,
        FindingStatus::Resolved,
        FindingStatus::NoLongerApplicable,
        FindingStatus::Unverified,
    ]
    .into_iter()
    .find(|status| status.as_str() == name)
}

/// The inverse of [`FindingKey::stable`]; `None` unless `text` is exactly
/// the stable text of some key.
pub fn parse_finding_key(text: &str) -> Option<FindingKey> {
    let mut parts = vec![String::new()];
    let mut chars = text.chars();
    while let Some(character) = chars.next() {
        match character {
            '\\' => match chars.next()? {
                escaped @ ('\\' | '|') => parts.last_mut()?.push(escaped),
                _ => return None,
            },
            '|' => parts.push(String::new()),
            other => parts.last_mut()?.push(other),
        }
    }
    let cell = |package: &str, environment: &str, gate: &str| CellKey {
        package: package.to_owned(),
        environment: environment.to_owned(),
        gate: gate.to_owned(),
    };
    let key = match parts.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [kind @ ("test-failure" | "slow-test"), package, environment, gate, binary, test] => FindingKey::Test {
            cell: cell(package, environment, gate),
            kind: if *kind == "slow-test" { FindingKind::SlowTest } else { FindingKind::TestFailure },
            binary: (*binary).to_owned(),
            test: (*test).to_owned(),
        },
        ["cell-failure", package, environment, gate] => FindingKey::Cell { cell: cell(package, environment, gate) },
        ["build-failure", producer, package, target, profile, stage] => FindingKey::Build(super::model::BuildIdentity {
            producer: (*producer).to_owned(),
            package: (*package).to_owned(),
            target: (*target).to_owned(),
            profile: (*profile).to_owned(),
            stage: (*stage).to_owned(),
        }),
        _ => return None,
    };
    (key.stable() == text).then_some(key)
}

fn cell_key(value: &Json, at: &str) -> Result<CellKey, Vec<Problem>> {
    nested(value, at, "cell", |cell| {
        let package = cell.required("package", text);
        let environment = cell.required("environment", text);
        let gate = cell.required("gate", text);
        Some(CellKey { package: package?, environment: environment?, gate: gate? })
    })
}

fn write_cell_key(cell: &CellKey) -> Json {
    let mut object = Object::new();
    object
        .insert("package", cell.package.as_str())
        .insert("environment", cell.environment.as_str())
        .insert("gate", cell.gate.as_str());
    Json::Object(object)
}

fn citation(value: &Json, at: &str) -> Result<EvidenceCitation, Vec<Problem>> {
    nested(value, at, "evidence citation", |citation| {
        let run_id = citation.nullable("run_id", positive);
        let attempt = citation.nullable("attempt", positive);
        let job_id = citation.nullable("job_id", positive);
        let commit = citation.nullable("commit", object_id);
        let observation = citation.nullable("observation", text);
        let key = citation.nullable("key", text);
        let digest = citation.nullable("digest", text);
        Some(EvidenceCitation {
            run_id: run_id?,
            attempt: attempt?,
            job_id: job_id?,
            commit: commit?,
            observation: observation?,
            key: key?,
            digest: digest?,
        })
    })
}

fn write_citation(citation: &EvidenceCitation) -> Json {
    let number = |value: Option<u64>| value.map_or(Json::Null, Json::uint);
    let words = |value: &Option<String>| value.as_deref().map_or(Json::Null, Json::string);
    let mut object = Object::new();
    object
        .insert("run_id", number(citation.run_id))
        .insert("attempt", number(citation.attempt))
        .insert("job_id", number(citation.job_id))
        .insert("commit", optional_id(citation.commit.as_ref()))
        .insert("observation", words(&citation.observation))
        .insert("key", words(&citation.key))
        .insert("digest", words(&citation.digest));
    Json::Object(object)
}

pub(super) fn read_set(value: &Json, at: &str) -> Result<ReadSet, Vec<Problem>> {
    nested(value, at, "read set", |set| {
        let objects = set.required("objects", |value, at| {
            array(value, at, |value, at| {
                nested(value, at, "consulted object", |object| {
                    let key = object.required("key", string);
                    let etag = object.nullable("etag", string);
                    Some(ConsultedVersion { key: ObjectKey(key?), etag: etag?.map(ETag) })
                })
            })
        });
        let listings = set.required("listings", |value, at| {
            array(value, at, |value, at| {
                nested(value, at, "consulted listing", |listing| {
                    let prefix = listing.required("prefix", string);
                    let objects = listing.required("objects", |value, at| {
                        array(value, at, |value, at| {
                            nested(value, at, "listed object", |object| {
                                let key = object.required("key", string);
                                let etag = object.required("etag", string);
                                Some((ObjectKey(key?), ETag(etag?)))
                            })
                        })
                    });
                    Some(ConsultedListing { prefix: ObjectKey(prefix?), objects: objects? })
                })
            })
        });
        Some(ReadSet { objects: objects?, listings: listings? })
    })
}

pub(super) fn write_read_set(set: &ReadSet) -> Json {
    let objects = set
        .objects
        .iter()
        .map(|consulted| {
            let mut object = Object::new();
            object
                .insert("key", consulted.key.0.as_str())
                .insert("etag", consulted.etag.as_ref().map_or(Json::Null, |etag| Json::string(&etag.0)));
            Json::Object(object)
        })
        .collect();
    let listings = set
        .listings
        .iter()
        .map(|listing| {
            let listed = listing
                .objects
                .iter()
                .map(|(key, etag)| {
                    let mut object = Object::new();
                    object.insert("key", key.0.as_str()).insert("etag", etag.0.as_str());
                    Json::Object(object)
                })
                .collect();
            let mut object = Object::new();
            object.insert("prefix", listing.prefix.0.as_str()).insert("objects", Json::Array(listed));
            Json::Object(object)
        })
        .collect();
    let mut object = Object::new();
    object.insert("objects", Json::Array(objects)).insert("listings", Json::Array(listings));
    Json::Object(object)
}

