//! One command's schema-slot resolutions: the grants its reads are decided
//! by, the snapshots it pinned, and the templates it is resolving.
//!
//! A [`SlotSession`] belongs to one command (one `md` invocation, one
//! library composition, one editor resolution job). Every pass of the command that
//! validates a document against a template resolves it through the same
//! session, so:
//!
//! - **reads are decided by one captured configuration.** The session
//!   builds one [`SlotGrants`] on first use from the captured
//!   `permissions` (never reloaded mid-run), the approvals pre-flight gave
//!   for this run, the command's `--allow host=HOST` values and network
//!   permission, and the approval handler. An approval given later in the
//!   run (a computed target) lasts for the rest of the run.
//! - **one snapshot is pinned per template and context.** A later validation
//!   in the run gets the same concrete schema. When the command's data memo
//!   moved on (a shell command or lifecycle effect ran), the pin's inputs are
//!   rehashed first; any change drops the pin and the template resolves
//!   again, under the grants the run already decided. Nothing validates
//!   against a stale snapshot.
//! - **a resolution in progress is never re-entered.** A slot whose
//!   `load_data` contract names a template being resolved on this thread is
//!   the typed cycle `dm.schema.slot_cycle`, positioned at the outer slot.
//!
//! Across commands, resolutions are shared through the process-wide
//! [`cache`](super::cache), which re-checks what each entry depended on and
//! that this session's grants cover every read it made.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use biscuit_file::FileResolutionContext;
use simplified_schema::SchemaError;
use simplified_schema::resolve::ResolvedSchema;
use simplified_schema::simplified::{DefinitionTable, SchemaRoot, Slot};
use simplified_schema::slots::{
    PendingSchema, SlotFailure, SlotHost, SlotKey, SlotResolutionError, SlotRunRequest, SlotValues,
};
use simplified_schema::{SlotResolutionFailure, UnresolvedSlots};

use super::cache::{self, CacheEntry, GrantedRead, InputCheck, Outcome, ResolutionKey};
use super::codes::SLOT_CYCLE_CODE;
use super::dependencies::{self, SlotDependencies};
use super::evaluator::{SlotEvaluator, SlotGates};
use super::grants::gate::{NotSavedWarnings, RunGates, SlotGrants, SlotPermissions, reading_context, save_file_approval};
use super::grants::{Grant, GrantBook, GrantScope, GrantTarget};
use super::host::DarkmatterSlotHost;
use crate::config::load::ConfigSnapshot;
use crate::config::network::NetworkPermission;
use crate::markdown::compose::ComposeWarning;
use crate::markdown::compose::DataRuntime;
use super::observations::SessionObservations;
use crate::markdown::compose::context::capture::CapturedObservations;
use crate::markdown::compose::expression::iteration::IterationLimits;
use crate::markdown::compose::expression::ExpressionError;
use crate::markdown::compose::expression::functions::blast_radius::DocumentScope;
use crate::markdown::compose::expression::read_gate::{GateRefusal, ReadGate, ReadTarget};
use crate::markdown::compose::remote_fetch::RemoteFetchRuntime;
use crate::markdown::compose::shell_expansion::ShellApprovalHandler;

/// How far a session may go to resolve a template.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SessionMode {
    /// Resolve with the configured permissions and this run's approvals,
    /// asking the approval handler (when there is one) about anything else.
    #[default]
    Full,
    /// Resolve with the configured permissions and this run's approvals
    /// only; never ask. A template a read nothing allows (or a deny for this
    /// run) stops is left unresolved ([`SchemaError::UnresolvedSlots`]),
    /// which a reference check defers like any value only composition can
    /// judge.
    ReferenceCheck,
    /// Never resolve: a template stays unresolved
    /// ([`SchemaError::UnresolvedSlots`]).
    Passive,
}

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

/// One command's schema-slot resolutions; see the module documentation.
///
/// Build one per command and share it (it is cheap to clone behind an
/// `Arc`) through
/// [`ComposeOptions::with_slot_session`](crate::markdown::compose::ComposeOptions::with_slot_session)
/// or [`DarkmatterSchemas::with_slot_session`](crate::markdown::schemas::DarkmatterSchemas::with_slot_session).
/// Nothing is read until a template needs resolving.
pub struct SlotSession {
    id: u64,
    data: DataRuntime,
    observations: Arc<SessionObservations>,
    remote: Option<RemoteFetchRuntime>,
    /// A dry run's shared observations: the slots' remote runtime for a
    /// fetch policy is the one every pass of the invocation reads through.
    shared: Option<crate::markdown::compose::passive::PassiveObservations>,
    hosts: Vec<String>,
    network: Option<NetworkPermission>,
    repository_root: Option<PathBuf>,
    handler: Option<Arc<dyn ShellApprovalHandler>>,
    run_grants: Vec<Grant>,
    mode: SessionMode,
    configuration: Configuration,
    permissions: OnceLock<(SlotPermissions, NetworkPermission)>,
    not_saved: NotSavedWarnings,
    cancel: Option<Arc<AtomicBool>>,
    limits: Option<IterationLimits>,
    grants: OnceLock<Arc<SlotGrants>>,
    pinned: Mutex<HashMap<ResolutionKey, Pin>>,
    /// URLs a reference check left unread because they needed an approval
    /// it never asks for, not yet taken by [`Self::take_unapproved_urls`].
    unapproved_urls: Mutex<Vec<String>>,
    /// The list kinds a slot's `load_data` recognizes.
    lists: crate::markdown::lists::ListAuthority,
    /// How the slots' symbol queries read the symbol index.
    symbol_reading: crate::blast_radius::SymbolReading,
}

/// Where a session's permissions come from.
#[derive(Debug, Clone)]
enum Configuration {
    /// None: nothing is pre-approved and nothing can be saved.
    Unconfigured,
    /// A snapshot the caller captured, with no request context: an "always
    /// allow" applies for the run but is not saved.
    Captured(Arc<ConfigSnapshot>),
    /// A snapshot captured for a request whose context an "always allow" is
    /// judged from (and saved with).
    CapturedFor(Arc<ConfigSnapshot>, Box<FileResolutionContext>),
    /// Loaded passively, once, for this context when first needed; an
    /// "always allow" is judged from it too.
    LoadFor(Box<FileResolutionContext>),
}

impl std::fmt::Debug for SlotSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SlotSession")
            .field("id", &self.id)
            .field("mode", &self.mode)
            .field("repository_root", &self.repository_root)
            .field("handler", &self.handler.is_some())
            .finish_non_exhaustive()
    }
}

/// A snapshot pinned for the command, with the memo generation it was last
/// confirmed at and the inputs and captured calls that confirm it.
struct Pin {
    outcome: Outcome,
    /// The values a successful resolution's slots evaluated to, so the
    /// editor's compatibility projection replays it without evaluating.
    values: Option<SlotValues>,
    generation: u64,
    inputs: Vec<InputCheck>,
    dependencies: SlotDependencies,
}

thread_local! {
    /// The templates being resolved on this thread, by session, innermost
    /// last; and the session whose slot is evaluating, for a nested
    /// contract to resolve through.
    static RESOLVING: RefCell<Vec<(Arc<SlotSession>, String, FileResolutionContext)>> = const { RefCell::new(Vec::new()) };
}

/// Pops [`RESOLVING`] when a resolution ends, however it ends.
struct Resolving;

impl Resolving {
    fn enter(session: &Arc<SlotSession>, template: String, context: &FileResolutionContext) -> Self {
        RESOLVING.with_borrow_mut(|stack| stack.push((Arc::clone(session), template, context.clone())));
        Self
    }
}

impl Drop for Resolving {
    fn drop(&mut self) {
        RESOLVING.with_borrow_mut(Vec::pop);
    }
}

/// Whether `template` is being resolved by `session` on this thread.
fn in_progress(session: u64, template: &str) -> bool {
    RESOLVING.with_borrow(|stack| stack.iter().any(|(owner, key, _)| owner.id == session && key == template))
}

/// The session whose slot is evaluating on this thread, and that
/// resolution's request context.
fn active() -> Option<(Arc<SlotSession>, FileResolutionContext)> {
    RESOLVING.with_borrow(|stack| stack.last().map(|(session, _, context)| (Arc::clone(session), context.clone())))
}

/// The session whose slot is evaluating on this thread, if any: a schema a
/// slot's evaluation prepares (a list's `$state`) resolves its own
/// templates through it.
pub(crate) fn active_session() -> Option<Arc<SlotSession>> {
    active().map(|(session, _)| session)
}

/// The id of the session whose slot is evaluating on this thread; the data
/// memo keys a contract prepared there apart from one prepared outside.
pub(crate) fn active_session_id() -> Option<u64> {
    RESOLVING.with_borrow(|stack| stack.last().map(|(session, _, _)| session.id))
}

/// The cycle a nested resolution met: the template it needed is already
/// being resolved.
#[derive(Debug, Clone)]
pub(crate) struct SlotCycle {
    pub(crate) template: String,
}

impl std::fmt::Display for SlotCycle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "resolving this slot needs `{}`, whose slots are being resolved", self.template)
    }
}

impl std::error::Error for SlotCycle {}

impl SlotSession {
    /// A session for one command reading through `data` (the command's
    /// `load_data` runtime, whose memo and read set the slots share), with
    /// no configuration (nothing is pre-approved, so only this run's
    /// approvals allow a read) until [`Self::with_config_snapshot`] supplies
    /// one, and no handler.
    pub fn new(data: DataRuntime) -> Self {
        Self {
            id: NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
            data,
            observations: Arc::new(SessionObservations::supplied(CapturedObservations::default())),
            remote: None,
            shared: None,
            hosts: Vec::new(),
            network: None,
            repository_root: None,
            handler: None,
            run_grants: Vec::new(),
            mode: SessionMode::Full,
            configuration: Configuration::Unconfigured,
            permissions: OnceLock::new(),
            not_saved: NotSavedWarnings::default(),
            cancel: None,
            limits: None,
            grants: OnceLock::new(),
            pinned: Mutex::new(HashMap::new()),
            unapproved_urls: Mutex::new(Vec::new()),
            lists: Default::default(),
            symbol_reading: crate::blast_radius::SymbolReading::default(),
        }
    }

    /// The session a composition request builds when its caller attached
    /// none: the request's data runtime, captured observations, remote
    /// runtime, `--allow host=HOST` values, configuration snapshot (its
    /// `permissions` and `network`), repository, and approval handler. A
    /// slot calling a function that reads a
    /// group the request has not captured (`ipv4()` in a referenced schema
    /// the document never names) has it captured when it first runs: the
    /// `Repo` group from the request's repository observation, the others
    /// through the request's context authority, so a frozen context still
    /// fails that slot. The repository is always the checkout the request
    /// resolves in: options whose observation describes another checkout
    /// (captured in a parent of the request's nested one) have `Repo`
    /// captured from the request's own repository instead, and slot
    /// resolutions keyed by its root. A command that composes more than once
    /// builds it once from its first request and attaches it to every pass
    /// with [`ComposeOptions::with_slot_session`](crate::markdown::compose::ComposeOptions::with_slot_session).
    /// Attach the command's data runtime to the request first
    /// (`ComposeOptions::with_data_runtime`): a request without one gives the
    /// session a runtime of its own, whose reads never reach the command's
    /// read set.
    ///
    /// A dry run's session ([`ComposeOptions::with_dry_run`](crate::markdown::compose::ComposeOptions::with_dry_run))
    /// is a [`SessionMode::ReferenceCheck`] one: it never asks.
    pub fn for_request(request: &crate::markdown::compose::ComposeRequest) -> Self {
        let options = request.options();
        let checkout = request.resolution_context();
        let own_repository = options.slot_repository_describes(checkout);
        let repository_root = if own_repository {
            options.slot_repository_root()
        } else {
            checkout.repository_root().map(Path::to_path_buf)
        };
        let mut session = Self::new(options.data_runtime())
            .with_repository_root(repository_root)
            .with_allowed_hosts(options.remote_read_config.http_hosts().cloned().collect())
            .with_network(options.network_permission());
        session.observations = Arc::new(if own_repository {
            SessionObservations::for_request(options.context(), options.context_authority(), options.slot_repository())
        } else {
            // Options captured in another checkout (a parent of the
            // request's nested one) keep their `ctx.*` values, but a slot's
            // `package()` describes the request's own repository.
            SessionObservations::for_request_in_checkout(options.context(), options.context_authority(), checkout)
        });
        session.remote = options.remote_fetch.clone();
        session.lists = options.list_authority();
        session.shared = options.passive_session().map(|passive| passive.observations().clone());
        session.configuration = Configuration::CapturedFor(
            Arc::clone(request.config_snapshot()),
            Box::new(request.resolution_context().clone()),
        );
        if let Some(handler) = &options.shell_approval_handler {
            session = session.with_handler(Arc::clone(handler));
        }
        // A dry run asks nothing: a slot whose read no grant allows leaves
        // its template unresolved, as a reference check does.
        if options.is_dry_run() {
            session = session.with_mode(SessionMode::ReferenceCheck);
        }
        session
    }

    /// A session for a command that validates without composing (`md schema
    /// validate`, `md clean`): reading through `data`, with the
    /// configuration `context` names (loaded passively when a template first
    /// needs it, unless [`Self::with_config_snapshot`] supplies one; a
    /// repository's committed policy is read from its `HEAD` then), and the
    /// network permission it holds. A slot calling a function that reads a
    /// captured group (`package()`, `ipv4()`, `has_agentic_cli()`) has the
    /// group captured from `context` when it first runs: with `context`'s
    /// environment, the repository at `context`'s repository root (none when
    /// it has none). A slot probing `PATH` (`has_command`) reads `context`'s
    /// own.
    pub fn for_context(data: DataRuntime, context: &FileResolutionContext) -> Self {
        let mut session = Self::new(data).with_repository_root(context.repository_root().map(Path::to_path_buf));
        session.configuration = Configuration::LoadFor(Box::new(context.clone()));
        session.observations = Arc::new(SessionObservations::for_context(context));
        session
    }

    /// Fetches the slots' URLs through a dry run's shared runtime for the
    /// slots' fetch policy, so a URL the run's other passes fetched under
    /// the same decision is not requested again. Each read is still judged
    /// by this session's gate first. A session built
    /// [`for_request`](Self::for_request) of a dry run shares its
    /// observations already.
    #[must_use]
    pub fn with_passive_observations(mut self, observations: crate::markdown::compose::passive::PassiveObservations) -> Self {
        self.shared = Some(observations);
        self
    }

    /// Reads the symbol index as `reading` says in every slot's symbol
    /// queries: an editor passes [`SymbolReading::stored_only`](crate::blast_radius::SymbolReading::stored_only)
    /// with the index generation it last published, so a slot never waits
    /// on analysis and a resolution made before a publication is never
    /// reused after it (the reading is part of every resolution key).
    #[must_use]
    pub fn with_symbol_reading(mut self, reading: crate::blast_radius::SymbolReading) -> Self {
        self.symbol_reading = reading;
        self
    }

    /// Resolves no further than `mode`.
    #[must_use]
    pub fn with_mode(mut self, mode: SessionMode) -> Self {
        self.mode = mode;
        self
    }

    /// Asks `handler` about a read nothing else decides.
    #[must_use]
    pub fn with_handler(mut self, handler: Arc<dyn ShellApprovalHandler>) -> Self {
        self.handler = Some(handler);
        self
    }

    /// Adds approvals that last for this run (pre-flight's
    /// [`slot_grants`](crate::markdown::compose::preflight::ComposePreflightApprovals::slot_grants)).
    ///
    /// An "always allow" of a file ([`GrantScope::Persisted`]) is saved to
    /// the user's `permissions.file-read` now (an exclusion is judged from
    /// the request's document), and applies for this run either way; a save
    /// that fails is reported by [`Self::take_not_saved_warnings`]. An
    /// approval naming a folder or a site is ignored.
    #[must_use]
    pub fn with_run_grants(mut self, grants: impl IntoIterator<Item = Grant>) -> Self {
        for grant in grants {
            if !grant.is_applicable() {
                continue;
            }
            if grant.scope == GrantScope::Persisted
                && let GrantTarget::File(path) = &grant.target
                && let Configuration::CapturedFor(_, reading) | Configuration::LoadFor(reading) = &self.configuration
            {
                save_file_approval(&self.permissions().0, path, reading, &self.not_saved);
            }
            self.run_grants.push(Grant { scope: GrantScope::Once, ..grant });
        }
        self
    }

    /// The command's `--allow host=HOST` values: each allows its host's URLs
    /// for this run.
    #[must_use]
    pub fn with_allowed_hosts(mut self, hosts: Vec<String>) -> Self {
        self.hosts = hosts;
        self
    }

    /// Decides slot URL reads under `network`, as composition does, in
    /// place of the configuration's own; without either a session allows
    /// only its hosts.
    #[must_use]
    pub fn with_network(mut self, network: NetworkPermission) -> Self {
        self.network = Some(network);
        self
    }

    /// Keys resolutions by the repository at `root`: the request's own
    /// observation, never a new discovery.
    #[must_use]
    pub fn with_repository_root(mut self, root: Option<PathBuf>) -> Self {
        self.repository_root = root;
        self
    }

    /// Decides reads by `snapshot`'s `permissions` (and, unless
    /// [`Self::with_network`] says otherwise, its `network`): the captured
    /// configuration, never reloaded during the run. Call it before
    /// [`Self::with_run_grants`], whose "always allow" approvals it saves.
    #[must_use]
    pub fn with_config_snapshot(mut self, snapshot: Arc<ConfigSnapshot>) -> Self {
        self.configuration = match std::mem::replace(&mut self.configuration, Configuration::Unconfigured) {
            Configuration::CapturedFor(_, context) | Configuration::LoadFor(context) => {
                Configuration::CapturedFor(snapshot, context)
            }
            Configuration::Unconfigured | Configuration::Captured(_) => Configuration::Captured(snapshot),
        };
        self.permissions = OnceLock::new();
        self
    }

    /// The `dm.config.not_saved` warnings left so far by "always allow"
    /// approvals that could not be saved (each still applied for the run),
    /// drained: a composition reports them in its report.
    pub fn take_not_saved_warnings(&self) -> Vec<ComposeWarning> {
        std::mem::take(&mut *self.not_saved.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The permissions and network permission the run decides by, resolved
    /// once.
    fn permissions(&self) -> &(SlotPermissions, NetworkPermission) {
        self.permissions.get_or_init(|| {
            let snapshot = match &self.configuration {
                Configuration::Unconfigured => None,
                Configuration::Captured(snapshot) | Configuration::CapturedFor(snapshot, _) => Some(Ok(Arc::clone(snapshot))),
                Configuration::LoadFor(context) => Some(load_passively(context).map(Arc::new)),
            };
            match snapshot {
                None => (SlotPermissions::Unconfigured, NetworkPermission::Deny),
                Some(Ok(snapshot)) => (SlotPermissions::of(&snapshot), NetworkPermission::from_snapshot(Some(&snapshot))),
                Some(Err(error)) => (SlotPermissions::Invalid(error.clone()), NetworkPermission::Invalid(error)),
            }
        })
    }

    /// Stops a resolution in progress once `cancel` is set: the slot being
    /// evaluated finishes, no further slot starts, and the resolution fails
    /// with `dm.schema.slot_canceled`, which is never cached or pinned. An
    /// editor sets it when a newer edit supersedes the resolution.
    #[must_use]
    pub fn with_cancel(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// Gives each slot `limits` instead of the default work allowances, so
    /// a slot that does more work fails with the ordinary `dm.iteration.*`
    /// code at the slot. An editor passes smaller limits than a command. A
    /// failure these limits caused is never cached for another session; a
    /// resolution that succeeded is shared as usual.
    #[must_use]
    pub fn with_slot_limits(mut self, limits: IterationLimits) -> Self {
        self.limits = Some(limits);
        self
    }

    /// Recognizes the host list kinds `hosts` registers when a slot reads a
    /// list with `load_data`, as a document's own reads do.
    #[must_use]
    pub fn with_registered_hosts(mut self, hosts: Arc<crate::config::registration::RegisteredHosts>) -> Self {
        self.lists = self.lists.with_registered_hosts(Some(hosts));
        self
    }

    /// The URLs a [`SessionMode::ReferenceCheck`] resolution left unread
    /// since the last call because they needed an approval it never asks
    /// for (`permissions.network: ask`), each once, in the order met.
    pub(crate) fn take_unapproved_urls(&self) -> Vec<String> {
        std::mem::take(&mut *self.unapproved_urls.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// How far this session resolves.
    pub fn mode(&self) -> SessionMode {
        self.mode
    }

    /// This run's approvals in force now; `None` until a template needed
    /// them.
    pub fn grants(&self) -> Option<GrantBook> {
        self.grants.get().map(|grants| grants.book())
    }

    /// Asks the session's approval handler once, in one batch, about every
    /// read the slots of `templates` name before evaluation (a literal or
    /// pure target) that neither the permissions nor this run's approvals
    /// decide yet, and keeps its answers for the run (an "always allow" is
    /// also saved to the user's `permissions.file-read`). Returns how many
    /// reads were asked about.
    ///
    /// This is the collect-and-approve step of a command that validates
    /// without the compose pre-flight; call it before the first validation.
    /// Nothing is asked in a [`SessionMode::ReferenceCheck`] or
    /// [`SessionMode::Passive`] session, or without a handler; an undecided
    /// read then stays `dm.schema.slot_approval_required` when its slot
    /// resolves. A computed target is judged when its slot evaluates, and a
    /// listing is never asked about. Invalid `permissions` ask nothing here;
    /// each read then fails with the configuration's error.
    ///
    /// ## Errors
    ///
    /// The handler's own failure.
    pub fn approve_reads(
        &self,
        templates: &[crate::markdown::schemas::PendingTemplate],
        context: &FileResolutionContext,
    ) -> Result<usize, crate::markdown::compose::ShellExpansionError> {
        if self.mode != SessionMode::Full || templates.is_empty() {
            return Ok(0);
        }
        let Some(handler) = self.handler.as_ref() else {
            return Ok(0);
        };
        let grants = self.run_grants();
        let requests = grants.undecided_requests(templates, context);
        if requests.is_empty() {
            return Ok(0);
        }
        let asked: Vec<_> = requests.iter().map(|(request, _)| request.clone()).collect();
        let decisions = grants.ask_requests(handler.as_ref(), &asked)?;
        grants.apply_all(&requests, &decisions);
        Ok(requests.len())
    }

    /// What an editor property observation shares with this session: its
    /// grants (which never ask without a handler), its cancel flag, its work
    /// limits (the default allowances when none were set), and its data
    /// runtime.
    pub(crate) fn observation_parts(&self) -> (Arc<SlotGrants>, Option<Arc<AtomicBool>>, IterationLimits, DataRuntime) {
        (self.run_grants(), self.cancel.clone(), self.limits.unwrap_or_default(), self.data.clone())
    }

    /// The list kinds this session's reads recognize.
    pub(crate) fn list_authority(&self) -> crate::markdown::lists::ListAuthority {
        self.lists.clone()
    }

    /// The run's grants, built on first use.
    fn run_grants(&self) -> Arc<SlotGrants> {
        Arc::clone(self.grants.get_or_init(|| {
            let (permissions, configured_network) = self.permissions().clone();
            let network = self.network.clone().unwrap_or(configured_network);
            let mut book = GrantBook::new(self.hosts.clone()).with_network(network);
            for grant in &self.run_grants {
                book.add_once(grant.decision, grant.target.clone());
            }
            let handler = match self.mode {
                SessionMode::Full => self.handler.clone(),
                SessionMode::ReferenceCheck | SessionMode::Passive => None,
            };
            Arc::new(SlotGrants::new(book, permissions, handler, Arc::clone(&self.not_saved)))
        }))
    }

    /// Resolves `pending` in `context`: the pinned snapshot, a cached
    /// resolution that still holds, or a fresh one. `template` identifies
    /// the template beyond its files (the `$schema` value or payload and
    /// where it was written). With `pins_only`, only a pinned snapshot is
    /// used (a pass that must not read anything a slot names).
    ///
    /// ## Errors
    ///
    /// [`SchemaError::UnresolvedSlots`] when the session is passive (or only
    /// pins may be used and none is pinned); [`SchemaError::SlotResolution`]
    /// when resolving failed, with the slots' typed causes.
    ///
    /// Under the editor's compatibility projection
    /// ([`with_legacy_sharing`](simplified_schema::resolve::presentation::with_legacy_sharing))
    /// nothing is evaluated, whatever `pins_only` says: the pinned
    /// resolution is replayed with the values it evaluated, in that shape
    /// ([`PendingSchema::replay`]); a template type's returned definition
    /// makes only the reads the pinned resolution's gates admitted, from the
    /// texts read then. A replay that fails serves the pinned resolution as
    /// it is.
    pub(crate) fn resolve(
        self: &Arc<Self>,
        pending: &PendingSchema,
        template: &str,
        context: &FileResolutionContext,
        pins_only: bool,
    ) -> Result<Arc<ResolvedSchema>, SchemaError> {
        let unresolved = || unresolved_template(pending);
        if self.mode == SessionMode::Passive {
            return Err(unresolved());
        }
        let resolved = self.resolve_in_mode(pending, template, context, pins_only);
        match resolved {
            // A reference check never asks: a slot whose read nobody
            // granted leaves the template unresolved for it to defer.
            Err(SchemaError::SlotResolution(failure))
                if self.mode == SessionMode::ReferenceCheck && needs_grant(&failure.error) =>
            {
                let mut unapproved = self.unapproved_urls.lock().unwrap_or_else(PoisonError::into_inner);
                for url in unapproved_urls(&failure.error) {
                    if !unapproved.contains(&url) {
                        unapproved.push(url);
                    }
                }
                Err(unresolved())
            }
            other => other,
        }
    }

    fn resolve_in_mode(
        self: &Arc<Self>,
        pending: &PendingSchema,
        template: &str,
        context: &FileResolutionContext,
        pins_only: bool,
    ) -> Result<Arc<ResolvedSchema>, SchemaError> {
        let unresolved = || unresolved_template(pending);
        let key = cache::resolution_key(pending, template, context, self.repository_root.as_deref(), &self.document_scope(context), self.symbol_reading);
        if simplified_schema::resolve::presentation::legacy_sharing() {
            // The projection presents what the session pinned; it never
            // evaluates or caches a resolution of its own.
            return match self.pinned(&key) {
                Some((Ok(resolved), Some(values))) => Ok(pending.replay(&values).map(Arc::new).unwrap_or(resolved)),
                Some((outcome, _)) => failure_of(outcome, pending),
                None => Err(unresolved()),
            };
        }
        if let Some((outcome, _)) = self.pinned(&key) {
            return failure_of(outcome, pending);
        }
        if pins_only {
            return Err(unresolved());
        }
        let template_key = template_key(pending, template);
        if in_progress(self.id, &template_key) {
            return Err(cycle_error(pending.slots(), &template_key, Some(pending)));
        }
        if let Some(entry) = cache::lookup(&key)
            && self.serves(&entry, context)
        {
            // Replay the reads so the command's read set is what a cold run
            // reports.
            for check in &entry.inputs {
                self.data.observe(check.observation.clone());
            }
            dependencies::replay(&entry.dependencies);
            self.pin(key, entry.outcome.clone(), entry.values.clone(), entry.inputs.clone(), entry.dependencies.clone());
            return failure_of(entry.outcome.clone(), pending);
        }
        let outcome = self.resolve_fresh(key, pending, &template_key, context);
        failure_of(outcome, pending)
    }

    /// Resolves `pending` now, storing and pinning the outcome.
    fn resolve_fresh(
        self: &Arc<Self>,
        key: ResolutionKey,
        pending: &PendingSchema,
        template_key: &str,
        context: &FileResolutionContext,
    ) -> Outcome {
        let grants = self.run_grants();
        let gates = RunGates { grants: Arc::clone(&grants), context: context.clone() };
        let host = DarkmatterSlotHost::new(self.evaluator(&grants, Arc::new(RecordingGates(gates)), self.document_scope(context)))
            .with_cancel(self.cancel.clone())
            .with_request_base(context.base_dir());
        // Everything the evaluations consumed is collected as they run, so
        // a later union round and a nested contract's slots count too.
        let (((result, consumed), observed), selected) = {
            let _resolving = Resolving::enter(self, template_key.to_string(), context);
            simplified_schema::resolve::observed::collect(|| {
                crate::markdown::compose::expression::data::runtime::capture_observations(|| {
                    dependencies::collect(|| pending.resolve_recording(&host, &SlotRunRequest { context: context.clone() }))
                })
            })
        };
        let (result, values) = match result {
            Ok((resolved, values)) => (Ok(resolved), Some(values)),
            Err(error) => (Err(error), None),
        };
        let outcome: Outcome = result.map(Arc::new).map_err(Arc::new);
        let cacheable = match &outcome {
            Ok(_) => true,
            // A session with its own (smaller) work limits must not hand
            // the failure they caused to a command allowed more work.
            Err(error) => cache::caches_failure(error) && !(self.limits.is_some() && exhausted_work(error)),
        };
        if !cacheable {
            return outcome;
        }
        let mut inputs: Vec<InputCheck> = Vec::new();
        for observation in observed {
            if !inputs.iter().any(|known| known.observation == observation) {
                inputs.push(InputCheck::capture(observation));
            }
        }
        let unchecked = consumed.volatile || !selected.search_roots.is_empty() || inputs.iter().any(|input| !input.rechecks());
        let only_for = unchecked.then_some(self.id);
        let entry = CacheEntry {
            outcome: outcome.clone(),
            values: values.clone(),
            inputs: inputs.clone(),
            dependencies: consumed.clone(),
            only_for,
        };
        cache::store(key, Arc::new(entry));
        self.pin(key, outcome.clone(), values, inputs, consumed);
        outcome
    }

    /// The runtime slots fetch through: the grants' own policy, and in a
    /// dry run the invocation's runtime for that policy, so a URL another
    /// pass fetched under the same decision is not requested again. The
    /// slot gate still judges each read before the fetch.
    fn slot_remote(&self, grants: &SlotGrants) -> RemoteFetchRuntime {
        let runtime = grants.remote_runtime(self.remote.as_ref());
        match &self.shared {
            Some(shared) => shared.remote(runtime),
            None => runtime,
        }
    }

    fn evaluator(&self, grants: &Arc<SlotGrants>, gates: Arc<dyn SlotGates>, scope: DocumentScope) -> SlotEvaluator {
        let evaluator = SlotEvaluator::new(self.data.clone())
            .with_gates(gates)
            .with_document_scope(scope)
            .with_symbol_reading(self.symbol_reading)
            .with_remote(self.slot_remote(grants))
            .with_session_observations(Arc::clone(&self.observations))
            .with_lists(self.lists.clone());
        match self.limits {
            Some(limits) => evaluator.with_limits(limits),
            None => evaluator,
        }
    }

    /// The scope the slots of a document validated in `context` search
    /// with their symbol queries: the document's checkout (else the
    /// session's repository), package, and area.
    fn document_scope(&self, context: &FileResolutionContext) -> DocumentScope {
        DocumentScope::of_document(context, self.repository_root.as_deref())
    }

    /// Whether the cached `entry` may be served to this session in
    /// `context`: it belongs to any session or this one, this session's
    /// permissions and approvals cover every read it made (each judged for
    /// the file that defined the reading slot, a nested contract's
    /// included), its inputs
    /// and context inputs are unchanged, and every captured call it made
    /// answers the same with this session's captured observations. Coverage
    /// is judged first, because confirming an input rereads it.
    fn serves(&self, entry: &CacheEntry, context: &FileResolutionContext) -> bool {
        if entry.only_for.is_some_and(|session| session != self.id) {
            return false;
        }
        if !entry.dependencies.reads.is_empty() {
            let grants = self.run_grants();
            if !entry.dependencies.reads.iter().all(|read| {
                let reading = reading_context(context, &read.defining);
                matches!(grants.decide_without_asking(&reading, &read.target), Some(Ok(())))
            })
            {
                return false;
            }
        }
        entry.inputs.iter().all(|input| input.holds(true))
            && entry.dependencies.context.iter().all(|check| cache::context_holds(check, context))
            && entry.dependencies.captured_hold(&self.observations)
    }

    /// The pinned outcome for `key`, re-confirmed when the command's data
    /// memo moved on since it was pinned (a command ran, and may have
    /// changed a file or removed an executable); a pin whose inputs or
    /// captured calls changed is dropped.
    fn pinned(&self, key: &ResolutionKey) -> Option<(Outcome, Option<SlotValues>)> {
        let generation = self.data.memo_generation();
        let mut pinned = self.pinned.lock().unwrap_or_else(PoisonError::into_inner);
        let pin = pinned.get_mut(key)?;
        if pin.generation != generation {
            if !(pin.inputs.iter().all(|input| input.holds(false)) && pin.dependencies.captured_hold(&self.observations)) {
                pinned.remove(key);
                return None;
            }
            pin.generation = generation;
        }
        // An enclosing resolution depends on what the pinned one consumed.
        dependencies::replay(&pin.dependencies);
        Some((pin.outcome.clone(), pin.values.clone()))
    }

    fn pin(
        &self,
        key: ResolutionKey,
        outcome: Outcome,
        values: Option<SlotValues>,
        inputs: Vec<InputCheck>,
        dependencies: SlotDependencies,
    ) {
        let generation = self.data.memo_generation();
        self.pinned
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, Pin { outcome, values, generation, inputs, dependencies });
    }
}

/// `pending` left unresolved, keeping its resolution handle so a caller can
/// still read the template's literal parts.
fn unresolved_template(pending: &PendingSchema) -> SchemaError {
    let mut unresolved = UnresolvedSlots::new(pending.slots().to_vec());
    unresolved.pending = Some(pending.clone());
    SchemaError::UnresolvedSlots(Box::new(unresolved))
}

/// `outcome` as [`DarkmatterSchemas`](crate::markdown::schemas::DarkmatterSchemas)
/// reports it.
fn failure_of(outcome: Outcome, pending: &PendingSchema) -> Result<Arc<ResolvedSchema>, SchemaError> {
    outcome.map_err(|error| SchemaError::SlotResolution(Box::new(SlotResolutionFailure::of_pending(error, pending))))
}

/// Whether a slot of `error` stopped on a work limit (`dm.iteration.*`).
fn exhausted_work(error: &SlotResolutionError) -> bool {
    match error {
        SlotResolutionError::Failed(failed) => {
            failed.iter().any(|(_, failure)| failure.code.is_some_and(|code| code.starts_with("dm.iteration.")))
        }
        _ => false,
    }
}

/// Whether `error` failed only because a read was not granted (or denied),
/// so a session that never asks leaves its template unresolved.
///
/// A template type's returned definition whose read was refused arrives as
/// [`SlotResolutionError::Refused`] with the gate's code, and counts too.
pub(crate) fn needs_grant(error: &SlotResolutionError) -> bool {
    let grant_code =
        |code: Option<&str>| matches!(code, Some(super::codes::SLOT_APPROVAL_REQUIRED_CODE | super::codes::SLOT_DENIED_CODE));
    match error {
        SlotResolutionError::Failed(failed) => {
            !failed.is_empty() && failed.iter().all(|(_, failure)| grant_code(failure.code))
        }
        SlotResolutionError::Refused(refused) => {
            !refused.is_empty() && refused.iter().all(|(_, refusal)| grant_code(refusal.code))
        }
        _ => false,
    }
}

/// The URLs whose reads `error`'s slots needed an approval for.
fn unapproved_urls(error: &SlotResolutionError) -> Vec<String> {
    use crate::markdown::compose::expression::read_gate::ReadLocation;
    let SlotResolutionError::Failed(failed) = error else {
        return Vec::new();
    };
    failed
        .iter()
        .filter_map(|(_, failure)| {
            let mut current: Option<&(dyn std::error::Error + 'static)> = Some(failure.error());
            while let Some(error) = current {
                if let Some(ExpressionError::SlotReadRefused { target, refusal: GateRefusal::ApprovalRequired { .. } }) =
                    error.downcast_ref::<ExpressionError>().map(ExpressionError::without_callbacks)
                    && let ReadLocation::Remote(url) = &target.location
                {
                    return Some(url.to_string());
                }
                current = error.source();
            }
            None
        })
        .collect()
}

/// The first read a gate refused among `error`'s failed slots, as the
/// [`ExpressionError::SlotReadRefused`] the slot raised: why a template a
/// list declaration names did not resolve, when that is a missing approval,
/// a deny, or a refused network read rather than a fault in the template.
pub(crate) fn gate_refusal(error: &SlotResolutionError) -> Option<ExpressionError> {
    let SlotResolutionError::Failed(failed) = error else {
        return None;
    };
    failed.iter().find_map(|(_, failure)| {
        let mut current: Option<&(dyn std::error::Error + 'static)> = Some(failure.error());
        while let Some(error) = current {
            if let Some(refused @ ExpressionError::SlotReadRefused { .. }) =
                error.downcast_ref::<ExpressionError>().map(ExpressionError::without_callbacks)
            {
                return Some(refused.clone());
            }
            current = error.source();
        }
        None
    })
}

/// The key a template is known by on the resolution stack: the schema file
/// that holds it (the first file the resolution read), else its identity.
fn template_key(pending: &PendingSchema, template: &str) -> String {
    match pending.read_sources().first() {
        Some((path, _)) => biscuit_file::to_forward_slash_string(path),
        None => template.to_string(),
    }
}

/// The cycle error for `slots`, whose template `template` is already being
/// resolved, positioned at the first slot: in the texts `pending` kept,
/// when the template is a pending one.
fn cycle_error(slots: &[Slot], template: &str, pending: Option<&PendingSchema>) -> SchemaError {
    let failed = slots
        .first()
        .map(|slot| {
            (slot.clone(), SlotFailure::new(SlotCycle { template: template.to_string() }, Some(SLOT_CYCLE_CODE)))
        })
        .into_iter()
        .collect();
    let error = Arc::new(SlotResolutionError::Failed(failed));
    SchemaError::SlotResolution(Box::new(match pending {
        Some(pending) => SlotResolutionFailure::of_pending(error, pending),
        None => SlotResolutionFailure::new(error, Vec::new().into()),
    }))
}

/// The configuration `context` names, loaded passively: the user file, and
/// inside a repository the repository file as committed at its `HEAD` (read
/// from the repository at `context`'s root) and in the working copy. Shared
/// with readers outside a session: DMLS's shell classification and its
/// "always allow" save, and Claudine's shell permissions.
///
/// ## Errors
///
/// The load's [`ConfigError`](crate::config::load::ConfigError), including a
/// repository whose committed tree cannot be read.
pub fn load_passively(context: &FileResolutionContext) -> Result<ConfigSnapshot, crate::config::load::ConfigError> {
    use crate::config::load::ConfigLoadMode;
    // A context naming a repository where none is found loads with no
    // committed tree, which the loader reports as an error.
    let committed: Option<crate::config::load::CommittedTreeCapture> = context.repository_root().and_then(|root| {
        match sniff::filesystem::git::GitRepo::discover(root) {
            Ok(Some(repo)) => Some(repo.committed_tree().map(Arc::new).map_err(Arc::new)),
            Ok(None) => None,
            Err(error) => Some(Err(Arc::new(error))),
        }
    });
    ConfigSnapshot::load_captured(context, committed.as_ref(), ConfigLoadMode::Passive)
}

/// The run's gates, reporting every read they allow, with the file that
/// defined the reading slot, to the [`dependencies`] collections running on
/// this thread, so a cached result (or a memoized contract enclosing it) is
/// served only to a session whose grants cover the same reads.
#[derive(Debug)]
struct RecordingGates(RunGates);

impl SlotGates for RecordingGates {
    fn gate_for(&self, defining: &Path) -> Arc<dyn ReadGate> {
        Arc::new(RecordingGate { inner: self.0.gate_for(defining), defining: defining.to_path_buf() })
    }
}

/// One slot's gate, reporting what it allows; see [`RecordingGates`].
#[derive(Debug)]
struct RecordingGate {
    inner: Arc<dyn ReadGate>,
    defining: PathBuf,
}

impl ReadGate for RecordingGate {
    fn check(&self, target: &ReadTarget) -> Result<(), GateRefusal> {
        self.inner.check(target)?;
        let target = ReadTarget { observed_hash: None, ..target.clone() };
        dependencies::note_read(GrantedRead { defining: self.defining.clone(), target });
        Ok(())
    }

    fn admits_listed(&self, target: &ReadTarget) -> bool {
        self.inner.admits_listed(target)
    }

    fn authority(&self) -> Option<u64> {
        self.inner.authority()
    }
}

/// Resolves the slots of a `load_data` contract that names a template,
/// through the session whose slot is evaluating on this thread, and
/// substitutes their values into `schema` and `definitions`. The slots
/// evaluate on this thread, inside the enclosing resolution's
/// [`dependencies::collect`], so what they observe and consume (a read they
/// were allowed, a captured call, a volatile one) decides whether, and to
/// whom, the enclosing result is shared.
///
/// Returns `None` outside a slot evaluation: there a contract naming a
/// template stays unresolved and lowering it fails with
/// [`SchemaError::UnresolvedSlots`].
///
/// ## Errors
///
/// Always a [`SchemaError::SlotResolution`]: the cycle
/// `dm.schema.slot_cycle` when the template is the one being resolved (or
/// encloses it); otherwise the slots' refusals, failures, or unusable
/// values.
pub(crate) fn resolve_contract_slots(
    schema: &mut SchemaRoot,
    definitions: &mut DefinitionTable,
) -> Option<Result<(), SchemaError>> {
    let (session, context) = active()?;
    let slots = simplified_schema::slots::collect_slots(schema, definitions);
    if slots.is_empty() {
        return Some(Ok(()));
    }
    let template = slots
        .iter()
        .find_map(|slot| slot.origin.as_deref().map(biscuit_file::to_forward_slash_string))
        .unwrap_or_else(|| "load_data contract".to_string());
    if in_progress(session.id, &template) {
        return Some(Err(cycle_error(&slots, &template, None)));
    }
    let grants = session.run_grants();
    // Recording gates, so the contract's own reads reach the enclosing
    // collections under the contract's defining file.
    let gates = RunGates { grants: Arc::clone(&grants), context: context.clone() };
    let host = DarkmatterSlotHost::new(session.evaluator(&grants, Arc::new(RecordingGates(gates)), session.document_scope(&context)));
    let _resolving = Resolving::enter(&session, template, &context);
    let mut values = SlotValues::default();
    let mut unique: Vec<&Slot> = Vec::new();
    for slot in &slots {
        if !unique.iter().any(|seen| SlotKey::of(seen) == SlotKey::of(slot)) {
            unique.push(slot);
        }
    }
    let refused: Vec<_> =
        unique.iter().filter_map(|slot| host.admit(slot).err().map(|error| ((*slot).clone(), error))).collect();
    if !refused.is_empty() {
        return Some(Err(contract_failure(SlotResolutionError::Refused(refused))));
    }
    let mut failed = Vec::new();
    // These slots read under their own approvals, never the guard of the
    // slot whose contract named the template.
    simplified_schema::resolve::buffers::unguarded(|| {
        for slot in unique {
            let request = simplified_schema::slots::SlotRequest { slot, defining_file: slot.origin.as_deref(), context: &context };
            match host.resolve(&request) {
                Ok(value) => {
                    values.insert(slot, value);
                }
                Err(failure) => failed.push((slot.clone(), failure)),
            }
        }
    });
    if !failed.is_empty() {
        return Some(Err(contract_failure(SlotResolutionError::Failed(failed))));
    }
    // An unusable value fails the resolution as the library's own replay
    // reports one, so its typed cause reaches the slot that read the data.
    Some(
        simplified_schema::slots::substitute(schema, definitions, &values)
            .map_err(|error| contract_failure(SlotResolutionError::Schema(Box::new(error)))),
    )
}

fn contract_failure(error: SlotResolutionError) -> SchemaError {
    SchemaError::SlotResolution(Box::new(SlotResolutionFailure::new(Arc::new(error), Vec::new().into())))
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod tests;
