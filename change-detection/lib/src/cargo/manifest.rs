//! What one captured `Cargo.toml` declares, validated field by field.
//!
//! Nothing here resolves anything across manifests; membership, inheritance
//! and path targets are decided in `workspace` and `deps` from these
//! declarations.

use std::collections::BTreeSet;
use std::ops::Range;

use super::paths::{is_within, join};
use super::shape::{
    self, DependencyShape, Doc, Got, List, Text, at_of, boolean, field, string, string_list, table, table_list,
};
use super::Edition;
use crate::config::{Mapping, Member};
use crate::report::{DeclaredField, DependencyScope, DependencyTable, DiagnosticCode, GitPath, LimitCode, TargetKind};
use crate::side::Findings;

#[derive(Debug, Clone)]
pub(super) struct Declarations {
    pub package: Got<PackageDecl>,
    pub workspace: Got<WorkspaceDecl>,
    /// Package-scope dependency declarations (`[dependencies]`, target
    /// tables, ...), read only when the manifest has a `package` table.
    pub deps: Vec<DepDecl>,
    /// Dependency-bearing regions present with an invalid shape. A
    /// declaration missing from `deps` (or `workspace.deps`) is proven absent
    /// only outside every one of them.
    pub unread: Vec<Unread>,
    /// Valid dependency tables written with legacy underscore spellings
    /// (`dev_dependencies`, `build_dependencies`), diagnosed in edition 2024.
    pub legacy_tables: Vec<LegacyTable>,
    pub targets: TargetDecls,
    pub source_inputs: Got<List<Text>>,
}

/// A dependency table written with Cargo's legacy underscore spelling.
#[derive(Debug, Clone)]
pub(super) struct LegacyTable {
    pub field: Vec<String>,
    pub at: Option<Range<usize>>,
    /// The canonical dependency region affected when the legacy spelling is
    /// the only spelling written.
    pub region: Option<Unread>,
}

/// A region of one manifest whose dependency declarations could not be read,
/// matched against a declaration's scope, table and target expression.
/// `None` matches every scope or table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Unread {
    pub scope: Option<DependencyScope>,
    pub table: Option<DependencyTable>,
    pub targets: Targets,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Targets {
    Every,
    /// Every `target.<expression>` table (the enclosing `target` table).
    Conditioned,
    Only(Option<String>),
}

impl Unread {
    /// The whole manifest: it could not be loaded.
    pub(super) const MANIFEST: Unread = Unread {
        scope: None,
        table: None,
        targets: Targets::Every,
    };

    /// Every `[workspace.dependencies]` definition.
    const DEFINITIONS: Unread = Unread {
        scope: Some(DependencyScope::WorkspaceDefinition),
        table: None,
        targets: Targets::Every,
    };

    pub(super) fn covers(&self, scope: DependencyScope, table: DependencyTable, target: Option<&str>) -> bool {
        self.scope.is_none_or(|unread| unread == scope)
            && self.table.is_none_or(|unread| unread == table)
            && match &self.targets {
                Targets::Every => true,
                Targets::Conditioned => target.is_some(),
                Targets::Only(only) => only.as_deref() == target,
            }
    }
}

/// Record `region` as unread when the table validator rejected `member`'s
/// shape (its diagnostic is already pushed), with a located
/// `structured_comparison_unavailable` limit.
fn unread_if_invalid<T>(
    doc: Doc<'_>,
    findings: &mut Findings,
    got: &Got<T>,
    member: Option<&Member>,
    region: Unread,
    unread: &mut Vec<Unread>,
) {
    if matches!(got, Got::Invalid) {
        findings.limit(doc.limit(LimitCode::StructuredComparisonUnavailable, member.and_then(at_of)));
        unread.push(region);
    }
}

#[derive(Debug, Clone)]
pub(super) struct PackageDecl {
    pub name: Got<Text>,
    /// `package.workspace`: an explicit workspace root directory.
    pub workspace: Got<Text>,
    pub edition: Inheritable,
    pub version: Inheritable,
    pub build: Got<Build>,
    pub auto: AutoFlags,
}

/// A package field that may be written literally or as `{ workspace = true }`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Inheritable {
    Absent,
    Literal(Text),
    Inherit(Option<Range<usize>>),
    Invalid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Build {
    Enabled,
    Disabled,
    Path(Text),
}

#[derive(Debug, Clone, Default)]
pub(super) struct AutoFlags {
    pub lib: Option<Got<bool>>,
    pub bins: Option<Got<bool>>,
    pub examples: Option<Got<bool>>,
    pub tests: Option<Got<bool>>,
    pub benches: Option<Got<bool>>,
}

impl AutoFlags {
    pub(super) fn for_kind(&self, kind: TargetKind) -> &Got<bool> {
        const ABSENT: Got<bool> = Got::Absent;
        let flag = match kind {
            TargetKind::Lib => &self.lib,
            TargetKind::Bin => &self.bins,
            TargetKind::Example => &self.examples,
            TargetKind::Test => &self.tests,
            TargetKind::Bench => &self.benches,
        };
        flag.as_ref().unwrap_or(&ABSENT)
    }
}

#[derive(Debug, Clone)]
pub(super) struct WorkspaceDecl {
    pub members: Got<List<Text>>,
    pub exclude: Got<List<Text>>,
    pub deps: Vec<DepDecl>,
    pub package_edition: Got<Text>,
    pub package_version: Got<Text>,
}

#[derive(Debug, Clone)]
pub(super) struct DepDecl {
    pub scope: DependencyScope,
    pub table: DependencyTable,
    pub target: Option<String>,
    pub alias: String,
    pub at: Option<Range<usize>>,
    /// Written with Cargo's underscore table spelling (`dev_dependencies`).
    pub underscore_table: bool,
    /// `None` when the declaration is neither a string nor a table.
    pub spec: Option<DepSpec>,
}

impl DepDecl {
    pub(super) fn eligible(&self, edition: Edition) -> bool {
        !self.underscore_table || edition.accepts_legacy_dependency_tables()
    }
}

#[derive(Debug, Clone)]
pub(super) struct DepSpec {
    pub version: Got<Text>,
    pub path: Got<Text>,
    pub git: Got<Text>,
    /// `branch`/`tag`/`rev` spelled in full; internal identity only.
    pub git_reference: Vec<(String, String)>,
    pub registry: Got<Text>,
    pub registry_index: Got<Text>,
    pub package: Got<Text>,
    pub optional: Got<bool>,
    pub optional_at: Option<Range<usize>>,
    pub default_features: Got<bool>,
    pub default_features_at: Option<Range<usize>>,
    /// `default_features` was the spelling written.
    pub underscore_default_features: bool,
    pub features: Got<List<Text>>,
    pub workspace: Got<bool>,
    pub workspace_at: Option<Range<usize>>,
    pub declared: BTreeSet<DeclaredField>,
}

#[derive(Debug, Clone)]
pub(super) struct TargetDecls {
    pub lib: Got<TargetDecl>,
    pub bins: Got<List<TargetDecl>>,
    pub examples: Got<List<TargetDecl>>,
    pub tests: Got<List<TargetDecl>>,
    pub benches: Got<List<TargetDecl>>,
}

impl TargetDecls {
    pub(super) fn of_kind(&self, kind: TargetKind) -> Vec<&TargetDecl> {
        let list = match kind {
            TargetKind::Lib => return self.lib.valid().into_iter().collect(),
            TargetKind::Bin => &self.bins,
            TargetKind::Example => &self.examples,
            TargetKind::Test => &self.tests,
            TargetKind::Bench => &self.benches,
        };
        list.valid().map_or_else(Vec::new, |list| list.items.iter().map(|(_, decl)| decl).collect())
    }

    /// The kind's declaration field was present but not wholly valid.
    pub(super) fn kind_invalid(&self, kind: TargetKind) -> bool {
        match kind {
            TargetKind::Lib => matches!(self.lib, Got::Invalid),
            TargetKind::Bin => list_invalid(&self.bins),
            TargetKind::Example => list_invalid(&self.examples),
            TargetKind::Test => list_invalid(&self.tests),
            TargetKind::Bench => list_invalid(&self.benches),
        }
    }
}

fn list_invalid<T>(list: &Got<List<T>>) -> bool {
    match list {
        Got::Absent => false,
        Got::Invalid => true,
        Got::Valid(list) => list.had_invalid,
    }
}

#[derive(Debug, Clone)]
pub(super) struct TargetDecl {
    pub name: Got<Text>,
    pub path: Got<Text>,
    pub at: Option<Range<usize>>,
}

fn key(name: &str) -> Vec<String> {
    vec![name.to_owned()]
}

pub(super) fn read(doc: Doc<'_>, findings: &mut Findings, root: &Mapping) -> Declarations {
    let package = match table(doc, findings, &key("package"), root.get("package")) {
        Got::Absent => Got::Absent,
        Got::Invalid => Got::Invalid,
        Got::Valid(package) => {
            let decl = read_package(doc, findings, package);
            if !decl.name.is_present() {
                // Cargo requires a name; without one the package has no identity.
                let at = root.get("package").and_then(at_of);
                findings.diagnostic(doc.diagnostic(DiagnosticCode::InvalidField, &field(&key("package"), "name"), at));
            }
            Got::Valid(decl)
        }
    };
    let mut unread = Vec::new();
    let workspace = table(doc, findings, &key("workspace"), root.get("workspace"));
    unread_if_invalid(doc, findings, &workspace, root.get("workspace"), Unread::DEFINITIONS, &mut unread);
    let workspace = match workspace {
        Got::Absent => Got::Absent,
        Got::Invalid => Got::Invalid,
        Got::Valid(workspace) => Got::Valid(read_workspace(doc, findings, workspace, &mut unread)),
    };
    let mut deps = Vec::new();
    let mut legacy_tables = Vec::new();
    let mut source_inputs = Got::Absent;
    if package.is_present() {
        let mut out = (&mut deps, &mut unread, &mut legacy_tables);
        dependency_tables(doc, findings, root, &[], DependencyScope::Package, None, &mut out);
        let targets = table(doc, findings, &key("target"), root.get("target"));
        let region = Unread {
            scope: Some(DependencyScope::Package),
            table: None,
            targets: Targets::Conditioned,
        };
        unread_if_invalid(doc, findings, &targets, root.get("target"), region, out.1);
        if let Got::Valid(targets) = targets {
            for (expression, member) in targets {
                let base = vec!["target".to_owned(), expression.clone()];
                let tables = table(doc, findings, &base, Some(member));
                let region = Unread {
                    scope: Some(DependencyScope::Package),
                    table: None,
                    targets: Targets::Only(Some(expression.clone())),
                };
                unread_if_invalid(doc, findings, &tables, Some(member), region, out.1);
                if let Got::Valid(tables) = tables {
                    let target = Some(expression.clone());
                    dependency_tables(doc, findings, tables, &base, DependencyScope::Package, target, &mut out);
                }
            }
        }
        if let Some(package) = root.get("package").and_then(|member| member.value.as_mapping()) {
            source_inputs = read_source_inputs(doc, findings, package);
        }
    }
    let targets = TargetDecls {
        lib: match table(doc, findings, &key("lib"), root.get("lib")) {
            Got::Absent => Got::Absent,
            Got::Invalid => Got::Invalid,
            Got::Valid(lib) => Got::Valid(read_target(doc, findings, &key("lib"), lib, root.get("lib").and_then(at_of).cloned())),
        },
        bins: read_targets(doc, findings, root, "bin"),
        examples: read_targets(doc, findings, root, "example"),
        tests: read_targets(doc, findings, root, "test"),
        benches: read_targets(doc, findings, root, "bench"),
    };
    Declarations {
        package,
        workspace,
        deps,
        unread,
        legacy_tables,
        targets,
        source_inputs,
    }
}

fn read_package(doc: Doc<'_>, findings: &mut Findings, package: &Mapping) -> PackageDecl {
    let base = key("package");
    let flag = |findings: &mut Findings, name: &str| {
        package.get(name).map(|member| boolean(doc, findings, &field(&base, name), Some(member)))
    };
    let build = match package.get("build") {
        None => Got::Absent,
        Some(member) => match (member.value.as_bool(), member.value.as_str()) {
            (Some(true), _) => Got::Valid(Build::Enabled),
            (Some(false), _) => Got::Valid(Build::Disabled),
            _ => match string(doc, findings, &field(&base, "build"), Some(member)) {
                Got::Valid(text) => Got::Valid(Build::Path(text)),
                Got::Absent => Got::Absent,
                Got::Invalid => Got::Invalid,
            },
        },
    };
    PackageDecl {
        name: string(doc, findings, &field(&base, "name"), package.get("name")),
        workspace: string(doc, findings, &field(&base, "workspace"), package.get("workspace")),
        edition: inheritable(doc, findings, &field(&base, "edition"), package.get("edition")),
        version: inheritable(doc, findings, &field(&base, "version"), package.get("version")),
        build,
        auto: AutoFlags {
            lib: flag(findings, "autolib"),
            bins: flag(findings, "autobins"),
            examples: flag(findings, "autoexamples"),
            tests: flag(findings, "autotests"),
            benches: flag(findings, "autobenches"),
        },
    }
}

/// A string, or exactly `{ workspace = true }`.
fn inheritable(doc: Doc<'_>, findings: &mut Findings, name: &[String], member: Option<&Member>) -> Inheritable {
    let Some(member) = member else {
        return Inheritable::Absent;
    };
    if let Some(mapping) = member.value.as_mapping() {
        let flag = boolean(doc, findings, &field(name, "workspace"), mapping.get("workspace"));
        if flag == Got::Valid(true) && mapping.len() == 1 {
            return Inheritable::Inherit(at_of(member).cloned());
        }
        if !matches!(flag, Got::Invalid) {
            findings.diagnostic(doc.diagnostic(DiagnosticCode::InvalidField, name, at_of(member)));
        }
        return Inheritable::Invalid;
    }
    match string(doc, findings, name, Some(member)) {
        Got::Valid(text) => Inheritable::Literal(text),
        Got::Absent => Inheritable::Absent,
        Got::Invalid => Inheritable::Invalid,
    }
}

fn read_workspace(doc: Doc<'_>, findings: &mut Findings, workspace: &Mapping, unread: &mut Vec<Unread>) -> WorkspaceDecl {
    let base = key("workspace");
    let mut deps = Vec::new();
    let dependencies = field(&base, "dependencies");
    let definitions = table(doc, findings, &dependencies, workspace.get("dependencies"));
    unread_if_invalid(doc, findings, &definitions, workspace.get("dependencies"), Unread::DEFINITIONS, unread);
    if let Got::Valid(table) = definitions {
        for (alias, member) in table {
            deps.push(read_dependency(
                doc,
                findings,
                &field(&dependencies, alias),
                alias,
                member,
                (DependencyScope::WorkspaceDefinition, DependencyTable::Normal, None, false),
            ));
        }
    }
    let package = field(&base, "package");
    let (package_edition, package_version) = match table(doc, findings, &package, workspace.get("package")) {
        Got::Valid(inherited) => (
            string(doc, findings, &field(&package, "edition"), inherited.get("edition")),
            string(doc, findings, &field(&package, "version"), inherited.get("version")),
        ),
        Got::Absent => (Got::Absent, Got::Absent),
        Got::Invalid => (Got::Invalid, Got::Invalid),
    };
    WorkspaceDecl {
        members: string_list(doc, findings, &field(&base, "members"), workspace.get("members")),
        exclude: string_list(doc, findings, &field(&base, "exclude"), workspace.get("exclude")),
        deps,
        package_edition,
        package_version,
    }
}

const TABLES: [(DependencyTable, &str, Option<&str>); 3] = [
    (DependencyTable::Normal, "dependencies", None),
    (DependencyTable::Dev, "dev-dependencies", Some("dev_dependencies")),
    (DependencyTable::Build, "build-dependencies", Some("build_dependencies")),
];

fn dependency_tables(
    doc: Doc<'_>,
    findings: &mut Findings,
    owner: &Mapping,
    base: &[String],
    scope: DependencyScope,
    target: Option<String>,
    (out, unread, legacy_tables): &mut (&mut Vec<DepDecl>, &mut Vec<Unread>, &mut Vec<LegacyTable>),
) {
    for (kind, hyphen, underscore) in TABLES {
        let written = owner.get(hyphen);
        let alternate = underscore.and_then(|name| owner.get(name).map(|member| (name, member)));
        if let (Some(_), Some((name, member))) = (written, alternate) {
            findings.diagnostic(doc.diagnostic(DiagnosticCode::DuplicateKey, &field(base, name), at_of(member)));
        }
        let (name, member, underscore_table) = match (written, alternate) {
            (Some(member), _) => (hyphen, member, false),
            (None, Some((name, member))) => (name, member, true),
            (None, None) => continue,
        };
        let table_field = field(base, name);
        let region = Unread {
            scope: Some(scope),
            table: Some(kind),
            targets: Targets::Only(target.clone()),
        };
        if let Some((legacy_name, legacy_member)) = alternate
            && legacy_member.value.as_mapping().is_some()
        {
            legacy_tables.push(LegacyTable {
                field: field(base, legacy_name),
                at: legacy_member.key_span.clone().or_else(|| legacy_member.value.span.clone()),
                region: underscore_table.then(|| region.clone()),
            });
        }
        let got = table(doc, findings, &table_field, Some(member));
        unread_if_invalid(doc, findings, &got, Some(member), region, unread);
        if let Got::Valid(table) = got {
            for (alias, member) in table {
                out.push(read_dependency(
                    doc,
                    findings,
                    &field(&table_field, alias),
                    alias,
                    member,
                    (scope, kind, target.clone(), underscore_table),
                ));
            }
        }
    }
}

fn read_dependency(
    doc: Doc<'_>,
    findings: &mut Findings,
    name: &[String],
    alias: &str,
    member: &Member,
    (scope, table, target, underscore_table): (DependencyScope, DependencyTable, Option<String>, bool),
) -> DepDecl {
    let spec = shape::string_or_dependency_table(doc, findings, name, member).map(|shape| match shape {
        DependencyShape::Requirement(text) => DepSpec {
            version: Got::Valid(text),
            path: Got::Absent,
            git: Got::Absent,
            git_reference: Vec::new(),
            registry: Got::Absent,
            registry_index: Got::Absent,
            package: Got::Absent,
            optional: Got::Absent,
            optional_at: None,
            default_features: Got::Absent,
            default_features_at: None,
            underscore_default_features: false,
            features: Got::Absent,
            workspace: Got::Absent,
            workspace_at: None,
            declared: BTreeSet::from([DeclaredField::Version]),
        },
        DependencyShape::Table(spec) => read_spec(doc, findings, name, spec),
    });
    DepDecl {
        scope,
        table,
        target,
        alias: alias.to_owned(),
        at: member.key_span.clone().or_else(|| member.value.span.clone()),
        underscore_table,
        spec,
    }
}

fn read_spec(doc: Doc<'_>, findings: &mut Findings, name: &[String], spec: &Mapping) -> DepSpec {
    let text = |findings: &mut Findings, key: &str| string(doc, findings, &field(name, key), spec.get(key));
    let hyphen = spec.get("default-features");
    let underscore = spec.get("default_features");
    if let (Some(_), Some(member)) = (hyphen, underscore) {
        findings.diagnostic(doc.diagnostic(DiagnosticCode::DuplicateKey, &field(name, "default_features"), at_of(member)));
    }
    let (default_name, default_member) = match (hyphen, underscore) {
        (Some(member), _) => ("default-features", Some(member)),
        (None, Some(member)) => ("default_features", Some(member)),
        (None, None) => ("default-features", None),
    };
    let mut git_reference = Vec::new();
    for reference in ["branch", "tag", "rev"] {
        match text(findings, reference) {
            Got::Valid(value) => git_reference.push((reference.to_owned(), value.value)),
            // A valid value is never empty, so a rejected one stays distinct
            // from an absent one in the compared source identity.
            Got::Invalid => git_reference.push((reference.to_owned(), String::new())),
            Got::Absent => {}
        }
    }
    let parsed = DepSpec {
        version: text(findings, "version"),
        path: text(findings, "path"),
        git: text(findings, "git"),
        git_reference,
        registry: text(findings, "registry"),
        registry_index: text(findings, "registry-index"),
        package: text(findings, "package"),
        optional: boolean(doc, findings, &field(name, "optional"), spec.get("optional")),
        optional_at: spec.get("optional").and_then(at_of).cloned(),
        default_features: boolean(doc, findings, &field(name, default_name), default_member),
        default_features_at: default_member.and_then(at_of).cloned(),
        underscore_default_features: hyphen.is_none() && underscore.is_some(),
        features: string_list(doc, findings, &field(name, "features"), spec.get("features")),
        workspace: boolean(doc, findings, &field(name, "workspace"), spec.get("workspace")),
        workspace_at: spec.get("workspace").and_then(at_of).cloned(),
        declared: BTreeSet::new(),
    };
    let mut declared = BTreeSet::new();
    let written = [
        (DeclaredField::Package, parsed.package.is_present()),
        (DeclaredField::Version, parsed.version.is_present()),
        (
            DeclaredField::Source,
            parsed.path.is_present()
                || parsed.git.is_present()
                || parsed.registry.is_present()
                || parsed.registry_index.is_present(),
        ),
        (DeclaredField::Optional, parsed.optional.is_present()),
        (DeclaredField::DefaultFeatures, parsed.default_features.is_present()),
        (DeclaredField::Features, parsed.features.is_present()),
        (DeclaredField::Workspace, parsed.workspace.is_present()),
    ];
    for (declared_field, present) in written {
        if present {
            declared.insert(declared_field);
        }
    }
    DepSpec { declared, ..parsed }
}

fn read_targets(doc: Doc<'_>, findings: &mut Findings, root: &Mapping, name: &str) -> Got<List<TargetDecl>> {
    let base = key(name);
    match table_list(doc, findings, &base, root.get(name)) {
        Got::Absent => Got::Absent,
        Got::Invalid => Got::Invalid,
        Got::Valid(list) => Got::Valid(List {
            items: list
                .items
                .into_iter()
                .map(|(index, (target, at))| {
                    let element = field(&base, &index.to_string());
                    (index, read_target(doc, findings, &element, target, at))
                })
                .collect(),
            had_invalid: list.had_invalid,
        }),
    }
}

fn read_target(doc: Doc<'_>, findings: &mut Findings, base: &[String], target: &Mapping, at: Option<Range<usize>>) -> TargetDecl {
    // Validated for its diagnostics; a gated target is still a candidate.
    let _ = string_list(doc, findings, &field(base, "required-features"), target.get("required-features"));
    TargetDecl {
        name: string(doc, findings, &field(base, "name"), target.get("name")),
        path: string(doc, findings, &field(base, "path"), target.get("path")),
        at,
    }
}

const SOURCE_INPUTS: &str = "source-inputs";

fn read_source_inputs(doc: Doc<'_>, findings: &mut Findings, package: &Mapping) -> Got<List<Text>> {
    let mut base = key("package");
    let mut current = package;
    for name in ["metadata", "ci", "tests"] {
        base.push(name.to_owned());
        match table(doc, findings, &base, current.get(name)) {
            Got::Valid(next) => current = next,
            Got::Absent => return Got::Absent,
            Got::Invalid => return Got::Invalid,
        }
    }
    string_list(doc, findings, &field(&base, SOURCE_INPUTS), current.get(SOURCE_INPUTS))
}

/// Source suffixes under `ci-test-inputs-v1`, as listed in the planner's tables.
const SOURCE_SUFFIXES: &[&str] = &[
    "bash", "c", "cc", "cjs", "cpp", "cs", "css", "fish", "go", "h", "hpp", "html", "java",
    "js", "jsx", "kt", "lua", "mjs", "nu", "php", "pl", "proto", "ps1", "py", "rb", "rs",
    "scala", "scm", "scss", "sh", "sql", "svelte", "swift", "ts", "tsx", "vue", "zsh",
];

/// Keep the eligible declarations even when another list element is invalid.
pub(super) fn source_input_paths(
    doc: Doc<'_>,
    findings: &mut Findings,
    dir: &[u8],
    files: &BTreeSet<Vec<u8>>,
    list: &List<Text>,
) -> Vec<GitPath> {
    let field = ["package", "metadata", "ci", "tests", SOURCE_INPUTS].map(str::to_owned);
    let mut seen = BTreeSet::new();
    let mut accepted = Vec::new();
    for (index, text) in &list.items {
        let path = text.value.as_bytes();
        let portable = !text.value.contains('\\') && join(b"", &text.value).as_deref() == Some(path);
        let basename = text.value.rsplit_once('/').map_or(text.value.as_str(), |(_, name)| name);
        let source = basename.rsplit_once('.').is_some_and(|(stem, suffix)| {
            !stem.is_empty() && SOURCE_SUFFIXES.contains(&suffix.to_lowercase().as_str())
        });
        if portable && source && !is_within(dir, path) && files.contains(path) && seen.insert(path) {
            accepted.push(GitPath::from(path));
        } else {
            findings.diagnostic(doc.diagnostic(DiagnosticCode::InvalidElement, &field, text.at.as_ref()).index(*index));
        }
    }
    accepted
}
