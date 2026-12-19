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

/// The report of `packages` with `edits` written over the commit (`None`
/// deletes the file).
fn report_of(packages: &[PackageSpec<'_>], edits: &[(&str, Option<&str>)]) -> BlastRadiusReport {
    let repo = committed(&workspace(packages, &[]));
    for (path, contents) in edits {
        match contents {
            Some(contents) => write(repo.path(), path, contents),
            None => std::fs::remove_file(repo.path().join(path)).unwrap(),
        }
    }
    uncached_report(repo.path())
}

/// Every entry as `bracket package run status[/reason]`, then the selected
/// tests (`package:target:test`, `*` for a whole binary) and the uses with
/// no selected test (`path#owner`, `!` when dangling). Comparing the whole
/// list catches an extra entry as well as a missing one.
fn rows(report: &BlastRadiusReport) -> Vec<String> {
    let value = serde_json::to_value(report).unwrap();
    let text = |value: &serde_json::Value| value.as_str().unwrap_or("-").to_owned();
    value["brackets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| {
            let reason = entry["reason"].as_str().map(|reason| format!("/{reason}")).unwrap_or_default();
            let mut row = format!("{} {} {} {}{reason}", entry["bracket"], text(&entry["package"]["name"]), text(&entry["run"]), text(&entry["status"]));
            let tests: Vec<String> = entry["candidates"]
                .as_array()
                .unwrap()
                .iter()
                .map(|candidate| {
                    let selector = &candidate["selector"];
                    if selector["runner"] == "unplaced" {
                        return format!("unplaced:{}", text(&selector["reason"]));
                    }
                    let test = selector["test_name"].as_str().unwrap_or("*");
                    format!("{}:{}:{test}", text(&selector["package"]), text(&selector["target_name"]))
                })
                .collect();
            if !tests.is_empty() {
                row.push_str(&format!(" tests[{}]", tests.join(", ")));
            }
            let uses: Vec<String> = entry["uses"]
                .as_array()
                .expect("`uses` is always present")
                .iter()
                .map(|witness| {
                    let step = witness["steps"].as_array().unwrap().last().unwrap();
                    let dangling = if step["dangling"] == true { "!" } else { "" };
                    format!("{}#{}{dangling}", text(&step["location"]["path"]), text(&step["owner"]))
                })
                .collect();
            if !uses.is_empty() {
                row.push_str(&format!(" uses[{}]", uses.join(", ")));
            }
            row
        })
        .collect()
}

/// `kit`'s exported reader of its template, embedded in shipped code.
const RENDER: &str = "pub fn render() -> &'static str {\n    include_str!(\"../templates/message.txt\")\n}\n";
/// `app`'s wrapper of it and the unit test that reaches it in two steps.
const USES_RENDER: &str = "pub fn use_api() -> usize {\n    kit::render().len()\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn output() {\n        assert!(super::use_api() > 0);\n    }\n}\n";
const LOCAL_RENDER: &str = "#[test]\nfn renders() {\n    assert!(!kit::render().is_empty());\n}\n";
const MESSAGE: &str = "kit/lib/templates/message.txt";

#[test]
fn a_test_reached_through_an_embedding_reader_is_filed_under_its_own_package() {
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", RENDER), ("templates/message.txt", "old\n"), ("tests/local.rs", LOCAL_RENDER)]),
            ("app", &["kit"], "", &[("src/lib.rs", USES_RENDER)]),
        ],
        &[(MESSAGE, Some("new\n"))],
    );

    assert_eq!(rows(&report), [
        "1 kit narrowed proposed tests[kit:local:renders]",
        "2 app changed_input proposed tests[app:app:tests::output]",
        "2 kit full_package proposed",
    ]);
    let app = entry(&report, Bracket::ChangedPackages, RunKind::ChangedInput, "app");
    assert_eq!((app.package.manifest.as_str(), app.package.area.as_deref()), ("app/lib/Cargo.toml", Some("app")));
    let evidence = &app.candidates[0].evidence;
    let steps: Vec<_> = evidence[0].steps.iter().map(|step| (step.location.path.as_str(), step.owner.as_deref())).collect();
    assert_eq!(evidence.len(), 1);
    assert_eq!(evidence[0].kind, WitnessKind::FileRead);
    assert_eq!(steps, [
        ("kit/lib/src/lib.rs", Some("render")),
        ("app/lib/src/lib.rs", Some("use_api")),
        ("app/lib/src/lib.rs", Some("tests::output")),
    ]);
}

#[test]
fn a_reached_test_keeps_the_transclusion_chain_under_its_own_package() {
    let report = report_of(
        &[
            ("kit", &[], "", &[
                ("src/lib.rs", &RENDER.replace("message.txt", "page.md")),
                ("templates/page.md", "# Page\n\n::file ./part.md\n"),
                ("templates/part.md", "Old part.\n"),
            ]),
            ("app", &["kit"], "", &[("src/lib.rs", USES_RENDER)]),
        ],
        &[("kit/lib/templates/part.md", Some("New part.\n"))],
    );

    assert_eq!(rows(&report), ["2 app changed_input proposed tests[app:app:tests::output]", "2 kit full_package proposed"]);
    let app = entry(&report, Bracket::ChangedPackages, RunKind::ChangedInput, "app");
    let evidence = &app.candidates[0].evidence;
    assert_eq!(evidence.iter().map(|witness| witness.kind).collect::<Vec<_>>(), [WitnessKind::Transclusion]);
    let paths: Vec<_> = evidence[0].steps.iter().map(|step| step.location.path.as_str()).collect();
    assert_eq!(paths, ["kit/lib/templates/page.md", "kit/lib/src/lib.rs", "app/lib/src/lib.rs", "app/lib/src/lib.rs"]);
}

/// A run-time read changes no interface, so the consumer holds both its
/// changed-input run and the bracket 3 row that says why nothing else runs.
#[test]
fn a_test_reached_through_a_runtime_reader_is_a_changed_input_run_of_its_package() {
    let render = "pub fn render() -> String {\n    let path = std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"templates/message.txt\");\n    std::fs::read_to_string(path).unwrap()\n}\n";
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", render), ("templates/message.txt", "old\n")]),
            ("app", &["kit"], "", &[("src/lib.rs", USES_RENDER)]),
        ],
        &[(MESSAGE, Some("new\n"))],
    );

    assert_eq!(rows(&report), [
        "2 app changed_input proposed tests[app:app:tests::output]",
        "2 kit full_package proposed",
        "3 app narrowed skipped/seam_unchanged",
    ]);
}

#[test]
fn a_test_that_embeds_another_packages_file_is_a_changed_input_run() {
    let direct = "#[test]\nfn direct() {\n    assert!(!include_str!(\"../../../kit/lib/templates/message.txt\").is_empty());\n}\n";
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", "pub fn kit() {}\n"), ("templates/message.txt", "old\n")]),
            ("app", &[], "", &[("src/lib.rs", "pub fn app() {}\n"), ("tests/reads.rs", direct)]),
        ],
        &[(MESSAGE, Some("new\n"))],
    );

    assert_eq!(rows(&report), ["2 app changed_input proposed tests[app:reads:direct]", "2 kit full_package proposed"]);
}

/// `viewer` is unchanged: its library reads `kit`'s file for `app`'s test,
/// and its own `tests/lead.rs` reads it in a constant no test names.
#[test]
fn a_whole_binary_lead_stays_with_its_reader_and_a_reader_without_tests_gets_no_entry() {
    let viewer_lib = "pub fn render() -> &'static str {\n    let path = concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../../kit/lib/templates/message.txt\");\n    path\n}\n\n\
pub fn read() -> String {\n    std::fs::read_to_string(std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\")).join(\"../../kit/lib/templates/message.txt\")).unwrap()\n}\n";
    let app = "#[test]\nfn through_viewer() {\n    assert!(!viewer::read().is_empty());\n}\n";
    let lead = "const DATA: &str = include_str!(\"../../../kit/lib/templates/message.txt\");\n\n#[test]\nfn unrelated() {}\n";
    let kit: PackageSpec<'_> = ("kit", &[], "", &[("src/lib.rs", "pub fn kit() {}\n"), ("templates/message.txt", "old\n")]);
    let consumer: PackageSpec<'_> = ("app", &["viewer"], "", &[("src/lib.rs", "pub fn app() {}\n"), ("tests/it.rs", app)]);
    let edits: &[(&str, Option<&str>)] = &[(MESSAGE, Some("new\n"))];

    let without_lead = report_of(&[kit, consumer, ("viewer", &[], "", &[("src/lib.rs", viewer_lib)])], edits);
    assert_eq!(rows(&without_lead), [
        "2 app changed_input proposed tests[app:it:through_viewer]",
        "2 kit full_package proposed",
    ]);

    let with_lead = report_of(&[kit, consumer, ("viewer", &[], "", &[("src/lib.rs", viewer_lib), ("tests/lead.rs", lead)])], edits);
    assert_eq!(rows(&with_lead), [
        "2 app changed_input proposed tests[app:it:through_viewer]",
        "2 kit full_package proposed",
        "2 viewer changed_input proposed tests[viewer:lead:*]",
    ]);
}

#[test]
fn a_reached_test_in_a_changed_package_is_in_that_packages_bracket_1_entry() {
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", RENDER), ("templates/message.txt", "old\n")]),
            ("app", &["kit"], "", &[("src/lib.rs", USES_RENDER), ("notes.md", "old\n")]),
        ],
        &[(MESSAGE, Some("new\n")), ("app/lib/notes.md", Some("new\n"))],
    );

    assert_eq!(rows(&report), [
        "1 app narrowed proposed tests[app:app:tests::output]",
        "2 app full_package proposed",
        "2 kit full_package proposed",
        "3 app narrowed skipped/covered_by_full_run",
    ]);
}

// ── Bracket 3: a consumer's uses, with and without a selected test ───────────

const KIT_API: &str = "pub fn api(value: u32) -> u32 {\n    value + 1\n}\n\npub fn steady() -> u32 {\n    1\n}\n";
/// `app` calls `kit::api` in shipped code; its only test starts a process,
/// so no source path leads from the call to a test.
const APP_CALLS: &str = "pub fn used() -> u32 {\n    kit::api(1)\n}\n";
const SPAWNS: &str = "#[test]\nfn spawns() {\n    assert!(std::process::Command::new(\"app\").status().is_ok());\n}\n";
const KIT_LIB: &str = "kit/lib/src/lib.rs";
const KIT_FULL: &str = "2 kit full_package proposed";
const APP_USED: &str = "3 app narrowed needs_review/no_trusted_selector uses[app/lib/src/lib.rs#used]";
const APP_DANGLES: &str = "3 app narrowed needs_review/no_trusted_selector uses[app/lib/src/lib.rs#used!]";
const APP_INCOMPLETE: &str = "3 app narrowed needs_review/evidence_incomplete";

fn changed_signature() -> String {
    KIT_API.replace("api(value: u32)", "api(value: u32, step: u32)")
}

/// `kit` with `library` changed to `edited`, and `app` with `source` and a
/// process-spawning test.
fn kit_and_app(library: &str, edited: &str, source: &str) -> Vec<String> {
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", library)]),
            ("app", &["kit"], "", &[("src/lib.rs", source), ("tests/spawn.rs", SPAWNS)]),
        ],
        &[(KIT_LIB, Some(edited))],
    );
    rows(&report)
}

#[test]
fn a_use_of_a_changed_signature_without_a_test_is_left_for_review() {
    assert_eq!(kit_and_app(KIT_API, &changed_signature(), APP_CALLS), [KIT_FULL, APP_USED]);
}

#[test]
fn a_use_of_a_removed_export_is_kept_and_marked_dangling() {
    let removed = "pub fn steady() -> u32 {\n    1\n}\n";
    assert_eq!(kit_and_app(KIT_API, removed, APP_CALLS), [KIT_FULL, APP_DANGLES]);
}

const ALIASES: &str = "mod imp {\n    pub fn first() -> u32 {\n        1\n    }\n    pub fn second() -> u32 {\n        2\n    }\n}\n\n\
pub use imp::first as exposed;\npub use imp::first as steady;\n";
const APP_EXPOSED: &str = "pub fn used() -> u32 {\n    kit::exposed()\n}\n";

#[test]
fn a_use_of_a_redirected_alias_is_kept_and_still_resolves() {
    let redirected = ALIASES.replace("imp::first as exposed", "imp::second as exposed");
    assert_eq!(kit_and_app(ALIASES, &redirected, APP_EXPOSED), [KIT_FULL, APP_USED]);
    let steady = APP_EXPOSED.replace("exposed", "steady");
    assert_eq!(kit_and_app(ALIASES, &redirected, &steady), [KIT_FULL], "the other alias of the same item did not change");
}

#[test]
fn a_test_that_uses_a_redirected_alias_is_proposed() {
    let test = "#[test]\nfn reaches() {\n    assert_eq!(app::used(), 1);\n}\n";
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", ALIASES)]),
            ("app", &["kit"], "", &[("src/lib.rs", APP_EXPOSED), ("tests/it.rs", test)]),
        ],
        &[(KIT_LIB, Some(&ALIASES.replace("imp::first as exposed", "imp::second as exposed")))],
    );
    assert_eq!(rows(&report), [KIT_FULL, "3 app narrowed proposed tests[app:it:reaches]"]);
}

#[test]
fn a_use_of_a_removed_alias_dangles() {
    let removed = ALIASES.replace("pub use imp::first as exposed;\n", "");
    assert_eq!(kit_and_app(ALIASES, &removed, APP_EXPOSED), [KIT_FULL, APP_DANGLES]);
}

#[test]
fn a_use_of_an_export_made_private_dangles() {
    for narrowed in ["fn api(", "pub(crate) fn api("] {
        assert_eq!(kit_and_app(KIT_API, &KIT_API.replace("pub fn api(", narrowed), APP_CALLS), [KIT_FULL, APP_DANGLES], "{narrowed}");
    }
}

#[test]
fn a_use_through_a_module_made_private_dangles() {
    let library = "pub mod inner {\n    pub fn api(value: u32) -> u32 {\n        value\n    }\n}\n";
    let source = "pub fn used() -> u32 {\n    kit::inner::api(1)\n}\n";
    assert_eq!(kit_and_app(library, &library.replace("pub mod", "mod"), source), [KIT_FULL, APP_DANGLES]);
}

/// The process-spawning `app`, whose shipped code renders the template, and
/// `idle`, which depends on `kit` and renders nothing.
#[test]
fn a_consumer_of_an_embedding_reader_without_a_test_is_left_for_review() {
    let source = "pub fn used() -> usize {\n    kit::render().len()\n}\n";
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", RENDER), ("templates/message.txt", "old\n")]),
            ("app", &["kit"], "", &[("src/lib.rs", source), ("tests/spawn.rs", SPAWNS)]),
            ("idle", &["kit"], "", &[("src/lib.rs", "pub fn idle() {}\n")]),
        ],
        &[(MESSAGE, Some("new\n"))],
    );

    assert_eq!(rows(&report), [KIT_FULL, APP_USED]);
    let app = entry(&report, Bracket::Dependents, RunKind::Narrowed, "app");
    let steps: Vec<_> = app.uses[0].steps.iter().map(|step| (step.location.path.as_str(), step.owner.as_deref())).collect();
    assert_eq!(app.uses[0].kind, WitnessKind::FileRead);
    assert_eq!(steps, [(KIT_LIB, Some("render")), ("app/lib/src/lib.rs", Some("used"))]);
}

/// The embed has no declaration to follow, so nobody can tell who uses it.
#[test]
fn an_embed_outside_any_declaration_leaves_the_consumers_for_review() {
    let library = "registry! {\n    static ref MESSAGE: &str = include_str!(\"../templates/message.txt\");\n}\n";
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", library), ("templates/message.txt", "old\n")]),
            ("app", &["kit"], "", &[("src/lib.rs", "pub fn app() {}\n")]),
        ],
        &[(MESSAGE, Some("new\n"))],
    );
    assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE]);
}

/// `app` has a source that does not parse, so "no use found" proves
/// nothing there; `idle` was searched completely.
#[test]
fn a_consumer_whose_search_was_incomplete_is_left_for_review() {
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", KIT_API)]),
            ("app", &["kit"], "", &[("src/lib.rs", "mod broken;\npub fn app() {}\n"), ("src/broken.rs", "pub fn (((\n")]),
            ("idle", &["kit"], "", &[("src/lib.rs", "pub fn idle() {}\n")]),
        ],
        &[(KIT_LIB, Some(&changed_signature()))],
    );
    assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE]);
}

/// An optional dependency proves no use, so the call is a lead.
#[test]
fn a_consumer_with_only_name_only_uses_is_left_for_review_with_its_leads() {
    let optional = "\n[dependencies]\nkit = { path = \"../../kit/lib\", optional = true }\n";
    let report = report_of(
        &[("kit", &[], "", &[("src/lib.rs", KIT_API)]), ("app", &[], optional, &[("src/lib.rs", APP_CALLS)])],
        &[(KIT_LIB, Some(&changed_signature()))],
    );
    assert_eq!(rows(&report), [KIT_FULL, &format!("{APP_INCOMPLETE} uses[app/lib/src/lib.rs#used]")]);
}

/// Neither trigger names a symbol whose uses could be searched for.
#[test]
fn a_seam_changed_only_by_a_test_or_golden_file_leaves_the_consumers_for_review() {
    let packages: &[PackageSpec<'_>] = &[
        ("kit", &[], "", &[("src/lib.rs", KIT_API), ("tests/it.rs", ITEST), ("tests/snapshots/out.snap", "old\n")]),
        ("app", &["kit"], "", &[("src/lib.rs", "pub fn app() {}\n")]),
    ];
    let edited = ITEST.replace("1 + 1", "2 + 0");
    let integration = report_of(packages, &[("kit/lib/tests/it.rs", Some(&edited))]);
    assert_eq!(rows(&integration), ["1 kit narrowed proposed tests[kit:it:integration]", KIT_FULL, APP_INCOMPLETE]);
    let golden = report_of(packages, &[("kit/lib/tests/snapshots/out.snap", Some("new\n"))]);
    assert_eq!(rows(&golden), [KIT_FULL, APP_INCOMPLETE]);
}

/// `api`'s signature and `steady`'s body change together: only a use of
/// `api` is a use of the changed interface.
#[test]
fn a_use_of_a_body_edited_function_is_no_use_of_the_changed_interface() {
    let edited = changed_signature().replace("    1\n", "    2 - 1\n");
    let steady = "pub fn used() -> u32 {\n    kit::steady()\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn steady_works() {\n        assert_eq!(super::used(), 1);\n    }\n}\n";
    assert_eq!(kit_and_app(KIT_API, &edited, steady), [KIT_FULL]);
    assert_eq!(kit_and_app(KIT_API, &edited, APP_CALLS), [KIT_FULL, APP_USED], "control: the same change, used");
}

#[test]
fn a_declared_but_unused_dependency_gets_no_entry() {
    assert_eq!(kit_and_app(KIT_API, &changed_signature(), "pub fn app() {}\n"), [KIT_FULL]);
}

#[test]
fn a_proposed_consumer_still_shows_a_changed_use_no_test_reaches() {
    let edited = changed_signature().replace("steady()", "steady(value: u32)");
    let source = format!(
        "{APP_CALLS}\npub fn tested() -> u32 {{\n    kit::steady()\n}}\n\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn steady_works() {{\n        assert_eq!(super::tested(), 1);\n    }}\n}}\n"
    );
    assert_eq!(kit_and_app(KIT_API, &edited, &source), [
        KIT_FULL,
        "3 app narrowed proposed tests[app:app:tests::steady_works] uses[app/lib/src/lib.rs#used]",
    ]);
}

/// `app` never names `kit`: it uses the path `mid` re-exports under another
/// name.
#[test]
fn a_changed_alias_is_followed_through_another_packages_reexport() {
    let redirected = ALIASES.replace("imp::first as exposed", "imp::second as exposed");
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", ALIASES)]),
            ("mid", &["kit"], "", &[("src/lib.rs", "pub use kit::exposed as offered;\n")]),
            ("app", &["mid"], "", &[("src/lib.rs", "pub fn used() -> u32 {\n    mid::offered()\n}\n")]),
        ],
        &[(KIT_LIB, Some(&redirected))],
    );
    assert_eq!(rows(&report), [KIT_FULL, APP_USED]);
}

/// A consumer already run in full and an unchanged interface keep their own
/// reasons.
#[test]
fn a_covered_consumer_and_an_unchanged_seam_stay_distinct_from_a_use_without_a_test() {
    let packages: &[PackageSpec<'_>] =
        &[("kit", &[], "", &[("src/lib.rs", KIT_API)]), ("app", &["kit"], "", &[("src/lib.rs", APP_CALLS), ("notes.md", "old\n")])];
    let covered = report_of(packages, &[(KIT_LIB, Some(&changed_signature())), ("app/lib/notes.md", Some("new\n"))]);
    assert_eq!(rows(&covered), ["2 app full_package proposed", KIT_FULL, "3 app narrowed skipped/covered_by_full_run"]);
    let unchanged = report_of(packages, &[(KIT_LIB, Some(&KIT_API.replace("value + 1", "value + 2 - 1")))]);
    assert_eq!(rows(&unchanged), [KIT_FULL, "3 app narrowed skipped/seam_unchanged"]);
}

/// The consumer's only test of the changed call cannot be placed; the call
/// it already shows is not repeated as a use.
#[test]
fn an_unplaced_test_is_shown_once_and_needs_review() {
    let harness = "\n[[test]]\nname = \"custom\"\npath = \"tests/custom.rs\"\nharness = false\n";
    let custom = "#[test]\nfn calls() {\n    assert_eq!(kit::api(1), 2);\n}\n\nfn main() {}\n";
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", KIT_API)]),
            ("app", &["kit"], harness, &[("src/lib.rs", "pub fn app() {}\n"), ("tests/custom.rs", custom)]),
        ],
        &[(KIT_LIB, Some(&changed_signature()))],
    );
    assert_eq!(rows(&report), [KIT_FULL, "3 app narrowed needs_review/no_trusted_selector tests[unplaced:custom_harness]"]);
}

/// A field use is found by name only, which is no proof of a use.
#[test]
fn a_changed_public_field_type_changes_the_seam() {
    let library = "pub struct Level {\n    pub value: u32,\n}\n";
    let rows = kit_and_app(library, &library.replace("u32", "u64"), "pub fn used(level: &kit::Level) -> u32 {\n    level.value as u32\n}\n");
    assert_eq!(rows, [KIT_FULL, "3 app narrowed needs_review/evidence_incomplete uses[app/lib/src/lib.rs#used]"]);
}

/// A trait method is public without `pub`.
#[test]
fn a_changed_trait_method_signature_changes_the_seam() {
    let library = "pub trait Render {\n    fn render(&self) -> u32;\n}\n";
    let edited = library.replace("&self", "&self, width: u32");
    let rows = kit_and_app(library, &edited, "pub struct Page;\n\nimpl kit::Render for Page {\n    fn render(&self) -> u32 {\n        1\n    }\n}\n");
    assert!(!rows.iter().any(|row| row.contains("seam_unchanged")), "{rows:?}");
}

const GAUGE: &str = "pub struct Gauge;\n\nimpl Gauge {\n    pub fn scaled(factor: u32) -> u32 {\n        factor\n    }\n\n    fn hidden(&self) -> u32 {\n        1\n    }\n}\n";
const APP_GAUGE: &str = "pub fn used() -> u32 {\n    kit::Gauge::scaled(1)\n}\n";

#[test]
fn a_changed_public_method_signature_changes_the_seam_and_reaches_its_consumers() {
    let edited = GAUGE.replace("factor: u32", "factor: u32, offset: u32");
    let report = report_of(
        &[("kit", &[], "", &[("src/lib.rs", GAUGE)]), ("app", &["kit"], "", &[("src/lib.rs", APP_GAUGE)])],
        &[(KIT_LIB, Some(&edited))],
    );
    assert_eq!(rows(&report), [KIT_FULL, APP_USED]);
    let seam = entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "kit").seam.clone().unwrap();
    let triggers: Vec<_> = seam.triggers.iter().map(|trigger| (trigger.kind, trigger.declaration.as_deref())).collect();
    assert_eq!(triggers, [(SeamTriggerKind::ExportedDeclaration, Some("kit::Gauge::scaled"))]);
    assert!(report.changes[0].declarations.iter().any(|change| change.qualified_name == "Gauge::scaled" && change.interface_changed));
}

#[test]
fn a_removed_or_narrowed_public_method_leaves_a_dangling_use() {
    let removed = GAUGE.replace("    pub fn scaled(factor: u32) -> u32 {\n        factor\n    }\n\n", "");
    assert_eq!(kit_and_app(GAUGE, &removed, APP_GAUGE), [KIT_FULL, APP_DANGLES]);
    let narrowed = GAUGE.replace("pub fn scaled", "fn scaled");
    assert_eq!(kit_and_app(GAUGE, &narrowed, APP_GAUGE), [KIT_FULL, APP_DANGLES]);
}

#[test]
fn a_method_edit_outside_the_public_interface_leaves_the_seam_unchanged() {
    let unchanged = "3 app narrowed skipped/seam_unchanged";
    let private = GAUGE.replace("fn hidden(&self)", "fn hidden(&self, step: u32)");
    assert_eq!(kit_and_app(GAUGE, &private, APP_GAUGE), [KIT_FULL, unchanged]);
    let body = GAUGE.replace("        factor\n", "        factor + 1 - 1\n");
    assert_eq!(kit_and_app(GAUGE, &body, APP_GAUGE), [KIT_FULL, unchanged]);
    let unexported = GAUGE.replace("pub struct", "struct");
    let edited = unexported.replace("factor: u32", "factor: u32, offset: u32");
    assert_eq!(kit_and_app(&unexported, &edited, "pub fn app() {}\n"), [KIT_FULL, unchanged]);
}

/// `kit` owns no changed file: it runs in full, with a changed seam, because
/// it embeds `assets`' template.
#[test]
fn consumers_of_a_package_that_embeds_another_owners_file_are_searched() {
    let render = "pub fn render() -> &'static str {\n    include_str!(\"../../../assets/lib/message.txt\")\n}\n";
    let source = "pub fn used() -> usize {\n    kit::render().len()\n}\n";
    let report = report_of(
        &[
            ("assets", &[], "", &[("src/lib.rs", "pub fn assets() {}\n"), ("message.txt", "old\n")]),
            ("kit", &[], "", &[("src/lib.rs", render)]),
            ("app", &["kit"], "", &[("src/lib.rs", source)]),
            ("idle", &["kit"], "", &[("src/lib.rs", "pub fn idle() {}\n")]),
        ],
        &[("assets/lib/message.txt", Some("new\n"))],
    );
    assert_eq!(rows(&report), ["2 assets full_package proposed", KIT_FULL, APP_USED]);
}

// ── Bracket 3: what one searchable change must not hide ──────────────────────

const KIT_GOLDEN: &str = "kit/lib/tests/golden/out.txt";
const KIT_TEST: &str = "kit/lib/tests/it.rs";
const KIT_TEST_RUN: &str = "1 kit narrowed proposed tests[kit:it:integration]";
/// Uses the one export of every `kit` below that no test changes.
const APP_STEADY: &str = "pub fn used() -> u32 {\n    kit::steady()\n}\n";
const APP_RENDERS: &str = "pub fn used() -> usize {\n    kit::render().len()\n}\n";
/// Enough lines that a moved golden file is paired with its old path.
const GOLDEN: &str = "a first line of output\na second line of output\na third line of output\na fourth line of output\n";

fn kit_app_report(kit: &[(&str, &str)], app: &[(&str, &str)], edits: &[(&str, Option<&str>)]) -> BlastRadiusReport {
    report_of(&[("kit", &[], "", kit), ("app", &["kit"], "", app)], edits)
}

fn kit_triggers(report: &BlastRadiusReport) -> Vec<(SeamTriggerKind, &str)> {
    let seam = entry(report, Bracket::ChangedPackages, RunKind::FullPackage, "kit").seam.as_ref().unwrap();
    seam.triggers.iter().map(|trigger| (trigger.kind, trigger.path.as_str())).collect()
}

fn edited_test() -> String {
    ITEST.replace("1 + 1", "2 + 0")
}

#[test]
fn a_searchable_change_does_not_hide_a_changed_test_or_golden_file() {
    let embed = format!("{RENDER}\npub fn steady() -> u32 {{\n    1\n}}\n");
    let (signature, redirected, test) = (changed_signature(), ALIASES.replace("imp::first as exposed", "imp::second as exposed"), edited_test());
    let golden: (&str, Option<&str>) = (KIT_GOLDEN, Some("new\n"));
    let integration: (&str, Option<&str>) = (KIT_TEST, Some(&test));
    let cases = [
        ("signature", KIT_API, (KIT_LIB, Some(signature.as_str())), SeamTriggerKind::ExportedDeclaration),
        ("alias", ALIASES, (KIT_LIB, Some(redirected.as_str())), SeamTriggerKind::PublicReexport),
        ("embed", embed.as_str(), (MESSAGE, Some("new\n")), SeamTriggerKind::ShippedEmbed),
    ];
    for (name, library, searchable, kind) in cases {
        let files = [("src/lib.rs", library), ("templates/message.txt", "old\n"), ("tests/it.rs", ITEST), ("tests/golden/out.txt", "old\n")];
        let app = [("src/lib.rs", APP_STEADY)];
        let both = |other| {
            let mut triggers = vec![(kind, searchable.0), other];
            triggers.sort_unstable();
            triggers
        };

        let report = kit_app_report(&files, &app, &[searchable, golden]);
        assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE], "{name} and golden file");
        assert_eq!(kit_triggers(&report), both((SeamTriggerKind::GoldenInput, KIT_GOLDEN)), "{name}");

        let report = kit_app_report(&files, &app, &[searchable, integration]);
        assert_eq!(rows(&report), [KIT_TEST_RUN, KIT_FULL, APP_INCOMPLETE], "{name} and integration test");
        assert_eq!(kit_triggers(&report), both((SeamTriggerKind::IntegrationTest, KIT_TEST)), "{name}");
    }
}

#[test]
fn every_trigger_of_a_mixed_change_is_listed_and_the_consumer_is_decided_once() {
    let (signature, test) = (changed_signature(), edited_test());
    let files = [("src/lib.rs", KIT_API), ("tests/it.rs", ITEST), ("tests/golden/out.txt", "old\n")];
    let edits: &[(&str, Option<&str>)] = &[(KIT_LIB, Some(&signature)), (KIT_TEST, Some(&test)), (KIT_GOLDEN, Some("new\n"))];

    let unused = kit_app_report(&files, &[("src/lib.rs", APP_STEADY)], edits);
    assert_eq!(rows(&unused), [KIT_TEST_RUN, KIT_FULL, APP_INCOMPLETE]);
    assert_eq!(kit_triggers(&unused), [
        (SeamTriggerKind::ExportedDeclaration, KIT_LIB),
        (SeamTriggerKind::IntegrationTest, KIT_TEST),
        (SeamTriggerKind::GoldenInput, KIT_GOLDEN),
    ]);

    let used = kit_app_report(&files, &[("src/lib.rs", APP_CALLS)], edits);
    assert_eq!(rows(&used), [KIT_TEST_RUN, KIT_FULL, APP_USED]);

    let reaches = "#[test]\nfn reaches() {\n    assert_eq!(app::used(), 2);\n}\n";
    let tested = kit_app_report(&files, &[("src/lib.rs", APP_CALLS), ("tests/app.rs", reaches)], edits);
    assert_eq!(rows(&tested), [KIT_TEST_RUN, KIT_FULL, "3 app narrowed proposed tests[app:app:reaches]"]);

    let edits = [edits, &[("app/lib/notes.md", Some("new\n"))]].concat();
    let covered = kit_app_report(&files, &[("src/lib.rs", APP_STEADY), ("notes.md", "old\n")], &edits);
    assert_eq!(rows(&covered), [KIT_TEST_RUN, "2 app full_package proposed", KIT_FULL, "3 app narrowed skipped/covered_by_full_run"]);
}

#[test]
fn a_golden_file_counts_beside_a_body_edit_and_beside_another_providers_change() {
    let body = KIT_API.replace("value + 1", "value + 2 - 1");
    let files = [("src/lib.rs", KIT_API), ("tests/golden/out.txt", "old\n")];
    let report = kit_app_report(&files, &[("src/lib.rs", APP_STEADY)], &[(KIT_LIB, Some(&body)), (KIT_GOLDEN, Some("new\n"))]);
    assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE]);
    assert_eq!(kit_triggers(&report), [(SeamTriggerKind::GoldenInput, KIT_GOLDEN)]);

    let signature = changed_signature();
    let report = report_of(
        &[
            ("kit", &[], "", &[("src/lib.rs", KIT_API)]),
            ("other", &[], "", &[("src/lib.rs", "pub fn other() {}\n"), ("tests/golden/out.txt", "old\n")]),
            ("app", &["kit", "other"], "", &[("src/lib.rs", APP_STEADY)]),
        ],
        &[(KIT_LIB, Some(&signature)), ("other/lib/tests/golden/out.txt", Some("new\n"))],
    );
    assert_eq!(rows(&report), [KIT_FULL, "2 other full_package proposed", APP_INCOMPLETE]);
}

/// `kit`'s exports are only partly known, or one of its files was not
/// compared, so the one change that was found may not be the only one.
#[test]
fn a_change_found_by_an_incomplete_inspection_leaves_the_consumers_for_review() {
    let signed = |library: &str| library.replace("api(value: u32)", "api(value: u32, step: u32)");
    let app = [("src/lib.rs", APP_STEADY)];

    let glob = format!("{KIT_API}\nmod inner {{\n    pub fn extra() {{}}\n}}\npub use inner::*;\n");
    let generated = format!("registry! {{\n    extra\n}}\n\n{KIT_API}");
    for library in [&glob, &generated] {
        let report = kit_app_report(&[("src/lib.rs", library)], &app, &[(KIT_LIB, Some(&signed(library)))]);
        assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE], "{library}");
    }

    let java = [("src/lib.rs", KIT_API), ("src/Legacy.java", "class Legacy {}\n")];
    let legacy: (&str, Option<&str>) = ("kit/lib/src/Legacy.java", Some("class Legacy { int x; }\n"));
    let signature = signed(KIT_API);
    assert_eq!(rows(&kit_app_report(&java, &app, &[legacy])), [KIT_FULL, APP_INCOMPLETE]);
    assert_eq!(rows(&kit_app_report(&java, &app, &[legacy, (KIT_LIB, Some(&signature))])), [KIT_FULL, APP_INCOMPLETE]);

    let library = format!("pub mod broken;\n{KIT_API}");
    let broken = [("src/lib.rs", library.as_str()), ("src/broken.rs", "pub fn (((\n")];
    let repaired: (&str, Option<&str>) = ("kit/lib/src/broken.rs", Some("pub fn fixed() {}\n"));
    assert_eq!(rows(&kit_app_report(&broken, &app, &[repaired])), [KIT_FULL, APP_INCOMPLETE]);
    assert_eq!(rows(&kit_app_report(&broken, &app, &[repaired, (KIT_LIB, Some(&signed(&library)))])), [KIT_FULL, APP_INCOMPLETE]);

    // An added alias has no earlier use, so it starts no search of its own.
    let library = format!("mod broken;\nmod imp {{\n    pub fn new() {{}}\n}}\n{KIT_API}");
    let aliased = format!("{library}\npub use imp::new as extra;\n");
    let report = kit_app_report(
        &[("src/lib.rs", &library), ("src/broken.rs", "pub fn fine() {}\n")],
        &app,
        &[("kit/lib/src/broken.rs", Some("pub fn (((\n")), (KIT_LIB, Some(&aliased))],
    );
    assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE]);
}

/// `steady` is public through a glob, which the export view cannot list, so
/// its changed signature may be an interface change.
#[test]
fn a_use_of_a_possibly_exported_declaration_is_shown_beside_a_proven_change() {
    let library = "mod inner {\n    pub fn steady() -> u32 {\n        1\n    }\n}\npub use inner::*;\n\npub fn api(value: u32) -> u32 {\n    value\n}\n";
    let hidden = library.replace("steady()", "steady(value: u32)");
    let both = hidden.replace("api(value: u32)", "api(value: u32, step: u32)");
    let leads = format!("{APP_INCOMPLETE} uses[app/lib/src/lib.rs#used]");
    assert_eq!(kit_and_app(library, &hidden, APP_STEADY), [KIT_FULL, &leads], "alone: undetermined");
    assert_eq!(kit_and_app(library, &both, APP_STEADY), [KIT_FULL, &leads], "beside a changed export");

    // A test that reaches it is listed, but proves nothing about `api`.
    let tested = format!("{APP_STEADY}\n#[cfg(test)]\nmod tests {{\n    #[test]\n    fn steady_works() {{\n        assert_eq!(super::used(), 1);\n    }}\n}}\n");
    assert_eq!(kit_and_app(library, &both, &tested), [KIT_FULL, &format!("{APP_INCOMPLETE} tests[app:app:tests::steady_works]")]);
}

#[test]
fn a_changed_input_run_does_not_replace_the_review_a_golden_file_needs() {
    let embed = [("src/lib.rs", RENDER), ("templates/message.txt", "old\n"), ("tests/golden/out.txt", "old\n")];
    let input = "2 app changed_input proposed tests[app:app:tests::output]";
    let own = kit_app_report(&embed, &[("src/lib.rs", USES_RENDER)], &[(MESSAGE, Some("new\n")), (KIT_GOLDEN, Some("new\n"))]);
    assert_eq!(rows(&own), [input, KIT_FULL, APP_INCOMPLETE]);

    let others = report_of(
        &[
            ("kit", &[], "", &embed),
            ("other", &[], "", &[("src/lib.rs", "pub fn other() {}\n"), ("tests/golden/out.txt", "old\n")]),
            ("app", &["kit", "other"], "", &[("src/lib.rs", USES_RENDER)]),
        ],
        &[(MESSAGE, Some("new\n")), ("other/lib/tests/golden/out.txt", Some("new\n"))],
    );
    assert_eq!(rows(&others), [input, KIT_FULL, "2 other full_package proposed", APP_INCOMPLETE]);
}

/// `render()` keeps its signature while the text it returns goes away with
/// the declaration that embedded it, or with one of two `#[cfg]` variants.
#[test]
fn an_embed_whose_reader_cannot_be_followed_leaves_the_consumers_for_review() {
    let private = "const TEXT: &str = include_str!(\"../templates/message.txt\");\n\npub fn render() -> &'static str {\n    TEXT\n}\n";
    let twins = format!("#[cfg(unix)]\n{RENDER}\n#[cfg(not(unix))]\n{RENDER}");
    // The export view cannot say which variant it lists, so the use of the
    // edited function is shown as well.
    let lead = format!("{APP_INCOMPLETE} uses[app/lib/src/lib.rs#used]");
    for (library, edited, app) in [
        (private, "pub fn render() -> &'static str {\n    \"\"\n}\n".to_owned(), APP_INCOMPLETE),
        (&twins, twins.replace("include_str!(\"../templates/message.txt\")", "\"\""), &lead),
    ] {
        let report = kit_app_report(
            &[("src/lib.rs", library), ("templates/message.txt", "old\n")],
            &[("src/lib.rs", APP_RENDERS)],
            &[(KIT_LIB, Some(&edited)), (MESSAGE, None)],
        );
        assert_eq!(rows(&report), [KIT_FULL, app], "{library}");
        assert_eq!(kit_triggers(&report), [(SeamTriggerKind::ShippedEmbed, MESSAGE)], "{library}");
    }
}

/// The private method's only caller is tied to it by name, so the public
/// function it feeds is never reached; with a written type it is.
#[test]
fn an_embed_reached_by_name_only_in_its_own_package_leaves_the_consumers_for_review() {
    let library = "struct Page;\n\nimpl Page {\n    fn text(&self) -> &'static str {\n        include_str!(\"../templates/message.txt\")\n    }\n}\n\n\
macro_rules! page {\n    () => {\n        Page\n    };\n}\n\npub fn render() -> &'static str {\n    let page = page!();\n    page.text()\n}\n";
    let render = |library: &str| {
        let report = kit_app_report(&[("src/lib.rs", library), ("templates/message.txt", "old\n")], &[("src/lib.rs", APP_RENDERS)], &[(MESSAGE, Some("new\n"))]);
        rows(&report)
    };
    assert_eq!(render(library), [KIT_FULL, APP_INCOMPLETE]);
    assert_eq!(render(&library.replace("let page = page!()", "let page: Page = page!()")), [KIT_FULL, APP_USED]);

    // `format!` calls the method without writing its name.
    let display = "struct Page;\n\nimpl std::fmt::Display for Page {\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n        f.write_str(include_str!(\"../templates/message.txt\"))\n    }\n}\n\npub fn render() -> String {\n    format!(\"{}\", Page)\n}\n";
    assert_eq!(render(display), [KIT_FULL, APP_INCOMPLETE]);
}

#[test]
fn a_golden_file_or_integration_test_moved_away_still_changes_the_seam() {
    let files = [("src/lib.rs", KIT_API), ("tests/it.rs", ITEST), ("tests/golden/out.txt", GOLDEN)];
    let cases = [
        (KIT_GOLDEN, GOLDEN, "kit/lib/docs/out.txt", SeamTriggerKind::GoldenInput, KIT_GOLDEN),
        (KIT_GOLDEN, GOLDEN, "app/lib/docs/out.txt", SeamTriggerKind::GoldenInput, KIT_GOLDEN),
        (KIT_GOLDEN, GOLDEN, "kit/lib/tests/golden/renamed.txt", SeamTriggerKind::GoldenInput, "kit/lib/tests/golden/renamed.txt"),
        (KIT_TEST, ITEST, "kit/lib/examples/it.rs", SeamTriggerKind::IntegrationTest, KIT_TEST),
        (KIT_TEST, ITEST, "kit/lib/docs/it.txt", SeamTriggerKind::IntegrationTest, KIT_TEST),
    ];
    for (from, contents, to, kind, path) in cases {
        let report = kit_app_report(&files, &[("src/lib.rs", APP_STEADY)], &[(from, None), (to, Some(contents))]);
        assert_eq!(kit_triggers(&report), [(kind, path)], "{to}");
        let expected: &[&str] = if to.starts_with("app/") {
            &["2 app full_package proposed", KIT_FULL, "3 app narrowed skipped/covered_by_full_run"]
        } else {
            &[KIT_FULL, APP_INCOMPLETE]
        };
        assert_eq!(rows(&report), expected, "{to}");
        assert!(report.changes.iter().any(|row| row.status == FileChangeStatus::Moved), "{to}: {:?}", report.changes);
    }
}

/// The embedding source is unchanged but refused, so its embed is unknown.
#[test]
fn an_unreadable_source_may_hide_an_embed() {
    struct Refuse;
    impl tree_hugger::blast_radius::LocalReadObserver for Refuse {
        fn admit(&self, path: &Path, _probe: tree_hugger::blast_radius::LocalProbe) -> bool {
            !path.ends_with("page.rs")
        }
    }
    let library = format!("pub mod page;\n\n{KIT_API}");
    let kit = [("src/lib.rs", library.as_str()), ("src/page.rs", RENDER), ("templates/message.txt", "old\n")];
    let repo = committed(&workspace(&[("kit", &[], "", &kit), ("app", &["kit"], "", &[("src/lib.rs", APP_STEADY)])], &[]));
    write(repo.path(), MESSAGE, "new\n");

    let provider = InProcessProvider::uncached().with_observer(std::sync::Arc::new(Refuse));
    let report = blast_radius_with(&provider, &request(repo.path(), ChangedBase::Head)).unwrap();

    assert_eq!(rows(&report), [KIT_FULL, APP_INCOMPLETE]);
}

/// Whether the file that embeds the message is compiled into the library
/// depends on a `cfg_attr` path, which nothing here can decide.
#[test]
fn an_embed_in_a_module_of_uncertain_route_leaves_the_seam_undetermined() {
    let library = format!("#[cfg_attr(unix, path = \"unix.rs\")]\npub mod page;\n\n{KIT_API}");
    let mounted = "#[path = \"../src/unix.rs\"]\nmod unix;\n\n#[test]\nfn renders() {\n    assert!(!unix::render().is_empty());\n}\n";
    let files = [("src/lib.rs", library.as_str()), ("src/unix.rs", RENDER), ("templates/message.txt", "old\n"), ("tests/mounts.rs", mounted)];
    let run = "1 kit narrowed proposed tests[kit:mounts:renders]";
    for (files, expected) in [(&files[..3], vec![KIT_FULL, APP_INCOMPLETE]), (&files[..], vec![run, KIT_FULL, APP_INCOMPLETE])] {
        let report = kit_app_report(files, &[("src/lib.rs", APP_STEADY)], &[(MESSAGE, Some("new\n"))]);
        assert_eq!(rows(&report), expected);
        let seam = entry(&report, Bracket::ChangedPackages, RunKind::FullPackage, "kit").seam.as_ref().unwrap();
        assert_eq!((seam.state, seam.triggers.len()), (SeamState::Undetermined, 0));
    }

    // Another owner's file: `kit` may ship it, so `kit` runs in full too.
    let embeds = RENDER.replace("../templates/message.txt", "../../../assets/lib/message.txt");
    let report = report_of(
        &[
            ("assets", &[], "", &[("src/lib.rs", "pub fn assets() {}\n"), ("message.txt", "old\n")]),
            ("kit", &[], "", &[("src/lib.rs", &library), ("src/unix.rs", &embeds)]),
            ("app", &["kit"], "", &[("src/lib.rs", APP_STEADY)]),
        ],
        &[("assets/lib/message.txt", Some("new\n"))],
    );
    assert_eq!(rows(&report), ["2 assets full_package proposed", KIT_FULL, APP_INCOMPLETE]);

    // No crate mounts the file: the text is in no product.
    let orphan = [("src/lib.rs", KIT_API), ("src/orphan.rs", RENDER), ("templates/message.txt", "old\n")];
    let report = kit_app_report(&orphan, &[("src/lib.rs", APP_STEADY)], &[(MESSAGE, Some("new\n"))]);
    assert_eq!(rows(&report), [KIT_FULL, "3 app narrowed skipped/seam_unchanged"]);
}
