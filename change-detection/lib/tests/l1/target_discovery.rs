//! Cargo target discovery and its side-local test candidates.

use change_detection::Comparison;
use change_detection::report::{Analysis, DiagnosticCode, LimitCode, Report, SideOrBoth, TargetKind};

use crate::common::Repo;

const PACKAGE: &str = "[package]\nname = \"my-app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const TEST: &str = "#[test]\nfn candidate() {}\n";

fn staged(manifest: &str, paths: &[&str]) -> Report {
    let repo = Repo::new();
    repo.write("Cargo.toml", manifest);
    for path in paths {
        repo.write(path, TEST);
    }
    repo.git(&["add", "-A"]);
    let report = repo.analyze(Comparison::Staged);
    assert_eq!(report.exit_code(), 0, "{report:#?}");
    report
}

fn target_limit(report: &Report, path: &str) -> bool {
    report.limits.iter().any(|limit| {
        limit.code == LimitCode::TargetUnknown
            && limit.analysis == Analysis::Cargo
            && limit.side == Some(SideOrBoth::New)
            && limit.path.as_ref().and_then(|path| path.as_utf8()) == Some(path)
    })
}

fn identity(report: &Report, path: &str, expected: &[(TargetKind, &str)], unknown: bool) {
    let mut tests = report.test_changes.iter().filter(|test| test.new_path.as_ref().and_then(|path| path.as_utf8()) == Some(path));
    let test = tests.next().expect("a candidate is retained");
    assert!(tests.next().is_none(), "{report:#?}");
    assert!(test.old_path.is_none(), "{test:#?}");
    let targets: Vec<_> = test.targets.iter().map(|target| (target.kind, target.name.as_str())).collect();
    assert_eq!(targets, expected, "{path}: {report:#?}");
    assert_eq!(test.module_path.as_deref(), (!expected.is_empty()).then_some(&[][..]), "{test:#?}");
    assert_eq!(target_limit(report, path), unknown, "{report:#?}");
}

fn diagnostic(report: &Report, code: DiagnosticCode, field: &[&str]) {
    assert!(report.diagnostics.iter().any(|diagnostic| {
        diagnostic.code == code
            && diagnostic.operation == Analysis::Cargo
            && diagnostic.side == Some(SideOrBoth::New)
            && diagnostic.path.as_ref().and_then(|path| path.as_utf8()) == Some("Cargo.toml")
            && diagnostic.field.as_deref().is_some_and(|got| got == field)
            && diagnostic.location.is_some()
    }), "{report:#?}");
}

macro_rules! auto_flags {
    ($($module:ident: $flag:literal, $kind:ident, $target:literal, $path:literal;)+) => {
        $(
            mod $module {
                use super::*;

                #[test]
                fn omitted_defaults_to_enabled() {
                    let report = staged(PACKAGE, &[$path]);
                    assert!(report.diagnostics.is_empty(), "{report:#?}");
                    identity(&report, $path, &[(TargetKind::$kind, $target)], false);
                }

                #[test]
                fn true_enables() {
                    let report = staged(concat!("[package]\nname = \"my-app\"\nedition = \"2021\"\n", $flag, " = true\n"), &[$path]);
                    assert!(report.diagnostics.is_empty(), "{report:#?}");
                    identity(&report, $path, &[(TargetKind::$kind, $target)], false);
                }

                #[test]
                fn false_disables() {
                    let report = staged(concat!("[package]\nname = \"my-app\"\nedition = \"2021\"\n", $flag, " = false\n"), &[$path]);
                    assert!(report.diagnostics.is_empty(), "{report:#?}");
                    assert!(!target_limit(&report, "Cargo.toml"), "{report:#?}");
                    identity(&report, $path, &[], true);
                }

                #[test]
                fn string_is_not_a_flag() {
                    let report = staged(concat!("[package]\nname = \"my-app\"\nedition = \"2021\"\n", $flag, " = \"false\"\n"), &[$path]);
                    diagnostic(&report, DiagnosticCode::InvalidField, &["package", $flag]);
                    assert!(target_limit(&report, "Cargo.toml"), "{report:#?}");
                    identity(&report, $path, &[], true);
                }

                #[test]
                fn empty_string_is_not_an_omitted_flag() {
                    let report = staged(concat!("[package]\nname = \"my-app\"\nedition = \"2021\"\n", $flag, " = \"\"\n"), &[$path]);
                    diagnostic(&report, DiagnosticCode::InvalidField, &["package", $flag]);
                    assert!(target_limit(&report, "Cargo.toml"), "{report:#?}");
                    identity(&report, $path, &[], true);
                }
            }
        )+
    }
}

auto_flags! {
    autolib: "autolib", Lib, "my_app", "src/lib.rs";
    autobins: "autobins", Bin, "my-app", "src/main.rs";
    autoexamples: "autoexamples", Example, "sample", "examples/sample.rs";
    autotests: "autotests", Test, "probe", "tests/probe.rs";
    autobenches: "autobenches", Bench, "probe", "benches/probe.rs";
}

macro_rules! target_lists {
    ($($module:ident: $key:literal, $kind:ident, $path:literal;)+) => {
        $(
            mod $module {
                use super::*;

                #[test]
                fn invalid_field() {
                    let report = staged(&format!("{} = 123\n{PACKAGE}", $key), &[$path]);
                    diagnostic(&report, DiagnosticCode::InvalidField, &[$key]);
                    assert!(target_limit(&report, "Cargo.toml"), "{report:#?}");
                    identity(&report, $path, &[], true);
                }

                #[test]
                fn all_elements_rejected() {
                    let report = staged(&format!("{} = [123]\n{PACKAGE}", $key), &[$path]);
                    diagnostic(&report, DiagnosticCode::InvalidElement, &[$key]);
                    assert!(target_limit(&report, "Cargo.toml"), "{report:#?}");
                    identity(&report, $path, &[], true);
                }

                #[test]
                fn empty_list_keeps_discovery() {
                    let report = staged(&format!("{} = []\n{PACKAGE}", $key), &[$path]);
                    assert!(report.diagnostics.is_empty() && !target_limit(&report, "Cargo.toml"), "{report:#?}");
                    identity(&report, $path, &[(TargetKind::$kind, "probe")], false);
                }

                #[test]
                fn mixed_elements_keep_the_explicit_target() {
                    let report = staged(
                        &format!("{} = [123, {{ name = \"explicit\", path = \"src/custom.rs\" }}]\n{PACKAGE}", $key),
                        &[$path, "src/custom.rs"],
                    );
                    diagnostic(&report, DiagnosticCode::InvalidElement, &[$key]);
                    identity(&report, $path, &[], true);
                    identity(&report, "src/custom.rs", &[(TargetKind::$kind, "explicit")], false);
                }
            }
        )+
    }
}

target_lists! {
    bins: "bin", Bin, "src/bin/probe.rs";
    examples: "example", Example, "examples/probe.rs";
    tests: "test", Test, "tests/probe.rs";
    benches: "bench", Bench, "benches/probe.rs";
}

#[test]
fn malformed_library_table_withholds_default_library() {
    let report = staged(&format!("lib = false\n{PACKAGE}"), &["src/lib.rs"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["lib"]);
    assert!(target_limit(&report, "Cargo.toml"), "{report:#?}");
    identity(&report, "src/lib.rs", &[], true);
}

#[test]
fn rejected_library_name_withholds_default_library() {
    let report = staged(&format!("{PACKAGE}\n[lib]\nname = 123\npath = \"src/lib.rs\"\n"), &["src/lib.rs"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["lib", "name"]);
    identity(&report, "src/lib.rs", &[], true);
}

#[test]
fn rejected_library_path_withholds_default_library() {
    let report = staged(&format!("{PACKAGE}\n[lib]\nname = \"custom\"\npath = \"\"\n"), &["src/lib.rs"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["lib", "path"]);
    identity(&report, "src/lib.rs", &[], true);
}

fn explicit_test_identity(edit: &str) -> Report {
    staged(
        &format!("{PACKAGE}\n[[test]]\n{edit}\n[[test]]\nname = \"explicit\"\npath = \"src/custom.rs\"\n"),
        &["tests/probe.rs", "tests/solo.rs", "src/custom.rs"],
    )
}

#[test]
fn rejected_name_reserves_known_root() {
    let report = explicit_test_identity("name = 123\npath = \"tests/probe.rs\"\n");
    diagnostic(&report, DiagnosticCode::InvalidField, &["test", "0", "name"]);
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "tests/solo.rs", &[(TargetKind::Test, "solo")], false);
    identity(&report, "src/custom.rs", &[(TargetKind::Test, "explicit")], false);
}

#[test]
fn rejected_path_reserves_known_name() {
    let report = explicit_test_identity("name = \"probe\"\npath = 123\n");
    diagnostic(&report, DiagnosticCode::InvalidField, &["test", "0", "path"]);
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "tests/solo.rs", &[(TargetKind::Test, "solo")], false);
    identity(&report, "src/custom.rs", &[(TargetKind::Test, "explicit")], false);
}

#[test]
fn omitted_name_does_not_default_for_tests() {
    let report = explicit_test_identity("path = \"tests/probe.rs\"\n");
    assert!(report.diagnostics.is_empty() && target_limit(&report, "Cargo.toml"), "{report:#?}");
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "tests/solo.rs", &[(TargetKind::Test, "solo")], false);
}

#[test]
fn absent_captured_explicit_root_does_not_restore_the_convention() {
    let report = explicit_test_identity("name = \"probe\"\npath = \"tests/missing.rs\"\n");
    assert!(report.diagnostics.is_empty() && target_limit(&report, "Cargo.toml"), "{report:#?}");
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "tests/solo.rs", &[(TargetKind::Test, "solo")], false);
}

#[test]
fn unreadable_name_and_root_withhold_conventional_roots() {
    let report = explicit_test_identity("name = \"\"\npath = \"\"\n");
    diagnostic(&report, DiagnosticCode::InvalidField, &["test", "0", "name"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["test", "0", "path"]);
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "tests/solo.rs", &[], true);
    identity(&report, "src/custom.rs", &[(TargetKind::Test, "explicit")], false);
}

fn edition_case(edition: &str, auto: &str, known: bool, unknown_manifest: bool) -> Report {
    let report = staged(
        &format!("[package]\nname = \"my-app\"\nedition = {edition}\n{auto}\n[[test]]\nname = \"explicit\"\npath = \"src/custom.rs\"\n"),
        &["tests/probe.rs", "src/custom.rs"],
    );
    let expected: &[_] = if known { &[(TargetKind::Test, "probe")] } else { &[] };
    identity(&report, "tests/probe.rs", expected, !known);
    identity(&report, "src/custom.rs", &[(TargetKind::Test, "explicit")], false);
    assert_eq!(target_limit(&report, "Cargo.toml"), unknown_manifest, "{report:#?}");
    report
}

#[test]
fn declared_targets_disable_omitted_auto_in_2015() {
    edition_case("\"2015\"", "", false, false);
}

#[test]
fn declared_targets_keep_omitted_auto_enabled_in_2021() {
    edition_case("\"2021\"", "", true, false);
}

#[test]
fn unknown_edition_withholds_edition_dependent_default() {
    edition_case("\"2099\"", "", false, true);
}

#[test]
fn rejected_edition_withholds_edition_dependent_default() {
    let report = edition_case("123", "", false, true);
    diagnostic(&report, DiagnosticCode::InvalidField, &["package", "edition"]);
}

#[test]
fn explicit_auto_bypasses_unknown_edition_default() {
    edition_case("\"2099\"", "autotests = true", true, false);
}

#[test]
fn unknown_edition_has_same_default_when_no_target_is_explicit() {
    let report = staged(&PACKAGE.replace("2021", "2099"), &["tests/probe.rs"]);
    identity(&report, "tests/probe.rs", &[(TargetKind::Test, "probe")], false);
    assert!(!target_limit(&report, "Cargo.toml"), "{report:#?}");
}

#[test]
fn malformed_auto_flag_preserves_explicit_target() {
    let report = explicit_test_identity("name = \"probe\"\npath = \"tests/probe.rs\"\n");
    identity(&report, "tests/probe.rs", &[(TargetKind::Test, "probe")], false);
    let report = staged(
        &format!("{PACKAGE}autotests = 123\n[[test]]\nname = \"explicit\"\npath = \"src/custom.rs\"\n"),
        &["tests/probe.rs", "src/custom.rs"],
    );
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "src/custom.rs", &[(TargetKind::Test, "explicit")], false);
}

#[test]
fn malformed_autobins_withholds_package_and_filename_defaults() {
    let report = staged(&format!("{PACKAGE}autobins = 123\n"), &["src/main.rs", "src/bin/probe.rs"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["package", "autobins"]);
    identity(&report, "src/main.rs", &[], true);
    identity(&report, "src/bin/probe.rs", &[], true);
}

#[test]
fn rejected_package_name_only_withholds_names_that_depend_on_it() {
    let manifest = PACKAGE.replace("name = \"my-app\"", "name = 123");
    let report = staged(&manifest, &["src/lib.rs", "src/main.rs", "src/bin/probe.rs"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["package", "name"]);
    identity(&report, "src/lib.rs", &[], true);
    identity(&report, "src/main.rs", &[], true);
    identity(&report, "src/bin/probe.rs", &[(TargetKind::Bin, "probe")], false);
}

#[test]
fn rejected_kind_reports_uncertainty_beside_a_known_target_on_the_same_root() {
    let report = staged(&format!("{PACKAGE}autobins = 123\n[[test]]\nname = \"explicit\"\npath = \"src/main.rs\"\n"), &["src/main.rs"]);
    identity(&report, "src/main.rs", &[(TargetKind::Test, "explicit")], true);
}

#[test]
fn missing_target_and_module_path_both_remain_visible() {
    let repo = Repo::new();
    repo.write("Cargo.toml", &format!("{PACKAGE}autotests = 123\n"));
    repo.write("src/lib.rs", "#[path = \"missing.rs\"]\nmod missing;\n");
    repo.write("tests/probe.rs", "fn helper() {}\n");
    repo.git(&["add", "-A"]);

    let report = repo.analyze(Comparison::Staged);
    assert!(target_limit(&report, "tests/probe.rs"), "{report:#?}");
    assert!(report.limits.iter().any(|limit| {
        limit.code == LimitCode::ModulePathUnknown
            && limit.analysis == Analysis::Cargo
            && limit.side == Some(SideOrBoth::New)
            && limit.path.as_ref().and_then(|path| path.as_utf8()) == Some("tests/probe.rs")
    }), "{report:#?}");
    assert!(report.test_changes.is_empty(), "{report:#?}");
}

#[test]
fn required_features_rejection_does_not_change_the_source_identity() {
    let report = explicit_test_identity("name = \"probe\"\npath = \"tests/probe.rs\"\nrequired-features = [\"feature\", 123]\n");
    diagnostic(&report, DiagnosticCode::InvalidElement, &["test", "0", "required-features"]);
    identity(&report, "tests/probe.rs", &[(TargetKind::Test, "probe")], false);
    identity(&report, "src/custom.rs", &[(TargetKind::Test, "explicit")], false);
}

#[test]
fn invalid_build_setting_does_not_fall_back_to_build_rs() {
    let report = staged(&format!("{PACKAGE}build = 123\n"), &["build.rs", "src/lib.rs"]);
    diagnostic(&report, DiagnosticCode::InvalidField, &["package", "build"]);
    assert!(!report.limits.iter().any(|limit| limit.code == LimitCode::BuildScript), "{report:#?}");
    identity(&report, "src/lib.rs", &[(TargetKind::Lib, "my_app")], false);
    let control = staged(PACKAGE, &["build.rs", "src/lib.rs"]);
    assert!(control.limits.iter().any(|limit| {
        limit.code == LimitCode::BuildScript && limit.path.as_ref().and_then(|path| path.as_utf8()) == Some("build.rs")
    }), "{control:#?}");
}

const PROBE_ROOTS: &[&str] = &["tests/probe.rs", "tests/probe/main.rs", "tests/solo.rs"];

fn ambiguous_roots(explicit: &str) {
    let report = staged(&format!("{PACKAGE}{explicit}"), PROBE_ROOTS);
    assert!(target_limit(&report, "Cargo.toml"), "{report:#?}");
    identity(&report, "tests/probe.rs", &[], true);
    identity(&report, "tests/probe/main.rs", &[], true);
    identity(&report, "tests/solo.rs", &[(TargetKind::Test, "solo")], false);
}

#[test]
fn competing_conventional_roots_do_not_establish_a_target() {
    ambiguous_roots("");
}

#[test]
fn competing_implicit_explicit_roots_do_not_establish_a_target() {
    ambiguous_roots("[[test]]\nname = \"probe\"\n");
}

#[test]
fn duplicate_explicit_names_do_not_establish_a_target() {
    ambiguous_roots("[[test]]\nname = \"probe\"\npath = \"tests/probe.rs\"\n[[test]]\nname = \"probe\"\npath = \"tests/probe/main.rs\"\n");
}

#[test]
fn distinct_explicit_names_can_share_one_root() {
    let report = staged(
        &format!("{PACKAGE}[[test]]\nname = \"first\"\npath = \"tests/probe.rs\"\n[[test]]\nname = \"second\"\npath = \"tests/probe.rs\"\n"),
        PROBE_ROOTS,
    );
    assert!(!target_limit(&report, "Cargo.toml"), "{report:#?}");
    identity(&report, "tests/probe.rs", &[(TargetKind::Test, "first"), (TargetKind::Test, "second")], false);
    identity(&report, "tests/probe/main.rs", &[(TargetKind::Test, "probe")], false);
    identity(&report, "tests/solo.rs", &[(TargetKind::Test, "solo")], false);
}
