//! An inclusion whose directive parses but whose target fails (an
//! incomplete `@`, a missing file, an unparsable URL) names where it was
//! written: the directive's opener for a body `::file`, `::code`, or `::url`,
//! and the key or list entry for a `prologue` or `epilogue` value, in the
//! file that wrote it, a nested child included. Every reader that refuses the
//! target (composition, the pre-flight walk, both graph modes, the local
//! query, flattened references, and validation) keeps the typed code and
//! publishes that file and line in its diagnostic's `source`; a reader that
//! only lists the target (a graph built without validation listing a
//! `::code` or `::url` target, the raw query listing a URL) still succeeds.

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, reference_issue_diagnostic, warning_diagnostic};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest};
use darkmatter::markdown::reference::types::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
use darkmatter::markdown::{Markdown, MarkdownError};
use std::path::Path;
use tempfile::TempDir;

const REFERENCE_FAILURE: &str = "dm.reference.failure";
const MISSING_TRANSCLUSION: &str = "dm.reference.missing_transclusion";

#[cfg(unix)]
#[test]
fn a_symlinked_repository_reports_a_failed_inclusion_once() {
    use darkmatter::findings::{FindingSink, Subject};
    use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, reference_issue_diagnostics};

    let repo = repository();
    document(&repo, "doc.md", "::file ./gone.md\n");
    let launch = TempDir::new().unwrap();
    let alias = launch.path().join("workspace");
    std::os::unix::fs::symlink(repo.path(), &alias).unwrap();
    let root = Markdown::try_from(alias.join("doc.md").as_path()).unwrap();
    let request = request(&alias);
    let check = request.clone().map_options(ComposeOptions::for_reference_check);
    let checked = root.validate_references(ReferenceValidationOptions::with_graph(
        ReferenceGraphOptions::with_compose(&check),
    )).unwrap();
    let failure = root.compose_with(&request).expect_err("the missing file fails the run");

    let [issue] = reference_issue_diagnostics(&checked.issues).try_into().unwrap();
    let [failed] = error_diagnostics(&failure).try_into().unwrap();
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    let id = sink.push(subject, issue);
    assert_eq!(sink.push(subject, failed), id);
    assert_eq!(sink.finish().diagnostics().len(), 1);
}

#[cfg(unix)]
#[test]
fn a_symlinked_repository_keeps_one_finding_per_inclusion_occurrence() {
    use darkmatter::findings::{FindingSink, Subject};
    use darkmatter::markdown::compose::report_diagnostics::{reference_issue_diagnostics, warning_diagnostics};

    let repo = repository();
    document(&repo, "child.md", "::file ./gone.md\n");
    document(&repo, "doc.md", "::file ./child.md\n\n::file ./child.md\n");
    let launch = TempDir::new().unwrap();
    let alias = launch.path().join("workspace");
    std::os::unix::fs::symlink(repo.path(), &alias).unwrap();
    let root = Markdown::try_from(alias.join("doc.md").as_path()).unwrap();
    let request = request(&alias).map_options(|options| options.with_allow_missing_transclusions(true));
    let check = request.clone().map_options(ComposeOptions::for_reference_check);
    let checked = root.validate_references(ReferenceValidationOptions::with_graph(
        ReferenceGraphOptions::with_compose(&check),
    )).unwrap();
    let (_, report) = root.compose_with(&request).unwrap();

    let [first, second] = reference_issue_diagnostics(&checked.issues).try_into().unwrap();
    let warnings = report.warnings.iter().filter(|warning| warning.is_recovered_inclusion());
    let [first_warning, second_warning] = warning_diagnostics(warnings).try_into().unwrap();
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    let first_id = sink.push(subject, first);
    let second_id = sink.push(subject, second);
    assert_ne!(first_id, second_id);
    assert_eq!(sink.push(subject, first_warning), first_id);
    assert_eq!(sink.push(subject, second_warning), second_id);
    assert_eq!(sink.finish().diagnostics().len(), 2);
}

#[test]
fn child_recoveries_keep_distinct_parent_sites_on_cache_reuse() {
    use darkmatter::markdown::compose::CacheAccessMode;
    use darkmatter::markdown::compose::report_diagnostics::{reference_issue_diagnostics, warning_diagnostics};

    let repo = repository();
    document(&repo, "child.md", "::file ./gone.md\n");
    let text = "---\nprologue: [./child.md, ./child.md]\n---\nVisible.\n";
    let root = document(&repo, "doc.md", text);
    for mode in [CacheAccessMode::Off, CacheAccessMode::ReadWrite] {
        let request = request(repo.path()).map_options(|options| {
            options.with_cache_access_mode(mode).with_allow_missing_transclusions(true)
        });
        let check = request.clone().map_options(ComposeOptions::for_reference_check);
        let checked = root.validate_references(ReferenceValidationOptions::with_graph(
            ReferenceGraphOptions::with_compose(&check)
        )).unwrap();
        let [first, second] = checked.issues.as_slice() else { panic!("{checked:#?}") };
        assert_eq!(first.included_via[0].authored_offset, text.find("./child.md"));
        assert_eq!(second.included_via[0].authored_offset, text.rfind("./child.md"));
        assert!(checked.issues.iter().all(|issue| issue.reference_display == "./gone.md"));
        let (composed, report) = root.compose_with(&request).unwrap();
        assert!(composed.content().contains("Visible."));
        assert_eq!(report.cache_stats.unwrap().hits > 0, matches!(mode, CacheAccessMode::ReadWrite), "{mode:?}");
        let warnings: Vec<_> = report.warnings.iter().filter(|warning| warning.recovered_reference() == Some("./gone.md")).collect();
        assert_eq!(warnings.len(), 2, "{mode:?}");
        // Each recovery is the reference check's row for its own occurrence.
        let rows = reference_issue_diagnostics(&checked.issues);
        let recovered = warning_diagnostics(warnings);
        for (index, warning) in recovered.iter().enumerate() {
            let key = warning.identity.key().expect("a recovered inclusion is identified");
            assert_eq!(rows[index].identity.key(), Some(key), "{mode:?}, occurrence {index}");
            assert_ne!(rows[1 - index].identity.key(), Some(key), "{mode:?}, occurrence {index}");
        }
    }
    document(&repo, "gone.md", "Nested excerpt.\n");
    for mode in [CacheAccessMode::Off, CacheAccessMode::ReadWrite] {
        let request = request(repo.path()).map_options(|options| options.with_cache_access_mode(mode));
        let (composed, report) = root.compose_with(&request).unwrap();
        assert_eq!(composed.content().matches("Nested excerpt.").count(), 2, "{mode:?}");
        assert!(report.warnings.iter().all(|warning| !warning.is_recovered_inclusion()), "{mode:?}");
        assert_eq!(report.cache_stats.unwrap().hits > 0, matches!(mode, CacheAccessMode::ReadWrite), "{mode:?}");
    }
}

/// Every construct's recovered occurrences, met by both the reference check
/// and composition, are as many findings as occurrences, each under its own
/// identity, and each recovery is the check's row for its occurrence.
#[test]
fn each_occurrence_is_one_identified_finding_across_check_and_composition() {
    use darkmatter::findings::{FindingSink, Subject};
    use darkmatter::markdown::compose::report_diagnostics::{reference_issue_diagnostics, warning_diagnostics};

    let map = "items: [clip, clip-long, clip]\n$schema:\n  items: string[]\n";
    let map_body = "::map items \"i => i\"\n::file ./{{ i }}.md\n::end-map\n";
    let child_twice = "::file ./child.md\n\n::file ./child.md\n";
    // (name, frontmatter, body, state, occurrences)
    let cases: [(&str, &str, &str, Option<serde_json::Value>, usize); 8] = [
        ("authored section", "prologue: ./clip.md\n", "Body.\n", None, 1),
        ("supplied section", "", "Body.\n", Some(serde_json::json!({ "prologue": "./clip.md" })), 1),
        ("authored list", "prologue: [./clip.md, ./clip.md]\n", "Body.\n", None, 2),
        ("supplied list", "", "Body.\n", Some(serde_json::json!({ "prologue": ["./clip.md", "./clip.md"] })), 2),
        ("both keys", "prologue: ./clip.md\nepilogue: ./clip.md\n", "Body.\n", None, 2),
        ("child twice", "", child_twice, None, 2),
        ("supplied child", "", "Body.\n", Some(serde_json::json!({ "prologue": "./child.md" })), 1),
        ("map copies", map, map_body, None, 3),
    ];
    let mut refusals = 0;
    for (name, frontmatter, body, state, occurrences) in cases {
        let repo = repository();
        document(&repo, "child.md", "::file ./missing.md\n");
        let root = document(&repo, "doc.md", &format!("---\n{frontmatter}---\n{body}"));
        let request_with = |allow: bool| {
            request(repo.path()).map_options(|options| {
                let options = if allow { options.with_allow_missing_transclusions(true) } else { options };
                match &state {
                    Some(state) => options.with_external_state(state.clone()),
                    None => options,
                }
            })
        };
        let request = request_with(true);
        let check = request.clone().map_options(ComposeOptions::for_reference_check);
        let checked = root
            .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&check)))
            .unwrap();
        let (_, report) = root.compose_with(&request).unwrap();
        let rows = reference_issue_diagnostics(&checked.issues);
        let warnings: Vec<_> = report.warnings.iter().filter(|warning| warning.is_recovered_inclusion()).collect();
        let recovered = warning_diagnostics(warnings);
        assert_eq!((rows.len(), recovered.len()), (occurrences, occurrences), "{name}: {rows:#?}\n{recovered:#?}");

        let keys: Vec<_> = rows.iter().map(|row| row.identity.key().expect("an identified issue")).collect();
        for (index, key) in keys.iter().enumerate() {
            assert!(keys[..index].iter().all(|earlier| earlier != key), "{name}: occurrence {index} repeats a key");
        }
        let mut sink = FindingSink::new();
        let subject = sink.register_subject(Subject::document("doc.md", None));
        let checked_ids = sink.push_all(subject, rows);
        for (index, warning) in recovered.into_iter().enumerate() {
            assert!(warning.identity.is_some(), "{name}: recovery {index} is identified");
            assert_eq!(sink.push(subject, warning), checked_ids[index], "{name}: recovery {index} is its check row");
        }
        assert_eq!(sink.finish().diagnostics().len(), occurrences, "{name}");

        // Refused, the failure's reference records are identified too. (A
        // library composition reports a child's own failure beside the
        // placeholder it leaves, as a warning.)
        let Err(error) = root.compose_with(&request_with(false)) else { continue };
        let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&error);
        assert!(records.iter().any(|record| record.code.starts_with("dm.reference.")), "{name}: {records:#?}");
        assert!(
            records.iter().filter(|record| record.code.starts_with("dm.reference.")).all(|record| record.identity.is_some()),
            "{name}: every reference record carries an identity"
        );
        refusals += 1;
    }
    assert!(refusals >= 5, "the refused route ran for {refusals} constructs");
}

/// The reference check's rows for `md` and composition's recovery warnings
/// under the missing-transclusion allowance, merged as a host merges them:
/// asserts every recovery is the check's row for its own occurrence, and
/// returns the number of findings held and the recovery warnings.
fn merged_recoveries(md: &Markdown, request: &ComposeRequest, shape: &str) -> (usize, Vec<darkmatter::findings::Diagnostic>) {
    use darkmatter::findings::{FindingSink, Subject};
    use darkmatter::markdown::compose::report_diagnostics::{reference_issue_diagnostics, warning_diagnostics};

    let request = request.clone().map_options(|options| options.with_allow_missing_transclusions(true));
    let check = request.clone().map_options(ComposeOptions::for_reference_check);
    let checked = md.validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&check))).unwrap();
    let (_, report) = md.compose_with(&request).unwrap();
    let rows = reference_issue_diagnostics(&checked.issues);
    let recovered = warning_diagnostics(report.warnings.iter().filter(|warning| warning.is_recovered_inclusion()));
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    let held = sink.push_all(subject, rows.clone());
    let merged = sink.push_all(subject, recovered.clone());
    let mut claimed = Vec::new();
    for (warning, id) in recovered.iter().zip(merged) {
        assert!(held.contains(&id), "{shape}: a recovery is not the check's row:\n{warning:#?}\n{rows:#?}");
        assert!(!claimed.contains(&id), "{shape}: two recoveries claim one row:\n{recovered:#?}");
        claimed.push(id);
    }
    assert_eq!(held.iter().collect::<std::collections::HashSet<_>>().len(), rows.len(), "{shape}: rows merged each other");
    (sink.finish().diagnostics().len(), recovered)
}

/// A section value a supplier wrote at a proven position elsewhere is
/// displayed there, and is still the including document's section slot: its
/// recovery is the check's row.
#[test]
fn a_positioned_supplier_recovery_is_the_check_row_for_its_slot() {
    use darkmatter::markdown::AuthoredSpan;
    use darkmatter::markdown::compose::{CacheAccessMode, Supplier};

    let repo = repository();
    let supplier = "with:\n  section: ./clip.md\n";
    document(&repo, "supplier.md", supplier);
    let start = supplier.find("./clip.md").unwrap();
    let span = AuthoredSpan::locate(supplier, start..start + "./clip.md".len()).unwrap();
    let cases = [
        ("prologue", serde_json::json!("./clip.md"), 1),
        ("epilogue", serde_json::json!("./clip.md"), 1),
        ("prologue", serde_json::json!(["./clip.md", "./clip.md"]), 2),
        ("epilogue", serde_json::json!(["./clip.md", "./clip.md"]), 2),
    ];
    for (key, value, occurrences) in cases {
        let root = document(&repo, "doc.md", "Body.\n");
        for mode in [CacheAccessMode::Off, CacheAccessMode::ReadWrite] {
            let shape = format!("{key} {value} {mode:?}");
            let request = request(repo.path()).map_options(|options| {
                options
                    .with_cache_access_mode(mode)
                    .with_data_overrides(serde_json::json!({ key: value }))
                    .with_value_suppliers([(
                        key.to_string(),
                        Supplier::new("the supplier at supplier.md").written_at(repo.path().join("supplier.md"), span.clone()),
                    )])
            });
            let (count, recovered) = merged_recoveries(&root, &request, &shape);
            assert_eq!((count, recovered.len()), (occurrences, occurrences), "{shape}: {recovered:#?}");
            // The warning still displays the supplier's proven position.
            let source = recovered[0].source.as_ref().unwrap();
            assert!(source.file.as_ref().unwrap().ends_with("supplier.md"), "{shape}: {recovered:#?}");
            assert_eq!(source.line, Some(2), "{shape}: {recovered:#?}");
        }
    }
}

/// A document with no file has no section site; its recovery warning, and the
/// refusal without the allowance, still name the section key that wrote the
/// target, never `::file`.
#[test]
fn an_in_memory_documents_section_recovery_names_its_key() {
    use darkmatter::markdown::compose::report_diagnostics::warning_diagnostics;

    let repo = repository();
    let gone = biscuit_file::to_forward_slash_string(&repo.path().join("gone.md"));
    for key in ["prologue", "epilogue"] {
        let md = Markdown::try_from_content(format!("---\n{key}: [{gone:?}, {gone:?}]\n---\nBody.\n")).unwrap();
        let request = request(repo.path()).map_options(|options| options.with_allow_missing_transclusions(true));
        let (_, report) = md.compose_with(&request).unwrap();
        let recovered = warning_diagnostics(report.warnings.iter().filter(|warning| warning.is_recovered_inclusion()));
        assert_eq!(recovered.len(), 2, "{key}: {recovered:#?}");
        assert_ne!(recovered[0].identity.key(), recovered[1].identity.key(), "{key}");
        let construct = format!("{key}:");
        for record in &recovered {
            let details = record.reference_details.as_ref().unwrap_or_else(|| panic!("{record:#?}"));
            assert_eq!(details.construct.as_deref(), Some(construct.as_str()), "{key}: {record:#?}");
            assert!(record.hint.as_deref().is_some_and(|hint| hint.contains(&format!("`{construct}`"))), "{key}: {record:#?}");
        }

        let strict = self::request(repo.path());
        for error in [md.compose_with(&strict).err(), md.compose_preflight(&strict).err()] {
            let records = error_diagnostics(&error.unwrap_or_else(|| panic!("{key}: a refusal")));
            let [record] = records.as_slice() else { panic!("{key}: {records:#?}") };
            assert!(record.hint.as_deref().is_some_and(|hint| hint.contains(&format!("`{construct}`"))), "{key}: {record:#?}");
        }
    }
}

/// A temporary repository holding the existing `side.md`.
fn repository() -> TempDir {
    let repo = TempDir::new().unwrap();
    std::fs::create_dir_all(repo.path().join(".git")).unwrap();
    std::fs::write(repo.path().join("side.md"), "# Side\n").unwrap();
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

/// `name` written with `content` and loaded from its file.
fn document(repo: &TempDir, name: &str, content: &str) -> Markdown {
    let path = repo.path().join(name);
    std::fs::write(&path, content).unwrap();
    Markdown::try_from(path.as_path()).unwrap()
}

/// The readers of an inclusion target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    Compose,
    Preflight,
    ReferenceGraph,
    TransclusionGraph,
    LocalQuery,
    Flattened,
    Validation,
}

const READERS: [Reader; 7] = [
    Reader::Compose,
    Reader::Preflight,
    Reader::ReferenceGraph,
    Reader::TransclusionGraph,
    Reader::LocalQuery,
    Reader::Flattened,
    Reader::Validation,
];

fn read(repo: &TempDir, md: &Markdown, reader: Reader) -> Result<(), MarkdownError> {
    let request = request(repo.path());
    let graph = ReferenceGraphOptions::with_compose(&request);
    match reader {
        Reader::Compose => md.compose_with(&request).map(drop),
        Reader::Preflight => md.compose_preflight(&request).map(drop),
        Reader::ReferenceGraph => md.reference_graph(graph).map(drop),
        Reader::TransclusionGraph => md.transclusion_graph(graph).map(drop),
        Reader::LocalQuery => md.transclusions_with_options(&request).map(drop),
        Reader::Flattened => md.composed_references(graph).map(drop),
        Reader::Validation => md.validate_references(ReferenceValidationOptions::with_graph(graph)).map(drop),
    }
}

/// Asserts `error` is one `code` record naming `file` at `line`.
fn assert_located(error: &MarkdownError, code: &str, file: &str, line: usize, shape: &str) {
    let records = error_diagnostics(error);
    let [record] = records.as_slice() else { panic!("{shape}: {error}: {records:#?}") };
    assert_eq!(record.code, code, "{shape}: {error}: {record:#?}");
    let source = record.source.as_ref().unwrap_or_else(|| panic!("{shape}: {error}: {record:#?}"));
    assert!(source.file.as_ref().is_some_and(|path| path.ends_with(file)), "{shape}: {error}: {record:#?}");
    assert_eq!(source.line, Some(line), "{shape}: {error}: {record:#?}");
    assert!(source.column.is_some(), "{shape}: {error}: {record:#?}");
}

/// Asserts each reader of `content` (written as `doc.md`) either refuses it
/// with a located `code` record at `line`, or, for a reader in `listing`,
/// succeeds.
fn assert_readers(repo: &TempDir, content: &str, line: usize, code: &str, listing: &[Reader], shape: &str) {
    let md = document(repo, "doc.md", content);
    for reader in READERS {
        let shape = format!("{shape}: {reader:?}");
        match read(repo, &md, reader) {
            Ok(()) => assert!(listing.contains(&reader), "{shape} must refuse"),
            Err(error) => {
                assert!(!listing.contains(&reader), "{shape} lists without judging: {error}");
                assert_located(&error, code, "doc.md", line, &shape);
            }
        }
    }
}

/// A YAML header, then `directive` on file line 8.
fn plain(directive: &str) -> (String, usize) {
    (format!("---\ntitle: x\nother: y\n---\n\n# Doc\n\n{directive}\n"), 8)
}

/// The same header and an earlier false page block, then `directive` on
/// file line 11: the prepared body loses the block, the raw body keeps it.
fn after_removed_block(directive: &str) -> (String, usize) {
    (format!("---\ntitle: x\nother: y\n---\n\n::block when=\"false\"\nhidden\n::end-block\n# Doc\n\n{directive}\n"), 11)
}

/// R12-F2.1: an incomplete `@` body target, bare and quoted, after a header
/// and after a removed block, is refused at its opener's file line. A graph
/// built without validation lists a `::code` or `::url` target unjudged,
/// and the raw query lists a URL.
#[test]
fn an_invalid_body_target_names_its_directive_line() {
    let repo = repository();
    let listing_code = [Reader::ReferenceGraph, Reader::TransclusionGraph, Reader::Flattened];
    let listing_url = [Reader::ReferenceGraph, Reader::TransclusionGraph, Reader::Flattened, Reader::LocalQuery];
    for target in ["@", "'@'"] {
        for (kind, listing) in [("file", &[][..]), ("code", &listing_code[..]), ("url", &listing_url[..])] {
            let directive = format!("::{kind} {target}");
            for (content, line) in [plain(&directive), after_removed_block(&directive)] {
                assert_readers(&repo, &content, line, REFERENCE_FAILURE, listing, &directive);
            }
        }
    }
}

/// R12-F2.1 control: an existing file and a well-formed URL raise nothing
/// a reader judges from the target.
#[test]
fn a_valid_body_target_is_accepted_by_every_reader() {
    let repo = repository();
    for directive in ["::file ./side.md", "::code ./side.md"] {
        let (content, _) = after_removed_block(directive);
        let md = document(&repo, "doc.md", &content);
        for reader in READERS {
            read(&repo, &md, reader).unwrap_or_else(|error| panic!("{directive}: {reader:?}: {error}"));
        }
    }
}

/// R12-F2.2: an incomplete `@` in `prologue` or `epilogue` on line 3, as a
/// scalar and as a list entry, is refused at that key or entry; the shape
/// error of a non-string value keeps the key line, and an existing file is
/// accepted.
#[test]
fn an_invalid_frontmatter_target_names_its_key_line() {
    let repo = repository();
    for key in ["prologue", "epilogue"] {
        for (value, line) in [("\"@\"", 3), ("\n  - ./side.md\n  - \"@\"", 5)] {
            let content = format!("---\ntitle: x\n{key}: {value}\n---\n\n# Doc\n");
            assert_readers(&repo, &content, line, REFERENCE_FAILURE, &[], &format!("{key}: {value}"));
        }
        let content = format!("---\ntitle: x\n{key}: 3\n---\n\n# Doc\n");
        let md = document(&repo, "doc.md", &content);
        let error = read(&repo, &md, Reader::Compose).expect_err("a number is refused");
        let records = error_diagnostics(&error);
        assert_eq!(records[0].code, "dm.directive.parse_failure", "{records:#?}");
        assert_eq!(records[0].source.as_ref().and_then(|source| source.line), Some(3), "{records:#?}");
        let content = format!("---\ntitle: x\n{key}: \"./side.md\"\n---\n\n# Doc\n");
        let md = document(&repo, "doc.md", &content);
        for reader in READERS {
            read(&repo, &md, reader).unwrap_or_else(|error| panic!("{key}: {reader:?}: {error}"));
        }
    }
}

/// R12-F2.3: a missing target in direct composition and the pre-flight walk
/// keeps `dm.reference.missing_transclusion` and names the inclusion's site.
#[test]
fn a_missing_target_names_its_inclusion_site() {
    let repo = repository();
    let shapes = [
        plain("::file ./gone.md"),
        after_removed_block("::code ./gone.md"),
        ("---\ntitle: x\nprologue: \"./gone.md\"\n---\n\n# Doc\n".to_string(), 3),
        ("---\ntitle: x\nepilogue: \"./gone.md\"\n---\n\n# Doc\n".to_string(), 3),
    ];
    for (content, line) in shapes {
        let md = document(&repo, "doc.md", &content);
        for reader in [Reader::Compose, Reader::Preflight] {
            let error = read(&repo, &md, reader).expect_err(&content);
            assert_located(&error, MISSING_TRANSCLUSION, "doc.md", line, &format!("{content}: {reader:?}"));
        }
    }
}

/// A body a host generated beneath a file's frontmatter (an inline prompt)
/// is composed apart from the file. Named with the file's text
/// (`with_frontmatter_authored_in`), a missing `prologue`/`epilogue` target
/// is still the section's (its message names the key) at the value the file
/// wrote, in composition, the pre-flight walk, and reference validation;
/// without it, the failure keeps no position.
#[test]
fn a_generated_body_keeps_its_files_section_sites() {
    let repo = repository();
    let path = repo.path().join("notes.md");
    // The generated body has no folder of its own to resolve from, so the
    // targets are written whole.
    let target = |name: &str| repo.path().join(name).display().to_string();
    let text = format!(
        "---\ntitle: x\nprologue: '{}'\nepilogue:\n  - '{}'\n  - '{}'\nprompt: Hello.\n---\n",
        target("gone.md"),
        target("side.md"),
        target("lost.md"),
    );
    let text = text.as_str();
    std::fs::write(&path, text).unwrap();
    let loaded = Markdown::try_from(path.as_path()).unwrap();
    let generated = || Markdown::with_frontmatter(loaded.frontmatter().clone(), "Hello.\n").with_context_identity("<prompt of notes.md>");
    let located = generated().with_frontmatter_authored_in(&path, text);
    for reader in [Reader::Compose, Reader::Preflight] {
        let error = read(&repo, &located, reader).expect_err("the prologue is missing");
        assert_located(&error, MISSING_TRANSCLUSION, "notes.md", 3, &format!("{reader:?}"));
        assert!(error_diagnostics(&error)[0].message.contains("prologue:"), "{reader:?}: {error}");
        let unlocated = read(&repo, &generated(), reader).expect_err("the prologue is missing");
        let records = error_diagnostics(&unlocated);
        assert!(records[0].source.as_ref().is_none_or(|source| source.line.is_none()), "{reader:?}: {records:#?}");
    }
    let request = request(repo.path());
    let filed = located.with_source(darkmatter::markdown::compose::ComposeSource::File(path.clone()));
    let report = filed
        .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
        .unwrap();
    let rows: Vec<_> = report.issues.iter().map(reference_issue_diagnostic).collect();
    let sites: Vec<_> = rows
        .iter()
        .map(|row| {
            let construct = row.reference_details.as_ref().and_then(|details| details.construct.clone()).unwrap_or_default();
            (construct, row.source.as_ref().and_then(|source| source.line.zip(source.column)))
        })
        .collect();
    assert_eq!(sites.len(), 2, "{rows:#?}");
    assert!(sites[0].0.contains("prologue:") && sites[0].1.is_some_and(|(line, _)| line == 3), "{rows:#?}");
    assert!(sites[1].0.contains("epilogue:") && sites[1].1.is_some_and(|(line, _)| line == 6), "{rows:#?}");
}

/// R12-F2.4: a nested child's incomplete target names the child and its
/// line, never the input document: each reader that refuses it, and the
/// warning composition reports when it tolerates the child's failure.
#[test]
fn a_nested_invalid_target_names_the_child() {
    let repo = repository();
    document(&repo, "nested.md", "---\na: b\n---\n\n# Nested\n\n::file @\n");
    let md = document(&repo, "doc.md", "# Root\n\n::file ./nested.md\n");
    // The local query lists the root's own inclusions and never opens one;
    // composition tolerates a child's failure.
    let refusing = READERS.into_iter().filter(|reader| !matches!(reader, Reader::LocalQuery | Reader::Compose));
    for reader in refusing {
        let error = read(&repo, &md, reader).expect_err(&format!("{reader:?} must refuse"));
        assert_located(&error, REFERENCE_FAILURE, "nested.md", 7, &format!("{reader:?}"));
    }
    let (_, report) = md.compose_with(&request(repo.path())).expect("a child's failure is tolerated");
    let records: Vec<_> = report.warnings.iter().map(warning_diagnostic).collect();
    let [record] = records.as_slice() else { panic!("{records:#?}") };
    assert_eq!(record.code, REFERENCE_FAILURE, "{record:#?}");
    let source = record.source.as_ref().unwrap_or_else(|| panic!("{record:#?}"));
    assert!(source.file.as_ref().is_some_and(|path| path.ends_with("nested.md")), "{record:#?}");
    assert_eq!((source.line, source.column), (Some(7), Some(1)), "{record:#?}");
}


/// R12-F2.5: a required `::toc-linking` whose only alternative is a bare `@`
/// is located at its opener by every reader that reports it: the pre-flight
/// walk refuses it, validation reports a missing target, and composition
/// tolerates it with a warning. An existing file is accepted.
#[test]
fn a_required_toc_target_the_selector_rejects_names_its_directive_line() {
    let repo = repository();
    for (content, line) in [plain("::toc-linking @"), after_removed_block("::toc-linking @")] {
        let md = document(&repo, "doc.md", &content);
        let error = read(&repo, &md, Reader::Preflight).expect_err("pre-flight refuses");
        assert_located(&error, REFERENCE_FAILURE, "doc.md", line, "preflight");

        let request = request(repo.path());
        let graph = ReferenceGraphOptions::with_compose(&request);
        let report = md.validate_references(ReferenceValidationOptions::with_graph(graph)).expect("validation runs");
        let records: Vec<_> = report.issues.iter().map(reference_issue_diagnostic).collect();
        let [record] = records.as_slice() else { panic!("{records:#?}") };
        let source = record.source.as_ref().unwrap_or_else(|| panic!("{record:#?}"));
        assert!(source.file.as_ref().is_some_and(|path| path.ends_with("doc.md")), "{record:#?}");
        assert_eq!((source.line, source.column), (Some(line), Some(1)), "{record:#?}");

        let (_, composed) = md.compose_with(&request).expect("composition tolerates it");
        let records: Vec<_> = composed.warnings.iter().map(warning_diagnostic).collect();
        let [record] = records.as_slice() else { panic!("{records:#?}") };
        assert_eq!(record.code, REFERENCE_FAILURE, "{record:#?}");
        assert_eq!(record.source.as_ref().and_then(|source| source.line), Some(line), "{record:#?}");
    }
    let (content, _) = plain("::toc-linking ./side.md");
    let md = document(&repo, "doc.md", &content);
    for reader in READERS {
        read(&repo, &md, reader).unwrap_or_else(|error| panic!("{reader:?}: {error}"));
    }
}

/// A record as `(code, file name, line)`.
type Outcome = (String, Option<String>, Option<usize>);

/// Each reader's records for `md`: an error's, or composition's warnings.
fn outcomes(repo: &TempDir, md: &Markdown, readers: &[Reader]) -> Vec<(Reader, Vec<Outcome>)> {
    let project = |record: darkmatter::markdown::compose::expression::Diagnostic| {
        let source = record.source.as_ref();
        let file = source.and_then(|source| source.file.as_ref()).and_then(|file| file.file_name()).map(|name| name.to_string_lossy().into_owned());
        (record.code.clone(), file, source.and_then(|source| source.line))
    };
    readers
        .iter()
        .map(|reader| {
            let records = match (reader, read(repo, md, *reader)) {
                (_, Err(error)) => error_diagnostics(&error).into_iter().map(project).collect(),
                (Reader::Compose, Ok(())) => {
                    let (_, report) = md.compose_with(&request(repo.path())).unwrap();
                    report.warnings.iter().map(warning_diagnostic).map(project).collect()
                }
                (_, Ok(())) => Vec::new(),
            };
            (*reader, records)
        })
        .collect()
}

/// Siblings: a target that resolves but cannot be read (a `::code` source
/// that is not UTF-8, a `::file` child that is not UTF-8) is reported at the
/// directive that named it, by composition (which tolerates it with a
/// warning), the pre-flight walk, and the graph readers, never at no line.
#[test]
fn an_unreadable_target_names_its_directive_line() {
    let repo = repository();
    std::fs::write(repo.path().join("bin.txt"), b"\xff\xfe bin").unwrap();
    std::fs::write(repo.path().join("bad.md"), b"\xff\xfe bad").unwrap();
    let graph_readers = [Reader::Compose, Reader::Preflight, Reader::ReferenceGraph, Reader::TransclusionGraph, Reader::Validation];
    // A tolerated warning keeps its failure's code.
    for (directive, code, readers) in [
        ("::code ./bin.txt", "dm.transclusion.failure", &[Reader::Compose][..]),
        ("::file ./bad.md", "dm.input.read_failure", &graph_readers[..]),
    ] {
        let (content, line) = after_removed_block(directive);
        let md = document(&repo, "doc.md", &content);
        for (reader, records) in outcomes(&repo, &md, readers) {
            let [record] = records.as_slice() else { panic!("{directive}: {reader:?}: {records:?}") };
            assert_eq!(record, &(code.to_string(), Some("doc.md".to_string()), Some(line)), "{directive}: {reader:?}");
        }
    }
}

/// Sibling: a remote target whose fetch the deny-all network policy refuses
/// is composition's fatal fetch failure, at the directive that named the URL.
#[test]
fn a_refused_remote_target_names_its_directive_line() {
    let repo = repository();
    for directive in ["::url https://example.invalid/x.md", "::code https://example.invalid/x.rs"] {
        let (content, line) = after_removed_block(directive);
        let md = document(&repo, "doc.md", &content);
        let error = read(&repo, &md, Reader::Compose).expect_err(directive);
        assert_located(&error, "dm.transclusion.failure", "doc.md", line, directive);
    }
}

/// A child whose frontmatter does not parse is a failure of its own with no
/// inclusion site; when composition tolerates it, the warning keeps the
/// tolerated-transclusion code and is placed at the directive that included
/// the child. Lines added above the directive move it by as many lines; a
/// child that parses is transcluded with no warning.
#[test]
fn a_tolerated_child_parse_failure_is_reported_at_its_inclusion() {
    let repo = repository();
    for n in [0, 2] {
        std::fs::write(repo.path().join("part.md"), "---\ntitle: [unclosed\n---\npart text\n").unwrap();
        let md = document(&repo, "doc.md", &format!("{}# Doc\n\n::file ./part.md\n", "\n".repeat(n)));
        let (_, report) = md.compose_with(&request(repo.path())).expect("a child's failure is tolerated");
        let records: Vec<_> = report.warnings.iter().map(warning_diagnostic).collect();
        let [record] = records.as_slice() else { panic!("+{n}: {records:#?}") };
        assert_eq!(record.code, "dm.transclusion.failure", "+{n}: {record:#?}");
        let source = record.source.as_ref().unwrap_or_else(|| panic!("{record:#?}"));
        assert!(source.file.as_ref().is_some_and(|path| path.ends_with("doc.md")), "+{n}: {record:#?}");
        assert_eq!((source.line, source.column), (Some(3 + n), Some(1)), "+{n}: {record:#?}");

        std::fs::write(repo.path().join("part.md"), "---\ntitle: closed\n---\npart text\n").unwrap();
        let (composed, report) = md.compose_with(&request(repo.path())).expect("the fixed child composes");
        assert!(report.warnings.is_empty(), "+{n}: {:#?}", report.warnings);
        assert!(composed.content().contains("part text"), "+{n}");
    }
}

const PENDING_SECTION: &str = "dm.transclusion.pending_section_target";

#[test]
fn pending_section_targets_in_preflight_and_reference_walk() {
    let repo = repository();
    let pending = [
        ("prologue: '$(echo ./side.md)'", 2, "prologue"),
        ("path: '$(echo ./side.md)'\nprologue: '{{ path }}'", 3, "path"),
        ("path: '$(echo ./side.md)'\nalias: '{{ fm.path }}'\nepilogue: '{{ alias }}'", 4, "alias"),
        ("path: '$(echo ./side.md)'\nprologue: ['./side.md', '{{ path }}']", 3, "path"),
        ("path: '$(echo ./side.md)'\nprologue: \"{{ path == 'a' }}\"", 3, "path"),
    ];
    for (frontmatter, line, dependency) in pending {
        let doc = document(&repo, "doc.md", &format!("---\n{frontmatter}\n---\nVisible.\n"));
        let request = request(repo.path());
        let error = doc.compose_preflight(&request).unwrap_err();
        assert_located(&error, PENDING_SECTION, "doc.md", line, frontmatter);
        let row = &error_diagnostics(&error)[0];
        assert!(row.message.contains(&format!("`{dependency}`")), "{row:#?}");
        assert!(row.hint.as_deref().is_some_and(|hint| hint.contains("static file reference")), "{row:#?}");

        let check = request.map_options(ComposeOptions::for_reference_check);
        let graph = ReferenceGraphOptions::with_compose(&check);
        let report = doc.validate_references(ReferenceValidationOptions::with_graph(graph)).unwrap();
        assert!(report.issues.is_empty(), "{:#?}", report.issues);
    }
}

#[test]
fn pending_section_targets_inherited_by_a_child_respect_its_own_value() {
    let repo = repository();
    let root = document(&repo, "doc.md", "---\npath: '$(echo ./side.md)'\n---\n::file ./child.md\n");
    for (body, pending) in [
        ("---\nprologue: '{{path}}'\n---\nVisible.\n", true),
        ("---\npath: ./side.md\nprologue: '{{path}}'\n---\nVisible.\n", false),
    ] {
        document(&repo, "child.md", body);
        let request = request(repo.path());
        match root.compose_preflight(&request) {
            Err(error) if pending => assert_located(&error, PENDING_SECTION, "child.md", 2, body),
            result => assert!(!pending && result.is_ok(), "{result:?}"),
        }
        let check = request.map_options(ComposeOptions::for_reference_check);
        let graph = ReferenceGraphOptions::with_compose(&check);
        let report = root.validate_references(ReferenceValidationOptions::with_graph(graph)).unwrap();
        assert!(report.issues.is_empty(), "{:#?}", report.issues);
        assert_eq!(report.documents.len(), if pending { 2 } else { 3 });
    }
}

#[test]
fn pending_section_targets_do_not_include_literal_command_shaped_data() {
    let repo = repository();
    for frontmatter in [
        "prologue: ['$(echo ./side.md)']",
        "prologue: \"{{ '$(echo ./side.md)' }}\"",
    ] {
        let doc = document(&repo, "doc.md", &format!("---\n{frontmatter}\n---\nVisible.\n"));
        let request = request(repo.path());
        let error = doc.compose_preflight(&request).unwrap_err();
        assert_located(&error, MISSING_TRANSCLUSION, "doc.md", 2, frontmatter);
        let check = request.map_options(ComposeOptions::for_reference_check);
        let graph = ReferenceGraphOptions::with_compose(&check);
        let report = doc.validate_references(ReferenceValidationOptions::with_graph(graph)).unwrap();
        assert_eq!(report.issues.len(), 1, "{:#?}", report.issues);
        let row = reference_issue_diagnostic(&report.issues[0]);
        assert_eq!(row.code, MISSING_TRANSCLUSION, "{row:#?}");
    }
}

#[test]
fn pending_section_passive_read_does_not_consume_identical_literal_data() {
    let repo = repository();
    for section in [
        "prologue: ['$(echo marker)']",
        "prologue: \"{{ '$(echo marker)' }}\"",
    ] {
        let doc = document(&repo, "doc.md", &format!(
            "---\npath: '$(echo marker)'\n{section}\n---\nVisible.\n"
        ));
        let request = request(repo.path()).map_options(ComposeOptions::with_dry_run);
        let (composed, report) = doc.compose_with(&request).unwrap();
        assert!(composed.content().contains("$(echo marker)"), "{}", composed.content());
        assert!(composed.content().contains("Visible."));
        assert_eq!(report.transclusions_unread, 0);
    }
}

#[test]
fn pending_section_provisional_non_string_cannot_hide_a_static_sibling() {
    let repo = repository();
    let doc = document(&repo, "doc.md",
        "---\npath: '$(echo ./side.md)'\nprologue: \"{{ path == 'a' }}\"\nepilogue: ./missing.md\n---\nVisible.\n");
    let check = request(repo.path()).map_options(ComposeOptions::for_reference_check);
    let graph = ReferenceGraphOptions::with_compose(&check);
    let report = doc.validate_references(ReferenceValidationOptions::with_graph(graph)).unwrap();
    let [issue] = report.issues.as_slice() else { panic!("{:#?}", report.issues) };
    assert_eq!(reference_issue_diagnostic(issue).code, MISSING_TRANSCLUSION);
    assert_eq!(reference_issue_diagnostic(issue).source.unwrap().line, Some(4));
}
