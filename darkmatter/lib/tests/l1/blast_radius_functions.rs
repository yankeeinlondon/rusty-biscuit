//! `blast_radius()` and the symbol functions in a composed document: the
//! report a call returns, a fatal error's registered code and detail at the
//! expression, the dry-run deferral, a transcluded note in a second checkout
//! answering for its own checkout, and the catalog's named result types.
//!
//! Every request carries its own home and `TREE_HUGGER_DB`, so no test reads
//! or writes the process's symbol cache.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use darkmatter::blast_radius::{BlastRadiusOptions, BlastRadiusRequest, InProcessProvider, blast_radius_with};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::catalog::{expression_function_catalog, function_descriptors};
use darkmatter::markdown::compose::passive::DeferralReason;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::expression::Diagnostic;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, RequestSnapshot};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::{Value, json};
use sniff::filesystem::git::ChangedBase;
use tempfile::TempDir;

const MAIN: &str = "refs/heads/main";
const LIB: &str = "pub fn alpha() -> u32 {\n    1\n}\n\npub fn beta() -> u32 {\n    2\n}\n";

fn write(root: &Path, relative: &str, contents: &str) -> PathBuf {
    let full = root.join(relative);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(&full, contents).unwrap();
    full
}

/// A one-package Cargo workspace committed on `main` at `root`, whose
/// library then changes in the working tree; returns the commit.
fn checkout(root: &Path) -> String {
    let files = [
        ("Cargo.toml", "[workspace]\nmembers = [\"a/lib\"]\nresolver = \"2\"\n"),
        ("a/lib/Cargo.toml", "[package]\nname = \"a\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("a/lib/src/lib.rs", LIB),
    ];
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(MAIN);
    let repo = git2::Repository::init_opts(root, &opts).unwrap();
    let mut index = repo.index().unwrap();
    for (path, contents) in files {
        write(root, path, contents);
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let signature = git2::Signature::now("functions fixture", "fixture@example.com").unwrap();
    let commit = repo.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
    write(root, "a/lib/src/lib.rs", &LIB.replace("    2\n", "    3\n"));
    commit.to_string()
}

/// An isolated home and symbol database.
struct Home {
    base: TempDir,
}

impl Home {
    fn new() -> Self {
        let home = Self { base: TempDir::new().unwrap() };
        std::fs::create_dir_all(home.path()).unwrap();
        home
    }

    fn path(&self) -> PathBuf {
        biscuit_file::canonicalize_simplified(self.base.path()).unwrap().join("home")
    }

    fn env(&self) -> HashMap<String, String> {
        let database = self.base.path().join("symbols.db");
        HashMap::from([("TREE_HUGGER_DB".to_owned(), biscuit_file::to_forward_slash_string(&database))])
    }

    /// A request for `source`, launched in its directory.
    fn request(&self, source: &Path, dry_run: bool) -> ComposeRequest {
        let dir = source.parent().unwrap();
        let mut options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, ""))
            .with_source_file(source.to_path_buf());
        if dry_run {
            options = options.with_dry_run();
        }
        let snapshot = RequestSnapshot::new(dir).with_home(Some(self.path())).with_env(self.env());
        ComposeRequest::prepare(options, &snapshot).expect("test request")
    }
}

fn compose(path: &Path, request: &ComposeRequest) -> Result<Markdown, darkmatter::markdown::MarkdownError> {
    Markdown::try_from(path).unwrap().compose_with(request).map(|(composed, _)| composed)
}

/// The occurrence of the failure record classified `code`, which is what a
/// failure handler's `err.code` reads.
fn classified<'r>(records: &'r [Diagnostic], code: &str) -> &'r EventOccurrence {
    records
        .iter()
        .filter_map(|record| record.event.occurrence())
        .find(|occurrence| occurrence.facts().classification.as_str() == code)
        .unwrap_or_else(|| panic!("no {code} record: {records:#?}"))
}

fn frontmatter(composed: &Markdown, key: &str) -> Value {
    composed.frontmatter().as_map().get(key).cloned().unwrap_or_else(|| panic!("`{key}` is composed"))
}

#[test]
fn a_report_call_returns_the_report_of_the_documents_checkout() {
    let home = Home::new();
    let root = home.path().join("repo");
    let commit = checkout(&root);
    let doc = write(
        &root,
        "notes/report.md",
        "---\nreport: \"{{ blast_radius({base: 'head', document_roots: []}) }}\"\n---\n\n# Report\n",
    );
    let composed = compose(&doc, &home.request(&doc, false)).unwrap_or_else(|error| panic!("{error}"));

    let expected = blast_radius_with(
        &InProcessProvider::uncached(),
        &BlastRadiusRequest {
            checkout: root.clone(),
            relative_roots_from: root.join("notes"),
            options: BlastRadiusOptions {
                base: ChangedBase::Head,
                document_roots: Some(Vec::new()),
                ..BlastRadiusOptions::default()
            },
        },
    )
    .unwrap();
    let report = frontmatter(&composed, "report");
    assert_eq!(report, serde_json::to_value(&expected).unwrap());
    assert_eq!(report["version"], 1);
    assert_eq!(report["base"], json!({ "requested": "head", "commit": commit }));
}

#[test]
fn a_bad_base_fails_the_call_with_its_registered_code_and_detail() {
    let home = Home::new();
    let root = home.path().join("repo");
    checkout(&root);
    let doc = write(&root, "notes/report.md", "---\nreport: \"{{ blast_radius({base: 'no-such-ref'}) }}\"\n---\n");
    let error = compose(&doc, &home.request(&doc, false)).expect_err("the base selects no commit");
    let records = error_diagnostics(&error);
    let occurrence = classified(&records, "blast-radius/invalid-base");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["requested"], "no-such-ref");
    assert_eq!(detail["reason"], "unresolved_reference");
    assert_eq!(detail["property"], "report");
    assert_eq!(detail["via"], "frontmatter");
    check_occurrence("darkmatter.blast_radius_calls", occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let message = occurrence.finished().message().replace('\\', "");
    assert!(message.contains("`no-such-ref` does not select a local commit"), "{message}");
}

#[test]
fn a_symbol_query_failure_is_located_at_its_expression() {
    let home = Home::new();
    let root = home.path().join("repo");
    checkout(&root);
    let doc = write(&root, "a/lib/notes.md", "---\nfound: \"{{ get_symbols('src/**#') }}\"\n---\n");
    let error = compose(&doc, &home.request(&doc, false)).expect_err("the query is invalid");
    let records = error_diagnostics(&error);
    let occurrence = classified(&records, "blast-radius/invalid-symbol-query");
    assert_eq!(occurrence.facts().detail()["query"], "src/**#");
    assert_eq!(occurrence.facts().detail()["reason"], "empty_name");
    check_occurrence("darkmatter.blast_radius_calls", occurrence).unwrap_or_else(|mismatch| panic!("{mismatch}"));
}

#[test]
fn a_dry_run_defers_the_report_and_a_real_run_makes_the_comparison() {
    let home = Home::new();
    // Not a checkout: a comparison would fail with `no-checkout`.
    let dir = home.path().join("loose");
    let doc = write(&dir, "doc.md", "Before.\n\n{{ blast_radius() }}\n");
    let request = home.request(&doc, true);
    let session = request.options().passive_session().cloned().expect("a dry run has a session");
    let composed = compose(&doc, &request).unwrap_or_else(|error| panic!("the dry run failed: {error}"));
    assert!(composed.content().contains("{{ blast_radius() }}"), "{}", composed.content());
    let reasons: Vec<DeferralReason> = session.deferrals().into_iter().map(|deferral| deferral.reason).collect();
    assert_eq!(reasons, [DeferralReason::RepositoryComparison { function: "blast_radius".into() }]);

    let error = compose(&doc, &home.request(&doc, false)).expect_err("the real run compares");
    let records = error_diagnostics(&error);
    assert_eq!(classified(&records, "blast-radius/no-checkout").facts().detail()["path"], biscuit_file::to_forward_slash_string(&dir));
}

#[test]
fn a_transcluded_note_in_another_checkout_answers_for_its_own_checkout() {
    let home = Home::new();
    let launch = home.path().join("app");
    checkout(&launch);
    let notes = home.path().join("notes");
    let notes_commit = checkout(&notes);
    write(&notes, "src/extra.rs", "pub fn gamma() {}\n");
    write(
        &notes,
        "child.md",
        "Symbol {{ find_symbol('a/lib/src/**#beta').path }}.\n\nBase {{ blast_radius({base: 'head', document_roots: []}).base.commit }}.\n\nOther {{ length(get_symbols('src/**#gamma')) }}.\n",
    );
    let doc = write(&launch, "doc.md", "# Root\n\n::file ~/notes/child.md\n");
    let composed = compose(&doc, &home.request(&doc, false)).unwrap_or_else(|error| panic!("{error}"));
    let body = composed.content();
    assert!(body.contains("Symbol a/lib/src/lib.rs."), "{body}");
    assert!(body.contains(&format!("Base {notes_commit}.")), "{body}");
    assert!(body.contains("Other 1."), "the path glob searched the note's checkout: {body}");
}

#[test]
fn the_catalog_names_the_report_and_record_types() {
    let catalog = expression_function_catalog();
    assert!(catalog.named_type("blast-radius-report").is_some());
    assert!(catalog.named_type("symbol-record").is_some());
    let returns = |name: &str| function_descriptors(name).iter().map(|descriptor| descriptor.returns.to_string()).collect::<Vec<_>>();
    assert_eq!(returns("blast_radius"), ["blast-radius-report"]);
    assert_eq!(returns("get_symbols"), ["symbol-record[]"]);
    assert_eq!(returns("find_symbol"), ["symbol-record | null"]);
    assert_eq!(returns("get_public_symbols"), ["string[]"]);
    for name in ["blast_radius", "get_symbols", "find_symbol", "get_public_symbols"] {
        assert!(function_descriptors(name).iter().all(|descriptor| descriptor.fallible), "{name}");
    }
}
