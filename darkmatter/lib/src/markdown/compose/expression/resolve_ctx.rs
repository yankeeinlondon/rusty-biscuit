//! Resolution context for filesystem- and repository-aware expression functions.
//!
//! Read-only: these helpers resolve and read paths; they never mutate.

use biscuit_file::{FetchPolicy, FileReference, FileReferenceError};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use super::{ExpressionError, RemoteReadKind};
use crate::markdown::compose::remote_fetch::{RemoteFetchFailure, RemoteFetchRuntime};

/// Caller-owned identity retained after a schema-selected file value is projected.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CallerFileProvenance {
    pub property: String,
    pub reference: String,
    pub origin: biscuit_file::FileResolutionContext,
    pub candidate: PathBuf,
    pub candidate_provenance: biscuit_file::RootProvenance,
}

/// The caller file values a composition projected, keyed by the occurrence
/// (`/spec`, `/inputs/0`) of the property that holds each one, with the
/// caller's spelling and the context that spelled it.
///
/// A composition reports them ([`ComposeReport::caller_file_origins`]) so a
/// host that evaluates expressions over the composed values outside the
/// pipeline (a sequence list's `template:`) can attribute a file-reference
/// failure of such a value to its caller
/// ([`ResolutionContext::with_caller_file_origins`]). They change no
/// resolution: the projected value is already the caller's file.
///
/// [`ComposeReport::caller_file_origins`]: crate::markdown::compose::ComposeReport::caller_file_origins
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CallerFileOrigins(pub(crate) HashMap<String, CallerFileProvenance>);

impl CallerFileOrigins {
    /// Whether no caller file value was projected.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

type ProviderQueryResult = Result<Value, ExpressionError>;
type ProviderQuerySlot = Arc<OnceLock<ProviderQueryResult>>;

/// The document-relative resolution environment passed to filesystem
/// expression functions (`absolute`, `relative`, `frontmatter`, …).
///
/// When a remote-fetch runtime is attached, document-reading functions
/// (`frontmatter`, `markdown_title`, `markdown_body_empty`, `file_exists`)
/// also accept HTTP(S) URL arguments and read their content from the run's
/// remote-fetch cache rather than the filesystem.
#[derive(Clone, Debug)]
pub struct ResolutionContext {
    /// Directory the current document lives in; relative/`@` refs resolve here.
    pub cwd: PathBuf,
    /// Repository (worktree) root read by the repository-scoped functions
    /// (`git_*`, `package()`). Starts as the request context's root.
    ///
    /// The repository root is not necessarily the tree root; see
    /// [`base_dir`](Self::base_dir).
    pub repository_root: Option<PathBuf>,
    /// Package-area root captured for `@` and `^` references.
    pub package_area: Option<PathBuf>,
    /// The captured launch-area directory, retained for diagnostics only.
    ///
    /// Per D2, the launch directory is a base for **top-level** references only
    /// (owned by Claudine); it is **not** a fallback for references authored
    /// inside a nested document. Darkmatter's nested-document resolution is
    /// document-first then repository-relative and never consults this directory.
    /// It is carried here solely so the `fallback_dir` facet of a
    /// [`FileReferenceDiagnostic`](super::error::FileReferenceDiagnostic)
    /// can surface the configured launch area.
    pub file_ref_fallback_dir: Option<PathBuf>,
    /// Run-local remote-fetch runtime for URL-typed arguments. `None` disables
    /// remote reads in expression functions.
    pub(crate) remote_fetch: Option<RemoteFetchRuntime>,
    /// The command's `load_data` memo and read-set sink. A standalone context
    /// owns an isolated one; the compose builders share the request's.
    pub(crate) data: super::data::DataRuntime,
    /// Run-local memoization and single-flight slots for normalized provider calls.
    pub(crate) provider_queries: Arc<Mutex<HashMap<String, ProviderQuerySlot>>>,
    /// Captured context values (e.g. `ctx.agent`) available to read-side
    /// functions. Populated by production surfaces; tests can inject values
    /// directly via [`Self::with_ctx_value`].
    pub(crate) ctx_values: Map<String, Value>,
    /// Package topology and interface addresses retained by the request's
    /// context capture, read by `package()`, `package_area()`, `ipv4()`, and
    /// `ipv6()`.
    pub(crate) observations: crate::markdown::compose::context::capture::CapturedObservations,
    /// Login-shell authority for `has_alias`, `has_builtin_function`,
    /// `has_user_function`, and `can_execute`, built from the request's
    /// captured environment. The default authority never launches a shell.
    pub(crate) shell_probe: crate::markdown::compose::shell_expansion::probe::ShellProbe,
    /// The calling pipeline behind `as_markdown`. Only the compose request's
    /// frontmatter and body builders carry one; every other surface leaves it
    /// `Unavailable`.
    pub(crate) nested_compose: crate::markdown::compose::nested::NestedComposeSlot,
    /// ICMP effect authority for `ping` and `ping_under`, carrying the
    /// request's grants, transport, and denial-warning sink. The default
    /// authority grants nothing, so a surface that was not given one cannot
    /// send a packet.
    pub(crate) icmp: crate::markdown::compose::icmp::IcmpAuthority,
    /// Where `find_files()` records the file symlinks it skipped; the request's
    /// sink, so the root report receives them. The default sink is drained by
    /// no one.
    pub(crate) glob_warnings: crate::markdown::compose::glob_listing::GlobWarningSink,
    /// The request's shell-alias lookup record, so a frontmatter `$(...)`
    /// value lists its commands with the lookups the rest of the run shares.
    /// The default record belongs to no request.
    pub(crate) alias_resolutions: crate::markdown::compose::shell_expansion::alias::AliasResolutions,
    /// Refresh authority for the lazy `current` root, carrying the invocation's
    /// capability to observe one mutable fact now. The default holds no
    /// provider, so a surface that was not given one fails closed instead of
    /// probing the host.
    pub(crate) current: crate::markdown::compose::context::CurrentAuthority,
    /// The request's context. Every local reference derives from it, so no
    /// expression reads the process's directory, home, or environment.
    pub(crate) file_resolution_context: biscuit_file::FileResolutionContext,
    /// The host globals of the composition this context belongs to, read by
    /// the compose lookups (frontmatter seed state and the body's resolving
    /// lookup) before the document. `None` declares nothing.
    pub(crate) host_globals: Option<super::HostGlobals>,
    /// Collection callbacks share the enclosing request or standalone context's allowance.
    pub(crate) iteration: super::iteration::IterationBudget,
    /// Projected property/array occurrences mapped back to their immutable caller records.
    pub(crate) caller_file_provenance: HashMap<String, CallerFileProvenance>,
    /// Caller record selected from the source expression for the active filesystem call.
    pub(crate) active_caller_file_provenance: Option<CallerFileProvenance>,
    /// The read gate of a schema slot's evaluation; `None` everywhere else,
    /// which leaves every read as it is (see [`super::read_gate`]).
    pub(crate) slot_gate: Option<Arc<dyn super::read_gate::ReadGate>>,
    /// An editor observation's guarded reads; `None` everywhere else, which
    /// leaves every read as it is (see [`super::editor_reads`]).
    pub(crate) editor: Option<Arc<super::editor_reads::EditorReads>>,
    /// The dry run's passive session; `None` outside a dry run. A read of a
    /// deferred value and any effectful function fail with
    /// [`ExpressionError::Unavailable`](super::ExpressionError::Unavailable)
    /// under it (see [`passive`](crate::markdown::compose::passive)).
    pub(crate) passive: Option<crate::markdown::compose::passive::PassiveSession>,
    /// The registrations list reads select host list kinds from, and the
    /// list sources this evaluation path is rendering (see
    /// [`lists::authority`](crate::markdown::lists::authority)).
    pub(crate) lists: crate::markdown::lists::ListAuthority,
    /// The request's schema-slot session, which a list read's `$state` and
    /// `$schema` templates resolve through outside a slot's evaluation
    /// (inside one, the evaluating slot's session and gate win). `None`
    /// where the surface was given none.
    pub(crate) slot_session: Option<Arc<crate::markdown::schemas::slots::SlotSession>>,
}

/// Unit tests that never resolve a file use an empty `cwd`.
#[cfg(test)]
impl Default for ResolutionContext {
    fn default() -> Self {
        Self::at(PathBuf::new())
    }
}

impl ResolutionContext {
    /// Creates a context for a document in `context`'s `cwd`, with no
    /// remote-fetch support.
    pub fn new(context: biscuit_file::FileResolutionContext) -> Self {
        Self {
            cwd: context.cwd().to_path_buf(),
            repository_root: context.repository_root().map(Path::to_path_buf),
            package_area: context.package_area().map(Path::to_path_buf),
            file_ref_fallback_dir: None,
            remote_fetch: None,
            data: Default::default(),
            provider_queries: Arc::new(Mutex::new(HashMap::new())),
            ctx_values: Map::new(),
            observations: Default::default(),
            shell_probe: Default::default(),
            nested_compose: Default::default(),
            icmp: Default::default(),
            glob_warnings: Default::default(),
            alias_resolutions: Default::default(),
            current: Default::default(),
            file_resolution_context: context,
            host_globals: None,
            iteration: super::iteration::IterationBudget::new(Default::default()),
            caller_file_provenance: HashMap::new(),
            active_caller_file_provenance: None,
            slot_gate: None,
            editor: None,
            passive: None,
            lists: Default::default(),
            slot_session: None,
        }
    }

    /// Resolves the schema templates of the lists this context reads through
    /// `session`, the command's one slot session, so their approvals and
    /// pinned snapshots are the command's. Without one, a list preparation
    /// builds a session for the request's own context (see
    /// [`PreparedList::prepare`](crate::markdown::lists::PreparedList::prepare)).
    #[must_use]
    pub fn with_slot_session(mut self, session: Arc<crate::markdown::schemas::slots::SlotSession>) -> Self {
        self.slot_session = Some(session);
        self
    }

    /// Attributes a file read of a composed caller file value to its caller
    /// ([`CallerFileOrigins`]), replacing any origins the context held.
    #[must_use]
    pub fn with_caller_file_origins(mut self, origins: &CallerFileOrigins) -> Self {
        self.caller_file_provenance = origins.0.clone();
        self
    }

    /// A context at `cwd` built the way the pre-request API did: the
    /// process's home and environment, no repository.
    #[cfg(test)]
    pub(crate) fn at(cwd: impl Into<PathBuf>) -> Self {
        Self::new(biscuit_file::FileResolutionContext::new(cwd.into()))
    }

    /// Sets the repository (worktree) root for the resolution pass.
    #[must_use]
    pub fn with_repository_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.repository_root = Some(root.into());
        self
    }

    /// Sets the package-area root for `@` and `^` references.
    #[must_use]
    pub fn with_package_area(mut self, root: impl Into<PathBuf>) -> Self {
        self.package_area = Some(root.into());
        self
    }

    /// Records the captured launch-area directory for diagnostics.
    ///
    /// Per D2 the launch directory is **not** a resolution fallback for
    /// references authored inside a nested document; it is retained only so the
    /// `fallback_dir` diagnostic facet can surface the configured launch area.
    #[must_use]
    pub fn with_file_ref_fallback_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.file_ref_fallback_dir = Some(dir.into());
        self
    }

    /// The document's [`FileResolutionContext`](biscuit_file::FileResolutionContext):
    /// the request context derived to [`cwd`](Self::cwd).
    pub(crate) fn file_context(&self) -> biscuit_file::FileResolutionContext {
        document_file_context(&self.cwd, &self.file_resolution_context)
    }

    /// The tree root: the directory relative references may not leave.
    ///
    /// Taken from the document's
    /// [`FileResolutionContext`](biscuit_file::FileResolutionContext), which
    /// chooses it (repository, explicit root, vault, opening anchor, else
    /// `cwd`); Darkmatter does not re-derive it.
    pub fn base_dir(&self) -> PathBuf {
        self.file_context().base_dir().to_path_buf()
    }

    /// Where [`base_dir`](Self::base_dir) came from; a
    /// [`BaseDirOrigin::Fallback`](biscuit_file::BaseDirOrigin::Fallback) root
    /// is not a boundary.
    pub fn base_dir_origin(&self) -> biscuit_file::BaseDirOrigin {
        self.file_context().base_dir_origin().clone()
    }

    /// Returns the launch directory when available, otherwise the document directory.
    pub(crate) fn caller_dir(&self) -> &Path {
        self.file_ref_fallback_dir
            .as_deref()
            .unwrap_or(&self.cwd)
    }

    /// Sets a captured context value (e.g. `agent`) for read-side functions.
    #[must_use]
    pub fn with_ctx_value(mut self, key: &str, value: Value) -> Self {
        self.ctx_values.insert(key.to_string(), value);
        self
    }

    /// Injects captured observations for hermetic function tests.
    #[must_use]
    #[cfg(test)]
    pub(crate) fn with_observations(
        mut self,
        observations: crate::markdown::compose::context::capture::CapturedObservations,
    ) -> Self {
        self.observations = observations;
        self
    }

    /// Injects a home directory for hermetic skill-root tests.
    #[must_use]
    #[cfg(test)]
    pub fn with_home_dir(mut self, home_dir: PathBuf) -> Self {
        self.file_resolution_context = self.file_resolution_context.with_home_dir(home_dir);
        self
    }

    /// Asks the slot gate, when one is set, whether `function` may make the
    /// read `kind` of `location` names; without a gate every read is allowed
    /// and `location` is never built.
    ///
    /// ## Errors
    ///
    /// [`ExpressionError::SlotReadRefused`] when the gate refuses.
    pub(crate) fn authorize_slot_read(
        &self,
        function: &str,
        kind: super::functions::ReadKind,
        location: impl FnOnce() -> Option<super::read_gate::ReadLocation>,
    ) -> Result<(), ExpressionError> {
        let Some(gate) = &self.slot_gate else {
            return Ok(());
        };
        let Some(location) = location() else {
            return Ok(());
        };
        let target = super::read_gate::ReadTarget { function: function.to_string(), kind, location, observed_hash: None };
        gate.check(&target).map_err(|refusal| ExpressionError::SlotReadRefused { target: Box::new(target), refusal })
    }

    /// Whether a file `function`'s listing returned may reach the slot:
    /// always without a slot gate; with one, only when the gate admits a
    /// content read of `path` without asking anyone
    /// ([`ReadGate::admits_listed`](super::read_gate::ReadGate::admits_listed)).
    pub(crate) fn admits_listed_file(&self, function: &str, path: &Path) -> bool {
        let Some(gate) = &self.slot_gate else {
            return true;
        };
        gate.admits_listed(&super::read_gate::ReadTarget {
            function: function.to_string(),
            kind: super::functions::ReadKind::Content,
            location: super::read_gate::ReadLocation::Local(path.to_path_buf()),
            observed_hash: None,
        })
    }

    /// Runs `resolve`, a schema resolution `function` makes (a contract's
    /// imports, the schema of a page it validates), with the slot gate asked
    /// before each schema file is opened; without a gate this is `resolve()`.
    ///
    /// Returns `resolve`'s result with the first refusal, an
    /// [`ExpressionError::SlotReadRefused`]: the refused file was never
    /// opened, and the caller reports the refusal in place of whatever
    /// `resolve` made of the failed read.
    pub(crate) fn gate_schema_reads<T>(&self, function: &str, resolve: impl FnOnce() -> T) -> (T, Option<ExpressionError>) {
        let Some(gate) = &self.slot_gate else {
            return (resolve(), None);
        };
        let refused: std::rc::Rc<std::cell::RefCell<Option<ExpressionError>>> = std::rc::Rc::default();
        let guard: simplified_schema::resolve::buffers::ReadGuard = std::rc::Rc::new({
            let (gate, refused, function) = (Arc::clone(gate), std::rc::Rc::clone(&refused), function.to_string());
            move |path: &Path| {
                // After one refusal the resolution is failing; nothing more is read.
                if refused.borrow().is_some() {
                    return false;
                }
                let target = super::read_gate::ReadTarget {
                    function: function.clone(),
                    kind: super::functions::ReadKind::Content,
                    location: super::read_gate::ReadLocation::Local(path.to_path_buf()),
                    observed_hash: None,
                };
                match gate.check(&target) {
                    Ok(()) => true,
                    Err(refusal) => {
                        *refused.borrow_mut() = Some(ExpressionError::SlotReadRefused { target: Box::new(target), refusal });
                        false
                    }
                }
            }
        });
        let resolved = simplified_schema::resolve::buffers::guarded(guard, resolve);
        (resolved, refused.take())
    }

    /// Asks the slot gate about each input in `observed` that `function`
    /// observed, before its result reaches the slot.
    ///
    /// ## Errors
    ///
    /// [`ExpressionError::SlotReadRefused`] for the first input refused.
    pub(crate) fn authorize_slot_observations(
        &self,
        function: &str,
        observed: &[super::data::Observation],
    ) -> Result<(), ExpressionError> {
        let Some(gate) = &self.slot_gate else {
            return Ok(());
        };
        // A listing function's existence answers and folder listings are part
        // of the listing, which needs no approval of its own: they reveal no
        // more than listing the folder does. Its content reads are still
        // judged as reads.
        let listing = super::functions::read_fact(function).is_some_and(|fact| fact.kind == super::functions::ReadKind::Listing);
        for observation in observed {
            // A listing by pattern is judged by the folders it lists below,
            // as `find_files` judged it before listing; a relative pattern
            // names no folder by itself.
            if observation.kind == super::data::ObservationKind::Glob {
                let roots = super::functions::glob_listing_roots(&observation.entry, self);
                if !roots.is_empty() {
                    for root in roots {
                        let target = super::read_gate::ReadTarget {
                            function: function.to_string(),
                            kind: super::functions::ReadKind::Listing,
                            location: super::read_gate::ReadLocation::Local(root),
                            observed_hash: observation.hash,
                        };
                        gate.check(&target)
                            .map_err(|refusal| ExpressionError::SlotReadRefused { target: Box::new(target), refusal })?;
                    }
                    continue;
                }
            }
            // An input the gate cannot name is refused, never skipped.
            let (target, verdict) = match super::read_gate::ReadTarget::from_observation(function, observation) {
                Some(mut target) => {
                    if listing && target.kind == super::functions::ReadKind::Probe {
                        target.kind = super::functions::ReadKind::Listing;
                    }
                    let verdict = gate.check(&target);
                    (target, verdict)
                }
                None => (
                    super::read_gate::ReadTarget {
                        function: function.to_string(),
                        kind: super::functions::ReadKind::Content,
                        location: super::read_gate::ReadLocation::Glob(observation.entry.clone()),
                        observed_hash: observation.hash,
                    },
                    Err(super::read_gate::GateRefusal::approval_required()),
                ),
            };
            verdict.map_err(|refusal| ExpressionError::SlotReadRefused { target: Box::new(target), refusal })?;
        }
        Ok(())
    }

    /// Returns the captured value for a context key, if present.
    pub(crate) fn ctx_value(&self, key: &str) -> Option<&Value> {
        self.ctx_values.get(key)
    }

    /// Returns the run's shared exact-host policy, or deny-all when remote reads are disabled.
    pub(crate) fn remote_policy(&self) -> FetchPolicy {
        self.remote_fetch
            .as_ref()
            .map(RemoteFetchRuntime::policy)
            .unwrap_or_else(FetchPolicy::deny_all)
    }

    /// Runs one normalized provider query once per compose context.
    ///
    /// The cache slot stores the typed [`ExpressionError`] itself rather than
    /// its rendered text, so a focused provider classification
    /// ([`ExpressionError::Provider`]) survives memoization and the replayed
    /// failure is byte-identical to the original — re-wrapping rendered text
    /// was what flattened the classification and risked a doubled `fn():`
    /// prefix.
    pub(crate) fn cached_provider_query(
        &self,
        function: &'static str,
        key: String,
        query: impl FnOnce() -> Result<Value, ExpressionError>,
    ) -> Result<Value, ExpressionError> {
        if let Some(remote_fetch) = &self.remote_fetch {
            return remote_fetch.cached_provider_query(key, query);
        }
        let slot = {
            let mut queries = self.provider_queries.lock().map_err(|_| {
                ExpressionError::failed(
                    function,
                    "provider query cache lock was poisoned",
                    super::FunctionFault::new(super::FunctionRule::InternalDefect).with("defect", "lock_poisoned"),
                )
            })?;
            queries.entry(key).or_default().clone()
        };
        slot.get_or_init(query).clone()
    }

    /// Returns the executing agent name.
    ///
    /// Uses the captured `ctx.agent` value when available; otherwise reads
    /// `AGENT` from the request context's environment with the same
    /// trim-and-default rules.
    pub(crate) fn agent(&self) -> String {
        if let Some(Value::String(s)) = self.ctx_value("agent") {
            return s.clone();
        }
        self.file_resolution_context
            .env()
            .get("AGENT")
            .map(|s| s.trim_ascii().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".to_string())
    }

    /// Returns the request's home directory, for skill-root discovery.
    pub(crate) fn home_dir(&self) -> Option<PathBuf> {
        self.file_resolution_context.home_dir().map(Path::to_path_buf)
    }

    /// Fetches the text body for an HTTP(S) URL argument.
    ///
    /// The pre-compose discovery scanner only registers URLs written as literal
    /// arguments. When a function receives a URL produced at evaluation time
    /// (e.g. from a frontmatter or state variable), no slot exists yet, so this
    /// registers and fetches it on demand before blocking on the result. Host
    /// policy is still enforced — registration of a disallowed host fills the
    /// slot with a denial error.
    ///
    /// ## Returns
    ///
    /// - `Ok(Some(body))` when the URL was fetched.
    /// - `Ok(None)` when no remote-fetch runtime is attached.
    /// - [`RemoteTextError::Denied`] when the fetch policy does not allow the
    ///   URL's host, [`RemoteTextError::NeedsApproval`] when the captured
    ///   `network: ask` leaves it needing an approval, and
    ///   [`RemoteTextError::Failed`] when the URL is malformed
    ///   or the fetch failed.
    pub(crate) fn fetch_remote_text(&self, raw: &str) -> Result<Option<String>, RemoteTextError> {
        let invalid = |e: url::ParseError| {
            RemoteTextError::Failed(RemoteFetchFailure::new(RemoteReadKind::InvalidReference, super::RemoteCause::InvalidUrl, format!("invalid URL {raw:?}: {e}")))
        };
        // An editor observation answers only from a fresh cache entry and
        // never registers or starts a fetch.
        if let Some(editor) = &self.editor {
            let url = url::Url::parse(raw).map_err(invalid)?;
            return super::editor_reads::cached_text("remote read", &url, self, editor)
                .map(Some)
                .map_err(|pending| RemoteTextError::Pending(PendingRemote(Box::new(pending))));
        }
        let Some(rf) = self.remote_fetch.as_ref() else {
            return Ok(None);
        };
        let url = url::Url::parse(raw).map_err(invalid)?;
        if let Ok(Some(body)) = rf.get_content_typed(&url) {
            return Ok(Some(body));
        }
        // Not pre-registered (or a prior probe found no slot): register the
        // evaluated URL now and block on its fetch.
        rf.register_nested(url.clone());
        match rf.get_content_typed(&url) {
            Ok(Some(body)) => Ok(Some(body)),
            // Registration always leaves a slot, so a missing one is the
            // runtime's own failure, never the source's.
            Ok(None) => Err(RemoteTextError::Failed(RemoteFetchFailure::new(
                RemoteReadKind::Infrastructure,
                super::RemoteCause::NotRegistered,
                format!("remote URL {raw:?} could not be fetched"),
            ))),
            // An invalid configuration keeps its own located message.
            Err(e) if rf.network().config_error().is_some() => Err(RemoteTextError::Failed(e)),
            Err(_) if rf.needs_approval(&url) => Err(RemoteTextError::NeedsApproval),
            // A host the policy refuses is never requested; checking the
            // policy first keeps such a failure from ever being typed
            // `Transport`.
            Err(_) if url.host_str().is_some_and(|host| !rf.policy().is_allowed(host)) => Err(RemoteTextError::Denied),
            Err(e) => Err(RemoteTextError::Failed(e)),
        }
    }
}

/// Why [`ResolutionContext::fetch_remote_text`] returned no text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum RemoteTextError {
    /// The run's fetch policy does not allow the URL's host.
    Denied,
    /// The URL's host needs an approval (`permissions.network: ask`) this
    /// run did not give; nothing was requested.
    NeedsApproval,
    /// Any other failure, typed and worded by the remote runtime.
    Failed(RemoteFetchFailure),
    /// An editor observation has no usable cached body, or ran out of work:
    /// the failure to return, an [`ExpressionError::ObservationPending`] or
    /// an [`ExpressionError::IterationLimit`].
    Pending(PendingRemote),
}

/// An editor observation's remote failure, carried through
/// [`RemoteTextError`]. Compared by its display text, which is all the
/// remote-text comparisons in tests need.
#[derive(Debug, Clone)]
pub(crate) struct PendingRemote(pub(crate) Box<ExpressionError>);

impl PartialEq for PendingRemote {
    fn eq(&self, other: &Self) -> bool {
        self.0.to_string() == other.0.to_string()
    }
}

impl Eq for PendingRemote {}

/// Returns `true` when the argument is an HTTP(S) URL (handled remotely rather
/// than as a filesystem path).
///
/// Scheme detection is case-insensitive per RFC 3986, so values like
/// `HTTPS://example.com/doc.md` are recognized as remote URLs.
pub(crate) fn is_remote_url(raw: &str) -> bool {
    url::Url::parse(raw)
        .ok()
        .filter(|u| {
            let scheme = u.scheme();
            scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")
        })
        .is_some()
}

/// The `file://` input adapter: strips one leading `file://` and leaves the
/// rest untouched, so `file://foo/bar` reads as `foo/bar` and
/// `file:////server/share/x` keeps its UNC meaning. It is not a reference
/// scheme; the remainder is validated and resolved as any other reference.
pub fn normalize_path_arg(raw: &str) -> String {
    raw.strip_prefix("file://").unwrap_or(raw).to_string()
}

/// Whether `raw` is a well-formed file reference: the `file://` input
/// adapter ([`normalize_path_arg`]), then `biscuit-file`'s passive structural
/// rules ([`biscuit_file::FileReference::new`]). Reads no filesystem,
/// environment, or network, and answers the same on every host OS.
pub fn is_well_formed_reference(raw: &str) -> bool {
    biscuit_file::FileReference::new(&normalize_path_arg(raw)).is_ok()
}

pub(crate) use simplified_schema::file_context::{document_file_context, resolve_document_file_ref};

/// Resolves a document-backed reference to an absolute path **shape**: the
/// matched file when one exists, or — after a miss — the FIRST candidate from
/// the shared [`FileReference::candidate_plan`].
///
/// Path-component expression functions (`basename`, `dirname`, `join`, the
/// file-index family) operate on references whose target need not exist. The
/// missing-target shape comes from the same document-first candidate order
/// execution probes (D1/D3) — never a private prefix branch plus
/// `cwd.join`. An implicit bare miss therefore yields the document-directory
/// (`cwd`) candidate, the first one an existing implicit reference is probed
/// against. The candidate keeps its authored `./`/`../` segments.
///
/// ## Returns
///
/// - `Ok(path)` — the matched file, or the first candidate's path shape.
///
/// ## Errors
///
/// Propagates the typed [`FileReferenceError`] for any non-`NoMatch` failure
/// (invalid context, a missing home/vault anchor, or a candidate probe I/O
/// failure) and when the reference has no local candidate at all (a remote URL,
/// which callers reject up front).
pub(crate) fn resolve_document_file_ref_shape(
    file_ref: &FileReference,
    cwd: &Path,
    request_context: &biscuit_file::FileResolutionContext,
) -> Result<PathBuf, FileReferenceError> {
    resolve_document_file_ref_first_candidate(
        file_ref,
        cwd,
        request_context,
        FileReference::candidate_plan,
    )
}

/// [`resolve_document_file_ref_shape`] with a missing target's candidate
/// lexically normalized (`./` and `..` segments folded, separators made
/// native), so it can be returned as a built path rather than decomposed.
///
/// ## Errors
///
/// As [`resolve_document_file_ref_shape`].
pub(crate) fn resolve_document_file_ref_target(
    file_ref: &FileReference,
    cwd: &Path,
    request_context: &biscuit_file::FileResolutionContext,
) -> Result<PathBuf, FileReferenceError> {
    resolve_document_file_ref_first_candidate(file_ref, cwd, request_context, |file_ref, ctx| {
        file_ref.candidate_plan_with_order(ctx, biscuit_file::CandidatePlanOrder::Resolution)
    })
}

fn resolve_document_file_ref_first_candidate(
    file_ref: &FileReference,
    cwd: &Path,
    request_context: &biscuit_file::FileResolutionContext,
    plan: impl FnOnce(
        &FileReference,
        &biscuit_file::FileResolutionContext,
    ) -> Result<Vec<biscuit_file::ResolutionCandidate>, FileReferenceError>,
) -> Result<PathBuf, FileReferenceError> {
    let ctx = document_file_context(cwd, request_context);
    if let Some(path) = simplified_schema::file_context::resolve_observed(file_ref, &ctx)? {
        return Ok(path);
    }
    // Clean miss: the path shape is the first candidate the shared plan would
    // have probed (document-first for an implicit bare path), taken from
    // `FileReference` itself rather than re-deriving the grammar from the raw
    // string.
    plan(file_ref, &ctx)?
        .into_iter()
        .next()
        .map(|candidate| candidate.path().to_path_buf())
        .ok_or_else(|| {
            FileReferenceError::InvalidSyntax(format!(
                "reference `{}` has no local filesystem candidate",
                file_ref.raw()
            ))
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_file_scheme_adapter_strips_only_its_prefix() {
        assert_eq!(normalize_path_arg("file://foo/bar"), "foo/bar");
        assert_eq!(normalize_path_arg("file:///tmp/spec.md"), "/tmp/spec.md");
        assert_eq!(normalize_path_arg("file:////server/share/x"), "//server/share/x");
        assert_eq!(normalize_path_arg("//server/share/x"), "//server/share/x");
        assert_eq!(normalize_path_arg("foo//bar"), "foo//bar");
        assert_eq!(normalize_path_arg("https://"), "https://");
    }

    #[test]
    fn is_remote_url_is_case_insensitive() {
        assert!(is_remote_url("http://example.com"));
        assert!(is_remote_url("https://example.com"));
        assert!(is_remote_url("HTTP://example.com"));
        assert!(is_remote_url("HTTPS://example.com"));
        assert!(is_remote_url("Http://example.com"));
        assert!(is_remote_url("hTtPs://example.com/doc.md"));
        assert!(is_remote_url("HTTPS://example.com/doc.md"));

        assert!(!is_remote_url("ftp://example.com"));
        assert!(!is_remote_url("C:/foo/bar"));
        assert!(!is_remote_url("foo/bar.md"));
        assert!(!is_remote_url("file://foo/bar"));
    }

    #[test]
    fn resolution_context_takes_cwd_from_its_context() {
        let ctx = ResolutionContext::at("/tmp/docdir");
        assert_eq!(ctx.cwd, PathBuf::from("/tmp/docdir"));
        assert!(ctx.repository_root.is_none());
        // The launch-area anchor is diagnostic-only and unset by default.
        assert!(ctx.file_ref_fallback_dir.is_none());
    }

    /// `base_dir` is the tree root the document's `FileResolutionContext`
    /// chose, distinct from `cwd`; without a request snapshot nothing names a
    /// tree, so it falls back to `cwd` and is not a boundary.
    #[test]
    fn base_dir_is_the_tree_root_of_the_document_context() {
        let ctx = ResolutionContext::at(PathBuf::from("/tmp/docdir"));
        assert_eq!(ctx.base_dir(), PathBuf::from("/tmp/docdir"));
        assert_eq!(ctx.base_dir_origin(), biscuit_file::BaseDirOrigin::Fallback);

        let repo = repo_fixture();
        let cwd = repo.path().join("docs");
        let ctx = ResolutionContext::new(
            biscuit_file::FileResolutionContext::new(repo.path())
                .with_repository_root(repo.path())
                .for_cwd(&cwd),
        );
        assert_eq!(ctx.cwd, cwd);
        assert_eq!(ctx.base_dir(), repo.path());
        assert_eq!(ctx.base_dir_origin(), biscuit_file::BaseDirOrigin::Repository);

        // A `~`-opened document outside any tree takes home as its root.
        let home = tempfile::TempDir::new().unwrap();
        let launch = tempfile::TempDir::new().unwrap();
        let source = home.path().join("Downloads/a.md");
        let request = biscuit_file::FileResolutionContext::from_snapshot(
            launch.path(),
            Some(home.path().to_path_buf()),
            HashMap::new(),
        );
        let document = request.for_source_reference(&FileReference::new("~/Downloads/a.md").unwrap(), &source);
        let ctx = ResolutionContext::new(document);
        assert_eq!(ctx.base_dir(), home.path());
        assert_eq!(ctx.base_dir_origin(), biscuit_file::BaseDirOrigin::Home);
    }

    #[test]
    fn with_file_ref_fallback_dir_sets_the_field() {
        let ctx = ResolutionContext::at(PathBuf::from("/tmp/docdir"))
            .with_file_ref_fallback_dir("/tmp/launch");
        assert_eq!(ctx.file_ref_fallback_dir.as_deref(), Some(std::path::Path::new("/tmp/launch")));
    }

    /// Creates a temp directory that looks like a git repository root by
    /// planting a `.git` marker, so the request capture anchors implicit
    /// references on it independent of the host's real repo boundaries.
    fn repo_fixture() -> tempfile::TempDir {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        dir
    }

    /// Implicit references prefer the document CWD over the repository root.
    #[test]
    fn implicit_reference_prefers_document_cwd_over_repository_root() {
        let repo = repo_fixture();
        let cwd = repo.path().join("prompts");
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::write(repo.path().join("shared.md"), "# Repo\n").unwrap();
        std::fs::write(cwd.join("shared.md"), "# Source\n").unwrap();

        let file_ref = FileReference::new("shared.md").unwrap();
        let resolved = resolve_document_file_ref(&file_ref, &cwd, &biscuit_file::FileResolutionContext::new(&cwd))
            .unwrap()
            .expect("should resolve");

        assert_eq!(resolved, cwd.join("shared.md"));
    }

    /// Explicit `./` references pin to the document directory only and never
    /// fall back to the repository root (D2).
    #[test]
    fn explicit_reference_resolves_from_base_only() {
        let repo = repo_fixture();
        let cwd = repo.path().join("prompts");
        std::fs::create_dir_all(&cwd).unwrap();
        // Same-named file at the repo root must NOT win for an explicit ref.
        std::fs::write(repo.path().join("shared.md"), "# Repo\n").unwrap();
        std::fs::write(cwd.join("shared.md"), "# Source\n").unwrap();

        let file_ref = FileReference::new("./shared.md").unwrap();
        let resolved = resolve_document_file_ref(&file_ref, &cwd, &biscuit_file::FileResolutionContext::new(&cwd))
            .unwrap()
            .expect("should resolve from base");

        assert_eq!(resolved, cwd.join("shared.md"));
    }

    #[test]
    fn repository_scoped_reference_prefers_package_area_over_repository_root() {
        let repo = repo_fixture();
        let package_area = repo.path().join("darkmatter");
        let cwd = package_area.join("docs");
        std::fs::create_dir_all(&cwd).unwrap();
        std::fs::write(repo.path().join("shared.md"), "repository decoy").unwrap();
        std::fs::write(package_area.join("shared.md"), "package").unwrap();

        let catalog = biscuit_file::RepositoryScopeCatalog::new(
            repo.path(),
            vec![package_area.clone()],
            vec![package_area.clone()],
            biscuit_file::PackageAreaFallback::FirstComponent,
        )
        .unwrap();
        let snapshot = biscuit_file::FileResolutionContext::new(&cwd)
            .with_repository_scope_catalog(catalog);
        let file_ref = FileReference::new("^shared.md").unwrap();
        let resolved = resolve_document_file_ref(&file_ref, &cwd, &snapshot).unwrap();

        assert_eq!(resolved, Some(package_area.join("shared.md")));
    }

    /// A missing file resolves to nothing — there is no launch-area fallback for
    /// a nested-document reference and no ambient-CWD consultation (D2).
    #[test]
    fn missing_reference_resolves_to_none() {
        let repo = repo_fixture();
        let cwd = repo.path().join("prompts");
        std::fs::create_dir_all(&cwd).unwrap();

        let file_ref = FileReference::new("absent.md").unwrap();
        let resolved =
            resolve_document_file_ref(&file_ref, &cwd, &biscuit_file::FileResolutionContext::new(&cwd)).unwrap();

        assert!(resolved.is_none());
    }

    /// An evaluated (non-literal) URL the discovery scanner never saw must still
    /// fetch: `fetch_remote_text` registers it on demand at point of use. This
    /// covers `{{ markdown_title(remote_doc) }}` where `remote_doc` is a
    /// frontmatter/state string rather than a literal URL argument.
    #[tokio::test]
    async fn fetch_remote_text_registers_unseen_url_on_demand() {
        use crate::markdown::compose::remote_fetch::RemoteFetchRuntime;
        use biscuit_file::file_reference::fetch::FetchPolicy;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/dynamic.md"))
            .respond_with(ResponseTemplate::new(200).set_body_string("# Dynamic\n\nbody"))
            .mount(&server)
            .await;

        let policy = FetchPolicy::deny_all().allow_host("127.0.0.1");
        let rt = RemoteFetchRuntime::with_policy(policy);
        let url = format!("{}/dynamic.md", server.uri());

        let ctx = ResolutionContext { remote_fetch: Some(rt), ..ResolutionContext::at("/tmp") };

        // The URL was never registered by discovery; the read-side function
        // must register-and-fetch it now and return the body.
        let body = tokio::task::spawn_blocking(move || ctx.fetch_remote_text(&url))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(body.as_deref(), Some("# Dynamic\n\nbody"));
    }

    /// On-demand registration still honors the host allowlist: a disallowed
    /// evaluated URL fails with a policy denial rather than fetching.
    #[tokio::test]
    async fn fetch_remote_text_on_demand_enforces_policy() {
        use crate::markdown::compose::remote_fetch::RemoteFetchRuntime;
        use biscuit_file::file_reference::fetch::FetchPolicy;

        // Deny-all policy: even a well-formed URL must be denied at registration.
        let rt = RemoteFetchRuntime::with_policy(FetchPolicy::deny_all());
        let ctx = ResolutionContext { remote_fetch: Some(rt), ..ResolutionContext::at("/tmp") };

        let result = tokio::task::spawn_blocking(move || {
            ctx.fetch_remote_text("https://blocked.example/doc.md")
        })
        .await
        .unwrap();
        assert_eq!(result, Err(super::RemoteTextError::Denied));
    }

    /// A failed fetch from an allowed host keeps its typed kind through
    /// `fetch_remote_text`, and its message is the runtime's string adapter's
    /// text, unchanged.
    #[tokio::test]
    async fn fetch_remote_text_keeps_the_failed_fetch_kind() {
        use crate::markdown::compose::remote_fetch::RemoteFetchRuntime;
        use biscuit_file::file_reference::fetch::FetchPolicy;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/broken.json"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/binary.json"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0xff, 0xfe, 0x00]))
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/moved.json"))
            .respond_with(ResponseTemplate::new(302).insert_header("location", "https://denied.example/x.json"))
            .mount(&server)
            .await;

        let rt = RemoteFetchRuntime::with_policy(FetchPolicy::deny_all().allow_host("127.0.0.1"));
        let ctx = ResolutionContext { remote_fetch: Some(rt.clone()), ..ResolutionContext::at("/tmp") };
        let uri = server.uri();
        let results = tokio::task::spawn_blocking(move || {
            ["broken.json", "binary.json", "moved.json"]
                .map(|name| {
                    let raw = format!("{uri}/{name}");
                    let typed = ctx.fetch_remote_text(&raw);
                    let text = rt.get_content(&url::Url::parse(&raw).unwrap());
                    (name, typed, text)
                })
        })
        .await
        .unwrap();

        for (name, typed, text) in results {
            let Err(super::RemoteTextError::Failed(failure)) = typed else { panic!("{name}: {typed:?}") };
            let expected = match name {
                "moved.json" => RemoteReadKind::Policy,
                _ => RemoteReadKind::Transport,
            };
            assert_eq!(failure.kind, expected, "{name}: {failure}");
            assert_eq!(text, Err(failure.message.clone()), "{name}: the string adapter is unchanged");
        }
    }

    /// A URL that does not parse is an invalid reference, never transport.
    #[test]
    fn fetch_remote_text_types_an_unparsable_url_as_an_invalid_reference() {
        use crate::markdown::compose::remote_fetch::RemoteFetchRuntime;
        use biscuit_file::file_reference::fetch::FetchPolicy;

        let rt = RemoteFetchRuntime::with_policy(FetchPolicy::deny_all());
        let ctx = ResolutionContext { remote_fetch: Some(rt), ..ResolutionContext::at("/tmp") };
        let Err(super::RemoteTextError::Failed(failure)) = ctx.fetch_remote_text("https://[bad") else {
            panic!("an unparsable URL must fail")
        };
        assert_eq!(failure.kind, RemoteReadKind::InvalidReference);
        assert!(failure.message.starts_with("invalid URL \"https://[bad\""), "{failure}");
    }

    #[test]
    fn provider_queries_are_run_local_single_flight_and_memoized() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let context = ResolutionContext::at(PathBuf::from("/tmp"));
        let executions = Arc::new(AtomicUsize::new(0));
        let mut workers = Vec::new();
        for _ in 0..2 {
            let context = context.clone();
            let executions = Arc::clone(&executions);
            workers.push(std::thread::spawn(move || {
                context
                    .cached_provider_query("pr", "pr:123".to_string(), || {
                        executions.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(20));
                        Ok(Value::String("result".to_string()))
                    })
                    .unwrap()
            }));
        }

        for worker in workers {
            assert_eq!(worker.join().unwrap(), Value::String("result".to_string()));
        }
        assert_eq!(executions.load(Ordering::SeqCst), 1);

        let second_context = ResolutionContext::at(PathBuf::from("/tmp"));
        second_context
            .cached_provider_query("pr", "pr:123".to_string(), || {
                executions.fetch_add(1, Ordering::SeqCst);
                Ok(Value::Null)
            })
            .unwrap();
        assert_eq!(executions.load(Ordering::SeqCst), 2);
    }
}
