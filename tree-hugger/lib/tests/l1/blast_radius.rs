//! `tree_hugger::blast_radius` over scratch repositories: the package
//! scope, seed selection, and the direct dependents found by
//! `package_references`, with their tiers, exclusions, ownerless regions,
//! listing threshold, freshness and cache equivalence.

use std::collections::BTreeSet;
use std::num::NonZeroUsize;
use std::path::Path;

use tempfile::TempDir;
use tree_hugger::cache::SymbolCache;
use tree_hugger::change::{CachePolicy, ChangeClass, ChangeKind};
use tree_hugger::package::checkout::{ChangeRequestError, ChangedBase};
use tree_hugger::package::references::{DependentLimit, ScopeKind, Tier};
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{
    BlastEntry, BlastRadiusReport, BlastRadiusRequest, DependentSearch, NamePattern, SymbolKindV2, SymbolQuery,
    SymbolScope, portable_relative,
};

const MAIN: &str = "refs/heads/main";

struct Repo {
    dir: TempDir,
}

impl Repo {
    fn committed(files: &[(&str, &str)]) -> Self {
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
        let signature = git2::Signature::now("blast fixture", "fixture@example.com").unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        git.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, contents: impl AsRef<[u8]>) {
        let full = self.path().join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }

    fn remove(&self, relative: &str) {
        std::fs::remove_file(self.path().join(relative)).unwrap();
    }
}

/// The default request: every item and member, dependents searched.
fn request<'a>(start: &'a Path, cache: CachePolicy<'a>) -> BlastRadiusRequest<'a> {
    BlastRadiusRequest {
        start,
        base: ChangedBase::Omitted,
        selection: SourceSelection::default(),
        cache,
        query: SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]),
        has_declaration_selectors: false,
        changes: BTreeSet::new(),
        classes: BTreeSet::new(),
        include_formatting: false,
        dependents: DependentSearch::Search { depth: NonZeroUsize::MIN, include_name_only: false, include_name_only_test_paths: false },
    }
}

fn run(start: &Path) -> BlastRadiusReport {
    tree_hugger::blast_radius(request(start, CachePolicy::Disabled)).unwrap()
}

/// One dependent as a line: `tier path#owner — written@line:column, ...`.
fn dependents(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    let symbol = symbol(report, name);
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
                .map(|site| format!("{:?} {}@{}:{}", site.kind, site.written, site.span.start.line, site.span.start.column))
                .collect();
            format!(
                "{:?} {}#{} — {}",
                dependent.tier,
                portable_relative(&dependent.path, &report.root),
                owner,
                sites.join(", ")
            )
        })
        .collect()
}

fn symbol<'a>(report: &'a BlastRadiusReport, name: &str) -> &'a tree_hugger::SymbolBlast {
    report
        .entries
        .iter()
        .find_map(|entry| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.name == name => Some(symbol),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no change named {name} in {:?}", names(report)))
}

fn names(report: &BlastRadiusReport) -> Vec<String> {
    report
        .entries
        .iter()
        .map(|entry| match entry {
            BlastEntry::Symbol(symbol) => format!("{:?} {}", symbol.change.kind, symbol.change.name),
            BlastEntry::FileLevel(tree_hugger::FileBlast { change: file, .. }) => format!(
                "file-level {}",
                file.current_path.as_deref().or(file.base_path.as_deref()).map_or(String::new(), |path| {
                    portable_relative(path, &report.root)
                })
            ),
        })
        .collect()
}

const CARGO: &str = "[package]\nname = \"demo\"\n";

const PARSE: &str = "\
pub fn parse(text: &str) -> usize {
    text.len()
}

pub fn run() {
    parse(\"x\");
}
";

fn parse_package() -> Repo {
    Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/parse.rs", PARSE),
        ("src/cli.rs", "use crate::parse::parse;\n\npub fn main() {\n    parse(\"y\");\n}\n"),
        ("tests/parse.rs", "#[test]\nfn parses() {\n    demo::parse::parse(\"z\");\n}\n"),
    ])
}

fn edit_parse_signature(repo: &Repo) {
    repo.write("src/parse.rs", PARSE.replace("text: &str)", "text: &str, strict: bool)"));
}

#[test]
fn a_selected_seed_sees_same_file_callers_and_test_callers_across_the_package() {
    let repo = parse_package();
    edit_parse_signature(&repo);
    // The file filter narrows the changes, never the files searched.
    let mut filtered = request(repo.path(), CachePolicy::Disabled);
    filtered.selection.inputs = vec!["src/parse.rs".to_string()];
    let report = tree_hugger::blast_radius(filtered).unwrap();

    assert_eq!(report.scope.kind, ScopeKind::Package);
    assert_eq!(report.scope.name.as_deref(), Some("demo"));
    assert_eq!(names(&report), ["Modified parse"]);
    assert_eq!(
        dependents(&report, "parse"),
        [
            "Established src/parse.rs#run — Call parse@6:5",
            "NameOnly src/cli.rs#main — Call parse@4:5",
            // The module segment `demo::parse` is a qualifier, not a use.
            "NameOnly tests/parse.rs#parses — Call demo::parse::parse@3:18",
        ]
    );
    let found = symbol(&report, "parse").dependents.as_ref().unwrap();
    assert_eq!((found.name_only.occurrences, found.name_only.files), (2, 2));
    assert!(found.name_only_listed);
    // Rust has a package resolver; this package has no crate root, so its
    // name-only uses say `module_not_in_tree` rather than the search lacking
    // a resolver.
    assert!(found.limits.is_empty());
    assert!(report.coverage.dependents_searched);
    assert_eq!(report.coverage.files_searched, 3);
}

#[test]
fn nested_packages_and_independent_checkouts_are_outside_the_scope() {
    let repo = parse_package();
    repo.write("vendor/other/Cargo.toml", "[package]\nname = \"other\"\n");
    repo.write("vendor/other/src/lib.rs", "pub fn other() {\n    parse(\"n\");\n}\n");
    repo.write("checkout/.git", "gitdir: /nowhere\n");
    repo.write("checkout/src/lib.rs", "pub fn far() {\n    parse(\"c\");\n}\n");
    edit_parse_signature(&repo);
    // A change inside the nested package is not one of this scope's.
    repo.write("vendor/other/src/lib.rs", "pub fn other() {\n    parse(\"n\");\n}\npub fn added() {}\n");
    let report = run(repo.path());

    assert_eq!(names(&report), ["Modified parse"]);
    let files: BTreeSet<String> = dependents(&report, "parse").iter().map(|line| line.split('#').next().unwrap().to_string()).collect();
    assert!(files.iter().all(|line| !line.contains("vendor") && !line.contains("checkout")), "{files:?}");
    assert_eq!(report.coverage.files_searched, 3);
}

#[test]
fn shadowing_bindings_and_call_kinds_exclude_a_same_named_use() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/parse.rs", PARSE),
        (
            "src/uses.rs",
            "pub fn shadowed() {\n    let parse = 3;\n    let _ = parse;\n}\n\
             pub fn qualified() {\n    Other::parse(\"q\");\n}\n\
             pub fn moduled() {\n    other::parse(\"m\");\n}\n\
             fn parse_local() {}\n\
             pub fn local_binding() {\n    fn parse() {}\n    parse();\n}\n\
             pub fn receiver(p: P) {\n    p.parse();\n}\n",
        ),
    ]);
    edit_parse_signature(&repo);
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "parse"),
        [
            "Established src/parse.rs#run — Call parse@6:5",
            // No `lib.rs` declares the files, so the resolver limits both
            // paths (`module_not_in_tree`): a written qualifier, upper or
            // lowercase, is then no proof of another target.
            "NameOnly src/uses.rs#qualified — Call Other::parse@6:12",
            "NameOnly src/uses.rs#moduled — Call other::parse@9:12",
        ]
    );
}

#[test]
fn a_trait_is_never_the_target_of_a_call() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/shape.rs", "pub trait Shape {\n    fn area(&self) -> f64;\n}\n"),
        ("src/calls.rs", "pub fn calls() {\n    Shape();\n}\n"),
    ]);
    repo.write("src/shape.rs", "/// Shapes.\npub trait Shape {\n    fn area(&self) -> f64;\n}\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape"), Vec::<String>::new());
}

#[test]
fn a_relation_and_an_occurrence_at_one_site_are_one_piece_of_evidence() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"shapes\"}\n"),
        ("src/shapes.ts", "export class A {}\nexport class B extends A {}\n"),
        ("src/more.ts", "import { A } from \"./shapes\";\nexport class C extends A {}\n"),
    ]);
    repo.write("src/shapes.ts", "/** The base shape. */\nexport class A {}\nexport class B extends A {}\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "A"),
        [
            "Established src/shapes.ts#B — Extends A@3:24",
            "Resolved src/more.ts#C — Extends A@2:24",
        ]
    );
}

#[test]
fn a_use_without_a_declaration_owner_keeps_its_region() {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"app\"}\n"),
        ("src/parse.ts", "export function parse(text: string): number {\n  return text.length;\n}\n"),
        ("src/main.ts", "import { parse } from \"./parse\";\n\nparse(\"a\");\n"),
    ]);
    repo.write("src/parse.ts", "export function parse(text: string, strict: boolean): number {\n  return text.length;\n}\n");
    let report = run(repo.path());
    let found = symbol(&report, "parse").dependents.as_ref().unwrap();
    let dependent = &found.dependents[0];
    assert!(dependent.owner.is_none());
    assert_eq!(dependent.tier, Tier::Resolved);
    // The whole file is the region, its range kept.
    assert_eq!((dependent.span.start.line, dependent.span.end.line), (1, 4));
    assert_eq!(dependent.evidence.len(), 1);
}

#[test]
fn name_only_dependents_in_five_files_are_listed_and_in_six_only_counted() {
    let mut files = vec![("Cargo.toml".to_string(), CARGO.to_string()), ("src/parse.rs".to_string(), PARSE.to_string())];
    for index in 0..6 {
        files.push((format!("src/use{index}.rs"), format!("pub fn use{index}() {{\n    parse(\"{index}\");\n    parse(\"again\");\n}}\n")));
    }
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let repo = Repo::committed(&borrowed[..7]);
    edit_parse_signature(&repo);
    let five = run(repo.path());
    let found = symbol(&five, "parse").dependents.as_ref().unwrap();
    assert_eq!((found.name_only.occurrences, found.name_only.files), (10, 5));
    assert!(found.name_only_listed);
    assert_eq!(found.dependents.iter().filter(|dependent| dependent.tier == Tier::NameOnly).count(), 5);

    repo.write("src/use5.rs", &files[7].1);
    let six = run(repo.path());
    let found = symbol(&six, "parse").dependents.as_ref().unwrap();
    assert_eq!((found.name_only.occurrences, found.name_only.files), (12, 6));
    assert!(!found.name_only_listed);
    assert!(found.dependents.iter().all(|dependent| dependent.tier == Tier::Established));

    let mut listed = request(repo.path(), CachePolicy::Disabled);
    listed.dependents = DependentSearch::Search { depth: NonZeroUsize::MIN, include_name_only: true, include_name_only_test_paths: false };
    let listed = tree_hugger::blast_radius(listed).unwrap();
    let found = symbol(&listed, "parse").dependents.as_ref().unwrap();
    assert!(found.name_only_listed);
    assert_eq!(found.dependents.iter().filter(|dependent| dependent.tier == Tier::NameOnly).count(), 6);
}

/// A changed method says its uses through values are not tied to it.
#[test]
fn a_changed_method_reports_the_member_access_limit_even_with_no_dependents() {
    let point = "pub struct Point {\n    pub x: f64,\n}\n\nimpl Point {\n    pub fn norm(&self) -> f64 {\n        self.x\n    }\n}\n";
    let repo = Repo::committed(&[("Cargo.toml", CARGO), ("src/point.rs", point)]);
    repo.write("src/point.rs", point.replace("self.x\n", "self.x.abs()\n"));
    let report = run(repo.path());
    let found = symbol(&report, "norm").dependents.as_ref().unwrap();
    assert!(found.dependents.is_empty());
    assert_eq!(found.limits, [DependentLimit::MemberAccessUnresolved]);
}

#[test]
fn a_removed_declaration_is_searched_by_name_in_the_current_package() {
    let repo = parse_package();
    repo.write("src/parse.rs", "pub fn run() {\n    parse(\"x\");\n}\n");
    let report = run(repo.path());
    assert_eq!(names(&report), ["Removed parse"]);
    let lines = dependents(&report, "parse");
    assert!(lines.iter().all(|line| line.starts_with("NameOnly")), "{lines:?}");
    assert!(lines.iter().any(|line| line.starts_with("NameOnly src/parse.rs#run")), "{lines:?}");
}

#[test]
fn a_dependent_that_parses_only_with_recovery_contributes_no_evidence() {
    let repo = parse_package();
    repo.write("src/broken.rs", "fn broken( {\n    parse(\"b\");\n}\n");
    edit_parse_signature(&repo);
    let report = run(repo.path());
    let lines = dependents(&report, "parse");
    assert!(lines.iter().all(|line| !line.contains("broken")), "{lines:?}");
    let limited: Vec<String> =
        report.coverage.limited_files.iter().map(|file| portable_relative(&file.path, &report.root)).collect();
    assert_eq!(limited, ["src/broken.rs"]);
}

#[test]
fn an_unreadable_source_in_the_scope_is_inaccessible_not_fatal() {
    let repo = parse_package();
    repo.write("src/latin1.rs", [0x66, 0x6e, 0x20, 0xe9, 0x28, 0x29, 0x7b, 0x7d]);
    edit_parse_signature(&repo);
    let report = run(repo.path());
    let inaccessible: Vec<String> =
        report.coverage.inaccessible.iter().map(|file| portable_relative(&file.path, &report.root)).collect();
    assert_eq!(inaccessible, ["src/latin1.rs"]);
    assert_eq!(dependents(&report, "parse").len(), 3);
}

/// A run whose file filter is `inputs`, searching dependents or not.
fn run_selecting(start: &Path, inputs: &[&str], dependents: bool) -> BlastRadiusReport {
    let mut filtered = request(start, CachePolicy::Disabled);
    filtered.selection.inputs = inputs.iter().map(|input| input.to_string()).collect();
    if !dependents {
        filtered.dependents = DependentSearch::Skip;
    }
    tree_hugger::blast_radius(filtered).unwrap()
}

/// `(base, current)` of a report's one file-level entry.
fn file_level_paths(report: &BlastRadiusReport) -> Vec<(Option<String>, Option<String>, bool)> {
    report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            BlastEntry::FileLevel(tree_hugger::FileBlast { change: file, .. }) => Some(file),
            BlastEntry::Symbol(_) => None,
        })
        .map(|file| {
            let relative = |path: &Option<std::path::PathBuf>| path.as_deref().map(|path| portable_relative(path, &report.root));
            (relative(&file.base_path), relative(&file.current_path), file.moved)
        })
        .collect()
}

/// An exact move is one file-level entry with both paths, whichever of its
/// paths the file filter names, with or without the dependent search.
#[test]
fn an_exact_move_is_one_entry_whichever_path_the_file_filter_names() {
    let repo = parse_package();
    repo.remove("src/parse.rs");
    repo.write("src/parsing.rs", PARSE);
    let moved = [(Some("src/parse.rs".to_string()), Some("src/parsing.rs".to_string()), true)];

    let all = run(repo.path());
    assert_eq!(names(&all), ["file-level src/parsing.rs"]);
    assert_eq!(file_level_paths(&all), moved);
    for side in ["src/parsing.rs", "src/parse.rs"] {
        for dependents in [true, false] {
            let report = run_selecting(repo.path(), &[side], dependents);
            assert_eq!(file_level_paths(&report), moved, "filter {side}, dependents {dependents}");
            assert_eq!(report.entries.len(), 1, "filter {side}: {:?}", names(&report));
            assert!(report.errors.is_empty());
        }
    }
    assert!(run_selecting(repo.path(), &["src/cli.rs"], true).entries.is_empty());
}

const NESTED_CARGO: &str = "[package]\nname = \"nested\"\n";
const NESTED_LIB: &str = "pub fn nested_only() -> u32 {\n    7\n}\n";

/// A byte-identical move out of a nested package adds its declarations to
/// this scope; the base path, in another package, never pairs with it.
#[test]
fn a_move_out_of_a_nested_package_is_an_addition() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub fn root() {}\n"),
        ("nested/Cargo.toml", NESTED_CARGO),
        ("nested/src/lib.rs", NESTED_LIB),
    ]);
    repo.remove("nested/src/lib.rs");
    repo.write("src/moved.rs", NESTED_LIB);
    let report = run(repo.path());
    assert_eq!(names(&report), ["Added nested_only"]);
    assert_eq!(symbol(&report, "nested_only").change.base, None);
    assert!(report.errors.is_empty());
    assert_eq!(names(&run_selecting(repo.path(), &["src/moved.rs"], false)), ["Added nested_only"]);
}

/// The reverse: a move into a nested package removes the declarations from
/// this scope.
#[test]
fn a_move_into_a_nested_package_is_a_removal() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub fn root() {}\n"),
        ("src/moving.rs", NESTED_LIB),
        ("nested/Cargo.toml", NESTED_CARGO),
        ("nested/src/keep.rs", "pub fn keep() {}\n"),
    ]);
    repo.remove("src/moving.rs");
    repo.write("nested/src/lib.rs", NESTED_LIB);
    let report = run(repo.path());
    assert_eq!(names(&report), ["Removed nested_only"]);
    assert_eq!(symbol(&report, "nested_only").change.current, None);
    assert!(report.errors.is_empty());
    assert_eq!(names(&run_selecting(repo.path(), &["src/moving.rs"], false)), ["Removed nested_only"]);
}

/// A source of a nested package is never analyzed, so its syntax error is
/// no error of this scope's report.
#[test]
fn a_syntax_error_in_a_nested_package_is_not_reported() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub fn root() {}\n"),
        ("nested/Cargo.toml", NESTED_CARGO),
        ("nested/src/lib.rs", NESTED_LIB),
    ]);
    repo.write("nested/src/lib.rs", "pub fn nested_only( -> u32 {\n");
    let report = run(repo.path());
    assert!(report.entries.is_empty(), "{:?}", names(&report));
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

/// Deletes the loose object of `spec` (a `rev:path` expression) from the
/// fixture's object database. Git writes objects read-only, which blocks
/// deletion on Windows, so the bit is cleared first.
#[allow(clippy::permissions_set_readonly_false)]
fn delete_object(repo: &Repo, spec: &str) {
    let git = git2::Repository::open(repo.path()).unwrap();
    let hex = git.revparse_single(spec).unwrap().id().to_string();
    let path = git.path().join("objects").join(&hex[..2]).join(&hex[2..]);
    let mut permissions = std::fs::metadata(&path).expect("a loose object").permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).unwrap();
    std::fs::remove_file(path).unwrap();
}

/// A nested package removed from disk stays outside the scope whatever
/// its manifest blob holds: the base tree's entry alone marks the boundary,
/// so a manifest blob that cannot be read never widens the scope. A tree
/// that cannot be read on the way fails the request.
#[test]
fn a_removed_nested_package_stays_outside_the_scope_by_its_tree_entry() {
    for (manifest, source, contents) in [
        ("nested/Cargo.toml", "nested/src/lib.rs", NESTED_LIB),
        ("web/package.json", "web/src/index.js", "export function webOnly() {}\n"),
    ] {
        let repo = Repo::committed(&[
            ("Cargo.toml", CARGO),
            ("src/lib.rs", "pub fn root() {}\n"),
            (manifest, "{}\n"),
            (source, contents),
        ]);
        repo.remove(manifest);
        repo.remove(source);
        let healthy = run(repo.path());
        assert!(healthy.entries.is_empty(), "{manifest}: {:?}", names(&healthy));

        delete_object(&repo, &format!("HEAD:{manifest}"));
        let unreadable_manifest = run(repo.path());
        assert!(unreadable_manifest.entries.is_empty(), "{manifest}: {:?}", names(&unreadable_manifest));
        assert!(unreadable_manifest.errors.is_empty(), "{manifest}: {:?}", unreadable_manifest.errors);

        let directory = manifest.split('/').next().unwrap();
        delete_object(&repo, &format!("HEAD:{directory}"));
        match tree_hugger::blast_radius(request(repo.path(), CachePolicy::Disabled)) {
            // The status walk reads the base tree first and fails there.
            Err(ChangeRequestError::Git { .. } | ChangeRequestError::BaseRead { .. }) => {}
            other => panic!("{manifest}: expected a Git read failure, got {other:?}"),
        }
    }
}

#[test]
fn change_and_class_filters_and_declaration_selectors_narrow_the_entries() {
    let repo = parse_package();
    repo.write(
        "src/parse.rs",
        "use std::fmt;\n\n".to_string() + &PARSE.replace("text: &str)", "text: &str, strict: bool)")
            + "\npub fn added() {}\n",
    );
    let all = run(repo.path());
    assert_eq!(names(&all), ["Modified parse", "Added added", "file-level src/parse.rs"]);

    let mut modified = request(repo.path(), CachePolicy::Disabled);
    modified.changes = BTreeSet::from([ChangeKind::Modified]);
    assert_eq!(names(&tree_hugger::blast_radius(modified).unwrap()), ["Modified parse"]);

    let mut body = request(repo.path(), CachePolicy::Disabled);
    body.classes = BTreeSet::from([ChangeClass::Body]);
    assert_eq!(names(&tree_hugger::blast_radius(body).unwrap()), Vec::<String>::new());

    // A selector that matches nothing still omits the file-level entry.
    let mut nothing = request(repo.path(), CachePolicy::Disabled);
    nothing.query = nothing.query.name(NamePattern::exact("absent"));
    nothing.has_declaration_selectors = true;
    let nothing = tree_hugger::blast_radius(nothing).unwrap();
    assert!(nothing.entries.is_empty());
    // Nothing selected, so the package is never captured.
    assert!(!nothing.coverage.dependents_searched);
    assert_eq!(nothing.coverage.files_searched, 0);
}

/// A removed declaration is matched on its base record: `--kind` and the
/// base path decide.
#[test]
fn a_removal_is_selected_by_its_base_side() {
    let repo = parse_package();
    repo.remove("src/parse.rs");
    repo.write("src/cli.rs", "pub fn main() {}\n");
    let mut kinds = request(repo.path(), CachePolicy::Disabled);
    kinds.query = SymbolQuery::new().kinds([SymbolKindV2::Function]).scopes([SymbolScope::Item]);
    kinds.has_declaration_selectors = true;
    kinds.selection.inputs = vec!["src/parse.rs".to_string()];
    assert_eq!(names(&tree_hugger::blast_radius(kinds).unwrap()), ["Removed parse", "Removed run"]);
}

/// A file-level entry has no classes: a comment-only edit outside every
/// declaration is listed by `include_formatting` alone, and any class
/// filter, `Formatting` included, omits it (as `changes` does). A formatted
/// declaration is still selected by `Formatting`.
#[test]
fn a_class_filter_omits_formatting_only_file_level_changes() {
    let repo = parse_package();
    let commented = format!("// a note\n{}", PARSE.replace("    text.len()", "        text.len()"));
    repo.write("src/parse.rs", &commented);
    let run = |classes: &[ChangeClass], changes: &[ChangeKind]| {
        let mut request = request(repo.path(), CachePolicy::Disabled);
        request.include_formatting = true;
        request.classes = classes.iter().copied().collect();
        request.changes = changes.iter().copied().collect();
        names(&tree_hugger::blast_radius(request).unwrap())
    };
    assert_eq!(run(&[], &[]), ["Modified parse", "file-level src/parse.rs"]);
    assert_eq!(run(&[ChangeClass::Formatting], &[]), ["Modified parse"]);
    assert!(run(&[ChangeClass::Body], &[]).is_empty());
    assert_eq!(run(&[], &[ChangeKind::Modified]), ["Modified parse"]);

    repo.write("src/parse.rs", format!("// a note\n{PARSE}"));
    assert_eq!(run(&[], &[]), ["file-level src/parse.rs"]);
    assert!(run(&[ChangeClass::Formatting], &[]).is_empty());
    assert!(run(&[ChangeClass::Body], &[]).is_empty());
    assert!(run(&[], &[ChangeKind::Modified]).is_empty());
}

#[test]
fn skipped_and_formatting_only_selections_capture_no_package() {
    let repo = parse_package();
    repo.write("src/parse.rs", PARSE.replace("    text.len()", "        text.len()"));
    let mut formatting = request(repo.path(), CachePolicy::Disabled);
    formatting.include_formatting = true;
    let formatting = tree_hugger::blast_radius(formatting).unwrap();
    let parse = symbol(&formatting, "parse");
    assert_eq!(parse.change.classes, [ChangeClass::Formatting]);
    assert!(parse.dependents.is_none());
    assert!(!formatting.coverage.dependents_searched);

    edit_parse_signature(&repo);
    let mut skipped = request(repo.path(), CachePolicy::Disabled);
    skipped.dependents = DependentSearch::Skip;
    let skipped = tree_hugger::blast_radius(skipped).unwrap();
    assert!(symbol(&skipped, "parse").dependents.is_none());
    assert_eq!(skipped.coverage.files_searched, 0);
}

#[test]
fn a_directory_without_a_manifest_is_a_directory_scope() {
    let repo = Repo::committed(&[("lib/parse.rs", PARSE), ("lib/use.rs", "pub fn other() {\n    parse(\"u\");\n}\n")]);
    edit_parse_signature_at(&repo, "lib/parse.rs");
    let report = run(&repo.path().join("lib"));
    assert_eq!(report.scope.kind, ScopeKind::Directory);
    assert_eq!(report.scope.name, None);
    assert_eq!(dependents(&report, "parse").len(), 2);
}

fn edit_parse_signature_at(repo: &Repo, path: &str) {
    repo.write(path, PARSE.replace("text: &str)", "text: &str, strict: bool)"));
}

#[test]
fn a_malformed_manifest_fails_the_request_before_any_comparison() {
    let repo = parse_package();
    repo.write("Cargo.toml", "[package]\nname = 3\n");
    edit_parse_signature(&repo);
    let error = tree_hugger::blast_radius(request(repo.path(), CachePolicy::Disabled)).unwrap_err();
    assert!(matches!(error, ChangeRequestError::Scope { .. }), "{error}");
    assert!(error.to_string().contains("Cargo.toml"), "{error}");
}

/// The callers of the current bytes, never of an earlier capture: edited,
/// new, deleted and renamed callers on a warm cache.
#[test]
fn every_run_reads_the_current_callers_on_a_warm_cache() {
    let repo = parse_package();
    let db = TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    edit_parse_signature(&repo);
    let warm = |repo: &Repo| tree_hugger::blast_radius(request(repo.path(), CachePolicy::Use(&cache))).unwrap();
    assert_eq!(dependents(&warm(&repo), "parse").len(), 3);

    repo.write("src/cli.rs", "pub fn main() {}\n");
    repo.write("src/new.rs", "pub fn fresh() {\n    parse(\"n\");\n}\n");
    repo.remove("tests/parse.rs");
    std::fs::rename(repo.path().join("src/new.rs"), repo.path().join("src/renamed.rs")).unwrap();
    assert_eq!(
        dependents(&warm(&repo), "parse"),
        ["Established src/parse.rs#run — Call parse@6:5", "NameOnly src/renamed.rs#fresh — Call parse@2:5"]
    );
}

/// The same captured inputs give the same report uncached, cold, warm and
/// with an unusable store; a warm run parses nothing.
#[test]
fn uncached_cold_warm_and_fallback_runs_agree() {
    let repo = parse_package();
    repo.write("src/broken.rs", "fn broken( {\n    parse(\"b\");\n}\n");
    edit_parse_signature(&repo);
    let db = TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    // A directory cannot be opened as a database.
    let unusable = SymbolCache::open(db.path().to_path_buf());
    let shape = |report: BlastRadiusReport| {
        let dependents = dependents(&report, "parse");
        (names(&report), dependents, report.coverage)
    };
    let uncached = shape(run(repo.path()));
    let cold = shape(tree_hugger::blast_radius(request(repo.path(), CachePolicy::Use(&cache))).unwrap());
    let before = tree_hugger::work_counters();
    let warm = shape(tree_hugger::blast_radius(request(repo.path(), CachePolicy::Use(&cache))).unwrap());
    let parsed = tree_hugger::work_counters().since(before).parser_constructions;
    let fallback = shape(tree_hugger::blast_radius(request(repo.path(), CachePolicy::Use(&unusable))).unwrap());
    assert_eq!(cold, uncached);
    assert_eq!(warm, uncached);
    assert_eq!(fallback, uncached);
    // Nextest runs each test in its own process, so the count is this
    // run's: every comparison side and package source is stored.
    assert_eq!(parsed, 0);
}

/// An aliased import is followed: the alias's uses are the declaration's
/// name-only dependents, found the same way with and without the cache.
#[test]
fn an_aliased_import_is_followed_to_its_uses() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/parse.rs", PARSE),
        ("src/alias.rs", "use crate::parse::parse as p;\n\npub fn aliased() {\n    p(\"y\");\n}\n"),
    ]);
    edit_parse_signature(&repo);
    let expected = [
        "Established src/parse.rs#run — Call parse@6:5",
        "NameOnly src/alias.rs#aliased — Call p@4:5",
    ];
    assert_eq!(dependents(&run(repo.path()), "parse"), expected);
    let db = TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    for _ in 0..2 {
        let report = tree_hugger::blast_radius(request(repo.path(), CachePolicy::Use(&cache))).unwrap();
        assert_eq!(dependents(&report, "parse"), expected);
    }
}
