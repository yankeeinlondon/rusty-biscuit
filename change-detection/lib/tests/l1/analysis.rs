//! Analysis contracts through the public `analyze` API: Rust
//! declarations and tests, Cargo ownership and dependencies, test inputs and
//! documentation metadata.

use change_detection::report::{
    Analysis, DeclarationChangeKind, Declaration, DependencyChange, DiagnosticCode, EndpointType, FacetFlags, FileAnalysis,
    LimitCode, LineRange, LockChangeKind, LockSourceClass, ManifestChangeKind, Membership, Origin, Outcome, Owner, Relationship,
    Report, Role, Side, SideOrBoth, SourceClass, TargetKind, TestChangeKind, TestTarget, Tristate, UnassignedRegion,
};
use change_detection::{AnalysisRequest, Comparison, SideTestInputFacts, TestInputFacts, TestInputReference, TestReader};

use crate::common::{Repo, assert_schema_valid};

/// A repository with `base` committed, then `head` written over it and
/// committed. Paths mapped to `None` in `head` are deleted.
fn history(base: &[(&str, &str)], head: &[(&str, Option<&str>)]) -> (Repo, Comparison) {
    let repo = Repo::new();
    for (path, content) in base {
        repo.write(path, content);
    }
    let base = repo.commit_all("base");
    for (path, content) in head {
        match content {
            Some(content) => repo.write(path, content),
            None => std::fs::remove_file(repo.root.join(path)).expect("delete"),
        }
    }
    let head = repo.commit_all("head");
    (repo, Comparison::Commits { base, head })
}

/// The schema-validated report and its serialized JSON text.
fn analyzed(repo: &Repo, comparison: Comparison) -> (Report, String) {
    let report = repo.analyze(comparison);
    let json = assert_schema_valid(&report).to_string();
    (report, json)
}

fn utf8(path: &Option<change_detection::report::GitPath>) -> Option<&str> {
    path.as_ref().and_then(|path| path.as_utf8())
}

fn declaration<'a>(report: &'a Report, path: &str, name: &str) -> &'a Declaration {
    let found: Vec<&Declaration> = report
        .declarations
        .iter()
        .filter(|decl| decl.name == name && (utf8(&decl.new_path) == Some(path) || utf8(&decl.old_path) == Some(path)))
        .collect();
    assert_eq!(found.len(), 1, "{name} in {path}: {:#?}", report.declarations);
    found[0]
}

fn facets(body: bool, signature: bool, visibility: bool, attributes: bool, documentation: bool) -> Option<FacetFlags> {
    Some(FacetFlags {
        body: Some(body),
        signature: Some(signature),
        visibility: Some(visibility),
        attributes: Some(attributes),
        documentation: Some(documentation),
    })
}

fn has_limit(report: &Report, code: LimitCode, path: &str) -> bool {
    report.limits.iter().any(|limit| limit.code == code && utf8(&limit.path) == Some(path))
}

// ---------------------------------------------------------------------------
// Rust declarations and tests

const DEMO_MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const LIB_OLD: &str = r#"use std::fmt;

pub mod shared;

/// Adds one.
pub fn body(x: u32) -> u32 {
    x + 1
}

pub fn signature(x: u32) -> u32 {
    x
}

fn visibility() {}

#[inline]
fn attributes() {}

/// Old docs.
fn documentation() {}

fn spacing() -> u32 { 1 }

fn untouched() {}

pub struct Dup;

impl Dup {
    pub fn new() -> Self { Dup }
}

impl Dup {
    pub fn new() -> Self { Dup }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_body() {
        assert_eq!(body(1), 2);
    }
}
"#;

fn lib_new() -> String {
    LIB_OLD
        .replace("use std::fmt;\n", "use std::fmt;\nuse std::io;\n")
        .replace("x + 1", "x + 2")
        .replace("signature(x: u32) -> u32", "signature(x: u64) -> u64")
        .replace("fn visibility", "pub(crate) fn visibility")
        .replace("#[inline]", "#[inline(always)]")
        .replace("/// Old docs.", "/// New docs.")
        .replace("fn spacing() -> u32", "fn spacing()  ->  u32")
        .replace("Self { Dup }", "Self { Self }")
        .replace("assert_eq!(body(1), 2);\n    }\n", "assert_eq!(body(1), 3);\n    }\n\n    #[test]\n    fn added_test() {}\n")
}

const SHARED_OLD: &str = "pub fn helper() -> u32 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn shared_test() {}\n}\n";
const IT_OLD: &str = "#[path = \"../src/shared.rs\"]\nmod shared;\n\n#[test]\nfn integration() {\n    assert!(true);\n}\n";

fn rust_fixture() -> (Repo, Comparison) {
    let lib_new = lib_new();
    let shared_new = SHARED_OLD.replace("    1\n", "    2\n").replace("fn shared_test() {}", "fn shared_test() { let _ = 1; }");
    let it_new = IT_OLD.replace("assert!(true)", "assert!(!false)");
    history(
        &[("Cargo.toml", DEMO_MANIFEST), ("src/lib.rs", LIB_OLD), ("src/shared.rs", SHARED_OLD), ("tests/it.rs", IT_OLD)],
        &[("src/lib.rs", Some(&lib_new)), ("src/shared.rs", Some(&shared_new)), ("tests/it.rs", Some(&it_new))],
    )
}

#[test]
fn analysis_declaration_flags_ranges_and_duplicate_names() {
    let (repo, comparison) = rust_fixture();
    let (report, json) = analyzed(&repo, comparison);
    assert_eq!(report.outcome, change_detection::report::Outcome::Completed, "{json}");
    let lib = "src/lib.rs";

    let cases = [
        ("body", facets(true, false, false, false, false), false, false),
        ("signature", facets(false, true, false, false, false), false, true),
        ("visibility", facets(false, false, true, false, false), false, true),
        ("attributes", facets(false, false, false, true, false), false, false),
        ("documentation", facets(false, false, false, false, true), false, false),
        ("spacing", facets(false, false, false, false, false), true, false),
    ];
    for (name, flags, other, interface) in cases {
        let decl = declaration(&report, lib, name);
        assert_eq!(decl.change, DeclarationChangeKind::Modified, "{name}");
        assert_eq!(decl.facets, flags, "{name}");
        assert_eq!(decl.other_text_changed, Some(other), "{name}");
        assert_eq!(decl.possible_interface_change, Some(interface), "{name}");
        assert_eq!(decl.roles, vec![Role::Production], "{name}");
        let ranges = decl.changed_ranges.as_ref().expect("changed ranges");
        assert!(ranges.iter().any(|range| range.side == Side::Old) && ranges.iter().any(|range| range.side == Side::New), "{name}: {ranges:?}");
    }
    // The body edit is on line 7 of both sides' text (after the inserted
    // `use` line shifts the new side by one).
    assert_eq!(
        declaration(&report, lib, "body").changed_ranges,
        Some(vec![LineRange { side: Side::Old, start_line: 7, end_line: 7 }, LineRange { side: Side::New, start_line: 8, end_line: 8 }])
    );

    let untouched = declaration(&report, lib, "untouched");
    assert_eq!(untouched.change, DeclarationChangeKind::Unchanged);
    assert_eq!(untouched.facets, Some(FacetFlags { body: Some(false), ..facets(false, false, false, false, false).unwrap() }));
    assert_eq!((untouched.changed_ranges.as_ref(), untouched.possible_interface_change), (None, Some(false)));

    // Duplicate names never pair: two removals, two additions, one limit.
    let dups: Vec<DeclarationChangeKind> =
        report.declarations.iter().filter(|decl| decl.name == "Dup::new").map(|decl| decl.change).collect();
    assert_eq!(dups, vec![DeclarationChangeKind::Added, DeclarationChangeKind::Added, DeclarationChangeKind::Removed, DeclarationChangeKind::Removed]);
    let ambiguous: Vec<_> = report.limits.iter().filter(|limit| limit.code == LimitCode::AmbiguousDeclarationMatch).collect();
    assert_eq!(ambiguous.len(), 1, "{ambiguous:?}");
    assert_eq!(ambiguous[0].side, Some(SideOrBoth::Both));
    assert_eq!(ambiguous[0].origin.as_ref().and_then(|origin| origin.name.as_deref()), Some("Dup::new"));

    // The inserted `use` line belongs to no declaration and stays on the file.
    let row = report.files.iter().find(|row| utf8(&row.new_path) == Some(lib)).expect("lib row");
    assert_eq!(row.analysis, FileAnalysis::Rust);
    let unassigned = row.unassigned_ranges.as_ref().expect("unassigned ranges");
    assert!(
        unassigned.iter().any(|range| range.side == Side::New && range.start_line == 2 && range.end_line == 2
            && range.region == UnassignedRegion::OutsideDeclarations),
        "{unassigned:?}"
    );
    assert!(!json.contains("Old docs") && !json.contains("x + 2"), "no source text in the report");
}

#[test]
fn analysis_mixed_roles_and_test_identities_by_module_and_target() {
    let (repo, comparison) = rust_fixture();
    let (report, json) = analyzed(&repo, comparison);

    // `src/shared.rs` is both the lib's `shared` module and a module of the
    // `it` test target, so its production function has both roles.
    assert_eq!(declaration(&report, "src/shared.rs", "helper").roles, vec![Role::Production, Role::Test]);
    assert_eq!(declaration(&report, "src/lib.rs", "body").roles, vec![Role::Production]);
    assert_eq!(declaration(&report, "src/lib.rs", "tests").roles, vec![Role::Test]);
    assert_eq!(declaration(&report, "src/lib.rs", "tests::checks_body").roles, vec![Role::Test]);
    assert_eq!(declaration(&report, "tests/it.rs", "integration").roles, vec![Role::Test]);

    let target = |kind, name: &str| TestTarget { kind, name: name.to_owned() };
    type Row<'a> = (TestChangeKind, &'a str, Option<Vec<String>>, Vec<TestTarget>, Option<&'a str>);
    let tests: Vec<Row<'_>> = report
        .test_changes
        .iter()
        .map(|test| (test.change, test.name.as_str(), test.module_path.clone(), test.targets.clone(), test.package.as_deref()))
        .collect();
    let path = |segments: &[&str]| Some(segments.iter().map(|segment| segment.to_string()).collect::<Vec<_>>());
    assert_eq!(
        tests,
        vec![
            (TestChangeKind::Added, "added_test", path(&["tests"]), vec![target(TargetKind::Lib, "demo")], Some("demo")),
            (TestChangeKind::Modified, "checks_body", path(&["tests"]), vec![target(TargetKind::Lib, "demo")], Some("demo")),
            (
                TestChangeKind::Modified,
                "shared_test",
                path(&["shared", "tests"]),
                vec![target(TargetKind::Lib, "demo"), target(TargetKind::Test, "it")],
                Some("demo")
            ),
            (TestChangeKind::Modified, "integration", path(&[]), vec![target(TargetKind::Test, "it")], Some("demo")),
        ],
        "{json}"
    );
    let added = &report.test_changes[0];
    assert_eq!((added.old_path.is_none(), utf8(&added.new_path)), (true, Some("src/lib.rs")));
}

#[test]
fn analysis_unreachable_test_has_unknown_target_and_module_path() {
    let (repo, comparison) = history(
        &[("Cargo.toml", DEMO_MANIFEST), ("src/lib.rs", "mod outer;\n"), ("src/outer.rs", "mod inner;\n"),
          ("src/outer/inner.rs", "#[test]\nfn deep() {}\n"), ("src/orphan.rs", "#[test]\nfn lost() {}\n")],
        &[("src/outer/inner.rs", Some("#[test]\nfn deep() { 1; }\n")), ("src/orphan.rs", Some("#[test]\nfn lost() { 1; }\n"))],
    );
    let (report, json) = analyzed(&repo, comparison);
    let found: Vec<(&str, Option<Vec<String>>, usize)> =
        report.test_changes.iter().map(|test| (test.name.as_str(), test.module_path.clone(), test.targets.len())).collect();
    assert_eq!(
        found,
        // An unknown module path (`null`) sorts first.
        vec![("lost", None, 0), ("deep", Some(vec!["outer".to_owned(), "inner".to_owned()]), 1)],
        "{json}"
    );
    assert!(has_limit(&report, LimitCode::TargetUnknown, "src/orphan.rs"), "{json}");
    assert!(has_limit(&report, LimitCode::ModulePathUnknown, "src/orphan.rs"), "{json}");
    assert!(!has_limit(&report, LimitCode::TargetUnknown, "src/outer/inner.rs"), "{json}");
}

#[test]
fn analysis_self_circular_module_path_finishes_and_preserves_independent_results() {
    let base_common = "#[test]\nfn check() {\n    assert_eq!(1, 1);\n}\n";
    let self_cycle_common = "#[path = \"common.rs\"]\nmod common;\n\n#[test]\nfn check() {\n    assert_eq!(1, 2);\n}\n";
    let (repo, comparison) = history(
        &[
            ("Cargo.toml", DEMO_MANIFEST),
            ("src/lib.rs", "mod common;\npub fn indep() -> u32 { 1 }\n"),
            ("src/common.rs", base_common),
        ],
        &[
            ("src/lib.rs", Some("mod common;\npub fn indep() -> u32 { 2 }\n")),
            ("src/common.rs", Some(self_cycle_common)),
        ],
    );
    let (report, json) = analyzed(&repo, comparison);
    assert_eq!(report.outcome, Outcome::Completed, "{json}");
    assert!(
        report.limits.iter().any(|limit| {
            limit.code == LimitCode::ModulePathUnknown
                && limit.analysis == Analysis::Cargo
                && limit.side == Some(SideOrBoth::New)
                && utf8(&limit.path) == Some("src/common.rs")
        }),
        "expected new-side module_path_unknown limit on src/common.rs:\n{json}"
    );
    assert!(
        !report.limits.iter().any(|limit| {
            limit.code == LimitCode::ModulePathUnknown && limit.side == Some(SideOrBoth::Old)
        }),
        "acyclic old side must not carry module_path_unknown:\n{json}"
    );
    assert_eq!(declaration(&report, "src/lib.rs", "indep").change, DeclarationChangeKind::Modified, "{json}");
    let test = report.test_changes.iter().find(|test| test.name == "check").expect(&json);
    assert_eq!(test.change, TestChangeKind::Modified, "{json}");
    assert_eq!(test.module_path, Some(vec!["common".to_owned()]), "{json}");
}

#[test]
fn analysis_multifile_circular_module_path_finishes_on_both_sides() {
    let (repo, comparison) = history(
        &[
            ("Cargo.toml", DEMO_MANIFEST),
            ("src/lib.rs", "mod common;\n"),
            ("src/common.rs", "#[path = \"support.rs\"]\nmod support;\n#[test]\nfn check() { 1; }\n"),
            ("src/support.rs", "#[path = \"common.rs\"]\nmod common;\n"),
        ],
        &[("src/common.rs", Some("#[path = \"support.rs\"]\nmod support;\n#[test]\nfn check() { 2; }\n"))],
    );
    let (report, json) = analyzed(&repo, comparison);
    assert_eq!(report.outcome, Outcome::Completed, "{json}");
    for side in [SideOrBoth::Old, SideOrBoth::New] {
        assert!(
            report.limits.iter().any(|limit| {
                limit.code == LimitCode::ModulePathUnknown
                    && limit.analysis == Analysis::Cargo
                    && limit.side == Some(side)
                    && utf8(&limit.path) == Some("src/support.rs")
            }),
            "expected {side:?} module_path_unknown limit on src/support.rs:\n{json}"
        );
    }
    let test = report.test_changes.iter().find(|test| test.name == "check").expect(&json);
    assert_eq!(test.module_path, Some(vec!["common".to_owned()]), "{json}");
}

#[test]
fn analysis_sibling_module_reuse_keeps_both_module_identities() {
    let (repo, comparison) = history(
        &[
            ("Cargo.toml", DEMO_MANIFEST),
            ("src/lib.rs", "#[path = \"common.rs\"]\nmod first;\n#[path = \"common.rs\"]\nmod second;\n"),
            ("src/common.rs", "#[test]\nfn check() { 1; }\n"),
        ],
        &[("src/common.rs", Some("#[test]\nfn check() { 2; }\n"))],
    );
    let (report, json) = analyzed(&repo, comparison);
    let paths: Vec<Option<Vec<String>>> = report.test_changes.iter().map(|test| test.module_path.clone()).collect();
    assert_eq!(paths, vec![Some(vec!["first".to_owned()]), Some(vec!["second".to_owned()])], "{json}");
    assert!(!report.limits.iter().any(|limit| limit.code == LimitCode::ModulePathUnknown), "{json}");
}

#[test]
fn analysis_file_local_evidence_and_rust_limits() {
    let old = "trait Shape {\n    fn area(&self) -> u32 { 1 }\n}\n#[cfg(unix)]\nfn gated() {}\nfn logs() {\n    println!(\"a\");\n}\ninclude!(\"generated.rs\");\nfn reads() {}\nfn helper() -> u32 { 1 }\nfn caller() -> u32 { helper() }\n";
    let new = old
        .replace("{ 1 }\n}", "{ 2 }\n}")
        .replace("fn gated() {}", "fn gated() { 1; }")
        .replace("println!(\"a\")", "println!(\"b\")")
        .replace("fn reads() {}", "fn reads() { let _ = std::env::var(\"X\"); }")
        .replace("fn helper() -> u32 { 1 }", "fn helper() -> u32 { 3 }");
    let (repo, comparison) = history(
        &[("Cargo.toml", DEMO_MANIFEST), ("src/lib.rs", old), ("build.rs", "fn main() {}\n")],
        &[("src/lib.rs", Some(&new)), ("build.rs", Some("fn main() { println!(\"cargo:rerun-if-changed=x\"); }\n"))],
    );
    let (report, json) = analyzed(&repo, comparison);
    for code in [LimitCode::TraitDispatch, LimitCode::ConditionalCompilation, LimitCode::MacroExpansion, LimitCode::GeneratedCode, LimitCode::RuntimeInput] {
        assert!(
            report.limits.iter().any(|limit| limit.code == code && limit.analysis == Analysis::Source && utf8(&limit.path) == Some("src/lib.rs")),
            "{code:?}: {json}"
        );
    }
    assert!(has_limit(&report, LimitCode::BuildScript, "build.rs"), "{json}");

    // The scoped in-file call is a `file_local` effect on each side, with
    // its occurrence as evidence.
    let local: Vec<&Relationship> = report.relationships.iter().filter(|rel| rel.origin == Origin::FileLocal).collect();
    let sides: Vec<Side> = local.iter().filter(|rel| rel.from.name.as_deref() == Some("helper")).map(|rel| rel.side).collect();
    assert_eq!(sides, vec![Side::Old, Side::New], "{json}");
    for rel in local.iter().filter(|rel| rel.from.name.as_deref() == Some("helper")) {
        assert_eq!(rel.to.name.as_deref(), Some("caller"));
        assert_eq!(rel.from.kind_of, EndpointType::Declaration);
        let evidence = rel.evidence.as_ref().expect("evidence");
        assert_eq!(evidence.confidence, Some(change_detection::report::Confidence::Scoped));
        assert_eq!(evidence.occurrence.expect("occurrence").start.line, 12);
    }
}

#[test]
fn analysis_same_source_and_repeated_runs_are_byte_identical() {
    let module = "pub fn shared() -> u32 {\n    1\n}\n\npub fn kept() {}\n";
    let changed = module.replace("    1\n", "    2\n");
    let (repo, comparison) = history(
        &[("Cargo.toml", DEMO_MANIFEST), ("src/lib.rs", "pub mod a;\npub mod b;\n"), ("src/a.rs", module), ("src/b.rs", module)],
        &[("src/a.rs", Some(&changed)), ("src/b.rs", Some(&changed))],
    );
    let (report, first) = analyzed(&repo, comparison.clone());
    let (_, second) = analyzed(&repo, comparison);
    assert_eq!(first, second, "repeated analysis is byte-identical");

    // Identical bytes at two paths yield the same facts, reported against
    // each side's own path.
    let without_paths = |path: &str| -> Vec<Declaration> {
        report
            .declarations
            .iter()
            .filter(|decl| utf8(&decl.new_path) == Some(path))
            .map(|decl| Declaration { old_path: None, new_path: None, ..decl.clone() })
            .collect()
    };
    assert_eq!(without_paths("src/a.rs"), without_paths("src/b.rs"));
    let kept = declaration(&report, "src/a.rs", "kept");
    assert_eq!(kept.change, DeclarationChangeKind::Unchanged);
    assert_eq!(declaration(&report, "src/a.rs", "shared").change, DeclarationChangeKind::Modified);

    // A worktree analysis of the same final bytes is stable too.
    repo.write("src/a.rs", module);
    let worktree = || serde_json::to_string(&repo.analyze(Comparison::Worktree)).expect("serialize");
    assert_eq!(worktree(), worktree());
}

// ---------------------------------------------------------------------------
// Cargo ownership, dependencies and the side-local reverse graph

fn package(name: &str) -> String {
    format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")
}

fn owner<'a>(report: &'a Report, path: &str, side: Side) -> Option<&'a Owner> {
    let row = report.files.iter().find(|row| row.any_path().and_then(|path| path.as_utf8()) == Some(path))?;
    let owners = row.owners.as_ref()?;
    match side {
        Side::Old => owners.old.as_ref(),
        Side::New => owners.new.as_ref(),
    }
}

fn membership<'a>(report: &'a Report, path: &str, side: Side) -> Option<(Membership, Option<&'a str>, Option<&'a str>)> {
    owner(report, path, side).map(|owner| (owner.membership, owner.package.as_deref(), utf8(&owner.workspace_root)))
}

#[test]
fn analysis_workspace_membership_across_commits_and_staged_edits() {
    let ws_v1 = "[workspace]\nmembers = [\"a\"]\nexclude = [\"b\"]\n";
    let ws_v2 = "[workspace]\nmembers = [\"a\", \"b\"]\n";
    let (repo, comparison) = history(
        &[
            ("ws/Cargo.toml", ws_v1),
            ("ws/a/Cargo.toml", &package("a")),
            ("ws/a/src/lib.rs", "pub fn a() {}\n"),
            ("ws/b/Cargo.toml", &package("b")),
            ("ws/b/src/lib.rs", "pub fn b() {}\n"),
            ("ws/nested/Cargo.toml", "[workspace]\nmembers = [\"inner\"]\n"),
            ("ws/nested/inner/Cargo.toml", &package("inner")),
            ("ws/nested/inner/src/lib.rs", "pub fn i() {}\n"),
            ("solo/Cargo.toml", &package("solo")),
            ("solo/src/lib.rs", "pub fn s() {}\n"),
        ],
        &[
            ("ws/Cargo.toml", Some(ws_v2)),
            ("ws/a/src/lib.rs", Some("pub fn a() { 1; }\n")),
            ("ws/b/src/lib.rs", Some("pub fn b() { 1; }\n")),
            ("ws/nested/inner/src/lib.rs", Some("pub fn i() { 1; }\n")),
            ("solo/src/lib.rs", Some("pub fn s() { 1; }\n")),
        ],
    );
    let (report, json) = analyzed(&repo, comparison);
    let root = Some("ws/Cargo.toml");
    let member = |name| Some((Membership::Member, Some(name), root));
    assert_eq!(membership(&report, "ws/a/src/lib.rs", Side::Old), member("a"), "{json}");
    assert_eq!(membership(&report, "ws/a/src/lib.rs", Side::New), member("a"));
    // Excluded before, claimed after.
    assert_eq!(membership(&report, "ws/b/src/lib.rs", Side::Old), Some((Membership::Excluded, Some("b"), root)));
    assert_eq!(membership(&report, "ws/b/src/lib.rs", Side::New), member("b"));
    // A nested workspace root owns its member; a package outside every
    // workspace is standalone.
    let nested = Some((Membership::Member, Some("inner"), Some("ws/nested/Cargo.toml")));
    assert_eq!(membership(&report, "ws/nested/inner/src/lib.rs", Side::New), nested);
    assert_eq!(membership(&report, "solo/src/lib.rs", Side::New), Some((Membership::Standalone, Some("solo"), None)));
    // The workspace manifest itself belongs to no package.
    assert_eq!(owner(&report, "ws/Cargo.toml", Side::New), None);

    // Stage a membership edit: `b` is now neither claimed nor excluded.
    repo.write("ws/Cargo.toml", ws_v1.replace("exclude = [\"b\"]\n", "").as_str());
    repo.write("ws/b/src/lib.rs", "pub fn b() { 2; }\n");
    repo.git(&["add", "ws/Cargo.toml", "ws/b/src/lib.rs"]);
    repo.write("ws/Cargo.toml", ws_v2);
    let (staged, json) = analyzed(&repo, Comparison::Staged);
    assert_eq!(membership(&staged, "ws/b/src/lib.rs", Side::Old), member("b"), "{json}");
    assert_eq!(membership(&staged, "ws/b/src/lib.rs", Side::New), Some((Membership::Unestablished, Some("b"), root)));
    assert!(staged.limits.iter().any(|limit| limit.code == LimitCode::MembershipUnestablished
        && limit.side == Some(SideOrBoth::New) && utf8(&limit.path) == Some("ws/b/Cargo.toml")), "{json}");
    // The worktree restores the claim the index dropped.
    let (worktree, _) = analyzed(&repo, Comparison::Worktree);
    assert_eq!(membership(&worktree, "ws/b/src/lib.rs", Side::New), member("b"));
}

fn manifest_change<'a>(report: &'a Report, manifest: &str, alias: &str) -> &'a change_detection::report::ManifestDependencyChange {
    let found: Vec<_> = report
        .dependency_changes
        .iter()
        .filter_map(|change| match change {
            DependencyChange::Manifest(record)
                if record.alias == alias && (utf8(&record.new_manifest) == Some(manifest) || utf8(&record.old_manifest) == Some(manifest)) =>
            {
                Some(record)
            }
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "{alias} in {manifest}: {:#?}", report.dependency_changes);
    found[0]
}

#[test]
fn analysis_workspace_inheritance_resolves_effective_facts() {
    let root = "[workspace]\nmembers = [\"app\", \"core\"]\n\n[workspace.package]\nversion = \"1.2.3\"\nedition = \"2021\"\n\n[workspace.dependencies]\nserde = { version = \"1.0\", default-features = false, features = [\"derive\"] }\ncore = { path = \"core\" }\n";
    let app = "[package]\nname = \"app\"\nversion.workspace = true\nedition.workspace = true\n\n[dependencies]\nserde = { workspace = true, features = [\"std\"] }\ncore = { workspace = true }\n";
    let (repo, comparison) = history(
        &[("Cargo.toml", root), ("app/Cargo.toml", app), ("app/src/lib.rs", "pub fn a() {}\n"), ("core/Cargo.toml", &package("core")), ("core/src/lib.rs", "pub fn c() {}\n")],
        &[("Cargo.toml", Some(&root.replace("version = \"1.0\"", "version = \"1.1\""))), ("core/src/lib.rs", Some("pub fn c() { 1; }\n"))],
    );
    let (report, json) = analyzed(&repo, comparison);
    assert!(report.diagnostics.is_empty(), "{json}");
    assert!(!report.limits.iter().any(|limit| limit.code == LimitCode::UnresolvedInheritance), "{json}");

    let inherited = manifest_change(&report, "app/Cargo.toml", "serde");
    assert_eq!(inherited.change, ManifestChangeKind::Modified);
    assert_eq!(inherited.changed_fields, Some(vec![change_detection::report::ChangedField::Requirement]));
    let facts = inherited.new.as_ref().expect("new facts");
    assert_eq!(facts.requirement.as_deref(), Some("1.1"));
    assert!(facts.workspace_inherited);
    assert_eq!(facts.features, change_detection::report::FeatureSelection::Known(vec!["derive".to_owned(), "std".to_owned()]));
    assert_eq!(facts.default_features, Tristate::False);
    assert_eq!(facts.source_class, SourceClass::Registry);
    assert_eq!(
        facts.declared_fields,
        vec![change_detection::report::DeclaredField::Features, change_detection::report::DeclaredField::Workspace]
    );
    let definition = manifest_change(&report, "Cargo.toml", "serde");
    assert_eq!(definition.scope, change_detection::report::DependencyScope::WorkspaceDefinition);
    assert!(!definition.new.as_ref().expect("facts").workspace_inherited);

    // The inherited path dependency is an internal edge on both sides.
    let cargo: Vec<(Side, &str, &str)> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::CargoDeclared)
        .map(|rel| (rel.side, rel.from.package.as_deref().unwrap(), rel.to.package.as_deref().unwrap()))
        .collect();
    assert_eq!(cargo, vec![(Side::Old, "core", "app"), (Side::New, "core", "app")], "{json}");
    assert_eq!(owner(&report, "core/src/lib.rs", Side::New).map(|owner| owner.membership), Some(Membership::Member));
}

#[test]
fn analysis_reverse_graph_walks_cycles_once_with_deterministic_paths() {
    let dep = |name: &str| format!("{name} = {{ path = \"../{name}\" }}\n");
    let manifest = |name: &str, deps: &str| format!("{}\n[dependencies]\n{deps}", package(name));
    let root = "[workspace]\nmembers = [\"engine\", \"mid\", \"alt\", \"app\", \"other\"]\n";
    // engine <- mid <- app, engine <- alt <- app (a tie), engine <- other
    // under a target condition, and engine dev-depends on app (a cycle).
    let engine = format!("{}\n[dev-dependencies]\n{}", package("engine"), dep("app"));
    let other = format!("{}\n[target.'cfg(unix)'.dependencies]\n{}", package("other"), dep("engine"));
    let files = [
        ("Cargo.toml", root.to_owned()),
        ("engine/Cargo.toml", engine),
        ("mid/Cargo.toml", manifest("mid", &dep("engine"))),
        ("alt/Cargo.toml", manifest("alt", &dep("engine"))),
        ("app/Cargo.toml", manifest("app", &format!("{}{}", dep("mid"), dep("alt")))),
        ("other/Cargo.toml", other),
        ("engine/src/lib.rs", "pub fn e() {}\n".to_owned()),
    ];
    let base: Vec<(&str, &str)> = files.iter().map(|(path, content)| (*path, content.as_str())).collect();
    let (repo, comparison) = history(&base, &[("engine/src/lib.rs", Some("pub fn e() { 1; }\n"))]);
    let (report, json) = analyzed(&repo, comparison.clone());

    type Row<'a> = (Side, &'a str, Vec<&'a str>, Option<&'a str>);
    let rows: Vec<Row<'_>> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::CargoDeclared)
        .map(|rel| {
            assert_eq!(rel.from.package.as_deref(), Some("engine"));
            let via = rel.via.iter().map(|step| step.package.as_deref().unwrap()).collect();
            let target = rel.conditional.as_ref().and_then(|conditional| conditional.target.as_deref());
            (rel.side, rel.to.package.as_deref().unwrap(), via, target)
        })
        .collect();
    let side = |side| -> Vec<Row<'_>> {
        vec![(side, "alt", vec![], None), (side, "app", vec!["alt"], None), (side, "mid", vec![], None), (side, "other", vec![], Some("cfg(unix)"))]
    };
    let mut expected = side(Side::Old);
    expected.extend(side(Side::New));
    assert_eq!(rows, expected, "{json}");
    let other = report.relationships.iter().find(|rel| rel.to.package.as_deref() == Some("other")).expect("other");
    let conditional = other.conditional.as_ref().expect("conditional");
    assert_eq!((conditional.optional, conditional.table), (Some(false), Some(change_detection::report::DependencyTable::Normal)));

    let (_, again) = analyzed(&repo, comparison);
    assert_eq!(json, again);
}

#[test]
fn analysis_lock_version_pairs_duplicates_and_sanitized_sources() {
    const REG: &str = "registry+https://github.com/rust-lang/crates.io-index";
    let row = |name: &str, version: &str, source: &str| {
        let source = if source.is_empty() { String::new() } else { format!("source = \"{source}\"\n") };
        format!("[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n{source}\n")
    };
    let git = "git+https://SENTINEL-USER:SENTINEL-TOKEN@example.com/r.git?rev=SENTINEL-QUERY#SENTINEL-FRAGMENT";
    let old = format!(
        "version = 4\n\n{}{}{}{}{}{}",
        row("foo", "1.0.0", REG),
        row("bar", "1.0.0", REG),
        row("bar", "2.0.0", REG),
        row("baz", "1.0.0", REG),
        row("baz", "2.0.0", REG),
        row("pinned", "1.0.0", git),
    );
    let new = format!(
        "version = 4\n\n{}{}{}{}{}{}{}",
        row("foo", "1.1.0", REG),
        row("bar", "1.5.0", REG),
        row("bar", "2.0.0", REG),
        row("baz", "3.0.0", REG),
        row("pinned", "1.1.0", git),
        row("local", "0.1.0", ""),
        row("local", "0.1.0", ""),
    );
    let (repo, comparison) = history(&[("Cargo.lock", &old)], &[("Cargo.lock", Some(&new))]);
    let (report, json) = analyzed(&repo, comparison);
    type Row<'a> = (&'a str, LockChangeKind, Option<&'a str>, Option<&'a str>, LockSourceClass);
    let rows: Vec<Row<'_>> = report
        .dependency_changes
        .iter()
        .map(|change| match change {
            DependencyChange::Lock(lock) => {
                (lock.name.as_str(), lock.change, lock.old_version.as_deref(), lock.new_version.as_deref(), lock.source_class)
            }
            DependencyChange::Manifest(_) => panic!("manifest record"),
        })
        .collect();
    let reg = LockSourceClass::Registry;
    assert_eq!(
        rows,
        vec![
            // The shared `bar 2.0.0` row pairs exactly; the remaining pair is a version change.
            ("bar", LockChangeKind::VersionChanged, Some("1.0.0"), Some("1.5.0"), reg),
            // Two old rows and one new row cannot pair.
            ("baz", LockChangeKind::Added, None, Some("3.0.0"), reg),
            ("baz", LockChangeKind::Removed, Some("1.0.0"), None, reg),
            ("baz", LockChangeKind::Removed, Some("2.0.0"), None, reg),
            ("foo", LockChangeKind::VersionChanged, Some("1.0.0"), Some("1.1.0"), reg),
            ("local", LockChangeKind::Added, None, Some("0.1.0"), LockSourceClass::Local),
            ("pinned", LockChangeKind::VersionChanged, Some("1.0.0"), Some("1.1.0"), LockSourceClass::Git),
        ],
        "{json}"
    );
    let pinned = report.dependency_changes.iter().find_map(|change| match change {
        DependencyChange::Lock(lock) if lock.name == "pinned" => lock.locator.as_deref(),
        _ => None,
    });
    assert_eq!(pinned, Some("git+https://example.com/r.git"));
    // The exact duplicate row is diagnosed at its index, not counted twice.
    let duplicate: Vec<_> = report.diagnostics.iter().filter(|diagnostic| diagnostic.code == DiagnosticCode::DuplicatePackage).collect();
    assert_eq!(duplicate.len(), 1, "{json}");
    assert_eq!((duplicate[0].index, duplicate[0].side, duplicate[0].location.is_some()), (Some(6), Some(SideOrBoth::New), true));
    assert!(!json.contains("SENTINEL"), "{json}");
}

// ---------------------------------------------------------------------------
// Test-input facts

#[test]
fn analysis_source_input_effects_share_the_relationship_bound_after_deduplication() {
    let repo = Repo::new();
    let path = "engine/src/lib.rs";
    repo.write("app/Cargo.toml", "[package]\nname = 'app'\n[package.metadata.ci.tests]\nsource-inputs = ['engine/src/lib.rs']\n");
    repo.write("app/src/lib.rs", "#[test]\nfn reads_input() {}\n");
    repo.write(path, "pub fn engine() {}\n");
    repo.write("docs/input.md", "---\nblast_radius:\n  - engine/src/lib.rs\n---\n# Engine\n");
    repo.git(&["add", "-A"]);
    let staged = repo.analyze(Comparison::Staged);
    let origins: Vec<_> = staged.relationships.iter().map(|rel| rel.origin).collect();
    assert_eq!(origins, [Origin::DocumentationDeclared, Origin::Candidate]);
    let inventory_id = staged.comparison.head.as_ref().unwrap().inventory_id.as_ref().unwrap();
    let covered_paths: Vec<_> = staged.files.iter().filter_map(|row| row.new_path.as_ref())
        .map(|path| path.as_bytes().to_vec()).collect();
    let facts = |indices: std::ops::Range<usize>| SideTestInputFacts {
        inventory_id: inventory_id.0.clone(),
        rule: "ci-test-inputs-v1".to_owned(),
        producer: "fixture".to_owned(),
        covered_paths: covered_paths.clone(),
        references: indices.rev().map(|i| TestInputReference {
            changed_path: path.as_bytes().to_vec(),
            reader_path: b"app/src/lib.rs".to_vec(),
            line: 2,
            package: "app".to_owned(),
            reader: TestReader::Test { target: "app".to_owned(), name: format!("reads_input_{i:05}") },
            transclusion: Vec::new(),
        }).collect(),
    };
    let mut request = AnalysisRequest::new(&repo.root, Comparison::Staged);
    for (reader_count, keep_candidate) in [(9_998, true), (9_999, false), (10_001, false)] {
        request.test_input_facts = Some(TestInputFacts { sides: vec![facts(4_999..reader_count), facts(0..5_000)] });
        let report = change_detection::analyze(&request);
        assert_eq!(report.outcome, Outcome::Completed);
        assert!(report.diagnostics.is_empty());
        assert_eq!(report.relationships.len(), 10_000);
        assert!(report.relationships.iter().all(|rel| utf8(&rel.from.path) == Some(path)));
        assert_eq!(report.relationships[0].origin, Origin::DocumentationDeclared);
        let readers: Vec<_> = report.relationships.iter().filter(|rel| rel.origin == Origin::TestInput)
            .map(|rel| rel.to.name.as_deref().unwrap()).collect();
        let expected: Vec<_> = (0..reader_count.min(9_999)).map(|i| format!("app::reads_input_{i:05}")).collect();
        assert!(readers == expected, "kept exactly the first, sorted unique reader records");
        assert_eq!(report.relationships.iter().any(|rel| rel.origin == Origin::Candidate), keep_candidate);
        let limits: Vec<_> = report.limits.iter().filter(|limit| limit.code == LimitCode::AnalysisLimitReached).collect();
        assert_eq!(limits.len(), usize::from(!keep_candidate));
        if let [limit] = limits.as_slice() {
            assert_eq!(limit.analysis, Analysis::Impact);
            assert_eq!(limit.origin, Some(change_detection::report::Endpoint::path(path.into())));
        }
    }
}

#[test]
fn analysis_test_input_facts_exact_stale_partial_and_missing() {
    let (repo, comparison) = history(
        &[("Cargo.toml", &package("parser")), ("src/lib.rs", "pub fn f() {}\n"), ("docs/a.md", "a1\n"), ("docs/b.md", "b1\n")],
        &[("docs/a.md", Some("a2\n")), ("docs/b.md", Some("b2\n"))],
    );
    let (first, _) = analyzed(&repo, comparison.clone());
    let id = |side: &Option<change_detection::report::CapturedSide>| side.as_ref().unwrap().inventory_id.clone().unwrap().0;
    let (old_id, new_id) = (id(&first.comparison.base), id(&first.comparison.head));
    let reference = |changed: &str, reader_path: &str, package: &str| TestInputReference {
        changed_path: changed.as_bytes().to_vec(),
        reader_path: reader_path.as_bytes().to_vec(),
        line: 3,
        package: package.to_owned(),
        reader: TestReader::Test { target: "parser".into(), name: "tests::reads".into() },
        transclusion: Vec::new(),
    };
    let facts = |inventory_id: &str, rule: &str, covered: &[&str], references: Vec<TestInputReference>| SideTestInputFacts {
        inventory_id: inventory_id.to_owned(),
        rule: rule.to_owned(),
        producer: "fixture".to_owned(),
        covered_paths: covered.iter().map(|path| path.as_bytes().to_vec()).collect(),
        references,
    };
    const RULE: &str = "ci-test-inputs-v1";
    let run = |sides: Vec<SideTestInputFacts>| {
        let mut request = AnalysisRequest::new(&repo.root, comparison.clone());
        request.test_input_facts = Some(TestInputFacts { sides });
        let report = change_detection::analyze(&request);
        assert_schema_valid(&report);
        let rels: Vec<(Side, String)> = report
            .relationships
            .iter()
            .filter(|rel| rel.origin == Origin::TestInput)
            .map(|rel| (rel.side, utf8(&rel.from.path).unwrap().to_owned()))
            .collect();
        let limits: Vec<(LimitCode, Option<SideOrBoth>, Option<String>)> = report
            .limits
            .iter()
            .filter(|limit| limit.analysis == Analysis::TestInput)
            .map(|limit| (limit.code, limit.side, utf8(&limit.path).map(str::to_owned)))
            .collect();
        (report, rels, limits)
    };
    let both = ["docs/a.md", "docs/b.md"];

    // Exact facts for each side bind only to that side.
    let (report, rels, limits) = run(vec![
        facts(&old_id, RULE, &both, vec![reference("docs/a.md", "src/lib.rs", "parser")]),
        facts(&new_id, RULE, &both, vec![reference("docs/b.md", "src/lib.rs", "parser")]),
    ]);
    assert_eq!(rels, vec![(Side::Old, "docs/a.md".to_owned()), (Side::New, "docs/b.md".to_owned())]);
    assert!(limits.is_empty(), "{limits:?}");
    assert!(report.comparison.test_input_facts.as_ref().is_some_and(|summary| summary.supplied && summary.digest.is_some()));

    // Stale facts describe neither side: nothing binds.
    let (_, rels, limits) = run(vec![facts(&"0".repeat(64), RULE, &both, vec![reference("docs/a.md", "src/lib.rs", "parser")])]);
    assert!(rels.is_empty());
    assert_eq!(
        limits,
        vec![
            (LimitCode::TestInputFactsMissing, Some(SideOrBoth::Old), None),
            (LimitCode::TestInputFactsMissing, Some(SideOrBoth::New), None),
            (LimitCode::TestInputFactsStale, None, None),
        ]
    );

    // Partial facts: an uncovered changed path, and a reference whose reader
    // is not on that side, each make their path incomplete; the other side
    // is missing.
    let (_, rels, limits) = run(vec![facts(
        &new_id,
        RULE,
        &["docs/a.md"],
        vec![reference("docs/a.md", "src/missing.rs", "parser"), reference("docs/b.md", "src/lib.rs", "parser")],
    )]);
    assert!(rels.is_empty(), "{rels:?}");
    assert_eq!(
        limits,
        vec![
            (LimitCode::TestInputFactsMissing, Some(SideOrBoth::Old), None),
            (LimitCode::TestInputFactsIncomplete, Some(SideOrBoth::New), Some("docs/a.md".to_owned())),
            (LimitCode::TestInputFactsIncomplete, Some(SideOrBoth::New), Some("docs/b.md".to_owned())),
        ]
    );

    // An unknown package also invalidates its path; an unsupported rule
    // applies nothing.
    let (_, rels, limits) = run(vec![
        facts(&old_id, RULE, &both, vec![reference("docs/a.md", "src/lib.rs", "nope")]),
        facts(&new_id, "other-rule", &both, vec![reference("docs/a.md", "src/lib.rs", "parser")]),
    ]);
    assert!(rels.is_empty());
    assert_eq!(
        limits,
        vec![
            (LimitCode::TestInputFactsIncomplete, Some(SideOrBoth::Old), Some("docs/a.md".to_owned())),
            (LimitCode::TestInputFactsUnsupported, Some(SideOrBoth::New), None),
        ]
    );
}

// ---------------------------------------------------------------------------
// Documentation metadata and Sniff's legacy projection

/// `(side, changed path, document, index, document exists on new side)`.
type DocRow = (Side, String, String, u32, bool);

fn doc_rows(report: &Report) -> Vec<DocRow> {
    report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::DocumentationDeclared)
        .map(|rel| {
            let evidence = rel.evidence.as_ref().expect("evidence");
            (
                rel.side,
                utf8(&rel.from.path).unwrap().to_owned(),
                utf8(&rel.to.path).unwrap().to_owned(),
                evidence.index.unwrap(),
                evidence.document_exists_on_new_side.unwrap(),
            )
        })
        .collect()
}

/// Sniff's legacy `blast_radius` list for every document that writes the
/// key, read from the checked-out worktree.
fn legacy(repo: &Repo) -> Vec<(String, Vec<String>)> {
    sniff::filesystem::docs::detect_blast_radius_docs(&repo.root)
        .unwrap_or_default()
        .into_iter()
        .map(|doc| {
            let paths = doc.blast_radius.unwrap_or_default().iter().map(|path| path.to_string_lossy().replace('\\', "/")).collect();
            (doc.relative, paths)
        })
        .collect()
}

#[test]
fn analysis_documentation_metadata_across_sides_and_legacy_sniff_projection() {
    let unchanged = "---\nkind: 7\nblast_radius:\n  - pkg/src/lib.rs\n  - pkg/Cargo.toml\n  - 42\n  - \"\"\n  - ./pkg/src/gone.rs\n  - missing/file.rs\n---\n\n# Unchanged\n";
    let declares = "---\nblast_radius:\n  - pkg/src/lib.rs\n---\n";
    let (repo, comparison) = history(
        &[
            ("pkg/Cargo.toml", &package("pkg")),
            ("pkg/src/lib.rs", "pub fn f() {}\n"),
            ("pkg/src/gone.rs", "pub fn g() {}\n"),
            ("docs/unchanged.md", unchanged),
            ("docs/removed.md", declares),
            ("docs/deleted.md", declares),
            ("docs/null.md", "---\nblast_radius: null\n---\n"),
            ("docs/wrong.md", "---\nblast_radius: pkg/src/lib.rs\n---\n"),
            ("docs/empty.md", "---\nblast_radius: []\n---\n"),
            ("docs/none.md", "# No frontmatter\n"),
        ],
        &[
            ("pkg/Cargo.toml", Some(&format!("{}description = \"x\"\n", package("pkg")))),
            ("pkg/src/lib.rs", Some("pub fn f() { 1; }\n")),
            ("pkg/src/gone.rs", None),
            ("docs/removed.md", Some("---\ntitle: kept\n---\n")),
            ("docs/deleted.md", None),
        ],
    );
    let (report, json) = analyzed(&repo, comparison);
    let row = |side, path: &str, doc: &str, index, exists| (side, path.to_owned(), format!("docs/{doc}.md"), index, exists);
    assert_eq!(
        doc_rows(&report),
        vec![
            // An unchanged document matches a manifest, a deleted input
            // (normalized from `./`) and a source file on the old side.
            row(Side::Old, "pkg/Cargo.toml", "unchanged", 1, true),
            row(Side::Old, "pkg/src/gone.rs", "unchanged", 4, true),
            // Removed metadata and a deleted document stay visible on the old side.
            row(Side::Old, "pkg/src/lib.rs", "deleted", 0, false),
            row(Side::Old, "pkg/src/lib.rs", "removed", 0, true),
            row(Side::Old, "pkg/src/lib.rs", "unchanged", 0, true),
            row(Side::New, "pkg/Cargo.toml", "unchanged", 1, true),
            row(Side::New, "pkg/src/lib.rs", "unchanged", 0, true),
        ],
        "{json}"
    );
    // An invalid `kind` is located but suppresses no match.
    assert!(report.relationships.iter().all(|rel| rel.evidence.as_ref().is_none_or(|evidence| evidence.document_kind.is_none())));
    let kind = report.diagnostics.iter().find(|diagnostic| diagnostic.code == DiagnosticCode::KindInvalid).expect("kind diagnostic");
    assert_eq!((kind.side, utf8(&kind.path), kind.location.map(|span| span.start.line)), (Some(SideOrBoth::Both), Some("docs/unchanged.md"), Some(2)));

    // `(path, index, side, located)`.
    type Invalid<'a> = (Option<&'a str>, Option<u32>, Option<SideOrBoth>, bool);
    let invalid: Vec<Invalid<'_>> = report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::BlastRadiusInvalidEntry)
        .map(|diagnostic| (utf8(&diagnostic.path), diagnostic.index, diagnostic.side, diagnostic.location.is_some()))
        .collect();
    let both = Some(SideOrBoth::Both);
    assert_eq!(
        invalid,
        vec![
            (Some("docs/null.md"), None, both, true),
            (Some("docs/unchanged.md"), Some(2), both, true),
            (Some("docs/unchanged.md"), Some(3), both, true),
            (Some("docs/wrong.md"), None, both, true),
        ],
        "{json}"
    );
    // Only a path missing from both sides is unresolved; the deleted input is not.
    let unresolved: Vec<_> = report.limits.iter().filter(|limit| limit.code == LimitCode::BlastRadiusUnresolved).collect();
    assert_eq!(unresolved.len(), 1, "{json}");
    assert_eq!((utf8(&unresolved[0].path), unresolved[0].location.map(|span| span.start.line)), (Some("docs/unchanged.md"), Some(9)));

    // Sniff's legacy projection of the same new-side frontmatter: every
    // valid string entry the report considered is in it, in order, and the
    // malformed elements are exactly those it drops (non-strings) or keeps
    // as empty paths.
    let legacy = legacy(&repo);
    let list = |paths: &[&str]| paths.iter().map(|path| path.to_string()).collect::<Vec<_>>();
    assert_eq!(
        legacy,
        vec![
            ("docs/empty.md".to_owned(), list(&[])),
            ("docs/null.md".to_owned(), list(&[])),
            ("docs/unchanged.md".to_owned(), list(&["pkg/src/lib.rs", "pkg/Cargo.toml", "", "pkg/src/gone.rs", "missing/file.rs"])),
            ("docs/wrong.md".to_owned(), list(&[])),
        ]
    );
    let new_side: Vec<String> =
        doc_rows(&report).into_iter().filter(|row| row.0 == Side::New && row.2 == "docs/unchanged.md").map(|row| row.1).collect();
    assert!(new_side.iter().all(|path| legacy[2].1.contains(path)), "{new_side:?}");
}
