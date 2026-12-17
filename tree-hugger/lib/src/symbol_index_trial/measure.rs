//! The trial's refresh pipeline and its three measurements: occupied
//! pages (`size`), link upkeep (`upkeep`) and first-use editor suggestions
//! (`suggestions`). Each reads the pinned commit's bytes, writes only to a
//! private database, and reports elapsed monotonic time, work counters and
//! row counts as JSON.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use serde::Serialize;
use serde_json::{Value, json};

use super::index::{Claim, Family, TrialIndex, Written, path_key};
use super::model::{self, AnalyzedFile, Link, LinkCoverage, PublicRoutes, Suggestion};
use crate::cache::SymbolCache;
use crate::change::CachePolicy;
use crate::error::TreeHuggerError;
use crate::package::capture::BaseTree;
use crate::package::checkout::{ChangeRequestError, ChangedBase, ChangedCheckout, StatusPolicy};
use crate::package::references::{EvidenceKind, PackageInventory, PackageScope, ScopeKind, trial_build_model};
use crate::shared::{ProgrammingLanguage, SymbolKindV2};
use crate::{WorkCounters, work_counters};

/// The suggestion cap of the registered schema.
pub const SUGGESTION_CAP: usize = 5000;

/// A boxed error message: the harness reports, it does not recover.
pub type Failure = String;

fn fail(error: impl std::fmt::Display) -> Failure {
    error.to_string()
}

/// Milliseconds since `start`, to a tenth.
pub fn ms(start: Instant) -> f64 {
    (start.elapsed().as_secs_f64() * 10_000.0).round() / 10.0
}

/// The counters that show source work: reads, parses and analyses.
pub fn work(counters: WorkCounters) -> Value {
    json!({
        "parser_constructions": counters.parser_constructions,
        "definition_captures": counters.definition_captures,
        "occurrence_resolutions": counters.occurrence_resolutions,
        "base_source_reads": counters.base_source_reads,
        "inventory_source_reads": counters.inventory_source_reads,
        "package_occurrence_loads": counters.package_occurrence_loads,
        "package_search_seeds": counters.package_search_seeds,
    })
}

/// A package's live capture (fixtures and tests).
///
/// ## Errors
///
/// A scope or read failure.
pub fn capture_live(root: &Path) -> Result<PackageInventory, TreeHuggerError> {
    let root = crate::file_identity(root);
    let scope = PackageScope::discover(&root, &root).map_err(|error| TreeHuggerError::Io {
        path: root.clone(),
        source: std::io::Error::other(error.to_string()),
    })?;
    PackageInventory::capture(scope, HashMap::new())
}

/// The pinned commit's tree.
///
/// ## Errors
///
/// A preflight or base-tree failure.
pub fn open_pinned(start: &Path, revision: &str) -> Result<BaseTree, ChangeRequestError> {
    let checkout = ChangedCheckout::preflight(start, ChangedBase::Reference(revision.to_string()), StatusPolicy::Symbols)?;
    BaseTree::open(&checkout)?.ok_or(ChangeRequestError::BaseNotPinned)
}

/// One scope of the pinned tree, from its blobs; `edits` replaces the bytes
/// of checkout-joined paths (a staged edit at the same logical path).
///
/// ## Errors
///
/// A blob read failure.
pub fn capture_pinned(
    tree: &BaseTree,
    relative: &str,
    kind: ScopeKind,
    edits: HashMap<PathBuf, Vec<u8>>,
) -> Result<PackageInventory, ChangeRequestError> {
    let root = relative.split('/').filter(|part| !part.is_empty()).fold(tree.root().to_path_buf(), |path, part| path.join(part));
    let manifest = (kind == ScopeKind::Package && tree.holds_cargo_manifest(&root)?).then(|| root.join("Cargo.toml"));
    let name = (kind == ScopeKind::Package).then(|| relative.rsplit('/').next().unwrap_or(relative).to_string());
    PackageInventory::capture_base(PackageScope { kind, root, name, manifest }, tree, edits)
}

/// Everything one full refresh produced, with its phase timings.
pub struct FullRefresh {
    pub files: Vec<AnalyzedFile>,
    pub links: Vec<Link>,
    pub coverage: LinkCoverage,
    pub routes: PublicRoutes,
    pub suggestions: Vec<Suggestion>,
    pub declarations: Claim,
    pub link_claim: Claim,
    pub unbound_links: usize,
    pub written: Vec<(&'static str, Written)>,
    pub phases: BTreeMap<&'static str, f64>,
    pub work: Value,
}

/// Analyzes `inventory` through `cache`, stages and publishes its
/// declarations (with public names and suggestions) and then its links.
///
/// ## Errors
///
/// An analysis, search or database failure.
pub fn refresh_full(
    index: &mut TrialIndex,
    scope: i64,
    inventory: &PackageInventory,
    cache: Option<&SymbolCache>,
) -> Result<FullRefresh, Failure> {
    refresh_full_reporting(index, scope, inventory, cache, None)
}

/// [`refresh_full`], recording each phase under `progress`'s key as it
/// finishes, so a deadline keeps the phases already done.
///
/// ## Errors
///
/// As [`refresh_full`].
pub fn refresh_full_reporting(
    index: &mut TrialIndex,
    scope: i64,
    inventory: &PackageInventory,
    cache: Option<&SymbolCache>,
    progress: Option<(&Mutex<Value>, &str)>,
) -> Result<FullRefresh, Failure> {
    let before = work_counters();
    let mut phases = Phases { done: BTreeMap::new(), progress };
    let start = Instant::now();
    let files = model::analyze(inventory, cache).map_err(fail)?;
    phases.record("analysis", ms(start));

    let start = Instant::now();
    let mut languages: Vec<ProgrammingLanguage> = Vec::new();
    for file in &files {
        if !languages.contains(&file.language) {
            languages.push(file.language);
        }
    }
    trial_build_model(inventory, cache.map_or(CachePolicy::Disabled, CachePolicy::Use), &languages);
    phases.record("model", ms(start));

    let start = Instant::now();
    let routes = model::public_routes(inventory, &files, cache, true);
    let suggestions = model::suggestions(&files, &routes, SUGGESTION_CAP);
    phases.record("public_routes", ms(start));

    let start = Instant::now();
    let declarations = index.claim(scope, Family::Declarations, None).map_err(fail)?;
    let inputs = capture_inputs(inventory, &files);
    let borrowed: Vec<(&str, Vec<u8>, Option<String>)> = inputs.iter().map(|(kind, key, digest)| (*kind, key.clone(), digest.clone())).collect();
    index.stage_inputs(&declarations, &borrowed).map_err(fail)?;
    let staged_files = index.stage_files(&declarations, &files).map_err(fail)?;
    let staged_public = index.stage_public(&declarations, &routes, &suggestions).map_err(fail)?;
    let rows = files.iter().map(|file| file.declarations.len()).sum();
    index.publish(&declarations, "complete", rows, &routes_detail(&routes)).map_err(fail)?;
    phases.record("declaration_publication", ms(start));

    let start = Instant::now();
    let seeds = model::seeds(&files);
    if let Some((report, key)) = phases.progress
        && let Ok(mut report) = report.lock()
    {
        report[format!("{key}_seeds")] = json!({
            "all": seeds.len(),
            "local": seeds.iter().filter(|seed| seed.scope == crate::shared::SymbolScope::Local).count(),
        });
    }
    let (links, coverage) = model::links(inventory, &seeds, cache, None).map_err(fail)?;
    phases.record("edge_resolution_with_model", ms(start));

    let start = Instant::now();
    let link_claim = index.claim(scope, Family::Links, Some(declarations.capture)).map_err(fail)?;
    let (staged_links, unbound_links) = index.stage_links(&link_claim, &links).map_err(fail)?;
    index.publish(&link_claim, link_state(&coverage), links.len(), &serde_json::to_string(&coverage).unwrap_or_default()).map_err(fail)?;
    phases.record("link_publication", ms(start));
    Ok(FullRefresh {
        files,
        links,
        coverage,
        routes,
        suggestions,
        declarations,
        link_claim,
        unbound_links,
        written: vec![("files", staged_files), ("public", staged_public), ("links", staged_links)],
        phases: phases.done,
        work: work(work_counters().since(before)),
    })
}

/// Phase timings, also written to a shared report as each finishes.
struct Phases<'a> {
    done: BTreeMap<&'static str, f64>,
    progress: Option<(&'a Mutex<Value>, &'a str)>,
}

impl Phases<'_> {
    fn record(&mut self, phase: &'static str, elapsed: f64) {
        self.done.insert(phase, elapsed);
        if let Some((report, key)) = self.progress
            && let Ok(mut report) = report.lock()
        {
            report[key] = json!(self.done);
        }
    }
}

fn link_state(coverage: &LinkCoverage) -> &'static str {
    if coverage.limited_files.is_empty() && coverage.inaccessible.is_empty() && coverage.config_limits == 0 { "complete" } else { "partial" }
}

fn routes_detail(routes: &PublicRoutes) -> String {
    json!({ "limits": routes.limits, "unfollowed": routes.unfollowed.len() }).to_string()
}

/// The capture's inputs: each source's analysis key and each configuration
/// file's digest, keyed by native path.
fn capture_inputs(inventory: &PackageInventory, files: &[AnalyzedFile]) -> Vec<(&'static str, Vec<u8>, Option<String>)> {
    let mut inputs: Vec<(&'static str, Vec<u8>, Option<String>)> =
        files.iter().map(|file| ("source", path_key(&file.path), Some(file.analysis_key.clone()))).collect();
    for config in inventory.config.files.values() {
        inputs.push(("config", path_key(&config.path), Some(config_digest(&config.bytes))));
    }
    for source in &inventory.inaccessible {
        inputs.push(("inaccessible", path_key(&source.path), None));
    }
    inputs
}

fn config_digest(bytes: &[u8]) -> String {
    crate::cache::canonical_digest(&[&String::from_utf8_lossy(bytes)])
}

/// Whether two captures hold the same configuration bytes.
pub fn same_configuration(left: &PackageInventory, right: &PackageInventory) -> bool {
    let digests = |inventory: &PackageInventory| {
        inventory.config.files.iter().map(|(name, file)| (name.clone(), config_digest(&file.bytes))).collect::<Vec<_>>()
    };
    digests(left) == digests(right)
}

/// Whether two captures hold the same source paths.
pub fn same_membership(left: &PackageInventory, right: &PackageInventory) -> bool {
    left.files.iter().map(|file| &file.path).eq(right.files.iter().map(|file| &file.path))
        && left.inaccessible.iter().map(|file| &file.path).eq(right.inaccessible.iter().map(|file| &file.path))
}

/// The upkeep workload's edit: in path and span order, the first ordinary
/// Rust callable with a body that declares nothing but locals, whose owning
/// region invokes no unexpanded macro, and whose body holds a decimal
/// single-digit integer literal; that digit replaced by the next modulo ten.
pub fn upkeep_edit(inventory: &PackageInventory, files: &[AnalyzedFile]) -> Option<UpkeepEdit> {
    let mut ordered: Vec<&AnalyzedFile> = files.iter().filter(|file| file.language == ProgrammingLanguage::Rust).collect();
    ordered.sort_by(|left, right| left.path.cmp(&right.path));
    for file in ordered {
        if file.parsed_with_recovery || file.facts.is_none() {
            continue;
        }
        let text = inventory.files.iter().find(|f| f.path == file.path)?.source.source();
        let mut callables: Vec<(usize, &model::Declaration)> = file
            .declarations
            .iter()
            .enumerate()
            .filter(|(_, d)| matches!(d.kind(), SymbolKindV2::Function | SymbolKindV2::Method) && !d.local && !d.is_test)
            .collect();
        callables.sort_by_key(|(_, d)| d.span.start_byte);
        for (at, d) in callables {
            let nested = file.declarations.iter().any(|other| other.parent == Some(at) && other.kind() != SymbolKindV2::Parameter);
            let macro_limited = file.limits.iter().any(|(owner, reasons)| {
                owner.as_deref() == Some(d.qualified_name()) && reasons.contains(&crate::shared::LimitReason::UnexpandedMacro)
            });
            if nested || macro_limited {
                continue;
            }
            let span = d.span.start_byte as usize..d.span.end_byte as usize;
            let Some(declaration) = text.get(span.clone()) else { continue };
            let name_end = declaration.find(&d.name).map_or(0, |at| at + d.name.len());
            let Some(open) = declaration[name_end..].find('{').map(|at| name_end + at) else { continue };
            let body = &declaration[open..];
            if body.contains('!') || body.contains('#') {
                continue;
            }
            let Some(offset) = single_digit_literal(body) else { continue };
            let at = span.start + open + offset;
            let digit = text.as_bytes()[at];
            let next = b'0' + (digit - b'0' + 1) % 10;
            let mut edited = text.as_bytes().to_vec();
            edited[at] = next;
            return Some(UpkeepEdit {
                path: file.path.clone(),
                relative: file.relative.clone(),
                callable: d.qualified_name().to_string(),
                line: text[..at].matches('\n').count() + 1,
                from: char::from(digit),
                to: char::from(next),
                old: text.to_string(),
                new: String::from_utf8(edited).ok()?,
            });
        }
    }
    None
}

/// The chosen body edit.
#[derive(Debug, Clone, Serialize)]
pub struct UpkeepEdit {
    #[serde(skip)]
    pub path: PathBuf,
    pub relative: String,
    pub callable: String,
    pub line: usize,
    pub from: char,
    pub to: char,
    #[serde(skip)]
    pub old: String,
    #[serde(skip)]
    pub new: String,
}

/// The byte offset of the first standalone decimal digit in `body` outside
/// strings, characters and comments of its line.
fn single_digit_literal(body: &str) -> Option<usize> {
    let bytes = body.as_bytes();
    let mut line_start = 0;
    for (at, &byte) in bytes.iter().enumerate() {
        if byte == b'\n' {
            line_start = at + 1;
            continue;
        }
        if !byte.is_ascii_digit() {
            continue;
        }
        let before = at.checked_sub(1).map(|b| bytes[b]);
        let after = bytes.get(at + 1).copied();
        let joined = |b: Option<u8>| b.is_some_and(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'\'');
        if joined(before) || joined(after) {
            continue;
        }
        let prefix = &body[line_start..at];
        if prefix.matches('"').count() % 2 == 1 || prefix.contains("//") || prefix.contains('\'') {
            continue;
        }
        return Some(at);
    }
    None
}

/// The database's occupied and file sizes, and `dbstat` bytes per table and
/// index.
///
/// ## Errors
///
/// Any SQLite failure.
pub fn db_stats(db: &Path) -> Result<Value, Failure> {
    let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(fail)?;
    let pragma = |name: &str| conn.pragma_query_value(None, name, |row| row.get::<_, i64>(0)).map_err(fail);
    let (page_size, page_count, freelist) = (pragma("page_size")?, pragma("page_count")?, pragma("freelist_count")?);
    let mut objects = BTreeMap::new();
    let mut statement = conn
        .prepare("SELECT name, SUM(pgsize), SUM(payload), COUNT(*) FROM dbstat GROUP BY name ORDER BY name")
        .map_err(fail)?;
    let rows = statement
        .query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?, row.get::<_, i64>(2)?, row.get::<_, i64>(3)?)))
        .map_err(fail)?;
    for row in rows {
        let (name, bytes, payload, pages) = row.map_err(fail)?;
        objects.insert(name, json!({ "bytes": bytes, "payload": payload, "pages": pages }));
    }
    let mut counts = BTreeMap::new();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'")
        .map_err(fail)?
        .query_map([], |row| row.get(0))
        .map_err(fail)?
        .collect::<rusqlite::Result<_>>()
        .map_err(fail)?;
    for table in tables {
        let rows: i64 = conn.query_row(&format!("SELECT COUNT(*) FROM \"{table}\""), [], |row| row.get(0)).map_err(fail)?;
        counts.insert(table, rows);
    }
    let size = |path: PathBuf| std::fs::metadata(path).map_or(0, |m| m.len());
    let wal = PathBuf::from(format!("{}-wal", db.display()));
    Ok(json!({
        "page_size": page_size,
        "page_count": page_count,
        "freelist_count": freelist,
        "occupied_bytes": page_size * (page_count - freelist),
        "main_file_bytes": size(db.to_path_buf()),
        "wal_bytes": size(wal),
        "rows": counts,
        "objects": objects,
    }))
}

/// [`db_stats`] after a checkpoint, with the WAL's size just before it.
///
/// ## Errors
///
/// Any SQLite failure.
pub fn settled_stats(db: &Path) -> Result<Value, Failure> {
    let wal = std::fs::metadata(format!("{}-wal", db.display())).map_or(0, |m| m.len());
    checkpoint(db)?;
    let mut stats = db_stats(db)?;
    stats["wal_bytes_before_checkpoint"] = json!(wal);
    Ok(stats)
}

/// Checkpoints the WAL into the main file, so page counts and copies see
/// every committed page.
pub fn checkpoint(db: &Path) -> Result<(), Failure> {
    let conn = rusqlite::Connection::open(db).map_err(fail)?;
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).map_err(fail)
}

/// Site and route-step counts per evidence kind.
pub fn sites_by_kind(links: &[Link]) -> BTreeMap<String, (usize, usize)> {
    let mut found = BTreeMap::new();
    for kind in [EvidenceKind::Call, EvidenceKind::Usage, EvidenceKind::Extends, EvidenceKind::Implements] {
        let of_kind: Vec<&Link> = links.iter().filter(|link| link.kind == kind).collect();
        found.insert(format!("{kind:?}").to_lowercase(), (of_kind.len(), of_kind.iter().map(|link| link.route.len()).sum()));
    }
    found
}

/// The `size` measurement over one package of the pinned tree.
///
/// ## Errors
///
/// A capture, analysis or database failure.
pub fn measure_size(tree: &BaseTree, package: &str, db: &Path, report: &Mutex<Value>) -> Result<(), Failure> {
    let total = Instant::now();
    let cache = SymbolCache::open(db.to_path_buf());
    let start = Instant::now();
    let inventory = capture_pinned(tree, package, ScopeKind::Package, HashMap::new()).map_err(fail)?;
    report.lock().unwrap()["capture_ms"] = json!(ms(start));
    report.lock().unwrap()["sources"] = json!(inventory.files.len());

    let start = Instant::now();
    let analyzed = model::analyze(&inventory, Some(&cache)).map_err(fail)?;
    report.lock().unwrap()["file_cache_ms"] = json!(ms(start));
    let distinct: BTreeSet<&str> = analyzed.iter().map(|file| file.analysis_key.as_str()).collect();
    report.lock().unwrap()["distinct_analyses"] = json!(distinct.len());
    drop(cache);
    report.lock().unwrap()["layout1_only"] = settled_stats(db)?;

    let mut index = TrialIndex::open(db).map_err(fail)?;
    let scope = index.scope(tree.root(), "package", &inventory.scope.root).map_err(fail)?;
    let cache = SymbolCache::open(db.to_path_buf());
    let refreshed = refresh_full_reporting(&mut index, scope, &inventory, Some(&cache), Some((report, "refresh_phases_ms"))).map_err(fail)?;
    report.lock().unwrap()["links"] = json!(refreshed.links.len());
    report.lock().unwrap()["unbound_links"] = json!(refreshed.unbound_links);
    report.lock().unwrap()["sites_by_kind"] = json!(sites_by_kind(&refreshed.links));
    report.lock().unwrap()["declarations"] = json!(refreshed.files.iter().map(|file| file.declarations.len()).sum::<usize>());
    report.lock().unwrap()["public_names"] = json!(refreshed.routes.names.len());
    report.lock().unwrap()["suggestions"] = json!(refreshed.suggestions.len());
    report.lock().unwrap()["with_index"] = settled_stats(db)?;

    // Stage the upkeep workload's file with one appended comment.
    let edit = upkeep_edit(&inventory, &refreshed.files).ok_or("no upkeep edit candidate")?;
    let mut appended = edit.old.clone().into_bytes();
    appended.extend_from_slice(b"// trial: appended comment\n");
    let edited = capture_pinned(tree, package, ScopeKind::Package, HashMap::from([(edit.path.clone(), appended)])).map_err(fail)?;
    let start = Instant::now();
    let files = model::analyze(&edited, Some(&cache)).map_err(fail)?;
    let declarations = index.claim(scope, Family::Declarations, None).map_err(fail)?;
    let staged = index.stage_files(&declarations, &files).map_err(fail)?;
    let routes = model::public_routes(&edited, &files, Some(&cache), true);
    let suggestions = model::suggestions(&files, &routes, SUGGESTION_CAP);
    index.stage_public(&declarations, &routes, &suggestions).map_err(fail)?;
    report.lock().unwrap()["edit"] = json!({ "path": edit.relative, "staged": staged, "declaration_stage_ms": ms(start) });
    // The original snapshot still answers reads here.
    let head = index.head(scope, Family::Declarations).map_err(fail)?;
    report.lock().unwrap()["edit"]["reads_from_original"] = json!(head == Some(refreshed.declarations.capture));
    report.lock().unwrap()["staged_declarations_peak"] = settled_stats(db)?;
    // A comment outside every body: the guard refuses, so links rebuild.
    let start = Instant::now();
    let (links, coverage) = model::links(&edited, &model::seeds(&files), Some(&cache), None).map_err(fail)?;
    let link_claim = index.claim(scope, Family::Links, Some(declarations.capture)).map_err(fail)?;
    index.stage_links(&link_claim, &links).map_err(fail)?;
    report.lock().unwrap()["edit"]["link_rebuild_ms"] = json!(ms(start));
    report.lock().unwrap()["staged_peak"] = settled_stats(db)?;

    let start = Instant::now();
    let rows = files.iter().map(|file| file.declarations.len()).sum();
    index.publish(&declarations, "complete", rows, &routes_detail(&routes)).map_err(fail)?;
    index.publish(&link_claim, link_state(&coverage), links.len(), "").map_err(fail)?;
    let deleted = index.cleanup().map_err(fail)?;
    report.lock().unwrap()["edit"]["publish_and_cleanup_ms"] = json!(ms(start));
    report.lock().unwrap()["edit"]["rows_deleted"] = json!(deleted);
    report.lock().unwrap()["after_cleanup"] = settled_stats(db)?;
    report.lock().unwrap()["total_ms"] = json!(ms(total));
    Ok(())
}

/// The `upkeep` measurement: a full rebuild and an edited-file outgoing
/// rebuild of the same body edit, from copies of one warm database.
///
/// ## Errors
///
/// A capture, analysis or database failure.
pub fn measure_upkeep(tree: &BaseTree, package: &str, dir: &Path, report: &Mutex<Value>) -> Result<(), Failure> {
    let total = Instant::now();
    let control_db = dir.join("upkeep-control.db");
    let inventory = capture_pinned(tree, package, ScopeKind::Package, HashMap::new()).map_err(fail)?;
    let (control, control_scope) = {
        let mut index = TrialIndex::open(&control_db).map_err(fail)?;
        let scope = index.scope(tree.root(), "package", &inventory.scope.root).map_err(fail)?;
        let cache = SymbolCache::open(control_db.clone());
        let start = Instant::now();
        let refreshed =
            refresh_full_reporting(&mut index, scope, &inventory, Some(&cache), Some((report, "control_phases_ms"))).map_err(fail)?;
        report.lock().unwrap()["control_refresh_ms"] = json!(ms(start));
        (refreshed, scope)
    };
    checkpoint(&control_db)?;
    let edit = upkeep_edit(&inventory, &control.files).ok_or("no upkeep edit candidate")?;
    report.lock().unwrap()["edit"] = json!(edit);
    let full_db = dir.join("upkeep-full.db");
    let file_db = dir.join("upkeep-file-only.db");
    for copy in [&full_db, &file_db] {
        std::fs::copy(&control_db, copy).map_err(fail)?;
    }

    // The paired comparison's budget starts here; the control was setup.
    report.lock().unwrap()["paired_clock_ms"] = json!(ms(total));
    // File-only rebuild under the body guard.
    let before = work_counters();
    let mut phases = BTreeMap::new();
    let start = Instant::now();
    let edited = capture_pinned(tree, package, ScopeKind::Package, HashMap::from([(edit.path.clone(), edit.new.clone().into_bytes())]))
        .map_err(fail)?;
    phases.insert("capture", ms(start));
    let cache = SymbolCache::open(file_db.clone());
    let mut index = TrialIndex::open(&file_db).map_err(fail)?;
    let start = Instant::now();
    let files = model::analyze(&edited, Some(&cache)).map_err(fail)?;
    phases.insert("analysis", ms(start));
    let start = Instant::now();
    let old = control.files.iter().find(|file| file.path == edit.path).ok_or("edited file missing")?;
    let new = files.iter().find(|file| file.path == edit.path).ok_or("edited file missing")?;
    let guard = model::body_guard(old, new, &edit.old, &edit.new, same_membership(&inventory, &edited), same_configuration(&inventory, &edited));
    phases.insert("guard", ms(start));
    report.lock().unwrap()["guard"] = json!(guard.as_ref().err());
    let start = Instant::now();
    trial_build_model(&edited, CachePolicy::Use(&cache), &[ProgrammingLanguage::Rust]);
    phases.insert("model", ms(start));
    let start = Instant::now();
    let only = BTreeSet::from([edit.path.clone()]);
    let (outgoing, coverage) = model::links(&edited, &model::seeds(&files), Some(&cache), Some(&only)).map_err(fail)?;
    phases.insert("edge_resolution_with_model", ms(start));
    let updated = model::file_only_update(&control.links, &edit.relative, &edit.old, &edit.new, outgoing.clone());
    let start = Instant::now();
    let declarations = index.claim(control_scope, Family::Declarations, None).map_err(fail)?;
    index.stage_files(&declarations, &files).map_err(fail)?;
    index.publish(&declarations, "complete", 0, "").map_err(fail)?;
    let claim = index.claim(control_scope, Family::Links, Some(declarations.capture)).map_err(fail)?;
    let links = updated.clone().unwrap_or_default();
    let (written, _) = index.stage_links(&claim, &links).map_err(fail)?;
    index.publish(&claim, link_state(&coverage), links.len(), "").map_err(fail)?;
    phases.insert("publication", ms(start));
    report.lock().unwrap()["file_only"] = json!({
        "phases_ms": phases,
        "total_ms": phases.values().sum::<f64>(),
        "outgoing_links": outgoing.len(),
        "links": links.len(),
        "rows_written": written,
        "outgoing_sites_by_kind": sites_by_kind(&outgoing),
        "coverage": coverage,
        "inconclusive": updated.is_none(),
        "work": work(work_counters().since(before)),
    });
    // Full rebuild.
    let (full_links, full_files) = {
        let before = work_counters();
        let mut phases = BTreeMap::new();
        let start = Instant::now();
        let edited = capture_pinned(tree, package, ScopeKind::Package, HashMap::from([(edit.path.clone(), edit.new.clone().into_bytes())]))
            .map_err(fail)?;
        phases.insert("capture", ms(start));
        let cache = SymbolCache::open(full_db.clone());
        let mut index = TrialIndex::open(&full_db).map_err(fail)?;
        let start = Instant::now();
        let files = model::analyze(&edited, Some(&cache)).map_err(fail)?;
        phases.insert("analysis", ms(start));
        let start = Instant::now();
        trial_build_model(&edited, CachePolicy::Use(&cache), &[ProgrammingLanguage::Rust]);
        phases.insert("model", ms(start));
        let start = Instant::now();
        let (links, coverage) = model::links(&edited, &model::seeds(&files), Some(&cache), None).map_err(fail)?;
        phases.insert("edge_resolution_with_model", ms(start));
        let start = Instant::now();
        let declarations = index.claim(control_scope, Family::Declarations, None).map_err(fail)?;
        index.stage_files(&declarations, &files).map_err(fail)?;
        index.publish(&declarations, "complete", 0, "").map_err(fail)?;
        let claim = index.claim(control_scope, Family::Links, Some(declarations.capture)).map_err(fail)?;
        let (written, _) = index.stage_links(&claim, &links).map_err(fail)?;
        index.publish(&claim, link_state(&coverage), links.len(), "").map_err(fail)?;
        phases.insert("publication", ms(start));
        report.lock().unwrap()["full"] = json!({
            "phases_ms": phases,
            "total_ms": phases.values().sum::<f64>(),
            "links": links.len(),
            "rows_written": written,
            "sites_by_kind": sites_by_kind(&links),
            "coverage": coverage,
            "work": work(work_counters().since(before)),
        });
        (links, files)
    };

    let equivalent = updated.as_ref().map(|updated| model::normalize(updated, &files) == model::normalize(&full_links, &full_files));
    let control_ownerless = control.links.iter().filter(|link| link.owner.is_none()).count();
    let full_ownerless = full_links.iter().filter(|link| link.owner.is_none()).count();
    let file_ownerless = links.iter().filter(|link| link.owner.is_none()).count();
    let edited_targets = |links: &[Link]| links.iter().filter(|link| link.target_relative == edit.relative).count();
    report.lock().unwrap()["equivalence"] = json!({
        "normalized_graphs_equal": equivalent,
        "ownerless": { "control": control_ownerless, "full": full_ownerless, "file_only": file_ownerless },
        "incoming_to_edited_file": { "full": edited_targets(&full_links), "file_only": edited_targets(&links) },
        "per_kind_equal": per_kind_equal(&links, &files, &full_links, &full_files),
    });
    report.lock().unwrap()["total_ms"] = json!(ms(total));
    Ok(())
}

fn per_kind_equal(left: &[Link], left_files: &[AnalyzedFile], right: &[Link], right_files: &[AnalyzedFile]) -> BTreeMap<String, bool> {
    let normal_left = model::normalize(left, left_files);
    let normal_right = model::normalize(right, right_files);
    [EvidenceKind::Call, EvidenceKind::Usage, EvidenceKind::Extends, EvidenceKind::Implements]
        .into_iter()
        .map(|kind| {
            let of = |links: &[model::NormalLink]| links.iter().filter(|(link, _)| link.kind == kind).cloned().collect::<Vec<_>>();
            (format!("{kind:?}").to_lowercase(), of(&normal_left) == of(&normal_right))
        })
        .collect()
}

/// The `suggestions` measurement: an empty-to-stored first use of an area,
/// then five warm stored advisory reads.
///
/// ## Errors
///
/// A capture, analysis or database failure.
pub fn measure_suggestions(
    tree: &BaseTree,
    first: &str,
    others: &[String],
    residual: Option<&str>,
    db: &Path,
    report: &Mutex<Value>,
) -> Result<(), Failure> {
    let begin = Instant::now();
    // The immediate advisory answer before any capture: the database does
    // not exist yet, so the answer is an empty pending list.
    let start = Instant::now();
    let empty = TrialIndex::open_read_only(db).is_err();
    report.lock().unwrap()["empty_advisory"] = json!({ "ms": ms(start), "pending_empty": empty });

    let cache = SymbolCache::open(db.to_path_buf());
    let mut index = TrialIndex::open(db).map_err(fail)?;
    let before = work_counters();
    let mut batches = Vec::new();
    let mut first_useful = None;
    let mut heads = Vec::new();
    let mut admitted: HashSet<Vec<u8>> = HashSet::new();
    let mut scopes: Vec<(String, ScopeKind)> = vec![(first.to_string(), ScopeKind::Package)];
    scopes.extend(others.iter().map(|other| (other.clone(), ScopeKind::Package)));
    if let Some(residual) = residual {
        scopes.push((residual.to_string(), ScopeKind::Directory));
    }
    for (position, (relative, kind)) in scopes.iter().enumerate() {
        let start = Instant::now();
        let inventory = capture_pinned(tree, relative, *kind, HashMap::new()).map_err(fail)?;
        let capture_ms = ms(start);
        admitted.extend(inventory.files.iter().map(|file| path_key(&file.path)));
        let scope_kind = if *kind == ScopeKind::Package { "package" } else { "area" };
        let scope = index.scope(tree.root(), scope_kind, &inventory.scope.root).map_err(fail)?;
        let claim = index.claim(scope, Family::Declarations, None).map_err(fail)?;
        // The captured library root first, then native path order.
        let mut order: Vec<usize> = (0..inventory.files.len()).collect();
        let lib = inventory.scope.root.join("src").join("lib.rs");
        order.sort_by_key(|&at| (inventory.files[at].path != lib, inventory.files[at].path.clone()));
        let mut analyzed: Vec<AnalyzedFile> = Vec::new();
        for (batch_number, batch) in order.chunks(32).enumerate() {
            let start = Instant::now();
            let files: Vec<AnalyzedFile> = {
                use rayon::prelude::*;
                batch
                    .par_iter()
                    .map(|&at| model::analyze_one(&inventory.scope.root, &inventory.files[at].path, &inventory.files[at].source, Some(&cache)))
                    .collect::<Result<_, _>>()
                    .map_err(fail)?
            };
            index.stage_files(&claim, &files).map_err(fail)?;
            analyzed.extend(files);
            // Only routes this batch's captured support proves.
            let routes = model::public_routes(&inventory, &analyzed, Some(&cache), false);
            let suggestions = model::suggestions(&analyzed, &routes, SUGGESTION_CAP);
            index.stage_public(&claim, &routes, &suggestions).map_err(fail)?;
            index.publish(&claim, "partial", analyzed.len(), "").map_err(fail)?;
            let at_ms = ms(begin);
            if first_useful.is_none() && !suggestions.is_empty() {
                first_useful = Some(json!({ "ms": at_ms, "scope": relative, "batch": batch_number, "names": suggestions.len() }));
            }
            if position == 0 {
                batches.push(json!({ "batch": batch_number, "files": batch.len(), "ms": ms(start), "at_ms": at_ms, "suggestions": suggestions.len() }));
            }
        }
        // The whole package model now proves re-exports too.
        let start = Instant::now();
        let routes = model::public_routes(&inventory, &analyzed, Some(&cache), true);
        let suggestions = model::suggestions(&analyzed, &routes, SUGGESTION_CAP);
        index.stage_public(&claim, &routes, &suggestions).map_err(fail)?;
        let rows = analyzed.iter().map(|file| file.declarations.len()).sum();
        index.publish(&claim, "complete", rows, &routes_detail(&routes)).map_err(fail)?;
        heads.push(json!({
            "scope": relative,
            "capture_ms": capture_ms,
            "files": analyzed.len(),
            "declarations": rows,
            "public_names": routes.names.len(),
            "suggestions": suggestions.len(),
            "route_limits": routes.limits.len(),
            "unfollowed_reexports": routes.unfollowed.len(),
            "reexport_resolution_ms": ms(start),
            "published_at_ms": ms(begin),
        }));
    }
    report.lock().unwrap()["first_use"] = json!({
        "first_useful": first_useful,
        "full_declaration_publication_ms": ms(begin),
        "first_scope_batches": batches,
        "scopes": heads,
        "work": work(work_counters().since(before)),
    });
    drop(index);
    drop(cache);
    checkpoint(db)?;

    // Warm stored advisory reads: open, read heads, admission, dedupe, cap.
    let roots: Vec<PathBuf> = scopes
        .iter()
        .map(|(relative, _)| relative.split('/').fold(tree.root().to_path_buf(), |path, part| path.join(part)))
        .collect();
    let mut reads = Vec::new();
    let before = work_counters();
    let mut returned = 0;
    for _ in 0..5 {
        let start = Instant::now();
        let index = TrialIndex::open_read_only(db).map_err(fail)?;
        let transaction = index.conn.unchecked_transaction().map_err(fail)?;
        let mut merged = Vec::new();
        let mut seen = HashSet::new();
        for root in &roots {
            let head: Option<i64> = transaction
                .query_row(
                    "SELECT s.declarations_head FROM trial_scope s JOIN trial_checkout c ON c.checkout_id = s.checkout_id WHERE c.root_key = ?1 AND s.root_key = ?2",
                    rusqlite::params![path_key(tree.root()), path_key(root)],
                    |row| row.get(0),
                )
                .map_err(fail)?;
            let Some(head) = head else { continue };
            for row in index.stored_suggestions(head, &admitted, SUGGESTION_CAP).map_err(fail)? {
                if merged.len() < SUGGESTION_CAP && seen.insert(row.0.clone()) {
                    merged.push(row);
                }
            }
        }
        let result = serde_json::to_vec(&merged).map_err(fail)?;
        drop(transaction);
        reads.push(ms(start));
        returned = merged.len();
        std::hint::black_box(result);
    }
    let mut sorted = reads.clone();
    sorted.sort_by(f64::total_cmp);
    let index = TrialIndex::open_read_only(db).map_err(fail)?;
    report.lock().unwrap()["stored_reads"] = json!({
        "runs_ms": reads,
        "median_ms": sorted[2],
        "returned": returned,
        "source_work": work(work_counters().since(before)),
        "plans": {
            "suggestions": index.plan("SELECT s.spelling, v.spelling, v.path_key, i.qualified_name FROM trial_suggestion s JOIN trial_symbol_instance i ON i.instance_id = s.instance_id JOIN trial_file_version v ON v.file_version_id = i.file_version_id WHERE s.capture_id = 1 ORDER BY s.rank").map_err(fail)?,
            "exact_name": index.plan("SELECT i.instance_id FROM trial_symbol_instance i JOIN trial_capture_file c ON c.capture_id = 1 AND c.file_version_id = i.file_version_id WHERE i.qualified_name = 'x'").map_err(fail)?,
            "glob_prefix": index.plan("SELECT i.instance_id FROM trial_symbol_instance i JOIN trial_capture_file c ON c.capture_id = 1 AND c.file_version_id = i.file_version_id WHERE i.qualified_name >= 'x' AND i.qualified_name < 'x' || char(1114111)").map_err(fail)?,
            "alias": index.plan("SELECT p.instance_id FROM trial_public_name p WHERE p.capture_id = 1 AND p.spelling = 'x'").map_err(fail)?,
            "depends_on": index.plan("SELECT DISTINCT owner_instance_id FROM trial_reference_site WHERE capture_id = 1 AND target_instance_id = 2 AND owner_instance_id IS NOT NULL").map_err(fail)?,
            "dependants": index.plan("SELECT DISTINCT target_instance_id FROM trial_reference_site WHERE capture_id = 1 AND owner_instance_id = 2").map_err(fail)?,
            "flags": index.plan("SELECT f.kind FROM trial_symbol_instance i JOIN trial_file_version v ON v.file_version_id = i.file_version_id JOIN trial_symbol_fact f ON f.analysis_key = v.analysis_key AND f.revision = 1 AND f.kind = i.kind AND f.qualified_name = i.qualified_name AND f.ordinal = i.ordinal WHERE i.instance_id = 1").map_err(fail)?,
        },
    });
    Ok(())
}
