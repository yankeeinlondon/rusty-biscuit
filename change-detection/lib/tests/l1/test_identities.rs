//! Tests compare side-local Cargo placements even for byte-identical Rust.

use change_detection::report::{
    Analysis, Confidence, DeclarationChangeKind, FileKind, GitPath, LimitCode, Origin, Outcome, Report, Role,
    SideOrBoth, TargetKind, TestChange,
    TestChangeKind, TestTarget,
};
use change_detection::testing::{CaptureHooks, Parser, analyze_recording_parses, analyze_with_hooks};
use change_detection::{AnalysisRequest, Comparison};

use crate::common::{Repo, assert_schema_valid};

const PACKAGE: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const OLD: &str = "#[test]\nfn check() { 1; }\n";
const NEW: &str = "#[test]\nfn check() { 2; }\n";
const ROOT: Option<&[&str]> = Some(&[]);
const LIB: Option<(TargetKind, &str)> = Some((TargetKind::Lib, "demo"));

fn staged(before: &[(&str, &str)], after: &[(&str, Option<&str>)]) -> Repo {
    let repo = Repo::new();
    for (path, source) in before {
        repo.write(path, source);
    }
    repo.commit_all("base");
    for (path, source) in after {
        if let Some(source) = source {
            repo.write(path, source);
        } else {
            std::fs::remove_file(repo.root.join(path)).expect("remove old source");
        }
    }
    repo.git(&["add", "-A"]);
    repo
}

fn changes(repo: &Repo) -> Report {
    let report = repo.analyze(Comparison::Staged);
    assert_schema_valid(&report);
    report
}

fn candidate(
    change: TestChangeKind,
    paths: (Option<&str>, Option<&str>),
    package: Option<&str>,
    target: Option<(TargetKind, &str)>,
    module: Option<&[&str]>,
) -> TestChange {
    TestChange {
        old_path: paths.0.map(GitPath::from),
        new_path: paths.1.map(GitPath::from),
        change,
        package: package.map(str::to_owned),
        targets: target
            .map(|(kind, name)| TestTarget { kind, name: name.to_owned() })
            .into_iter()
            .collect(),
        module_path: module.map(|parts| parts.iter().map(|part| (*part).to_owned()).collect()),
        name: "check".to_owned(),
    }
}

fn assert_candidates(report: &Report, expected: impl IntoIterator<Item = TestChange>) {
    let mut expected: Vec<_> = expected.into_iter().collect();
    expected.sort();
    assert_eq!(report.test_changes, expected);
}

fn target(name: &str) -> Option<(TargetKind, &str)> {
    Some((TargetKind::Test, name))
}

fn paired(path: &str) -> (Option<&str>, Option<&str>) {
    (Some(path), Some(path))
}

const HELPER_OLD: &str = "fn helper() { 1; }\n#[test]\nfn check() { 1; }\n";
const HELPER_NEW: &str = "fn helper() { 2; }\n#[test]\nfn check() { 2; }\n";

fn assert_roles(report: &Report, name: &str, expected: &[Role]) {
    let declaration = report.declarations.iter().find(|declaration| declaration.name == name)
        .unwrap_or_else(|| panic!("missing declaration {name}"));
    assert_eq!(declaration.roles, expected, "{name}");
}

fn assert_placement_limits(report: &Report, path: &str, code: LimitCode, expected: &[SideOrBoth]) {
    let actual: Vec<_> = report.limits.iter()
        .filter(|limit| limit.code == code && limit.path.as_ref().and_then(GitPath::as_utf8) == Some(path))
        .map(|limit| limit.side.expect("side-local placement limit"))
        .collect();
    assert_eq!(actual, expected, "{code:?} on {path}");
}

macro_rules! gated_module_cases {
    ($($test:ident: $root:expr, $support:expr, $path:expr, $module:expr, $roles:expr;)*) => {
        $(
            #[test]
            fn $test() {
                let path = $path;
                let mut before = vec![("Cargo.toml", PACKAGE), ("src/lib.rs", $root), (path, HELPER_OLD)];
                before.extend_from_slice(&$support);
                let repo = staged(&before, &[(path, Some(HELPER_NEW))]);
                let report = changes(&repo);
                assert_eq!(report.files.len(), 1, "the parent is unchanged");
                assert_roles(&report, "helper", $roles);
                assert_roles(&report, "check", &[Role::Test]);
                assert_candidates(&report, [candidate(
                    TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some($module),
                )]);
                assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[SideOrBoth::Both]);
                assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[]);
                assert_placement_limits(&report, path, LimitCode::TargetUnknown, &[]);
            }
        )*
    };
}

gated_module_cases! {
    gated_module_conventional: "#[cfg(test)]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Test];
    gated_module_under_inline_ancestor: "#[cfg(test)]\nmod tests { mod support; }\n", [],
        "src/tests/support.rs", &["tests", "support"], &[Role::Test];
    gated_module_through_out_of_line_ancestors: "#[cfg(test)]\nmod parent;\n", [("src/parent.rs", "mod support;\n")],
        "src/parent/support.rs", &["parent", "support"], &[Role::Test];
    gated_module_with_literal_path: "#[cfg(/* reason */ test)]\n#[path = \"custom/support.rs\"]\nmod support;\n", [],
        "src/custom/support.rs", &["support"], &[Role::Test];
    gated_module_with_raw_string_literal_path: "#[cfg(test)]\n#[path = r#\"custom/support.rs\"#]\nmod support;\n", [],
        "src/custom/support.rs", &["support"], &[Role::Test];
    gated_module_under_file_inner_test_attribute: "#![cfg(test)]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Test];
    gated_module_under_inline_inner_test_attribute: "mod tests { #![cfg(test)] mod support; }\n", [],
        "src/tests/support.rs", &["tests", "support"], &[Role::Test];
    gated_module_non_test_predicate: "#[cfg(unix)]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Production];
    gated_module_under_file_inner_non_test_attribute: "#![cfg(unix)]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Production];
    gated_module_with_compound_predicate: "#[cfg(any(test, unix))]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Production];
    gated_module_with_cfg_attr_without_a_path_change: "#[cfg_attr(unix, allow(dead_code))]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Production];
    gated_module_with_a_qualified_attribute_path: "#[cfg_attr(any(), path::tool)]\nmod support;\n", [],
        "src/support.rs", &["support"], &[Role::Production];
    gated_module_with_same_alias_and_descendant: "#[cfg(test)]\n#[path = \"shared.rs\"]\nmod shared;\n#[cfg(not(test))]\n#[path = \"shared.rs\"]\nmod shared;\n",
        [("src/shared.rs", "mod support;\n")], "src/support.rs", &["shared", "support"], &[Role::Production, Role::Test];
    gated_module_under_inline_path_override: "#[cfg(test)] #[path = \"custom\"] mod tests { mod support; }\n",
        [], "src/custom/support.rs", &["tests", "support"], &[Role::Test];
    gated_module_under_flat_parent_with_inline_path: "#[cfg(test)] mod parent;\n",
        [("src/parent.rs", "#[path = \"custom\"] mod nested { mod support; }\n")],
        "src/custom/support.rs", &["parent", "nested", "support"], &[Role::Test];
    gated_module_under_directory_parent_with_inline_path: "#[cfg(test)] mod parent;\n",
        [("src/parent/mod.rs", "#[path = \"custom\"] mod nested { mod support; }\n")],
        "src/parent/custom/support.rs", &["parent", "nested", "support"], &[Role::Test];
    gated_module_under_explicit_parent_with_inline_path: "#[cfg(test)] #[path = \"relocated/parent.rs\"] mod parent;\n",
        [("src/relocated/parent.rs", "#[path = \"custom\"] mod nested { mod support; }\n")],
        "src/relocated/custom/support.rs", &["parent", "nested", "support"], &[Role::Test];
    gated_module_under_nested_inline_path_overrides: "#[cfg(test)] #[path = \"custom\"] mod tests { #[path = \"nested\"] mod inside { mod support; } }\n",
        [], "src/custom/nested/support.rs", &["tests", "inside", "support"], &[Role::Test];
    gated_module_under_inline_path_with_direct_child_override: "#[cfg(test)] #[path = \"custom\"] mod tests { #[path = \"nested/support.rs\"] mod support; }\n",
        [], "src/custom/nested/support.rs", &["tests", "support"], &[Role::Test];
    gated_module_under_flat_parent_with_conventional_then_explicit_inline_paths: "#[cfg(test)] mod parent;\n",
        [("src/parent.rs", "mod outer { #[path = \"custom\"] mod nested { mod support; } }\n")],
        "src/parent/outer/custom/support.rs", &["parent", "outer", "nested", "support"], &[Role::Test];
    gated_module_under_conventional_inline_with_direct_child_override: "#[cfg(test)] mod tests { #[path = \"custom/support.rs\"] mod support; }\n",
        [], "src/tests/custom/support.rs", &["tests", "support"], &[Role::Test];
    raw_identifier_in_inherited_inline_module: "#[cfg(test)] mod r#async { mod support; }\n",
        [], "src/async/support.rs", &["async", "support"], &[Role::Test];
    raw_identifier_on_direct_gate: "#[r#cfg(test)] mod support;\n",
        [], "src/support.rs", &["support"], &[Role::Test];
    raw_identifier_on_gate_predicate: "#[cfg(/* gate */ r#test)] mod support;\n",
        [], "src/support.rs", &["support"], &[Role::Test];
    raw_identifier_on_file_inner_gate: "#![r#cfg(r#test,)]\nmod support;\n",
        [], "src/support.rs", &["support"], &[Role::Test];
    raw_identifier_on_inline_inner_gate: "mod r#async { #![r#cfg(r#test)] mod support; }\n",
        [], "src/async/support.rs", &["async", "support"], &[Role::Test];
    raw_identifier_inside_compound_gate: "#[r#cfg(any(r#test, unix))] mod support;\n",
        [], "src/support.rs", &["support"], &[Role::Production];
    raw_identifier_on_gate_key_with_value: "#[r#cfg(r#test = \"enabled\")] mod support;\n",
        [], "src/support.rs", &["support"], &[Role::Production];
    raw_identifier_aliases_share_one_identity_with_both_roles:
        "#[cfg(test)] mod r#shared { mod support; }\n#[cfg(not(test))] mod shared { mod support; }\n",
        [], "src/shared/support.rs", &["shared", "support"], &[Role::Production, Role::Test];
}

#[test]
fn raw_identifier_module_paths_keep_written_lookup_and_shared_candidate_spelling() {
    for (root, path) in [
        ("mod r#async;\n", "src/async.rs"),
        ("#[path = \"r#explicit.rs\"] mod r#async;\n", "src/r#explicit.rs"),
    ] {
        let repo = staged(
            &[("Cargo.toml", PACKAGE), ("src/lib.rs", root), (path, "mod r#inner { #[test] fn check() { 1; } }")],
            &[(path, Some("mod r#inner { #[test] fn check() { 2; } }"))],
        );
        let report = changes(&repo);
        assert_candidates(&report, [candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["async", "inner"]))]);
        assert!(report.declarations.iter().any(|declaration| declaration.name == "r#inner::check"));
        assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[]);
    }
}

#[test]
fn raw_identifier_inline_ancestor_spelling_edit_pairs_containment() {
    let path = "src/lib.rs";
    let old = "mod inner { #[test] fn check() {} }\n";
    let new = "mod r#inner { #[test] fn check() {} }\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, old)], &[(path, Some(new))]);
    let report = changes(&repo);
    assert_candidates(&report, []);
    let check = crate::declaration_spans::declaration(&report, "r#inner::check");
    assert_eq!(check.change, DeclarationChangeKind::Unchanged);
    assert_eq!(check.containment[0].name, "r#inner");
    assert_eq!(report.declarations.len(), 2);
    assert_eq!(crate::declaration_spans::change(&report, "r#inner"), DeclarationChangeKind::Modified);
}

#[test]
fn raw_identifier_test_spelling_edit_pairs_function_and_reports_source_change() {
    let path = "src/lib.rs";
    let old = "mod r#async { #[test] fn check() {} }\n";
    let new = "mod r#async { #[test] fn r#check() {} }\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, old)], &[(path, Some(new))]);
    let report = changes(&repo);
    assert_candidates(&report, [candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["async"]))]);
    let check = crate::declaration_spans::declaration(&report, "r#async::r#check");
    assert_eq!(check.change, DeclarationChangeKind::Modified);
    assert_eq!(check.containment[0].name, "r#async");
    assert!(check.old_span.is_some() && check.new_span.is_some());
    assert_eq!(report.declarations.len(), 2);
}

#[test]
fn raw_identifier_unicode_spellings_share_the_semantic_candidate_label() {
    let path = "src/lib.rs";
    let old = "mod entrée { #[test] fn café() { 1; } }\n";
    let new = "mod r#entre\u{301}e { #[test] fn r#cafe\u{301}() { 2; } }\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, old)], &[(path, Some(new))]);
    let report = changes(&repo);
    let expected = TestChange {
        name: "café".to_owned(),
        ..candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["entrée"]))
    };
    assert_candidates(&report, [expected]);
    let test = crate::declaration_spans::declaration(&report, "r#entre\u{301}e::r#cafe\u{301}");
    assert_eq!(test.change, DeclarationChangeKind::Modified);
    assert_eq!(test.containment[0].name, "r#entre\u{301}e");
    assert!(test.old_span.is_some() && test.new_span.is_some());
    assert_eq!(report.declarations.len(), 2);
}

#[test]
fn raw_identifier_external_alias_spelling_edit_leaves_the_candidate_identity_stable() {
    let path = "src/support.rs";
    let before = [("Cargo.toml", PACKAGE), ("src/lib.rs", "mod support;\n"), (path, OLD)];
    let repo = staged(&before, &[("src/lib.rs", Some("mod r#support;\n")), (path, Some(NEW))]);
    let report = changes(&repo);
    assert_candidates(&report, [candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["support"]))]);
    assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[]);
}

#[test]
fn raw_identifier_reserved_test_name_stays_paired_and_normalizes_unknown_endpoints() {
    for (package, target) in [(Some("demo"), LIB), (None, None)] {
        let path = "src/lib.rs";
        let mut before = vec![(path, "#[test] fn r#async() { 1; }\n")];
        if package.is_some() {
            before.push(("Cargo.toml", PACKAGE));
        }
        let repo = staged(&before, &[(path, Some("#[test] fn r#async() { 2; }\n"))]);
        let report = changes(&repo);
        let mut expected = candidate(TestChangeKind::Modified, paired(path), package, target, target.and(ROOT));
        expected.name = "async".to_owned();
        assert_candidates(&report, [expected]);
        assert_eq!(crate::declaration_spans::change(&report, "r#async"), DeclarationChangeKind::Modified);
        let limits: Vec<_> = report.limits.iter().filter_map(|limit| {
            let origin = limit.origin.as_ref()?;
            matches!(limit.code, LimitCode::TargetUnknown | LimitCode::ModulePathUnknown)
                .then_some((limit.code, origin.name.as_deref(), limit.side))
        }).collect();
        let expected = if package.is_some() { Vec::new() } else {
            vec![
                (LimitCode::ModulePathUnknown, Some("async"), Some(SideOrBoth::Both)),
                (LimitCode::TargetUnknown, Some("async"), Some(SideOrBoth::Both)),
            ]
        };
        assert_eq!(limits, expected);
    }
}

#[test]
fn raw_identifier_test_attributes_keep_ordinary_and_qualified_candidates() {
    let path = "src/lib.rs";
    let old = "#[test] fn check() {}\n#[tokio::test] async fn task() {}\nfn helper() {}\n";
    let new = "#[r#test] fn check() {}\n#[r#tokio /* path */ :: r#test] async fn task() {}\n#[r#testing] fn helper() {}\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, old)], &[(path, Some(new))]);
    let report = changes(&repo);
    let check = candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, ROOT);
    let task = TestChange { name: "task".to_owned(), ..check.clone() };
    assert_candidates(&report, [check, task]);
    assert_roles(&report, "check", &[Role::Test]);
    assert_roles(&report, "task", &[Role::Test]);
    assert_roles(&report, "helper", &[Role::Production]);
}

#[test]
fn raw_identifier_inline_gate_keeps_same_file_roles_and_limits() {
    let path = "src/lib.rs";
    let old = "mod r#tests { #![r#cfg(r#test)] fn helper() { 1; } }\nfn outside() { 1; }\n";
    let new = old.replace("{ 1; }", "{ 2; }");
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, old)], &[(path, Some(&new))]);
    let report = changes(&repo);
    assert_roles(&report, "r#tests::helper", &[Role::Test]);
    assert_roles(&report, "outside", &[Role::Production]);
    assert_candidates(&report, []);
    let conditional: Vec<_> = report.limits.iter()
        .filter(|limit| limit.code == LimitCode::ConditionalCompilation)
        .map(|limit| (limit.location.map(|span| span.start.line), limit.side))
        .collect();
    assert_eq!(conditional, [(Some(1), Some(SideOrBoth::Both))]);
}

#[test]
fn inline_path_override_keeps_an_independent_ordinary_alias() {
    let path = "src/custom/support.rs";
    let root = "#[cfg(test)] #[path = \"custom\"] mod tests { mod support; }\n#[path = \"custom/support.rs\"] mod ordinary;\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), ("src/lib.rs", root), (path, HELPER_OLD)], &[(path, Some(HELPER_NEW))]);
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["ordinary"])),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["tests", "support"])),
    ]);
    assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[SideOrBoth::Both]);
    assert_placement_limits(&report, "src/lib.rs", LimitCode::ModulePathUnknown, &[]);
}

#[test]
fn inline_path_override_alias_rename_changes_only_the_old_and_new_placements() {
    let path = "src/custom/support.rs";
    let root = "#[cfg(test)] #[path = \"custom\"] mod tests { mod support; }\n";
    let new_root = root.replace("mod tests", "mod smoke");
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("src/lib.rs", root), (path, HELPER_OLD)],
        &[("src/lib.rs", Some(&new_root)), (path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Test]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), LIB, Some(&["tests", "support"])),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), LIB, Some(&["smoke", "support"])),
    ]);
    assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[SideOrBoth::Both]);
}

const ENGINE: &str = "[package]\nname = \"engine\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const ENGINE_LIB: Option<(TargetKind, &str)> = Some((TargetKind::Lib, "engine"));

#[test]
fn test_placement_crosses_into_another_packages_module_without_changing_owner() {
    let path = "engine/src/support.rs";
    let root = "#[path = \"../../engine/src/support.rs\"] mod support;\n";
    let repo = staged(
        &[("engine/Cargo.toml", ENGINE), ("engine/src/lib.rs", "mod support;\n"), (path, HELPER_OLD),
            ("app/Cargo.toml", PACKAGE), ("app/tests/check.rs", root)],
        &[(path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    let owners = report.files[0].owners.as_ref().expect("owned source");
    for owner in [&owners.old, &owners.new] {
        let owner = owner.as_ref().expect("owner on this side");
        assert_eq!(owner.package.as_deref(), Some("engine"));
        assert_eq!(owner.manifest, Some(GitPath::from("engine/Cargo.toml")));
    }
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("engine"), ENGINE_LIB, Some(&["support"])),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("check"), Some(&["support"])),
    ]);
    assert_placement_limits(&report, path, LimitCode::TargetUnknown, &[]);
}

#[test]
fn explicit_target_root_crosses_into_another_package() {
    let path = "engine/src/lib.rs";
    let app = format!("{PACKAGE}\n[[test]]\nname = \"check\"\npath = \"../{path}\"\n");
    let repo = staged(
        &[("engine/Cargo.toml", ENGINE), (path, HELPER_OLD), ("app/Cargo.toml", &app)],
        &[(path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("engine"), ENGINE_LIB, ROOT),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("check"), ROOT),
    ]);
}

#[test]
fn test_placement_reaches_ownerless_workspace_source() {
    let path = "shared/support.rs";
    let repo = staged(
        &[("Cargo.toml", "[workspace]\nmembers = [\"app\"]\n"), ("app/Cargo.toml", PACKAGE),
            ("app/tests/check.rs", "#[path = \"../../shared/support.rs\"] mod support;\n"), (path, HELPER_OLD)],
        &[(path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert!(report.files[0].owners.is_none());
    assert_roles(&report, "helper", &[Role::Test]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("check"), Some(&["support"])),
    ]);
    assert_placement_limits(&report, path, LimitCode::TargetUnknown, &[]);
    assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[]);
}

#[test]
fn owner_module_uncertainty_does_not_mask_a_proven_external_placement() {
    let path = "engine/src/support.rs";
    let repo = staged(
        &[("engine/Cargo.toml", ENGINE), ("engine/src/lib.rs", "#[cfg_attr(unix, path = \"support.rs\")] mod support;\n"),
            ("app/Cargo.toml", PACKAGE), ("app/tests/check.rs", "#[path = \"../../engine/src/support.rs\"] mod support;\n"),
            (path, HELPER_OLD)],
        &[(path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Test]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("check"), Some(&["support"])),
    ]);
    assert!(limited(&report, "engine/src/lib.rs", LimitCode::ModulePathUnknown));
}

#[test]
fn external_placement_remains_uncertain_when_consuming_manifest_becomes_unreadable() {
    let path = "engine/src/lib.rs";
    let app = format!("{PACKAGE}\n[[test]]\nname = \"check\"\npath = \"../{path}\"\n");
    let repo = staged(
        &[("engine/Cargo.toml", ENGINE), (path, HELPER_OLD), ("app/Cargo.toml", &app)],
        &[(path, Some(HELPER_NEW)), ("app/Cargo.toml", Some("[package\n"))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("engine"), ENGINE_LIB, ROOT),
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), target("check"), ROOT),
    ]);
    assert!(limited(&report, "app/Cargo.toml", LimitCode::StructuredComparisonUnavailable));
}

#[test]
fn same_named_consuming_packages_keep_distinct_placement_groups() {
    let path = "shared/check.rs";
    let manifest = |target| format!("{PACKAGE}\n[[test]]\nname = \"{target}\"\npath = \"../{path}\"\n");
    let left = |target| format!("{}\n[[test]]\nname = \"left\"\npath = \"../{path}\"\n", manifest(target));
    let before = left("before");
    let after = left("after");
    let stable = manifest("stable");
    let repo = staged(
        &[("one/Cargo.toml", &before), ("two/Cargo.toml", &stable), (path, HELPER_OLD)],
        &[("one/Cargo.toml", Some(&after)), (path, Some(HELPER_NEW))],
    );
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("before"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), target("after"), ROOT),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("left"), ROOT),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("stable"), ROOT),
    ]);
}

#[test]
fn unrelated_manifest_uncertainty_does_not_mask_known_external_removal() {
    let path = "engine/src/lib.rs";
    let app = format!("{PACKAGE}\n[[test]]\nname = \"check\"\npath = \"../{path}\"\n");
    let repo = staged(
        &[("engine/Cargo.toml", ENGINE), (path, HELPER_OLD), ("app/Cargo.toml", &app),
            ("unrelated/Cargo.toml", "[package\n")],
        &[(path, Some(HELPER_NEW)), ("app/Cargo.toml", Some(PACKAGE))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("engine"), ENGINE_LIB, ROOT),
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("check"), ROOT),
    ]);
}

#[test]
fn conditional_and_escaped_inline_paths_keep_the_ordinary_alias() {
    let path = "src/support.rs";
    let root = "#[cfg_attr(unix, path = \"other\")] mod conditional { mod support; }\n\
                #[path = \"\\x2e\"] mod escaped { mod support; }\n\
                mod support;\n";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("src/lib.rs", root), (path, HELPER_OLD),
            ("src/other/support.rs", ""), ("src/conditional/support.rs", "")],
        &[(path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["support"])),
    ]);
    assert_placement_limits(&report, "src/lib.rs", LimitCode::ModulePathUnknown, &[SideOrBoth::Old, SideOrBoth::New]);
    assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[]);
}

#[test]
fn ambiguous_conventional_path_preserves_a_separate_literal_placement() {
    let path = "src/support.rs";
    let root = "mod support;\n#[path = \"support.rs\"] mod ordinary;\n";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("src/lib.rs", root), (path, HELPER_OLD), ("src/support/mod.rs", "")],
        &[(path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["ordinary"])),
    ]);
    assert_placement_limits(&report, "src/lib.rs", LimitCode::ModulePathUnknown, &[SideOrBoth::Old, SideOrBoth::New]);
}

#[test]
fn circular_path_preserves_the_independent_module_and_reports_the_cut() {
    let path = "src/support.rs";
    let cycle = "#[path = \"support.rs\"] mod cycle;\n";
    let old = format!("{cycle}{HELPER_OLD}");
    let new = format!("{cycle}{HELPER_NEW}");
    let repo = staged(&[("Cargo.toml", PACKAGE), ("src/lib.rs", "mod support;\n"), (path, &old)], &[(path, Some(&new))]);
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["support"])),
    ]);
    assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[SideOrBoth::Old, SideOrBoth::New]);
}

#[test]
fn unreadable_alternate_module_leaves_the_existing_target_uncertain() {
    let path = "tests/support.rs";
    let alternate = "tests/support/mod.rs";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("tests/check.rs", "mod support;\n"), (path, HELPER_OLD)],
        &[(path, Some(HELPER_NEW)), (alternate, Some("fn helper() {}\n"))],
    );
    let hooks = CaptureHooks { fail_reads: vec![alternate.as_bytes().to_vec()], ..CaptureHooks::default() };
    let request = AnalysisRequest::new(&repo.root, Comparison::Worktree);
    let report = analyze_with_hooks(&request, &hooks);
    assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Partial);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), target("check"), Some(&["support"])),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("support"), ROOT),
    ]);
    assert_placement_limits(&report, "tests/check.rs", LimitCode::ModulePathUnknown, &[SideOrBoth::New]);
}

macro_rules! build_descendant_cases {
    ($($test:ident: $manifest:expr, $root_path:expr, $root:expr, $path:expr, $roles:expr, $conditional:expr;)*) => {
        $(
            #[test]
            fn $test() {
                let manifest = $manifest;
                let path = $path;
                let repo = staged(
                    &[("Cargo.toml", &manifest), ($root_path, $root), (path, HELPER_OLD)],
                    &[(path, Some(HELPER_NEW))],
                );
                let report = changes(&repo);
                assert_roles(&report, "helper", $roles);
                assert_candidates(&report, [
                    candidate(TestChangeKind::Modified, paired(path), Some("demo"), None, None),
                ]);
                assert_placement_limits(&report, path, LimitCode::BuildScript, &[SideOrBoth::Both]);
                assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, $conditional);
            }
        )*
    };
}

build_descendant_cases! {
    default_build_script_reaches_conventional_child: PACKAGE, "build.rs", "mod support;\nfn main() {}\n", "support.rs", &[Role::Production], &[];
    explicit_build_script_reaches_relocated_child: format!("{PACKAGE}build = \"ops/build.rs\"\n"),
        "ops/build.rs", "#[path = \"../common.rs\"] mod common;\nfn main() {}\n", "common.rs", &[Role::Production], &[];
    test_gated_build_route_preserves_its_gate: PACKAGE, "build.rs", "#[cfg(test)] mod support;\nfn main() {}\n", "support.rs", &[Role::Test], &[SideOrBoth::Both];
}

#[test]
fn build_script_and_ordinary_test_share_a_descendant() {
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"check\"\npath = \"build.rs\"\n");
    let path = "support.rs";
    let old = HELPER_OLD.replacen("fn helper", "pub fn helper", 1);
    let new = HELPER_NEW.replacen("fn helper", "pub fn helper", 1);
    let repo = staged(
        &[("Cargo.toml", &manifest), ("build.rs", "mod support;\nfn main() { support::helper(); }\n"), (path, &old)],
        &[(path, Some(&new))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("check"), Some(&["support"])),
    ]);
    assert_placement_limits(&report, path, LimitCode::BuildScript, &[SideOrBoth::Both]);
    assert_placement_limits(&report, path, LimitCode::TargetUnknown, &[]);
}

#[test]
fn build_descendant_qualifies_the_ordinary_crate_root_reexport() {
    let path = "src/lib.rs";
    let old = "pub fn helper() { 1; }\npub use crate::helper as old;\n";
    let new = "pub fn helper() { 2; }\npub use crate::helper as new;\n";
    let build = "#[path = \"src/lib.rs\"] mod child;\npub fn helper() {}\nfn main() {}\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), ("build.rs", build), (path, old)], &[(path, Some(new))]);
    let report = changes(&repo);
    assert_placement_limits(&report, path, LimitCode::BuildScript, &[SideOrBoth::Both]);
    let forwards: Vec<_> = report.relationships.iter()
        .filter(|effect| effect.evidence.as_ref().is_some_and(|evidence| evidence.reexport == Some(true)))
        .collect();
    assert_eq!(forwards.len(), 2);
    assert!(forwards.iter().all(|effect| effect.origin == Origin::Candidate
        && effect.evidence.as_ref().and_then(|evidence| evidence.confidence) == Some(Confidence::Unresolved)));
}

#[test]
fn module_placement_combines_test_and_production_aliases() {
    let path = "src/support.rs";
    let root = "#[cfg(test)]\n#[path = \"support.rs\"]\nmod tests;\n#[path = \"support.rs\"]\nmod production;\n";
    let repo = staged(&[("Cargo.toml", PACKAGE), ("src/lib.rs", root), (path, HELPER_OLD)], &[(path, Some(HELPER_NEW))]);
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_roles(&report, "check", &[Role::Test]);
    assert_candidates(&report, ["production", "tests"].map(|name| {
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&[name]))
    }));
    assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[SideOrBoth::Both]);
}

#[test]
fn module_placement_gate_change_only_limits_its_own_side() {
    let root = "src/lib.rs";
    let path = "src/support.rs";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), (root, "mod support;\n"), (path, HELPER_OLD)],
        &[(root, Some("#[cfg(test)]\nmod support;\n")), (path, Some(HELPER_NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_candidates(&report, [candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["support"]))]);
    assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[SideOrBoth::New]);
}

#[test]
fn module_placement_gate_change_does_not_change_an_unchanged_test_identity() {
    let root = "src/lib.rs";
    let path = "src/support.rs";
    let helper_changed = HELPER_OLD.replacen("{ 1;", "{ 2;", 1);
    let repo = staged(
        &[("Cargo.toml", PACKAGE), (root, "mod support;\n"), (path, HELPER_OLD)],
        &[(root, Some("#[cfg(test)]\nmod support;\n")), (path, Some(&helper_changed))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_roles(&report, "check", &[Role::Test]);
    assert_candidates(&report, []);
    assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[SideOrBoth::New]);
}

#[test]
fn module_placement_preserves_unresolved_cfg_attr_path() {
    let path = "src/support.rs";
    let root = "src/lib.rs";
    let source = "#[cfg_attr(unix, path = \"alternate.rs\")]\nmod support;\n";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), (root, source), ("src/alternate.rs", OLD), (path, HELPER_OLD)],
        &[(path, Some(HELPER_NEW)), ("src/alternate.rs", Some(NEW))],
    );
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production]);
    assert_candidates(&report, [path, "src/alternate.rs"].map(|path| {
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, None)
    }));
    assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[]);
    let limits: Vec<_> = report.limits.iter().filter(|limit| {
        limit.code == LimitCode::ModulePathUnknown && limit.path.as_ref().and_then(GitPath::as_utf8) == Some(path)
    }).map(|limit| (limit.analysis, limit.side.unwrap())).collect();
    assert_eq!(limits, [
        (Analysis::Cargo, SideOrBoth::Old),
        (Analysis::Cargo, SideOrBoth::New),
        (Analysis::Source, SideOrBoth::Both),
    ]);
}

#[test]
fn module_placement_nested_cfg_attr_path_is_unknown() {
    let path = "src/support.rs";
    let root = "src/lib.rs";
    let source = "#[r#cfg_attr(unix, cfg_attr(target_pointer_width = \"64\", r#path = \"alternate.rs\"))]\nmod support;\n";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), (root, source), ("src/alternate.rs", OLD), (path, OLD)],
        &[(path, Some(NEW)), ("src/alternate.rs", Some(NEW))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [path, "src/alternate.rs"].map(|path| {
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, None)
    }));
    assert!(report.limits.iter().any(|limit| {
        limit.code == LimitCode::ModulePathUnknown && limit.path.as_ref().and_then(GitPath::as_utf8) == Some(root)
    }));
}

#[test]
fn module_placement_inner_gates_locate_same_file_changes_only_within_scope() {
    let root = "src/lib.rs";
    let old = "#![cfg(unix)]\nmod gated {\n    #![cfg(test)]\n    fn helper() { 1; }\n}\nfn independent() { 1; }\n";
    let new = old.replace("helper() { 1", "helper() { 2").replace("independent() { 1", "independent() { 2");
    let repo = staged(&[("Cargo.toml", PACKAGE), (root, old)], &[(root, Some(&new))]);
    let conditional_lines = |report: &Report| {
        report.limits.iter().filter(|limit| {
            limit.code == LimitCode::ConditionalCompilation && limit.side == Some(SideOrBoth::Both)
                && limit.path.as_ref().and_then(GitPath::as_utf8) == Some(root)
        }).map(|limit| limit.location.expect("written inner attribute").start.line).collect::<Vec<_>>()
    };
    let report = changes(&repo);
    assert_roles(&report, "gated::helper", &[Role::Test]);
    assert_roles(&report, "independent", &[Role::Production]);
    assert_eq!(conditional_lines(&report), [1, 3]);

    repo.write(root, &old.replace("independent() { 1", "independent() { 2"));
    repo.git(&["add", "-A"]);
    let report = changes(&repo);
    assert_eq!(conditional_lines(&report), [1]);
}

#[test]
fn module_placement_example_and_library_share_roles_and_candidate() {
    let path = "src/lib.rs";
    let manifest = format!("{PACKAGE}\n[[example]]\nname = \"probe\"\npath = \"{path}\"\n");
    let repo = staged(&[("Cargo.toml", &manifest), (path, HELPER_OLD)], &[(path, Some(HELPER_NEW))]);
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    let mut expected = candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, ROOT);
    expected.targets.push(TestTarget { kind: TargetKind::Example, name: "probe".to_owned() });
    assert_candidates(&report, [expected]);
}

#[test]
fn module_placement_conventional_targets_keep_their_roles() {
    let paths = ["src/support.rs", "examples/probe.rs", "benches/probe.rs", "tests/probe.rs"];
    let mut before = vec![("Cargo.toml", PACKAGE), ("src/lib.rs", "mod support;\n")];
    before.extend(paths.map(|path| (path, HELPER_OLD)));
    let repo = staged(&before, &paths.map(|path| (path, Some(HELPER_NEW))));
    let report = changes(&repo);
    for (path, role) in paths.into_iter().zip([Role::Production, Role::Test, Role::Test, Role::Test]) {
        let helper = report.declarations.iter().find(|decl| {
            decl.name == "helper" && decl.new_path.as_ref().and_then(GitPath::as_utf8) == Some(path)
        }).expect("helper in target");
        assert_eq!(helper.roles, [role]);
        assert_placement_limits(&report, path, LimitCode::ConditionalCompilation, &[]);
    }
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, paired(paths[0]), Some("demo"), LIB, Some(&["support"])),
        candidate(TestChangeKind::Modified, paired(paths[1]), Some("demo"), Some((TargetKind::Example, "probe")), ROOT),
        candidate(TestChangeKind::Modified, paired(paths[2]), Some("demo"), Some((TargetKind::Bench, "probe")), ROOT),
        candidate(TestChangeKind::Modified, paired(paths[3]), Some("demo"), target("probe"), ROOT),
    ]);
}

#[test]
fn build_script_shared_with_test_retains_both_roles_and_known_root() {
    let path = "build.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"probe\"\npath = \"{path}\"\n");
    let repo = staged(&[("Cargo.toml", &manifest), (path, HELPER_OLD)], &[(path, Some(HELPER_NEW))]);
    let report = changes(&repo);
    assert_roles(&report, "helper", &[Role::Production, Role::Test]);
    assert_roles(&report, "check", &[Role::Test]);
    assert_candidates(&report, [candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("probe"), ROOT)]);
    assert_placement_limits(&report, path, LimitCode::BuildScript, &[SideOrBoth::Both]);
    assert_placement_limits(&report, path, LimitCode::TargetUnknown, &[]);
    assert_placement_limits(&report, path, LimitCode::ModulePathUnknown, &[]);
}

#[test]
fn build_script_does_not_mask_known_addition_or_removal_of_shared_target() {
    let path = "ops/build.rs";
    let standalone = format!("{PACKAGE}build = \"{path}\"\n");
    let shared = format!("{standalone}\n[[test]]\nname = \"probe\"\npath = \"{path}\"\n");
    for (before, after, change, paths, unresolved) in [
        (&standalone, &shared, TestChangeKind::Added, (None, Some(path)), (Some(path), None)),
        (&shared, &standalone, TestChangeKind::Removed, (Some(path), None), (None, Some(path))),
    ] {
        let repo = staged(&[("Cargo.toml", before), (path, HELPER_OLD)], &[("Cargo.toml", Some(after)), (path, Some(HELPER_NEW))]);
        let report = changes(&repo);
        assert_candidates(&report, [
            candidate(change, paths, Some("demo"), target("probe"), ROOT),
            candidate(TestChangeKind::Modified, unresolved, Some("demo"), None, None),
        ]);
        assert_placement_limits(&report, path, LimitCode::BuildScript, &[SideOrBoth::Both]);
    }
}

fn limited(report: &Report, path: &str, code: LimitCode) -> bool {
    report.limits.iter().any(|limit| {
        limit.code == code && limit.side == Some(SideOrBoth::New)
            && limit.path.as_ref().and_then(GitPath::as_utf8) == Some(path)
    })
}

#[test]
fn exact_conventional_rename_keeps_the_declaration_and_changes_the_test_identity() {
    let (from, to) = ("tests/probe.rs", "tests/smoke.rs");
    let repo = staged(&[("Cargo.toml", PACKAGE), (from, OLD)], &[(from, None), (to, Some(OLD))]);
    let request = AnalysisRequest::new(&repo.root, Comparison::Staged);
    let (report, parses) = analyze_recording_parses(&request);

    assert_schema_valid(&report);
    assert_eq!(report, changes(&repo));
    assert_eq!(parses.iter().filter(|(parser, bytes)| *parser == Parser::Rust && bytes == OLD.as_bytes()).count(), 1);
    let analyzed: Vec<_> = parses.iter().filter_map(|(parser, bytes)| {
        (*parser == Parser::RustAnalysis).then_some(bytes.as_slice())
    }).collect();
    assert_eq!(analyzed, [OLD.as_bytes()]);
    assert_eq!(report.files.len(), 1);
    assert_eq!(report.files[0].kind, FileKind::Renamed);
    assert_eq!(report.declarations.len(), 1);
    assert_eq!(report.declarations[0].change, DeclarationChangeKind::Unchanged);
    assert!(report.relationships.is_empty());
    assert_candidates(&report, [
        candidate(TestChangeKind::Removed, (Some(from), None), Some("demo"), target("probe"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(to)), Some("demo"), target("smoke"), ROOT),
    ]);
}

#[test]
fn exact_module_rename_combines_file_and_inline_module_names() {
    let (from, to) = ("src/probe.rs", "src/smoke.rs");
    let source = "mod nested {\n#[test]\nfn check() {}\n}\n";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("src/lib.rs", "mod probe;\n"), (from, source)],
        &[("src/lib.rs", Some("mod smoke;\n")), (from, None), (to, Some(source))],
    );
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(from), None), Some("demo"), LIB, Some(&["probe", "nested"])),
        candidate(TestChangeKind::Added, (None, Some(to)), Some("demo"), LIB, Some(&["smoke", "nested"])),
    ]);
}

#[test]
fn edited_test_with_renamed_explicit_target_has_one_record_per_side() {
    let path = "custom/test.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"before\"\npath = \"{path}\"\n");
    let renamed = manifest.replace("\"before\"", "\"after\"");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&renamed)), (path, Some(NEW))]);
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("before"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), target("after"), ROOT),
    ]);
}

#[test]
fn edited_test_with_renamed_package_has_one_record_per_side() {
    let path = "src/lib.rs";
    let manifest = format!("{PACKAGE}\n[lib]\nname = \"fixed\"\n");
    let renamed = manifest.replace("\"demo\"", "\"renamed\"");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&renamed)), (path, Some(NEW))]);
    let lib = Some((TargetKind::Lib, "fixed"));
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), lib, ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("renamed"), lib, ROOT),
    ]);
}

#[test]
fn changing_target_kind_changes_identity_even_with_a_stable_name() {
    let path = "custom/test.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"probe\"\npath = \"{path}\"\n");
    let bench = manifest.replace("[[test]]", "[[bench]]");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&bench)), (path, Some(NEW))]);
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("probe"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), Some((TargetKind::Bench, "probe")), ROOT),
    ]);
}

#[test]
fn exact_move_between_same_named_packages_changes_ownership() {
    let (from, to) = ("one/tests/probe.rs", "two/tests/probe.rs");
    let repo = staged(
        &[("one/Cargo.toml", PACKAGE), ("two/Cargo.toml", PACKAGE), (from, OLD)],
        &[(from, None), (to, Some(OLD))],
    );
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(from), None), Some("demo"), target("probe"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(to)), Some("demo"), target("probe"), ROOT),
    ]);
}

#[test]
fn edited_shared_test_pairs_stable_target_beside_the_renamed_one() {
    let path = "src/lib.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"before\"\npath = \"{path}\"\n");
    let renamed = manifest.replace("\"before\"", "\"after\"");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&renamed)), (path, Some(NEW))]);
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, ROOT),
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("before"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), target("after"), ROOT),
    ]);
}

#[test]
fn exact_move_preserves_explicit_target_name() {
    let (from, to) = ("tests/probe.rs", "custom/test.rs");
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"fixed\"\npath = \"{from}\"\n");
    let moved = manifest.replace(from, to);
    let repo = staged(
        &[("Cargo.toml", &manifest), (from, OLD)],
        &[("Cargo.toml", Some(&moved)), (from, None), (to, Some(OLD))],
    );
    let report = changes(&repo);
    assert!(report.test_changes.is_empty());
    assert_eq!(report.declarations.len(), 1);
    assert_eq!(report.declarations[0].change, DeclarationChangeKind::Unchanged);
}

#[test]
fn exact_move_preserves_literal_module_alias() {
    let (from, to) = ("src/probe.rs", "src/smoke.rs");
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("src/lib.rs", "#[path = \"probe.rs\"]\nmod fixed;\n"), (from, OLD)],
        &[("src/lib.rs", Some("#[path = \"smoke.rs\"]\nmod fixed;\n")), (from, None), (to, Some(OLD))],
    );
    let report = changes(&repo);
    assert!(report.test_changes.is_empty());
    let test = report.declarations.iter().find(|declaration| declaration.name == "check").expect("paired test");
    assert_eq!(test.change, DeclarationChangeKind::Unchanged);
}

#[test]
fn body_edit_preserves_identity_and_paths() {
    let path = "src/lib.rs";
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, OLD)], &[(path, Some(NEW))]);
    assert_candidates(&changes(&repo), [candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, ROOT)]);
}

#[test]
fn attribute_removal_reports_only_the_removed_candidate() {
    let path = "src/lib.rs";
    let repo = staged(&[("Cargo.toml", PACKAGE), (path, OLD)], &[(path, Some("fn check() { 1; }\n"))]);
    assert_candidates(
        &changes(&repo),
        [candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), LIB, ROOT)],
    );
}

#[test]
fn a_manifest_edit_does_not_select_unmodified_test_files() {
    let path = "custom/test.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"before\"\npath = \"{path}\"\n");
    let renamed = manifest.replace("\"before\"", "\"after\"");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&renamed))]);
    let report = changes(&repo);
    assert!(report.test_changes.is_empty() && report.declarations.is_empty());
    assert_eq!(report.files.len(), 1);
}

#[test]
fn edited_test_beside_rejected_autotests_preserves_each_sides_evidence() {
    let path = "tests/probe.rs";
    let manifest = format!("{PACKAGE}autotests = true\n");
    let rejected = manifest.replace("autotests = true", "autotests = 123");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&rejected)), (path, Some(NEW))]);
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), target("probe"), ROOT),
        candidate(TestChangeKind::Modified, (None, Some(path)), Some("demo"), None, None),
    ]);
    assert!(limited(&report, path, LimitCode::TargetUnknown));
    assert!(limited(&report, path, LimitCode::ModulePathUnknown));
}

#[test]
fn edited_test_beside_disabled_autotests_can_establish_absence() {
    let path = "tests/probe.rs";
    let manifest = format!("{PACKAGE}autotests = true\n");
    let disabled = manifest.replace("autotests = true", "autotests = false");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&disabled)), (path, Some(NEW))]);
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("probe"), ROOT),
        candidate(TestChangeKind::Modified, (None, Some(path)), Some("demo"), None, None),
    ]);
}

#[test]
fn one_unresolved_kind_does_not_hide_an_independent_target_rename() {
    let path = "src/main.rs";
    let manifest = format!("{PACKAGE}autobins = true\n[[test]]\nname = \"before\"\npath = \"{path}\"\n");
    let edited = manifest.replace("autobins = true", "autobins = 123").replace("\"before\"", "\"after\"");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&edited)), (path, Some(NEW))]);
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), Some((TargetKind::Bin, "demo")), ROOT),
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("before"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), target("after"), ROOT),
    ]);
    assert!(limited(&report, path, LimitCode::TargetUnknown));
}

#[test]
fn edited_test_with_new_unresolved_module_keeps_the_old_known_path() {
    let path = "src/probe.rs";
    let repo = staged(
        &[("Cargo.toml", PACKAGE), ("src/lib.rs", "mod probe;\n"), (path, OLD)],
        &[("src/lib.rs", Some("#[path = \"missing.rs\"]\nmod probe;\n")), (path, Some(NEW))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), LIB, Some(&["probe"])),
        candidate(TestChangeKind::Modified, (None, Some(path)), Some("demo"), LIB, None),
    ]);
    assert!(limited(&report, path, LimitCode::ModulePathUnknown));
}

#[test]
fn unplaced_library_module_does_not_break_a_stable_integration_identity() {
    let path = "src/probe.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"fixed\"\npath = \"{path}\"\n");
    let repo = staged(
        &[("Cargo.toml", &manifest), ("src/lib.rs", "mod probe;\n"), (path, OLD)],
        &[("src/lib.rs", Some("#[path = \"missing.rs\"]\nmod probe;\n")), (path, Some(NEW))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), LIB, Some(&["probe"])),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("fixed"), ROOT),
    ]);
    assert!(limited(&report, "src/lib.rs", LimitCode::ModulePathUnknown));
}

#[test]
fn suppressed_root_retains_uncertainty_for_tests_in_its_modules() {
    let path = "src/probe.rs";
    let manifest = format!("{PACKAGE}autobins = true\n");
    let rejected = manifest.replace("autobins = true", "autobins = 123");
    let repo = staged(
        &[("Cargo.toml", &manifest), ("src/lib.rs", "mod probe;\n"), ("src/main.rs", "mod probe;\n"), (path, OLD)],
        &[("Cargo.toml", Some(&rejected)), (path, Some(NEW))],
    );
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), Some((TargetKind::Bin, "demo")), Some(&["probe"])),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, Some(&["probe"])),
    ]);
    assert!(limited(&report, "Cargo.toml", LimitCode::TargetUnknown));
}

#[test]
fn rejected_package_name_does_not_erase_the_known_side() {
    let path = "src/lib.rs";
    let manifest = format!("{PACKAGE}\n[lib]\nname = \"fixed\"\n");
    let rejected = manifest.replace("\"demo\"", "123");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&rejected)), (path, Some(NEW))]);
    let lib = Some((TargetKind::Lib, "fixed"));
    assert_candidates(&changes(&repo), [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), lib, ROOT),
        candidate(TestChangeKind::Modified, (None, Some(path)), None, lib, ROOT),
    ]);
}

#[test]
fn unreadable_library_root_locates_module_uncertainty_beside_a_stable_target() {
    let path = "src/probe.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"fixed\"\npath = \"{path}\"\n");
    let repo = staged(
        &[("Cargo.toml", &manifest), ("src/lib.rs", "mod probe;\n"), (path, OLD)],
        &[(path, Some(NEW))],
    );
    std::fs::write(repo.root.join("src/lib.rs"), [0xff]).expect("write a root that cannot be parsed");
    repo.git(&["add", "src/lib.rs"]);
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), LIB, Some(&["probe"])),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), target("fixed"), ROOT),
    ]);
    assert!(limited(&report, "src/lib.rs", LimitCode::ModulePathUnknown));
    assert!(limited(&report, "src/lib.rs", LimitCode::InvalidUtf8Source));
}

#[test]
fn rejected_named_explicit_path_does_not_hide_independent_same_kind_changes() {
    let path = "custom/test.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"uncertain\"\npath = \"{path}\"\n\n[[test]]\nname = \"before\"\npath = \"{path}\"\n");
    let edited = manifest
        .replacen(&format!("path = \"{path}\""), "path = 123", 1)
        .replace("\"before\"", "\"after\"");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&edited)), (path, Some(NEW))]);
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), target("uncertain"), ROOT),
        candidate(TestChangeKind::Removed, (Some(path), None), Some("demo"), target("before"), ROOT),
        candidate(TestChangeKind::Added, (None, Some(path)), Some("demo"), target("after"), ROOT),
    ]);
    assert!(limited(&report, "Cargo.toml", LimitCode::TargetUnknown));
}

#[test]
fn unreadable_target_list_keeps_a_former_explicit_placement_uncertain() {
    let path = "src/lib.rs";
    let manifest = format!("{PACKAGE}\n[[test]]\nname = \"explicit\"\npath = \"{path}\"\n");
    let rejected = format!("test = [123]\n{PACKAGE}");
    let repo = staged(&[("Cargo.toml", &manifest), (path, OLD)], &[("Cargo.toml", Some(&rejected)), (path, Some(NEW))]);
    let report = changes(&repo);
    assert_candidates(&report, [
        candidate(TestChangeKind::Modified, (Some(path), None), Some("demo"), target("explicit"), ROOT),
        candidate(TestChangeKind::Modified, paired(path), Some("demo"), LIB, ROOT),
    ]);
    assert!(limited(&report, "Cargo.toml", LimitCode::TargetUnknown));
}
