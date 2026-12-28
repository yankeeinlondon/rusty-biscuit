//! The Cargo workspace a commit's own manifests describe.
//!
//! `cargo metadata` cannot describe a commit without a checkout, so this
//! reads `Cargo.toml` files from the tree and applies Cargo's rules for
//! members, inheritance, and target discovery. `lib/tests/l1/input_routes.rs`
//! compares the result with `cargo metadata`.

use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use super::tree::{GitTreeView, TreeRead, join, parent};
use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetKind {
    Lib,
    ProcMacro,
    Bin,
    Test,
    Example,
    Bench,
    BuildScript,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub kind: TargetKind,
    pub name: String,
    /// The crate root, repository-relative.
    pub root: String,
    pub required_features: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DependencyKind {
    Normal,
    Development,
    Build,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dependency {
    /// The package's own name.
    pub package: String,
    /// What the manifest calls it, when that differs.
    pub rename: Option<String>,
    pub kind: DependencyKind,
    /// The `[target.…]` key it is declared under.
    pub target: Option<String>,
    pub optional: bool,
    pub default_features: bool,
    pub features: Vec<String>,
    /// The repository-relative directory of a path dependency, or of the
    /// workspace's `[patch]` for it.
    pub path: Option<String>,
}

/// `[package.metadata.ci.tests]`, as far as it decides what CI compiles.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CiFeatures {
    pub all: bool,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    /// Repository-relative; `""` at the root.
    pub directory: String,
    pub edition: String,
    /// Each feature's definition, including the implicit one of an optional
    /// dependency no `dep:` names.
    pub features: BTreeMap<String, Vec<String>>,
    pub targets: Vec<Target>,
    pub dependencies: Vec<Dependency>,
    /// `None` when the declaration cannot be read, so nothing can be said to
    /// be disabled in CI.
    pub ci: Option<CiFeatures>,
    /// `[package.metadata.ci.tests] source-inputs`: other packages' files the
    /// package's tests read. `None` when the declaration cannot be read.
    pub source_inputs: Option<Vec<String>>,
    /// Why the target list may be incomplete.
    pub problems: Vec<String>,
}

impl Package {
    /// Whether no CI tier compiles `target`, because the package's CI
    /// features do not enable everything it requires.
    pub fn disabled_in_ci(&self, target: &Target) -> bool {
        let Some(ci) = self.ci.as_ref().filter(|ci| !ci.all) else { return false };
        let mut enabled = BTreeSet::new();
        let mut pending: Vec<&str> = ci.features.iter().map(String::as_str).chain(["default"]).collect();
        while let Some(feature) = pending.pop() {
            if enabled.insert(feature) {
                // `dependency/feature` also enables an optional dependency.
                pending.extend(feature.split_once('/').map(|(dependency, _)| dependency));
                pending.extend(self.features.get(feature).into_iter().flatten().map(String::as_str));
            }
        }
        target.required_features.iter().any(|feature| !enabled.contains(feature.as_str()))
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Workspace {
    /// Members by name.
    pub packages: BTreeMap<String, Package>,
    /// Why the member list may be incomplete.
    pub problems: Vec<String>,
}

impl Workspace {
    /// Read the workspace whose root manifest is the tree's `Cargo.toml`.
    /// The inner `Err` names a manifest blob the repository does not have.
    ///
    /// # Errors
    ///
    /// Only when Git itself cannot answer.
    pub async fn load(tree: &GitTreeView<'_>) -> Result<Result<Self, ObjectId>, EvidenceError> {
        let mut manifests: BTreeMap<String, Table> = BTreeMap::new();
        // Often a fixture broken on purpose, so only a member's is a problem.
        let mut unreadable: BTreeSet<String> = BTreeSet::new();
        let mut workspace = Self::default();
        let paths: Vec<&str> =
            tree.files().map(|(path, _)| path).filter(|path| path.rsplit('/').next() == Some("Cargo.toml")).collect();
        for path in paths {
            let bytes = match tree.read(path).await? {
                TreeRead::Found(bytes) => bytes,
                TreeRead::MissingObject(id) => return Ok(Err(id)),
                TreeRead::Absent => continue,
            };
            let text = String::from_utf8_lossy(&bytes);
            match toml::from_str::<Table>(&text) {
                Ok(manifest) => {
                    manifests.insert(parent(path).to_owned(), manifest);
                }
                Err(_) => {
                    unreadable.insert(parent(path).to_owned());
                }
            }
        }
        let Some(root) = manifests.get("") else {
            workspace.problems.push("Cargo.toml is missing or not TOML".to_owned());
            return Ok(Ok(workspace));
        };
        let shared = root.get("workspace").and_then(Value::as_table).cloned().unwrap_or_default();
        let patches = patches(root);
        for directory in members(&manifests, &unreadable, &shared, &mut workspace.problems) {
            let manifest = &manifests[&directory];
            let package = Reader { tree, directory: &directory, manifest, shared: &shared, patches: &patches }.package();
            match package {
                Ok(package) => {
                    let name = package.name.clone();
                    if workspace.packages.insert(name.clone(), package).is_some() {
                        workspace.problems.push(format!("two members are named `{name}`"));
                    }
                }
                Err(problem) => workspace.problems.push(format!("{directory}/Cargo.toml: {problem}")),
            }
        }
        Ok(Ok(workspace))
    }
}

/// The directories `[patch]` replaces a package with, by package name.
fn patches(root: &Table) -> BTreeMap<String, String> {
    let sources = root.get("patch").and_then(Value::as_table).into_iter().flatten();
    sources
        .filter_map(|(_, source)| source.as_table())
        .flatten()
        .filter_map(|(key, patch)| {
            let name = patch.get("package").and_then(Value::as_str).unwrap_or(key);
            Some((name.to_owned(), join("", patch.get("path")?.as_str()?)?))
        })
        .collect()
}

/// The member directories: the listed ones, and every path dependency of a
/// member that lies in the repository.
fn members(
    manifests: &BTreeMap<String, Table>,
    unreadable: &BTreeSet<String>,
    shared: &Table,
    problems: &mut Vec<String>,
) -> BTreeSet<String> {
    let mut list = |key: &str| match shared.get(key) {
        None => Vec::new(),
        Some(value) => strings(value).unwrap_or_else(|| {
            problems.push(format!("workspace.{key} is not a list of strings"));
            Vec::new()
        }),
    };
    let (listed, excluded) = (list("members"), list("exclude"));
    let inside = |directory: &str, pattern: &str| {
        join("", pattern).is_some_and(|prefix| {
            directory.strip_prefix(prefix.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    };
    let excluded = |directory: &str| {
        excluded.iter().any(|pattern| inside(directory, pattern))
            && !listed.iter().any(|pattern| inside(directory, pattern))
    };
    let mut pending: Vec<String> = Vec::new();
    if manifests[""].contains_key("package") {
        pending.push(String::new());
    }
    for pattern in &listed {
        if pattern.contains(['*', '?', '[']) {
            let Some(pattern) = join("", pattern) else {
                problems.push(format!("members `{pattern}` are outside the repository"));
                continue;
            };
            let matches = |directory: &&String| glob(&pattern, directory) && !excluded(directory);
            pending.extend(manifests.keys().filter(matches).cloned());
            problems.extend(unreadable.iter().filter(matches).map(|directory| unreadable_member(directory)));
        } else {
            match join("", pattern).filter(|directory| manifests.contains_key(directory)) {
                Some(directory) => pending.push(directory),
                None => problems.push(unreadable_member(pattern)),
            }
        }
    }
    let mut found = BTreeSet::new();
    while let Some(directory) = pending.pop() {
        if !found.insert(directory.clone()) {
            continue;
        }
        let manifest = &manifests[&directory];
        for (_, _, table) in dependency_tables(manifest) {
            for (name, dependency) in table {
                let inherited = dependency.get("workspace").and_then(Value::as_bool) == Some(true);
                let path = if inherited {
                    shared
                        .get("dependencies")
                        .and_then(|table| table.get(name)?.get("path")?.as_str())
                        .and_then(|path| join("", path))
                } else {
                    dependency.get("path").and_then(Value::as_str).and_then(|path| join(&directory, path))
                };
                let path = path.filter(|path| {
                    let broken = unreadable.contains(path) && !excluded(path);
                    if broken {
                        problems.push(unreadable_member(path));
                    }
                    !broken
                });
                pending.extend(path.filter(|path| {
                    !excluded(path)
                        && manifests.get(path).is_some_and(|manifest| !manifest.contains_key("workspace"))
                }));
            }
        }
    }
    found
}

fn unreadable_member(directory: &str) -> String {
    format!("member `{directory}` has no readable manifest")
}

/// Match a member pattern against a directory, one component at a time.
fn glob(pattern: &str, directory: &str) -> bool {
    fn components(pattern: &[&str], path: &[&str]) -> bool {
        match (pattern.split_first(), path.split_first()) {
            (None, None) => true,
            (Some((&"**", rest)), _) => {
                components(rest, path) || path.split_first().is_some_and(|(_, path)| components(pattern, path))
            }
            (Some((first, rest)), Some((name, path))) => {
                name_matches(first.as_bytes(), name.as_bytes()) && components(rest, path)
            }
            _ => false,
        }
    }
    components(&pattern.split('/').collect::<Vec<_>>(), &directory.split('/').collect::<Vec<_>>())
}

fn name_matches(pattern: &[u8], name: &[u8]) -> bool {
    match pattern {
        [] => name.is_empty(),
        [b'*', rest @ ..] => (0..=name.len()).any(|skip| name_matches(rest, &name[skip..])),
        [b'?', rest @ ..] => !name.is_empty() && name_matches(rest, &name[1..]),
        [first, rest @ ..] => name.first() == Some(first) && name_matches(rest, &name[1..]),
    }
}

/// A list of strings, or `None` for any other shape.
fn strings(value: &Value) -> Option<Vec<String>> {
    value.as_array()?.iter().map(|item| item.as_str().map(str::to_owned)).collect()
}

/// Every dependency table of a manifest with its kind and `[target.…]` key.
fn dependency_tables(manifest: &Table) -> Vec<(DependencyKind, Option<&str>, &Table)> {
    let kinds = [
        (DependencyKind::Normal, ["dependencies"; 2]),
        (DependencyKind::Development, ["dev-dependencies", "dev_dependencies"]),
        (DependencyKind::Build, ["build-dependencies", "build_dependencies"]),
    ];
    let targets = manifest.get("target").and_then(Value::as_table).into_iter().flatten();
    let scopes = std::iter::once((None, manifest))
        .chain(targets.filter_map(|(key, table)| Some((Some(key.as_str()), table.as_table()?))));
    scopes
        .flat_map(|(target, scope)| {
            kinds.iter().filter_map(move |(kind, [name, legacy])| {
                let table = scope.get(*name).or_else(|| scope.get(*legacy))?.as_table()?;
                Some((*kind, target, table))
            })
        })
        .collect()
}

struct Reader<'r, 'g> {
    tree: &'r GitTreeView<'g>,
    directory: &'r str,
    manifest: &'r Table,
    shared: &'r Table,
    patches: &'r BTreeMap<String, String>,
}

impl Reader<'_, '_> {
    fn package(&self) -> Result<Package, String> {
        let table = self.manifest.get("package").and_then(Value::as_table).ok_or("no [package] table")?;
        let name = table.get("name").and_then(Value::as_str).ok_or("package.name is not a string")?.to_owned();
        let edition = match table.get("edition") {
            None => "2015".to_owned(),
            Some(value) if value.get("workspace").and_then(Value::as_bool) == Some(true) => self
                .shared
                .get("package")
                .and_then(|package| package.get("edition")?.as_str())
                .ok_or("workspace.package.edition is not a string")?
                .to_owned(),
            Some(value) => value.as_str().ok_or("package.edition is not a string")?.to_owned(),
        };
        let mut problems = Vec::new();
        let dependencies = self.dependencies(&mut problems);
        let features = self.features(&dependencies, &mut problems);
        let targets = self.targets(table, &name, &edition, &mut problems);
        Ok(Package {
            directory: self.directory.to_owned(),
            ci: ci_features(table),
            source_inputs: ci_tests(table)
                .and_then(|tests| tests.and_then(|tests| tests.get("source-inputs")).map_or(Some(Vec::new()), strings)),
            name,
            edition,
            features,
            targets,
            dependencies,
            problems,
        })
    }

    fn dependencies(&self, problems: &mut Vec<String>) -> Vec<Dependency> {
        let mut found = Vec::new();
        for (kind, target, table) in dependency_tables(self.manifest) {
            for (key, value) in table {
                match self.dependency(kind, target, key, value) {
                    Some(dependency) => found.push(dependency),
                    None => problems.push(format!("dependency `{key}` has an unexpected shape")),
                }
            }
        }
        found
    }

    fn dependency(&self, kind: DependencyKind, target: Option<&str>, key: &str, value: &Value) -> Option<Dependency> {
        let empty = Table::new();
        let own = match value {
            Value::String(_) => &empty,
            value => value.as_table()?,
        };
        let inherited = own.get("workspace").and_then(Value::as_bool) == Some(true);
        let (base, declared) = if inherited {
            let declared = match self.shared.get("dependencies")?.get(key)? {
                Value::String(_) => &empty,
                value => value.as_table()?,
            };
            ("", declared)
        } else {
            (self.directory, own)
        };
        let flag = |table: &Table, names: [&str; 2]| match table.get(names[0]).or_else(|| table.get(names[1])) {
            None => Some(None),
            Some(value) => value.as_bool().map(Some),
        };
        let list = |table: &Table| table.get("features").map_or(Some(Vec::new()), strings);
        let text = |name: &str| match declared.get(name) {
            None => Some(None),
            Some(value) => value.as_str().map(|text| Some(text.to_owned())),
        };
        let package = text("package")?.unwrap_or_else(|| key.to_owned());
        let default_names = ["default-features", "default_features"];
        // A member that inherits can turn default features on, never off.
        let default_features = match (flag(declared, default_names)?, flag(own, default_names)?) {
            (Some(false), Some(true)) if inherited => true,
            (shared, _) => shared.unwrap_or(true),
        };
        let mut features = list(declared)?;
        if inherited {
            features.extend(list(own)?);
        }
        let path = match text("path")? {
            Some(path) => Some(join(base, &path)?),
            None => self.patches.get(&package).cloned(),
        };
        Some(Dependency {
            rename: (package != key).then(|| key.to_owned()),
            package,
            kind,
            target: target.map(str::to_owned),
            optional: flag(own, ["optional"; 2])?.unwrap_or(false),
            default_features,
            features,
            path,
        })
    }

    fn features(&self, dependencies: &[Dependency], problems: &mut Vec<String>) -> BTreeMap<String, Vec<String>> {
        let mut features = BTreeMap::new();
        for (name, value) in self.manifest.get("features").and_then(Value::as_table).into_iter().flatten() {
            match strings(value) {
                Some(value) => {
                    features.insert(name.clone(), value);
                }
                None => problems.push(format!("feature `{name}` is not a list of strings")),
            }
        }
        let named: BTreeSet<String> =
            features.values().flatten().filter_map(|value: &String| value.strip_prefix("dep:")).map(str::to_owned).collect();
        for dependency in dependencies.iter().filter(|dependency| dependency.optional) {
            let name = dependency.rename.as_ref().unwrap_or(&dependency.package);
            if !named.contains(name) {
                features.entry(name.clone()).or_insert_with(|| vec![format!("dep:{name}")]);
            }
        }
        features
    }

    fn exists(&self, relative: &str) -> bool {
        join(self.directory, relative).is_some_and(|path| self.tree.is_file(&path))
    }

    fn targets(&self, package: &Table, name: &str, edition: &str, problems: &mut Vec<String>) -> Vec<Target> {
        let mut targets = Vec::new();
        let declared = self.manifest.get("lib").and_then(Value::as_table);
        let automatic = package.get("autolib").and_then(Value::as_bool) != Some(false);
        if declared.is_some() || (automatic && self.exists("src/lib.rs")) {
            let empty = Table::new();
            let table = declared.unwrap_or(&empty);
            let macros = ["proc-macro", "proc_macro"]
                .iter()
                .any(|key| table.get(*key).and_then(Value::as_bool) == Some(true));
            let kind = if macros { TargetKind::ProcMacro } else { TargetKind::Lib };
            let default = name.replace('-', "_");
            targets.extend(self.target(kind, table, &default, || Some("src/lib.rs".to_owned()), problems));
        }
        for (key, auto, kind, directory) in [
            ("bin", "autobins", TargetKind::Bin, "src/bin"),
            ("example", "autoexamples", TargetKind::Example, "examples"),
            ("test", "autotests", TargetKind::Test, "tests"),
            ("bench", "autobenches", TargetKind::Bench, "benches"),
        ] {
            let mut inferred = Vec::new();
            if kind == TargetKind::Bin && self.exists("src/main.rs") {
                inferred.push((name.to_owned(), "src/main.rs".to_owned()));
            }
            inferred.extend(self.inferred(directory));
            let mut explicit = Vec::new();
            for table in self.manifest.get(key).and_then(Value::as_array).into_iter().flatten() {
                let Some(table) = table.as_table() else {
                    problems.push(format!("[[{key}]] is not a table"));
                    continue;
                };
                let name = table.get("name").and_then(Value::as_str).unwrap_or_default();
                let path = || inferred.iter().find(|(other, _)| other == name).map(|(_, path)| path.clone());
                if name.is_empty() {
                    problems.push(format!("[[{key}]] has no name"));
                }
                explicit.extend(self.target(kind, table, name, path, problems));
            }
            // Before the 2018 edition, one declared target turned discovery off.
            let discover = match package.get(auto).and_then(Value::as_bool) {
                Some(discover) => discover,
                None => edition != "2015" || explicit.is_empty(),
            };
            if discover {
                for (name, path) in inferred {
                    let Some(root) = join(self.directory, &path) else { continue };
                    if !explicit.iter().any(|target: &Target| target.name == name || target.root == root) {
                        targets.push(Target { kind, name, root, required_features: Vec::new() });
                    }
                }
            }
            targets.extend(explicit);
        }
        let scripts = match package.get("build") {
            None if self.exists("build.rs") => vec!["build.rs".to_owned()],
            None | Some(Value::Boolean(false)) => Vec::new(),
            Some(Value::Boolean(true)) => vec!["build.rs".to_owned()],
            Some(Value::String(path)) => vec![path.clone()],
            Some(value) => strings(value).unwrap_or_else(|| {
                problems.push("package.build has an unexpected shape".to_owned());
                Vec::new()
            }),
        };
        for script in scripts {
            match join(self.directory, &script) {
                Some(root) => {
                    let stem = script.rsplit('/').next().unwrap_or(&script).trim_end_matches(".rs");
                    let name = format!("build-script-{stem}");
                    targets.push(Target { kind: TargetKind::BuildScript, name, root, required_features: Vec::new() });
                }
                None => problems.push(format!("build script `{script}` is outside the repository")),
            }
        }
        targets
    }

    fn target(
        &self,
        kind: TargetKind,
        table: &Table,
        default_name: &str,
        default_path: impl Fn() -> Option<String>,
        problems: &mut Vec<String>,
    ) -> Option<Target> {
        let name = table.get("name").and_then(Value::as_str).unwrap_or(default_name).to_owned();
        let path = match table.get("path") {
            Some(path) => path.as_str().map(str::to_owned),
            None => default_path(),
        };
        let required = match table.get("required-features").or_else(|| table.get("required_features")) {
            None => Some(Vec::new()),
            Some(value) => strings(value),
        };
        let root = path.and_then(|path| join(self.directory, &path));
        match (root, required) {
            (Some(root), Some(required_features)) => Some(Target { kind, name, root, required_features }),
            _ => {
                problems.push(format!("{kind:?} target `{name}` cannot be located"));
                None
            }
        }
    }

    /// `<directory>/<name>.rs` and `<directory>/<name>/main.rs`.
    fn inferred(&self, directory: &str) -> Vec<(String, String)> {
        let Some(base) = join(self.directory, directory) else { return Vec::new() };
        self.tree
            .under(&base)
            .filter(|file| !file.starts_with('.'))
            .filter_map(|file| {
                let name = match file.split_once('/') {
                    Some((name, "main.rs")) => name,
                    Some(_) => return None,
                    None => file.strip_suffix(".rs")?,
                };
                Some((name.to_owned(), format!("{directory}/{file}")))
            })
            .collect()
    }
}

/// `[package.metadata.ci.tests]`: the outer `None` when something on the way
/// is not a table, the inner one when it is absent.
fn ci_tests(package: &Table) -> Option<Option<&Table>> {
    let mut table = package;
    for key in ["metadata", "ci", "tests"] {
        table = match table.get(key) {
            Some(value) => value.as_table()?,
            None => return Some(None),
        };
    }
    Some(Some(table))
}

fn ci_features(package: &Table) -> Option<CiFeatures> {
    let Some(table) = ci_tests(package)? else { return Some(CiFeatures::default()) };
    let list = |key: &str| table.get(key).map_or(Some(Vec::new()), strings);
    let mut features = list("features")?;
    features.extend(list("local-features")?);
    let all = match table.get("all-features") {
        None => false,
        Some(value) => value.as_bool()?,
    };
    Some(CiFeatures { all, features })
}
