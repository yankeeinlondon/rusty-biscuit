use crate::performance;
use crate::performance::counters;
use crate::request::RepoRequest;
use crate::{Result, SniffError};
use biscuit_file::serde_yaml_ng;
use biscuit_file::toml_crate;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use tracing::debug;

use crate::filesystem::file_types::{
    FileAssociation, FileInventory, FrameworkAccumulator, FrameworkKind, LanguageAccumulator,
    ProgrammingLanguage, accumulate_language_classification, build_association_breakdown,
    build_language_summary, is_command_runner_filename,
};

use super::cargo::{
    cargo_dependencies_from_value, cargo_features_from_value, cargo_package_name,
    cargo_package_version_with_root, detect_cargo_workspace,
};
use super::dotnet::{detect_dotnet_solution, root_has_solution_file};
use super::go::{
    detect_go_workspace, go_mod_dependencies_from_content, go_module_name_from_content,
};
use super::gradle::detect_gradle_workspace;
use super::lockfile::cargo::CargoLock;
use super::lockfile::sources::Format;
use super::lockfile::{
    LockfileFailure, LockfilePresence, LockfileStatus, ParsedLockfile, observe_layer_lockfile,
    observe_standalone_lockfiles,
};
use super::manifest_index::{
    CargoLockVersions, ManifestIndex, discover_seeds_from_index,
    discover_seeds_with_optional_index as mi_discover_seeds_with_optional_index,
};
use super::jsonc;
use super::maven::detect_maven_workspace;
use super::nested::discover_nested_workspace_outcomes;
use super::npm::{
    RushJson, detect_bun_workspace, detect_npm_workspace, detect_pnpm_workspace,
    detect_rush_workspace, detect_yarn_workspace, npm_package_name, npm_package_version,
    package_json_dependencies_from_value, package_json_workspace_patterns_from_value,
    pnpm_workspace_patterns_from_value, resolve_js_package_manager,
};
use super::nx_turbo::{detect_lerna, detect_nx, detect_turborepo, parse_lerna_workspace_patterns};
use super::ownership::PackageOwnershipIndex;
use super::polyglot::{detect_bazel_workspace, detect_buck2_workspace, detect_pants_workspace};
use super::python::{
    parse_requirements_txt_dependencies, pyproject_dependencies_from_value, pyproject_package_name,
    pyproject_package_version,
};
use super::seed::{PackageSeed, merge_seeds, normalized_key};
use super::standard::{MonorepoLayer, MonorepoStandard, PackageProvenance, resolve_acting_binary};
pub(crate) use super::topology::DetectorOutcome;
use super::topology::{build_detected_standards, build_monorepo_layers, layers_imply_monorepo};
use super::types::{Package, PackageEcosystem, PackageFiles, PackageNameSource, PackageScanResult, RepoInfo};
use super::uv::detect_uv_workspace;

/// Borrowed, request-scoped evidence from one shared observation walk.
///
/// ## Notes
///
/// Every field is what some detector would otherwise re-enumerate the tree to
/// learn. A `None` field means "not observed", never "observed and empty", so a
/// detector falls back to its own walk rather than silently reporting nothing.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct RepoEvidence<'a> {
    pub(crate) manifest_index: Option<&'a ManifestIndex>,
    /// Directories holding a package manifest, exactly as observed.
    ///
    /// Deliberately unfiltered where [`RepoEvidence::manifest_index`] is not:
    /// membership globs resolve a boundary by marker presence alone and have
    /// never applied the index's generated/fixture exclusions.
    pub(crate) manifest_dirs: Option<&'a [PathBuf]>,
    /// Where the observation walk failed to read an entry; see
    /// `FilesystemSystemView::manifest_walk_errors`.
    pub(crate) manifest_walk_errors: Option<&'a [PathBuf]>,
    pub(crate) nested_markers: Option<&'a [PathBuf]>,
    pub(crate) inventory: Option<&'a FileInventory>,
}

impl<'a> RepoEvidence<'a> {
    /// Borrow every evidence kind a view collected.
    ///
    /// The only constructor from a walk, so evidence and the root it was
    /// observed from cannot drift apart at a call site.
    pub(crate) fn from_view(
        view: &'a crate::filesystem::system_view::FilesystemSystemView,
    ) -> Self {
        Self {
            manifest_index: view.manifest_index.as_ref(),
            manifest_dirs: view.manifest_dirs.as_deref(),
            manifest_walk_errors: view.manifest_walk_errors.as_deref(),
            nested_markers: view.nested_markers.as_deref(),
            inventory: view.inventory.as_ref(),
        }
    }

    /// Evidence with the manifest index replaced.
    ///
    /// Used only by the lazy index build, which runs after the nested walk has
    /// already established that a nested-only topology exists.
    fn with_manifest_index(self, manifest_index: Option<&'a ManifestIndex>) -> Self {
        Self {
            manifest_index,
            ..self
        }
    }
}

/// Detect a repository at `root`, observing the tree once when full evidence is
/// required.
///
/// ## Notes
///
/// The `has_workspace_marker` gate is what keeps a full `detect_repo` over a
/// large non-repository directory — a system temp dir — from enumerating
/// unrelated subtrees. Without a root marker every root-level detector returns
/// `None`, so the observation index would be built and discarded. Nested
/// discovery below still walks for markers deeper in the tree in that case.
pub(crate) fn detect_repo_inner(
    root: &Path,
    structure_only: bool,
) -> Result<(Option<RepoInfo>, Option<FileInventory>)> {
    let request = if structure_only {
        RepoRequest::structure()
    } else {
        RepoRequest::full()
    };
    detect_repo_inner_with_request(root, &request)
}

/// Detect a repository using the complete repository request.
pub(crate) fn detect_repo_inner_with_request(
    root: &Path,
    request: &RepoRequest,
) -> Result<(Option<RepoInfo>, Option<FileInventory>)> {
    // Structure-only detection consumes no manifest index, inventory, or docs,
    // so observing the tree for them would classify every file for evidence it
    // discards. It uses the nested walk's smaller evidence set instead.
    if request.structure_only || !has_workspace_marker(root) {
        return detect_repo_inner_with_shared_request(root, request, RepoEvidence::default());
    }

    let view = crate::filesystem::system_view::build_filesystem_system_view(
        root,
        crate::filesystem::system_view::SharedWalkOptions::full_repo(),
    );
    detect_repo_inner_with_shared_request(root, request, RepoEvidence::from_view(&view))
}

/// Synthesize a single-package, non-monorepo [`RepoInfo`] from the manifest at
/// `root`, or `None` when `root` declares no recognizable package.
///
/// [`detect_repo_inner_with_shared`] returns `None` for an ordinary
/// single-package project — a root `Cargo.toml`, `package.json`,
/// `pyproject.toml`, `requirements.txt`, `go.mod`, or `composer.json` that
/// declares no workspace members — because every workspace detector requires
/// a membership marker. A degenerate workspace manifest therefore also
/// becomes one root package. The package-manager, dependency,
/// and aggregate reporting paths still need that root package's facts, so this
/// builds the one-package catalog they consume.
pub(crate) fn synthesize_root_package_repo(root: &Path) -> Option<RepoInfo> {
    synthesize_root_package_repo_with_request(root, &RepoRequest::structure())
}

/// Synthesize a root-package repository using focused package details.
pub(crate) fn synthesize_root_package_repo_with_request(
    root: &Path,
    request: &RepoRequest,
) -> Option<RepoInfo> {
    let manifests = ManifestStore::default();
    synthesize_root_package_repo_with_store(root, request, &manifests)
}

/// Synthesize a standalone package while reusing the current detection's
/// manifest store.
fn synthesize_root_package_repo_with_store(
    root: &Path,
    request: &RepoRequest,
    manifests: &ManifestStore,
) -> Option<RepoInfo> {
    let composer_json = root.join("composer.json");
    let ecosystem = detect_package_ecosystem(root);
    // A PHP-only root has no `PackageEcosystem` of its own, but it is still
    // the one package whose `composer.lock` ruling R2 reports.
    if ecosystem == PackageEcosystem::Unknown && !probe_exists(&composer_json) {
        return None;
    }
    let lock_versions = if request.wants_dependencies() {
        manifests.cargo_lock(&root.join("Cargo.lock"))
    } else {
        None
    };
    let mut package = create_package_with_request(
        root,
        root,
        MonorepoStandard::Unknown,
        PackageProvenance::ManifestScan,
        lock_versions.as_deref().map(|lock| &lock.versions),
        request,
        manifests,
    );
    // `composer.json` is read only when no other root manifest exists to
    // name the package.
    if ecosystem == PackageEcosystem::Unknown
        && let Some(name) = manifests
            .raw_text(&composer_json)
            .and_then(|content| composer_package_name(&content))
            .filter(|name| !name.trim().is_empty())
    {
        package.name = name;
        package.name_source = PackageNameSource::Manifest;
    }
    let standalone_lockfiles = observe_standalone_lockfiles(
        root,
        [],
        request.wants_lockfile_provenance(),
        manifests,
    );
    Some(RepoInfo {
        is_monorepo: false,
        root: root.to_path_buf(),
        packages: Some(vec![package]),
        standalone_lockfiles,
        ..RepoInfo::default()
    })
}

/// The `name` of a `composer.json`, absent when the document is not valid
/// JSON or declares none (a root project need not).
fn composer_package_name(content: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(content)
        .ok()?
        .get("name")?
        .as_str()
        .map(String::from)
}

/// Request-scoped store for manifest outcomes, lockfiles, and root configuration.
///
/// Paths are normalized as native [`PathBuf`] keys. Cached values use [`Rc`]
/// because detection is single-threaded and callers must retain a parsed value
/// while asking the store for another input (notably a member and its owning
/// workspace manifest). Parse failures are cached with enough information to
/// replay the original error class and message to required callers.
#[derive(Default)]
pub(crate) struct ManifestStore {
    cargo: RefCell<HashMap<PathBuf, Option<Rc<toml_crate::Value>>>>,
    npm: RefCell<HashMap<PathBuf, ManifestOutcome<serde_json::Value>>>,
    pyproject: RefCell<HashMap<PathBuf, ManifestOutcome<toml_crate::Value>>>,
    pnpm_workspace: RefCell<HashMap<PathBuf, ManifestOutcome<serde_yaml_ng::Value>>>,
    rush_json: RefCell<HashMap<PathBuf, ManifestOutcome<RushJson>>>,
    go_mod: RefCell<HashMap<PathBuf, Option<Rc<String>>>>,
    raw_text: RefCell<HashMap<PathBuf, Option<Rc<String>>>>,
    /// Keyed by the lexical [`normalize_path`], so a probe pays no hidden
    /// `canonicalize`.
    lockfile_presence: RefCell<HashMap<PathBuf, LockfilePresence>>,
    lockfiles: RefCell<HashMap<PathBuf, LockfileOutcome<ParsedLockfile>>>,
    cargo_locks: RefCell<HashMap<PathBuf, LockfileOutcome<CargoLock>>>,
    root_configs: RefCell<HashMap<PathBuf, bool>>,
}

type ManifestOutcome<T> = std::result::Result<Rc<T>, ManifestFailure>;
type LockfileOutcome<T> = std::result::Result<Rc<T>, LockfileFailure>;

#[derive(Clone, Debug)]
enum ManifestFailure {
    Io {
        kind: std::io::ErrorKind,
        raw_os_error: Option<i32>,
        message: String,
    },
    Parse(String),
}

impl ManifestFailure {
    fn from_io(error: std::io::Error) -> Self {
        Self::Io {
            kind: error.kind(),
            raw_os_error: error.raw_os_error(),
            message: error.to_string(),
        }
    }

    fn to_sniff_error(&self) -> SniffError {
        match self {
            Self::Io {
                kind,
                raw_os_error,
                message,
            } => {
                let error = raw_os_error.map_or_else(
                    || std::io::Error::new(*kind, message.clone()),
                    std::io::Error::from_raw_os_error,
                );
                SniffError::Io(error)
            }
            Self::Parse(message) => SniffError::SystemInfo {
                domain: "repo",
                message: message.clone(),
            },
        }
    }
}

impl ManifestStore {
    pub(crate) fn cargo(&self, path: &Path) -> Option<Rc<toml_crate::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.cargo.borrow().get(&key) {
            return cached.clone();
        }
        let parsed = read_counted_manifest(path)
            .and_then(|content| toml_crate::from_str(&content).ok())
            .map(Rc::new);
        self.cargo.borrow_mut().insert(key, parsed.clone());
        parsed
    }

    /// Parse a required Cargo manifest while preserving detector error
    /// propagation. Successful parses populate the same cache used by package
    /// identity and workspace-inheritance resolution.
    pub(crate) fn required_cargo(&self, path: &Path) -> Result<Rc<toml_crate::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.cargo.borrow().get(&key) {
            return cached.clone().ok_or_else(|| crate::SniffError::SystemInfo {
                domain: "repo",
                message: format!("could not parse {}", path.display()),
            });
        }

        performance::increment_counter(counters::FS_FILE_OPENS, 1);
        let content = std::fs::read_to_string(path)?;
        performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
        performance::increment_counter(counters::REPO_MANIFEST_PARSES, 1);
        let parsed = Rc::new(toml_crate::from_str(&content).map_err(|error| {
            crate::SniffError::SystemInfo {
                domain: "repo",
                message: error.to_string(),
            }
        })?);
        self.cargo
            .borrow_mut()
            .insert(key, Some(Rc::clone(&parsed)));
        Ok(parsed)
    }

    pub(crate) fn npm(&self, path: &Path) -> Option<Rc<serde_json::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.npm.borrow().get(&key) {
            return cached.clone().ok();
        }
        let parsed = read_counted_parsed_manifest(path, |content| {
            serde_json::from_str::<serde_json::Value>(content)
        });
        self.npm.borrow_mut().insert(key, parsed.clone());
        parsed.ok()
    }

    /// Parse a required Node manifest while preserving detector error
    /// propagation. Both parsed values and failures populate the same cache
    /// used by package identity and dependency resolution.
    pub(crate) fn required_npm(&self, path: &Path) -> Result<Rc<serde_json::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.npm.borrow().get(&key) {
            return cached.clone().map_err(|error| error.to_sniff_error());
        }

        let parsed = read_counted_parsed_manifest(path, |content| {
            serde_json::from_str::<serde_json::Value>(content)
        });
        self.npm.borrow_mut().insert(key, parsed.clone());
        parsed.map_err(|error| error.to_sniff_error())
    }

    /// Parse a Node manifest that is only a candidate workspace root, sharing
    /// the cache with [`Self::npm`] and [`Self::required_npm`].
    ///
    /// ## Returns
    ///
    /// `Ok(None)` when the file is not valid JSON: it cannot declare a
    /// workspace, and if it is a workspace member, lockfile corroboration
    /// reports that member as incomplete discovery (ruling R10).
    ///
    /// ## Errors
    ///
    /// The read error, so an unreadable manifest still fails detection.
    pub(crate) fn npm_unless_malformed(
        &self,
        path: &Path,
    ) -> Result<Option<Rc<serde_json::Value>>> {
        let key = normalized_key(path);
        let cached = self.npm.borrow().get(&key).cloned();
        let outcome = cached.unwrap_or_else(|| {
            let parsed = read_counted_parsed_manifest(path, |content| {
                serde_json::from_str::<serde_json::Value>(content)
            });
            self.npm.borrow_mut().insert(key, parsed.clone());
            parsed
        });
        match outcome {
            Ok(parsed) => Ok(Some(parsed)),
            Err(ManifestFailure::Parse(message)) => {
                debug!(path = %path.display(), %message, "package.json is not valid JSON");
                Ok(None)
            }
            Err(failure) => Err(failure.to_sniff_error()),
        }
    }

    pub(crate) fn pyproject(&self, path: &Path) -> Option<Rc<toml_crate::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.pyproject.borrow().get(&key) {
            return cached.clone().ok();
        }
        let parsed = read_counted_parsed_manifest(path, |content| {
            toml_crate::from_str::<toml_crate::Value>(content)
        });
        self.pyproject.borrow_mut().insert(key, parsed.clone());
        parsed.ok()
    }

    /// Parse a required `pyproject.toml` while preserving detector error
    /// propagation. Both parsed values and failures populate the same cache
    /// used by package identity and dependency resolution.
    pub(crate) fn required_pyproject(&self, path: &Path) -> Result<Rc<toml_crate::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.pyproject.borrow().get(&key) {
            return cached.clone().map_err(|error| error.to_sniff_error());
        }

        let parsed = read_counted_parsed_manifest(path, |content| {
            toml_crate::from_str::<toml_crate::Value>(content)
        });
        self.pyproject.borrow_mut().insert(key, parsed.clone());
        parsed.map_err(|error| error.to_sniff_error())
    }

    /// Parse a required `pnpm-workspace.yaml` while preserving detector error
    /// propagation. Both parsed values and failures populate the same cache
    /// used by every consumer of the declaration in the same detection.
    pub(crate) fn required_pnpm_workspace(&self, path: &Path) -> Result<Rc<serde_yaml_ng::Value>> {
        let key = normalized_key(path);
        if let Some(cached) = self.pnpm_workspace.borrow().get(&key) {
            return cached.clone().map_err(|error| error.to_sniff_error());
        }

        let parsed = read_counted_parsed_manifest(path, |content| {
            serde_yaml_ng::from_str::<serde_yaml_ng::Value>(content)
        });
        self.pnpm_workspace.borrow_mut().insert(key, parsed.clone());
        parsed.map_err(|error| error.to_sniff_error())
    }

    /// Parse `rush.json` (JSON with comments) once per request, for both the
    /// Rush detector and Rush lockfile corroboration.
    ///
    /// ## Returns
    ///
    /// `Ok(None)` when the file is not valid JSONC or does not have the
    /// expected shape, which the detector treats as "not a Rush repository".
    ///
    /// ## Errors
    ///
    /// The read error, so an unreadable `rush.json` still fails detection.
    pub(crate) fn rush_json(&self, path: &Path) -> Result<Option<Rc<RushJson>>> {
        let key = normalized_key(path);
        let cached = self.rush_json.borrow().get(&key).cloned();
        let outcome = cached.unwrap_or_else(|| {
            let parsed = read_counted_parsed_manifest(path, jsonc::from_str::<RushJson>);
            self.rush_json.borrow_mut().insert(key, parsed.clone());
            parsed
        });
        match outcome {
            Ok(parsed) => Ok(Some(parsed)),
            Err(ManifestFailure::Parse(message)) => {
                debug!(path = %path.display(), %message, "rush.json is not valid JSONC");
                Ok(None)
            }
            Err(failure) => Err(failure.to_sniff_error()),
        }
    }

    pub(crate) fn go_mod(&self, path: &Path) -> Option<Rc<String>> {
        let key = normalized_key(path);
        if let Some(cached) = self.go_mod.borrow().get(&key) {
            return cached.clone();
        }
        let content = read_counted_manifest(path).map(Rc::new);
        self.go_mod.borrow_mut().insert(key, content.clone());
        content
    }

    /// Generic raw-text cache for manifests that do not warrant a typed parser
    /// in the cache yet (composer.json, Gemfile, pom.xml, build.gradle,
    /// mix.exs, *.csproj, *.gemspec, requirements.txt). Used by test-runner
    /// repo detection to do substring searches over the declared dependency
    /// keys without re-reading the file per runner, and to name a PHP-only
    /// root package.
    pub(crate) fn raw_text(&self, path: &Path) -> Option<Rc<String>> {
        let key = normalized_key(path);
        if let Some(cached) = self.raw_text.borrow().get(&key) {
            return cached.clone();
        }
        let content = read_counted_manifest(path).map(Rc::new);
        self.raw_text.borrow_mut().insert(key, content.clone());
        content
    }

    /// Whether a lockfile exists, probed once per request.
    ///
    /// Every lockfile read in the store is gated on this answer, so an absent
    /// lockfile costs one metadata probe and no open.
    pub(crate) fn lockfile_presence(&self, path: &Path) -> LockfilePresence {
        let key = normalize_path(path);
        if let Some(cached) = self.lockfile_presence.borrow().get(&key) {
            return *cached;
        }
        performance::increment_counter(counters::REPO_LOCKFILE_PROBES, 1);
        performance::increment_counter(counters::FS_METADATA_PROBES, 1);
        let presence = super::lockfile::probe_presence(path);
        self.lockfile_presence.borrow_mut().insert(key, presence);
        presence
    }

    /// A lockfile's parsed corroboration view, read and parsed at most once
    /// per request. Failures are cached as well as successes.
    pub(crate) fn lockfile(&self, path: &Path, format: Format) -> LockfileOutcome<ParsedLockfile> {
        if format == Format::Cargo {
            let lock = self.cargo_lock_outcome(path)?;
            return lock.membership.clone().map_err(LockfileFailure::Parse);
        }
        self.gate_on_presence(path)?;
        let key = normalized_key(path);
        if let Some(cached) = self.lockfiles.borrow().get(&key) {
            return cached.clone();
        }
        let outcome = read_counted_lockfile(path)
            .map_err(|error| LockfileFailure::Read(error.kind()))
            .and_then(|content| {
                format
                    .parse(&content)
                    .map(Rc::new)
                    .map_err(LockfileFailure::Parse)
            });
        self.lockfiles.borrow_mut().insert(key, outcome.clone());
        outcome
    }

    /// The shared `Cargo.lock` parse for dependency-version enrichment, or
    /// `None` when the file is absent, unreadable, or not valid TOML.
    pub(crate) fn cargo_lock(&self, path: &Path) -> Option<Rc<CargoLock>> {
        self.cargo_lock_outcome(path).ok()
    }

    fn cargo_lock_outcome(&self, path: &Path) -> LockfileOutcome<CargoLock> {
        self.gate_on_presence(path)?;
        let key = normalized_key(path);
        if let Some(cached) = self.cargo_locks.borrow().get(&key) {
            return cached.clone();
        }
        let outcome = read_counted_lockfile(path)
            .map_err(|error| LockfileFailure::Read(error.kind()))
            .and_then(|content| {
                CargoLock::parse(&content)
                    .map(Rc::new)
                    .map_err(LockfileFailure::Parse)
            });
        self.cargo_locks.borrow_mut().insert(key, outcome.clone());
        outcome
    }

    fn gate_on_presence(&self, path: &Path) -> std::result::Result<(), LockfileFailure> {
        match self.lockfile_presence(path) {
            LockfilePresence::Present => Ok(()),
            LockfilePresence::Absent => Err(LockfileFailure::Absent),
            LockfilePresence::Failed(kind) => Err(LockfileFailure::Metadata(kind)),
        }
    }

    /// Observe one workspace-root test-runner configuration path once.
    pub(crate) fn root_config_exists(&self, path: &Path) -> bool {
        let key = normalized_key(path);
        if let Some(cached) = self.root_configs.borrow().get(&key) {
            return *cached;
        }
        performance::increment_counter(counters::REPO_ROOT_CONFIG_PROBES, 1);
        let exists = probe_exists(path);
        self.root_configs.borrow_mut().insert(key, exists);
        exists
    }
}

fn read_counted_parsed_manifest<T, E>(
    path: &Path,
    parse: impl FnOnce(&str) -> std::result::Result<T, E>,
) -> ManifestOutcome<T>
where
    E: std::fmt::Display,
{
    performance::increment_counter(counters::FS_FILE_OPENS, 1);
    let content = std::fs::read_to_string(path).map_err(ManifestFailure::from_io)?;
    performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
    performance::increment_counter(counters::REPO_MANIFEST_PARSES, 1);
    parse(&content)
        .map(Rc::new)
        .map_err(|error| ManifestFailure::Parse(error.to_string()))
}

/// Read a manifest and record the work against the repo and filesystem
/// counters.
///
/// Every [`ManifestStore`] manifest accessor funnels its miss path through here,
/// so the counters measure unique
/// manifests read rather than the far larger number of accessor calls. Counting
/// at the accessor call sites instead would multiply-count every manifest that
/// name, version, dependency, and test-runner resolution each ask for.
fn read_counted_manifest(path: &Path) -> Option<String> {
    performance::increment_counter(counters::FS_FILE_OPENS, 1);
    let content = std::fs::read_to_string(path).ok()?;
    performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
    performance::increment_counter(counters::REPO_MANIFEST_PARSES, 1);
    Some(content)
}

/// Read a configuration file that is not cached in the store, counting it as
/// a manifest read and parse (Rush's `pnpm-config.json` and
/// `subspaces.json`, ruling R8).
pub(crate) fn read_counted_config(path: &Path) -> std::io::Result<String> {
    performance::increment_counter(counters::FS_FILE_OPENS, 1);
    let content = std::fs::read_to_string(path)?;
    performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
    performance::increment_counter(counters::REPO_MANIFEST_PARSES, 1);
    Ok(content)
}

/// Read a lockfile the store has already probed as present, counting the
/// attempt before the open and the parse after a successful read.
fn read_counted_lockfile(path: &Path) -> std::io::Result<String> {
    performance::increment_counter(counters::REPO_LOCKFILE_READS, 1);
    performance::increment_counter(counters::FS_FILE_OPENS, 1);
    let content = std::fs::read_to_string(path)?;
    performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
    performance::increment_counter(counters::REPO_LOCKFILE_PARSES, 1);
    Ok(content)
}

/// Probe for a path's existence, recording one metadata probe.
///
/// Repo detection decides almost everything by marker-file presence, so these
/// probes are the dominant syscall class here and are counted rather than the
/// individual `exists` calls being left invisible.
pub(crate) fn probe_exists(path: &Path) -> bool {
    performance::increment_counter(counters::FS_METADATA_PROBES, 1);
    path.exists()
}

/// Probe whether a path is a directory, recording one metadata probe.
pub(crate) fn probe_is_dir(path: &Path) -> bool {
    performance::increment_counter(counters::FS_METADATA_PROBES, 1);
    path.is_dir()
}

/// Build context shared while constructing `Package` values.
///
/// Borrows the detection's manifest store and the owning workspace's optional
/// `Cargo.lock` projection while one package is built.
pub(crate) struct PackageBuildContext<'a> {
    pub(crate) manifests: &'a ManifestStore,
    pub(crate) lock_versions: Option<&'a CargoLockVersions>,
}

impl<'a> PackageBuildContext<'a> {
    pub(crate) fn new(
        manifests: &'a ManifestStore,
        lock_versions: Option<&'a CargoLockVersions>,
    ) -> Self {
        Self {
            manifests,
            lock_versions,
        }
    }
}

/// The fixed names of the files [`has_workspace_marker`] looks for.
pub(super) const WORKSPACE_MARKERS: [&str; 18] = [
    "Cargo.toml",          // cargo workspace
    "nx.json",             // nx
    "turbo.json",          // turborepo
    "pnpm-workspace.yaml", // pnpm workspaces
    "package.json",        // npm / yarn / bun workspaces
    "yarn.lock",           // yarn workspaces
    "lerna.json",          // lerna
    "pyproject.toml",      // uv workspace
    "go.work",             // go workspace
    "settings.gradle",     // gradle multi-project
    "settings.gradle.kts", // gradle multi-project (kotlin dsl)
    "pom.xml",             // maven multi-module
    "rush.json",           // rush stack
    "WORKSPACE",           // bazel
    "WORKSPACE.bazel",     // bazel
    "MODULE.bazel",        // bazel (bzlmod)
    "pants.toml",          // pants
    ".buckconfig",         // buck2
];

/// Returns `true` when `root` contains at least one file that could make a
/// workspace detector succeed.
///
/// Every detector in [`detect_repo_inner_with_shared`] short-circuits to
/// `None` unless its marker file is present directly in `root`. Checking these
/// names up front lets us avoid building the manifest index (a full recursive
/// walk) for directories that cannot possibly be a workspace root.
fn has_workspace_marker(root: &Path) -> bool {
    if WORKSPACE_MARKERS.iter().any(|name| probe_exists(&root.join(name))) {
        return true;
    }
    // .NET solution files have arbitrary names, so they are matched by extension
    // rather than by a fixed marker name.
    root_has_solution_file(root)
}

/// `evidence` carries whatever a shared observation walk already learned about
/// `root`'s tree. Absent fields fall back to a specialized walk.
#[cfg(test)]
pub(crate) fn detect_repo_inner_with_shared(
    root: &Path,
    structure_only: bool,
    evidence: RepoEvidence<'_>,
) -> Result<(Option<RepoInfo>, Option<FileInventory>)> {
    let request = if structure_only {
        RepoRequest::structure()
    } else {
        RepoRequest::full()
    };
    detect_repo_inner_with_shared_request(root, &request, evidence)
}

/// Detect a repository using shared observation evidence and focused detail
/// controls from `request`.
pub(crate) fn detect_repo_inner_with_shared_request(
    root: &Path,
    request: &RepoRequest,
    evidence: RepoEvidence<'_>,
) -> Result<(Option<RepoInfo>, Option<FileInventory>)> {
    let (repo, inventory, _) =
        detect_repo_inner_with_shared_request_and_ownership(root, request, evidence, false)?;
    Ok((repo, inventory))
}

/// Internal detection form that retains the request's package ownership index.
pub(crate) fn detect_repo_inner_with_shared_request_and_ownership(
    root: &Path,
    request: &RepoRequest,
    evidence: RepoEvidence<'_>,
    include_root_package: bool,
) -> Result<(
    Option<RepoInfo>,
    Option<FileInventory>,
    Option<PackageOwnershipIndex>,
)> {
    let manifests = ManifestStore::default();
    let mut seeds: Vec<PackageSeed> = Vec::new();
    let mut outcomes: Vec<DetectorOutcome> = Vec::new();

    collect_outcome(
        detect_cargo_workspace(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_nx(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_turborepo(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_pnpm_workspace(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_yarn_workspace(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_npm_workspace(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_lerna(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_bun_workspace(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(
        detect_uv_workspace(root, evidence, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcome(detect_go_workspace(root)?, &mut seeds, &mut outcomes);
    collect_outcome(detect_gradle_workspace(root)?, &mut seeds, &mut outcomes);
    collect_outcome(detect_maven_workspace(root)?, &mut seeds, &mut outcomes);
    collect_outcome(detect_dotnet_solution(root)?, &mut seeds, &mut outcomes);
    collect_outcome(
        detect_rush_workspace(root, &manifests)?,
        &mut seeds,
        &mut outcomes,
    );

    // Polyglot leaf-marker build systems contribute one outcome per workspace
    // root (Bazel segments nested `WORKSPACE` subtrees into their own layer).
    collect_outcomes(
        root,
        detect_bazel_workspace(root)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcomes(
        root,
        detect_pants_workspace(root)?,
        &mut seeds,
        &mut outcomes,
    );
    collect_outcomes(
        root,
        detect_buck2_workspace(root)?,
        &mut seeds,
        &mut outcomes,
    );

    // Root-manifest standards (pnpm, npm, Go, Gradle, Maven, ...) only fired
    // at the supplied root above. Walk the tree once for their marker files
    // and dispatch the matching detectors at each non-root candidate so the
    // topology is a real forest — e.g. a Cargo workspace at the root with a
    // pnpm workspace several directories down produces two layers, not one.
    //
    // `forbids_nested_roots` is computed up front because a `ForbidsNested`
    // standard (Cargo, uv) only blocks nested instances of itself — the
    // walker needs read access to the root outcomes while mutating the
    // shared outcomes list.
    let forbids_nested_roots: Vec<(PathBuf, MonorepoStandard)> = outcomes
        .iter()
        .filter(|o| {
            matches!(
                o.standard.spec().nesting_policy,
                super::standard::NestingPolicy::ForbidsNested
            )
        })
        .map(|o| (o.root.clone(), o.standard))
        .collect();
    discover_nested_workspace_outcomes(
        root,
        evidence,
        &forbids_nested_roots,
        &manifests,
        &mut seeds,
        &mut outcomes,
    )?;

    if outcomes.is_empty() {
        if include_root_package {
            let repo = synthesize_root_package_repo_with_store(root, request, &manifests);
            let ownership_index = repo.as_ref().and_then(|repo| {
                repo.packages
                    .as_deref()
                    .map(|packages| PackageOwnershipIndex::from_packages(root, packages))
            });
            return Ok((repo, None, ownership_index));
        }
        return Ok((None, None, None));
    }

    // Full-mode nested package enrichment requires the manifest index.
    // `detect_repo_inner` only observes the tree for a root that carries a
    // workspace marker, but nested discovery may still have produced outcomes
    // from markers deeper down (e.g. `web/pnpm-workspace.yaml` under an
    // otherwise bare root). Whether that topology exists is unknowable until
    // the nested walk has run, so the index is built lazily here rather than
    // speculatively above. Structure-only mode never consults it.
    let lazy_manifest_index = if !request.structure_only && evidence.manifest_index.is_none() {
        Some(ManifestIndex::build(root))
    } else {
        None
    };
    let evidence = match &lazy_manifest_index {
        Some(index) => evidence.with_manifest_index(Some(index)),
        None => evidence,
    };

    // Build the topology from membership-declaring detectors. `is_monorepo` is
    // now the honest predicate: at least one layer must resolve non-degenerately.
    let mut monorepo_layers = build_monorepo_layers(&outcomes, &manifests);
    let is_monorepo = layers_imply_monorepo(&monorepo_layers);
    let mut monorepo_standards =
        build_detected_standards(root, &outcomes, &monorepo_layers, is_monorepo);

    // Resolve the acting binary for every detected standard. A PATH-only index
    // is sufficient: wrapper scripts are checked directly against `root`.
    let executable_index = crate::executable_index::ExecutableIndex::build_path_only();
    for standard in &mut monorepo_standards {
        standard.binary =
            resolve_acting_binary(standard.standard, &standard.root, &executable_index);
    }

    // Every layer reports a lockfile observation. Presence is always probed;
    // a request that declines corroboration reads no lockfile content here
    // and keeps manifest-derived provenance.
    for layer in &mut monorepo_layers {
        let outcome = outcomes
            .iter()
            .find(|outcome| outcome.root == layer.root && outcome.standard == layer.authority);
        // An incomplete outcome is passed as no outcome: both leave the
        // manifest-side set unknown, so neither is ever compared.
        let complete = outcome
            .filter(|outcome| !outcome.incomplete)
            .map(|outcome| outcome.seeds.as_slice());
        layer.lockfile = observe_layer_lockfile(layer, complete, request, &manifests);
        if layer.lockfile.status == LockfileStatus::Match {
            layer.provenance = PackageProvenance::Lockfile;
            upgrade_owned_seed_provenance(layer, complete.unwrap_or_default(), &mut seeds);
        }
    }

    if !request.structure_only {
        // Full mode: pick up packages nested inside an already-discovered
        // member's subtree. The query also returns the searched member itself;
        // that occurrence merges away below rather than being enriched twice.
        let workspace_seeds = seeds.clone();
        let index = evidence
            .manifest_index
            .expect("full repo detection requires a manifest index");
        for seed in &workspace_seeds {
            seeds.extend(discover_seeds_from_index(
                &seed.path,
                root,
                MonorepoStandard::Unknown,
                PackageProvenance::ManifestScan,
                index,
            ));
        }
    }

    // Discovery is complete. Collapse duplicate boundaries *before* enrichment:
    // every seed surviving here is enriched exactly once (R5).
    let seeds = merge_seeds(seeds);
    let mut packages_and_keys: Vec<(Package, PathBuf)> = seeds
        .iter()
        .map(|seed| {
            let lock_versions = if request.wants_dependencies() {
                lock_versions_for_seed(seed, &manifests)
            } else {
                None
            };
            (
                create_package_from_seed(
                    seed,
                    lock_versions.as_deref().map(|lock| &lock.versions),
                    request,
                    &manifests,
                ),
                seed.key.clone(),
            )
        })
        .collect();
    packages_and_keys.sort_by(|(a, _), (b, _)| a.relative.cmp(&b.relative));
    let ownership_index = PackageOwnershipIndex::from_normalized_keys(
        normalized_key(root),
        packages_and_keys
            .iter()
            .enumerate()
            .map(|(index, (package, key))| (key.as_path(), Path::new(&package.relative), index)),
    );
    let mut packages: Vec<Package> = packages_and_keys
        .into_iter()
        .map(|(package, _)| package)
        .collect();

    let repo_inventory = if !request.structure_only {
        // Build shared repo-level file inventory once for all packages
        let inventory = evidence
            .inventory
            .cloned()
            .or_else(|| crate::filesystem::file_types::scan_file_inventory(root).ok());
        refresh_package_boundaries_with_index(
            &mut packages,
            inventory.as_ref(),
            Some(&ownership_index),
        );
        inventory
    } else {
        None
    };
    if request.wants_dependencies() {
        resolve_internal_deps(&mut packages);
    }
    let standalone_lockfiles = observe_standalone_lockfiles(
        root,
        packages.iter().map(|package| package.path.as_path()),
        request.wants_lockfile_provenance(),
        &manifests,
    );

    Ok((
        Some(RepoInfo {
            is_monorepo,
            root: root.to_path_buf(),
            dependencies: None,
            dev_dependencies: None,
            peer_dependencies: None,
            optional_dependencies: None,
            monorepo_standards,
            monorepo_layers,
            packages: Some(packages),
            standalone_lockfiles,
        }),
        repo_inventory,
        Some(ownership_index),
    ))
}

/// Fold a single detector outcome into the shared collections.
///
/// Only membership-authority outcomes contribute seeds to the canonical
/// `RepoInfo.packages` catalog. Orchestrator-only standards (Nx, Turborepo,
/// Lerna) are still recorded as outcomes so they appear in
/// `monorepo_standards` and as orchestrators on layers, but their packages do
/// not own entries in the flat catalog.
fn collect_outcome(
    outcome: Option<DetectorOutcome>,
    seeds: &mut Vec<PackageSeed>,
    outcomes: &mut Vec<DetectorOutcome>,
) {
    let Some(outcome) = outcome else {
        return;
    };
    if outcome.standard.defines_membership() {
        seeds.extend(outcome.seeds.clone());
    }
    outcomes.push(outcome);
}

/// Fold a multi-root detector's outcomes into the shared collections.
///
/// Leaf-marker detectors (Bazel/Pants/Buck2) may report more than one workspace
/// root, so they hand back a list of [`DetectorOutcome`]s. Each outcome's seeds
/// are layer-root-relative; before joining the flat seed list they are rebased
/// to repo-root-relative so `RepoInfo.packages` stays uniformly framed.
///
/// Like [`collect_outcome`], only membership-authority outcomes contribute
/// seeds; polyglot standards define membership and therefore keep theirs.
fn collect_outcomes(
    repo_root: &Path,
    detected: Vec<DetectorOutcome>,
    seeds: &mut Vec<PackageSeed>,
    outcomes: &mut Vec<DetectorOutcome>,
) {
    for outcome in detected {
        if outcome.standard.defines_membership() {
            let mut flat_seeds = outcome.seeds.clone();
            for seed in &mut flat_seeds {
                seed.rebase_to_root(repo_root);
            }
            seeds.extend(flat_seeds);
        }
        outcomes.push(outcome);
    }
}

/// Mark the seeds a lockfile-matched layer owns as [`PackageProvenance::Lockfile`].
///
/// Ownership is the layer's own detector outcome: the same boundary key,
/// standard, and owner root. A seed another layer resolved at the same
/// relative path, including a nested or overlapping layer of the same
/// standard, keeps its own provenance.
fn upgrade_owned_seed_provenance(
    layer: &MonorepoLayer,
    owned: &[PackageSeed],
    seeds: &mut [PackageSeed],
) {
    for seed in seeds.iter_mut() {
        let is_owned = seed.standard == layer.authority
            && owned
                .iter()
                .any(|owned| owned.key == seed.key && owned.owner_root == seed.owner_root);
        if is_owned {
            seed.provenance = PackageProvenance::Lockfile;
        }
    }
}

pub(crate) fn collect_default_workspace_patterns(
    root: &Path,
    manifests: &ManifestStore,
) -> Vec<String> {
    let mut patterns = Vec::new();

    if let Ok(Some(package_json_patterns)) = manifests
        .required_npm(&root.join("package.json"))
        .map(|parsed| package_json_workspace_patterns_from_value(&parsed))
    {
        patterns.extend(package_json_patterns.patterns);
    }

    if let Ok(pnpm_patterns) = manifests
        .required_pnpm_workspace(&root.join("pnpm-workspace.yaml"))
        .map(|parsed| pnpm_workspace_patterns_from_value(&parsed))
    {
        patterns.extend(pnpm_patterns.patterns);
    }

    if let Some(lerna_patterns) = parse_lerna_workspace_patterns(&root.join("lerna.json")) {
        patterns.extend(lerna_patterns);
    }

    dedupe_patterns(patterns)
}

// ============================================================================
// File categorization
// ============================================================================

/// Categorizes files in a package root directory into configuration, documentation,
/// editor config, and command runner files.
///
/// All paths are stored relative to the repo root for portability.
/// Only performs a shallow scan of the package root directory (no recursion).
fn detect_package_files(package_relative: &str, inventory: &FileInventory) -> PackageFiles {
    let mut files = PackageFiles::default();

    for classification in inventory.classifications.iter() {
        let repo_relative = package_relative_path(package_relative, &classification.path);
        let file_name = classification
            .path
            .file_name()
            .and_then(|value| value.to_str())
            .unwrap_or_default();

        if file_name == ".editorconfig" {
            files.editor_config = Some(repo_relative.clone());
            continue;
        }
        if is_command_runner_filename(file_name) {
            files.command_runner.push(repo_relative.clone());
            continue;
        }

        match classification.association {
            FileAssociation::Configuration => files.configuration.push(repo_relative),
            FileAssociation::Documentation => files.documentation.push(repo_relative),
            _ => {}
        }
    }

    files.configuration.sort();
    files.configuration.dedup();
    files.documentation.sort();
    files.documentation.dedup();
    files.command_runner.sort();
    files.command_runner.dedup();

    files
}

fn package_relative_path(package_relative: &str, path: &Path) -> PathBuf {
    if package_relative.is_empty() {
        path.to_path_buf()
    } else {
        PathBuf::from(package_relative).join(path)
    }
}

// ============================================================================
// Package name resolution
// ============================================================================

/// Read declared identity without confusing a fallback label with a manifest name.
fn resolve_package_name(
    ctx: &mut PackageBuildContext<'_>,
    path: &Path,
    root: &Path,
) -> (String, PackageNameSource) {
    let cargo_toml = path.join("Cargo.toml");
    if probe_exists(&cargo_toml)
        && let Some(name) = ctx
            .manifests
            .cargo(&cargo_toml)
            .as_deref()
            .and_then(cargo_package_name)
            .filter(|name| !name.trim().is_empty())
    {
        return (name, PackageNameSource::Manifest);
    }

    let package_json = path.join("package.json");
    if probe_exists(&package_json)
        && let Some(name) = ctx
            .manifests
            .npm(&package_json)
            .as_deref()
            .and_then(npm_package_name)
            .filter(|name| !name.trim().is_empty())
    {
        return (name, PackageNameSource::Manifest);
    }

    let pyproject_toml = path.join("pyproject.toml");
    if probe_exists(&pyproject_toml)
        && let Some(name) = ctx
            .manifests
            .pyproject(&pyproject_toml)
            .as_deref()
            .and_then(pyproject_package_name)
            .filter(|name| !name.trim().is_empty())
    {
        return (name, PackageNameSource::Manifest);
    }

    let go_mod = path.join("go.mod");
    if probe_exists(&go_mod)
        && let Some(name) = ctx
            .manifests
            .go_mod(&go_mod)
            .as_deref()
            .and_then(|content| go_module_name_from_content(content))
            .filter(|name| !name.trim().is_empty())
    {
        return (name, PackageNameSource::Manifest);
    }

    (make_relative_path(path, root), PackageNameSource::PathFallback)
}

/// Determines the package version based on manifests present in the package.
fn resolve_package_version(
    ctx: &mut PackageBuildContext<'_>,
    path: &Path,
    root: &Path,
) -> Option<String> {
    let cargo_toml = path.join("Cargo.toml");
    if probe_exists(&cargo_toml) {
        // Resolve `version.workspace = true` against the root manifest so the
        // package catalog reports inherited versions, matching what
        // `aggregate_versions` reports for `sniff repo version`. The source and
        // `inherited` flag are unused here; the catalog stores only the string.
        let parsed = ctx.manifests.cargo(&cargo_toml)?;
        let root_manifest = root.join("Cargo.toml");
        let root_parsed = ctx.manifests.cargo(&root_manifest);
        return cargo_package_version_with_root(
            &parsed,
            &cargo_toml,
            root,
            &root_manifest,
            root_parsed.as_deref(),
        )
        .map(|(version, _, _)| version);
    }

    let package_json = path.join("package.json");
    if probe_exists(&package_json) {
        if let Some(version) = ctx
            .manifests
            .npm(&package_json)
            .as_deref()
            .and_then(npm_package_version)
        {
            return Some(version);
        }
        if path != root {
            let root_package_json = root.join("package.json");
            if probe_exists(&root_package_json) {
                return ctx
                    .manifests
                    .npm(&root_package_json)
                    .as_deref()
                    .and_then(npm_package_version);
            }
        }
    }

    let pyproject_toml = path.join("pyproject.toml");
    if probe_exists(&pyproject_toml)
        && let Some(version) = ctx
            .manifests
            .pyproject(&pyproject_toml)
            .as_deref()
            .and_then(pyproject_package_version)
    {
        return Some(version);
    }

    None
}

// ============================================================================
// Internal dependency graph
// ============================================================================

/// Resolves internal dependencies between packages in a workspace.
///
/// Two-pass algorithm:
/// 1. Scan each package's dependency lists for names matching other package names → `depends_on`
/// 2. Invert the relationship → `used_by`
pub(crate) fn resolve_internal_deps(packages: &mut [Package]) {
    let package_names: HashSet<String> = packages.iter().map(|p| p.name.clone()).collect();

    // Pass 1: populate depends_on
    for pkg in packages.iter_mut() {
        let mut internal_deps = Vec::new();
        let mut seen = HashSet::new();
        for dep_list in [
            pkg.dependencies.as_ref(),
            pkg.dev_dependencies.as_ref(),
            pkg.peer_dependencies.as_ref(),
            pkg.optional_dependencies.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            for dep in dep_list {
                if package_names.contains(&dep.name)
                    && dep.name != pkg.name
                    && seen.insert(dep.name.as_str())
                {
                    internal_deps.push(dep.name.clone());
                }
            }
        }
        internal_deps.sort();
        pkg.depends_on = internal_deps;
    }

    // Pass 2: invert to populate used_by
    let mut used_by_map: HashMap<String, Vec<String>> = HashMap::new();
    for pkg in packages.iter() {
        for dep in &pkg.depends_on {
            used_by_map
                .entry(dep.clone())
                .or_default()
                .push(pkg.name.clone());
        }
    }

    for pkg in packages.iter_mut() {
        let mut used_by = used_by_map.remove(&pkg.name).unwrap_or_default();
        used_by.sort();
        pkg.used_by = used_by;
    }
}

// ============================================================================
// Helper functions
// ============================================================================

/// Creates a relative path string from root.
pub(crate) fn make_relative_path(path: &Path, root: &Path) -> String {
    path.strip_prefix(root)
        .ok()
        .and_then(|rel| rel.to_str())
        .map(|s| s.replace('\\', "/"))
        .unwrap_or_else(|| {
            path.file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default()
        })
}

/// Normalizes a path for deduplication without resolving syscalls.
///
/// Uses `std::fs::canonicalize` as a best-effort optimization, but falls back
/// to simple path cleanup when the filesystem call fails. This avoids
/// unnecessary syscalls during monorepo package merging where symlink
/// resolution is not strictly required.
pub(crate) fn canonicalize_path(path: &Path) -> PathBuf {
    performance::increment_counter(counters::FS_CANONICALIZATIONS, 1);
    std::fs::canonicalize(path).unwrap_or_else(|_| normalize_path(path))
}

/// Lightweight path normalization without filesystem access.
///
/// Cleans up `.` and `..` components and resolves relative paths against
/// the current working directory when needed.
pub(crate) fn normalize_path(path: &Path) -> PathBuf {
    if path.is_absolute() || path.has_root() {
        let mut normalized = PathBuf::new();
        for component in path.components() {
            match component {
                std::path::Component::Prefix(p) => normalized.push(p.as_os_str()),
                std::path::Component::RootDir => normalized.push("/"),
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    normalized.pop();
                }
                std::path::Component::Normal(name) => normalized.push(name),
            }
        }
        normalized
    } else {
        std::env::current_dir()
            .unwrap_or_default()
            .join(path)
            .components()
            .fold(PathBuf::new(), |mut acc, component| {
                match component {
                    std::path::Component::Prefix(p) => acc.push(p.as_os_str()),
                    std::path::Component::RootDir => acc.push("/"),
                    std::path::Component::CurDir => {}
                    std::path::Component::ParentDir => {
                        acc.pop();
                    }
                    std::path::Component::Normal(name) => acc.push(name),
                }
                acc
            })
    }
}

/// The package area of a package whose manifest directory is `relative`,
/// a path relative to the repository root.
///
/// The area is the directory path between the repo root and the package
/// directory, so `claudine/rendezvous/core` belongs to `claudine/rendezvous`.
/// Returns `""` when the package sits directly under the repo root; callers
/// that cannot use an empty name (the CI planner spells it `root`) map it
/// themselves. The CI planner derives every plan's area grouping through this
/// function, so a change here moves CI's area fan-out too.
pub fn package_area_from_manifest_dir(relative: &str) -> String {
    let path = Path::new(relative);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_string_lossy().to_string(),
        _ => String::new(),
    }
}

fn make_package_area(relative: &str) -> String {
    package_area_from_manifest_dir(relative)
}

/// Detects structured file metadata in a package directory.
fn detect_package_languages(
    package_relative: &str,
    path: &Path,
    exclude_roots: &[PathBuf],
    repo_inventory: Option<&FileInventory>,
) -> PackageScanResult {
    let inventory = if let Some(repo_inv) = repo_inventory {
        crate::filesystem::file_types::project_package_inventory(repo_inv, path, exclude_roots)
    } else {
        match crate::filesystem::file_types::scan_file_inventory_with_exclusions(
            path,
            exclude_roots,
        ) {
            Ok(inv) => inv,
            Err(_) => return PackageScanResult::default(),
        }
    };

    let (file_breakdown, language_breakdown) =
        crate::filesystem::file_types::summarize_file_inventory(&inventory);
    PackageScanResult {
        language_breakdown,
        file_breakdown,
        compatibility: detect_package_files(package_relative, &inventory),
    }
}

/// Detects dependency managers present in a package directory.
fn detect_package_managers(path: &Path) -> Vec<String> {
    let mut managers = Vec::new();

    if probe_exists(&path.join("Cargo.toml")) {
        managers.push("cargo".to_string());
    }

    let has_package_json = probe_exists(&path.join("package.json"));
    let has_pnpm_lock = probe_exists(&path.join("pnpm-lock.yaml"));
    let has_yarn_lock = probe_exists(&path.join("yarn.lock"));

    if has_pnpm_lock {
        managers.push("pnpm".to_string());
    } else if has_yarn_lock {
        managers.push("yarn".to_string());
    } else if has_package_json {
        managers.push("npm".to_string());
    }

    if probe_exists(&path.join("requirements.txt")) || probe_exists(&path.join("pyproject.toml")) {
        managers.push("pip".to_string());
    }

    if probe_exists(&path.join("go.mod")) {
        managers.push("go".to_string());
    }

    managers
}

fn detect_package_ecosystem(path: &Path) -> PackageEcosystem {
    if probe_exists(&path.join("Cargo.toml")) {
        return PackageEcosystem::Cargo;
    }
    if probe_exists(&path.join("package.json")) {
        return PackageEcosystem::Node;
    }
    if probe_exists(&path.join("pyproject.toml")) || probe_exists(&path.join("requirements.txt")) {
        return PackageEcosystem::Python;
    }
    if probe_exists(&path.join("go.mod")) {
        return PackageEcosystem::Go;
    }

    PackageEcosystem::Unknown
}

pub(crate) fn dedupe_patterns(patterns: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut deduped = Vec::new();

    for pattern in patterns {
        if seen.insert(pattern.clone()) {
            deduped.push(pattern);
        }
    }

    deduped
}

/// Re-compute language/file stats for every package using a shared repo
/// inventory.
///
/// ## Algorithm
///
/// 1. Build a HashMap from canonical package path → index.
/// 2. Derive nested-package relationships by walking parent directories.
/// 3. When a repo inventory is provided, do a single pass over all
///    classifications, assign each to the deepest containing package, and
///    accumulate stats directly into per-package buckets.
///
/// This is O(F·depth + P·depth) instead of the previous O(P·F) + O(P²).
#[doc(hidden)]
pub fn refresh_package_boundaries(
    packages: &mut [Package],
    repo_inventory: Option<&FileInventory>,
) {
    let ownership_index = repo_inventory
        .map(|inventory| PackageOwnershipIndex::from_packages(&inventory.scope.root, packages));
    refresh_package_boundaries_with_index(packages, repo_inventory, ownership_index.as_ref());
}

fn refresh_package_boundaries_with_index(
    packages: &mut [Package],
    repo_inventory: Option<&FileInventory>,
    ownership_index: Option<&PackageOwnershipIndex>,
) {
    if packages.is_empty() {
        return;
    }

    let package_rel_to_index: HashMap<&Path, usize> = packages
        .iter()
        .enumerate()
        .map(|(i, pkg)| (Path::new(&pkg.relative), i))
        .collect();

    let mut nested_packages: Vec<Vec<String>> = vec![Vec::new(); packages.len()];
    for (child_idx, package) in packages.iter().enumerate() {
        let mut current = Path::new(&package.relative);
        while let Some(parent) = current.parent() {
            if let Some(&parent_idx) = package_rel_to_index.get(parent)
                && parent_idx != child_idx
            {
                nested_packages[parent_idx].push(package.name.clone());
                break;
            }
            current = parent;
        }
    }
    for list in &mut nested_packages {
        list.sort();
    }

    if let Some(inventory) = repo_inventory {
        let mut per_pkg_lang: Vec<HashMap<ProgrammingLanguage, LanguageAccumulator>> =
            (0..packages.len()).map(|_| HashMap::new()).collect();
        let mut per_pkg_fw: Vec<HashMap<FrameworkKind, FrameworkAccumulator>> =
            (0..packages.len()).map(|_| HashMap::new()).collect();
        let mut per_pkg_assoc: Vec<HashMap<FileAssociation, Vec<PathBuf>>> =
            (0..packages.len()).map(|_| HashMap::new()).collect();
        let mut per_pkg_files: Vec<PackageFiles> = (0..packages.len())
            .map(|_| PackageFiles::default())
            .collect();
        let mut per_pkg_total: Vec<usize> = vec![0; packages.len()];

        let ownership_index = ownership_index
            .expect("an inventory-backed refresh requires a package ownership index");
        for classification in inventory.classifications.iter() {
            let Some(pkg_idx) = ownership_index.lookup_relative(&classification.path) else {
                continue;
            };

            per_pkg_total[pkg_idx] += 1;

            accumulate_language_classification(
                classification,
                &mut per_pkg_lang[pkg_idx],
                &mut per_pkg_fw[pkg_idx],
            );

            per_pkg_assoc[pkg_idx]
                .entry(classification.association)
                .or_default()
                .push(classification.path.clone());

            let package_relative = &packages[pkg_idx].relative;
            let repo_relative = package_relative_path(package_relative, &classification.path);
            let file_name = classification
                .path
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or_default();

            if file_name == ".editorconfig" {
                per_pkg_files[pkg_idx].editor_config = Some(repo_relative);
            } else if is_command_runner_filename(file_name) {
                per_pkg_files[pkg_idx].command_runner.push(repo_relative);
            } else {
                match classification.association {
                    FileAssociation::Configuration => {
                        per_pkg_files[pkg_idx].configuration.push(repo_relative);
                    }
                    FileAssociation::Documentation => {
                        per_pkg_files[pkg_idx].documentation.push(repo_relative);
                    }
                    _ => {}
                }
            }
        }

        for (i, package) in packages.iter_mut().enumerate() {
            package.nested_packages = nested_packages[i].clone();

            let lang_summary = build_language_summary(
                std::mem::take(&mut per_pkg_lang[i]),
                std::mem::take(&mut per_pkg_fw[i]),
                per_pkg_total[i],
            );
            package.primary_language = lang_summary.primary;
            package.secondary_languages = lang_summary.secondary;
            package.languages = lang_summary.languages;
            package.frameworks = lang_summary.frameworks;

            package.file_associations = build_association_breakdown(
                std::mem::take(&mut per_pkg_assoc[i]),
                per_pkg_total[i],
            );

            per_pkg_files[i].configuration.sort();
            per_pkg_files[i].configuration.dedup();
            per_pkg_files[i].documentation.sort();
            per_pkg_files[i].documentation.dedup();
            per_pkg_files[i].command_runner.sort();
            per_pkg_files[i].command_runner.dedup();

            package.configuration = std::mem::take(&mut per_pkg_files[i].configuration);
            package.documentation = std::mem::take(&mut per_pkg_files[i].documentation);
            package.editor_config = per_pkg_files[i].editor_config.take();
            package.command_runner = std::mem::take(&mut per_pkg_files[i].command_runner);
        }
    } else {
        let name_to_path: HashMap<&str, PathBuf> = packages
            .iter()
            .map(|p| (p.name.as_str(), p.path.clone()))
            .collect();
        let mut nested_roots_by_index: Vec<Vec<PathBuf>> = vec![Vec::new(); packages.len()];
        for (index, names) in nested_packages.iter().enumerate() {
            for name in names {
                if let Some(path) = name_to_path.get(name.as_str()) {
                    nested_roots_by_index[index].push(path.clone());
                }
            }
            nested_roots_by_index[index].sort();
        }

        for (index, package) in packages.iter_mut().enumerate() {
            let scan = detect_package_languages(
                &package.relative,
                &package.path,
                &nested_roots_by_index[index],
                None,
            );
            package.primary_language = scan.language_breakdown.primary;
            package.secondary_languages = scan.language_breakdown.secondary;
            package.languages = scan.language_breakdown.languages;
            package.frameworks = scan.language_breakdown.frameworks;
            package.file_associations = scan.file_breakdown.by_association;
            package.configuration = scan.compatibility.configuration;
            package.documentation = scan.compatibility.documentation;
            package.editor_config = scan.compatibility.editor_config;
            package.command_runner = scan.compatibility.command_runner;
            package.nested_packages = nested_packages[index].clone();
        }
    }
}

/// Re-export wrapper for use by sibling submodules.
pub(crate) fn discover_seeds_with_optional_index(
    root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
    index: Option<&ManifestIndex>,
) -> Vec<PackageSeed> {
    mi_discover_seeds_with_optional_index(root, standard, provenance, index)
}

/// Resolve the lockfile owned by `seed` without reframing it to the outer repo.
fn lock_versions_for_seed(seed: &PackageSeed, manifests: &ManifestStore) -> Option<Rc<CargoLock>> {
    matches!(
        seed.standard,
        MonorepoStandard::CargoWorkspace | MonorepoStandard::Unknown
    )
    .then(|| manifests.cargo_lock(&seed.owner_root.join("Cargo.lock")))
    .flatten()
}

/// Enrich one deduplicated boundary into a catalog [`Package`].
///
/// ## Notes
///
/// Enrichment runs in the seed's `owner_root` frame so workspace-inherited
/// versions resolve against the manifest that actually declares them; the
/// catalog-facing `relative` / `package_area` then come from the seed, which
/// nested and polyglot discovery already re-framed against the repo root. This
/// is the same two-step the pre-seed code performed as "create against the
/// detector's root, then `rebase_package_to_root`".
fn create_package_from_seed(
    seed: &PackageSeed,
    lock_versions: Option<&CargoLockVersions>,
    request: &RepoRequest,
    manifests: &ManifestStore,
) -> Package {
    let mut package = create_package_with_request(
        &seed.path,
        &seed.owner_root,
        seed.standard,
        seed.provenance,
        lock_versions,
        request,
        manifests,
    );
    package.relative = seed.relative.clone();
    package.package_area = make_package_area(&seed.relative);
    package.is_excluded = seed.is_excluded;
    package
}

/// Creates a Package with all metadata and parsed dependencies.
///
/// ## Notes
///
/// Every workspace detector builds its packages through this function, so it is
/// the one place that sees each package boundary exactly once — which is why
/// the enrichment counter lives here rather than in the detectors.
/// [`refresh_package_boundaries`] deliberately does not count: it re-derives
/// languages for packages this function already produced, so counting there too
/// would report every boundary twice.
#[cfg(test)]
pub(crate) fn create_package(
    path: &Path,
    root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
    lock_versions: &Option<CargoLockVersions>,
) -> Package {
    let manifests = ManifestStore::default();
    create_package_with_request(
        path,
        root,
        standard,
        provenance,
        lock_versions.as_ref(),
        &RepoRequest::full(),
        &manifests,
    )
}

/// Creates a package at the detail level selected by `request`.
fn create_package_with_request(
    path: &Path,
    root: &Path,
    standard: MonorepoStandard,
    provenance: PackageProvenance,
    lock_versions: Option<&CargoLockVersions>,
    request: &RepoRequest,
    manifests: &ManifestStore,
) -> Package {
    if request.wants_package_enrichment() {
        performance::increment_counter(counters::REPO_PACKAGE_ENRICHMENTS, 1);
    }
    let mut ctx = PackageBuildContext::new(manifests, lock_versions);
    let relative = make_relative_path(path, root);
    let package_area = make_package_area(&relative);
    let ecosystem = detect_package_ecosystem(path);
    let detected_package_managers =
        if request.wants_package_managers() || request.wants_dependencies() {
            detect_package_managers(path)
        } else {
            Vec::new()
        };
    let package_managers = if request.wants_package_managers() {
        detected_package_managers.clone()
    } else {
        Vec::new()
    };
    let test_runners = if request.wants_test_runners() {
        crate::filesystem::repo::test_runner_usage::detect_test_runners(path, root, ctx.manifests)
    } else {
        Vec::new()
    };
    let (name, name_source) = resolve_package_name(&mut ctx, path, root);
    let version = resolve_package_version(&mut ctx, path, root);

    let cargo_toml = path.join("Cargo.toml");
    let features = if !request.structure_only && probe_exists(&cargo_toml) {
        ctx.manifests
            .cargo(&cargo_toml)
            .as_deref()
            .map(cargo_features_from_value)
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let mut dependencies = Vec::new();
    let mut dev_dependencies = Vec::new();
    let mut peer_dependencies = Vec::new();
    let mut optional_dependencies = Vec::new();

    if request.wants_dependencies()
        && probe_exists(&cargo_toml)
        && let Some(parsed) = ctx.manifests.cargo(&cargo_toml)
    {
        let (normal, dev, build) = cargo_dependencies_from_value(&parsed, ctx.lock_versions);
        let mut all_deps = normal;
        all_deps.extend(build);

        let (optional, regular): (Vec<_>, Vec<_>) = all_deps.into_iter().partition(|d| d.optional);

        dependencies.extend(regular);
        dev_dependencies.extend(dev);
        optional_dependencies.extend(optional);
    }

    // Parse package.json dependency sections when available.
    let package_json = path.join("package.json");
    if request.wants_dependencies() && probe_exists(&package_json) {
        let js_package_manager =
            resolve_js_package_manager(standard, root, &detected_package_managers);
        if let Some(parsed) = ctx.manifests.npm(&package_json) {
            let (normal, dev, peer, optional) =
                package_json_dependencies_from_value(&parsed, js_package_manager);
            dependencies.extend(normal);
            dev_dependencies.extend(dev);
            peer_dependencies.extend(peer);
            optional_dependencies.extend(optional);
        }
    }

    // Parse Python dependencies from pyproject.toml / requirements.txt.
    let pyproject_toml = path.join("pyproject.toml");
    if request.wants_dependencies()
        && probe_exists(&pyproject_toml)
        && let Some((normal, optional)) = ctx
            .manifests
            .pyproject(&pyproject_toml)
            .as_deref()
            .and_then(pyproject_dependencies_from_value)
    {
        dependencies.extend(normal);
        optional_dependencies.extend(optional);
    }
    let requirements_txt = path.join("requirements.txt");
    if request.wants_dependencies()
        && probe_exists(&requirements_txt)
        && let Some(req_deps) = parse_requirements_txt_dependencies(&requirements_txt)
    {
        dependencies.extend(req_deps);
    }

    // Parse Go module dependencies when available.
    let go_mod = path.join("go.mod");
    if request.wants_dependencies()
        && probe_exists(&go_mod)
        && let Some(go_deps) = ctx
            .manifests
            .go_mod(&go_mod)
            .as_deref()
            .and_then(|content| go_mod_dependencies_from_content(content))
    {
        dependencies.extend(go_deps);
    };

    let dependencies = if dependencies.is_empty() {
        None
    } else {
        Some(dependencies)
    };
    let dev_dependencies = if dev_dependencies.is_empty() {
        None
    } else {
        Some(dev_dependencies)
    };
    let peer_dependencies = if peer_dependencies.is_empty() {
        None
    } else {
        Some(peer_dependencies)
    };
    let optional_dependencies = if optional_dependencies.is_empty() {
        None
    } else {
        Some(optional_dependencies)
    };

    Package {
        path: path.to_path_buf(),
        relative,
        package_area,
        name,
        name_source,
        ecosystem,
        standard,
        provenance,
        nested_packages: Vec::new(),
        primary_language: None,
        secondary_languages: Vec::new(),
        languages: Vec::new(),
        frameworks: Vec::new(),
        file_associations: Vec::new(),
        configuration: Vec::new(),
        documentation: Vec::new(),
        editor_config: None,
        command_runner: Vec::new(),
        package_managers,
        test_runners,
        version,
        features,
        depends_on: Vec::new(),
        used_by: Vec::new(),
        dependencies,
        dev_dependencies,
        peer_dependencies,
        optional_dependencies,
        is_updatable: None,
        has_major_update: None,
        is_excluded: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::repo::cargo::cargo_package_version;
    use crate::package::{DependencyEntry, DependencyKind};
    use crate::performance::testing;

    fn make_test_package(name: &str, deps: Vec<DependencyEntry>) -> Package {
        Package {
            name: name.to_string(),
            name_source: PackageNameSource::Manifest,
            path: PathBuf::from(name),
            relative: name.to_string(),
            package_area: String::new(),
            ecosystem: PackageEcosystem::Unknown,
            standard: MonorepoStandard::Unknown,
            provenance: PackageProvenance::ManifestScan,
            nested_packages: Vec::new(),
            primary_language: None,
            secondary_languages: Vec::new(),
            languages: Vec::new(),
            frameworks: Vec::new(),
            file_associations: Vec::new(),
            configuration: Vec::new(),
            documentation: Vec::new(),
            editor_config: None,
            command_runner: Vec::new(),
            package_managers: Vec::new(),
            test_runners: Vec::new(),
            version: None,
            features: Vec::new(),
            depends_on: Vec::new(),
            used_by: Vec::new(),
            dependencies: if deps.is_empty() { None } else { Some(deps) },
            dev_dependencies: None,
            peer_dependencies: None,
            optional_dependencies: None,
            is_updatable: None,
            has_major_update: None,
            is_excluded: false,
        }
    }

    fn dep(name: &str) -> DependencyEntry {
        DependencyEntry {
            name: name.to_string(),
            targeted_version: "^1.0".to_string(),
            kind: DependencyKind::Normal,
            optional: false,
            actual_version: None,
            package_manager: None,
            latest_version: None,
            target: None,
            features: Vec::new(),
            is_updatable: false,
            has_major_update: false,
        }
    }

    #[test]
    fn package_area_from_manifest_dir_is_the_parent_directory() {
        assert_eq!(package_area_from_manifest_dir("claudine/lib"), "claudine");
        assert_eq!(package_area_from_manifest_dir("claudine/rendezvous/core"), "claudine/rendezvous");
        assert_eq!(package_area_from_manifest_dir("renderable"), "");
    }

    #[test]
    fn make_package_area_is_empty_for_top_level_package() {
        assert_eq!(make_package_area("model_id"), "");
    }

    #[test]
    fn make_package_area_keeps_a_real_area_named_root() {
        assert_eq!(make_package_area("root/lib"), "root");
    }

    #[test]
    fn make_package_area_uses_top_level_parent_for_lib_cli_split() {
        assert_eq!(make_package_area("sniff/lib"), "sniff");
    }

    #[test]
    fn make_package_area_preserves_nested_area_parent() {
        assert_eq!(make_package_area("apps/browser/my_package"), "apps/browser");
    }

    #[test]
    fn resolve_internal_deps_populates_depends_on() {
        let mut packages = vec![
            make_test_package("pkg-a", vec![dep("pkg-b"), dep("pkg-c")]),
            make_test_package("pkg-b", vec![dep("pkg-c")]),
            make_test_package("pkg-c", vec![]),
        ];

        resolve_internal_deps(&mut packages);

        assert_eq!(packages[0].depends_on, vec!["pkg-b", "pkg-c"]);
        assert_eq!(packages[1].depends_on, vec!["pkg-c"]);
        assert!(packages[2].depends_on.is_empty());
    }

    #[test]
    fn resolve_internal_deps_populates_used_by() {
        let mut packages = vec![
            make_test_package("pkg-a", vec![dep("pkg-b"), dep("pkg-c")]),
            make_test_package("pkg-b", vec![dep("pkg-c")]),
            make_test_package("pkg-c", vec![]),
        ];

        resolve_internal_deps(&mut packages);

        assert_eq!(packages[0].used_by, Vec::<String>::new());
        assert_eq!(packages[1].used_by, vec!["pkg-a"]);
        assert_eq!(packages[2].used_by, vec!["pkg-a", "pkg-b"]);
    }

    #[test]
    fn resolve_internal_deps_skips_external_deps() {
        let mut packages = vec![
            make_test_package("pkg-a", vec![dep("pkg-b"), dep("external-lib")]),
            make_test_package("pkg-b", vec![]),
        ];

        resolve_internal_deps(&mut packages);

        assert_eq!(packages[0].depends_on, vec!["pkg-b"]);
        assert!(!packages[0].depends_on.contains(&"external-lib".to_string()));
    }

    #[test]
    fn resolve_internal_deps_skips_self_references() {
        let mut packages = vec![
            make_test_package("pkg-a", vec![dep("pkg-a"), dep("pkg-b")]),
            make_test_package("pkg-b", vec![]),
        ];

        resolve_internal_deps(&mut packages);

        assert_eq!(packages[0].depends_on, vec!["pkg-b"]);
    }

    #[test]
    fn resolve_internal_deps_deduplicates() {
        let mut packages = vec![
            make_test_package("pkg-a", vec![dep("pkg-b"), dep("pkg-b")]),
            make_test_package("pkg-b", vec![]),
        ];

        resolve_internal_deps(&mut packages);

        assert_eq!(packages[0].depends_on, vec!["pkg-b"]);
    }

    // ============================================================================
    // normalize_path tests
    // ============================================================================

    #[test]
    fn normalize_path_cleans_dot_components() {
        let path = Path::new("/foo/bar/./baz");
        let normalized = normalize_path(path);
        assert_eq!(normalized, PathBuf::from("/foo/bar/baz"));
    }

    #[test]
    fn normalize_path_cleans_dotdot_components() {
        let path = Path::new("/foo/bar/../baz");
        let normalized = normalize_path(path);
        assert_eq!(normalized, PathBuf::from("/foo/baz"));
    }

    #[test]
    fn normalize_path_is_idempotent() {
        let path = Path::new("/foo/./bar/../baz");
        let once = normalize_path(path);
        let twice = normalize_path(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn normalize_path_handles_multiple_dotdots() {
        let path = Path::new("/a/b/c/../../d");
        let normalized = normalize_path(path);
        assert_eq!(normalized, PathBuf::from("/a/d"));
    }

    // ============================================================================
    // ManifestStore tests
    // ============================================================================

    #[test]
    fn manifest_store_parses_cargo_toml_once() {
        use std::io::Write;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let cargo_toml = dir.path().join("Cargo.toml");
        let mut file = std::fs::File::create(&cargo_toml).unwrap();
        file.write_all(
            b"[package]\nname = \"test-pkg\"\nversion = \"1.2.3\"\nedition = \"2021\"\n\n\
             [dependencies]\nserde = \"1.0\"\n\n\
             [features]\ndefault = [\"std\"]\nstd = []\n",
        )
        .unwrap();
        drop(file);

        let manifests = ManifestStore::default();

        let parsed = manifests.cargo(&cargo_toml);
        assert!(parsed.is_some());
        assert_eq!(
            parsed
                .unwrap()
                .get("package")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str()),
            Some("test-pkg")
        );

        let parsed = manifests.cargo(&cargo_toml);
        assert!(parsed.is_some());
        assert_eq!(
            parsed
                .unwrap()
                .get("package")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str()),
            Some("test-pkg")
        );
    }

    #[test]
    fn manifest_store_parses_package_json_once() {
        use std::io::Write;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let package_json = dir.path().join("package.json");
        let mut file = std::fs::File::create(&package_json).unwrap();
        file.write_all(
            br#"{"name":"test-app","version":"2.0.0","dependencies":{"lodash":"^4.0.0"}}"#,
        )
        .unwrap();
        drop(file);

        let manifests = ManifestStore::default();

        let parsed = manifests.npm(&package_json);
        assert!(parsed.is_some());
        assert_eq!(
            parsed.unwrap().get("name").and_then(|n| n.as_str()),
            Some("test-app")
        );

        let parsed = manifests.npm(&package_json);
        assert!(parsed.is_some());
        assert_eq!(
            parsed.unwrap().get("name").and_then(|n| n.as_str()),
            Some("test-app")
        );
    }

    #[test]
    fn manifest_store_parses_pyproject_toml_once() {
        use std::io::Write;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let pyproject = dir.path().join("pyproject.toml");
        let mut file = std::fs::File::create(&pyproject).unwrap();
        file.write_all(b"[project]\nname = \"test-py\"\nversion = \"3.0.0\"\n")
            .unwrap();
        drop(file);

        let manifests = ManifestStore::default();

        let parsed = manifests.pyproject(&pyproject);
        assert!(parsed.is_some());
        assert_eq!(
            parsed
                .unwrap()
                .get("project")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str()),
            Some("test-py")
        );

        let parsed = manifests.pyproject(&pyproject);
        assert!(parsed.is_some());
        assert_eq!(
            parsed
                .unwrap()
                .get("project")
                .and_then(|p| p.get("name"))
                .and_then(|n| n.as_str()),
            Some("test-py")
        );
    }

    #[test]
    fn manifest_store_reads_go_mod_once() {
        use std::io::Write;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let go_mod = dir.path().join("go.mod");
        let mut file = std::fs::File::create(&go_mod).unwrap();
        file.write_all(b"module example.com/test\n\ngo 1.21\n")
            .unwrap();
        drop(file);

        let manifests = ManifestStore::default();

        let content = manifests.go_mod(&go_mod);
        assert!(content.is_some());
        assert!(content.unwrap().contains("example.com/test"));

        let content = manifests.go_mod(&go_mod);
        assert!(content.is_some());
        assert!(content.unwrap().contains("example.com/test"));
    }

    #[test]
    fn manifest_store_caches_parse_failures() {
        use crate::performance::testing;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let cargo_toml = dir.path().join("Cargo.toml");
        std::fs::write(&cargo_toml, "[package\ninvalid = true\n").unwrap();
        let manifests = ManifestStore::default();

        let (_, counts) = testing::measure(|| {
            assert!(manifests.cargo(&cargo_toml).is_none());
            assert!(manifests.cargo(&cargo_toml).is_none());
        });

        assert_eq!(counts.get(counters::FS_FILE_OPENS), 1);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 1);
    }

    #[test]
    fn manifest_store_replays_node_pnpm_and_uv_parse_failures() {
        use crate::performance::testing;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let package_json = dir.path().join("package.json");
        let pnpm_workspace = dir.path().join("pnpm-workspace.yaml");
        let pyproject = dir.path().join("pyproject.toml");
        std::fs::write(&package_json, "{ invalid json").unwrap();
        std::fs::write(&pnpm_workspace, "packages: [unterminated").unwrap();
        std::fs::write(&pyproject, "[tool.uv.workspace\nmembers = []\n").unwrap();
        let manifests = ManifestStore::default();

        let (_, counts) = testing::measure(|| {
            let npm_error = manifests
                .required_npm(&package_json)
                .unwrap_err()
                .to_string();
            assert!(manifests.npm(&package_json).is_none());
            assert_eq!(
                manifests
                    .required_npm(&package_json)
                    .unwrap_err()
                    .to_string(),
                npm_error
            );

            let pnpm_error = manifests
                .required_pnpm_workspace(&pnpm_workspace)
                .unwrap_err()
                .to_string();
            assert_eq!(
                manifests
                    .required_pnpm_workspace(&pnpm_workspace)
                    .unwrap_err()
                    .to_string(),
                pnpm_error
            );

            let uv_error = manifests
                .required_pyproject(&pyproject)
                .unwrap_err()
                .to_string();
            assert!(manifests.pyproject(&pyproject).is_none());
            assert_eq!(
                manifests
                    .required_pyproject(&pyproject)
                    .unwrap_err()
                    .to_string(),
                uv_error
            );
        });

        assert_eq!(counts.get(counters::FS_FILE_OPENS), 3);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 3);
    }

    #[test]
    fn manifest_store_replays_io_failures_without_reopening() {
        use crate::performance::testing;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let missing = dir.path().join("package.json");
        let manifests = ManifestStore::default();

        let (_, counts) = testing::measure(|| {
            let first = manifests.required_npm(&missing).unwrap_err();
            assert!(matches!(&first, SniffError::Io(_)));
            assert!(manifests.npm(&missing).is_none());
            let replayed = manifests.required_npm(&missing).unwrap_err();
            assert!(matches!(&replayed, SniffError::Io(_)));
            assert_eq!(replayed.to_string(), first.to_string());
        });

        assert_eq!(counts.get(counters::FS_FILE_OPENS), 1);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 0);
    }

    #[test]
    fn npm_unless_malformed_declines_only_a_parse_failure() {
        use crate::performance::testing;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let malformed = dir.path().join("malformed/package.json");
        let valid = dir.path().join("valid/package.json");
        let missing = dir.path().join("missing/package.json");
        std::fs::create_dir_all(malformed.parent().unwrap()).unwrap();
        std::fs::create_dir_all(valid.parent().unwrap()).unwrap();
        std::fs::write(&malformed, r#"{"name":"#).unwrap();
        std::fs::write(&valid, r#"{"name":"valid"}"#).unwrap();
        let manifests = ManifestStore::default();

        let (_, counts) = testing::measure(|| {
            assert!(manifests.npm_unless_malformed(&malformed).unwrap().is_none());
            assert!(manifests.required_npm(&malformed).is_err());
            let parsed = manifests.npm_unless_malformed(&valid).unwrap().unwrap();
            assert_eq!(npm_package_name(&parsed).as_deref(), Some("valid"));
            assert!(manifests.required_npm(&valid).is_ok());
            assert!(matches!(
                manifests.npm_unless_malformed(&missing),
                Err(SniffError::Io(_))
            ));
        });

        assert_eq!(counts.get(counters::FS_FILE_OPENS), 3);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 2);
    }

    #[test]
    fn package_build_context_derives_all_fields_from_manifest_store() {
        use std::io::Write;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let cargo_toml = dir.path().join("Cargo.toml");
        let mut file = std::fs::File::create(&cargo_toml).unwrap();
        file.write_all(
            b"[package]\nname = \"ctx-pkg\"\nversion = \"0.5.0\"\nedition = \"2021\"\n\n\
             [dependencies]\nserde = \"1.0\"\n\n\
             [features]\ndefault = [\"std\"]\nstd = []\n",
        )
        .unwrap();
        drop(file);

        let manifests = ManifestStore::default();
        let ctx = PackageBuildContext::new(&manifests, None);

        let name = ctx
            .manifests
            .cargo(&cargo_toml)
            .as_deref()
            .and_then(cargo_package_name);
        assert_eq!(name, Some("ctx-pkg".to_string()));

        let version = ctx
            .manifests
            .cargo(&cargo_toml)
            .as_deref()
            .and_then(cargo_package_version);
        assert_eq!(version, Some("0.5.0".to_string()));

        let features = ctx
            .manifests
            .cargo(&cargo_toml)
            .as_deref()
            .map(cargo_features_from_value)
            .unwrap_or_default();
        assert!(features.contains(&"default".to_string()));
        assert!(features.contains(&"std".to_string()));

        if let Some(parsed) = ctx.manifests.cargo(&cargo_toml) {
            let (normal, _dev, _build) = cargo_dependencies_from_value(&parsed, ctx.lock_versions);
            assert_eq!(normal.len(), 1);
            assert_eq!(normal[0].name, "serde");
        }
    }

    #[test]
    fn create_package_resolves_cargo_workspace_inherited_version() {
        use tempfile::tempdir;

        // A member crate that inherits its version from the workspace root must
        // land in the package catalog with a resolved `version`, not `None` —
        // the catalog feeds `repo structure --json` and every consumer of
        // `Package.version`, not just `repo version`.
        let dir = tempdir().unwrap();
        let root = dir.path();
        std::fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"member\"]\n\n[workspace.package]\nversion = \"9.9.9\"\n",
        )
        .unwrap();
        let member = root.join("member");
        std::fs::create_dir_all(&member).unwrap();
        std::fs::write(
            member.join("Cargo.toml"),
            "[package]\nname = \"member\"\nversion.workspace = true\n",
        )
        .unwrap();

        let package = create_package(
            &member,
            root,
            MonorepoStandard::CargoWorkspace,
            PackageProvenance::Globbed,
            &None,
        );
        assert_eq!(
            package.version,
            Some("9.9.9".to_string()),
            "inherited workspace version must populate the catalog, got {:?}",
            package.version
        );
    }

    // ============================================================================
    // refresh_package_boundaries tests
    // ============================================================================

    #[test]
    fn refresh_boundaries_assigns_files_to_deepest_package() {
        use std::fs;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("packages/foo/src")).unwrap();
        fs::create_dir_all(root.join("packages/bar/src")).unwrap();
        fs::write(root.join("packages/foo/src/main.rs"), "fn main() {}").unwrap();
        fs::write(
            root.join("packages/foo/Cargo.toml"),
            "[package]\nname = 'foo'\n",
        )
        .unwrap();
        fs::write(root.join("packages/bar/src/lib.rs"), "pub fn lib() {}").unwrap();
        fs::write(
            root.join("packages/bar/Cargo.toml"),
            "[package]\nname = 'bar'\n",
        )
        .unwrap();
        fs::write(root.join("README.md"), "# Repo").unwrap();

        let inventory = crate::filesystem::file_types::scan_file_inventory(root).unwrap();
        assert_eq!(inventory.total_files_scanned, 5);

        let mut packages = vec![
            Package {
                name: "foo".to_string(),
                path: root.join("packages/foo"),
                relative: "packages/foo".to_string(),
                package_area: "packages".to_string(),
                ..Default::default()
            },
            Package {
                name: "bar".to_string(),
                path: root.join("packages/bar"),
                relative: "packages/bar".to_string(),
                package_area: "packages".to_string(),
                ..Default::default()
            },
        ];

        let ((), counts) = testing::measure(|| {
            refresh_package_boundaries(&mut packages, Some(&inventory));
        });

        assert_eq!(
            counts.get(counters::FS_CANONICALIZATIONS),
            3,
            "the root and two package keys normalize once; five file lookups stay lexical"
        );

        assert_eq!(packages[0].languages.len(), 1);
        assert_eq!(packages[0].languages[0].language, ProgrammingLanguage::Rust);
        assert_eq!(packages[0].languages[0].direct_file_count, 1);

        assert_eq!(packages[1].languages.len(), 1);
        assert_eq!(packages[1].languages[0].language, ProgrammingLanguage::Rust);
        assert_eq!(packages[1].languages[0].direct_file_count, 1);
    }

    #[test]
    fn refresh_boundaries_excludes_nested_package_files_from_parent() {
        use std::fs;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("apps/browser/src")).unwrap();
        fs::create_dir_all(root.join("apps/browser/embedded/src")).unwrap();
        fs::write(
            root.join("apps/browser/package.json"),
            r#"{"name":"browser"}"#,
        )
        .unwrap();
        fs::write(
            root.join("apps/browser/embedded/Cargo.toml"),
            "[package]\nname = 'embedded'\n",
        )
        .unwrap();
        fs::write(
            root.join("apps/browser/embedded/src/main.rs"),
            "fn main() {}",
        )
        .unwrap();

        let inventory = crate::filesystem::file_types::scan_file_inventory(root).unwrap();

        let mut packages = vec![
            Package {
                name: "browser".to_string(),
                path: root.join("apps/browser"),
                relative: "apps/browser".to_string(),
                package_area: "apps".to_string(),
                ..Default::default()
            },
            Package {
                name: "embedded".to_string(),
                path: root.join("apps/browser/embedded"),
                relative: "apps/browser/embedded".to_string(),
                package_area: "apps/browser".to_string(),
                ..Default::default()
            },
        ];

        refresh_package_boundaries(&mut packages, Some(&inventory));

        assert_eq!(packages[0].nested_packages, vec!["embedded"]);
        assert!(packages[0].languages.is_empty());

        assert_eq!(packages[1].languages.len(), 1);
        assert_eq!(packages[1].languages[0].language, ProgrammingLanguage::Rust);
    }

    #[test]
    fn refresh_boundaries_root_package_does_not_steal_all_files() {
        use std::fs;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("src")).unwrap();
        fs::create_dir_all(root.join("sub/src")).unwrap();
        fs::write(root.join("Cargo.toml"), "[package]\nname = 'root'\n").unwrap();
        fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        fs::write(root.join("sub/Cargo.toml"), "[package]\nname = 'sub'\n").unwrap();
        fs::write(root.join("sub/src/lib.rs"), "pub fn lib() {}").unwrap();

        let inventory = crate::filesystem::file_types::scan_file_inventory(root).unwrap();

        let mut packages = vec![
            Package {
                name: "root".to_string(),
                path: root.to_path_buf(),
                relative: "".to_string(),
                package_area: String::new(),
                ..Default::default()
            },
            Package {
                name: "sub".to_string(),
                path: root.join("sub"),
                relative: "sub".to_string(),
                package_area: String::new(),
                ..Default::default()
            },
        ];

        refresh_package_boundaries(&mut packages, Some(&inventory));

        assert_eq!(packages[0].languages.len(), 1);
        assert_eq!(packages[0].languages[0].direct_file_count, 1);

        assert_eq!(packages[1].languages.len(), 1);
        assert_eq!(packages[1].languages[0].direct_file_count, 1);

        assert_eq!(packages[0].nested_packages, vec!["sub"]);
    }

    #[test]
    fn refresh_boundaries_file_associations_and_compatibility() {
        use std::fs;
        use tempfile::tempdir;

        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("pkg/src")).unwrap();
        fs::write(root.join("pkg/src/main.rs"), "fn main() {}").unwrap();
        fs::write(root.join("pkg/README.md"), "# pkg").unwrap();
        fs::write(root.join("pkg/.editorconfig"), "root = true").unwrap();
        fs::write(root.join("pkg/justfile"), "build:").unwrap();

        let inventory = crate::filesystem::file_types::scan_file_inventory(root).unwrap();

        let mut packages = vec![Package {
            name: "pkg".to_string(),
            path: root.join("pkg"),
            relative: "pkg".to_string(),
            package_area: String::new(),
            ..Default::default()
        }];

        refresh_package_boundaries(&mut packages, Some(&inventory));

        assert!(!packages[0].documentation.is_empty());
        assert!(packages[0].editor_config.is_some());
        assert!(!packages[0].command_runner.is_empty());

        let doc_assoc = packages[0]
            .file_associations
            .iter()
            .find(|a| a.association == FileAssociation::Documentation);
        assert!(doc_assoc.is_some());
    }
}

/// R4 — the request-scoped observation index.
///
/// These tests are counter-based on purpose: the phase's claim is that full
/// detection stopped enumerating the same tree three times, and only a work
/// count can distinguish "walked once" from "walked three times and got the
/// same answer".
#[cfg(test)]
mod observation_index {
    use super::*;
    use crate::filesystem::file_types::MAX_FILES;
    use crate::performance::testing;
    use std::fs;
    use tempfile::TempDir;

    /// A Cargo workspace root with globbed members and a nested pnpm workspace
    /// several directories down.
    ///
    /// The nested workspace is what makes the marker-evidence assertions
    /// meaningful: it is only discoverable by enumerating below the root, which
    /// is exactly the walk this phase folds into the shared one.
    fn workspace_fixture() -> TempDir {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();

        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"2\"\n",
        )
        .expect("write root manifest");

        for name in ["alpha", "beta"] {
            let pkg = root.join("crates").join(name);
            fs::create_dir_all(pkg.join("src")).expect("create member");
            let details = if name == "alpha" {
                "\n[features]\nfast = []\n\n[dependencies]\nserde = \"1\"\n"
            } else {
                ""
            };
            fs::write(
                pkg.join("Cargo.toml"),
                format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n{details}"),
            )
            .expect("write member manifest");
            fs::write(pkg.join("src").join("lib.rs"), "pub fn f() {}\n").expect("write source");
        }

        // A solution file exercises the suffix-matched marker path, which stays
        // byte-exact on every platform where the fixed marker names do not.
        let desktop = root.join("desktop");
        fs::create_dir_all(desktop.join("App")).expect("create solution dir");
        fs::write(
            desktop.join("App.sln"),
            "Microsoft Visual Studio Solution File, Format Version 12.00\n\
             Project(\"{FAE04EC0-301F-11D3-BF4B-00C04F79EFBC}\") = \"App\", \
             \"App\\App.csproj\", \"{11111111-1111-1111-1111-111111111111}\"\n\
             EndProject\n",
        )
        .expect("write solution");
        fs::write(
            desktop.join("App").join("App.csproj"),
            "<Project Sdk=\"Microsoft.NET.Sdk\"></Project>\n",
        )
        .expect("write project");
        fs::write(root.join("README.md"), "# fixture\n").expect("write doc");

        let web = root.join("web");
        fs::create_dir_all(web.join("packages").join("site")).expect("create nested");
        fs::write(
            web.join("pnpm-workspace.yaml"),
            "packages:\n  - 'packages/*'\n",
        )
        .expect("write nested marker");
        fs::write(
            web.join("packages").join("site").join("package.json"),
            "{\"name\": \"site\", \"version\": \"1.0.0\"}\n",
        )
        .expect("write nested member");

        dir
    }

    fn inherited_cargo_workspace(member_count: usize, nextest_config: bool) -> TempDir {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"2\"\n\n\
             [workspace.package]\nversion = \"9.9.9\"\n",
        )
        .expect("write root manifest");

        for index in 0..member_count {
            let name = format!("member-{index}");
            let member = root.join("crates").join(&name);
            fs::create_dir_all(&member).expect("create member");
            fs::write(
                member.join("Cargo.toml"),
                format!(
                    "[package]\nname = \"{name}\"\nversion.workspace = true\n\n\
                     [dependencies]\nserde = \"1\"\n"
                ),
            )
            .expect("write member manifest");
        }

        if nextest_config {
            fs::create_dir_all(root.join(".config")).expect("create config dir");
            fs::write(
                root.join(".config").join("nextest.toml"),
                "[profile.default]\n",
            )
            .expect("write nextest config");
        }

        dir
    }

    fn nested_cargo_workspaces() -> TempDir {
        let dir = TempDir::new().expect("tempdir");
        for (workspace, member, version) in [("rust", "core", "1.2.3"), ("tools", "xtask", "7.8.9")]
        {
            let root = dir.path().join(workspace);
            let package = root.join(member);
            fs::create_dir_all(&package).expect("create nested member");
            fs::write(
                root.join("Cargo.toml"),
                format!(
                    "[workspace]\nmembers = [\"{member}\"]\n\n\
                     [workspace.package]\nversion = \"{version}\"\n"
                ),
            )
            .expect("write nested root manifest");
            fs::write(
                package.join("Cargo.toml"),
                format!("[package]\nname = \"{member}\"\nversion.workspace = true\n"),
            )
            .expect("write nested member manifest");
        }
        dir
    }

    fn package_names(repo: &RepoInfo) -> Vec<String> {
        let mut names: Vec<String> = repo
            .packages
            .as_ref()
            .expect("packages")
            .iter()
            .map(|package| package.name.clone())
            .collect();
        names.sort();
        names
    }

    fn full_repo_evidence(root: &Path) -> crate::filesystem::system_view::FilesystemSystemView {
        crate::filesystem::system_view::build_filesystem_system_view(
            root,
            crate::filesystem::system_view::SharedWalkOptions::full_repo(),
        )
    }

    #[test]
    fn npm_detection_reuses_root_manifest_during_enrichment() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        let member = root.join("packages/app");
        fs::create_dir_all(&member).expect("create member");
        fs::write(
            root.join("package.json"),
            r#"{"name":"root","version":"4.2.0","workspaces":["packages/*"]}"#,
        )
        .expect("write root package.json");
        fs::write(
            member.join("package.json"),
            r#"{"name":"app","dependencies":{"react":"^19"}}"#,
        )
        .expect("write member package.json");
        let view = full_repo_evidence(root);

        let (result, counts) = testing::measure(|| {
            detect_repo_inner_with_shared_request(
                root,
                &RepoRequest::full(),
                RepoEvidence::from_view(&view),
            )
        });
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is an npm workspace");
        let packages = repo.packages.as_deref().expect("package catalog");

        assert_eq!(packages.len(), 1);
        assert_eq!(packages[0].name, "app");
        assert_eq!(packages[0].version.as_deref(), Some("4.2.0"));
        assert!(
            packages[0]
                .dependencies
                .as_deref()
                .is_some_and(|dependencies| {
                    dependencies
                        .iter()
                        .any(|dependency| dependency.name == "react")
                })
        );
        assert_eq!(counts.get(counters::REPO_PACKAGE_ENRICHMENTS), 1);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 2);
        assert_eq!(counts.get(counters::FS_FILE_OPENS), 2);
    }

    #[test]
    fn pnpm_detection_parses_each_manifest_once_during_enrichment() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(
            root.join("pnpm-workspace.yaml"),
            "packages:\n  - 'packages/*'\n",
        )
        .expect("write pnpm workspace");
        fs::write(
            root.join("package.json"),
            r#"{"name":"root","version":"3.1.0"}"#,
        )
        .expect("write root package.json");
        for name in ["app", "lib"] {
            let member = root.join("packages").join(name);
            fs::create_dir_all(&member).expect("create member");
            fs::write(
                member.join("package.json"),
                format!(r#"{{"name":"{name}","dependencies":{{"zod":"^4"}}}}"#),
            )
            .expect("write member package.json");
        }
        let view = full_repo_evidence(root);

        let (result, counts) = testing::measure(|| {
            detect_repo_inner_with_shared_request(
                root,
                &RepoRequest::full(),
                RepoEvidence::from_view(&view),
            )
        });
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a pnpm workspace");
        let packages = repo.packages.as_deref().expect("package catalog");

        assert_eq!(packages.len(), 2);
        assert!(packages.iter().all(|package| {
            package.version.as_deref() == Some("3.1.0")
                && package.dependencies.as_deref().is_some_and(|dependencies| {
                    dependencies
                        .iter()
                        .any(|dependency| dependency.name == "zod")
                })
        }));
        assert_eq!(counts.get(counters::REPO_PACKAGE_ENRICHMENTS), 2);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 4);
        assert_eq!(
            counts.get(counters::FS_FILE_OPENS),
            4,
            "four unique manifests; the absent pnpm lockfile is probed, never opened"
        );
    }

    #[test]
    fn uv_detection_reuses_root_manifest_during_enrichment() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        let member = root.join("packages/app");
        fs::create_dir_all(&member).expect("create member");
        fs::write(
            root.join("pyproject.toml"),
            "[project]\nname = \"root\"\nversion = \"1.5.0\"\n\n\
             [tool.uv.workspace]\nmembers = [\"packages/*\"]\n",
        )
        .expect("write root pyproject");
        fs::write(
            member.join("pyproject.toml"),
            "[project]\nname = \"app\"\nversion = \"1.5.0\"\n\
             dependencies = [\"requests>=2\"]\n",
        )
        .expect("write member pyproject");
        let view = full_repo_evidence(root);

        let (result, counts) = testing::measure(|| {
            detect_repo_inner_with_shared_request(
                root,
                &RepoRequest::full(),
                RepoEvidence::from_view(&view),
            )
        });
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a uv workspace");
        let packages = repo.packages.as_deref().expect("package catalog");

        assert_eq!(packages.len(), 2);
        assert!(packages.iter().any(|package| {
            package.name == "app"
                && package.dependencies.as_deref().is_some_and(|dependencies| {
                    dependencies
                        .iter()
                        .any(|dependency| dependency.name == "requests")
                })
        }));
        assert_eq!(counts.get(counters::REPO_PACKAGE_ENRICHMENTS), 2);
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 2);
        assert_eq!(
            counts.get(counters::FS_FILE_OPENS),
            2,
            "two unique manifests; the absent uv lockfile is probed, never opened"
        );
    }

    #[test]
    fn malformed_npm_root_is_opened_and_parsed_once_across_detectors() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(root.join("turbo.json"), "{}").expect("write Turborepo marker");
        fs::write(root.join("package.json"), "{ invalid json")
            .expect("write malformed package.json");
        fs::write(root.join("pnpm-workspace.yaml"), "packages: []\n")
            .expect("write pnpm workspace");
        let view = full_repo_evidence(root);

        let (result, counts) = testing::measure(|| {
            detect_repo_inner_with_shared_request(
                root,
                &RepoRequest::full(),
                RepoEvidence::from_view(&view),
            )
        });

        assert!(result.is_err());
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 2);
        assert_eq!(
            counts.get(counters::FS_FILE_OPENS),
            3,
            "two unique manifests plus one adjacent detector-input observation"
        );
    }

    #[test]
    fn malformed_pnpm_root_is_opened_and_parsed_once_across_detectors() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(root.join("turbo.json"), "{}").expect("write Turborepo marker");
        fs::write(root.join("package.json"), "{}").expect("write package.json");
        fs::write(root.join("pnpm-workspace.yaml"), "packages: [unterminated")
            .expect("write malformed pnpm workspace");
        let view = full_repo_evidence(root);

        let (result, counts) = testing::measure(|| {
            detect_repo_inner_with_shared_request(
                root,
                &RepoRequest::full(),
                RepoEvidence::from_view(&view),
            )
        });

        assert!(result.is_err());
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 2);
        assert_eq!(
            counts.get(counters::FS_FILE_OPENS),
            3,
            "two unique manifests plus one adjacent detector-input observation"
        );
    }

    #[test]
    fn malformed_uv_root_is_opened_and_parsed_once() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(
            root.join("pyproject.toml"),
            "[tool.uv.workspace\nmembers = [\"packages/*\"]\n",
        )
        .expect("write malformed pyproject");
        let view = full_repo_evidence(root);

        let (result, counts) = testing::measure(|| {
            detect_repo_inner_with_shared_request(
                root,
                &RepoRequest::full(),
                RepoEvidence::from_view(&view),
            )
        });

        assert!(result.is_err());
        assert_eq!(counts.get(counters::REPO_MANIFEST_PARSES), 1);
        assert_eq!(counts.get(counters::FS_FILE_OPENS), 1);
    }

    /// R4's headline: one repository-wide non-Git enumeration for a full
    /// standalone detection.
    ///
    /// Before this phase the same tree was enumerated three times — the
    /// manifest index, the nested-marker walk, and the file inventory — plus a
    /// bounded subtree walk per membership glob.
    #[test]
    fn standalone_full_detection_enumerates_the_tree_once() {
        let dir = workspace_fixture();
        let (repo, counts) = testing::measure(|| detect_repo_inner(dir.path(), false));
        let (repo, _inventory) = repo.expect("detection should succeed");
        let repo = repo.expect("the fixture is a workspace");

        assert_eq!(
            counts.get(counters::FS_WALK_STARTS),
            1,
            "full detection must observe the tree exactly once; counters were {:?}",
            counts.all()
        );
        assert_eq!(
            counts.get(counters::REPO_NESTED_MARKER_WALKS),
            0,
            "nested markers must come from the observation index, not a second walk"
        );
        assert_eq!(
            counts.get(counters::REPO_MEMBERSHIP_GLOB_WALKS),
            0,
            "membership globs must query observed manifest dirs, not walk prefix trees"
        );
        assert!(
            package_names(&repo).contains(&"alpha".to_string()),
            "the globbed members must still be found: {:?}",
            package_names(&repo)
        );
    }

    /// R5's headline: every unique boundary is enriched exactly once.
    ///
    /// Full detection used to enrich each package **twice** — once by the
    /// workspace detector and once by the full-mode manifest scan, which
    /// re-discovers each member inside its own subtree — and then dropped the
    /// duplicate in `merge_packages`. The entire second enrichment (manifest
    /// reads, ecosystem probes, the per-package test-runner search) was
    /// discarded work, invisible in the output.
    ///
    /// Asserting enrichments **equals** the package count is what makes that
    /// unrepresentable: seeds are merged before enrichment, so a re-introduced
    /// duplicate discovery cannot hide behind a post-hoc merge.
    #[test]
    fn every_unique_boundary_is_enriched_exactly_once() {
        let dir = workspace_fixture();
        let (repo, counts) = testing::measure(|| detect_repo_inner(dir.path(), false));
        let (repo, _inventory) = repo.expect("detection should succeed");
        let repo = repo.expect("the fixture is a workspace");
        let package_count = repo.packages.as_ref().expect("packages").len() as u64;

        assert!(package_count > 0, "fixture must discover packages");
        assert_eq!(
            counts.get(counters::REPO_PACKAGE_ENRICHMENTS),
            package_count,
            "each of the {package_count} boundaries must be enriched once, not once \
             per detector that resolved it; counters were {:?}",
            counts.all()
        );
    }

    /// R5.5-R5.6 — every inheriting member shares the root manifest parse.
    #[test]
    fn inherited_cargo_root_manifest_is_parsed_once_per_detection() {
        const MEMBERS: usize = 4;
        let dir = inherited_cargo_workspace(MEMBERS, false);
        let (result, counts) = testing::measure(|| detect_repo_inner(dir.path(), true));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a Cargo workspace");
        let packages = repo.packages.as_deref().expect("package catalog");

        assert_eq!(packages.len(), MEMBERS);
        assert!(
            packages
                .iter()
                .all(|package| package.version.as_deref() == Some("9.9.9"))
        );
        assert_eq!(
            counts.get(counters::REPO_MANIFEST_PARSES),
            MEMBERS as u64 + 1,
            "the root and each member manifest must each parse once: {:?}",
            counts.all()
        );
        assert_eq!(
            counts.get(counters::FS_FILE_OPENS),
            MEMBERS as u64 + 1,
            "unique manifests only; structure reads no Cargo.lock: {:?}",
            counts.all()
        );
        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 0);
    }

    fn observation(
        status: LockfileStatus,
        paths: &[&str],
        reason: Option<crate::filesystem::repo::LockfileReason>,
        missing: &[&str],
    ) -> crate::filesystem::repo::LockfileObservation {
        crate::filesystem::repo::LockfileObservation {
            status,
            paths: paths.iter().map(|path| (*path).to_owned()).collect(),
            reason,
            extra: Vec::new(),
            missing: missing.iter().map(|path| (*path).to_owned()).collect(),
        }
    }

    #[test]
    fn absent_cargo_lock_is_one_probe_and_no_read() {
        let dir = inherited_cargo_workspace(2, false);
        let request = RepoRequest::structure().with_lockfile_provenance(true);

        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a Cargo workspace");

        // `Cargo.lock`, plus the Yarn and Bun detectors' marker probes
        // (`yarn.lock`, `bun.lock`, `bun.lockb`) sharing the same cache, plus
        // the three standalone candidates (`composer.lock`, `pdm.lock`,
        // `poetry.lock`) at the root and both member roots.
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PROBES), 13, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 0, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 0, "{:?}", counts.all());
        assert_eq!(repo.monorepo_layers.len(), 1);
        assert_eq!(
            repo.monorepo_layers[0].lockfile,
            observation(LockfileStatus::Absent, &[], None, &[])
        );
    }

    const INHERITED_CARGO_LOCK: &str = "version = 3\n\n\
         [[package]]\nname = \"member-0\"\nversion = \"9.9.9\"\n\n\
         [[package]]\nname = \"member-1\"\nversion = \"9.9.9\"\n\n\
         [[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n";

    /// Corroboration and dependency enrichment share one `Cargo.lock` read and
    /// parse, and Cargo's subset evidence never upgrades provenance (R1).
    #[test]
    fn cargo_lock_is_shared_by_corroboration_and_dependency_enrichment() {
        use crate::filesystem::repo::LockfileReason;
        use crate::request::RepoDetailRequest;

        let dir = inherited_cargo_workspace(2, false);
        fs::write(dir.path().join("Cargo.lock"), INHERITED_CARGO_LOCK).expect("write Cargo.lock");
        let request = RepoRequest::focused(RepoDetailRequest::dependencies())
            .with_lockfile_provenance(true);

        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a Cargo workspace");

        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 1);
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 1);
        let layer = &repo.monorepo_layers[0];
        assert_eq!(
            layer.lockfile,
            observation(
                LockfileStatus::MembersPresent,
                &["Cargo.lock"],
                Some(LockfileReason::SubsetOnly),
                &[]
            )
        );
        assert_eq!(layer.provenance, PackageProvenance::Globbed);
        for package in repo.packages.as_deref().expect("packages") {
            assert_eq!(package.provenance, PackageProvenance::Globbed);
            assert!(
                package
                    .dependencies
                    .as_deref()
                    .is_some_and(|dependencies| dependencies.iter().any(|dependency| {
                        dependency.name == "serde"
                            && dependency.actual_version.as_deref() == Some("1.0.0")
                    })),
                "{} must resolve serde from Cargo.lock",
                package.name
            );
        }
    }

    #[test]
    fn declined_corroboration_still_resolves_dependency_versions_from_cargo_lock() {
        use crate::filesystem::repo::LockfileReason;
        use crate::request::RepoDetailRequest;

        let dir = inherited_cargo_workspace(2, false);
        fs::write(dir.path().join("Cargo.lock"), INHERITED_CARGO_LOCK).expect("write Cargo.lock");
        let request = RepoRequest::focused(RepoDetailRequest::dependencies());
        assert!(!request.wants_lockfile_provenance());

        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a Cargo workspace");

        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 1, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 1, "{:?}", counts.all());
        let layer = &repo.monorepo_layers[0];
        assert_eq!(layer.provenance, PackageProvenance::Globbed);
        assert_eq!(
            layer.lockfile,
            observation(
                LockfileStatus::NotRequested,
                &["Cargo.lock"],
                Some(LockfileReason::RequestDisabled),
                &[]
            )
        );
        for package in repo.packages.as_deref().expect("packages") {
            assert_eq!(package.provenance, PackageProvenance::Globbed);
            assert!(
                package
                    .dependencies
                    .as_deref()
                    .is_some_and(|dependencies| dependencies.iter().any(|dependency| {
                        dependency.name == "serde"
                            && dependency.actual_version.as_deref() == Some("1.0.0")
                    })),
                "{} must resolve serde from Cargo.lock",
                package.name
            );
        }
    }

    /// A root carrying a Cargo, a pnpm, and a uv workspace, each with a
    /// lockfile in its real tool's layout that records exactly its members.
    fn three_lockfile_workspace() -> TempDir {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        let write = |relative: &str, content: &str| {
            let path = root.join(relative);
            fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
            fs::write(path, content).expect("write fixture file");
        };

        write(
            "Cargo.toml",
            "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"2\"\n",
        );
        for name in ["alpha", "beta"] {
            write(
                &format!("crates/{name}/Cargo.toml"),
                &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
            );
        }
        write(
            "Cargo.lock",
            "version = 3\n\n\
             [[package]]\nname = \"alpha\"\nversion = \"0.1.0\"\n\n\
             [[package]]\nname = \"beta\"\nversion = \"0.1.0\"\n",
        );

        write("package.json", r#"{"name":"root","private":true}"#);
        write("pnpm-workspace.yaml", "packages:\n  - \"packages/*\"\n");
        for name in ["web", "ui"] {
            write(
                &format!("packages/{name}/package.json"),
                &format!(r#"{{"name":"{name}","version":"1.0.0"}}"#),
            );
        }
        write(
            "pnpm-lock.yaml",
            "lockfileVersion: '9.0'\nimporters:\n  .: {}\n  packages/web: {}\n  packages/ui: {}\n",
        );

        write(
            "pyproject.toml",
            "[project]\nname = \"root-py\"\nversion = \"0.1.0\"\n\n\
             [tool.uv.workspace]\nmembers = [\"py/*\"]\n",
        );
        for name in ["lib-a", "lib-b"] {
            write(
                &format!("py/{name}/pyproject.toml"),
                &format!("[project]\nname = \"{name}\"\nversion = \"0.1.0\"\n"),
            );
        }
        write(
            "uv.lock",
            "version = 1\nrevision = 3\n\n\
             [manifest]\nmembers = [\"lib-a\", \"lib-b\", \"root-py\"]\n\n\
             [[package]]\nname = \"lib-a\"\nversion = \"0.1.0\"\nsource = { editable = \"py/lib-a\" }\n\n\
             [[package]]\nname = \"lib-b\"\nversion = \"0.1.0\"\nsource = { editable = \"py/lib-b\" }\n\n\
             [[package]]\nname = \"root-py\"\nversion = \"0.1.0\"\nsource = { virtual = \".\" }\n",
        );
        dir
    }

    fn layer_for(repo: &RepoInfo, authority: MonorepoStandard) -> &MonorepoLayer {
        repo.monorepo_layers
            .iter()
            .find(|layer| layer.authority == authority)
            .unwrap_or_else(|| panic!("no {authority:?} layer: {:?}", repo.monorepo_layers))
    }

    /// Plan checkpoint 2: a declining structure request probes every layer's
    /// lockfile but reads and parses none.
    #[test]
    fn declining_structure_request_probes_but_reads_and_parses_no_lockfile() {
        use crate::filesystem::repo::LockfileReason;

        let dir = three_lockfile_workspace();
        let request = RepoRequest::structure();

        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a workspace");

        assert!(
            !counts.all().contains_key(counters::REPO_LOCKFILE_READS),
            "an absent counter is the zero-read proof: {:?}",
            counts.all()
        );
        assert!(
            !counts.all().contains_key(counters::REPO_LOCKFILE_PARSES),
            "{:?}",
            counts.all()
        );
        // The three layer lockfiles, plus the Yarn and Bun detectors' marker
        // probes (`yarn.lock`, `bun.lock`, `bun.lockb`) at the root and at
        // both nested `package.json` directories. Those nine probes predate
        // corroboration and now share its cache. The new work is the three
        // layer probes and the three standalone candidates (`composer.lock`,
        // `pdm.lock`, `poetry.lock`) at the root and each of the six package
        // roots.
        assert_eq!(
            counts.get(counters::REPO_LOCKFILE_PROBES),
            33,
            "{:?}",
            counts.all()
        );
        assert_eq!(repo.monorepo_layers.len(), 3, "{:?}", repo.monorepo_layers);
        for (authority, lockfile) in [
            (MonorepoStandard::CargoWorkspace, "Cargo.lock"),
            (MonorepoStandard::PnpmWorkspaces, "pnpm-lock.yaml"),
            (MonorepoStandard::UvWorkspace, "uv.lock"),
        ] {
            let layer = layer_for(&repo, authority);
            assert_eq!(
                layer.lockfile,
                observation(
                    LockfileStatus::NotRequested,
                    &[lockfile],
                    Some(LockfileReason::RequestDisabled),
                    &[]
                ),
                "{authority:?}"
            );
            assert_ne!(layer.provenance, PackageProvenance::Lockfile, "{layer:?}");
        }
        for package in repo.packages.as_deref().expect("packages") {
            assert_ne!(package.provenance, PackageProvenance::Lockfile, "{package:?}");
        }
    }

    /// Each lockfile is read and parsed once; pnpm and uv match and upgrade
    /// only the packages their own layer owns, while Cargo's subset evidence
    /// leaves its packages manifest-derived.
    #[test]
    fn opted_in_structure_request_corroborates_every_lockfile_once() {
        use crate::filesystem::repo::LockfileReason;

        let dir = three_lockfile_workspace();
        let request = RepoRequest::structure().with_lockfile_provenance(true);

        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a workspace");

        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 3, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 3, "{:?}", counts.all());
        assert_eq!(repo.monorepo_layers.len(), 3, "{:?}", repo.monorepo_layers);

        let cargo = layer_for(&repo, MonorepoStandard::CargoWorkspace);
        assert_eq!(
            cargo.lockfile,
            observation(
                LockfileStatus::MembersPresent,
                &["Cargo.lock"],
                Some(LockfileReason::SubsetOnly),
                &[]
            )
        );
        assert_eq!(cargo.provenance, PackageProvenance::Globbed);
        for (authority, lockfile) in [
            (MonorepoStandard::PnpmWorkspaces, "pnpm-lock.yaml"),
            (MonorepoStandard::UvWorkspace, "uv.lock"),
        ] {
            let layer = layer_for(&repo, authority);
            assert_eq!(
                layer.lockfile,
                observation(LockfileStatus::Match, &[lockfile], None, &[]),
                "{authority:?}"
            );
            assert_eq!(layer.provenance, PackageProvenance::Lockfile, "{layer:?}");
        }
        for package in repo.packages.as_deref().expect("packages") {
            let expected = if package.standard == MonorepoStandard::CargoWorkspace {
                PackageProvenance::Globbed
            } else {
                PackageProvenance::Lockfile
            };
            assert_eq!(package.provenance, expected, "{package:?}");
        }
    }

    /// A pnpm workspace with two members and `lockfile` as its lockfile.
    fn pnpm_workspace(lockfile: Option<&str>) -> TempDir {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(root.join("package.json"), r#"{"name":"root","private":true}"#)
            .expect("write package.json");
        fs::write(root.join("pnpm-workspace.yaml"), "packages:\n  - \"packages/*\"\n")
            .expect("write pnpm workspace");
        for name in ["web", "ui"] {
            let member = root.join("packages").join(name);
            fs::create_dir_all(&member).expect("create member");
            fs::write(
                member.join("package.json"),
                format!(r#"{{"name":"{name}","version":"1.0.0"}}"#),
            )
            .expect("write member package.json");
        }
        if let Some(lockfile) = lockfile {
            fs::write(root.join("pnpm-lock.yaml"), lockfile).expect("write pnpm-lock.yaml");
        }
        dir
    }

    fn corroborate(root: &Path) -> (RepoInfo, testing::WorkCounts) {
        let request = RepoRequest::structure().with_lockfile_provenance(true);
        let (result, counts) = testing::measure(|| detect_repo_inner_with_request(root, &request));
        let (repo, _) = result.expect("detection should succeed");
        (repo.expect("fixture is a workspace"), counts)
    }

    /// R9: a metadata failure injected through the store's probe seam is
    /// `unreadable`, never `absent`, and nothing is read.
    #[test]
    fn a_metadata_failure_is_unreadable_and_reads_nothing() {
        use crate::filesystem::repo::LockfileReason;

        let dir = pnpm_workspace(Some("lockfileVersion: '9.0'\nimporters:\n  .: {}\n"));
        let _failure = super::super::lockfile::test_seam::fail_metadata(
            &dir.path().join("pnpm-lock.yaml"),
            std::io::ErrorKind::PermissionDenied,
        );

        let (repo, counts) = corroborate(dir.path());

        let layer = layer_for(&repo, MonorepoStandard::PnpmWorkspaces);
        assert_eq!(
            layer.lockfile,
            observation(
                LockfileStatus::Unreadable,
                &[],
                Some(LockfileReason::MetadataFailed),
                &[]
            )
        );
        assert_eq!(layer.provenance, PackageProvenance::Globbed);
        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 0, "{:?}", counts.all());
    }

    /// R9: a directory in place of the lockfile is present by metadata and
    /// then fails to read, on every OS.
    #[test]
    fn a_directory_in_place_of_the_lockfile_is_a_read_failure() {
        use crate::filesystem::repo::LockfileReason;

        let dir = pnpm_workspace(None);
        fs::create_dir(dir.path().join("pnpm-lock.yaml")).expect("create directory");

        let (repo, counts) = corroborate(dir.path());

        assert_eq!(
            layer_for(&repo, MonorepoStandard::PnpmWorkspaces).lockfile,
            observation(
                LockfileStatus::Unreadable,
                &["pnpm-lock.yaml"],
                Some(LockfileReason::ReadFailed),
                &[]
            )
        );
        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 1, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 0, "{:?}", counts.all());
    }

    #[test]
    fn a_malformed_pnpm_lockfile_is_a_parse_failure() {
        use crate::filesystem::repo::LockfileReason;

        let dir = pnpm_workspace(Some("lockfileVersion: '9.0'\nimporters:\n  .: {\n"));

        let (repo, counts) = corroborate(dir.path());

        assert_eq!(
            layer_for(&repo, MonorepoStandard::PnpmWorkspaces).lockfile,
            observation(
                LockfileStatus::Unreadable,
                &["pnpm-lock.yaml"],
                Some(LockfileReason::ParseFailed),
                &[]
            )
        );
        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 1);
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 1);
    }

    /// Presence, read, and parse failures are all cached for the request.
    #[test]
    fn the_store_caches_lockfile_presence_and_failures() {
        let dir = TempDir::new().expect("tempdir");
        let malformed = dir.path().join("pnpm-lock.yaml");
        fs::write(&malformed, "lockfileVersion: '9.0'\nimporters: [\n").expect("write lockfile");
        let absent = dir.path().join("uv.lock");
        let manifests = ManifestStore::default();

        let (_, counts) = testing::measure(|| {
            for _ in 0..3 {
                assert!(matches!(
                    manifests.lockfile(&malformed, Format::Pnpm),
                    Err(LockfileFailure::Parse(_))
                ));
                assert_eq!(
                    manifests.lockfile(&absent, Format::Uv),
                    Err(LockfileFailure::Absent)
                );
                assert!(manifests.cargo_lock(&dir.path().join("Cargo.lock")).is_none());
            }
        });

        assert_eq!(counts.get(counters::REPO_LOCKFILE_PROBES), 3, "{:?}", counts.all());
        assert_eq!(counts.get(counters::FS_METADATA_PROBES), 3, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_READS), 1, "{:?}", counts.all());
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 1, "{:?}", counts.all());
    }

    /// R10: a member manifest that fails to parse leaves the manifest-side
    /// set incomplete, which is never read as a missing member.
    #[test]
    fn an_unparseable_cargo_member_is_incomplete_manifest_discovery() {
        use crate::filesystem::repo::LockfileReason;

        let dir = inherited_cargo_workspace(2, false);
        fs::write(dir.path().join("Cargo.lock"), INHERITED_CARGO_LOCK).expect("write Cargo.lock");
        fs::write(
            dir.path().join("crates/member-1/Cargo.toml"),
            "[package\nname = \"member-1\"\n",
        )
        .expect("write malformed member");

        let (repo, _) = corroborate(dir.path());

        assert_eq!(
            repo.monorepo_layers[0].lockfile,
            observation(
                LockfileStatus::Unverifiable,
                &["Cargo.lock"],
                Some(LockfileReason::IncompleteManifestDiscovery),
                &[]
            )
        );
    }

    #[test]
    fn an_orchestrator_only_root_has_no_layer_to_observe() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(dir.path().join("nx.json"), "{}").expect("write nx.json");
        fs::write(dir.path().join("package-lock.json"), "{}").expect("write lockfile");

        let request = RepoRequest::full();
        let (repo, _) = detect_repo_inner_with_request(dir.path(), &request)
            .expect("detection should succeed");

        if let Some(repo) = repo {
            assert!(repo.monorepo_layers.is_empty(), "{:?}", repo.monorepo_layers);
        }
    }

    #[test]
    fn root_scoped_test_runner_config_is_observed_once_per_detection() {
        use crate::programs::enums::TestRunner;
        use crate::request::RepoDetailRequest;

        let dir = inherited_cargo_workspace(4, true);
        let request = RepoRequest::focused(RepoDetailRequest::test_runners());
        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a Cargo workspace");

        assert_eq!(counts.get(counters::REPO_ROOT_CONFIG_PROBES), 1);
        assert!(
            repo.packages
                .as_deref()
                .expect("packages")
                .iter()
                .all(|package| package.test_runners.iter().any(|usage| {
                    usage.runner == TestRunner::Nextest
                        && matches!(
                            &usage.source,
                            crate::filesystem::repo::test_runner_usage::TestRunnerSource::Config {
                                path,
                                ..
                            } if path == ".config/nextest.toml"
                        )
                }))
        );
    }

    #[test]
    fn absent_root_scoped_test_runner_config_is_cached_for_the_detection() {
        use crate::programs::enums::TestRunner;
        use crate::request::RepoDetailRequest;

        let dir = inherited_cargo_workspace(4, false);
        let request = RepoRequest::focused(RepoDetailRequest::test_runners());
        let (result, counts) =
            testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("fixture is a Cargo workspace");

        assert_eq!(
            counts.get(counters::REPO_ROOT_CONFIG_PROBES),
            2,
            "nextest has two root config candidates; each must be observed once, not once per member"
        );
        assert!(repo.packages.as_deref().expect("packages").iter().all(
            |package| package.test_runners.iter().any(|usage| {
                usage.runner == TestRunner::CargoTest
                    && matches!(
                        usage.source,
                        crate::filesystem::repo::test_runner_usage::TestRunnerSource::EcosystemDefault
                    )
            })
        ));
    }

    #[test]
    fn nested_cargo_inheritance_uses_each_seed_owner_root() {
        let dir = nested_cargo_workspaces();
        let (result, counts) = testing::measure(|| detect_repo_inner(dir.path(), true));
        let (repo, _) = result.expect("detection should succeed");
        let repo = repo.expect("nested Cargo workspaces should be detected");
        let packages = repo.packages.as_deref().expect("packages");

        let version = |name: &str| {
            packages
                .iter()
                .find(|package| package.name == name)
                .and_then(|package| package.version.as_deref())
        };
        assert_eq!(version("core"), Some("1.2.3"));
        assert_eq!(version("xtask"), Some("7.8.9"));
        assert_eq!(
            counts.get(counters::REPO_MANIFEST_PARSES),
            4,
            "two roots and two members must each parse once: {:?}",
            counts.all()
        );
    }

    /// R5.4 — structure mode stops before every enrichment-only detail phase.
    #[test]
    fn structure_mode_performs_zero_enrichment_work() {
        let dir = workspace_fixture();
        let (result, counts) = testing::measure(|| detect_repo_inner(dir.path(), true));
        let (repo, inventory) = result.expect("structure detection should succeed");
        let repo = repo.expect("fixture is a workspace");
        let packages = repo.packages.as_ref().expect("package catalog");

        assert_eq!(
            counts.get(counters::REPO_PACKAGE_ENRICHMENTS),
            0,
            "structure must not enter package enrichment: {:?}",
            counts.all()
        );
        assert_eq!(counts.get(counters::REPO_LOCKFILE_PARSES), 0);
        assert_eq!(counts.get(counters::REPO_CONFIG_PARSES), 0);
        assert_eq!(counts.get(counters::FS_INVENTORY_ACCEPTED), 0);
        assert!(inventory.is_none());

        for package in packages {
            assert!(!package.name.is_empty(), "identity must remain populated");
            assert_eq!(package.primary_language, None);
            assert!(package.secondary_languages.is_empty());
            assert!(package.languages.is_empty());
            assert!(package.frameworks.is_empty());
            assert!(package.file_associations.is_empty());
            assert!(package.configuration.is_empty());
            assert!(package.documentation.is_empty());
            assert!(package.command_runner.is_empty());
            assert!(package.package_managers.is_empty());
            assert!(package.test_runners.is_empty());
            assert!(package.features.is_empty());
            assert!(package.depends_on.is_empty());
            assert!(package.used_by.is_empty());
            assert!(package.dependencies.is_none());
            assert!(package.dev_dependencies.is_none());
            assert!(package.peer_dependencies.is_none());
            assert!(package.optional_dependencies.is_none());
        }
    }

    #[test]
    fn focused_requests_populate_only_the_selected_package_detail() {
        use crate::request::RepoDetailRequest;

        let dir = workspace_fixture();
        let cases = [
            (RepoDetailRequest::package_managers(), (true, false, false)),
            (RepoDetailRequest::dependencies(), (false, true, false)),
            (RepoDetailRequest::test_runners(), (false, false, true)),
        ];

        for (details, expected) in cases {
            let request = RepoRequest::focused(details);
            let (result, counts) =
                testing::measure(|| detect_repo_inner_with_request(dir.path(), &request));
            let (repo, inventory) = result.expect("focused detection should succeed");
            let repo = repo.expect("fixture is a workspace");
            let alpha = repo
                .packages
                .as_deref()
                .expect("packages")
                .iter()
                .find(|package| package.name == "alpha")
                .expect("alpha package");

            assert_eq!(
                (
                    !alpha.package_managers.is_empty(),
                    alpha
                        .dependencies
                        .as_ref()
                        .is_some_and(|deps| !deps.is_empty()),
                    !alpha.test_runners.is_empty(),
                ),
                expected
            );
            assert!(alpha.features.is_empty());
            assert!(alpha.languages.is_empty());
            assert!(alpha.frameworks.is_empty());
            assert!(alpha.file_associations.is_empty());
            assert!(inventory.is_none());
            assert_eq!(counts.get(counters::FS_INVENTORY_ACCEPTED), 0);
        }
    }

    /// R4.2 — integrated and standalone full detection must agree.
    ///
    /// They now share one evidence model, so a divergence here means one of the
    /// two routes is observing something the other is not.
    #[test]
    fn integrated_and_standalone_full_detection_agree() {
        use crate::filesystem::detect_filesystem_with_request;
        use crate::request::{FilesystemRequest, RepoRequest};

        let dir = workspace_fixture();

        let (standalone, standalone_inventory) =
            detect_repo_inner(dir.path(), false).expect("standalone detection");
        let standalone = standalone.expect("the fixture is a workspace");

        let integrated = detect_filesystem_with_request(
            dir.path(),
            &FilesystemRequest::new()
                .without_git()
                .repo(RepoRequest::full())
                .without_docs()
                .without_formatting(),
        )
        .expect("integrated detection");

        assert_eq!(
            serde_json::to_value(&standalone).expect("serialize standalone"),
            serde_json::to_value(integrated.repo.as_ref().expect("repo was requested"))
                .expect("serialize integrated"),
            "integrated and standalone full detection must return equivalent topology, \
             nested workspaces, solutions, and leaf packages"
        );

        // Both a solution and a nested workspace resolve here, so the equality
        // above is over a topology with something to disagree about.
        let authorities: Vec<_> = standalone
            .monorepo_layers
            .iter()
            .map(|layer| layer.authority)
            .collect();
        assert!(
            authorities.contains(&MonorepoStandard::DotNetSolution)
                && authorities.contains(&MonorepoStandard::PnpmWorkspaces),
            "the fixture must exercise a solution and a nested workspace; authorities were \
             {authorities:?}"
        );

        let (standalone_files, _) = crate::filesystem::file_types::summarize_file_inventory(
            &standalone_inventory.expect("full detection returns its inventory"),
        );
        assert_eq!(
            serde_json::to_value(&standalone_files).expect("serialize standalone inventory"),
            serde_json::to_value(integrated.files.as_ref().expect("inventory was requested"))
                .expect("serialize integrated inventory"),
            "both routes must project the same inventory from their one observation"
        );
    }

    /// The nested pnpm workspace is real evidence, not an artifact of the
    /// fallback walk — it must survive being derived from the index.
    #[test]
    fn nested_workspaces_are_discovered_from_observed_markers() {
        let dir = workspace_fixture();
        let (repo, counts) = testing::measure(|| detect_repo_inner(dir.path(), false));
        let (repo, _) = repo.expect("detection should succeed");
        let repo = repo.expect("the fixture is a workspace");

        assert_eq!(counts.get(counters::REPO_NESTED_MARKER_WALKS), 0);
        assert!(
            repo.monorepo_layers
                .iter()
                .any(|layer| layer.authority == MonorepoStandard::PnpmWorkspaces),
            "the nested pnpm workspace must be discovered from observed marker evidence; \
             layers were {:?}",
            repo.monorepo_layers
                .iter()
                .map(|layer| layer.authority)
                .collect::<Vec<_>>()
        );
    }

    /// R4.5 — structure-only keeps the smallest evidence set Phase 2 gave it.
    ///
    /// It consumes no manifest index, inventory, or docs, so building the
    /// observation index for it would classify every file in the tree for
    /// evidence it discards. Its fallback walk is explicit rather than silent.
    #[test]
    fn structure_only_detection_uses_the_explicit_marker_fallback() {
        let dir = workspace_fixture();
        let (repo, counts) = testing::measure(|| detect_repo_inner(dir.path(), true));
        let (repo, inventory) = repo.expect("detection should succeed");
        repo.expect("the fixture is a workspace");

        assert!(inventory.is_none(), "structure mode collects no inventory");
        assert_eq!(
            counts.get(counters::FS_WALK_STARTS),
            0,
            "structure mode must not build the observation index; counters were {:?}",
            counts.all()
        );
        assert_eq!(
            counts.get(counters::REPO_NESTED_MARKER_WALKS),
            1,
            "structure mode's marker walk must be visible, not silent"
        );
        assert_eq!(
            counts.get(counters::FS_INVENTORY_ACCEPTED),
            0,
            "structure mode must classify nothing"
        );
    }

    /// The `has_workspace_marker` gate: a full `detect_repo` over a directory
    /// that cannot be a workspace root must not classify its contents.
    ///
    /// This is what keeps `detect_repo` on a large system temp dir cheap, and
    /// routing standalone detection through the observation builder must not
    /// regress it.
    #[test]
    fn markerless_root_is_not_observed() {
        let dir = TempDir::new().expect("tempdir");
        fs::write(dir.path().join("notes.txt"), "not a manifest\n").expect("write");

        let (result, counts) = testing::measure(|| detect_repo_inner(dir.path(), false));
        let (repo, _) = result.expect("detection should succeed");
        assert!(repo.is_none(), "a markerless directory is not a repository");

        assert_eq!(
            counts.get(counters::FS_WALK_STARTS),
            0,
            "a directory with no workspace marker must not be observed; counters were {:?}",
            counts.all()
        );
        assert_eq!(
            counts.get(counters::FS_INVENTORY_ACCEPTED),
            0,
            "nothing may be classified for a directory that cannot be a workspace root"
        );
    }

    /// `ManifestIndex::build`'s parallel workers must report their reads.
    ///
    /// Its walker carried no `WorkerCollector`, so every `is_generated_manifest`
    /// read it performed landed in a thread-local buffer nothing ever drained.
    /// Phase 1 closed this class of defect for the shared walk and the Rayon
    /// pools but did not reach this walker, so the archived Phase 1 baselines
    /// under-report `file_opens`/`bytes_read` for every case that built the
    /// index. Without this, `observing_once_changes_work_not_results` would
    /// read a phantom +3 opens for the arm that is doing strictly less work.
    #[test]
    fn manifest_index_build_reports_its_reads() {
        let dir = workspace_fixture();
        let ((), counts) = testing::measure(|| {
            ManifestIndex::build(dir.path());
        });

        assert!(
            counts.get(counters::FS_FILE_OPENS) > 0,
            "the index reads every Cargo.toml to screen generated manifests; those              reads must appear in the report. counters were {:?}",
            counts.all()
        );
        assert!(counts.get(counters::FS_BYTES_READ) > 0);
    }

    /// The observation index must change work, not results.
    ///
    /// Both arms run in the same process on the same tree, so this is a
    /// drift-free comparison rather than a cross-run one. The pre-index path is
    /// still reachable by construction: `detect_repo_inner_with_shared` with no
    /// evidence is exactly what standalone full detection used to do.
    #[test]
    fn observing_once_changes_work_not_results() {
        let dir = workspace_fixture();

        let (unshared, unshared_counts) = testing::measure(|| {
            detect_repo_inner_with_shared(dir.path(), false, RepoEvidence::default())
        });
        let (shared, shared_counts) = testing::measure(|| detect_repo_inner(dir.path(), false));

        let (unshared_repo, _) = unshared.expect("unshared detection");
        let (shared_repo, _) = shared.expect("shared detection");
        assert_eq!(
            serde_json::to_value(unshared_repo.expect("workspace")).expect("serialize"),
            serde_json::to_value(shared_repo.expect("workspace")).expect("serialize"),
            "routing through the observation index must not change results"
        );

        // The saving: three whole-tree enumerations become one. `read_dirs`
        // falls by the manifest index's walk, the nested-marker walk, and the
        // membership-glob subtree walks; `metadata_probes` falls by the
        // `dir_has_manifest` probe storm those glob walks performed.
        assert_eq!(shared_counts.get(counters::REPO_NESTED_MARKER_WALKS), 0);
        assert_eq!(shared_counts.get(counters::REPO_MEMBERSHIP_GLOB_WALKS), 0);
        assert!(
            unshared_counts.get(counters::REPO_NESTED_MARKER_WALKS) > 0
                && unshared_counts.get(counters::REPO_MEMBERSHIP_GLOB_WALKS) > 0,
            "the pre-index arm must actually perform the walks this phase removes,              or the comparison proves nothing"
        );
        assert!(
            shared_counts.get(counters::FS_READ_DIRS) < unshared_counts.get(counters::FS_READ_DIRS),
            "observing once must enumerate fewer directories: {} -> {}",
            unshared_counts.get(counters::FS_READ_DIRS),
            shared_counts.get(counters::FS_READ_DIRS)
        );
        assert!(
            shared_counts.get(counters::FS_METADATA_PROBES)
                < unshared_counts.get(counters::FS_METADATA_PROBES),
            "dropping the per-candidate manifest probes must lower metadata probes"
        );

        // Reading is unchanged: the same manifests are read the same number of
        // times, just from one walk instead of three.
        assert_eq!(
            shared_counts.get(counters::FS_FILE_OPENS),
            unshared_counts.get(counters::FS_FILE_OPENS),
            "observing once must not change how many files are read"
        );
        assert_eq!(
            shared_counts.get(counters::REPO_MANIFEST_PARSES),
            unshared_counts.get(counters::REPO_MANIFEST_PARSES),
        );
        assert_eq!(
            shared_counts.get(counters::FS_INVENTORY_ACCEPTED),
            unshared_counts.get(counters::FS_INVENTORY_ACCEPTED),
        );
    }

    /// R4.4 — committed-marker ignore semantics survive the index.
    ///
    /// `detect_repo_structure` already covers this for the fallback walk
    /// (`test_gitignored_nested_marker_is_not_detected`). Full detection now
    /// reads markers from the observation index instead, so the same semantics
    /// need their own assertion on this path: the shared walk honors
    /// `git_ignore`, exactly as `walk_for_nested_markers` does.
    #[test]
    fn gitignored_markers_are_absent_from_observed_evidence() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        git2::Repository::init(root).expect("init repo");

        fs::write(
            root.join("Cargo.toml"),
            "[workspace]\nmembers = [\"crates/*\"]\n",
        )
        .expect("write root manifest");
        let member = root.join("crates").join("alpha");
        fs::create_dir_all(&member).expect("create member");
        fs::write(
            member.join("Cargo.toml"),
            "[package]\nname = \"alpha\"\nversion = \"0.1.0\"\n",
        )
        .expect("write member manifest");

        fs::write(root.join(".gitignore"), "web/\n").expect("write gitignore");
        let web = root.join("web");
        fs::create_dir_all(&web).expect("create ignored dir");
        fs::write(web.join("pnpm-workspace.yaml"), "packages:\n  - '*'\n")
            .expect("write ignored marker");

        let view = crate::filesystem::system_view::build_filesystem_system_view(
            root,
            crate::filesystem::system_view::SharedWalkOptions::full_repo(),
        );
        let markers = view.nested_markers.as_ref().expect("markers requested");
        assert!(
            !markers.iter().any(|path| path.starts_with(&web)),
            "a gitignored marker must not become observed evidence; markers were {markers:?}"
        );
    }

    /// R4.4 — the shared walk prunes the same directory names repo detection
    /// has always pruned, so a vendored tree cannot inject marker evidence.
    #[test]
    fn pruned_directories_yield_no_evidence() {
        let dir = TempDir::new().expect("tempdir");
        let root = dir.path();
        fs::write(root.join("Cargo.toml"), "[workspace]\nmembers = []\n")
            .expect("write root manifest");

        let vendored = root.join("node_modules").join("dep");
        fs::create_dir_all(&vendored).expect("create vendored dir");
        fs::write(vendored.join("package.json"), "{\"name\": \"dep\"}\n")
            .expect("write vendored marker");

        let view = crate::filesystem::system_view::build_filesystem_system_view(
            root,
            crate::filesystem::system_view::SharedWalkOptions::full_repo(),
        );

        // The root `Cargo.toml` is legitimately observed — marker evidence is
        // collected for the whole tree and the root exception is applied later,
        // when candidates are grouped. Only the pruned subtree must be absent.
        let pruned = root.join("node_modules");
        let markers = view.nested_markers.as_ref().expect("markers requested");
        assert!(
            !markers.iter().any(|path| path.starts_with(&pruned)),
            "a marker inside a pruned directory must not be observed; markers were {markers:?}"
        );
        let dirs = view
            .manifest_dirs
            .as_ref()
            .expect("manifest dirs requested");
        assert!(
            !dirs.iter().any(|path| path.starts_with(&pruned)),
            "a pruned directory must not contribute manifest evidence; dirs were {dirs:?}"
        );
    }

    /// R4.6 — the index retains evidence, never entries or file bodies, and is
    /// bounded by the same inventory cap as every other classification path.
    #[test]
    fn observed_evidence_is_bounded_by_the_inventory_cap() {
        let dir = workspace_fixture();
        let view = crate::filesystem::system_view::build_filesystem_system_view(
            dir.path(),
            crate::filesystem::system_view::SharedWalkOptions::full_repo(),
        );

        let inventory = view.inventory.as_ref().expect("inventory requested");
        assert!(inventory.classifications.len() <= MAX_FILES);
        assert!(!inventory.truncated, "the fixture is far below the cap");

        let markers = view.nested_markers.as_ref().expect("markers requested");
        assert!(
            markers
                .iter()
                .any(|path| path.ends_with("web/pnpm-workspace.yaml")),
            "the nested marker must be observed; markers were {markers:?}"
        );
        assert!(
            markers.iter().all(|path| path.is_absolute()),
            "marker evidence must stay native absolute paths"
        );

        let dirs = view
            .manifest_dirs
            .as_ref()
            .expect("manifest dirs requested");
        assert!(
            dirs.windows(2).all(|w| w[0] < w[1]),
            "manifest dirs must be sorted and deduped for prefix queries"
        );
    }
}
