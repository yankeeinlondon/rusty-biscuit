//! The process-boundary adapter: the three steps a workflow runs as separate
//! `ci-planner` commands, each reading only files an earlier step or the
//! evidence client wrote.
//!
//! 1. **Context** ([`prepare`]): the planning context of a `select` request,
//!    derived from the request, a few trusted flags ([`ContextFlags`]), and
//!    the committed facts of the checkout ([`committed_facts`]: the head's
//!    tree, the committed diff, and whether the checkout is that tree).
//!    [`context_text`] is the file it writes.
//! 2. **Resolve** ([`resolve`]): reuse an admitted candidate from a lookup
//!    snapshot file ([`read_lookup_snapshot`]) or calculate, reporting why
//!    ([`ResolutionReport`]), with the claim a producer publishes, which
//!    [`recheck_checkout`] confirms against the checkout before it is
//!    written.
//! 3. **Apply** ([`apply_bound`]): bound evidence. The receiver reads the
//!    evidence client's `decision` document ([`read_verification`]) and
//!    binds it itself to the selection bytes, the context file, and the
//!    selection's cell list before [`crate::verify_selection`] and
//!    [`crate::apply_evidence`] run; a decision document alone authorizes
//!    nothing.
//!
//! No step trusts a value another step carried when it can derive it: the
//! resolve step re-prepares its context and refuses a context file that
//! differs, and the apply step recomputes the selection and context digests.
//! The commands are described in `ci-planner/docs/plan-reuse.md`.

mod checkout;
mod resolve;
mod verification;

pub use checkout::{UncommittedChange, checkout_departure, hidden_departure, uncommitted_changes};
pub use resolve::{
    LOOKUP_SNAPSHOT_KIND, LOOKUP_SNAPSHOT_VERSION, ResolutionReport, Resolved, lookup_snapshot_text,
    read_lookup_snapshot, resolve,
};
pub use verification::{BoundApply, Verification, apply_bound, parse_scope, read_verification};

use std::path::Path;

use evidence_client::contracts::Document;
use evidence_client::git_inputs::ObjectId;
use evidence_client::plan_contract::RESOLVED_PLAN_SCHEMA_VERSION;
use evidence_client::plan_contract::transport::{ChangeInventory, DiffKind, PlanningContext};

use crate::context::{ContextRequest, PreparedContext, RepositoryIdentity, prepare_context};
use crate::diff::{ChangedPaths, committed_changes};
use crate::doc::{Json, Object};
use crate::error::{PlanError, Result};
use crate::host::Workspace;
use crate::request::SelectRequest;

/// The read ceiling of a lookup snapshot or verification file: each may hold
/// several selections or evidence entries of up to 8 MiB.
pub const ADAPTER_INPUT_LIMIT: usize = 64 * 1024 * 1024;

/// One option an adapter command adds to the `select` flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterOption {
    pub name: &'static str,
    /// `false` for a flag that takes no value.
    pub takes_value: bool,
}

const fn value(name: &'static str) -> AdapterOption {
    AdapterOption { name, takes_value: true }
}

const fn flag(name: &'static str) -> AdapterOption {
    AdapterOption { name, takes_value: false }
}

/// The packages whose Linux work the proven run did only in part.
pub const REDUCED_PACKAGES_FILE: &str = "--reduced-packages-file";
/// The packages whose Linux lint alone is planned again.
pub const LINT_PACKAGES_FILE: &str = "--lint-packages-file";

/// The trusted inputs of a planning context that a `select` request does not
/// carry.
pub const CONTEXT_OPTIONS: &[AdapterOption] = &[
    value("--repository-id"),
    value("--integration-ref"),
    value("--request-mode"),
    value("--whole-run-proof"),
    value(REDUCED_PACKAGES_FILE),
    value(LINT_PACKAGES_FILE),
    flag("--partial-paths"),
];

/// `ci-planner context`'s own options.
pub const CONTEXT_COMMAND_OPTIONS: &[AdapterOption] = &[value("--context-out")];

/// `ci-planner resolve`'s own options.
pub const RESOLVE_COMMAND_OPTIONS: &[AdapterOption] =
    &[value("--context"), value("--candidates"), value("--claim-out"), value("--status-out")];

/// `ci-planner apply`'s bound-evidence options.
pub const BOUND_APPLY_OPTIONS: &[AdapterOption] =
    &[value("--verification"), value("--scope"), flag("--overlay-failures")];

/// `ci-planner select`'s options for the document describing its plan
/// ([`crate::selection::test_code::shipped`]).
pub const CANDIDATE_OPTIONS: &[AdapterOption] = &[value("--candidate-out"), value("--candidate-plan")];

/// An argument vector with the adapter's options taken out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SplitArgs {
    values: Vec<(&'static str, String)>,
    flags: Vec<&'static str>,
    /// Every other argument, in order, for the `select` or `apply` parser.
    pub rest: Vec<String>,
}

impl SplitArgs {
    /// The last value given for `name`.
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values.iter().rev().find(|(option, _)| *option == name).map(|(_, value)| value.as_str())
    }

    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(&name)
    }

    /// Whether any option of `options` was given.
    pub fn any_of(&self, options: &[AdapterOption]) -> bool {
        options.iter().any(|option| self.flag(option.name) || self.value(option.name).is_some())
    }
}

/// Takes `options` out of `argv` (`--name value` or `--name=value`; the last
/// value wins, as the `select` parser's do), leaving everything else, in
/// order, in [`SplitArgs::rest`]. Nothing after `--` is an option.
///
/// # Errors
///
/// A usage error for a value option without its value, or a value given to
/// a flag.
pub fn split_options(argv: &[String], options: &[&[AdapterOption]]) -> Result<SplitArgs> {
    let mut split = SplitArgs::default();
    let mut arguments = argv.iter();
    while let Some(argument) = arguments.next() {
        if argument == "--" {
            split.rest.push(argument.clone());
            split.rest.extend(arguments.by_ref().cloned());
            break;
        }
        let (name, inline) = match argument.split_once('=') {
            Some((name, value)) if name.starts_with("--") => (name, Some(value)),
            _ => (argument.as_str(), None),
        };
        let Some(option) = options.iter().flat_map(|set| set.iter()).find(|option| option.name == name) else {
            split.rest.push(argument.clone());
            continue;
        };
        match (option.takes_value, inline) {
            (false, None) => split.flags.push(option.name),
            (false, Some(_)) => {
                return Err(PlanError::usage(format!("argument {}: ignored explicit argument", option.name)));
            }
            (true, Some(value)) => split.values.push((option.name, value.to_owned())),
            (true, None) => match arguments.next() {
                Some(value) if !value.starts_with("--") => split.values.push((option.name, value.clone())),
                _ => return Err(PlanError::usage(format!("argument {}: expected one argument", option.name))),
            },
        }
    }
    Ok(split)
}

/// The trusted inputs of a planning context beyond its `select` request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextFlags {
    /// `--repository-id N` and `--integration-ref REF`: the forge's verified
    /// identity. The adapter has no anonymous request.
    pub repository: RepositoryIdentity,
    /// `--request-mode recheck|full`: an admitted manual request's mode.
    pub request_mode: Option<String>,
    /// `--whole-run-proof SHA256`: the digest of the verified whole-run
    /// proof; given exactly when `--proven-event` is.
    pub whole_run_proof: Option<String>,
    /// `--partial-paths`: the change list is a caller's partial list.
    pub partial_paths: bool,
}

impl ContextFlags {
    /// Reads [`CONTEXT_OPTIONS`] from `split`.
    ///
    /// # Errors
    ///
    /// A usage error for a missing repository identity, a repository ID that
    /// is not a positive integer, or a whole-run proof that is not a SHA-256.
    pub fn from_split(split: &SplitArgs) -> Result<Self> {
        let required = |name: &str| {
            split
                .value(name)
                .filter(|value| !value.is_empty())
                .ok_or_else(|| PlanError::usage(format!("the following arguments are required: {name}")))
        };
        let id = required("--repository-id")?;
        let repository_id = id
            .parse::<u64>()
            .ok()
            .filter(|id| *id > 0)
            .ok_or_else(|| PlanError::usage(format!("argument --repository-id: invalid positive integer: {id:?}")))?;
        let integration_ref = required("--integration-ref")?.to_owned();
        let whole_run_proof = split.value("--whole-run-proof").map(str::to_owned);
        if let Some(proof) = &whole_run_proof
            && !is_sha256(proof)
        {
            return Err(PlanError::usage(format!(
                "argument --whole-run-proof: {proof:?} is not a SHA-256 digest (64 lowercase hex digits)"
            )));
        }
        Ok(Self {
            repository: RepositoryIdentity { repository_id, integration_ref },
            request_mode: split.value("--request-mode").map(str::to_owned),
            whole_run_proof,
            partial_paths: split.flag("--partial-paths"),
        })
    }

    /// [`REDUCED_PACKAGES_FILE`] or [`LINT_PACKAGES_FILE`], given only with
    /// the verified proof whose digest covers the list.
    ///
    /// # Errors
    ///
    /// A usage error when `--whole-run-proof` is not given with it.
    pub fn package_list_file<'s>(&self, split: &'s SplitArgs, option: &str) -> Result<Option<&'s str>> {
        let file = split.value(option);
        if file.is_some() && self.whole_run_proof.is_none() {
            return Err(PlanError::usage(format!("argument {option}: requires --proven-event and --whole-run-proof")));
        }
        Ok(file)
    }
}

/// What the committed history says about a request: the head's tree and,
/// for a request with a base and no `--all`, the committed diff; and
/// whether the checkout selection will read is that tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommittedFacts {
    pub tree: ObjectId,
    pub changes: Option<ChangedPaths>,
    /// Why the checkout is not the clean committed tree of the head
    /// ([`checkout_departure`]); `Some` makes the request a worktree
    /// preview.
    pub departure: Option<String>,
}

/// Reads [`CommittedFacts`] from the repository at `repository` in-process
/// (gix and `sniff`); no `git` subprocess.
///
/// # Errors
///
/// A usage error when the request names no head; a runtime error when the
/// repository cannot be opened, a revision is not a commit, or the diff
/// fails ([`committed_changes`]).
pub fn committed_facts(repository: &Path, request: &SelectRequest) -> Result<CommittedFacts> {
    if request.head == crate::NULL_OID {
        return Err(PlanError::usage("a planning context needs --head"));
    }
    let failed = |error: &dyn std::fmt::Display| {
        PlanError::runtime(format!("could not read the tree of {}: {error}", request.head))
    };
    let opened = gix::open(repository).map_err(|error| failed(&error))?;
    let tree = opened
        .rev_parse_single(request.head.as_str())
        .map_err(|error| failed(&error))?
        .object()
        .map_err(|error| failed(&error))?
        .peel_to_commit()
        .map_err(|error| failed(&error))?
        .tree_id()
        .map_err(|error| failed(&error))?
        .to_string();
    let changes = (!request.all && request.base != crate::NULL_OID)
        .then(|| committed_changes(repository, &request.base, &request.head))
        .transpose()?;
    let departure = checkout_departure(repository, &request.head)?;
    Ok(CommittedFacts { tree: ObjectId(tree), changes, departure })
}

/// Refuses a claim of `resolved` when the checkout no longer is the
/// committed tree of `request`'s head: an edit made after the context was
/// prepared, or while the selection was calculated, must not publish. A
/// result without a claim (a reuse, or an unpublishable request) passes.
///
/// # Errors
///
/// A runtime error naming the departure; otherwise as
/// [`checkout_departure`].
pub fn recheck_checkout(resolved: &Resolved, repository: &Path, request: &SelectRequest) -> Result<()> {
    if resolved.claim.is_none() {
        return Ok(());
    }
    match checkout_departure(repository, &request.head)? {
        None => Ok(()),
        Some(why) => Err(PlanError::runtime(format!(
            "the checkout changed while the selection was calculated ({why}); no selection claim is written"
        ))),
    }
}

/// The [`ContextRequest`] of a `select` request.
///
/// | Request | Diff kind | Paths bound |
/// | --- | --- | --- |
/// | `--all` | `full_workspace` (base as given) | the caller's, so given paths make it `unbound-paths` |
/// | base all zeros | `unavailable_base` | the caller's, likewise |
/// | otherwise, empty committed diff | `empty` | none |
/// | otherwise | `computed` | the committed diff's |
///
/// A request with a base and no anchors whose own path lists are not the
/// committed diff is `partial-paths`, as is any request with
/// `--partial-paths`. The post-merge proof is the SHA-256 of the anchors
/// file's bytes, or of `full-recovery-anchors`, NUL, and the reason. The
/// policy date is the request's. A checkout that departs from the head
/// ([`CommittedFacts::departure`]) makes the request a worktree preview.
///
/// # Errors
///
/// [`SelectRequest::validate`]'s usage errors; a usage error for a request
/// without `--event` or `--head`, or with `--proven-event` and
/// `--whole-run-proof` not given together; a runtime error when a
/// computed-diff request's facts carry no diff.
pub fn context_request(request: &SelectRequest, flags: &ContextFlags, facts: &CommittedFacts) -> Result<ContextRequest> {
    request.validate()?;
    let event = request.event.clone().ok_or_else(|| PlanError::usage("a planning context needs --event"))?;
    if request.head == crate::NULL_OID {
        return Err(PlanError::usage("a planning context needs --head"));
    }
    if request.proven_event.is_some() != flags.whole_run_proof.is_some() {
        return Err(PlanError::usage("--proven-event and --whole-run-proof are given together or not at all"));
    }
    let given = ChangedPaths {
        changed: request.files.clone(),
        deleted: request.deleted.clone(),
        renamed_from: request.renamed_from.clone(),
    };
    let anchored = request.anchors.is_some() || request.full_recovery_anchors.is_some();
    let mut partial_paths = flags.partial_paths;
    let (diff_kind, base, paths) = if request.all {
        (DiffKind::FullWorkspace, Some(ObjectId(request.base.clone())), given)
    } else if request.base == crate::NULL_OID {
        (DiffKind::UnavailableBase, None, given)
    } else {
        let committed = facts
            .changes
            .clone()
            .ok_or_else(|| PlanError::runtime("the committed diff was not read for a request with a base"))?;
        if !anchored && inventory(&given) != inventory(&committed) {
            partial_paths = true;
        }
        let kind = if inventory(&committed).is_empty() { DiffKind::Empty } else { DiffKind::Computed };
        (kind, Some(ObjectId(request.base.clone())), committed)
    };
    let post_merge_proof = match (&request.anchors, &request.full_recovery_anchors) {
        (Some(bytes), _) => Some(biscuit_hash::sha256_hash_bytes(bytes)),
        (None, Some(reason)) => {
            Some(biscuit_hash::sha256_hash_bytes(format!("full-recovery-anchors\0{reason}").as_bytes()))
        }
        (None, None) => None,
    };
    Ok(ContextRequest {
        repository: Some(flags.repository.clone()),
        base,
        head: ObjectId(request.head.clone()),
        tree: facts.tree.clone(),
        diff_kind,
        changed: paths.changed,
        deleted: paths.deleted,
        renamed_from: paths.renamed_from,
        event,
        request_mode: flags.request_mode.clone(),
        full_workspace: request.all,
        all_environments: request.all_environments,
        environments: request.environments.clone(),
        whole_run_proof: flags.whole_run_proof.clone(),
        post_merge_proof,
        resolved_plan_version: request.plan_generation.unwrap_or(RESOLVED_PLAN_SCHEMA_VERSION),
        policy_date: request.policy_date()?,
        worktree_preview: facts.departure.is_some(),
        partial_paths,
        release: request.release_packages.is_some() || request.release_comparison.is_some(),
    })
}

fn inventory(paths: &ChangedPaths) -> ChangeInventory {
    ChangeInventory::new(&paths.changed, &paths.deleted, &paths.renamed_from)
}

/// [`context_request`], then [`prepare_context`] over `workspace`.
///
/// # Errors
///
/// As either.
pub fn prepare(
    request: &SelectRequest,
    flags: &ContextFlags,
    facts: &CommittedFacts,
    workspace: &dyn Workspace,
) -> Result<PreparedContext> {
    prepare_context(&context_request(request, flags, facts)?, workspace)
}

/// The context file: the `ci_planning_context` canonical text, written for
/// an unpublishable request too (its fields, with the real identity).
///
/// # Errors
///
/// A runtime error when the context breaks its contract, which
/// [`prepare_context`] has already checked.
pub fn context_text(prepared: &PreparedContext) -> Result<String> {
    prepared
        .fields()
        .to_canonical()
        .map_err(|error| PlanError::Runtime(format!("the planning context is invalid: {error}")))
}

/// `ci-planner context`'s stdout: `{publishable, context_sha256,
/// unpublishable}`, the key `null` and the reason a code exactly when the
/// request may not share.
pub fn context_report(prepared: &PreparedContext) -> Json {
    let mut report = Object::new();
    report
        .insert("publishable", prepared.sha256().is_some())
        .insert("context_sha256", prepared.sha256())
        .insert("unpublishable", prepared.unpublishable().map(|reason| reason.code()));
    Json::Object(report)
}

/// Reads a context file, naming `source` in the error.
///
/// # Errors
///
/// A runtime error with the strict loader's problems.
pub fn read_context_file(source: &str, bytes: &[u8]) -> Result<PlanningContext> {
    PlanningContext::load(bytes).map_err(|error| PlanError::Runtime(format!("{source}: {error}")))
}

/// Refuses a context file that is not `prepared`'s context.
///
/// # Errors
///
/// A runtime error naming `source` and the first member that differs.
pub fn check_context_file(prepared: &PreparedContext, file: &PlanningContext, source: &str) -> Result<()> {
    let ours = prepared.fields();
    if ours == file {
        return Ok(());
    }
    let (left, right) = (ours.to_json(), file.to_json());
    let member = match (&left, &right) {
        (Json::Object(left), Json::Object(right)) => {
            left.sorted().into_iter().find(|(key, value)| right.get(&key.to_string_lossy()) != Some(*value))
                .map(|(key, _)| key.to_string_lossy())
        }
        _ => None,
    };
    Err(PlanError::Runtime(format!(
        "{source}: the planning context is not this request's: {} differs",
        member.as_deref().unwrap_or("a member")
    )))
}

fn is_sha256(text: &str) -> bool {
    text.len() == 64 && text.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
