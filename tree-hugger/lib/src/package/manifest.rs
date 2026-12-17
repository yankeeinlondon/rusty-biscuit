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
    Cargo(Box<CargoManifest>),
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
                    facts: ManifestFacts::Cargo(Box::new(cargo)),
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
    /// `workspace.package.edition`, when the workspace supplies it.
    pub workspace_edition: Option<RustEdition>,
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
    /// `[dependencies]`, `[dev-dependencies]`, `[build-dependencies]`, then
    /// their `[target.<spec>]` forms, each table's entries by key; empty
    /// when none are written.
    pub dependencies: Vec<CargoDependency>,
    /// `[workspace.dependencies]`, which members inherit with
    /// `workspace = true`; each is [`CargoDependencyKind::Normal`] with no
    /// target.
    pub workspace_dependencies: Vec<CargoDependency>,
    /// Valid dependency configuration this loader records but does not
    /// model: `[patch]`, `[replace]`, and the legacy `dev_dependencies` and
    /// `build_dependencies` spellings.
    pub dependency_limits: Vec<Limitation>,
}

/// One dependency declaration. Omitted settings carry Cargo's defaults.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoDependency {
    /// The table key as written.
    pub key: String,
    /// The provider's package name: `package` when written (a rename),
    /// else the key.
    pub package: String,
    /// Whether `package` was written.
    pub renamed: bool,
    pub kind: CargoDependencyKind,
    /// The `[target.<spec>]` the declaration is under, as written.
    pub target: Option<String>,
    pub source: CargoDependencySource,
    /// `optional`; omitted means `false`.
    pub optional: bool,
    /// `features` in written order; omitted and `[]` both add none.
    pub features: Vec<String>,
    /// The JSON Pointer of the declaration.
    pub pointer: String,
    pub location: Option<SourceLocation>,
}

/// Which dependency table a declaration is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CargoDependencyKind {
    Normal,
    Dev,
    Build,
}

/// Where Cargo takes a dependency from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CargoDependencySource {
    /// `path`, as written (relative to the declaring manifest's directory).
    /// A `version` beside it applies only on publication.
    Path(String),
    /// A registry version requirement: a plain string entry or `version`.
    Registry { version: String },
    /// `git`.
    Git { url: String },
    /// `workspace = true`: the entry of the same key in the workspace's
    /// `[workspace.dependencies]`.
    Workspace,
    /// A table naming none of the above (Cargo reads it as any registry
    /// version, with a warning).
    Other,
}

/// `[package]`. An empty table still bounds a package; it names no crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoPackage {
    /// `package.name`.
    pub name: Option<String>,
    /// The explicit, defaulted, or inherited package edition.
    pub edition: CargoEdition,
    /// An explicitly selected workspace directory, relative to this package
    /// or absolute.
    pub workspace: Option<String>,
    /// The selection made by `package.build`.
    pub build: CargoBuildScript,
    /// `autolib`; omitted means `true`.
    pub autolib: bool,
    /// `autobins`, when written.
    pub autobins: Option<bool>,
    /// `autotests`, when written.
    pub autotests: Option<bool>,
    /// `autoexamples`, when written.
    pub autoexamples: Option<bool>,
    /// `autobenches`, when written.
    pub autobenches: Option<bool>,
}

/// The editions the package resolver recognizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RustEdition {
    Rust2015,
    Rust2018,
    Rust2021,
    Rust2024,
}

/// A package edition or an instruction to read it from the workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CargoEdition {
    Known(RustEdition),
    Workspace,
}

/// How the manifest selects a build script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CargoBuildScript {
    /// Omitted or `true`, selecting `build.rs` if captured.
    Conventional,
    /// `false`, disabling build-script discovery.
    Disabled,
    /// An explicit path inside the package.
    Path(String),
    /// An unstable list of build scripts.
    Unsupported(Limitation),
}

/// One declared target. An omitted `path` asks Cargo to infer it; an omitted
/// setting carries Cargo's default for the target's kind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CargoTarget {
    /// The artifact kind. A `[lib]` is [`CargoTargetKind::ProcMacro`] when
    /// its `crate-type` is `["proc-macro"]`, or, without a `crate-type`,
    /// when `proc-macro = true`.
    pub kind: CargoTargetKind,
    /// `name`; required for every target kind except `[lib]`.
    pub name: Option<String>,
    /// `path`, package-relative and inside the package.
    pub path: Option<String>,
    /// A target-level override of the package's edition.
    pub edition: Option<RustEdition>,
    /// `test`: whether `cargo test` builds the target by default. Omitted
    /// means `true`, except for an example or a bench.
    pub test: bool,
    /// `harness`: whether libtest supplies `main`. Omitted means `true`.
    pub harness: bool,
    /// `required-features` as written, in order (an empty string included).
    /// Cargo ignores it on a library; see
    /// [`effective_required_features`](Self::effective_required_features).
    pub required_features: Vec<String>,
    /// The library's `proc-macro` setting as written; `false` when omitted
    /// and on every other kind. An explicit `crate-type` decides
    /// [`kind`](Self::kind) ahead of it.
    pub proc_macro: bool,
}

impl CargoTarget {
    /// The features Cargo requires before it builds the target: none for a
    /// library, whose `required-features` Cargo ignores.
    #[must_use]
    pub fn effective_required_features(&self) -> &[String] {
        match self.kind {
            CargoTargetKind::Lib | CargoTargetKind::ProcMacro => &[],
            _ => &self.required_features,
        }
    }
}

/// A Cargo target's artifact kind, in nextest's spelling. The order is the
/// fixed order reports sort targets by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CargoTargetKind {
    Lib,
    #[serde(rename = "proc-macro")]
    ProcMacro,
    Bin,
    Test,
    Example,
    Bench,
}

impl CargoTargetKind {
    /// The kind's name in a nextest `kind(…)` predicate and on the wire.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Lib => "lib",
            Self::ProcMacro => "proc-macro",
            Self::Bin => "bin",
            Self::Test => "test",
            Self::Example => "example",
            Self::Bench => "bench",
        }
    }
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
            edition: cx.package_edition(table)?,
            workspace: cx.nonempty_string(table, "/package", "workspace")?,
            build: cx.build_script(table)?,
            autolib: cx.flag(table, "/package", "autolib")?.unwrap_or(true),
            autobins: cx.flag(table, "/package", "autobins")?,
            autotests: cx.flag(table, "/package", "autotests")?,
            autoexamples: cx.flag(table, "/package", "autoexamples")?,
            autobenches: cx.flag(table, "/package", "autobenches")?,
        }),
    };
    let workspace = cx.table(root, "", "workspace")?;
    if package.is_none() && workspace.is_none() {
        return Err(cx.error("", "has neither a [package] nor a [workspace] table"));
    }
    let workspace_edition = if let Some(workspace) = workspace {
        cx.table(workspace, "/workspace", "package")?
            .and_then(|package| package.get("edition"))
            .map(|edition| cx.edition(edition, "/workspace/package/edition"))
            .transpose()?
    } else {
        None
    };
    let lib = match cx.table(root, "", "lib")? {
        None => None,
        Some(table) => Some(cx.target(table, "/lib", CargoTargetKind::Lib)?),
    };
    let mut dependency_limits = Vec::new();
    let workspace_dependencies = match workspace {
        Some(workspace) => cx.dependency_table(workspace, "/workspace", "dependencies", CargoDependencyKind::Normal, None, true)?,
        None => Vec::new(),
    };
    let mut dependencies = cx.dependency_tables(root, "", None, &mut dependency_limits)?;
    if let Some(targets) = cx.table(root, "", "target")? {
        for (spec, value) in targets {
            let at = child("/target", spec);
            let TomlValue::Table(table) = value else {
                return Err(cx.error(&at, "must be a table"));
            };
            dependencies.extend(cx.dependency_tables(table, &at, Some(spec), &mut dependency_limits)?);
        }
    }
    for key in ["patch", "replace"] {
        if cx.table(root, "", key)?.is_some() {
            dependency_limits.push(cx.limitation(&child("", key), &format!("`[{key}]` overrides are not modeled")));
        }
    }
    Ok(CargoManifest {
        package,
        workspace: workspace.is_some(),
        workspace_edition,
        lib,
        bins: cx.targets(root, "bin", CargoTargetKind::Bin)?,
        tests: cx.targets(root, "test", CargoTargetKind::Test)?,
        examples: cx.targets(root, "example", CargoTargetKind::Example)?,
        benches: cx.targets(root, "bench", CargoTargetKind::Bench)?,
        dependencies,
        workspace_dependencies,
        dependency_limits,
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

    fn flag(&self, parent: &Table, at: &str, key: &str) -> Result<Option<bool>, ManifestError> {
        match parent.get(key) {
            None => Ok(None),
            Some(TomlValue::Boolean(value)) => Ok(Some(*value)),
            Some(_) => Err(self.error(&child(at, key), "must be a boolean")),
        }
    }

    fn edition(&self, value: &TomlValue, pointer: &str) -> Result<RustEdition, ManifestError> {
        match value.as_str() {
            Some("2015") => Ok(RustEdition::Rust2015),
            Some("2018") => Ok(RustEdition::Rust2018),
            Some("2021") => Ok(RustEdition::Rust2021),
            Some("2024") => Ok(RustEdition::Rust2024),
            _ => Err(self.error(pointer, "must be one of the edition strings \"2015\", \"2018\", \"2021\", or \"2024\"")),
        }
    }

    fn package_edition(&self, package: &Table) -> Result<CargoEdition, ManifestError> {
        let pointer = "/package/edition";
        match package.get("edition") {
            None => Ok(CargoEdition::Known(RustEdition::Rust2015)),
            Some(TomlValue::Table(inherited)) => match inherited.get("workspace") {
                Some(TomlValue::Boolean(true)) => Ok(CargoEdition::Workspace),
                _ => Err(self.error("/package/edition/workspace", "must be true to inherit the workspace edition")),
            },
            Some(value) => self.edition(value, pointer).map(CargoEdition::Known),
        }
    }

    fn build_script(&self, package: &Table) -> Result<CargoBuildScript, ManifestError> {
        let pointer = "/package/build";
        match package.get("build") {
            None | Some(TomlValue::Boolean(true)) => Ok(CargoBuildScript::Conventional),
            Some(TomlValue::Boolean(false)) => Ok(CargoBuildScript::Disabled),
            Some(TomlValue::String(path)) => self.relative_path(path, pointer).map(CargoBuildScript::Path),
            Some(TomlValue::Array(scripts)) => {
                for (index, script) in scripts.iter().enumerate() {
                    let at = format!("{pointer}/{index}");
                    let Some(path) = script.as_str() else {
                        return Err(self.error(&at, "must be a nonempty string"));
                    };
                    self.relative_path(path, &at)?;
                }
                let location = biscuit_file::locate_toml(self.text, pointer)
                    .and_then(|offset| biscuit_file::source_position(self.text, offset))
                    .map(|(line, column)| SourceLocation { line, column });
                Ok(CargoBuildScript::Unsupported(Limitation {
                    pointer: pointer.to_owned(),
                    location,
                    reason: "multiple build scripts require an unstable Cargo feature".to_owned(),
                }))
            }
            Some(_) => Err(self.error(pointer, "must be a boolean or a nonempty path string")),
        }
    }

    fn relative_path(&self, path: &str, pointer: &str) -> Result<String, ManifestError> {
        package_relative(path).map_err(|reason| self.error(pointer, reason))?;
        Ok(path.to_owned())
    }

    /// A target table of `kind`; for `[lib]`, `kind` is
    /// [`CargoTargetKind::Lib`] and the table's `crate-type` and
    /// `proc-macro` settle whether it is a proc-macro.
    fn target(&self, table: &Table, at: &str, kind: CargoTargetKind) -> Result<CargoTarget, ManifestError> {
        let name = self.nonempty_string(table, at, "name")?;
        if kind != CargoTargetKind::Lib && name.is_none() {
            return Err(self.error(at, "needs a name"));
        }
        let path = match table.get("path") {
            None => None,
            Some(TomlValue::String(text)) => Some(self.relative_path(text, &child(at, "path"))?),
            Some(_) => return Err(self.error(&child(at, "path"), "must be a nonempty string")),
        };
        let edition = table.get("edition").map(|value| self.edition(value, &child(at, "edition"))).transpose()?;
        let (kind, proc_macro) = if kind == CargoTargetKind::Lib {
            self.library_kind(table, at)?
        } else {
            (kind, false)
        };
        Ok(CargoTarget {
            kind,
            name,
            path,
            edition,
            test: self.flag(table, at, "test")?
                .unwrap_or(!matches!(kind, CargoTargetKind::Example | CargoTargetKind::Bench)),
            harness: self.flag(table, at, "harness")?.unwrap_or(true),
            required_features: self.strings(table, at, "required-features")?.unwrap_or_default(),
            proc_macro,
        })
    }

    /// A library's kind and its written `proc-macro` setting. An explicit
    /// `crate-type` decides the kind; `proc-macro` decides it only without
    /// one, as in Cargo.
    fn library_kind(&self, table: &Table, at: &str) -> Result<(CargoTargetKind, bool), ManifestError> {
        let proc_macro = self.flag(table, at, "proc-macro")?.unwrap_or(false);
        let kind = match self.strings(table, at, "crate-type")? {
            None if proc_macro => CargoTargetKind::ProcMacro,
            None => CargoTargetKind::Lib,
            Some(types) if types.iter().any(|ty| ty == "proc-macro") => {
                if types.iter().any(|ty| ty != "proc-macro") {
                    return Err(self.error(&child(at, "crate-type"), "cannot mix `proc-macro` with other crate types"));
                }
                CargoTargetKind::ProcMacro
            }
            Some(_) => CargoTargetKind::Lib,
        };
        Ok((kind, proc_macro))
    }

    /// An array of strings, in written order; `None` when absent. An empty
    /// string is a value, not an omission.
    fn strings(&self, parent: &Table, at: &str, key: &str) -> Result<Option<Vec<String>>, ManifestError> {
        let at = child(at, key);
        match parent.get(key) {
            None => Ok(None),
            Some(TomlValue::Array(items)) => items
                .iter()
                .enumerate()
                .map(|(index, item)| match item {
                    TomlValue::String(text) => Ok(text.clone()),
                    _ => Err(self.error(&format!("{at}/{index}"), "must be a string")),
                })
                .collect::<Result<Vec<_>, _>>()
                .map(Some),
            Some(_) => Err(self.error(&at, "must be an array of strings")),
        }
    }

    fn location(&self, pointer: &str) -> Option<SourceLocation> {
        location(self.text, locate_or_parent(pointer, |pointer| biscuit_file::locate_toml(self.text, pointer)))
    }

    fn limitation(&self, pointer: &str, reason: &str) -> Limitation {
        Limitation { pointer: pointer.to_owned(), location: self.location(pointer), reason: reason.to_owned() }
    }

    /// The three dependency tables of `parent` (the document root or one
    /// `[target.<spec>]` table at `at`).
    fn dependency_tables(
        &self, parent: &Table, at: &str, target: Option<&str>, limits: &mut Vec<Limitation>,
    ) -> Result<Vec<CargoDependency>, ManifestError> {
        let mut found = Vec::new();
        for (key, kind) in [
            ("dependencies", CargoDependencyKind::Normal),
            ("dev-dependencies", CargoDependencyKind::Dev),
            ("build-dependencies", CargoDependencyKind::Build),
        ] {
            found.extend(self.dependency_table(parent, at, key, kind, target, false)?);
        }
        for legacy in ["dev_dependencies", "build_dependencies"] {
            if self.table(parent, at, legacy)?.is_some() {
                limits.push(self.limitation(&child(at, legacy), "the legacy underscore spelling is not modeled"));
            }
        }
        Ok(found)
    }

    /// The entries of the dependency table `parent.key`; none when it is
    /// absent or empty. `in_workspace` reads `[workspace.dependencies]`,
    /// whose entries cannot inherit or be optional.
    fn dependency_table(
        &self, parent: &Table, at: &str, key: &str, kind: CargoDependencyKind, target: Option<&str>, in_workspace: bool,
    ) -> Result<Vec<CargoDependency>, ManifestError> {
        let Some(table) = self.table(parent, at, key)? else { return Ok(Vec::new()) };
        let at = child(at, key);
        table
            .iter()
            .map(|(name, value)| self.dependency(name, value, &child(&at, name), kind, target, in_workspace))
            .collect()
    }

    fn dependency(
        &self, key: &str, value: &TomlValue, at: &str, kind: CargoDependencyKind, target: Option<&str>, in_workspace: bool,
    ) -> Result<CargoDependency, ManifestError> {
        if key.is_empty() {
            return Err(self.error(at, "needs a nonempty dependency name"));
        }
        let mut dependency = CargoDependency {
            key: key.to_owned(),
            package: key.to_owned(),
            renamed: false,
            kind,
            target: target.map(str::to_owned),
            source: CargoDependencySource::Other,
            optional: false,
            features: Vec::new(),
            pointer: at.to_owned(),
            location: self.location(at),
        };
        let table = match value {
            TomlValue::String(version) if !version.is_empty() => {
                dependency.source = CargoDependencySource::Registry { version: version.clone() };
                return Ok(dependency);
            }
            TomlValue::Table(table) => table,
            _ => return Err(self.error(at, "must be a nonempty version string or a table")),
        };
        dependency.features = self.strings(table, at, "features")?.unwrap_or_default();
        if let Some(index) = dependency.features.iter().position(String::is_empty) {
            return Err(self.error(&format!("{at}/features/{index}"), "must be a nonempty string"));
        }
        if let Some(optional) = self.flag(table, at, "optional")? {
            if in_workspace {
                return Err(self.error(&child(at, "optional"), "cannot be set in [workspace.dependencies]"));
            }
            dependency.optional = optional;
        }
        match self.flag(table, at, "workspace")? {
            Some(_) if in_workspace => {
                return Err(self.error(&child(at, "workspace"), "cannot be set in [workspace.dependencies]"));
            }
            Some(true) => {
                // Cargo ignores every other source key beside an inherited
                // entry (with an unused-key warning), so they decide nothing.
                dependency.source = CargoDependencySource::Workspace;
                return Ok(dependency);
            }
            Some(false) => return Err(self.error(&child(at, "workspace"), "must be true when written")),
            None => {}
        }
        if let Some(package) = self.nonempty_string(table, at, "package")? {
            dependency.package = package;
            dependency.renamed = true;
        }
        let path = self.nonempty_string(table, at, "path")?;
        let git = self.nonempty_string(table, at, "git")?;
        let version = self.nonempty_string(table, at, "version")?;
        self.nonempty_string(table, at, "registry")?;
        dependency.source = match (path, git, version) {
            (Some(_), Some(_), _) => return Err(self.error(at, "cannot name both a path and a git repository")),
            (Some(path), None, _) => CargoDependencySource::Path(path),
            (None, Some(url), _) => CargoDependencySource::Git { url },
            (None, None, Some(version)) => CargoDependencySource::Registry { version },
            (None, None, None) => CargoDependencySource::Other,
        };
        Ok(dependency)
    }

    fn targets(&self, root: &Table, key: &str, kind: CargoTargetKind) -> Result<Option<Vec<CargoTarget>>, ManifestError> {
        let at = child("", key);
        match root.get(key) {
            None => Ok(None),
            Some(TomlValue::Array(items)) => items
                .iter()
                .enumerate()
                .map(|(index, item)| {
                    let at = format!("{at}/{index}");
                    match item {
                        TomlValue::Table(table) => self.target(table, &at, kind),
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
