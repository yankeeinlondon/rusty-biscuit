//! Manifest dependency decisions when a dependency-bearing region, or the
//! whole manifest, cannot be read.
//!
//! Every cell commits two revisions of one workspace and compares them in
//! both directions, so the unreadable side is the new side once and the old
//! side once. A declaration the unreadable side cannot rule out is neither
//! `added` nor `removed`; every readable declaration still compares, and the
//! unreadable side carries a Cargo `structured_comparison_unavailable` limit.

use std::collections::BTreeSet;

use change_detection::Comparison;
use change_detection::report::{
    Analysis, DependencyChange, DiagnosticCode, FileAnalysis, LimitCode, ManifestChangeKind, Origin, Report, Side, SideOrBoth, SourceClass,
};

use crate::common::{Repo, assert_schema_valid};

const ROOT: &str = r#"[workspace]
members = ["app", "engine"]
resolver = "2"

[workspace.dependencies]
serde = "1"
"#;

const APP: &str = r#"[package]
name = "app"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { workspace = true }
regex = "1"
engine = { path = "../engine" }

[dev-dependencies]
tempfile = "3"

[build-dependencies]
cc = "1"

[target.'cfg(unix)'.dependencies]
libc = "0.2"

[target.'cfg(unix)'.dev-dependencies]
nix = "0.1"

[target.'cfg(unix)'.build-dependencies]
pkg = "1"

[target.'cfg(windows)'.dependencies]
winapi = "0.3"
"#;

const ENGINE: &str = "[package]\nname = \"engine\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const APP_ALIASES: [&str; 9] = ["serde", "regex", "engine", "tempfile", "cc", "libc", "nix", "pkg", "winapi"];

type Swaps = &'static [(&'static str, &'static str)];

/// One file's content on a revision: the control with `(find, replace)`
/// swaps (an empty `find` prepends, `*` replaces everything), raw bytes, or
/// deleted.
enum Content {
    Swaps(Swaps),
    Bytes(fn() -> Vec<u8>),
    Deleted,
}

const SAME: Content = Content::Swaps(&[]);

fn control(path: &str) -> &'static str {
    match path {
        "Cargo.toml" => ROOT,
        "app/Cargo.toml" => APP,
        "engine/Cargo.toml" => ENGINE,
        other => panic!("no control for {other}"),
    }
}

fn swapped(path: &str, swaps: &[(&str, &str)]) -> String {
    let mut text = control(path).to_owned();
    for (find, replace) in swaps {
        text = match *find {
            "" => format!("{replace}{text}"),
            "*" => (*replace).to_owned(),
            find => {
                assert!(text.contains(find), "{path} no longer contains {find:?}");
                text.replacen(find, replace, 1)
            }
        };
    }
    text
}

/// The two committed revisions of one cell; a file a revision does not name
/// keeps its control content.
struct Pair {
    repo: Repo,
    readable: String,
    unreadable: String,
}

fn commit(repo: &Repo, files: &[(&str, &Content)], message: &str) -> String {
    for path in ["Cargo.toml", "app/Cargo.toml", "engine/Cargo.toml"] {
        let content = files.iter().find(|(edited, _)| *edited == path).map_or(&SAME, |(_, content)| *content);
        let target = repo.root.join(path);
        match content {
            Content::Swaps(swaps) => repo.write(path, &swapped(path, swaps)),
            Content::Bytes(bytes) => std::fs::write(&target, bytes()).expect("write bytes"),
            Content::Deleted => {
                if target.exists() {
                    std::fs::remove_file(&target).expect("delete");
                }
            }
        }
    }
    repo.write("app/src/lib.rs", "pub fn app() {}\n");
    repo.write("engine/src/lib.rs", "pub fn engine() {}\n");
    repo.commit_all(message)
}

impl Pair {
    fn new(readable: &[(&str, &Content)], unreadable: &[(&str, &Content)]) -> Self {
        let repo = Repo::new();
        let readable = commit(&repo, readable, "readable");
        let unreadable = commit(&repo, unreadable, "unreadable");
        Self { repo, readable, unreadable }
    }

    /// The report with the unreadable revision on `side`.
    fn report(&self, side: Side) -> (Report, String) {
        let (base, head) = match side {
            Side::New => (&self.readable, &self.unreadable),
            Side::Old => (&self.unreadable, &self.readable),
        };
        let report = self.repo.analyze(Comparison::Commits {
            base: base.clone(),
            head: head.clone(),
        });
        let json = assert_schema_valid(&report).to_string();
        (report, json)
    }
}

fn utf8(path: &Option<change_detection::report::GitPath>) -> Option<&str> {
    path.as_ref().and_then(|path| path.as_utf8())
}

/// `(manifest, alias, change)` for every manifest dependency record.
fn records(report: &Report) -> BTreeSet<(String, String, ManifestChangeKind)> {
    report
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Manifest(record) => {
                let manifest = utf8(&record.new_manifest).or(utf8(&record.old_manifest)).expect("a manifest");
                Some((manifest.to_owned(), record.alias.clone(), record.change))
            }
            DependencyChange::Lock(_) => None,
        })
        .collect()
}

fn side_of(side: Side) -> SideOrBoth {
    match side {
        Side::Old => SideOrBoth::Old,
        Side::New => SideOrBoth::New,
    }
}

/// The Cargo `structured_comparison_unavailable` limits on `path`, as
/// whether each is located, on `side`.
fn region_limits(report: &Report, path: &str, side: Side) -> Vec<bool> {
    report
        .limits
        .iter()
        .filter(|limit| {
            limit.code == LimitCode::StructuredComparisonUnavailable
                && limit.analysis == Analysis::Cargo
                && utf8(&limit.path) == Some(path)
                && limit.side == Some(side_of(side))
        })
        .map(|limit| limit.location.is_some())
        .collect()
}

/// One unreadable cell, checked with the unreadable revision on each side:
/// exactly the `modified` records (by `(manifest, alias)`), no record for a
/// withheld alias, and a Cargo limit on `invalid` on the unreadable side
/// only, located when `located`.
fn unreadable_cell(
    readable: &[(&str, &Content)],
    unreadable: &[(&str, &Content)],
    invalid: &str,
    located: bool,
    modified: &[(&str, &str)],
) {
    let pair = Pair::new(readable, unreadable);
    let expected: BTreeSet<_> =
        modified.iter().map(|(manifest, alias)| (manifest.to_string(), alias.to_string(), ManifestChangeKind::Modified)).collect();
    for side in [Side::New, Side::Old] {
        let (report, json) = pair.report(side);
        assert_eq!(records(&report), expected, "unreadable on {side:?}: {json}");
        assert_eq!(region_limits(&report, invalid, side), vec![located], "unreadable on {side:?}: {json}");
        let other = match side {
            Side::New => Side::Old,
            Side::Old => Side::New,
        };
        assert!(region_limits(&report, invalid, other).is_empty(), "unreadable on {side:?}: {json}");
        if located {
            // A region limit does not demote the manifest's structured TOML
            // comparison, and the configuration analyzer still reports it.
            let row = report.files.iter().find(|row| utf8(&row.new_path) == Some(invalid)).expect("the row is kept");
            assert_eq!(row.analysis, FileAnalysis::Toml, "{json}");
            let config = report.config_changes.iter().any(|change| utf8(&change.new_path) == Some(invalid));
            assert!(config, "the configuration changes are kept: {json}");
        }
    }
}

/// A control cell: exactly `expected` with the edited revision as the new
/// side, and each `added`/`removed` flipped with it as the old side.
fn control_cell(readable: &[(&str, &Content)], edited: &[(&str, &Content)], expected: &[(&str, &str, ManifestChangeKind)]) {
    let pair = Pair::new(readable, edited);
    for side in [Side::New, Side::Old] {
        let (report, json) = pair.report(side);
        let expected: BTreeSet<_> = expected
            .iter()
            .map(|(manifest, alias, change)| {
                let change = match (side, change) {
                    (Side::Old, ManifestChangeKind::Added) => ManifestChangeKind::Removed,
                    (Side::Old, ManifestChangeKind::Removed) => ManifestChangeKind::Added,
                    (_, change) => *change,
                };
                (manifest.to_string(), alias.to_string(), change)
            })
            .collect();
        assert_eq!(records(&report), expected, "edited on {side:?}: {json}");
        assert!(
            !report.limits.iter().any(|limit| limit.code == LimitCode::StructuredComparisonUnavailable && limit.analysis == Analysis::Cargo),
            "{json}"
        );
    }
}

const APP_PATH: &str = "app/Cargo.toml";
const NORMAL: &str = "[dependencies]\nserde = { workspace = true }\nregex = \"1\"\nengine = { path = \"../engine\" }\n";
const DEV: &str = "[dev-dependencies]\ntempfile = \"3\"\n";
const BUILD: &str = "[build-dependencies]\ncc = \"1\"\n";
const UNIX: &str = "[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n";
const UNIX_DEV: &str = "[target.'cfg(unix)'.dev-dependencies]\nnix = \"0.1\"\n";
const UNIX_BUILD: &str = "[target.'cfg(unix)'.build-dependencies]\npkg = \"1\"\n";
const WINDOWS: &str = "[target.'cfg(windows)'.dependencies]\nwinapi = \"0.3\"\n";
const BUMP_TEMPFILE: (&str, &str) = ("tempfile = \"3\"", "tempfile = \"4\"");
const BUMP_REGEX: (&str, &str) = ("regex = \"1\"", "regex = \"2\"");
const BUMP_NIX: (&str, &str) = ("nix = \"0.1\"", "nix = \"0.2\"");
const BUMP_LIBC: (&str, &str) = ("libc = \"0.2\"", "libc = \"0.3\"");
const BUMP_WINAPI: (&str, &str) = ("winapi = \"0.3\"", "winapi = \"0.4\"");
const BUMP_DEFINITION: (&str, &str) = ("serde = \"1\"", "serde = \"1.0.1\"");

/// One `#[test]` per unreadable region: `readable` and `unreadable` are the
/// app manifest's swaps on each revision (`base` applies to both).
macro_rules! unreadable_regions {
    ($($name:ident: [$($base:expr),*] => [$($edit:expr),*], modified [$($alias:literal),*];)*) => {
        $(
            #[test]
            fn $name() {
                const BASE: &[(&str, &str)] = &[$($base),*];
                const EDIT: &[(&str, &str)] = &[$($base,)* $($edit),*];
                let modified: &[(&str, &str)] = &[$((APP_PATH, $alias)),*];
                unreadable_cell(&[(APP_PATH, &Content::Swaps(BASE))], &[(APP_PATH, &Content::Swaps(EDIT))], APP_PATH, true, modified);
            }
        )*
    };
}

unreadable_regions! {
    // The shared table validator's invalid shapes, on the normal table. A
    // root-level key must precede every table header, so the table moves
    // to the top.
    normal_table_integer: [] => [(NORMAL, ""), ("", "dependencies = 123\n"), BUMP_TEMPFILE], modified ["tempfile"];
    normal_table_boolean: [] => [(NORMAL, ""), ("", "dependencies = true\n"), BUMP_TEMPFILE], modified ["tempfile"];
    normal_table_float: [] => [(NORMAL, ""), ("", "dependencies = 1.5\n"), BUMP_TEMPFILE], modified ["tempfile"];
    normal_table_date: [] => [(NORMAL, ""), ("", "dependencies = 1979-05-27\n"), BUMP_TEMPFILE], modified ["tempfile"];
    normal_table_empty_string: [] => [(NORMAL, ""), ("", "dependencies = \"\"\n"), BUMP_TEMPFILE], modified ["tempfile"];
    normal_table_empty_array: [] => [(NORMAL, ""), ("", "dependencies = []\n"), BUMP_TEMPFILE], modified ["tempfile"];
    // Each other package table, in both spellings; an unreadable table
    // hides only its own declarations.
    dev_table_integer: [] => [(DEV, ""), ("", "dev-dependencies = 123\n"), BUMP_REGEX], modified ["regex"];
    dev_table_array: [] => [(DEV, ""), ("", "dev-dependencies = [\"tempfile\"]\n"), BUMP_REGEX], modified ["regex"];
    dev_underscore_table_integer: [("[dev-dependencies]", "[dev_dependencies]")] => [("[dev_dependencies]\ntempfile = \"3\"\n", ""), ("", "dev_dependencies = 123\n"), BUMP_REGEX], modified ["regex"];
    build_table_integer: [] => [(BUILD, ""), ("", "build-dependencies = 123\n"), BUMP_REGEX], modified ["regex"];
    build_table_string: [] => [(BUILD, ""), ("", "build-dependencies = \"cc\"\n"), BUMP_REGEX], modified ["regex"];
    build_underscore_table_integer: [("[build-dependencies]", "[build_dependencies]")] => [("[build_dependencies]\ncc = \"1\"\n", ""), ("", "build_dependencies = 123\n"), BUMP_REGEX], modified ["regex"];
    // Target-conditioned tables: the same condition's other tables and
    // other conditions stay readable.
    target_normal_table_integer: [] => [(UNIX, "[target.'cfg(unix)']\ndependencies = 123\n"), BUMP_NIX, BUMP_WINAPI], modified ["nix", "winapi"];
    target_dev_table_integer: [] => [(UNIX_DEV, "[target.'cfg(unix)']\ndev-dependencies = 123\n"), BUMP_LIBC], modified ["libc"];
    target_dev_underscore_table_integer: [("[target.'cfg(unix)'.dev-dependencies]", "[target.'cfg(unix)'.dev_dependencies]")] => [("[target.'cfg(unix)'.dev_dependencies]\nnix = \"0.1\"\n", "[target.'cfg(unix)']\ndev_dependencies = 123\n"), BUMP_LIBC], modified ["libc"];
    target_build_table_integer: [] => [(UNIX_BUILD, "[target.'cfg(unix)']\nbuild-dependencies = 123\n"), BUMP_LIBC], modified ["libc"];
    target_build_underscore_table_integer: [("[target.'cfg(unix)'.build-dependencies]", "[target.'cfg(unix)'.build_dependencies]")] => [("[target.'cfg(unix)'.build_dependencies]\npkg = \"1\"\n", "[target.'cfg(unix)']\nbuild_dependencies = 123\n"), BUMP_LIBC], modified ["libc"];
    // The enclosing `target` table hides every condition, never the
    // unconditioned tables.
    target_table_integer: [] => [(UNIX, ""), (UNIX_DEV, ""), (UNIX_BUILD, ""), (WINDOWS, ""), ("", "target = 123\n"), BUMP_REGEX], modified ["regex"];
    // One condition's table hides that condition only.
    target_condition_integer: [] => [(UNIX, "[target]\n\"cfg(unix)\" = 123\n"), (UNIX_DEV, ""), (UNIX_BUILD, ""), BUMP_WINAPI], modified ["winapi"];
}

/// The workspace's definitions are unknown, and its consumer keeps that
/// uncertainty as an inherited change rather than a known value.
fn unreadable_workspace(edit: Swaps) {
    unreadable_cell(&[], &[("Cargo.toml", &Content::Swaps(edit))], "Cargo.toml", true, &[(APP_PATH, "serde")]);
    let pair = Pair::new(&[], &[("Cargo.toml", &Content::Swaps(edit))]);
    for side in [Side::New, Side::Old] {
        let (report, json) = pair.report(side);
        let serde = report
            .dependency_changes
            .iter()
            .find_map(|change| match change {
                DependencyChange::Manifest(record) if record.alias == "serde" => Some(record),
                _ => None,
            })
            .expect("the consumer's change");
        let unreadable = match side {
            Side::New => serde.new.as_ref(),
            Side::Old => serde.old.as_ref(),
        };
        let unreadable = unreadable.expect("both sides declare serde");
        assert_eq!((unreadable.source_class, unreadable.requirement.as_deref()), (SourceClass::Unresolved, None), "{json}");
        assert!(
            report.limits.iter().any(|limit| limit.code == LimitCode::UnresolvedInheritance
                && utf8(&limit.path) == Some(APP_PATH)
                && limit.side == Some(side_of(side))),
            "{json}"
        );
    }
}

#[test]
fn workspace_dependencies_table_integer() {
    unreadable_workspace(&[("[workspace.dependencies]\nserde = \"1\"\n", ""), ("[workspace]\n", "[workspace]\ndependencies = 123\n")]);
}

#[test]
fn workspace_table_integer() {
    unreadable_workspace(&[("*", "workspace = 123\n")]);
}

/// A manifest that cannot be loaded at all: nothing it declared is ruled
/// out, and another manifest's valid change still compares.
fn unloadable_app(content: Content) {
    let bump = Content::Swaps(&[BUMP_DEFINITION]);
    unreadable_cell(&[], &[(APP_PATH, &content), ("Cargo.toml", &bump)], APP_PATH, false, &[("Cargo.toml", "serde")]);
}

#[test]
fn manifest_unfinished_declaration() {
    unloadable_app(Content::Swaps(&[("regex = \"1\"", "regex =")]));
}

#[test]
fn manifest_duplicate_table() {
    unloadable_app(Content::Swaps(&[(DEV, "[dev-dependencies]\ntempfile = \"3\"\n\n[dev-dependencies]\nother = \"1\"\n")]));
}

#[test]
fn manifest_trailing_invalid_content() {
    unloadable_app(Content::Swaps(&[(WINDOWS, "[target.'cfg(windows)'.dependencies]\nwinapi = \"0.3\" ]]\n")]));
}

#[test]
fn manifest_invalid_utf8() {
    unloadable_app(Content::Bytes(|| {
        let mut bytes = APP.as_bytes().to_vec();
        bytes.extend_from_slice(b"# \xff\xfe\n");
        bytes
    }));
}

#[test]
fn manifest_over_the_size_bound() {
    unloadable_app(Content::Bytes(|| {
        let mut bytes = APP.as_bytes().to_vec();
        bytes.push(b'#');
        bytes.resize(bytes.len() + 8 * 1024 * 1024, b'x');
        bytes.push(b'\n');
        bytes
    }));
}

/// A manifest whose worktree read fails: the capture is partial, and the
/// declarations it held are not reported as removed.
#[test]
fn manifest_read_failure_reports_no_removal() {
    use change_detection::testing::{CaptureHooks, analyze_with_hooks};

    let repo = Repo::new();
    commit(&repo, &[], "control");
    repo.write(APP_PATH, &swapped(APP_PATH, &[BUMP_REGEX]));
    let hooks = CaptureHooks {
        fail_reads: vec![APP_PATH.as_bytes().to_vec()],
        ..CaptureHooks::default()
    };
    let report = analyze_with_hooks(&change_detection::AnalysisRequest::new(&repo.root, Comparison::Worktree), &hooks);
    let json = assert_schema_valid(&report).to_string();
    assert_eq!(report.outcome, change_detection::report::Outcome::Partial, "{json}");
    assert!(records(&report).is_empty(), "{json}");
    assert_eq!(region_limits(&report, APP_PATH, Side::New), vec![false], "{json}");
    assert!(!report.diagnostics.iter().any(|diagnostic| diagnostic.code == DiagnosticCode::MemberMissing), "the member exists: {json}");
}

#[test]
fn control_valid_requirement_change_is_a_modification() {
    control_cell(&[], &[(APP_PATH, &Content::Swaps(&[BUMP_REGEX]))], &[(APP_PATH, "regex", ManifestChangeKind::Modified)]);
}

#[test]
fn control_absent_table_removes_its_declarations() {
    control_cell(&[], &[(APP_PATH, &Content::Swaps(&[(DEV, "")]))], &[(APP_PATH, "tempfile", ManifestChangeKind::Removed)]);
}

#[test]
fn control_explicit_empty_tables_remove_their_declarations() {
    control_cell(&[], &[(APP_PATH, &Content::Swaps(&[(DEV, "[dev-dependencies]\n")]))], &[(APP_PATH, "tempfile", ManifestChangeKind::Removed)]);
    control_cell(
        &[],
        &[(APP_PATH, &Content::Swaps(&[(BUILD, ""), ("", "build-dependencies = {}\n")]))],
        &[(APP_PATH, "cc", ManifestChangeKind::Removed)],
    );
}

#[test]
fn control_deleted_manifest_removes_every_declaration() {
    let removed: Vec<(&str, &str, ManifestChangeKind)> = APP_ALIASES.iter().map(|alias| (APP_PATH, *alias, ManifestChangeKind::Removed)).collect();
    control_cell(&[], &[(APP_PATH, &Content::Deleted)], &removed);
}

#[test]
fn control_absent_package_table_removes_package_declarations() {
    let removed: Vec<(&str, &str, ManifestChangeKind)> = APP_ALIASES.iter().map(|alias| (APP_PATH, *alias, ManifestChangeKind::Removed)).collect();
    control_cell(&[], &[(APP_PATH, &Content::Swaps(&[("[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n", "")]))], &removed);
}

#[test]
fn control_invalid_or_empty_package_table_keeps_readable_declarations() {
    const PACKAGE: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    // An invalid package table cannot be claimed by the workspace, so the
    // inherited `serde` loses its definition: a modification to unresolved
    // facts, never a removal.
    let cases: [(Swaps, &[&str]); 2] = [
        (&[(PACKAGE, ""), ("", "package = 1\n"), BUMP_TEMPFILE], &["serde", "tempfile"]),
        (&[(PACKAGE, "[package]\n"), BUMP_TEMPFILE], &["tempfile"]),
    ];
    for (edit, modified) in cases {
        let pair = Pair::new(&[], &[(APP_PATH, &Content::Swaps(edit))]);
        let expected: BTreeSet<_> =
            modified.iter().map(|alias| (APP_PATH.to_owned(), alias.to_string(), ManifestChangeKind::Modified)).collect();
        for side in [Side::New, Side::Old] {
            let (report, json) = pair.report(side);
            assert_eq!(records(&report), expected, "{edit:?} on {side:?}: {json}");
        }
    }
}

/// An invalid value inside a readable table keeps the declaration's
/// identity: a modification with unresolved facts.
#[test]
fn control_invalid_dependency_value_is_a_modification() {
    let pair = Pair::new(&[], &[(APP_PATH, &Content::Swaps(&[("regex = \"1\"", "regex = 123")]))]);
    for side in [Side::New, Side::Old] {
        let (report, json) = pair.report(side);
        let expected = BTreeSet::from([(APP_PATH.to_owned(), "regex".to_owned(), ManifestChangeKind::Modified)]);
        assert_eq!(records(&report), expected, "{json}");
    }
}

/// Relationships stay positive, side-local edges: an unreadable new-side
/// table removes the new side's edge and keeps the old side's.
#[test]
fn unreadable_table_keeps_old_side_relationships() {
    let repo = Repo::new();
    commit(&repo, &[], "control");
    repo.write(APP_PATH, &swapped(APP_PATH, &[(NORMAL, ""), ("", "dependencies = 123\n")]));
    repo.write("engine/src/lib.rs", "pub fn engine() { 1; }\n");
    let report = repo.analyze(Comparison::Worktree);
    let json = assert_schema_valid(&report).to_string();
    let sides: Vec<Side> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::CargoDeclared && rel.to.package.as_deref() == Some("app"))
        .map(|rel| rel.side)
        .collect();
    assert_eq!(sides, vec![Side::Old], "{json}");
    assert!(records(&report).is_empty(), "{json}");
}
