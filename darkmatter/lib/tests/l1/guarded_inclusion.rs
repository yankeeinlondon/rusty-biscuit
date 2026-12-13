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

/// The guard of each owner, `{when}` standing for its authored `when=`
/// value, quotes included.
fn owner_body(directive: &str) -> (&'static str, &'static str) {
    match directive {
        "file" => ("::file ./absent.md when={when}", "::file"),
        "code" => ("::code ./absent.rs when={when}", "::code"),
        "url" => ("::url https://example.invalid/a.md when={when}", "::url"),
        "block" => ("::block when={when}\n::file ./absent.md\n::end-block", "::block"),
        "map" => ("::map names when={when}\n::file ./absent-{{ i }}.md\n::end-map", "::map"),
        "filter" => ("::filter names \"n => true\" when={when}\n::file ./absent-{{ n }}.md\n::end-filter", "::filter"),
        other => panic!("{other}"),
    }
}

/// A constant false `when=` is classified from the value as the gate reads
/// it (escapes decoded) and from its authored syntax: an explicit `and(…)`
/// call is a call, unlike `&&`. Composition, the dry-run preview, and exact
/// denial agree, and a warning sits at the authored condition.
fn assert_constant_shape(directive: &str, when: &str, warns: bool) {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    let repo = repository(&[]);
    let (template, opener) = owner_body(directive);
    let body = template.replace("{when}", when);
    let content = format!("---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\nBefore\n\n{body}\n\nAfter\n");
    let (line, column) = condition_at(&content, opener);
    let expected: Vec<_> = warns.then(|| (directive.to_string(), line, column)).into_iter().collect();

    let (_, composed) = compose(&repo, &content);
    let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
    assert_eq!(words(&document), ["Before", "After"], "{body}");
    assert_eq!(constant_false(&report, "doc.md"), expected, "{body}");
    assert_eq!(report.warnings.len(), expected.len(), "{body}: {:?}", report.warnings);

    let path = repo.path().join("doc.md");
    let preview = request(repo.path(), |options| options.with_source_file(&path).with_dry_run());
    let (_, report) = Markdown::try_from(path.as_path()).unwrap().compose_with(&preview).unwrap();
    assert_eq!(constant_false(&report, "doc.md"), expected, "preview {body}");

    let (_, denied) = compose_with(&repo, &content, |options| {
        options.with_blocking_policy(BlockingPolicy::default().deny_code("condition/always-false"))
    });
    assert_eq!(denied.is_err(), warns, "denied {body}");
}

macro_rules! constant_shape_rows {
    ($($name:ident: $directive:literal, $when:literal => $warns:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_constant_shape($directive, $when, $warns);
            }
        )*
    };
}

constant_shape_rows! {
    constant_false_shape_file_false: "file", r#""false""# => true;
    constant_false_shape_file_escaped_comparison: "file", r#""\"a\" == \"b\"""# => true;
    constant_false_shape_file_and_call: "file", r#""and(false, true)""# => false;
    constant_false_shape_code_false: "code", r#""false""# => true;
    constant_false_shape_code_escaped_comparison: "code", r#""\"a\" == \"b\"""# => true;
    constant_false_shape_code_and_call: "code", r#""and(false, true)""# => false;
    constant_false_shape_url_false: "url", r#""false""# => true;
    constant_false_shape_url_escaped_comparison: "url", r#""\"a\" == \"b\"""# => true;
    constant_false_shape_url_and_call: "url", r#""and(false, true)""# => false;
    constant_false_shape_block_false: "block", r#""false""# => true;
    constant_false_shape_block_escaped_comparison: "block", r#""\"a\" == \"b\"""# => true;
    constant_false_shape_block_and_call: "block", r#""and(false, true)""# => false;
    constant_false_shape_map_false: "map", r#""false""# => true;
    constant_false_shape_map_escaped_comparison: "map", r#""\"a\" == \"b\"""# => true;
    constant_false_shape_map_and_call: "map", r#""and(false, true)""# => false;
    constant_false_shape_filter_false: "filter", r#""false""# => true;
    constant_false_shape_filter_escaped_comparison: "filter", r#""\"a\" == \"b\"""# => true;
    constant_false_shape_filter_and_call: "filter", r#""and(false, true)""# => false;
    constant_false_shape_file_operator_and: "file", r#""false && true""# => true;
    constant_false_shape_file_escaped_operator_and: "file", r#""\"a\" == \"b\" && true""# => true;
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
        // A null `dir` yields no value, so neither discovery nor the false
        // guard reads the template.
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

/// An unquoted target runs through its `{{ … }}` segments (spaces inside
/// them included) to the next whitespace outside one, so
/// `{{ expr }}/notes.md` and `./x-{{ expr }}.md` are each one path template:
/// a guard that does not hold leaves the whole template unread, and the
/// target expression (it loads a file that does not exist) fails nothing.
/// The only warning is the guard's own `condition/always-false`, when it has
/// one. The quoted spelling of the same template is the control.
fn assert_mixed_target_skipped(directive: &str, guard: &str, quote: &str, template: &str, expected: &[&str]) {
    let repo = repository(&[]);
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    let target = format!("{quote}{template}{quote}");
    let body = guard.replace("{d}", directive).replace("{t}", &target);
    let (_, composed) = compose(&repo, &format!("{schema}Before\n\n{body}\n\nAfter\n"));
    let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
    assert_eq!(words(&document), ["Before", "After"], "{body}");
    assert_eq!(codes(&report), expected, "{body}: {:?}", report.warnings);
}

const OWN_GUARD: &str = "::{d} {t} when=\"false\"";
const FALSE_BLOCK: &str = "::block when=\"false\"\n::{d} {t}\n::end-block";
const FALSE_MAP: &str = "::map names when=\"false\"\n::{d} {t}\n::end-map";
const EXCLUDING_FILTER: &str = "::filter names \"n => false\"\n::{d} {t}\n::end-filter";
const ALWAYS_FALSE: &[&str] = &["condition/always-false"];

/// The target expression leads the token.
const LED: &str = "{{ load_data('missing.json').path }}/notes.md";
/// The target expression sits mid-token, between literal text.
const MID: &str = "./x-{{ load_data('missing.json').path }}.md";

macro_rules! mixed_target_rows {
    ($($name:ident: $directive:literal, $guard:expr, $quote:literal, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_mixed_target_skipped($directive, $guard, $quote, LED, $expected);
            }
        )*
    };
}

macro_rules! mid_target_rows {
    ($($name:ident: $directive:literal, $guard:expr, $quote:literal, $expected:expr;)*) => {
        $(
            #[test]
            fn $name() {
                assert_mixed_target_skipped($directive, $guard, $quote, MID, $expected);
            }
        )*
    };
}

mid_target_rows! {
    guarded_inclusion_unquoted_mid_file_own_guard: "file", OWN_GUARD, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_code_own_guard: "code", OWN_GUARD, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_url_own_guard: "url", OWN_GUARD, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_file_false_block: "file", FALSE_BLOCK, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_code_false_block: "code", FALSE_BLOCK, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_url_false_block: "url", FALSE_BLOCK, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_file_false_map: "file", FALSE_MAP, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_code_false_map: "code", FALSE_MAP, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_url_false_map: "url", FALSE_MAP, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mid_file_excluding_filter: "file", EXCLUDING_FILTER, "", &[];
    guarded_inclusion_unquoted_mid_code_excluding_filter: "code", EXCLUDING_FILTER, "", &[];
    guarded_inclusion_unquoted_mid_url_excluding_filter: "url", EXCLUDING_FILTER, "", &[];
    guarded_inclusion_quoted_mid_file_own_guard: "file", OWN_GUARD, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_code_own_guard: "code", OWN_GUARD, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_url_own_guard: "url", OWN_GUARD, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_file_false_block: "file", FALSE_BLOCK, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_code_false_block: "code", FALSE_BLOCK, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_url_false_block: "url", FALSE_BLOCK, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_file_false_map: "file", FALSE_MAP, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_code_false_map: "code", FALSE_MAP, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_url_false_map: "url", FALSE_MAP, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mid_file_excluding_filter: "file", EXCLUDING_FILTER, "\"", &[];
    guarded_inclusion_quoted_mid_code_excluding_filter: "code", EXCLUDING_FILTER, "\"", &[];
    guarded_inclusion_quoted_mid_url_excluding_filter: "url", EXCLUDING_FILTER, "\"", &[];
}

mixed_target_rows! {
    guarded_inclusion_unquoted_mixed_file_own_guard: "file", OWN_GUARD, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_code_own_guard: "code", OWN_GUARD, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_url_own_guard: "url", OWN_GUARD, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_file_false_block: "file", FALSE_BLOCK, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_code_false_block: "code", FALSE_BLOCK, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_url_false_block: "url", FALSE_BLOCK, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_file_false_map: "file", FALSE_MAP, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_code_false_map: "code", FALSE_MAP, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_url_false_map: "url", FALSE_MAP, "", ALWAYS_FALSE;
    guarded_inclusion_unquoted_mixed_file_excluding_filter: "file", EXCLUDING_FILTER, "", &[];
    guarded_inclusion_unquoted_mixed_code_excluding_filter: "code", EXCLUDING_FILTER, "", &[];
    guarded_inclusion_unquoted_mixed_url_excluding_filter: "url", EXCLUDING_FILTER, "", &[];
    guarded_inclusion_quoted_mixed_file_own_guard: "file", OWN_GUARD, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_code_own_guard: "code", OWN_GUARD, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_url_own_guard: "url", OWN_GUARD, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_file_false_block: "file", FALSE_BLOCK, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_code_false_block: "code", FALSE_BLOCK, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_url_false_block: "url", FALSE_BLOCK, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_file_false_map: "file", FALSE_MAP, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_code_false_map: "code", FALSE_MAP, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_url_false_map: "url", FALSE_MAP, "\"", ALWAYS_FALSE;
    guarded_inclusion_quoted_mixed_file_excluding_filter: "file", EXCLUDING_FILTER, "\"", &[];
    guarded_inclusion_quoted_mixed_code_excluding_filter: "code", EXCLUDING_FILTER, "\"", &[];
    guarded_inclusion_quoted_mixed_url_excluding_filter: "url", EXCLUDING_FILTER, "\"", &[];
}

/// A null `dir` under `when="dir"`: the template `{{ dir }}/notes.md` or
/// `./notes/{{ dir }}.md`, quoted or not, is one guarded target that yields no value, so approval discovery
/// passes over it for every directive (a rendered `/notes.md` would be a
/// malformed URL) and the inactive inclusion warns about nothing and blocks
/// nothing under a policy that denies every warning (the CLI's `--deny all`
/// case is `compose_transclusion.rs`).
#[test]
fn guarded_inclusion_an_unquoted_mixed_target_with_a_null_root_is_silent_under_its_guard() {
    let repo = repository(&[]);
    for (directive, template) in ["file", "code", "url"].into_iter().flat_map(|d| [(d, "{{ dir }}/notes.md"), (d, "./notes/{{ dir }}.md")]) {
        for quote in ["", "\""] {
            let line = format!("::{directive} {quote}{template}{quote} when=\"dir\"");
            let content = format!("---\ndir: null\n---\nBefore\n\n{line}\n\nAfter\n");
            let (_, composed) = compose_with(&repo, &content, |options| {
                options.with_blocking_policy(darkmatter::markdown::compose::policy::BlockingPolicy::default().deny_all())
            });
            let (document, report) = composed.unwrap_or_else(|error| panic!("{line}: {error}"));
            assert_eq!(words(&document), ["Before", "After"], "{line}");
            assert!(report.warnings.is_empty(), "{line}: {:?}", report.warnings);
        }
    }
}

/// `dir: "my notes"` with the unquoted template `{{ dir }}/log.md` or
/// `./{{ dir }}/log.md`, unguarded
/// and under a true guard: the rendered value is one concrete target, suffix
/// and space kept, so the existing child is included.
#[test]
fn guarded_inclusion_an_unquoted_mixed_target_renders_one_target_with_spaces() {
    let repo = repository(&[("my notes/log.md", "LOGBODY\n")]);
    for (directive, template) in ["file", "code"].into_iter().flat_map(|d| [(d, "{{ dir }}/log.md"), (d, "./{{ dir }}/log.md")]) {
        for guard in ["", " when=\"true\"", " when=\"dir\""] {
            let line = format!("::{directive} {template}{guard}");
            let content = format!("---\ndir: my notes\n---\nBefore\n\n{line}\n\nAfter\n");
            let (_, composed) = compose(&repo, &content);
            let (document, report) = composed.unwrap_or_else(|error| panic!("{line}: {error}"));
            let words = words(&document);
            assert_eq!(words.first(), Some(&"Before"), "{line}: {document}");
            assert_eq!(words.last(), Some(&"After"), "{line}: {document}");
            assert!(words.contains(&"LOGBODY"), "{line}: {document}");
            assert!(report.warnings.is_empty(), "{line}: {:?}", report.warnings);
        }
    }
}

/// Two interpolations in one unquoted token, adjacent or split by a path
/// separator, are one template.
#[test]
fn guarded_inclusion_an_unquoted_template_of_several_interpolations_is_one_target() {
    let repo = repository(&[("my notes/log.md", "LOGBODY\n")]);
    for line in ["::file {{ dir }}/{{ name }}.md", "::file {{ dir }}{{ rest }}.md", "::file {{ dir }}/{{ name }}.md when=\"dir\""] {
        let content = format!("---\ndir: my notes\nname: log\nrest: /log\n---\nBefore\n\n{line}\n\nAfter\n");
        let (_, composed) = compose(&repo, &content);
        let (document, report) = composed.unwrap_or_else(|error| panic!("{line}: {error}"));
        assert_eq!(words(&document), ["Before", "LOGBODY", "After"], "{line}");
        assert!(report.warnings.is_empty(), "{line}: {:?}", report.warnings);
    }
}

/// Approval discovery of `content` written as `doc.md` in `repo`, as
/// `md compose` runs it before anything executes.
fn preflight(repo: &TempDir, content: &str) -> Result<(), MarkdownError> {
    let path = repo.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    let root = Markdown::try_from(path.as_path()).unwrap();
    root.compose_preflight(&request(repo.path(), |options| options)).map(|_| ())
}

fn error_codes(error: &MarkdownError) -> Vec<String> {
    error_diagnostics(error)
        .iter()
        .filter_map(|record| record.user_event().map(|event| event.facts().classification.as_str().to_string()))
        .collect()
}

/// A guarded target computed from an existing data file that does not parse
/// is no lookup miss: approval discovery returns the located parse failure
/// under every guard form and in every collection copy, for a whole target
/// and for a path template, before any URL is resolved.
fn assert_malformed_data_target_fails_discovery(directive: &str, guard: &str, template: bool) {
    let repo = repository(&[("bad.json", "{ bad json")]);
    let expression = "{{ load_data('bad.json').path }}";
    let target = if template { format!("\"./{expression}\"") } else { format!("\"{expression}\"") };
    let body = guard.replace("{d}", directive).replace("{t}", &target);
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    let error = preflight(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"))
        .expect_err(&format!("{body}: discovery keeps the data failure"));
    assert!(
        matches!(&error, MarkdownError::Interpolation { .. } | MarkdownError::InIteration { .. }),
        "{body}: {error:?}"
    );
    let records = error_diagnostics(&error);
    let [record] = records.as_slice() else { panic!("{body}: {records:?}") };
    let code = record.user_event().map(|event| event.facts().classification.as_str().to_string());
    assert_eq!(code.as_deref(), Some("data/malformed"), "{body}: {error}");
    assert!(error.to_string().contains("bad.json"), "{body}: {error}");
}

macro_rules! malformed_data_rows {
    ($($name:ident: $directive:literal, $guard:expr, $template:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_malformed_data_target_fails_discovery($directive, $guard, $template);
            }
        )*
    };
}

malformed_data_rows! {
    guarded_discovery_malformed_data_whole_file_own_guard: "file", OWN_GUARD, false;
    guarded_discovery_malformed_data_whole_file_false_block: "file", FALSE_BLOCK, false;
    guarded_discovery_malformed_data_whole_file_false_map: "file", FALSE_MAP, false;
    guarded_discovery_malformed_data_whole_file_excluding_filter: "file", EXCLUDING_FILTER, false;
    guarded_discovery_malformed_data_whole_code_own_guard: "code", OWN_GUARD, false;
    guarded_discovery_malformed_data_whole_code_false_block: "code", FALSE_BLOCK, false;
    guarded_discovery_malformed_data_whole_code_false_map: "code", FALSE_MAP, false;
    guarded_discovery_malformed_data_whole_code_excluding_filter: "code", EXCLUDING_FILTER, false;
    guarded_discovery_malformed_data_whole_url_own_guard: "url", OWN_GUARD, false;
    guarded_discovery_malformed_data_whole_url_false_block: "url", FALSE_BLOCK, false;
    guarded_discovery_malformed_data_whole_url_false_map: "url", FALSE_MAP, false;
    guarded_discovery_malformed_data_whole_url_excluding_filter: "url", EXCLUDING_FILTER, false;
    guarded_discovery_malformed_data_template_file_own_guard: "file", OWN_GUARD, true;
    guarded_discovery_malformed_data_template_file_false_block: "file", FALSE_BLOCK, true;
    guarded_discovery_malformed_data_template_file_false_map: "file", FALSE_MAP, true;
    guarded_discovery_malformed_data_template_file_excluding_filter: "file", EXCLUDING_FILTER, true;
    guarded_discovery_malformed_data_template_code_own_guard: "code", OWN_GUARD, true;
    guarded_discovery_malformed_data_template_code_false_block: "code", FALSE_BLOCK, true;
    guarded_discovery_malformed_data_template_code_false_map: "code", FALSE_MAP, true;
    guarded_discovery_malformed_data_template_code_excluding_filter: "code", EXCLUDING_FILTER, true;
    guarded_discovery_malformed_data_template_url_own_guard: "url", OWN_GUARD, true;
    guarded_discovery_malformed_data_template_url_false_block: "url", FALSE_BLOCK, true;
    guarded_discovery_malformed_data_template_url_false_map: "url", FALSE_MAP, true;
    guarded_discovery_malformed_data_template_url_excluding_filter: "url", EXCLUDING_FILTER, true;
}

/// A guarded whole target reading a data file that does not exist yet (a
/// command may create it) is a lookup miss: discovery passes over it under
/// every guard form, and composition leaves the inclusion out.
#[test]
fn guarded_discovery_excuses_a_whole_target_from_a_data_file_not_yet_written() {
    let repo = repository(&[]);
    let schema = "---\nnames: [x, y]\n$schema:\n  names: string[](required)\n---\n";
    for directive in ["file", "code", "url"] {
        for guard in [OWN_GUARD, FALSE_BLOCK, FALSE_MAP, EXCLUDING_FILTER] {
            let body = guard.replace("{d}", directive).replace("{t}", "\"{{ load_data('missing.json').path }}\"");
            let content = format!("{schema}Before\n\n{body}\n\nAfter\n");
            preflight(&repo, &content).unwrap_or_else(|error| panic!("{body}: {error}"));
            let (_, composed) = compose(&repo, &content);
            let (document, _) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
            assert_eq!(words(&document), ["Before", "After"], "{body}");
        }
    }
}

/// Controls beside the data failure: a concrete false-guarded child keeps its
/// own malformed directive, and a false-guarded literal target that is no
/// file reference keeps its resolution failure.
#[test]
fn guarded_discovery_keeps_child_and_non_miss_resolution_failures() {
    let repo = repository(&[("child.md", "Child\n\n::file \"\"\n")]);
    let error = preflight(&repo, "Before\n\n::file ./child.md when=\"false\"\n\nAfter\n").expect_err("child failure");
    assert_eq!(error_codes(&error), ["directive/malformed"]);

    let error = preflight(&repo, "Before\n\n::file https:// when=\"false\"\n\nAfter\n").expect_err("malformed path");
    assert_eq!(error_codes(&error), ["transclude/malformed-path"]);
}

/// A collection copy whose own item names the malformed data file fails
/// discovery with the parse failure, though the uncopied body (whose item
/// is not bound yet) and the sibling copy pass.
#[test]
fn guarded_discovery_reports_a_malformed_data_target_per_collection_copy() {
    let repo = repository(&[("ok.json", "{\"path\": \"./child.md\"}"), ("bad.json", "{ bad json"), ("child.md", "CHILD\n")]);
    let schema = "---\nnames: [ok, bad]\n$schema:\n  names: string[](required)\n---\n";
    for (guard, local) in [(FALSE_MAP, "i"), (EXCLUDING_FILTER, "n")] {
        let target = format!("\"{{{{ load_data('./' + {local} + '.json').path }}}}\"");
        for directive in ["file", "code", "url"] {
            let body = guard.replace("{d}", directive).replace("{t}", &target);
            let error = preflight(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"))
                .expect_err(&format!("{body}: the bad copy keeps its failure"));
            assert_eq!(error_codes(&error), ["data/malformed"], "{body}: {error}");
            assert!(error.to_string().contains("bad.json"), "{body}: {error}");
        }
    }
}

/// The call advisory `min(year, 2025)` raises for a text `year`
/// (`expression/arguments/invalid-type`, a numeric conversion) inside the
/// target of `site`'s inclusion, guarded by `when="enabled"` (`"unguarded"`
/// has no guard). `"whole"` is a `::code` whole-value target whose call is always
/// false (`file_exists('https://')`, `expression/arguments/invalid-value`).
/// `"unquoted"` writes the `::file` target unquoted, the call mid-token.
fn advisory_document(site: &str, enabled: bool) -> String {
    const TARGET: &str = "\"./reports/{{ min(year, 2025) }}.md\"";
    let body = match site {
        "file" => format!("::file {TARGET} when=\"enabled\""),
        "code" => format!("::code {TARGET} when=\"enabled\""),
        "url" => "::url \"https://example.invalid/{{ min(year, 2025) }}.md\" when=\"enabled\"".to_string(),
        "block" => format!("::block when=\"enabled\"\n::file {TARGET}\n::end-block"),
        "map" => format!("::map names when=\"enabled\"\n::file {TARGET}\n::end-map"),
        "filter" => format!("::filter names \"n => true\" when=\"enabled\"\n::file {TARGET}\n::end-filter"),
        "whole" => "::code \"{{ file_exists('https://') }}\" when=\"enabled\"".to_string(),
        "unquoted" => "::file ./reports/{{ min(year, 2025) }}.md when=\"enabled\"".to_string(),
        "unguarded" => format!("::file {TARGET}"),
        other => panic!("{other}"),
    };
    format!(
        "---\nyear: \"2026\"\nenabled: {enabled}\nnames: [x, y]\n$schema:\n  year: string\n  enabled: boolean\n  names: string[](required)\n---\nIntro\n\n{body}\n\nOutro\n"
    )
}

/// The `expression/arguments/*` warnings of `report` as their code and
/// authored line and column.
fn call_advisories(report: &ComposeReport) -> Vec<(String, usize, usize)> {
    report
        .warnings
        .iter()
        .filter_map(|warning| {
            let event = warning_diagnostic(warning).user_event()?;
            let code = event.facts().classification.as_str().to_string();
            code.starts_with("expression/arguments/").then(|| {
                let location = event.facts().location.clone().expect("a located advisory");
                assert!(location.file.ends_with("doc.md"), "{location:?}");
                (code, location.line.expect("a line").get(), location.column.expect("a column").get())
            })
        })
        .collect()
}

/// The advisory `advisory_document(site, …)` raises, at the authored
/// argument of its call.
fn expected_advisory(content: &str, site: &str) -> (String, usize, usize) {
    let (call, code) = match site {
        "whole" => ("file_exists(", "expression/arguments/invalid-value"),
        _ => ("min(", "expression/arguments/invalid-type"),
    };
    let (index, line) = content.lines().enumerate().find(|(_, line)| line.contains(call)).unwrap();
    (code.to_string(), index + 1, line[..line.find(call).unwrap() + call.len()].chars().count() + 1)
}

/// A guard that does not hold leaves the call in its target unreached: the
/// target's advisory is not reported, and a policy that denies every warning
/// (the CLI's `--deny all`) blocks nothing.
fn assert_inactive_target_advisory_held(site: &str) {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    let repo = repository(&[]);
    let content = advisory_document(site, false);
    let (_, composed) = compose(&repo, &content);
    let (document, report) = composed.unwrap_or_else(|error| panic!("{site}: {error}"));
    assert_eq!(words(&document), ["Intro", "Outro"], "{site}");
    assert!(report.warnings.is_empty(), "{site}: {:?}", report.warnings);

    let (_, denied) = compose_with(&repo, &content, |options| options.with_blocking_policy(BlockingPolicy::default().deny_all()));
    let (document, report) = denied.unwrap_or_else(|error| panic!("{site}, denied: {error}"));
    assert_eq!(words(&document), ["Intro", "Outro"], "{site}");
    assert!(report.warnings.is_empty(), "{site}: {:?}", report.warnings);
}

/// A guard that holds reaches the target, which reports its advisory once
/// per authored site (a collection's two copies included) at the authored
/// argument, as an unguarded target does; denied, the advisory stops the
/// document before the target is read (the report file is absent then, and
/// no target failure is raised).
fn assert_active_target_advisory_delivered(site: &str, report_file: &str, copies: usize) {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    let repo = repository(&[(report_file, "REPORT\n")]);
    let content = advisory_document(site, true);
    let expected = expected_advisory(&content, site);
    let (_, composed) = compose(&repo, &content);
    let (document, report) = composed.unwrap_or_else(|error| panic!("{site}: {error}"));
    assert_eq!(document.matches("REPORT").count(), copies, "{site}: {document}");
    assert_eq!(call_advisories(&report), std::slice::from_ref(&expected), "{site}: {:?}", report.warnings);

    std::fs::remove_file(repo.path().join(report_file)).unwrap();
    let (_, denied) = compose_with(&repo, &content, |options| options.with_blocking_policy(BlockingPolicy::default().deny_all()));
    let error = denied.expect_err("the reached advisory is denied");
    assert!(matches!(error, MarkdownError::BlockedDiagnostics { .. }), "{site}: {error}");
    assert_eq!(error_codes(&error), [expected.0], "{site}: {error}");
}

macro_rules! held_advisory_rows {
    ($($inactive:ident, $active:ident: $site:literal, $file:literal, $copies:literal;)*) => {
        $(
            #[test]
            fn $inactive() {
                assert_inactive_target_advisory_held($site);
            }

            #[test]
            fn $active() {
                assert_active_target_advisory_delivered($site, $file, $copies);
            }
        )*
    };
}

held_advisory_rows! {
    held_advisory_file_own_guard_inactive, held_advisory_file_own_guard_active: "file", "reports/2025.md", 1;
    held_advisory_code_own_guard_inactive, held_advisory_code_own_guard_active: "code", "reports/2025.md", 1;
    held_advisory_block_guard_inactive, held_advisory_block_guard_active: "block", "reports/2025.md", 1;
    held_advisory_map_guard_inactive, held_advisory_map_guard_active: "map", "reports/2025.md", 2;
    held_advisory_filter_guard_inactive, held_advisory_filter_guard_active: "filter", "reports/2025.md", 2;
    held_advisory_whole_target_inactive, held_advisory_whole_target_active: "whole", "false", 1;
    held_advisory_unquoted_mid_inactive, held_advisory_unquoted_mid_active: "unquoted", "reports/2025.md", 1;
}

/// A `::url` target is held like the others; inactive, nothing is fetched.
#[test]
fn held_advisory_url_own_guard_inactive() {
    assert_inactive_target_advisory_held("url");
}

/// Controls: an unguarded target's advisory is reported before anything
/// runs, and a guard condition's own advisory and an interpolation's in a
/// false block are reported whether or not they are reached.
#[test]
fn held_advisory_unguarded_targets_and_conditions_still_warn_upfront() {
    use darkmatter::markdown::compose::policy::BlockingPolicy;
    let repo = repository(&[]);
    let content = advisory_document("unguarded", false);
    let expected = expected_advisory(&content, "unguarded");
    let (_, denied) = compose_with(&repo, &content, |options| options.with_blocking_policy(BlockingPolicy::default().deny_all()));
    let error = denied.expect_err("an unguarded advisory is denied before the target is read");
    assert_eq!(error_codes(&error), std::slice::from_ref(&expected.0), "{error}");

    let schema = "---\nyear: \"2026\"\nenabled: false\n$schema:\n  year: string\n  enabled: boolean\n---\n";
    for body in [
        "::file ./absent.md when=\"enabled && min(year, 2025) > 1\"",
        "::block when=\"enabled\"\nYear {{ min(year, 2025) }}\n::end-block",
    ] {
        let content = format!("{schema}Intro\n\n{body}\n\nOutro\n");
        let expected = expected_advisory(&content, "unguarded");
        let (_, composed) = compose(&repo, &content);
        let (document, report) = composed.unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(words(&document), ["Intro", "Outro"], "{body}");
        assert_eq!(call_advisories(&report), [expected], "{body}");
    }
}

/// Reference graph and validation (`md graph`, `md validate refs`, and the
/// reference check `md compose` runs first) report a guarded target's
/// advisory with the document's passive warnings only when the walk reaches
/// that target.
#[test]
fn held_advisory_reference_validation_reports_only_a_reached_target() {
    use darkmatter::markdown::reference::types::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    let repo = repository(&[("reports/2025.md", "REPORT\n")]);
    let path = repo.path().join("doc.md");
    for (enabled, expected) in [(false, 0), (true, 1)] {
        let content = advisory_document("file", enabled);
        std::fs::write(&path, &content).unwrap();
        let md = Markdown::try_from(path.as_path()).unwrap();
        let request = request(repo.path(), |options| options);
        for (reader, request) in
            [("explicit", request.clone()), ("reference check", request.clone().map_options(ComposeOptions::for_reference_check))]
        {
            let report = md
                .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
                .unwrap_or_else(|error| panic!("{reader}: {error}"));
            let advisories: Vec<_> = report
                .earlier_warnings
                .iter()
                .filter_map(|warning| warning_diagnostic(warning).user_event().map(|event| event.facts().classification.as_str().to_string()))
                .filter(|code| code == "expression/arguments/invalid-type")
                .collect();
            assert_eq!(advisories.len(), expected, "enabled: {enabled}, {reader}: {:?}", report.earlier_warnings);
        }
    }
}

/// Approval discovery keeps the document's passive warnings for a later
/// failure of its walk, but not a guarded target's advisory: the walk reads
/// every target whatever its guard, so it cannot tell the target reached.
/// An unguarded target's advisory is kept as before.
#[test]
fn held_advisory_approval_discovery_leaves_target_advisories_to_composition() {
    let repo = repository(&[("reports/2025.md", "REPORT\n"), ("child.md", "Child\n\n::file \"\"\n")]);
    for (site, enabled, kept) in [("file", false, 0), ("file", true, 0), ("unguarded", false, 1)] {
        let content = format!("{}\n::file ./child.md\n", advisory_document(site, enabled));
        let path = repo.path().join("doc.md");
        std::fs::write(&path, &content).unwrap();
        let root = Markdown::try_from(path.as_path()).unwrap();
        let request = request(repo.path(), |options| options);
        let error = root.compose_preflight(&request).map(|_| ()).expect_err("the child fails the walk");
        assert_eq!(error_codes(&error), ["directive/malformed"], "{site} {enabled}");
        let advisories = request
            .options()
            .take_preflight_failure_warnings()
            .iter()
            .filter(|warning| {
                warning_diagnostic(warning)
                    .user_event()
                    .is_some_and(|event| event.facts().classification.as_str() == "expression/arguments/invalid-type")
            })
            .count();
        assert_eq!(advisories, kept, "{site} {enabled}");
    }
}

/// A selecting `::map` option that keeps no copy: `filter=`, `while=`, and
/// `until=`. The positional `::filter` predicate is [`EXCLUDING_FILTER`].
const MAP_FILTER: &str = "::map names filter=\"n => false\"\n::{d} {t}\n::end-map";
const MAP_WHILE: &str = "::map names while=\"n => false\"\n::{d} {t}\n::end-map";
const MAP_UNTIL: &str = "::map names until=\"n => true\"\n::{d} {t}\n::end-map";

/// A child holding a command discovery must offer for approval. No probe
/// runs it.
const COMMAND_CHILD: &str = "Child\n\n::shell touch marker\n";

/// The approval set, and the last path segment of each Markdown child edge
/// and of each `::code` target edge of the root, in order.
type Discovered = (Vec<String>, Vec<String>, Vec<String>);

/// What approval discovery found for `content` written as `doc.md` in
/// `repo`.
fn discovered(
    repo: &TempDir,
    content: &str,
    change: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> Result<Discovered, MarkdownError> {
    use darkmatter::markdown::compose::preflight::{PreflightResolvedTarget, PreflightTargetKind};
    let segment = |target: &PreflightResolvedTarget| match target {
        PreflightResolvedTarget::File { path, .. } => path.file_name().unwrap().to_string_lossy().to_string(),
        PreflightResolvedTarget::Url(url) => url.path().rsplit('/').next().unwrap_or_default().to_string(),
    };
    let path = repo.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    let root = Markdown::try_from(path.as_path()).unwrap();
    let report = root.compose_preflight(&request(repo.path(), change))?;
    let graph = &report.preflight_graph;
    let edges = graph.edges.iter().map(|edge| segment(&edge.resolved_target)).collect();
    let code = graph
        .targets
        .iter()
        .filter(|target| target.kind == PreflightTargetKind::Code)
        .map(|target| segment(&target.resolved_target))
        .collect();
    Ok((report.approval_set(), edges, code))
}

fn remote(options: ComposeOptions) -> ComposeOptions {
    options.with_allow_remote_transclusion(true).with_allowed_host("127.0.0.1")
}

/// An available child named by a guarded path template one of whose
/// segments is empty or null (`./child{{ suffix }}.md`, or a loopback URL
/// with `{{ suffix }}` before the file name) is discovered exactly as the
/// literal target is: its command is offered and its child edge (a target
/// edge for `::code`, whose content is not read) recorded, under `guard`
/// and in either quoting. The whole-expression fallback
/// `{{ suffix || … }}` is discovered as well.
fn assert_empty_segment_discovered(directive: &str, guard: &str, quote: &str) {
    let repo = repository(&[("child.md", COMMAND_CHILD)]);
    let server = (directive == "url").then(crate::network_approval::Responder::start);
    let (template, literal) = match &server {
        Some(server) => (format!("{}/guarded{{{{ suffix }}}}.md", server.url("")), server.url("/guarded.md")),
        None => ("./child{{ suffix }}.md".to_string(), "./child.md".to_string()),
    };
    let change = |options| if server.is_some() { remote(options) } else { options };
    let shape = |suffix: &str, target: &str| {
        let body = guard.replace("{d}", directive).replace("{t}", target);
        let schema = format!("---\nsuffix: {suffix}\nnames: [x, y]\n$schema:\n  suffix: string | null\n  names: string[](required)\n---\n");
        discovered(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"), change).unwrap_or_else(|error| panic!("{body}: {error}"))
    };
    let expected = shape("\"\"", &literal);
    let (approvals, edges, code) = &expected;
    if directive == "code" {
        assert!(approvals.is_empty() && edges.is_empty() && !code.is_empty(), "{guard}: {expected:?}");
    } else {
        assert_eq!(approvals.len(), 1, "{guard}: {expected:?}");
        assert!(!edges.is_empty() && code.is_empty(), "{guard}: {expected:?}");
    }
    for suffix in ["\"\"", "null"] {
        let target = format!("{quote}{template}{quote}");
        assert_eq!(shape(suffix, &target), expected, "{directive} {target} suffix={suffix} under {guard}");
    }
    let fallback = format!("\"{{{{ suffix || '{literal}' }}}}\"");
    assert_eq!(shape("\"\"", &fallback), expected, "{directive} {fallback} under {guard}");
}

macro_rules! empty_segment_rows {
    ($($name:ident: $directive:literal, $guard:expr, $quote:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_empty_segment_discovered($directive, $guard, $quote);
            }
        )*
    };
}

empty_segment_rows! {
    empty_segment_quoted_file_own_guard: "file", OWN_GUARD, "\"";
    empty_segment_quoted_file_false_block: "file", FALSE_BLOCK, "\"";
    empty_segment_quoted_file_false_map: "file", FALSE_MAP, "\"";
    empty_segment_quoted_file_excluding_filter: "file", EXCLUDING_FILTER, "\"";
    empty_segment_quoted_file_map_filter: "file", MAP_FILTER, "\"";
    empty_segment_quoted_file_map_while: "file", MAP_WHILE, "\"";
    empty_segment_quoted_file_map_until: "file", MAP_UNTIL, "\"";
    empty_segment_unquoted_file_own_guard: "file", OWN_GUARD, "";
    empty_segment_unquoted_file_false_block: "file", FALSE_BLOCK, "";
    empty_segment_unquoted_file_false_map: "file", FALSE_MAP, "";
    empty_segment_unquoted_file_excluding_filter: "file", EXCLUDING_FILTER, "";
    empty_segment_unquoted_file_map_filter: "file", MAP_FILTER, "";
    empty_segment_unquoted_file_map_while: "file", MAP_WHILE, "";
    empty_segment_unquoted_file_map_until: "file", MAP_UNTIL, "";
    empty_segment_quoted_code_own_guard: "code", OWN_GUARD, "\"";
    empty_segment_quoted_code_false_block: "code", FALSE_BLOCK, "\"";
    empty_segment_quoted_code_false_map: "code", FALSE_MAP, "\"";
    empty_segment_quoted_code_excluding_filter: "code", EXCLUDING_FILTER, "\"";
    empty_segment_quoted_code_map_filter: "code", MAP_FILTER, "\"";
    empty_segment_quoted_code_map_while: "code", MAP_WHILE, "\"";
    empty_segment_quoted_code_map_until: "code", MAP_UNTIL, "\"";
    empty_segment_unquoted_code_own_guard: "code", OWN_GUARD, "";
    empty_segment_unquoted_code_false_block: "code", FALSE_BLOCK, "";
    empty_segment_unquoted_code_false_map: "code", FALSE_MAP, "";
    empty_segment_unquoted_code_excluding_filter: "code", EXCLUDING_FILTER, "";
    empty_segment_unquoted_code_map_filter: "code", MAP_FILTER, "";
    empty_segment_unquoted_code_map_while: "code", MAP_WHILE, "";
    empty_segment_unquoted_code_map_until: "code", MAP_UNTIL, "";
    empty_segment_quoted_url_own_guard: "url", OWN_GUARD, "\"";
    empty_segment_quoted_url_false_block: "url", FALSE_BLOCK, "\"";
    empty_segment_quoted_url_false_map: "url", FALSE_MAP, "\"";
    empty_segment_quoted_url_excluding_filter: "url", EXCLUDING_FILTER, "\"";
    empty_segment_quoted_url_map_filter: "url", MAP_FILTER, "\"";
    empty_segment_quoted_url_map_while: "url", MAP_WHILE, "\"";
    empty_segment_quoted_url_map_until: "url", MAP_UNTIL, "\"";
    empty_segment_unquoted_url_own_guard: "url", OWN_GUARD, "";
    empty_segment_unquoted_url_false_block: "url", FALSE_BLOCK, "";
    empty_segment_unquoted_url_false_map: "url", FALSE_MAP, "";
    empty_segment_unquoted_url_excluding_filter: "url", EXCLUDING_FILTER, "";
    empty_segment_unquoted_url_map_filter: "url", MAP_FILTER, "";
    empty_segment_unquoted_url_map_while: "url", MAP_WHILE, "";
    empty_segment_unquoted_url_map_until: "url", MAP_UNTIL, "";
}

/// A reached copy of a guarded template with an empty segment, repeated by
/// a `::map` or `::filter`, matches the target discovery recorded for it:
/// the existing child is included (rendered as code for `::code`), as the
/// literal target is, in either quoting.
fn assert_reached_empty_segment_copy_composes(directive: &str, quote: &str) {
    let repo = repository(&[("child.md", "CHILD\n")]);
    let server = (directive == "url").then(crate::network_approval::Responder::start);
    let (template, included) = match &server {
        Some(server) => (format!("{}/child{{{{ suffix }}}}.md", server.url("")), "Remote child."),
        None => ("./child{{ suffix }}.md".to_string(), "CHILD"),
    };
    for (open, close) in [("::map names", "::end-map"), ("::filter names \"n => true\"", "::end-filter")] {
        let content = format!(
            "---\nsuffix: \"\"\nnames: [a]\n$schema:\n  suffix: string\n  names: string[](required)\n---\nIntro\n\n{open}\n::{directive} {quote}{template}{quote} when=\"true\"\n{close}\n\nOutro\n"
        );
        let (_, composed) = compose_with(&repo, &content, |options| if server.is_some() { remote(options) } else { options });
        let (document, _) = composed.unwrap_or_else(|error| panic!("{content}: {error}"));
        assert!(document.contains(included), "{content}: {document}");
        assert!(document.contains("Intro") && document.contains("Outro"), "{content}: {document}");
    }
}

macro_rules! reached_copy_rows {
    ($($name:ident: $directive:literal, $quote:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_reached_empty_segment_copy_composes($directive, $quote);
            }
        )*
    };
}

reached_copy_rows! {
    empty_segment_reached_copy_quoted_file: "file", "\"";
    empty_segment_reached_copy_unquoted_file: "file", "";
    empty_segment_reached_copy_quoted_code: "code", "\"";
    empty_segment_reached_copy_unquoted_code: "code", "";
    empty_segment_reached_copy_quoted_url: "url", "\"";
    empty_segment_reached_copy_unquoted_url: "url", "";
}

/// A guarded target reading a property the document never sets is judged
/// by its complete value: a template whose segment reads it (declared in
/// `$schema` or not) and a whole expression that still yields a concrete
/// path both name the existing child, which discovery walks.
#[test]
fn empty_segment_an_absent_property_is_judged_by_the_complete_target() {
    let repo = repository(&[("child.md", COMMAND_CHILD)]);
    let schema = "---\n$schema:\n  declared: string\n---\n";
    for target in [
        "\"./child{{ undeclared }}.md\"",
        "./child{{ undeclared }}.md",
        "\"./child{{ declared }}.md\"",
        "./child{{ declared }}.md",
        "\"{{ './child' + (undeclared ? '-x' : '') + '.md' }}\"",
    ] {
        let body = format!("::file {target} when=\"false\"");
        let (approvals, edges, _) = discovered(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"), |options| options)
            .unwrap_or_else(|error| panic!("{body}: {error}"));
        assert_eq!(approvals, ["touch marker"], "{body}");
        assert_eq!(edges, ["child.md"], "{body}");
    }
}

/// An excused target excuses only itself: a whole target that is null is
/// passed over, but a different guarded target whose text holds the same
/// spelling (`{{{ … }}}` writes it literally) keeps its own resolution
/// failure.
#[test]
fn empty_segment_an_excusal_names_only_its_own_target() {
    let repo = repository(&[]);
    let content = "---\nfocus: null\n---\nIntro\n\n::url \"{{ focus }}\" when=\"focus\"\n::url \"https://{{{ focus }}}\" when=\"false\"\n\nOutro\n";
    let error = discovered(&repo, content, remote).expect_err("the second target is no URL");
    assert_eq!(error_codes(&error), ["transclude/malformed-path"], "{error}");
    let only_excused = "---\nfocus: null\n---\nIntro\n\n::url \"{{ focus }}\" when=\"focus\"\n\nOutro\n";
    discovered(&repo, only_excused, remote).unwrap_or_else(|error| panic!("{error}"));
}

/// A guarded target that reads a file a command before it writes waits for
/// that command, whole or as a template segment, quoted or not: approval
/// discovery passes over the complete target as written and still offers
/// the command, for every directive.
#[test]
fn empty_segment_a_target_waiting_on_a_command_stays_excused() {
    let repo = repository(&[]);
    for directive in ["file", "code", "url"] {
        for target in [
            "\"{{ load_data('state.json').path }}\"",
            "\"{{ load_data('state.json').dir }}/notes.md\"",
            "{{ load_data('state.json').dir }}/notes.md",
        ] {
            let body = format!("::shell touch state.json\n\n::{directive} {target} when=\"false\"");
            let (approvals, edges, code) = discovered(&repo, &format!("Intro\n\n{body}\n\nOutro\n"), |options| options)
                .unwrap_or_else(|error| panic!("{body}: {error}"));
            assert_eq!(approvals, ["touch state.json"], "{body}");
            assert!(edges.is_empty() && code.is_empty(), "{body}: {edges:?} {code:?}");
        }
    }
}

/// Per copy: under a selecting or gated collection, the copy whose item
/// names a missing file is passed over while its sibling's existing child
/// is walked, and the uncopied body (its item not bound yet) fails nothing.
#[test]
fn empty_segment_a_missing_copy_leaves_its_sibling_available() {
    let repo = repository(&[("child.md", COMMAND_CHILD)]);
    let schema = "---\nnames: [child, absent]\n$schema:\n  names: string[](required)\n---\n";
    for directive in ["file", "code"] {
        for (guard, local) in [(FALSE_MAP, "i"), (EXCLUDING_FILTER, "n"), (MAP_WHILE, "i")] {
            let body = guard.replace("{d}", directive).replace("{t}", &format!("\"./{{{{ {local} }}}}.md\""));
            let (approvals, edges, code) = discovered(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"), |options| options)
                .unwrap_or_else(|error| panic!("{body}: {error}"));
            if directive == "file" {
                assert_eq!((approvals, edges), (vec!["touch marker".to_string()], vec!["child.md".to_string()]), "{body}");
            } else {
                assert_eq!(code, ["child.md"], "{body}");
            }
        }
    }
}

/// A file name that holds the apostrophe delimiter followed by a space.
const APOSTROPHE_NAME: &str = "authors' notes";
/// A file name that holds the double-quote delimiter followed by a space.
const DOUBLE_QUOTE_NAME: &str = "the \"final\" report";

/// Where a quoted-name target points: the existing local child
/// `notes/<name>.md`, or the allowed loopback child that holds a command,
/// with the name in its URL fragment.
struct NamedTarget {
    _server: Option<crate::network_approval::Responder>,
    prefix: String,
    suffix: &'static str,
}

impl NamedTarget {
    fn new(repo: &TempDir, directive: &str, name: &str) -> Self {
        if directive == "url" {
            let server = crate::network_approval::Responder::start();
            let prefix = server.url("/guarded.md#");
            return Self { _server: Some(server), prefix, suffix: "" };
        }
        let path = repo.path().join("notes").join(format!("{name}.md"));
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, COMMAND_CHILD).unwrap();
        Self { _server: None, prefix: "./notes/".to_string(), suffix: ".md" }
    }

    /// The target `{{ name }}` renders into, between `quote`s.
    fn template(&self, quote: &str) -> String {
        format!("{quote}{}{{{{ name }}}}{}{quote}", self.prefix, self.suffix)
    }

    /// The same target written out, between `quote`s.
    fn literal(&self, quote: &str, name: &str) -> String {
        format!("{quote}{}{name}{}{quote}", self.prefix, self.suffix)
    }

    /// The same target as one whole expression.
    fn whole(&self) -> String {
        format!("\"{{{{ '{}' + name + '{}' }}}}\"", self.prefix, self.suffix)
    }
}

/// A path template quoted with a delimiter that `name` also holds, followed
/// by a space (`'./notes/{{ name }}.md'` with `authors' notes`), is one
/// target during approval discovery: under `guard`, the existing child is
/// discovered (its command offered and its edge recorded; a target edge
/// for `::code`) exactly as the literal path written in the other quote
/// is. The unquoted template, the whole expression, and the template in the
/// other quote are discovered the same way.
fn assert_quoted_name_discovered(directive: &str, guard: &str, quote: &str) {
    let name = if quote == "'" { APOSTROPHE_NAME } else { DOUBLE_QUOTE_NAME };
    let other = if quote == "'" { "\"" } else { "'" };
    let repo = repository(&[]);
    let target = NamedTarget::new(&repo, directive, name);
    let change = |options| if directive == "url" { remote(options) } else { options };
    let shape = |token: &str| {
        let body = guard.replace("{d}", directive).replace("{t}", token);
        let schema = format!(
            "---\nname: {}\nnames: [x, y]\n$schema:\n  name: string\n  names: string[](required)\n---\n",
            serde_json::to_string(name).unwrap()
        );
        discovered(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"), change).unwrap_or_else(|error| panic!("{body}: {error}"))
    };
    let expected = shape(&target.literal(other, name));
    let (approvals, edges, code) = &expected;
    if directive == "code" {
        assert!(approvals.is_empty() && edges.is_empty() && !code.is_empty(), "{guard}: {expected:?}");
    } else {
        assert_eq!(approvals.len(), 1, "{guard}: {expected:?}");
        assert!(!edges.is_empty() && code.is_empty(), "{guard}: {expected:?}");
    }
    for token in [target.template(quote), target.template(""), target.whole(), target.template(other)] {
        assert_eq!(shape(&token), expected, "{directive} {token} under {guard}");
    }
}

macro_rules! quoted_name_rows {
    ($($(#[$meta:meta])* $name:ident: $directive:literal, $guard:expr, $quote:literal;)*) => {
        $(
            $(#[$meta])*
            #[test]
            fn $name() {
                assert_quoted_name_discovered($directive, $guard, $quote);
            }
        )*
    };
}

// Native Windows refuses `"` in a file name, so the local rows of that
// delimiter are Unix-only; the URL rows carry it there.
quoted_name_rows! {
    quoted_name_file_own_guard_apostrophe: "file", OWN_GUARD, "'";
    quoted_name_file_false_block_apostrophe: "file", FALSE_BLOCK, "'";
    quoted_name_file_false_map_apostrophe: "file", FALSE_MAP, "'";
    quoted_name_file_excluding_filter_apostrophe: "file", EXCLUDING_FILTER, "'";
    quoted_name_file_map_filter_apostrophe: "file", MAP_FILTER, "'";
    quoted_name_file_map_while_apostrophe: "file", MAP_WHILE, "'";
    quoted_name_file_map_until_apostrophe: "file", MAP_UNTIL, "'";
    #[cfg(not(windows))] quoted_name_file_own_guard_double_quote: "file", OWN_GUARD, "\"";
    #[cfg(not(windows))] quoted_name_file_false_block_double_quote: "file", FALSE_BLOCK, "\"";
    #[cfg(not(windows))] quoted_name_file_false_map_double_quote: "file", FALSE_MAP, "\"";
    #[cfg(not(windows))] quoted_name_file_excluding_filter_double_quote: "file", EXCLUDING_FILTER, "\"";
    #[cfg(not(windows))] quoted_name_file_map_filter_double_quote: "file", MAP_FILTER, "\"";
    #[cfg(not(windows))] quoted_name_file_map_while_double_quote: "file", MAP_WHILE, "\"";
    #[cfg(not(windows))] quoted_name_file_map_until_double_quote: "file", MAP_UNTIL, "\"";
    quoted_name_code_own_guard_apostrophe: "code", OWN_GUARD, "'";
    quoted_name_code_false_block_apostrophe: "code", FALSE_BLOCK, "'";
    quoted_name_code_false_map_apostrophe: "code", FALSE_MAP, "'";
    quoted_name_code_excluding_filter_apostrophe: "code", EXCLUDING_FILTER, "'";
    quoted_name_code_map_filter_apostrophe: "code", MAP_FILTER, "'";
    quoted_name_code_map_while_apostrophe: "code", MAP_WHILE, "'";
    quoted_name_code_map_until_apostrophe: "code", MAP_UNTIL, "'";
    #[cfg(not(windows))] quoted_name_code_own_guard_double_quote: "code", OWN_GUARD, "\"";
    #[cfg(not(windows))] quoted_name_code_false_block_double_quote: "code", FALSE_BLOCK, "\"";
    #[cfg(not(windows))] quoted_name_code_false_map_double_quote: "code", FALSE_MAP, "\"";
    #[cfg(not(windows))] quoted_name_code_excluding_filter_double_quote: "code", EXCLUDING_FILTER, "\"";
    #[cfg(not(windows))] quoted_name_code_map_filter_double_quote: "code", MAP_FILTER, "\"";
    #[cfg(not(windows))] quoted_name_code_map_while_double_quote: "code", MAP_WHILE, "\"";
    #[cfg(not(windows))] quoted_name_code_map_until_double_quote: "code", MAP_UNTIL, "\"";
    quoted_name_url_own_guard_apostrophe: "url", OWN_GUARD, "'";
    quoted_name_url_false_block_apostrophe: "url", FALSE_BLOCK, "'";
    quoted_name_url_false_map_apostrophe: "url", FALSE_MAP, "'";
    quoted_name_url_excluding_filter_apostrophe: "url", EXCLUDING_FILTER, "'";
    quoted_name_url_map_filter_apostrophe: "url", MAP_FILTER, "'";
    quoted_name_url_map_while_apostrophe: "url", MAP_WHILE, "'";
    quoted_name_url_map_until_apostrophe: "url", MAP_UNTIL, "'";
    quoted_name_url_own_guard_double_quote: "url", OWN_GUARD, "\"";
    quoted_name_url_false_block_double_quote: "url", FALSE_BLOCK, "\"";
    quoted_name_url_false_map_double_quote: "url", FALSE_MAP, "\"";
    quoted_name_url_excluding_filter_double_quote: "url", EXCLUDING_FILTER, "\"";
    quoted_name_url_map_filter_double_quote: "url", MAP_FILTER, "\"";
    quoted_name_url_map_while_double_quote: "url", MAP_WHILE, "\"";
    quoted_name_url_map_until_double_quote: "url", MAP_UNTIL, "\"";
}

/// Quoted templates whose value does not end the token were already one
/// target and stay so: a value with spaces but no quote, a value holding
/// the other quote, and `O'Brien`, whose apostrophe is not followed by
/// whitespace. Each is discovered as its literal path is.
fn assert_quoted_controls_discovered(directive: &str) {
    for (quote, name) in [("'", "plain notes"), ("\"", "plain notes"), ("\"", APOSTROPHE_NAME), ("'", "O'Brien")] {
        let repo = repository(&[]);
        let target = NamedTarget::new(&repo, directive, name);
        let change = |options| if directive == "url" { remote(options) } else { options };
        let shape = |token: &str| {
            let body = OWN_GUARD.replace("{d}", directive).replace("{t}", token);
            let schema = format!("---\nname: {}\n$schema:\n  name: string\n---\n", serde_json::to_string(name).unwrap());
            discovered(&repo, &format!("{schema}Intro\n\n{body}\n\nOutro\n"), change).unwrap_or_else(|error| panic!("{body}: {error}"))
        };
        let other = if quote == "'" { "\"" } else { "'" };
        let literal = if name.contains(other) { target.literal(quote, name) } else { target.literal(other, name) };
        let expected = shape(&literal);
        assert!(expected != Default::default(), "{directive} {name}: nothing discovered for {literal}");
        assert_eq!(shape(&target.template(quote)), expected, "{directive} {name} in {quote}");
    }
}

#[test]
fn quoted_name_controls_file() {
    assert_quoted_controls_discovered("file");
}

#[test]
fn quoted_name_controls_code() {
    assert_quoted_controls_discovered("code");
}

#[test]
fn quoted_name_controls_url() {
    assert_quoted_controls_discovered("url");
}

/// The frontmatter of an absent-root case: `names` for the collection
/// guards, then one value line and one schema line, so every variant keeps
/// the directive on the same line.
fn absent_root_document(value: &str, declaration: &str, body: &str) -> String {
    format!("---\nnames: [x, y]\n{value}\n$schema:\n  names: string[](required)\n  {declaration}\n---\nIntro\n\n{body}\n\nOutro\n")
}

/// The frontmatter variants of an absent-root case, each with the
/// expression the target spells its prefix with: the property omitted but
/// declared, omitted and undeclared, then the controls (explicitly empty,
/// explicitly null, and an omitted one read through a fallback).
const ABSENT_ROOT_VARIANTS: &[(&str, &str, &str, &str)] = &[
    ("omitted declared", "other: x", "prefix: string | null", "prefix"),
    ("omitted undeclared", "other: x", "other: string", "prefix"),
    ("explicit empty", "prefix: ''", "prefix: string | null", "prefix"),
    ("explicit null", "prefix: null", "prefix: string | null", "prefix"),
    ("fallback", "other: x", "prefix: string | null", "(prefix || '')"),
];

/// A guarded target shape: a whole `{{ … }}` value or a path template, each
/// quoted or not, around `expression`.
fn absent_root_target(shape: &str, expression: &str) -> String {
    match shape {
        "whole quoted" => format!("\"{{{{ {expression} }}}}\""),
        "whole unquoted" => format!("{{{{ {expression} }}}}"),
        "template quoted" => format!("\"./{{{{ {expression} }}}}\""),
        "template unquoted" => format!("./{{{{ {expression} }}}}"),
        other => panic!("unknown shape {other}"),
    }
}

/// The classification and authored position of the single record
/// approval discovery fails `content` with.
fn located_failure(repo: &TempDir, content: &str, change: impl FnOnce(ComposeOptions) -> ComposeOptions) -> (String, Option<usize>, Option<usize>) {
    let error = discovered(repo, content, change).expect_err(&format!("discovery fails:\n{content}"));
    let records = error_diagnostics(&error);
    let [record] = records.as_slice() else { panic!("{content}: {records:?}") };
    let code = record.user_event().map(|event| event.facts().classification.as_str().to_string()).unwrap_or_default();
    let source = record.source.as_ref().unwrap_or_else(|| panic!("{content}: a located failure: {error}"));
    (code, source.line, source.column)
}

/// R3-F2.1 to .4: a guarded target whose expression reads an absent
/// property and then loads an existing malformed data file fails approval
/// discovery with the located `data/malformed` the same target reports
/// when the property is explicitly empty or null, or read through a
/// fallback. The absent root is no cause of the failure, so it excuses
/// nothing, declared in `$schema` or not.
fn assert_absent_root_keeps_malformed_data(directive: &str, guard: &str, shape: &str) {
    let repo = repository(&[("bad.json", "{ bad json")]);
    let failures: Vec<_> = ABSENT_ROOT_VARIANTS
        .iter()
        .map(|(variant, value, declaration, prefix)| {
            let target = absent_root_target(shape, &format!("load_data({prefix} + 'bad.json').path"));
            let body = guard.replace("{d}", directive).replace("{t}", &target);
            let content = absent_root_document(value, declaration, &body);
            let failure = located_failure(&repo, &content, |options| options);
            assert_eq!(failure.0, "data/malformed", "{variant}: {body}");
            assert!(failure.1.is_some(), "{variant}: {body}: {failure:?}");
            (variant, failure)
        })
        .collect();
    let (_, control) = &failures[2];
    for (variant, failure) in &failures {
        assert_eq!(failure, control, "{variant} against the explicitly empty prefix: {directive} {shape} under {guard}");
    }
}

/// One test per directive, guard form, and target shape:
/// `absent_root_malformed::<directive>::<guard>::<shape>`.
macro_rules! absent_root_malformed_rows {
    ($($directive:ident: $($guard_name:ident = $guard:expr),*;)*) => {
        mod absent_root_malformed {
            $(
                mod $directive {
                    $(
                        mod $guard_name {
                            use super::super::super::*;
                            fn check(shape: &str) {
                                assert_absent_root_keeps_malformed_data(stringify!($directive), $guard, shape);
                            }
                            #[test]
                            fn whole_quoted() {
                                check("whole quoted");
                            }
                            #[test]
                            fn whole_unquoted() {
                                check("whole unquoted");
                            }
                            #[test]
                            fn template_quoted() {
                                check("template quoted");
                            }
                            #[test]
                            fn template_unquoted() {
                                check("template unquoted");
                            }
                        }
                    )*
                }
            )*
        }
    };
}

absent_root_malformed_rows! {
    file: own_guard = OWN_GUARD, false_block = FALSE_BLOCK, false_map = FALSE_MAP, excluding_filter = EXCLUDING_FILTER,
        map_filter = MAP_FILTER, map_while = MAP_WHILE, map_until = MAP_UNTIL;
    code: own_guard = OWN_GUARD, false_block = FALSE_BLOCK, false_map = FALSE_MAP, excluding_filter = EXCLUDING_FILTER,
        map_filter = MAP_FILTER, map_while = MAP_WHILE, map_until = MAP_UNTIL;
    url: own_guard = OWN_GUARD, false_block = FALSE_BLOCK, false_map = FALSE_MAP, excluding_filter = EXCLUDING_FILTER,
        map_filter = MAP_FILTER, map_while = MAP_WHILE, map_until = MAP_UNTIL;
}

const ALL_GUARDS: [&str; 7] = [OWN_GUARD, FALSE_BLOCK, FALSE_MAP, EXCLUDING_FILTER, MAP_FILTER, MAP_WHILE, MAP_UNTIL];

/// R3-F2.9: the property read in its own interpolation beside the
/// malformed data read is no excuse either, omitted or explicitly empty.
#[test]
fn absent_root_a_separate_interpolation_keeps_malformed_data() {
    let repo = repository(&[("bad.json", "{ bad json")]);
    for directive in ["file", "code", "url"] {
        for guard in ALL_GUARDS {
            for quote in ["\"", ""] {
                let target = format!("{quote}./{{{{ prefix }}}}{{{{ load_data('bad.json').path }}}}{quote}");
                let body = guard.replace("{d}", directive).replace("{t}", &target);
                let failures: Vec<_> = [("other: x", "prefix: string | null"), ("prefix: ''", "prefix: string | null")]
                    .into_iter()
                    .map(|(value, declaration)| located_failure(&repo, &absent_root_document(value, declaration, &body), |options| options))
                    .collect();
                assert_eq!(failures[0].0, "data/malformed", "{body}");
                assert_eq!(failures[0], failures[1], "{body}");
            }
        }
    }
}

/// R3-F2.13: a guarded target that reads an absent property but still
/// renders a concrete target is that target. When it is no valid file
/// reference (`https://`), discovery reports the resolution failure the
/// explicitly empty property reports, under every guard form; reading an
/// absent root marks no segment as having no value.
fn assert_absent_root_concrete_target_keeps_its_failure(directive: &str, shape: &str) {
    let repo = repository(&[("ok.json", "{\"path\": \"https://\", \"scheme\": \"https\"}")]);
    for guard in ALL_GUARDS {
        let failures: Vec<_> = ABSENT_ROOT_VARIANTS
            .iter()
            .map(|(variant, value, declaration, prefix)| {
                let target = match shape {
                    "whole quoted" | "whole unquoted" => absent_root_target(shape, &format!("load_data({prefix} + 'ok.json').path")),
                    "template quoted" => format!("\"{{{{ load_data({prefix} + 'ok.json').scheme }}}}://\""),
                    _ => format!("{{{{ load_data({prefix} + 'ok.json').scheme }}}}://"),
                };
                let body = guard.replace("{d}", directive).replace("{t}", &target);
                let failure = located_failure(&repo, &absent_root_document(value, declaration, &body), |options| options);
                assert_eq!(failure.0, "transclude/malformed-path", "{variant}: {body}");
                (variant, failure)
            })
            .collect();
        for (variant, failure) in &failures {
            assert_eq!(failure, &failures[2].1, "{variant}: {directive} {shape} under {guard}");
        }
    }
}

macro_rules! absent_root_concrete_rows {
    ($($name:ident: $directive:literal, $shape:literal;)*) => {
        $(
            #[test]
            fn $name() {
                assert_absent_root_concrete_target_keeps_its_failure($directive, $shape);
            }
        )*
    };
}

absent_root_concrete_rows! {
    absent_root_concrete_file_whole_quoted: "file", "whole quoted";
    absent_root_concrete_file_whole_unquoted: "file", "whole unquoted";
    absent_root_concrete_file_template_quoted: "file", "template quoted";
    absent_root_concrete_file_template_unquoted: "file", "template unquoted";
    absent_root_concrete_code_whole_quoted: "code", "whole quoted";
    absent_root_concrete_code_whole_unquoted: "code", "whole unquoted";
    absent_root_concrete_code_template_quoted: "code", "template quoted";
    absent_root_concrete_code_template_unquoted: "code", "template unquoted";
    absent_root_concrete_url_whole_quoted: "url", "whole quoted";
    absent_root_concrete_url_whole_unquoted: "url", "whole unquoted";
    absent_root_concrete_url_template_quoted: "url", "template quoted";
    absent_root_concrete_url_template_unquoted: "url", "template unquoted";
}

/// R3-F2.10: genuine absence stays recoverable. With the same omitted
/// prefix, a valid data file names the existing child, which discovery
/// walks exactly as with an explicitly empty prefix; a data file that does
/// not exist is a lookup miss, passed over under every guard form.
fn assert_absent_root_genuine_absence(directive: &str, guard: &str) {
    let repo = repository(&[("child.md", COMMAND_CHILD)]);
    let server = (directive == "url").then(crate::network_approval::Responder::start);
    let child = match &server {
        Some(server) => server.url("/guarded.md"),
        None => "./child.md".to_string(),
    };
    std::fs::write(repo.path().join("ok.json"), format!("{{\"path\": \"{child}\", \"name\": \"child\"}}")).unwrap();
    let change = |options| if server.is_some() { remote(options) } else { options };
    let shapes: &[&str] = if server.is_some() {
        &["whole quoted", "whole unquoted"]
    } else {
        &["whole quoted", "whole unquoted", "template quoted", "template unquoted"]
    };
    for shape in shapes {
        let field = if shape.starts_with("whole") { "path" } else { "name + '.md'" };
        let discover = |value: &str, file: &str| {
            let target = absent_root_target(shape, &format!("load_data(prefix + '{file}').{field}"));
            let body = guard.replace("{d}", directive).replace("{t}", &target);
            discovered(&repo, &absent_root_document(value, "prefix: string | null", &body), change)
                .unwrap_or_else(|error| panic!("{value} {body}: {error}"))
        };
        let expected = discover("prefix: ''", "ok.json");
        let (approvals, edges, code) = &expected;
        assert!(!(approvals.is_empty() && edges.is_empty() && code.is_empty()), "{shape} under {guard}: {expected:?}");
        assert_eq!(discover("other: x", "ok.json"), expected, "{directive} {shape} under {guard}");
        let nothing = discover("other: x", "missing.json");
        assert_eq!(nothing, (vec![], vec![], vec![]), "{directive} {shape} under {guard}");
    }
}

/// One test per directive and guard form, so the 84 discoveries of a
/// directive spread across nextest's workers.
macro_rules! absent_root_genuine_absence_rows {
    ($($directive:ident => $($name:ident: $guard:expr),+;)+) => {
        mod absent_root_genuine_absence {
            use super::*;
            $(mod $directive {
                use super::*;
                $(#[test]
                fn $name() {
                    assert_absent_root_genuine_absence(stringify!($directive), $guard);
                })+
            })+
        }
    };
}

absent_root_genuine_absence_rows! {
    file => own_guard: OWN_GUARD, false_block: FALSE_BLOCK, false_map: FALSE_MAP, excluding_filter: EXCLUDING_FILTER,
        map_filter: MAP_FILTER, map_while: MAP_WHILE, map_until: MAP_UNTIL;
    code => own_guard: OWN_GUARD, false_block: FALSE_BLOCK, false_map: FALSE_MAP, excluding_filter: EXCLUDING_FILTER,
        map_filter: MAP_FILTER, map_while: MAP_WHILE, map_until: MAP_UNTIL;
    url => own_guard: OWN_GUARD, false_block: FALSE_BLOCK, false_map: FALSE_MAP, excluding_filter: EXCLUDING_FILTER,
        map_filter: MAP_FILTER, map_while: MAP_WHILE, map_until: MAP_UNTIL;
}
