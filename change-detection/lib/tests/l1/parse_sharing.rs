//! Parse sharing through the public pipeline: every reader of one report
//! (Cargo module discovery, declaration comparison, the configuration diff,
//! the Cargo readers, documentation matching) shares one parse per distinct
//! content, across sides and targets. Detailed Rust extraction is counted
//! separately to catch work outside the changed file set.

use change_detection::report::{
    DeclarationChangeKind, GitPath, LimitCode, Origin, Report, Role, Side, SideOrBoth, TargetKind, TestChangeKind,
    TestTarget,
};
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
    let before = tree_hugger::work_counters();
    let (report, parses) = analyze_recording_parses(&request);
    let work = tree_hugger::work_counters().since(before);
    let count = |parser| parses.iter().filter(|(kind, _)| *kind == parser).count() as u64;
    assert_eq!(work.parser_constructions, count(Parser::Rust));
    assert_eq!(work.definition_captures, count(Parser::RustAnalysis));
    assert_eq!(work.reference_captures, count(Parser::RustAnalysis));
    assert_eq!(work.reexport_extractions, count(Parser::RustAnalysis));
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
    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[old, new]));
    assert_eq!(parsed(&parses, Parser::RustAnalysis), sorted(&[old, new]));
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
    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[lib, it, old, new]));
    assert_eq!(parsed(&parses, Parser::RustAnalysis), sorted(&[old, new]));
}

#[test]
fn parse_cross_package_ordinary_and_build_placements_share_captured_content() {
    let engine = MANIFEST.replace("\"demo\"", "\"engine\"");
    let app = format!("{MANIFEST}\n[[test]]\nname = \"checks\"\npath = \"build.rs\"\n");
    let app_root = "#[cfg(test)] #[path = \"../engine/src/shared.rs\"] mod shared;\nfn main() {}\n";
    let engine_root = "mod shared;\n";
    let path = "engine/src/shared.rs";
    let old = "fn helper() {}\n";
    let new = "fn helper() {}\n#[test]\nfn added() {}\n";
    let (report, parses) = analyzed(
        &[("app/Cargo.toml", &app), ("app/build.rs", app_root), ("engine/Cargo.toml", &engine),
            ("engine/src/lib.rs", engine_root), (path, old)],
        &[(path, new)],
    );
    let identities: Vec<_> = report.test_changes.iter().map(|test| {
        assert_eq!(test.name, "added");
        assert_eq!(test.change, TestChangeKind::Added);
        assert_eq!(test.old_path, None);
        assert_eq!(test.new_path, Some(GitPath::from(path)));
        assert_eq!(test.module_path.as_deref(), Some(&["shared".to_owned()][..]));
        assert_eq!(test.targets.len(), 1);
        (test.package.as_deref(), test.targets[0].kind, test.targets[0].name.as_str())
    }).collect();
    assert_eq!(identities, [
        (Some("demo"), TargetKind::Test, "checks"),
        (Some("engine"), TargetKind::Lib, "engine"),
    ]);
    assert_eq!(report.declarations.len(), 2);
    let helper = report.declarations.iter().find(|decl| decl.name == "helper").expect("helper");
    assert_eq!(helper.roles, [Role::Production, Role::Test]);
    assert_eq!(change(&report, "helper"), DeclarationChangeKind::Unchanged);
    let placement_limits: Vec<_> = report.limits.iter()
        .filter(|limit| limit.path.as_ref().is_some_and(|p| p.as_bytes() == path.as_bytes()))
        .filter(|limit| matches!(limit.code, LimitCode::BuildScript | LimitCode::ConditionalCompilation
            | LimitCode::TargetUnknown | LimitCode::ModulePathUnknown))
        .map(|limit| (limit.code, limit.side))
        .collect();
    assert_eq!(placement_limits, [
        (LimitCode::ConditionalCompilation, Some(SideOrBoth::Both)),
        (LimitCode::BuildScript, Some(SideOrBoth::Both)),
    ]);
    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[app_root, engine_root, old, new]));
    assert_eq!(parsed(&parses, Parser::RustAnalysis), sorted(&[old, new]));
}

#[test]
fn parse_independent_ordinary_and_build_descendants_use_only_module_syntax() {
    let ordinary_root = "mod ordinary_leaf;\npub fn unrelated() {}\n";
    let build_root = "mod build_leaf;\nfn main() {}\n";
    let ordinary = "#[test] fn unrelated_test() {}\n";
    let build = "pub fn setup() {}\n";
    let old = "pub fn focused() -> u8 { 1 }\n";
    let new = "pub fn focused() -> u8 { 2 }\n#[test] fn focused_test() {}\n";
    let (report, parses) = analyzed(
        &[
            ("focus/Cargo.toml", MANIFEST),
            ("focus/src/lib.rs", old),
            ("independent/Cargo.toml", &MANIFEST.replace("demo", "independent")),
            ("independent/src/lib.rs", ordinary_root),
            ("independent/src/ordinary_leaf.rs", ordinary),
            ("independent/build.rs", build_root),
            ("independent/build_leaf.rs", build),
        ],
        &[("focus/src/lib.rs", new)],
    );

    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[ordinary_root, build_root, ordinary, build, old, new]));
    assert_eq!(parsed(&parses, Parser::RustAnalysis), sorted(&[old, new]));
    let mut declarations: Vec<_> = report.declarations.iter().map(|decl| decl.name.as_str()).collect();
    declarations.sort_unstable();
    assert_eq!(declarations, ["focused", "focused_test"]);
    assert_eq!(change(&report, "focused"), DeclarationChangeKind::Modified);
    assert_eq!(change(&report, "focused_test"), DeclarationChangeKind::Added);
    let [test] = &report.test_changes[..] else { panic!("{:#?}", report.test_changes) };
    assert_eq!(test.name, "focused_test");
    assert_eq!(test.change, TestChangeKind::Added);
    assert_eq!(test.package.as_deref(), Some("demo"));
    assert_eq!(test.module_path, Some(Vec::new()));
    assert_eq!(test.targets, [TestTarget { kind: TargetKind::Lib, name: "demo".into() }]);
    assert!(!report.limits.iter().any(|limit| limit.code == LimitCode::BuildScript));
}

#[test]
fn parse_unchanged_alias_can_seed_detailed_comparison_of_the_same_bytes() {
    let old_root = "mod alias;\nfn root() -> u8 { 1 }\n";
    let new_root = "mod alias;\nfn root() -> u8 { 2 }\n";
    let old = "fn detached() -> u8 { 1 }\n";
    let new = "fn detached() -> u8 { 2 }\n";
    let (report, parses) = analyzed(
        &[
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", old_root),
            ("src/alias.rs", old),
            ("z_detached.rs", old),
        ],
        &[("src/lib.rs", new_root), ("z_detached.rs", new)],
    );

    assert_eq!(parsed(&parses, Parser::Rust), sorted(&[old_root, new_root, old, new]));
    assert_eq!(parsed(&parses, Parser::RustAnalysis), sorted(&[old_root, new_root, old, new]));
    assert!(!report.declarations.iter().any(|decl| decl.old_path == Some(GitPath::from("src/alias.rs"))
        || decl.new_path == Some(GitPath::from("src/alias.rs"))));
    assert_eq!(change(&report, "root"), DeclarationChangeKind::Modified);
    let detached = report.declarations.iter().find(|decl| decl.name == "detached").expect("detached");
    assert_eq!(detached.name, "detached");
    let path = Some(GitPath::from("z_detached.rs"));
    assert_eq!(detached.change, DeclarationChangeKind::Modified);
    assert_eq!(detached.old_path, path);
    assert_eq!(detached.new_path, path);
    assert!(report.test_changes.is_empty());
    let unknown_targets: Vec<_> = report.limits.iter()
        .filter(|limit| limit.code == LimitCode::TargetUnknown)
        .map(|limit| (limit.path.as_ref().and_then(GitPath::as_utf8), limit.side))
        .collect();
    assert_eq!(unknown_targets, [
        (Some("z_detached.rs"), Some(SideOrBoth::Old)),
        (Some("z_detached.rs"), Some(SideOrBoth::New)),
    ]);
    let cross_file: Vec<_> = report.limits.iter()
        .filter(|limit| limit.code == LimitCode::CrossFileReference)
        .map(|limit| (limit.path.as_ref().and_then(GitPath::as_utf8), limit.side))
        .collect();
    assert_eq!(cross_file, [(Some("src/lib.rs"), Some(SideOrBoth::Both))]);
}

#[test]
fn parse_json_change_does_not_walk_available_rust_roots() {
    let old = "{\"value\": 1}";
    let new = "{\"value\": 2}";
    let (report, parses) = analyzed(
        &[
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", "mod leaf;"),
            ("src/leaf.rs", "#[test] fn a() {}"),
            ("build.rs", "fn main() {}"),
            ("settings.json", old),
        ],
        &[("settings.json", new)],
    );

    assert_eq!(parsed(&parses, Parser::Config), sorted(&[MANIFEST, old, new]));
    assert!(parsed(&parses, Parser::Rust).is_empty());
    assert!(parsed(&parses, Parser::RustAnalysis).is_empty());
    let [change] = &report.config_changes[..] else { panic!("{:#?}", report.config_changes) };
    assert_eq!(change.key, ["value"]);
    assert_eq!(change.new_path, Some(GitPath::from("settings.json")));
    assert!(report.declarations.is_empty());
    assert!(report.test_changes.is_empty());
    assert!(!report.limits.iter().any(|limit| limit.code == LimitCode::BuildScript));
}

#[test]
fn parse_manifest_and_document_readers_share_one_parse_across_sides() {
    let bumped = MANIFEST.replace("0.1.0", "0.2.0");
    let header = "---\nblast_radius:\n  - Cargo.toml\n  - src/lib.rs\n---\n";
    let readme = &format!("{header}# Demo\n");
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
    // The document is identical on both sides; only its header is read.
    assert_eq!(parsed(&parses, Parser::Documentation), sorted(&[header]));
    let matches: Vec<_> = report.relationships.iter()
        .filter(|rel| rel.origin == Origin::DocumentationDeclared)
        .map(|rel| (rel.side, rel.from.path.as_ref().and_then(GitPath::as_utf8), rel.to.path.as_ref().and_then(GitPath::as_utf8)))
        .collect();
    assert_eq!(matches, [
        (Side::Old, Some("Cargo.toml"), Some("README.md")),
        (Side::New, Some("Cargo.toml"), Some("README.md")),
    ]);
    assert!(parsed(&parses, Parser::Rust).is_empty());
    assert!(parsed(&parses, Parser::RustAnalysis).is_empty());
}
