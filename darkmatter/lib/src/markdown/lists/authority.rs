//! What one evaluation path knows about lists: the registrations that can
//! declare a host list kind, the kind registry it selects from, and the list
//! sources it is rendering now.
//!
//! The authority rides on the expression
//! [`ResolutionContext`](crate::markdown::compose::expression::ResolutionContext),
//! so it is cloned with the context and never shared through a memo: a list
//! entered on one evaluation path is invisible to another, and leaving the
//! list (dropping its derived context) restores the path.

use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use simplified_schema::yaml_documents::KindRegistry;

use super::error::{ListError, ListErrorCode};
use crate::config::registration::RegisteredHosts;
use crate::markdown::compose::expression::data::Observation;
use crate::markdown::compose::context::options::{source_derivation_for, source_file_context};
use crate::markdown::compose::context::request::SourceRepositories;

/// How many lists one evaluation path may be rendering at once. The ninth
/// distinct list fails with `dm.list.depth` before it renders; its source has already been read.
pub const MAX_ACTIVE_LISTS: usize = 8;

/// A schema-root scope: the repository root and the roots searched.
type RegistryScopeKey = (Option<PathBuf>, Vec<PathBuf>);

/// A kind registry a list read selects from, with the inputs deciding a
/// kind from it depends on: each schema root listed (an absent one too), each
/// definition file read, and each location a definition's imports probed.
/// Every read that consults the registry observes them, so its read set and
/// its watches name them.
#[derive(Clone)]
pub(crate) struct KindDiscovery {
    pub(crate) registry: Arc<KindRegistry>,
    pub(crate) observations: Arc<[Observation]>,
}

type IsolatedInit = Box<dyn FnOnce() -> Arc<BTreeSet<String>> + Send>;

/// The calling document's isolated keys, computed when a list first needs
/// them: resolving them reads the document's schema, which a document that
/// never reads a list should not pay for.
#[derive(Clone)]
pub struct IsolatedKeys(Arc<LazyLock<Arc<BTreeSet<String>>, IsolatedInit>>);

impl IsolatedKeys {
    /// Keys known now.
    #[must_use]
    pub fn known(keys: Arc<BTreeSet<String>>) -> Self {
        Self::deferred(move || keys)
    }

    /// Keys `compute` finds at their first read.
    #[must_use]
    pub fn deferred(compute: impl FnOnce() -> Arc<BTreeSet<String>> + Send + 'static) -> Self {
        Self(Arc::new(LazyLock::new(Box::new(compute))))
    }

    /// The keys, computed now if they were deferred.
    #[must_use]
    pub fn get(&self) -> &Arc<BTreeSet<String>> {
        &self.0
    }
}

type HostsInit = Box<dyn FnOnce() -> Arc<RegisteredHosts> + Send>;

/// Registered hosts a request reads list kinds from, loaded when a list read
/// first needs them: preparing a host's registration is most of a short
/// command's run, which a document that reads no host list kind should not
/// pay for.
#[derive(Clone)]
pub struct ListHosts {
    /// Names the hosts in a composition identity without loading them; equal
    /// identities must load equal hosts within one process.
    identity: Arc<str>,
    hosts: Arc<LazyLock<Arc<RegisteredHosts>, HostsInit>>,
}

impl ListHosts {
    /// Hosts `load` returns at their first read, named by `identity`.
    #[must_use]
    pub fn deferred(identity: impl Into<Arc<str>>, load: impl FnOnce() -> Arc<RegisteredHosts> + Send + 'static) -> Self {
        Self { identity: identity.into(), hosts: Arc::new(LazyLock::new(Box::new(load))) }
    }

    /// The name [`Self::deferred`] was given.
    #[must_use]
    pub fn identity(&self) -> &str {
        &self.identity
    }

    /// The hosts, loaded now if this is their first read.
    #[must_use]
    pub fn get(&self) -> &Arc<RegisteredHosts> {
        &self.hosts
    }
}

/// The list authority of one evaluation path.
#[derive(Clone, Default)]
pub struct ListAuthority {
    registered: Option<Arc<RegisteredHosts>>,
    /// Read when `registered` is absent.
    deferred: Option<ListHosts>,
    kinds: Option<Arc<KindRegistry>>,
    /// Registries discovered on demand, one per schema-root scope, shared by
    /// every clone of this authority.
    built: Arc<Mutex<HashMap<RegistryScopeKey, KindDiscovery>>>,
    /// The top-level keys the calling document's schema isolates; `None`
    /// leaves Darkmatter's baseline set.
    isolated: Option<IsolatedKeys>,
    active: Arc<[PathBuf]>,
    /// The request's source-admission memo, else one shared by every clone
    /// of this authority.
    repositories: Arc<SourceRepositories>,
}

impl fmt::Debug for ListAuthority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListAuthority")
            .field("registered", &self.registered.is_some())
            .field("deferred", &self.deferred.as_ref().map(ListHosts::identity))
            .field("kinds", &self.kinds.is_some())
            .field("isolated", &self.isolated.is_some())
            .field("active", &self.active)
            .finish()
    }
}

#[allow(missing_docs)]
impl ListAuthority {
    /// Reads host list kinds from `hosts`, whichever host the calling
    /// document belongs to.
    #[must_use]
    pub fn with_registered_hosts(mut self, hosts: Option<Arc<RegisteredHosts>>) -> Self {
        self.registered = hosts;
        self
    }

    /// Reads host list kinds from `hosts`, loaded at the first read that
    /// needs them, when no [`Self::with_registered_hosts`] are given.
    #[must_use]
    pub fn with_list_hosts(mut self, hosts: Option<ListHosts>) -> Self {
        self.deferred = hosts;
        self
    }

    /// Selects whole-YAML kinds from `kinds`, a registry the request already
    /// built, instead of discovering one for each source scope; a read that
    /// consults it still observes the files and roots it depends on.
    #[must_use]
    pub fn with_kind_registry(mut self, kinds: Option<Arc<KindRegistry>>) -> Self {
        self.kinds = kinds;
        self
    }

    /// Keeps the calling document's isolated keys (its effective schema's)
    /// from every list this path reads.
    #[must_use]
    pub fn with_isolated_keys(mut self, isolated: Option<IsolatedKeys>) -> Self {
        self.isolated = isolated;
        self
    }

    /// Admits list sources through `repositories`, the request's
    /// source-admission memo, so each checkout is discovered once per
    /// request.
    #[must_use]
    pub(crate) fn with_source_repositories(mut self, repositories: Option<Arc<SourceRepositories>>) -> Self {
        if let Some(repositories) = repositories {
            self.repositories = repositories;
        }
        self
    }

    /// The context the list file at `path` resolves its own references in,
    /// reached from a caller whose context is `caller`: admitted as a
    /// transcluded child is, so a list in another Git checkout resolves `^`,
    /// `&`, its schema roots, and its tree boundary in that checkout, while
    /// `@` keeps the caller's launch scope. Read gates and grants are not
    /// part of it; they stay the caller's.
    pub(crate) fn source_context(
        &self,
        caller: &biscuit_file::FileResolutionContext,
        path: &Path,
    ) -> biscuit_file::FileResolutionContext {
        let derivation = source_derivation_for(caller, path, None, &self.repositories);
        source_file_context(caller, path, &derivation, None)
    }

    /// The calling document's isolated keys, when the request knows them;
    /// a deferred set is computed at this first read.
    #[must_use]
    pub fn isolated_keys(&self) -> Option<&Arc<BTreeSet<String>>> {
        self.isolated.as_ref().map(IsolatedKeys::get)
    }

    /// The kind registry a whole-YAML list read in `context` selects from,
    /// discovered once per schema-root scope through `discover` and shared by
    /// every clone of this authority. A failed discovery (a read the caller's
    /// gate refused) is not kept: a caller with other grants discovers again.
    pub(crate) fn kind_discovery_for<E>(
        &self,
        context: &biscuit_file::FileResolutionContext,
        discover: impl FnOnce() -> Result<KindDiscovery, E>,
    ) -> Result<KindDiscovery, E> {
        let roots = simplified_schema::roots::SchemaRoots::for_document(context)
            .map(|roots| roots.search_paths().to_vec())
            .unwrap_or_default();
        let scope = (context.repository_root().map(Path::to_path_buf), roots);
        let mut built = self.built.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(found) = built.get(&scope) {
            return Ok(found.clone());
        }
        let found = discover()?;
        built.insert(scope, found.clone());
        Ok(found)
    }

    /// The hosts whose list kinds this path reads; deferred hosts load now.
    #[must_use]
    pub fn registered_hosts(&self) -> Option<&Arc<RegisteredHosts>> {
        self.registered.as_ref().or_else(|| self.deferred.as_ref().map(ListHosts::get))
    }

    #[must_use]
    pub fn kind_registry(&self) -> Option<&Arc<KindRegistry>> {
        self.kinds.as_ref()
    }

    /// The list sources being rendered on this path, outermost first.
    #[must_use]
    pub fn active(&self) -> &[PathBuf] {
        &self.active
    }

    /// Whether this path is rendering a list: its templates may run no
    /// effect.
    #[must_use]
    pub fn is_rendering(&self) -> bool {
        !self.active.is_empty()
    }

    /// This authority with `source` (a resolved list identity) entered.
    ///
    /// ## Errors
    ///
    /// `dm.list.cycle` when `source` is already active, else `dm.list.depth`
    /// when [`MAX_ACTIVE_LISTS`] are; either names the whole trail, the
    /// attempted source last.
    pub fn enter(&self, source: &Path) -> Result<Self, ListError> {
        let trail = || self.active.iter().cloned().chain(std::iter::once(source.to_path_buf())).collect::<Vec<_>>();
        if self.active.iter().any(|active| active == source) {
            return Err(ListError::new(
                ListErrorCode::Cycle,
                format!("the list {} reads itself through `load_data`", source.display()),
            )
            .with_source(source)
            .with_trail(trail()));
        }
        if self.active.len() >= MAX_ACTIVE_LISTS {
            return Err(ListError::new(
                ListErrorCode::Depth,
                format!("lists nest more than {MAX_ACTIVE_LISTS} deep at {}", source.display()),
            )
            .with_source(source)
            .with_trail(trail())
            .with_limit(MAX_ACTIVE_LISTS));
        }
        Ok(Self { active: trail().into(), ..self.clone() })
    }
}
