//! Reference validation judges an inclusion's target as composition opens
//! it, never as a hyperlink. `::file`, `::code`, `prologue`, and `epilogue`
//! open one whole filename (`./side.md#side` names the file `side.md#side`),
//! and a `::toc-linking` chain keeps its selector's outcome: the selected
//! file, a required failure, or a suppressed chain that nothing validates and
//! no remote check reaches. Ordinary links keep their hyperlink rules.

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::preflight::PreflightResolvedTarget;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest};
use darkmatter::markdown::reference::file_tree::FileTree;
use darkmatter::markdown::reference::types::{
    ReferenceGraphOptions, ReferenceKind, ReferenceRecord, ReferenceSyntax, ReferenceTarget, TransclusionRefKind,
};
use darkmatter::markdown::reference::validate::{
    ReferenceIssue, ReferenceIssueCode, ReferenceValidationOptions, ReferenceValidationReport,
};
use darkmatter::markdown::Markdown;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tempfile::TempDir;

/// A temporary repository holding `side.md` with the heading `# Side`.
fn repository() -> TempDir {
    let repo = TempDir::new().unwrap();
    std::fs::create_dir_all(repo.path().join(".git")).unwrap();
    std::fs::write(repo.path().join("side.md"), "# Side\n\n## Part\n").unwrap();
    repo
}

/// A request in the repository's frozen context, so nothing scans the real
/// working tree.
fn request(root: &Path) -> ComposeRequest {
    let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
        .with_repository_root(root);
    crate::request_support::request_in(
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, "")),
        context,
    )
}

/// `doc.md` written with `content` and loaded from its file.
fn document(repo: &TempDir, content: &str) -> Markdown {
    let path = repo.path().join("doc.md");
    std::fs::write(&path, content).unwrap();
    Markdown::try_from(path.as_path()).unwrap()
}

/// A loopback HTTP server answering every request with `200 OK`, and the
/// number of requests it has answered.
fn loopback() -> (String, Arc<AtomicUsize>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
    let port = listener.local_addr().expect("address").port();
    let requests = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&requests);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(&stream);
            let mut line = String::new();
            while reader.read_line(&mut line).is_ok_and(|read| read > 2) {
                line.clear();
            }
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = (&stream).write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        }
    });
    (format!("http://127.0.0.1:{port}/guide.md"), requests)
}

/// The validation modes a check must agree in.
#[derive(Clone, Copy, Debug)]
enum Mode {
    LocalPaths,
    Fragments,
    Remote,
}

const MODES: [Mode; 3] = [Mode::LocalPaths, Mode::Fragments, Mode::Remote];

fn options(graph: ReferenceGraphOptions, mode: Mode) -> ReferenceValidationOptions {
    let mut options = ReferenceValidationOptions::with_graph(graph);
    options.validate_fragments = matches!(mode, Mode::Fragments);
    options.validate_remote = matches!(mode, Mode::Remote);
    options.remote_timeout = Duration::from_secs(2);
    options
}

type Verdict = Vec<(ReferenceIssueCode, ReferenceKind)>;

/// What every reader reported for one document in one mode.
struct Readings {
    /// Flattened records of the full graph.
    records: Vec<ReferenceRecord>,
    /// Node counts of the full and transclusion-only graphs.
    nodes: (usize, usize),
    /// `(reader, issue codes and kinds)` for fresh, prebuilt, and `md
    /// compose`'s reference check (and FileTree validation in local-path
    /// mode, its only mode).
    verdicts: Vec<(&'static str, Verdict)>,
    /// The warnings of the fresh report.
    warnings: Vec<String>,
}

fn codes(issues: &[ReferenceIssue]) -> Verdict {
    issues.iter().map(|issue| (issue.code, issue.kind)).collect()
}

/// Runs every graph and validation reader over `md` in `mode`; each must
/// build.
fn read(repo: &TempDir, md: &Markdown, shape: &str, mode: Mode) -> Readings {
    let request = request(repo.path());
    let graph_options = ReferenceGraphOptions::with_compose(&request);
    let graph = md.reference_graph(graph_options.clone()).unwrap_or_else(|e| panic!("{shape}: graph: {e}"));
    let transclusion =
        md.transclusion_graph(graph_options.clone()).unwrap_or_else(|e| panic!("{shape}: transclusion graph: {e}"));
    let records = md
        .composed_references(graph_options.clone())
        .unwrap_or_else(|e| panic!("{shape}: flattened: {e}"))
        .records;
    let fresh: ReferenceValidationReport = md
        .validate_references(options(graph_options.clone(), mode))
        .unwrap_or_else(|e| panic!("{shape}: {mode:?}: fresh: {e}"));
    let prebuilt = md
        .validate_references_with_graph(&graph, options(graph_options, mode))
        .unwrap_or_else(|e| panic!("{shape}: {mode:?}: prebuilt: {e}"));
    let check_request = request.clone().map_options(ComposeOptions::for_reference_check);
    let check = md
        .validate_references(options(ReferenceGraphOptions::with_compose(&check_request), mode))
        .unwrap_or_else(|e| panic!("{shape}: {mode:?}: reference check: {e}"));
    let mut verdicts =
        vec![("fresh", codes(&fresh.issues)), ("prebuilt", codes(&prebuilt.issues)), ("reference check", codes(&check.issues))];
    if matches!(mode, Mode::LocalPaths) {
        let mut tree = FileTree::from_markdown(md.clone(), &request).follow_transclusions().validate();
        tree.ensure_built().unwrap_or_else(|e| panic!("{shape}: file tree: {e}"));
        verdicts.push(("file tree", codes(&tree.validation_report().expect("a validating tree has a report").issues)));
    }
    Readings {
        records,
        nodes: (graph.node_count(), transclusion.node_count()),
        verdicts,
        warnings: fresh.warnings,
    }
}

/// The single inclusion record of `syntax` in `records`.
fn inclusion(records: &[ReferenceRecord], syntax: ReferenceSyntax) -> &ReferenceRecord {
    let found: Vec<_> = records
        .iter()
        .filter(|record| record.origin.syntax == syntax && record.kind == ReferenceKind::Transclusion)
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found[0]
}

fn missing_inclusion() -> Verdict {
    vec![(ReferenceIssueCode::MissingLocalTarget, ReferenceKind::Transclusion)]
}

/// R12-F1.1, .2: a `#` suffix on a file inclusion is part of its filename.
/// Composition opens `side.md#side`, which does not exist, so every reader
/// reports a missing inclusion even though `side.md` and its `# Side`
/// heading exist; the authored spelling is what the record and issue show.
/// The plain path is the passing control.
#[test]
fn a_hash_suffix_on_a_file_inclusion_is_part_of_its_filename() {
    let repo = repository();
    let request = request(repo.path());
    let cases = [
        ("::file ./side.md#side", ReferenceSyntax::DirectiveFile),
        ("::file \"./side.md#side\"", ReferenceSyntax::DirectiveFile),
        ("::code ./side.md#side", ReferenceSyntax::DirectiveCode),
        ("::code \"./side.md#side\"", ReferenceSyntax::DirectiveCode),
        ("---\nprologue: \"./side.md#side\"\n---\n", ReferenceSyntax::FrontmatterPrologue),
        ("---\nepilogue: \"./side.md#side\"\n---\n", ReferenceSyntax::FrontmatterEpilogue),
    ];
    for (inclusion_text, syntax) in cases {
        let content = if inclusion_text.starts_with("---") {
            format!("{inclusion_text}# Doc\n")
        } else {
            format!("# Doc\n\n{inclusion_text}\n")
        };
        let md = document(&repo, &content);
        assert!(md.compose_with(&request).is_err(), "{inclusion_text}: composition opens `side.md#side`");

        let local = md.transclusions_with_options(&request).unwrap();
        assert_eq!(local.len(), 1, "{inclusion_text}: {local:?}");
        assert_eq!(local[0].raw_target, "./side.md#side", "{inclusion_text}");
        assert_eq!(local[0].resolved_target, None, "{inclusion_text}: no such file");

        for mode in MODES {
            let readings = read(&repo, &md, inclusion_text, mode);
            assert_eq!(readings.nodes, (1, 1), "{inclusion_text}: no child document");
            let record = inclusion(&readings.records, syntax);
            assert_eq!(
                record.target,
                ReferenceTarget::LocalPath { raw: "./side.md#side".into() },
                "{inclusion_text}"
            );
            for (reader, issues) in &readings.verdicts {
                assert_eq!(issues, &missing_inclusion(), "{inclusion_text}: {mode:?}: {reader}");
            }
        }

        let control = document(&repo, &content.replace("./side.md#side", "./side.md"));
        control.compose_with(&request).unwrap_or_else(|e| panic!("{inclusion_text}: control compose: {e}"));
        for mode in MODES {
            for (reader, issues) in read(&repo, &control, inclusion_text, mode).verdicts {
                assert!(issues.is_empty(), "{inclusion_text}: control: {mode:?}: {reader}: {issues:?}");
            }
        }
    }
}

/// R12-F1.1 sibling: a body inclusion whose target only looks like a
/// fragment is still one filename to composition, so validation reports it
/// missing instead of checking it against the root's `# Side` heading.
#[test]
fn a_fragment_shaped_file_inclusion_names_a_local_file() {
    let repo = repository();
    for directive in ["::file \"#side\"", "::code \"#side\""] {
        let md = document(&repo, &format!("# Side\n\n{directive}\n"));
        for mode in MODES {
            for (reader, issues) in read(&repo, &md, directive, mode).verdicts {
                assert_eq!(issues, missing_inclusion(), "{directive}: {mode:?}: {reader}");
            }
        }
    }
}

/// R12-F1.3: a required `::toc-linking` target the selector rejects is a
/// required failure in every mode. The heading `# Here` in the root, the
/// heading `# Side` in `side.md`, and the loopback server's `200 OK` have no
/// bearing on it, and no request is sent. Plain `./side.md` succeeds and a
/// missing `./gone.md` is reported.
#[test]
fn a_required_toc_target_the_selector_rejects_is_a_required_failure() {
    let repo = repository();
    let request = request(repo.path());
    let (url, requests) = loopback();
    let rejected = [
        "./side.md#side".to_string(),
        "\"./side.md#side\"".to_string(),
        "\"#here\"".to_string(),
        format!("\"{url}\""),
        "\"mailto:docs@example.invalid\"".to_string(),
        "\"data:text/plain,guide\"".to_string(),
        "./gone.md".to_string(),
    ];
    for target in &rejected {
        let md = document(&repo, &format!("# Here\n\n::toc-linking {target}\n"));
        let refused = match md.compose_with(&request) {
            Err(_) => true,
            Ok((_, report)) => !report.warnings.is_empty(),
        };
        assert!(refused, "{target}: composition never passes it silently");
        for mode in MODES {
            let readings = read(&repo, &md, target, mode);
            assert_eq!(readings.nodes, (1, 1), "{target}");
            let record = inclusion(&readings.records, ReferenceSyntax::DirectiveTocLinking);
            assert!(matches!(record.target, ReferenceTarget::LocalPath { .. }), "{target}: {:?}", record.target);
            for (reader, issues) in &readings.verdicts {
                assert_eq!(issues, &missing_inclusion(), "{target}: {mode:?}: {reader}");
            }
            assert!(readings.warnings.is_empty(), "{target}: {mode:?}: {:?}", readings.warnings);
        }
    }
    assert_eq!(requests.load(Ordering::SeqCst), 0, "no request decides a TOC target");

    let control = document(&repo, "# Here\n\n::toc-linking ./side.md\n");
    for mode in MODES {
        for (reader, issues) in read(&repo, &control, "control", mode).verdicts {
            assert!(issues.is_empty(), "control: {mode:?}: {reader}: {issues:?}");
        }
    }
}

/// R12-F1.4: a chain ending in `false` (in any letter case) that finds
/// nothing is suppressed before validation reads its target kind: no issue
/// and no remote warning in any mode, and the suppressed URL never reaches
/// the remote batch. `false` alone lists no target at all.
#[test]
fn a_suppressed_toc_chain_is_never_validated_or_requested() {
    let repo = repository();
    let request = request(repo.path());
    let (url, requests) = loopback();
    for chain in [
        "\"./gone.md | false\"".to_string(),
        "\"#absent | false\"".to_string(),
        format!("\"{url} | false\""),
        format!("\"{url} | FALSE\""),
        "\"./gone.md | FALSE\"".to_string(),
        "false".to_string(),
    ] {
        let md = document(&repo, &format!("# Here\n\n::toc-linking {chain}\n"));
        let (_, report) = md.compose_with(&request).unwrap_or_else(|e| panic!("{chain}: compose: {e}"));
        assert!(report.warnings.is_empty(), "{chain}: {:?}", report.warnings);
        for mode in MODES {
            let readings = read(&repo, &md, &chain, mode);
            assert_eq!(readings.nodes, (1, 1), "{chain}");
            for (reader, issues) in &readings.verdicts {
                assert!(issues.is_empty(), "{chain}: {mode:?}: {reader}: {issues:?}");
            }
            assert!(readings.warnings.is_empty(), "{chain}: {mode:?}: {:?}", readings.warnings);
        }
    }
    assert_eq!(requests.load(Ordering::SeqCst), 0, "a suppressed chain sends no request");

    // Without `false` the same chains are required failures again.
    for chain in [format!("\"{url}\""), "\"#absent\"".to_string(), "\"./gone.md\"".to_string()] {
        let md = document(&repo, &format!("# Here\n\n::toc-linking {chain}\n"));
        for mode in MODES {
            for (reader, issues) in read(&repo, &md, &chain, mode).verdicts {
                assert_eq!(issues, missing_inclusion(), "{chain}: {mode:?}: {reader}");
            }
        }
    }
    assert_eq!(requests.load(Ordering::SeqCst), 0, "a required failure sends no request either");
}

/// R12-F1.5: a chain whose URL alternative fails over to an existing local
/// file selects the file in both graphs and every validator, sending no
/// request; the local query lists the authored alternatives unfollowed.
#[test]
fn a_toc_chain_falls_back_from_a_url_to_a_local_file() {
    let repo = repository();
    let request = request(repo.path());
    let (url, requests) = loopback();
    let md = document(&repo, &format!("# Here\n\n::toc-linking \"{url} | ./side.md | false\"\n"));
    md.compose_with(&request).unwrap_or_else(|e| panic!("compose: {e}"));
    for mode in MODES {
        let readings = read(&repo, &md, "fallback", mode);
        assert_eq!(readings.nodes, (2, 2), "{mode:?}: the local file is followed");
        let record = inclusion(&readings.records, ReferenceSyntax::DirectiveTocLinking);
        assert_eq!(record.target, ReferenceTarget::LocalPath { raw: "./side.md".into() });
        for (reader, issues) in &readings.verdicts {
            assert!(issues.is_empty(), "{mode:?}: {reader}: {issues:?}");
        }
    }
    assert_eq!(requests.load(Ordering::SeqCst), 0);

    let local = md.transclusions_with_options(&request).unwrap();
    assert_eq!(local.len(), 1);
    assert_eq!(local[0].kind, TransclusionRefKind::TocLinking);
    assert_eq!(local[0].raw_target, format!("{url} | ./side.md"));
    assert_eq!(local[0].resolved_target, None);

    let preflight = md.compose_preflight(&request).unwrap_or_else(|e| panic!("preflight: {e}"));
    let selected: Vec<_> = preflight
        .preflight_graph
        .targets
        .iter()
        .map(|target| match &target.resolved_target {
            PreflightResolvedTarget::File { path, .. } => path.file_name().map(|name| name.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect();
    assert_eq!(selected, vec![Some("side.md".to_string())], "pre-flight selects the local file");
    assert_eq!(requests.load(Ordering::SeqCst), 0);
}

/// Sibling: a `::file-links` listing is judged by composition's discovery,
/// so even a URL-shaped glob is never sent to the remote batch or reported
/// as an unverified URL.
#[test]
fn a_file_list_glob_is_never_a_remote_reference() {
    let repo = repository();
    let (url, requests) = loopback();
    let md = document(&repo, &format!("# Here\n\n::file-links \"{}*.md\"\n", url.trim_end_matches("guide.md")));
    for mode in MODES {
        let readings = read(&repo, &md, "file-links", mode);
        for (reader, issues) in &readings.verdicts {
            assert!(issues.is_empty(), "{mode:?}: {reader}: {issues:?}");
        }
        assert!(readings.warnings.is_empty(), "{mode:?}: {:?}", readings.warnings);
    }
    assert_eq!(requests.load(Ordering::SeqCst), 0);
}

/// R12-F1.6: ordinary links keep hyperlink rules (a fragment resolves
/// against headings, a path's fragment against its file's headings, a URL
/// is requested under remote validation), `::url` stays a remote reference,
/// and the links `::toc-linking` generates validate against the target's
/// raw headings.
#[test]
fn ordinary_links_and_remote_inclusions_keep_their_rules() {
    let repo = repository();
    let (url, requests) = loopback();
    let md = document(
        &repo,
        &format!("# Here\n\n[a](#here) [b](./side.md#side) [c]({url})\n\n::url {url}\n\n::toc-linking ./side.md\n"),
    );
    let url_record = |readings: &Readings| {
        inclusion(&readings.records, ReferenceSyntax::DirectiveUrl).target.clone()
    };
    for mode in MODES {
        let readings = read(&repo, &md, "links", mode);
        assert_eq!(url_record(&readings), ReferenceTarget::RemoteUrl { raw: url.clone() });
        for (reader, issues) in &readings.verdicts {
            assert!(issues.is_empty(), "{mode:?}: {reader}: {issues:?}");
        }
    }
    // The link and `::url`, once per remote-mode validator (fresh, prebuilt,
    // reference check).
    assert_eq!(requests.load(Ordering::SeqCst), 6);

    let broken = document(&repo, "# Here\n\n[a](#nowhere) [b](./side.md#nowhere)\n");
    let readings = read(&repo, &broken, "broken links", Mode::Fragments);
    for (reader, issues) in readings.verdicts {
        assert_eq!(
            issues,
            vec![
                (ReferenceIssueCode::MissingFragmentTarget, ReferenceKind::Hyperlink),
                (ReferenceIssueCode::MissingFragmentTarget, ReferenceKind::Hyperlink),
            ],
            "{reader}"
        );
    }

    // A quoted remote `::file` keeps its existing remote reference.
    let remote_file = document(&repo, &format!("# Here\n\n::file \"{url}\"\n"));
    let readings = read(&repo, &remote_file, "remote ::file", Mode::LocalPaths);
    assert_eq!(
        inclusion(&readings.records, ReferenceSyntax::DirectiveFile).target,
        ReferenceTarget::RemoteUrl { raw: url.clone() }
    );
}

/// A link or image target that is no file reference (`@`, also with a
/// fragment, and in a `prologue`'s inline text) is a located
/// `InvalidReference` error issue in every validator, never a hard error, and
/// projects to `dm.reference.failure` at its authored line and column with
/// its `invalid-reference` class. An existing file is valid and a missing one
/// stays `MissingLocalTarget`.
#[test]
fn an_invalid_link_target_is_a_located_issue_in_every_validator() {
    use darkmatter::markdown::compose::report_diagnostics::reference_issue_diagnostic;
    let repo = repository();
    let md = document(
        &repo,
        "---\nprologue: \"See [p](@) inline\"\n---\n# Doc\n\n[x](@) [f](@#part)\n\n![y](@)\n\n[ok](./side.md) [gone](./gone.md)\n",
    );
    let invalid = |kind| (ReferenceIssueCode::InvalidReference, kind);
    let expected = vec![
        invalid(ReferenceKind::Hyperlink),
        invalid(ReferenceKind::Hyperlink),
        invalid(ReferenceKind::Hyperlink),
        invalid(ReferenceKind::Image),
        (ReferenceIssueCode::MissingLocalTarget, ReferenceKind::Hyperlink),
    ];
    for mode in MODES {
        for (reader, issues) in read(&repo, &md, "invalid links", mode).verdicts {
            assert_eq!(issues, expected, "{mode:?}: {reader}");
        }
    }

    let request = request(repo.path());
    let report = md
        .validate_references(options(ReferenceGraphOptions::with_compose(&request), Mode::LocalPaths))
        .expect("an invalid link target is an issue, not an error");
    assert!(!report.is_valid());
    let located: Vec<_> = report
        .issues
        .iter()
        .map(|issue| {
            let record = reference_issue_diagnostic(issue);
            let source = record.source.expect("an issue names its document");
            let details = record.reference_details.expect("a reference record");
            (record.code, source.line, source.column, details.failure)
        })
        .collect();
    let failure = |line, column| {
        ("dm.reference.failure".to_string(), Some(line), Some(column), Some("invalid-reference".to_string()))
    };
    assert_eq!(
        located,
        vec![
            failure(2, 11),
            failure(6, 1),
            failure(6, 8),
            failure(8, 1),
            ("dm.reference.missing_hyperlink".to_string(), Some(10), Some(17), Some("no-match".to_string())),
        ]
    );
}

/// Resolved reference analysis reaches a body inclusion (`::file`, `::code`,
/// `::url`) as composition does: through every guard around it, its own
/// `when=` before its target. An inactive inclusion records no reference and
/// fails nothing, and its target expression is never evaluated, so a URL it
/// reads is never requested. A reached target records its evaluated value,
/// and a failing guard or target keeps the error composition reports, at the
/// same authored place. The reference check `md compose` runs first leaves a
/// verdict that depends on execution to composition.
///
/// Boundary: the library's resolved readers (`Markdown::reference_graph`,
/// `composed_references`, `transclusion_graph`, `validate_references`) over
/// real temporary files, each anchored in its own directory; URL reads go to
/// a loopback responder that counts them. No shell command runs.
mod guarded_targets {
    use std::path::{Path, PathBuf};

    use biscuit_file::FileResolutionContext;
    use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
    use darkmatter::markdown::compose::shell_expansion::ShellExpansionOptions;
    use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, RequestSnapshot};
    use darkmatter::markdown::reference::types::{ReferenceGraphOptions, ReferenceKind};
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
    use darkmatter::markdown::{Markdown, MarkdownError};
    use tempfile::TempDir;

    use crate::network_approval::Responder;

    /// A repository with `files` written into it.
    fn repository(files: &[(&str, &str)]) -> TempDir {
        let repo = TempDir::new().unwrap();
        std::fs::create_dir_all(repo.path().join(".git")).unwrap();
        for (name, content) in files {
            std::fs::write(repo.path().join(name), content).unwrap();
        }
        repo
    }

    /// A request in the repository's frozen context, so nothing scans the real
    /// working tree.
    fn request(root: &Path) -> ComposeRequest {
        let home = root.join(".home");
        std::fs::create_dir_all(&home).unwrap();
        let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
            .with_repository_root(root);
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
            .with_config_snapshot(crate::request_support::shell_config(&home, &[]))
            .with_shell_working_directory(root)
            .with_shell(ShellExpansionOptions::default());
        crate::request_support::request_in(options, context)
    }

    /// `content` written as `doc.md` in `root` and loaded from its file.
    fn document(root: &Path, content: &str) -> (PathBuf, Markdown) {
        let path = root.join("doc.md");
        std::fs::write(&path, content).unwrap();
        let markdown = Markdown::try_from(path.as_path()).unwrap();
        (path, markdown)
    }

    /// The reference check `md compose` runs before composing.
    fn reference_check(request: &ComposeRequest) -> ComposeRequest {
        request.clone().map_options(ComposeOptions::for_reference_check)
    }

    /// The inclusion targets `md`'s flattened graph records, in order.
    fn inclusion_targets(md: &Markdown, request: &ComposeRequest) -> Result<Vec<String>, MarkdownError> {
        let records = md.composed_references(ReferenceGraphOptions::with_compose(request))?.records;
        Ok(records
            .iter()
            .filter(|record| record.kind == ReferenceKind::Transclusion)
            .map(|record| record.target.raw().unwrap_or_default().to_string())
            .collect())
    }

    /// The issue messages validation reports for `md`.
    fn issues(md: &Markdown, request: &ComposeRequest) -> Result<Vec<String>, MarkdownError> {
        let report = md.validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(request)))?;
        Ok(report.issues.iter().map(|issue| format!("{:?}: {}", issue.code, issue.message)).collect())
    }

    /// The file, line, and column of the one diagnostic `error` reports.
    fn location(error: &MarkdownError) -> (Option<PathBuf>, Option<usize>, Option<usize>) {
        let [record] = error_diagnostics(error).try_into().unwrap_or_else(|records: Vec<_>| panic!("one record: {records:?}"));
        let source = record.source.unwrap_or_else(|| panic!("a located failure: {error}"));
        (source.file, source.line, source.column)
    }

    /// Graph and validation keep the active sibling and omit every inactive
    /// target, top-level and in the copies of a `::map` and a `::filter`; an
    /// inactive `::url` and an inactive target that would name a missing file
    /// leave no reference and no issue.
    #[test]
    fn keep_the_active_sibling_and_omit_inactive_targets() {
        let repo = repository(&[("a.md", "A\n")]);
        let (_, md) = document(
            repo.path(),
            "---\n$schema:\n  names: string[](required)\nnames: [a.md, missing-map.md]\nactive: ./a.md\ngone: ./missing-own.md\n---\n\
             Before.\n\n\
             ::file \"{{ active }}\" when=\"true\"\n\
             ::file \"{{ gone }}\" when=\"false\"\n\
             ::code \"{{ gone }}\" when=\"false\"\n\
             ::url \"{{ gone }}\" when=\"false\"\n\
             ::block when=\"false\"\n::file \"{{ gone }}\"\n::end-block\n\
             ::map names\n::file \"{{ i }}\" when=\"i == 'a.md'\"\n::end-map\n\
             ::filter names \"n => n == 'a.md'\"\n::file \"{{ n }}\"\n::end-filter\n\n\
             After.\n",
        );
        let request = request(repo.path());

        for (reader, request) in [("explicit", request.clone()), ("reference check", reference_check(&request))] {
            let targets = inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{reader}: {error}"));
            assert_eq!(targets, ["./a.md", "a.md", "a.md"], "{reader}");
            let graph = md.transclusion_graph(ReferenceGraphOptions::with_compose(&request)).unwrap();
            assert_eq!(graph.root().child_insertions.len(), 3, "{reader}");
            assert_eq!(issues(&md, &request).unwrap_or_else(|error| panic!("{reader}: {error}")), Vec::<String>::new(), "{reader}");
        }
    }

    /// An unquoted target is one template through its `{{ … }}` segments,
    /// leading or mid-token, up to the next whitespace outside one: inactive, its expression is never evaluated and
    /// nothing is recorded or reported; active, its rendered value, suffix
    /// and space kept, is the one recorded target.
    #[test]
    fn an_unquoted_mixed_target_is_one_guarded_reference() {
        let repo = repository(&[]);
        std::fs::create_dir_all(repo.path().join("my notes")).unwrap();
        std::fs::write(repo.path().join("my notes/log.md"), "LOG\n").unwrap();
        let request = request(repo.path());
        for (frontmatter, body, expected) in [
            ("dir: null", "::file {{ dir }}/notes.md when=\"dir\"", Vec::<&str>::new()),
            ("dir: null", "::file {{ load_data('missing.json').path }}/notes.md when=\"false\"", Vec::new()),
            ("dir: my notes", "::file {{ dir }}/log.md when=\"dir\"", vec!["my notes/log.md"]),
            ("dir: null", "::file ./notes/{{ dir }}.md when=\"dir\"", Vec::new()),
            ("dir: null", "::file ./x-{{ load_data('missing.json').path }}.md when=\"false\"", Vec::new()),
            ("dir: my notes", "::file ./{{ dir }}/log.md when=\"dir\"", vec!["./my notes/log.md"]),
            ("dir: my notes", "::file ./{{ dir }}/log.md", vec!["./my notes/log.md"]),
        ] {
            let (_, md) = document(repo.path(), &format!("---\n{frontmatter}\n---\nBefore.\n\n{body}\n\nAfter.\n"));
            for (reader, request) in [("explicit", request.clone()), ("reference check", reference_check(&request))] {
                let cell = format!("{body} ({frontmatter}), {reader}");
                assert_eq!(inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}")), expected, "{cell}");
                assert_eq!(issues(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}")), Vec::<String>::new(), "{cell}");
            }
        }
    }

    /// A whole-expression target that is null records nothing and fails
    /// nothing, whether the guard around it is false (the optional-file idiom)
    /// or true; with a value, both inclusions are recorded.
    #[test]
    fn a_null_target_records_nothing_under_either_guard() {
        let repo = repository(&[("a.md", "A\n")]);
        let body = "Before.\n\n::file \"{{focus}}\" when=\"focus && file_exists(focus)\"\n::file \"{{ focus }}\" when=\"true\"\n\nAfter.\n";
        let request = request(repo.path());
        for (focus, expected) in [("null", Vec::<&str>::new()), ("./a.md", vec!["./a.md", "./a.md"])] {
            let (_, md) = document(repo.path(), &format!("---\nfocus: {focus}\n---\n{body}"));
            for (reader, request) in [("explicit", request.clone()), ("reference check", reference_check(&request))] {
                let cell = format!("focus: {focus}, {reader}");
                assert_eq!(inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}")), expected, "{cell}");
                assert_eq!(issues(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}")), Vec::<String>::new(), "{cell}");
            }
        }
    }

    /// A guard that fails, or a reached target that fails, is an error of
    /// explicit validation and of the graph, at the place composition reports
    /// it. The reference check ahead of composition leaves both to it and
    /// records nothing.
    #[test]
    fn keep_a_located_guard_or_target_failure() {
        let repo = repository(&[("a.md", "A\n")]);
        let request = request(repo.path());
        // Each fails only when evaluated: no passive check rejects it first.
        for directive in [
            "::file \"{{ missing }}\" when=\"load_data('./absent.json')\"",
            "::file \"{{ load_data('./absent.json') }}\" when=\"true\"",
        ] {
            let (path, md) = document(repo.path(), &format!("Before.\n\n{directive}\n\nAfter.\n"));
            let composed = md.compose_with(&request).expect_err("composition fails");
            let expected = location(&composed);
            // The root keeps the spelling it was opened with (`/var/…` on macOS).
            let canonical = |path: &Path| biscuit_file::canonicalize_simplified(path).unwrap();
            assert_eq!(expected.0.as_deref().map(canonical), Some(canonical(&path)), "{directive}");
            assert_eq!(expected.1, Some(3), "{directive}");

            let graph = md.reference_graph(ReferenceGraphOptions::with_compose(&request)).expect_err("the graph fails");
            assert_eq!(location(&graph), expected, "{directive}: graph");
            let validation = issues(&md, &request).expect_err("validation fails");
            assert_eq!(location(&validation), expected, "{directive}: validation");

            let check = reference_check(&request);
            assert_eq!(inclusion_targets(&md, &check).unwrap_or_else(|error| panic!("{directive}: {error}")), Vec::<String>::new());
            assert_eq!(issues(&md, &check).unwrap_or_else(|error| panic!("{directive}: {error}")), Vec::<String>::new());
        }
    }

    /// The reference check leaves out an inclusion whose guard or target reads a
    /// command's output, which exists only once the document runs: a region it
    /// cannot decide, an own guard, and a target. Nothing is recorded, and the
    /// missing files they name are not reported.
    #[test]
    fn leave_an_execution_dependent_inclusion_to_composition() {
        let repo = repository(&[]);
        let (_, md) = document(
            repo.path(),
            "---\n$schema:\n  names: string[](required)\nnames: [a.md]\ndraft: $(echo false)\n---\n\
             Before.\n\n\
             ::block when=\"draft\"\n::file ./missing-block.md\n::end-block\n\
             ::map names when=\"draft\"\n::file ./missing-map.md\n::end-map\n\
             ::file ./missing-own.md when=\"draft\"\n\
             ::file \"./{{ draft }}.md\" when=\"true\"\n\n\
             After.\n",
        );
        let check = reference_check(&request(repo.path()));
        assert_eq!(inclusion_targets(&md, &check).unwrap(), Vec::<String>::new());
        assert_eq!(issues(&md, &check).unwrap(), Vec::<String>::new());
    }

    /// A guard reading a command's output, in the reference check `md compose`
    /// runs first: a collection's selection (a `::filter` predicate, `filter=`,
    /// `while=`, `until=`) is a guard like `when=`. The check never judges it
    /// against the command's text, so a copy only the run can select or omit
    /// records nothing and reports nothing; composition, which runs the
    /// command, decides. `flag.toml` sets `flags.value` to `off`.
    ///
    /// Boundary: the public reference validator and graph under
    /// `ComposeOptions::for_reference_check`, and `Markdown::compose_with` as
    /// the control, over real temporary files; the command is `git config`,
    /// allowed by `prefix git` in the fixture user's `permissions.shell-commands`.
    mod pending_selections {
        use super::*;

        const FRONTMATTER: &str = "---\nflag: $(git config --file flag.toml flags.value)\nnames: [a]\n$schema:\n  flag: string\n  names: string[](required)\n---\n";

        /// A request whose user allows `git config`, launched in `root`.
        fn shell_request(root: &Path) -> ComposeRequest {
            let home = root.join(".home");
            std::fs::create_dir_all(&home).unwrap();
            let context = FileResolutionContext::from_snapshot(root, None, std::collections::HashMap::new())
                .with_repository_root(root);
            let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
                .with_config_snapshot(crate::request_support::shell_config(&home, &["prefix git"]))
                .with_shell_working_directory(root);
            crate::request_support::request_in(options, context)
        }

        /// `md` composed after the approval walk, as `md compose` runs them.
        fn compose(md: &Markdown, request: &ComposeRequest) -> Result<(Markdown, darkmatter::markdown::compose::ComposeReport), MarkdownError> {
            md.compose_preflight(request).and_then(|_| md.compose_with(request))
        }

        /// The document `Intro`, `region`, `Outro` beside `flag.toml`.
        fn fixture(region: &str) -> (TempDir, Markdown) {
            let repo = repository(&[("flag.toml", "[flags]\nvalue = off\n")]);
            let (_, md) = document(repo.path(), &format!("{FRONTMATTER}Intro\n\n{region}\nOutro\n"));
            (repo, md)
        }

        /// The reference check records and reports nothing for `region`, and
        /// composition, which runs the command, omits the copy cleanly.
        fn deferred(region: &str) {
            let (repo, md) = fixture(region);
            let request = shell_request(repo.path());
            let check = reference_check(&request);
            assert_eq!(inclusion_targets(&md, &check).unwrap_or_else(|error| panic!("{region}: {error}")), Vec::<String>::new(), "{region}");
            assert_eq!(issues(&md, &check).unwrap_or_else(|error| panic!("{region}: {error}")), Vec::<String>::new(), "{region}");

            let (composed, report) = compose(&md, &request).unwrap_or_else(|error| panic!("{region}: {error}"));
            let words: Vec<_> = composed.content().split_whitespace().collect();
            assert_eq!(words, ["Intro", "Outro"], "{region}");
            assert!(report.warnings.is_empty(), "{region}: {:?}", report.warnings);
        }

        macro_rules! deferred_rows {
            ($($name:ident: $region:expr;)+) => {
                $(
                    #[test]
                    fn $name() {
                        deferred($region);
                    }
                )+
            };
        }

        deferred_rows! {
            // R1-F1.1–F1.8: each selection form, before each local consumer.
            a_filter_predicate_defers_a_file: "::filter names \"n => flag != 'off'\"\n::file ./absent.md\n::end-filter\n";
            a_filter_predicate_defers_a_code: "::filter names \"n => flag != 'off'\"\n::code ./absent.rs\n::end-filter\n";
            a_map_filter_defers_a_file: "::map names filter=\"n => flag != 'off'\"\n::file ./absent.md\n::end-map\n";
            a_map_filter_defers_a_code: "::map names filter=\"n => flag != 'off'\"\n::code ./absent.rs\n::end-map\n";
            a_map_while_defers_a_file: "::map names while=\"n => flag != 'off'\"\n::file ./absent.md\n::end-map\n";
            a_map_while_defers_a_code: "::map names while=\"n => flag != 'off'\"\n::code ./absent.rs\n::end-map\n";
            a_map_until_defers_a_file: "::map names until=\"n => flag == 'off'\"\n::file ./absent.md\n::end-map\n";
            a_map_until_defers_a_code: "::map names until=\"n => flag == 'off'\"\n::code ./absent.rs\n::end-map\n";
            // R1-F1.9–F1.11 controls: a `when=` reading the same value.
            an_own_when_defers_a_file: "::file ./absent.md when=\"flag != 'off'\"\n";
            an_own_when_defers_a_code: "::code ./absent.rs when=\"flag != 'off'\"\n";
            a_block_when_defers_a_file: "::block when=\"flag != 'off'\"\n::file ./absent.md\n::end-block\n";
            a_block_when_defers_a_code: "::block when=\"flag != 'off'\"\n::code ./absent.rs\n::end-block\n";
            a_map_when_defers_a_file: "::map names when=\"flag != 'off'\"\n::file ./absent.md\n::end-map\n";
            a_filter_when_defers_a_code: "::filter names \"n => true\" when=\"flag != 'off'\"\n::code ./absent.rs\n::end-filter\n";
            // R1-F1.18: a guard written with escaped quotes is read decoded.
            an_escaped_own_when_defers_a_file: concat!(r#"::file ./absent.md when="flag != \"off\"""#, "\n");
            an_escaped_block_when_defers_a_file: concat!(r#"::block when="flag != \"off\"""#, "\n::file ./absent.md\n::end-block\n");
            an_escaped_filter_predicate_defers_a_file: concat!(r#"::filter names "n => flag != \"off\"""#, "\n::file ./absent.md\n::end-filter\n");
            an_escaped_map_until_defers_a_file: concat!(r#"::map names until="n => flag == \"off\"""#, "\n::file ./absent.md\n::end-map\n");
        }

        /// A selection reading only its item is no pending guard: the check
        /// still reports the missing file its kept copy names.
        #[test]
        fn a_selection_reading_only_its_item_keeps_the_missing_file() {
            let (repo, md) = fixture("::filter names \"n => n == 'a'\"\n::file ./absent.md\n::end-filter\n");
            let check = reference_check(&shell_request(repo.path()));
            assert_eq!(inclusion_targets(&md, &check).unwrap(), ["./absent.md"]);
            assert_eq!(issues(&md, &check).unwrap().len(), 1);
        }

        /// R1-F1.13: a `::url` under a pending selection is neither recorded,
        /// reported, nor requested.
        #[test]
        fn a_pending_selection_defers_a_url() {
            let server = Responder::start();
            let repo = repository(&[("flag.toml", "[flags]\nvalue = off\n")]);
            let home = repo.path().join(".home");
            std::fs::create_dir_all(&home).unwrap();
            std::fs::write(home.join(".darkmatter.yaml"), "permissions:\n  network: allow\n").unwrap();
            let (path, md) = document(
                repo.path(),
                &format!("{FRONTMATTER}Intro\n\n::filter names \"n => flag != 'off'\"\n::url {}\n::end-filter\n\nOutro\n", server.url("/child.md")),
            );
            let snapshot = RequestSnapshot::new(repo.path()).with_home(Some(home));
            let options = ComposeOptions::new()
                .with_source_file(&path)
                .with_allow_remote_transclusion(true)
                .with_cache_root(repo.path().join("cache"));
            let check = reference_check(&ComposeRequest::prepare(options, &snapshot).expect("a request"));
            assert_eq!(inclusion_targets(&md, &check).unwrap(), Vec::<String>::new());
            assert_eq!(issues(&md, &check).unwrap(), Vec::<String>::new());
            assert_eq!(server.requests(), 0);
        }

        /// R1-F1.14: a selection that is false on the command's text drops the
        /// copy from the check, which therefore reports nothing; composition
        /// keeps the copy and reports the missing file itself.
        #[test]
        fn a_selection_false_on_the_command_text_leaves_the_miss_to_composition() {
            let region = "::filter names \"n => flag == 'off'\"\n::file ./absent.md\n::end-filter\n";
            let (repo, md) = fixture(region);
            let request = shell_request(repo.path());
            let check = reference_check(&request);
            assert_eq!(inclusion_targets(&md, &check).unwrap(), Vec::<String>::new());
            assert_eq!(issues(&md, &check).unwrap(), Vec::<String>::new());
            let error = compose(&md, &request).expect_err("the selected copy names a missing file");
            let [record] = error_diagnostics(&error).try_into().unwrap_or_else(|records: Vec<_>| panic!("one record: {records:?}"));
            assert_eq!(record.user_event().unwrap().facts().classification.as_str(), "transclude/missing-file", "{record:?}");
        }

        /// R1-F1.15: a collection whose source is a command's output has no
        /// copies the check can know; it is left as written, its inclusions
        /// unread, and composition, which runs the command, gives the verdict.
        #[test]
        fn a_pending_source_leaves_its_copies_to_composition() {
            let repo = repository(&[("flag.toml", "[flags]\nvalue = off\n")]);
            let (_, md) = document(
                repo.path(),
                "---\nnames: $(git config --file flag.toml flags.value)\n$schema:\n  names: string[](required)\n---\nIntro\n\n::map names\n::file ./absent.md\n::end-map\n\nOutro\n",
            );
            let request = shell_request(repo.path());
            let check = reference_check(&request);
            assert_eq!(inclusion_targets(&md, &check).unwrap(), Vec::<String>::new());
            assert_eq!(issues(&md, &check).unwrap(), Vec::<String>::new());
            // Composition refuses a repeated inclusion shaped by a command.
            let error = compose(&md, &request).expect_err("composition owns the verdict");
            assert!(
                matches!(&error, MarkdownError::ShellExpansion(inner) if matches!(**inner, darkmatter::markdown::compose::shell_expansion::ShellExpansionError::DynamicCommandShape { .. })),
                "{error:?}"
            );
        }
    }

    /// An inactive target expression that reads a URL is never evaluated by
    /// the graph, explicit validation, or the reference check, top-level or in a
    /// `::map` copy, and an inactive remote inclusion is never requested. With
    /// the guard true, the graph evaluates the target and records its value.
    #[test]
    fn never_read_a_url_for_an_inactive_target() {
        for guard in ["false", "true"] {
            let server = Responder::start();
            let dir = TempDir::new().unwrap();
            let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
            std::fs::create_dir_all(root.join("home")).unwrap();
            std::fs::create_dir_all(root.join("work")).unwrap();
            std::fs::write(root.join("home/.darkmatter.yaml"), "permissions:\n  network: allow\n").unwrap();
            std::fs::write(root.join("work/local.md"), "Local child.\n").unwrap();
            let target = format!("\"{{{{ frontmatter('{}', 'path') }}}}\"", server.url("/target.md"));
            let (path, md) = document(
                &root.join("work"),
                &format!(
                    "---\n$schema:\n  names: string[](required)\nnames: [one, two]\n---\nBefore.\n\n\
                     ::file {target} when=\"{guard}\"\n\
                     ::map names\n::file {target} when=\"{guard} && i == 'one'\"\n::end-map\n\
                     ::file {child} when=\"{guard}\"\n\n\
                     After.\n",
                    child = server.url("/child.md"),
                ),
            );
            let snapshot = RequestSnapshot::new(root.join("work")).with_home(Some(root.join("home")));
            let options = ComposeOptions::new()
                .with_source_file(&path)
                .with_allow_remote_transclusion(true)
                .with_cache_root(root.join("cache"));
            let request = ComposeRequest::prepare(options, &snapshot).expect("a request");

            if guard == "false" {
                for (reader, request) in [("explicit", request.clone()), ("reference check", reference_check(&request))] {
                    assert_eq!(inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{reader}: {error}")), Vec::<String>::new());
                    assert_eq!(issues(&md, &request).unwrap_or_else(|error| panic!("{reader}: {error}")), Vec::<String>::new());
                }
                assert_eq!(server.requests(), 0);
            } else {
                let targets = inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{error}"));
                assert_eq!(targets, ["./local.md", "./local.md", server.url("/child.md").as_str()]);
                assert!(server.requests() >= 1, "the reached target is evaluated");
            }
        }
    }

    /// A quoted template whose value holds the token's own quote followed by
    /// a space (`'./{{ name }}.md'` with `authors' notes`) is one reference,
    /// unguarded or reached under a guard: the graph records the complete
    /// rendered target and validation reports no issue, explicitly and in
    /// the reference check.
    #[test]
    fn a_quoted_template_whose_value_holds_its_quote_is_one_reference() {
        // Native Windows refuses `"` in a file name; the URL rows carry it.
        let names: &[(&str, &str)] =
            if cfg!(windows) { &[("'", "authors' notes")] } else { &[("'", "authors' notes"), ("\"", "the \"final\" report")] };
        let server = Responder::start();
        for (quote, name) in names {
            let repo = repository(&[(&format!("{name}.md"), "CHILD\n")]);
            let request = request(repo.path());
            let remote = request.clone().map_options(|options| options.with_allow_remote_transclusion(true).with_allowed_host("127.0.0.1"));
            let base = server.url("/child.md#");
            for (directive, template, expected, request) in [
                ("file", "./{{ name }}.md".to_string(), format!("./{name}.md"), &request),
                ("code", "./{{ name }}.md".to_string(), format!("./{name}.md"), &request),
                ("url", format!("{base}{{{{ name }}}}"), format!("{base}{name}"), &remote),
            ] {
                if cfg!(windows) && directive != "url" && *quote == "\"" {
                    continue;
                }
                for guard in ["", " when=\"true\""] {
                    let line = format!("::{directive} {quote}{template}{quote}{guard}");
                    let (_, md) = document(
                        repo.path(),
                        &format!("---\nname: {}\n---\nBefore.\n\n{line}\n\nAfter.\n", serde_json::to_string(name).unwrap()),
                    );
                    for (reader, request) in [("explicit", request.clone()), ("reference check", reference_check(request))] {
                        let cell = format!("{line}, {reader}");
                        let targets = inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}"));
                        assert_eq!(targets, [expected.as_str()], "{cell}");
                        assert_eq!(issues(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}")), Vec::<String>::new(), "{cell}");
                    }
                }
            }
        }
    }

    /// A reached copy of a guarded template whose segment is empty, repeated
    /// by a `::map` and a `::filter`, is the concrete existing target for all
    /// three directives, quoted or not: recorded once per copy and accepted
    /// with no issue, by explicit validation and by the reference check.
    #[test]
    fn a_reached_template_with_an_empty_segment_is_its_concrete_target() {
        let repo = repository(&[("child.md", "CHILD\n")]);
        let server = Responder::start();
        let request = request(repo.path());
        let remote = request.clone().map_options(|options| options.with_allow_remote_transclusion(true).with_allowed_host("127.0.0.1"));
        let url = format!("{}/child{{{{ suffix }}}}.md", server.url(""));
        for (directive, template, expected, request) in [
            ("file", "./child{{ suffix }}.md".to_string(), "./child.md".to_string(), &request),
            ("code", "./child{{ suffix }}.md".to_string(), "./child.md".to_string(), &request),
            ("url", url, server.url("/child.md"), &remote),
        ] {
            for quote in ["\"", ""] {
                let (_, md) = document(
                    repo.path(),
                    &format!(
                        "---\nsuffix: \"\"\nnames: [a]\n$schema:\n  suffix: string\n  names: string[](required)\n---\nBefore.\n\n\
                         ::map names\n::{directive} {quote}{template}{quote} when=\"true\"\n::end-map\n\
                         ::filter names \"n => true\"\n::{directive} {quote}{template}{quote}\n::end-filter\n\nAfter.\n"
                    ),
                );
                for (reader, request) in [("explicit", request.clone()), ("reference check", reference_check(request))] {
                    let cell = format!("::{directive} {quote}{template}{quote}, {reader}");
                    let targets = inclusion_targets(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}"));
                    assert_eq!(targets, [expected.as_str(), expected.as_str()], "{cell}");
                    assert_eq!(issues(&md, &request).unwrap_or_else(|error| panic!("{cell}: {error}")), Vec::<String>::new(), "{cell}");
                }
            }
        }
    }
}
