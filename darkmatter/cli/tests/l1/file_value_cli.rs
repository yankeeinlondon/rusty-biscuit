//! `md compose` end to end for a resolved `file` value supplied by a caller
//! from a subdirectory of the launch checkout: what the run prints, what a
//! data report carries, and what a lifecycle action and a transclusion of the
//! bound value read.
//!
//! Each fixture is a fresh repository holding `sub/mod.md` (committed, then
//! changed, so dirty), the receiving document `docs/prompt.md`, and
//! `docs/sub/mod.md`, a same-named neighbor of that document that ordinary
//! lookup of the text `sub/mod.md` from `docs/` would select.

use crate::common;

use common::CliProcessFixture;
use darkmatter::markdown::Markdown;
use std::path::{Path, PathBuf};

const ROOT_BODY: &str = "---\ntitle: root\n---\nROOT-FILE\n";
const SHADOW_BODY: &str = "---\ntitle: shadow\n---\nSHADOW-FILE\n";

/// The repository root, with `prompt` written as `docs/prompt.md`; `None`
/// when `git` is unavailable on this host.
fn checkout(process: &CliProcessFixture, prompt: &str) -> Option<PathBuf> {
    let repo = process.cwd().to_path_buf();
    if !process.initialize_repository_at(&repo) {
        return None;
    }
    process.write_file(repo.join("sub/mod.md"), "---\ntitle: before\n---\n");
    assert!(process.commit_all(&repo), "the fixture commit must succeed");
    process.write_file(repo.join("sub/mod.md"), ROOT_BODY);
    process.write_file(repo.join("docs/sub/mod.md"), SHADOW_BODY);
    process.write_file(repo.join("docs/prompt.md"), prompt);
    Some(repo)
}

/// Runs `md compose` from `repo/sub` with `spec=mod.md` and `extra`.
fn compose_from_sub(process: &CliProcessFixture, repo: &Path, extra: &[&str]) -> std::process::Output {
    process
        .command_builder()
        .ambient_context(&repo.join("sub"))
        .build()
        .arg("compose")
        .arg(repo.join("docs/prompt.md"))
        .arg("spec=mod.md")
        .args(extra)
        .output()
        .expect("md runs")
}

fn stdout(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// The frontmatter of the Markdown document `text`.
fn frontmatter_of(text: &str) -> serde_json::Map<String, serde_json::Value> {
    let markdown: Markdown = text.into();
    markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect()
}

const DIRTY_PROMPT: &str = "---\n$schema:\n  spec: file(required;eager)\ndirty: \"{{ contains(ctx.dirty_files, spec) }}\"\n---\nspec={{ spec }} dirty={{ dirty }}\n";

/// Criterion 8: the printed frontmatter shows the spelling readers saw during
/// the run, and the comparison against the Git list used it.
#[test]
fn file_value_printed_frontmatter_carries_the_spelling() {
    let process = CliProcessFixture::named("file-value-printed");
    let Some(repo) = checkout(&process, DIRTY_PROMPT) else {
        return;
    };
    let output = compose_from_sub(&process, &repo, &["--frontmatter"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let printed = stdout(&output);
    let frontmatter = frontmatter_of(&printed);
    assert_eq!(frontmatter["spec"], "sub/mod.md", "{printed}");
    assert_eq!(frontmatter["dirty"], true, "{printed}");
    assert!(printed.contains("spec=sub/mod.md dirty=true"), "{printed}");
}

/// Criterion 8: the Markdown inside a data report is the same document the
/// Markdown output prints.
#[test]
fn file_value_data_report_document_carries_the_spelling() {
    let process = CliProcessFixture::named("file-value-report");
    let Some(repo) = checkout(&process, DIRTY_PROMPT) else {
        return;
    };
    let printed = compose_from_sub(&process, &repo, &["--frontmatter"]);
    assert!(printed.status.success(), "{}", stderr(&printed));
    let output = compose_from_sub(&process, &repo, &["--frontmatter", "--output", "json"]);
    assert!(output.status.success(), "{}", stderr(&output));
    let report: serde_json::Value = serde_json::from_str(stdout(&output).trim()).expect("one JSON report");
    let document = report["document"].as_str().unwrap_or_else(|| panic!("a Markdown document: {report:#}"));
    assert_eq!(frontmatter_of(document)["spec"], "sub/mod.md", "{document}");
    // The report's document omits the final newline the stream adds.
    assert_eq!(document, stdout(&printed).trim_end(), "the report carries the printed document");
}

/// Criterion 3: a lifecycle action reading the bound value opens the file the
/// caller selected, not the receiving document's same-named neighbor; a plain
/// string with the same text still selects the neighbor.
#[test]
fn file_value_lifecycle_action_reads_the_bound_file() {
    let process = CliProcessFixture::named("file-value-lifecycle");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ncomposed:\n  - info: \"bound={{ frontmatter(spec, 'title') }} plain={{ frontmatter('sub/mod.md', 'title') }}\"\n---\nbody\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    let output = compose_from_sub(&process, &repo, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stderr(&output).contains("bound=root plain=shadow"), "{}", stderr(&output));
}

/// Criteria 3 and 6: the reference check that runs before composition and the
/// composition itself include the same bound file.
#[test]
fn file_value_transclusion_check_and_composition_select_the_bound_file() {
    let process = CliProcessFixture::named("file-value-transclusion");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\n---\n::file {{ spec }}\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    let output = compose_from_sub(&process, &repo, &[]);
    assert!(output.status.success(), "{}", stderr(&output));
    let printed = stdout(&output);
    assert!(printed.contains("ROOT-FILE"), "{printed}");
    assert!(!printed.contains("SHADOW-FILE"), "{printed}");
}

// ── One file, every way a caller can name it ────────────────────────────────

/// Runs `md compose docs/prompt.md --frontmatter` from `launch` (relative to
/// `repo`) with `setters`.
fn compose_printed(process: &CliProcessFixture, repo: &Path, launch: &str, setters: &[String]) -> std::process::Output {
    process
        .command_builder()
        .ambient_context(&repo.join(launch))
        .build()
        .arg("compose")
        .arg(repo.join("docs/prompt.md"))
        .args(setters)
        .arg("--frontmatter")
        .output()
        .expect("md runs")
}

/// The reference a row's caller writes for `sub/mod.md` from `launch`.
fn reference_for(repo: &Path, launch: &str, form: &str) -> String {
    match (launch, form) {
        ("", "implicit") => "sub/mod.md".to_string(),
        ("", "explicit") => "./sub/mod.md".to_string(),
        ("sub", "implicit") => "mod.md".to_string(),
        ("sub", "explicit") => "./mod.md".to_string(),
        (_, "absolute") => repo.join("sub").join("mod.md").to_string_lossy().into_owned(),
        row => panic!("no reference for {row:?}"),
    }
}

/// Every row prints the same effective frontmatter and body: the spelling
/// `sub/mod.md`, a member of the dirty list, however the caller named it.
fn assert_one_spelling(launch: &str, form: &str) {
    let process = CliProcessFixture::named(&format!("file-value-form-{form}-{}", if launch.is_empty() { "root" } else { launch }));
    let Some(repo) = checkout(&process, DIRTY_PROMPT) else {
        return;
    };
    let setter = format!("spec={}", reference_for(&repo, launch, form));
    let output = compose_printed(&process, &repo, launch, std::slice::from_ref(&setter));
    assert!(output.status.success(), "{setter}: {}", stderr(&output));
    let printed = stdout(&output);
    let frontmatter = frontmatter_of(&printed);
    assert_eq!(frontmatter["spec"], "sub/mod.md", "{setter}: {printed}");
    assert_eq!(frontmatter["dirty"], true, "{setter}: {printed}");
    assert!(printed.contains("spec=sub/mod.md dirty=true"), "{setter}: {printed}");
}

macro_rules! one_spelling_rows {
    ($($name:ident => ($launch:literal, $form:literal),)*) => {
        $(
            #[test]
            fn $name() {
                assert_one_spelling($launch, $form);
            }
        )*
    };
}

one_spelling_rows! {
    file_value_root_implicit_reference_is_spelled_from_the_checkout => ("", "implicit"),
    file_value_root_explicit_reference_is_spelled_from_the_checkout => ("", "explicit"),
    file_value_root_absolute_reference_is_spelled_from_the_checkout => ("", "absolute"),
    file_value_subdirectory_implicit_reference_is_spelled_from_the_checkout => ("sub", "implicit"),
    file_value_subdirectory_explicit_reference_is_spelled_from_the_checkout => ("sub", "explicit"),
    file_value_subdirectory_absolute_reference_is_spelled_from_the_checkout => ("sub", "absolute"),
}

/// The four Git lists hold the same spelling as a selected file: a staged,
/// an untracked, and a dirty source file are members of their lists, and a
/// clean file (the control) is a member of none.
#[test]
fn file_value_git_lists_and_a_clean_control_use_the_spelling() {
    let process = CliProcessFixture::named("file-value-git-lists");
    let prompt = "---\n$schema:\n  staged: file(required;eager)\n  fresh: file(required;eager)\n  code: file(required;eager)\n  clean: file(required;eager)\n\
                  in_staged: \"{{ contains(ctx.staged_files, staged) }}\"\n\
                  in_untracked: \"{{ contains(ctx.untracked_files, fresh) }}\"\n\
                  in_source: \"{{ contains(ctx.dirty_source_code_files, code) }}\"\n\
                  clean_dirty: \"{{ contains(ctx.dirty_files, clean) }}\"\n---\nlists\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    process.write_file(repo.join("sub/staged.md"), "before\n");
    process.write_file(repo.join("sub/lib.rs"), "fn before() {}\n");
    process.write_file(repo.join("sub/clean.md"), "clean\n");
    assert!(process.commit_all(&repo), "the fixture commit must succeed");
    process.write_file(repo.join("sub/staged.md"), "after\n");
    assert!(process.stage(&repo, "sub/staged.md"), "the fixture stage must succeed");
    process.write_file(repo.join("sub/lib.rs"), "fn after() {}\n");
    process.write_file(repo.join("sub/new.md"), "untracked\n");

    let setters = ["staged=staged.md", "fresh=new.md", "code=lib.rs", "clean=./clean.md"].map(String::from);
    let output = compose_printed(&process, &repo, "sub", &setters);

    assert!(output.status.success(), "{}", stderr(&output));
    let printed = stdout(&output);
    let frontmatter = frontmatter_of(&printed);
    for (key, spelling) in [("staged", "sub/staged.md"), ("fresh", "sub/new.md"), ("code", "sub/lib.rs"), ("clean", "sub/clean.md")] {
        assert_eq!(frontmatter[key], spelling, "{printed}");
    }
    for key in ["in_staged", "in_untracked", "in_source"] {
        assert_eq!(frontmatter[key], true, "{key}: {printed}");
    }
    assert_eq!(frontmatter["clean_dirty"], false, "{printed}");
}

// ── What a shell receives ────────────────────────────────────────────────────

/// The `darkmatter-argv-recorder` fixture, copied into the fixture `bin` as
/// `argv-recorder`, stands in for any command: the evidence is the argument
/// vector it received, on every platform.
const ARGV_PROMPT: &str = "---\n$schema:\n  spec: file(required;eager)\nspelled: \"$(argv-recorder {{ spec }})\"\nselected: \"$(argv-recorder {{ absolute(spec) }})\"\n---\nARGV\n";

/// A command receives the spelling, and `absolute(spec)` the selected entry,
/// from the launch root and from below it alike. The approval set holds the
/// exact bytes the run executes: the spelling is approved only as
/// `sub/mod.md`, never as the text the caller typed.
fn assert_shell_arguments(launch: &str, reference: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let process = CliProcessFixture::named(&format!("file-value-argv-{}", if launch.is_empty() { "root" } else { launch }));
    let Some(repo) = checkout(&process, ARGV_PROMPT) else {
        return;
    };
    std::fs::copy(
        biscuit_test_harness::bin_exe!("darkmatter-argv-recorder"),
        process.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the recorder fixture binary is built with `test-fixtures`");
    let records = process.tmp_dir().join("argv.bin");
    process.shell_permissions(&["exact argv-recorder sub/mod.md", "template argv-recorder {{ string }}"]);

    let output = process
        .command_builder()
        .ambient_context(&repo.join(launch))
        .build()
        .env(ARGV_RECORDER_FILE, &records)
        .arg("compose")
        .arg(repo.join("docs/prompt.md"))
        .arg(format!("spec={reference}"))
        .output()
        .expect("md runs");

    assert!(output.status.success(), "{}", stderr(&output));
    let runs = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{}", stderr(&output)));
    assert_eq!(runs.len(), 2, "{runs:?}");
    assert!(runs.contains(&vec!["sub/mod.md".to_string()]), "{runs:?}");
    let selected = runs
        .iter()
        .find(|run| run.as_slice() != ["sub/mod.md"])
        .and_then(|run| run.first())
        .unwrap_or_else(|| panic!("no selected argument: {runs:?}"));
    assert_eq!(
        biscuit_file::canonicalize_simplified(Path::new(selected)).unwrap(),
        biscuit_file::canonicalize_simplified(&repo.join("sub/mod.md")).unwrap(),
        "{runs:?}"
    );
}

#[test]
fn file_value_shell_at_the_launch_root_receives_the_spelling() {
    assert_shell_arguments("", "sub/mod.md");
}

#[test]
fn file_value_shell_below_the_launch_root_receives_the_spelling_and_absolute_entry() {
    assert_shell_arguments("sub", "mod.md");
}

/// The spelling the caller did not type is the only one approved: approving
/// the typed text leaves the command unapproved, and it never runs.
#[test]
fn file_value_shell_approval_of_the_typed_text_does_not_cover_the_spelling() {
    let process = CliProcessFixture::named("file-value-argv-typed");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nspelled: \"$(printf '[%s]' {{ spec }})\"\n---\nspelled={{ spelled }}\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    process.shell_permissions(&["exact printf [%s] mod.md"]);

    let output = compose_printed(&process, &repo, "sub", &["spec=mod.md".to_string()]);

    assert!(!output.status.success(), "{}", stdout(&output));
    let stderr = stderr(&output);
    assert!(stderr.contains("shell/not-approved"), "{stderr}");
    assert!(stderr.contains("exact printf [%s] sub/mod.md"), "the run names the spelling to approve: {stderr}");
}

// ── Symlinks and drive letters ───────────────────────────────────────────────

/// A checkout entry that is a symlink to another checkout file is spelled
/// by the link's own path and reads the file it leads to.
#[cfg(unix)]
#[test]
fn file_value_symlink_inside_the_checkout_keeps_the_entry_name() {
    let process = CliProcessFixture::named("file-value-symlink-inside");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ntitle_read: \"{{ frontmatter(spec, 'title') }}\"\n---\nspec={{ spec }} read={{ title_read }}\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    std::os::unix::fs::symlink("mod.md", repo.join("sub/inside.md")).unwrap();

    let output = compose_printed(&process, &repo, "sub", &["spec=inside.md".to_string()]);

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("spec=sub/inside.md read=root"), "{}", stdout(&output));
}

/// A checkout entry that is a symlink leading out of the checkout is
/// refused: its spelling grants no permission to follow it.
#[cfg(unix)]
#[test]
fn file_value_symlink_escaping_the_checkout_is_refused() {
    let process = CliProcessFixture::named("file-value-symlink-escape");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ntitle_read: \"{{ frontmatter(spec, 'title') }}\"\n---\nread={{ title_read }}\n\n::file {{ spec }}\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    let outside = process.home().join("outside.md");
    std::fs::write(&outside, "---\ntitle: outside\n---\nOUTSIDE-FILE\n").unwrap();
    std::os::unix::fs::symlink(&outside, repo.join("sub/escape.md")).unwrap();

    let output = compose_printed(&process, &repo, "sub", &["spec=escape.md".to_string()]);

    assert!(!output.status.success(), "stdout:\n{}\nstderr:\n{}", stdout(&output), stderr(&output));
    assert!(!stdout(&output).contains("OUTSIDE-FILE") && !stdout(&output).contains("read=outside"), "{}", stdout(&output));
    assert!(stderr(&output).contains("/spec"), "the refusal names the property: {}", stderr(&output));
}

/// Runs `md compose alias/docs/prompt.md --frontmatter` from `alias/sub`,
/// where `alias` is a symlink to the checkout: the document path keeps the
/// alias while the process directory is the real one, as every macOS temp
/// directory (`/var` against `/private/var`) does.
#[cfg(unix)]
fn compose_through_an_alias(process: &CliProcessFixture, repo: &Path, setter: &str) -> std::process::Output {
    let alias = process.workspace_path().join("alias");
    std::os::unix::fs::symlink(repo, &alias).unwrap();
    process
        .command_builder()
        .ambient_context(&alias.join("sub"))
        .build()
        .arg("compose")
        .arg(alias.join("docs/prompt.md"))
        .arg(setter)
        .arg("--frontmatter")
        .output()
        .expect("md runs")
}

/// The checkout named through a symlinked parent still bounds a caller's
/// relative reference: a link leading out of it is refused.
#[cfg(unix)]
#[test]
fn file_value_symlink_escaping_an_aliased_checkout_is_refused() {
    let process = CliProcessFixture::named("file-value-symlink-alias-escape");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ntitle_read: \"{{ frontmatter(spec, 'title') }}\"\n---\nread={{ title_read }}\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };
    let outside = process.home().join("outside.md");
    std::fs::write(&outside, "---\ntitle: outside\n---\nOUTSIDE-FILE\n").unwrap();
    std::os::unix::fs::symlink(&outside, repo.join("sub/escape.md")).unwrap();

    let output = compose_through_an_alias(&process, &repo, "spec=escape.md");

    assert!(!output.status.success(), "stdout:\n{}\nstderr:\n{}", stdout(&output), stderr(&output));
    assert!(!stdout(&output).contains("read=outside"), "{}", stdout(&output));
    assert!(stderr(&output).contains("/spec"), "the refusal names the property: {}", stderr(&output));
}

/// The control for the aliased checkout: an entry inside it is selected.
#[cfg(unix)]
#[test]
fn file_value_an_entry_of_an_aliased_checkout_is_selected() {
    let process = CliProcessFixture::named("file-value-symlink-alias-inside");
    let prompt = "---\n$schema:\n  spec: file(required;eager)\ntitle_read: \"{{ frontmatter(spec, 'title') }}\"\n---\nread={{ title_read }}\n";
    let Some(repo) = checkout(&process, prompt) else {
        return;
    };

    let output = compose_through_an_alias(&process, &repo, "spec=mod.md");

    assert!(output.status.success(), "{}", stderr(&output));
    assert!(stdout(&output).contains("read=root"), "{}", stdout(&output));
}

/// On Windows a caller may name the file by a drive-letter path with either
/// separator; the spelling is Git's forward-slash path, so it is a member of
/// the dirty list Git reported.
#[cfg(windows)]
#[test]
fn file_value_windows_drive_letter_reference_is_a_git_list_member() {
    let process = CliProcessFixture::named("file-value-drive-letter");
    let Some(repo) = checkout(&process, DIRTY_PROMPT) else {
        return;
    };
    let native = repo.join("sub").join("mod.md").to_string_lossy().into_owned();
    assert!(native.as_bytes().get(1) == Some(&b':'), "a drive-letter path: {native}");
    for reference in [native.clone(), native.replace('\\', "/")] {
        let output = compose_printed(&process, &repo, "sub", &[format!("spec={reference}")]);
        assert!(output.status.success(), "{reference}: {}", stderr(&output));
        let printed = stdout(&output);
        let frontmatter = frontmatter_of(&printed);
        assert_eq!(frontmatter["spec"], "sub/mod.md", "{reference}: {printed}");
        assert_eq!(frontmatter["dirty"], true, "{reference}: {printed}");
    }
}
