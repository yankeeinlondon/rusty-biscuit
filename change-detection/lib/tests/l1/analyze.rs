//! Smoke tests of the public `analyze` API in every comparison mode, with
//! each emitted report validated against the shipped v1 schema.

use change_detection::report::{
    Analysis, DependencyChange, DiagnosticCode, FileAnalysis, FileKind, LimitCode, Origin, Outcome, Report, Side, SideOrBoth,
};
use change_detection::{AnalysisRequest, Comparison, SideTestInputFacts, TestInputFacts, TestInputReference, TestReader};

use crate::common::{Repo, assert_schema_valid};

const ROOT_MANIFEST: &str = "[workspace]\nmembers = [\"app\", \"parser\"]\nresolver = \"2\"\n";
const APP_V1: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nparser = { path = \"../parser\" }\n";
const APP_V2: &str = "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const PARSER_MANIFEST: &str = "[package]\nname = \"parser\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";
const PARSER_V1: &str = "/// Parse input.\npub fn parse(input: &str) -> usize {\n    input.len()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn parses() {\n        assert_eq!(super::parse(\"ab\"), 2);\n    }\n}\n";
const PARSER_V2: &str = "/// Parse input.\npub fn parse(input: &str) -> usize {\n    input.trim().len()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn parses() {\n        assert_eq!(super::parse(\" ab\"), 2);\n    }\n}\n";
const DOC: &str = "---\nkind: canonical-documentation\nblast_radius:\n  - parser/src/lib.rs\n  - 42\n---\n\n# Parser\n";

/// Two commits: `parser`'s source changes and `app` stops depending on it.
fn workspace_history() -> (Repo, String, String) {
    let repo = Repo::new();
    repo.write("Cargo.toml", ROOT_MANIFEST);
    repo.write("app/Cargo.toml", APP_V1);
    repo.write("app/src/main.rs", "fn main() {}\n");
    repo.write("parser/Cargo.toml", PARSER_MANIFEST);
    repo.write("parser/src/lib.rs", PARSER_V1);
    repo.write("docs/parser.md", DOC);
    repo.write("config/settings.json", "{\"timeout\": 1, \"name\": \"x\"}\n");
    let base = repo.commit_all("base");
    repo.write("app/Cargo.toml", APP_V2);
    repo.write("parser/src/lib.rs", PARSER_V2);
    repo.write("config/settings.json", "{\"timeout\": \"1\", \"name\": \"x\"}\n");
    let head = repo.commit_all("head");
    (repo, base, head)
}

fn path_of(row: &change_detection::report::FileChange) -> &str {
    row.any_path().and_then(|path| path.as_utf8()).unwrap()
}

#[test]
fn analyze_commits_mode_reports_every_analyzer_and_keeps_old_side_effects() {
    let (repo, base, head) = workspace_history();
    let report = repo.analyze(Comparison::Commits { base: base.clone(), head: head.clone() });
    let json = assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Completed, "{json:#}");
    assert!(report.comparison.comparison_id.is_some());

    let rows: Vec<(&str, FileKind, FileAnalysis)> = report.files.iter().map(|row| (path_of(row), row.kind, row.analysis)).collect();
    assert_eq!(
        rows,
        vec![
            ("app/Cargo.toml", FileKind::Modified, FileAnalysis::Toml),
            ("config/settings.json", FileKind::Modified, FileAnalysis::Json),
            ("parser/src/lib.rs", FileKind::Modified, FileAnalysis::Rust),
        ]
    );
    let parser_row = &report.files[2];
    let owner = parser_row.owners.as_ref().and_then(|owners| owners.new.as_ref()).expect("parser owner");
    assert_eq!(owner.package.as_deref(), Some("parser"));

    // Configuration: the scalar type change, never the value.
    let timeout = report.config_changes.iter().find(|change| change.key == ["timeout"]).expect("timeout change");
    assert_eq!(timeout.old_type, Some(change_detection::report::ValueType::Integer));
    assert_eq!(timeout.new_type, Some(change_detection::report::ValueType::String));

    // Rust: the body change of `parse`, and the modified test.
    let parse = report.declarations.iter().find(|decl| decl.name == "parse").expect("parse declaration");
    assert_eq!(parse.change, change_detection::report::DeclarationChangeKind::Modified);
    assert_eq!(parse.facets.as_ref().and_then(|facets| facets.body), Some(true));
    assert!(report.test_changes.iter().any(|test| test.name == "parses"), "{json:#}");

    // Cargo: the removed dependency and the old-side-only consumer.
    assert!(report.dependency_changes.iter().any(|change| matches!(change,
        DependencyChange::Manifest(m) if m.alias == "parser" && m.change == change_detection::report::ManifestChangeKind::Removed)));
    let cargo: Vec<(Side, &str, &str)> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::CargoDeclared)
        .map(|rel| (rel.side, rel.from.package.as_deref().unwrap(), rel.to.package.as_deref().unwrap()))
        .collect();
    assert_eq!(cargo, vec![(Side::Old, "parser", "app")]);

    // Documentation: the unchanged document matches on both sides and its
    // malformed element is diagnosed without hiding the valid one.
    let docs: Vec<Side> = report.relationships.iter().filter(|rel| rel.origin == Origin::DocumentationDeclared).map(|rel| rel.side).collect();
    assert_eq!(docs, vec![Side::Old, Side::New]);
    assert!(report.has_diagnostic(DiagnosticCode::BlastRadiusInvalidEntry));

    // The standalone analyzer supplies no test-input facts.
    assert!(report.limits.iter().any(|limit| limit.code == LimitCode::TestInputFactsMissing));
}

#[test]
fn analyze_commits_mode_is_deterministic_and_ignores_local_state() {
    let (repo, base, head) = workspace_history();
    let clean = serde_json::to_string(&repo.analyze(Comparison::Commits { base: base.clone(), head: head.clone() })).unwrap();
    // Dirty the worktree and index; a committed comparison must not change.
    repo.write("parser/src/lib.rs", "pub fn other() {}\n");
    repo.git(&["add", "parser/src/lib.rs"]);
    repo.write("untracked.txt", "x\n");
    let dirty = serde_json::to_string(&repo.analyze(Comparison::Commits { base, head })).unwrap();
    assert_eq!(clean, dirty);
}

#[test]
fn analyze_staged_and_worktree_modes_read_their_own_sides() {
    let (repo, _, _) = workspace_history();
    // Stage one edit, then leave a different edit on disk.
    repo.write("parser/src/lib.rs", PARSER_V1);
    repo.git(&["add", "parser/src/lib.rs"]);
    repo.write("parser/src/lib.rs", PARSER_V2);
    repo.write("notes.txt", "new\n");

    let staged = repo.analyze(Comparison::Staged);
    assert_schema_valid(&staged);
    assert_eq!(staged.outcome, Outcome::Completed);
    let staged_rows: Vec<&str> = staged.files.iter().map(path_of).collect();
    assert_eq!(staged_rows, vec!["parser/src/lib.rs"]);
    assert!(staged.declarations.iter().any(|decl| decl.name == "parse"));

    let worktree = repo.analyze(Comparison::Worktree);
    assert_schema_valid(&worktree);
    assert_eq!(worktree.outcome, Outcome::Completed);
    let rows: Vec<(&str, FileKind)> = worktree.files.iter().map(|row| (path_of(row), row.kind)).collect();
    assert_eq!(rows, vec![("notes.txt", FileKind::Added), ("parser/src/lib.rs", FileKind::UnchangedOnDisk)]);
    // The staged edit undone on disk invents no declaration change.
    assert!(worktree.declarations.is_empty());
    assert!(worktree.files[1].staging.as_ref().is_some_and(|staging| staging.staged && staging.staged_entry.is_some()));
    assert!(worktree.limits.iter().any(|limit| limit.code == LimitCode::UnsupportedFormat));
}

#[test]
fn analyze_failed_comparisons_are_never_empty_successes() {
    let (repo, _, head) = workspace_history();
    let report = repo.analyze(Comparison::Commits { base: "no-such-branch".into(), head });
    assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Failed);
    assert_eq!(report.exit_code(), 1);
    assert!(report.comparison.comparison_id.is_none());
    assert!(report.has_diagnostic(DiagnosticCode::RevisionNotFound));

    let outside = tempfile::tempdir().unwrap();
    let report = change_detection::analyze(&AnalysisRequest::new(outside.path(), Comparison::Worktree));
    assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Failed);
    assert!(report.has_diagnostic(DiagnosticCode::NotARepository));
}

fn reference(changed: &str, reader: TestReader, transclusion: &[&str]) -> TestInputReference {
    TestInputReference {
        changed_path: changed.as_bytes().to_vec(),
        reader_path: b"src/lib.rs".to_vec(),
        line: 9,
        package: "parser".to_owned(),
        reader,
        transclusion: transclusion.iter().map(|step| step.as_bytes().to_vec()).collect(),
    }
}

#[test]
fn analyze_binds_matching_test_input_facts_to_each_side() {
    let repo = Repo::new();
    repo.write("Cargo.toml", PARSER_MANIFEST);
    repo.write("src/lib.rs", "pub fn f() {}\n");
    repo.write("docs/index.md", "# Index\n");
    repo.write("docs/old.md", "old\n");
    repo.write("docs/embedded.md", "v1\n");
    let base = repo.commit_all("base");
    std::fs::remove_file(repo.root.join("docs/old.md")).unwrap();
    repo.write("docs/embedded.md", "v2\n");
    let head = repo.commit_all("head");

    let comparison = Comparison::Commits { base, head };
    let first = repo.analyze(comparison.clone());
    let id = |side: &Option<change_detection::report::CapturedSide>| side.as_ref().unwrap().inventory_id.clone().unwrap().0;
    let (old_id, new_id) = (id(&first.comparison.base), id(&first.comparison.head));
    let facts = |inventory_id: String, covered: &[&str], references: Vec<TestInputReference>| SideTestInputFacts {
        inventory_id,
        rule: "ci-test-inputs-v1".to_owned(),
        producer: "fixture".to_owned(),
        covered_paths: covered.iter().map(|path| path.as_bytes().to_vec()).collect(),
        references,
    };
    let mut request = AnalysisRequest::new(&repo.root, comparison);
    request.test_input_facts = Some(TestInputFacts {
        sides: vec![
            facts(
                old_id,
                &["docs/embedded.md", "docs/old.md"],
                vec![
                    reference("docs/old.md", TestReader::Binary { target: "parser".into() }, &["docs/index.md"]),
                    reference("docs/embedded.md", TestReader::Test { target: "parser".into(), name: "tests::embeds".into() }, &[]),
                ],
            ),
            facts(new_id, &["docs/embedded.md"], vec![reference("docs/embedded.md", TestReader::Test { target: "parser".into(), name: "tests::embeds".into() }, &[])]),
        ],
    });
    let report = change_detection::analyze(&request);
    assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Completed);
    assert_eq!(report.comparison.test_input_facts.as_ref().map(|facts| facts.supplied), Some(true));
    assert_ne!(report.comparison.comparison_id, first.comparison.comparison_id, "facts are part of the identity");
    let found: Vec<(Side, &str, usize)> = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::TestInput)
        .map(|rel| (rel.side, rel.from.path.as_ref().unwrap().as_utf8().unwrap(), rel.via.len()))
        .collect();
    // The removed input's helper read survives on the old side only.
    assert_eq!(found, vec![(Side::Old, "docs/embedded.md", 0), (Side::Old, "docs/old.md", 1), (Side::New, "docs/embedded.md", 0)]);
    assert!(!report.limits.iter().any(|limit| limit.analysis == change_detection::report::Analysis::TestInput), "{:?}", report.limits);
}

/// A report with its test-input limits as `(code, side)` and its test-input
/// relationships as `(side, changed path)`.
type TestInputResults = (Report, Vec<(LimitCode, Option<SideOrBoth>)>, Vec<(Side, String)>);

fn test_input_results(request: &AnalysisRequest) -> TestInputResults {
    let report = change_detection::analyze(request);
    assert_schema_valid(&report);
    let limits = report.limits.iter().filter(|limit| limit.analysis == Analysis::TestInput).map(|limit| (limit.code, limit.side)).collect();
    let relationships = report
        .relationships
        .iter()
        .filter(|rel| rel.origin == Origin::TestInput)
        .map(|rel| (rel.side, rel.from.path.as_ref().unwrap().as_utf8().unwrap().to_owned()))
        .collect();
    (report, limits, relationships)
}

fn supplied(inventory_id: &str, rule: &str, covered: &[&str], references: Vec<TestInputReference>) -> SideTestInputFacts {
    SideTestInputFacts {
        inventory_id: inventory_id.to_owned(),
        rule: rule.to_owned(),
        producer: "fixture".to_owned(),
        covered_paths: covered.iter().map(|path| path.as_bytes().to_vec()).collect(),
        references,
    }
}

fn inventory_id(side: &Option<change_detection::report::CapturedSide>) -> String {
    side.as_ref().unwrap().inventory_id.clone().unwrap().0
}

#[test]
fn analyze_test_input_facts_bind_both_sides_of_one_commit() {
    let repo = Repo::new();
    repo.write("Cargo.toml", PARSER_MANIFEST);
    repo.write("src/lib.rs", "#[test]\nfn embeds() { let _ = include_str!(\"../docs/embedded.md\"); }\n");
    repo.write("docs/embedded.md", "v1\n");
    repo.commit_all("base");
    repo.git(&["tag", "same"]);
    let comparison = Comparison::Commits { base: "main".into(), head: "same".into() };
    let first = repo.analyze(comparison.clone());
    let id = inventory_id(&first.comparison.base);
    assert_eq!(id, inventory_id(&first.comparison.head), "two names for one commit capture one identity");
    const RULE: &str = "ci-test-inputs-v1";
    let run = |sides: Option<Vec<SideTestInputFacts>>| {
        let mut request = AnalysisRequest::new(&repo.root, comparison.clone());
        request.test_input_facts = sides.map(|sides| TestInputFacts { sides });
        test_input_results(&request)
    };

    // One supported set, or two copies of it, describes both sides.
    for copies in [1, 2] {
        let (report, limits, relationships) = run(Some(vec![supplied(&id, RULE, &[], Vec::new()); copies]));
        assert_eq!(report.outcome, Outcome::Completed);
        assert!(report.files.is_empty(), "{:?}", report.files);
        assert!(relationships.is_empty(), "{relationships:?}");
        assert!(limits.is_empty(), "{copies} copies: {limits:?}");
    }

    // An unsupported rule reaches rule validation on both sides.
    let (_, limits, relationships) = run(Some(vec![supplied(&id, "other-rule", &[], Vec::new())]));
    assert!(relationships.is_empty());
    assert_eq!(
        limits,
        vec![
            (LimitCode::TestInputFactsUnsupported, Some(SideOrBoth::Old)),
            (LimitCode::TestInputFactsUnsupported, Some(SideOrBoth::New)),
        ]
    );

    // Controls: an unrelated identity is stale and leaves each side missing;
    // no facts at all is one both-sides missing limit.
    let (_, limits, _) = run(Some(vec![supplied(&"0".repeat(64), RULE, &[], Vec::new())]));
    assert_eq!(
        limits,
        vec![
            (LimitCode::TestInputFactsMissing, Some(SideOrBoth::Old)),
            (LimitCode::TestInputFactsMissing, Some(SideOrBoth::New)),
            (LimitCode::TestInputFactsStale, None),
        ]
    );
    let (_, limits, _) = run(None);
    assert_eq!(limits, vec![(LimitCode::TestInputFactsMissing, Some(SideOrBoth::Both))]);
}

/// A side identity is bound to what was captured, not to file content alone:
/// an empty child commit has its parent's tree, and a clean index or worktree
/// has `HEAD`'s files, yet each reports its own `inventory_id`.
#[test]
fn analyze_test_input_facts_match_inventory_ids_not_equal_content() {
    let repo = Repo::new();
    repo.write("Cargo.toml", PARSER_MANIFEST);
    repo.write("src/lib.rs", "#[test]\nfn embeds() { let _ = include_str!(\"../docs/embedded.md\"); }\n");
    repo.write("docs/embedded.md", "v1\n");
    let base = repo.commit_all("base");
    repo.git(&["commit", "-q", "--allow-empty", "-m", "rerun validation"]);
    let head = repo.git(&["rev-parse", "HEAD"]);
    assert_eq!(repo.git(&["rev-parse", &format!("{base}^{{tree}}")]), repo.git(&["rev-parse", "HEAD^{tree}"]));
    const RULE: &str = "ci-test-inputs-v1";

    for comparison in [Comparison::Commits { base: base.clone(), head: head.clone() }, Comparison::Staged, Comparison::Worktree] {
        let first = repo.analyze(comparison.clone());
        assert!(first.files.is_empty(), "{comparison:?}: {:?}", first.files);
        let (old_id, new_id) = (inventory_id(&first.comparison.base), inventory_id(&first.comparison.head));
        assert_ne!(old_id, new_id, "{comparison:?}: equal content still has distinct side identities");
        let run = |ids: &[&str]| {
            let mut request = AnalysisRequest::new(&repo.root, comparison.clone());
            request.test_input_facts =
                Some(TestInputFacts { sides: ids.iter().map(|id| supplied(id, RULE, &[], Vec::new())).collect() });
            test_input_results(&request)
        };

        // Only the base's set: the new side has no matching facts.
        let (report, limits, _) = run(&[&old_id]);
        assert_eq!(report.outcome, Outcome::Completed, "{comparison:?}");
        assert_eq!(limits, vec![(LimitCode::TestInputFactsMissing, Some(SideOrBoth::New))], "{comparison:?}");

        // One set per reported identity clears the limit.
        let (report, limits, relationships) = run(&[&old_id, &new_id]);
        assert_eq!(report.outcome, Outcome::Completed, "{comparison:?}");
        assert!(limits.is_empty(), "{comparison:?}: {limits:?}");
        assert!(relationships.is_empty(), "{comparison:?}: {relationships:?}");
    }
}

#[test]
fn analyze_test_input_facts_bind_each_distinct_side_in_every_mode() {
    let repo = Repo::new();
    repo.write("Cargo.toml", PARSER_MANIFEST);
    repo.write("src/lib.rs", "#[test]\nfn embeds() { let _ = include_str!(\"../docs/embedded.md\"); }\n");
    repo.write("docs/embedded.md", "v1\n");
    let base = repo.commit_all("base");
    repo.write("docs/embedded.md", "v2\n");
    let head = repo.commit_all("head");
    let embeds = || vec![reference("docs/embedded.md", TestReader::Test { target: "parser".into(), name: "embeds".into() }, &[])];
    let check = |comparison: Comparison| {
        let first = repo.analyze(comparison.clone());
        let (old_id, new_id) = (inventory_id(&first.comparison.base), inventory_id(&first.comparison.head));
        assert_ne!(old_id, new_id, "{comparison:?}");
        let mut request = AnalysisRequest::new(&repo.root, comparison.clone());
        request.test_input_facts = Some(TestInputFacts {
            sides: vec![
                supplied(&old_id, "ci-test-inputs-v1", &["docs/embedded.md"], embeds()),
                supplied(&new_id, "ci-test-inputs-v1", &["docs/embedded.md"], embeds()),
            ],
        });
        let (report, limits, relationships) = test_input_results(&request);
        assert_eq!(report.outcome, Outcome::Completed, "{comparison:?}");
        assert!(limits.is_empty(), "{comparison:?}: {limits:?}");
        assert_eq!(
            relationships,
            vec![(Side::Old, "docs/embedded.md".to_owned()), (Side::New, "docs/embedded.md".to_owned())],
            "{comparison:?}"
        );
    };

    check(Comparison::Commits { base, head: head.clone() });
    repo.git(&["reset", "-q", "--soft", "HEAD~1"]);
    check(Comparison::Staged);
    repo.git(&["reset", "-q"]);
    check(Comparison::Worktree);
}

#[test]
fn analyze_malformed_data_file_keeps_its_row_and_other_results() {
    let repo = Repo::new();
    repo.write("a.json", "{\"k\": 1}\n");
    repo.write("b.yaml", "k: 1\n");
    let base = repo.commit_all("base");
    // A duplicate key holding a sentinel value; the other file changes cleanly.
    repo.write("a.json", "{\"k\": \"SENTINEL-VALUE\", \"k\": 2}\n");
    repo.write("b.yaml", "k: 2\n");
    let head = repo.commit_all("head");
    let report = repo.analyze(Comparison::Commits { base, head });
    let json = assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Completed);
    let rows: Vec<(&str, FileAnalysis)> = report.files.iter().map(|row| (path_of(row), row.analysis)).collect();
    assert_eq!(rows, vec![("a.json", FileAnalysis::FileLevel), ("b.yaml", FileAnalysis::Yaml)]);
    assert!(report.limits.iter().any(|limit| limit.code == LimitCode::StructuredComparisonUnavailable
        && limit.path.as_ref().and_then(|path| path.as_utf8()) == Some("a.json")));
    assert!(report.has_diagnostic(DiagnosticCode::DuplicateKey));
    let keys: Vec<(&str, &[String])> = report
        .config_changes
        .iter()
        .map(|change| (change.new_path.as_ref().unwrap().as_utf8().unwrap(), change.key.as_slice()))
        .collect();
    assert_eq!(keys, vec![("b.yaml", ["k".to_owned()].as_slice())]);
    assert!(!json.to_string().contains("SENTINEL-VALUE"));
}

#[cfg(unix)]
#[test]
fn analyze_type_replacement_analyzes_the_regular_file_side() {
    let repo = Repo::new();
    repo.write("conf.toml", "a = 1\n");
    let base = repo.commit_all("base");
    std::fs::remove_file(repo.root.join("conf.toml")).unwrap();
    std::os::unix::fs::symlink("elsewhere.toml", repo.root.join("conf.toml")).unwrap();
    let head = repo.commit_all("head");
    let report = repo.analyze(Comparison::Commits { base, head });
    assert_schema_valid(&report);
    assert_eq!(report.outcome, Outcome::Completed);
    assert_eq!(report.files.len(), 1);
    assert_eq!(report.files[0].kind, FileKind::TypeChanged);
    // Only the old side is a regular file: its keys are reported as removed.
    assert!(report.config_changes.iter().all(|change| change.old_path.is_some() && change.new_path.is_none()));
    assert!(!report.config_changes.is_empty());
}
