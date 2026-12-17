//! The in-process repository report: Tree Hugger's facts mapped into the
//! three brackets, each changed package's seam decision, build-input
//! attribution, coverage, the fatal error mapping, and byte-stable output.
//!
//! Fixtures are Cargo workspaces committed with `git2` on an explicit
//! `main` branch; each package is `<area>/lib`, so its area is `<area>`.
//! The worktree edits are applied once per test and compared against
//! `HEAD`.

use std::path::Path;

use darkmatter::blast_radius::{
    BlastRadiusError, BlastRadiusOptions, BlastRadiusReport, BlastRadiusRequest, Bracket, BracketEntry,
    CoverageReason, CoverageRecord, DocumentReasonKind, CoverageScope, CoverageStatus, EntryReason, FileAnalysis, FileChangeStatus,
    InProcessProvider, InvalidBaseReason, RunKind, RunStatus, SeamState, SeamTriggerKind, Selector, Stage,
    WitnessKind, blast_radius, blast_radius_with,
};
use sniff::filesystem::git::ChangedBase;
use tempfile::TempDir;

const MAIN: &str = "refs/heads/main";

fn signature() -> git2::Signature<'static> {
    git2::Signature::now("brackets fixture", "fixture@example.com").unwrap()
}

fn write(root: &Path, relative: &str, contents: &str) {
    let full = root.join(relative);
    std::fs::create_dir_all(full.parent().unwrap()).unwrap();
    std::fs::write(full, contents).unwrap();
}

/// A repository on `main` with `files` committed.
fn committed(files: &[(String, String)]) -> TempDir {
    let dir = TempDir::new().unwrap();
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(MAIN);
    let repo = git2::Repository::init_opts(dir.path(), &opts).unwrap();
    let mut index = repo.index().unwrap();
    for (path, contents) in files {
        write(dir.path(), path, contents);
        index.add_path(Path::new(path)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    repo.commit(Some(MAIN), &signature(), &signature(), "fixture", &tree, &[]).unwrap();
    dir
}

fn manifest(name: &str, dependencies: &[&str], extra: &str) -> String {
    let mut text = format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
    if !dependencies.is_empty() {
        text.push_str("\n[dependencies]\n");
        for dependency in dependencies {
            text.push_str(&format!("{dependency} = {{ path = \"../../{dependency}/lib\" }}\n"));
        }
    }
    text.push_str(extra);
    text
}

/// `(name, dependencies, extra manifest text, files below the package)`.
type PackageSpec<'a> = (&'a str, &'a [&'a str], &'a str, &'a [(&'a str, &'a str)]);

fn workspace(packages: &[PackageSpec<'_>], extra: &[(&str, &str)]) -> Vec<(String, String)> {
    let members: Vec<String> = packages.iter().map(|(name, ..)| format!("\"{name}/lib\"")).collect();
    let mut files = vec![(
        "Cargo.toml".to_owned(),
        format!("[workspace]\nmembers = [{}]\nresolver = \"2\"\n", members.join(", ")),
    )];
    for (name, dependencies, extra, sources) in packages {
        files.push((format!("{name}/lib/Cargo.toml"), manifest(name, dependencies, extra)));
        for (path, contents) in *sources {
            files.push((format!("{name}/lib/{path}"), (*contents).to_owned()));
        }
    }
    files.extend(extra.iter().map(|(path, contents)| ((*path).to_owned(), (*contents).to_owned())));
    files
}

fn request(root: &Path, base: ChangedBase) -> BlastRadiusRequest {
    BlastRadiusRequest {
        checkout: root.to_path_buf(),
        relative_roots_from: root.to_path_buf(),
        options: BlastRadiusOptions { base, document_roots: Some(Vec::new()), ..BlastRadiusOptions::default() },
    }
}

fn uncached_report(root: &Path) -> BlastRadiusReport {
    blast_radius_with(&InProcessProvider::uncached(), &request(root, ChangedBase::Head)).unwrap()
}

fn entry<'r>(report: &'r BlastRadiusReport, bracket: Bracket, run: RunKind, name: &str) -> &'r BracketEntry {
    report
        .brackets
        .iter()
        .find(|entry| entry.bracket == bracket && entry.run == run && entry.package.name == name)
        .unwrap_or_else(|| panic!("no {bracket:?} {run:?} entry for {name}: {:#?}", report.brackets))
}

fn has_entry(report: &BlastRadiusReport, bracket: Bracket, name: &str) -> bool {
    report.brackets.iter().any(|entry| entry.bracket == bracket && entry.package.name == name)
}

const SIG: &str = "pub fn api(value: u32) -> u32 {\n    value + 1\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn api_works() {\n        assert_eq!(super::api(1), 2);\n    }\n}\n";
const BODY: &str = "pub fn helper() -> u32 {\n    1\n}\n";
const ALIAS: &str = "pub mod api {\n    pub fn first() {}\n    pub fn second() {}\n}\n\npub use api::first as entry;\n";
const ITEST: &str = "#[test]\nfn integration() {\n    assert_eq!(1 + 1, 2);\n}\n";
const LIMITED: &str = "pub mod inner {\n    pub fn value() -> u32 {\n        1\n    }\n}\n\npub use inner::*;\n";
const EMBED: &str = "pub const TEMPLATE: &str = include_str!(\"../templates/diagnostic.md\");\n";
const AREA_JUSTFILE: &str = "# The area's recipes.\ntest *args=\"\":\n    @just _test_all \"sig\" {{args}}\n\nlint:\n    @just _lint sig\n";

/// Every seam trigger in its own package, a body-only edit, an added test,
/// an incompletely inspected package, and their dependents.
fn seam_workspace() -> TempDir {
    let packages: &[PackageSpec<'_>] = &[
        ("sig", &[], "", &[("src/lib.rs", SIG)]),
        ("body", &[], "", &[("src/lib.rs", BODY)]),
        ("alias", &[], "", &[("src/lib.rs", ALIAS)]),
        ("itest", &[], "", &[("src/lib.rs", "pub fn itest() {}\n"), ("tests/it.rs", ITEST)]),
        ("added", &[], "", &[("src/lib.rs", "pub fn added() {}\n"), ("tests/it.rs", ITEST)]),
        ("golden", &[], "", &[("src/lib.rs", "pub fn golden() {}\n"), ("tests/snapshots/out.snap", "old output\n")]),
        ("embed", &[], "", &[("src/lib.rs", EMBED), ("templates/diagnostic.md", "Error: {{ message }}\n")]),
        ("limited", &[], "", &[("src/lib.rs", LIMITED)]),
        ("app", &["sig"], "", &[("src/lib.rs", "pub fn app() {}\n"), (
            "tests/app.rs",
            "#[test]\nfn app_calls() {\n    assert_eq!(sig::api(1), 2);\n}\n",
        )]),
        ("custom", &["sig"], "\n[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n", &[
            ("src/lib.rs", "pub fn custom() {}\n"),
            ("tests/custom.rs", "#[test]\nfn custom_calls() {\n    assert_eq!(sig::api(1), 2);\n}\n\nfn main() {}\n"),
        ]),
        ("reader", &["body"], "", &[("src/lib.rs", "pub fn read() -> u32 {\n    body::helper()\n}\n")]),
        ("viewer", &["limited"], "", &[("src/lib.rs", "pub fn view() -> u32 {\n    limited::value()\n}\n")]),
    ];
    let repo = committed(&workspace(packages, &[("sig/justfile", AREA_JUSTFILE)]));
    let root = repo.path();
    write(root, "sig/lib/src/lib.rs", &SIG.replace("api(value: u32)", "api(value: u32, step: u32)").replace("value + 1", "value + step").replace("api(1)", "api(1, 1)"));
    write(root, "body/lib/src/lib.rs", &BODY.replace("    1\n", "    2 - 1\n"));
    write(root, "alias/lib/src/lib.rs", &ALIAS.replace("api::first as entry", "api::second as entry"));
    write(root, "itest/lib/tests/it.rs", &ITEST.replace("1 + 1", "2 + 0"));
    write(root, "added/lib/tests/it.rs", &format!("{ITEST}\n#[test]\nfn another() {{}}\n"));
    write(root, "golden/lib/tests/snapshots/out.snap", "new output\n");
    write(root, "embed/lib/templates/diagnostic.md", "Error: {{ message }} (see the docs)\n");
    write(root, "limited/lib/src/lib.rs", &LIMITED.replace("        1\n", "        2 - 1\n"));
    repo
}

/// `(package, expected state, expected (trigger, path)s)`.
type SeamCase<'a> = (&'a str, SeamState, &'a [(SeamTriggerKind, &'a str)]);

#[test]
fn each_seam_trigger_changes_its_package_and_a_body_edit_or_added_test_does_not() {
    let repo = seam_workspace();

    let report = uncached_report(repo.path());

    let cases: &[SeamCase<'_>] = &[
        ("sig", SeamState::Changed, &[(SeamTriggerKind::ExportedDeclaration, "sig/lib/src/lib.rs")]),
        ("alias", SeamState::Changed, &[(SeamTriggerKind::PublicReexport, "alias/lib/src/lib.rs")]),
        ("itest", SeamState::Changed, &[(SeamTriggerKind::IntegrationTest, "itest/lib/tests/it.rs")]),
        ("golden", SeamState::Changed, &[(SeamTriggerKind::GoldenInput, "golden/lib/tests/snapshots/out.snap")]),
        ("embed", SeamState::Changed, &[(SeamTriggerKind::ShippedEmbed, "embed/lib/templates/diagnostic.md")]),
        ("body", SeamState::Unchanged, &[]),
        ("added", SeamState::Unchanged, &[]),
        ("limited", SeamState::Undetermined, &[]),
    ];
    for (name, state, triggers) in cases {
        let full = entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, name);
        assert_eq!((full.status, full.reason), (RunStatus::Proposed, None), "{name}");
        let seam = full.seam.as_ref().unwrap_or_else(|| panic!("{name} has no seam"));
        assert_eq!(seam.state, *state, "{name}: {seam:?}");
        let found: Vec<_> = seam.triggers.iter().map(|trigger| (trigger.kind, trigger.path.as_str())).collect();
        assert_eq!(found, *triggers, "{name}");
    }
    let sig = &entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "sig").seam.as_ref().unwrap().triggers[0];
    assert_eq!(sig.declaration.as_deref(), Some("sig::api"));
    assert!(report.coverage.contains(&CoverageRecord {
        stage: Stage::Declarations,
        scope: CoverageScope::Package { manifest: "limited/lib/Cargo.toml".to_owned() },
        status: CoverageStatus::Limited,
        reason: Some(CoverageReason::ExportsLimited),
    }));

    // Bracket 1: the changed test reached from `api`, under its area's
    // recipe; a package without one has no launch directory.
    let sig = entry(&report, Bracket::ChangedSymbols, RunKind::Narrowed, "sig");
    assert_eq!(sig.launch_directory.as_deref(), Some("sig"));
    assert_eq!(sig.package.area.as_deref(), Some("sig"));
    let filters: Vec<_> = sig
        .candidates
        .iter()
        .map(|candidate| match &candidate.selector {
            Selector::Nextest(nextest) => (candidate.distance, nextest.filter.clone().unwrap()),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(filters, [(Some(0), "package(=sig) & kind(lib) & binary(=sig) & test(=tests::api_works)".to_owned())]);
    assert_eq!(entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "body").launch_directory, None);
}

#[test]
fn dependents_run_only_behind_a_changed_seam() {
    let repo = seam_workspace();

    let report = uncached_report(repo.path());

    // A changed signature: the consumer's test that uses it is proposed.
    let app = entry(&report, Bracket::Dependents, RunKind::Narrowed, "app");
    assert_eq!((app.status, app.reason), (RunStatus::Proposed, None));
    let names: Vec<_> = app
        .candidates
        .iter()
        .filter_map(|candidate| match &candidate.selector {
            Selector::Nextest(nextest) => nextest.test_name.clone(),
            Selector::Unplaced { .. } => None,
        })
        .collect();
    assert_eq!(names, ["app_calls"]);

    // A consumer whose only use is in a custom-harness target has no
    // trusted selector.
    let custom = entry(&report, Bracket::Dependents, RunKind::Narrowed, "custom");
    assert_eq!((custom.status, custom.reason), (RunStatus::NeedsReview, Some(EntryReason::NoTrustedSelector)));
    assert!(custom.candidates.iter().all(|candidate| matches!(candidate.selector, Selector::Unplaced { .. })));
    assert!(!custom.candidates.is_empty());

    // A body-only edit leaves the dependent skipped; an undetermined seam
    // leaves it for review.
    let reader = entry(&report, Bracket::Dependents, RunKind::Narrowed, "reader");
    assert_eq!((reader.status, reader.reason), (RunStatus::Skipped, Some(EntryReason::SeamUnchanged)));
    assert!(reader.candidates.is_empty());
    let viewer = entry(&report, Bracket::Dependents, RunKind::Narrowed, "viewer");
    assert_eq!((viewer.status, viewer.reason), (RunStatus::NeedsReview, Some(EntryReason::EvidenceIncomplete)));
    assert!(report.coverage.contains(&CoverageRecord {
        stage: Stage::Dependents,
        scope: CoverageScope::Repository,
        status: CoverageStatus::Skipped,
        reason: Some(CoverageReason::OutsideRepository),
    }));
}

#[test]
fn a_workspace_dependency_and_a_lockfile_attribute_members_or_leave_them_for_review() {
    let workspace = "[workspace]\nmembers = [\"a/lib\", \"b/lib\"]\nresolver = \"2\"\n\n\
[workspace.dependencies]\nserde = \"1\"\nitoa = \"1\"\n";
    let member = |name: &str, key: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n{key} = {{ workspace = true }}\n")
    };
    let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"b\"\nversion = \"0.1.0\"\n";
    let files: Vec<(String, String)> = [
        ("Cargo.toml", workspace.to_owned()),
        ("Cargo.lock", lock.to_owned()),
        ("a/lib/Cargo.toml", member("a", "serde")),
        ("a/lib/src/lib.rs", "pub fn a() {}\n".to_owned()),
        ("b/lib/Cargo.toml", member("b", "itoa")),
        ("b/lib/src/lib.rs", "pub fn b() {}\n".to_owned()),
    ]
    .into_iter()
    .map(|(path, contents)| (path.to_owned(), contents))
    .collect();
    let repo = committed(&files);
    write(repo.path(), "Cargo.toml", &workspace.replace("serde = \"1\"", "serde = \"1.0.200\""));
    write(repo.path(), "Cargo.lock", &format!("# edited by hand\n{lock}"));

    let report = uncached_report(repo.path());

    let a = entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "a");
    assert_eq!((a.status, a.reason), (RunStatus::Proposed, None), "the inherited entry changed");
    let b = entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "b");
    assert_eq!((b.status, b.reason), (RunStatus::NeedsReview, Some(EntryReason::EvidenceIncomplete)), "the lockfile clears nobody");
    assert!(b.seam.is_none());
    assert_eq!(report.brackets.iter().filter(|entry| entry.package.name == "b").count(), 1);
}

#[test]
fn a_clean_comparison_reports_what_it_searched() {
    let repo = committed(&workspace(&[("kit", &[], "", &[("src/lib.rs", "pub fn kit() {}\n")])], &[]));
    let database = TempDir::new().unwrap();
    let _db = test_toolkit::EnvGuard::set_safe("TREE_HUGGER_DB", database.path().join("cache.db"));

    let report = blast_radius(&request(repo.path(), ChangedBase::Head)).unwrap();

    assert!(report.changes.is_empty() && report.brackets.is_empty() && report.documents.is_empty());
    assert_eq!(report.base.requested, "head");
    assert_eq!(report.base.commit.as_ref().map(String::len), Some(40));
    for stage in [Stage::Changes, Stage::Declarations, Stage::References, Stage::InputReads, Stage::Dependents] {
        let searched = CoverageRecord { stage, scope: CoverageScope::Repository, status: CoverageStatus::Searched, reason: None };
        assert!(report.coverage.contains(&searched), "{stage:?}: {:?}", report.coverage);
    }
}

#[test]
fn a_partial_comparison_keeps_every_file_and_says_what_was_not_searched() {
    let repo = committed(&workspace(
        &[("kit", &[], "", &[("src/lib.rs", "pub fn kit() {}\n"), ("src/Legacy.java", "class Legacy {}\n"), ("notes.md", "# Notes\n")])],
        &[],
    ));
    write(repo.path(), "kit/lib/src/Legacy.java", "class Legacy { int x; }\n");
    write(repo.path(), "kit/lib/notes.md", "# Notes, edited\n");
    let database = TempDir::new().unwrap();
    let _db = test_toolkit::EnvGuard::set_safe("TREE_HUGGER_DB", database.path().join("cache.db"));

    let report = blast_radius(&request(repo.path(), ChangedBase::Head)).unwrap();

    let rows: Vec<_> = report
        .changes
        .iter()
        .map(|row| (row.current.as_ref().unwrap().path.as_str(), row.status, row.language.as_deref(), row.analysis))
        .collect();
    assert_eq!(rows, [
        ("kit/lib/notes.md", FileChangeStatus::Modified, None, FileAnalysis::NotSource),
        ("kit/lib/src/Legacy.java", FileChangeStatus::Modified, Some("java"), FileAnalysis::GrammarUnavailable),
    ]);
    assert_eq!(report.changes[0].current.as_ref().unwrap().owner.as_ref().unwrap().manifest, "kit/lib/Cargo.toml");
    let java = CoverageScope::Path { path: "kit/lib/src/Legacy.java".to_owned() };
    for (stage, status, reason) in [
        (Stage::Declarations, CoverageStatus::Limited, CoverageReason::GrammarUnavailable),
        (Stage::References, CoverageStatus::Skipped, CoverageReason::UnsupportedLanguage),
    ] {
        let record = CoverageRecord { stage, scope: java.clone(), status, reason: Some(reason) };
        assert!(report.coverage.contains(&record), "{record:?} in {:?}", report.coverage);
    }
    let kit = entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "kit");
    assert!(kit.candidates.is_empty(), "a full run names no test");
    assert_eq!(kit.seam.as_ref().unwrap().state, SeamState::Undetermined, "the Java file was not compared");
    assert!(!has_entry(&report, Bracket::ChangedSymbols, "kit"));
}

#[test]
fn a_missing_checkout_or_base_is_a_fatal_error() {
    let outside = TempDir::new().unwrap();
    let error = blast_radius_with(&InProcessProvider::uncached(), &request(outside.path(), ChangedBase::Head)).unwrap_err();
    assert_eq!(error, BlastRadiusError::NoCheckout { path: outside.path().to_path_buf() });
    assert_eq!(error.code(), "blast-radius/no-checkout");

    let repo = committed(&[("README.md".to_owned(), "# r\n".to_owned())]);
    let base = ChangedBase::Reference("no-such-ref".to_owned());
    let error = blast_radius_with(&InProcessProvider::uncached(), &request(repo.path(), base)).unwrap_err();
    assert_eq!(error, BlastRadiusError::InvalidBase {
        requested: "no-such-ref".to_owned(),
        reason: InvalidBaseReason::UnresolvedReference,
    });
}

#[test]
fn a_normalized_report_serializes_to_the_same_bytes_whatever_the_collection_order() {
    let repo = seam_workspace();
    let report = uncached_report(repo.path());
    let bytes = serde_json::to_string(&report).unwrap();

    let mut shuffled = report.clone();
    shuffled.changes.reverse();
    shuffled.brackets.reverse();
    shuffled.coverage.reverse();
    for entry in &mut shuffled.brackets {
        entry.candidates.reverse();
    }

    assert_eq!(serde_json::to_string(&shuffled.normalized()).unwrap(), bytes);
}

/// The documents stage and the reader scan share one passive graph: a
/// default-root document that links the changed file is listed, its stale
/// `blast-radius` entry is a finding, and a test that embeds an unchanged
/// page transcluding the changed file is reached through that chain.
#[test]
fn documents_and_transcluded_test_reads_come_from_the_same_report() {
    const READS_PAGE: &str =
        "#[test]\nfn renders_page() {\n    assert!(include_str!(\"fixtures/page.md\").contains(\"::file\"));\n}\n";
    const GUIDE: &str = "---\nblast-radius:\n  - kit/lib/src/lib.rs#gone\n---\n\n# Guide\n\nSee [the part](../kit/lib/tests/fixtures/part.md).\n";
    let repo = committed(&workspace(
        &[("kit", &[], "", &[
            ("src/lib.rs", "pub fn kit() {}\n"),
            ("tests/page.rs", READS_PAGE),
            ("tests/fixtures/page.md", "# Page\n\n::file ./part.md\n"),
            ("tests/fixtures/part.md", "Old part.\n"),
        ])],
        &[("docs/guide.md", GUIDE)],
    ));
    let root = repo.path();
    write(root, "kit/lib/tests/fixtures/part.md", "New part.\n");
    let mut request = request(root, ChangedBase::Head);
    request.options.document_roots = None;

    let report = blast_radius_with(&InProcessProvider::uncached(), &request).unwrap();

    let guide = report.documents.iter().find(|row| row.path == "docs/guide.md").unwrap_or_else(|| panic!("{:#?}", report.documents));
    assert!(
        guide.reasons.iter().any(|reason| reason.kind == DocumentReasonKind::Link
            && reason.matched_path.as_deref() == Some("kit/lib/tests/fixtures/part.md")),
        "{:#?}",
        guide.reasons
    );
    assert!(
        report.diagnostics.iter().any(|diagnostic| diagnostic.code == "blast-radius/missing-symbol"),
        "{:#?}",
        report.diagnostics
    );
    assert!(report.coverage.iter().any(|record| record.stage == Stage::Documents), "{:#?}", report.coverage);

    let candidates: Vec<_> = report
        .brackets
        .iter()
        .filter(|entry| entry.package.name == "kit")
        .flat_map(|entry| &entry.candidates)
        .filter(|candidate| candidate.evidence.iter().any(|witness| witness.kind == WitnessKind::Transclusion))
        .collect();
    assert!(
        candidates.iter().any(|candidate| candidate.source.path == "kit/lib/tests/page.rs"),
        "{:#?}",
        report.brackets
    );
}
