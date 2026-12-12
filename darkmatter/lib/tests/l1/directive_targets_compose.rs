//! A `::file`, `::code`, or `::url` target that is a single `{{ … }}` is a
//! typed value whether or not it is quoted: `null` and `""` skip the
//! directive with one `transclude/missing` warning at the authored target
//! token, and a concrete value becomes exactly one target, so a path with
//! spaces, quotes, line breaks, or option-like text neither splits into
//! options nor adds a directive. The directive's real options still apply.

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::expression::DiagnosticSource;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeReport, ComposeRequest};
use darkmatter::markdown::{Markdown, MarkdownError};
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// A repository with `files` written into it.
fn repository(files: &[(&str, &str)]) -> TempDir {
    let repo = TempDir::new().unwrap();
    std::fs::create_dir_all(repo.path().join(".git")).unwrap();
    for (name, content) in files {
        let path = repo.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }
    repo
}

/// A request in the repository's frozen context, with an empty shell policy
/// under its own home, so nothing reads the real working tree or host.
fn request(root: &Path) -> ComposeRequest {
    let home = root.join(".home");
    std::fs::create_dir_all(&home).unwrap();
    let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
        .with_repository_root(root);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
        .with_config_snapshot(crate::request_support::shell_config(&home, &[]));
    crate::request_support::request_in(options, context)
}

/// `content` written as `doc.md` in `repo` and composed.
fn compose(
    repo: &TempDir,
    content: &str,
    change: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> (PathBuf, Result<(String, ComposeReport), MarkdownError>) {
    let path = repo.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    let root = Markdown::try_from(path.as_path()).unwrap();
    let request = request(repo.path()).map_options(change);
    let composed = root.compose_with(&request).map(|(document, report)| (document.content().to_string(), report));
    (path, composed)
}

fn at(file: &Path, line: usize, column: usize) -> Option<DiagnosticSource> {
    Some(DiagnosticSource::at(Some(biscuit_file::canonicalize_simplified(file).unwrap()), line, column))
}

/// The reported source with its file canonicalized: the root document keeps
/// the spelling it was opened with, which on macOS is `/var/…` while the
/// canonical temp path is `/private/var/…`.
fn reported(source: Option<DiagnosticSource>) -> Option<DiagnosticSource> {
    source.map(|mut source| {
        source.file = source.file.map(|file| biscuit_file::canonicalize_simplified(&file).unwrap());
        source
    })
}

#[test]
fn a_null_or_empty_whole_target_is_skipped_in_every_quoting_form() {
    let repo = repository(&[]);
    for directive in ["file", "code", "url"] {
        for (open, close) in [("", ""), ("\"", "\""), ("'", "'")] {
            for (value, failure) in [("null", "null_target"), ("\"\"", "empty_target")] {
                let token = format!("{open}{{{{ focus }}}}{close}");
                let content = format!("---\nfocus: {value}\n---\nBefore\n\n::{directive} {token} when=\"true\"\n\nAfter\n");
                let case = format!("::{directive} {token} with focus: {value}");
                let (path, composed) = compose(&repo, &content, |options| options);
                let (document, report) = composed.unwrap_or_else(|error| panic!("{case}: {error}"));
                assert_eq!(document.split_whitespace().collect::<Vec<_>>(), ["Before", "After"], "{case}");

                let [warning] = &report.warnings[..] else {
                    panic!("{case}: one warning in {:#?}", report.warnings);
                };
                let record = warning_diagnostic(warning);
                let event = record.user_event().unwrap();
                assert_eq!(event.facts().classification.as_str(), "transclude/missing", "{case}");
                assert_eq!(
                    event.facts().detail(),
                    &serde_json::json!({"reason": "absent_target", "name": "focus", "directive": directive, "failure": failure, "certain": true}),
                    "{case}"
                );
                // Line 6 of the file; the target token starts after `::{directive} `.
                assert_eq!(reported(record.source), at(&path, 6, directive.len() + 4), "{case}");
            }
        }
    }
}

#[test]
fn a_quoted_null_target_passes_approval_discovery() {
    let repo = repository(&[]);
    let path = repo.path().join("doc.md");
    std::fs::write(&path, "---\nfocus: null\n---\nBefore\n\n::file \"{{ focus }}\"\n\nAfter\n").unwrap();
    let root = Markdown::try_from(path.as_path()).unwrap();
    let preflight = root.compose_preflight(&request(repo.path())).expect("discovery skips the absent target");
    assert!(preflight.entries.is_empty());
}

#[test]
fn an_authored_empty_target_stays_malformed() {
    let repo = repository(&[]);
    for target in ["\"\"", "''"] {
        let (_, composed) = compose(&repo, &format!("Before\n\n::file {target} when=\"false\"\n\nAfter\n"), |options| options);
        let error = composed.expect_err("an empty target as written is malformed");
        let codes: Vec<_> = error_diagnostics(&error)
            .into_iter()
            .map(|diagnostic| diagnostic.user_event().unwrap().facts().classification.as_str().to_string())
            .collect();
        assert_eq!(codes, ["directive/malformed"], "{target}");
    }
}

#[test]
fn a_whole_or_template_value_with_spaces_is_one_target() {
    let repo = repository(&[("my notes/a b.md", "SPACED\n")]);
    for line in [
        "::file {{ path }}",
        "::file \"{{ path }}\"",
        "::file '{{ path }}'",
        "::file \"{{ dir }}/a b.md\"",
    ] {
        let content = format!("---\npath: my notes/a b.md\ndir: my notes\n---\nBefore\n\n{line}\n\nAfter\n");
        let (_, composed) = compose(&repo, &content, |options| options);
        let (document, report) = composed.unwrap_or_else(|error| panic!("{line}: {error}"));
        assert_eq!(document.split_whitespace().collect::<Vec<_>>(), ["Before", "SPACED", "After"], "{line}");
        assert!(report.warnings.is_empty(), "{line}: {:#?}", report.warnings);
    }
}

#[test]
fn an_evaluated_target_keeps_the_directive_options_it_was_written_with() {
    // The value spells an option; the file it names exists.
    let name = "x when=false.md";
    let repo = repository(&[(name, "LITERAL NAME\n")]);
    for (quote, when, included) in [("", "true", true), ("\"", "true", true), ("", "false", false), ("'", "false", false)] {
        let content = format!("---\npath: \"{name}\"\n---\nBefore\n\n::file {quote}{{{{ path }}}}{quote} when=\"{when}\"\n\nAfter\n");
        let (_, composed) = compose(&repo, &content, |options| options);
        let (document, _) = composed.unwrap_or_else(|error| panic!("{quote} {when}: {error}"));
        assert_eq!(document.contains("LITERAL NAME"), included, "{quote} when={when}: {document}");
        assert!(document.contains("Before") && document.contains("After"));
    }
}

#[test]
fn an_evaluated_target_with_quotes_or_line_breaks_adds_no_option_or_directive() {
    let repo = repository(&[("secret.md", "SECRET\n")]);
    for value in [
        "gone.md\n::file ./secret.md",
        "gone\".md when=\"false",
        "gone.md\" ::file ./secret.md",
    ] {
        let frontmatter = serde_json::to_string(value).unwrap();
        for quote in ["", "\""] {
            let content =
                format!("---\npath: {frontmatter}\n---\nBefore\n\n::file {quote}{{{{ path }}}}{quote} when=\"true\"\n\nAfter\n");
            let case = format!("{value:?} quoted with {quote:?}");
            let (_, composed) = compose(&repo, &content, |options| options.with_allow_missing_transclusions(true));
            let (document, report) = composed.unwrap_or_else(|error| panic!("{case}: {error}"));
            assert!(!document.contains("SECRET"), "{case}: {document}");
            assert_eq!(document.split_whitespace().collect::<Vec<_>>(), ["Before", "After"], "{case}");
            let recovered: Vec<_> = report.warnings.iter().filter_map(|warning| warning.recovered_reference()).collect();
            assert_eq!(recovered, [value], "{case}");
        }
    }
}
