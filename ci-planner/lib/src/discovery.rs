//! Cargo metadata and the workspace member graph.
//!
//! Ported from the retired Python planner: `load_metadata`, `workspace_packages`,
//! `manifest_directory`, `declared_target_kinds`, `package_directories`,
//! `reverse_dependency_map`, `direct_dependents`, `build_closure`,
//! `validate_no_shadow_workspaces`, and `member_dependency_graph` with its
//! builder and solver (in `graph`).
//!
//! Directories are compared by a lexical identity spelling ([`paths`]), not
//! by resolving symlinks as the reference's `os.path.realpath` does: the
//! planner reads the checkout only through [`Workspace`].

mod graph;
pub mod paths;
pub(crate) mod python;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::host::{EntryKind, Tools, Workspace};
use crate::tables::{LIBRARY_TARGET_KINDS, TARGET_KINDS};

pub use paths::PathStyle;

/// The largest `cargo metadata` document read. The shipped workspace's
/// `--no-deps` document is a few megabytes; the bound only refuses a runaway.
pub const METADATA_MAX_BYTES: usize = 256 * 1024 * 1024;

/// How one member depends on another (`None`, `"dev"`, `"build"` in Cargo's
/// metadata).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DependencyKind {
    Normal,
    Dev,
    Build,
}

/// A member's active edges to other members: source member ID → target
/// member ID → the union of the dependency kinds of the source's active
/// entries naming it (the reference's `MemberGraph`).
///
/// Every member has a key, empty when it has no active member dependency.
/// The reference's dicts are insertion-ordered, but every reader
/// (`build_closure`, `reverse_dependency_map`, `direct_dependents`) returns
/// a set, so ordered maps lose nothing observable.
pub type MemberGraph = BTreeMap<String, BTreeMap<String, BTreeSet<DependencyKind>>>;

/// The workspace members' metadata records keyed by package ID, in metadata
/// order (the reference's `dict[str, dict]` from `workspace_packages`).
///
/// Built as a dict comprehension builds: a repeated ID keeps its first
/// position and takes the later record.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Packages(Vec<(String, Object)>);

#[allow(missing_docs)]
impl Packages {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds or replaces `id`'s record, keeping an existing ID's position.
    pub fn insert(&mut self, id: impl Into<String>, record: Object) {
        let id = id.into();
        match self.0.iter_mut().find(|(existing, _)| *existing == id) {
            Some((_, existing)) => *existing = record,
            None => self.0.push((id, record)),
        }
    }

    pub fn get(&self, id: &str) -> Option<&Object> {
        self.0.iter().find(|(existing, _)| existing == id).map(|(_, record)| record)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.get(id).is_some()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Object)> {
        self.0.iter().map(|(id, record)| (id.as_str(), record))
    }

    pub fn ids(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(|(id, _)| id.as_str())
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The `(id, record)` pairs [`package_directories`] takes.
    pub fn pairs(&self) -> Vec<(String, &Object)> {
        self.0.iter().map(|(id, record)| (id.clone(), record)).collect()
    }
}

impl FromIterator<(String, Object)> for Packages {
    fn from_iter<I: IntoIterator<Item = (String, Object)>>(items: I) -> Self {
        let mut packages = Packages::new();
        for (id, record) in items {
            packages.insert(id, record);
        }
        packages
    }
}

/// The workspace's package records, read without resolving dependencies
/// (`load_metadata`).
///
/// `--no-deps` reports `"resolve": null`, so no caller may read `resolve`;
/// member edges come from [`member_dependency_graph`]. `--offline` turns any
/// registry or network access into an error. There is deliberately no
/// fallback to a full resolve, and Cargo runs exactly once.
///
/// # Errors
///
/// A runtime error when Cargo fails (the reference's `CalledProcessError`
/// text) or its output is not exactly one JSON object.
pub fn load_metadata(workspace: &dyn Workspace, tools: &dyn Tools) -> Result<Object> {
    let output = tools.cargo_metadata(workspace.root())?;
    if output.status != 0 {
        return Err(PlanError::runtime(format!(
            "Command '['cargo', 'metadata', '--no-deps', '--offline', '--format-version', '1']' \
             returned non-zero exit status {}.",
            output.status
        )));
    }
    match evidence_client::canonical::load_strict(&output.stdout, METADATA_MAX_BYTES) {
        Ok(Json::Object(metadata)) => Ok(metadata),
        Ok(other) => Err(PlanError::runtime(format!(
            "cargo metadata: the document is {}, not an object",
            python::json_type(Some(&other))
        ))),
        Err(problem) => Err(PlanError::runtime(format!("cargo metadata: {problem}"))),
    }
}

/// The workspace members' records by package ID, in `packages` order
/// (`workspace_packages`).
///
/// # Errors
///
/// A member dependency graph error when `workspace_members` is not a list of
/// strings, `packages` is not a list, or a record is not an object with a
/// string `id` (the reference raises `KeyError`/`TypeError` for the last).
pub fn workspace_packages(metadata: &Object) -> Result<Packages> {
    let members: BTreeSet<String> =
        graph::expect_strings(metadata.get("workspace_members"), "metadata", "workspace_members")?
            .into_iter()
            .collect();
    let mut packages = Packages::new();
    for record in graph::expect_array(metadata.get("packages"), "metadata", "packages")? {
        let record = graph::expect_object(Some(record), "metadata", "packages item")?;
        let id = graph::expect_str(record.get("id"), "metadata", "packages item id")?;
        if members.contains(id) {
            packages.insert(id, record.clone());
        }
    }
    Ok(packages)
}

/// A package's manifest directory relative to the repository root, with `/`
/// separators; `.` for a package at the root (`manifest_directory`).
///
/// Cargo reports absolute manifest paths under `workspace_root`, which is
/// `root` for every member, so this is a lexical strip rather than a
/// filesystem resolution: the planner never needs the checkout to exist to
/// relativize a path Cargo already canonicalized.
///
/// # Errors
///
/// A runtime error when the manifest path is missing or outside `root`.
pub fn manifest_directory(root: &Path, package: &Object) -> Result<String> {
    let manifest = package.require_str("manifest_path")?;
    let parent = Path::new(manifest)
        .parent()
        .ok_or_else(|| PlanError::runtime(format!("{manifest}: a manifest path has a directory")))?;
    relative_posix(root, parent).ok_or_else(|| {
        PlanError::runtime(format!(
            "'{}' is not in the subpath of '{}'",
            parent.display(),
            root.display()
        ))
    })
}

/// `path` relative to `root` as a `/`-separated string (`.` when equal), or
/// `None` when `path` is not under `root`.
pub fn relative_posix(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let parts: Vec<String> = relative
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect();
    Some(if parts.is_empty() { ".".to_owned() } else { parts.join("/") })
}

/// The Cargo target kinds a package declares, in [`TARGET_KINDS`] order,
/// with every library flavor reported as `lib` (`declared_target_kinds`).
///
/// A record with no (or an empty) `targets` is a plain library, the
/// narrowest honest default. A kind that is not a string is ignored, as the
/// reference's set membership ignores it.
///
/// # Errors
///
/// A runtime error naming the package when `targets` is not a list of
/// objects or a `kind` is not a list (the reference crashes there).
pub fn declared_target_kinds(package: &Object) -> Result<Vec<String>> {
    let label = format!("package '{}'", python::json_str(package.get("name")));
    let targets = match package.get("targets") {
        None | Some(Json::Null) => return Ok(vec!["lib".to_owned()]),
        Some(value) if !crate::policy::truthy(value) => return Ok(vec!["lib".to_owned()]),
        value => graph::expect_array(value, &label, "targets")?,
    };
    let mut kinds = BTreeSet::new();
    for target in targets {
        let target = graph::expect_object(Some(target), &label, "targets item")?;
        let Some(declared) = target.get("kind") else {
            continue;
        };
        for kind in graph::expect_array(Some(declared), &label, "kind")? {
            match kind {
                Json::String(text) => {
                    let Some(text) = text.as_str() else { continue };
                    if LIBRARY_TARGET_KINDS.contains(&text) {
                        kinds.insert("lib");
                    } else if let Some(known) = TARGET_KINDS.iter().find(|known| **known == text) {
                        kinds.insert(known);
                    }
                }
                Json::Array(_) | Json::Object(_) => {
                    return Err(PlanError::runtime(format!(
                        "member dependency graph: {label}: a target kind must be a string, got {}",
                        python::json_repr(Some(kind))
                    )));
                }
                _ => {}
            }
        }
    }
    Ok(TARGET_KINDS
        .iter()
        .filter(|kind| kinds.contains(**kind))
        .map(|kind| (*kind).to_owned())
        .collect())
}

/// Every package's manifest directory paired with its ID, deepest first
/// (`package_directories`): a nested package is matched before its parent.
///
/// `packages` maps package ID to its metadata record, in metadata order; the
/// sort is stable, so equal depths keep that order as Python's `sorted` does.
///
/// # Errors
///
/// As [`manifest_directory`].
pub fn package_directories(root: &Path, packages: &[(String, &Object)]) -> Result<Vec<(String, String)>> {
    let mut directories = Vec::with_capacity(packages.len());
    for (package_id, package) in packages {
        directories.push((manifest_directory(root, package)?, package_id.clone()));
    }
    let depth = |path: &str| if path == "." { 0 } else { path.split('/').count() };
    directories.sort_by_key(|(directory, _)| std::cmp::Reverse(depth(directory)));
    Ok(directories)
}

/// The workspace-wide active member-to-member dependency graph
/// (`member_dependency_graph`).
///
/// Reproduces the member edges of a full `cargo metadata` resolve from the
/// members' own `--no-deps` records, so no registry or network is needed:
/// every member starts with its `default` feature, feature requests unify
/// across the workspace, and `target` cfgs are not evaluated. `resolve` is
/// never read. A local path package outside the workspace feeds feature
/// requests into the solution but never appears in it, so no
/// `a -> outside -> b` edge is bridged.
///
/// Reads, all through `workspace`: the manifests of reachable non-member
/// path packages, and the replacement candidates (the workspace manifest,
/// `.cargo/config{.toml,}` from `workspace_root` up to the filesystem root,
/// and the same in `CARGO_HOME`, else `$HOME/.cargo`, from `tools.env`).
///
/// # Errors
///
/// A runtime error beginning `member dependency graph: ` and naming the
/// package and entry for a malformed record, an unknown feature request or
/// dependency key, two members in one directory, a path dependency with no
/// manifest, an unsupported dependency kind, or a `[patch]`/`[replace]` that
/// could map onto a member.
pub fn member_dependency_graph(metadata: &Object, workspace: &dyn Workspace, tools: &dyn Tools) -> Result<MemberGraph> {
    member_dependency_graph_in(metadata, workspace, tools, PathStyle::HOST)
}

/// [`member_dependency_graph`] under an explicit host path style, so the
/// Windows identity rules are testable on every host.
pub fn member_dependency_graph_in(
    metadata: &Object,
    workspace: &dyn Workspace,
    tools: &dyn Tools,
    style: PathStyle,
) -> Result<MemberGraph> {
    let members: BTreeSet<String> =
        graph::expect_strings(metadata.get("workspace_members"), "metadata", "workspace_members")?
            .into_iter()
            .collect();
    let records = graph::expect_array(metadata.get("packages"), "metadata", "packages")?;
    let mut by_id = Packages::new();
    for record in records {
        let record = graph::expect_object(Some(record), "metadata", "packages item")?;
        let id = graph::expect_str(record.get("id"), "metadata", "packages item id")?;
        if members.contains(id) {
            by_id.insert(id, record.clone());
        }
    }
    let mut builder = graph::Builder::new(workspace, style);
    for (package_id, record) in by_id.iter() {
        let label = format!("package '{}'", python::json_str(record.get("name")));
        let manifest = graph::expect_str(record.get("manifest_path"), &label, "manifest_path")?;
        let spelled = builder.real_path(&paths::written_parent(manifest, style));
        if let Some(existing) = builder.member_by_dir.get(&spelled) {
            return Err(PlanError::runtime(format!(
                "member dependency graph: {label}: shares manifest directory {spelled} with member {}",
                python::repr_str(existing)
            )));
        }
        builder.member_by_dir.insert(spelled, package_id.to_owned());
    }
    for (package_id, record) in by_id.iter() {
        builder.member_node(package_id, record)?;
    }
    let mut names = BTreeSet::new();
    for (package_id, record) in by_id.iter() {
        match record.get("name") {
            // A non-string name never equals a TOML key, as in the reference.
            Some(Json::String(name)) => {
                names.insert(name.to_string_lossy());
            }
            Some(_) => {}
            None => {
                return Err(PlanError::runtime(format!(
                    "member dependency graph: package '{package_id}': 'name' must be str, got NoneType: None"
                )));
            }
        }
    }
    graph::reject_member_replacements(metadata, &names, &mut builder, tools)?;
    let ids: Vec<String> = by_id.ids().map(str::to_owned).collect();
    graph::solve(builder, &ids)
}

/// Each workspace member's direct reverse dependencies among the members
/// (`reverse_dependency_map`): a key for every package in `packages`.
pub fn reverse_dependency_map(graph: &MemberGraph, packages: &Packages) -> BTreeMap<String, BTreeSet<String>> {
    let mut reverse: BTreeMap<String, BTreeSet<String>> =
        packages.ids().map(|id| (id.to_owned(), BTreeSet::new())).collect();
    for (package_id, targets) in graph {
        if !packages.contains(package_id) {
            continue;
        }
        for dependency_id in targets.keys() {
            if let Some(dependents) = reverse.get_mut(dependency_id) {
                dependents.insert(package_id.clone());
            }
        }
    }
    reverse
}

/// The seeds plus their direct reverse dependencies (`direct_dependents`).
///
/// Deliberately not transitive (decided 2026-08-13, cost): a regression
/// observable only through an intermediate package surfaces the next time
/// the intermediate itself is touched, or on a full run.
pub fn direct_dependents(seeds: &BTreeSet<String>, graph: &MemberGraph, packages: &Packages) -> BTreeSet<String> {
    let reverse = reverse_dependency_map(graph, packages);
    let mut affected = seeds.clone();
    for package_id in seeds {
        if let Some(dependents) = reverse.get(package_id) {
            affected.extend(dependents.iter().cloned());
        }
    }
    affected
}

/// The forward dependency closure a build of `seed` provisions
/// (`build_closure`).
///
/// Testing a package compiles its own dev-dependencies and, transitively,
/// the normal and build dependencies of everything reached; dependencies'
/// dev-dependencies are never built. Target restrictions are not evaluated:
/// a library needed on one platform is installed on all. The closure comes
/// from the workspace-unified [`MemberGraph`], so an optional edge is present
/// only while some member enables it.
pub fn build_closure(seed: &str, graph: &MemberGraph, packages: &Packages) -> BTreeSet<String> {
    let dev_only = BTreeSet::from([DependencyKind::Dev]);
    let mut closure = BTreeSet::from([seed.to_owned()]);
    let mut pending = vec![seed.to_owned()];
    let mut first = true;
    while let Some(current) = pending.pop() {
        let include_dev = first && current == seed;
        for (dependency, kinds) in graph.get(&current).into_iter().flatten() {
            if (include_dev || *kinds != dev_only) && packages.contains(dependency) && closure.insert(dependency.clone()) {
                pending.push(dependency.clone());
            }
        }
        if current == seed {
            first = false;
        }
    }
    closure
}

/// Refuses a top-level directory whose own `[workspace]` contains a root
/// workspace member (`validate_no_shadow_workspaces`).
///
/// Such a package resolves into two workspaces depending on the current
/// directory (a different target directory, lockfile, and config
/// discovery). A standalone nested workspace whose members do not overlap
/// the root's is fine. Only `*/Cargo.toml` one level below the root is
/// examined, as the reference's `root.glob("*/Cargo.toml")` does.
///
/// # Errors
///
/// A runtime error listing every shadowing manifest, `/`-separated.
pub fn validate_no_shadow_workspaces(metadata: &Object, workspace: &dyn Workspace) -> Result<()> {
    validate_no_shadow_workspaces_in(metadata, workspace, PathStyle::HOST)
}

fn validate_no_shadow_workspaces_in(metadata: &Object, workspace: &dyn Workspace, style: PathStyle) -> Result<()> {
    let written_root = workspace.root().to_string_lossy().into_owned();
    let root = paths::identity(&written_root, &written_root, style);
    let mut member_dirs = Vec::new();
    for (_, package) in workspace_packages(metadata)?.iter() {
        let label = format!("package '{}'", python::json_str(package.get("name")));
        let manifest = graph::expect_str(package.get("manifest_path"), &label, "manifest_path")?;
        member_dirs.push(paths::identity(&paths::written_parent(manifest, style), &root, style));
    }

    let mut entries = workspace.list(".")?.unwrap_or_default();
    if style == PathStyle::Windows {
        // `sorted` over `WindowsPath`s compares case-folded parts.
        entries.sort_by_key(|entry| entry.name.to_lowercase());
    }
    let separator = style.separator();
    let mut shadows = Vec::new();
    for entry in entries {
        if entry.kind != EntryKind::Dir {
            continue;
        }
        let relative = format!("{}/Cargo.toml", entry.name);
        let Some(text) = workspace.read_text(&relative)? else {
            continue;
        };
        if !text.contains("[workspace]") {
            continue;
        }
        let nested_root = paths::identity(&entry.name, &root, style);
        let nested_prefix = format!("{nested_root}{separator}");
        if member_dirs
            .iter()
            .any(|member| *member == nested_root || member.starts_with(&nested_prefix))
        {
            shadows.push(relative);
        }
    }
    if shadows.is_empty() {
        return Ok(());
    }
    Err(PlanError::runtime(format!(
        "nested [workspace] manifests shadow root workspace members: {}. Delete the nested \
         [workspace] so the package resolves to one workspace, one target directory, one \
         lockfile, and one `.config/nextest.toml`, regardless of the working directory.",
        python::repr_list(&shadows)
    )))
}
