//! Runtime attribution for public inbox submissions. The active branch
//! rules establish capabilities. The protected setup policy separately
//! establishes who may bypass those rules.
//!
//! See `evidence-client/docs/inbox.md`.

use std::collections::BTreeSet;

use async_trait::async_trait;

use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;

mod receipt;
mod setup;

pub use receipt::{
    ClosedDisposition, IngestionReceipt, ReceiptSelection, RefusalReceipt, acknowledge, closed_disposition, record_ingestion,
    record_refusal, record_selection_ingestion,
};
pub use setup::{SetupPolicy, check_setup_policy};

pub use crate::inbox::REF_PREFIX as INBOX_REF_PREFIX;
pub const INBOX_REF_LIMIT: usize = 100;
pub const INBOX_BYTE_LIMIT: u64 = 512 * 1024 * 1024;
pub const INBOX_ROUND_LIMIT: usize = 3;

const ACTIVITY_PAGE_LIMIT: usize = 10;
const REQUIRED_RULES: [&str; 3] = ["creation", "deletion", "update"];

/// Counters shared by every discovery round of one planning request. Repeated
/// visits and downloads spend budget even when they produce no usable proof.
#[derive(Debug, Default)]
pub struct DiscoveryBudget {
    rounds: usize,
    refs: usize,
    bytes: u64,
}

impl DiscoveryBudget {
    pub fn begin_round(&mut self) -> Result<(), EvidenceError> {
        if self.rounds == INBOX_ROUND_LIMIT {
            return Err(EvidenceError::Unavailable("inbox discovery exhausted its three rounds".to_owned()));
        }
        self.rounds += 1;
        Ok(())
    }

    pub fn charge_ref(&mut self) -> Result<(), EvidenceError> {
        if self.refs == INBOX_REF_LIMIT {
            return Err(EvidenceError::Unavailable("inbox discovery exceeded 100 candidate refs".to_owned()));
        }
        self.refs += 1;
        Ok(())
    }

    /// Charge object bytes before reading them.
    pub fn charge_bytes(&mut self, bytes: u64) -> Result<(), EvidenceError> {
        if bytes > self.remaining_bytes() {
            return Err(EvidenceError::Unavailable("inbox discovery exceeded 512 MiB of downloaded proof".to_owned()));
        }
        self.bytes += bytes;
        Ok(())
    }

    pub fn remaining_bytes(&self) -> u64 {
        INBOX_BYTE_LIMIT - self.bytes
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxRef {
    pub reference: String,
    pub commit: ObjectId,
}

impl InboxRef {
    /// The manifest's SHA-256, if the candidate has the exact inbox ref shape.
    pub fn content_id(&self) -> Option<&str> {
        inbox_content_id(&self.reference)
    }
}

pub fn inbox_content_id(reference: &str) -> Option<&str> {
    let id = reference.strip_prefix(INBOX_REF_PREFIX)?;
    (id.len() == 64 && id.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))).then_some(id)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboxRefPage {
    pub entries: Vec<InboxRef>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleFact {
    pub ruleset_id: u64,
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Actor {
    pub id: u64,
    pub login: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityKind {
    Creation,
    Deletion,
    Update,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    pub id: u64,
    pub reference: String,
    pub before: ObjectId,
    pub after: ObjectId,
    pub timestamp: String,
    pub kind: ActivityKind,
    pub actor: Option<Actor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityPage {
    /// Entries ordered newest first as requested from the forge.
    pub entries: Vec<Activity>,
    pub next: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permission {
    pub actor_id: u64,
    pub actor_type: String,
    pub role: String,
}

/// One repository-bound source of forge facts. Runtime readers need
/// repository metadata, contents and collaborator permission reads.
#[async_trait]
pub trait InboxForge: Send + Sync {
    async fn repository_id(&self) -> Result<u64, EvidenceError>;
    async fn inbox_refs(&self, cursor: Option<&str>) -> Result<InboxRefPage, EvidenceError>;
    async fn inbox_ref(&self, reference: &str) -> Result<Option<InboxRef>, EvidenceError>;
    async fn activity(&self, reference: &str, cursor: Option<&str>) -> Result<ActivityPage, EvidenceError>;
    async fn active_rules(&self, reference: &str) -> Result<Vec<RuleFact>, EvidenceError>;
    async fn permission(&self, login: &str) -> Result<Option<Permission>, EvidenceError>;
}

/// The exact ref lifetime and capability facts observed around payload
/// validation. Its constructor is the common verifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedProvenance {
    repository_id: u64,
    candidate: InboxRef,
    creation: Activity,
    actor_id: u64,
    rules: Vec<RuleFact>,
}

impl VerifiedProvenance {
    pub fn repository_id(&self) -> u64 { self.repository_id }
    pub fn candidate(&self) -> &InboxRef { &self.candidate }
    pub fn creation(&self) -> &Activity { &self.creation }
    pub fn actor_id(&self) -> u64 { self.actor_id }
    pub fn rules(&self) -> &[RuleFact] { &self.rules }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProvenanceOutcome<T> {
    Verified { provenance: Box<VerifiedProvenance>, submission: T },
    /// The source branch or merged pull request can still become eligible.
    Pending(String),
    /// The verified actor is ineligible or the immutable payload is invalid.
    Refused(String),
    /// A permanent refusal with a verified creation lifetime.
    Terminal { provenance: Box<VerifiedProvenance>, reason: String },
    /// The forge could not establish consistent facts or a required capability.
    Unavailable(String),
    /// The listed ref vanished, moved, or changed lifetime. Rediscover it
    /// within the same request budget.
    Changed(String),
}

enum VerificationFailure {
    Unavailable(String),
    Refused(String),
    Terminal(Box<VerifiedProvenance>, String),
    Changed(String),
}

impl From<EvidenceError> for VerificationFailure {
    fn from(error: EvidenceError) -> Self {
        Self::Unavailable(error.to_string())
    }
}

/// Prove the listed ref's creation and repository-admin attribution, run
/// the caller's bounded payload validation, then verify the ref and its
/// lifetime again. Payload validation is lazy and runs at most once.
pub async fn verify_submission<T>(
    forge: &dyn InboxForge,
    repository_id: u64,
    candidate: &InboxRef,
    validate: impl Future<Output = Result<T, EvidenceError>>,
) -> ProvenanceOutcome<T> {
    match verify(forge, repository_id, candidate, validate).await {
        Ok((provenance, submission)) => ProvenanceOutcome::Verified { provenance: Box::new(provenance), submission },
        Err(VerificationFailure::Unavailable(reason)) => ProvenanceOutcome::Unavailable(reason),
        Err(VerificationFailure::Refused(reason)) => ProvenanceOutcome::Refused(reason),
        Err(VerificationFailure::Terminal(provenance, reason)) => ProvenanceOutcome::Terminal { provenance, reason },
        Err(VerificationFailure::Changed(reason)) => ProvenanceOutcome::Changed(reason),
    }
}

async fn verify<T>(
    forge: &dyn InboxForge,
    repository_id: u64,
    candidate: &InboxRef,
    validate: impl Future<Output = Result<T, EvidenceError>>,
) -> Result<(VerifiedProvenance, T), VerificationFailure> {
    if candidate.content_id().is_none() || candidate.commit.to_raw().is_none() || is_null_commit(&candidate.commit) {
        return Err(VerificationFailure::Refused("invalid full inbox ref or commit ID".to_owned()));
    }
    if repository_id == 0 || forge.repository_id().await? != repository_id {
        return Err(unavailable("cannot verify the canonical repository ID"));
    }

    require_ref(forge, candidate).await?;
    let rules = checked_rules(forge, &candidate.reference).await?;
    let creation = latest_creation(forge, candidate).await?;
    let actor = creation.actor.as_ref().filter(|actor| actor.id != 0 && !actor.login.is_empty())
        .ok_or_else(|| unavailable("creation activity does not identify a submitter"))?;
    let actor_id = actor.id;
    let permission = match require_admin(forge, actor).await {
        Ok(()) => Ok(()),
        Err(VerificationFailure::Refused(reason)) => Err(reason),
        Err(error) => return Err(error),
    };
    let submission = if permission.is_ok() { Some(validate.await) } else { None };
    // The exact creation identifies a lifetime even when its content
    // digest and commit are reused by a later create-only submission.
    require_ref(forge, candidate).await?;
    let current_rules = checked_rules(forge, &candidate.reference).await?;
    if current_rules != rules {
        return Err(unavailable("inbox branch rules changed during validation"));
    }
    match (&permission, require_admin(forge, actor).await) {
        (Ok(()), Ok(())) => {}
        (Err(before), Err(VerificationFailure::Refused(after))) if *before == after => {}
        _ => return Err(unavailable("submitter permission changed during validation")),
    }
    if latest_creation(forge, candidate).await? != creation {
        return Err(changed(candidate));
    }
    require_ref(forge, candidate).await?;
    let provenance = VerifiedProvenance { repository_id, candidate: candidate.clone(), creation, actor_id, rules };
    let terminal = |reason| VerificationFailure::Terminal(Box::new(provenance.clone()), reason);
    let submission = match submission {
        None => return Err(terminal(permission.expect_err("rejected actor"))),
        Some(Ok(submission)) => submission,
        Some(Err(error @ (EvidenceError::InvalidInput(_) | EvidenceError::Malformed { .. } | EvidenceError::Integrity(_)))) => {
            return Err(terminal(error.to_string()));
        }
        // An older client must not permanently refuse a newer protocol.
        Some(Err(error)) => return Err(VerificationFailure::Unavailable(error.to_string())),
    };
    Ok((provenance, submission))
}

/// A missing ref can already be closed. A present ref needs its original
/// creation activity, because the same commit may have been submitted again.
pub async fn current_lifetime(
    forge: &dyn InboxForge, provenance: &VerifiedProvenance,
) -> Result<bool, EvidenceError> {
    let candidate = provenance.candidate();
    let Some(current) = forge.inbox_ref(&candidate.reference).await? else { return Ok(false) };
    if current != *candidate
        || latest_creation(forge, candidate).await.map_err(|error| match error {
            VerificationFailure::Changed(reason) | VerificationFailure::Unavailable(reason) | VerificationFailure::Refused(reason)
            | VerificationFailure::Terminal(_, reason) => EvidenceError::Unavailable(reason),
        })? != provenance.creation
    {
        return Err(EvidenceError::Unavailable("the inbox ref changed lifetime before acknowledgment".to_owned()));
    }
    Ok(true)
}

/// Exact lower bound for terminal refusal of a verified lifetime.
pub fn refusal_due(provenance: &VerifiedProvenance, now: i64) -> bool {
    lifetime_age(provenance, now) >= 14 * 86400
}

pub fn lifetime_age(provenance: &VerifiedProvenance, now: i64) -> i64 {
    now.saturating_sub(activity_seconds(&provenance.creation.timestamp).expect("verified timestamp")).max(0)
}

async fn require_ref(forge: &dyn InboxForge, candidate: &InboxRef) -> Result<(), VerificationFailure> {
    if forge.inbox_ref(&candidate.reference).await?.as_ref() != Some(candidate) {
        return Err(changed(candidate));
    }
    Ok(())
}

async fn checked_rules(forge: &dyn InboxForge, reference: &str) -> Result<Vec<RuleFact>, VerificationFailure> {
    let mut rules = forge.active_rules(reference).await?;
    rules.retain(|rule| REQUIRED_RULES.contains(&rule.kind.as_str()));
    for kind in REQUIRED_RULES {
        if !rules.iter().any(|rule| rule.kind == kind && rule.ruleset_id > 0) {
            return Err(unavailable(format!("active {kind} restriction is not visible on {reference}")));
        }
    }
    if rules.iter().any(|rule| rule.ruleset_id == 0) {
        return Err(unavailable("active inbox rule has no ruleset ID"));
    }
    rules.sort_unstable_by(|a, b| (&a.kind, a.ruleset_id).cmp(&(&b.kind, b.ruleset_id)));
    rules.dedup();
    Ok(rules)
}

async fn require_admin(forge: &dyn InboxForge, actor: &Actor) -> Result<(), VerificationFailure> {
    let permission = forge.permission(&actor.login).await?
        .ok_or_else(|| unavailable("collaborator permission is unavailable"))?;
    if permission.actor_id != actor.id {
        return Err(unavailable("collaborator permission identifies a different actor"));
    }
    if !matches!(permission.role.as_str(), "admin" | "write" | "read" | "none") {
        return Err(unavailable("collaborator permission has an unknown base role"));
    }
    match permission.actor_type.as_str() {
        "User" if permission.role == "admin" => Ok(()),
        "User" | "Bot" | "Organization" | "Mannequin" => Err(VerificationFailure::Refused(
            format!("actor {} does not have the required repository admin permission as a user", actor.id),
        )),
        _ => Err(unavailable("collaborator permission has an unknown actor type")),
    }
}

async fn latest_creation(forge: &dyn InboxForge, candidate: &InboxRef) -> Result<Activity, VerificationFailure> {
    let mut cursor = None;
    let mut cursors = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut creation = None;
    let mut previous_time = i64::MAX;
    for _ in 0..ACTIVITY_PAGE_LIMIT {
        let page = forge.activity(&candidate.reference, cursor.as_deref()).await?;
        for activity in page.entries {
            let seconds = activity_seconds(&activity.timestamp)
                .ok_or_else(|| unavailable("branch activity has an invalid timestamp"))?;
            if activity.reference != candidate.reference || activity.id == 0 || !ids.insert(activity.id)
                || activity.before.to_raw().is_none() || activity.after.to_raw().is_none() || seconds > previous_time
            {
                return Err(unavailable("inconsistent activity for the exact inbox ref"));
            }
            previous_time = seconds;
            match activity.kind {
                ActivityKind::Creation if creation.is_none() && is_null_commit(&activity.before)
                    && activity.after == candidate.commit =>
                {
                    creation = Some(activity);
                }
                ActivityKind::Creation => return Err(unavailable("ambiguous creation activity for the exact inbox ref")),
                ActivityKind::Deletion if creation.is_some() && !is_null_commit(&activity.before)
                    && is_null_commit(&activity.after) =>
                {
                    return Ok(creation.expect("creation was checked"));
                }
                ActivityKind::Deletion => return Err(changed(candidate)),
                ActivityKind::Update => return Err(unavailable("inbox ref has update activity in the candidate lifetime")),
            }
        }
        let Some(next) = page.next else {
            return creation.ok_or_else(|| unavailable("no creation activity for the exact inbox ref and commit"));
        };
        if next.is_empty() || !cursors.insert(next.clone()) {
            return Err(unavailable("inbox activity pagination did not advance"));
        }
        cursor = Some(next);
    }
    Err(unavailable("inbox activity pagination exceeded ten pages"))
}

pub(crate) fn activity_seconds(timestamp: &str) -> Option<i64> {
    let (date, time) = timestamp.strip_suffix('Z')?.split_once('T')?;
    let (time, fraction) = time.split_once('.').unwrap_or((time, "0"));
    if date.len() != 10 || time.len() != 8 || fraction.is_empty() || !fraction.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    gix::date::parse(&format!("{date}T{time}+00:00"), None).ok().map(|time| time.seconds)
}

fn is_null_commit(id: &ObjectId) -> bool {
    id.0 == "0000000000000000000000000000000000000000"
}

fn unavailable(message: impl Into<String>) -> VerificationFailure {
    VerificationFailure::Unavailable(message.into())
}

fn changed(candidate: &InboxRef) -> VerificationFailure {
    VerificationFailure::Changed(format!("inbox ref {} changed during discovery", candidate.reference))
}

/// The latest closed creation as reported by exact-ref activity. A 404 or
/// missing event alone cannot distinguish a lost push from an acknowledgment.
async fn closed_creation(
    forge: &dyn InboxForge, repository_id: u64, reference: &str,
) -> Result<InboxRefCreation, EvidenceError> {
    let unavailable = || EvidenceError::Unavailable("cannot verify the last closed inbox lifetime".to_owned());
    if inbox_content_id(reference).is_none() || forge.repository_id().await? != repository_id
        || forge.inbox_ref(reference).await?.is_some()
    {
        return Err(unavailable());
    }
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    let mut deleted = None;
    for _ in 0..ACTIVITY_PAGE_LIMIT {
        let page = forge.activity(reference, cursor.as_deref()).await?;
        for entry in page.entries {
            if entry.reference != reference || entry.id == 0 || activity_seconds(&entry.timestamp).is_none()
                || entry.before.to_raw().is_none() || entry.after.to_raw().is_none()
            {
                return Err(unavailable());
            }
            match (&deleted, entry.kind) {
                (None, ActivityKind::Deletion) if is_null_commit(&entry.after) && !is_null_commit(&entry.before) => {
                    deleted = Some(entry);
                }
                (Some(deleted), ActivityKind::Creation)
                    if deleted.before == entry.after && is_null_commit(&entry.before)
                        && entry.id != deleted.id
                        && activity_seconds(&entry.timestamp) <= activity_seconds(&deleted.timestamp) =>
                {
                    if forge.inbox_ref(reference).await?.is_some() {
                        return Err(unavailable());
                    }
                    return Ok(InboxRefCreation {
                        candidate: InboxRef { reference: reference.to_owned(), commit: entry.after },
                        activity_id: entry.id,
                    });
                }
                _ => return Err(unavailable()),
            }
        }
        let Some(next) = page.next else { break };
        if next.is_empty() || !seen.insert(next.clone()) {
            break;
        }
        cursor = Some(next);
    }
    Err(unavailable())
}

struct InboxRefCreation {
    candidate: InboxRef,
    activity_id: u64,
}
