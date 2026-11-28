//! The package configuration a resolver reads, captured once per side.
//!
//! Resolvers never read the file system: the current package's files are
//! read from disk and a base package's from its pinned tree, and both arrive
//! here as bytes, so the same loaders interpret either side.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::analysis::counters::count_live_config_read;
use crate::package::manifest::SourceLocation;

/// The configuration files at a scope root that resolvers interpret.
/// [`GO_WORK`] is also looked for above the root (see
/// [`PackageConfig::read_live`]).
pub const CONFIG_FILES: &[&str] =
    &["Cargo.toml", "package.json", "tsconfig.json", "jsconfig.json", "pyproject.toml", "go.mod", "go.work", "Package.swift"];

/// The Go workspace file. Go uses the nearest one at or above the module
/// directory, so it is captured from the scope root or the nearest
/// ancestor up to the checkout root, under this one name.
pub const GO_WORK: &str = "go.work";

/// One captured configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigFile {
    /// Its file identity (current side) or checkout-joined base path.
    pub path: PathBuf,
    pub bytes: Vec<u8>,
}

/// The [`CONFIG_FILES`] present at one scope root, by file name.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackageConfig {
    pub files: BTreeMap<String, ConfigFile>,
    /// Configuration files that exist but could not be read.
    pub unreadable: Vec<ConfigLimit>,
}

impl PackageConfig {
    /// Reads the configuration files present in `root`, and the nearest
    /// [`GO_WORK`] above it when `root` has none. The upward search stops
    /// at the first directory holding `.git` (the checkout root), so the
    /// base side, which can read only its tree, sees the same files.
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
        config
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

fn unreadable(path: PathBuf, error: &dyn std::fmt::Display) -> ConfigLimit {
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
