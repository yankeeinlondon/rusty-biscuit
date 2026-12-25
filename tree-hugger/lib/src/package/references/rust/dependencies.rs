//! Cargo dependency edges between the packages of one checkout side, keyed
//! by manifest path.
//!
//! An edge is admitted only from a path dependency (written, or inherited
//! with `workspace = true` from the pinned workspace manifest's
//! `[workspace.dependencies]`) whose path stays in the checkout and names a
//! captured member manifest declaring the expected package. A package name,
//! lockfile entry or shared spelling never makes an edge. Everything else a
//! manifest declares is an [`EdgeLimitation`], so a report can say what it
//! could not follow. User contract: `tree-hugger/docs/blast-radius.md`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::package::manifest::{
    CargoDependencyKind, CargoDependencySource, CargoManifest, ManifestError, SourceLocation, load_cargo_manifest,
};
use crate::package::references::inventory::PackageInventory;

/// One loaded Cargo manifest of a checkout side.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ManifestEntry<'a> {
    /// The manifest's file identity (current side) or checkout-joined base
    /// path; the edge map is keyed by it.
    pub path: &'a Path,
    pub manifest: &'a CargoManifest,
}

/// A path dependency between two captured packages. It proves a binding
/// only when [`condition`](Self::condition) is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DependencyEdge {
    /// The extern crate name the consumer's code writes: the key of a
    /// renamed dependency, else the provider's library name, with `-` read
    /// as `_`.
    pub alias: String,
    /// The provider's manifest.
    pub provider: PathBuf,
    /// The provider's library crate name (`[lib] name`, else the package
    /// name, with `-` read as `_`).
    pub provider_lib: String,
    pub kind: CargoDependencyKind,
    pub optional: bool,
    /// The `[target.<spec>]` the declaration is under.
    pub target: Option<String>,
    /// Declared with `workspace = true`.
    pub inherited: bool,
    /// The consumer manifest's declaration.
    pub pointer: String,
    pub location: Option<SourceLocation>,
}

impl DependencyEdge {
    /// Why the edge holds only in some builds: an optional dependency needs
    /// a feature, a target table a matching platform. Neither is modeled.
    pub(crate) fn condition(&self) -> Option<EdgeLimitKind> {
        if self.optional {
            Some(EdgeLimitKind::Optional)
        } else if self.target.is_some() {
            Some(EdgeLimitKind::TargetConditional)
        } else {
            None
        }
    }
}

/// Why a dependency or manifest proves no edge. Stable snake_case codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeLimitKind {
    /// An `optional` dependency: it exists only under a feature.
    Optional,
    /// A `[target.<spec>]` dependency: it exists only on some platforms.
    TargetConditional,
    /// A registry version: the provider is not in the checkout.
    Registry,
    /// A Git repository: the provider is not in the checkout.
    Git,
    /// A table naming no path, version, Git repository or workspace entry.
    UnspecifiedSource,
    /// A `path` leaving the checkout.
    PathOutsideCheckout,
    /// A `path` naming no captured member manifest.
    PathNotCaptured,
    /// The manifest at `path` declares another package name, or none.
    PackageMismatch,
    /// `workspace = true` with no workspace manifest, or no entry of that
    /// key in its `[workspace.dependencies]`.
    MissingWorkspaceEntry,
    /// `[patch]`: an override of some dependency's source.
    Patch,
    /// `[replace]`: an override of some dependency's source.
    Replace,
    /// Other recorded dependency configuration (the legacy
    /// `dev_dependencies` spelling).
    UnmodeledConfig,
    /// The manifest could not be loaded.
    InvalidManifest,
}

/// A dependency declaration or manifest setting no edge proves through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct EdgeLimitation {
    /// The manifest that declares it.
    pub manifest: PathBuf,
    pub kind: EdgeLimitKind,
    /// The extern crate name the consumer would write, when known.
    pub alias: Option<String>,
    /// The package the declaration names, when it names one.
    pub package: Option<String>,
    /// The provider manifest, when the declaration reaches one.
    pub provider: Option<PathBuf>,
    pub dependency: Option<CargoDependencyKind>,
    pub pointer: String,
    pub location: Option<SourceLocation>,
}

/// The edges and limitations of one checkout side.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct DependencyEdges {
    /// By consumer manifest, in [`CargoManifest::dependencies`] order.
    pub edges: BTreeMap<PathBuf, Vec<DependencyEdge>>,
    /// In member order (the workspace manifest's own first), each in
    /// [`CargoManifest::dependencies`] order.
    pub limitations: Vec<EdgeLimitation>,
}

/// The edges among `members`. `workspace` is the pinned workspace manifest
/// whose `[workspace.dependencies]` members inherit from; its own
/// `[patch]`/`[replace]` are recorded too. A dependency path is read
/// lexically (no file system), with `/` and `\` as separators, so a base
/// side resolves as the live one does.
pub(crate) fn dependency_edges(
    checkout_root: &Path, workspace: Option<ManifestEntry<'_>>, members: &[ManifestEntry<'_>],
) -> DependencyEdges {
    let mut found = DependencyEdges::default();
    let by_path: BTreeMap<PathBuf, &ManifestEntry<'_>> =
        members.iter().map(|member| (lexical(member.path), member)).collect();
    let checkout_root = lexical(checkout_root);
    let mut limited_manifests = BTreeSet::new();
    if let Some(workspace) = workspace
        && !members.iter().any(|member| member.path == workspace.path)
    {
        record_config_limits(&mut found, workspace);
        limited_manifests.insert(workspace.path.to_path_buf());
    }
    for member in members {
        if limited_manifests.insert(member.path.to_path_buf()) {
            record_config_limits(&mut found, *member);
        }
        let consumer_dir = lexical(member.path.parent().unwrap_or(Path::new("")));
        for dependency in &member.manifest.dependencies {
            let limit = |kind, alias: Option<String>, provider: Option<PathBuf>| EdgeLimitation {
                manifest: member.path.to_path_buf(),
                kind,
                alias,
                package: Some(dependency.package.clone()),
                provider,
                dependency: Some(dependency.kind),
                pointer: dependency.pointer.clone(),
                location: dependency.location,
            };
            let (source, package, renamed, base_dir, inherited) = match &dependency.source {
                CargoDependencySource::Workspace => {
                    let entry = workspace.and_then(|workspace| {
                        workspace.manifest.workspace_dependencies.iter().find(|entry| entry.key == dependency.key)
                            .map(|entry| (entry, workspace.path))
                    });
                    let Some((entry, workspace_path)) = entry else {
                        found.limitations.push(limit(EdgeLimitKind::MissingWorkspaceEntry, None, None));
                        continue;
                    };
                    let dir = lexical(workspace_path.parent().unwrap_or(Path::new("")));
                    (&entry.source, entry.package.as_str(), entry.renamed, dir, true)
                }
                source => (source, dependency.package.as_str(), dependency.renamed, consumer_dir.clone(), false),
            };
            let relative = match source {
                CargoDependencySource::Path(path) => path,
                CargoDependencySource::Registry { .. } => {
                    found.limitations.push(limit(EdgeLimitKind::Registry, None, None));
                    continue;
                }
                CargoDependencySource::Git { .. } => {
                    found.limitations.push(limit(EdgeLimitKind::Git, None, None));
                    continue;
                }
                CargoDependencySource::Other | CargoDependencySource::Workspace => {
                    found.limitations.push(limit(EdgeLimitKind::UnspecifiedSource, None, None));
                    continue;
                }
            };
            let Some(provider_dir) = join_lexical(&base_dir, relative) else {
                found.limitations.push(limit(EdgeLimitKind::PathOutsideCheckout, None, None));
                continue;
            };
            if !provider_dir.starts_with(&checkout_root) {
                found.limitations.push(limit(EdgeLimitKind::PathOutsideCheckout, None, None));
                continue;
            }
            let provider_path = provider_dir.join("Cargo.toml");
            let Some(provider) = by_path.get(&provider_path) else {
                found.limitations.push(limit(EdgeLimitKind::PathNotCaptured, None, Some(provider_path)));
                continue;
            };
            let declared = provider.manifest.package.as_ref().and_then(|package| package.name.as_deref());
            if declared != Some(package) {
                found.limitations.push(limit(EdgeLimitKind::PackageMismatch, None, Some(provider.path.to_path_buf())));
                continue;
            }
            let library = provider.manifest.lib.as_ref().and_then(|lib| lib.name.as_deref()).unwrap_or(package);
            let provider_lib = crate_spelling(library);
            let alias = if renamed { crate_spelling(&dependency.key) } else { provider_lib.clone() };
            found.edges.entry(member.path.to_path_buf()).or_default().push(DependencyEdge {
                alias,
                provider: provider.path.to_path_buf(),
                provider_lib,
                kind: dependency.kind,
                optional: dependency.optional,
                target: dependency.target.clone(),
                inherited,
                pointer: dependency.pointer.clone(),
                location: dependency.location,
            });
        }
    }
    found
}

/// [`dependency_edges`] over the root `Cargo.toml` each inventory captured
/// in its configuration. A manifest that does not load is an
/// [`EdgeLimitKind::InvalidManifest`] limitation and contributes nothing;
/// `workspace` is the workspace manifest's path and bytes.
pub(crate) fn inventory_edges(
    checkout_root: &Path, workspace: Option<(&Path, &[u8])>, inventories: &[&PackageInventory],
) -> DependencyEdges {
    let mut invalid = Vec::new();
    let mut load = |path: &Path, bytes: &[u8]| match load_cargo_manifest(path, bytes) {
        Ok(manifest) => Some((path.to_path_buf(), manifest)),
        Err(error) => {
            invalid.push(invalid_manifest(path, &error));
            None
        }
    };
    let workspace = workspace.and_then(|(path, bytes)| load(path, bytes));
    let members: Vec<(PathBuf, CargoManifest)> = inventories
        .iter()
        .filter_map(|inventory| inventory.config.files.get("Cargo.toml"))
        .filter(|file| workspace.as_ref().is_none_or(|(path, _)| *path != file.path))
        .filter_map(|file| load(&file.path, &file.bytes))
        .chain(workspace.iter().filter(|(_, manifest)| manifest.package.is_some()).cloned())
        .collect();
    let entries: Vec<ManifestEntry<'_>> =
        members.iter().map(|(path, manifest)| ManifestEntry { path, manifest }).collect();
    let workspace = workspace.as_ref().map(|(path, manifest)| ManifestEntry { path, manifest });
    let mut found = dependency_edges(checkout_root, workspace, &entries);
    found.limitations.extend(invalid);
    found
}

fn invalid_manifest(path: &Path, error: &ManifestError) -> EdgeLimitation {
    let (pointer, location) = match error {
        ManifestError::Invalid { pointer, location, .. } => (pointer.clone(), *location),
        _ => (String::new(), None),
    };
    EdgeLimitation {
        manifest: path.to_path_buf(),
        kind: EdgeLimitKind::InvalidManifest,
        alias: None,
        package: None,
        provider: None,
        dependency: None,
        pointer,
        location,
    }
}

fn record_config_limits(found: &mut DependencyEdges, entry: ManifestEntry<'_>) {
    for limitation in &entry.manifest.dependency_limits {
        let kind = if limitation.pointer.starts_with("/patch") {
            EdgeLimitKind::Patch
        } else if limitation.pointer.starts_with("/replace") {
            EdgeLimitKind::Replace
        } else {
            EdgeLimitKind::UnmodeledConfig
        };
        found.limitations.push(EdgeLimitation {
            manifest: entry.path.to_path_buf(),
            kind,
            alias: None,
            package: None,
            provider: None,
            dependency: None,
            pointer: limitation.pointer.clone(),
            location: limitation.location,
        });
    }
}

/// A package or dependency name as code writes it.
pub(crate) fn crate_spelling(name: &str) -> String {
    name.replace('-', "_")
}

/// `path` with `.` and `..` components folded away, without the file
/// system.
fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `relative` (a manifest `path`, either separator) beside `base`; `None`
/// when `..` climbs above the file system root. An absolute `relative`
/// replaces `base`.
fn join_lexical(base: &Path, relative: &str) -> Option<PathBuf> {
    let absolute = relative.starts_with(['/', '\\']) || relative.as_bytes().get(1) == Some(&b':');
    let mut out = if absolute { lexical(Path::new(relative)) } else { base.to_path_buf() };
    if absolute {
        return Some(out);
    }
    for part in relative.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                if !out.pop() || out.as_os_str().is_empty() {
                    return None;
                }
            }
            name => out.push(name),
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests;
