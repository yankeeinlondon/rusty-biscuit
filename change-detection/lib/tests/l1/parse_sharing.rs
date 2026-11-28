//! Parse sharing through the public pipeline: every reader of one report
//! (Cargo module discovery, declaration comparison, the configuration diff,
//! the Cargo readers, documentation matching) shares one parse per distinct
//! content, across sides and targets. The parse log is recorded by each
//! extractor itself, so a reader that bypasses its cache shows up as a
//! repeated entry.

use change_detection::report::{DeclarationChangeKind, Report, TargetKind, TestChangeKind, TestTarget};
use change_detection::testing::{ParseLog, Parser, analyze_recording_parses};
use change_detection::{AnalysisRequest, Comparison};

use crate::common::{Repo, assert_schema_valid};
use crate::declaration_spans::{change, flags};

const MANIFEST: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// Commit `base`, then apply `head` on top, and analyze the two commits
/// with the parse log recording.
fn analyzed(base: &[(&str, &str)], head: &[(&str, &str)]) -> (Report, ParseLog) {
    let repo = Repo::new();
    for (path, content) in base {
        repo.write(path, content);
    }
    let base = repo.commit_all("base");
    for (path, content) in head {
        repo.write(path, content);
    }
    let head = repo.commit_all("head");
    let request = AnalysisRequest::new(&repo.root, Comparison::Commits { base, head });
    let (report, parses) = analyze_recording_parses(&request);
    assert_schema_valid(&report);
    assert_eq!(report, change_detection::analyze(&request), "recording does not change the report");
    (report, parses)
}

/// The log entries of `parser`, sorted, as text.
fn parsed(parses: &[(Parser, Vec<u8>)], parser: Parser) -> Vec<String> {
    let mut texts: Vec<String> = parses
        .iter()
        .filter(|(kind, _)| *kind == parser)
        .map(|(_, bytes)| String::from_utf8(bytes.clone()).expect("fixture text is UTF-8"))
        .collect();
    texts.sort();
    texts
}

fn sorted(texts: &[&str]) -> Vec<String> {
    let mut texts: Vec<String> = texts.iter().map(|text| (*text).to_owned()).collect();
    texts.sort();
    texts
}

#[test]
fn parse_body_edit_on_a_lib_only_package_parses_each_text_once() {
    let old = "pub fn a() -> u8 {\n    1\n}\n";
    let new = "pub fn a() -> u8 {\n    2\n}\n";
    let (report, parses) = analyzed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", old)], &[("src/lib.rs", new)]);

    assert_eq!(change(&report, "a"), DeclarationChangeKind::Modified);
    let facets = flags(&report, "a");
    assert_eq!((facets.body, facets.signature), (Some(true), Some(false)));
    // Module discovery on each side and declaration comparison read the same
    // two texts; each is extracted exactly once.
    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[old, new]));
    // The unchanged manifest is identical on both sides.
    assert_eq!(parsed(&parses, Parser::Config), sorted(&[MANIFEST]));
}

#[test]
fn parse_module_shared_by_lib_and_test_targets_is_extracted_once_per_content() {
    let lib = "mod shared;\npub fn root() {}\n";
    let it = "#[path = \"../src/shared.rs\"]\nmod shared;\n";
    let old = "pub fn helper() {}\n";
    let new = "pub fn helper() {}\n#[test]\nfn added() {}\n";
    let (report, parses) = analyzed(
        &[("Cargo.toml", MANIFEST), ("src/lib.rs", lib), ("src/shared.rs", old), ("tests/it.rs", it)],
        &[("src/shared.rs", new)],
    );

    // The file is placed in both targets: target context is kept per target
    // while its content is parsed once.
    let added: Vec<_> = report.test_changes.iter().filter(|test| test.name == "added").collect();
    assert_eq!(added.len(), 1, "{:#?}", report.test_changes);
    assert_eq!(added[0].change, TestChangeKind::Added);
    assert_eq!(added[0].package.as_deref(), Some("demo"));
    assert_eq!(
        added[0].targets,
        vec![
            TestTarget { kind: TargetKind::Lib, name: "demo".into() },
            TestTarget { kind: TargetKind::Test, name: "it".into() },
        ]
    );
    assert_eq!(added[0].module_path, Some(vec!["shared".to_owned()]));
    assert_eq!(change(&report, "helper"), DeclarationChangeKind::Unchanged);
    // Unchanged roots appear on both sides' walks, the changed module in two
    // targets' walks and in declaration comparison: one extraction each.
    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[lib, it, old, new]));
}

#[test]
fn parse_manifest_and_document_readers_share_one_parse_across_sides() {
    let bumped = MANIFEST.replace("0.1.0", "0.2.0");
    let readme = "---\nblast_radius:\n  - src/lib.rs\n---\n# Demo\n";
    let (report, parses) = analyzed(
        &[("Cargo.toml", MANIFEST), ("src/lib.rs", "pub fn a() {}\n"), ("README.md", readme)],
        &[("Cargo.toml", &bumped)],
    );

    let keys: Vec<&[String]> = report
        .config_changes
        .iter()
        .filter(|change| change.new_path.as_ref().is_some_and(|path| path.as_bytes() == b"Cargo.toml"))
        .map(|change| change.key.as_slice())
        .collect();
    assert_eq!(keys, vec![["package".to_owned(), "version".to_owned()].as_slice()]);
    // Cargo context and the configuration diff read each manifest text once.
    assert_eq!(parsed(&parses, Parser::Config), sorted(&[MANIFEST, &bumped]));
    // The document is identical on both sides.
    assert_eq!(parsed(&parses, Parser::Documentation), sorted(&[readme]));
    assert_eq!(parsed(&parses, Parser::Rust), Vec::<String>::new());
}
