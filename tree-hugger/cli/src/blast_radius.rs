//! `hug blast-radius`: the changed declarations of the invocation's package
//! against a pinned Git base, and what depends on them.
//!
//! The library ([`tree_hugger::blast_radius`]) decides the report; this
//! module only writes it: a listing (styled or plain), one `--json`
//! envelope, one `--jsonl` line per change, or a `--count`. Every path is
//! relative to the checkout root, which JSON states as `root_dir`. User
//! contract: `tree-hugger/docs/blast-radius.md`.

use std::io::{self, BufWriter, Write};
use std::path::Path;

use serde::Serialize;
use tree_hugger::change::{ChangeClass, ChangeKind, ChangeSide, ChangeSideKind, FileLevelChange, SymbolChange};
use tree_hugger::package::checkout::ResolvedChangedBase;
use tree_hugger::package::references::{
    ConfigLimit, Dependent, DependentLimit, DependentOwner, EvidenceKind, EvidenceSite, InaccessibleSource, LimitedFile,
    NameOnlyCount, PackageScope,
    ResolutionLimit, RouteKind, ScopeKind, SeedDependents, Tier,
};
use tree_hugger::{
    BlastCoverage, BlastEntry, BlastRadiusReport, FieldAccess, LimitReason, SchemaVersion, SymbolBlast, SymbolKindV2, SymbolRecord,
    SymbolScope, TextSpan, portable_relative,
};

use crate::render::{Renderer, literal};
use crate::report::{ReportError, trim_record};
use biscuit_terminal::prelude::{Prose, UnorderedList};

/// Version of the blast-radius envelope, independent of the declaration
/// reports' version.
pub(crate) const BLAST_REPORT_SCHEMA_VERSION: u32 = 1;

/// How the report is written.
pub(crate) enum BlastFormat<'r> {
    Terminal(&'r Renderer),
    Json,
    JsonLines,
    Count,
}

/// Writes `report` to stdout (JSON Lines errors to stderr) and returns the
/// exit status: 1 when a changed source could not be analyzed.
pub(crate) fn write(report: &BlastRadiusReport, format: BlastFormat<'_>) -> io::Result<i32> {
    let mut out = BufWriter::new(io::stdout().lock());
    let errors = errors(report);
    match format {
        BlastFormat::Terminal(renderer) => write_terminal(&mut out, renderer, report)?,
        BlastFormat::Json => write_json(&mut out, report, &errors)?,
        BlastFormat::JsonLines => write_jsonl(&mut out, report)?,
        BlastFormat::Count => writeln!(out, "{}", report.entries.len())?,
    }
    out.flush()?;
    if !matches!(format, BlastFormat::Json) {
        let mut stderr = io::stderr().lock();
        for error in &errors {
            writeln!(
                stderr,
                "error: {} ({}): {}",
                crate::render::neutralized(&error.file),
                error.kind,
                crate::render::neutralized(&error.message)
            )?;
        }
    }
    Ok(i32::from(!errors.is_empty()))
}

fn errors(report: &BlastRadiusReport) -> Vec<ReportError> {
    report
        .errors
        .iter()
        .map(|error| ReportError {
            file: portable_relative(&error.path, &report.root),
            kind: match error.side {
                ChangeSideKind::Base => "base_unanalyzable",
                ChangeSideKind::Current => "current_unanalyzable",
            },
            message: error.message.clone(),
        })
        .collect()
}

// ─── Structured output ───────────────────────────────────────────────────

#[derive(Serialize)]
struct BaseMeta<'a> {
    /// The base as requested (`head` when omitted).
    requested: &'a str,
    selected_ref: Option<&'a str>,
    /// Full hex ID; `null` for the empty tree of an unborn `HEAD`.
    commit_id: Option<&'a str>,
    merge_base: bool,
}

impl<'a> BaseMeta<'a> {
    fn new(base: &'a ResolvedChangedBase) -> Self {
        Self {
            requested: base.requested.label(),
            selected_ref: base.selected_ref.as_deref(),
            commit_id: base.commit_id.as_deref(),
            merge_base: base.merge_base,
        }
    }
}

/// The `scope` object of the `blast-radius` and `refs` envelopes.
#[derive(Serialize)]
pub(crate) struct ScopeMeta {
    kind: ScopeKind,
    /// `null` for a directory scope.
    name: Option<String>,
    /// The scope root, relative to `root_dir` (`.` for the root itself).
    path: String,
}

impl ScopeMeta {
    pub(crate) fn new(scope: &PackageScope, root: &Path) -> Self {
        Self { kind: scope.kind, name: scope.name.clone(), path: relative_dir(&scope.root, root) }
    }
}

fn relative_dir(dir: &Path, root: &Path) -> String {
    match dir.strip_prefix(root) {
        Ok(relative) if relative.as_os_str().is_empty() => ".".to_string(),
        _ => portable_relative(dir, root),
    }
}

#[derive(Serialize)]
struct SideMeta {
    path: String,
    id: String,
    span: TextSpan,
}

impl SideMeta {
    fn new(side: &ChangeSide, root: &Path) -> Self {
        Self { path: portable_relative(&side.path, root), id: side.id.0.clone(), span: side.span.clone() }
    }
}

#[derive(Serialize)]
pub(crate) struct LimitedFileMeta {
    file: String,
    reasons: Vec<LimitReason>,
}

impl LimitedFileMeta {
    pub(crate) fn new(file: &LimitedFile, root: &Path) -> Self {
        Self { file: portable_relative(&file.path, root), reasons: file.reasons.clone() }
    }
}

#[derive(Serialize)]
pub(crate) struct InaccessibleMeta {
    file: String,
    message: String,
}

impl InaccessibleMeta {
    pub(crate) fn new(file: &InaccessibleSource, root: &Path) -> Self {
        Self { file: portable_relative(&file.path, root), message: file.message.clone() }
    }
}

#[derive(Serialize)]
struct CoverageMeta {
    dependents_searched: bool,
    files_searched: usize,
    limited_files: Vec<LimitedFileMeta>,
    inaccessible: Vec<InaccessibleMeta>,
    config_limits: Vec<ConfigLimitMeta>,
}

#[derive(Serialize)]
pub(crate) struct ConfigLimitMeta {
    file: String,
    pointer: String,
    line: Option<usize>,
    column: Option<usize>,
    reason: String,
}

impl ConfigLimitMeta {
    pub(crate) fn new(limit: &ConfigLimit, root: &Path) -> Self {
        Self {
            file: portable_relative(&limit.path, root),
            pointer: limit.pointer.clone(),
            line: limit.location.map(|location| location.line),
            column: limit.location.map(|location| location.column),
            reason: limit.reason.clone(),
        }
    }
}

impl CoverageMeta {
    fn new(coverage: &BlastCoverage, root: &Path) -> Self {
        Self {
            dependents_searched: coverage.dependents_searched,
            files_searched: coverage.files_searched,
            limited_files: coverage.limited_files.iter().map(|file| LimitedFileMeta::new(file, root)).collect(),
            inaccessible: coverage.inaccessible.iter().map(|file| InaccessibleMeta::new(file, root)).collect(),
            config_limits: coverage.config_limits.iter().map(|limit| ConfigLimitMeta::new(limit, root)).collect(),
        }
    }
}

#[derive(Serialize)]
struct DependentMeta<'a> {
    tier: Tier,
    distance: usize,
    dangling: bool,
    file: String,
    /// `null` for code without a declaration owner.
    owner: Option<&'a DependentOwner>,
    span: &'a TextSpan,
    evidence: Vec<EvidenceMeta<'a>>,
}

#[derive(Serialize)]
struct EvidenceMeta<'a> {
    kind: EvidenceKind,
    written: &'a str,
    span: &'a TextSpan,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    route: Vec<RouteMeta<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    limit: Option<ResolutionLimit>,
    /// A field use's role, snake_case like the other report codes.
    #[serde(skip_serializing_if = "Option::is_none")]
    field_access: Option<&'static str>,
}

#[derive(Serialize)]
struct RouteMeta<'a> {
    kind: RouteKind,
    file: String,
    span: &'a TextSpan,
}

impl<'a> EvidenceMeta<'a> {
    fn new(site: &'a EvidenceSite, root: &Path) -> Self {
        Self {
            kind: site.kind,
            written: &site.written,
            span: &site.span,
            route: site
                .route
                .iter()
                .map(|step| RouteMeta { kind: step.kind, file: portable_relative(&step.path, root), span: &step.span })
                .collect(),
            limit: site.limit,
            field_access: site.field_access.map(|access| match access {
                FieldAccess::Read => "read",
                FieldAccess::Write => "write",
                FieldAccess::Initializer => "initializer",
                FieldAccess::Pattern => "pattern",
            }),
        }
    }
}

#[derive(Serialize)]
struct SymbolCoverageMeta {
    dependents_searched: bool,
    /// Present exactly when dependents were searched.
    #[serde(skip_serializing_if = "Option::is_none")]
    name_only_counts: Option<NameOnlyCount>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name_only_listed: Option<bool>,
    limits: Vec<DependentLimit>,
}

#[derive(Serialize)]
struct SymbolMeta<'a> {
    change: ChangeKind,
    classes: &'a [ChangeClass],
    kind: SymbolKindV2,
    scope: SymbolScope,
    name: &'a str,
    qualified_name: &'a str,
    base: Option<SideMeta>,
    current: Option<SideMeta>,
    /// The current record for additions and modifications, the base
    /// record for removals.
    record: Option<SymbolRecord>,
    likely_rename: Option<&'a str>,
    coverage: SymbolCoverageMeta,
    dependents: Vec<DependentMeta<'a>>,
}

#[derive(Serialize)]
#[serde(tag = "entry", rename_all = "snake_case")]
enum ChangeMeta<'a> {
    Symbol(Box<SymbolMeta<'a>>),
    FileLevel {
        base_path: Option<String>,
        current_path: Option<String>,
        base_ranges: &'a [TextSpan],
        current_ranges: &'a [TextSpan],
        moved: bool,
        formatting: bool,
    },
}

fn change_meta<'a>(entry: &'a BlastEntry, root: &Path) -> ChangeMeta<'a> {
    match entry {
        BlastEntry::Symbol(symbol) => {
            let SymbolBlast { change, dependents, .. } = symbol.as_ref();
            let record = change.record.clone().map(|mut record| {
                trim_record(&mut record, root);
                record
            });
            let coverage = SymbolCoverageMeta {
                dependents_searched: dependents.is_some(),
                name_only_counts: dependents.as_ref().map(|found| found.name_only),
                name_only_listed: dependents.as_ref().map(|found| found.name_only_listed),
                limits: dependents.as_ref().map(|found| found.limits.clone()).unwrap_or_default(),
            };
            let dependents = dependents
                .iter()
                .flat_map(|found| &found.dependents)
                .map(|dependent| DependentMeta {
                    tier: dependent.tier,
                    distance: dependent.distance,
                    dangling: dependent.dangling,
                    file: portable_relative(&dependent.path, root),
                    owner: dependent.owner.as_ref(),
                    span: &dependent.span,
                    evidence: dependent.evidence.iter().map(|site| EvidenceMeta::new(site, root)).collect(),
                })
                .collect();
            ChangeMeta::Symbol(Box::new(SymbolMeta {
                change: change.kind,
                classes: &change.classes,
                kind: change.symbol_kind,
                scope: change.scope,
                name: &change.name,
                qualified_name: &change.qualified_name,
                base: change.base.as_ref().map(|side| SideMeta::new(side, root)),
                current: change.current.as_ref().map(|side| SideMeta::new(side, root)),
                record,
                likely_rename: change.likely_rename.as_ref().map(|id| id.0.as_str()),
                coverage,
                dependents,
            }))
        }
        BlastEntry::FileLevel(tree_hugger::FileBlast { change: file, .. }) => ChangeMeta::FileLevel {
            base_path: file.base_path.as_deref().map(|path| portable_relative(path, root)),
            current_path: file.current_path.as_deref().map(|path| portable_relative(path, root)),
            base_ranges: &file.base_ranges,
            current_ranges: &file.current_ranges,
            moved: file.moved,
            formatting: file.formatting,
        },
    }
}

/// The `--json` envelope; `errors` is always last.
#[derive(Serialize)]
struct Envelope<'a> {
    report_schema_version: u32,
    schema_version: SchemaVersion,
    root_dir: String,
    base: BaseMeta<'a>,
    scope: ScopeMeta,
    coverage: CoverageMeta,
    changes: Vec<ChangeMeta<'a>>,
    errors: &'a [ReportError],
}

fn write_json(out: &mut dyn Write, report: &BlastRadiusReport, errors: &[ReportError]) -> io::Result<()> {
    let envelope = Envelope {
        report_schema_version: BLAST_REPORT_SCHEMA_VERSION,
        schema_version: SchemaVersion::CURRENT,
        root_dir: biscuit_file::to_forward_slash_string(&report.root),
        base: BaseMeta::new(&report.base),
        scope: ScopeMeta::new(&report.scope, &report.root),
        coverage: CoverageMeta::new(&report.coverage, &report.root),
        changes: report.entries.iter().map(|entry| change_meta(entry, &report.root)).collect(),
        errors,
    };
    serde_json::to_writer(&mut *out, &envelope)?;
    out.write_all(b"\n")
}

/// One `--jsonl` line: a change with the report's context, including the
/// package coverage that bounds its dependents.
#[derive(Serialize)]
struct JsonLine<'a> {
    report_schema_version: u32,
    schema_version: SchemaVersion,
    root_dir: &'a str,
    base: BaseMeta<'a>,
    scope: ScopeMeta,
    coverage: &'a CoverageMeta,
    change: ChangeMeta<'a>,
}

fn write_jsonl(out: &mut dyn Write, report: &BlastRadiusReport) -> io::Result<()> {
    let root_dir = biscuit_file::to_forward_slash_string(&report.root);
    let coverage = CoverageMeta::new(&report.coverage, &report.root);
    for entry in &report.entries {
        let line = JsonLine {
            report_schema_version: BLAST_REPORT_SCHEMA_VERSION,
            schema_version: SchemaVersion::CURRENT,
            root_dir: &root_dir,
            base: BaseMeta::new(&report.base),
            scope: ScopeMeta::new(&report.scope, &report.root),
            coverage: &coverage,
            change: change_meta(entry, &report.root),
        };
        serde_json::to_writer(&mut *out, &line)?;
        out.write_all(b"\n")?;
    }
    Ok(())
}

// ─── Listing ─────────────────────────────────────────────────────────────

fn write_terminal(out: &mut dyn Write, renderer: &Renderer, report: &BlastRadiusReport) -> io::Result<()> {
    renderer.line(out, 0, &base_line(&report.base))?;
    renderer.line(out, 0, &scope_line(&report.scope, &report.root))?;
    if report.entries.is_empty() {
        writeln!(out)?;
        renderer.line(out, 0, "<dim>(no changes)</dim>")?;
    }
    for entry in &report.entries {
        writeln!(out)?;
        match entry {
            BlastEntry::Symbol(symbol) => write_symbol(out, renderer, symbol)?,
            BlastEntry::FileLevel(file) => write_file_level(out, renderer, &file.change)?,
        }
    }
    let coverage = &report.coverage;
    write_coverage(out, renderer, &coverage.limited_files, &coverage.config_limits, &coverage.inaccessible)?;
    writeln!(out)?;
    renderer.line(out, 0, &format!("<dim>{}</dim>", literal(&summary(report))))
}

fn base_line(base: &ResolvedChangedBase) -> String {
    let name = base
        .selected_ref
        .as_deref()
        .map(|reference| {
            ["refs/heads/", "refs/remotes/", "refs/tags/"]
                .iter()
                .find_map(|prefix| reference.strip_prefix(prefix))
                .unwrap_or(reference)
        })
        .unwrap_or_else(|| base.requested.label());
    let at = match &base.commit_id {
        Some(id) => format!(" at {}", &id[..id.len().min(7)]),
        None => " (unborn; the empty tree)".to_string(),
    };
    let merge = if base.merge_base { " (merge base with HEAD)" } else { "" };
    format!("<b>Base:</b> {}{at}{merge}", literal(name))
}

fn scope_line(scope: &PackageScope, root: &Path) -> String {
    let path = relative_dir(&scope.root, root);
    match scope.kind {
        ScopeKind::Package => format!(
            "<b>Scope:</b> package {} ({}); references from other packages are not searched.",
            literal(scope.name.as_deref().unwrap_or(&path)),
            literal(&path),
        ),
        ScopeKind::Directory => format!(
            "<b>Scope:</b> directory {} (no enclosing package); references from outside it are not searched.",
            literal(&path),
        ),
    }
}

fn class_name(class: ChangeClass) -> &'static str {
    match class {
        ChangeClass::Signature => "signature",
        ChangeClass::Body => "body",
        ChangeClass::Docs => "docs",
        ChangeClass::Formatting => "formatting",
    }
}

fn heading(change: &SymbolChange) -> String {
    match change.kind {
        ChangeKind::Added => "Added".to_string(),
        ChangeKind::Removed => "Removed".to_string(),
        ChangeKind::Modified => {
            let classes: Vec<&str> = change.classes.iter().map(|class| class_name(*class)).collect();
            format!("Modified ({})", classes.join(", "))
        }
    }
}

fn write_symbol(out: &mut dyn Write, renderer: &Renderer, symbol: &SymbolBlast) -> io::Result<()> {
    let change = &symbol.change;
    renderer.line(out, 0, &format!("<b>{}</b>", heading(change)))?;
    let declaration = match &change.record {
        Some(record) => renderer.declaration(record, true),
        None => format!("<b>{}</b>", literal(&change.qualified_name)),
    };
    let location = match (change.kind, &change.current, &change.base) {
        (ChangeKind::Removed, _, Some(base)) => {
            let text = format!(
                "{} (base {}:{})",
                renderer.display(&base.path),
                base.span.start.line,
                base.span.start.column
            );
            literal(&text)
        }
        (_, Some(current), _) => {
            let start = &current.span.start;
            let text = format!("{}:{}:{}", renderer.display(&current.path), start.line, start.column);
            renderer.link(&current.path, start.line, &literal(&text))
        }
        _ => String::new(),
    };
    renderer.line(out, 2, &format!("{declaration}  <dim>{location}</dim>"))?;
    let Some(found) = &symbol.dependents else {
        if change.classes == [ChangeClass::Formatting] {
            renderer.line(out, 4, "<dim>(formatting only; dependents not searched)</dim>")?;
        }
        return Ok(());
    };
    for limit in &found.limits {
        if *limit == DependentLimit::MemberAccessUnresolved {
            renderer.line(
                out,
                4,
                "<dim>Uses through a value (p.member) are tied to this member only where the value's type is \
                 written; the rest are name_only.</dim>",
            )?;
        }
    }
    let listed_any = !found.dependents.is_empty();
    for tier in [Tier::Established, Tier::Resolved, Tier::NameOnly] {
        let rows: Vec<&Dependent> = found.dependents.iter().filter(|dependent| dependent.tier == tier).collect();
        if rows.is_empty() {
            continue;
        }
        renderer.line(out, 4, &format!("<b>{}</b>", tier_name(tier)))?;
        let mut list = UnorderedList::empty();
        for dependent in rows {
            list.add(Prose::new(dependent_row(renderer, dependent)));
        }
        renderer.list(out, 6, &list)?;
    }
    if !found.name_only_listed && found.name_only.files > 0 {
        renderer.line(
            out,
            4,
            &format!(
                "<b>name_only</b>: {} in {} <dim>(list with --include name-only)</dim>",
                plural(found.name_only.occurrences, "occurrence"),
                plural(found.name_only.files, "file"),
            ),
        )?;
    } else if !listed_any {
        renderer.line(out, 4, "<dim>(no dependents found)</dim>")?;
    }
    Ok(())
}

fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Established => "established",
        Tier::Resolved => "resolved",
        Tier::NameOnly => "name_only",
    }
}

fn dependent_row(renderer: &Renderer, dependent: &Dependent) -> String {
    let path = renderer.display(&dependent.path);
    let start = &dependent.span.start;
    let mut notes = Vec::new();
    if dependent.dangling {
        notes.push("<i>dangling</i>".to_string());
    }
    if dependent.distance > 1 {
        notes.push(format!("<dim>({} steps)</dim>", dependent.distance));
    }
    let notes = if notes.is_empty() { String::new() } else { format!(" {}", notes.join(" ")) };
    let owner = match &dependent.owner {
        Some(owner) => {
            let text = format!("{path}#{}", owner.qualified_name);
            let place = format!("{}:{}", start.line, start.column);
            format!(
                "<b>{}</b> <dim>{}</dim>",
                literal(&text),
                renderer.link(&dependent.path, start.line, &literal(&place))
            )
        }
        None => {
            let end = &dependent.span.end;
            let range = format!("[{}:{}–{}:{}]", start.line, start.column, end.line, end.column);
            format!(
                "<b>{}</b> <i>code without a declaration owner</i> <dim>{}</dim>",
                literal(&path),
                renderer.link(&dependent.path, start.line, &literal(&range))
            )
        }
    };
    let sites: Vec<String> = dependent
        .evidence
        .iter()
        .map(|site| {
            let kind = match site.kind {
                EvidenceKind::Call => "Call",
                EvidenceKind::Usage => "Usage",
                EvidenceKind::Extends => "Extends",
                EvidenceKind::Implements => "Implements",
            };
            let place = format!("{}:{}", site.span.start.line, site.span.start.column);
            format!(
                "{kind} <b>{}</b> <dim>{}</dim>",
                literal(&site.written),
                renderer.link(&dependent.path, site.span.start.line, &literal(&place))
            )
        })
        .collect();
    format!("{owner}{notes} — {}", sites.join(", "))
}

fn write_file_level(out: &mut dyn Write, renderer: &Renderer, file: &FileLevelChange) -> io::Result<()> {
    let heading = if file.moved {
        "Moved"
    } else if file.formatting {
        "File-level (formatting)"
    } else {
        "File-level"
    };
    renderer.line(out, 0, &format!("<b>{heading}</b>"))?;
    let shown = |path: &Option<std::path::PathBuf>| path.as_deref().map(|path| renderer.display(path));
    let text = match (shown(&file.base_path), shown(&file.current_path)) {
        (Some(base), Some(current)) if base != current => format!("{base} → {current}"),
        (_, Some(current)) => current,
        (Some(base), None) => format!("{base} (deleted)"),
        (None, None) => String::new(),
    };
    let ranges = |label: &str, spans: &[TextSpan]| {
        (!spans.is_empty()).then(|| {
            let lines: Vec<String> = spans
                .iter()
                .map(|span| match span.start.line == span.end.line {
                    true => span.start.line.to_string(),
                    false => format!("{}–{}", span.start.line, span.end.line),
                })
                .collect();
            format!("{label} {}", lines.join(", "))
        })
    };
    let detail: Vec<String> =
        [ranges("lines", &file.current_ranges), ranges("base lines", &file.base_ranges)].into_iter().flatten().collect();
    let detail = if detail.is_empty() { String::new() } else { format!("  <dim>{}</dim>", literal(&detail.join("; "))) };
    renderer.line(out, 2, &format!("{}{detail}", literal(&text)))
}

/// The package search's limited, misconfigured and unreadable inputs, each
/// list only when it has entries; shared with `hug refs`.
pub(crate) fn write_coverage(
    out: &mut dyn Write,
    renderer: &Renderer,
    limited_files: &[LimitedFile],
    config_limits: &[ConfigLimit],
    inaccessible: &[InaccessibleSource],
) -> io::Result<()> {
    if !limited_files.is_empty() {
        writeln!(out)?;
        renderer.line(
            out,
            0,
            &format!(
                "<dim>{} parsed only with recovery; {} references were not searched:</dim>",
                plural(limited_files.len(), "file"),
                if limited_files.len() == 1 { "its" } else { "their" },
            ),
        )?;
        let mut list = UnorderedList::empty();
        for file in limited_files {
            list.add(Prose::new(literal(&renderer.display(&file.path))));
        }
        renderer.list(out, 2, &list)?;
    }
    if !config_limits.is_empty() {
        writeln!(out)?;
        renderer.line(
            out,
            0,
            "<dim>Package configuration limited import resolution; uses depending on it are name_only:</dim>",
        )?;
        let mut list = UnorderedList::empty();
        for limit in config_limits {
            let place = match limit.location {
                Some(location) => format!(":{}:{}", location.line, location.column),
                None => String::new(),
            };
            let pointer = if limit.pointer.is_empty() { String::new() } else { format!(" {}", limit.pointer) };
            list.add(Prose::new(format!(
                "{}{} <dim>— {}</dim>",
                literal(&format!("{}{place}", renderer.display(&limit.path))),
                literal(&pointer),
                literal(&limit.reason)
            )));
        }
        renderer.list(out, 2, &list)?;
    }
    if !inaccessible.is_empty() {
        writeln!(out)?;
        renderer.line(
            out,
            0,
            &format!(
                "<dim>{} could not be read and {} not searched:</dim>",
                plural(inaccessible.len(), "file"),
                if inaccessible.len() == 1 { "was" } else { "were" },
            ),
        )?;
        let mut list = UnorderedList::empty();
        for file in inaccessible {
            list.add(Prose::new(format!(
                "{} <dim>— {}</dim>",
                literal(&renderer.display(&file.path)),
                literal(&file.message)
            )));
        }
        renderer.list(out, 2, &list)?;
    }
    Ok(())
}

fn summary(report: &BlastRadiusReport) -> String {
    let symbols: Vec<&SeedDependents> = report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            BlastEntry::Symbol(symbol) => Some(symbol.dependents.as_ref()),
            BlastEntry::FileLevel(_) => None,
        })
        .flatten()
        .collect();
    let symbol_count = report.entries.iter().filter(|entry| matches!(entry, BlastEntry::Symbol(_))).count();
    let file_level = report.entries.len() - symbol_count;
    let mut text = format!(
        "{} ({}, {} file-level)",
        plural(report.entries.len(), "change"),
        plural(symbol_count, "declaration"),
        file_level
    );
    if report.coverage.dependents_searched {
        let listed: usize = symbols.iter().map(|found| found.dependents.len()).sum();
        text.push_str(&format!(
            "; {} listed, {} searched",
            plural(listed, "dependent"),
            plural(report.coverage.files_searched, "file")
        ));
    }
    text.push('.');
    text
}

fn plural(count: usize, noun: &str) -> String {
    if count == 1 { format!("1 {noun}") } else { format!("{count} {noun}s") }
}
