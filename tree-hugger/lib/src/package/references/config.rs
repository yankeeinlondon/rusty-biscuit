//! The package configuration a resolver reads, captured once per side.
//!
//! Resolvers never read the file system: the current package's files are
//! read from disk and a base package's from its pinned tree, and both arrive
//! here as bytes, so the same loaders interpret either side.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use biscuit_file::PathIdentity;

use crate::analysis::counters::count_live_config_read;
use crate::package::manifest::{CargoBuildScript, CargoEdition, CargoManifest, RustEdition, SourceLocation, load_cargo_manifest};

/// The configuration files at a scope root that resolvers interpret.
/// [`GO_WORK`] is also looked for above the root (see
/// [`PackageConfig::read_live`]).
pub const CONFIG_FILES: &[&str] =
    &["Cargo.toml", "package.json", "tsconfig.json", "jsconfig.json", "pyproject.toml", "go.mod", "go.work", "Package.swift"];

/// The Go workspace file. Go uses the nearest one at or above the module
/// directory, so it is captured from the scope root or the nearest
/// ancestor up to the checkout root, under this one name.
pub const GO_WORK: &str = "go.work";

const CARGO: &str = "Cargo.toml";
const WORKSPACE_CARGO: &str = "workspace Cargo.toml";

type WorkspaceRead = Option<Result<Vec<u8>, ConfigLimit>>;

/// One captured configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigFile {
    /// Its file identity (current side) or checkout-joined base path.
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

/// Captured configuration by file name, with an inherited workspace
/// manifest stored separately from the package's own `Cargo.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageConfig {
    pub files: BTreeMap<String, ConfigFile>,
    /// Configuration files that exist but could not be read.
    pub unreadable: Vec<ConfigLimit>,
    /// Conventional Cargo source paths, including those excluded from analysis.
    pub cargo_target_paths: Vec<PathBuf>,
}

impl PackageConfig {
    /// Reads the configuration files present in `root`, and the nearest
    /// [`GO_WORK`] above it when `root` has none. The upward search stops
    /// at the first directory holding `.git` (the checkout root), so the
    /// base side, which can read only its tree, sees the same files. A
    /// package inheriting an edition also captures its workspace manifest.
    pub fn read_live(root: &Path) -> Self {
        Self::read_live_with(root, BTreeMap::new())
    }

    /// As [`Self::read_live`], taking each root file in `supplied` (by
    /// name) from the read that already captured it, its bytes or its read
    /// failure, instead of opening it again. A configuration file that is
    /// also a source (`Package.swift`) is thereby one snapshot for both.
    pub(crate) fn read_live_with(root: &Path, mut supplied: BTreeMap<&str, Result<Vec<u8>, String>>) -> Self {
        let mut config = Self::default();
        for name in CONFIG_FILES {
            let path = root.join(name);
            match supplied.remove(name) {
                Some(Ok(bytes)) => {
                    config.files.insert(name.to_string(), ConfigFile { path, bytes });
                }
                Some(Err(message)) => config.unreadable.push(unreadable(path, &message)),
                None => {
                    config.read_live_file(name, path);
                }
            }
        }
        let mut dir = root;
        while !config.files.contains_key(GO_WORK) && !dir.join(".git").exists() {
            let Some(parent) = dir.parent() else { break };
            dir = parent;
            if config.read_live_file(GO_WORK, dir.join(GO_WORK)) {
                break;
            }
        }
        let Ok(()) = config.capture_cargo_workspace(root, None, |path, boundary| {
            Ok::<_, std::convert::Infallible>(read_workspace_live(path, boundary))
        });
        config
    }

    /// Capture the one workspace supplying a package's inherited edition.
    /// A pinned caller supplies only Git objects, with the same selection
    /// rules as the live side.
    pub(crate) fn capture_cargo_workspace<E>(
        &mut self, root: &Path, boundary: Option<&Path>,
        mut read: impl FnMut(&Path, &Path) -> Result<WorkspaceRead, E>,
    ) -> Result<(), E> {
        let Some(file) = self.get(CARGO) else { return Ok(()) };
        // cargo_manifest reports an invalid package manifest through the
        // resolver's coverage result. It supplies no workspace selection.
        let Ok(manifest) = load_cargo_manifest(&file.path, &file.bytes) else {
            return Ok(());
        };
        let Some(package) = manifest.package.filter(|package| package.edition == CargoEdition::Workspace) else {
            return Ok(());
        };
        if manifest.workspace {
            return Ok(());
        }
        let boundary = boundary.unwrap_or_else(|| {
            root.ancestors().find(|dir| dir.join(".git").exists())
                .or_else(|| root.ancestors().last()).unwrap_or(root)
        });
        let within = PathIdentity::new(boundary);
        let explicit = package.workspace.as_deref().map(|workspace| PathIdentity::new(&root.join(workspace)));
        let candidates: Box<dyn Iterator<Item = PathBuf>> = if let Some(explicit) = &explicit {
            Box::new(explicit.strip_prefix(&within).map(|parts| {
                let mut path = boundary.to_path_buf();
                path.extend(parts);
                path.join(CARGO)
            }).into_iter())
        } else {
            Box::new(root.ancestors().skip(1).take_while(|dir| PathIdentity::new(dir).starts_with(&within))
                .map(|dir| dir.join(CARGO)))
        };
        for path in candidates {
            match read(&path, boundary)? {
                None => continue,
                Some(Err(limit)) => self.unreadable.push(limit),
                Some(Ok(bytes)) => {
                    if explicit.is_none() && load_cargo_manifest(&path, &bytes).is_ok_and(|manifest| !manifest.workspace) {
                        continue;
                    }
                    self.files.insert(WORKSPACE_CARGO.to_string(), ConfigFile { path, bytes });
                }
            }
            break;
        }
        Ok(())
    }

    /// The Cargo settings and effective package edition in this snapshot.
    pub(super) fn cargo_manifest(&self) -> Result<Option<(CargoManifest, RustEdition)>, ConfigLimit> {
        if let Some(limit) = self.unreadable.iter().find(|limit| limit.path.file_name().is_some_and(|name| name == CARGO)) {
            return Err(limit.clone());
        }
        let Some(file) = self.get(CARGO) else { return Ok(None) };
        let manifest = load_cargo_manifest(&file.path, &file.bytes).map_err(|error| ConfigLimit::from_manifest_error(&error))?;
        if let Some(package) = &manifest.package
            && let CargoBuildScript::Unsupported(limit) = &package.build
        {
            return Err(ConfigLimit::from_limitation(&file.path, limit));
        }
        let Some(package) = &manifest.package else { return Ok(None) };
        let edition = match package.edition {
            CargoEdition::Known(edition) => edition,
            CargoEdition::Workspace if manifest.workspace => workspace_edition(&manifest, file)?,
            CargoEdition::Workspace => {
                let Some(workspace) = self.get(WORKSPACE_CARGO) else {
                    return Err(cargo_limit(file, "/package/edition", "the workspace edition is unavailable in the captured configuration"));
                };
                let provider = load_cargo_manifest(&workspace.path, &workspace.bytes)
                    .map_err(|error| ConfigLimit::from_manifest_error(&error))?;
                workspace_edition(&provider, workspace)?
            }
        };
        Ok(Some((manifest, edition)))
    }

    /// Captures `path` under `name` when it is a file; whether it was found.
    fn read_live_file(&mut self, name: &str, path: PathBuf) -> bool {
        if !path.is_file() {
            return false;
        }
        count_live_config_read();
        match std::fs::read(&path) {
            Ok(bytes) => {
                self.files.insert(name.to_string(), ConfigFile { path, bytes });
            }
            Err(error) => self.unreadable.push(unreadable(path, &error)),
        }
        true
    }

    pub fn get(&self, name: &str) -> Option<&ConfigFile> {
        self.files.get(name)
    }
}

fn read_workspace_live(path: &Path, boundary: &Path) -> WorkspaceRead {
    if let Err(error) = std::fs::symlink_metadata(path) {
        return (error.kind() != std::io::ErrorKind::NotFound).then(|| Err(unreadable(path.to_path_buf(), &error)));
    }
    let result = biscuit_file::canonicalize_simplified(path).and_then(|resolved| {
        let within = PathIdentity::new(boundary);
        if !PathIdentity::new(&resolved).starts_with(&within) || resolved.ancestors().skip(1)
            .take_while(|dir| PathIdentity::new(dir) != within)
            .any(|dir| dir.join(".git").exists())
        {
            return Err(std::io::Error::other("workspace crosses the captured checkout boundary"));
        }
        count_live_config_read();
        std::fs::read(resolved)
    });
    Some(result.map_err(|error| unreadable(path.to_path_buf(), &error)))
}

fn workspace_edition(manifest: &CargoManifest, file: &ConfigFile) -> Result<RustEdition, ConfigLimit> {
    if !manifest.workspace {
        return Err(cargo_limit(file, "/workspace", "the selected manifest has no workspace"));
    }
    manifest.workspace_edition.ok_or_else(|| {
        cargo_limit(file, "/workspace/package/edition", "the workspace does not supply an edition")
    })
}

fn cargo_limit(file: &ConfigFile, pointer: &str, reason: &str) -> ConfigLimit {
    let location = std::str::from_utf8(&file.bytes).ok().and_then(|text| {
        let mut located = pointer;
        loop {
            if let Some(offset) = biscuit_file::locate_toml(text, located) {
                return biscuit_file::source_position(text, offset).map(|(line, column)| SourceLocation { line, column });
            }
            located = located.rsplit_once('/')?.0;
        }
    });
    ConfigLimit { path: file.path.clone(), pointer: pointer.to_owned(), location, reason: reason.to_owned() }
}

pub(super) fn unreadable(path: PathBuf, error: &dyn std::fmt::Display) -> ConfigLimit {
    ConfigLimit { path, pointer: String::new(), location: None, reason: format!("cannot be read: {error}") }
}

/// A configuration input that limited a resolver: malformed, unreadable, or
/// a valid form the resolver does not model. Every proof that would depend
/// on it is withheld.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigLimit {
    pub path: PathBuf,
    /// The JSON pointer or TOML key path of the input; empty for the whole
    /// document.
    pub pointer: String,
    pub location: Option<SourceLocation>,
    pub reason: String,
}

impl ConfigLimit {
    /// The limit a [`ManifestError`](crate::package::manifest::ManifestError)
    /// or [`Limitation`](crate::package::manifest::Limitation) describes.
    pub fn from_manifest_error(error: &crate::package::manifest::ManifestError) -> Self {
        use crate::package::manifest::ManifestError;
        match error {
            ManifestError::Invalid { path, pointer, location, message } => Self {
                path: path.clone(),
                pointer: pointer.clone(),
                location: *location,
                reason: message.clone(),
            },
            ManifestError::Read { path, source } => {
                Self { path: path.clone(), pointer: String::new(), location: None, reason: format!("cannot be read: {source}") }
            }
        }
    }

    pub fn from_limitation(path: &Path, limitation: &crate::package::manifest::Limitation) -> Self {
        Self {
            path: path.to_path_buf(),
            pointer: limitation.pointer.clone(),
            location: limitation.location,
            reason: limitation.reason.clone(),
        }
    }
}
