//! The package configuration a resolver reads, captured once per side.
//!
//! Resolvers never read the file system: the current package's files are
//! read from disk and a base package's from its pinned tree, and both arrive
//! here as bytes, so the same loaders interpret either side.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::package::manifest::SourceLocation;

/// The configuration files at a scope root that resolvers interpret.
pub const CONFIG_FILES: &[&str] = &["Cargo.toml", "package.json", "tsconfig.json", "jsconfig.json", "pyproject.toml"];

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
    /// Reads the configuration files present in `root`.
    pub fn read_live(root: &Path) -> Self {
        let mut config = Self::default();
        for name in CONFIG_FILES {
            let path = root.join(name);
            if !path.is_file() {
                continue;
            }
            match std::fs::read(&path) {
                Ok(bytes) => {
                    config.files.insert((*name).to_string(), ConfigFile { path, bytes });
                }
                Err(error) => config.unreadable.push(ConfigLimit {
                    path,
                    pointer: String::new(),
                    location: None,
                    reason: format!("cannot be read: {error}"),
                }),
            }
        }
        config
    }

    pub fn get(&self, name: &str) -> Option<&ConfigFile> {
        self.files.get(name)
    }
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
