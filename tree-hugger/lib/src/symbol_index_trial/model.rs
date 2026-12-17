//! The trial's in-memory model of one captured package: its sources
//! analyzed through a private layout-1 cache, projected into declarations,
//! direct proven links and Rust public routes, ready to publish into the
//! trial index and to compare with what today's search reports.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::cache::SymbolCache;
use crate::change::{CachePolicy, ComparisonFacts, FileFacts};
use crate::error::TreeHuggerError;
use crate::file::query::{Capability, SymbolQuery};
use crate::glob_match;
use crate::package::references::{
    EvidenceKind, PackageInventory, PackageReferenceRequest, ReferenceSeed, RouteKind, Tier,
    trial_references_grouped, trial_resolve_paths,
};
use crate::shared::{
    CoverageState, FileSymbolIndex, LimitReason, ProgrammingLanguage, ReexportForm, ReexportLimitReason, SymbolId,
    SymbolKindV2, SymbolRecord, SymbolScope, TextSpan, VisibilityLevel,
};

/// A declaration's path-free key within its file's analysis: kind, in-file
/// qualified name and sibling ordinal, as `cache::storage::Locator`.
pub type Locator = (SymbolKindV2, String, u32);

/// One projected declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Declaration {
    pub locator: Locator,
    pub id: SymbolId,
    pub name: String,
    pub authored_struct: bool,
    pub docblocked: Option<bool>,
    pub commented: Option<bool>,
    pub local: bool,
    pub public: bool,
    pub is_test: bool,
    pub span: TextSpan,
    /// The enclosing declaration (an index into the file's declarations).
    pub parent: Option<usize>,
    /// Rust: declared inside an `impl Trait for …` block.
    pub in_trait_impl: bool,
}

impl Declaration {
    pub fn kind(&self) -> SymbolKindV2 {
        self.locator.0
    }

    pub fn qualified_name(&self) -> &str {
        &self.locator.1
    }
}

/// One analyzed source.
#[derive(Debug, Clone)]
pub struct AnalyzedFile {
    pub path: PathBuf,
    /// Package-relative, `/`-separated.
    pub relative: String,
    pub language: ProgrammingLanguage,
    pub analysis_key: String,
    pub declarations: Vec<Declaration>,
    /// Limited owning regions: owner's in-file name (`None` for file-level
    /// code) and reasons.
    pub limits: Vec<(Option<String>, Vec<LimitReason>)>,
    pub index: FileSymbolIndex,
    pub facts: Option<FileFacts>,
    pub parsed_with_recovery: bool,
}

/// The analyses the trial reads: the package search's full query plus
/// documentation metrics and comparison facts.
pub fn analysis_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([
        Capability::Declarations,
        Capability::Containment,
        Capability::Reexports,
        Capability::Flags,
        Capability::Occurrences,
        Capability::Metrics,
        Capability::Imports,
        Capability::Comparison,
    ])
}

/// Analyzes every inventory source through `cache` (or in memory).
///
/// ## Errors
///
/// The first source that cannot be analyzed.
pub fn analyze(inventory: &PackageInventory, cache: Option<&SymbolCache>) -> Result<Vec<AnalyzedFile>, TreeHuggerError> {
    use rayon::prelude::*;
    inventory.files.par_iter().map(|file| analyze_one(&inventory.scope.root, &file.path, &file.source, cache)).collect()
}

/// Analyzes one source of the package rooted at `root`.
///
/// ## Errors
///
/// As [`SymbolCache::query`].
pub fn analyze_one(
    root: &Path,
    path: &Path,
    source: &crate::SourceFile,
    cache: Option<&SymbolCache>,
) -> Result<AnalyzedFile, TreeHuggerError> {
    let query = analysis_query();
    let (result, analysis_key) = match cache {
        Some(cache) => (cache.query(source.clone(), &query)?.result, cache.key(source)?),
        None => (source.clone().query(&query)?, crate::cache::canonical_digest(&[source.source()])),
    };
    let prefix = result.name_prefix().to_string();
    let mut index = result.index;
    for record in &mut index.symbols {
        if !record.identity.is_namespace_rooted
            && !prefix.is_empty()
            && let Some(in_file) = record.identity.qualified_name.strip_prefix(&prefix)
        {
            record.identity.qualified_name = in_file.to_string();
        }
    }
    let facts = match index.comparison.take() {
        Some(ComparisonFacts::Analyzable(facts)) => Some(facts),
        _ => None,
    };
    let text = source.source();
    let positions: HashMap<&SymbolId, usize> = index.symbols.iter().enumerate().map(|(at, r)| (&r.id, at)).collect();
    let declarations = index
        .symbols
        .iter()
        .enumerate()
        .map(|(at, record)| project(record, at, text, index.language, &positions, facts.as_ref()))
        .collect();
    let limits = index
        .reference_coverage
        .iter()
        .filter(|region| region.state == CoverageState::Limited)
        .map(|region| {
            let owner = region.owner.as_ref().map(|owner| {
                let name = owner.qualified_name.as_deref().unwrap_or(&owner.name);
                name.strip_prefix(prefix.as_str()).unwrap_or(name).to_string()
            });
            (owner, region.reasons.clone())
        })
        .collect();
    Ok(AnalyzedFile {
        path: path.to_path_buf(),
        relative: relative(root, path),
        language: index.language,
        analysis_key,
        declarations,
        limits,
        parsed_with_recovery: index.parsed_with_recovery,
        index,
        facts,
    })
}

/// `path` relative to `root`, `/`-separated.
pub fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root).unwrap_or(path).to_string_lossy().replace('\\', "/")
}

fn project(
    record: &SymbolRecord,
    at: usize,
    text: &str,
    language: ProgrammingLanguage,
    positions: &HashMap<&SymbolId, usize>,
    facts: Option<&FileFacts>,
) -> Declaration {
    let ordinal = record
        .identity
        .stable_key
        .rsplit_once("::")
        .and_then(|(_, ordinal)| ordinal.parse::<u32>().ok())
        .unwrap_or(0);
    let docblocked = record.metrics.as_ref().and_then(|metrics| metrics.has_docs);
    let commented = match (docblocked, language) {
        (Some(true), _) => Some(true),
        (_, ProgrammingLanguage::Rust | ProgrammingLanguage::Python) => {
            Some(leading_comment(text, record.source.declaration_span.start_byte as usize, language))
        }
        (Some(false), _) | (None, _) => None,
    };
    let parent = record.relations.parent.as_ref().and_then(|parent| parent.id.as_ref()).and_then(|id| positions.get(id).copied());
    let in_trait_impl = facts
        .and_then(|facts| facts.declarations.get(at))
        .is_some_and(|fact| fact.impl_trait.is_some());
    Declaration {
        locator: (record.kind, record.identity.qualified_name.clone(), ordinal),
        id: record.id.clone(),
        name: record.identity.name.clone(),
        authored_struct: record.kind == SymbolKindV2::Type && record.identity.keyword.as_deref() == Some("struct"),
        docblocked,
        commented,
        local: record.scope == SymbolScope::Local,
        public: record.visibility.level == VisibilityLevel::Public,
        is_test: record.visibility.is_test,
        span: record.source.declaration_span.clone(),
        parent,
        in_trait_impl,
    }
}

/// Whether an ordinary comment ends on the line directly above the line
/// holding `start`, at the declaration's own indentation, with no blank
/// line between. Doc comments are documentation, not ordinary comments.
fn leading_comment(text: &str, start: usize, language: ProgrammingLanguage) -> bool {
    let line_start = text[..start.min(text.len())].rfind('\n').map_or(0, |at| at + 1);
    let indent = &text[line_start..start.min(text.len())];
    if !indent.chars().all(char::is_whitespace) {
        return false;
    }
    let Some(above_end) = line_start.checked_sub(1) else { return false };
    let above_start = text[..above_end].rfind('\n').map_or(0, |at| at + 1);
    let above = &text[above_start..above_end];
    let Some(comment) = above.strip_prefix(indent) else { return false };
    match language {
        ProgrammingLanguage::Python => comment.starts_with('#'),
        _ => comment.starts_with("//") && !comment.starts_with("///") && !comment.starts_with("//!"),
    }
}

/// One direct proven link, stored from owner to target.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub struct Link {
    pub source: String,
    /// The owner's symbol ID.
    pub owner: Option<String>,
    /// The owner's declaration start, or the ownerless region's start.
    pub region_start: u32,
    pub kind: EvidenceKind,
    pub tier: Tier,
    pub start_byte: u32,
    pub end_byte: u32,
    pub line: u32,
    pub column: u32,
    pub written: String,
    /// The target's symbol ID.
    pub target: String,
    pub target_relative: String,
    /// `(kind, relative path, start byte, line)` of each followed statement.
    pub route: Vec<(RouteKind, String, u32, u32)>,
}

/// Name-only leads and limits the search reported beside its proven links.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct LinkCoverage {
    pub name_only_sites: usize,
    pub limited_files: Vec<String>,
    pub inaccessible: Vec<String>,
    pub config_limits: usize,
}

/// Every declaration of `files` as a search seed.
pub fn seeds(files: &[AnalyzedFile]) -> Vec<ReferenceSeed> {
    files
        .iter()
        .flat_map(|file| {
            file.index.symbols.iter().map(move |record| ReferenceSeed {
                file: file.path.clone(),
                language: record.language,
                id: Some(record.id.clone()),
                name: record.identity.name.clone(),
                qualified_name: record.identity.qualified_name.clone(),
                kind: record.kind,
                scope: record.scope,
                container_name: record.identity.container_name.clone(),
            })
        })
        .collect()
}

/// Every direct proven link of the package: the incoming search with every
/// declaration as a seed (`sources: None`), or only the evidence found in
/// `sources` (a file-only rebuild of their outgoing links).
///
/// ## Errors
///
/// None today; the signature keeps [`package_references`]'s.
pub fn links(
    inventory: &PackageInventory,
    seeds: &[ReferenceSeed],
    cache: Option<&SymbolCache>,
    sources: Option<&BTreeSet<PathBuf>>,
) -> Result<(Vec<Link>, LinkCoverage), TreeHuggerError> {
    let request = PackageReferenceRequest {
        inventory,
        seeds,
        cache: cache.map_or(CachePolicy::Disabled, CachePolicy::Use),
        // Name-only leads are counted, never listed or stored.
        include_name_only: false,
        depth: NonZeroUsize::MIN,
        base: None,
    };
    // A local is bound only within its own file (plan rule 7: local
    // evidence is the occurrence's own target), so each file's locals are
    // searched in that file alone; every other seed in the whole package,
    // or only in `sources`.
    let mut groups: Vec<(Option<BTreeSet<PathBuf>>, Vec<usize>)> =
        vec![(sources.cloned(), seeds.iter().enumerate().filter(|(_, seed)| seed.scope != SymbolScope::Local).map(|(at, _)| at).collect())];
    let mut locals: BTreeMap<&Path, Vec<usize>> = BTreeMap::new();
    for (at, seed) in seeds.iter().enumerate() {
        if seed.scope == SymbolScope::Local && sources.is_none_or(|sources| sources.contains(&seed.file)) {
            locals.entry(seed.file.as_path()).or_default().push(at);
        }
    }
    groups.extend(locals.into_iter().map(|(file, positions)| (Some(BTreeSet::from([file.to_path_buf()])), positions)));
    let report = trial_references_grouped(request, &groups);
    let root = &inventory.scope.root;
    let mut links = Vec::new();
    let mut coverage = LinkCoverage {
        limited_files: report.limited_files.iter().map(|file| relative(root, &file.path)).collect(),
        inaccessible: report.inaccessible.iter().map(|file| relative(root, &file.path)).collect(),
        config_limits: report.config_limits.len(),
        ..LinkCoverage::default()
    };
    for (seed, found) in seeds.iter().zip(&report.seeds) {
        let Some(target) = &seed.id else { continue };
        coverage.name_only_sites += found.name_only.occurrences;
        for dependent in &found.dependents {
            if dependent.tier == Tier::NameOnly {
                continue;
            }
            for site in &dependent.evidence {
                links.push(Link {
                    source: relative(root, &dependent.path),
                    owner: dependent.owner.as_ref().map(|owner| owner.id.0.clone()),
                    region_start: dependent.span.start_byte,
                    kind: site.kind,
                    tier: dependent.tier,
                    start_byte: site.span.start_byte,
                    end_byte: site.span.end_byte,
                    line: site.span.start.line,
                    column: site.span.start.column,
                    written: site.written.clone(),
                    target: target.0.clone(),
                    target_relative: relative(root, &seed.file),
                    route: site
                        .route
                        .iter()
                        .map(|step| (step.kind, relative(root, &step.path), step.span.start_byte, step.span.start.line))
                        .collect(),
                });
            }
        }
    }
    links.sort();
    links.dedup();
    Ok((links, coverage))
}

/// Why the Rust body guard refused a file-only refresh.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GuardRefusal {
    /// A file was added, removed or renamed, or another file changed too.
    Membership,
    /// Captured configuration (a manifest) changed.
    Configuration,
    /// Not a Rust source.
    Language,
    /// One version parsed only with recovery.
    Unanalyzable,
    /// A declaration was added, removed or reordered, or its header,
    /// documentation or impl context changed.
    Declarations,
    /// File-level syntax outside every item (imports, item macros) changed.
    FileLevel,
    /// The edit is outside every ordinary callable body.
    OutsideBody,
    /// The edited body holds an item declaration or macro input.
    OpaqueBody,
}

/// Decides whether one edited Rust file may refresh its links alone (plan
/// rule 10, first fast path): same inventory and configuration, both
/// versions clean, every locator and every header, import and file-level
/// fact unchanged, and the byte edit inside one ordinary callable body that
/// declares no item and invokes no macro within the edit.
pub fn body_guard(
    old: &AnalyzedFile,
    new: &AnalyzedFile,
    old_text: &str,
    new_text: &str,
    same_membership: bool,
    same_configuration: bool,
) -> Result<(), GuardRefusal> {
    if !same_membership || old.relative != new.relative {
        return Err(GuardRefusal::Membership);
    }
    if !same_configuration {
        return Err(GuardRefusal::Configuration);
    }
    if old.language != ProgrammingLanguage::Rust {
        return Err(GuardRefusal::Language);
    }
    let (Some(before), Some(after)) = (&old.facts, &new.facts) else { return Err(GuardRefusal::Unanalyzable) };
    if old.parsed_with_recovery || new.parsed_with_recovery {
        return Err(GuardRefusal::Unanalyzable);
    }
    if before.declarations.len() != after.declarations.len() {
        return Err(GuardRefusal::Declarations);
    }
    let atoms = |facts: &FileFacts| facts.file_atoms.iter().map(|atom| atom.hash).collect::<Vec<_>>();
    if atoms(before) != atoms(after) {
        return Err(GuardRefusal::FileLevel);
    }
    let mut changed_bodies = Vec::new();
    for (at, (left, right)) in before.declarations.iter().zip(&after.declarations).enumerate() {
        let same_identity = (left.kind, left.scope, &left.qualified_name, left.ordinal, &left.impl_trait, &left.context, left.parent)
            == (right.kind, right.scope, &right.qualified_name, right.ordinal, &right.impl_trait, &right.context, right.parent);
        if !same_identity || left.docs != right.docs {
            return Err(GuardRefusal::Declarations);
        }
        // A local's header is part of its owner's body.
        if left.header != right.header && left.scope != SymbolScope::Local {
            return Err(GuardRefusal::Declarations);
        }
        if left.body != right.body && left.scope != SymbolScope::Local {
            changed_bodies.push(at);
        }
    }
    let (old_edit, new_edit) = edit_ranges(old_text, new_text);
    if old_edit.is_empty() && new_edit.is_empty() {
        return Ok(());
    }
    // The innermost non-local callable enclosing the edit in both versions.
    let enclosing = |facts: &FileFacts, edit: &std::ops::Range<usize>| {
        facts
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, fact)| {
                fact.scope != SymbolScope::Local
                    && fact.declaration.start as usize <= edit.start
                    && edit.end <= fact.declaration.end as usize
            })
            .min_by_key(|(_, fact)| fact.declaration.end - fact.declaration.start)
            .map(|(at, _)| at)
    };
    let (Some(owner), Some(owner_after)) = (enclosing(before, &old_edit), enclosing(after, &new_edit)) else {
        return Err(GuardRefusal::OutsideBody);
    };
    let fact = &before.declarations[owner];
    if owner != owner_after || !matches!(fact.kind, SymbolKindV2::Function | SymbolKindV2::Method) {
        return Err(GuardRefusal::OutsideBody);
    }
    // The edit must leave the header (and so lie in the body): an unchanged
    // header with a changed owned text is a body or comment edit.
    if changed_bodies.iter().any(|&at| at != owner) {
        return Err(GuardRefusal::OutsideBody);
    }
    let nested_item = before
        .declarations
        .iter()
        .chain(&after.declarations)
        .any(|other| other.scope != SymbolScope::Local && other.parent.is_some_and(|parent| parent as usize == owner));
    let edited = |text: &str, range: &std::ops::Range<usize>| text.get(range.clone()).unwrap_or_default().to_string();
    let opaque = |text: String| text.contains('!') || text.contains('#') || text.contains("macro");
    if nested_item || opaque(edited(old_text, &old_edit)) || opaque(edited(new_text, &new_edit)) {
        return Err(GuardRefusal::OpaqueBody);
    }
    Ok(())
}

/// The differing byte ranges of two texts, after their common prefix and
/// suffix, widened to whole tokens (identifier characters).
fn edit_ranges(old: &str, new: &str) -> (std::ops::Range<usize>, std::ops::Range<usize>) {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let prefix = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    let max_suffix = a.len().min(b.len()) - prefix;
    let suffix = a.iter().rev().zip(b.iter().rev()).take(max_suffix).take_while(|(x, y)| x == y).count();
    let word = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'_';
    let mut start = prefix;
    while start > 0 && word(a[start - 1]) {
        start -= 1;
    }
    let widen_end = |bytes: &[u8], mut end: usize| {
        while end < bytes.len() && word(bytes[end]) {
            end += 1;
        }
        end
    };
    (start..widen_end(a, a.len() - suffix), start..widen_end(b, b.len() - suffix))
}

/// The links after a file-only refresh of `edited`: every control link
/// whose site is outside the edited file, rebound to the new analysis
/// (target spans and route steps in the edited file move with the edit),
/// plus `outgoing`, the edited file's rebuilt evidence.
///
/// Returns `None` when a kept route step in the edited file sits on the
/// edit's own line and its column cannot be proven (inconclusive: rebuild).
pub fn file_only_update(
    control: &[Link],
    edited: &str,
    old_text: &str,
    new_text: &str,
    outgoing: Vec<Link>,
) -> Option<Vec<Link>> {
    let (old_edit, _) = edit_ranges(old_text, new_text);
    let delta = new_text.len() as i64 - old_text.len() as i64;
    let edit_end_line = old_text[..old_edit.end].matches('\n').count() as u32 + 1;
    let lines_delta = new_text.matches('\n').count() as i64 - old_text.matches('\n').count() as i64;
    let mut updated = Vec::new();
    for link in control.iter().filter(|link| link.source != edited) {
        let mut link = link.clone();
        for step in &mut link.route {
            if step.1 == edited && step.2 as usize >= old_edit.end {
                if step.3 == edit_end_line && delta != 0 {
                    return None;
                }
                step.2 = (step.2 as i64 + delta) as u32;
                step.3 = (step.3 as i64 + lines_delta) as u32;
            }
        }
        updated.push(link);
    }
    updated.extend(outgoing);
    updated.sort();
    updated.dedup();
    Some(updated)
}

/// A link as the equivalence check compares it: every stored field plus
/// the target's current declaration span.
pub type NormalLink = (Link, Option<(u32, u32)>);

/// `links` with each target's current span, read from `files`.
pub fn normalize(links: &[Link], files: &[AnalyzedFile]) -> Vec<NormalLink> {
    let spans: HashMap<&str, (u32, u32)> = files
        .iter()
        .flat_map(|file| file.declarations.iter().map(|d| (d.id.0.as_str(), (d.span.start_byte, d.span.start.line))))
        .collect();
    let mut normal: Vec<NormalLink> = links.iter().map(|link| (link.clone(), spans.get(link.target.as_str()).copied())).collect();
    normal.sort();
    normal
}

/// A proven public spelling of one declaration.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct PublicName {
    /// The exposed qualification (`shapes::Kind`, `parse_text`).
    pub spelling: String,
    pub target_relative: String,
    /// The target's symbol ID.
    pub target: String,
    /// `true` for a route through a re-export: an alias of its target.
    pub alias: bool,
    /// The re-export statements from the library root, in order.
    pub route: Vec<(RouteKind, String, u32)>,
}

/// What the Rust public route prover found.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PublicRoutes {
    pub names: Vec<PublicName>,
    /// Reachable regions whose public routes are unproven: the module path
    /// (empty at the root) and why.
    pub limits: Vec<(String, LimitReason)>,
    /// Re-exports left unfollowed: glob, conditional or unresolved forms.
    pub unfollowed: Vec<(String, String)>,
}

/// The Rust package's public routes from its library root, `src/lib.rs`:
/// public modules declared in reachable modules, the public items and
/// externally usable members of reachable modules, and named public
/// re-exports whose target the package resolver proves. `resolve` also
/// follows re-exports; without it only direct routes are proven (a batch of
/// a first-use capture, before the package model exists).
///
/// ## Errors
///
/// None: a module the prover cannot place is a limit.
pub fn public_routes(
    inventory: &PackageInventory,
    files: &[AnalyzedFile],
    cache: Option<&SymbolCache>,
    resolve: bool,
) -> PublicRoutes {
    let root = &inventory.scope.root;
    let mut routes = PublicRoutes::default();
    let by_relative: HashMap<&str, &AnalyzedFile> = files.iter().map(|file| (file.relative.as_str(), file)).collect();
    let Some(lib) = by_relative.get("src/lib.rs") else { return routes };
    // (file, module path, child directory) of every reachable file module.
    let mut reachable: Vec<(&AnalyzedFile, String, String)> = vec![(lib, String::new(), "src".to_string())];
    let mut next = 0;
    while next < reachable.len() {
        let (file, module, dir) = reachable[next].clone();
        next += 1;
        let text = &file_text(inventory, &file.path);
        for d in &file.declarations {
            if d.kind() != SymbolKindV2::Module || !d.public || d.is_test || d.local {
                continue;
            }
            // An inline module's items are this file's, under its name.
            let inline = !text.get(..d.span.end_byte as usize).is_some_and(|before| before.trim_end().ends_with(';'));
            if inline || !inline_chain_public(file, d) {
                continue;
            }
            let path_attribute = text.get(d.span.start_byte as usize..d.span.end_byte as usize).is_some_and(|t| t.contains("#[path"));
            let child = join_module(&module, d.qualified_name());
            if path_attribute {
                routes.limits.push((child, LimitReason::UnsupportedBindingForm));
                continue;
            }
            let base = format!("{dir}/{}", d.qualified_name().replace("::", "/"));
            let found = [format!("{base}.rs"), format!("{base}/mod.rs")]
                .into_iter()
                .filter_map(|candidate| by_relative.get(candidate.as_str()).map(|file| (*file, candidate)))
                .collect::<Vec<_>>();
            // Absent from this capture (a first-use batch) or ambiguous otherwise.
            if let [(file, _)] = found.as_slice() {
                reachable.push((file, child, base));
            }
        }
    }
    let mut reexporting = Vec::new();
    for (file, module, _) in &reachable {
        for (owner, reasons) in &file.limits {
            if owner.is_none() && reasons.contains(&LimitReason::UnexpandedMacro) {
                routes.limits.push((module.clone(), LimitReason::UnexpandedMacro));
            }
        }
        for d in &file.declarations {
            if d.local || d.is_test || !exposed(file, d) {
                continue;
            }
            routes.names.push(PublicName {
                spelling: join_module(module, d.qualified_name()),
                target_relative: file.relative.clone(),
                target: d.id.0.clone(),
                alias: false,
                route: Vec::new(),
            });
        }
        if file.index.reexports.as_ref().is_some_and(|report| !report.entries.is_empty()) {
            reexporting.push((*file, module.clone()));
        }
    }
    if resolve && !reexporting.is_empty() {
        // Each named re-export's written path, looked up from its statement.
        let mut followed: Vec<Vec<&crate::shared::ReexportEntry>> = Vec::new();
        let mut queries = Vec::new();
        for (file, _) in &reexporting {
            let Some(report) = &file.index.reexports else { continue };
            let mut entries = Vec::new();
            let mut paths = Vec::new();
            for entry in &report.entries {
                let label = || format!("{}:{}", file.relative, entry.span.start.line);
                if entry.form != ReexportForm::Named || entry.conditional || entry.restriction.is_some() || entry.scope.is_some() {
                    routes.unfollowed.push((label(), format!("{:?}", entry.form).to_lowercase()));
                    continue;
                }
                let (Some(_), Some(original)) = (&entry.exported_name, &entry.original_name) else { continue };
                let mut segments: Vec<String> =
                    entry.source.as_deref().map(|source| source.split("::").map(str::to_string).collect()).unwrap_or_default();
                segments.push(original.clone());
                paths.push((entry.statement_span.start_byte, segments));
                entries.push(entry);
            }
            queries.push((file.path.clone(), paths));
            followed.push(entries);
        }
        let resolved = trial_resolve_paths(
            inventory,
            cache.map_or(CachePolicy::Disabled, CachePolicy::Use),
            ProgrammingLanguage::Rust,
            &queries,
        );
        for (((file, module), entries), targets) in reexporting.iter().zip(&followed).zip(resolved) {
            for (entry, target) in entries.iter().zip(targets) {
                let Some(target) = target else {
                    routes.unfollowed.push((format!("{}:{}", file.relative, entry.span.start.line), "unresolved".to_string()));
                    continue;
                };
                let Some(exported) = &entry.exported_name else { continue };
                let mut route = vec![(RouteKind::Reexport, file.relative.clone(), entry.statement_span.start.line)];
                route.extend(
                    target
                        .route
                        .iter()
                        .filter(|step| step.kind == RouteKind::Reexport)
                        .map(|step| (step.kind, relative(root, &step.path), step.span.start.line)),
                );
                route.dedup();
                routes.names.push(PublicName {
                    spelling: join_module(module, exported),
                    target_relative: relative(root, &target.path),
                    target: target.id.0.clone(),
                    alias: true,
                    route,
                });
            }
        }
    }
    for limit in reexport_macro_limits(&reachable) {
        routes.limits.push(limit);
    }
    routes.names.sort();
    routes.names.dedup();
    routes.limits.sort();
    routes.limits.dedup();
    routes
}

fn reexport_macro_limits(reachable: &[(&AnalyzedFile, String, String)]) -> Vec<(String, LimitReason)> {
    reachable
        .iter()
        .filter(|(file, _, _)| {
            file.index.reexports.as_ref().is_some_and(|report| {
                report.coverage.limits.iter().any(|limit| limit.reason == ReexportLimitReason::UnexpandedMacro)
            })
        })
        .map(|(_, module, _)| (module.clone(), LimitReason::UnexpandedMacro))
        .collect()
}

fn file_text(inventory: &PackageInventory, path: &Path) -> String {
    inventory.files.iter().find(|file| file.path == path).map(|file| file.source.source().to_string()).unwrap_or_default()
}

fn join_module(module: &str, name: &str) -> String {
    if module.is_empty() { name.to_string() } else { format!("{module}::{name}") }
}

/// Whether every inline module enclosing `d` is public.
fn inline_chain_public(file: &AnalyzedFile, d: &Declaration) -> bool {
    let mut parent = d.parent;
    while let Some(at) = parent {
        let p = &file.declarations[at];
        if p.kind() == SymbolKindV2::Module && !p.public {
            return false;
        }
        parent = p.parent;
    }
    true
}

/// Whether `d` is externally usable from its (reachable) file module: a
/// public item whose enclosing inline modules are public, a variant of a
/// public enum, a method of a public trait, a public field, or a public or
/// trait-impl method of a public type.
fn exposed(file: &AnalyzedFile, d: &Declaration) -> bool {
    let Some(at) = d.parent else { return d.public };
    let parent = &file.declarations[at];
    if parent.local || parent.is_test {
        return false;
    }
    match parent.kind() {
        SymbolKindV2::Module => d.public && exposed(file, parent),
        SymbolKindV2::Enum => d.kind() == SymbolKindV2::EnumVariant && exposed(file, parent),
        SymbolKindV2::Trait => exposed(file, parent),
        _ => (d.public || d.in_trait_impl) && exposed(file, parent),
    }
}

/// A suggestion: one spelling the common selector resolves to exactly its
/// target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Suggestion {
    pub spelling: String,
    pub target_relative: String,
    /// The target's symbol ID.
    pub target: String,
    pub preferred: bool,
}

/// The selector's view of one declaration: path, in-file qualified name,
/// and any proven additional qualifications (alias and route spellings).
pub struct Selectable<'a> {
    pub relative: &'a str,
    pub declaration: &'a Declaration,
    pub qualifications: Vec<&'a str>,
}

/// Whether `pattern` (`[path-glob#]name-glob`) selects `item`: the name
/// glob against the in-file qualification or a proven additional one.
pub fn selects(pattern: &str, item: &Selectable<'_>) -> bool {
    let (path, name) = match pattern.rsplit_once('#') {
        Some((path, name)) => (Some(path), name),
        None => (None, pattern),
    };
    path.is_none_or(|path| glob_match(path, item.relative))
        && (glob_match(name, item.declaration.qualified_name()) || item.qualifications.iter().any(|q| glob_match(name, q)))
}

/// The ranked, deduplicated public suggestions over `files`: for each
/// public name, the first of its simple spelling (the in-file
/// qualification), its exposed qualification and `path#qualification`
/// that selects only its target, with path glob metacharacters escaped.
/// Functions, structs and enums first, then by spelling; at most `cap`.
pub fn suggestions(files: &[AnalyzedFile], routes: &PublicRoutes, cap: usize) -> Vec<Suggestion> {
    let mut qualifications: HashMap<&str, Vec<&str>> = HashMap::new();
    for name in &routes.names {
        qualifications.entry(name.target.as_str()).or_default().push(&name.spelling);
    }
    let items: Vec<Selectable<'_>> = files
        .iter()
        .flat_map(|file| {
            let qualifications = &qualifications;
            file.declarations.iter().map(move |d| Selectable {
                relative: &file.relative,
                declaration: d,
                qualifications: qualifications.get(d.id.0.as_str()).cloned().unwrap_or_default(),
            })
        })
        .collect();
    let by_id: HashMap<&str, &Selectable<'_>> = items.iter().map(|item| (item.declaration.id.0.as_str(), item)).collect();
    // Candidate patterns per spelling's target, narrowed by name before the
    // full selector test so a large scope is not rescanned per spelling.
    let mut by_last: HashMap<&str, Vec<&Selectable<'_>>> = HashMap::new();
    for item in &items {
        let mut names: BTreeSet<&str> = BTreeSet::from([item.declaration.qualified_name()]);
        names.extend(item.qualifications.iter().copied());
        for name in names {
            by_last.entry(name).or_default().push(item);
        }
    }
    let unique = |pattern: &str, target: &str| {
        let name = pattern.rsplit_once('#').map_or(pattern, |(_, name)| name);
        let candidates = by_last.get(name).map(Vec::as_slice).unwrap_or_default();
        let mut selected = candidates.iter().filter(|item| selects(pattern, item)).map(|item| item.declaration.id.0.as_str());
        selected.next() == Some(target) && selected.all(|other| other == target)
    };
    let mut found: BTreeMap<(bool, String), Suggestion> = BTreeMap::new();
    let mut seen = BTreeSet::new();
    for name in &routes.names {
        let Some(item) = by_id.get(name.target.as_str()) else { continue };
        let d = item.declaration;
        let preferred = matches!(d.kind(), SymbolKindV2::Function | SymbolKindV2::Enum) || d.authored_struct;
        let simple = (!name.alias && d.parent.is_none()).then(|| d.qualified_name().to_string());
        let path_qualified = format!("{}#{}", escape_glob(item.relative), d.qualified_name());
        let chosen = simple
            .into_iter()
            .chain([name.spelling.clone()])
            .chain((!name.alias).then_some(path_qualified))
            .find(|spelling| !spelling.contains('*') && unique(spelling, &name.target));
        if let Some(spelling) = chosen
            && seen.insert(spelling.clone())
        {
            found.insert((!preferred, spelling.clone()), Suggestion {
                spelling,
                target_relative: name.target_relative.clone(),
                target: name.target.clone(),
                preferred,
            });
        }
    }
    found.into_values().take(cap).collect()
}

/// `path` with the glob metacharacter `*` escaped (the only wildcard of
/// the selector grammar), as `GlobReference::escape` would.
fn escape_glob(path: &str) -> String {
    path.replace('*', "\\*")
}
