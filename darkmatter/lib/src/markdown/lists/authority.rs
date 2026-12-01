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

/// How many lists one evaluation path may be rendering at once. The ninth
/// distinct list fails with `dm.list.depth` before it is read.
pub const MAX_ACTIVE_LISTS: usize = 8;

/// A schema-root scope: the repository root and the roots searched.
type RegistryScopeKey = (Option<PathBuf>, Vec<PathBuf>);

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

/// The list authority of one evaluation path.
#[derive(Clone, Default)]
pub struct ListAuthority {
    registered: Option<Arc<RegisteredHosts>>,
    kinds: Option<Arc<KindRegistry>>,
    /// Registries built on demand, one per schema-root scope, shared by every
    /// clone of this authority.
    built: Arc<Mutex<HashMap<RegistryScopeKey, Arc<KindRegistry>>>>,
    /// The top-level keys the calling document's schema isolates; `None`
    /// leaves Darkmatter's baseline set.
    isolated: Option<IsolatedKeys>,
    active: Arc<[PathBuf]>,
}

impl fmt::Debug for ListAuthority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ListAuthority")
            .field("registered", &self.registered.is_some())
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

    /// Selects whole-YAML kinds from `kinds`, a registry the request already
    /// built, instead of building one for each source scope.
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

    /// The calling document's isolated keys, when the request knows them;
    /// a deferred set is computed at this first read.
    #[must_use]
    pub fn isolated_keys(&self) -> Option<&Arc<BTreeSet<String>>> {
        self.isolated.as_ref().map(IsolatedKeys::get)
    }

    /// The kind registry a whole-YAML list read in `context` selects from:
    /// the request's own, or one built once per schema-root scope through
    /// `build` and shared by every clone of this authority.
    pub(crate) fn kind_registry_for(
        &self,
        context: &biscuit_file::FileResolutionContext,
        build: impl FnOnce() -> KindRegistry,
    ) -> Arc<KindRegistry> {
        if let Some(kinds) = &self.kinds {
            return Arc::clone(kinds);
        }
        let roots = simplified_schema::roots::SchemaRoots::for_document(context)
            .map(|roots| roots.search_paths().to_vec())
            .unwrap_or_default();
        let scope = (context.repository_root().map(Path::to_path_buf), roots);
        let mut built = self.built.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        Arc::clone(built.entry(scope).or_insert_with(|| Arc::new(build())))
    }

    #[must_use]
    pub fn registered_hosts(&self) -> Option<&Arc<RegisteredHosts>> {
        self.registered.as_ref()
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
