//! One file-resolution context per repository.
//!
//! Every DMLS feature that resolves a file reference (schema validation, the
//! link graph, document links, go-to-definition, hover, code actions, anchor
//! completion) resolves through the context [`RepositoryContexts`] hands out
//! for the document. The context is built once per repository by
//! Darkmatter's `build_resolution_context`, with the repository root as the
//! request directory, so an editor answers `&`, `^`, and `@` the way
//! `md compose` run from that root does. A document in no repository gets a
//! context for its own folder.
//!
//! A failed build is cached like a success and reported as one diagnostic;
//! nothing falls back to a lexical join. An entry is dropped on a watched or
//! rescan-detected change to Git metadata or to a file that can change its
//! repository's packages ([`RepositoryContexts::invalidate`]), or with every
//! other entry on a configuration change, and rebuilt lazily on the next
//! request. `HOME` and the
//! environment come from the [`RequestSnapshot`] taken at startup and never
//! change for the server's lifetime.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use biscuit_file::{CandidatePlanOrder, FileReference, FileResolutionContext, ResolutionFailure};
use darkmatter::markdown::compose::{ContextBuildError, RequestSnapshot, build_resolution_context};

use simplified_schema::resolve::buffers::SourceBuffers;

use crate::graph::DocumentContexts;

/// Context builds performed by every [`RepositoryContexts`] in this process.
static CONTEXT_BUILDS: AtomicUsize = AtomicUsize::new(0);

/// The number of file-resolution contexts DMLS has built in this process.
///
/// A work counter: tests read a before/after delta to prove that documents
/// in one repository share one build and that invalidation rebuilds.
pub fn context_build_count() -> usize {
    CONTEXT_BUILDS.load(Ordering::SeqCst)
}

/// Why a document has no file-resolution context.
#[derive(Debug, Clone, thiserror::Error)]
pub enum ContextFailure {
    /// The builder rejected the document's repository or folder.
    #[error(transparent)]
    Build(Arc<ContextBuildError>),
    /// An untitled buffer needs exactly one repository across the workspace
    /// folders to borrow a context from.
    #[error(
        "an untitled buffer resolves file references only when the workspace folders lie in \
         exactly one repository; found {repositories} across {}",
        folder_list(folders)
    )]
    UntitledWorkspace {
        /// Distinct repositories containing a workspace folder.
        repositories: usize,
        /// The workspace folders that were counted.
        folders: Vec<PathBuf>,
    },
    /// The caller supplied no context for the document, as a graph built
    /// with [`NoContexts`](crate::graph::NoContexts) does.
    #[error("no file-resolution context was supplied for this document")]
    NotProvided,
}

impl ContextFailure {
    /// The failure class, as file-reference errors report it.
    ///
    /// An untitled buffer with no single repository is
    /// [`ResolutionFailure::MissingContext`]: the repository anchor is absent.
    /// So is a document no context was supplied for.
    pub fn resolution_failure(&self) -> ResolutionFailure {
        match self {
            Self::Build(error) => error.resolution_failure(),
            Self::UntitledWorkspace { .. } | Self::NotProvided => ResolutionFailure::MissingContext,
        }
    }
}

fn folder_list(folders: &[PathBuf]) -> String {
    if folders.is_empty() {
        return "no workspace folders".to_string();
    }
    folders
        .iter()
        .map(|folder| format!("`{}`", folder.display()))
        .collect::<Vec<_>>()
        .join(", ")
}

/// A document's context, or why it has none.
#[derive(Debug, Clone)]
pub struct DocumentResolution {
    generation: u64,
    outcome: Result<FileResolutionContext, ContextFailure>,
}

impl DocumentResolution {
    /// The derived context, or why the document has none.
    pub fn context(&self) -> Result<&FileResolutionContext, &ContextFailure> {
        self.outcome.as_ref()
    }

    /// The cached build failure, when there is one.
    pub fn failure(&self) -> Option<&ContextFailure> {
        self.outcome.as_ref().err()
    }

    /// Identifies the cached build this resolution came from. A rebuilt
    /// context has a new generation, so caches keyed on it re-derive.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// A resolution with a fixed context, for callers and tests that hold a
    /// context already.
    pub fn from_context(context: FileResolutionContext) -> Self {
        Self { generation: 0, outcome: Ok(context) }
    }

    /// A resolution that failed, for callers and tests that hold a failure.
    pub fn from_failure(failure: ContextFailure) -> Self {
        Self { generation: 0, outcome: Err(failure) }
    }
}

#[derive(Debug, Clone)]
struct Entry {
    generation: u64,
    /// Whether the key is a repository's root, not a lone folder.
    repository: bool,
    built: Result<Arc<FileResolutionContext>, Arc<ContextBuildError>>,
}

/// Where a folder's context is keyed.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct FolderKey {
    key: PathBuf,
    repository: bool,
}

#[derive(Debug, Default)]
struct State {
    entries: HashMap<PathBuf, Entry>,
    folders: HashMap<PathBuf, FolderKey>,
    next_generation: u64,
}

/// The per-repository context cache.
#[derive(Debug)]
pub struct RepositoryContexts {
    snapshot: RequestSnapshot,
    state: Mutex<State>,
    /// Apart from `state`, whose lock is held through every build.
    repository_roots: Mutex<BTreeSet<PathBuf>>,
}

impl RepositoryContexts {
    /// A cache whose builds take `HOME`, the environment, and extra `@` roots
    /// from `snapshot`. The snapshot's own request directory is never used:
    /// each build is anchored at a repository root or document folder.
    pub fn new(snapshot: RequestSnapshot) -> Self {
        Self { snapshot, state: Mutex::new(State::default()), repository_roots: Mutex::default() }
    }

    /// The home folder of the request snapshot every context is built from.
    pub fn home(&self) -> Option<&Path> {
        self.snapshot.home()
    }

    /// The context for the document at `path`: its repository's context
    /// derived for the document, or the cached build failure.
    ///
    /// A document whose folder does not exist yet (an unsaved buffer for
    /// `~/.claudine/config.yaml` before `~/.claudine/` is created) is
    /// anchored at the nearest existing ancestor folder, so it has the
    /// context a file there would have. That anchoring is never cached
    /// under the absent folder: once the folder exists, its own key applies.
    pub fn for_document(&self, path: &Path) -> DocumentResolution {
        let folder = path.parent().unwrap_or(path);
        let mut state = self.state.lock().expect("context cache lock poisoned");
        let anchor = if state.folders.contains_key(folder) || folder.is_dir() {
            folder
        } else {
            folder.ancestors().skip(1).find(|ancestor| ancestor.is_dir()).unwrap_or(folder)
        };
        let key = self.folder_key(&mut state, anchor);
        let entry = self.entry(&mut state, &key);
        DocumentResolution {
            generation: entry.generation,
            outcome: match entry.built {
                Ok(context) => Ok(context.for_source(path)),
                Err(error) => Err(ContextFailure::Build(error)),
            },
        }
    }

    /// The context for an untitled buffer.
    ///
    /// Each workspace folder counts the repository that contains it,
    /// discovered upward from the folder; repositories merely nested below a
    /// folder are not counted. With exactly one, the buffer uses that
    /// repository's context, whose current directory is the repository root.
    /// Otherwise the buffer gets [`ContextFailure::UntitledWorkspace`].
    pub fn for_untitled(&self, workspace_folders: &[PathBuf]) -> DocumentResolution {
        let mut state = self.state.lock().expect("context cache lock poisoned");
        let repositories: HashSet<FolderKey> = workspace_folders
            .iter()
            .map(|folder| self.folder_key(&mut state, folder))
            .filter(|folder| folder.repository)
            .collect();
        if repositories.len() != 1 {
            return DocumentResolution::from_failure(ContextFailure::UntitledWorkspace {
                repositories: repositories.len(),
                folders: workspace_folders.to_vec(),
            });
        }
        let key = repositories.into_iter().next().expect("exactly one repository");
        let entry = self.entry(&mut state, &key);
        DocumentResolution {
            generation: entry.generation,
            outcome: match entry.built {
                Ok(context) => Ok(context.as_ref().clone()),
                Err(error) => Err(ContextFailure::Build(error)),
            },
        }
    }

    /// Drops every entry a change at `changed` can affect; for an ordinary
    /// file, none.
    ///
    /// Git metadata affects every entry keyed at an ancestor, and every entry
    /// keyed inside the directory that owns the `.git`, so a repaired
    /// `.git/config` also drops the failures cached for folders of that
    /// repository. A file that can change a repository's packages
    /// ([`is_discovery_input`]) affects that repository's entry and those of
    /// the repositories around it, whose catalogs it was also read for.
    ///
    /// ## Returns
    ///
    /// `true` when an entry was dropped.
    ///
    /// [`is_discovery_input`]: sniff::filesystem::repo::is_discovery_input
    pub fn invalidate(&self, changed: &Path) -> bool {
        let git_owner = git_owner(changed);
        let mut state = self.state.lock().expect("context cache lock poisoned");
        let before = state.entries.len();
        if let Some(owner) = &git_owner {
            state.entries.retain(|key, _| !(changed.starts_with(key) || key.starts_with(owner)));
            state.folders.clear();
        } else {
            state.entries.retain(|key, entry| !(entry.repository && changes_packages(key, changed)));
        }
        let dropped = state.entries.len() != before;
        if dropped {
            tracing::debug!(path = %changed.display(), "dropped file-resolution contexts");
        }
        dropped
    }

    /// The root of every repository a context was ever built for. A root
    /// outlives its entry: the repository is still consulted, and will be
    /// built again.
    pub fn repository_roots(&self) -> BTreeSet<PathBuf> {
        self.repository_roots.lock().expect("repository roots lock poisoned").clone()
    }

    /// Drops every entry (a configuration change).
    ///
    /// ## Returns
    ///
    /// `true` when there was an entry to drop.
    pub fn clear(&self) -> bool {
        let mut state = self.state.lock().expect("context cache lock poisoned");
        let had_entries = !state.entries.is_empty();
        state.entries.clear();
        state.folders.clear();
        had_entries
    }

    fn folder_key(&self, state: &mut State, folder: &Path) -> FolderKey {
        if let Some(known) = state.folders.get(folder) {
            return known.clone();
        }
        // A discovery error keys the folder itself; the builder then reports
        // the same error for it.
        let found = match biscuit_file::find_git_root(folder) {
            Ok(Some(root)) => FolderKey { key: root, repository: true },
            Ok(None) | Err(_) => FolderKey { key: folder.to_path_buf(), repository: false },
        };
        state.folders.insert(folder.to_path_buf(), found.clone());
        found
    }

    fn entry(&self, state: &mut State, folder: &FolderKey) -> Entry {
        let key = folder.key.as_path();
        if let Some(entry) = state.entries.get(key) {
            return entry.clone();
        }
        CONTEXT_BUILDS.fetch_add(1, Ordering::SeqCst);
        state.next_generation += 1;
        let built = match build_resolution_context(&self.snapshot.at_request_dir(key)) {
            Ok(context) => Ok(Arc::new(context)),
            Err(error) => {
                tracing::error!(
                    directory = %error.request_dir().display(),
                    failure = ?error.resolution_failure(),
                    "file-resolution context build failed: {error}"
                );
                Err(Arc::new(error))
            }
        };
        let entry = Entry { generation: state.next_generation, repository: folder.repository, built };
        state.entries.insert(key.to_path_buf(), entry.clone());
        if folder.repository {
            self.repository_roots.lock().expect("repository roots lock poisoned").insert(key.to_path_buf());
        }
        entry
    }
}

impl DocumentContexts for RepositoryContexts {
    fn context_for(&self, document: &Path) -> Result<FileResolutionContext, ContextFailure> {
        self.for_document(document).outcome
    }
}

/// A [`DocumentContexts`] deriving every document's context from one fixed
/// request context, for analyzing documents outside a running server (tests
/// and tools). A document outside the context's tree resolves nothing.
#[derive(Debug, Clone)]
pub struct FixedContext(pub FileResolutionContext);

impl DocumentContexts for FixedContext {
    fn context_for(&self, document: &Path) -> Result<FileResolutionContext, ContextFailure> {
        Ok(self.0.for_source(document))
    }
}

/// The directory holding the `.git` that `path` names or lies in.
fn git_owner(path: &Path) -> Option<PathBuf> {
    let mut owner = PathBuf::new();
    for component in path.components() {
        if component == Component::Normal(".git".as_ref()) {
            return Some(owner);
        }
        owner.push(component);
    }
    None
}

/// Whether a change at `changed` can change the packages of the repository
/// at `root`. Also compared canonically: an editor may name through a
/// symbolic link a file Git discovery found through its target.
fn changes_packages(root: &Path, changed: &Path) -> bool {
    use sniff::filesystem::repo::is_discovery_input;
    is_discovery_input(root, changed)
        || biscuit_file::canonicalize_simplified(root)
            .is_ok_and(|root| is_discovery_input(&root, &SourceBuffers::key(changed)))
}

/// The outcome of resolving one authored reference against a document's
/// context, probing the filesystem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReferenceTarget {
    /// An existing file the reference names.
    Found(PathBuf),
    /// No file matched.
    Missing {
        /// The first candidate the reference plans, where a new file would
        /// go; `None` when planning itself failed.
        candidate: Option<PathBuf>,
        /// The failure class.
        failure: ResolutionFailure,
    },
}

impl ReferenceTarget {
    /// The existing file, if any.
    pub fn found(&self) -> Option<&Path> {
        match self {
            Self::Found(path) => Some(path),
            Self::Missing { .. } => None,
        }
    }

    /// The existing file, else the first planned candidate: the target an
    /// editor navigates to, as `md compose` absolutizes a link to a file not
    /// yet created.
    pub fn navigation_target(&self) -> Option<&Path> {
        match self {
            Self::Found(path) => Some(path),
            Self::Missing { candidate, .. } => candidate.as_deref(),
        }
    }
}

/// Resolves `raw` against `context` the way composition does: the first
/// planned candidate that is an existing file.
pub fn resolve_reference(context: &FileResolutionContext, raw: &str) -> ReferenceTarget {
    let reference = match FileReference::new(raw) {
        Ok(reference) => reference,
        Err(error) => {
            return ReferenceTarget::Missing { candidate: None, failure: error.resolution_failure() };
        }
    };
    match reference.resolve_in_context(context) {
        Ok(Some(path)) => ReferenceTarget::Found(path),
        Ok(None) => ReferenceTarget::Missing {
            candidate: reference_candidates(context, raw).into_iter().next(),
            failure: ResolutionFailure::NoMatch,
        },
        Err(error) => ReferenceTarget::Missing {
            candidate: None,
            failure: error.resolution_failure(),
        },
    }
}

/// The candidates `raw` plans in `context`, in resolution order, without
/// probing the filesystem. Empty when the reference is malformed or a
/// required anchor is absent.
pub fn reference_candidates(context: &FileResolutionContext, raw: &str) -> Vec<PathBuf> {
    plan_reference(context, raw).unwrap_or_default()
}

/// The candidates `raw` plans in `context`, or the failure class when it
/// cannot be planned (a malformed reference or an absent anchor).
pub fn plan_reference(
    context: &FileResolutionContext,
    raw: &str,
) -> Result<Vec<PathBuf>, ResolutionFailure> {
    FileReference::new(raw)
        .and_then(|reference| {
            reference.candidate_plan_with_order(context, CandidatePlanOrder::Resolution)
        })
        .map(|plan| plan.into_iter().map(|candidate| candidate.path().to_path_buf()).collect())
        .map_err(|error| error.resolution_failure())
}

/// The `data` payload a file-reference diagnostic carries:
/// `{"resolution_failure": "<Class>"}`.
pub fn resolution_failure_data(failure: ResolutionFailure) -> serde_json::Value {
    serde_json::json!({ "resolution_failure": format!("{failure:?}") })
}

#[cfg(test)]
pub(crate) mod test_support {
    //! Fixed contexts over the lexical `/w` paths unit tests use.

    use std::collections::HashMap;
    use std::path::{Path, PathBuf};

    use biscuit_file::FileResolutionContext;

    use super::{DocumentResolution, FixedContext};

    /// `path` as an absolute path on this platform: `/w/a.md` stays as is on
    /// Unix and gains a drive (`C:/w/a.md`) on Windows, where a context
    /// rejects a rootless directory.
    pub(crate) fn abs(path: &str) -> PathBuf {
        if cfg!(windows) && path.starts_with('/') {
            PathBuf::from(format!("C:{path}"))
        } else {
            PathBuf::from(path)
        }
    }

    /// A request context at `/w` with no home and no repository.
    pub(crate) fn workspace_context() -> FileResolutionContext {
        FileResolutionContext::from_snapshot(abs("/w"), None, HashMap::new())
    }

    /// Every document resolves within `/w`.
    pub(crate) fn workspace_contexts() -> FixedContext {
        FixedContext(workspace_context())
    }

    /// The resolution for a document at `path` within `/w`. A rootless
    /// `/w/...` path is read as [`abs`] reads it.
    pub(crate) fn resolution_for(path: impl AsRef<Path>) -> DocumentResolution {
        let path = abs(&path.as_ref().to_string_lossy());
        DocumentResolution::from_context(workspace_context().for_source(path))
    }

    /// The resolution for a document at a real `path` inside repository
    /// `root`, with no home: `root` is the tree root, so `{root}/schemas` is
    /// a schema root for the document.
    pub(crate) fn resolution_in_repository(root: &Path, path: &Path) -> DocumentResolution {
        DocumentResolution::from_context(
            FileResolutionContext::from_snapshot(root, None, HashMap::new())
                .with_repository_root(root)
                .for_source(path),
        )
    }

    /// The resolution for a document at a real `path` inside `root`, with no
    /// repository.
    pub(crate) fn resolution_in(root: &Path, path: &Path) -> DocumentResolution {
        DocumentResolution::from_context(
            FileResolutionContext::from_snapshot(root, None, HashMap::new()).for_source(path),
        )
    }

    /// Writes Claudine's schema `bundle` (`(file name, text)` pairs including
    /// `composition.yaml`) into `dir`, plus the `composition.yaml` trigger's payload
    /// as the plain `$schema` document `claudine-payload.yaml`, and returns
    /// that document's path.
    ///
    /// A schema extension cannot load a trigger envelope, so a unit test that
    /// types a document by Claudine's catalog through an extension points it
    /// at the payload; the payload's relative imports resolve against the
    /// copied libraries.
    pub(crate) fn claudine_payload_extension(dir: &Path, bundle: &[(&str, &str)]) -> PathBuf {
        for (name, text) in bundle {
            std::fs::write(dir.join(name), text).expect("write schema file");
        }
        let (_, trigger) = bundle
            .iter()
            .find(|(name, _)| *name == "composition.yaml")
            .expect("the bundle holds composition.yaml");
        let start = trigger.find("\n$schema:").expect("the trigger has a `$schema` payload") + 1;
        let path = dir.join("claudine-payload.yaml");
        std::fs::write(&path, &trigger[start..]).expect("write payload");
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn snapshot() -> RequestSnapshot {
        RequestSnapshot::new(std::env::temp_dir())
    }

    fn init_repository(root: &Path) {
        std::fs::create_dir_all(root.join(".git/objects")).unwrap();
        std::fs::create_dir_all(root.join(".git/refs")).unwrap();
        std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(
            root.join(".git/config"),
            "[core]\n\trepositoryformatversion = 0\n\tbare = false\n",
        )
        .unwrap();
    }

    #[test]
    fn documents_in_one_repository_share_one_build() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        init_repository(&root);
        std::fs::create_dir_all(root.join("docs/deep")).unwrap();
        let contexts = RepositoryContexts::new(snapshot());

        let before = context_build_count();
        let first = contexts.for_document(&root.join("docs/a.md"));
        let second = contexts.for_document(&root.join("docs/deep/b.md"));
        assert_eq!(context_build_count() - before, 1);
        assert_eq!(first.generation(), second.generation());
        let first = first.context().expect("context");
        assert_eq!(first.request_cwd(), root.as_path());
        assert_eq!(first.cwd(), root.join("docs").as_path());
    }

    #[test]
    fn a_discovery_input_drops_only_the_repositories_around_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        let other = dir.path().join("other");
        init_repository(&root);
        init_repository(&other);
        let contexts = RepositoryContexts::new(snapshot());
        let in_root = contexts.for_document(&root.join("a.md")).generation();
        let in_other = contexts.for_document(&other.join("b.md")).generation();

        assert!(contexts.invalidate(&root.join("pkg/Cargo.toml")));
        assert_ne!(contexts.for_document(&root.join("a.md")).generation(), in_root);
        assert_eq!(contexts.for_document(&other.join("b.md")).generation(), in_other);
        assert!(!contexts.invalidate(&dir.path().join("Cargo.toml")), "above both repositories");
    }

    #[test]
    fn ordinary_files_and_skipped_directories_drop_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        let plain = dir.path().join("plain");
        init_repository(&root);
        std::fs::create_dir_all(&plain).unwrap();
        let contexts = RepositoryContexts::new(snapshot());
        let built = contexts.for_document(&root.join("a.md")).generation();
        let lone = contexts.for_document(&plain.join("b.md")).generation();

        for changed in ["a.md", "schemas/s.yaml", "Cargo.lock", "node_modules/x/package.json"] {
            assert!(!contexts.invalidate(&root.join(changed)), "{changed}");
        }
        // A folder in no repository has no packages for a manifest to change.
        assert!(!contexts.invalidate(&plain.join("Cargo.toml")));
        assert_eq!(contexts.for_document(&root.join("a.md")).generation(), built);
        assert_eq!(contexts.for_document(&plain.join("b.md")).generation(), lone);
    }

    #[test]
    fn a_nested_repositorys_manifest_also_drops_the_repository_around_it() {
        let dir = tempfile::tempdir().unwrap();
        let outer = dir.path().join("repo");
        let inner = outer.join("vendored");
        init_repository(&outer);
        init_repository(&inner);
        let contexts = RepositoryContexts::new(snapshot());
        let outer_built = contexts.for_document(&outer.join("a.md")).generation();
        let inner_built = contexts.for_document(&inner.join("b.md")).generation();

        assert!(contexts.invalidate(&inner.join("go.work")));
        assert_ne!(contexts.for_document(&outer.join("a.md")).generation(), outer_built);
        assert_ne!(contexts.for_document(&inner.join("b.md")).generation(), inner_built);
        assert_eq!(contexts.repository_roots(), BTreeSet::from([outer, inner]));
    }

    /// A report that spells the folder through a symbolic link still reaches
    /// the repository, and so does one that resolves the link a repository
    /// was found through.
    #[cfg(unix)]
    #[test]
    fn a_report_through_another_spelling_of_the_repository_drops_it() {
        let dir = tempfile::tempdir().unwrap();
        let dir = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let real = dir.join("real");
        let link = dir.join("link");
        init_repository(&real);
        std::os::unix::fs::symlink(&real, &link).unwrap();
        for (opened, reported) in [(&real, &link), (&link, &real)] {
            let contexts = RepositoryContexts::new(snapshot());
            contexts.for_document(&opened.join("a.md"));
            assert!(contexts.invalidate(&reported.join("Cargo.toml")), "{opened:?} as {reported:?}");
        }
    }

    #[test]
    fn git_metadata_belongs_to_the_directory_holding_its_git_entry() {
        for metadata in ["/w/repo/.git/config", "/w/repo/.git"] {
            assert_eq!(git_owner(Path::new(metadata)), Some(PathBuf::from("/w/repo")));
        }
        assert_eq!(git_owner(Path::new("/w/repo/pkg/Cargo.toml")), None);
    }

    #[test]
    #[tracing_test::traced_test]
    fn a_failed_build_logs_one_error_naming_the_directory_and_class() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        init_repository(&root);
        std::fs::write(root.join(".git/config"), "[core\nthis is not = = valid\n").unwrap();
        let contexts = RepositoryContexts::new(snapshot());

        contexts.for_document(&root.join("a.md"));
        // A cached failure is not rebuilt, so it is not logged again.
        contexts.for_document(&root.join("b.md"));

        let shown = root.display().to_string();
        logs_assert(|lines: &[&str]| {
            let events: Vec<&&str> = lines
                .iter()
                .filter(|line| line.contains("file-resolution context build failed"))
                .collect();
            match events.as_slice() {
                [event]
                    if event.contains("ERROR")
                        && event.contains(&format!("directory={shown}"))
                        && event.contains("failure=MissingContext") =>
                {
                    Ok(())
                }
                other => Err(format!("expected one error naming {shown}, got {other:?}")),
            }
        });
    }

    #[test]
    fn untitled_buffers_need_exactly_one_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        let other = dir.path().join("other");
        let plain = dir.path().join("plain");
        init_repository(&root);
        init_repository(&other);
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::create_dir_all(&plain).unwrap();
        let contexts = RepositoryContexts::new(snapshot());

        let one = contexts.for_untitled(&[root.join("a"), root.clone()]);
        assert_eq!(one.context().expect("one repository").request_cwd(), root.as_path());

        for folders in [vec![root.clone(), other.clone()], vec![plain.clone()], vec![]] {
            let failure = contexts.for_untitled(&folders);
            assert!(matches!(
                failure.failure(),
                Some(ContextFailure::UntitledWorkspace { .. })
            ), "{folders:?}");
            assert_eq!(
                failure.failure().unwrap().resolution_failure(),
                ResolutionFailure::MissingContext
            );
        }
    }

    #[test]
    fn a_corrupt_git_config_is_a_cached_failure_until_invalidated() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("repo");
        init_repository(&root);
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join(".git/config"), "[core\nthis is not = = valid\n").unwrap();
        let contexts = RepositoryContexts::new(snapshot());

        let failed = contexts.for_document(&root.join("docs/a.md"));
        let failure = failed.failure().expect("discovery fails");
        assert_eq!(failure.resolution_failure(), ResolutionFailure::MissingContext);
        assert!(failure.to_string().contains(&root.join("docs").display().to_string()), "{failure}");

        init_repository(&root);
        assert!(contexts.for_document(&root.join("docs/a.md")).failure().is_some(), "cached");
        assert!(contexts.invalidate(&root.join(".git/config")));
        assert!(contexts.for_document(&root.join("docs/a.md")).context().is_ok());
    }
}
