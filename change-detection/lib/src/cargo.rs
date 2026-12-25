//! Side-local Cargo ownership, targets, dependency declarations and lockfile
//! rows (Rules 8–9).
//!
//! [`CargoSide::read`] interprets every regular `Cargo.toml` captured on one
//! side (never the live checkout), sharing parsed trees through
//! [`ParseCache`]. Workspace membership is decided in `workspace`,
//! declared-versus-effective dependency facts in `deps`, targets and the
//! literal module tree in `targets`, and `Cargo.lock` rows in `lock`. The
//! wire contract is the "Dependency changes" and "Files" sections of
//! `docs/report.md`.

mod deps;
mod locator;
mod lock;
mod manifest;
mod paths;
mod shape;
mod targets;
mod workspace;

#[cfg(test)]
mod tests;

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use crate::config::{ParseCache, Parsed};
use crate::report::{
    Analysis, ChangedField, Conditional, ConfigFormat, DependencyChange, DiagnosticCode, Entry, GitPath,
    Limit, LimitCode, ManifestChangeKind, ManifestDependencyChange, Membership, Owner, Side,
};
use crate::side::{
    BuildScriptModule, Findings, MAX_ANALYZED_FILE_BYTES, ModuleDecl, PackageTargetEvidence, PlacementPackage,
    ReadOutcome, RustFileContext, Snapshot, TargetModule,
};
use deps::{Inheritance, Resolved, Resolver};
use manifest::{Declarations, Inheritable, Unread, WorkspaceDecl};
use paths::{ancestors, file_name, manifest_in, parent, utf8};
use shape::{Doc, Got, Text};
use targets::{Discovery, PackageTargets};

/// A package on one side: its name and the manifest declaring it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct PackageId {
    pub name: String,
    pub manifest: GitPath,
}

/// A resolved internal path dependency on one side: `dependent` declares
/// `dependency`, under the declaring table, target expression and optional
/// status in `conditional`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PackageEdge {
    pub dependent: PackageId,
    pub dependency: PackageId,
    pub conditional: Conditional,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Edition {
    E2015,
    E2018,
    E2021,
    E2024,
    /// Inherited without a workspace value, or a spelling this analyzer
    /// does not know.
    Unknown,
}

impl Edition {
    fn parse(text: &str) -> Self {
        match text {
            "2015" => Self::E2015,
            "2018" => Self::E2018,
            "2021" => Self::E2021,
            "2024" => Self::E2024,
            _ => Self::Unknown,
        }
    }

    fn accepts_legacy_dependency_tables(self) -> bool {
        matches!(self, Self::E2015 | Self::E2018 | Self::E2021)
    }
}

/// What kind of manifest a captured `Cargo.toml` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// Unreadable, too large, malformed, or with an invalid `package` table.
    Unknown,
    Package,
    /// A virtual workspace root.
    WorkspaceOnly,
    /// Neither a package nor a workspace.
    Neither,
}

#[derive(Debug)]
struct Loaded {
    parsed: Rc<Parsed>,
    pub decl: Declarations,
}

#[derive(Debug)]
struct ManifestRecord {
    pub path: Vec<u8>,
    pub git_path: GitPath,
    pub dir: Vec<u8>,
    loaded: Option<Loaded>,
    /// The manifest exists on this side but could not be loaded, so none of
    /// its declarations is proven absent.
    unreadable: bool,
}

impl ManifestRecord {
    fn loaded(&self) -> Option<&Loaded> {
        self.loaded.as_ref()
    }

    fn text(&self) -> &str {
        match self.loaded.as_ref().map(|loaded| loaded.parsed.as_ref()) {
            Some(Parsed::Valid(document)) => &document.text,
            _ => "",
        }
    }

    fn doc(&self, side: Side) -> Doc<'_> {
        Doc {
            side,
            path: &self.git_path,
            text: self.text(),
        }
    }

    fn shape(&self) -> Shape {
        let Some(loaded) = &self.loaded else { return Shape::Unknown };
        match (&loaded.decl.package, loaded.decl.workspace.is_present()) {
            (Got::Valid(_), _) => Shape::Package,
            (Got::Invalid, _) => Shape::Unknown,
            (Got::Absent, true) => Shape::WorkspaceOnly,
            (Got::Absent, false) => Shape::Neither,
        }
    }

    fn package_name(&self) -> Option<&Text> {
        self.loaded.as_ref()?.decl.package.valid()?.name.valid()
    }

    fn package_id(&self) -> Option<PackageId> {
        (self.shape() == Shape::Package).then_some(())?;
        Some(PackageId {
            name: self.package_name()?.value.clone(),
            manifest: self.git_path.clone(),
        })
    }
}

/// All Cargo facts of one captured side.
pub(crate) struct CargoSide {
    side: Side,
    manifests: BTreeMap<Vec<u8>, ManifestRecord>,
    assigned: BTreeMap<Vec<u8>, workspace::Assigned>,
    targets: BTreeMap<Vec<u8>, PackageTargets>,
    resolved: Vec<Resolved>,
    /// Regions, by declaring manifest, whose declarations are unknown.
    unread: Vec<(GitPath, Unread)>,
    source_inputs: Vec<(PackageId, GitPath)>,
    /// Placements may cross manifest directories, so index the side once.
    modules: OnceCell<ModuleIndex>,
}

struct ModuleIndex {
    targets: BTreeMap<Vec<u8>, Vec<TargetModule>>,
    build_scripts: BTreeMap<Vec<u8>, BTreeSet<BuildScriptModule>>,
    uncertain_roots: BTreeSet<Vec<u8>>,
    packages: Rc<BTreeMap<GitPath, PackageTargetEvidence>>,
}

impl CargoSide {
    pub(crate) fn read(snapshot: &dyn Snapshot, cache: &ParseCache, findings: &mut Findings) -> CargoSide {
        let side = snapshot.side();
        let mut manifests = BTreeMap::new();
        let mut files = BTreeSet::new();
        for (path, entry) in snapshot.entries() {
            if !matches!(entry, Entry::Blob { .. }) {
                continue;
            }
            files.insert(path.clone());
            if file_name(path) == b"Cargo.toml" {
                let record = load_manifest(snapshot, path, cache, findings);
                manifests.insert(path.clone(), record);
            }
        }
        // A manifest whose capture failed exists on this side: its record
        // makes it unreadable rather than deleted.
        for path in snapshot.failed() {
            if file_name(path) == b"Cargo.toml" {
                let record = load_manifest(snapshot, path, cache, findings);
                manifests.insert(path.to_vec(), record);
            }
        }

        let assigned = workspace::assign(side, &manifests, findings);
        let root_of = |path: &Vec<u8>| -> Option<&ManifestRecord> {
            let outcome = assigned.get(path)?;
            (outcome.membership == Membership::Member).then_some(())?;
            manifests.get(outcome.root.as_ref()?)
        };

        let mut targets = BTreeMap::new();
        let mut resolved = Vec::new();
        let mut source_inputs = Vec::new();
        let mut unread = Vec::new();
        for (path, record) in &manifests {
            if record.unreadable {
                unread.push((record.git_path.clone(), Unread::MANIFEST));
            }
            let Some(loaded) = record.loaded() else { continue };
            unread.extend(loaded.decl.unread.iter().map(|region| (record.git_path.clone(), region.clone())));
            let doc = record.doc(side);
            let root = root_of(path);
            let inheritance = root.and_then(|root| {
                let decl = root.loaded()?.decl.workspace.valid()?;
                Some(Inheritance { root, decl })
            });
            let edition = match loaded.decl.package.valid() {
                Some(package) => {
                    check_inherited_version(doc, &package.version, root, findings);
                    let workspace = inheritance.as_ref().map(|inheritance| inheritance.decl);
                    if let Inheritable::Inherit(at) = &package.edition
                        && workspace.and_then(|workspace| workspace.package_edition.valid()).is_none()
                    {
                        findings.limit(doc.limit(LimitCode::UnresolvedInheritance, at.as_ref()));
                    }
                    edition_of(&package.edition, workspace)
                }
                None => Edition::Unknown,
            };
            if let Some(package) = loaded.decl.package.valid() {
                let discovery = Discovery {
                    doc,
                    dir: &record.dir,
                    files: &files,
                    package_name: record.package_name().map(|name| name.value.as_str()),
                    edition,
                };
                targets.insert(path.clone(), discovery.discover(package, &loaded.decl.targets, findings));
            }
            let resolver = Resolver {
                doc,
                record,
                manifests: &manifests,
                inheritance,
                edition,
            };
            if !edition.accepts_legacy_dependency_tables() {
                for legacy in &loaded.decl.legacy_tables {
                    if edition == Edition::E2024 {
                        findings.diagnostic(doc.diagnostic(DiagnosticCode::InvalidField, &legacy.field, legacy.at.as_ref()));
                    }
                    if let Some(region) = &legacy.region {
                        findings.limit(doc.limit(LimitCode::StructuredComparisonUnavailable, legacy.at.as_ref()));
                        unread.push((record.git_path.clone(), region.clone()));
                    }
                }
            }
            for decl in &loaded.decl.deps {
                // Keep authored-field diagnostics even when the surrounding
                // table cannot establish dependency facts.
                let facts = resolver.resolve(decl, findings);
                if decl.eligible(edition) {
                    resolved.push(facts);
                }
            }
            let definitions = Resolver {
                inheritance: None,
                ..resolver
            };
            if let Some(workspace) = loaded.decl.workspace.valid() {
                for decl in &workspace.deps {
                    resolved.push(definitions.resolve(decl, findings));
                }
            }
            if let Some(list) = loaded.decl.source_inputs.valid() {
                let paths = manifest::source_input_paths(doc, findings, &record.dir, &files, list);
                if let Some(id) = record.package_id() {
                    source_inputs.extend(paths.into_iter().map(|path| (id.clone(), path)));
                }
            }
        }

        CargoSide {
            side,
            manifests,
            assigned,
            targets,
            resolved,
            unread,
            source_inputs,
            modules: OnceCell::new(),
        }
    }

    /// The deepest captured manifest directory holding `path`, with its
    /// manifest.
    fn manifest_for(&self, path: &[u8]) -> Option<&ManifestRecord> {
        ancestors(path).find_map(|dir| self.manifests.get(&manifest_in(dir)))
    }

    /// Owner of a repository path on this side: the package in the deepest
    /// manifest directory holding it. A path under a virtual workspace
    /// manifest has no owner; one under a manifest that could not be read
    /// has an owner with no package and `unestablished` membership.
    pub(crate) fn owner_of(&self, path: &[u8]) -> Option<Owner> {
        let record = self.manifest_for(path)?;
        let area = utf8(&record.dir)
            .map(sniff::filesystem::repo::package_area_from_manifest_dir)
            .filter(|area| !area.is_empty());
        match record.shape() {
            Shape::Unknown => Some(Owner {
                package: None,
                manifest: Some(record.git_path.clone()),
                workspace_root: None,
                area,
                membership: Membership::Unestablished,
            }),
            Shape::Package => {
                let assigned = self.assigned.get(&record.path);
                Some(Owner {
                    package: record.package_name().map(|name| name.value.clone()),
                    manifest: Some(record.git_path.clone()),
                    workspace_root: assigned.and_then(|outcome| outcome.root.clone()).map(GitPath::new),
                    area,
                    membership: assigned.map_or(Membership::Unestablished, |outcome| outcome.membership),
                })
            }
            Shape::WorkspaceOnly | Shape::Neither => None,
        }
    }

    /// All captured placements of this file, plus its separate owning
    /// package for the fallback candidate when no ordinary target is known.
    pub(crate) fn rust_context(
        &self,
        snapshot: &dyn Snapshot,
        path: &[u8],
        rust: &crate::source::RustCache,
        findings: &mut Findings,
    ) -> RustFileContext {
        self.rust_context_with(snapshot, path, &|bytes| rust.module_declarations(bytes), findings)
    }

    fn rust_context_with(
        &self,
        snapshot: &dyn Snapshot,
        path: &[u8],
        declarations: &dyn Fn(&[u8]) -> Option<Vec<ModuleDecl>>,
        findings: &mut Findings,
    ) -> RustFileContext {
        let modules = self.modules.get_or_init(|| self.module_index(snapshot, declarations, findings));
        let owner = self.manifest_for(path).filter(|record| matches!(record.shape(), Shape::Package | Shape::Unknown));
        let mut context = RustFileContext {
            package: owner.and_then(ManifestRecord::package_name).map(|name| name.value.clone()),
            package_manifest: owner.map(|record| record.git_path.clone()),
            targets: modules.targets.get(path).cloned().unwrap_or_default(),
            packages: Rc::clone(&modules.packages),
            build_scripts: modules.build_scripts.get(path).cloned().unwrap_or_default(),
        };
        if context.targets.is_empty() && context.build_scripts.is_empty()
            && let Some(owner) = context.package_manifest.as_ref().and_then(|manifest| context.packages.get(manifest))
        {
            let package = context.owner();
            context.targets.extend(owner.incomplete_walks.iter().map(|target| {
                TargetModule {
                    package: package.clone(),
                    kind: target.kind,
                    name: target.name.clone(),
                    module_path: None,
                    conditional: false,
                    test_only: false,
                }
            }));
        }
        let limit = |code| Limit::new(code, Analysis::Cargo).side(self.side).path(GitPath::from(path));
        if (context.targets.is_empty() && context.build_scripts.is_empty()
                && owner.is_some_and(|record| record.shape() == Shape::Package))
            || modules.uncertain_roots.contains(path)
        {
            findings.limit(limit(LimitCode::TargetUnknown));
        }
        if context.targets.iter().any(|target| target.module_path.is_none()) {
            findings.limit(limit(LimitCode::ModulePathUnknown));
        }
        context
    }

    fn module_index(
        &self,
        snapshot: &dyn Snapshot,
        declarations: &dyn Fn(&[u8]) -> Option<Vec<ModuleDecl>>,
        findings: &mut Findings,
    ) -> ModuleIndex {
        // The same root can belong to multiple ordinary targets and also a
        // build script. Its literal child paths and gates are the same.
        let roots: BTreeSet<&[u8]> = self.targets.values().flat_map(|package| {
            let build_script = package.build_script.as_deref()
                .filter(|path| matches!(snapshot.entries().get(*path), Some(Entry::Blob { .. })));
            package.targets.iter().map(|target| target.root.as_slice()).chain(build_script)
        }).collect();
        let failed = snapshot.failed().into_iter().collect();
        let walks: BTreeMap<_, _> = roots.into_iter().map(|root| {
            (root, targets::walk(self.side, snapshot, root, &failed, declarations, findings))
        }).collect();

        let mut targets = BTreeMap::<Vec<u8>, Vec<TargetModule>>::new();
        let mut build_scripts = BTreeMap::<Vec<u8>, BTreeSet<BuildScriptModule>>::new();
        let mut uncertain_roots = BTreeSet::new();
        let mut packages = BTreeMap::new();
        for record in self.manifests.values() {
            let package = PlacementPackage {
                manifest: Some(record.git_path.clone()),
                name: record.package_name().map(|name| name.value.clone()),
            };
            let mut evidence = PackageTargetEvidence {
                name: package.name.clone(),
                uncertainty: None,
                incomplete_walks: BTreeSet::new(),
            };
            if let Some(declared) = self.targets.get(&record.path) {
                uncertain_roots.extend(declared.uncertain_roots.iter().cloned());
                for target in &declared.targets {
                    let walk = &walks[target.root.as_slice()];
                    if walk.incomplete {
                        evidence.incomplete_walks.insert(crate::report::TestTarget {
                            kind: target.kind, name: target.name.clone(),
                        });
                    }
                    for (file, routes) in &walk.files {
                        targets.entry(file.clone()).or_default().extend(routes.iter().map(|route| TargetModule {
                            package: package.clone(),
                            kind: target.kind,
                            name: target.name.clone(),
                            module_path: Some(route.module_path.clone()),
                            conditional: route.conditional,
                            test_only: route.test_only,
                        }));
                    }
                }
                if let Some(walk) = declared.build_script.as_deref().and_then(|root| walks.get(root)) {
                    for (file, routes) in &walk.files {
                        build_scripts.entry(file.clone()).or_default().extend(routes.iter().map(|route| {
                            BuildScriptModule {
                                root: route.module_path.is_empty(),
                                conditional: route.conditional,
                                test_only: route.test_only,
                            }
                        }));
                    }
                }
                evidence.uncertainty = Some(declared.uncertain_targets.clone());
            }
            if matches!(record.shape(), Shape::Package | Shape::Unknown) {
                packages.insert(record.git_path.clone(), evidence);
            }
        }
        for placements in targets.values_mut() {
            placements.sort_unstable();
            placements.dedup();
        }
        ModuleIndex { targets, build_scripts, uncertain_roots, packages: Rc::new(packages) }
    }

    /// Resolved internal path-dependency edges on this side, sorted.
    pub(crate) fn dependency_edges(&self) -> Vec<PackageEdge> {
        let mut edges: Vec<PackageEdge> = self
            .resolved
            .iter()
            .filter(|resolved| resolved.key.scope == crate::report::DependencyScope::Package)
            .filter_map(|resolved| {
                let dependent = self.manifests.get(resolved.key.manifest.as_bytes())?.package_id()?;
                Some(PackageEdge {
                    dependent,
                    dependency: resolved.internal.clone()?,
                    conditional: resolved.conditional(),
                })
            })
            .collect();
        edges.sort();
        edges.dedup();
        edges
    }

    /// Eligible repository-relative `[package.metadata.ci.tests].source-inputs`
    /// declarations on this side.
    pub(crate) fn source_inputs(&self) -> Vec<(PackageId, GitPath)> {
        self.source_inputs.clone()
    }

    pub(crate) fn packages(&self) -> Vec<PackageId> {
        self.manifests.values().filter_map(ManifestRecord::package_id).collect()
    }

    /// Whether this side establishes that `key` declares nothing: false
    /// when the region that would hold it could not be read.
    fn rules_out(&self, key: &deps::DeclKey) -> bool {
        !self.unread.iter().any(|(manifest, region)| {
            *manifest == key.manifest && region.covers(key.scope, key.table, key.target.as_deref())
        })
    }
}

fn load_manifest(snapshot: &dyn Snapshot, path: &[u8], cache: &ParseCache, findings: &mut Findings) -> ManifestRecord {
    let side = snapshot.side();
    let git_path = GitPath::from(path);
    // An existing manifest that cannot be loaded establishes neither
    // membership nor any declaration.
    let unestablished = |findings: &mut Findings| {
        for code in [LimitCode::MembershipUnestablished, LimitCode::StructuredComparisonUnavailable] {
            findings.limit(Limit::new(code, Analysis::Cargo).side(side).path(git_path.clone()));
        }
    };
    let read = snapshot.read(path, MAX_ANALYZED_FILE_BYTES);
    let absent = matches!(read, Ok(ReadOutcome::Absent));
    let loaded = match read {
        Ok(ReadOutcome::Bytes(bytes)) => {
            let parsed = cache.parse(ConfigFormat::Toml, &bytes);
            match parsed.as_ref() {
                Parsed::Valid(document) => match document.root.as_mapping() {
                    Some(root) => {
                        let doc = Doc {
                            side,
                            path: &git_path,
                            text: &document.text,
                        };
                        let decl = manifest::read(doc, findings, root);
                        Some(Loaded {
                            parsed: parsed.clone(),
                            decl,
                        })
                    }
                    None => {
                        unestablished(findings);
                        None
                    }
                },
                Parsed::Malformed(malformed) => {
                    malformed.report(Analysis::Cargo, side, &git_path, findings);
                    unestablished(findings);
                    None
                }
            }
        }
        Ok(ReadOutcome::TooLarge) => {
            findings.limit(
                Limit::new(LimitCode::AnalysisLimitReached, Analysis::Cargo)
                    .side(side)
                    .path(git_path.clone()),
            );
            unestablished(findings);
            None
        }
        Ok(ReadOutcome::Absent) => None,
        Err(error) => {
            findings.read_failed(error, side, path);
            unestablished(findings);
            None
        }
    };
    let unreadable = loaded.is_none() && !absent;
    ManifestRecord {
        path: path.to_vec(),
        git_path: git_path.clone(),
        dir: parent(path).to_vec(),
        loaded,
        unreadable,
    }
}

fn workspace_package_field<'a>(root: Option<&'a ManifestRecord>, pick: impl Fn(&'a manifest::WorkspaceDecl) -> &'a Got<Text>) -> Option<&'a Text> {
    pick(root?.loaded()?.decl.workspace.valid()?).valid()
}

fn edition_of(edition: &Inheritable, workspace: Option<&WorkspaceDecl>) -> Edition {
    match edition {
        // Cargo's default when no edition is written.
        Inheritable::Absent => Edition::E2015,
        Inheritable::Literal(text) => Edition::parse(&text.value),
        Inheritable::Inherit(_) => workspace
            .and_then(|workspace| workspace.package_edition.valid())
            .map_or(Edition::Unknown, |text| Edition::parse(&text.value)),
        Inheritable::Invalid => Edition::Unknown,
    }
}

fn check_inherited_version(doc: Doc<'_>, version: &Inheritable, root: Option<&ManifestRecord>, findings: &mut Findings) {
    if let Inheritable::Inherit(at) = version
        && workspace_package_field(root, |workspace| &workspace.package_version).is_none()
    {
        findings.limit(doc.limit(LimitCode::UnresolvedInheritance, at.as_ref()));
    }
}

/// `Cargo.lock` package-row changes between the sides of one lockfile path
/// (Rule 9).
pub(crate) fn compare_lockfile(
    old: Option<(&GitPath, &[u8])>,
    new: Option<(&GitPath, &[u8])>,
    cache: &ParseCache,
    findings: &mut Findings,
) -> Vec<DependencyChange> {
    lock::compare_lockfile(old, new, cache, findings)
}

/// Manifest dependency declaration records for every declaration whose
/// effective facts differ between the sides. A field rejected on one side
/// only differs even when its reported default matches the other side's
/// value; two `unestablished` values compare equal. Declarations are keyed by
/// scope, declaring manifest, table, literal target expression and alias.
/// An addition needs the old side to rule the key out, and a removal the new
/// side: a declaration missing from an unreadable manifest or table is
/// unknown, not absent.
pub(crate) fn compare_manifests(old: &CargoSide, new: &CargoSide, _findings: &mut Findings) -> Vec<DependencyChange> {
    let index = |side: &CargoSide| -> BTreeMap<deps::DeclKey, Resolved> {
        side.resolved.iter().map(|resolved| (resolved.key.clone(), resolved.clone())).collect()
    };
    let (old_index, new_index) = (index(old), index(new));
    let keys: BTreeSet<&deps::DeclKey> = old_index.keys().chain(new_index.keys()).collect();
    let mut out = Vec::new();
    for key in keys {
        let (before, after) = (old_index.get(key), new_index.get(key));
        let (change, changed_fields) = match (before, after) {
            (Some(_), None) if new.rules_out(key) => (ManifestChangeKind::Removed, None),
            (None, Some(_)) if old.rules_out(key) => (ManifestChangeKind::Added, None),
            (Some(_), None) | (None, Some(_)) => continue,
            (Some(before), Some(after)) => {
                let fields = changed_fields(before, after);
                if fields.is_empty() {
                    continue;
                }
                (ManifestChangeKind::Modified, Some(fields))
            }
            (None, None) => continue,
        };
        out.push(DependencyChange::Manifest(ManifestDependencyChange {
            old_manifest: before.map(|_| key.manifest.clone()),
            new_manifest: after.map(|_| key.manifest.clone()),
            scope: key.scope,
            table: key.table,
            target: key.target.clone(),
            alias: key.alias.clone(),
            change,
            changed_fields,
            old: before.map(|resolved| resolved.facts.clone()),
            new: after.map(|resolved| resolved.facts.clone()),
            old_location: before.and_then(|resolved| resolved.location),
            new_location: after.and_then(|resolved| resolved.location),
        }));
    }
    out
}

fn changed_fields(before: &Resolved, after: &Resolved) -> Vec<ChangedField> {
    let (a, b) = (&before.facts, &after.facts);
    let source_changed = before.identity != after.identity
        || a.source_class != b.source_class
        || a.locator != b.locator
        || a.internal_target != b.internal_target;
    let fields = [
        (ChangedField::Package, a.package != b.package),
        (ChangedField::Requirement, a.requirement != b.requirement),
        (ChangedField::Source, source_changed),
        (ChangedField::Optional, a.optional != b.optional),
        (ChangedField::DefaultFeatures, a.default_features != b.default_features),
        (ChangedField::Features, a.features != b.features),
        (ChangedField::WorkspaceInherited, a.workspace_inherited != b.workspace_inherited),
    ];
    fields
        .into_iter()
        .filter_map(|(field, changed)| {
            let validity_changed = before.rejected.contains(&field) != after.rejected.contains(&field);
            (changed || validity_changed).then_some(field)
        })
        .collect()
}
