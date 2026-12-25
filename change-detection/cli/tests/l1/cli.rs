//! The `change` binary: argument handling, output routing and exit codes.
//!
//! Every spawn goes through [`change`], which runs in a temporary directory
//! with a hermetic environment: no user or system Git configuration, no
//! inherited `GIT_*` variables, and a private `HOME`.

use std::path::Path;
use std::process::{Command, Output};

/// A `change` command in `dir` that reads nothing from the host's Git setup.
fn change(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("change"));
    hermetic(&mut command, dir);
    command.args(args);
    command
}

fn hermetic(command: &mut Command, dir: &Path) {
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().starts_with("GIT_") {
            command.env_remove(&name);
        }
    }
    let home = dir.join(".home");
    std::fs::create_dir_all(&home).expect("create the private home");
    command
        .current_dir(dir)
        .env("HOME", &home)
        .env("USERPROFILE", &home)
        .env("XDG_CONFIG_HOME", home.join(".config"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", home.join("gitconfig"))
        // Stop discovery at the temporary directory, so a test outside Git is
        // outside Git even when the temp root sits inside a checkout.
        .env("GIT_CEILING_DIRECTORIES", dir.parent().unwrap_or(dir))
        .env("NO_COLOR", "1")
        .env_remove("CLICOLOR_FORCE")
        .env_remove("OUTPUT_COLUMNS");
}

fn run(command: &mut Command) -> Output {
    command.output().expect("spawn change")
}

fn stdout(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).expect("stdout is UTF-8")
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).expect("stderr is UTF-8")
}

/// A directory that no Git discovery from it can reach a repository from.
fn outside_git() -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("temp dir");
    std::fs::create_dir(root.path().join("work")).expect("work dir");
    root
}

#[test]
fn help_and_version_are_informational() {
    let dir = outside_git();
    let work = dir.path().join("work");

    let help = run(&mut change(&work, &["--help"]));
    assert_eq!(help.status.code(), Some(0), "{}", stderr(&help));
    // `bin_name` keeps `change.exe` out of the usage line on Windows.
    assert!(stdout(&help).contains("Usage: change"), "{}", stdout(&help));

    let version = run(&mut change(&work, &["--version"]));
    assert_eq!(version.status.code(), Some(0));
    assert_eq!(stdout(&version).trim(), format!("change {}", env!("CARGO_PKG_VERSION")));
}

#[test]
fn invalid_arguments_exit_two_with_nothing_on_stdout() {
    let dir = outside_git();
    let work = dir.path().join("work");
    for args in [
        &["--plain", "--json"][..],
        &["repo", "--staged", "--base", "x", "--head", "y"],
        &["repo", "--base", "x"],
    ] {
        let output = run(&mut change(&work, args));
        assert_eq!(output.status.code(), Some(2), "{args:?}: {}", stderr(&output));
        assert!(output.stdout.is_empty(), "{args:?}: {}", stdout(&output));
        assert!(!output.stderr.is_empty(), "{args:?}: a usage error explains itself");
    }
}

#[test]
fn bare_change_outside_git_shows_help_and_succeeds() {
    let dir = outside_git();
    let output = run(&mut change(&dir.path().join("work"), &[]));
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    assert!(stdout(&output).contains("Usage: change"), "{}", stdout(&output));
}

#[test]
fn explicit_repo_outside_git_fails() {
    let dir = outside_git();
    let output = run(&mut change(&dir.path().join("work"), &["repo"]));
    assert_eq!(output.status.code(), Some(1), "stdout: {}", stdout(&output));
    assert!(!stdout(&output).contains("Usage:"), "only bare `change` answers with help");
}

#[test]
fn json_outside_git_emits_one_failed_report() {
    let dir = outside_git();
    let output = run(&mut change(&dir.path().join("work"), &["--json"]));
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(stderr(&output), "", "JSON mode keeps stderr empty");

    let text = stdout(&output);
    let mut documents = serde_json::Deserializer::from_str(&text).into_iter::<serde_json::Value>();
    let report = documents.next().expect("one document").expect("valid JSON");
    assert!(documents.next().is_none(), "exactly one document: {text}");
    assert_eq!(report["outcome"], "failed", "{text}");
    assert_eq!(report["schema_version"], 1);
    // A comparison that never reached analysis has no test-input limit.
    assert_eq!(report["limits"], serde_json::json!([]), "{text}");
    assert_eq!(report["diagnostics"][0]["code"], "not_a_repository", "{text}");
}

// ---------------------------------------------------------------------------
// Inside a real repository. These need the analyzer behind `analyze`.

/// A fresh repository with one commit of `README.md`, created with the same
/// hermetic environment the command runs in.
fn repository() -> tempfile::TempDir {
    let root = tempfile::tempdir().expect("temp dir");
    let work = root.path().join("work");
    std::fs::create_dir(&work).expect("work dir");
    std::fs::write(work.join("README.md"), "one\n").expect("write README");
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        hermetic(&mut command, &work);
        let output = command
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"])
            .args(["-c", "commit.gpgsign=false", "-c", "init.defaultBranch=main"])
            .args(args)
            .output()
            .expect("spawn git");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    git(&["init", "--quiet"]);
    git(&["add", "README.md"]);
    git(&["commit", "--quiet", "--no-verify", "-m", "initial"]);
    root
}

#[test]
fn json_in_a_clean_repository_completes() {
    let dir = repository();
    let output = run(&mut change(&dir.path().join("work"), &["--json"]));
    let text = stdout(&output);
    assert_eq!(stderr(&output), "");
    let report: serde_json::Value = serde_json::from_str(&text).expect("one JSON report");
    assert_eq!(report["outcome"], "completed", "{text}");
    assert_eq!(report["files"], serde_json::json!([]), "{text}");
    // An analyzed comparison always says which tests read it is unknown.
    assert_eq!(
        report["limits"],
        serde_json::json!([{"code": "test_input_facts_missing", "analysis": "test_input", "side": "both"}]),
        "{text}"
    );
    assert_eq!(output.status.code(), Some(0));
}

#[test]
fn plain_in_a_repository_reports_an_edit_without_escapes() {
    let dir = repository();
    let work = dir.path().join("work");
    std::fs::write(work.join("README.md"), "two\n").expect("edit README");

    let output = run(&mut change(&work, &["repo", "--plain"]));
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(!text.contains('\u{1b}'), "{text:?}");
    assert!(text.contains("modified README.md"), "{text}");
    assert!(text.contains("Limits") && text.contains("Effects"), "{text}");
}

#[test]
fn plain_worktree_staging_only_rows_summarize_accurately_with_no_effects() {
    let dir = repository();
    let work = dir.path().join("work");
    std::fs::create_dir_all(work.join("docs")).expect("docs dir");
    std::fs::write(work.join("docs/guide.md"), "---\nblast_radius:\n  - README.md\n  - added.txt\n---\n# Guide\n")
        .expect("write guide");
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        hermetic(&mut command, &work);
        let output = command
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("spawn git");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    git(&["add", "docs/guide.md"]);
    git(&["commit", "--quiet", "--no-verify", "-m", "add guide"]);

    std::fs::write(work.join("README.md"), "staged\n").expect("stage edit");
    std::fs::write(work.join("added.txt"), "staged addition\n").expect("stage add");
    git(&["add", "README.md", "added.txt"]);
    std::fs::write(work.join("README.md"), "one\n").expect("restore edit");
    std::fs::remove_file(work.join("added.txt")).expect("remove addition");

    let output = run(&mut change(&work, &["repo", "--plain"]));
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("No changed files (2 unchanged on disk)."), "{text}");
    assert!(text.contains("unchanged on disk README.md (staged)"), "{text}");
    assert!(text.contains("unchanged on disk added.txt (staged)"), "{text}");
    assert!(text.contains("blast_radius_unresolved in documentation, both sides: docs/guide.md"), "{text}");
    assert!(text.contains("No possible effects were found."), "{text}");
}

#[test]
fn plain_staged_rust_rename_reports_removed_test_and_new_side_limit() {
    let dir = repository();
    let work = dir.path().join("work");
    std::fs::create_dir_all(work.join("src")).expect("src dir");
    std::fs::create_dir_all(work.join("tests")).expect("tests dir");
    std::fs::write(work.join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n")
        .expect("write manifest");
    std::fs::write(work.join("src/lib.rs"), "pub fn ok() {}\n").expect("write lib");
    std::fs::write(
        work.join("tests/probe.rs"),
        "fn helper() -> u32 { 1 }\n\n#[test]\nfn checks() {\n    assert_eq!(helper(), 1);\n}\n",
    )
    .expect("write test");
    let git = |args: &[&str]| {
        let mut command = Command::new("git");
        hermetic(&mut command, &work);
        let output = command
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid"])
            .args(["-c", "commit.gpgsign=false"])
            .args(args)
            .output()
            .expect("spawn git");
        assert!(output.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&output.stderr));
    };
    git(&["add", "-A"]);
    git(&["commit", "--quiet", "--no-verify", "-m", "add rust test"]);

    std::fs::rename(work.join("tests/probe.rs"), work.join("tests/probe.rs.disabled")).expect("rename");
    git(&["add", "-A"]);

    let output = run(&mut change(&work, &["repo", "--staged", "--plain"]));
    assert_eq!(output.status.code(), Some(0), "stderr: {}", stderr(&output));
    let text = stdout(&output);
    assert!(text.contains("renamed tests/probe.rs -> tests/probe.rs.disabled"), "{text}");
    assert!(text.contains("2 declarations") && text.contains("1 test change"), "{text}");
    assert!(text.contains("unsupported_format in config, new side: tests/probe.rs.disabled"), "{text}");
    assert!(!text.contains("unsupported_format in config, old side: tests/probe.rs"), "{text}");
}
