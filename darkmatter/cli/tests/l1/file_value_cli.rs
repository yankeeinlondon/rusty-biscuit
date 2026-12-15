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
