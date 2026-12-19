//! The documents stage over small Git fixtures built in temporary
//! directories with `git2` on an explicit `main` branch; nothing is read
//! from the process directory.

use std::num::NonZeroUsize;
use std::sync::Mutex;

use serde_json::Value;
use sniff::filesystem::repo::{Package, PackageEcosystem};
use tempfile::TempDir;
use tree_hugger::blast_radius::{AdmitAll, RepositoryRequest, repository_facts};
use tree_hugger::change::CachePolicy;
use tree_hugger::package::checkout::ChangedBase;

use super::*;

const MAIN: &str = "refs/heads/main";
const MANIFEST: &str = "[package]\nname = \"geo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
const LIB: &str = "pub mod shapes {\n    pub struct Point;\n    impl Point {\n        pub fn norm(&self) -> f64 { 1.0 }\n    }\n}\n\npub fn parse() {}\n";
/// [`LIB`] with `norm` and `parse` edited.
const LIB_EDITED: &str = "pub mod shapes {\n    pub struct Point;\n    impl Point {\n        pub fn norm(&self) -> f64 { 2.0 }\n    }\n}\n\npub fn parse() { let _ = 1; }\n";

fn signature() -> git2::Signature<'static> {
    git2::Signature::now("documents fixture", "fixture@example.com").unwrap()
}

/// A checkout on `main` with `files` committed and the `geo/lib` package,
/// plus `geo/twin` when the fixture writes its manifest.
struct Repo {
    dir: TempDir,
}

impl Repo {
    fn new(files: &[(&str, &str)]) -> Self {
        let dir = TempDir::new().unwrap();
        let mut options = git2::RepositoryInitOptions::new();
        options.initial_head(MAIN);
        let repo = git2::Repository::init_opts(dir.path(), &options).unwrap();
        let this = Self { dir };
        let mut index = repo.index().unwrap();
        for (path, text) in [("geo/lib/Cargo.toml", MANIFEST)].iter().chain(files) {
            this.write(path, text);
            index.add_path(Path::new(path)).unwrap();
        }
        index.write().unwrap();
        let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
        repo.commit(Some(MAIN), &signature(), &signature(), "fixture", &tree, &[]).unwrap();
        this
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.root().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn remove(&self, relative: &str) {
        std::fs::remove_file(self.root().join(relative)).unwrap();
    }

    fn catalog(&self) -> RepoInfo {
        let packages = [("geo/lib", "geo"), ("geo/twin", "twin")]
            .into_iter()
            .filter(|(relative, _)| self.root().join(relative).join("Cargo.toml").is_file())
            .map(|(relative, name)| Package {
                relative: relative.into(),
                name: name.into(),
                ecosystem: PackageEcosystem::Cargo,
                ..Package::default()
            })
            .collect();
        RepoInfo { is_monorepo: true, root: self.root().to_path_buf(), packages: Some(packages), ..RepoInfo::default() }
    }

    fn facts(&self, catalog: &RepoInfo) -> RepositoryFacts {
        repository_facts(RepositoryRequest {
            root: self.root(),
            base: ChangedBase::Omitted,
            depth: NonZeroUsize::new(1).unwrap(),
            catalog,
            observer: &AdmitAll,
            cache: CachePolicy::Disabled,
            transclusions: None,
        })
        .unwrap()
    }

    /// The documents stage with `roots`, explicit relative roots resolving
    /// from `from` (the checkout root when `None`).
    fn scan_with(
        &self,
        roots: Option<&[String]>,
        from: Option<&str>,
        observer: &dyn LocalReadObserver,
    ) -> Result<DocumentFindings, BlastRadiusError> {
        let catalog = self.catalog();
        let facts = self.facts(&catalog);
        let from = from.map_or(facts.root.clone(), |relative| facts.root.join(relative));
        inspect_documents(&DocumentScan {
            facts: &facts,
            catalog: &catalog,
            relative_roots_from: &from,
            document_roots: roots,
            observer,
        })
    }

    fn scan(&self) -> DocumentFindings {
        self.scan_with(None, None, &AdmitAll).unwrap()
    }
}

/// Admits everything except paths ending in one of `denied`, and records
/// every path it was asked about.
#[derive(Default)]
struct Recorder {
    denied: Vec<&'static str>,
    asked: Mutex<Vec<PathBuf>>,
}

impl Recorder {
    fn denying(denied: &[&'static str]) -> Self {
        Self { denied: denied.to_vec(), asked: Mutex::default() }
    }
}

impl LocalReadObserver for Recorder {
    fn admit(&self, path: &Path, _probe: LocalProbe) -> bool {
        self.asked.lock().unwrap().push(path.to_path_buf());
        !self.denied.iter().any(|denied| path.ends_with(denied))
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_owned()).collect()
}

fn document_paths(findings: &DocumentFindings) -> Vec<&str> {
    let mut paths: Vec<&str> = findings.documents.iter().map(|row| row.path.as_str()).collect();
    paths.sort_unstable();
    paths
}

/// `(kind, target, matched_path, matched_declaration)` of `path`'s
/// reasons, sorted.
fn reasons(findings: &DocumentFindings, path: &str) -> Vec<(DocumentReasonKind, String, Option<String>, Option<String>)> {
    let mut reasons: Vec<_> = findings
        .documents
        .iter()
        .filter(|row| row.path == path)
        .flat_map(|row| &row.reasons)
        .map(|reason| {
            (reason.kind, reason.target.clone(), reason.matched_path.clone(), reason.matched_declaration.clone())
        })
        .collect();
    reasons.sort();
    reasons.dedup();
    reasons
}

fn reason(kind: DocumentReasonKind, target: &str, path: &str, declaration: Option<&str>) -> (DocumentReasonKind, String, Option<String>, Option<String>) {
    (kind, target.to_owned(), Some(path.to_owned()), declaration.map(str::to_owned))
}

/// `(file name, line, code, detail)` of every diagnostic, sorted.
fn findings_of(findings: &DocumentFindings) -> Vec<(String, Option<usize>, String, Value)> {
    let mut rows: Vec<_> = findings
        .diagnostics
        .iter()
        .map(|diagnostic| {
            let source = diagnostic.source.as_ref();
            let file = source
                .and_then(|source| source.file.as_ref())
                .and_then(|file| file.file_name())
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            let detail = diagnostic.user_event().map_or(Value::Null, |event| event.facts().detail().clone());
            (file, source.and_then(|source| source.line), diagnostic.code.clone(), detail)
        })
        .collect();
    rows.sort_by(|a, b| (&a.0, a.1, &a.2).cmp(&(&b.0, b.1, &b.2)));
    rows
}

fn codes_in<'f>(findings: &'f [(String, Option<usize>, String, Value)], file: &str) -> Vec<(Option<usize>, &'f str, &'f Value)> {
    findings.iter().filter(|row| row.0 == file).map(|row| (row.1, row.2.as_str(), &row.3)).collect()
}

fn coverage(findings: &DocumentFindings) -> Vec<(CoverageScope, CoverageStatus, Option<CoverageReason>)> {
    let mut records: Vec<_> =
        findings.coverage.iter().map(|record| (record.scope.clone(), record.status, record.reason)).collect();
    records.sort();
    records
}

fn root_scope(path: &str) -> CoverageScope {
    CoverageScope::DocumentRoot { path: path.to_owned() }
}

// ── Roots ────────────────────────────────────────────────────────────

#[test]
fn default_roots_cover_root_docs_readme_skills_and_area_documents() {
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("docs/root.md", "[lib](../geo/lib/src/lib.rs)\n"),
        ("README.md", "[lib](geo/lib/src/lib.rs)\n"),
        (".claude/skills/geo/SKILL.md", "[lib](../../../geo/lib/src/lib.rs)\n"),
        ("geo/docs/guide.md", "[lib](../lib/src/lib.rs)\n"),
        ("geo/docs/use-skills/use-geo/SKILL.md", "[lib](../../../lib/src/lib.rs)\n"),
        ("geo/README.md", "[lib](./lib/src/lib.rs)\n"),
        ("other/notes.md", "[lib](../geo/lib/src/lib.rs)\n"),
    ]);
    repo.write("geo/lib/src/lib.rs", LIB_EDITED);

    let findings = repo.scan();

    assert_eq!(
        document_paths(&findings),
        [
            ".claude/skills/geo/SKILL.md",
            "README.md",
            "docs/root.md",
            "geo/README.md",
            "geo/docs/guide.md",
            "geo/docs/use-skills/use-geo/SKILL.md"
        ]
    );
    for row in &findings.documents {
        assert_eq!(row.reasons.len(), 1, "{row:?}");
        assert_eq!(row.reasons[0].kind, DocumentReasonKind::Link);
        assert_eq!(row.reasons[0].matched_path.as_deref(), Some("geo/lib/src/lib.rs"));
        assert!(row.reasons[0].location.is_some());
    }
    let searched = |path| (root_scope(path), CoverageStatus::Searched, None);
    assert_eq!(
        coverage(&findings),
        [searched(".claude/skills"), searched("README.md"), searched("docs"), searched("geo/README.md"), searched("geo/docs")]
    );
}

#[test]
fn an_empty_root_list_disables_the_scan() {
    let repo = Repo::new(&[("docs/a.md", "[x](../geo/lib/Cargo.toml)\n")]);
    repo.write("geo/lib/Cargo.toml", "[package]\nname = \"geo\"\n");

    let findings = repo.scan_with(Some(&[]), None, &AdmitAll).unwrap();

    assert!(findings.documents.is_empty() && findings.diagnostics.is_empty());
    assert_eq!(coverage(&findings), [(CoverageScope::Repository, CoverageStatus::Skipped, Some(CoverageReason::Disabled))]);
}

#[test]
fn explicit_roots_resolve_from_the_launch_directory_and_implicit_ones_from_the_checkout() {
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("sub/notes/launch.md", "[lib](../../geo/lib/src/lib.rs)\n"),
        ("notes/checkout.md", "[lib](../geo/lib/src/lib.rs)\n"),
        ("docs/default.md", "[lib](../geo/lib/src/lib.rs)\n"),
    ]);
    repo.write("geo/lib/src/lib.rs", LIB_EDITED);

    let explicit = repo.scan_with(Some(&strings(&["./notes"])), Some("sub"), &AdmitAll).unwrap();
    let implicit = repo.scan_with(Some(&strings(&["notes"])), Some("sub"), &AdmitAll).unwrap();

    assert_eq!(document_paths(&explicit), ["sub/notes/launch.md"]);
    assert_eq!(coverage(&explicit), [(root_scope("sub/notes"), CoverageStatus::Searched, None)]);
    assert_eq!(document_paths(&implicit), ["notes/checkout.md"]);
    assert_eq!(coverage(&implicit), [(root_scope("notes"), CoverageStatus::Searched, None)]);
}

#[test]
fn an_unusable_explicit_root_is_a_typed_error() {
    let repo = Repo::new(&[("README.md", "x\n"), ("notes/a.md", "x\n")]);
    let error = |root: &str, observer: &dyn LocalReadObserver| match repo.scan_with(Some(&strings(&[root])), None, observer) {
        Err(BlastRadiusError::InvalidDocumentRoot { root, reason }) => (root, reason),
        other => panic!("{root}: {other:?}"),
    };

    assert_eq!(error("missing", &AdmitAll), ("missing".into(), DocumentRootReason::NotFound));
    assert_eq!(error("README.md", &AdmitAll), ("README.md".into(), DocumentRootReason::NotADirectory));
    assert_eq!(error("../..", &AdmitAll), ("../..".into(), DocumentRootReason::OutsideCheckout));
    assert_eq!(error("notes", &Recorder::denying(&["notes"])), ("notes".into(), DocumentRootReason::ReadDenied));
}

// ── Inferred evidence ────────────────────────────────────────────────

#[test]
fn qualified_code_spans_lead_only_when_unique_and_qualified() {
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("geo/lib/src/twin.rs", "pub mod shapes {\n    pub struct Point;\n    impl Point {\n        pub fn norm(&self) -> f64 { 3.0 }\n    }\n}\n"),
        ("geo/lib/src/other.rs", "pub struct Line;\nimpl Line {\n    pub fn length(&self) {}\n}\n"),
        ("geo/docs/spans.md", "Use `Line::length`, `length`, and `shapes::Point::norm`.\n"),
        ("docs/outside.md", "Use `Line::length`.\n"),
    ]);
    repo.write("geo/lib/src/lib.rs", LIB_EDITED);
    repo.write("geo/lib/src/other.rs", "pub struct Line;\nimpl Line {\n    pub fn length(&self) { let _ = 1; }\n}\n");

    let findings = repo.scan();

    // `shapes::Point::norm` is declared twice in the area and `length` is
    // unqualified; a root document has no area to scope a span in.
    assert_eq!(
        reasons(&findings, "geo/docs/spans.md"),
        [reason(DocumentReasonKind::CodeSpan, "Line::length", "geo/lib/src/other.rs", Some("Line::length"))]
    );
    assert_eq!(document_paths(&findings), ["geo/docs/spans.md"]);
}

#[test]
fn static_transclusions_reach_changed_files_through_chains_and_cycles() {
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("geo/docs/guide.md", "Intro\n\n::file ./parts/a.md\n::file {{ fm.dynamic }}\n::file ./parts/gone.md\n"),
        ("geo/docs/parts/a.md", "::file ./b.md\n"),
        ("geo/docs/parts/b.md", "::file ./a.md\n::file ../../lib/src/lib.rs\n"),
        ("geo/docs/parts/gone.md", "old\n"),
    ]);
    repo.write("geo/lib/src/lib.rs", LIB_EDITED);
    repo.remove("geo/docs/parts/gone.md");

    let findings = repo.scan();

    assert_eq!(
        reasons(&findings, "geo/docs/guide.md"),
        [
            reason(DocumentReasonKind::Transclusion, "./parts/a.md", "geo/lib/src/lib.rs", None),
            reason(DocumentReasonKind::Transclusion, "./parts/gone.md", "geo/docs/parts/gone.md", None),
        ]
    );
    assert_eq!(
        reasons(&findings, "geo/docs/parts/b.md"),
        [reason(DocumentReasonKind::Transclusion, "../../lib/src/lib.rs", "geo/lib/src/lib.rs", None)]
    );
}

#[test]
fn ignored_documents_and_outside_targets_are_never_read() {
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        (".gitignore", "docs/ignored/\n"),
        ("docs/ignored/hidden.md", "[lib](../../geo/lib/src/lib.rs)\n"),
        ("docs/escape.md", "::file ../../../outside.md\n[out](../../outside.md)\n"),
    ]);
    repo.write("geo/lib/src/lib.rs", LIB_EDITED);
    let recorder = Recorder::default();

    let findings = repo.scan_with(None, None, &recorder).unwrap();

    assert!(findings.documents.is_empty(), "{:?}", findings.documents);
    let asked = recorder.asked.lock().unwrap();
    // The checkout as named and as resolved (macOS's `/var` is a link).
    let roots = [repo.root().to_path_buf(), biscuit_file::canonicalize_simplified(repo.root()).unwrap()];
    assert!(
        asked.iter().all(|path| roots.iter().any(|root| path.starts_with(root))),
        "read outside the checkout: {asked:?}"
    );
    assert!(!asked.iter().any(|path| path.ends_with("hidden.md") || path.ends_with("ignored")), "{asked:?}");
}

#[test]
fn a_denied_or_unreadable_document_limits_its_root() {
    let repo = Repo::new(&[("docs/a.md", "x\n"), ("docs/secret.md", "x\n"), ("docs/vault/b.md", "x\n")]);

    let findings = repo.scan_with(None, None, &Recorder::denying(&["secret.md", "vault"])).unwrap();

    assert!(coverage(&findings).contains(&(root_scope("docs"), CoverageStatus::Limited, Some(CoverageReason::ReadDenied))));
    assert!(!coverage(&findings).contains(&(root_scope("docs"), CoverageStatus::Searched, None)));
}

// ── Declared impact ──────────────────────────────────────────────────

#[test]
fn declared_entries_match_names_modules_paths_globs_and_file_symbols() {
    let doc = "---\nblast-radius:\n    - parse\n    - shapes\n    - geo/lib/src/lib.rs\n    - ./sibling.md\n    - sibling.md\n    - geo/lib/src/*.rs\n    - geo/lib/src/lib.rs#Point::norm\n    - Point\n---\nBody\n";
    let repo = Repo::new(&[("geo/lib/src/lib.rs", LIB), ("geo/docs/api.md", doc), ("geo/docs/sibling.md", "one\n")]);
    repo.write("geo/lib/src/lib.rs", LIB_EDITED);
    repo.write("geo/docs/sibling.md", "two\n");

    let findings = repo.scan();

    let lib = "geo/lib/src/lib.rs";
    assert_eq!(
        reasons(&findings, "geo/docs/api.md"),
        [
            reason(DocumentReasonKind::DeclaredSymbol, "geo/lib/src/lib.rs#Point::norm", lib, Some("shapes::Point::norm")),
            reason(DocumentReasonKind::DeclaredSymbol, "parse", lib, Some("parse")),
            // A module covers what is declared inside it.
            reason(DocumentReasonKind::DeclaredSymbol, "shapes", lib, Some("shapes::Point::norm")),
            reason(DocumentReasonKind::DeclaredPath, "./sibling.md", "geo/docs/sibling.md", None),
            reason(DocumentReasonKind::DeclaredPath, "geo/lib/src/*.rs", lib, None),
            reason(DocumentReasonKind::DeclaredPath, "geo/lib/src/lib.rs", lib, None),
        ]
    );
    // An implicit relative entry starts at the checkout root, where there is
    // no `sibling.md`; `Point` names an unchanged declaration.
    let found = findings_of(&findings);
    assert_eq!(codes_in(&found, "api.md").iter().map(|row| (row.0, row.1)).collect::<Vec<_>>(), [(Some(7), "blast-radius/missing-path")]);
}

#[test]
fn malformed_entries_are_located_at_their_item_or_field() {
    let repo = Repo::new(&[
        ("geo/docs/whole.md", "---\ntitle: x\nblast-radius: parse\n---\n"),
        ("geo/docs/one.md", "---\nblast-radius:\n    - parse\n    - 3\n---\n"),
        ("geo/docs/all.md", "---\nblast-radius:\n    - 1\n    - true\n---\n"),
        ("geo/docs/empty.md", "---\nblast-radius:\n    - \"\"\n---\n"),
        ("geo/docs/forms.md", "---\nblast-radius:\n    - \"#parse\"\n    - \"geo/lib/src/lib.rs#\"\n    - \"geo/**/*.rs#parse\"\n---\n"),
        ("geo/docs/null.md", "---\nblast-radius:\n---\n"),
        ("geo/docs/none.md", "---\ntitle: x\n---\n"),
        ("geo/docs/list.md", "---\nblast-radius: []\n---\n"),
        ("geo/docs/twice.md", "---\nblast-radius: [parse]\nblast-radius: [parse]\n---\n"),
        ("geo/lib/src/lib.rs", LIB),
    ]);

    let found = findings_of(&repo.scan());

    let malformed = |line: usize, reason: &str| (Some(line), "blast-radius/malformed-entry".to_owned(), reason.to_owned());
    let shape = |file: &str| {
        codes_in(&found, file)
            .into_iter()
            .map(|(line, code, detail)| (line, code.to_owned(), detail["reason"].as_str().unwrap_or_default().to_owned()))
            .collect::<Vec<_>>()
    };
    assert_eq!(shape("whole.md"), [malformed(3, "not_a_list")]);
    assert_eq!(shape("one.md"), [malformed(4, "not_a_string")]);
    assert_eq!(shape("all.md"), [malformed(3, "not_a_string"), malformed(4, "not_a_string")]);
    assert_eq!(shape("empty.md"), [malformed(3, "empty")]);
    assert_eq!(shape("forms.md"), [malformed(3, "empty_path"), malformed(4, "empty_name"), malformed(5, "fragment_on_glob")]);
    for quiet in ["null.md", "none.md", "list.md"] {
        assert!(codes_in(&found, quiet).is_empty(), "{quiet}: {found:?}");
    }
    let twice = codes_in(&found, "twice.md");
    assert_eq!(twice.len(), 1, "{found:?}");
    assert!(twice[0].0.is_some(), "a duplicate key is located: {twice:?}");
    assert!(!twice[0].1.starts_with("blast-radius/"), "the frontmatter loader's own code: {twice:?}");
}

#[test]
fn removed_and_moved_targets_are_outdated_and_still_reasons() {
    let doc = "---\nblast-radius:\n    - parse\n    - geo/lib/src/old.rs\n    - geo/lib/src/old.rs#Old\n---\n";
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("geo/lib/src/old.rs", "pub struct Old;\n\npub fn keep() {}\n"),
        ("geo/docs/api.md", doc),
    ]);
    repo.write("geo/lib/src/lib.rs", "pub mod shapes {}\n");
    std::fs::rename(repo.root().join("geo/lib/src/old.rs"), repo.root().join("geo/lib/src/new.rs")).unwrap();

    let findings = repo.scan();

    let outdated: Vec<_> = codes_in(&findings_of(&findings), "api.md").into_iter().map(|row| (row.0, row.1.to_owned())).collect();
    assert_eq!(
        outdated,
        [
            (Some(3), "blast-radius/outdated-entry".to_owned()),
            (Some(4), "blast-radius/outdated-entry".to_owned()),
            (Some(5), "blast-radius/outdated-entry".to_owned()),
        ]
    );
    assert_eq!(
        reasons(&findings, "geo/docs/api.md"),
        [
            reason(DocumentReasonKind::DeclaredSymbol, "geo/lib/src/old.rs#Old", "geo/lib/src/old.rs", Some("Old")),
            reason(DocumentReasonKind::DeclaredSymbol, "parse", "geo/lib/src/lib.rs", Some("parse")),
            reason(DocumentReasonKind::DeclaredPath, "geo/lib/src/old.rs", "geo/lib/src/old.rs", None),
        ]
    );
}

#[test]
fn ambiguity_is_judged_on_each_side_with_its_candidates() {
    let doc = "---\nblast-radius:\n    - render\n    - draw\n---\n";
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", "pub fn render() {}\npub fn draw() {}\n"),
        ("geo/lib/src/extra.rs", "pub fn render() {}\n"),
        ("geo/docs/api.md", doc),
    ]);
    // `render` stays ambiguous only at the base; `draw` becomes ambiguous.
    repo.write("geo/lib/src/extra.rs", "pub fn draw() {}\n");

    let found = findings_of(&repo.scan());

    let ambiguous: Vec<(Option<usize>, &str, Vec<&str>)> = codes_in(&found, "api.md")
        .into_iter()
        .map(|(line, code, detail)| {
            let paths = detail["candidates"].as_array().into_iter().flatten().filter_map(|c| c["path"].as_str()).collect();
            (line, detail["side"].as_str().unwrap_or(code), paths)
        })
        .collect();
    assert_eq!(
        ambiguous,
        [
            (Some(3), "base", vec!["geo/lib/src/extra.rs", "geo/lib/src/lib.rs"]),
            (Some(4), "current", vec!["geo/lib/src/extra.rs", "geo/lib/src/lib.rs"]),
        ]
    );
}

#[test]
fn missing_unreadable_and_scopeless_entries_are_distinguished() {
    let doc = "---\nblast-radius:\n    - nowhere\n    - geo/lib/src/none.rs\n    - vault/secret.rs#Hidden\n    - geo/lib/src/lib.rs#nowhere\n---\n";
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("vault/secret.rs", "pub struct Hidden;\n"),
        ("geo/docs/api.md", doc),
        ("docs/root.md", "---\nblast-radius: [parse]\n---\n"),
    ]);

    let findings = repo.scan_with(None, None, &Recorder::denying(&["secret.rs"])).unwrap();

    let found = findings_of(&findings);
    let summary = |file: &str| {
        codes_in(&found, file)
            .into_iter()
            .map(|(line, code, detail)| (line, code.to_owned(), detail["reason"].as_str().map(str::to_owned)))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        summary("api.md"),
        [
            (Some(3), "blast-radius/missing-symbol".to_owned(), None),
            (Some(4), "blast-radius/missing-path".to_owned(), None),
            (Some(5), "blast-radius/uncheckable-entry".to_owned(), Some("read_denied".to_owned())),
            (Some(6), "blast-radius/missing-symbol".to_owned(), None),
        ]
    );
    assert_eq!(summary("root.md"), [(Some(2), "blast-radius/uncheckable-entry".to_owned(), Some("scope_unavailable".to_owned()))]);
}

#[test]
fn entries_are_checked_on_an_empty_diff() {
    let repo = Repo::new(&[
        ("geo/lib/src/lib.rs", LIB),
        ("geo/docs/api.md", "---\nblast-radius:\n    - parse\n    - gone\n---\n"),
    ]);

    let findings = repo.scan();

    assert!(findings.documents.is_empty());
    let found = findings_of(&findings);
    let codes: Vec<_> = codes_in(&found, "api.md").into_iter().map(|row| (row.0, row.1)).collect();
    assert_eq!(codes, [(Some(4), "blast-radius/missing-symbol")]);
}

// ── Modules in their own files ───────────────────────────────────────

const LIB_RS: &str = "geo/lib/src/lib.rs";
const API_RS: &str = "geo/lib/src/api.rs";
const API: &str = "pub fn run() -> u32 { 1 }\n\npub fn keep() {}\n";
/// [`API`] with only `run` edited.
const API_EDITED: &str = "pub fn run() -> u32 { 2 }\n\npub fn keep() {}\n";

/// A document in the `geo` area declaring `entries`, with `body`.
fn declaring(entries: &[&str], body: &str) -> String {
    let items: String = entries.iter().map(|entry| format!("    - \"{entry}\"\n")).collect();
    format!("---\nblast-radius:\n{items}---\n{body}\n")
}

fn symbol(target: &str, path: &str, declaration: &str) -> (DocumentReasonKind, String, Option<String>, Option<String>) {
    reason(DocumentReasonKind::DeclaredSymbol, target, path, Some(declaration))
}

/// [`reasons`] checked as a set, and `path`'s finding codes by line.
#[track_caller]
fn assert_document(
    findings: &DocumentFindings,
    path: &str,
    mut expected: Vec<(DocumentReasonKind, String, Option<String>, Option<String>)>,
    codes: &[(usize, &str)],
) {
    expected.sort();
    assert_eq!(reasons(findings, path), expected, "{path}");
    let found = findings_of(findings);
    let file = path.rsplit('/').next().unwrap();
    let found: Vec<_> = codes_in(&found, file).into_iter().map(|row| (row.0.unwrap(), row.1.trim_start_matches("blast-radius/"))).collect();
    assert_eq!(found, codes, "{path}");
    let rows = findings.documents.iter().filter(|row| row.path == path).flat_map(|row| &row.reasons).count();
    assert_eq!(rows, reasons(findings, path).len(), "{path} repeats a reason");
}

#[test]
fn a_module_entry_covers_its_declarations_in_every_layout() {
    /// Module files, the file holding `run`, its name there, and its name
    /// from the crate root.
    type Layout = (&'static [(&'static str, &'static str)], &'static str, &'static str, &'static str);
    let layouts: [Layout; 7] = [
        (&[(LIB_RS, "pub mod api;\n"), (API_RS, API)], API_RS, "run", "api::run"),
        (&[(LIB_RS, "pub mod api;\n"), ("geo/lib/src/api/mod.rs", API)], "geo/lib/src/api/mod.rs", "run", "api::run"),
        (
            &[(LIB_RS, "pub mod api;\n"), (API_RS, "pub mod deep;\n"), ("geo/lib/src/api/deep.rs", API)],
            "geo/lib/src/api/deep.rs",
            "run",
            "api::deep::run",
        ),
        (
            &[(LIB_RS, "pub mod outer {\n    pub mod api;\n}\n"), ("geo/lib/src/outer/api.rs", API)],
            "geo/lib/src/outer/api.rs",
            "run",
            "outer::api::run",
        ),
        (
            &[(LIB_RS, "#[path = \"elsewhere.rs\"]\npub mod api;\n"), ("geo/lib/src/elsewhere.rs", API)],
            "geo/lib/src/elsewhere.rs",
            "run",
            "api::run",
        ),
        (
            &[(LIB_RS, "#[cfg(test)]\nmod api;\n"), (API_RS, "pub mod inner {\n    pub fn run() -> u32 { 1 }\n}\n")],
            API_RS,
            "inner::run",
            "api::inner::run",
        ),
        (&[(LIB_RS, "pub mod api {\n    pub fn run() -> u32 { 1 }\n}\n")], LIB_RS, "api::run", "api::run"),
    ];
    for (files, path, in_file, qualified) in layouts {
        let file_form = format!("{LIB_RS}#api");
        let child = format!("{path}#run");
        let doc = declaring(&["api", &file_form, qualified, &child, path], &format!("Call `{qualified}` or `run`."));
        let mut committed = files.to_vec();
        committed.push(("geo/docs/api.md", &doc));
        let repo = Repo::new(&committed);
        let text = files.iter().find(|(file, _)| *file == path).unwrap().1;
        repo.write(path, &text.replace("{ 1 }", "{ 2 }"));

        assert_document(
            &repo.scan(),
            "geo/docs/api.md",
            vec![
                symbol("api", path, in_file),
                symbol(&file_form, path, in_file),
                symbol(qualified, path, in_file),
                symbol(&child, path, in_file),
                reason(DocumentReasonKind::DeclaredPath, path, path, None),
                reason(DocumentReasonKind::CodeSpan, qualified, path, Some(in_file)),
            ],
            &[],
        );
    }
}

#[test]
fn a_sibling_module_file_is_not_covered() {
    let doc = declaring(&["api", "geo/lib/src/lib.rs#api", "api::keep", "geo/lib/src/api.rs#keep"], "`api::keep` and `other::run`");
    let repo = Repo::new(&[
        (LIB_RS, "pub mod api;\npub mod other;\n"),
        (API_RS, "pub fn keep() {}\n"),
        ("geo/lib/src/other.rs", API),
        // In the module's directory, but no `mod` item mounts it.
        ("geo/lib/src/api/stray.rs", API),
        ("geo/docs/api.md", &doc),
    ]);
    repo.write("geo/lib/src/other.rs", API_EDITED);
    repo.write("geo/lib/src/api/stray.rs", API_EDITED);

    assert_document(
        &repo.scan(),
        "geo/docs/api.md",
        vec![reason(DocumentReasonKind::CodeSpan, "other::run", "geo/lib/src/other.rs", Some("run"))],
        &[],
    );
}

#[test]
fn a_removed_module_file_keeps_its_impact_from_the_base() {
    let doc = declaring(&["api", "geo/lib/src/lib.rs#api", "api::run", "geo/lib/src/api.rs#run", "geo/lib/src/api.rs"], "`api::run`");
    let children = |target: &str| [symbol(target, API_RS, "run"), symbol(target, API_RS, "keep")];
    let direct = || {
        vec![
            symbol("api::run", API_RS, "run"),
            symbol("geo/lib/src/api.rs#run", API_RS, "run"),
            reason(DocumentReasonKind::DeclaredPath, API_RS, API_RS, None),
            reason(DocumentReasonKind::CodeSpan, "api::run", API_RS, Some("run")),
        ]
    };

    // The header stays, so the module entries are still current.
    let repo = Repo::new(&[(LIB_RS, "pub mod api;\n"), (API_RS, API), ("geo/docs/api.md", &doc)]);
    repo.remove(API_RS);
    let mut expected = direct();
    expected.extend(children("api").into_iter().chain(children("geo/lib/src/lib.rs#api")));
    let outdated = "outdated-entry";
    assert_document(&repo.scan(), "geo/docs/api.md", expected.clone(), &[(5, outdated), (6, outdated), (7, outdated)]);

    // The header goes too.
    repo.write(LIB_RS, "pub fn other() {}\n");
    expected.extend([symbol("api", LIB_RS, "api"), symbol("geo/lib/src/lib.rs#api", LIB_RS, "api")]);
    let every: Vec<_> = (3..=7).map(|line| (line, outdated)).collect();
    assert_document(&repo.scan(), "geo/docs/api.md", expected, &every);
}

#[test]
fn unchanged_children_of_a_removed_module_header_are_not_reported() {
    let doc = declaring(&["api", "geo/lib/src/lib.rs#api", "api::keep"], "Body");
    let repo = Repo::new(&[(LIB_RS, "pub mod api;\n"), (API_RS, API), ("geo/docs/api.md", &doc)]);
    repo.write(LIB_RS, "pub fn other() {}\n");
    let header = || {
        vec![
            symbol("api", LIB_RS, "api"),
            symbol("geo/lib/src/lib.rs#api", LIB_RS, "api"),
            // Unedited, but no longer reachable by the name the entry uses.
            symbol("api::keep", API_RS, "keep"),
        ]
    };
    let outdated = [(3, "outdated-entry"), (4, "outdated-entry"), (5, "outdated-entry")];
    assert_document(&repo.scan(), "geo/docs/api.md", header(), &outdated);

    // Only the edited child joins the header.
    repo.write(API_RS, API_EDITED);
    let mut expected = header();
    expected.extend([symbol("api", API_RS, "run"), symbol("geo/lib/src/lib.rs#api", API_RS, "run")]);
    assert_document(&repo.scan(), "geo/docs/api.md", expected, &outdated);
}

#[test]
fn a_child_removed_from_a_surviving_inline_module_is_covered() {
    let doc = declaring(&["api", "geo/lib/src/lib.rs#api"], "Body");
    let repo = Repo::new(&[
        (LIB_RS, "pub mod api {\n    pub fn run() {}\n    pub fn keep() {}\n}\n"),
        ("geo/docs/api.md", &doc),
    ]);
    repo.write(LIB_RS, "pub mod api {\n    pub fn keep() {}\n}\n");

    assert_document(
        &repo.scan(),
        "geo/docs/api.md",
        vec![symbol("api", LIB_RS, "api::run"), symbol("geo/lib/src/lib.rs#api", LIB_RS, "api::run")],
        &[],
    );
}

#[test]
fn a_file_mounted_by_two_crates_declares_each_item_once() {
    let doc = declaring(&["api::run", "api", "geo/lib/src/main.rs#api"], "`api::run`");
    let repo = Repo::new(&[
        (LIB_RS, "pub mod api;\n"),
        ("geo/lib/src/main.rs", "mod api;\n\nfn main() {}\n"),
        (API_RS, API),
        ("geo/docs/api.md", &doc),
    ]);
    repo.write(API_RS, API_EDITED);

    let findings = repo.scan();

    // `api` names two `mod` items; `api::run` is one function.
    assert_document(
        &findings,
        "geo/docs/api.md",
        vec![
            symbol("api::run", API_RS, "run"),
            symbol("geo/lib/src/main.rs#api", API_RS, "run"),
            reason(DocumentReasonKind::CodeSpan, "api::run", API_RS, Some("run")),
        ],
        &[(4, "ambiguous-symbol")],
    );
}

#[test]
fn a_module_qualified_name_in_two_packages_is_ambiguous() {
    let doc = declaring(&["api::run", "geo/lib/src/lib.rs#api", "geo/lib/src/lib.rs#api::run"], "`api::run`");
    let repo = Repo::new(&[
        (LIB_RS, "pub mod api;\n"),
        (API_RS, API),
        ("geo/twin/Cargo.toml", "[package]\nname = \"twin\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("geo/twin/src/lib.rs", "pub mod api;\n"),
        ("geo/twin/src/api.rs", API),
        ("geo/docs/api.md", &doc),
    ]);
    repo.write(API_RS, API_EDITED);

    let findings = repo.scan();

    // `path#Name` names a declaration of that file, and `run` is not in
    // `lib.rs`.
    assert_document(
        &findings,
        "geo/docs/api.md",
        vec![symbol("geo/lib/src/lib.rs#api", API_RS, "run")],
        &[(3, "ambiguous-symbol"), (5, "missing-symbol")],
    );
    let found = findings_of(&findings);
    let candidates: Vec<_> =
        codes_in(&found, "api.md")[0].2["candidates"].as_array().unwrap().iter().map(|item| item["path"].as_str().unwrap()).collect();
    assert_eq!(candidates, [API_RS, "geo/twin/src/api.rs"]);
}

#[test]
fn a_raw_module_name_covers_and_qualifies() {
    let doc = declaring(&["type", "geo/lib/src/lib.rs#r#type", "geo/lib/src/lib.rs#type", "type::run"], "Body");
    let repo = Repo::new(&[(LIB_RS, "pub mod r#type;\n"), ("geo/lib/src/type.rs", API), ("geo/docs/api.md", &doc)]);
    repo.write("geo/lib/src/type.rs", API_EDITED);

    let path = "geo/lib/src/type.rs";
    assert_document(
        &repo.scan(),
        "geo/docs/api.md",
        ["type", "geo/lib/src/lib.rs#r#type", "geo/lib/src/lib.rs#type", "type::run"].map(|entry| symbol(entry, path, "run")).to_vec(),
        &[],
    );
}

// ── Reads through transclusion ───────────────────────────────────────

#[test]
fn transcluding_documents_walk_the_reverse_static_chain() {
    let repo = Repo::new(&[
        ("geo/lib/tests/fixtures/prompt.md", "::file ./part.md\n"),
        ("geo/lib/tests/fixtures/part.md", "::file ../../src/data.txt\n::file ./prompt.md\n"),
        ("geo/lib/src/data.txt", "one\n"),
        ("docs/links.md", "[data](../geo/lib/src/data.txt)\n"),
        ("ignored/copy.md", "::file ../geo/lib/src/data.txt\n"),
        (".gitignore", "ignored/\n"),
    ]);
    let root = repo.root();

    let reads = transcluding_documents(root, &strings(&["geo/lib/src/data.txt"]), &AdmitAll);

    let chain = |items: &[&str]| strings(items);
    assert_eq!(
        reads,
        [
            TransclusionRead {
                document: "geo/lib/tests/fixtures/part.md".into(),
                target: "geo/lib/src/data.txt".into(),
                chain: chain(&["geo/lib/tests/fixtures/part.md"]),
            },
            TransclusionRead {
                document: "geo/lib/tests/fixtures/prompt.md".into(),
                target: "geo/lib/src/data.txt".into(),
                chain: chain(&["geo/lib/tests/fixtures/prompt.md", "geo/lib/tests/fixtures/part.md"]),
            },
        ]
    );
}

#[test]
fn transcluding_documents_match_a_deleted_target_and_respect_the_observer() {
    let repo = Repo::new(&[
        ("a/reader.md", "::file ./gone.md\n"),
        ("b/secret.md", "::file ../a/gone.md\n"),
        ("a/gone.md", "old\n"),
    ]);
    repo.remove("a/gone.md");
    let recorder = Recorder::denying(&["b"]);

    let reads = transcluding_documents(repo.root(), &strings(&["a/gone.md"]), &recorder);

    assert_eq!(reads.iter().map(|read| read.document.as_str()).collect::<Vec<_>>(), ["a/reader.md"]);
}
