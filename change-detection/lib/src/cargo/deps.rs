//! Declared versus effective dependency facts, resolved on one side.

use std::collections::{BTreeMap, BTreeSet};

use super::locator::sanitize;
use super::manifest::{DepDecl, DepSpec, WorkspaceDecl};
use super::paths::{join, manifest_in, utf8};
use super::shape::{Doc, Got, field};
use super::{Edition, ManifestRecord, PackageId, Shape};
use crate::report::{
    ChangedField, Conditional, DeclaredField, DependencyFacts, DependencyScope, DependencyTable, DiagnosticCode,
    FeatureSelection, GitPath, InternalTarget, LimitCode, SourceClass, Span, Tristate,
};
use crate::side::Findings;

/// The identity of one declaration across sides.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct DeclKey {
    pub scope: DependencyScope,
    pub manifest: GitPath,
    pub table: DependencyTable,
    pub target: Option<String>,
    pub alias: String,
}

/// One declaration with its effective facts on this side.
#[derive(Debug, Clone)]
pub(super) struct Resolved {
    pub key: DeclKey,
    pub facts: DependencyFacts,
    /// The full source spelling; compared across sides, never reported.
    pub identity: String,
    pub location: Option<Span>,
    pub internal: Option<PackageId>,
    /// Fields whose written value was rejected and is reported as its
    /// default (`requirement` absent, `package` the alias). Compared across
    /// sides so a rejected value never equals an absent one.
    pub rejected: BTreeSet<ChangedField>,
}

impl Resolved {
    pub(super) fn conditional(&self) -> Conditional {
        Conditional {
            target: self.key.target.clone(),
            optional: match self.facts.optional {
                Tristate::True => Some(true),
                Tristate::False => Some(false),
                Tristate::Unestablished => None,
            },
            table: Some(self.key.table),
        }
    }
}

/// The workspace a declaration inherits from.
pub(super) struct Inheritance<'a> {
    pub root: &'a ManifestRecord,
    pub decl: &'a WorkspaceDecl,
}

struct Source {
    class: SourceClass,
    locator: Option<String>,
    internal: Option<PackageId>,
    identity: String,
}

impl Source {
    fn unresolved(identity: impl Into<String>) -> Self {
        Self {
            class: SourceClass::Unresolved,
            locator: None,
            internal: None,
            identity: identity.into(),
        }
    }
}

/// The manifest and declaration that authored the source fields being
/// classified (the workspace root's definition for an inherited dependency).
struct SourceOrigin<'a> {
    doc: Doc<'a>,
    dir: &'a [u8],
    decl: &'a DepDecl,
    spec: &'a DepSpec,
}

pub(super) struct Resolver<'a> {
    pub doc: Doc<'a>,
    pub record: &'a ManifestRecord,
    pub manifests: &'a BTreeMap<Vec<u8>, ManifestRecord>,
    pub inheritance: Option<Inheritance<'a>>,
    pub edition: Edition,
}

impl Resolver<'_> {
    pub(super) fn resolve(&self, decl: &DepDecl, findings: &mut Findings) -> Resolved {
        let doc = self.doc;
        let at = decl.at.as_ref();
        let key = DeclKey {
            scope: decl.scope,
            manifest: GitPath::new(self.record.path.clone()),
            table: decl.table,
            target: decl.target.clone(),
            alias: decl.alias.clone(),
        };
        let base_field = decl_field(decl);
        let Some(spec) = &decl.spec else {
            return Resolved {
                key,
                facts: DependencyFacts {
                    package: decl.alias.clone(),
                    requirement: None,
                    source_class: SourceClass::Unresolved,
                    locator: None,
                    internal_target: None,
                    optional: Tristate::Unestablished,
                    default_features: Tristate::Unestablished,
                    features: FeatureSelection::Unestablished,
                    workspace_inherited: false,
                    declared_fields: Vec::new(),
                },
                identity: "invalid".to_owned(),
                location: doc.span(at),
                internal: None,
                rejected: BTreeSet::new(),
            };
        };
        if decl.scope == DependencyScope::WorkspaceDefinition && spec.optional.valid().is_some() {
            findings.diagnostic(doc.diagnostic(
                DiagnosticCode::InvalidField,
                &field(&base_field, "optional"),
                spec.optional_at.as_ref().or(at),
            ));
        }
        let legacy_default_unestablished = decl.scope == DependencyScope::Package
            && self.legacy_default_unestablished(doc, decl, spec, findings);
        let declared_fields: Vec<DeclaredField> = spec.declared.iter().copied().collect();

        match spec.workspace {
            Got::Valid(true) => {
                return self.inherited(decl, spec, key, legacy_default_unestablished, declared_fields, findings);
            }
            Got::Valid(false) => {
                findings.diagnostic(doc.diagnostic(
                    DiagnosticCode::InvalidField,
                    &field(&base_field, "workspace"),
                    spec.workspace_at.as_ref().or(at),
                ));
                return Resolved {
                    facts: DependencyFacts {
                        package: reported_package(decl, spec),
                        requirement: spec.version.valid().map(|text| text.value.clone()),
                        source_class: SourceClass::Unresolved,
                        locator: None,
                        internal_target: None,
                        optional: optional(&spec.optional),
                        default_features: Tristate::Unestablished,
                        features: FeatureSelection::Unestablished,
                        workspace_inherited: false,
                        declared_fields,
                    },
                    key,
                    identity: "workspace-false".to_owned(),
                    location: doc.span(at),
                    internal: None,
                    rejected: rejected(spec),
                };
            }
            Got::Invalid => {
                findings.limit(doc.limit(LimitCode::UnresolvedInheritance, at));
                return Resolved {
                    facts: DependencyFacts {
                        package: decl.alias.clone(),
                        requirement: None,
                        source_class: SourceClass::Unresolved,
                        locator: None,
                        internal_target: None,
                        optional: optional(&spec.optional),
                        default_features: Tristate::Unestablished,
                        // Whether a workspace list joins this one is unknown.
                        features: FeatureSelection::Unestablished,
                        workspace_inherited: false,
                        declared_fields,
                    },
                    key,
                    identity: "inheritance-invalid".to_owned(),
                    location: doc.span(at),
                    internal: None,
                    rejected: BTreeSet::new(),
                };
            }
            Got::Absent => {}
        }

        let package = reported_package(decl, spec);
        let origin = SourceOrigin {
            doc,
            dir: &self.record.dir,
            decl,
            spec,
        };
        let source = self.source(origin, at, findings);
        let default_features = match (&spec.default_features, legacy_default_unestablished) {
            (Got::Invalid, _) | (_, true) => Tristate::Unestablished,
            (Got::Valid(flag), false) => (*flag).into(),
            (Got::Absent, false) => Tristate::True,
        };
        Resolved {
            facts: DependencyFacts {
                package,
                requirement: spec.version.valid().map(|text| text.value.clone()),
                source_class: source.class,
                locator: source.locator,
                internal_target: internal_target(&source.internal),
                optional: optional(&spec.optional),
                default_features,
                features: features(spec),
                workspace_inherited: false,
                declared_fields,
            },
            key,
            identity: source.identity,
            location: doc.span(at),
            internal: source.internal,
            rejected: rejected(spec),
        }
    }

    fn inherited(
        &self,
        decl: &DepDecl,
        spec: &DepSpec,
        key: DeclKey,
        legacy_default_unestablished: bool,
        declared_fields: Vec<DeclaredField>,
        findings: &mut Findings,
    ) -> Resolved {
        let doc = self.doc;
        let at = decl.at.as_ref();
        let location = doc.span(at);
        let base_field = decl_field(decl);
        // Keep diagnostics for ignored member fields independent of the
        // effective dependency taken from the workspace definition.
        let not_inheritable = [
            ("version", &spec.version),
            ("path", &spec.path),
            ("git", &spec.git),
            ("registry", &spec.registry),
            ("registry-index", &spec.registry_index),
            ("package", &spec.package),
        ];
        for (name, value) in not_inheritable {
            if let Got::Valid(text) = value {
                findings.diagnostic(doc.diagnostic(
                    DiagnosticCode::InvalidField,
                    &field(&base_field, name),
                    text.at.as_ref().or(at),
                ));
            }
        }
        let found = self.inheritance.as_ref().and_then(|inheritance| {
            let definition = inheritance.decl.deps.iter().find(|candidate| candidate.alias == decl.alias)?;
            Some((inheritance, definition, definition.spec.as_ref()?))
        });
        let Some((inheritance, definition_decl, definition)) = found else {
            findings.limit(doc.limit(LimitCode::UnresolvedInheritance, at));
            return Resolved {
                facts: DependencyFacts {
                    package: decl.alias.clone(),
                    requirement: None,
                    source_class: SourceClass::Unresolved,
                    locator: None,
                    internal_target: None,
                    optional: optional(&spec.optional),
                    default_features: Tristate::Unestablished,
                    // The workspace list the member's joins is unknown.
                    features: FeatureSelection::Unestablished,
                    workspace_inherited: true,
                    declared_fields,
                },
                key,
                identity: "inheritance-unresolved".to_owned(),
                location,
                internal: None,
                rejected: BTreeSet::new(),
            };
        };
        let root_doc = inheritance.root.doc(doc.side);
        let legacy_definition_unestablished =
            self.legacy_default_unestablished(root_doc, definition_decl, definition, findings);
        if definition.workspace.is_present() {
            findings.limit(doc.limit(LimitCode::UnresolvedInheritance, at));
            return Resolved {
                facts: DependencyFacts {
                    package: decl.alias.clone(),
                    requirement: None,
                    source_class: SourceClass::Unresolved,
                    locator: None,
                    internal_target: None,
                    optional: optional(&spec.optional),
                    default_features: Tristate::Unestablished,
                    features: FeatureSelection::Unestablished,
                    workspace_inherited: true,
                    declared_fields,
                },
                key,
                identity: "inheritance-definition-invalid".to_owned(),
                location,
                internal: None,
                rejected: rejected(definition),
            };
        }
        let package = reported_package(decl, definition);
        let origin = SourceOrigin {
            doc: root_doc,
            dir: &inheritance.root.dir,
            decl: definition_decl,
            spec: definition,
        };
        let source = self.source(origin, at, findings);
        let union = match (features(definition), features(spec)) {
            (FeatureSelection::Known(mut union), FeatureSelection::Known(member)) => {
                union.extend(member);
                union.sort();
                union.dedup();
                FeatureSelection::Known(union)
            }
            _ => FeatureSelection::Unestablished,
        };
        let default_features = match (&definition.default_features, &spec.default_features) {
            (Got::Invalid, _) | (_, Got::Invalid) => Tristate::Unestablished,
            _ if legacy_default_unestablished || legacy_definition_unestablished => Tristate::Unestablished,
            (Got::Valid(false), Got::Valid(true)) => Tristate::True,
            (Got::Valid(false), _) => Tristate::False,
            // The workspace enables default features; a member's `false`
            // cannot disable them. Cargo ignores it before 2024 and rejects
            // it from 2024 on.
            (_, Got::Valid(false)) => match self.edition {
                Edition::E2024 => {
                    let name = field(&base_field, "default-features");
                    findings.diagnostic(doc.diagnostic(
                        DiagnosticCode::InvalidField,
                        &name,
                        spec.default_features_at.as_ref().or(at),
                    ));
                    Tristate::Unestablished
                }
                Edition::Unknown => Tristate::Unestablished,
                Edition::E2015 | Edition::E2018 | Edition::E2021 => Tristate::True,
            },
            _ => Tristate::True,
        };
        Resolved {
            facts: DependencyFacts {
                package,
                requirement: definition.version.valid().map(|text| text.value.clone()),
                source_class: source.class,
                locator: source.locator,
                internal_target: internal_target(&source.internal),
                optional: optional(&spec.optional),
                default_features,
                features: union,
                workspace_inherited: true,
                declared_fields,
            },
            key,
            identity: format!("workspace:{}", source.identity),
            location,
            internal: source.internal,
            rejected: rejected(definition),
        }
    }

    /// The consuming package's edition governs the spelling in both manifests.
    /// A wrong shape already has a diagnostic from the parser.
    fn legacy_default_unestablished(
        &self,
        doc: Doc<'_>,
        decl: &DepDecl,
        spec: &DepSpec,
        findings: &mut Findings,
    ) -> bool {
        if !spec.underscore_default_features || spec.default_features.valid().is_none() {
            return false;
        }
        if self.edition == Edition::E2024 {
            findings.diagnostic(doc.diagnostic(
                DiagnosticCode::InvalidField,
                &field(&decl_field(decl), "default_features"),
                spec.default_features_at.as_ref().or(decl.at.as_ref()),
            ));
        }
        matches!(self.edition, Edition::E2024 | Edition::Unknown)
    }

    /// Classify a non-inherited source written in `origin.doc`, whose relative
    /// paths resolve against `origin.dir`. Diagnostics about the source fields
    /// attribute to `origin.doc` and `origin.decl`; resolution limits attribute
    /// to `self.doc` and `consumer_at`.
    fn source(
        &self,
        origin: SourceOrigin<'_>,
        consumer_at: Option<&std::ops::Range<usize>>,
        findings: &mut Findings,
    ) -> Source {
        let SourceOrigin {
            doc: declaring_doc,
            dir: declaring_dir,
            decl: declaring_decl,
            spec,
        } = origin;
        let invalid_source = [&spec.path, &spec.git, &spec.registry, &spec.registry_index]
            .iter()
            .any(|field| matches!(field, Got::Invalid));
        if invalid_source {
            return Source::unresolved("invalid");
        }
        if spec.path.is_present() && spec.git.is_present() {
            let name = field(&decl_field(declaring_decl), "path");
            let conflict_at = spec
                .path
                .valid()
                .and_then(|text| text.at.as_ref())
                .or(declaring_decl.at.as_ref());
            findings.diagnostic(declaring_doc.diagnostic(DiagnosticCode::InvalidField, &name, conflict_at));
            return Source::unresolved("ambiguous");
        }
        if let Got::Valid(path) = &spec.path {
            let Some(dir) = join(declaring_dir, &path.value) else {
                findings.limit(self.doc.limit(LimitCode::ExternalDependency, consumer_at));
                return Source {
                    class: SourceClass::PathExternal,
                    locator: None,
                    internal: None,
                    identity: format!("path-external:{}", path.value),
                };
            };
            let identity = format!("path:{}", GitPath::new(dir.clone()).display_escaped());
            return match internal_target_of(declaring_dir, &declaring_decl.alias, spec, self.manifests) {
                Some((_, target)) => Source {
                    class: SourceClass::PathInternal,
                    locator: utf8(&dir).map(|dir| if dir.is_empty() { ".".to_owned() } else { dir.to_owned() }),
                    internal: Some(target),
                    identity,
                },
                None => {
                    findings.limit(self.doc.limit(LimitCode::UnresolvedPathDependency, consumer_at));
                    Source::unresolved(identity)
                }
            };
        }
        let locate = |raw: &super::shape::Text, key: &str, findings: &mut Findings| {
            let sanitized = sanitize(&raw.value);
            if sanitized.is_none() {
                let name = field(&decl_field(declaring_decl), key);
                findings.diagnostic(declaring_doc.diagnostic(DiagnosticCode::LocatorOmitted, &name, raw.at.as_ref()));
            }
            sanitized
        };
        if let Got::Valid(git) = &spec.git {
            let mut identity = format!("git:{}", git.value);
            for (kind, value) in &spec.git_reference {
                identity.push_str(&format!(";{kind}={value}"));
            }
            return Source {
                class: SourceClass::Git,
                locator: locate(git, "git", findings),
                internal: None,
                identity,
            };
        }
        if let Got::Valid(index) = &spec.registry_index {
            return Source {
                class: SourceClass::Registry,
                locator: locate(index, "registry-index", findings),
                internal: None,
                identity: format!("registry-index:{}", index.value),
            };
        }
        let registry = spec.registry.valid().map_or("crates-io", |name| name.value.as_str());
        Source {
            class: SourceClass::Registry,
            locator: None,
            internal: None,
            identity: format!("registry:{registry}"),
        }
    }
}

fn decl_field(decl: &DepDecl) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(target) = &decl.target {
        out.push("target".to_owned());
        out.push(target.clone());
    }
    match (decl.scope, decl.table) {
        (DependencyScope::WorkspaceDefinition, _) => {
            out.push("workspace".to_owned());
            out.push("dependencies".to_owned());
        }
        (_, DependencyTable::Normal) => out.push("dependencies".to_owned()),
        (_, DependencyTable::Dev) if decl.underscore_table => out.push("dev_dependencies".to_owned()),
        (_, DependencyTable::Dev) => out.push("dev-dependencies".to_owned()),
        (_, DependencyTable::Build) if decl.underscore_table => out.push("build_dependencies".to_owned()),
        (_, DependencyTable::Build) => out.push("build-dependencies".to_owned()),
    }
    out.push(decl.alias.clone());
    out
}

/// The unambiguous internal package target a dependency declaration identifies
/// via `path`, shared by automatic workspace membership and reverse dependency
/// resolution.
///
/// An inherited path and package name come from the workspace definition.
/// Returns `None` for an invalid selector, an unusable effective source or
/// package name, or a missing, external, or mismatched target manifest.
pub(super) fn internal_path_target(
    declaring_dir: &[u8],
    decl: &DepDecl,
    workspace: Option<(&[u8], &WorkspaceDecl)>,
    manifests: &BTreeMap<Vec<u8>, ManifestRecord>,
) -> Option<(Vec<u8>, PackageId)> {
    let spec = decl.spec.as_ref()?;
    let (effective_dir, effective_spec) = match spec.workspace {
        Got::Absent => (declaring_dir, spec),
        Got::Valid(true) => {
            let (root_dir, workspace) = workspace?;
            let definition = workspace.deps.iter().find(|candidate| candidate.alias == decl.alias)?;
            let def_spec = definition.spec.as_ref()?;
            if def_spec.workspace.is_present() {
                return None;
            }
            (root_dir, def_spec)
        }
        Got::Valid(false) | Got::Invalid => return None,
    };
    internal_target_of(effective_dir, &decl.alias, effective_spec, manifests)
}

fn internal_target_of(
    declaring_dir: &[u8],
    alias: &str,
    spec: &DepSpec,
    manifests: &BTreeMap<Vec<u8>, ManifestRecord>,
) -> Option<(Vec<u8>, PackageId)> {
    if spec.workspace.is_present() {
        return None;
    }
    if [&spec.path, &spec.git, &spec.registry, &spec.registry_index]
        .iter()
        .any(|field| matches!(field, Got::Invalid))
    {
        return None;
    }
    if spec.path.is_present() && spec.git.is_present() {
        return None;
    }
    let Got::Valid(path) = &spec.path else {
        return None;
    };
    let expected = expected_package_name(alias, spec)?;
    let dir = join(declaring_dir, &path.value)?;
    let manifest = manifest_in(&dir);
    let name = manifests
        .get(&manifest)
        .filter(|record| record.shape() == Shape::Package)
        .and_then(ManifestRecord::package_name)?;
    (name.value == expected).then(|| {
        (
            dir,
            PackageId {
                name: name.value.clone(),
                manifest: GitPath::new(manifest),
            },
        )
    })
}

/// Package name used to match a target manifest: absent defaults to the
/// alias, a valid `package` overrides it, and a rejected `package` establishes
/// no target identity.
fn expected_package_name<'a>(alias: &'a str, spec: &'a DepSpec) -> Option<&'a str> {
    match &spec.package {
        Got::Absent => Some(alias),
        Got::Valid(text) => Some(text.value.as_str()),
        Got::Invalid => None,
    }
}

fn reported_package(decl: &DepDecl, spec: &DepSpec) -> String {
    spec.package.valid().map_or_else(|| decl.alias.clone(), |text| text.value.clone())
}

fn optional(flag: &Got<bool>) -> Tristate {
    match flag {
        Got::Absent => Tristate::False,
        Got::Valid(flag) => (*flag).into(),
        Got::Invalid => Tristate::Unestablished,
    }
}

/// The written features: none when absent, unestablished when the list or
/// any element of it was rejected (each rejection has its own diagnostic).
fn features(spec: &DepSpec) -> FeatureSelection {
    match &spec.features {
        Got::Absent => FeatureSelection::Known(Vec::new()),
        Got::Valid(list) if !list.had_invalid => {
            let mut out: Vec<String> = list.items.iter().map(|(_, text)| text.value.clone()).collect();
            out.sort();
            out.dedup();
            FeatureSelection::Known(out)
        }
        Got::Valid(_) | Got::Invalid => FeatureSelection::Unestablished,
    }
}

/// The reported fields that fell back to a default because `spec`'s value
/// was rejected.
fn rejected(spec: &DepSpec) -> BTreeSet<ChangedField> {
    [(ChangedField::Requirement, &spec.version), (ChangedField::Package, &spec.package)]
        .into_iter()
        .filter_map(|(field, value)| matches!(value, Got::Invalid).then_some(field))
        .collect()
}

fn internal_target(internal: &Option<PackageId>) -> Option<InternalTarget> {
    internal.as_ref().map(|id| InternalTarget {
        manifest: id.manifest.clone(),
        package: Some(id.name.clone()),
    })
}
