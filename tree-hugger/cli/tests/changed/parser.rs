//! The `--changed-files` and `--changed` parser surface: optional value,
//! equals form, the token after a bare flag staying positional, argument
//! errors, the two flags' conflict, command availability, and `--json-full`
//! compatibility.

use crate::{Repo, files_and_names};

/// Asserts `hug args` is an argument error (exit 2) whose stderr names
/// `needle`, with nothing on stdout.
fn assert_argument_error(output: std::process::Output, args: &[&str], needle: &str) {
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(2),
        "hug {args:?} is an argument error: {stderr}"
    );
    assert!(stderr.contains(needle), "hug {args:?}: `{needle}` in\n{stderr}");
    assert!(output.stdout.is_empty(), "hug {args:?} prints nothing on stdout");
}

#[test]
fn the_bare_flag_and_the_equals_form_both_run() {
    let repo = Repo::committed(&[("clean.rs", "fn clean() {}\n")]);
    repo.write("staged.rs", "fn staged() {}\n");
    repo.stage("staged.rs");

    // Bare flag: uncommitted changes only, so the committed clean.rs stays
    // out and the staged file is reported.
    let report = repo.json(&["--json", "symbols", "--changed-files"]);
    assert_eq!(
        files_and_names(&report),
        vec![("staged.rs".to_string(), vec!["staged".to_string()])],
    );

    // Equals form with the branch's own tip: the committed comparison is
    // empty (base equals HEAD), so the same uncommitted set is reported.
    let equals = repo.json(&["--json", "symbols", "--changed-files=main"]);
    assert_eq!(files_and_names(&equals), files_and_names(&report));
}

#[test]
fn a_token_after_the_bare_flag_stays_a_positional_filter() {
    let repo = Repo::committed(&[("lib.rs", "fn committed_only() {}\n")]);
    repo.write("keep.rs", "fn matches_filter() {}\nfn keep_other() {}\n");

    // `matches` is not a reference: if clap had consumed it as the flag's
    // value the run would exit 1 with an unresolved reference. Instead it
    // is a smart-case name filter that narrows the changed file's records.
    let report = repo.json(&["--json", "symbols", "--changed-files", "matches"]);
    assert_eq!(
        files_and_names(&report),
        vec![("keep.rs".to_string(), vec!["matches_filter".to_string()])],
    );

    // With no matching name the same run is a successful empty report, not
    // a reference failure.
    let empty = repo.json(&["--json", "symbols", "--changed-files", "nomatch"]);
    assert_eq!(empty["files"].as_array().map(Vec::len), Some(0));
    assert_eq!(empty["errors"].as_array().map(Vec::len), Some(0));
}

#[test]
fn an_empty_value_is_an_argument_error_for_either_flag() {
    let repo = Repo::unborn();
    for flag in ["--changed-files=", "--changed="] {
        let args = ["symbols", flag];
        let needle = format!("`{flag}` needs a base after the equals sign");
        assert_argument_error(repo.hug(&args), &args, &needle);
    }
}

/// On a file that did not exist at the base every declaration is added, so
/// both flags select the same records, bare and with every base form.
#[test]
fn both_flags_agree_on_a_new_file() {
    let repo = Repo::committed(&[("clean.rs", "fn clean() {}\n")]);
    repo.write("staged.rs", "fn staged() {}\n");
    repo.stage("staged.rs");
    for base in ["", "=head", "=main", "=HEAD"] {
        let old = format!("--changed{base}");
        let new = format!("--changed-files{base}");
        let old_report = repo.json(&["--json", "symbols", &old]);
        assert_eq!(
            files_and_names(&old_report),
            vec![("staged.rs".to_string(), vec!["staged".to_string()])],
            "{old}"
        );
        assert_eq!(files_and_names(&old_report), files_and_names(&repo.json(&["--json", "symbols", &new])), "{old} vs {new}");
    }
}

#[test]
fn the_two_flags_conflict() {
    let repo = Repo::unborn();
    for args in [
        ["symbols", "--changed", "--changed-files"],
        ["symbols", "--changed-files=main", "--changed=main"],
    ] {
        assert_argument_error(repo.hug(&args), &args, "cannot be used with");
    }
}

#[test]
fn a_repeated_flag_is_an_argument_error() {
    let repo = Repo::unborn();
    assert_argument_error(
        repo.hug(&["symbols", "--changed-files", "--changed-files"]),
        &["symbols", "--changed-files", "--changed-files"],
        "cannot be used multiple times",
    );
}

#[test]
fn both_flags_conflict_with_prelude() {
    let repo = Repo::unborn();
    for flag in ["--changed-files", "--changed"] {
        let args = ["symbols", flag, "--prelude"];
        assert_argument_error(repo.hug(&args), &args, "cannot be used with '--prelude'");
    }
}

#[test]
fn only_the_declaration_commands_accept_the_flag() {
    let repo = Repo::committed(&[("lib.rs", "fn one() {}\n")]);
    for args in [
        vec!["imports", "--changed-files"],
        vec!["lint", "--changed-files"],
        vec!["god-files", "--changed-files"],
        vec!["completions", "bash", "--changed-files"],
    ] {
        assert_argument_error(repo.hug(&args), &args, "unexpected argument '--changed-files'");
    }
    let args = ["imports", "--changed"];
    assert_argument_error(repo.hug(&args), &args, "unexpected argument '--changed'");
}

#[test]
fn all_four_declaration_commands_accept_the_flag() {
    let repo = Repo::committed(&[("clean.rs", "fn clean() {}\n")]);
    repo.write("staged.rs", "fn staged() {}\nstruct Staged;\n");
    repo.stage("staged.rs");
    for (command, expected) in [("functions", "1\n"), ("types", "1\n"), ("symbols", "2\n"), ("classes", "1\n")] {
        let args = [command, "--changed-files", "--count"];
        let output = repo.hug(&args);
        assert!(
            output.status.success(),
            "hug {args:?}:\n{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let stdout = String::from_utf8(output.stdout).unwrap();
        assert_eq!(stdout, expected, "hug {command} --changed-files reports only staged declarations");
    }
}

#[test]
fn json_full_combines_with_the_flag() {
    let repo = Repo::committed(&[("clean.rs", "fn clean() {}\n")]);
    repo.write("staged.rs", "fn staged() {}\n");
    repo.stage("staged.rs");

    let report = repo.json(&["--json-full", "symbols", "--changed-files"]);
    let indexes = report["indexes"].as_array().expect("indexes");
    assert_eq!(indexes.len(), 1, "one complete index for the changed file");
    assert_eq!(report["errors"].as_array().map(Vec::len), Some(0));
    assert_eq!(
        indexes[0]["file"].as_str().expect("file"),
        "staged.rs",
        "the unchanged committed file is not selected"
    );
}

#[test]
fn declaration_help_explains_changed_selection() {
    let repo = Repo::unborn();
    for command in ["functions", "types", "symbols", "classes"] {
        let help = repo.stdout(&[command, "--help"]);
        let words = help.split_whitespace().collect::<Vec<_>>().join(" ");
        for phrase in [
            "--changed-files[=<BASE>]",
            "--changed[=<BASE>]",
            "--changed-files=main",
            "`head` (the default: uncommitted changes only)",
            "`upstream` (the merge base",
            "`default` (the merge base with `origin/HEAD`'s target)",
            "compared directly",
            "current on-disk",
            "Cannot be combined with --changed or --prelude",
            "Cannot be combined with --changed-files, --prelude or --json-full",
            "Select only declarations added or modified against BASE",
            "Select only files Git reports as changed",
        ] {
            assert!(words.contains(phrase), "hug {command} --help lacks {phrase}: {help}");
        }
        let short = repo.stdout(&[command, "-h"]);
        assert!(short.contains("--changed-files[=<BASE>]"), "hug {command} -h: {short}");
        assert!(short.contains("--changed[=<BASE>]"), "hug {command} -h: {short}");
    }
}

fn assert_help_contains(repo: &Repo, args: &[&str], phrases: &[&str]) {
    let help = repo.stdout(args);
    let words = help.split_whitespace().collect::<Vec<_>>().join(" ");
    for phrase in phrases {
        assert!(words.contains(phrase), "hug {args:?} lacks {phrase}: {help}");
    }
}

#[test]
fn reference_command_help_introduces_package_proof() {
    let repo = Repo::unborn();
    for args in [&["--help"][..], &["refs", "-h"][..]] {
        assert_help_contains(&repo, args, &["List file-local and proven package references to one declaration"]);
    }
}

#[test]
fn reference_command_help_explains_both_directions() {
    let repo = Repo::unborn();
    for args in [["refs", "--help"], ["help", "refs"]] {
        assert_help_contains(&repo, &args, &[
            "The declaration's own file supplies established references and name-only suggestions",
            "Supported package resolution adds proven references from other files",
            "`--callers` for incoming calls and `--callees` for outgoing calls",
            "The callee report names the target declaration when package resolution proves the binding",
            "List only the calls the declaration's own body makes, uncertain and external ones included",
        ]);
    }
}

#[test]
fn reference_command_help_scopes_blast_radius_to_the_package() {
    let repo = Repo::unborn();
    assert_help_contains(&repo, &["blast-radius", "-h"], &[
        "Report the declarations changed against a Git base and what depends on them within the package",
    ]);
}

#[test]
fn reference_command_help_explains_blast_radius_evidence() {
    let repo = Repo::unborn();
    assert_help_contains(&repo, &["blast-radius", "--help"], &[
        "`established` for a binding in the declaration's own file",
        "`resolved` for a proven binding from another file",
        "`name_only` for an unproven same-name use",
        "`dangling` when the analysis proves that it bound to the removed declaration at BASE and has no current binding",
        "Filters select the changes. The whole package, including tests, is searched for dependents",
    ]);
}
