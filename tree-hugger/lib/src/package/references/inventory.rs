//! The package scope a dependent search covers, and the verified inventory
//! of its sources.
//!
//! The scope is the nearest package of the invocation directory inside its
//! checkout (workspace-only manifests are skipped), else the directory
//! itself. Its inventory lists every eligible source under the scope root
//! by the scanner's normal rules, every language, tests included, and
//! leaves out nested packages and independent checkouts. Each source is read
//! once, and those exact bytes are what every lookup of one report uses.
//! Conventional Cargo target paths can affect root selection even when their
//! source is ignored, so the inventory also captures their path metadata.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use super::config::{CONFIG_FILES, ConfigFile, ConfigLimit, GO_WORK, PackageConfig, unreadable};
use crate::analysis::counters::{count_base_inventory_walk, count_base_source_read, count_inventory_source_read};
use crate::blast_radius::snapshot::SnapshotView;
use crate::package::capture::{BaseTree, LocalProbe, LocalReadObserver, LocalReadOutcome, historical_source};
use crate::package::checkout::{ChangeRequestError, CommittedEntry, CommittedEntryKind, GitPath};
use crate::error::TreeHuggerError;
use crate::file::extract::live_cargo_manifest;
use crate::file::source_file::{SourceFile, file_identity};
use crate::package::manifest::{ManifestError, ManifestFacts, PackageBoundary, classify_package_root};
use crate::package::tree_package::MANIFESTS;
use crate::shared::ProgrammingLanguage;
use crate::scanner::{HistoricalIgnores, SourceSelection};

pub(super) const CARGO_TARGET_DIRS: [&str; 4] = ["src/bin", "tests", "examples", "benches"];

/// Paths that can participate in Cargo's conventional target selection.
/// `src/*.rs` includes the pathless-target fallbacks for edition 2015.
fn cargo_target_path(relative: &Path) -> bool {
    relative.extension().is_some_and(|ext| ext == "rs")
        && (relative.parent() == Some(Path::new("src"))
            || CARGO_TARGET_DIRS.iter().any(|dir| {
                let Ok(rest) = relative.strip_prefix(dir) else { return false };
                match rest.iter().count() {
                    1 => true,
                    2 => rest.file_name().is_some_and(|name| name == "main.rs"),
                    _ => false,
                }
            }))
}

fn live_cargo_target_paths(root: &Path, boundaries: &mut BoundaryCache) -> std::io::Result<Vec<PathBuf>> {
    let file_type = |path: &Path| match path.symlink_metadata() {
        Ok(metadata) => Ok(Some(metadata.file_type())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    };
    let mut paths = Vec::new();
    let has_src = file_type(&root.join("src"))?.is_some_and(|kind| kind.is_dir());
    for dir in std::iter::once("src").chain(CARGO_TARGET_DIRS) {
        let path = root.join(dir);
        let exists = match dir {
            "src" => has_src,
            "src/bin" if !has_src => false,
            _ => file_type(&path)?.is_some_and(|kind| kind.is_dir()),
        };
        if !exists || !boundaries.admits(root, &path.join("main.rs")) {
            continue;
        }
        for entry in std::fs::read_dir(&path)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            let candidate = if kind.is_file() {
                path
            } else if kind.is_dir() && dir != "src" {
                let main = path.join("main.rs");
                if !boundaries.admits(root, &main) || !file_type(&main)?.is_some_and(|kind| kind.is_file()) {
                    continue;
                }
                main
            } else {
                continue;
            };
            if candidate.strip_prefix(root).is_ok_and(cargo_target_path) {
                paths.push(candidate);
            }
        }
    }
    paths.sort_unstable();
    Ok(paths)
}

/// Why a committed source is left out for its name.
pub(crate) const UNPLACEABLE: &str = "its name holds a character that is path syntax on Windows";

const CARGO: &str = "Cargo.toml";

/// The message of a path the read observer refused.
const REFUSED: &str = "refused by the read observer";

/// Reads `path`, telling `observer` (when given) what was found.
fn observed_read(observer: Option<&dyn LocalReadObserver>, path: &Path) -> std::io::Result<Vec<u8>> {
    let read = std::fs::read(path);
    if let Some(observer) = observer {
        match &read {
            Ok(bytes) => observer.observe(path, LocalReadOutcome::Read { bytes: bytes.len() }),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => observer.observe(path, LocalReadOutcome::Missing),
            Err(error) => observer.observe(path, LocalReadOutcome::Failed { message: &error.to_string() }),
        }
    }
    read
}

/// What bounds a [`PackageScope`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScopeKind {
    /// A package manifest.
    Package,
    /// No enclosing package: the invocation directory.
    Directory,
}

/// The source tree one dependent search covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageScope {
    pub kind: ScopeKind,
    /// The scope's root directory, as a file identity.
    pub root: PathBuf,
    /// The package's declared name (`package.name`, `name`), else its
    /// directory name; `None` for a directory scope.
    pub name: Option<String>,
    /// The manifest that made the root a package.
    pub manifest: Option<PathBuf>,
}

impl PackageScope {
    /// The nearest package of `start` at or below `checkout_root`, else a
    /// directory scope at `start`.
    ///
    /// ## Errors
    ///
    /// A malformed or unreadable manifest on the way up, before any wider
    /// directory is considered.
    pub fn discover(start: &Path, checkout_root: &Path) -> Result<Self, ManifestError> {
        let start = file_identity(start);
        let checkout_root = file_identity(checkout_root);
        for dir in start.ancestors() {
            if !dir.starts_with(&checkout_root) {
                break;
            }
            if let Some(PackageBoundary::Package { manifest, facts }) = classify_package_root(dir)? {
                let declared = match facts {
                    ManifestFacts::Cargo(cargo) => cargo.package.and_then(|package| package.name),
                    ManifestFacts::Node(node) => node.name,
                    _ => None,
                };
                let name = declared.or_else(|| dir.file_name().map(|name| name.to_string_lossy().into_owned()));
                return Ok(Self { kind: ScopeKind::Package, root: dir.to_path_buf(), name, manifest: Some(manifest) });
            }
            if dir == checkout_root {
                break;
            }
        }
        Ok(Self { kind: ScopeKind::Directory, root: start, name: None, manifest: None })
    }

    /// Whether `path` (a file identity) belongs to this scope: under its
    /// root, and in no nested package or independent checkout.
    pub fn contains(&self, path: &Path) -> bool {
        BoundaryCache::default().admits(&self.root, path)
    }
}

/// Remembers which directories below a scope root start another package or
/// checkout.
#[derive(Default)]
struct BoundaryCache {
    boundaries: HashMap<PathBuf, bool>,
}

impl BoundaryCache {
    fn admits(&mut self, root: &Path, path: &Path) -> bool {
        if !path.starts_with(root) {
            return false;
        }
        let mut dir = path.parent();
        while let Some(current) = dir {
            if current == root || !current.starts_with(root) {
                return true;
            }
            let boundary = *self.boundaries.entry(current.to_path_buf()).or_insert_with(|| is_boundary(current));
            if boundary {
                return false;
            }
            dir = current.parent();
        }
        true
    }
}

/// A directory holding any package manifest (workspace roots included) or a
/// `.git` entry (another checkout or a submodule).
fn is_boundary(dir: &Path) -> bool {
    dir.join(".git").exists() || MANIFESTS.iter().any(|name| dir.join(name).is_file())
}

/// One captured source of the inventory.
#[derive(Debug, Clone)]
pub struct InventoryFile {
    /// The file identity.
    pub path: PathBuf,
    pub source: SourceFile,
}

/// A source of the scope that could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InaccessibleSource {
    pub path: PathBuf,
    pub message: String,
}

/// Every eligible source of one scope, each read once.
#[derive(Debug, Clone)]
pub struct PackageInventory {
    pub scope: PackageScope,
    /// In path order.
    pub files: Vec<InventoryFile>,
    /// Sources the walk listed but that could not be read, in path order.
    pub inaccessible: Vec<InaccessibleSource>,
    /// The configuration files at the scope root and their workspace
    /// inputs (see [`PackageConfig::read_live`]).
    pub config: PackageConfig,
}

/// A source the caller of [`PackageInventory::capture`] already read, so the
/// inventory takes it instead of reading the path again.
#[derive(Debug, Clone)]
pub enum CapturedSource {
    /// An analyzed source, used as it is.
    Source(SourceFile),
    /// The raw bytes on disk, analyzed as [`SourceFile::read`] would analyze
    /// them.
    Bytes(Vec<u8>),
    /// The read failed with this message; the file is
    /// [`PackageInventory::inaccessible`] with it, never read again.
    Unreadable(String),
}

impl From<SourceFile> for CapturedSource {
    fn from(source: SourceFile) -> Self {
        Self::Source(source)
    }
}

impl PackageInventory {
    /// Walks `scope` and reads each eligible source, taking the outcome of a
    /// path in `captured` (for example every current side a comparison read)
    /// instead of reading it again. A captured path the walk does not list
    /// is ignored. A root configuration file the walk lists as a source
    /// (`Package.swift`) takes its configuration from that same outcome;
    /// only configuration the walk does not list is read by itself.
    ///
    /// ## Errors
    ///
    /// A walk error. Unreadable files are [`Self::inaccessible`].
    pub fn capture(scope: PackageScope, captured: HashMap<PathBuf, CapturedSource>) -> Result<Self, TreeHuggerError> {
        Self::capture_with(scope, captured, None)
    }

    /// [`Self::capture`], asking `observer` before the scope is listed and
    /// before each source or root configuration file is read, and telling
    /// it what each probe found. A refused listing captures nothing (the
    /// root is [`Self::inaccessible`]); a refused file is inaccessible, or
    /// for configuration, unreadable. Captured paths are not asked about:
    /// they were admitted when they were read.
    ///
    /// ## Errors
    ///
    /// A walk error.
    pub(crate) fn capture_observed(
        scope: PackageScope,
        captured: HashMap<PathBuf, CapturedSource>,
        observer: &dyn LocalReadObserver,
    ) -> Result<Self, TreeHuggerError> {
        Self::capture_with(scope, captured, Some(observer))
    }

    fn capture_with(
        scope: PackageScope,
        mut captured: HashMap<PathBuf, CapturedSource>,
        observer: Option<&dyn LocalReadObserver>,
    ) -> Result<Self, TreeHuggerError> {
        if let Some(observer) = observer
            && !observer.admit(&scope.root, LocalProbe::Listing)
        {
            let inaccessible = vec![InaccessibleSource { path: scope.root.clone(), message: REFUSED.to_string() }];
            return Ok(Self { scope, files: Vec::new(), inaccessible, config: PackageConfig::default() });
        }
        let selection = SourceSelection { root: scope.root.clone(), ..SourceSelection::default() };
        let mut boundaries = BoundaryCache::default();
        let paths: Vec<PathBuf> = selection
            .collect_identities()?
            .into_iter()
            .filter(|path| boundaries.admits(&scope.root, path))
            .collect();
        if let Some(observer) = observer {
            observer.observe(&scope.root, LocalReadOutcome::Listed { entries: paths.len() });
        }
        let reads: Vec<(PathBuf, Option<CapturedSource>)> = paths
            .into_iter()
            .map(|path| {
                let reused = captured.remove(&path);
                (path, reused)
            })
            .collect();
        let root = scope.root.as_path();
        // A configuration file the walk lists as a source (`Package.swift`)
        // is read once, as bytes, and those bytes or that read failure are
        // also its configuration, so the resolver and the source analysis
        // see one snapshot even when it is not UTF-8.
        let config_name = |path: &Path| -> Option<&'static str> {
            let name = path.file_name()?.to_str()?;
            (path.parent() == Some(root)).then(|| CONFIG_FILES.iter().copied().find(|config| *config == name)).flatten()
        };
        type Outcome = (Result<InventoryFile, InaccessibleSource>, Option<(&'static str, Result<Vec<u8>, String>)>);
        let outcomes: Vec<Outcome> = reads
            .into_par_iter()
            .map(|(path, reused)| {
                let config = config_name(&path);
                let mut shared = None;
                let source = match reused {
                    Some(CapturedSource::Source(source)) => {
                        shared = config.map(|name| (name, Ok(source.source().as_bytes().to_vec())));
                        Ok(source)
                    }
                    Some(CapturedSource::Bytes(bytes)) => {
                        shared = config.map(|name| (name, Ok(bytes.clone())));
                        // The walk lists file identities, so the path is its own.
                        SourceFile::from_historical_bytes(path.clone(), bytes, None, live_cargo_manifest)
                    }
                    Some(CapturedSource::Unreadable(message)) => {
                        shared = config.map(|name| (name, Err(message.clone())));
                        Err(TreeHuggerError::Io { path: path.clone(), source: std::io::Error::other(message) })
                    }
                    None if observer.is_some_and(|observer| !observer.admit(&path, LocalProbe::Path)) => {
                        let message = REFUSED.to_string();
                        shared = config.map(|name| (name, Err(message.clone())));
                        Err(TreeHuggerError::Io { path: path.clone(), source: std::io::Error::other(message) })
                    }
                    None if config.is_some() => {
                        count_inventory_source_read();
                        match observed_read(observer, &path) {
                            Ok(bytes) => {
                                shared = config.map(|name| (name, Ok(bytes.clone())));
                                SourceFile::from_historical_bytes(path.clone(), bytes, None, live_cargo_manifest)
                            }
                            Err(error) => {
                                shared = config.map(|name| (name, Err(error.to_string())));
                                Err(TreeHuggerError::Io { path: path.clone(), source: error })
                            }
                        }
                    }
                    None => {
                        count_inventory_source_read();
                        match observer {
                            None => SourceFile::read(&path),
                            Some(_) => match observed_read(observer, &path) {
                                Ok(bytes) => SourceFile::from_historical_bytes(path.clone(), bytes, None, live_cargo_manifest),
                                Err(error) => Err(TreeHuggerError::Io { path: path.clone(), source: error }),
                            },
                        }
                    }
                };
                let file = match source {
                    Ok(source) => Ok(InventoryFile { path, source }),
                    Err(error) => Err(InaccessibleSource { path, message: error.to_string() }),
                };
                (file, shared)
            })
            .collect();
        let mut files = Vec::new();
        let mut inaccessible = Vec::new();
        let mut supplied = BTreeMap::new();
        for (outcome, shared) in outcomes {
            match outcome {
                Ok(file) => files.push(file),
                Err(error) => inaccessible.push(error),
            }
            supplied.extend(shared);
        }
        if let Some(observer) = observer {
            for name in CONFIG_FILES {
                if supplied.contains_key(name) {
                    continue;
                }
                let path = root.join(name);
                if !observer.admit(&path, LocalProbe::Path) {
                    supplied.insert(name, Err(REFUSED.to_string()));
                    continue;
                }
                match observed_read(Some(observer), &path) {
                    Ok(bytes) => {
                        count_inventory_source_read();
                        supplied.insert(name, Ok(bytes));
                    }
                    // Absent (or not a file): left to the live reader, which
                    // finds nothing either.
                    Err(error) if matches!(error.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::IsADirectory) => {}
                    Err(error) => {
                        supplied.insert(name, Err(error.to_string()));
                    }
                }
            }
        }
        let mut config = PackageConfig::read_live_with(&scope.root, supplied);
        if let Some(manifest) = config.get("Cargo.toml") {
            match live_cargo_target_paths(root, &mut boundaries) {
                Ok(paths) => config.cargo_target_paths = paths,
                Err(error) => config.unreadable.push(ConfigLimit {
                    path: manifest.path.clone(),
                    pointer: String::new(),
                    location: None,
                    reason: format!("cannot inspect conventional Cargo targets: {error}"),
                }),
            }
        }
        Ok(Self { scope, files, inaccessible, config })
    }

    /// The scope as the pinned base tree holds it: every regular file under
    /// the scope root that the scanner's rules admit (by the base's ignore
    /// files), outside directories that held another package manifest or a
    /// submodule in the base, read from the tree, with the base's
    /// configuration files. Paths join the checkout root, as compared base
    /// paths do. A source blob in `captured` (by that path; for example the
    /// base sides a comparison read) is taken instead of being read again.
    ///
    /// ## Errors
    ///
    /// A tree walk, ignore-rule or object read failure. A base source that is
    /// not UTF-8 is [`Self::inaccessible`].
    pub fn capture_base(
        scope: PackageScope,
        tree: &BaseTree,
        mut captured: HashMap<PathBuf, Vec<u8>>,
    ) -> Result<Self, ChangeRequestError> {
        count_base_inventory_walk();
        let snapshot = tree.snapshot();
        let relative = scope.root.strip_prefix(tree.root()).unwrap_or(Path::new(""));
        let prefix = git_path_of(relative)?;
        let entries = snapshot.entries_under(prefix.as_ref()).map_err(|error| ChangeRequestError::BaseRead {
            path: relative.display().to_string(),
            source: Box::new(error),
        })?;
        let native = |entry: &GitPath| entry.to_native_path().ok().map(|path| tree.root().join(path));
        // Directories below the root that start another package or checkout.
        let mut boundaries: Vec<PathBuf> = Vec::new();
        let mut has_cargo = false;
        for entry in &entries {
            let Some(path) = native(&entry.path) else { continue };
            let Some(dir) = path.parent() else { continue };
            let names_manifest = path.file_name().is_some_and(|name| MANIFESTS.iter().any(|manifest| name == *manifest));
            has_cargo |= dir == scope.root && path.file_name().is_some_and(|name| name == "Cargo.toml")
                && matches!(entry.kind, CommittedEntryKind::File { .. });
            if matches!(entry.kind, CommittedEntryKind::Submodule) {
                boundaries.push(path.clone());
            } else if names_manifest && dir != scope.root {
                boundaries.push(dir.to_path_buf());
            }
        }
        let selection = SourceSelection { root: scope.root.clone(), ..SourceSelection::default() };
        let mut ignores = HistoricalIgnores::capture(tree.root(), tree.common_dir(), &scope.root)?;
        let mut files = Vec::new();
        let mut inaccessible = Vec::new();
        let mut config = PackageConfig::default();
        for entry in entries {
            if !matches!(entry.kind, CommittedEntryKind::File { .. }) {
                continue;
            }
            let Some(path) = native(&entry.path) else { continue };
            if boundaries.iter().any(|boundary| path.starts_with(boundary)) {
                continue;
            }
            if has_cargo && path.strip_prefix(&scope.root).is_ok_and(cargo_target_path) {
                config.cargo_target_paths.push(path.clone());
            }
            let config_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .filter(|name| path.parent() == Some(scope.root.as_path()) && CONFIG_FILES.contains(name));
            let admitted = selection.admits_deleted(&entry.path, snapshot, &mut ignores)?;
            if config_name.is_none() && !admitted {
                continue;
            }
            let bytes = match captured.remove(&path) {
                Some(bytes) => bytes,
                None => {
                    count_base_source_read();
                    match snapshot.read_git_path(&entry.path).map_err(|error| ChangeRequestError::BaseRead {
                        path: entry.path.escaped(),
                        source: Box::new(error),
                    })? {
                        CommittedEntry::Blob { bytes, .. } => bytes,
                        _ => continue,
                    }
                }
            };
            if let Some(name) = config_name {
                config.files.insert(name.to_string(), ConfigFile { path: path.clone(), bytes: bytes.clone() });
            }
            if !admitted {
                continue;
            }
            match historical_source(Some(tree), path.clone(), bytes, None)? {
                Ok(source) => files.push(InventoryFile { path, source }),
                Err(error) => inaccessible.push(InaccessibleSource { path, message: error.to_string() }),
            }
        }
        capture_base_go_work(&scope.root, tree, &mut config)?;
        config.capture_cargo_workspace::<ChangeRequestError>(&scope.root, Some(tree.root()), |path, _| {
            let Ok(relative) = path.strip_prefix(tree.root()) else { return Ok(None) };
            let Some(git_path) = git_path_of(relative)? else { return Ok(None) };
            let entry = snapshot.read_git_path(&git_path).map_err(|error| ChangeRequestError::BaseRead {
                path: git_path.escaped(),
                source: Box::new(error),
            })?;
            match entry {
                CommittedEntry::Absent => Ok(None),
                CommittedEntry::Blob { bytes, .. } => {
                    count_base_source_read();
                    Ok(Some(Ok(bytes)))
                }
                _ => Ok(Some(Err(ConfigLimit {
                    path: path.to_path_buf(),
                    pointer: String::new(),
                    location: None,
                    reason: "is not a regular file in the base tree".to_string(),
                }))),
            }
        })?;
        files.sort_by(|left, right| left.path.cmp(&right.path));
        Ok(Self { scope, files, inaccessible, config })
    }

    /// The Rust sources of a committed package with its `Cargo.toml` and the
    /// workspace manifest an inherited edition comes from, read from its view
    /// and nowhere else.
    pub(crate) fn capture_committed(package: &CommittedPackage<'_>) -> Self {
        let mut config = PackageConfig::default();
        let manifest = package.root.join(CARGO);
        let has_manifest = package.packages.contains(&package.root);
        if has_manifest {
            match package.read_listed(&package.repository_path(&manifest).unwrap_or_default()) {
                Ok(bytes) => {
                    config.files.insert(CARGO.to_string(), ConfigFile { path: manifest.clone(), bytes });
                }
                Err(error) => config.unreadable.push(unreadable(manifest.clone(), &error)),
            }
        }
        let Ok(()) = config.capture_cargo_workspace(&package.root, Some(&package.repository), |path, _| {
            let read = package.repository_path(path).map_or(Ok(None), |path| package.view.read(&path));
            Ok::<_, std::convert::Infallible>(match read {
                Ok(bytes) => bytes.map(Ok),
                Err(error) => Some(Err(unreadable(path.to_path_buf(), &error))),
            })
        });
        let sources: Vec<(&PathBuf, &String)> = package.sources.iter().collect();
        let read: Vec<Result<InventoryFile, InaccessibleSource>> = sources
            .into_par_iter()
            .map(|(placed, path)| {
                let source = package.read_listed(path).and_then(|bytes| {
                    SourceFile::from_historical_bytes(placed.clone(), bytes, None, |dir| package.packages.contains(dir))
                        .map_err(|error| error.to_string())
                });
                match source {
                    Ok(source) => Ok(InventoryFile { path: placed.clone(), source }),
                    Err(message) => Err(InaccessibleSource { path: placed.clone(), message }),
                }
            })
            .collect();
        let mut files = Vec::new();
        let mut inaccessible = Vec::new();
        for outcome in read {
            match outcome {
                Ok(file) => files.push(file),
                Err(error) => inaccessible.push(error),
            }
        }
        inaccessible.extend(package.unplaceable.iter().map(|path| InaccessibleSource {
            // A name of its own: joining the real one could leave the root.
            path: package.root.join(path.replace(['\\', ':', '/'], "_")),
            message: UNPLACEABLE.to_string(),
        }));
        let scope = PackageScope {
            kind: ScopeKind::Package,
            root: package.root.clone(),
            name: None,
            manifest: has_manifest.then_some(manifest),
        };
        Self { scope, files, inaccessible, config }
    }
}

/// One committed side of a package, placed under a repository root that no
/// disk holds. Which files it has is decided from the view's paths alone:
/// every Rust source below the package directory and outside nested packages,
/// with no ignore rule applied.
pub(crate) struct CommittedPackage<'a> {
    view: &'a dyn SnapshotView,
    /// The stand-in for the repository root.
    repository: PathBuf,
    root: PathBuf,
    /// Repository-relative path of each source, by its place under the root.
    sources: BTreeMap<PathBuf, String>,
    /// Sources whose names some host cannot spell as one path.
    unplaceable: Vec<String>,
    /// Directories holding a `Cargo.toml`.
    packages: HashSet<PathBuf>,
}

impl<'a> CommittedPackage<'a> {
    pub(crate) fn new(view: &'a dyn SnapshotView, repository: &Path, directory: &str) -> Self {
        let place = |path: &str| {
            let mut placed = repository.to_path_buf();
            placed.extend(path.split('/').filter(|part| !part.is_empty()));
            placed
        };
        let root = place(directory);
        let files = view.files_under(directory);
        let mut nested: HashSet<&str> = HashSet::new();
        let mut packages = HashSet::new();
        for path in &files {
            let (parent, name) = path.rsplit_once('/').unwrap_or(("", path));
            if name == "Cargo.toml" {
                packages.insert(place(parent));
            }
            if parent != directory && MANIFESTS.contains(&name) {
                nested.insert(parent);
            }
        }
        let mut sources = BTreeMap::new();
        let mut unplaceable = Vec::new();
        for path in &files {
            let in_nested = path.match_indices('/').any(|(at, _)| nested.contains(&path[..at]));
            if in_nested || ProgrammingLanguage::from_path(Path::new(path)) != Some(ProgrammingLanguage::Rust) {
                continue;
            }
            // Refused on every host, so a report never depends on which one
            // produced it: Windows reads both characters as path syntax.
            if path.contains(['\\', ':']) {
                unplaceable.push(path.clone());
            } else {
                sources.insert(place(path), path.clone());
            }
        }
        Self { view, repository: repository.to_path_buf(), root, sources, unplaceable, packages }
    }

    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    pub(crate) fn packages(&self) -> &HashSet<PathBuf> {
        &self.packages
    }

    /// The package's sources by their places, with their repository-relative
    /// paths.
    pub(crate) fn sources(&self) -> &BTreeMap<PathBuf, String> {
        &self.sources
    }

    pub(crate) fn unplaceable(&self) -> &[String] {
        &self.unplaceable
    }

    /// The bytes of a file the view listed; a file it then does not have is
    /// a failure, never an absence.
    pub(crate) fn read_listed(&self, path: &str) -> Result<Vec<u8>, String> {
        self.view.read(path)?.ok_or_else(|| "is listed but could not be found".to_string())
    }

    /// The repository-relative path of `placed`.
    pub(crate) fn repository_path(&self, placed: &Path) -> Option<String> {
        let relative = placed.strip_prefix(&self.repository).ok()?;
        Some(relative.iter().map(|part| part.to_string_lossy()).collect::<Vec<_>>().join("/"))
    }
}

/// The nearest base [`GO_WORK`] above `root`, up to the checkout root, when
/// the root has none: the base side of [`PackageConfig::read_live`]'s
/// upward search.
fn capture_base_go_work(root: &Path, tree: &BaseTree, config: &mut PackageConfig) -> Result<(), ChangeRequestError> {
    if config.files.contains_key(GO_WORK) {
        return Ok(());
    }
    let snapshot = tree.snapshot();
    for dir in root.ancestors().skip(1) {
        let Ok(relative) = dir.strip_prefix(tree.root()) else { break };
        let relative = relative.join(GO_WORK);
        let Some(git_path) = git_path_of(&relative)? else { break };
        let entry = snapshot.read_git_path(&git_path).map_err(|error| ChangeRequestError::BaseRead {
            path: git_path.escaped(),
            source: Box::new(error),
        })?;
        let path = tree.root().join(&relative);
        match entry {
            CommittedEntry::Absent | CommittedEntry::Directory => continue,
            CommittedEntry::Blob { bytes, .. } => {
                count_base_source_read();
                config.files.insert(GO_WORK.to_string(), ConfigFile { path, bytes });
            }
            _ => config.unreadable.push(ConfigLimit {
                path,
                pointer: String::new(),
                location: None,
                reason: "is not a regular file in the base tree".to_string(),
            }),
        }
        break;
    }
    Ok(())
}

/// `relative` (checkout-relative) as a Git path; `None` for the root.
fn git_path_of(relative: &Path) -> Result<Option<GitPath>, ChangeRequestError> {
    if relative.as_os_str().is_empty() {
        return Ok(None);
    }
    let text: Vec<String> = relative.iter().map(|part| part.to_string_lossy().into_owned()).collect();
    GitPath::new(text.join("/").into_bytes()).map(Some).map_err(|error| ChangeRequestError::BaseRead {
        path: relative.display().to_string(),
        source: Box::new(error),
    })
}
