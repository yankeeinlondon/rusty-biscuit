//! The member dependency graph derived from `--no-deps` records.
//!
//! Ported from the retired Python planner: `_GraphEntry`, `_GraphNode`, `_graph_error`,
//! `_expect`, `_expect_strings`, `_MemberGraphBuilder`,
//! `_reject_member_replacements`, `member_dependency_graph`, and
//! `_solve_member_graph`. Every error message is byte-compatible with the
//! reference's for the same malformed field; a malformed shape the reference
//! would crash on (a `KeyError` or `AttributeError` traceback) is reported
//! here as a located graph error instead.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

use super::paths::{self, PathStyle};
use super::python::{json_repr, json_str, json_type, toml_repr, toml_type};
use super::{DependencyKind, MemberGraph};
use crate::doc::{Json, Object};
use crate::error::{PlanError, Result};
use crate::host::{EntryKind, Tools, Workspace};

/// One dependency declaration, in the shape `cargo metadata --no-deps`
/// reports (`_GraphEntry`).
#[derive(Debug, Clone)]
struct Entry {
    key: String,
    kind: DependencyKind,
    optional: bool,
    default: bool,
    features: Vec<String>,
    target: Option<String>,
}

/// A package whose features the solver tracks: a member or a reachable
/// local path package (`_GraphNode`).
#[derive(Debug, Clone)]
struct Node {
    label: String,
    member: bool,
    features: BTreeMap<String, Vec<String>>,
    entries: Vec<Entry>,
}

fn graph_error(label: &str, message: impl AsRef<str>) -> PlanError {
    PlanError::runtime(format!("member dependency graph: {label}: {}", message.as_ref()))
}

fn mismatch(label: &str, field: &str, kind: &str, value: Option<&Json>) -> PlanError {
    graph_error(
        label,
        format!("'{field}' must be {kind}, got {}: {}", json_type(value), json_repr(value)),
    )
}

pub(super) fn expect_object<'v>(value: Option<&'v Json>, label: &str, field: &str) -> Result<&'v Object> {
    value
        .and_then(Json::as_object)
        .ok_or_else(|| mismatch(label, field, "dict", value))
}

pub(super) fn expect_array<'v>(value: Option<&'v Json>, label: &str, field: &str) -> Result<&'v [Json]> {
    value
        .and_then(Json::as_array)
        .ok_or_else(|| mismatch(label, field, "list", value))
}

pub(super) fn expect_str<'v>(value: Option<&'v Json>, label: &str, field: &str) -> Result<&'v str> {
    match value {
        Some(Json::String(text)) => text
            .as_str()
            .ok_or_else(|| graph_error(label, format!("'{field}' is not valid Unicode: {}", json_repr(value)))),
        _ => Err(mismatch(label, field, "str", value)),
    }
}

fn expect_bool(value: Option<&Json>, label: &str, field: &str) -> Result<bool> {
    value
        .and_then(Json::as_bool)
        .ok_or_else(|| mismatch(label, field, "bool", value))
}

pub(super) fn expect_strings(value: Option<&Json>, label: &str, field: &str) -> Result<Vec<String>> {
    let items = expect_array(value, label, field)?;
    let item_field = format!("{field} item");
    items
        .iter()
        .map(|item| expect_str(Some(item), label, &item_field).map(str::to_owned))
        .collect()
}

fn toml_mismatch(label: &str, field: &str, kind: &str, value: &toml::Value) -> PlanError {
    graph_error(
        label,
        format!("'{field}' must be {kind}, got {}: {}", toml_type(value), toml_repr(value)),
    )
}

fn toml_table<'v>(value: &'v toml::Value, label: &str, field: &str) -> Result<&'v toml::Table> {
    value
        .as_table()
        .ok_or_else(|| toml_mismatch(label, field, "dict", value))
}

fn toml_strings(value: Option<&toml::Value>, label: &str, field: &str) -> Result<Vec<String>> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let items = value
        .as_array()
        .ok_or_else(|| toml_mismatch(label, field, "list", value))?;
    let item_field = format!("{field} item");
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_owned)
                .ok_or_else(|| toml_mismatch(label, &item_field, "str", item))
        })
        .collect()
}

/// Python truthiness of a TOML value (`bool(spec.get("optional", False))`).
fn toml_truthy(value: &toml::Value) -> bool {
    match value {
        toml::Value::String(text) => !text.is_empty(),
        toml::Value::Integer(number) => *number != 0,
        toml::Value::Float(number) => *number != 0.0,
        toml::Value::Boolean(flag) => *flag,
        toml::Value::Datetime(_) => true,
        toml::Value::Array(items) => !items.is_empty(),
        toml::Value::Table(table) => !table.is_empty(),
    }
}

/// Reads member records and reachable local manifests into solver nodes
/// (`_MemberGraphBuilder`).
///
/// Only *member* records come from `cargo metadata`. A local path package
/// outside the member set has no record under `--no-deps`, yet it can request
/// features on members, so each reachable one is read once from its own
/// manifest, with `workspace = true` inheritance for its dependency entries.
/// Its dev-dependencies are ignored, as Cargo ignores them for a dependency.
pub(super) struct Builder<'a> {
    workspace: &'a dyn Workspace,
    style: PathStyle,
    /// The checkout root's identity spelling; relative paths resolve here and
    /// files under it are read through the workspace.
    root: String,
    pub(super) member_by_dir: HashMap<String, String>,
    nodes: HashMap<String, Node>,
    documents: HashMap<String, toml::Table>,
}

impl<'a> Builder<'a> {
    pub(super) fn new(workspace: &'a dyn Workspace, style: PathStyle) -> Self {
        let written = workspace.root().to_string_lossy().into_owned();
        let root = paths::identity(&written, &written, style);
        Self {
            workspace,
            style,
            root,
            member_by_dir: HashMap::new(),
            nodes: HashMap::new(),
            documents: HashMap::new(),
        }
    }

    pub(super) fn real_path(&self, path: &str) -> String {
        paths::identity(path, &self.root, self.style)
    }

    /// The bytes of the file an identity spelling names; `None` when it is
    /// not a readable file. Under the root through the workspace, elsewhere
    /// through [`Workspace::read_external`].
    fn read_file(&self, spelled: &str) -> Result<Option<Vec<u8>>> {
        match paths::relative_to(spelled, &self.root, self.style) {
            Some(relative) => match self.style {
                PathStyle::Posix => self.workspace.read(&relative),
                PathStyle::Windows => match self.stored_spelling(&relative)? {
                    Some(stored) => self.workspace.read(&stored),
                    None => Ok(None),
                },
            },
            None => self.workspace.read_external(Path::new(spelled)),
        }
    }

    /// The workspace's own spelling of a case-folded relative path. The
    /// reference reads the folded spelling and relies on the filesystem
    /// folding case; a [`Workspace`] over a committed tree does not fold.
    fn stored_spelling(&self, folded: &str) -> Result<Option<String>> {
        if self.workspace.kind(folded)? == EntryKind::File {
            return Ok(Some(folded.to_owned()));
        }
        let mut stored = String::from(".");
        for part in folded.split('/') {
            let Some(entries) = self.workspace.list(&stored)? else {
                return Ok(None);
            };
            let Some(entry) = entries.iter().find(|entry| entry.name.to_lowercase() == part) else {
                return Ok(None);
            };
            stored = if stored == "." { entry.name.clone() } else { format!("{stored}/{}", entry.name) };
        }
        Ok(Some(stored))
    }

    fn manifest_of(&self, directory: &str) -> String {
        paths::join(directory, "Cargo.toml", self.style)
    }

    fn target_for(&mut self, directory: &str, label: &str) -> Result<String> {
        let spelled = self.real_path(directory);
        if let Some(member) = self.member_by_dir.get(&spelled) {
            return Ok(member.clone());
        }
        self.outside_node(&spelled, label)
    }

    /// The parsed TOML document at `manifest`, read once.
    ///
    /// The `toml` crate refuses duplicate keys and table redefinitions, as
    /// `tomllib` does; its error text is not `tomllib`'s.
    pub(super) fn document(&mut self, manifest: &str, bytes: Vec<u8>, label: &str) -> Result<&toml::Table> {
        if !self.documents.contains_key(manifest) {
            let text = String::from_utf8(bytes)
                .map_err(|error| graph_error(label, format!("cannot read {manifest}: {error}")))?;
            let document: toml::Table = toml::from_str(&text)
                .map_err(|error| graph_error(label, format!("cannot read {manifest}: {}", error.message())))?;
            self.documents.insert(manifest.to_owned(), document);
        }
        Ok(&self.documents[manifest])
    }

    /// The nearest workspace root at or above `directory` and its
    /// `[workspace.dependencies]` table.
    fn workspace_dependencies(&mut self, directory: &str, label: &str) -> Result<(String, toml::Table)> {
        let mut candidate = Some(directory.to_owned());
        while let Some(current) = candidate {
            let manifest = self.manifest_of(&current);
            if let Some(bytes) = self.read_file(&manifest)? {
                let document = self.document(&manifest, bytes, label)?;
                if let Some(workspace) = document.get("workspace") {
                    let workspace = toml_table(workspace, &manifest, "workspace")?;
                    let dependencies = match workspace.get("dependencies") {
                        None => toml::Table::new(),
                        Some(value) => toml_table(value, &manifest, "workspace.dependencies")?.clone(),
                    };
                    return Ok((current, dependencies));
                }
            }
            candidate = paths::parent(&current, self.style);
        }
        Err(graph_error(label, format!("`workspace = true` but no workspace root above {directory}")))
    }

    fn outside_node(&mut self, spelled: &str, label: &str) -> Result<String> {
        let node_id = format!("outside:{spelled}");
        if self.nodes.contains_key(&node_id) {
            return Ok(node_id);
        }
        let manifest = self.manifest_of(spelled);
        let Some(bytes) = self.read_file(&manifest)? else {
            return Err(graph_error(label, format!("path dependency {spelled} has no Cargo.toml")));
        };
        let document = self.document(&manifest, bytes, label)?.clone();
        let manifest_label = manifest.clone();
        let mut features = BTreeMap::new();
        if let Some(table) = document.get("features") {
            for (name, items) in toml_table(table, &manifest_label, "features")? {
                let items = toml_strings(Some(items), &manifest_label, &format!("features.{name}"))?;
                features.insert(name.clone(), items);
            }
        }
        // Inserted before its entries resolve, so a cycle back here stops.
        self.nodes.insert(
            node_id.clone(),
            Node { label: manifest_label.clone(), member: false, features: features.clone(), entries: Vec::new() },
        );
        let mut sources: Vec<(Option<&toml::Value>, DependencyKind)> = vec![
            (document.get("dependencies"), DependencyKind::Normal),
            (document.get("build-dependencies"), DependencyKind::Build),
        ];
        if let Some(targets) = document.get("target") {
            for platform in toml_table(targets, &manifest_label, "target")?.values() {
                let platform = toml_table(platform, &manifest_label, "target")?;
                sources.push((platform.get("dependencies"), DependencyKind::Normal));
                sources.push((platform.get("build-dependencies"), DependencyKind::Build));
            }
        }
        let mut entries = Vec::new();
        for (table, kind) in sources {
            let Some(table) = table else { continue };
            for (key, spec) in toml_table(table, &manifest_label, "dependencies")? {
                entries.push(self.outside_entry(spelled, key, spec, kind, &manifest_label)?);
            }
        }
        for entry in &entries {
            let dep_item = format!("dep:{}", entry.key);
            if entry.optional && !features.values().any(|items| items.contains(&dep_item)) {
                features.entry(entry.key.clone()).or_insert_with(|| vec![dep_item]);
            }
        }
        let node = self.nodes.get_mut(&node_id).expect("the node was inserted above");
        node.features = features;
        node.entries = entries;
        Ok(node_id)
    }

    fn outside_entry(
        &mut self,
        directory: &str,
        key: &str,
        spec: &toml::Value,
        kind: DependencyKind,
        label: &str,
    ) -> Result<Entry> {
        let spec = normalize_spec(spec);
        let spec = toml_table(&spec, label, &format!("dependency '{key}'"))?.clone();
        let mut base = spec.clone();
        let mut base_directory = directory.to_owned();
        let features_field = format!("{key}.features");
        let mut features = toml_strings(spec.get("features"), label, &features_field)?;
        if spec.get("workspace") == Some(&toml::Value::Boolean(true)) {
            let (workspace_directory, workspace_table) = self.workspace_dependencies(directory, label)?;
            base_directory = workspace_directory;
            let Some(inherited) = workspace_table.get(key) else {
                return Err(graph_error(
                    label,
                    format!("`{key}` uses `workspace = true` but the workspace has no such dependency"),
                ));
            };
            let inherited = normalize_spec(inherited);
            base = toml_table(&inherited, label, &format!("workspace dependency '{key}'"))?.clone();
            let mut inherited_features = toml_strings(base.get("features"), label, &features_field)?;
            inherited_features.append(&mut features);
            features = inherited_features;
        }
        let mut target = None;
        if let Some(path) = base.get("path") {
            let path = path
                .as_str()
                .ok_or_else(|| toml_mismatch(label, &format!("{key}.path"), "str", path))?;
            let joined = paths::join(&base_directory, path, self.style);
            target = Some(self.target_for(&joined, &format!("{label} dependency '{key}'"))?);
        }
        let default = base
            .get("default-features")
            .or_else(|| base.get("default_features"))
            .is_none_or(toml_truthy);
        Ok(Entry {
            key: key.to_owned(),
            kind,
            optional: spec.get("optional").is_some_and(toml_truthy),
            default,
            features,
            target,
        })
    }

    pub(super) fn member_node(&mut self, package_id: &str, package: &Object) -> Result<()> {
        let name = package.get("name").map_or_else(|| package_id.to_owned(), |name| json_str(Some(name)));
        let label = format!("package '{name}'");
        let mut features = BTreeMap::new();
        for (feature, items) in expect_object(package.get("features"), &label, "features")?.iter() {
            let feature = feature.to_string_lossy();
            let items = expect_strings(Some(items), &label, &format!("features.{feature}"))?;
            features.insert(feature, items);
        }
        let mut entries = Vec::new();
        for raw in expect_array(package.get("dependencies"), &label, "dependencies")? {
            let raw = expect_object(Some(raw), &label, "dependencies item")?;
            let name = expect_str(raw.get("name"), &label, "dependency name")?;
            let entry_label = format!("{label} dependency '{name}'");
            let kind = match raw.get("kind") {
                None | Some(Json::Null) => DependencyKind::Normal,
                Some(Json::String(text)) if *text == "dev" => DependencyKind::Dev,
                Some(Json::String(text)) if *text == "build" => DependencyKind::Build,
                other => {
                    return Err(graph_error(&entry_label, format!("unsupported dependency kind {}", json_repr(other))));
                }
            };
            let rename = match raw.get("rename") {
                None | Some(Json::Null) => None,
                value => Some(expect_str(value, &entry_label, "rename")?),
            };
            let target = match raw.get("path") {
                None | Some(Json::Null) => None,
                value => {
                    let path = expect_str(value, &entry_label, "path")?;
                    if path.is_empty() {
                        return Err(graph_error(&entry_label, "'path' is empty"));
                    }
                    Some(self.target_for(path, &entry_label)?)
                }
            };
            entries.push(Entry {
                // `rename or name`: an empty rename falls back to the name.
                key: rename.filter(|rename| !rename.is_empty()).unwrap_or(name).to_owned(),
                kind,
                optional: expect_bool(raw.get("optional"), &entry_label, "optional")?,
                default: expect_bool(raw.get("uses_default_features"), &entry_label, "uses_default_features")?,
                features: expect_strings(raw.get("features"), &entry_label, "features")?,
                target,
            });
        }
        self.nodes.insert(package_id.to_owned(), Node { label, member: true, features, entries });
        Ok(())
    }
}

/// A bare version string is the table `{version = "…"}`.
fn normalize_spec(spec: &toml::Value) -> toml::Value {
    match spec {
        toml::Value::String(version) => {
            let mut table = toml::Table::new();
            table.insert("version".to_owned(), toml::Value::String(version.clone()));
            toml::Value::Table(table)
        }
        other => other.clone(),
    }
}

/// `CARGO_HOME`, or `$HOME/.cargo` (`%USERPROFILE%\.cargo` on Windows), as
/// `os.environ.get("CARGO_HOME") or str(Path.home() / ".cargo")` resolves it.
fn cargo_home(tools: &dyn Tools, style: PathStyle) -> Result<String> {
    if let Some(home) = tools.env("CARGO_HOME").filter(|home| !home.is_empty()) {
        return Ok(home);
    }
    let home = match style {
        PathStyle::Posix => tools.env("HOME"),
        PathStyle::Windows => tools.env("USERPROFILE").or_else(|| {
            let drive = tools.env("HOMEDRIVE").unwrap_or_default();
            tools.env("HOMEPATH").map(|path| format!("{drive}{path}"))
        }),
    };
    // Python's `Path.home()` falls back to the password database; the
    // planner has no such source, and guessing would skip the guard.
    let home = home.ok_or_else(|| {
        graph_error("workspace replacements", "Could not determine home directory.")
    })?;
    Ok(paths::join(&home, ".cargo", style))
}

/// Refuses a `[patch]`, `[replace]`, or config override that could name a
/// member (`_reject_member_replacements`).
///
/// A replacement can map a registry dependency onto a member, which path
/// matching cannot see; a missing edge there would under-select silently.
/// The candidates are the workspace manifest, `.cargo/config.toml` and
/// `.cargo/config` in the workspace root and every directory above it, and
/// the same two files in Cargo's home, in that order.
pub(super) fn reject_member_replacements(
    metadata: &Object,
    member_names: &BTreeSet<String>,
    builder: &mut Builder<'_>,
    tools: &dyn Tools,
) -> Result<()> {
    let workspace_root = match metadata.get("workspace_root") {
        None | Some(Json::Null) => return Ok(()),
        value => expect_str(value, "metadata", "workspace_root")?,
    };
    let style = builder.style;
    let root = paths::lexical(workspace_root, &builder.root, style);
    let mut candidates = vec![paths::join(&root, "Cargo.toml", style)];
    let mut directory = Some(root);
    while let Some(current) = directory {
        let config = paths::join(&current, ".cargo", style);
        candidates.push(paths::join(&config, "config.toml", style));
        candidates.push(paths::join(&config, "config", style));
        directory = paths::parent(&current, style);
    }
    let home = paths::lexical(&cargo_home(tools, style)?, &builder.root, style);
    candidates.push(paths::join(&home, "config.toml", style));
    candidates.push(paths::join(&home, "config", style));

    for candidate in candidates {
        let spelled = builder.real_path(&candidate);
        let Some(bytes) = builder.read_file(&spelled)? else {
            continue;
        };
        let text = String::from_utf8(bytes.clone()).map_err(|error| {
            graph_error("workspace replacements", format!("cannot read {candidate}: {error}"))
        })?;
        if !text.contains("[patch") && !text.contains("[replace") && !text.contains("patch.") {
            continue;
        }
        let document = builder.document(&candidate, bytes, "workspace replacements")?.clone();
        let mut patched: Vec<(String, toml::Value)> = Vec::new();
        if let Some(patch) = document.get("patch").filter(|patch| toml_truthy(patch)) {
            for source in toml_table(patch, &candidate, "patch")?.values() {
                for (name, value) in toml_table(source, &candidate, "patch")? {
                    patched.push((name.clone(), value.clone()));
                }
            }
        }
        if let Some(replace) = document.get("replace").filter(|replace| toml_truthy(replace)) {
            for (spec, value) in toml_table(replace, &candidate, "replace")? {
                let name = spec.split(':').next().unwrap_or_default();
                patched.push((name.to_owned(), value.clone()));
            }
        }
        let parent = paths::written_parent(&candidate, style);
        for (name, value) in patched {
            let path = value.as_table().and_then(|table| table.get("path")).and_then(toml::Value::as_str);
            let onto_member = path.is_some_and(|path| {
                builder
                    .member_by_dir
                    .contains_key(&builder.real_path(&paths::join(&parent, path, style)))
            });
            if member_names.contains(&name) || onto_member {
                return Err(graph_error(
                    &candidate,
                    format!(
                        "[patch]/[replace] of '{name}' could map a dependency onto a workspace member, \
                         which the planner's path matching cannot see"
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// The member graph `builder`'s nodes imply (`_solve_member_graph`).
///
/// The queue is a stack (`list.pop()`), so the first error found is the one
/// the reference raises for the same document.
pub(super) fn solve(builder: Builder<'_>, members: &[String]) -> Result<MemberGraph> {
    enum Step {
        Feature { node: String, feature: String, why: String },
        Dep { node: String, key: String, origin: String },
        Entry { node: String, index: usize },
    }

    let nodes = builder.nodes;
    let mut graph: MemberGraph = members.iter().map(|id| (id.clone(), BTreeMap::new())).collect();
    let mut features_on: HashSet<(String, String)> = HashSet::new();
    let mut deps_on: HashSet<(String, String)> = HashSet::new();
    let mut entries_on: HashSet<(String, usize)> = HashSet::new();
    let mut reached: HashSet<String> = HashSet::new();
    let mut requests: HashMap<(String, String), BTreeSet<String>> = HashMap::new();
    let mut queue: Vec<Step> = Vec::new();

    let reach = |node_id: &str, reached: &mut HashSet<String>, queue: &mut Vec<Step>| {
        if !reached.insert(node_id.to_owned()) {
            return;
        }
        for (index, entry) in nodes[node_id].entries.iter().enumerate() {
            if !entry.optional {
                queue.push(Step::Entry { node: node_id.to_owned(), index });
            }
        }
    };
    let keyed = |node: &Node, key: &str| -> Vec<usize> {
        node.entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.key == key)
            .map(|(index, _)| index)
            .collect()
    };

    for package_id in members {
        reach(package_id, &mut reached, &mut queue);
        if nodes[package_id].features.contains_key("default") {
            queue.push(Step::Feature { node: package_id.clone(), feature: "default".to_owned(), why: "root".to_owned() });
        }
    }

    while let Some(step) = queue.pop() {
        match step {
            Step::Feature { node: node_id, feature, why } => {
                if features_on.contains(&(node_id.clone(), feature.clone())) {
                    continue;
                }
                let node = &nodes[&node_id];
                let Some(items) = node.features.get(&feature) else {
                    return Err(graph_error(&node.label, format!("unknown feature '{feature}' ({why})")));
                };
                features_on.insert((node_id.clone(), feature.clone()));
                for item in items {
                    let origin = format!("listed in feature '{feature}'");
                    if let Some(key) = item.strip_prefix("dep:") {
                        queue.push(Step::Dep { node: node_id.clone(), key: key.to_owned(), origin });
                    } else if let Some((key, requested)) = item.split_once('/') {
                        let weak = key.ends_with('?');
                        let key = key.trim_end_matches('?');
                        let indexes = keyed(node, key);
                        if indexes.is_empty() {
                            return Err(graph_error(
                                &node.label,
                                format!("feature '{feature}' names unknown dependency '{key}'"),
                            ));
                        }
                        // Cargo's dependency resolver, which `cargo metadata`
                        // reports, activates `k` for the weak form too; only
                        // the same-named feature stays off.
                        queue.push(Step::Dep { node: node_id.clone(), key: key.to_owned(), origin: origin.clone() });
                        if !weak
                            && node.features.contains_key(key)
                            && indexes.iter().any(|index| node.entries[*index].optional)
                        {
                            queue.push(Step::Feature { node: node_id.clone(), feature: key.to_owned(), why: origin });
                        }
                        requests
                            .entry((node_id.clone(), key.to_owned()))
                            .or_default()
                            .insert(requested.to_owned());
                        for index in indexes {
                            if let Some(target) = node.entries[index].target.as_ref()
                                && entries_on.contains(&(node_id.clone(), index))
                            {
                                queue.push(Step::Feature {
                                    node: target.clone(),
                                    feature: requested.to_owned(),
                                    why: format!("requested by {} via '{item}'", node.label),
                                });
                            }
                        }
                    } else {
                        queue.push(Step::Feature { node: node_id.clone(), feature: item.clone(), why: origin });
                    }
                }
            }
            Step::Dep { node: node_id, key, origin } => {
                if deps_on.contains(&(node_id.clone(), key.clone())) {
                    continue;
                }
                let node = &nodes[&node_id];
                let indexes = keyed(node, &key);
                if indexes.is_empty() {
                    return Err(graph_error(&node.label, format!("unknown dependency '{key}' ({origin})")));
                }
                deps_on.insert((node_id.clone(), key));
                queue.extend(indexes.into_iter().map(|index| Step::Entry { node: node_id.clone(), index }));
            }
            Step::Entry { node: node_id, index } => {
                if !entries_on.insert((node_id.clone(), index)) {
                    continue;
                }
                let node = &nodes[&node_id];
                let entry = &node.entries[index];
                let Some(target) = entry.target.as_ref() else {
                    continue;
                };
                if node.member && nodes[target].member {
                    graph
                        .get_mut(&node_id)
                        .expect("every member has a graph entry")
                        .entry(target.clone())
                        .or_default()
                        .insert(entry.kind);
                }
                reach(target, &mut reached, &mut queue);
                let why = format!("requested by {} dependency '{}'", node.label, entry.key);
                for feature in &entry.features {
                    queue.push(Step::Feature { node: target.clone(), feature: feature.clone(), why: why.clone() });
                }
                if entry.default && nodes[target].features.contains_key("default") {
                    queue.push(Step::Feature { node: target.clone(), feature: "default".to_owned(), why: why.clone() });
                }
                if let Some(requested) = requests.get(&(node_id.clone(), entry.key.clone())) {
                    for feature in requested {
                        queue.push(Step::Feature { node: target.clone(), feature: feature.clone(), why: why.clone() });
                    }
                }
            }
        }
    }
    Ok(graph)
}
