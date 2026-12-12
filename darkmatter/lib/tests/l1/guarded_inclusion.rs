//! A body inclusion (`::file`, `::code`, `::url`) is reached through every
//! guard around it, outside in, before its target is read: an enclosing
//! `::block` / `::map` / `::filter` `when=`, a collection's selection, and
//! its own `when=`. A guard that does not hold leaves the target unread, so a
//! missing path, a null or empty value, or a failing target expression
//! there is no error and no warning. A reached target follows the ordinary
//! rules and recovery at its authored site.
//!
//! Boundary: the library's public compose API over real temporary files,
//! anchored in each test's own directory. No shell command runs except the
//! dry run's, which never runs.

use std::path::{Path, PathBuf};

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::passive::{Deferral, DeferralReason, DeferredConstruct};
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeReport, ComposeRequest};
use darkmatter::markdown::{Markdown, MarkdownError};
use darkmatter::user_events::EventSeverity;
use darkmatter::user_events::producer_contracts::check_occurrence;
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

fn request(root: &Path, change: impl FnOnce(ComposeOptions) -> ComposeOptions) -> ComposeRequest {
    let home = root.join(".home");
    std::fs::create_dir_all(&home).unwrap();
    let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
        .with_repository_root(root);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
        .with_config_snapshot(crate::request_support::shell_config(&home, &["prefix touch"]))
        .with_shell_working_directory(root);
    crate::request_support::request_in(change(options), context)
}

/// `content` written as `doc.md` in `repo`, composed after the approval
/// walk, as `md compose` runs them.
/// Both spellings of a file canonicalized: the root document keeps the
/// spelling it was opened with, which on macOS is `/var/…` while the
/// canonical temp path is `/private/var/…`.
fn canonical(path: Option<&Path>) -> Option<PathBuf> {
    path.map(|path| biscuit_file::canonicalize_simplified(path).unwrap())
}

fn compose(repo: &TempDir, content: &str) -> (PathBuf, Result<(String, ComposeReport), MarkdownError>) {
    compose_with(repo, content, |options| options)
}

fn compose_with(
    repo: &TempDir,
    content: &str,
    change: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> (PathBuf, Result<(String, ComposeReport), MarkdownError>) {
    let path = repo.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    let root = Markdown::try_from(path.as_path()).unwrap();
    let request = request(repo.path(), change);
    let composed = root
        .compose_preflight(&request)
        .and_then(|_| root.compose_with(&request))
        .map(|(document, report)| (document.content().to_string(), report));
    (path, composed)
}

fn words(text: &str) -> Vec<&str> {
    text.split_whitespace().collect()
}

fn codes(report: &ComposeReport) -> Vec<String> {
    report
        .warnings
        .iter()
        .filter_map(|warning| warning_diagnostic(warning).user_event().map(|event| event.facts().classification.as_str().to_string()))
        .collect()
}

/// Rows 5 to 8 of the specification's table and the collection forms: a
/// guard that does not hold leaves a missing target unread, by approval
/// discovery and by composition alike, and the surrounding text stays.
#[test]
fn guarded_inclusion_a_guard_that_does_not_hold_never_reads_a_missing_target() {
    let repo = repository(&[]);
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    for body in [
        "::file ./absent.md when=\"false\"",
        "::file ./absent.md when='false'",
        "::file ./absent.md when=\"file_exists('./absent.md')\"",
        "::block when=\"false\"\n::file ./absent.md\n::end-block",
        "::code ./absent.rs when=\"false\"",
        "::file ./absent.md when=\"1 > 2\"",
        "::filter names \"n => false\"\n::file ./absent-{{ n }}.md\n::end-filter",
        "::map names filter=\"n => n == 'z'\"\n::file \"./absent-{{ i }}.md\"\n::end-map",
        "::map names until=\"n => true\"\n::file ./absent-{{ i }}.md\n::end-map",
        "::map names \"n => './absent-' + n + '.rs'\"\n::code \"{{ i }}\" when=\"file_exists(i)\"\n::end-map",
    ] {
        let (_, composed) = compose(&repo, &format!("{schema}Before\n\n{body}\n\nAfter\n"));
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "After"], "{body}");
        assert!(
            codes(&report).iter().all(|code| !code.starts_with("transclude/")),
            "{body}: no target warning in {:?}",
            report.warnings
        );
    }
}

/// Rows 1 to 4: a whole-value target a guard keeps from being reached is
/// never evaluated, so a null or empty value there warns about nothing, in
/// either quoting form and for every directive.
#[test]
fn guarded_inclusion_a_guarded_null_or_empty_target_composes_without_a_warning() {
    let repo = repository(&[]);
    for directive in ["file", "code", "url"] {
        for value in ["null", "\"\""] {
            for (token, guard) in [
                ("{{ focus }}", "::{d} {t} when=\"focus && file_exists(focus)\""),
                ("\"{{ focus }}\"", "::{d} {t} when=\"file_exists(focus)\""),
                ("'{{ focus }}'", "::{d} {t} when=\"focus\""),
                ("\"{{ focus }}\"", "::block when=\"file_exists(focus)\"\n::{d} {t}\n::end-block"),
                ("{{ focus }}", "::block when=\"focus\"\n::{d} {t}\n::end-block"),
            ] {
                let body = guard.replace("{d}", directive).replace("{t}", token);
                let case = format!("{body} with focus: {value}");
                let (_, composed) = compose(&repo, &format!("---\nfocus: {value}\n---\nBefore\n\n{body}\n\nAfter\n"));
                let (document, report) = composed.unwrap_or_else(|error| panic!("{case}: {error}"));
                assert_eq!(words(&document), ["Before", "After"], "{case}");
                assert!(report.warnings.is_empty(), "{case}: {:?}", report.warnings);
            }
        }
    }
}

/// The target is read where its inclusion is reached: a target expression
/// that fails when evaluated (it loads a file that does not exist) fails
/// nothing under a guard that does not hold, fails at its authored token
/// once reached, and reads its value when the file is there.
#[test]
fn guarded_inclusion_a_target_is_evaluated_only_once_its_guards_hold() {
    let repo = repository(&[("child.md", "CHILD\n")]);
    let load = "load_data('name.json').name";
    for token in [format!("\"{{{{ {load} }}}}\""), format!("\"./{{{{ {load} }}}}\"")] {
        for guard in [
            format!("::file {token} when=\"file_exists('./name.json')\""),
            format!("::block when=\"file_exists('./name.json')\"\n::file {token}\n::end-block"),
        ] {
            let _ = std::fs::remove_file(repo.path().join("name.json"));
            let (_, composed) = compose(&repo, &format!("Before\n\n{guard}\n\nAfter\n"));
            let (document, report) = composed.unwrap_or_else(|error| panic!("{guard}: {error}"));
            assert_eq!(words(&document), ["Before", "After"], "{guard}");
            assert!(report.warnings.is_empty(), "{guard}: {:?}", report.warnings);

            // Positive control: the guard holds and the value names the child.
            let name = if token.contains("./") { "child.md" } else { "./child.md" };
            std::fs::write(repo.path().join("name.json"), format!("{{\"name\": \"{name}\"}}")).unwrap();
            let (_, composed) = compose(&repo, &format!("Before\n\n{guard}\n\nAfter\n"));
            let (document, _) = composed.unwrap_or_else(|error| panic!("{guard}: {error}"));
            assert_eq!(words(&document), ["Before", "CHILD", "After"], "{guard}");
        }
    }

    // Reached with nothing to load, the evaluation fails at the target token.
    let _ = std::fs::remove_file(repo.path().join("name.json"));
    let (path, composed) = compose(&repo, &format!("Before\n\n::file \"{{{{ {load} }}}}\" when=\"true\"\n\nAfter\n"));
    let error = composed.expect_err("a reached target is evaluated");
    let [record] = error_diagnostics(&error).try_into().expect("one record");
    let source = record.source.as_ref().expect("a located failure");
    assert_eq!(canonical(source.file.as_deref()), canonical(Some(&path)));
    assert_eq!((source.line, source.column), (Some(3), Some(8)), "{record:?}");
}

/// Row 11 and the true-guard controls: a reached missing target, guarded
/// by a guard that holds or by none, keeps the ordinary failure at its
/// authored directive, and the ordinary recovery.
#[test]
fn guarded_inclusion_a_reached_missing_target_keeps_its_failure_and_recovery() {
    let repo = repository(&[]);
    for body in [
        "::file ./absent.md",
        "::code ./absent.rs",
        "::file ./absent.md when=\"true\"",
        "::code ./absent.rs when=\"file_exists('./doc.md')\"",
        "---\nfocus: ./absent.md\n---\n::file \"{{ focus }}\" when=\"focus\"",
        "---\nfocus: ./absent.md\n---\n::block when=\"focus\"\n::file {{ focus }}\n::end-block",
    ] {
        let content = if body.starts_with("---") { body.replacen("---\n::", "---\nBefore\n\n::", 1) } else { format!("Before\n\n{body}") };
        let content = format!("{content}\n\nAfter\n");
        let line = content.lines().position(|line| line.starts_with("::file") || line.starts_with("::code")).unwrap() + 1;
        let (path, composed) = compose(&repo, &content);
        let error = composed.expect_err(body);
        let [record] = error_diagnostics(&error).try_into().expect("one record");
        assert_eq!(record.user_event().unwrap().facts().classification.as_str(), "transclude/missing-file", "{body}");
        let source = record.source.expect("a located failure");
        assert_eq!(canonical(source.file.as_deref()), canonical(Some(&path)), "{body}");
        assert_eq!(source.line, Some(line), "{body}");
        // A missing file is placed at its directive, as an unguarded one
        // always was.
        assert_eq!(source.column, Some(1), "{body}");

        let (_, recovered) = compose_with(&repo, &content, |options| options.with_allow_missing_transclusions(true));
        let (document, report) = recovered.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "After"], "{body}");
        assert_eq!(codes(&report), ["transclude/missing-file"], "{body}");
    }
}

/// What a dry run composed and deferred, and the marker its command would
/// have created.
fn dry_run(repo: &TempDir, content: &str) -> (String, Vec<Deferral>) {
    let path = repo.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    let mut session = None;
    let request = request(repo.path(), |options| {
        let options = options.with_source_file(&path).with_dry_run();
        session = options.passive_session().cloned();
        options
    });
    let session = session.expect("a dry run has a session");
    let (composed, _) = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&request)
        .unwrap_or_else(|error| panic!("the dry run failed: {error}"));
    assert!(!repo.path().join("marker").exists(), "a dry run ran the command");
    (composed.content().to_string(), session.deferrals())
}

/// A guard a dry run cannot decide keeps the region or directive as written
/// with its own deferral, and its target is neither read nor recorded; a
/// reached target the run cannot produce is one `Transclusion` deferral.
#[test]
fn guarded_inclusion_a_dry_run_keeps_an_undecided_guard_and_reads_no_target() {
    let repo = repository(&[("child.md", "CHILD\n")]);
    let frontmatter = "---\nbranch: $(touch marker)\nmissing: ./absent.md\n---\n";
    let branch = DeferralReason::DependsOn { name: "branch".into() };

    // An undecided block: the inclusions in it stay as written, unread.
    let block = "::block when=\"branch == 'main'\"\n::file ./child.md\n::file \"{{ missing }}\"\n::code ./absent.rs\n::end-block";
    let (body, deferrals) = dry_run(&repo, &format!("{frontmatter}Before\n\n{block}\n\nAfter\n"));
    assert!(body.contains(block), "{body}");
    assert!(!body.contains("CHILD"), "{body}");
    let constructs: Vec<_> = deferrals.iter().map(|deferral| deferral.construct).collect();
    assert!(!constructs.contains(&DeferredConstruct::Transclusion), "{deferrals:#?}");
    assert!(
        deferrals.iter().any(|deferral| deferral.construct == DeferredConstruct::BlockCondition && deferral.reason == branch),
        "{deferrals:#?}"
    );

    // An undecided own condition keeps the directive, target unread.
    let own = "::file \"{{ missing }}\" when=\"branch == 'main'\"";
    let (body, deferrals) = dry_run(&repo, &format!("{frontmatter}Before\n\n{own}\n\nAfter\n"));
    assert!(body.contains(own), "{body}");
    let transclusions: Vec<_> =
        deferrals.iter().filter(|deferral| deferral.construct == DeferredConstruct::Transclusion).collect();
    let [deferral] = transclusions.as_slice() else { panic!("{deferrals:#?}") };
    assert_eq!((&deferral.reason, deferral.line), (&branch, Some(7)));

    // A reached target the run cannot produce is left as written, once.
    let reached = "::file \"./{{ branch }}.md\" when=\"true\"";
    let (body, deferrals) = dry_run(&repo, &format!("{frontmatter}Before\n\n{reached}\n\nAfter\n"));
    assert!(body.contains(reached), "{body}");
    let transclusions: Vec<_> =
        deferrals.iter().filter(|deferral| deferral.construct == DeferredConstruct::Transclusion).collect();
    let [deferral] = transclusions.as_slice() else { panic!("{deferrals:#?}") };
    assert_eq!((&deferral.reason, deferral.line), (&branch, Some(7)));
    let spans: Vec<_> =
        deferrals.iter().filter(|deferral| deferral.construct == DeferredConstruct::Interpolation).collect();
    let [span] = spans.as_slice() else { panic!("the body pass does not defer the reserved target a second time: {deferrals:#?}") };
    assert_eq!((span.authored.as_str(), &span.reason), ("{{ branch }}", &branch));
}

/// Each `condition/always-false` warning of `report` as its directive and
/// authored line and column, checking the facts every one of them carries:
/// warning severity, the typed detail its producer claims, and the
/// document's file.
fn constant_false(report: &ComposeReport, file: &str) -> Vec<(String, usize, usize)> {
    report
        .warnings
        .iter()
        .filter_map(|warning| {
            let event = warning_diagnostic(warning).user_event()?;
            (event.facts().classification.as_str() == "condition/always-false").then(|| {
                assert_eq!(event.severity(), EventSeverity::Warn);
                let occurrence = warning.event.occurrence().expect("a placed warning");
                let mut observed = check_occurrence("darkmatter.constant_false_condition", occurrence)
                    .unwrap_or_else(|mismatch| panic!("{mismatch}"));
                observed.sort();
                assert_eq!(observed, ["certain", "directive"]);
                let detail = event.facts().detail();
                assert_eq!(detail["certain"], true, "{detail}");
                let location = event.facts().location.clone().expect("a located warning");
                assert!(location.file.ends_with(file), "{location:?}");
                (
                    detail["directive"].as_str().unwrap().to_string(),
                    location.line.expect("a line").get(),
                    location.column.expect("a column").get(),
                )
            })
        })
        .collect()
}

/// The line and column of the `when=` value on the first line of `content`
/// that starts with `opener`.
fn condition_at(content: &str, opener: &str) -> (usize, usize) {
    let (index, line) = content.lines().enumerate().find(|(_, line)| line.starts_with(opener)).unwrap();
    (index + 1, line.find("when=").unwrap() + "when=\"".len() + 1)
}

/// Rows 5, 7, and 8 of the specification's table and the other owners: a
/// reached `when=` that reads nothing and is false, guarding an authored
/// inclusion, composes with one `condition/always-false` warning at the
/// condition, naming the directive that owns it.
#[test]
fn constant_false_guard_warns_once_at_the_authored_condition() {
    let repo = repository(&[]);
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    for (body, opener, directive) in [
        ("::file ./absent.md when=\"false\"", "::file", "file"),
        ("::block when=\"false\"\n::file ./absent.md\n::end-block", "::block", "block"),
        ("::code ./absent.rs when=\"false\"", "::code", "code"),
        ("::url https://example.invalid/a.md when=\"false\"", "::url", "url"),
        ("::file ./absent.md when=\"1 > 2\"", "::file", "file"),
        ("::file ./absent.md when='0'", "::file", "file"),
        ("::file ./absent.md when=\"''\"", "::file", "file"),
        ("::block when=\"false && true\"\n::code ./absent.rs\n::end-block", "::block", "block"),
        ("::map names when=\"false\"\n::file ./absent-{{ i }}.md\n::end-map", "::map", "map"),
        ("::filter names \"n => true\" when=\"[1][0] > 1\"\n::file ./absent-{{ n }}.md\n::end-filter", "::filter", "filter"),
    ] {
        let content = format!("{schema}Before\n\n{body}\n\nAfter\n");
        let (_, composed) = compose(&repo, &content);
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "After"], "{body}");
        let (line, column) = condition_at(&content, opener);
        assert_eq!(constant_false(&report, "doc.md"), [(directive.to_string(), line, column)], "{body}");
        assert_eq!(report.warnings.len(), 1, "{body}: {:?}", report.warnings);
    }
}

/// A condition that reads anything, or that interpolation wrote, is not
/// constant even when false: no `condition/always-false`.
#[test]
fn constant_false_guard_ignores_reads_calls_and_interpolation() {
    let repo = repository(&[]);
    for body in [
        "::file ./absent.md when=\"off\"",
        "::block when=\"off == true\"\n::file ./absent.md\n::end-block",
        "::file ./absent.md when=\"null\"",
        "::file ./absent.md when=\"env.DM_ABSENT == 'none'\"",
        "::file ./absent.md when=\"false && file_exists('x')\"",
        "::block when=\"true ? false : file_exists('x')\"\n::file ./absent.md\n::end-block",
        "::file ./absent.md when=\"{{ off }}\"",
    ] {
        let (_, composed) = compose(&repo, &format!("---\noff: false\n---\nBefore\n\n{body}\n\nAfter\n"));
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "After"], "{body}");
        assert!(constant_false(&report, "doc.md").is_empty(), "{body}: {:?}", report.warnings);
    }
}

/// A reached condition that fails keeps its own error.
#[test]
fn constant_false_guard_keeps_a_reached_condition_error() {
    let repo = repository(&[]);
    for body in ["::file ./absent.md when=\"1 +\"", "::block when=\"false || nope(1)\"\n::file ./absent.md\n::end-block"] {
        let (_, composed) = compose(&repo, &format!("Before\n\n{body}\n\nAfter\n"));
        let error = composed.expect_err(body);
        let codes: Vec<_> = error_diagnostics(&error)
            .iter()
            .filter_map(|record| record.user_event().map(|event| event.facts().classification.as_str().to_string()))
            .collect();
        assert!(!codes.is_empty() && !codes.contains(&"condition/always-false".to_string()), "{body}: {codes:?}");
    }
}

/// A wrapper warns only when an inclusion is authored in its body: plain
/// text, an inclusion shown in a fenced sample, or a selection predicate
/// alone does not make a false region a guard.
#[test]
fn constant_false_guard_needs_an_authored_inclusion() {
    let repo = repository(&[]);
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    for body in [
        "::block when=\"false\"\nHidden\n::end-block",
        "::block when=\"false\"\n```md\n::file ./absent.md\n```\n::end-block",
        "::filter names \"n => false\"\n::file ./absent-{{ n }}.md\n::end-filter",
        "::map names when=\"false\"\nItem {{ i }}\n::end-map",
    ] {
        let (_, composed) = compose(&repo, &format!("{schema}Before\n\n{body}\n\nAfter\n"));
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "After"], "{body}");
        assert!(report.warnings.is_empty(), "{body}: {:?}", report.warnings);
    }
}

/// One authored condition warns once per composition of its document,
/// however many copies a collection makes of it; a guard behind a false
/// outer guard is never reached, so only the outer one warns.
#[test]
fn constant_false_guard_warns_once_per_authored_condition_and_only_when_reached() {
    let repo = repository(&[]);
    let schema = "---\nnames: [x, y, z]\noff: false\n$schema:\n  names: string[](required)\n---\n";
    for (body, expected) in [
        ("::map names\n::file ./absent-{{ i }}.md when=\"false\"\n::end-map", Some(("::file", "file"))),
        ("::map names\n::block when=\"false\"\n::file ./absent.md\n::end-block\n::end-map", Some(("::block", "block"))),
        ("::block when=\"false\"\n::file ./absent.md when=\"false\"\n::end-block", Some(("::block", "block"))),
        ("::block when=\"off\"\n::file ./absent.md when=\"false\"\n::block when=\"false\"\n::code ./absent.rs\n::end-block\n::end-block", None),
    ] {
        let content = format!("{schema}Before\n\n{body}\n\nAfter\n");
        let (_, composed) = compose(&repo, &content);
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "After"], "{body}");
        let expected: Vec<_> = expected
            .map(|(opener, directive)| {
                let (line, column) = condition_at(&content, opener);
                (directive.to_string(), line, column)
            })
            .into_iter()
            .collect();
        assert_eq!(constant_false(&report, "doc.md"), expected, "{body}");
    }
}

/// Each inclusion of one child composes it again, so a cached child's
/// constant guard is observed once per inclusion: two occurrences at the
/// child's authored condition, each delivered on its own.
#[test]
fn constant_false_guard_reissues_a_cached_child_per_inclusion() {
    let child = "Child\n\n::file ./absent.md when=\"false\"\n";
    let repo = repository(&[("child.md", child)]);
    let (_, composed) = compose(&repo, "Before\n\n::file ./child.md\n\n::file ./child.md\n\nAfter\n");
    let (document, report) = composed.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(words(&document), ["Before", "Child", "Child", "After"]);
    let (line, column) = condition_at(child, "::file");
    assert_eq!(constant_false(&report, "child.md"), [("file".to_string(), line, column), ("file".to_string(), line, column)]);
    assert!(report.cache_stats.as_ref().is_some_and(|stats| stats.hits >= 1), "{:?}", report.cache_stats);
    let [first, second] = report.warnings.as_slice() else { panic!("{:?}", report.warnings) };
    assert!(!first.event.shares_capture_with(&second.event));
    let (first, second) = (first.event.occurrence().unwrap(), second.event.occurrence().unwrap());
    assert!(first.claim_terminal_delivery() && second.claim_terminal_delivery());
}

/// Denied, the warning stops the composition and is still a warning; the
/// dry-run preview reports it too.
#[test]
fn constant_false_guard_is_denied_by_its_code_and_previewed() {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    let repo = repository(&[]);
    let content = "Before\n\n::file ./absent.md when=\"false\"\n\nAfter\n";
    let (_, composed) = compose_with(&repo, content, |options| {
        options.with_blocking_policy(BlockingPolicy::default().deny_code("condition/always-false"))
    });
    let error = composed.expect_err("denied");
    let records = error_diagnostics(&error);
    let event = records.iter().find_map(|record| record.user_event()).expect("a classified record");
    assert_eq!(event.facts().classification.as_str(), "condition/always-false", "{records:?}");
    assert_eq!(event.severity(), EventSeverity::Warn);
    let (line, column) = condition_at(content, "::file");
    let location = event.facts().location.clone().unwrap();
    assert_eq!((location.line.unwrap().get(), location.column.unwrap().get()), (line, column));

    let path = repo.path().join("doc.md");
    let request = request(repo.path(), |options| options.with_source_file(&path).with_dry_run());
    let (_, report) = Markdown::try_from(path.as_path()).unwrap().compose_with(&request).unwrap();
    assert_eq!(constant_false(&report, "doc.md"), [("file".to_string(), line, column)]);
}

/// The `transclude/missing` warnings of `report` as their detail and
/// authored line and column.
fn missing_targets(report: &ComposeReport) -> Vec<(serde_json::Value, Option<usize>, Option<usize>)> {
    report
        .warnings
        .iter()
        .filter_map(|warning| {
            let record = warning_diagnostic(warning);
            let event = record.user_event()?;
            (event.facts().classification.as_str() == "transclude/missing").then(|| {
                let source = record.source.clone().expect("a located warning");
                (event.facts().detail().clone(), source.line, source.column)
            })
        })
        .collect()
}

/// Row 10: with no guard, a whole-value target that is null or empty
/// composes with the nullable-target warning once, at the authored target
/// token, exactly as under a guard that holds, in every quoting form and
/// for every directive.
#[test]
fn guarded_inclusion_an_unguarded_null_or_empty_target_warns_as_under_a_true_guard() {
    let repo = repository(&[]);
    for directive in ["file", "code", "url"] {
        for (value, failure) in [("null", "null_target"), ("\"\"", "empty_target")] {
            let mut seen = Vec::new();
            for token in ["{{ focus }}", "\"{{ focus }}\"", "'{{ focus }}'"] {
                for guard in ["", " when=\"true\""] {
                    let case = format!("::{directive} {token}{guard} with focus: {value}");
                    let content = format!("---\nfocus: {value}\n---\nBefore\n\n::{directive} {token}{guard}\n\nAfter\n");
                    let (_, composed) = compose(&repo, &content);
                    let (document, report) = composed.unwrap_or_else(|error| panic!("{case}: {error}"));
                    assert_eq!(words(&document), ["Before", "After"], "{case}");
                    assert_eq!(report.warnings.len(), 1, "{case}: {:?}", report.warnings);
                    let [(detail, line, column)] = missing_targets(&report).try_into().unwrap_or_else(|_| panic!("{case}"));
                    assert_eq!(detail["failure"], failure, "{case}: {detail}");
                    assert_eq!(detail["directive"], directive, "{case}: {detail}");
                    assert_eq!((line, column), (Some(6), Some(directive.len() + 4)), "{case}");
                    seen.push(detail);
                }
            }
            assert!(seen.windows(2).all(|pair| pair[0] == pair[1]), "::{directive} with {value}: {seen:#?}");
        }
    }
}

/// Row 9: a missing link and a missing image inside a false block compose
/// as before, without a warning.
#[test]
fn guarded_inclusion_a_missing_link_and_image_in_a_false_block_compose_unchanged() {
    let repo = repository(&[]);
    let body = "::block when=\"false\"\n[Gone](./absent.md)\n\n![Gone](./absent.png)\n::end-block";
    let (_, composed) = compose(&repo, &format!("Before\n\n{body}\n\nAfter\n"));
    let (document, report) = composed.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(words(&document), ["Before", "After"]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);
}

/// Target forms under a guard: a concrete quoted path with spaces is one
/// target, an empty quoted literal stays `directive/malformed` even under a
/// false guard, and a path template is read only where its guard holds.
#[test]
fn guarded_inclusion_authored_target_forms_keep_their_rules() {
    let repo = repository(&[("my notes.md", "SPACED\n"), ("logs/log.md", "LOG\n")]);
    for (frontmatter, body, expected) in [
        ("", "::file \"./my notes.md\" when=\"file_exists('./my notes.md')\"", &["Before", "SPACED", "After"][..]),
        ("", "::file \"./my absent notes.md\" when=\"file_exists('./my absent notes.md')\"", &["Before", "After"][..]),
        ("dir: ./logs", "::file \"{{ dir }}/log.md\" when=\"dir\"", &["Before", "LOG", "After"][..]),
        // A null `dir` renders `logs/.md`, a relative miss on every OS; a
        // template rendering `/log.md` is a foreign absolute path on Windows,
        // which approval discovery reports even under a false guard.
        ("dir: log", "::file \"logs/{{ dir }}.md\" when=\"dir\"", &["Before", "LOG", "After"][..]),
        ("dir: null", "::file \"logs/{{ dir }}.md\" when=\"dir\"", &["Before", "After"][..]),
        ("dir: null", "::block when=\"dir\"\n::code \"logs/{{ dir }}.md\"\n::end-block", &["Before", "After"][..]),
    ] {
        let (_, composed) = compose(&repo, &format!("---\n{frontmatter}\n---\nBefore\n\n{body}\n\nAfter\n"));
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), expected, "{body}");
        assert!(report.warnings.is_empty(), "{body}: {:?}", report.warnings);
    }

    // A reached template naming a missing file fails at its directive.
    let content = "---\ndir: ./nowhere\n---\nBefore\n\n::file \"{{ dir }}/log.md\" when=\"dir\"\n\nAfter\n";
    let (path, composed) = compose(&repo, content);
    let error = composed.expect_err("the reached template names a missing file");
    let [record] = error_diagnostics(&error).try_into().expect("one record");
    assert_eq!(record.user_event().unwrap().facts().classification.as_str(), "transclude/missing-file");
    let source = record.source.expect("a located failure");
    assert_eq!(canonical(source.file.as_deref()), canonical(Some(&path)));
    assert_eq!((source.line, source.column), (Some(6), Some(1)));

    for directive in ["file", "code", "url"] {
        let (_, composed) = compose(&repo, &format!("Before\n\n::{directive} \"\" when=\"false\"\n\nAfter\n"));
        let error = composed.expect_err("an empty target as written is malformed");
        let codes: Vec<_> = error_diagnostics(&error)
            .iter()
            .filter_map(|record| record.user_event().map(|event| event.facts().classification.as_str().to_string()))
            .collect();
        assert_eq!(codes, ["directive/malformed"], "::{directive}");
    }
}

/// In a transcluded child the same rules hold at the child's authored
/// sites: guards that do not hold read nothing, an unguarded null target
/// warns at the child's token, and a reached missing target composes as an
/// unguarded one does, recovered at the child's directive.
#[test]
fn guarded_inclusion_a_transcluded_child_keeps_its_guards_and_locations() {
    let quiet = "---\nfocus: null\n---\nChild\n\n\
                 ::file \"{{ focus }}\" when=\"focus\"\n\n\
                 ::code ./absent.rs when=\"file_exists('./absent.rs')\"\n\n\
                 ::block when=\"focus\"\n::url {{ focus }}\n::end-block\n";
    let warns = "---\nfocus: null\n---\nChild\n\n::code \"{{ focus }}\"\n";
    let fails = "Child\n\n::file ./absent.md when=\"true\"\n";
    let repo = repository(&[("sub/quiet.md", quiet), ("sub/warns.md", warns), ("sub/fails.md", fails)]);

    let (_, composed) = compose(&repo, "Before\n\n::file ./sub/quiet.md\n\nAfter\n");
    let (document, report) = composed.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(words(&document), ["Before", "Child", "After"]);
    assert!(report.warnings.is_empty(), "{:?}", report.warnings);

    let (_, composed) = compose(&repo, "Before\n\n::file ./sub/warns.md\n\nAfter\n");
    let (document, report) = composed.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(words(&document), ["Before", "Child", "After"]);
    let [(detail, line, column)] = missing_targets(&report).try_into().unwrap_or_else(|_| panic!("{:?}", report.warnings));
    assert_eq!((detail["failure"].as_str(), line, column), (Some("null_target"), Some(6), Some(8)));
    let file = warning_diagnostic(&report.warnings[0]).source.and_then(|source| source.file).expect("a file");
    assert!(file.ends_with("sub/warns.md"), "{}", file.display());

    // Composition handles a reached missing target in the child as an
    // unguarded one there: the parent's inclusion recovers it, placed at the
    // child's directive. Approval discovery alone tells them apart: it skips
    // a guarded site's local miss and fails at an unguarded one.
    let expected = biscuit_file::canonicalize_simplified(&repo.path().join("sub/fails.md")).unwrap();
    std::fs::write(repo.path().join("doc.md"), "Before\n\n::file ./sub/fails.md\n\nAfter\n").unwrap();
    let parent = Markdown::try_from(repo.path().join("doc.md").as_path()).unwrap();
    let request = request(repo.path(), |options| options);
    for (child, discovered) in [(fails, true), ("Child\n\n::file ./absent.md\n", false)] {
        std::fs::write(repo.path().join("sub/fails.md"), child).unwrap();
        assert_eq!(parent.compose_preflight(&request).is_ok(), discovered, "{child}");
        let (document, report) = parent.compose_with(&request).unwrap_or_else(|error| panic!("{child}: {error}"));
        assert_eq!(words(document.content()), ["Before", "_Could", "not", "transclude", "`fails.md`_", "After"], "{child}");
        assert_eq!(codes(&report), ["transclude/missing-file"], "{child}");
        let source = warning_diagnostic(&report.warnings[0]).source.expect("a located warning");
        assert_eq!(source.file.as_deref(), Some(expected.as_path()), "{child}");
        assert_eq!((source.line, source.column), (Some(3), Some(1)), "{child}");
    }
}

/// In a collection, a copy's target is evaluated only for the items its
/// guards reach: an own `when=`, an enclosing block, a positional
/// `::filter` predicate, and a `::map` `filter=` each keep the excluded
/// item's target (which fails when evaluated, because its data file does
/// not exist) unread. Reaching that item instead fails at the authored
/// target token in the body, and so does an unrestricted `::map`.
#[test]
fn guarded_inclusion_a_collection_reads_only_the_targets_of_items_it_reaches() {
    let repo = repository(&[("ok.json", "{\"name\": \"./child.md\"}"), ("child.md", "CHILD\n")]);
    let schema = "---\nnames: [ok, bad]\n$schema:\n  names: string[](required)\n---\n";
    let target = |name: &str| format!("\"{{{{ load_data('./' + {name} + '.json').name }}}}\"");
    let bodies = |keep: &str| {
        [
            format!("::map names\n::file {} when=\"i == '{keep}'\"\n::end-map", target("i")),
            format!("::map names\n::block when=\"i == '{keep}'\"\n::file {}\n::end-block\n::end-map", target("i")),
            format!("::filter names \"n => n == '{keep}'\"\n::file {}\n::end-filter", target("n")),
            format!("::map names filter=\"n => n == '{keep}'\"\n::file {}\n::end-map", target("i")),
        ]
    };
    for body in bodies("ok") {
        let (_, composed) = compose(&repo, &format!("{schema}Before\n\n{body}\n\nAfter\n"));
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "CHILD", "After"], "{body}");
        assert!(report.warnings.is_empty(), "{body}: {:?}", report.warnings);
    }

    let unrestricted = format!("::map names\n::file {}\n::end-map", target("i"));
    for body in bodies("bad").into_iter().chain([unrestricted]) {
        let content = format!("{schema}Before\n\n{body}\n\nAfter\n");
        let line = content.lines().position(|line| line.starts_with("::file")).unwrap() + 1;
        let (path, composed) = compose(&repo, &content);
        let error = composed.expect_err(&body);
        let [record] = error_diagnostics(&error).try_into().unwrap_or_else(|records: Vec<_>| panic!("{body}: {records:?}"));
        let source = record.source.unwrap_or_else(|| panic!("{body}: a located failure: {error}"));
        assert_eq!(canonical(source.file.as_deref()), canonical(Some(&path)), "{body}");
        assert_eq!((source.line, source.column), (Some(line), Some(8)), "{body}: {error}");
    }
}

/// A selection that excludes the items whose file is missing composes, by
/// positional `::filter` or by a `::map` `filter=`; an unrestricted `::map`
/// over the same items fails at the body's target for the missing file, and
/// recovers under `missing-transclusions`.
#[test]
fn guarded_inclusion_an_unrestricted_map_missing_a_file_fails_where_a_selection_skips_it() {
    let repo = repository(&[("ok.md", "OK\n")]);
    let schema = "---\nnames: [ok, bad]\n$schema:\n  names: string[](required)\n---\n";
    for body in [
        "::filter names \"n => file_exists('./' + n + '.md')\"\n::file \"./{{ n }}.md\"\n::end-filter",
        "::map names filter=\"n => file_exists('./' + n + '.md')\"\n::file \"./{{ i }}.md\"\n::end-map",
    ] {
        let (_, composed) = compose(&repo, &format!("{schema}Before\n\n{body}\n\nAfter\n"));
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Before", "OK", "After"], "{body}");
        assert!(report.warnings.is_empty(), "{body}: {:?}", report.warnings);
    }

    let content = format!("{schema}Before\n\n::map names\n::file \"./{{{{ i }}}}.md\"\n::end-map\n\nAfter\n");
    let (path, composed) = compose(&repo, &content);
    let error = composed.expect_err("the unrestricted map reaches the missing file");
    let [record] = error_diagnostics(&error).try_into().expect("one record");
    assert_eq!(record.user_event().unwrap().facts().classification.as_str(), "transclude/missing-file");
    let source = record.source.expect("a located failure");
    assert_eq!(canonical(source.file.as_deref()), canonical(Some(&path)));
    assert_eq!((source.line, source.column), (Some(9), Some(1)));

    let (_, recovered) = compose_with(&repo, &content, |options| options.with_allow_missing_transclusions(true));
    let (document, report) = recovered.unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(words(&document), ["Before", "OK", "After"]);
    assert_eq!(codes(&report), ["transclude/missing-file"]);
}

/// A dry run that cannot decide a guard (it reads a typed value a command
/// produces) requests nothing for the target behind it, whether the target
/// is a remote inclusion or an expression that reads a URL; it keeps the
/// authored directive or region and the guard's own deferral. With the
/// guard decided, the same target is requested.
#[test]
fn guarded_inclusion_a_dry_run_requests_no_target_behind_an_undecided_guard() {
    use crate::network_approval::Responder;
    use darkmatter::markdown::compose::RequestSnapshot;

    let branch = DeferralReason::DependsOn { name: "branch".into() };
    for guard in ["branch == 'main'", "true"] {
        let server = Responder::start();
        let dir = TempDir::new().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("home")).unwrap();
        std::fs::create_dir_all(root.join("work")).unwrap();
        std::fs::write(root.join("home/.darkmatter.yaml"), "permissions:\n  network: allow\n").unwrap();
        std::fs::write(root.join("work/local.md"), "LOCAL\n").unwrap();
        let own = format!("::url {} when=\"{guard}\"", server.url("/child.md"));
        let region = format!(
            "::block when=\"{guard}\"\n::file \"{{{{ frontmatter('{}', 'path') }}}}\"\n::end-block",
            server.url("/target.md")
        );
        let path = root.join("work/doc.md");
        std::fs::write(
            &path,
            format!("---\n$schema:\n  branch: string\nbranch: $(touch marker)\n---\nBefore\n\n{own}\n\n{region}\n\nAfter\n"),
        )
        .unwrap();
        let snapshot = RequestSnapshot::new(root.join("work")).with_home(Some(root.join("home")));
        let options = ComposeOptions::new()
            .with_source_file(&path)
            .with_allow_remote_transclusion(true)
            .with_cache_root(root.join("cache"))
            .with_dry_run();
        let session = options.passive_session().cloned().expect("a dry run has a session");
        let request = ComposeRequest::prepare(options, &snapshot).expect("a request");
        let (composed, _) = Markdown::try_from(path.as_path())
            .unwrap()
            .compose_with(&request)
            .unwrap_or_else(|error| panic!("{guard}: the dry run failed: {error}"));
        let body = composed.content().to_string();
        assert!(!root.join("work/marker").exists(), "a dry run ran the command");

        if guard == "true" {
            assert!(body.contains("Remote child.") && body.contains("LOCAL"), "{body}");
            assert!(server.requests() >= 2, "the decided targets are requested: {}", server.requests());
            continue;
        }
        assert_eq!(server.requests(), 0, "{body}");
        assert!(body.contains(&own) && body.contains(&region), "{body}");
        let deferrals = session.deferrals();
        let mut ours: Vec<_> = deferrals
            .iter()
            .filter(|deferral| matches!(deferral.construct, DeferredConstruct::Transclusion | DeferredConstruct::BlockCondition))
            .map(|deferral| (deferral.line, deferral.construct, &deferral.reason))
            .collect();
        ours.sort_by_key(|(line, _, _)| *line);
        assert_eq!(
            ours,
            [(Some(8), DeferredConstruct::Transclusion, &branch), (Some(10), DeferredConstruct::BlockCondition, &branch)],
            "{deferrals:#?}"
        );
    }
}
