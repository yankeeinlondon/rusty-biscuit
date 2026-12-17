//! What today's extractor and resolver report for a generated fixture, in
//! the same shape as the fixture expectations, so the trial can compare an
//! indexed answer, an uncached answer and the written expectation.

use std::collections::HashMap;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::change::CachePolicy;
use crate::error::TreeHuggerError;
use crate::file::query::{Capability, SymbolQuery};
use crate::package::references::{
    EvidenceKind, PackageInventory, PackageReferenceRequest, PackageScope, ReferenceSeed, RouteKind, Tier,
    package_references,
};
use crate::shared::{CoverageState, LimitReason, SymbolId, SymbolKindV2, SymbolRecord};
use crate::SourceFile;

/// One declaration as the extractor reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ObservedDeclaration {
    /// Package-relative, `/`-separated.
    pub path: String,
    pub qualified_name: String,
    pub kind: SymbolKindV2,
    pub keyword: Option<String>,
    pub line: usize,
    pub start_byte: u32,
    pub has_docs: Option<bool>,
    pub id: SymbolId,
}

/// One proven evidence site as the package search reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ObservedLink {
    pub source: String,
    pub owner: Option<String>,
    pub target_path: String,
    pub target: String,
    pub target_kind: SymbolKindV2,
    pub kind: EvidenceKind,
    pub tier: Tier,
    pub line: usize,
    pub written: String,
    pub route: Vec<(RouteKind, String, usize)>,
}

/// One owning region whose reference coverage is limited.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ObservedLimit {
    pub path: String,
    pub owner: Option<String>,
    pub line: usize,
    pub reasons: Vec<LimitReason>,
}

/// A fixture's declarations, direct proven links, name-only leads and
/// limited regions, each sorted.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Observed {
    pub declarations: Vec<ObservedDeclaration>,
    pub links: Vec<ObservedLink>,
    /// Name-only sites: leads a store keeps out of its proven links.
    pub name_only: Vec<ObservedLink>,
    pub limits: Vec<ObservedLimit>,
}

/// The declarations and links of the package rooted at `root`, analyzed in
/// memory (no cache) with every declaration as a seed.
///
/// ## Errors
///
/// A scope, capture or analysis failure.
pub fn observe(root: &Path) -> Result<Observed, TreeHuggerError> {
    let root = crate::file_identity(root);
    let scope = PackageScope::discover(&root, &root).map_err(|error| TreeHuggerError::Io {
        path: root.clone(),
        source: std::io::Error::other(error.to_string()),
    })?;
    let inventory = PackageInventory::capture(scope, HashMap::new())?;
    let query = SymbolQuery::new().capabilities([Capability::Metrics, Capability::Documentation, Capability::Occurrences]);
    let relative = |path: &Path| path.strip_prefix(&root).unwrap_or(path).to_string_lossy().replace('\\', "/");
    let mut declarations = Vec::new();
    let mut limits = Vec::new();
    let mut seeds = Vec::new();
    let mut by_id: HashMap<SymbolId, (PathBuf, String)> = HashMap::new();
    for file in &inventory.files {
        let result = SourceFile::read(&file.path)?.query(&query)?;
        let prefix = result.name_prefix().to_string();
        for region in &result.index.reference_coverage {
            if region.state == CoverageState::Limited {
                limits.push(ObservedLimit {
                    path: relative(&file.path),
                    owner: region.owner.as_ref().map(|owner| {
                        let name = owner.qualified_name.as_deref().unwrap_or(&owner.name);
                        name.strip_prefix(prefix.as_str()).unwrap_or(name).to_string()
                    }),
                    line: region.span.start.line as usize,
                    reasons: region.reasons.clone(),
                });
            }
        }
        for record in &result.index.symbols {
            let mut record = record.clone();
            if !record.identity.is_namespace_rooted
                && let Some(in_file) = record.identity.qualified_name.strip_prefix(&prefix)
            {
                record.identity.qualified_name = in_file.to_string();
            }
            let record = &record;
            declarations.push(declaration(&relative(&file.path), record));
            by_id.insert(record.id.clone(), (file.path.clone(), record.identity.qualified_name.clone()));
            seeds.push(ReferenceSeed {
                file: file.path.clone(),
                language: record.language,
                id: Some(record.id.clone()),
                name: record.identity.name.clone(),
                qualified_name: record.identity.qualified_name.clone(),
                kind: record.kind,
                scope: record.scope,
                container_name: record.identity.container_name.clone(),
            });
        }
    }
    let report = package_references(PackageReferenceRequest {
        inventory: &inventory,
        seeds: &seeds,
        cache: CachePolicy::Disabled,
        include_name_only: true,
        depth: NonZeroUsize::MIN,
        base: None,
    })?;
    let mut links = Vec::new();
    let mut name_only = Vec::new();
    for (seed, found) in seeds.iter().zip(&report.seeds) {
        for dependent in &found.dependents {
            let into = if dependent.tier == Tier::NameOnly { &mut name_only } else { &mut links };
            for site in &dependent.evidence {
                into.push(ObservedLink {
                    source: relative(&dependent.path),
                    owner: dependent.owner.as_ref().map(|owner| owner.qualified_name.clone()),
                    target_path: relative(&seed.file),
                    target: seed.qualified_name.clone(),
                    target_kind: seed.kind,
                    kind: site.kind,
                    tier: dependent.tier,
                    line: site.span.start.line as usize,
                    written: site.written.clone(),
                    route: site.route.iter().map(|step| (step.kind, relative(&step.path), step.span.start.line as usize)).collect(),
                });
            }
        }
    }
    declarations.sort_by(|left, right| (&left.path, left.start_byte, &left.id.0).cmp(&(&right.path, right.start_byte, &right.id.0)));
    let order = |left: &ObservedLink, right: &ObservedLink| {
        (&left.source, left.line, &left.written, &left.target_path, &left.target, left.target_kind)
            .cmp(&(&right.source, right.line, &right.written, &right.target_path, &right.target, right.target_kind))
    };
    links.sort_by(order);
    name_only.sort_by(order);
    limits.sort_by(|left, right| (&left.path, left.line).cmp(&(&right.path, right.line)));
    Ok(Observed { declarations, links, name_only, limits })
}

fn declaration(path: &str, record: &SymbolRecord) -> ObservedDeclaration {
    ObservedDeclaration {
        path: path.to_string(),
        qualified_name: record.identity.qualified_name.clone(),
        kind: record.kind,
        keyword: record.identity.keyword.clone(),
        line: record.source.declaration_span.start.line as usize,
        start_byte: record.source.declaration_span.start_byte,
        has_docs: record.metrics.as_ref().and_then(|metrics| metrics.has_docs),
        id: record.id.clone(),
    }
}
