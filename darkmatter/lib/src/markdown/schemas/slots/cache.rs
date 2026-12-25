//! The process-wide cache of resolved schema templates.
//!
//! A resolution is keyed by what it was computed from, never by who asked:
//!
//! - the template: its identity (the `$schema` value or trigger payload and
//!   where it was written), the exact text of every schema file it read, and
//!   its slots with their authored ranges;
//! - the request context it resolved in, the request's repository, and the
//!   validated document's scope (checkout, package, area) that a slot's
//!   symbol queries search, so documents in different packages never share
//!   a resolved suggestion list;
//! - [`SLOT_RESOLVER_VERSION`] and the embedded function catalog, so a build
//!   that evaluates differently never reuses an older result.
//!
//! An entry keeps what the resolution depended on, and a lookup re-checks it
//! before serving: each file it read (by `stat` first, rehashing only a file
//! whose size or modification time changed), each existence answer, each
//! context input, each call to a captured-context function (the clock,
//! `has_command`, `ipv4`, `package`, ...; called again against the
//! requesting command's captured observations, see
//! [`dependencies`](super::dependencies)), and that the requesting session's
//! permissions and approvals cover every read the resolution made. What a resolution depended
//! on is recorded while its slots evaluate, so it includes every slot that
//! ran: later root-union rounds and the slots of nested `load_data`
//! contracts. A file changed within the modification time's resolution
//! without changing its size is not noticed; that is the cost of not
//! rehashing every input on every lookup.
//!
//! A resolution in which a volatile function ran (git state such as
//! `remote_vendor()`, directly or in a nested contract), that read a URL
//! or a listing, or that a recursive (`%`) search selected a file for, is
//! served only to the session that produced it, because
//! none of those can be re-checked cheaply. Failures are cached like successes, with
//! their dependencies, so creating a missing file or repairing a bad one is
//! a miss; a failure that depends on permissions (a read needing approval
//! or denied for the run, invalid `permissions`), on the resolution in progress (a
//! `dm.schema.slot_cycle`), or a cancellation is never cached. Nothing is
//! written to disk.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::SystemTime;

use biscuit_file::FileResolutionContext;
use simplified_schema::resolve::ResolvedSchema;
use simplified_schema::slots::{PendingSchema, SlotResolutionError, SlotValues};

use super::dependencies::SlotDependencies;
use super::evaluator::ContextDigest;
use crate::markdown::compose::expression::functions::blast_radius::DocumentScope;
use crate::markdown::compose::expression::data::{Observation, ObservationKind};
use crate::markdown::compose::expression::read_gate::ReadTarget;

/// Bumped when slot evaluation or substitution changes what a template
/// resolves to, so an entry computed by an older build is never served.
pub(crate) const SLOT_RESOLVER_VERSION: u32 = 1;

/// The key of one resolution: a BLAKE3 digest of the canonical JSON of its
/// inputs (see the module documentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct ResolutionKey([u8; 32]);

/// The key of resolving `pending`, identified by `template`, in `context`,
/// for the request's `repository` and a document in `scope`, with the
/// symbol index read as `symbols` says.
pub(crate) fn resolution_key(
    pending: &PendingSchema,
    template: &str,
    context: &FileResolutionContext,
    repository: Option<&Path>,
    scope: &DocumentScope,
    symbols: crate::blast_radius::SymbolReading,
) -> ResolutionKey {
    let hex = |bytes: [u8; 32]| bytes.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let sources: Vec<serde_json::Value> = pending
        .read_sources()
        .iter()
        .map(|(path, text)| {
            serde_json::json!([
                biscuit_file::to_forward_slash_string(path),
                hex(biscuit_hash::blake3_hash_bytes(text.as_bytes()))
            ])
        })
        .collect();
    let slots: Vec<serde_json::Value> = pending
        .slots()
        .iter()
        .map(|slot| {
            serde_json::json!([
                slot.origin.as_deref().map(biscuit_file::to_forward_slash_string),
                // The whole authored range: a failure served from here is
                // positioned at these spans.
                slot.span.start,
                slot.span.end,
                slot.expression
            ])
        })
        .collect();
    let canonical = biscuit_hash::canonical_json(&serde_json::json!({
        "version": SLOT_RESOLVER_VERSION,
        "catalog": hex(biscuit_hash::blake3_hash_bytes(
            crate::markdown::compose::expression::catalog::catalog_source().as_bytes()
        )),
        "template": template,
        "sources": sources,
        "slots": slots,
        // A returned definition's imports read the verified bundle the
        // template was met under, which no read source records.
        "bundle": pending.verified_bundle().map(|bundle| {
            serde_json::json!([biscuit_file::to_forward_slash_string(bundle.root()), bundle.revision()])
        }),
        "context": crate::markdown::compose::file_resolution_context_identity(context),
        "repository": repository.map(biscuit_file::to_forward_slash_string),
        "scope": [
            scope.checkout.as_deref().map(biscuit_file::to_forward_slash_string),
            scope.package,
            scope.area,
        ],
        // A stored-only answer is complete only for the generation it read;
        // a later publication must resolve again.
        "symbols": [
            matches!(symbols.policy, crate::blast_radius::AnalysisPolicy::StoredOnly),
            symbols.generation,
        ],
        "home": context.home_dir().is_some(),
    }));
    ResolutionKey(biscuit_hash::blake3_hash_bytes(canonical.as_bytes()))
}

/// What a resolution produced. Both arms are shared so a hit hands out the
/// same result.
pub(crate) type Outcome = Result<Arc<ResolvedSchema>, Arc<SlotResolutionError>>;

/// One input a resolution observed, with the `stat` of a file seen when the
/// entry was stored (`None`: always rehash).
#[derive(Debug, Clone)]
pub(crate) struct InputCheck {
    pub(crate) observation: Observation,
    stat: Option<FileStat>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileStat {
    len: u64,
    modified: SystemTime,
}

fn stat_of(path: &Path) -> Option<FileStat> {
    let metadata = std::fs::metadata(path).ok()?;
    Some(FileStat { len: metadata.len(), modified: metadata.modified().ok()? })
}

/// The local path an observation's read-set entry spells.
fn local_path(observation: &Observation) -> PathBuf {
    PathBuf::from(&observation.entry)
}

impl InputCheck {
    /// `observation`, with the file's `stat` taken now when its bytes still
    /// hash to what was read (a file changed since the read keeps no `stat`,
    /// so the next lookup rehashes it). A read of an open editor buffer keeps
    /// no `stat` either: the file's says nothing about the buffer's bytes, so
    /// once the buffer closes the disk file is rehashed.
    pub(crate) fn capture(observation: Observation) -> Self {
        let stat = match (observation.kind, observation.hash) {
            (ObservationKind::File, Some(hash)) => {
                let path = local_path(&observation);
                if simplified_schema::resolve::buffers::text(&path).is_some() {
                    None
                } else {
                    stat_of(&path).filter(|_| current_hash(&path) == Some(hash))
                }
            }
            _ => None,
        };
        Self { observation, stat }
    }

    /// Whether the input can be re-checked outside the command that
    /// observed it: a URL body, a listing, and a glob cannot cheaply.
    pub(crate) fn rechecks(&self) -> bool {
        matches!(
            self.observation.kind,
            ObservationKind::File | ObservationKind::Exists | ObservationKind::MissingProbe | ObservationKind::Indexed
        )
    }

    /// Whether the input is still what was observed. `trust_stat` lets an
    /// unchanged `stat` stand for unchanged bytes, unless an editor buffer
    /// is open for the file. An input that cannot be
    /// re-checked ([`Self::rechecks`]) never holds.
    pub(crate) fn holds(&self, trust_stat: bool) -> bool {
        let path = local_path(&self.observation);
        match self.observation.kind {
            ObservationKind::File => {
                // An open editor buffer replaces the file, and its edits
                // leave the file's `stat` unchanged.
                if trust_stat
                    && let Some(stat) = self.stat
                    && simplified_schema::resolve::buffers::text(&path).is_none()
                    && stat_of(&path) == Some(stat)
                {
                    return true;
                }
                current_hash(&path) == self.observation.hash
            }
            ObservationKind::Exists => path.exists(),
            ObservationKind::MissingProbe => !path.exists(),
            // Indexed declarations are as old as their publication, whatever
            // the file holds now; nothing here reads it.
            ObservationKind::Indexed => true,
            ObservationKind::Url | ObservationKind::Listing | ObservationKind::Glob => false,
        }
    }
}

/// BLAKE3 of the bytes a slot read of `path` sees now (an open editor
/// buffer's text when there is one); `None` when it cannot be read.
fn current_hash(path: &Path) -> Option<[u8; 32]> {
    match simplified_schema::resolve::buffers::text(path) {
        Some(text) => Some(biscuit_hash::blake3_hash_bytes(text.as_bytes())),
        None => {
            crate::note_work!(SlotInputRehash);
            std::fs::read(path).ok().map(|bytes| biscuit_hash::blake3_hash_bytes(&bytes))
        }
    }
}

/// One context input a slot read, in the context of the file defining the
/// slot (`None`: the request context itself).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ContextCheck {
    pub(crate) defining: Option<PathBuf>,
    pub(crate) digest: ContextDigest,
}

/// One read a resolution's gate allowed, for the coverage check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GrantedRead {
    /// Where the reading slot was written.
    pub(crate) defining: PathBuf,
    pub(crate) target: ReadTarget,
}

/// A stored resolution and what it depended on.
#[derive(Debug)]
pub(crate) struct CacheEntry {
    pub(crate) outcome: Outcome,
    /// The values a successful resolution's slots evaluated to.
    pub(crate) values: Option<SlotValues>,
    pub(crate) inputs: Vec<InputCheck>,
    /// The allowed reads (with their defining files, at every nesting
    /// depth), context inputs, captured calls, and volatility its
    /// evaluations consumed.
    pub(crate) dependencies: SlotDependencies,
    /// The session the entry may be served to, for an entry that depends on
    /// something only that command can vouch for; `None` for any session.
    pub(crate) only_for: Option<u64>,
}

/// The digest each recorded context input has now, in `request`.
pub(crate) fn context_holds(check: &ContextCheck, request: &FileResolutionContext) -> bool {
    let context = super::evaluator::slot_context(request, check.defining.as_deref());
    super::evaluator::context_digest_now(&check.digest.input, &context) == check.digest.digest
}

static CACHE: LazyLock<Mutex<HashMap<ResolutionKey, Arc<CacheEntry>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The stored entry for `key`, unchecked.
pub(crate) fn lookup(key: &ResolutionKey) -> Option<Arc<CacheEntry>> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned()
}

/// Stores `entry` under `key`, replacing an older one.
pub(crate) fn store(key: ResolutionKey, entry: Arc<CacheEntry>) {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner).insert(key, entry);
}

/// Empties the cache (see
/// [`crate::markdown::schemas::reset_process_caches_for_bench`]).
pub(crate) fn clear() {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner).clear();
}

/// Whether a failed resolution may be cached: not when it depends on the
/// permissions and approvals in force (including invalid permissions), on the resolutions in
/// progress on this thread (a cycle), or was canceled.
pub(crate) fn caches_failure(error: &SlotResolutionError) -> bool {
    match error {
        SlotResolutionError::Failed(failed) => failed.iter().all(|(_, failure)| caches_code(failure.code)),
        // A template type's refused read carries the gate's code; a slot's
        // own admission refusal (syntax, a forbidden binding) is cached.
        SlotResolutionError::Refused(refused) => refused.iter().all(|(_, refusal)| caches_code(refusal.code)),
        SlotResolutionError::Canceled => false,
        _ => true,
    }
}

/// Whether a failure with `code` may be kept: not one that depends on the
/// session's permissions and approvals, or what else it is resolving.
fn caches_code(code: Option<&str>) -> bool {
    !code.is_some_and(|code| code == super::codes::SLOT_CYCLE_CODE || super::codes::is_permission_code(code))
}
