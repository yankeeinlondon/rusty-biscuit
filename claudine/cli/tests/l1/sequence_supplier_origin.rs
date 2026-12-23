//! A relative file a sequence passes down resolves beside the document that
//! supplied it, however many sequence scopes it crosses: a value the root
//! wrote beside the root, a leaf the child sequence added beside the child,
//! and a value the child wrote itself (even with the same text) beside the
//! child. Every route (root reference, nested reference, group leg) and both
//! the real run and the dry run agree, so a wrong supplier cannot quietly
//! select another existing file of the same name.
//!
//! Each folder holds a `spec.md` and a `notes.md` with distinct contents.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const ARGS: [&str; 2] = ["sequence", "root.yaml"];

/// The prompt the child calls, which reads both mapping leaves as files.
const MAPPING_LEAF: &str = "---\nagent: goose\n$schema:\n  inputs:\n    spec: file\n    notes: file\n---\n\nspec:\n\n::file {{ inputs.spec }}\n\nnotes:\n\n::file {{ inputs.notes }}\n";

/// The prompt the child calls, which reads one scalar as a file.
const SCALAR_LEAF: &str = "---\nagent: goose\n$schema:\n  brief: file\n---\n\nbrief:\n\n::file {{ brief }}\n";

/// How the root reaches `sub/child.yaml`.
#[derive(Clone, Copy)]
enum Route {
    RootReference,
    NestedReference,
    GroupLeg,
}

impl Route {
    fn sequence(self) -> &'static str {
        match self {
            Self::RootReference => "sequence: ./sub/child.yaml\n",
            Self::NestedReference => "sequence:\n  - { name: child, sequence: ./sub/child.yaml }\n",
            Self::GroupLeg => "sequence:\n  - { name: checks, group: { name: checks, tasks: [{ name: leg, sequence: ./sub/child.yaml }] } }\n",
        }
    }
}

/// The root writes `root` and calls the child by `route`; the child writes
/// `child` and calls `sub/leaf.md`, whose text is `leaf`.
fn stage(name: &str, route: Route, root: &str, child: &str, leaf: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fixture.seed_user_config();
    let files = [
        ("root.yaml", format!("kind: sequence\nagent: goose\n{root}{}", route.sequence())),
        ("sub/child.yaml", format!("kind: sequence\n{child}sequence:\n  - {{ name: leaf, prompt: ./leaf.md }}\n")),
        ("sub/leaf.md", leaf.to_string()),
        ("spec.md", "ROOT-SPEC\n".into()),
        ("notes.md", "ROOT-NOTES\n".into()),
        ("sub/spec.md", "CHILD-SPEC\n".into()),
        ("sub/notes.md", "CHILD-NOTES\n".into()),
    ];
    for (path, text) in files {
        let path = fixture.cwd().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fixture
}

/// The real run's exit code, its output, and the one prompt it launched.
fn live(fixture: &CliProcessFixture) -> (Option<i32>, String, Option<String>) {
    let dir = fixture.cwd().join("launches");
    let output = fixture.command().env("FAKE_DIR", &dir).env("FAKE_PLAN", "").args(ARGS).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    (output.status.code(), text, fs::read_to_string(dir.join("launch-1.txt")).ok())
}

/// The dry run's exit code, its errors, and its whole report.
fn dry(fixture: &CliProcessFixture) -> (Option<i32>, Vec<Value>, String) {
    let dir = fixture.cwd().join("dry-launches");
    let output = fixture.command().env("FAKE_DIR", &dir).args(ARGS).args(["--dry-run", "--json"]).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|err| panic!("{err}: {text}"));
    let errors = report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").cloned().collect();
    assert!(!dir.exists(), "a dry run launched a provider: {text}");
    (output.status.code(), errors, text)
}

/// Which of the two passes a generated test runs. Each pass is its own test
/// so nextest schedules the two `claudine` processes side by side.
#[derive(Clone, Copy)]
enum Pass {
    Dry,
    Live,
}

/// The dry run finds nothing wrong; the run launches the leaf with every
/// `expected` file's contents and none of the `rejected` ones.
fn assert_reads(fixture: &CliProcessFixture, pass: Pass, expected: &[&str], rejected: &[&str]) {
    match pass {
        Pass::Dry => {
            let (code, errors, report) = dry(fixture);
            assert_eq!((code, errors.len()), (Some(0), 0), "{report}");
        }
        Pass::Live => {
            let (code, text, prompt) = live(fixture);
            assert_eq!(code, Some(0), "{text}");
            let prompt = prompt.unwrap_or_else(|| panic!("no launch: {text}"));
            for contents in expected {
                assert!(prompt.contains(contents), "missing {contents}: {prompt}");
            }
            for contents in rejected {
                assert!(!prompt.contains(contents), "read {contents}: {prompt}");
            }
        }
    }
}

const ROOT_SPEC: &str = "inputs:\n  spec: ./spec.md\n";
const CHILD_NOTES: &str = "inputs:\n  notes: ./notes.md\n";
const BRIEF: &str = "brief: ./spec.md\n";

fn mixed_mapping(name: &str, route: Route, pass: Pass) {
    let fixture = stage(name, route, ROOT_SPEC, CHILD_NOTES, MAPPING_LEAF);
    assert_reads(&fixture, pass, &["ROOT-SPEC", "CHILD-NOTES"], &["CHILD-SPEC", "ROOT-NOTES"]);
}

fn equal_scalar(name: &str, route: Route, pass: Pass) {
    let fixture = stage(name, route, BRIEF, BRIEF, SCALAR_LEAF);
    assert_reads(&fixture, pass, &["CHILD-SPEC"], &["ROOT-SPEC"]);
}

/// The control: a value the child leaves to the root stays the root's.
fn inherited_scalar(name: &str, route: Route, pass: Pass) {
    let fixture = stage(name, route, BRIEF, "", SCALAR_LEAF);
    assert_reads(&fixture, pass, &["ROOT-SPEC"], &["CHILD-SPEC"]);
}

/// The root's file is gone but the child's folder holds one of the same
/// name: both runs report the root's missing file instead of reading the
/// child's.
fn missing_inherited_file(name: &str, route: Route, pass: Pass) {
    let fixture = stage(name, route, ROOT_SPEC, CHILD_NOTES, MAPPING_LEAF);
    fs::remove_file(fixture.cwd().join("spec.md")).unwrap();
    match pass {
        Pass::Dry => {
            // The report spells the resolved path (`/private/var` on macOS), so
            // the expectation canonicalizes the folder that still exists.
            let root_spec = biscuit_file::canonicalize_simplified(fixture.cwd()).unwrap().join("spec.md");
            let (code, errors, report) = dry(&fixture);
            assert_eq!(code, Some(2), "{report}");
            let names_the_roots_file = |row: &Value| {
                row["code"] == "transclude/missing-file"
                    && row["detail"]["reference"].as_str().is_some_and(|reference| std::path::Path::new(reference) == root_spec)
            };
            assert!(errors.iter().any(names_the_roots_file), "{report}");
        }
        Pass::Live => {
            let (code, text, prompt) = live(&fixture);
            assert!(code != Some(0) && prompt.is_none(), "{text}\n{prompt:?}");
            assert!(text.contains("transclude/missing-file") && !text.contains("CHILD-SPEC"), "{text}");
        }
    }
}

/// Two generated tests per case, the dry run and the run, so each stays
/// within the Level 1 limit.
macro_rules! cases {
    ($check:ident: $($route:ident => $dry:ident, $live:ident);+ $(;)?) => {
        $(
            #[test] fn $dry() { $check(stringify!($check), Route::$route, Pass::Dry); }
            #[test] fn $live() { $check(stringify!($check), Route::$route, Pass::Live); }
        )+
    };
}

cases!(mixed_mapping:
    RootReference => a_root_reference_passes_each_mapping_leaf_from_its_writer_in_a_dry_run, a_root_reference_passes_each_mapping_leaf_from_its_writer_when_run;
    NestedReference => a_nested_reference_passes_each_mapping_leaf_from_its_writer_in_a_dry_run, a_nested_reference_passes_each_mapping_leaf_from_its_writer_when_run;
    GroupLeg => a_group_leg_passes_each_mapping_leaf_from_its_writer_in_a_dry_run, a_group_leg_passes_each_mapping_leaf_from_its_writer_when_run;
);

cases!(equal_scalar:
    RootReference => a_root_reference_child_that_rewrites_the_same_text_supplies_its_own_file_in_a_dry_run, a_root_reference_child_that_rewrites_the_same_text_supplies_its_own_file_when_run;
    NestedReference => a_nested_reference_child_that_rewrites_the_same_text_supplies_its_own_file_in_a_dry_run, a_nested_reference_child_that_rewrites_the_same_text_supplies_its_own_file_when_run;
    GroupLeg => a_group_leg_child_that_rewrites_the_same_text_supplies_its_own_file_in_a_dry_run, a_group_leg_child_that_rewrites_the_same_text_supplies_its_own_file_when_run;
);

cases!(inherited_scalar:
    RootReference => a_root_reference_child_passes_on_the_roots_file_in_a_dry_run, a_root_reference_child_passes_on_the_roots_file_when_run;
    NestedReference => a_nested_reference_child_passes_on_the_roots_file_in_a_dry_run, a_nested_reference_child_passes_on_the_roots_file_when_run;
);

cases!(missing_inherited_file:
    RootReference => a_root_reference_reports_the_roots_missing_file_in_a_dry_run, a_root_reference_reports_the_roots_missing_file_when_run;
    NestedReference => a_nested_reference_reports_the_roots_missing_file_in_a_dry_run, a_nested_reference_reports_the_roots_missing_file_when_run;
);

/// A looping child whose loop action writes the value it inherited, at the
/// same text: its next pass reads the child's file, the writer's.
#[test]
fn a_loop_action_that_rewrites_the_inherited_text_supplies_the_writers_file_on_the_next_pass() {
    let child = "loop:\n  max: 2\n  until: \"loop.count >= 2\"\n  action: { op: set, prop: brief, value: ./spec.md }\n";
    let fixture = stage("loop-action-supplier", Route::NestedReference, BRIEF, child, SCALAR_LEAF);
    let dir = fixture.cwd().join("launches");
    let output = fixture.command().env("FAKE_DIR", &dir).env("FAKE_PLAN", "").args(ARGS).output().unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{text}");
    let prompts: Vec<String> = (1..).map_while(|n| fs::read_to_string(dir.join(format!("launch-{n}.txt"))).ok()).collect();
    let [first, second] = prompts.as_slice() else { panic!("two passes: {prompts:?} {text}") };
    assert!(first.contains("ROOT-SPEC") && !first.contains("CHILD-SPEC"), "{first}");
    assert!(second.contains("CHILD-SPEC") && !second.contains("ROOT-SPEC"), "{second}");
}
