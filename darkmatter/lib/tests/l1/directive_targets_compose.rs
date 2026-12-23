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

/// A name holding each quote delimiter followed by a space.
const APOSTROPHE_NAME: &str = "authors' notes";
const DOUBLE_QUOTE_NAME: &str = "the \"final\" report";

/// Where a `{{ name }}` path template points for `directive`, and the text
/// its inclusion adds: a local `notes/<name>.md` (written into `repo`), or
/// the allowed loopback child with the name in its URL fragment.
fn named_target(
    repo: &TempDir,
    directive: &str,
    names: &[&str],
) -> (Option<crate::network_approval::Responder>, String, &'static str, &'static str) {
    if directive == "url" {
        let server = crate::network_approval::Responder::start();
        let prefix = server.url("/child.md#");
        return (Some(server), prefix, "", "Remote child.");
    }
    for name in names {
        let path = repo.path().join("notes").join(format!("{name}.md"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "CHILD\n").unwrap();
    }
    (None, "./notes/".to_string(), ".md", "CHILD")
}

fn remote(options: ComposeOptions) -> ComposeOptions {
    options.with_allow_remote_transclusion(true).with_allowed_host("127.0.0.1")
}

/// A path template quoted with the delimiter its value also holds, followed
/// by a space, is one target in ordinary composition: unguarded, under its
/// own true `when=`, in a `::block`, and in a selecting `::filter`, the
/// existing child is included once (as code for `::code`) and nothing
/// warns.
fn assert_quoted_name_composes(directive: &str, quote: &str) {
    let name = if quote == "'" { APOSTROPHE_NAME } else { DOUBLE_QUOTE_NAME };
    let repo = repository(&[]);
    let (server, prefix, suffix, included) = named_target(&repo, directive, &[name]);
    let target = format!("{quote}{prefix}{{{{ name }}}}{suffix}{quote}");
    for body in [
        format!("::{directive} {target}"),
        format!("::{directive} {target} when=\"true\""),
        format!("::block when=\"true\"\n::{directive} {target}\n::end-block"),
        format!("::filter names \"n => true\"\n::{directive} {target}\n::end-filter"),
    ] {
        let content = format!(
            "---\nname: {}\nnames: [a]\n$schema:\n  name: string\n  names: string[](required)\n---\nBefore\n\n{body}\n\nAfter\n",
            serde_json::to_string(name).unwrap()
        );
        let (_, composed) = compose(&repo, &content, |options| if server.is_some() { remote(options) } else { options });
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(document.matches(included).count(), 1, "{body}: {document}");
        assert!(document.trim_start().starts_with("Before") && document.trim_end().ends_with("After"), "{body}: {document}");
        assert!(report.warnings.is_empty(), "{body}: {:#?}", report.warnings);
    }
}

macro_rules! quoted_name_compose_rows {
    ($($(#[$meta:meta])* $name:ident: $directive:literal, $quote:literal;)*) => {
        $(
            $(#[$meta])*
            #[test]
            fn $name() {
                assert_quoted_name_composes($directive, $quote);
            }
        )*
    };
}

// Native Windows refuses `"` in a file name; the URL rows carry that
// delimiter there.
quoted_name_compose_rows! {
    a_quoted_name_composes_file_apostrophe: "file", "'";
    #[cfg(not(windows))] a_quoted_name_composes_file_double_quote: "file", "\"";
    a_quoted_name_composes_code_apostrophe: "code", "'";
    #[cfg(not(windows))] a_quoted_name_composes_code_double_quote: "code", "\"";
    a_quoted_name_composes_url_apostrophe: "url", "'";
    a_quoted_name_composes_url_double_quote: "url", "\"";
}

/// In an unrestricted `::map` body, a quoted template whose value holds its
/// delimiter is one target per copy: each copy includes its own child, in
/// item order.
fn assert_quoted_name_map_copies(directive: &str) {
    let quotes: &[&str] = if cfg!(windows) && directive != "url" { &["'"] } else { &["'", "\""] };
    for quote in quotes {
        let name = if *quote == "'" { APOSTROPHE_NAME } else { DOUBLE_QUOTE_NAME };
        let repo = repository(&[]);
        let first = format!("{name} a");
        let second = format!("{name} b");
        let (server, prefix, suffix, _) = named_target(&repo, directive, &[]);
        if server.is_none() {
            for (file, text) in [(&first, "FIRST\n"), (&second, "SECOND\n")] {
                let path = repo.path().join("notes").join(format!("{file}.md"));
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, text).unwrap();
            }
        }
        let target = format!("{quote}{prefix}{{{{ name }}}} {{{{ i }}}}{suffix}{quote}");
        let body = format!("::map names\n::{directive} {target}\n::end-map");
        let content = format!(
            "---\nname: {}\nnames: [a, b]\n$schema:\n  name: string\n  names: string[](required)\n---\nBefore\n\n{body}\n\nAfter\n",
            serde_json::to_string(name).unwrap()
        );
        let (_, composed) = compose(&repo, &content, |options| if server.is_some() { remote(options) } else { options });
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        if server.is_some() {
            assert_eq!(document.matches("Remote child.").count(), 2, "{body}: {document}");
        } else {
            let first = document.find("FIRST").unwrap_or_else(|| panic!("{body}: {document}"));
            let second = document.find("SECOND").unwrap_or_else(|| panic!("{body}: {document}"));
            assert!(first < second, "{body}: {document}");
        }
        assert!(report.warnings.is_empty(), "{body}: {:#?}", report.warnings);
    }
}

#[test]
fn a_quoted_name_in_an_unrestricted_map_is_one_target_per_copy_file() {
    assert_quoted_name_map_copies("file");
}

#[test]
fn a_quoted_name_in_an_unrestricted_map_is_one_target_per_copy_code() {
    assert_quoted_name_map_copies("code");
}

#[test]
fn a_quoted_name_in_an_unrestricted_map_is_one_target_per_copy_url() {
    assert_quoted_name_map_copies("url");
}

/// A warning's code, message, line, and column.
type Located = (Option<String>, String, Option<usize>, Option<usize>);

/// Every warning of `report`, located.
fn located(report: &ComposeReport) -> Vec<Located> {
    report
        .warnings
        .iter()
        .map(|warning| {
            let source = warning.diagnostic.as_ref().and_then(|diagnostic| diagnostic.source.clone());
            (
                warning.code.clone(),
                warning.message.clone(),
                source.as_ref().and_then(|source| source.line),
                source.as_ref().and_then(|source| source.column),
            )
        })
        .collect()
}

const ADVISORY_FRONTMATTER: &str =
    "---\n$schema:\n  server: \"{ name: string, port: number }\"\nserver: { name: web, port: 80 }\n---\n";

/// A path template's reads are the body's, quoted or not, guarded or not:
/// an undeclared property reports the same advisory as the same read in
/// prose on that line, and an undeclared member the same advisory at its
/// own column. A whole-value target reports an absent root as a skipped
/// target only.
#[test]
fn a_template_target_reports_its_reads_as_the_body_does() {
    let repo = repository(&[("x.md", "X\n")]);
    let advisories = |line: &str| {
        let (_, composed) = compose(&repo, &format!("{ADVISORY_FRONTMATTER}Before\n\n{line}\n\nAfter\n"), |options| options);
        let (_, report) = composed.unwrap_or_else(|error| panic!("{line}: {error}"));
        located(&report)
    };
    let prose = advisories("x {{ ghost }}");
    assert_eq!(prose.len(), 1, "{prose:?}");
    assert_eq!(prose[0].0.as_deref(), Some("dm.expression.undeclared_property"), "{prose:?}");
    for line in [
        "::file ./{{ ghost }}x.md",
        "::file './{{ ghost }}x.md'",
        "::file \"./{{ ghost }}x.md\"",
        "::file './{{ ghost }}x.md' when=\"true\"",
        "::file ./{{ ghost }}x.md when=\"true\"",
    ] {
        assert_eq!(advisories(line), prose, "{line}");
    }

    let member = |column| {
        vec![(
            Some("dm.expression.undeclared_member".to_string()),
            format!("Member 'nmae' is not declared by the known object type of 'server' at doc.md:8:{column}."),
            Some(8),
            Some(column),
        )]
    };
    assert_eq!(advisories("x {{ server.nmae }}"), member(13));
    for (line, column) in [
        ("::file ./{{ server.nmae }}x.md", 20),
        ("::file './{{ server.nmae }}x.md'", 21),
        ("::file \"./{{ server.nmae }}x.md\"", 21),
        ("::file './{{ server.nmae }}x.md' when=\"true\"", 21),
    ] {
        let found = advisories(line);
        assert_eq!(found.len(), 1, "{line}: {found:?}");
        assert_eq!((found[0].0.clone(), found[0].2, found[0].3), (member(column)[0].0.clone(), Some(8), Some(column)), "{line}");
    }

    let whole = advisories("::file \"{{ ghost }}\"");
    assert_eq!(whole.len(), 1, "{whole:?}");
    assert!(whole[0].1.starts_with("nullable target `ghost`"), "{whole:?}");
}

/// The first authored read of an undeclared property is the one reported,
/// whether it is a template target's or prose's.
#[test]
fn a_template_target_read_keeps_its_authored_order() {
    let repo = repository(&[("x.md", "X\n")]);
    for (body, line) in [
        ("::file './{{ ghost }}x.md'\n\nx {{ ghost }}", 8),
        ("x {{ ghost }}\n\n::file './{{ ghost }}x.md'", 8),
        ("x {{ other }}\n\n::file './{{ ghost }}x.md'", 8),
    ] {
        let (_, composed) = compose(&repo, &format!("{ADVISORY_FRONTMATTER}Before\n\n{body}\n\nAfter\n"), |options| options);
        let (_, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        let found = located(&report);
        let first = found.first().unwrap_or_else(|| panic!("{body}: nothing reported"));
        assert!(first.1.contains(&format!("doc.md:{line} ")), "{body}: {found:?}");
        if body.starts_with("x {{ other }}") {
            let roots: Vec<_> = found.iter().map(|(_, message, ..)| message.split('`').nth(1).unwrap_or_default()).collect();
            assert_eq!(roots, ["other", "ghost"], "{body}: {found:?}");
        }
    }
}

/// A policy that denies the undeclared-property advisory stops at a
/// template target's read as it stops at the same read in prose.
#[test]
fn a_denied_advisory_stops_at_a_template_target() {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    let repo = repository(&[("x.md", "X\n")]);
    for line in ["x {{ ghost }}", "::file './{{ ghost }}x.md'", "::file ./{{ ghost }}x.md"] {
        let content = format!("{ADVISORY_FRONTMATTER}Before\n\n{line}\n\nAfter\n");
        let (_, composed) = compose(&repo, &content, |options| options.with_blocking_policy(BlockingPolicy::default().deny_all()));
        let error = composed.expect_err("the advisory is denied");
        let blocked = error.blocked_diagnostics().unwrap_or_else(|| panic!("{line}: {error}"));
        let codes: Vec<_> = blocked.iter().filter_map(|warning| warning.code.as_deref()).collect();
        assert_eq!(codes, ["dm.expression.undeclared_property"], "{line}");
    }
}
