//! Shared scratch-repository helpers for the package-resolver suites
//! (`resolution_*`): commit a fixture, edit it, run `blast_radius`, and read
//! a seed's dependents as one line each.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;

use tempfile::TempDir;
use tree_hugger::change::{CachePolicy, ChangeKind};
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{
    BlastEntry, BlastRadiusReport, BlastRadiusRequest, DependentSearch, SymbolBlast, SymbolQuery, SymbolScope,
    portable_relative,
};

const MAIN: &str = "refs/heads/main";

/// Contents that are not UTF-8, so the file cannot be read as source.
pub const NOT_UTF8: &[u8] = b"\xff\xfe\xfd not text\n";

pub struct Repo {
    dir: TempDir,
}

impl Repo {
    /// A repository whose `main` holds exactly `files`.
    pub fn committed(files: &[(&str, &str)]) -> Self {
        let dir = TempDir::new().unwrap();
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head(MAIN);
        git2::Repository::init_opts(dir.path(), &opts).unwrap();
        let repo = Self { dir };
        for (path, contents) in files {
            repo.write(path, contents);
        }
        let git = git2::Repository::open(repo.path()).unwrap();
        let mut index = git.index().unwrap();
        index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
        index.write().unwrap();
        let signature = git2::Signature::now("resolution fixture", "fixture@example.com").unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        git.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
        repo
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    pub fn write(&self, relative: &str, contents: impl AsRef<[u8]>) {
        let full = self.path().join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }

    pub fn read(&self, relative: &str) -> String {
        std::fs::read_to_string(self.path().join(relative)).unwrap()
    }

    /// Rewrites `relative` with its first `from` replaced by `to`.
    pub fn edit(&self, relative: &str, from: &str, to: &str) {
        let text = self.read(relative);
        assert!(text.contains(from), "{relative} does not contain {from:?}");
        self.write(relative, text.replacen(from, to, 1));
    }

    pub fn remove(&self, relative: &str) {
        std::fs::remove_file(self.path().join(relative)).unwrap();
    }

    /// Replaces `relative` with contents that cannot be read as source.
    pub fn unreadable(&self, relative: &str) {
        self.write(relative, NOT_UTF8);
    }

    /// Commits the working tree on top of `main`, so it becomes the base.
    pub fn recommit(&self) {
        let git = git2::Repository::open(self.path()).unwrap();
        let mut index = git.index().unwrap();
        index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
        index.write().unwrap();
        let signature = git2::Signature::now("resolution fixture", "fixture@example.com").unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        let parent = git.head().unwrap().peel_to_commit().unwrap();
        git.commit(Some("HEAD"), &signature, &signature, "recommit", &tree, &[&parent]).unwrap();
    }
}

/// The scope sources the search could not read, as relative paths.
pub fn inaccessible(report: &BlastRadiusReport) -> Vec<String> {
    report.coverage.inaccessible.iter().map(|file| portable_relative(&file.path, &report.root)).collect()
}

/// The files the search found parsed only with recovery, as relative paths.
pub fn limited_files(report: &BlastRadiusReport) -> Vec<String> {
    report.coverage.limited_files.iter().map(|file| portable_relative(&file.path, &report.root)).collect()
}

/// Every item and member of the package containing `start`, dependents
/// searched to `depth`, every name-only dependent listed.
pub fn request(start: &Path, depth: usize) -> BlastRadiusRequest<'_> {
    BlastRadiusRequest {
        start,
        base: ChangedBase::Omitted,
        selection: SourceSelection::default(),
        cache: CachePolicy::Disabled,
        query: SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]),
        has_declaration_selectors: false,
        changes: BTreeSet::new(),
        classes: BTreeSet::new(),
        include_formatting: false,
        dependents: DependentSearch::Search { depth: NonZeroUsize::new(depth).unwrap(), include_name_only: true, include_name_only_test_paths: false },
    }
}

pub fn run(start: &Path) -> BlastRadiusReport {
    tree_hugger::blast_radius(request(start, 1)).unwrap()
}

/// The reported change of the declaration named `name` (its in-file
/// qualified name, or its bare name when that is unique).
pub fn symbol<'a>(report: &'a BlastRadiusReport, name: &str) -> &'a SymbolBlast {
    let matches: Vec<&SymbolBlast> = report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.qualified_name == name || symbol.change.name == name => {
                Some(symbol.as_ref())
            }
            _ => None,
        })
        .collect();
    match matches.as_slice() {
        [one] => one,
        _ => panic!("expected one change named {name}, found {} in {:?}", matches.len(), changes(report)),
    }
}

/// Every change as `Kind qualified_name`.
pub fn changes(report: &BlastRadiusReport) -> Vec<String> {
    report
        .entries
        .iter()
        .map(|entry| match entry {
            BlastEntry::Symbol(symbol) => format!("{:?} {}", symbol.change.kind, symbol.change.qualified_name),
            BlastEntry::FileLevel(tree_hugger::FileBlast { change: file, .. }) => format!(
                "file-level {}",
                file.current_path.as_deref().or(file.base_path.as_deref()).map_or(String::new(), |path| {
                    portable_relative(path, &report.root)
                })
            ),
        })
        .collect()
}

/// One dependent per line:
/// `Tier[ dangling][ @distance] path#owner — Kind written@line:column[ (limit)], ...`.
/// The distance is shown only above 1.
pub fn dependents(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    lines(report, symbol(report, name))
}

/// [`dependents`] of the removal named `name`, when an addition shares it.
pub fn removed_dependents(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    let removal = report
        .entries
        .iter()
        .find_map(|entry| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.name == name && symbol.change.kind == ChangeKind::Removed => {
                Some(symbol.as_ref())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("no removal named {name} in {:?}", changes(report)));
    lines(report, removal)
}

fn lines(report: &BlastRadiusReport, symbol: &SymbolBlast) -> Vec<String> {
    let found = symbol.dependents.as_ref().expect("dependents were searched");
    found
        .dependents
        .iter()
        .map(|dependent| {
            let owner = dependent.owner.as_ref().map_or_else(
                || format!("[{}:{}]", dependent.span.start.line, dependent.span.end.line),
                |owner| owner.qualified_name.clone(),
            );
            let sites: Vec<String> = dependent
                .evidence
                .iter()
                .map(|site| {
                    let limit = site.limit.map(|limit| format!(" ({})", snake(&format!("{limit:?}")))).unwrap_or_default();
                    format!("{:?} {}@{}:{}{limit}", site.kind, site.written, site.span.start.line, site.span.start.column)
                })
                .collect();
            let dangling = if dependent.dangling { " dangling" } else { "" };
            let distance = if dependent.distance > 1 { format!(" @{}", dependent.distance) } else { String::new() };
            format!(
                "{:?}{dangling}{distance} {}#{} — {}",
                dependent.tier,
                portable_relative(&dependent.path, &report.root),
                owner,
                sites.join(", ")
            )
        })
        .collect()
}

/// The seed's search limits as snake_case codes (`member_access_unresolved`,
/// `resolver_config_limited`, …).
pub fn seed_limits(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    let found = symbol(report, name).dependents.as_ref().expect("dependents were searched");
    found.limits.iter().map(|limit| snake(&format!("{limit:?}"))).collect()
}

/// The route of the first evidence site of the first dependent in `path`
/// owned by `owner`, as `kind path:line` steps.
pub fn route(report: &BlastRadiusReport, name: &str, path: &str, owner: &str) -> Vec<String> {
    let found = symbol(report, name).dependents.as_ref().expect("dependents were searched");
    let dependent = found
        .dependents
        .iter()
        .find(|dependent| {
            portable_relative(&dependent.path, &report.root) == path
                && dependent.owner.as_ref().is_some_and(|known| known.qualified_name == owner)
        })
        .unwrap_or_else(|| panic!("no dependent {path}#{owner} in {:?}", dependents(report, name)));
    dependent.evidence[0]
        .route
        .iter()
        .map(|step| format!("{:?} {}:{}", step.kind, portable_relative(&step.path, &report.root), step.span.start.line))
        .collect()
}

fn snake(camel: &str) -> String {
    let mut out = String::new();
    for (position, c) in camel.chars().enumerate() {
        if c.is_uppercase() {
            if position > 0 {
                out.push('_');
            }
            out.extend(c.to_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// Each field site's role, in dependent order: `written@line:column Role`.
pub fn field_accesses(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    let found = symbol(report, name).dependents.as_ref().expect("dependents were searched");
    found
        .dependents
        .iter()
        .flat_map(|dependent| &dependent.evidence)
        .map(|site| {
            let access = site.field_access.map_or_else(|| "-".to_string(), |access| format!("{access:?}"));
            format!("{}@{}:{} {access}", site.written, site.span.start.line, site.span.start.column)
        })
        .collect()
}

/// The dangling proof of a removal is withheld when `damaged`, a source the
/// lookup cannot rule out, parsed with recovery: once with `tail` appended
/// on disk, and once with it only in the base (the working tree restores
/// the clean file). `build` commits the clean fixture; `remove` then makes
/// the change. On disk the file is a reported limited file; a base file is
/// never listed.
pub fn assert_damage_withholds_dangling(
    build: impl Fn() -> Repo,
    damaged: &str,
    tail: &str,
    remove: impl Fn(&Repo),
    name: &str,
    expected: &[String],
) {
    let repo = build();
    remove(&repo);
    let clean = repo.read(damaged);
    repo.write(damaged, format!("{clean}{tail}"));
    let report = run(repo.path());
    assert_eq!(dependents(&report, name), expected, "{damaged} damaged on disk");
    assert!(limited_files(&report).iter().any(|file| file == damaged), "{damaged}: {:?}", limited_files(&report));

    let repo = build();
    let clean = repo.read(damaged);
    repo.write(damaged, format!("{clean}{tail}"));
    repo.recommit();
    repo.write(damaged, &clean);
    remove(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, name), expected, "{damaged} damaged in the base");
    assert!(!limited_files(&report).iter().any(|file| file == damaged), "{damaged}: {:?}", limited_files(&report));
}

/// Exact sites for one seed in the caller file, including both proof and limits.
pub fn scope_sites<'a>(
    report: &'a BlastRadiusReport,
    name: &str,
    caller: &str,
) -> Vec<(u32, u32, &'a str, tree_hugger::package::references::Tier)> {
    let mut sites: Vec<_> = symbol(report, name).dependents.as_ref().unwrap().dependents.iter()
        .filter(|row| portable_relative(&row.path, &report.root) == caller)
        .flat_map(|row| row.evidence.iter().map(move |evidence| {
            (evidence.span.start.line, evidence.span.start.column, evidence.written.as_str(), row.tier)
        }))
        .collect();
    sites.sort_unstable();
    sites
}
