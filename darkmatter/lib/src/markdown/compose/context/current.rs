//! The request's refresh authority behind the lazy `current` root (spec
//! R30–R33).
//!
//! `ctx` is captured once at the start of a request; `current` holds every
//! `ctx` key, observed when a reference is evaluated. Without a host extension
//! that is its whole key set. A selected host whose catalog extends `current`
//! adds its own members after the shared ones, so there `current` is a
//! superset of `ctx`; `ctx` is never extended. The two are kept apart on
//! purpose: a `current.*` read never adds an eager capture requirement, and an
//! eager capture never answers a `current.*` read.
//!
//! Three pieces make that work:
//!
//! - [`CurrentProvider`] — the invocation's capability to observe **one**
//!   cataloged key now. `md compose` installs [`AnchoredRefresh`], which
//!   answers repository facts from the request's retained observation and
//!   re-captures every mutable group at the context's retained anchor; an
//!   embedder such as Claudine installs one built from its own launch
//!   evidence. A provider that does not hold a capability answers
//!   [`CurrentRefresh::Unsupported`] and the read fails closed with a
//!   `PartialRuntimeCapture` diagnostic — no provider ever falls back to
//!   ambient discovery (decision D5).
//! - [`CurrentAuthority`] — the request-owned handle carried on
//!   `ComposeOptions` and cloned into every lookup, holding the provider and
//!   the shared diagnostic sink. Child pipelines share the provider; they never
//!   share an observation.
//! - [`CurrentScope`] — the per-lookup memo. Q2 fixes the memo scope at **one
//!   expression evaluation, per key**: repeated reads of `current.branch`
//!   inside a single `{{ … }}` span, `when=` condition, or `$()` branch agree,
//!   while the next expression observes the fact afresh.
//!
//! Request-owned facts never refresh. The invocation directory and the root
//! document's identity are fixed for the request (decisions D2/D3), so
//! `current.cwd` and `current.id` read the same captured values `ctx` does.
//! The repository root and package topology are fixed too, but by the
//! provider rather than by Darkmatter: an embedder answers them from its
//! launch repository, and the ambient provider from the request's one
//! repository observation, which
//! [`CurrentAuthority::establish_ambient_repository`] fixes when the request
//! is created (`ComposeOptions::for_document`), or at the root pipeline entry
//! for a request built through an older constructor.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use serde_json::{Map, Value};

use super::ContextMergeDiagnostic;
use super::capture::{ContextGroup, capture_runtime_context_for_groups};
use super::catalog::context_variable_descriptors;
use super::repository_scope::RepositoryObservation;
use super::runtime::ComposeContext;
use crate::markdown::compose::ComposeWarning;
use crate::markdown::compose::expression::ExpressionError;
use crate::markdown::schemas::catalog::{CatalogHandle, CurrentMemberOrigin, GlobalCatalog};

/// The reserved root holding every `ctx` key plus the selected host's members.
pub(crate) const CURRENT_ROOT: &str = "current";

/// The `area` a fail-closed lazy read reports its partial capture under.
const CURRENT_AREA: &str = "current";

/// The warning stage fail-closed lazy reads are reported under.
const STAGE: &str = "context";

/// What one refresh of a cataloged key produced.
#[derive(Debug, Clone, PartialEq)]
pub enum CurrentRefresh {
    /// The invocation holds the capability; this is the key's value now, in the
    /// same shape `ctx.<key>` projects.
    Observed(Value),
    /// The invocation does not hold the capability for this key. The read fails
    /// closed: `null` plus a `PartialRuntimeCapture` diagnostic, never an
    /// ambient probe and never the stale eager value.
    Unsupported,
}

/// An invocation's capability to observe one mutable fact as it stands now.
///
/// Implementations refresh against the launch roots and evidence authority the
/// request already retains. They must not rediscover the working directory, the
/// repository root, or package topology (decision D3): freshness covers mutable
/// facts such as the branch, the dirty-file set, recent history, and the
/// environment. A `Repo`-group key is answered from the one repository
/// observation the request holds, so `current.repo_root` cannot switch
/// observations mid-compose.
pub trait CurrentProvider: std::fmt::Debug + Send + Sync {
    /// Observes `key` — a cataloged `ctx` variable name — as it stands now.
    fn refresh(&self, key: &str) -> CurrentRefresh;
}

/// A provider that answers each key from its first observation.
#[derive(Debug)]
struct MemoizedProvider {
    inner: Arc<dyn CurrentProvider>,
    memo: Mutex<HashMap<String, CurrentRefresh>>,
}

impl CurrentProvider for MemoizedProvider {
    fn refresh(&self, key: &str) -> CurrentRefresh {
        if let Some(observed) = lock(&self.memo).get(key) {
            return observed.clone();
        }
        // Observed outside the lock: a provider may take a while, and two
        // first reads racing is harmless because the first stored wins.
        let observed = self.inner.refresh(key);
        lock(&self.memo)
            .entry(key.to_string())
            .or_insert(observed)
            .clone()
    }
}

/// The `Repo` group as one Darkmatter-owned request observed it: the projected
/// `ctx` values of every key in that group, plus the root and topology behind
/// them.
#[derive(Debug)]
pub(crate) struct AmbientRepository {
    values: Map<String, Value>,
    observation: Option<Arc<RepositoryObservation>>,
}

impl AmbientRepository {
    /// The eager `Repo` capture of a context that made one.
    fn from_context(context: &ComposeContext) -> Self {
        Self {
            values: ContextGroup::Repo
                .projected_keys()
                .filter_map(|key| Some((key.to_string(), context.get(key)?.clone())))
                .collect(),
            observation: context.observations().repository().cloned(),
        }
    }

    /// One discovery of the `Repo` group at `anchor`.
    fn discover(anchor: &Path) -> Self {
        let (values, _, _, _, observations) =
            capture_runtime_context_for_groups(anchor, &[ContextGroup::Repo], &HashMap::new());
        Self {
            values,
            observation: observations.repository().cloned(),
        }
    }

    /// The root and topology behind the projected values.
    pub(crate) fn observation(&self) -> Option<&Arc<RepositoryObservation>> {
        self.observation.as_ref()
    }
}

/// The ambient provider `md compose` installs.
///
/// A `Repo`-group key reads the request's established repository observation
/// and never discovers the repository itself: a read the request never
/// established for fails closed like any unsupplied capability. Every other
/// group is re-captured at the anchor the request's `ComposeContext` retained,
/// so a refresh reads the same directory the eager capture did rather than
/// the process CWD at reference time.
#[derive(Debug, Clone)]
pub(crate) struct AnchoredRefresh {
    anchor: PathBuf,
    /// The request's environment, the source of `current.agent`/`current.model`.
    environment: HashMap<String, String>,
    /// The request's repository observation, shared through
    /// [`CurrentAuthority`] by every provider the request builds.
    repository: Arc<OnceLock<AmbientRepository>>,
}

impl AnchoredRefresh {
    fn for_request(
        context: &ComposeContext,
        repository: Arc<OnceLock<AmbientRepository>>,
    ) -> Self {
        if context.capture_requirements().contains(ContextGroup::Repo) {
            // A filled memo means the request already established its
            // observation; that one stays, so the eager values do not
            // replace it.
            let _ = repository.set(AmbientRepository::from_context(context));
        }
        Self {
            anchor: context.anchor().to_path_buf(),
            environment: context.env().clone(),
            repository,
        }
    }
}

impl CurrentProvider for AnchoredRefresh {
    fn refresh(&self, key: &str) -> CurrentRefresh {
        let Some(group) = ContextGroup::for_key(key) else {
            return CurrentRefresh::Unsupported;
        };
        let value = match group {
            ContextGroup::Repo => self
                .repository
                .get()
                .and_then(|repository| repository.values.get(key).cloned()),
            _ => {
                let (values, ..) = capture_runtime_context_for_groups(&self.anchor, &[group], &self.environment);
                values.get(key).cloned()
            }
        };
        match value {
            Some(value) => CurrentRefresh::Observed(value),
            None => CurrentRefresh::Unsupported,
        }
    }
}

/// The request's refresh authority: its provider and its diagnostic sink.
///
/// The default holds no provider, so a request that was never given one cannot
/// observe a mutable fact and every `current.<key>` read fails closed. That is
/// the supplied-evidence contract: an embedder that supplies no capability gets
/// `null` and a diagnostic, not a host probe.
#[derive(Clone, Default)]
pub struct CurrentAuthority {
    provider: Option<Arc<dyn CurrentProvider>>,
    /// The provider [`Self::memoized`] wraps. Kept apart from `provider` so a
    /// memoized authority re-scoped for a new unit of work starts an empty
    /// memo instead of layering one over a stale one.
    unmemoized: Option<Arc<dyn CurrentProvider>>,
    diagnostics: Arc<Mutex<Vec<ContextMergeDiagnostic>>>,
    /// The ambient provider's repository observation. It lives on the
    /// request handle rather than the provider because a Darkmatter-owned
    /// request builds a fresh [`AnchoredRefresh`] for every resolution
    /// context it projects; sharing the memo here is what makes "one
    /// discovery per request" hold across them.
    ambient_repository: Arc<OnceLock<AmbientRepository>>,
    /// Discovery mode: observe nothing and record nothing.
    discovering: bool,
    /// The selected host's catalog, whose extension of `current` admits
    /// members beyond the built-in ones. `None` admits the built-in members
    /// only.
    catalog: Option<CatalogHandle>,
}

impl std::fmt::Debug for CurrentAuthority {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CurrentAuthority")
            .field("provider", &self.provider)
            .field("discovering", &self.discovering)
            .field("extended", &self.catalog.as_ref().is_some_and(|catalog| catalog.current_extension().is_some()))
            .finish()
    }
}

impl CurrentAuthority {
    /// This authority with `provider` installed, sharing the diagnostic sink.
    #[must_use]
    pub fn with_provider(&self, provider: Arc<dyn CurrentProvider>) -> Self {
        Self {
            unmemoized: Some(Arc::clone(&provider)),
            provider: Some(provider),
            ..self.clone()
        }
    }

    /// This authority admitting the members `catalog` adds to `current`
    /// (its [`GlobalCatalog::current_extension`]), sharing the provider and
    /// the diagnostic sink. The provider answers those members like any
    /// other key; a provider that does not hold one answers
    /// [`CurrentRefresh::Unsupported`].
    #[must_use]
    pub fn with_catalog(&self, catalog: CatalogHandle) -> Self {
        Self {
            catalog: Some(catalog),
            ..self.clone()
        }
    }

    /// The catalog whose extension of `current` this authority admits.
    pub fn catalog(&self) -> Option<&GlobalCatalog> {
        self.catalog.as_deref()
    }

    /// This authority with a new memo shared by every read made through the
    /// returned handle and its clones: the first read of a key observes it,
    /// and every later read of that key returns the same observation.
    ///
    /// Darkmatter itself scopes a memo to one expression. An embedder whose
    /// unit of work spans many expressions calls this at the start of each
    /// unit — Claudine does so for each lifecycle event, so every `current.*`
    /// read in one event agrees and the next event observes afresh. Calling it
    /// on an already memoized authority starts a new, empty memo.
    #[must_use]
    pub fn memoized(&self) -> Self {
        let Some(inner) = self.unmemoized.clone() else {
            return self.clone();
        };
        Self {
            provider: Some(Arc::new(MemoizedProvider {
                inner,
                memo: Mutex::new(HashMap::new()),
            })),
            ..self.clone()
        }
    }

    /// This authority with the ambient provider installed: the
    /// [`AnchoredRefresh`] a Darkmatter-owned request gets when no embedder
    /// supplied a capability, built on `context`'s retained anchor and
    /// repository observation.
    #[must_use]
    pub(crate) fn with_ambient_refresh(&self, context: &ComposeContext) -> Self {
        self.with_provider(Arc::new(AnchoredRefresh::for_request(
            context,
            self.ambient_repository.clone(),
        )))
    }

    /// Establishes the repository observation the ambient provider answers
    /// `Repo`-group keys from.
    ///
    /// The observation is fixed for the request (decision D3): the eager
    /// `Repo` capture when the request's context made one, otherwise one
    /// discovery at the context's retained anchor. It is not gated on whether
    /// any document plans a `Repo`-group `current.*` read: a transcluded
    /// descendant may be the only reader, and it must find the observation
    /// already fixed rather than establish request state late. Once
    /// established it is shared by every provider and child pipeline of the
    /// request, and a later call is a no-op. A discovering authority observes
    /// nothing.
    pub(crate) fn establish_ambient_repository(&self, context: &ComposeContext) {
        if self.discovering || self.ambient_repository.get().is_some() {
            return;
        }
        let repository = if context.capture_requirements().contains(ContextGroup::Repo) {
            AmbientRepository::from_context(context)
        } else {
            AmbientRepository::discover(context.anchor())
        };
        let _ = self.ambient_repository.set(repository);
    }

    /// Establishes the request's repository observation from a discovery the
    /// request already made (the context builder's), so the request still
    /// discovers its repository once. A no-op once established.
    pub(crate) fn adopt_ambient_repository(
        &self,
        values: Map<String, Value>,
        observation: Option<Arc<RepositoryObservation>>,
    ) {
        if self.discovering {
            return;
        }
        let _ = self.ambient_repository.set(AmbientRepository { values, observation });
    }

    /// The request's repository observation, once established.
    pub(crate) fn ambient_repository(&self) -> Option<&AmbientRepository> {
        self.ambient_repository.get()
    }

    /// A passive twin of this authority for pre-flight discovery.
    ///
    /// Discovery evaluates a document's expressions to find its effects, so it
    /// reaches `current.*` references that the real compose pass would
    /// observe. Observing them here would make a passive pass probe the host,
    /// so the discovery authority answers
    /// every member `null` and records nothing. Reaching the reference is the
    /// metadata preflight reports (see
    /// [`DeferredCapabilities`](super::capture::DeferredCapabilities)); the
    /// value is not.
    #[must_use]
    pub(crate) fn discovering(&self) -> Self {
        Self {
            discovering: true,
            ..self.clone()
        }
    }

    /// Whether a refresh capability is installed at all.
    pub(crate) fn has_provider(&self) -> bool {
        self.provider.is_some()
    }

    /// Drains the partial-capture diagnostics raised so far in the request.
    pub(crate) fn take_diagnostics(&self) -> Vec<ContextMergeDiagnostic> {
        std::mem::take(&mut *lock(&self.diagnostics))
    }

    /// Drains the diagnostics as rendered compose warnings.
    pub(crate) fn take_warnings(&self) -> Vec<ComposeWarning> {
        self.take_diagnostics()
            .into_iter()
            .map(|diagnostic| match diagnostic {
                ContextMergeDiagnostic::PartialRuntimeCapture { area, detail } => {
                    ComposeWarning::routine_notice(STAGE, format!("Partial runtime capture for {area}: {detail}"))
                }
                other => ComposeWarning::routine_notice(STAGE, format!("{other:?}")),
            })
            .collect()
    }

    /// Observes `key` now, recording a partial capture when no capability
    /// answers it.
    fn refresh(&self, key: &str) -> Option<Value> {
        if self.discovering {
            return None;
        }
        let refreshed = match &self.provider {
            Some(provider) => provider.refresh(key),
            None => CurrentRefresh::Unsupported,
        };
        match refreshed {
            CurrentRefresh::Observed(value) => Some(value),
            CurrentRefresh::Unsupported => {
                self.record_unsupported(key);
                None
            }
        }
    }

    fn record_unsupported(&self, key: &str) {
        let detail = match self.provider.is_some() {
            true => format!(
                "`current.{key}` was not supplied by this invocation's refresh provider"
            ),
            false => format!(
                "`current.{key}` needs a refresh capability, and this request installed none"
            ),
        };
        let diagnostic = ContextMergeDiagnostic::PartialRuntimeCapture {
            area: CURRENT_AREA,
            detail,
        };
        let mut sink = lock(&self.diagnostics);
        if !sink.contains(&diagnostic) {
            sink.push(diagnostic);
        }
    }
}

/// One expression evaluation's view of the lazy `current` root.
///
/// The memo is cleared at every expression boundary
/// ([`EvaluationLookup::begin_expression_scope`]), which is what makes repeated
/// reads of one key inside a single expression agree while the next expression
/// observes the fact afresh (Q2). Cloning a lookup starts an empty memo rather
/// than copying observations.
///
/// [`EvaluationLookup::begin_expression_scope`]: crate::markdown::compose::expression::EvaluationLookup::begin_expression_scope
#[derive(Debug, Default)]
pub(crate) struct CurrentScope {
    authority: CurrentAuthority,
    memo: Mutex<HashMap<String, Value>>,
}

impl Clone for CurrentScope {
    fn clone(&self) -> Self {
        Self::new(self.authority.clone())
    }
}

impl CurrentScope {
    pub(crate) fn new(authority: CurrentAuthority) -> Self {
        Self {
            authority,
            memo: Mutex::new(HashMap::new()),
        }
    }

    /// Discards the memo so the next expression observes the facts afresh.
    pub(crate) fn begin_expression_scope(&self) {
        lock(&self.memo).clear();
    }

    /// Resolves `path` when it addresses a lazy reserved root.
    ///
    /// ## Returns
    ///
    /// `None` when `path` is not under `current`, leaving the
    /// caller's ordinary resolution in charge. Otherwise the reserved root's
    /// answer, which may itself be `Ok(None)` for a member with no value.
    ///
    /// ## Errors
    ///
    /// [`ExpressionError::ReservedRootPathUnknown`] for a path the root has no
    /// member for, which is how the removed `current.ctx.*` / `current.env.*`
    /// nesting fails. A fixed member still reports the eager `ctx` failures
    /// ([`ExpressionError::ContextNotCaptured`] and friends).
    pub(crate) fn resolve(
        &self,
        path: &str,
        context: &ComposeContext,
    ) -> Option<Result<Option<Value>, ExpressionError>> {
        if let Some(rest) = strip_root(path, CURRENT_ROOT) {
            return Some(self.resolve_current(rest, context));
        }
        None
    }

    fn resolve_current(
        &self,
        rest: Option<&str>,
        context: &ComposeContext,
    ) -> Result<Option<Value>, ExpressionError> {
        let Some(rest) = rest else {
            return Ok(Some(current_enumeration(self.authority.catalog())));
        };
        let (key, tail) = split_first_segment(rest);
        // A built-in member keeps its group's rule; a member only the
        // selected host's extension declares is always the provider's.
        let group = match current_member_kind(key, self.authority.catalog()) {
            Some(CurrentMemberKind::BuiltIn(group)) => Some(group),
            Some(CurrentMemberKind::Extension) => None,
            None => return Err(unknown_path(CURRENT_ROOT, rest)),
        };
        if self.authority.discovering {
            return Ok(None);
        }
        let value = match self.memoized(CURRENT_ROOT, key) {
            Some(value) => Some(value),
            None => {
                let observed = match group.is_some_and(is_request_owned) {
                    // Identity, the invocation directory, and the resolution
                    // anchors are fixed for the request even for `current`
                    // (D2/D3), so they read the request's own capture and the
                    // provider is never consulted.
                    true => context.classify_ctx_key(key).into_checked(|| None)?,
                    false => self.authority.refresh(key),
                };
                if let Some(value) = &observed {
                    self.remember(CURRENT_ROOT, key, value.clone());
                }
                observed
            }
        };
        Ok(walk_tail(value, tail))
    }

    fn memoized(&self, root: &str, key: &str) -> Option<Value> {
        lock(&self.memo).get(&memo_key(root, key)).cloned()
    }

    fn remember(&self, root: &str, key: &str, value: Value) {
        lock(&self.memo).insert(memo_key(root, key), value);
    }
}

fn memo_key(root: &str, key: &str) -> String {
    format!("{root}.{key}")
}

/// What a first-segment name of `current` is under the selected catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CurrentMemberKind {
    /// A built-in member, read by its `ctx` group's rule.
    BuiltIn(ContextGroup),
    /// A member only the selected host's extension declares.
    Extension,
}

/// The one membership rule for `current`, shared by the lazy root and the
/// editor's static check ([`unknown_current_member`]) so the two cannot
/// drift. `None` is a name the root has no member for.
fn current_member_kind(key: &str, catalog: Option<&GlobalCatalog>) -> Option<CurrentMemberKind> {
    if let Some(group) = ContextGroup::for_key(key) {
        return Some(CurrentMemberKind::BuiltIn(group));
    }
    catalog
        .and_then(|catalog| catalog.current_member(key))
        .filter(|member| member.origin == CurrentMemberOrigin::Extension)
        .map(|_| CurrentMemberKind::Extension)
}

/// The member a dotted variable `path` selects from `current` when the lazy
/// root under `catalog` (the selected host's, `None` for Darkmatter's
/// built-in members alone) has no such member, so evaluating the read fails
/// with [`ExpressionError::ReservedRootPathUnknown`].
///
/// `None` for a path outside `current`, bare `current`, and a known first
/// member; what follows a known member (`current.branch.x`) is a value
/// projection, never a membership question.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::context::current::unknown_current_member;
///
/// assert_eq!(unknown_current_member("current.ctx.cwd", None), Some("ctx"));
/// assert_eq!(unknown_current_member("current.claudine_pid", None), Some("claudine_pid"));
/// assert_eq!(unknown_current_member("current.branch", None), None);
/// ```
pub fn unknown_current_member<'p>(path: &'p str, catalog: Option<&GlobalCatalog>) -> Option<&'p str> {
    let rest = strip_root(path, CURRENT_ROOT)??;
    let (key, _) = split_first_segment(rest);
    current_member_kind(key, catalog).is_none().then_some(key)
}

/// Whether the request owns `group` outright, so `current` reads it fixed.
fn is_request_owned(group: ContextGroup) -> bool {
    matches!(group, ContextGroup::Invocation | ContextGroup::Document)
}

/// `Some(None)` for the bare root, `Some(Some(rest))` for a member path, `None`
/// when `path` is under a different root.
fn strip_root<'a>(path: &'a str, root: &str) -> Option<Option<&'a str>> {
    if path == root {
        return Some(None);
    }
    path.strip_prefix(root)
        .and_then(|rest| rest.strip_prefix('.'))
        .map(Some)
}

fn split_first_segment(path: &str) -> (&str, Option<&str>) {
    match path.split_once('.') {
        Some((head, tail)) => (head, Some(tail)),
        None => (path, None),
    }
}

fn walk_tail(value: Option<Value>, tail: Option<&str>) -> Option<Value> {
    let Some(tail) = tail else {
        return value;
    };
    let mut current = value?;
    for segment in tail.split('.') {
        current = match current {
            Value::Object(mut map) => map.remove(segment)?,
            _ => return None,
        };
    }
    Some(current)
}

fn unknown_path(root: &'static str, path: &str) -> ExpressionError {
    ExpressionError::ReservedRootPathUnknown {
        root,
        path: format!("{root}.{path}"),
    }
}

/// The `current` root's member names, with no value observed for any of them.
///
/// A bare `current` reference enumerates the descriptor catalog, then the
/// members the selected host's `catalog` adds: naming the members must never
/// cost the probes that observing them would.
fn current_enumeration(catalog: Option<&GlobalCatalog>) -> Value {
    let extension = catalog
        .into_iter()
        .flat_map(GlobalCatalog::current_members)
        .filter(|member| member.origin == CurrentMemberOrigin::Extension)
        .map(|member| member.name);
    Value::Object(
        context_variable_descriptors()
            .iter()
            .map(|descriptor| descriptor.name)
            .chain(extension)
            .map(|name| (name.to_string(), Value::Null))
            .collect(),
    )
}

/// A poisoned lazy-root mutex means a handler panicked mid-read; the recorded
/// state is still sound, so the request continues rather than cascading.
fn lock<T: ?Sized>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Deterministic refresh capabilities for the laziness and mutation tests.
///
/// A real refresh would depend on the host's repository and clock; every
/// behavior this feature promises is scripted here instead.
#[cfg(test)]
pub(crate) mod test_support {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicUsize, Ordering};

    use serde_json::Value;

    use super::{CurrentAuthority, CurrentProvider, CurrentRefresh, lock};

    /// A provider whose answers a test rewrites between evaluations.
    #[derive(Debug, Default)]
    pub(crate) struct ScriptedRefresh {
        values: Mutex<HashMap<String, Value>>,
        calls: Mutex<Vec<String>>,
        observations: AtomicUsize,
    }

    impl ScriptedRefresh {
        pub(crate) fn new<I, K>(values: I) -> Arc<Self>
        where
            I: IntoIterator<Item = (K, Value)>,
            K: Into<String>,
        {
            let provider = Self::default();
            for (key, value) in values {
                lock(&provider.values).insert(key.into(), value);
            }
            Arc::new(provider)
        }

        /// Changes what the next refresh of `key` observes.
        pub(crate) fn set(&self, key: &str, value: Value) {
            lock(&self.values).insert(key.to_string(), value);
        }

        /// Every key this provider was actually asked to observe, in order.
        pub(crate) fn calls(&self) -> Vec<String> {
            lock(&self.calls).clone()
        }

        /// How many refreshes produced an observation.
        pub(crate) fn observations(&self) -> usize {
            self.observations.load(Ordering::SeqCst)
        }
    }

    impl CurrentProvider for ScriptedRefresh {
        fn refresh(&self, key: &str) -> CurrentRefresh {
            lock(&self.calls).push(key.to_string());
            match lock(&self.values).get(key).cloned() {
                Some(value) => {
                    self.observations.fetch_add(1, Ordering::SeqCst);
                    CurrentRefresh::Observed(value)
                }
                None => CurrentRefresh::Unsupported,
            }
        }
    }

    /// An authority backed by a scripted provider.
    pub(crate) fn authority(provider: &Arc<ScriptedRefresh>) -> CurrentAuthority {
        CurrentAuthority::default().with_provider(provider.clone())
    }

    /// A host catalog that declares no global and extends `current` with
    /// `members`, each a `(name, SimplifiedSchema type string)` pair.
    pub(crate) fn extended_catalog(members: &[(&str, &str)]) -> crate::markdown::schemas::catalog::CatalogHandle {
        use crate::markdown::schemas::catalog::{GlobalCatalog, GlobalDeclaration};
        use simplified_schema::{DefinitionTable, PropertyAtom, PropertyDef, SchemaShape, TypeExpr};

        let mut shape = SchemaShape::default();
        for (name, ty) in members {
            let value = serde_yaml_ng::Value::String((*ty).to_string());
            let def = simplified_schema::parse_property_definition(name, &value).expect("a valid member type");
            shape.properties.insert((*name).to_string(), def);
        }
        let definition = PropertyDef::Single(PropertyAtom {
            ty: TypeExpr::InlineObject(shape),
            is_array: false,
            constraints: Vec::new(),
            array_constraints: Vec::new(),
            description: None,
        });
        let extension = GlobalDeclaration::new("current".to_string(), definition, Arc::new(DefinitionTable::default()));
        Arc::new(GlobalCatalog::from_declarations([], Some(extension))).into()
    }

    /// The two members Claudine adds, as its registration types them.
    pub(crate) fn pid_catalog() -> crate::markdown::schemas::catalog::CatalogHandle {
        extended_catalog(&[
            ("claudine_pid", "number(integer; min(1); required)"),
            ("agent_pid", "number(integer; min(1)) | null"),
        ])
    }

    /// A provider whose every refresh of one key observes a different value.
    ///
    /// This is how a single compose can distinguish the two halves of the Q2
    /// memo scope: reads that agree came from one expression evaluation, and
    /// reads that differ came from separate ones. Nothing outside the compose
    /// has to mutate anything mid-run.
    #[derive(Debug)]
    pub(crate) struct SequenceRefresh {
        key: String,
        observations: AtomicUsize,
    }

    impl SequenceRefresh {
        pub(crate) fn new(key: &str) -> Arc<Self> {
            Arc::new(Self {
                key: key.to_string(),
                observations: AtomicUsize::new(0),
            })
        }

        pub(crate) fn observations(&self) -> usize {
            self.observations.load(Ordering::SeqCst)
        }
    }

    impl CurrentProvider for SequenceRefresh {
        fn refresh(&self, key: &str) -> CurrentRefresh {
            if key != self.key {
                return CurrentRefresh::Unsupported;
            }
            let nth = self.observations.fetch_add(1, Ordering::SeqCst) + 1;
            CurrentRefresh::Observed(Value::String(format!("observation-{nth}")))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::test_support::{ScriptedRefresh, authority};
    use super::*;

    fn context() -> ComposeContext {
        ComposeContext::fixed_for_testing()
    }

    fn scope(provider: &Arc<ScriptedRefresh>) -> CurrentScope {
        CurrentScope::new(authority(provider))
    }

    #[test]
    fn a_member_read_observes_the_key_and_repeats_within_one_scope() {
        let provider = ScriptedRefresh::new([("branch", json!("main"))]);
        let scope = scope(&provider);

        assert_eq!(scope.resolve("current.branch", &context()).unwrap().unwrap(), Some(json!("main")));
        provider.set("branch", json!("feature"));
        assert_eq!(
            scope.resolve("current.branch", &context()).unwrap().unwrap(),
            Some(json!("main")),
            "a repeat read inside one expression scope must agree with the first",
        );
        assert_eq!(provider.calls(), ["branch"]);

        scope.begin_expression_scope();
        assert_eq!(
            scope.resolve("current.branch", &context()).unwrap().unwrap(),
            Some(json!("feature")),
            "the next expression observes the fact afresh",
        );
    }

    #[test]
    fn an_unreached_key_is_never_observed() {
        let provider = ScriptedRefresh::new([("branch", json!("main")), ("os", json!("macos"))]);
        let scope = scope(&provider);

        assert_eq!(scope.resolve("current.os", &context()).unwrap().unwrap(), Some(json!("macos")));
        assert_eq!(provider.calls(), ["os"], "only the referenced key is observed");
    }

    #[test]
    fn a_missing_capability_is_null_plus_a_partial_capture_and_never_the_eager_value() {
        let provider = ScriptedRefresh::new([("branch", json!("main"))]);
        let installed = authority(&provider);
        let scope = CurrentScope::new(installed.clone());

        assert_eq!(scope.resolve("current.repo_root", &context()).unwrap().unwrap(), None);
        let diagnostics = installed.take_diagnostics();
        assert!(
            matches!(
                diagnostics.as_slice(),
                [ContextMergeDiagnostic::PartialRuntimeCapture { area: "current", detail }]
                    if detail.contains("current.repo_root")
            ),
            "{diagnostics:?}",
        );
    }

    #[test]
    fn a_request_with_no_provider_fails_closed_for_every_mutable_fact() {
        let authority = CurrentAuthority::default();
        let scope = CurrentScope::new(authority.clone());

        assert!(!authority.has_provider());
        assert_eq!(scope.resolve("current.branch", &context()).unwrap().unwrap(), None);
        let warnings = authority.take_warnings();
        assert_eq!(warnings.len(), 1);
        let warning = &warnings[0];
        assert!(warning.message.contains("Partial runtime capture for current"));
        let diagnostic = crate::markdown::compose::report_diagnostics::warning_diagnostic(warning);
        assert!(diagnostic.event.occurrence().is_none());
        assert_eq!(diagnostic.severity, crate::findings::Severity::Warning);
        assert!(crate::markdown::compose::policy::BlockingPolicy::default().deny_all().blocks_warning(warning));
    }

    #[test]
    fn request_owned_facts_read_the_eager_capture_and_never_the_provider() {
        let provider = ScriptedRefresh::new([("today", json!("2030-01-01"))]);
        let scope = scope(&provider);

        // `today` is refreshable, `cwd` is request-owned.
        assert_eq!(scope.resolve("current.today", &context()).unwrap().unwrap(), Some(json!("2030-01-01")));
        assert!(scope.resolve("current.cwd", &context()).unwrap().is_err());
        assert_eq!(provider.calls(), ["today"], "a request-owned key never reaches the provider");
    }

    #[test]
    fn the_removed_nesting_is_an_unknown_path() {
        let provider = ScriptedRefresh::new([("today", json!("2030-01-01"))]);
        let scope = scope(&provider);

        for path in ["current.ctx.today", "current.env.HOME"] {
            assert!(
                matches!(
                    scope.resolve(path, &context()).unwrap(),
                    Err(ExpressionError::ReservedRootPathUnknown { .. })
                ),
                "{path} must be an unknown path, not an alias",
            );
        }
        assert!(provider.calls().is_empty(), "an unknown path observes nothing");
    }

    #[test]
    fn bare_current_enumerates_descriptor_keys_without_observing_a_value() {
        let provider = ScriptedRefresh::new([("branch", json!("main"))]);
        let scope = scope(&provider);

        let enumerated = scope.resolve("current", &context()).unwrap().unwrap().unwrap();
        let members = enumerated.as_object().expect("an object of member names");
        assert!(members.contains_key("branch") && members.contains_key("recent_commits"));
        assert!(!members.contains_key("ctx") && !members.contains_key("env"));
        assert!(members.values().all(Value::is_null), "no member value is materialized");
        assert!(provider.calls().is_empty());
    }

    #[test]
    fn paths_outside_the_current_root_are_left_to_ordinary_resolution() {
        let scope = CurrentScope::default();
        for path in ["ctx.branch", "env.HOME", "currently", "current_env.HOME", "fm.title"] {
            assert!(scope.resolve(path, &context()).is_none(), "{path}");
        }
    }

    #[test]
    fn a_cloned_scope_starts_an_empty_memo() {
        let provider = ScriptedRefresh::new([("branch", json!("main"))]);
        let scope = scope(&provider);
        assert_eq!(scope.resolve("current.branch", &context()).unwrap().unwrap(), Some(json!("main")));

        provider.set("branch", json!("feature"));
        let cloned = scope.clone();
        assert_eq!(
            cloned.resolve("current.branch", &context()).unwrap().unwrap(),
            Some(json!("feature")),
            "a clone shares the provider but never an observation",
        );
        assert_eq!(provider.observations(), 2);
    }

    /// A memoized authority holds one observation per key across expression
    /// scopes, and re-memoizing it starts over rather than keeping the old one.
    #[test]
    fn a_memoized_authority_agrees_across_scopes_until_re_memoized() {
        let provider = ScriptedRefresh::new([("branch", json!("main"))]);
        let event = authority(&provider).memoized();
        let first = CurrentScope::new(event.clone());
        assert_eq!(first.resolve("current.branch", &context()).unwrap().unwrap(), Some(json!("main")));

        provider.set("branch", json!("feature"));
        let second = CurrentScope::new(event.clone());
        assert_eq!(
            second.resolve("current.branch", &context()).unwrap().unwrap(),
            Some(json!("main")),
            "a second expression in the same unit reuses the observation",
        );
        let next = CurrentScope::new(event.memoized());
        assert_eq!(
            next.resolve("current.branch", &context()).unwrap().unwrap(),
            Some(json!("feature")),
            "the next unit observes afresh",
        );
        assert_eq!(provider.observations(), 2);
    }

    /// A member the selected catalog adds is admitted and answered by the
    /// provider alone; an observed `null` is a value, not a missing
    /// capability.
    #[test]
    fn an_extension_member_is_the_providers_and_an_observed_null_is_no_warning() {
        let provider = ScriptedRefresh::new([("claudine_pid", json!(4242)), ("agent_pid", Value::Null)]);
        let installed = authority(&provider).with_catalog(test_support::pid_catalog());
        let scope = CurrentScope::new(installed.clone());

        assert_eq!(scope.resolve("current.claudine_pid", &context()).unwrap().unwrap(), Some(json!(4242)));
        assert_eq!(scope.resolve("current.agent_pid", &context()).unwrap().unwrap(), Some(Value::Null));
        assert_eq!(provider.calls(), ["claudine_pid", "agent_pid"]);
        assert!(installed.take_diagnostics().is_empty(), "an observed null is no partial capture");
    }

    #[test]
    fn an_unsupported_extension_member_is_null_plus_a_partial_capture() {
        let provider = ScriptedRefresh::new([("branch", json!("main"))]);
        let installed = authority(&provider).with_catalog(test_support::pid_catalog());
        let scope = CurrentScope::new(installed.clone());
        assert_eq!(scope.resolve("current.claudine_pid", &context()).unwrap().unwrap(), None);
        let diagnostics = installed.take_diagnostics();
        assert!(
            matches!(diagnostics.as_slice(), [ContextMergeDiagnostic::PartialRuntimeCapture { detail, .. }] if detail.contains("current.claudine_pid")),
            "{diagnostics:?}",
        );

        // With no provider at all the read still fails closed.
        let bare = CurrentAuthority::default().with_catalog(test_support::pid_catalog());
        assert_eq!(CurrentScope::new(bare.clone()).resolve("current.agent_pid", &context()).unwrap().unwrap(), None);
        assert_eq!(bare.take_warnings().len(), 1);
    }

    /// Without the extending catalog the members do not exist, whatever the
    /// provider could answer; a catalog extending other members admits
    /// neither; an unknown member stays unknown under the extension.
    #[test]
    fn only_the_selected_catalog_admits_its_members() {
        let provider = ScriptedRefresh::new([("claudine_pid", json!(4242))]);
        let other = test_support::extended_catalog(&[("acme_pid", "number")]);
        for (label, scope) in [
            ("default", CurrentScope::new(authority(&provider))),
            ("other host", CurrentScope::new(authority(&provider).with_catalog(other))),
        ] {
            assert!(
                matches!(scope.resolve("current.claudine_pid", &context()).unwrap(), Err(ExpressionError::ReservedRootPathUnknown { .. })),
                "{label}",
            );
        }
        let extended = CurrentScope::new(authority(&provider).with_catalog(test_support::pid_catalog()));
        for path in ["current.nope", "current.ctx.claudine_pid", "current.env.AGENT_PID"] {
            assert!(
                matches!(extended.resolve(path, &context()).unwrap(), Err(ExpressionError::ReservedRootPathUnknown { .. })),
                "{path}",
            );
        }
        assert!(provider.calls().is_empty(), "an unknown path observes nothing: {:?}", provider.calls());
    }

    /// The static membership answer and the lazy root's agree path for path
    /// under every catalog: a path is reported unknown exactly when reading
    /// it fails with `ReservedRootPathUnknown`.
    #[test]
    fn the_static_membership_check_agrees_with_the_lazy_root() {
        let provider = ScriptedRefresh::new([("claudine_pid", json!(4242)), ("agent_pid", json!(7))]);
        let pid = test_support::pid_catalog();
        let other = test_support::extended_catalog(&[("acme_pid", "number")]);
        let paths = [
            "current",
            "current.branch",
            "current.branch.x",
            "current.today",
            "current.claudine_pid",
            "current.agent_pid",
            "current.claudine_pidd",
            "current.agent_pidx",
            "current.acme_pid",
            "current.ctx.cwd",
            "current.env.HOME",
            "currently",
            "ctx.claudine_pid",
        ];
        for (label, catalog) in [("default", None), ("pid", Some(pid)), ("other", Some(other))] {
            let installed = match &catalog {
                Some(catalog) => authority(&provider).with_catalog(catalog.clone()),
                None => authority(&provider),
            };
            let scope = CurrentScope::new(installed);
            let handle = catalog.as_deref();
            for path in paths {
                let runtime_unknown = matches!(
                    scope.resolve(path, &context()),
                    Some(Err(ExpressionError::ReservedRootPathUnknown { .. }))
                );
                assert_eq!(
                    unknown_current_member(path, handle).is_some(),
                    runtime_unknown,
                    "{label}: {path}",
                );
            }
        }
        assert_eq!(unknown_current_member("current.ctx.cwd", None), Some("ctx"));
        assert_eq!(unknown_current_member("current.claudine_pidd", Some(&*test_support::pid_catalog())), Some("claudine_pidd"));
    }

    #[test]
    fn bare_current_lists_the_extension_members_without_observing_them() {
        let provider = ScriptedRefresh::new([("claudine_pid", json!(4242)), ("agent_pid", json!(7))]);
        let scope = CurrentScope::new(authority(&provider).with_catalog(test_support::pid_catalog()));

        let enumerated = scope.resolve("current", &context()).unwrap().unwrap().unwrap();
        let members = enumerated.as_object().expect("an object of member names");
        let names: Vec<&str> = members.keys().map(String::as_str).collect();
        let base = context_variable_descriptors().len();
        assert_eq!(&names[base..], ["claudine_pid", "agent_pid"], "base members first, then the extension's");
        assert!(members.values().all(Value::is_null), "no member value is materialized");
        assert!(provider.calls().is_empty());
    }

    /// A discovery pass reaches an extension read but observes nothing.
    #[test]
    fn discovery_observes_no_extension_member() {
        let provider = ScriptedRefresh::new([("claudine_pid", json!(4242))]);
        let installed = authority(&provider).with_catalog(test_support::pid_catalog()).discovering();
        assert_eq!(CurrentScope::new(installed.clone()).resolve("current.claudine_pid", &context()).unwrap().unwrap(), None);
        assert!(provider.calls().is_empty());
        assert!(installed.take_diagnostics().is_empty());
    }

    /// An event-local memo holds an extension member for one event, and the
    /// next event observes it afresh (a `null` before launch never answers a
    /// later event).
    #[test]
    fn an_event_memo_refreshes_extension_members_across_events() {
        let provider = ScriptedRefresh::new([("agent_pid", Value::Null)]);
        let invocation = authority(&provider).with_catalog(test_support::pid_catalog());
        let before = invocation.memoized();
        assert_eq!(CurrentScope::new(before.clone()).resolve("current.agent_pid", &context()).unwrap().unwrap(), Some(Value::Null));
        provider.set("agent_pid", json!(31337));
        assert_eq!(
            CurrentScope::new(before).resolve("current.agent_pid", &context()).unwrap().unwrap(),
            Some(Value::Null),
            "one event agrees with itself",
        );
        assert_eq!(
            CurrentScope::new(invocation.memoized()).resolve("current.agent_pid", &context()).unwrap().unwrap(),
            Some(json!(31337)),
            "the next event observes afresh",
        );
    }

    #[test]
    fn a_dotted_tail_walks_the_observed_value() {
        let provider = ScriptedRefresh::new([("gpu", json!({ "name": "M4" }))]);
        let scope = scope(&provider);

        assert_eq!(scope.resolve("current.gpu.name", &context()).unwrap().unwrap(), Some(json!("M4")));
        assert_eq!(scope.resolve("current.gpu.missing", &context()).unwrap().unwrap(), None);
    }
}
