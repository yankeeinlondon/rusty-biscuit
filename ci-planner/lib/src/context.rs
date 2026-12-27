//! Planning contexts: everything a selection depends on, bound before any
//! shared lookup.
//!
//! [`prepare_context`] turns a typed [`ContextRequest`] into a
//! [`PreparedContext`] without running Cargo or any [`crate::host::Tools`]
//! method: it reads only the fixed policy inputs ([`POLICY_INPUTS`]) through
//! the [`Workspace`] and evaluates the gap and skip approvals at the request's
//! policy date. Its [`PreparedContext::sha256`] is the lookup key of the
//! shared `ci_planning_context` document; a request that may not use shared
//! selection (anonymous, a worktree preview, a caller-supplied partial path
//! list, a release request, an explicit manual full run) has no key and
//! calculates on its own.
//!
//! [`selection_claim`] builds the claim a producer publishes for a
//! calculated selection. The behavior is described in
//! `ci-planner/docs/plan-reuse.md`.

mod framing;

pub use framing::{LOCKED_PACKAGE, frame_source, implementation_digest, locked_package};

include!(concat!(env!("OUT_DIR"), "/implementation.rs"));

use evidence_client::canonical::canonical;
use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::transport::{
    BUILD_KEY_VERSION, CONTEXT_EVENTS, ChangeInventory, DiffKind, ExclusionExpiry, PlanningContext, REQUEST_MODES,
    SelectionClaim,
};
use evidence_client::plan_contract::{PolicyDate, canonical_plan};
use evidence_client::{RepositoryContext, Scope};

use crate::decisions::VerificationContext;
use crate::doc::{Json, Object, ObjectExt, identity, key_text};
use crate::error::{PlanError, Result};
use crate::host::Workspace;
use crate::policy::{ENVIRONMENTS_TABLE, load_environments, load_skip_policy};
use crate::request::Outcome;
use crate::tables::{BASELINE_POLICY_PATH, ENVIRONMENTS, SIDECAR_TABLE};

/// The fixed-path inputs a selection reads besides the committed tree's
/// member sources, sorted. Each is framed into `planner_policy_sha256` by its
/// exact bytes (absent framed as absent, never skipped), after the
/// implementation digest. The head `tree` already covers every other tracked
/// input, member manifests and sources included.
pub const POLICY_INPUTS: &[&str] = &[
    BASELINE_POLICY_PATH,
    ".github/ci/evidence-client-pin.json",
    ENVIRONMENTS_TABLE,
    SIDECAR_TABLE,
    "Cargo.lock",
    "Cargo.toml",
    "justfile",
    "release-plz.toml",
    "rust-toolchain.toml",
    "scripts/ci/gate-input-policy.json",
];

/// The forge's verified identity for the repository a request plans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryIdentity {
    /// The stable numeric repository ID.
    pub repository_id: u64,
    /// The full integration ref (`refs/heads/main`).
    pub integration_ref: String,
}

/// Everything a selection request is planned under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextRequest {
    /// `None` for an anonymous (local-only) request.
    pub repository: Option<RepositoryIdentity>,
    /// `None` exactly when [`DiffKind::UnavailableBase`].
    pub base: Option<ObjectId>,
    pub head: ObjectId,
    /// `head`'s tree.
    pub tree: ObjectId,
    pub diff_kind: DiffKind,
    /// The committed diff's lists, in any order; empty unless
    /// [`DiffKind::Computed`].
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
    pub renamed_from: Vec<String>,
    pub event: String,
    /// The admitted manual request mode (`recheck` or `full`).
    pub request_mode: Option<String>,
    pub full_workspace: bool,
    /// The `ci:all-os` override.
    pub all_environments: bool,
    /// An explicit environment subset, in any order; empty for none.
    pub environments: Vec<String>,
    /// SHA-256 of the verified whole-run proof that removed proven
    /// environments.
    pub whole_run_proof: Option<String>,
    /// SHA-256 of the post-merge anchor and inherited-coverage state.
    pub post_merge_proof: Option<String>,
    /// The resolved-plan generation the selection writes.
    pub resolved_plan_version: u32,
    /// The trusted UTC date approvals are judged on.
    pub policy_date: PolicyDate,
    /// A dirty-tree or worktree preview, not a committed tree.
    pub worktree_preview: bool,
    /// The change lists are a caller-supplied partial list, not the
    /// committed diff.
    pub partial_paths: bool,
    /// A release-readiness or release-comparison request.
    pub release: bool,
}

/// Why a request calculates without shared lookup or publication.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unpublishable {
    /// No verified repository identity.
    Anonymous,
    /// A dirty-tree or worktree preview.
    WorktreePreview,
    /// A caller-supplied partial path list.
    PartialPaths,
    /// A release-readiness or release-comparison request.
    Release,
    /// An explicit manual `full` request, which selects independently.
    ManualFull,
    /// Change paths given with a diff kind whose key does not bind them.
    UnboundPaths,
    /// The search for affected tests ran out of time, or could not read what
    /// it needed, so ordinary scope was planned where another host might
    /// narrow it.
    AnalysisUnavailable,
}

impl Unpublishable {
    /// A stable, kebab-case name.
    pub fn code(self) -> &'static str {
        match self {
            Self::Anonymous => "anonymous",
            Self::WorktreePreview => "worktree-preview",
            Self::PartialPaths => "partial-paths",
            Self::Release => "release",
            Self::ManualFull => "manual-full",
            Self::UnboundPaths => "unbound-paths",
            Self::AnalysisUnavailable => "analysis-unavailable",
        }
    }
}

/// A request's bound context: the shared key when it has one, the policy
/// date, and the earliest date its approvals change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedContext {
    /// Always complete; an anonymous request carries a placeholder identity
    /// that never leaves this value.
    context: PlanningContext,
    key: Option<String>,
    /// The key, or a local digest of the same fields for an unpublishable
    /// request.
    digest: String,
    unpublishable: Option<Unpublishable>,
    inventory: ChangeInventory,
    policy_date: PolicyDate,
    next_policy_boundary: Option<PolicyDate>,
}

#[allow(missing_docs)]
impl PreparedContext {
    /// The shared context, or `None` when the request may not use shared
    /// lookup or publication.
    pub fn context(&self) -> Option<&PlanningContext> {
        self.key.as_ref().map(|_| &self.context)
    }

    /// The lookup key, when [`Self::context`] is `Some`.
    pub fn sha256(&self) -> Option<&str> {
        self.key.as_deref()
    }

    pub fn unpublishable(&self) -> Option<Unpublishable> {
        self.unpublishable
    }

    pub fn policy_date(&self) -> PolicyDate {
        self.policy_date
    }

    /// The day after the earliest gap or skip approval expiry; `None` when
    /// none expires.
    pub fn next_policy_boundary(&self) -> Option<PolicyDate> {
        self.next_policy_boundary
    }

    /// The change inventory the context binds.
    pub fn inventory(&self) -> &ChangeInventory {
        &self.inventory
    }

    /// The verification context a receiving command builds from its own
    /// request: the head and this context's digest (the lookup key, or the
    /// local digest of an unpublishable request), never a carried value.
    pub fn verification_context(&self, repository: RepositoryContext, scope: Scope) -> VerificationContext {
        VerificationContext { repository, scope, head: self.context.head.clone(), context_digest: self.digest.clone() }
    }

    /// The fields, whether or not the request is publishable.
    pub(crate) fn fields(&self) -> &PlanningContext {
        &self.context
    }
}

/// Binds `request` to its context, reading only [`POLICY_INPUTS`] through
/// `workspace`; no Cargo call and no [`crate::host::Tools`] method.
///
/// # Errors
///
/// A usage error for an unknown event, request mode, or environment, a
/// computed diff with no path, or fields the context contract refuses (a
/// base given for an unavailable base, or missing otherwise); the policy
/// loaders' located runtime errors, as [`crate::select`] reports them, for an
/// invalid or expired environment table or skip baseline.
pub fn prepare_context(request: &ContextRequest, workspace: &dyn Workspace) -> Result<PreparedContext> {
    if !CONTEXT_EVENTS.contains(&request.event.as_str()) {
        return Err(PlanError::usage(format!("the planning context's event {:?} is not a known event", request.event)));
    }
    if let Some(mode) = request.request_mode.as_deref().filter(|mode| !REQUEST_MODES.contains(mode)) {
        return Err(PlanError::usage(format!("the planning context's request mode {mode:?} is not a known mode")));
    }
    let mut environments = request.environments.clone();
    environments.sort();
    environments.dedup();
    if let Some(unknown) = environments.iter().find(|name| !ENVIRONMENTS.contains(&name.as_str())) {
        return Err(PlanError::usage(format!("the planning context names unknown environment {unknown:?}")));
    }

    let inventory = ChangeInventory::new(&request.changed, &request.deleted, &request.renamed_from);
    let computed = request.diff_kind == DiffKind::Computed;
    if computed && inventory.is_empty() {
        return Err(PlanError::usage("a computed diff names at least one path; a verified empty diff is DiffKind::Empty"));
    }
    let change_inventory_sha256 = if computed { inventory.sha256() } else { ChangeInventory::default().sha256() };

    let planner_policy_sha256 = planner_policy_sha256(workspace)?;
    let table = load_environments(workspace, ENVIRONMENTS_TABLE, request.policy_date)?;
    let skips = load_skip_policy(workspace, request.policy_date)?;
    let (approval_state_sha256, next_policy_boundary) = approval_state(&table, &skips)?;

    let unpublishable = if request.repository.is_none() {
        Some(Unpublishable::Anonymous)
    } else if request.worktree_preview {
        Some(Unpublishable::WorktreePreview)
    } else if request.partial_paths {
        Some(Unpublishable::PartialPaths)
    } else if request.release {
        Some(Unpublishable::Release)
    } else if request.request_mode.as_deref() == Some("full") {
        Some(Unpublishable::ManualFull)
    } else if !computed && !inventory.is_empty() {
        Some(Unpublishable::UnboundPaths)
    } else {
        None
    };
    // An anonymous request still checks every other field against the
    // contract through a placeholder identity, which only its local digest
    // ever sees.
    let identity_of = request.repository.clone().unwrap_or(RepositoryIdentity {
        repository_id: 1,
        integration_ref: "refs/heads/local".to_owned(),
    });
    let context = PlanningContext {
        repository_id: identity_of.repository_id,
        integration_ref: identity_of.integration_ref,
        base: request.base.clone(),
        head: request.head.clone(),
        tree: request.tree.clone(),
        diff_kind: request.diff_kind,
        change_inventory_sha256,
        event: request.event.clone(),
        request_mode: request.request_mode.clone(),
        full_workspace: request.full_workspace,
        all_environments: request.all_environments,
        environments,
        whole_run_proof: request.whole_run_proof.clone(),
        planner_policy_sha256,
        approval_state_sha256,
        post_merge_proof: request.post_merge_proof.clone(),
        resolved_plan_version: request.resolved_plan_version,
        build_key_version: BUILD_KEY_VERSION,
    };
    let checked = context
        .sha256()
        .map_err(|error| PlanError::usage(format!("the planning context is invalid: {error}")))?;
    let (key, digest) = match unpublishable {
        None => (Some(checked.clone()), checked),
        Some(reason) => {
            // The local digest binds the same fields and the reason (and, for
            // an unpublishable request, its unbound paths), under a prefix no
            // shared key can have.
            let mut local = format!("ci-planner local context\0{}\0", reason.code());
            local.push_str(&canonical(&context.to_json()));
            local.push('\0');
            local.push_str(&inventory.sha256());
            (None, identity(&local))
        }
    };
    Ok(PreparedContext {
        context,
        key,
        digest,
        unpublishable,
        inventory,
        policy_date: request.policy_date,
        next_policy_boundary,
    })
}

/// One policy input's frame: path, NUL, then the decimal byte length, NUL,
/// and the exact bytes, or `absent`, NUL, for a missing file. An empty file
/// and an absent one frame differently.
pub fn frame_input(path: &str, content: Option<&[u8]>) -> Vec<u8> {
    let mut frame = Vec::with_capacity(path.len() + content.map_or(0, <[u8]>::len) + 24);
    frame.extend_from_slice(path.as_bytes());
    frame.push(0);
    match content {
        None => frame.extend_from_slice(b"absent"),
        Some(bytes) => {
            frame.extend_from_slice(bytes.len().to_string().as_bytes());
            frame.push(0);
            frame.extend_from_slice(bytes);
        }
    }
    frame.push(0);
    frame
}

/// SHA-256 of the framed [`IMPLEMENTATION_SHA256`] followed by every framed
/// [`POLICY_INPUTS`] file, in list order, read through `workspace`.
///
/// # Errors
///
/// A read error from `workspace`.
pub fn planner_policy_sha256(workspace: &dyn Workspace) -> Result<String> {
    let mut hasher = biscuit_hash::Sha256Hasher::new();
    hasher.update(&frame_input("implementation", Some(IMPLEMENTATION_SHA256.as_bytes())));
    for path in POLICY_INPUTS {
        hasher.update(&frame_input(path, workspace.read(path)?.as_deref()));
    }
    Ok(hasher.finalize())
}

/// The digest of the effective approvals and the day after the earliest
/// expiry among them.
///
/// The gaps are every capability declaration of every environment (governed
/// gaps and available capabilities alike), as written, sorted by environment
/// and capability; the skips
/// are the baseline's entries, sorted by canonical text. Expiry dates are
/// part of each approval; the evaluation date is not, so one state keeps its
/// digest from day to day. The loaders refuse an expired approval, so every
/// approval given here is in effect.
fn approval_state(environments: &[Object], skips: &Object) -> Result<(String, Option<PolicyDate>)> {
    let mut expiries = Vec::new();
    let mut gaps = Vec::new();
    for environment in environments {
        let name = environment.require_str("name")?;
        let Some(capabilities) = environment.object_of("capabilities") else { continue };
        for (capability, value) in capabilities.iter() {
            let Json::Object(governed) = value else { continue };
            expiries.extend(governed.str_of("expiry").and_then(PolicyDate::parse));
            gaps.push((name.to_owned(), key_text(capability), governed.clone()));
        }
    }
    gaps.sort_by(|left, right| (&left.0, &left.1).cmp(&(&right.0, &right.1)));
    let mut skip_entries: Vec<(String, Json)> = Vec::new();
    let entries = skips
        .array_of("entries")
        .ok_or_else(|| PlanError::runtime("the loaded skip policy has no 'entries' list"))?;
    for entry in entries {
        if let Some(expiry) = entry.as_object().and_then(|entry| entry.str_of("expiry")).and_then(PolicyDate::parse) {
            expiries.push(expiry);
        }
        skip_entries.push((canonical(entry), entry.clone()));
    }
    skip_entries.sort_by(|left, right| left.0.cmp(&right.0));

    let gap_list = gaps
        .into_iter()
        .map(|(environment, capability, approval)| {
            Json::Object(crate::obj! {
                "environment" => environment,
                "capability" => capability,
                "approval" => Json::Object(approval),
            })
        })
        .collect();
    let state = crate::obj! {
        "gaps" => Json::Array(gap_list),
        "skips" => Json::Array(skip_entries.into_iter().map(|(_, entry)| entry).collect()),
    };
    let boundary = expiries.into_iter().min().and_then(PolicyDate::next_day);
    Ok((identity(&canonical(&Json::Object(state))), boundary))
}

/// Every time-bounded member exclusion in a [`crate::policy::package_ci_policy`]
/// result, sorted by package.
pub(crate) fn exclusion_expiries(policy: &Object) -> Vec<ExclusionExpiry> {
    let mut found: Vec<ExclusionExpiry> = policy
        .iter()
        .filter_map(|(_, record)| {
            let record = record.as_object()?;
            let exclusion = record.object_of("exclusion")?;
            if exclusion.str_of("exclusion_class") != Some("time-bounded") {
                return None;
            }
            Some(ExclusionExpiry {
                package: record.str_of("package")?.to_owned(),
                expiry: exclusion.str_of("expiry").and_then(PolicyDate::parse)?,
            })
        })
        .collect();
    found.sort();
    found
}

/// The claim a producer publishes for `outcome`, the pristine result of
/// [`crate::select`] under `context`: the selection's canonical bytes'
/// SHA-256 and length, the policy date, the next policy boundary (the
/// earlier of the approvals' and the day after the earliest member
/// exclusion expiry), and the exclusion snapshot. `None` when the context is
/// unpublishable or the outcome is [withheld](Outcome::withheld).
///
/// Pass only an outcome calculated without evidence: accepted cells or
/// rejections would publish one host's evidence as everyone's selection.
///
/// # Errors
///
/// A runtime error when the plan contradicts the context
/// ([`crate::admission::check_plan_against_context`]) or the claim breaks
/// the claim contract.
pub fn selection_claim(context: &PreparedContext, outcome: &Outcome) -> Result<Option<SelectionClaim>> {
    let Some(shared) = context.context().filter(|_| outcome.withheld.is_none()) else {
        return Ok(None);
    };
    crate::admission::check_plan_against_context(&outcome.plan, shared)?;
    let text = canonical_plan(&outcome.plan);
    let exclusion_boundary = outcome.exclusion_expiries.iter().map(|exclusion| exclusion.expiry).min().and_then(PolicyDate::next_day);
    let next_policy_boundary = match (context.next_policy_boundary, exclusion_boundary) {
        (Some(left), Some(right)) => Some(left.min(right)),
        (left, right) => left.or(right),
    };
    let claim = SelectionClaim {
        context: shared.clone(),
        selection_sha256: identity(&text),
        selection_bytes: text.len() as u64,
        policy_evaluated_on: context.policy_date,
        next_policy_boundary,
        exclusion_expiries: outcome.exclusion_expiries.clone(),
    };
    claim
        .to_canonical()
        .map_err(|error| PlanError::Runtime(format!("the selection claim is invalid: {error}")))?;
    Ok(Some(claim))
}
