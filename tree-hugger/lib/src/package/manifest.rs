//! Strict package-boundary manifests: whether a directory is a package, a
//! workspace-only root, or neither, and the Cargo and Node facts a
//! package-scoped resolver reads from its manifest.
//!
//! Unlike [`has_package_manifest`](super::has_package_manifest), which treats
//! an unreadable or malformed manifest as "not a package", every loader here
//! fails with a located [`ManifestError`]: a scope-sensitive workflow must not
//! widen past a manifest it could not read. Each loader takes bytes, so the
//! on-disk manifest and one read from a base commit go through the same path.

use std::collections::HashSet;
use std::fmt;
use std::path::{Path, PathBuf};

use biscuit_file::toml_crate::{Table, Value as TomlValue};
use jsonc_parser::ast::{ObjectProp, Value as JsonValue};
use jsonc_parser::common::Ranged;

use super::tree_package::MANIFESTS;
use crate::analysis::counters::count_manifest_read;

/// A one-based line and column in a manifest's text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceLocation {
    /// The line, from 1.
    pub line: usize,
    /// The column in characters, from 1.
    pub column: usize,
}

impl fmt::Display for SourceLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} column {}", self.line, self.column)
    }
}

/// Why a manifest could not be loaded.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ManifestError {
    /// The manifest exists but could not be read.
    #[error("could not read {}: {source}", path.display())]
    Read {
        /// The manifest.
        path: PathBuf,
        /// The filesystem error.
        #[source]
        source: std::io::Error,
    },
    /// The manifest's syntax or a load-bearing field is invalid.
    #[error("{}{}: {message}", path.display(), describe_place(pointer, location))]
    Invalid {
        /// The manifest.
        path: PathBuf,
        /// The JSON Pointer of the offending value (`""` for the document).
        pointer: String,
        /// Where the offending value (or, when it is missing, its parent)
        /// starts, when the text locates it.
        location: Option<SourceLocation>,
        /// What is wrong.
        message: String,
    },
}

fn describe_place(pointer: &str, location: &Option<SourceLocation>) -> String {
    let mut place = String::new();
    if !pointer.is_empty() {
        place.push_str(&format!(" at {pointer}"));
    }
    if let Some(location) = location {
        place.push_str(&format!(" ({location})"));
    }
    place
}

/// A valid configuration form this resolver does not model, located so a
/// report can name what limited its coverage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limitation {
    /// The JSON Pointer of the unsupported value.
    pub pointer: String,
    /// Where it starts.
    pub location: Option<SourceLocation>,
    /// What is unsupported.
    pub reason: String,
}

/// What a directory's manifest makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageBoundary {
    /// A package root.
    Package {
        /// The manifest that decided it.
        manifest: PathBuf,
        /// What the manifest says.
        facts: ManifestFacts,
    },
    /// A workspace-only root (Cargo `[workspace]` without `[package]`, Node
    /// `workspaces`): not itself a package scope.
    WorkspaceOnly {
        /// The manifest that decided it.
        manifest: PathBuf,
    },
}

/// The facts of a package manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum ManifestFacts {
    /// `Cargo.toml`.
    Cargo(CargoManifest),
    /// `package.json`.
    Node(NodeManifest),
    /// A manifest whose presence alone makes a package (`go.mod`,
    /// `pyproject.toml`, ...); its contents are not read here.
    Other,
}

/// Classifies `dir` by its first manifest, in the order
/// [`has_package_manifest`](super::has_package_manifest) checks them.
/// Only a `Cargo.toml` or `package.json` is read; any other manifest is
/// [`ManifestFacts::Other`] by its presence (file metadata) alone.
///
/// ## Returns
///
/// `None` when `dir` holds no manifest.
///
/// ## Errors
///
/// [`ManifestError::Read`] for a manifest whose metadata cannot be read or
/// an unreadable Cargo or Node manifest, and [`ManifestError::Invalid`] for
/// a malformed Cargo or Node manifest.
pub fn classify_package_root(dir: &Path) -> Result<Option<PackageBoundary>, ManifestError> {
    for name in MANIFESTS {
        let path = dir.join(name);
        let read_error = |source| ManifestError::Read {
            path: path.clone(),
            source,
        };
        match std::fs::metadata(&path) {
            Ok(metadata) if metadata.is_file() => {}
            Ok(_) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(read_error(error)),
        }
        // Only these two can be workspace-only; every other manifest is a
        // presence-only marker, and some (`setup.py`, `Package.swift`) are
        // also sources, whose one content read belongs to the source pass.
        if !matches!(*name, "Cargo.toml" | "package.json") {
            return Ok(Some(PackageBoundary::Package { manifest: path, facts: ManifestFacts::Other }));
        }
        count_manifest_read();
        let bytes = std::fs::read(&path).map_err(read_error)?;
        return classify_manifest(&path, &bytes).map(Some);
    }
    Ok(None)
}

/// Classifies one manifest from its bytes, by its file name.
///
/// ## Errors
///
/// [`ManifestError::Invalid`] for a malformed Cargo or Node manifest.
pub fn classify_manifest(path: &Path, bytes: &[u8]) -> Result<PackageBoundary, ManifestError> {
    let manifest = path.to_path_buf();
    match path.file_name().and_then(|name| name.to_str()) {
        Some("Cargo.toml") => {
            let cargo = load_cargo_manifest(path, bytes)?;
            Ok(if cargo.package.is_some() {
                PackageBoundary::Package {
                    manifest,
                    facts: ManifestFacts::Cargo(cargo),
                }
            } else {
                PackageBoundary::WorkspaceOnly { manifest }
            })
        }
        Some("package.json") => {
            let node = load_node_manifest(path, bytes)?;
            Ok(if node.workspaces.is_some() {
                PackageBoundary::WorkspaceOnly { manifest }
            } else {
                PackageBoundary::Package {
                    manifest,
                    facts: ManifestFacts::Node(node),
                }
            })
        }
        _ => Ok(PackageBoundary::Package {
            manifest,
            facts: ManifestFacts::Other,
        }),
    }
}

// ─── Cargo ──────────────────────────────────────────────────────────────

/// The load-bearing parts of a `Cargo.toml`. An `Option` is `None` only when
/// the key is absent; a present value of the wrong shape is an error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoManifest {
    /// `[package]`; `None` for a workspace-only manifest.
    pub package: Option<CargoPackage>,
    /// Whether `[workspace]` is present.
    pub workspace: bool,
    /// `[lib]`, when written.
    pub lib: Option<CargoTarget>,
    /// `[[bin]]`; `None` means convention-based discovery only.
    pub bins: Option<Vec<CargoTarget>>,
    /// `[[test]]`.
    pub tests: Option<Vec<CargoTarget>>,
    /// `[[example]]`.
    pub examples: Option<Vec<CargoTarget>>,
    /// `[[bench]]`.
    pub benches: Option<Vec<CargoTarget>>,
}

/// `[package]`. An empty table still bounds a package; it names no crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoPackage {
    /// `package.name`.
    pub name: Option<String>,
    /// `autolib`; omitted means `true`.
    pub autolib: bool,
    /// `autobins`; omitted means `true`.
    pub autobins: bool,
    /// `autotests`; omitted means `true`.
    pub autotests: bool,
    /// `autoexamples`; omitted means `true`.
    pub autoexamples: bool,
    /// `autobenches`; omitted means `true`.
    pub autobenches: bool,
}

/// One declared target. A missing `path` means Cargo's conventional path
/// for its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoTarget {
    /// `name`; required for every target kind except `[lib]`.
    pub name: Option<String>,
    /// `path`, package-relative and inside the package.
    pub path: Option<String>,
}

/// Loads a `Cargo.toml` strictly.
///
/// ## Errors
///
/// [`ManifestError::Invalid`]: not UTF-8, invalid TOML (duplicate keys and
/// trailing text included), neither `[package]` nor `[workspace]`, or a
/// load-bearing field of the wrong shape.
pub fn load_cargo_manifest(path: &Path, bytes: &[u8]) -> Result<CargoManifest, ManifestError> {
    let text = utf8(path, bytes)?;
    let document = biscuit_file::Toml::from_str(text).map_err(|error| {
        let (offset, message) = match &error {
            biscuit_file::TomlError::Parse(parse) => (parse.span().map(|span| span.start), parse.message().to_string()),
            other => (None, other.to_string()),
        };
        invalid(path, text, "", offset, format!("is not valid TOML: {}", message.trim_end()))
    })?;
    let cx = TomlCx { path, text };
    let Some(root) = document.value().as_table() else {
        return Err(cx.error("", "must be a table"));
    };
    let package = match cx.table(root, "", "package")? {
        None => None,
        Some(table) => Some(CargoPackage {
            name: cx.nonempty_string(table, "/package", "name")?,
            autolib: cx.flag(table, "/package", "autolib")?,
            autobins: cx.flag(table, "/package", "autobins")?,
            autotests: cx.flag(table, "/package", "autotests")?,
            autoexamples: cx.flag(table, "/package", "autoexamples")?,
            autobenches: cx.flag(table, "/package", "autobenches")?,
        }),
    };
    let workspace = cx.table(root, "", "workspace")?.is_some();
    if package.is_none() && !workspace {
        return Err(cx.error("", "has neither a [package] nor a [workspace] table"));
    }
    let lib = match cx.table(root, "", "lib")? {
        None => None,
        Some(table) => Some(cx.target(table, "/lib", false)?),
    };
    Ok(CargoManifest {
        package,
        workspace,
        lib,
        bins: cx.targets(root, "bin")?,
        tests: cx.targets(root, "test")?,
        examples: cx.targets(root, "example")?,
        benches: cx.targets(root, "bench")?,
    })
}

#[derive(Clone, Copy)]
struct TomlCx<'a> {
    path: &'a Path,
    text: &'a str,
}

impl TomlCx<'_> {
    fn error(&self, pointer: &str, message: &str) -> ManifestError {
        let offset = locate_or_parent(pointer, |pointer| biscuit_file::locate_toml(self.text, pointer));
        invalid(self.path, self.text, pointer, offset, message.to_string())
    }

    fn table<'t>(&self, parent: &'t Table, at: &str, key: &str) -> Result<Option<&'t Table>, ManifestError> {
        match parent.get(key) {
            None => Ok(None),
            Some(TomlValue::Table(table)) => Ok(Some(table)),
            Some(_) => Err(self.error(&child(at, key), "must be a table")),
        }
    }

    fn nonempty_string(&self, parent: &Table, at: &str, key: &str) -> Result<Option<String>, ManifestError> {
        match parent.get(key) {
            None => Ok(None),
            Some(TomlValue::String(text)) if !text.is_empty() => Ok(Some(text.clone())),
            Some(_) => Err(self.error(&child(at, key), "must be a nonempty string")),
        }
    }

    fn flag(&self, parent: &Table, at: &str, key: &str) -> Result<bool, ManifestError> {
        match parent.get(key) {
            None => Ok(true),
            Some(TomlValue::Boolean(value)) => Ok(*value),
            Some(_) => Err(self.error(&child(at, key), "must be a boolean")),
        }
    }

    fn target(&self, table: &Table, at: &str, needs_name: bool) -> Result<CargoTarget, ManifestError> {
        let name = self.nonempty_string(table, at, "name")?;
        if needs_name && name.is_none() {
            return Err(self.error(at, "needs a name"));
        }
        let path = match table.get("path") {
            None => None,
            Some(TomlValue::String(text)) => {
                let pointer = child(at, "path");
                if let Err(reason) = package_relative(text) {
                    return Err(self.error(&pointer, reason));
                }
                Some(text.clone())
            }
            Some(_) => return Err(self.error(&child(at, "path"), "must be a nonempty string")),
        };
        Ok(CargoTarget { name, path })
    }

    fn targets(&self, root: &Table, key: &str) -> Result<Option<Vec<CargoTarget>>, ManifestError> {
        let at = child("", key);
        match root.get(key) {
            None => Ok(None),
            Some(TomlValue::Array(items)) => items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let at = format!("{at}/{index}");
                    match item {
                        TomlValue::Table(table) => self.target(table, &at, true),
                        _ => Err(self.error(&at, "must be a table")),
                    }
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
            Some(_) => Err(self.error(&at, "must be an array of tables")),
        }
    }
}

/// Whether `path` is a nonempty relative path that stays inside the package
/// directory, read with both `/` and `\` as separators so the answer is the
/// same on every OS.
fn package_relative(path: &str) -> Result<(), &'static str> {
    if path.is_empty() {
        return Err("must be a nonempty string");
    }
    let bytes = path.as_bytes();
    if bytes[0] == b'/' || bytes[0] == b'\\' || (bytes.len() > 1 && bytes[1] == b':') {
        return Err("must be relative to the package");
    }
    let mut depth = 0usize;
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                depth = depth.checked_sub(1).ok_or("must stay inside the package")?;
            }
            _ => depth += 1,
        }
    }
    if depth == 0 {
        return Err("must name a file inside the package");
    }
    Ok(())
}

// ─── Node ───────────────────────────────────────────────────────────────

/// The load-bearing parts of a `package.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeManifest {
    /// `workspaces` (a string array or `{ "packages": [...] }`); `Some`,
    /// even when empty, makes the directory workspace-only.
    pub workspaces: Option<Vec<String>>,
    /// `name`; `None` disables self-name lookup.
    pub name: Option<String>,
    /// `exports`.
    pub exports: NodeExports,
}

/// What `exports` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeExports {
    /// No `exports`: ordinary in-package probing applies.
    Absent,
    /// `"exports": null`: nothing is reachable through the package name.
    Blocked,
    /// Subpaths in written order; `{}` is an empty list, which exports
    /// nothing.
    Subpaths(Vec<(String, ExportTarget)>),
    /// A valid form this resolver does not model.
    Unsupported(Limitation),
}

/// Where an exported subpath leads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportTarget {
    /// A package-relative target (`./src/index.js`).
    Path(String),
    /// `null`: the subpath is explicitly not exported.
    Excluded,
    /// Condition branches in written order; the first matching one applies.
    Conditions(Vec<(ExportCondition, ExportTarget)>),
}

/// A supported export condition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportCondition {
    /// `types`.
    Types,
    /// `import`.
    Import,
    /// `require`.
    Require,
    /// `default`.
    Default,
}

/// Loads a `package.json` strictly: standard JSON only (no comments or
/// trailing commas), duplicate keys rejected, nothing after the root value.
///
/// ## Errors
///
/// [`ManifestError::Invalid`]: not UTF-8, invalid JSON, a duplicate key, a
/// root that is not an object, or a load-bearing field of the wrong shape.
pub fn load_node_manifest(path: &Path, bytes: &[u8]) -> Result<NodeManifest, ManifestError> {
    let text = utf8(path, bytes)?;
    let root = strict_json(path, text)?;
    let cx = JsonCx { path, text };
    let JsonValue::Object(object) = &root else {
        return Err(cx.error("", root.start(), "must be an object"));
    };
    let workspaces = match property(&object.properties, "workspaces") {
        None => None,
        Some(value @ JsonValue::Array(_)) => Some(cx.string_array(value, "/workspaces")?),
        Some(JsonValue::Object(inner)) => match property(&inner.properties, "packages") {
            Some(value) => Some(cx.string_array(value, "/workspaces/packages")?),
            None => return Err(cx.error("/workspaces", inner.range.start, "needs a packages array")),
        },
        Some(other) => {
            return Err(cx.error(
                "/workspaces",
                other.start(),
                "must be an array of strings or an object with a packages array",
            ));
        }
    };
    let name = match property(&object.properties, "name") {
        None => None,
        Some(JsonValue::StringLit(text)) if !text.value.is_empty() => Some(text.value.to_string()),
        Some(other) => return Err(cx.error("/name", other.start(), "must be a nonempty string")),
    };
    let exports = cx.exports(property(&object.properties, "exports"))?;
    Ok(NodeManifest {
        workspaces,
        name,
        exports,
    })
}

/// Parses `text` as standard JSON into a ranged AST. The grammar is checked
/// first by `serde_json`, so every extension the AST parser could accept is
/// refused, then duplicate keys anywhere in the document are rejected.
fn strict_json<'a>(path: &Path, text: &'a str) -> Result<JsonValue<'a>, ManifestError> {
    if let Err(error) = serde_json::from_str::<serde::de::IgnoredAny>(text) {
        let location = (error.line() > 0).then_some(SourceLocation {
            line: error.line(),
            column: error.column(),
        });
        return Err(ManifestError::Invalid {
            path: path.to_path_buf(),
            pointer: String::new(),
            location,
            message: format!("is not valid JSON: {error}"),
        });
    }
    let options = jsonc_parser::ParseOptions {
        allow_comments: false,
        allow_loose_object_property_names: false,
        allow_trailing_commas: false,
        allow_missing_commas: false,
        allow_single_quoted_strings: false,
        allow_hexadecimal_numbers: false,
        allow_unary_plus_numbers: false,
    };
    let parsed = jsonc_parser::parse_to_ast(text, &Default::default(), &options).map_err(|error| {
        invalid(path, text, "", Some(error.range().start), format!("is not valid JSON: {error}"))
    })?;
    let Some(root) = parsed.value else {
        return Err(invalid(path, text, "", None, "is empty".to_string()));
    };
    reject_duplicate_keys(path, text, &root, "")?;
    Ok(root)
}

fn reject_duplicate_keys(path: &Path, text: &str, value: &JsonValue<'_>, at: &str) -> Result<(), ManifestError> {
    match value {
        JsonValue::Object(object) => {
            let mut seen = HashSet::new();
            for prop in &object.properties {
                let key = prop.name.as_str();
                if !seen.insert(key) {
                    return Err(invalid(path, text, at, Some(prop.range.start), format!("repeats the key `{key}`")));
                }
                reject_duplicate_keys(path, text, &prop.value, &child(at, key))?;
            }
        }
        JsonValue::Array(array) => {
            for (index, element) in array.elements.iter().enumerate() {
                reject_duplicate_keys(path, text, element, &format!("{at}/{index}"))?;
            }
        }
        _ => {}
    }
    Ok(())
}

fn property<'v, 'a>(properties: &'v [ObjectProp<'a>], key: &str) -> Option<&'v JsonValue<'a>> {
    properties.iter().find(|prop| prop.name.as_str() == key).map(|prop| &prop.value)
}

#[derive(Clone, Copy)]
struct JsonCx<'a> {
    path: &'a Path,
    text: &'a str,
}

impl JsonCx<'_> {
    fn error(&self, pointer: &str, offset: usize, message: &str) -> ManifestError {
        invalid(self.path, self.text, pointer, Some(offset), message.to_string())
    }

    fn string_array(&self, value: &JsonValue<'_>, at: &str) -> Result<Vec<String>, ManifestError> {
        let JsonValue::Array(array) = value else {
            return Err(self.error(at, value.start(), "must be an array of strings"));
        };
        array
            .elements
            .iter()
            .enumerate()
            .map(|(index, element)| match element {
                JsonValue::StringLit(text) if !text.value.is_empty() => Ok(text.value.to_string()),
                other => Err(self.error(&format!("{at}/{index}"), other.start(), "must be a nonempty string")),
            })
            .collect()
    }

    fn exports(&self, value: Option<&JsonValue<'_>>) -> Result<NodeExports, ManifestError> {
        let at = "/exports";
        let Some(value) = value else {
            return Ok(NodeExports::Absent);
        };
        let mut limitation = None;
        let subpaths = match value {
            JsonValue::NullKeyword(_) => return Ok(NodeExports::Blocked),
            JsonValue::StringLit(_) | JsonValue::Array(_) => {
                vec![(".".to_string(), self.export_target(value, at, &mut limitation)?)]
            }
            JsonValue::Object(object) => {
                let dotted = object.properties.iter().filter(|prop| prop.name.as_str().starts_with('.')).count();
                if dotted == object.properties.len() {
                    let mut subpaths = Vec::new();
                    for prop in &object.properties {
                        let key = prop.name.as_str();
                        let pointer = child(at, key);
                        if key != "." && !key.starts_with("./") {
                            return Err(self.error(&pointer, prop.range.start, "must be `.` or start with `./`"));
                        }
                        subpaths.push((key.to_string(), self.export_target(&prop.value, &pointer, &mut limitation)?));
                    }
                    subpaths
                } else if dotted == 0 {
                    vec![(".".to_string(), self.export_target(value, at, &mut limitation)?)]
                } else {
                    return Err(self.error(at, object.range.start, "mixes subpath keys and condition keys"));
                }
            }
            other => return Err(self.error(at, other.start(), "must be a string, an object, an array or null")),
        };
        Ok(match limitation {
            Some(limitation) => NodeExports::Unsupported(limitation),
            None => NodeExports::Subpaths(subpaths),
        })
    }

    /// One target value. Shape errors fail the load; a valid form beyond the
    /// supported ones records the first `limitation` and keeps validating.
    fn export_target(
        &self,
        value: &JsonValue<'_>,
        at: &str,
        limitation: &mut Option<Limitation>,
    ) -> Result<ExportTarget, ManifestError> {
        match value {
            JsonValue::StringLit(text) => {
                let target = text.value.as_ref();
                if !target.starts_with("./") || package_relative(target).is_err() {
                    return Err(self.error(at, value.start(), "must be a package-relative path starting with `./`"));
                }
                Ok(ExportTarget::Path(target.to_string()))
            }
            JsonValue::NullKeyword(_) => Ok(ExportTarget::Excluded),
            JsonValue::Array(array) => {
                for (index, element) in array.elements.iter().enumerate() {
                    self.export_target(element, &format!("{at}/{index}"), limitation)?;
                }
                self.limit(limitation, at, value.start(), "fallback arrays are not supported");
                // Placeholder only: a recorded limitation replaces the whole
                // `exports` result with `NodeExports::Unsupported`.
                Ok(ExportTarget::Excluded)
            }
            JsonValue::Object(object) => {
                let mut conditions = Vec::new();
                for prop in &object.properties {
                    let key = prop.name.as_str();
                    let pointer = child(at, key);
                    if key.starts_with('.') {
                        return Err(self.error(&pointer, prop.range.start, "a condition map cannot hold a subpath"));
                    }
                    let target = self.export_target(&prop.value, &pointer, limitation)?;
                    let condition = match key {
                        "types" => ExportCondition::Types,
                        "import" => ExportCondition::Import,
                        "require" => ExportCondition::Require,
                        "default" => ExportCondition::Default,
                        _ => {
                            self.limit(limitation, &pointer, prop.range.start, "only the types, import, require and default conditions are supported");
                            continue;
                        }
                    };
                    conditions.push((condition, target));
                }
                Ok(ExportTarget::Conditions(conditions))
            }
            other => Err(self.error(at, other.start(), "must be a string, an object, an array or null")),
        }
    }

    fn limit(&self, limitation: &mut Option<Limitation>, pointer: &str, offset: usize, reason: &str) {
        if limitation.is_none() {
            *limitation = Some(Limitation {
                pointer: pointer.to_string(),
                location: location(self.text, Some(offset)),
                reason: reason.to_string(),
            });
        }
    }
}

// ─── Shared ─────────────────────────────────────────────────────────────

fn utf8<'a>(path: &Path, bytes: &'a [u8]) -> Result<&'a str, ManifestError> {
    std::str::from_utf8(bytes).map_err(|error| ManifestError::Invalid {
        path: path.to_path_buf(),
        pointer: String::new(),
        location: None,
        message: format!("is not UTF-8: {error}"),
    })
}

fn invalid(path: &Path, text: &str, pointer: &str, offset: Option<usize>, message: String) -> ManifestError {
    ManifestError::Invalid {
        path: path.to_path_buf(),
        pointer: pointer.to_string(),
        location: location(text, offset),
        message,
    }
}

fn location(text: &str, offset: Option<usize>) -> Option<SourceLocation> {
    let (line, column) = biscuit_file::source_position(text, offset?)?;
    Some(SourceLocation { line, column })
}

/// The offset of `pointer`'s value, or of its nearest written ancestor when
/// the value itself is missing.
fn locate_or_parent(pointer: &str, locate: impl Fn(&str) -> Option<usize>) -> Option<usize> {
    let mut pointer = pointer;
    loop {
        if let Some(offset) = locate(pointer) {
            return Some(offset);
        }
        let (parent, _) = pointer.rsplit_once('/')?;
        pointer = parent;
    }
}

/// `parent` extended by one RFC 6901 segment.
fn child(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}
