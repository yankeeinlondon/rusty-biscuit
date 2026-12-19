//! The documents stage of a repository blast-radius report: which Markdown
//! documents may need an edit, why, and what is wrong with their authored
//! `blast-radius` entries.
//!
//! Every document is read once, through the caller's read observer (or from
//! the bytes [`RepositoryFacts`] already captured for a changed path), and
//! inspected passively through the reference graph's passive mode: nothing
//! is composed, interpolated, or run. Inferred evidence (links, static
//! transclusions, qualified code spans) and declared evidence (the
//! `blast-radius` frontmatter list) share one [`DocumentRow`] per document.
//! User contract: `darkmatter/docs/topics/blast-radius-report.md`.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use biscuit_file::yaml::{YamlPathSegment, locate_yaml_key, locate_yaml_value};
use biscuit_file::{FileReference, FileReferenceKind, FileResolutionContext, GlobReference, PathIdentity};
use sniff::filesystem::git::{CommittedEntry, CommittedTreeSnapshot};
use sniff::filesystem::repo::RepoInfo;
use tree_hugger::blast_radius::{CurrentRead, LocalProbe, LocalReadObserver, LocalReadOutcome, ReadSide, RepositoryFacts};
use tree_hugger::change::ChangeKind;
use tree_hugger::package::checkout::GitPath;
use tree_hugger::{ProgrammingLanguage, SourceFile, SymbolKindV2, SymbolQuery, SymbolScope, TreeHuggerError};

use super::findings::{
    EntryFinding, EntrySide, EntrySite, MalformedReason, SymbolCandidate, UncheckableReason, entry_diagnostic,
};
use super::{
    BlastRadiusError, CoverageReason, CoverageRecord, CoverageScope, CoverageStatus, DocumentReason,
    DocumentReasonKind, DocumentRootReason, DocumentRow, SourceRange, Stage,
};
use crate::markdown::Markdown;
use crate::markdown::compose::expression::Diagnostic;
use crate::markdown::compose::expression::diagnostics::one_based_position;
use crate::markdown::reference::passive::{PassiveEdgeKind, PassiveGraph, PassiveRead, PassiveState, lexical_path};

/// Git build and output directories a document scan never enters.
const SKIPPED_DIRECTORIES: &[&str] = &[".git", "target", "node_modules", "dist", "build", "generated"];

/// The frontmatter key holding declared impact.
const BLAST_RADIUS_KEY: &str = "blast-radius";

/// One documents-stage request.
pub(crate) struct DocumentScan<'a> {
    pub facts: &'a RepositoryFacts,
    /// Sniff's package catalog of the checkout: areas and packages scope
    /// bare names and qualified code spans.
    pub catalog: &'a RepoInfo,
    /// Where an explicit relative root (`./docs`) resolves; an implicit
    /// root (`docs`) resolves from the checkout root.
    pub relative_roots_from: &'a Path,
    /// `None` scans the default roots; `Some([])` disables the stage.
    pub document_roots: Option<&'a [String]>,
    /// Asked before every probe and listing; told what each read found.
    pub observer: &'a dyn LocalReadObserver,
}

/// What the documents stage found.
#[derive(Debug, Default)]
pub(crate) struct DocumentFindings {
    /// Documents with at least one reason, in no particular order.
    pub documents: Vec<DocumentRow>,
    /// One `documents` record per root, or one repository record when the
    /// stage is disabled.
    pub coverage: Vec<CoverageRecord>,
    /// Located findings about authored entries.
    pub diagnostics: Vec<Diagnostic>,
}

/// A document whose static `::file` chain reaches a changed file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct TransclusionRead {
    /// Repository-relative, with `/` separators.
    pub document: String,
    /// The changed path reached, as given.
    pub target: String,
    /// The documents on the shortest chain: `document` first, the one that
    /// includes `target` directly last (`[document]` for a direct
    /// transclusion), as Tree Hugger's `Transclusion` spells it.
    pub chain: Vec<String>,
}

/// Inspects every document under the requested roots.
///
/// ## Errors
///
/// [`BlastRadiusError::InvalidDocumentRoot`] when an explicit root is not an
/// existing, admitted directory inside the checkout. Every other fault is a
/// coverage record or a diagnostic.
pub(crate) fn inspect_documents(scan: &DocumentScan<'_>) -> Result<DocumentFindings, BlastRadiusError> {
    let root = scan.facts.root.as_path();
    let context = checkout_context(root);
    let roots = match scan.document_roots {
        Some([]) => {
            return Ok(DocumentFindings {
                coverage: vec![record(CoverageScope::Repository, Some(CoverageReason::Disabled), CoverageStatus::Skipped)],
                ..DocumentFindings::default()
            });
        }
        Some(list) => explicit_roots(scan, &context, list)?,
        None => default_roots(root, scan.catalog),
    };

    let capture = Capture { root, facts: Some(scan.facts), observer: scan.observer, reads: RefCell::default() };
    let source = |path: &Path| capture.read(path);
    let mut inspector = Inspector {
        scan,
        root,
        root_identity: PathIdentity::new(root),
        context: context.clone(),
        capture: &capture,
        graph: PassiveGraph::new(context, &source),
        changes: Changes::of(scan.facts),
        scopes: Scopes::of(scan.catalog),
        views: HashMap::new(),
        base_paths: None,
        findings: DocumentFindings::default(),
    };
    for document in inspector.collect(&roots) {
        inspector.inspect(&document);
    }
    Ok(inspector.findings)
}

/// Every Markdown document in the checkout at `root` whose static `::file`
/// chain reaches one of `changed` (repository-relative, `/`-separated), each
/// with its shortest chain, sorted by document then target.
///
/// Candidates are the nonignored Markdown files outside nested checkouts and
/// build directories; a file whose bytes never spell `::file` is not parsed.
/// A target that exists nowhere (a deleted file) is matched at every place
/// its reference could name. Reads go through `observer`.
pub(crate) fn transcluding_documents(
    root: &Path,
    changed: &[String],
    observer: &dyn LocalReadObserver,
) -> Vec<TransclusionRead> {
    let context = checkout_context(root);
    let root_identity = PathIdentity::new(root);
    let capture = Capture { root, facts: None, observer, reads: RefCell::default() };
    let source = |path: &Path| capture.read(path);
    let mut graph = PassiveGraph::new(context, &source);

    let mut walked = Walked::default();
    if observer.admit(root, LocalProbe::Listing) {
        walk(root, observer, &is_markdown, &mut walked);
    }

    // Who transcludes each file, statically.
    let mut readers: HashMap<PathBuf, Vec<PathBuf>> = HashMap::new();
    for document in &walked.files {
        let PassiveRead::Bytes(bytes) = capture.read(document) else { continue };
        if !contains(&bytes, b"::file") {
            continue;
        }
        let PassiveState::Parsed(node) = graph.node(document) else { continue };
        for edge in node.edges.iter().filter(|edge| edge.kind == PassiveEdgeKind::Transclusion) {
            let targets = match graph.opened(edge) {
                Some(target) => vec![target],
                None => edge.candidates.clone(),
            };
            for target in targets {
                readers.entry(target).or_default().push(document.clone());
            }
        }
    }

    let relative = |path: &Path| repo_relative(&root_identity, path);
    let mut reads = Vec::new();
    for target in changed {
        let start = lexical_path(&root.join(target));
        let mut visited = HashSet::from([start.clone()]);
        let mut queue = VecDeque::from([(start.clone(), Vec::new())]);
        while let Some((path, chain)) = queue.pop_front() {
            for reader in readers.get(&path).into_iter().flatten() {
                if !visited.insert(reader.clone()) {
                    continue;
                }
                let mut reader_chain = vec![reader.clone()];
                reader_chain.extend(chain.iter().cloned());
                if let (Some(document), Some(spelled)) =
                    (relative(reader), reader_chain.iter().map(|path| relative(path)).collect::<Option<Vec<_>>>())
                {
                    reads.push(TransclusionRead { document, target: target.clone(), chain: spelled });
                }
                queue.push_back((reader.clone(), reader_chain));
            }
        }
    }
    reads.sort();
    reads
}

/// The resolution context of a scan: the checkout root as working
/// directory and repository root, with no home and no environment, so no
/// reference can leave the checkout through them.
pub(super) fn checkout_context(root: &Path) -> FileResolutionContext {
    checkout_context_in(root, root)
}

/// [`checkout_context`] anchored at `directory` inside the checkout, where an
/// explicit relative path written by a document there resolves.
pub(super) fn checkout_context_in(root: &Path, directory: &Path) -> FileResolutionContext {
    FileResolutionContext::from_snapshot(directory, None, HashMap::new()).with_repository_root(root)
}

fn record(scope: CoverageScope, reason: Option<CoverageReason>, status: CoverageStatus) -> CoverageRecord {
    CoverageRecord { stage: Stage::Documents, scope, status, reason }
}

// ── Roots ────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq)]
enum RootShape {
    Directory,
    File,
}

#[derive(Debug, Clone)]
struct DocumentRoot {
    /// Repository-relative (`.` for the checkout root).
    relative: String,
    path: PathBuf,
    shape: RootShape,
}

/// Root `docs/`, `README.md`, `.claude/skills/`, then `docs/` and
/// `README.md` of every package area, once each by path identity.
fn default_roots(root: &Path, catalog: &RepoInfo) -> Vec<DocumentRoot> {
    let mut wanted = vec![
        ("docs".to_owned(), RootShape::Directory),
        ("README.md".to_owned(), RootShape::File),
        (".claude/skills".to_owned(), RootShape::Directory),
    ];
    for area in Scopes::of(catalog).areas {
        wanted.push((format!("{area}/docs"), RootShape::Directory));
        wanted.push((format!("{area}/README.md"), RootShape::File));
    }
    let mut seen = HashSet::new();
    wanted
        .into_iter()
        .filter_map(|(relative, shape)| {
            let path = lexical_path(&root.join(&relative));
            seen.insert(path.clone()).then_some(DocumentRoot { relative, path, shape })
        })
        .collect()
}

fn explicit_roots(
    scan: &DocumentScan<'_>,
    context: &FileResolutionContext,
    list: &[String],
) -> Result<Vec<DocumentRoot>, BlastRadiusError> {
    let root = scan.facts.root.as_path();
    let root_identity = PathIdentity::new(root);
    let mut roots = Vec::new();
    let mut seen = HashSet::new();
    for written in list {
        let invalid = |reason| BlastRadiusError::InvalidDocumentRoot { root: written.clone(), reason };
        let reference = FileReference::new(written).map_err(|_| invalid(DocumentRootReason::NotFound))?;
        let base = match reference.class().kind {
            FileReferenceKind::ExplicitRelative => scan.relative_roots_from,
            _ => root,
        };
        let candidate = reference
            .candidate_plan(&context.for_cwd(base))
            .ok()
            .and_then(|plan| plan.into_iter().next())
            .ok_or_else(|| invalid(DocumentRootReason::OutsideCheckout))?;
        let relative = repo_relative(&root_identity, candidate.path()).ok_or_else(|| invalid(DocumentRootReason::OutsideCheckout))?;
        let path = lexical_path(candidate.path());
        if !scan.observer.admit(&path, LocalProbe::Path) {
            return Err(invalid(DocumentRootReason::ReadDenied));
        }
        match std::fs::metadata(&path) {
            Ok(metadata) if metadata.is_dir() => {}
            Ok(_) => return Err(invalid(DocumentRootReason::NotADirectory)),
            Err(_) => {
                scan.observer.observe(&path, LocalReadOutcome::Missing);
                return Err(invalid(DocumentRootReason::NotFound));
            }
        }
        if seen.insert(path.clone()) {
            let relative = if relative.is_empty() { ".".to_owned() } else { relative };
            roots.push(DocumentRoot { relative, path, shape: RootShape::Directory });
        }
    }
    Ok(roots)
}

// ── Reads ────────────────────────────────────────────────────────────

/// The one read of each local path in a scan.
struct Capture<'a> {
    root: &'a Path,
    /// Changed current paths are served from their captured bytes.
    facts: Option<&'a RepositoryFacts>,
    observer: &'a dyn LocalReadObserver,
    reads: RefCell<HashMap<PathBuf, PassiveRead>>,
}

impl Capture<'_> {
    fn read(&self, path: &Path) -> PassiveRead {
        let key = lexical_path(path);
        if let Some(read) = self.reads.borrow().get(&key) {
            return read.clone();
        }
        let read = self.captured(&key).unwrap_or_else(|| self.probe(&key));
        self.reads.borrow_mut().insert(key, read.clone());
        read
    }

    fn captured(&self, path: &Path) -> Option<PassiveRead> {
        let relative = repo_relative(&PathIdentity::new(self.root), path)?;
        let git_path = GitPath::new(relative.into_bytes()).ok()?;
        Some(match self.facts?.current_reads.get(&git_path)? {
            CurrentRead::Bytes(bytes) => PassiveRead::Bytes(Arc::from(bytes.as_slice())),
            CurrentRead::Missing => PassiveRead::Missing,
            CurrentRead::Denied => PassiveRead::Denied,
            CurrentRead::Unreadable(_) => PassiveRead::Failed,
        })
    }

    fn probe(&self, path: &Path) -> PassiveRead {
        if !self.observer.admit(path, LocalProbe::Path) {
            return PassiveRead::Denied;
        }
        match std::fs::symlink_metadata(path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.observer.observe(path, LocalReadOutcome::Missing);
                return PassiveRead::Missing;
            }
            // A link is never followed: its target may leave the checkout.
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let message = "a symbolic link";
                self.observer.observe(path, LocalReadOutcome::Failed { message });
                return PassiveRead::Failed;
            }
            _ => {}
        }
        match std::fs::read(path) {
            Ok(bytes) => {
                self.observer.observe(path, LocalReadOutcome::Read { bytes: bytes.len() });
                PassiveRead::Bytes(Arc::from(bytes))
            }
            Err(error) => {
                self.observer.observe(path, LocalReadOutcome::Failed { message: &error.to_string() });
                PassiveRead::Failed
            }
        }
    }
}

/// What a gated walk found.
#[derive(Debug, Default)]
pub(super) struct Walked {
    pub(super) files: Vec<PathBuf>,
    /// Each directory listed, with the names of the entries it holds.
    pub(super) listings: Vec<(PathBuf, Vec<String>)>,
    pub(super) denied: bool,
    pub(super) failed: bool,
}

/// Lists `directory` (already admitted) and, after admitting each, its
/// subdirectories, keeping the files `keep` accepts. Ignored entries,
/// links, nested checkouts, and [`SKIPPED_DIRECTORIES`] are left out.
///
/// Each directory is listed by its own one-level walk so that admission
/// comes before every listing; the walk still applies the `.gitignore`
/// files of the directory and its ancestors.
pub(super) fn walk(directory: &Path, observer: &dyn LocalReadObserver, keep: &dyn Fn(&Path) -> bool, walked: &mut Walked) {
    let mut entries = 0;
    let mut names = Vec::new();
    let mut failed = None;
    let mut subdirectories = Vec::new();
    let listing = ignore::WalkBuilder::new(directory)
        .hidden(false)
        .ignore(false)
        .git_global(false)
        .git_ignore(true)
        .git_exclude(true)
        .parents(true)
        .follow_links(false)
        .max_depth(Some(1))
        .sort_by_file_name(|left, right| left.cmp(right))
        .build();
    for item in listing {
        let entry = match item {
            Ok(entry) if entry.depth() == 0 => continue,
            Ok(entry) => entry,
            Err(error) => {
                failed.get_or_insert_with(|| error.to_string());
                continue;
            }
        };
        entries += 1;
        names.push(entry.file_name().to_string_lossy().into_owned());
        let Some(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() {
            let name = entry.file_name().to_string_lossy();
            if SKIPPED_DIRECTORIES.contains(&name.as_ref()) || std::fs::symlink_metadata(path.join(".git")).is_ok() {
                continue;
            }
            subdirectories.push(path.to_path_buf());
        } else if kind.is_file() && keep(path) {
            walked.files.push(path.to_path_buf());
        }
    }
    match &failed {
        Some(message) => {
            walked.failed = true;
            observer.observe(directory, LocalReadOutcome::Failed { message });
        }
        None => observer.observe(directory, LocalReadOutcome::Listed { entries }),
    }
    walked.listings.push((directory.to_path_buf(), names));
    for subdirectory in subdirectories {
        if observer.admit(&subdirectory, LocalProbe::Listing) {
            walk(&subdirectory, observer, keep, walked);
        } else {
            walked.denied = true;
        }
    }
}

fn is_markdown(path: &Path) -> bool {
    biscuit_file::detect_from_extension(path) == biscuit_file::FileType::Markdown
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|window| window == needle)
}

/// `path` relative to the checkout root, `/`-separated; `None` outside it
/// or when a name is not UTF-8.
pub(super) fn repo_relative(root: &PathIdentity, path: &Path) -> Option<String> {
    let components = PathIdentity::new(path).strip_prefix(root)?.to_vec();
    let names = components.iter().map(|name| name.to_str()).collect::<Option<Vec<_>>>()?;
    Some(names.join("/"))
}

fn source_range(text: &str, span: &Range<usize>) -> Option<SourceRange> {
    let (line, column) = one_based_position(text, span.start)?;
    let (end_line, end_column) = one_based_position(text, span.end)?;
    Some(SourceRange { line, column, end_line, end_column })
}

// ── Changes and scopes ───────────────────────────────────────────────

/// The changed paths and declarations of the ledger, on both sides.
struct Changes {
    /// Every current and base path of a changed row.
    paths: BTreeSet<String>,
    declarations: Vec<ChangedDeclaration>,
    /// Positions in `declarations` by last name segment ([`last_segment`]).
    by_last_segment: HashMap<String, Vec<usize>>,
}

/// One changed declaration: an addition has no base path, a removal no
/// current one.
struct ChangedDeclaration {
    current: Option<String>,
    base: Option<String>,
    /// In-file qualified name.
    qualified_name: String,
}

impl ChangedDeclaration {
    fn path(&self, side: EntrySide) -> Option<&str> {
        match side {
            EntrySide::Current => self.current.as_deref(),
            EntrySide::Base => self.base.as_deref(),
        }
    }
}

impl Changes {
    fn of(facts: &RepositoryFacts) -> Self {
        let mut changes = Self { paths: BTreeSet::new(), declarations: Vec::new(), by_last_segment: HashMap::new() };
        for row in &facts.changes {
            let current = row.current.as_ref().and_then(|side| side.portable_path()).map(str::to_owned);
            let base = row.base.as_ref().and_then(|side| side.portable_path()).map(str::to_owned);
            changes.paths.extend(current.iter().chain(base.iter()).cloned());
            for declaration in &row.declarations {
                let qualified_name = declaration.qualified_name.clone();
                let last = last_segment(&qualified_name).to_owned();
                changes.by_last_segment.entry(last).or_default().push(changes.declarations.len());
                changes.declarations.push(ChangedDeclaration {
                    current: current.clone().filter(|_| declaration.kind != ChangeKind::Removed),
                    base: base.clone().filter(|_| declaration.kind != ChangeKind::Added),
                    qualified_name,
                });
            }
        }
        changes
    }
}

/// The last `::`- or `.`-separated segment of `name`, without `r#`.
fn last_segment(name: &str) -> &str {
    let last = name.rsplit("::").next().unwrap_or(name);
    let last = last.rsplit('.').next().unwrap_or(last);
    last.strip_prefix("r#").unwrap_or(last)
}

/// Package areas and packages, by repository-relative directory.
struct Scopes {
    areas: BTreeSet<String>,
    packages: BTreeSet<String>,
}

impl Scopes {
    fn of(catalog: &RepoInfo) -> Self {
        let packages: BTreeSet<String> =
            catalog.packages.iter().flatten().map(|package| package.relative.trim_matches('/').to_owned()).collect();
        // Sniff's (and Tree Hugger's) area rule: the directory above a package.
        let areas = packages.iter().filter_map(|dir| dir.rsplit_once('/').map(|(area, _)| area.to_owned())).collect();
        Self { areas, packages }
    }

    /// The scope a bare name in `document` resolves in: its package area,
    /// else its package; the deepest that contains it.
    fn of_document(&self, document: &str) -> Option<String> {
        let within = |dir: &&String| dir.is_empty() || document.starts_with(&format!("{dir}/"));
        let deepest = |dirs: &BTreeSet<String>| dirs.iter().filter(within).max_by_key(|dir| dir.len()).cloned();
        deepest(&self.areas).or_else(|| deepest(&self.packages))
    }
}

fn within_scope(scope: &str, path: &str) -> bool {
    scope.is_empty() || path.starts_with(&format!("{scope}/"))
}

// ── Name views ───────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(super) struct Declaration {
    pub(super) path: String,
    /// In-file qualified name.
    pub(super) qualified_name: String,
    pub(super) name: String,
    pub(super) kind: SymbolKindV2,
    pub(super) span: SourceRange,
}

impl Declaration {
    fn candidate(&self) -> SymbolCandidate {
        SymbolCandidate {
            qualified_name: self.qualified_name.clone(),
            kind: kind_token(self.kind),
            path: self.path.clone(),
            span: self.span,
        }
    }

    fn is_module(&self) -> bool {
        matches!(self.kind, SymbolKindV2::Module | SymbolKindV2::Namespace)
    }
}

/// The Rust module each file belongs to on one side.
#[derive(Clone, Copy)]
struct Modules<'a> {
    facts: &'a RepositoryFacts,
    side: ReadSide,
}

impl<'a> Modules<'a> {
    fn of(facts: &'a RepositoryFacts, side: EntrySide) -> Self {
        let side = match side {
            EntrySide::Current => ReadSide::Current,
            EntrySide::Base => ReadSide::Base,
        };
        Self { facts, side }
    }

    /// Whether `written` names the declaration `qualified_name` of `path`
    /// through the modules that mount the file: `api::run` for the `run` of
    /// `api.rs`. Any `::`-bounded suffix of the module path followed by the
    /// in-file name counts.
    fn qualifies(&self, path: &str, qualified_name: &str, written: &str) -> bool {
        let (written, in_file) = (without_raw(written), without_raw(qualified_name));
        // Checked before the routes, which may have to be worked out.
        let Some(modules) = written.strip_suffix(in_file.as_ref()).and_then(|head| head.strip_suffix("::")) else {
            return false;
        };
        let modules: Vec<&str> = modules.split("::").collect();
        self.facts.rust_module_routes(self.side, path).iter().any(|route| {
            let names: Vec<&str> = route.iter().map(|step| last_segment(&step.qualified_name)).collect();
            names.ends_with(&modules)
        })
    }

    /// Whether `target` covers the declaration `qualified_name` of `path`:
    /// it is that declaration, or a module holding it, in the module's own
    /// file or in one mounted through the module.
    fn covers(&self, target: &Declaration, path: &str, qualified_name: &str) -> bool {
        let inside = || {
            ["::", "."].iter().any(|separator| {
                qualified_name.strip_prefix(&target.qualified_name).is_some_and(|rest| rest.starts_with(separator))
            })
        };
        if target.path == path && (target.qualified_name == qualified_name || (target.is_module() && inside())) {
            return true;
        }
        target.is_module() && {
            let item = without_raw(&target.qualified_name);
            let mut routes = self.facts.rust_module_routes(self.side, path).iter().flatten();
            routes.any(|step| step.path == target.path && step.qualified_name == item)
        }
    }
}

/// `name` as Rust compares it: no segment keeps its `r#`.
pub(super) fn without_raw(name: &str) -> Cow<'_, str> {
    if name.contains("r#") {
        Cow::Owned(name.split("::").map(|part| part.strip_prefix("r#").unwrap_or(part)).collect::<Vec<_>>().join("::"))
    } else {
        Cow::Borrowed(name)
    }
}

/// Every declaration of one scope (or one file) on one side, and why the
/// list may be incomplete.
struct NameView<'a> {
    declarations: Vec<Declaration>,
    limit: Option<UncheckableReason>,
    modules: Modules<'a>,
}

impl NameView<'_> {
    fn limit(&mut self, reason: UncheckableReason) {
        self.limit.get_or_insert(reason);
    }

    /// The declarations `name` selects: exact short-name, qualified-name,
    /// or qualified-suffix equality, with no case folding, each once.
    fn matching(&self, name: &str) -> Vec<Declaration> {
        self.selected(|declaration| names(declaration, name))
    }

    /// [`Self::matching`], where a name may also start at the modules that
    /// mount the declaring file. A file mounted several ways still declares
    /// each item once.
    fn matching_in_modules(&self, name: &str) -> Vec<Declaration> {
        self.selected(|declaration| self.names(declaration, name))
    }

    fn names(&self, declaration: &Declaration, name: &str) -> bool {
        names(declaration, name) || self.modules.qualifies(&declaration.path, &declaration.qualified_name, name)
    }

    fn selected(&self, select: impl Fn(&Declaration) -> bool) -> Vec<Declaration> {
        let mut seen = HashSet::new();
        self.declarations
            .iter()
            .filter(|declaration| select(declaration))
            .filter(|declaration| seen.insert((*declaration).clone()))
            .cloned()
            .collect()
    }
}

/// The authored-name rule a `blast-radius` entry resolves by within one
/// file; [`NameView::matching_in_modules`] adds the modules around it.
pub(super) fn names(declaration: &Declaration, name: &str) -> bool {
    declaration.name == name || without_raw(&declaration.name) == name || names_qualified(&declaration.qualified_name, name)
}

/// Whether `written` is `qualified_name` or a qualified suffix of it, with
/// or without its `r#`s.
fn names_qualified(qualified_name: &str, written: &str) -> bool {
    let suffix = |name: &str| {
        name.strip_suffix(written).is_some_and(|head| head.is_empty() || head.ends_with("::") || head.ends_with('.'))
    };
    suffix(qualified_name) || suffix(&without_raw(qualified_name))
}

struct Views<'a> {
    current: NameView<'a>,
    base: NameView<'a>,
}

impl<'a> Views<'a> {
    fn empty(facts: &'a RepositoryFacts) -> Self {
        let view = |side| NameView { declarations: Vec::new(), limit: None, modules: Modules::of(facts, side) };
        Self { current: view(EntrySide::Current), base: view(EntrySide::Base) }
    }

    fn side(&self, side: EntrySide) -> &NameView<'a> {
        match side {
            EntrySide::Current => &self.current,
            EntrySide::Base => &self.base,
        }
    }
}

/// The declarations of one file's bytes, or why there are none.
fn declarations_of(path: &Path, relative: &str, bytes: &[u8]) -> Result<Vec<Declaration>, UncheckableReason> {
    let source = SourceFile::from_historical_bytes(path.to_path_buf(), bytes.to_vec(), None, |_| false)
        .map_err(|_| UncheckableReason::ReadFailed)?;
    let result = source.query(&SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member])).map_err(
        |error| match error {
            TreeHuggerError::GrammarUnavailable { .. } => UncheckableReason::GrammarUnavailable,
            _ => UncheckableReason::ReadFailed,
        },
    )?;
    let prefix = result.name_prefix().to_owned();
    Ok(result
        .index
        .symbols
        .into_iter()
        .map(|record| {
            let span = &record.source.declaration_span;
            let qualified_name = record.identity.qualified_name;
            Declaration {
                path: relative.to_owned(),
                qualified_name: qualified_name.strip_prefix(&prefix).unwrap_or(&qualified_name).to_owned(),
                name: record.identity.name,
                kind: record.kind,
                span: SourceRange {
                    line: span.start.line as usize,
                    column: span.start.column as usize,
                    end_line: span.end.line as usize,
                    end_column: span.end.column as usize,
                },
            }
        })
        .collect())
}

/// Tree Hugger's kind as the report spells it (`function`, `enum_variant`).
pub(super) fn kind_token(kind: SymbolKindV2) -> String {
    let mut token = String::new();
    for (index, letter) in format!("{kind:?}").chars().enumerate() {
        if letter.is_uppercase() && index > 0 {
            token.push('_');
        }
        token.extend(letter.to_lowercase());
    }
    token
}

// ── Authored entries ─────────────────────────────────────────────────

/// One `blast-radius` list item, or the whole field when it is not a list.
struct AuthoredItem {
    /// The entry as written; a non-string value rendered as JSON.
    entry: String,
    span: Range<usize>,
    form: Result<EntryForm, MalformedReason>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum EntryForm {
    Name(String),
    Path(String),
    Glob(String),
    Symbol { path: String, name: String },
}

fn has_glob_syntax(text: &str) -> bool {
    text.contains(['*', '?', '[', '{'])
}

/// Sorts an authored string into a name, path, glob, or `path#Name`.
fn classify(entry: &str) -> Result<EntryForm, MalformedReason> {
    if entry.trim().is_empty() {
        return Err(MalformedReason::Empty);
    }
    if let Some((path, name)) = entry.split_once('#') {
        return match () {
            () if path.is_empty() => Err(MalformedReason::EmptyPath),
            () if name.trim().is_empty() => Err(MalformedReason::EmptyName),
            () if has_glob_syntax(path) => Err(MalformedReason::FragmentOnGlob),
            () if FileReference::new(path).is_err() => Err(MalformedReason::InvalidPath),
            () => Ok(EntryForm::Symbol { path: path.to_owned(), name: name.to_owned() }),
        };
    }
    if has_glob_syntax(entry) {
        return GlobReference::new([entry])
            .map(|_| EntryForm::Glob(entry.to_owned()))
            .map_err(|_| MalformedReason::InvalidGlob);
    }
    let as_path = Path::new(entry);
    let recognized = biscuit_file::detect_from_extension(as_path) != biscuit_file::FileType::Unknown
        || ProgrammingLanguage::from_path(as_path).is_some();
    if entry.contains(['/', '\\']) || recognized {
        return FileReference::new(entry).map(|_| EntryForm::Path(entry.to_owned())).map_err(|_| MalformedReason::InvalidPath);
    }
    Ok(EntryForm::Name(entry.to_owned()))
}

/// The `blast-radius` items of a document, with their spans in `text`.
/// `Err` carries the frontmatter's own load failure.
fn authored_items(path: &Path, text: &str) -> Result<Vec<AuthoredItem>, Vec<Diagnostic>> {
    let Ok(Some(extraction)) = biscuit_file::frontmatter::extract_frontmatter_block(text) else {
        return Ok(Vec::new());
    };
    let yaml = extraction.yaml;
    if !yaml.contains(BLAST_RADIUS_KEY) {
        return Ok(Vec::new());
    }
    let read = simplified_schema::resolve::buffers::ReadSource { bytes: Arc::from(text.as_bytes()), modified: None };
    let document = match Markdown::from_read_source(path, &read) {
        Ok(document) => document,
        Err(error) => {
            let declares = yaml.lines().any(|line| {
                line.strip_prefix(BLAST_RADIUS_KEY).is_some_and(|rest| rest.trim_start().starts_with(':'))
            });
            return if declares {
                Err(crate::markdown::compose::report_diagnostics::error_diagnostics(&error))
            } else {
                Ok(Vec::new())
            };
        }
    };
    let offset = extraction.yaml_span.start;
    let key = [YamlPathSegment::Key(BLAST_RADIUS_KEY.to_owned())];
    let container = locate_yaml_key(yaml, &key).map_or(extraction.yaml_span.clone(), |span| span.start + offset..span.end + offset);
    let rendered = |value: &serde_json::Value| serde_json::to_string(value).unwrap_or_default();
    Ok(match document.frontmatter().as_map().get(BLAST_RADIUS_KEY) {
        None | Some(serde_json::Value::Null) => Vec::new(),
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .enumerate()
            .map(|(index, item)| {
                let path = [key[0].clone(), YamlPathSegment::Index(index)];
                let span = locate_yaml_value(yaml, &path)
                    .map_or(container.clone(), |location| location.span.start + offset..location.span.end + offset);
                match item {
                    serde_json::Value::String(entry) => AuthoredItem { entry: entry.clone(), span, form: classify(entry) },
                    other => AuthoredItem { entry: rendered(other), span, form: Err(MalformedReason::NotAString) },
                }
            })
            .collect(),
        Some(other) => vec![AuthoredItem { entry: rendered(other), span: container, form: Err(MalformedReason::NotAList) }],
    })
}

// ── The inspection ───────────────────────────────────────────────────

/// One document under inspection.
struct DocumentSite {
    relative: String,
    path: PathBuf,
    text: Arc<str>,
    scope: Option<String>,
}

/// What a side holds for one authored target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presence {
    Present,
    Absent,
    Unknown(UncheckableReason),
}

struct Inspector<'a, 's> {
    scan: &'a DocumentScan<'a>,
    root: &'a Path,
    root_identity: PathIdentity,
    context: FileResolutionContext,
    capture: &'a Capture<'a>,
    graph: PassiveGraph<'s>,
    changes: Changes,
    scopes: Scopes,
    views: HashMap<String, Rc<Views<'a>>>,
    /// Every file of the base tree, listed on first need.
    base_paths: Option<Vec<String>>,
    findings: DocumentFindings,
}

impl<'a> Inspector<'a, '_> {
    /// Every readable document under `roots`, once each, with one coverage
    /// record per root.
    fn collect(&mut self, roots: &[DocumentRoot]) -> Vec<DocumentSite> {
        let mut documents = BTreeMap::new();
        for root in roots {
            let mut walked = Walked::default();
            match root.shape {
                RootShape::File => walked.files.push(root.path.clone()),
                RootShape::Directory => {
                    if !self.scan.observer.admit(&root.path, LocalProbe::Listing) {
                        walked.denied = true;
                    } else if root.path.is_dir() {
                        walk(&root.path, self.scan.observer, &is_markdown, &mut walked);
                    }
                }
            }
            let mut reasons = BTreeSet::new();
            if walked.denied {
                reasons.insert(CoverageReason::ReadDenied);
            }
            if walked.failed {
                reasons.insert(CoverageReason::ReadFailed);
            }
            for path in walked.files {
                let Some(relative) = repo_relative(&self.root_identity, &path) else { continue };
                if documents.contains_key(&relative) {
                    continue;
                }
                match self.capture.read(&path) {
                    PassiveRead::Bytes(bytes) => match std::str::from_utf8(&bytes) {
                        Ok(text) => {
                            let scope = self.scopes.of_document(&relative);
                            let site = DocumentSite { relative: relative.clone(), path, text: Arc::from(text), scope };
                            documents.insert(relative, site);
                        }
                        Err(_) => {
                            reasons.insert(CoverageReason::ReadFailed);
                        }
                    },
                    PassiveRead::Missing => {}
                    PassiveRead::Denied => {
                        reasons.insert(CoverageReason::ReadDenied);
                    }
                    PassiveRead::Failed => {
                        reasons.insert(CoverageReason::ReadFailed);
                    }
                }
            }
            let scope = CoverageScope::DocumentRoot { path: root.relative.clone() };
            if reasons.is_empty() {
                self.findings.coverage.push(record(scope.clone(), None, CoverageStatus::Searched));
            }
            for reason in reasons {
                self.findings.coverage.push(record(scope.clone(), Some(reason), CoverageStatus::Limited));
            }
        }
        documents.into_values().collect()
    }

    fn inspect(&mut self, document: &DocumentSite) {
        let mut reasons = Vec::new();
        if let PassiveState::Parsed(node) = self.graph.node(&document.path) {
            self.inferred(document, &node, &mut reasons);
        }
        match authored_items(&document.path, &document.text) {
            Ok(items) => {
                for item in items {
                    self.declared(document, &item, &mut reasons);
                }
            }
            Err(diagnostics) => self.findings.diagnostics.extend(diagnostics),
        }
        if !reasons.is_empty() {
            self.findings.documents.push(DocumentRow { path: document.relative.clone(), reasons });
        }
    }

    // ── Inferred evidence ──

    fn inferred(
        &mut self,
        document: &DocumentSite,
        node: &crate::markdown::reference::passive::PassiveNode,
        reasons: &mut Vec<DocumentReason>,
    ) {
        let reason = |kind: DocumentReasonKind,
                      target: &str,
                      span: &Range<usize>,
                      path: Option<String>,
                      declaration: Option<String>| {
            DocumentReason {
                kind,
                target: target.to_owned(),
                matched_path: path,
                matched_declaration: declaration,
                location: source_range(&node.text, span),
            }
        };

        for edge in node.edges.iter().filter(|edge| edge.kind == PassiveEdgeKind::Link) {
            // A link names the file beside the document first, as a reader
            // following it would.
            if let Some(changed) = edge.candidates.first().and_then(|path| self.changed_path(path)) {
                reasons.push(reason(DocumentReasonKind::Link, &edge.written, &edge.span, Some(changed), None));
            }
        }

        for edge in &node.edges {
            // A deleted target exists nowhere, so the graph reaches none of
            // its candidates; match them by path.
            if edge.kind == PassiveEdgeKind::Transclusion && self.graph.opened(edge).is_none() {
                for changed in edge.candidates.iter().filter_map(|path| self.changed_path(path)) {
                    reasons.push(reason(DocumentReasonKind::Transclusion, &edge.written, &edge.span, Some(changed), None));
                }
            }
        }
        for reach in self.graph.transclusion_closure(&document.path) {
            let Some(changed) = reach.chain.last().and_then(|path| self.changed_path(path)) else { continue };
            let edge = &node.edges[reach.edge];
            reasons.push(reason(DocumentReasonKind::Transclusion, &edge.written, &edge.span, Some(changed), None));
        }

        let Some(scope) = document.scope.clone() else { return };
        for code_span in &node.code_spans {
            let code = code_span.code.as_str();
            if !(code.contains("::") || code.contains('.')) {
                continue;
            }
            for side in [EntrySide::Current, EntrySide::Base] {
                let modules = Modules::of(self.scan.facts, side);
                let changed: Vec<(String, String)> = self
                    .changes
                    .by_last_segment
                    .get(last_segment(code))
                    .into_iter()
                    .flatten()
                    .map(|at| &self.changes.declarations[*at])
                    .filter_map(|change| Some((change.path(side)?, change.qualified_name.as_str())))
                    .filter(|(path, name)| {
                        within_scope(&scope, path) && (names_qualified(name, code) || modules.qualifies(path, name, code))
                    })
                    .map(|(path, name)| (path.to_owned(), name.to_owned()))
                    .collect();
                if changed.is_empty() {
                    continue;
                }
                if let [found] = self.views(&scope).side(side).matching_in_modules(code).as_slice()
                    && changed.iter().any(|(path, name)| found.path == *path && found.qualified_name == *name)
                {
                    let (path, name) = (found.path.clone(), found.qualified_name.clone());
                    reasons.push(reason(DocumentReasonKind::CodeSpan, code, &code_span.span, Some(path), Some(name)));
                    break;
                }
            }
        }
    }

    /// The repository-relative spelling of `path` when it is changed on
    /// either side.
    fn changed_path(&self, path: &Path) -> Option<String> {
        repo_relative(&self.root_identity, path).filter(|relative| self.changes.paths.contains(relative))
    }

    // ── Declared impact ──

    fn declared(&mut self, document: &DocumentSite, item: &AuthoredItem, reasons: &mut Vec<DocumentReason>) {
        let site = EntrySite { document: &document.path, text: &document.text, span: item.span.clone() };
        let location = source_range(&document.text, &item.span);
        let reason = |kind: DocumentReasonKind, path: &str, declaration: Option<&str>| DocumentReason {
            kind,
            target: item.entry.clone(),
            matched_path: Some(path.to_owned()),
            matched_declaration: declaration.map(str::to_owned),
            location,
        };
        let mut finding = |path: Option<&str>, finding: EntryFinding| entry_diagnostic(&site, &item.entry, path, finding);
        let mut found = Vec::new();

        match &item.form {
            Err(reason) => found.push(finding(None, EntryFinding::Malformed { reason: *reason })),
            Ok(EntryForm::Name(name)) => match document.scope.clone() {
                None => found.push(finding(None, EntryFinding::Uncheckable { reason: UncheckableReason::ScopeUnavailable })),
                Some(scope) => {
                    let views = self.views(&scope);
                    self.judge_name(&views, name, None, &mut found, reasons, &mut finding, &reason);
                }
            },
            Ok(EntryForm::Symbol { path, name }) => match self.resolve_path(document, path) {
                Err(unchecked) => found.push(finding(None, EntryFinding::Uncheckable { reason: unchecked })),
                Ok((relative, absolute)) => {
                    let views = self.file_views(&relative, &absolute);
                    if views.current.declarations.is_empty() && views.base.declarations.is_empty() {
                        let current = self.current_presence(&relative, &absolute);
                        let base = self.base_presence(&relative);
                        if current == Presence::Absent && base == Presence::Absent {
                            found.push(finding(Some(&relative), EntryFinding::MissingPath));
                            self.findings.diagnostics.extend(found);
                            return;
                        }
                    }
                    self.judge_name(&views, name, Some(&relative), &mut found, reasons, &mut finding, &reason);
                }
            },
            Ok(EntryForm::Path(path)) => match self.resolve_path(document, path) {
                Err(unchecked) => found.push(finding(None, EntryFinding::Uncheckable { reason: unchecked })),
                Ok((relative, absolute)) => {
                    // A directory covers everything below it.
                    for changed in &self.changes.paths {
                        if *changed == relative || (!relative.is_empty() && within_scope(&relative, changed)) {
                            reasons.push(reason(DocumentReasonKind::DeclaredPath, changed, None));
                        }
                    }
                    let current = self.current_presence(&relative, &absolute);
                    let base = self.base_presence(&relative);
                    if let Some(result) = presence_finding(current, base) {
                        found.push(finding(Some(&relative), result));
                    }
                }
            },
            Ok(EntryForm::Glob(pattern)) => {
                let context = self.entry_context(document, pattern);
                let glob = GlobReference::new([pattern.as_str()]).ok();
                if let Some(glob) = glob {
                    let root = self.root;
                    let mut current = Presence::Absent;
                    for changed in &self.changes.paths {
                        if glob.matches(&root.join(changed), &context) {
                            reasons.push(reason(DocumentReasonKind::DeclaredPath, changed, None));
                        }
                    }
                    if self.glob_lists_current(&glob, &context, &mut current) {
                        current = Presence::Present;
                    }
                    let base = if self.base_listing().iter().any(|path| glob.matches(&root.join(path), &context)) {
                        Presence::Present
                    } else {
                        Presence::Absent
                    };
                    if let Some(result) = presence_finding(current, base) {
                        found.push(finding(None, result));
                    }
                }
            }
        }
        self.findings.diagnostics.extend(found);
    }

    /// Judges a name against both sides of `views`: ambiguity on each side,
    /// a unique current match, a base-only match, or nothing.
    #[allow(clippy::too_many_arguments)]
    fn judge_name(
        &self,
        views: &Views<'_>,
        name: &str,
        path: Option<&str>,
        found: &mut Vec<Diagnostic>,
        reasons: &mut Vec<DocumentReason>,
        finding: &mut dyn FnMut(Option<&str>, EntryFinding) -> Diagnostic,
        reason: &dyn Fn(DocumentReasonKind, &str, Option<&str>) -> DocumentReason,
    ) {
        // `path#Name` names a declaration of that file itself.
        let matching = |view: &NameView<'_>| if path.is_some() { view.matching(name) } else { view.matching_in_modules(name) };
        let current = matching(&views.current);
        let base = matching(&views.base);
        let candidates = |matches: &[Declaration]| {
            let mut candidates: Vec<SymbolCandidate> = matches.iter().map(Declaration::candidate).collect();
            candidates.sort_by(|a, b| (&a.path, a.span, &a.qualified_name).cmp(&(&b.path, b.span, &b.qualified_name)));
            candidates
        };
        if current.len() > 1 {
            found.push(finding(path, EntryFinding::AmbiguousSymbol { side: EntrySide::Current, candidates: candidates(&current) }));
        }
        // An unchanged scope has the same candidates at the base; listing
        // them twice adds nothing.
        if base.len() > 1 && candidates(&base) != candidates(&current) {
            found.push(finding(path, EntryFinding::AmbiguousSymbol { side: EntrySide::Base, candidates: candidates(&base) }));
        }
        match (current.as_slice(), base.as_slice()) {
            // A module can survive while something in it is removed, which
            // only its base side shows.
            ([target], [was]) if target.is_module() => self.covered(views, Some(target), Some(was), reasons, reason),
            ([target], _) => self.covered(views, Some(target), None, reasons, reason),
            ([], [target]) => {
                found.push(finding(path, EntryFinding::Outdated));
                self.covered(views, None, Some(target), reasons, reason);
            }
            ([], []) => {
                let limit = views.current.limit.or(views.base.limit);
                found.push(finding(
                    path,
                    match limit {
                        Some(reason) => EntryFinding::Uncheckable { reason },
                        None => EntryFinding::MissingSymbol,
                    },
                ));
            }
            _ => {}
        }
    }

    /// Adds one reason for each changed declaration that `current` covers in
    /// the working tree or `base` covered at the base. A target found only at
    /// the base is itself a reason, edited or not: its name selects nothing
    /// any more.
    fn covered(
        &self,
        views: &Views<'_>,
        current: Option<&Declaration>,
        base: Option<&Declaration>,
        reasons: &mut Vec<DocumentReason>,
        reason: &dyn Fn(DocumentReasonKind, &str, Option<&str>) -> DocumentReason,
    ) {
        let mut found = BTreeSet::new();
        if let (None, Some(target)) = (current, base) {
            found.insert((target.path.as_str(), target.qualified_name.as_str()));
        }
        for change in &self.changes.declarations {
            let name = change.qualified_name.as_str();
            let covering = [(EntrySide::Current, current), (EntrySide::Base, base)].into_iter().find_map(|(side, target)| {
                let path = change.path(side)?;
                views.side(side).modules.covers(target?, path, name).then_some(path)
            });
            found.extend(covering.map(|path| (path, name)));
        }
        reasons.extend(found.into_iter().map(|(path, name)| reason(DocumentReasonKind::DeclaredSymbol, path, Some(name))));
    }

    /// The context an authored path or glob resolves in: beside the
    /// document for an explicit relative spelling, else the checkout root.
    fn entry_context(&self, document: &DocumentSite, written: &str) -> FileResolutionContext {
        let explicit = FileReference::new(written.trim_start_matches('!'))
            .is_ok_and(|reference| reference.class().kind == FileReferenceKind::ExplicitRelative);
        if explicit { self.context.for_source(&document.path) } else { self.context.clone() }
    }

    /// The repository-relative and absolute path an authored literal path
    /// names.
    fn resolve_path(&self, document: &DocumentSite, written: &str) -> Result<(String, PathBuf), UncheckableReason> {
        let reference = FileReference::new(written).map_err(|_| UncheckableReason::OutsideCheckout)?;
        let candidate = reference
            .candidate_plan(&self.entry_context(document, written))
            .ok()
            .and_then(|plan| plan.into_iter().next())
            .ok_or(UncheckableReason::OutsideCheckout)?;
        let relative = repo_relative(&self.root_identity, candidate.path()).ok_or(UncheckableReason::OutsideCheckout)?;
        Ok((relative, lexical_path(candidate.path())))
    }

    fn current_presence(&self, relative: &str, absolute: &Path) -> Presence {
        if self.capture.facts.and_then(|facts| facts.current_bytes(&GitPath::new(relative.as_bytes().to_vec()).ok()?)).is_some() {
            return Presence::Present;
        }
        if !self.scan.observer.admit(absolute, LocalProbe::Path) {
            return Presence::Unknown(UncheckableReason::ReadDenied);
        }
        match std::fs::symlink_metadata(absolute) {
            Ok(_) => Presence::Present,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                self.scan.observer.observe(absolute, LocalReadOutcome::Missing);
                Presence::Absent
            }
            Err(error) => {
                self.scan.observer.observe(absolute, LocalReadOutcome::Failed { message: &error.to_string() });
                Presence::Unknown(UncheckableReason::ReadFailed)
            }
        }
    }

    fn base_presence(&self, relative: &str) -> Presence {
        let Some(tree) = self.scan.facts.base_tree() else { return Presence::Absent };
        let Ok(path) = GitPath::new(relative.as_bytes().to_vec()) else { return Presence::Absent };
        match tree.snapshot().entry_kind(&path) {
            Ok(Some(_)) => Presence::Present,
            Ok(None) => Presence::Absent,
            Err(_) => Presence::Unknown(UncheckableReason::ReadFailed),
        }
    }

    /// Whether `glob` selects an existing nonignored file of the working
    /// tree, listing its roots through the observer.
    fn glob_lists_current(&self, glob: &GlobReference, context: &FileResolutionContext, current: &mut Presence) -> bool {
        for root in glob.roots(context) {
            if repo_relative(&self.root_identity, &root).is_none() {
                *current = Presence::Unknown(UncheckableReason::OutsideCheckout);
                continue;
            }
            if !root.is_dir() {
                continue;
            }
            if !self.scan.observer.admit(&root, LocalProbe::Listing) {
                *current = Presence::Unknown(UncheckableReason::ReadDenied);
                continue;
            }
            let mut walked = Walked::default();
            walk(&root, self.scan.observer, &|path| glob.matches(path, context), &mut walked);
            if !walked.files.is_empty() {
                return true;
            }
            if walked.denied {
                *current = Presence::Unknown(UncheckableReason::ReadDenied);
            }
        }
        false
    }

    fn base_listing(&mut self) -> &[String] {
        let facts = self.scan.facts;
        self.base_paths.get_or_insert_with(|| {
            facts.base_tree().and_then(|tree| tree.snapshot().paths().ok()).unwrap_or_default()
        })
    }

    // ── Name views ──

    /// Both sides' declarations in `scope`, built once.
    fn views(&mut self, scope: &str) -> Rc<Views<'a>> {
        if let Some(views) = self.views.get(scope) {
            return Rc::clone(views);
        }
        let Views { mut current, mut base } = Views::empty(self.scan.facts);
        let directory = self.root.join(scope);
        let mut walked = Walked::default();
        if !self.scan.observer.admit(&directory, LocalProbe::Listing) {
            current.limit(UncheckableReason::ReadDenied);
        } else if directory.is_dir() {
            walk(&directory, self.scan.observer, &|path| ProgrammingLanguage::from_path(path).is_some(), &mut walked);
        }
        if walked.denied {
            current.limit(UncheckableReason::ReadDenied);
        }
        if walked.failed {
            current.limit(UncheckableReason::ReadFailed);
        }

        for path in walked.files {
            let Some(relative) = repo_relative(&self.root_identity, &path) else { continue };
            let declarations = match self.capture.read(&path) {
                PassiveRead::Bytes(bytes) => declarations_of(&path, &relative, &bytes),
                PassiveRead::Denied => Err(UncheckableReason::ReadDenied),
                PassiveRead::Missing => Ok(Vec::new()),
                PassiveRead::Failed => Err(UncheckableReason::ReadFailed),
            };
            let changed = self.changes.paths.contains(&relative);
            match declarations {
                Ok(declarations) => {
                    if !changed {
                        base.declarations.extend(declarations.iter().cloned());
                    }
                    current.declarations.extend(declarations);
                }
                Err(reason) => {
                    current.limit(reason);
                    if !changed {
                        base.limit(reason);
                    }
                }
            }
        }
        // A changed file's base side replaces it, wherever it now lives.
        for row in &self.scan.facts.changes {
            let Some(side) = &row.base else { continue };
            let Some(relative) = side.portable_path() else { continue };
            if !within_scope(scope, relative) || ProgrammingLanguage::from_path(Path::new(relative)).is_none() {
                continue;
            }
            match self.base_bytes(&side.path) {
                Some(bytes) => match declarations_of(&self.root.join(relative), relative, &bytes) {
                    Ok(declarations) => base.declarations.extend(declarations),
                    Err(reason) => base.limit(reason),
                },
                None => base.limit(UncheckableReason::ReadFailed),
            }
        }
        let views = Rc::new(Views { current, base });
        self.views.insert(scope.to_owned(), Rc::clone(&views));
        views
    }

    /// The views of the one file a `path#Name` entry names.
    fn file_views(&self, relative: &str, absolute: &Path) -> Views<'a> {
        let Views { mut current, mut base } = Views::empty(self.scan.facts);
        let unchanged = !self.changes.paths.contains(relative);
        match self.capture.read(absolute) {
            PassiveRead::Bytes(bytes) => match declarations_of(absolute, relative, &bytes) {
                Ok(declarations) => {
                    if unchanged && self.base_presence(relative) == Presence::Present {
                        base.declarations = declarations.clone();
                    }
                    current.declarations = declarations;
                }
                Err(reason) => {
                    current.limit(reason);
                    base.limit(reason);
                }
            },
            PassiveRead::Missing => {}
            PassiveRead::Denied => {
                current.limit(UncheckableReason::ReadDenied);
                base.limit(UncheckableReason::ReadDenied);
            }
            PassiveRead::Failed => {
                current.limit(UncheckableReason::ReadFailed);
                base.limit(UncheckableReason::ReadFailed);
            }
        }
        if !unchanged
            && let Ok(path) = GitPath::new(relative.as_bytes().to_vec())
            && let Some(bytes) = self.base_bytes(&path)
        {
            match declarations_of(absolute, relative, &bytes) {
                Ok(declarations) => base.declarations = declarations,
                Err(reason) => base.limit(reason),
            }
        }
        Views { current, base }
    }

    /// The base commit's bytes of `path`: the captured blob, else a read of
    /// the pinned tree; `None` when the base holds no file there.
    fn base_bytes(&self, path: &GitPath) -> Option<Vec<u8>> {
        if let Some(bytes) = self.scan.facts.base_blobs.get(path) {
            return Some(bytes.clone());
        }
        let snapshot: &CommittedTreeSnapshot = self.scan.facts.base_tree()?.snapshot();
        match snapshot.read_git_path(path).ok()? {
            CommittedEntry::Blob { bytes, .. } => Some(bytes),
            _ => None,
        }
    }
}

/// The finding a target's presence on each side calls for: none when it
/// exists in the working tree, outdated when only the base has it, missing
/// when neither has it, uncheckable when a side could not be judged.
fn presence_finding(current: Presence, base: Presence) -> Option<EntryFinding> {
    match (current, base) {
        (Presence::Present, _) => None,
        (Presence::Unknown(reason), _) | (Presence::Absent, Presence::Unknown(reason)) => {
            Some(EntryFinding::Uncheckable { reason })
        }
        (Presence::Absent, Presence::Present) => Some(EntryFinding::Outdated),
        (Presence::Absent, Presence::Absent) => Some(EntryFinding::MissingPath),
    }
}

#[cfg(test)]
#[path = "documents_tests.rs"]
mod tests;
