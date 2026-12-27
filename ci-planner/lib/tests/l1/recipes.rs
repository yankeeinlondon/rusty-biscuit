//! L1: what an edit to a Just file plans, through [`ci_planner::select`]:
//! owner triggers and declared tests, which look only at what the recipes
//! they name run. The change is two trees in memory (`test_code::Change`);
//! `workspace_audit` checks the shipped declarations.

use ci_planner::doc::{Object, ObjectExt};
use ci_planner::inputs::recipes::is_just_file;
use ci_planner::request::SelectRequest;
use ci_planner::tables::{SUITE_OWNER_RECIPES, declared_suite_registry};

use crate::selection::scope::{cell, record, registered_companions, suite_list};
use crate::test_code::{Change, LINUX, plan_of, selected};

const JUSTFILE: &str = r#"set positional-arguments

import "./just/distribution.just"
import "./just/shared.just"

# Install it
install:
    cargo install --path {{ target }}

# Something else
other:
    echo other
"#;

const DISTRIBUTION: &str = r#"# Distribution checks.

# Run the suites
distribution-test *args: prepare
    python3 run_suites.py "$@"

prepare:
    echo ready

verify out:
    bash verify.sh "$@"
"#;

const SHARED: &str = r#"target := "./cli"
unused := "x"
"#;

const AUDIT: &str = r#"set positional-arguments

# Type-check the tool.
typecheck:
    pnpm typecheck

# Run the tool's own suite.
test *args="":
    pnpm exec vitest run {{ args }}

run *args="":
    pnpm exec tsx {{ args }}
"#;

/// `@ROOT@` stands for the call that names the repository root: spelled out,
/// it would make this file a reader of every Just file it names.
const TESTS: &str = r#"mod nested;

fn @ROOT@ -> std::path::PathBuf {
    todo!()
}

#[test]
fn install_passes_a_path() {
    let _ = @ROOT@.join("justfile");
}

#[test]
fn the_text_is_current() {
    let _ = @ROOT@.join("justfile");
}

#[test]
fn neither() {}
"#;

const DECLARED: &str = r#"[[package.metadata.ci.tests.just-recipes]]
path = "justfile"
binary = "just_recipes"
test = "install_passes_a_path"
recipes = ["install"]
"#;

/// `repo-deps` and `test-toolkit`, the two owners, beside `alpha` and `beta`.
fn change(declared: &str, edits: &[(&str, Option<&str>)]) -> Change {
    let manifest = |name: &str, rest: &str| {
        let claims = suite_list(&registered_companions(name));
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[package.metadata.ci.tests]\n\
             tiers = [\"L1\"]\nrequires-toolchain = true\ncompanion-suites = {claims}\n{rest}"
        )
    };
    let (scripts, toolkit) = (manifest("repo-deps", ""), manifest("test-toolkit", declared));
    let tests = TESTS.replace("@ROOT@", concat!("repo", "_root()"));
    let library = "pub fn one() -> u32 {\n    1\n}\n";
    Change::over(
        &[
            (
                "Cargo.toml",
                "[workspace]\nresolver = \"3\"\nmembers = [\"alpha/lib\", \"beta/lib\", \"scripts\", \"tools/test-toolkit\"]\n",
            ),
            ("justfile", JUSTFILE),
            ("just/distribution.just", DISTRIBUTION),
            ("just/shared.just", SHARED),
            ("tools/test-audit/justfile", AUDIT),
            ("tools/test-audit/src/cli.ts", "export {}\n"),
            ("tools/test-toolkit/justfile", "archive-path-guard:\n"),
            ("tools/test-toolkit/Cargo.toml", &toolkit),
            ("tools/test-toolkit/src/lib.rs", library),
            ("tools/test-toolkit/tests/just_recipes/main.rs", &tests),
            ("tools/test-toolkit/tests/just_recipes/nested.rs", "#[test]\nfn inner() {}\n"),
            ("scripts/Cargo.toml", &scripts),
            ("scripts/src/lib.rs", library),
        ],
        edits,
    )
}

/// What the edits plan of the package's L1 on Linux: `None` for no cell.
fn l1(plan: &Object, package: &str) -> Option<Vec<String>> {
    cell(plan, package, LINUX, "L1").map(|_| selected(plan, package, LINUX, "L1"))
}

fn edit(path: &str, original: &str, from: &str, to: &str) -> Object {
    assert_eq!(original.matches(from).count(), 1, "{from:?}");
    change(DECLARED, &[(path, Some(&original.replacen(from, to, 1)))]).plan()
}

// ---------------------------------------------------------------------------
// Owner triggers
// ---------------------------------------------------------------------------

/// Each edit of one trigger file, and whether it changes what the registered
/// recipes run.
#[test]
fn a_distribution_edit_selects_repo_deps_only_when_the_registered_recipe_runs_differently() {
    let cases = [
        ("a comment", "# Distribution checks.", "# Checks of the distribution.", false),
        ("a description", "# Run the suites", "# Run every suite", false),
        ("a group", "# Run the suites", "# Run the suites\n[group('distribution')]", false),
        ("a doc attribute", "# Run the suites", "[doc('Run them')]", false),
        ("privacy", "# Run the suites", "[private]", false),
        ("another recipe", "bash verify.sh", "bash -x verify.sh", false),
        ("the command", "run_suites.py \"$@\"", "run_suites.py", true),
        ("a dependency", "*args: prepare", "*args:", true),
        ("a dependency's command", "echo ready", "echo set", true),
        ("an attribute", "# Run the suites", "# Run the suites\n[no-cd]", true),
        ("an unknown attribute", "# Run the suites", "# Run the suites\n[surprise]", true),
        ("a syntax error", "prepare:\n", "prepare:::\n", true),
    ];
    for (case, from, to, selects) in cases {
        let plan = edit("just/distribution.just", DISTRIBUTION, from, to);
        assert_eq!(record(&plan, "repo-deps").is_some(), selects, "{case}");
        if selects {
            let why = record(&plan, "repo-deps").unwrap().str_of("selection_reason").unwrap().to_owned();
            assert_eq!(why, "suite input just/distribution.just selects its registered owner", "{case}");
            assert_eq!(l1(&plan, "repo-deps"), Some(vec!["whole".to_owned()]), "{case}");
        }
        // Nothing there names the file; a declared reader's own Just file
        // imports it, and only a broken import keeps that from being read.
        assert_eq!(record(&plan, "test-toolkit").is_some(), case == "a syntax error", "{case}");
    }
}

#[test]
fn a_test_audit_wrapper_edit_selects_test_toolkit_only_when_a_wrapper_runs_differently() {
    for (case, from, to, selects) in [
        ("a comment", "# Type-check the tool.", "# Type-check it.", false),
        ("a group", "# Type-check the tool.", "# Type-check the tool.\n[group('check')]", false),
        ("another recipe", "pnpm exec tsx", "pnpm exec tsx --quiet", false),
        ("the typecheck command", "pnpm typecheck", "pnpm typecheck --strict", true),
        ("the test command", "vitest run", "vitest", true),
        ("a setting", "set positional-arguments\n", "", true),
        ("a dependency", "typecheck:\n", "typecheck: run\n", true),
        ("an attribute", "# Type-check the tool.", "# Type-check the tool.\n[no-cd]", true),
        ("a deleted wrapper", "typecheck:\n", "types:\n", true),
    ] {
        let plan = edit("tools/test-audit/justfile", AUDIT, from, to);
        assert_eq!(record(&plan, "test-toolkit").is_some(), selects, "{case}");
        assert!(record(&plan, "repo-deps").is_none(), "{case}");
    }
}

/// The rest of `tools/test-audit/` keeps its trigger, beside an edit of the
/// wrappers that selects nothing too.
#[test]
fn another_test_audit_file_keeps_the_broad_trigger() {
    let comment = AUDIT.replacen("# Type-check the tool.", "# Type-check it.", 1);
    let plan = change(
        DECLARED,
        &[("tools/test-audit/justfile", Some(&comment)), ("tools/test-audit/src/cli.ts", Some("export const a = 1\n"))],
    )
    .plan();
    let why = record(&plan, "test-toolkit").expect("the owner").str_of("selection_reason").unwrap().to_owned();
    assert_eq!(why, "suite input tools/test-audit/src/cli.ts selects its registered owner");
}

/// The archive-path guard names `tools/test-toolkit/justfile` itself, so a
/// comment there still runs it.
#[test]
fn the_archive_guards_own_justfile_still_triggers_it() {
    let plan = change(DECLARED, &[("tools/test-toolkit/justfile", Some("# a comment\narchive-path-guard:\n"))]).plan();
    let lint = cell(&plan, "test-toolkit", LINUX, "lint").expect("the guard's cell");
    assert_eq!(lint.bool_of("companions_only"), Some(true));
}

/// The registry is where the distribution suite's recipe is registered.
#[test]
fn the_distribution_trigger_compares_the_registered_recipe() {
    let registered = declared_suite_registry().object_of("distribution").expect("the suite").array_of("just").expect("just");
    let pairs: Vec<Vec<&str>> =
        registered.iter().map(|pair| pair.as_array().unwrap().iter().filter_map(|part| part.as_str()).collect()).collect();
    let (_, root, recipes) = SUITE_OWNER_RECIPES.iter().find(|(path, _, _)| *path == "just/distribution.just").unwrap();
    assert_eq!(*root, "justfile", "`.` is the root justfile");
    assert_eq!(pairs, recipes.iter().map(|recipe| vec![".", *recipe]).collect::<Vec<_>>());
}

// ---------------------------------------------------------------------------
// Declared tests
// ---------------------------------------------------------------------------

const DECLARED_TEST: &str = "exact test-toolkit::just_recipes install_passes_a_path";
const TEXT_TEST: &str = "exact test-toolkit::just_recipes the_text_is_current";

#[test]
fn a_declared_test_runs_only_when_its_recipes_do_something_else() {
    let both = Some(vec![DECLARED_TEST.to_owned(), TEXT_TEST.to_owned()]);
    let text_only = Some(vec![TEXT_TEST.to_owned()]);
    for (case, from, to, expected) in [
        ("another recipe", "echo other", "echo another", &text_only),
        ("the description", "# Install it", "# Install the tool", &text_only),
        ("the recipe", "cargo install --path", "cargo install --locked --path", &both),
        ("a setting", "set positional-arguments\n", "", &both),
        ("a renamed recipe", "install:\n", "installs:\n", &both),
        ("a broken file", "other:\n", "other::::\n", &both),
    ] {
        assert_eq!(l1(&edit("justfile", JUSTFILE, from, to), "test-toolkit"), *expected, "{case}");
    }
}

/// The routes show the embed too, and add nothing back for a read the
/// declaration settled.
#[test]
fn a_declared_test_that_embeds_the_file_is_settled_the_same_way() {
    let tests = "#[test]\nfn install_passes_a_path() {\n    let _ = include_str!(\"../../../../justfile\");\n}\n";
    for (from, to, expected) in [
        ("echo other", "echo another", None),
        ("cargo install --path", "cargo install --locked --path", Some(vec![DECLARED_TEST.to_owned()])),
    ] {
        let mut change = change(DECLARED, &[("justfile", Some(&JUSTFILE.replacen(from, to, 1)))]);
        let path = "tools/test-toolkit/tests/just_recipes/main.rs";
        change.head.files.insert(path.to_owned(), tests.as_bytes().to_vec());
        change.base.iter_mut().find(|(name, _)| name == path).unwrap().1 = tests.as_bytes().to_vec();
        assert_eq!(l1(&change.plan(), "test-toolkit"), expected, "{to}");
    }
}

/// The test's source never names the imported file; the declaration covers it.
#[test]
fn an_imported_file_selects_a_declared_test_through_what_its_recipe_uses() {
    let used = edit("just/shared.just", SHARED, "./cli", "./app");
    assert_eq!(l1(&used, "test-toolkit"), Some(vec![DECLARED_TEST.to_owned()]));
    let why = record(&used, "test-toolkit").unwrap().str_of("selection_reason").unwrap().to_owned();
    assert!(why.contains("just/shared.just"), "{why}");
    let unused = edit("just/shared.just", SHARED, "\"x\"", "\"y\"");
    assert!(record(&unused, "test-toolkit").is_none(), "the variable no declared recipe uses");
}

/// Without a declaration both tests read the file as text.
#[test]
fn an_undeclared_reader_is_selected_by_any_edit() {
    let text = JUSTFILE.replacen("echo other", "echo another", 1);
    let plan = change("", &[("justfile", Some(&text))]).plan();
    assert_eq!(l1(&plan, "test-toolkit"), Some(vec![DECLARED_TEST.to_owned(), TEXT_TEST.to_owned()]));
}

/// A well-formed declaration naming something that is not there changes
/// nothing about the reads the search finds, and says so.
#[test]
fn a_stale_declaration_keeps_the_broad_trigger_and_says_why() {
    let text = JUSTFILE.replacen("echo other", "echo another", 1);
    let binary = "binary test-toolkit::just_recipes";
    for (case, from, to, note, expected) in [
        ("no such recipe", "[\"install\"]", "[\"uninstall\"]", "recipe `uninstall` is not defined", vec![DECLARED_TEST, TEXT_TEST]),
        ("no such binary", "\"just_recipes\"", "\"recipes\"", "has no test binary `recipes`", vec![DECLARED_TEST, TEXT_TEST]),
        ("no such test", "install_passes_a_path", "install_passes", "has no L1 test `install_passes`", vec![binary]),
        ("no such file", "path = \"justfile\"", "path = \"gone/justfile\"", "gone/justfile is not a file", vec![DECLARED_TEST, TEXT_TEST]),
    ] {
        let outcome = {
            let change = change(&DECLARED.replacen(from, to, 1), &[("justfile", Some(&text))]);
            change.select(&change.request())
        };
        assert_eq!(l1(&plan_of(&outcome), "test-toolkit"), Some(expected.iter().map(|one| (*one).to_owned()).collect()), "{case}");
        assert!(outcome.diagnostics.iter().any(|line| line.contains(note)), "{case}: {:?}", outcome.diagnostics);
    }
}

/// A declared test that a macro writes is not visible by name. Whatever may
/// hold it runs, and the note does not call it gone.
#[test]
fn a_declared_test_a_macro_writes_still_runs() {
    let path = "tools/test-toolkit/tests/just_recipes/main.rs";
    let rows = "macro_rules! rows {\n    ($name:ident) => { #[test] fn $name() {} };\n}\nrows!(install_passes_a_path);\n";
    let binary = "binary test-toolkit::just_recipes";
    let hidden = "shows no L1 test `install_passes_a_path`, though a macro may write it";
    for (case, tests, expected, note) in [
        ("a macro here", rows, Some(binary), hidden),
        ("a macro from elsewhere", "other::rows!(install_passes_a_path);\n", Some("whole"), hidden),
        ("no such test", "#[test]\nfn level2_draws() {}\n", None, "has no L1 test `install_passes_a_path`"),
    ] {
        let text = SHARED.replacen("./cli", "./app", 1);
        let mut change = change(DECLARED, &[("just/shared.just", Some(&text))]);
        change.head.files.insert(path.to_owned(), tests.as_bytes().to_vec());
        change.base.iter_mut().find(|(name, _)| name == path).unwrap().1 = tests.as_bytes().to_vec();
        let outcome = change.select(&change.request());
        assert_eq!(l1(&plan_of(&outcome), "test-toolkit"), expected.map(|one| vec![one.to_owned()]), "{case}");
        assert!(outcome.diagnostics.iter().any(|line| line.contains(note)), "{case}: {:?}", outcome.diagnostics);
    }
}

/// A test in a module is declared by its full name.
#[test]
fn a_declaration_may_name_a_test_in_a_module() {
    let declared = DECLARED.replacen("install_passes_a_path", "nested::inner", 1);
    let text = SHARED.replacen("./cli", "./app", 1);
    let plan = change(&declared, &[("just/shared.just", Some(&text))]).plan();
    assert_eq!(l1(&plan, "test-toolkit"), Some(vec!["exact test-toolkit::just_recipes nested::inner".to_owned()]));
}

// ---------------------------------------------------------------------------
// Nothing to compare
// ---------------------------------------------------------------------------

/// A side that cannot be read keeps every trigger, and the selection is not
/// shared with a host that could read it.
#[test]
fn unavailable_files_keep_every_trigger_and_withhold_the_selection() {
    let distribution = DISTRIBUTION.replacen("# Run the suites", "# Run every suite", 1);
    let justfile = JUSTFILE.replacen("echo other", "echo another", 1);
    let mut change = change(DECLARED, &[("just/distribution.just", Some(&distribution)), ("justfile", Some(&justfile))]);
    let control = change.select(&change.request());
    assert!(record(&plan_of(&control), "repo-deps").is_none());
    assert_eq!(control.withheld, None);
    change.tree = Some(|| Ok(None));
    let outcome = change.select(&change.request());
    let plan = plan_of(&outcome);
    assert!(record(&plan, "repo-deps").is_some());
    assert_eq!(l1(&plan, "test-toolkit"), Some(vec![DECLARED_TEST.to_owned(), TEXT_TEST.to_owned()]));
    assert!(outcome.withheld.is_some());
    assert!(
        outcome.diagnostics.iter().any(|line| line.contains("changed Just files are not compared")),
        "{:?}",
        outcome.diagnostics
    );
}

/// A change list without a base compares nothing, which every host would
/// answer the same way.
#[test]
fn a_change_without_a_base_keeps_every_trigger() {
    let distribution = DISTRIBUTION.replacen("# Run the suites", "# Run every suite", 1);
    let change = change(DECLARED, &[("just/distribution.just", Some(&distribution))]);
    let request = SelectRequest { base: ci_planner::NULL_OID.to_owned(), ..change.request() };
    let plan = plan_of(&change.select(&request));
    assert!(record(&plan, "repo-deps").is_some());
    assert_eq!(
        l1(&plan, "test-toolkit"),
        Some(vec![DECLARED_TEST.to_owned()]),
        "what the declared file imports is not known"
    );
}

// ---------------------------------------------------------------------------
// Names
// ---------------------------------------------------------------------------

#[test]
fn a_just_file_is_known_by_its_name() {
    for path in ["justfile", "a/justfile", "a/Justfile", "a/.justfile", "just/x.just"] {
        assert!(is_just_file(path), "{path}");
    }
    for path in ["just", "just/x.rs", "a/justfile.md", ".just", "xjustfile"] {
        assert!(!is_just_file(path), "{path}");
    }
}
