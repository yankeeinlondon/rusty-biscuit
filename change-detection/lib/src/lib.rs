//! Advisory change detection and blast-radius reports.
//!
//! [`analyze`] compares two captured sides of a Git repository (HEAD with the
//! final worktree bytes, HEAD with the index, or two commit trees) and
//! returns one deterministic [`Report`]. The report separates observed
//! changes from file-local, declared, and uncertain effects, and lists every
//! limit of the analysis. It is advisory: it selects no CI work and proves
//! nothing passed. The wire contract is `docs/change-report-v1.schema.json`,
//! explained in `docs/report.md`.

use std::path::PathBuf;

use serde::Serialize;

pub mod report;

mod capture;
mod cargo;
mod config;
mod documentation;
mod impact;
mod side;
mod source;

pub use report::Report;

/// Which two sides to compare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Comparison {
    /// `HEAD` (or an empty base when unborn) with final on-disk bytes of
    /// tracked and nonignored untracked files.
    Worktree,
    /// `HEAD` (or an empty base) with the index.
    Staged,
    /// Two commit trees, each revision resolved once. No local state is read.
    Commits { base: String, head: String },
}

/// One analysis request.
#[derive(Debug, Clone)]
pub struct AnalysisRequest {
    /// The directory repository discovery starts from. Never serialized and
    /// never part of any identity.
    pub start_dir: PathBuf,
    /// An opaque, nonsecret repository identifier chosen by the caller. When
    /// absent, a digest of the normalized common Git directory is used.
    pub repository_id: Option<String>,
    pub comparison: Comparison,
    /// Test-input facts for one or both sides (rule `ci-test-inputs-v1`).
    pub test_input_facts: Option<TestInputFacts>,
}

impl AnalysisRequest {
    /// A request for `comparison` discovered from `start_dir`, with no
    /// caller identifier and no test-input facts.
    pub fn new(start_dir: impl Into<PathBuf>, comparison: Comparison) -> Self {
        Self {
            start_dir: start_dir.into(),
            repository_id: None,
            comparison,
            test_input_facts: None,
        }
    }
}

/// Test-input facts supplied by a producer, each set bound to the captured
/// sides whose `inventory_id` it names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestInputFacts {
    pub sides: Vec<SideTestInputFacts>,
}

/// Facts computed for one side identity; they apply to every captured side
/// whose reported `inventory_id` equals this one. Both sides report one ID
/// only when they capture the same commit (a branch and a tag on it); two
/// distinct commits with the same tree have different IDs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SideTestInputFacts {
    /// The `inventory_id` of the side these facts were computed for. Facts
    /// whose ID matches neither captured side are stale.
    pub inventory_id: String,
    /// The rule the producer applied; only `ci-test-inputs-v1` is supported.
    pub rule: String,
    /// The producer's own identity (opaque).
    pub producer: String,
    /// Changed paths the producer scanned. A covered path with no reference
    /// records is a statement that no test reads it; a changed path missing
    /// here is not covered.
    pub covered_paths: Vec<Vec<u8>>,
    pub references: Vec<TestInputReference>,
}

/// One test (or test binary) that reads a covered path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestInputReference {
    /// The covered changed path that is read.
    pub changed_path: Vec<u8>,
    /// The source file containing the reading reference.
    pub reader_path: Vec<u8>,
    /// One-based line of the reference in `reader_path`.
    pub line: u32,
    pub package: String,
    pub reader: TestReader,
    /// Markdown documents that transclude the changed path, outermost first.
    pub transclusion: Vec<Vec<u8>>,
}

/// What a reference selects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "scope", rename_all = "snake_case")]
pub enum TestReader {
    /// One exact test in a target.
    Test { target: String, name: String },
    /// A whole test binary (a helper reached by every test in it).
    Binary { target: String },
}

/// Compare the requested sides and describe the change.
///
/// Never panics on repository content and never fails silently: a
/// comparison that cannot be performed returns a report with outcome
/// `failed` and a diagnostic; an input that changed while it was read yields
/// `partial`.
pub fn analyze(request: &AnalysisRequest) -> Report {
    let captured = capture::capture(request, &capture::CaptureHooks::default());
    assemble(request, captured)
}

/// Test seams for this package's own tests.
#[cfg(feature = "test-fixtures")]
pub mod testing {
    use std::cell::RefCell;

    pub use crate::capture::CaptureHooks;

    /// The content operation behind one [`analyze_recording_parses`] entry.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum Parser {
        /// Tree Hugger syntax parse of Rust source.
        Rust,
        /// Tree Hugger detailed extraction from a parsed Rust tree.
        RustAnalysis,
        /// A TOML, JSON or YAML loader (configuration and Cargo files).
        Config,
        /// A Markdown document's frontmatter.
        Documentation,
        /// Choosing which leading bytes of a Markdown document to keep:
        /// the bytes the structural scan examined. It parses nothing.
        DocumentHeader,
    }

    /// Every content parse, detailed Rust extraction, and Markdown header
    /// scan, in order, with the exact input bytes. Capture work counts only
    /// when it runs on the calling thread, which it does for fewer than 256
    /// paths or blobs per step.
    pub type ParseLog = Vec<(Parser, Vec<u8>)>;

    thread_local! {
        static PARSES: RefCell<Option<ParseLog>> = const { RefCell::new(None) };
    }

    /// Log work on `bytes` when [`analyze_recording_parses`] is running
    /// on this thread. Record at the operation so an uncached call counts.
    pub(crate) fn record(parser: Parser, bytes: &[u8]) {
        PARSES.with_borrow_mut(|log| {
            if let Some(log) = log {
                log.push((parser, bytes.to_vec()));
            }
        });
    }

    /// [`crate::analyze`] with capture-boundary injection.
    pub fn analyze_with_hooks(request: &crate::AnalysisRequest, hooks: &CaptureHooks) -> crate::Report {
        let captured = crate::capture::capture(request, hooks);
        crate::assemble(request, captured)
    }

    /// [`crate::analyze`] plus its [`ParseLog`]. Valid because analysis
    /// after capture runs on the calling thread.
    pub fn analyze_recording_parses(request: &crate::AnalysisRequest) -> (crate::Report, ParseLog) {
        PARSES.set(Some(Vec::new()));
        let report = analyze_with_hooks(request, &CaptureHooks::default());
        (report, PARSES.take().unwrap_or_default())
    }
}

/// Join capture with every analyzer into one normalized report.
///
/// Each analyzer reads only the side it describes, through that side's
/// snapshot. A failure inside one analyzer becomes a limit or diagnostic for
/// its path and never suppresses another analyzer's results.
fn assemble(request: &AnalysisRequest, captured: capture::Captured) -> Report {
    use std::collections::BTreeSet;

    use report::{Analysis, FileAnalysis, Limit, LimitCode, Outcome, Owners, Side};
    use side::{MAX_ANALYZED_FILE_BYTES, MAX_RELATIONSHIPS_PER_ORIGIN, ReadOutcome, Snapshot, is_markdown_path};

    let capture::Captured {
        outcome,
        comparison,
        old,
        new,
        mut files,
        mut findings,
        repo_root,
    } = captured;
    let mut report = Report::empty(outcome, comparison);
    if outcome == Outcome::Failed {
        report.files = files;
        report.limits = findings.limits;
        report.diagnostics = findings.diagnostics;
        report.normalize();
        return report;
    }
    let sides: [&dyn Snapshot; 2] = [old.as_ref(), new.as_ref()];
    let side_index = |side: Side| match side {
        Side::Old => 0,
        Side::New => 1,
    };
    let read_failures_before = count_read_failures(&findings);

    let parse_cache = config::ParseCache::new();
    let rust_cache = source::RustCache::for_comparison(&files);
    let cargo_sides = [
        cargo::CargoSide::read(sides[0], &parse_cache, &mut findings),
        cargo::CargoSide::read(sides[1], &parse_cache, &mut findings),
    ];

    for file in &mut files {
        let mut owners = Owners::default();
        for side in [Side::Old, Side::New] {
            let owner = file.path(side).and_then(|path| cargo_sides[side_index(side)].owner_of(path.as_bytes()));
            match side {
                Side::Old => owners.old = owner,
                Side::New => owners.new = owner,
            }
        }
        if owners.old.is_some() || owners.new.is_some() {
            file.owners = Some(owners);
        }
        if file.kind == report::FileKind::UnchangedOnDisk {
            // The final bytes equal HEAD: nothing to compare in detail.
            continue;
        }

        // The analyzable bytes of each side: a blob within the size bound,
        // or a Markdown document's header, which is all its analyzer reads.
        let mut bytes: [Option<std::sync::Arc<[u8]>>; 2] = [None, None];
        let mut unreadable = [false; 2];
        for side in [Side::Old, Side::New] {
            let (Some(path), Some(report::Entry::Blob { .. })) = (file.path(side), file.entry(side)) else {
                continue;
            };
            let snapshot = sides[side_index(side)];
            let read = if is_markdown_path(path.as_bytes()) {
                snapshot
                    .read_header(path.as_bytes())
                    .map(|header| header.map_or(ReadOutcome::Absent, |header| ReadOutcome::Bytes(header.bytes)))
            } else {
                snapshot.read(path.as_bytes(), MAX_ANALYZED_FILE_BYTES)
            };
            match read {
                Ok(ReadOutcome::Bytes(data)) => bytes[side_index(side)] = Some(data),
                Ok(ReadOutcome::Absent) => {}
                Ok(ReadOutcome::TooLarge) => {
                    unreadable[side_index(side)] = true;
                    findings.limit(
                        Limit::new(LimitCode::AnalysisLimitReached, Analysis::Capture)
                            .side(side)
                            .path(path.clone()),
                    );
                }
                Err(error) => {
                    unreadable[side_index(side)] = true;
                    findings.read_failed(error, side, path.as_bytes());
                }
            }
        }
        // An unreadable side keeps its limit or diagnostic and contributes
        // nothing. Within one domain that leaves no comparison, since a
        // one-sided diff would claim an addition or deletion; across domains
        // each readable side is still analyzed alone.
        let blob_domain = |side: Side| match (file.path(side), file.entry(side)) {
            (Some(path), Some(report::Entry::Blob { .. })) => Some(classify_path(path.as_bytes())),
            _ => None,
        };
        let same_domain = blob_domain(Side::Old).is_some() && blob_domain(Side::Old) == blob_domain(Side::New);
        if (unreadable.contains(&true) && same_domain) || (bytes[0].is_none() && bytes[1].is_none()) {
            continue;
        }
        let path_of = |side: Side| file.path(side).cloned();
        let side_input = |side: Side| -> Option<(GitPathRef, std::sync::Arc<[u8]>)> {
            Some((path_of(side)?, bytes[side_index(side)].clone()?))
        };
        let (old_input, new_input) = (side_input(Side::Old), side_input(Side::New));
        let old_domain = old_input.as_ref().map(|(path, _)| classify_path(path.as_bytes()));
        let new_domain = new_input.as_ref().map(|(path, _)| classify_path(path.as_bytes()));
        let mut run_domain = |domain: PathDomain, old: &SideInput, new: &SideInput| -> Option<FileAnalysis> {
            match domain {
                PathDomain::Rust => {
                    let contexts = [
                        old.as_ref().map(|(path, _)| cargo_sides[0].rust_context(sides[0], path.as_bytes(), &rust_cache, &mut findings)),
                        new.as_ref().map(|(path, _)| cargo_sides[1].rust_context(sides[1], path.as_bytes(), &rust_cache, &mut findings)),
                    ];
                    let result = source::compare_rust_file(
                        rust_side(Side::Old, old, contexts[0].as_ref()),
                        rust_side(Side::New, new, contexts[1].as_ref()),
                        &rust_cache,
                        &mut findings,
                    );
                    if result.analyzed && !result.unassigned_ranges.is_empty() {
                        file.unassigned_ranges.get_or_insert_with(Vec::new).extend(result.unassigned_ranges);
                    }
                    report.declarations.extend(result.declarations);
                    report.test_changes.extend(result.test_changes);
                    report.relationships.extend(result.relationships);
                    result.analyzed.then_some(FileAnalysis::Rust)
                }
                PathDomain::Config(format) => {
                    let compared = config::compare_file(as_input(old), as_input(new), format, &parse_cache, &mut findings);
                    report.config_changes.extend(compared.changes);
                    compared.analyzed.then_some(match format {
                        report::ConfigFormat::Toml => FileAnalysis::Toml,
                        report::ConfigFormat::Json => FileAnalysis::Json,
                        report::ConfigFormat::Yaml => FileAnalysis::Yaml,
                    })
                }
                PathDomain::Markdown => Some(FileAnalysis::MarkdownFrontmatter),
                PathDomain::UnsupportedLanguage | PathDomain::UnsupportedFormat => {
                    let (code, analysis) = match domain {
                        PathDomain::UnsupportedLanguage => (LimitCode::UnsupportedLanguage, Analysis::Source),
                        _ => (LimitCode::UnsupportedFormat, Analysis::Config),
                    };
                    for (side, input) in [(Side::Old, old), (Side::New, new)] {
                        if let Some((path, _)) = input {
                            findings.limit(Limit::new(code, analysis).side(side).path(path.clone()));
                        }
                    }
                    None
                }
            }
        };
        let (old_analysis, new_analysis) = match (old_domain, new_domain) {
            (Some(old_d), Some(new_d)) if old_d == new_d => {
                let analysis = run_domain(old_d, &old_input, &new_input);
                (analysis, analysis)
            }
            _ => (
                old_domain.and_then(|domain| run_domain(domain, &old_input, &None)),
                new_domain.and_then(|domain| run_domain(domain, &None, &new_input)),
            ),
        };
        // When both sides succeed in different detailed analyzers, the new
        // side's analyzer labels the row; otherwise keep whichever succeeded.
        if let Some(analysis) = new_analysis.or(old_analysis) {
            file.analysis = analysis;
        }
        let lock_old = old_input.as_ref().filter(|(path, _)| is_cargo_lock(path.as_bytes()));
        let lock_new = new_input.as_ref().filter(|(path, _)| is_cargo_lock(path.as_bytes()));
        if lock_old.is_some() || lock_new.is_some() {
            report.dependency_changes.extend(cargo::compare_lockfile(
                lock_old.map(|(path, data)| (path, &data[..])),
                lock_new.map(|(path, data)| (path, &data[..])),
                &parse_cache,
                &mut findings,
            ));
        }
    }

    report.dependency_changes.extend(cargo::compare_manifests(&cargo_sides[0], &cargo_sides[1], &mut findings));
    // One set of actual changed paths per side, excluding `unchanged_on_disk`
    // rows retained only to explain staging state.
    let changed_paths = changed_paths_by_side(&files);
    let (documents, interpreted) =
        documentation::match_documents(sides[0], sides[1], &files, &changed_paths, repo_root.as_deref(), &mut findings);
    report.relationships.extend(documents);
    // Only documentation reads content through native path rules or the repository root.
    capture::bind_path_interpretation(&mut report.comparison, &interpreted);

    // Side-local impact: reverse Cargo edges from each changed package,
    // declared source inputs, and test-input facts bound to that side.
    let to_package = |id: &cargo::PackageId| impact::Package {
        name: id.name.clone(),
        manifest: id.manifest.clone(),
    };
    for side in [Side::Old, Side::New] {
        let cargo_side = &cargo_sides[side_index(side)];
        let changed_packages: BTreeSet<impact::Package> = files
            .iter()
            .filter(|file| file.kind != report::FileKind::UnchangedOnDisk)
            .filter_map(|file| {
                let owner = file.owners.as_ref()?;
                let owner = match side {
                    Side::Old => owner.old.as_ref()?,
                    Side::New => owner.new.as_ref()?,
                };
                Some(impact::Package {
                    name: owner.package.clone()?,
                    manifest: owner.manifest.clone()?,
                })
            })
            .collect();
        let edges: Vec<impact::Edge> = cargo_side
            .dependency_edges()
            .iter()
            .map(|edge| impact::Edge {
                dependent: to_package(&edge.dependent),
                dependency: to_package(&edge.dependency),
                conditional: edge.conditional.clone(),
            })
            .collect();
        report.relationships.extend(impact::reverse_dependents(side, &edges, &changed_packages, &mut findings));
        let declared: Vec<(impact::Package, report::GitPath)> = cargo_side
            .source_inputs()
            .iter()
            .map(|(id, path)| (to_package(id), path.clone()))
            .collect();
        report.relationships.extend(impact::declared_source_inputs(side, &declared, &changed_paths[side_index(side)]));
    }
    let entries: [BTreeSet<Vec<u8>>; 2] = [
        sides[0].entries().keys().cloned().collect(),
        sides[1].entries().keys().cloned().collect(),
    ];
    let packages: [BTreeSet<String>; 2] = [
        cargo_sides[0].packages().into_iter().map(|id| id.name).collect(),
        cargo_sides[1].packages().into_iter().map(|id| id.name).collect(),
    ];
    let inventory = |captured: &Option<report::CapturedSide>| captured.as_ref().and_then(|side| side.inventory_id.clone());
    let inventory_ids = [inventory(&report.comparison.base), inventory(&report.comparison.head)];
    let fact_sides = [Side::Old, Side::New].map(|side| {
        let index = side_index(side);
        impact::FactSide {
            side,
            inventory_id: inventory_ids[index].as_ref(),
            changed_paths: &changed_paths[index],
            entries: &entries[index],
            packages: &packages[index],
        }
    });
    report.relationships.extend(impact::bind_test_input_facts(
        request.test_input_facts.as_ref(),
        fact_sides,
        &mut findings,
    ));
    if report.relationships.len() > MAX_RELATIONSHIPS_PER_ORIGIN {
        impact::cap_per_origin(&mut report.relationships, &mut findings, Analysis::Impact);
    }

    // A required read that failed during analysis makes the report partial:
    // its results are usable but do not describe the whole comparison.
    if report.outcome == Outcome::Completed && count_read_failures(&findings) > read_failures_before {
        report.outcome = Outcome::Partial;
        report.comparison.comparison_id = None;
    }

    report.files = files;
    report.limits = findings.limits;
    report.diagnostics = findings.diagnostics;
    report.normalize();
    report
}

/// Actual changed paths on each side (`[old, new]`), excluding
/// `unchanged_on_disk` rows that exist only to carry staging details.
pub(crate) fn changed_paths_by_side(files: &[report::FileChange]) -> [std::collections::BTreeSet<report::GitPath>; 2] {
    let mut changed = [std::collections::BTreeSet::new(), std::collections::BTreeSet::new()];
    for file in files {
        if file.kind == report::FileKind::UnchangedOnDisk {
            continue;
        }
        if let Some(path) = &file.old_path {
            changed[0].insert(path.clone());
        }
        if let Some(path) = &file.new_path {
            changed[1].insert(path.clone());
        }
    }
    changed
}

type GitPathRef = report::GitPath;

/// One side's captured path and bytes.
type SideInput = Option<(report::GitPath, std::sync::Arc<[u8]>)>;

fn as_input(input: &SideInput) -> Option<(&report::GitPath, &[u8])> {
    input.as_ref().map(|(path, data)| (path, &data[..]))
}

fn rust_side<'a>(
    side: report::Side,
    input: &'a SideInput,
    context: Option<&'a side::RustFileContext>,
) -> Option<source::RustSide<'a>> {
    input.as_ref().zip(context).map(|((path, data), context)| source::RustSide {
        side,
        path,
        bytes: data,
        context,
    })
}

/// Capture-operation error diagnostics, the evidence of a failed required read.
fn count_read_failures(findings: &side::Findings) -> usize {
    findings
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.operation == report::Analysis::Capture && diagnostic.severity == report::Severity::Error)
        .count()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PathDomain {
    Rust,
    Config(report::ConfigFormat),
    Markdown,
    UnsupportedLanguage,
    UnsupportedFormat,
}

fn classify_path(name: &[u8]) -> PathDomain {
    if name.ends_with(b".rs") {
        PathDomain::Rust
    } else if let Some(format) = config::format_for(name) {
        PathDomain::Config(format)
    } else if side::is_markdown_path(name) {
        PathDomain::Markdown
    } else if is_other_source_language(name) {
        PathDomain::UnsupportedLanguage
    } else {
        PathDomain::UnsupportedFormat
    }
}

fn is_cargo_lock(name: &[u8]) -> bool {
    name.rsplit(|byte| *byte == b'/').next() == Some(b"Cargo.lock".as_slice())
}

fn has_suffix_ignore_case(name: &[u8], suffix: &[u8]) -> bool {
    name.len() >= suffix.len() && name[name.len() - suffix.len()..].eq_ignore_ascii_case(suffix)
}

/// Source files of languages this analyzer recognizes but does not analyze
/// (file-level reporting with `unsupported_language`).
fn is_other_source_language(name: &[u8]) -> bool {
    const SUFFIXES: [&[u8]; 16] = [
        b".py", b".js", b".mjs", b".ts", b".tsx", b".jsx", b".go", b".java", b".c", b".h", b".cpp", b".hpp",
        b".rb", b".sh", b".swift", b".kt",
    ];
    SUFFIXES.iter().any(|suffix| has_suffix_ignore_case(name, suffix))
}
