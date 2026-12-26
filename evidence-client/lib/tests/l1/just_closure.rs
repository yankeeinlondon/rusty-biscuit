//! L1: the closure two commits' recipes are compared by.
//!
//! Most cases make one edit to the frozen copy of this repository's Just
//! files and ask whether the `lint` gate's closure notices.

use std::collections::BTreeSet;

use evidence_client::git_inputs::just::{Closure, JustGraph, resolve};
use evidence_client::git_inputs::policy;

use crate::common::files::Files;
use crate::common::ready;
use crate::just_recipes::{fixture, load};

const DEVOPS: &str = "just/devops.just";
const LINT_HEADER: &str = "\n_lint pkg: _storage_preflight\n";

/// The entry recipes of a planner gate, as the shared policy lists them.
fn entries(gate: &str) -> Vec<&'static str> {
    let policy = policy();
    policy.ci_recipes_by_gate[gate].iter().chain(&policy.ci_recipes_all_gates).map(String::as_str).collect()
}

fn gate_closure(files: &Files, gate: &str) -> Closure {
    resolve(&load(files, "justfile"), &entries(gate))
}

fn refined(closure: &Closure) -> &[String] {
    match closure {
        Closure::Refined(lines) => lines,
        Closure::Whole { reason, .. } => panic!("the closure is whole: {reason}"),
    }
}

fn whole_reason(closure: &Closure) -> &str {
    match closure {
        Closure::Whole { reason, .. } => reason,
        Closure::Refined(_) => panic!("the closure is refined"),
    }
}

fn recipes(closure: &Closure) -> BTreeSet<&str> {
    refined(closure)
        .iter()
        .filter_map(|line| line.strip_prefix("recipe ")?.split_once(": ").map(|(name, _)| name))
        .collect()
}

/// This repository's Just files with one edit.
fn repository(path: &str, from: &str, to: &str) -> Files {
    fixture("repository").0.edit(path, from, to)
}

/// `line` written on its own above the `_lint` recipe.
fn above_lint(line: &str) -> Files {
    repository(DEVOPS, LINT_HEADER, &format!("\n{line}{LINT_HEADER}"))
}

fn root(source: &str) -> Files {
    Files::new(&[("justfile", source)])
}

fn closure(files: &Files, entry: &str) -> Closure {
    resolve(&load(files, "justfile"), &[entry])
}

// ---------------------------------------------------------------------------
// This repository's gates
// ---------------------------------------------------------------------------

#[test]
fn the_gates_of_this_repository_have_a_refined_closure() {
    let (files, _) = fixture("repository");
    let lint = gate_closure(&files, "lint");
    assert_eq!(recipes(&lint), BTreeSet::from(["_ensure-native-libs", "_lint", "_speak", "_storage_preflight"]));
    let test = gate_closure(&files, "test");
    assert_eq!(recipes(&test).len(), 20, "{:?}", recipes(&test));
    assert!(refined(&test).iter().any(|line| line.starts_with("variable PCRE2_SYS_STATIC: export ")));
    assert!(refined(&test).iter().any(|line| line.starts_with("setting shell: ")));
}

#[test]
fn edits_that_change_nothing_a_gate_runs_are_ignored() {
    let lint = gate_closure(&fixture("repository").0, "lint");
    for (what, files) in [
        ("a doc attribute", above_lint("[doc('Lint one package')]")),
        ("a group attribute", above_lint("[group('devops')]")),
        ("a private attribute", above_lint("[private]")),
        ("a comment outside a body", repository(DEVOPS, "\n# Lint a package\n", "\n# Lint one package\n")),
        ("blank lines outside a body", above_lint("\n\n")),
        ("an unused recipe's body", repository("just/notify.just", "_play_background effect:\n", "_play_background effect:\n    @true\n")),
        ("a new unused recipe", above_lint("unused:\n    just --justfile other.just\n")),
        ("a new alias", above_lint("alias lint-one := _lint\n")),
        ("an unused variable", repository(DEVOPS, "\nunderline := '\\033[4m'\n", "\nunderline := '\\033[5m'\n")),
        ("a private attribute on a module", repository(DEVOPS, "\nmod util\n", "\n[private]\nmod util\n")),
        ("an unused import", above_lint("import? 'absent.just'\n")),
    ] {
        assert_eq!(gate_closure(&files, "lint"), lint, "{what}");
    }
}

#[test]
fn edits_that_can_change_what_a_gate_runs_are_kept() {
    let lint = gate_closure(&fixture("repository").0, "lint");
    let clippy = "    cargo clippy -p {{ pkg }} --all-targets -- -D warnings || exit_code=$?\n";
    for (what, files) in [
        ("a shebang", repository(DEVOPS, "\n_lint pkg: _storage_preflight\n    #!/usr/bin/env bash\n", "\n_lint pkg: _storage_preflight\n    #!/bin/bash\n")),
        ("a script line", repository(DEVOPS, clippy, "    cargo clippy -p {{ pkg }} || exit_code=$?\n")),
        ("a `#` line in a script", repository(DEVOPS, clippy, &format!("    # data the script may read\n{clippy}"))),
        ("a blank line in a script", repository(DEVOPS, clippy, &format!("\n{clippy}"))),
        ("a parameter default", repository(DEVOPS, LINT_HEADER, "\n_lint pkg=\"sniff\": _storage_preflight\n")),
        ("a dependency", repository(DEVOPS, LINT_HEADER, "\n_lint pkg:\n")),
        ("a dependency's body", repository(DEVOPS, "\n_storage_preflight:\n", "\n_storage_preflight:\n    @true\n")),
        ("a nested call's recipe", repository("just/notify.just", "\n_speak *args:\n", "\n_speak *args:\n    @true\n")),
        ("an unknown attribute", above_lint("[teleport]")),
        ("a confirmation", above_lint("[confirm]")),
        ("a new exported variable no recipe names", above_lint("export UNUSED := 'x'\n")),
        ("an exported variable's value", repository(DEVOPS, "env(\"PCRE2_SYS_STATIC\", \"1\")", "env(\"PCRE2_SYS_STATIC\", \"0\")")),
        ("a setting's value", repository("justfile", "\"-eu\", \"-o\"", "\"-u\", \"-o\"")),
        ("a new setting", repository("justfile", "\nset positional-arguments\n", "\nset positional-arguments\nset ignore-comments\n")),
    ] {
        let edited = gate_closure(&files, "lint");
        refined(&edited);
        assert_ne!(edited, lint, "{what}");
    }
}

#[test]
fn a_variable_counts_with_every_variable_its_value_reads() {
    let files = root("a := b + 'x'\nb := c\nc := 'one'\nunread := 'two'\nrun:\n    echo {{ a }}\n");
    let before = closure(&files, "run");
    assert_eq!(
        refined(&before),
        ["variable a: a := b + 'x'", "variable b: b := c", "variable c: c := 'one'", "recipe run: run:", "recipe run:     echo {{ a }}"]
    );
    assert_ne!(closure(&files.clone().edit("justfile", "'one'", "'1'"), "run"), before);
    assert_eq!(closure(&files.edit("justfile", "'two'", "'2'"), "run"), before);
}

#[test]
fn a_parameter_hides_the_variable_of_the_same_name() {
    let files = root("name := 'variable'\nrun name:\n    echo {{ name }}\n");
    let before = closure(&files, "run");
    assert_eq!(closure(&files.edit("justfile", "'variable'", "'other'"), "run"), before);
}

#[test]
fn a_linewise_comment_counts_unless_just_drops_it() {
    let body = "run:\n    # note\n    echo done\n";
    let kept = |settings: &str, comment: &str| {
        closure(&root(&format!("{settings}{body}")).edit("justfile", "# note", comment), "run")
    };
    assert_ne!(kept("", "# note"), kept("", "# other"));
    assert_eq!(kept("set ignore-comments\n", "# note"), kept("set ignore-comments\n", "# other"));
    assert_ne!(kept("set ignore-comments := false\n", "# note"), kept("set ignore-comments := false\n", "# other"));

    // A script's interpreter gets every line, whatever the setting says.
    let script = |comment: &str| {
        closure(&root(&format!("set ignore-comments\nrun:\n    #!/bin/sh\n    {comment}\n    echo done\n")), "run")
    };
    assert_ne!(script("# note"), script("# other"));
}

// ---------------------------------------------------------------------------
// Which definition a name reaches
// ---------------------------------------------------------------------------

#[test]
fn the_root_file_overrides_an_imported_definition() {
    let files = Files::new(&[
        (
            "justfile",
            "set allow-duplicate-recipes\nset allow-duplicate-variables\nimport 'shared.just'\nword := 'root'\nrun:\n    echo root {{ word }}\n",
        ),
        ("shared.just", "word := 'shared'\nrun:\n    echo shared {{ word }}\n"),
    ]);
    let before = closure(&files, "run");
    assert!(refined(&before).contains(&"recipe run:     echo root {{ word }}".to_owned()), "{before:?}");
    assert!(refined(&before).contains(&"variable word: word := 'root'".to_owned()), "{before:?}");
    let shared = files.with("shared.just", "word := 'edited'\nrun:\n    echo edited\n");
    assert_eq!(closure(&shared, "run"), before);
}

#[test]
fn a_module_keeps_its_own_names() {
    let files = Files::new(&[
        ("justfile", "mod tool\nword := 'root'\nrun:\n    just tool::go\nother:\n    just tool go\n"),
        ("tool.just", "word := 'tool'\ngo:\n    echo {{ word }}\nunused:\n    true\n"),
    ]);
    for entry in ["run", "other"] {
        let found = closure(&files, entry);
        assert_eq!(recipes(&found), BTreeSet::from([entry, "tool::go"]));
        assert!(refined(&found).contains(&"variable tool::word: word := 'tool'".to_owned()), "{found:?}");
        assert!(!refined(&found).iter().any(|line| line.starts_with("variable word:")), "{found:?}");
    }
}

#[test]
fn an_alias_reaches_its_target() {
    let files = root("alias t := target\nrun:\n    just t\ntarget:\n    true\nother:\n    true\n");
    let before = closure(&files, "run");
    assert_eq!(recipes(&before), BTreeSet::from(["run", "target"]));
    assert_ne!(closure(&files.edit("justfile", ":= target", ":= other"), "run"), before);
}

#[test]
fn a_definition_that_differs_by_operating_system_is_not_guessed() {
    let files = root("[linux]\nbuild:\n    echo linux\n[macos]\nbuild:\n    echo macos\nrun: build\n");
    assert_eq!(whole_reason(&closure(&files, "run")), "recipe `build` depends on the operating system");
}

// ---------------------------------------------------------------------------
// Nested calls
// ---------------------------------------------------------------------------

#[test]
fn a_nested_call_adds_its_recipe() {
    for line in [
        "just target",
        "@just target",
        "-just target",
        "exec just target",
        "eval \"$(just target)\"",
        "value=$(just target)",
        "true && just target",
        "false || just target",
        "true; just target",
        "echo x | just target",
        "if true; then just target; fi",
        "FLAG=1 just target",
        "just --quiet target",
        "just value=1 target",
        "just first target",
        "just target 'an argument'",
    ] {
        let files = root(&format!("value := '0'\nrun:\n    {line}\ntarget *args:\n    true\nfirst:\n    true\n"));
        let found = closure(&files, "run");
        assert!(recipes(&found).contains("target"), "{line}: {found:?}");
    }
}

#[test]
fn words_that_are_not_calls_add_nothing() {
    for line in ["echo 'just target'", "echo \"just target\"", "echo adjust target", "echo it is just fine"] {
        let files = root(&format!("run:\n    {line}\ntarget:\n    true\n"));
        assert_eq!(recipes(&closure(&files, "run")), BTreeSet::from(["run"]), "{line}");
    }
}

#[test]
fn a_call_that_cannot_be_followed_keeps_every_file() {
    for line in [
        "just --justfile other.just target",
        "just -f other.just target",
        "just -d .. target",
        "cd elsewhere && just target",
        "just \"$name\"",
        "just $name",
        "just {{ name }}",
        "just tar*",
        "just",
        "{{ just_executable() }} target",
        "just absent",
    ] {
        let source = format!("import 'shared.just'\nname := 'target'\nrun:\n    {line}\ntarget:\n    true\n");
        let files = Files::new(&[("justfile", &source), ("shared.just", "# only a comment\n")]);
        let Closure::Whole { files: hashes, reason } = closure(&files, "run") else { panic!("{line} is refined") };
        assert!(reason.contains("`run`") || reason.contains("`absent`"), "{line}: {reason}");
        assert_eq!(hashes.keys().collect::<Vec<_>>(), ["justfile", "shared.just"], "{line}");
        let edited = files.with("shared.just", "# another comment\n");
        assert_ne!(closure(&edited, "run"), Closure::Whole { files: hashes, reason }, "{line}");
    }
}

#[test]
fn a_dynamic_call_in_an_unused_recipe_changes_nothing() {
    let files = root("run:\n    true\nunused name:\n    just {{ name }}\n");
    assert_eq!(recipes(&closure(&files, "run")), BTreeSet::from(["run"]));
}

// ---------------------------------------------------------------------------
// Input that cannot be read
// ---------------------------------------------------------------------------

#[test]
fn unreadable_just_files_keep_every_file_with_a_reason() {
    let valid = "import 'shared.just'\nrun:\n    true\n";
    for (what, files, expected) in [
        ("no root file", Files::new(&[("README.md", "")]), "justfile"),
        ("an empty root file", root(""), "`run` is not defined"),
        ("a missing import", root(valid), "justfile:1: missing import"),
        ("a missing module", root("mod absent\nrun:\n    true\n"), "justfile:1: missing import or module"),
        ("a syntax error", Files::new(&[("justfile", valid), ("shared.just", "= 'y'\n")]), "shared.just:1"),
        ("an unterminated string", Files::new(&[("justfile", valid), ("shared.just", "\nx := 'y\n")]), "shared.just:2"),
        ("bytes that are not UTF-8", root(valid).with_bytes("shared.just", b"\xff\xfe"), "shared.just"),
        ("an import cycle", Files::new(&[("justfile", "import 'shared.just'\n"), ("shared.just", "import 'justfile'\n")]), "circular import"),
    ] {
        let found = closure(&files, "run");
        let Closure::Whole { reason, .. } = found else { panic!("{what}: the closure is refined") };
        assert!(reason.contains(expected), "{what}: {reason}");
    }
}

#[test]
fn a_missing_blob_is_reported_by_its_id() {
    let files = Files::new(&[("justfile", "import 'shared.just'\n"), ("shared.just", "run:\n    true # missing\n")])
        .with_missing_blob("shared.just");
    let repository = files.repository();
    let view = repository.view();
    let missing = ready(JustGraph::load(&view, "justfile")).expect("in-memory reads").err();
    assert_eq!(missing.as_ref(), view.file("shared.just").map(|file| &file.id));
}
