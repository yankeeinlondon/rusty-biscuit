//! `tree_hugger::change::compare_changes` over scratch repositories: which
//! declarations are added, removed and modified, their classes and sides,
//! rename hints, moves, file-level changes, unanalyzable sides, and the
//! cache equivalence of a comparison.

use std::path::Path;

use tempfile::TempDir;
use tree_hugger::cache::SymbolCache;
use tree_hugger::change::{
    CachePolicy, ChangeClass, ChangeKind, ChangeReport, ChangeRequest, ChangeSideKind, compare_changes,
};
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::scanner::SourceSelection;

const MAIN: &str = "refs/heads/main";

struct Repo {
    dir: TempDir,
}

impl Repo {
    fn committed(files: &[(&str, &str)]) -> Self {
        Self::committed_with_config(files, "")
    }

    /// Like [`Repo::committed`], with `config` appended to `.git/config`
    /// before anything is staged, so it also governs the committed blobs.
    fn committed_with_config(files: &[(&str, &str)], config: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head(MAIN);
        git2::Repository::init_opts(dir.path(), &opts).unwrap();
        let repo = Self { dir };
        configure(&repo, config);
        for (path, contents) in files {
            repo.write(path, contents);
            repo.stage(path);
        }
        let git = git2::Repository::open(repo.path()).unwrap();
        let signature = git2::Signature::now("compare fixture", "fixture@example.com").unwrap();
        let tree = git.find_tree(git.index().unwrap().write_tree().unwrap()).unwrap();
        git.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, contents: &str) {
        let full = self.path().join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }

    fn stage(&self, relative: &str) {
        let git = git2::Repository::open(self.path()).unwrap();
        let mut index = git.index().unwrap();
        index.add_path(Path::new(relative)).unwrap();
        index.write().unwrap();
    }

    fn compare_with(&self, cache: CachePolicy<'_>, include_formatting: bool, include_locals: bool) -> ChangeReport {
        compare_changes(ChangeRequest {
            start: self.path(),
            base: ChangedBase::Omitted,
            selection: SourceSelection { root: self.path().to_path_buf(), ..SourceSelection::default() },
            cache,
            include_formatting,
            include_locals,
            scope: None,
        })
        .unwrap()
    }

    fn compare(&self) -> ChangeReport {
        self.compare_with(CachePolicy::Disabled, false, false)
    }

    /// A comparison whose file filter is `inputs`.
    fn compare_selecting(&self, inputs: &[&str]) -> ChangeReport {
        compare_changes(ChangeRequest {
            start: self.path(),
            base: ChangedBase::Omitted,
            selection: SourceSelection {
                root: self.path().to_path_buf(),
                inputs: inputs.iter().map(|input| input.to_string()).collect(),
                ..SourceSelection::default()
            },
            cache: CachePolicy::Disabled,
            include_formatting: false,
            include_locals: false,
            scope: None,
        })
        .unwrap()
    }
}

/// `(base, current)` of every exact move, relative to the repository.
fn moves(report: &ChangeReport) -> Vec<(String, String)> {
    let relative = |path: &Option<std::path::PathBuf>| {
        tree_hugger::portable_relative(path.as_deref().expect("a move has both paths"), &report.root)
    };
    report
        .files
        .iter()
        .filter_map(|file| file.file_level.as_ref())
        .filter(|level| level.moved)
        .map(|level| (relative(&level.base_path), relative(&level.current_path)))
        .collect()
}

/// `(kind, name, classes)` of every symbol change, in report order.
fn summary(report: &ChangeReport) -> Vec<(ChangeKind, String, Vec<ChangeClass>)> {
    report.changes().map(|change| (change.kind, change.name.clone(), change.classes.clone())).collect()
}

fn modified(name: &str, classes: &[ChangeClass]) -> (ChangeKind, String, Vec<ChangeClass>) {
    (ChangeKind::Modified, name.to_string(), classes.to_vec())
}

fn added(name: &str) -> (ChangeKind, String, Vec<ChangeClass>) {
    (ChangeKind::Added, name.to_string(), Vec::new())
}

fn removed(name: &str) -> (ChangeKind, String, Vec<ChangeClass>) {
    (ChangeKind::Removed, name.to_string(), Vec::new())
}

const POINT: &str = "\
use std::fmt;

/// A point.
pub struct Point {
    pub x: f64,
}

impl fmt::Display for Point {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, \"{}\", self.x)
    }
}

impl Point {
    pub fn norm(&self) -> f64 {
        self.x.abs()
    }

    pub fn scale(&self, by: f64) -> Point {
        Point { x: self.x * by }
    }
}
";

#[test]
fn a_method_only_edit_reports_the_method_with_both_sides() {
    let repo = Repo::committed(&[("point.rs", POINT)]);
    repo.write("point.rs", &POINT.replace("self.x * by", "self.x * by * 2.0"));
    let report = repo.compare();
    assert_eq!(summary(&report), [modified("scale", &[ChangeClass::Body])]);
    let change = report.changes().next().unwrap();
    let (base, current) = (change.base.as_ref().unwrap(), change.current.as_ref().unwrap());
    assert_eq!(base.id, current.id, "same path and key, same ID");
    assert_eq!(current.span.start.line, 19);
    assert_eq!(change.record.as_ref().unwrap().identity.name, "scale");
    assert!(report.errors.is_empty());
    assert_eq!(report.base.commit_id.as_deref().map(str::len), Some(40));
}

#[test]
fn inserting_a_same_named_impl_member_is_one_addition() {
    let repo = Repo::committed(&[("point.rs", POINT)]);
    // `Debug::fmt` inserted before `Display::fmt` renumbers its ordinal; the
    // written trait keeps the pairing.
    let debug = "impl fmt::Debug for Point {\n    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {\n        write!(f, \"P\")\n    }\n}\n\n";
    repo.write("point.rs", &POINT.replace("impl fmt::Display", &format!("{debug}impl fmt::Display")));
    assert_eq!(summary(&repo.compare()), [added("fmt")]);
}

#[test]
fn a_conditional_twin_is_one_addition() {
    let base = "#[cfg(unix)]\nfn sep() -> char { '/' }\n";
    let repo = Repo::committed(&[("sep.rs", base)]);
    repo.write("sep.rs", &format!("{base}#[cfg(windows)]\nfn sep() -> char {{ '\\\\' }}\n"));
    assert_eq!(summary(&repo.compare()), [added("sep")]);
}

#[test]
fn signature_body_and_docs_classes_combine_in_order() {
    let base = "/// Adds.\npub fn add(a: u32) -> u32 { a + 1 }\n\n/// Doc.\npub fn doc() {}\n";
    let repo = Repo::committed(&[("lib.rs", base)]);
    repo.write("lib.rs", "/// Adds two.\npub fn add(a: u32, b: u32) -> u32 { a + b }\n\n/// Docs only.\npub fn doc() {}\n");
    assert_eq!(
        summary(&repo.compare()),
        [
            modified("add", &[ChangeClass::Signature, ChangeClass::Body, ChangeClass::Docs]),
            modified("doc", &[ChangeClass::Docs]),
        ]
    );
}

#[test]
fn formatting_only_edits_are_reported_only_when_asked() {
    let repo = Repo::committed(&[("lib.rs", "pub fn f() -> u32 { 1 }\n")]);
    repo.write("lib.rs", "pub fn f() -> u32 {\n    // one\n    1\n}\n");
    assert!(summary(&repo.compare()).is_empty());
    let report = repo.compare_with(CachePolicy::Disabled, true, false);
    assert_eq!(summary(&report), [modified("f", &[ChangeClass::Formatting])]);
}

#[test]
fn member_insertion_and_reordering_leave_containers_unchanged() {
    let base = "pub struct S {\n    a: u8,\n    b: u8,\n}\n\npub enum E {\n    A,\n    B(u8),\n}\n";
    let repo = Repo::committed(&[("lib.rs", base)]);
    repo.write("lib.rs", "pub struct S {\n    b: u8,\n    a: u8,\n    c: u8,\n}\n\npub enum E {\n    A,\n    B(u16),\n}\n");
    assert_eq!(
        summary(&repo.compare()),
        [added("c"), modified("B", &[ChangeClass::Signature])],
        "only the new field and the variant payload change; S and E do not"
    );
}

#[test]
fn several_classes_and_nested_declarations_change_independently() {
    let base = "class A:\n    def one(self):\n        return 1\n\nclass B:\n    def two(self):\n        def inner():\n            return 2\n        return inner()\n";
    let repo = Repo::committed(&[("mod.py", base)]);
    repo.write("mod.py", &base.replace("return 2", "return 3"));
    assert_eq!(summary(&repo.compare()), [modified("two", &[ChangeClass::Body])]);
    let with_locals = repo.compare_with(CachePolicy::Disabled, false, true);
    assert_eq!(
        summary(&with_locals),
        [modified("two", &[ChangeClass::Body]), modified("inner", &[ChangeClass::Body])],
        "the nested function is compared too, and its owner keeps its own classification"
    );
}

#[test]
fn a_rename_in_place_is_a_removal_and_an_addition_that_name_each_other() {
    let repo = Repo::committed(&[("lib.rs", "pub fn old_name(x: u32) -> u32 { x * 7 + 1 }\n")]);
    repo.write("lib.rs", "pub fn new_name(x: u32) -> u32 { x * 7 + 1 }\n");
    let report = repo.compare();
    // Equal positions order by change kind: the addition first.
    assert_eq!(summary(&report), [added("new_name"), removed("old_name")]);
    let changes: Vec<_> = report.changes().collect();
    let (new, old) = (changes[0], changes[1]);
    assert_eq!(old.likely_rename.as_ref(), Some(&new.current.as_ref().unwrap().id));
    assert_eq!(new.likely_rename.as_ref(), Some(&old.base.as_ref().unwrap().id));
    assert_eq!(old.record.as_ref().unwrap().identity.name, "old_name", "a removal carries its base record");
}

#[test]
fn import_changes_are_one_file_level_entry() {
    let repo = Repo::committed(&[("lib.rs", "use std::fmt;\n\npub fn f() {}\n")]);
    repo.write("lib.rs", "use std::fmt;\nuse std::io;\n\npub fn f() {}\n");
    let report = repo.compare();
    assert!(summary(&report).is_empty());
    let file_level = report.files[0].file_level.as_ref().expect("a file-level change");
    assert!(!file_level.moved);
    assert_eq!(file_level.current_ranges.len(), 1);
    assert_eq!(file_level.current_ranges[0].start.line, 2);
}

#[test]
fn moves_are_exact_edited_or_ambiguous() {
    let repo = Repo::committed(&[("a.rs", "fn a() {}\n"), ("b.rs", "fn b() {}\n"), ("c.rs", "fn c() {}\n")]);
    // Exact: a.rs → moved/a.rs.
    std::fs::remove_file(repo.path().join("a.rs")).unwrap();
    repo.write("moved/a.rs", "fn a() {}\n");
    // Edited: b.rs → moved/b.rs with a new body.
    std::fs::remove_file(repo.path().join("b.rs")).unwrap();
    repo.write("moved/b.rs", "fn b() { let _ = 1; }\n");
    // Ambiguous: c.rs's bytes appear at two new paths.
    std::fs::remove_file(repo.path().join("c.rs")).unwrap();
    repo.write("one/c.rs", "fn c() {}\n");
    repo.write("two/c.rs", "fn c() {}\n");

    let report = repo.compare();
    let moves: Vec<_> = report.files.iter().filter_map(|file| file.file_level.as_ref()).filter(|level| level.moved).collect();
    assert_eq!(moves.len(), 1, "only the exact, unique move pairs");
    assert!(moves[0].base_path.as_ref().unwrap().ends_with("a.rs"));
    assert!(moves[0].current_path.as_ref().unwrap().ends_with("moved/a.rs"));
    let mut names = summary(&report);
    names.sort();
    assert_eq!(names, [added("b"), added("c"), added("c"), removed("b"), removed("c")]);
}

/// Moves are paired before the file filter applies, so a filter naming
/// either path keeps the exact move whole, and one naming neither drops it
/// along with every other unselected source (and its errors).
#[test]
fn a_file_filter_naming_either_side_of_an_exact_move_keeps_the_move() {
    let repo = Repo::committed(&[("src/old.rs", "pub fn kept() {}\n"), ("src/other.rs", "fn other() {}\n")]);
    std::fs::remove_file(repo.path().join("src/old.rs")).unwrap();
    repo.write("src/new.rs", "pub fn kept() {}\n");
    repo.write("src/other.rs", "fn other( {}\n");
    let exact = [("src/old.rs".to_string(), "src/new.rs".to_string())];

    let unfiltered = repo.compare();
    assert_eq!(moves(&unfiltered), exact);
    assert_eq!(unfiltered.errors.len(), 1, "the unfiltered run reads the broken file");
    for side in ["src/new.rs", "src/old.rs"] {
        let report = repo.compare_selecting(&[side]);
        assert_eq!(moves(&report), exact, "filter {side}");
        assert_eq!(summary(&report), [], "filter {side}: no declaration of an exact move changed");
        assert!(report.errors.is_empty(), "filter {side}: {:?}", report.errors);
    }
    let neither = repo.compare_selecting(&["src/elsewhere.rs"]);
    assert!(neither.files.is_empty() && neither.errors.is_empty(), "{:?}", neither.files);
}

/// An edited move is still a removal and an addition, each kept or dropped
/// by its own path.
#[test]
fn a_file_filter_splits_an_edited_move_by_path() {
    let repo = Repo::committed(&[("src/old.rs", "pub fn kept() {}\n")]);
    std::fs::remove_file(repo.path().join("src/old.rs")).unwrap();
    repo.write("src/new.rs", "pub fn kept() { let _ = 1; }\n");
    assert_eq!(summary(&repo.compare_selecting(&["src/new.rs"])), [added("kept")]);
    assert_eq!(summary(&repo.compare_selecting(&["src/old.rs"])), [removed("kept")]);
}

/// Appends `section` to the repository's `.git/config`.
fn configure(repo: &Repo, section: &str) {
    let config = repo.path().join(".git/config");
    let mut text = std::fs::read_to_string(&config).unwrap();
    text.push_str(section);
    std::fs::write(config, text).unwrap();
}

const MULTILINE: &str = "pub fn text() -> &'static str {\n    \"a\n b\"\n}\n";

/// An unedited move in a checkout whose line endings Git converts (by the
/// `eol` attribute or by `core.autocrlf`) is still one exact move: the
/// added bytes are paired in the form Git would store, while the report
/// keeps the raw on-disk bytes.
#[test]
fn an_unedited_move_in_a_converting_checkout_is_one_exact_move() {
    let crlf = MULTILINE.replace('\n', "\r\n");
    let exact = [("src/old.rs".to_string(), "src/new.rs".to_string())];
    for conversion in ["attribute", "autocrlf"] {
        let repo = Repo::committed(&[("src/old.rs", MULTILINE)]);
        match conversion {
            "attribute" => repo.write(".gitattributes", "*.rs text eol=crlf\n"),
            _ => configure(&repo, "[core]\n\tautocrlf = true\n"),
        }
        std::fs::remove_file(repo.path().join("src/old.rs")).unwrap();
        repo.write("src/new.rs", &crlf);
        let database = TempDir::new().unwrap();
        let cache = SymbolCache::open(database.path().join("tree-hugger.db"));
        for (label, report) in [
            ("uncached", repo.compare()),
            ("cached", repo.compare_with(CachePolicy::Use(&cache), false, false)),
            ("new path", repo.compare_selecting(&["src/new.rs"])),
            ("old path", repo.compare_selecting(&["src/old.rs"])),
        ] {
            assert_eq!(moves(&report), exact, "{conversion} {label}");
            assert_eq!(summary(&report), [], "{conversion} {label}");
            assert!(report.errors.is_empty(), "{conversion} {label}: {:?}", report.errors);
            let current = report.files[0].current_source.as_ref().expect("the move's current bytes");
            assert_eq!(current.source(), crlf, "{conversion} {label}: the raw bytes are kept");
        }
    }
}

/// With no conversion for the path (`-text`, or none configured), a CRLF
/// blob moved byte for byte is still one move.
#[test]
fn a_raw_crlf_move_without_conversion_is_one_exact_move() {
    let crlf = MULTILINE.replace('\n', "\r\n");
    for attributes in [Some("*.rs -text\n"), None] {
        // A host-wide `core.autocrlf` (Git for Windows sets it) would store
        // the CRLF blob as LF, so the fixture pins conversion off.
        let repo = Repo::committed_with_config(&[("src/old.rs", &crlf)], "[core]\n\tautocrlf = false\n");
        if let Some(attributes) = attributes {
            repo.write(".gitattributes", attributes);
        }
        std::fs::remove_file(repo.path().join("src/old.rs")).unwrap();
        repo.write("src/new.rs", &crlf);
        let report = repo.compare();
        assert_eq!(moves(&report), [("src/old.rs".to_string(), "src/new.rs".to_string())], "{attributes:?}");
        assert_eq!(summary(&report), [], "{attributes:?}");
        assert!(report.errors.is_empty(), "{attributes:?}: {:?}", report.errors);
    }
}

/// A byte-identical move of a file with a recovered syntax error is no
/// move: each side is unanalyzable, under either file filter, cached or
/// not, and when the move is only exact after line-ending conversion.
#[test]
fn a_moved_file_with_a_syntax_error_is_an_error_on_both_sides() {
    let broken = "pub fn f(\n";
    let sides = |report: &ChangeReport| -> Vec<(ChangeSideKind, String)> {
        report
            .errors
            .iter()
            .map(|error| (error.side, tree_hugger::portable_relative(&error.path, &report.root)))
            .collect()
    };
    // In path order.
    let expected = [(ChangeSideKind::Current, "src/new.rs".to_string()), (ChangeSideKind::Base, "src/old.rs".to_string())];
    for crlf in [false, true] {
        let repo = Repo::committed(&[("src/old.rs", broken)]);
        if crlf {
            configure(&repo, "[core]\n\tautocrlf = true\n");
        }
        std::fs::remove_file(repo.path().join("src/old.rs")).unwrap();
        repo.write("src/new.rs", &if crlf { broken.replace('\n', "\r\n") } else { broken.to_string() });
        let database = TempDir::new().unwrap();
        let cache = SymbolCache::open(database.path().join("tree-hugger.db"));
        for (label, report) in [
            ("uncached", repo.compare()),
            ("cached", repo.compare_with(CachePolicy::Use(&cache), false, false)),
            ("new path", repo.compare_selecting(&["src/new.rs"])),
        ] {
            assert!(report.files.is_empty(), "crlf {crlf} {label}: {:?}", report.files);
            assert_eq!(sides(&report), expected, "crlf {crlf} {label}");
        }
    }
}

#[test]
fn a_staged_edit_restored_on_disk_has_no_change() {
    let repo = Repo::committed(&[("lib.rs", "fn f() {}\n")]);
    repo.write("lib.rs", "fn f() {}\nfn g() {}\n");
    repo.stage("lib.rs");
    repo.write("lib.rs", "fn f() {}\n");
    let report = repo.compare();
    assert!(report.files.is_empty(), "{:?}", report.files);
    assert!(report.errors.is_empty());
}

#[test]
fn a_recovered_parse_error_is_a_side_error_without_invented_changes() {
    let repo = Repo::committed(&[("bad.rs", "fn one() {}\nfn two() {}\n"), ("good.rs", "fn good() {}\n")]);
    repo.write("bad.rs", "fn one() {}\nfn two( {}\n");
    repo.write("good.rs", "fn good() {}\nfn better() {}\n");
    let report = repo.compare();
    assert_eq!(summary(&report), [added("better")], "nothing is reported for the unparsable file");
    assert_eq!(report.errors.len(), 1);
    assert_eq!(report.errors[0].side, ChangeSideKind::Current);
    assert!(report.errors[0].path.ends_with("bad.rs"));
}

#[test]
fn a_cached_comparison_equals_an_uncached_one_cold_and_warm() {
    let repo = Repo::committed(&[("point.rs", POINT)]);
    repo.write("point.rs", &POINT.replace("self.x * by", "self.x * by * 2.0").replace("pub x: f64", "pub x: f32"));
    let database = TempDir::new().unwrap();
    let cache = SymbolCache::open(database.path().join("tree-hugger.db"));
    let uncached = summary(&repo.compare());
    let cold = summary(&repo.compare_with(CachePolicy::Use(&cache), false, false));
    let warm = summary(&repo.compare_with(CachePolicy::Use(&cache), false, false));
    assert_eq!(uncached, [modified("x", &[ChangeClass::Signature]), modified("scale", &[ChangeClass::Body])]);
    assert_eq!(cold, uncached);
    assert_eq!(warm, uncached);
}
