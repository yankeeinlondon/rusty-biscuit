//! The repository files a package's Rust code reads by a path it spells
//! (`tree_hugger::package::references::input_reads`): which spellings count,
//! where each resolves, the declaration and Cargo target that hold it, and a
//! cached analysis serving another checkout of the same bytes.

use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::TempDir;
use tree_hugger::cache::{CacheLookup, CacheMiss, SymbolCache, testing};
use tree_hugger::change::CachePolicy;
use tree_hugger::package::manifest::CargoTargetKind;
use tree_hugger::package::references::input_reads::{
    InputRead, InputReadReport, ReadAnchor, ReadKind, ReadRole, package_input_reads,
};
use tree_hugger::package::references::{PackageInventory, PackageScope};
use tree_hugger::{Capability, SourceFile, SymbolQuery};

const MANIFEST: &str = "[package]\nname = \"pkg\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

const LIB: &str = r#"//! Ships its guide.
pub const GUIDE: &str = include_str!("../README.md");
pub static LOGO: &[u8] = include_bytes!("../assets/logo.png");

pub fn defaults() -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("config/default.toml")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod inline {
    const SCHEMA: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/schemas/s.json"));
}
"#;

/// Mounted by `#[cfg(test)] mod tests;`: test code with no gate of its own.
const UNIT_TESTS: &str = r#"fn fixture() -> String {
    std::fs::read_to_string(manifest_dir!().join("tests/fixtures/unit.json")).unwrap()
}
"#;

const INTEGRATION: &str = r#"use std::path::PathBuf;
use std::process::Command;

const CASES: &[&str] = &["docs/cases/a.md", "docs/cases/b.md", "single.md"];

fn helper() -> String {
    std::fs::read_to_string(repo_root().join("docs/helper.md")).unwrap()
}

#[test]
fn walks_documents() {
    let root = repo_root();
    for case in CASES {
        let _ = std::fs::read(root.join(case));
    }
    let guide = root.join("docs").join("guide.md");
    let text = include_str!("../../docs/guide.md");
}

#[test]
fn reads_package_files() {
    let fixtures = manifest_dir!().join("tests/fixtures");
    let input = fixtures.join("input.json");
    let shared = manifest_dir!().parent().unwrap().join("docs/shared.md");
    assert!(manifest_dir!().join("schemas").join("v1").exists());
}

#[test]
fn ignores_scratch_and_dynamic_paths() {
    let dir = tempfile::tempdir().unwrap();
    let scratch = dir.path().join(".claude/skills/x/SKILL.md");
    let root = dir.path().to_path_buf();
    let shadowed = root.join("docs/temp.md");
    let name = "x";
    let dynamic = repo_root().join(format!("docs/{name}.md"));
    Command::new("scripts/run.sh").arg("docs/arg.md");
    let relative = std::path::Path::new("docs/relative.md");
    let coarse = repo_root().join("docs");
    let home = manifest_dir!().parent().unwrap().join("pkg");
}
"#;

/// A checkout with one package, `pkg/`, under the repository root.
fn checkout(dir: &Path) -> PathBuf {
    let root = dir.to_path_buf();
    for (path, text) in [
        ("pkg/Cargo.toml", MANIFEST),
        ("pkg/src/lib.rs", LIB),
        ("pkg/src/tests.rs", UNIT_TESTS),
        ("pkg/tests/reads.rs", INTEGRATION),
    ] {
        let path = root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    tree_hugger::file_identity(&root)
}

fn inventory(root: &Path) -> PackageInventory {
    let package = root.join("pkg");
    let scope = PackageScope::discover(&package, root).unwrap();
    PackageInventory::capture(scope, Default::default()).unwrap()
}

fn reads(root: &Path, cache: CachePolicy<'_>) -> InputReadReport {
    let report = package_input_reads(&inventory(root), root, cache);
    assert!(report.failed.is_empty(), "{:?}", report.failed);
    report
}

/// The reads of `file` (package-relative, `/`-separated).
fn of<'r>(report: &'r InputReadReport, root: &Path, file: &str) -> Vec<&'r InputRead> {
    let path = file.split('/').fold(root.join("pkg"), |path, part| path.join(part));
    report.reads.iter().filter(|read| read.reader == path).collect()
}

/// The one read whose span is exactly the quoted `literal`.
fn at<'r>(reads: &[&'r InputRead], source: &str, literal: &str) -> &'r InputRead {
    let quoted = format!("\"{literal}\"");
    let found: Vec<&&InputRead> = reads
        .iter()
        .filter(|read| source.get(read.fact.span.start_byte as usize..read.fact.span.end_byte as usize) == Some(quoted.as_str()))
        .collect();
    assert_eq!(found.len(), 1, "one read at {literal}: {reads:#?}");
    found[0]
}

fn line_of(source: &str, literal: &str) -> u32 {
    let start = source.find(&format!("\"{literal}\"")).unwrap();
    source[..start].matches('\n').count() as u32 + 1
}

fn owner(read: &InputRead) -> Option<&str> {
    read.owner.as_ref().map(|owner| owner.qualified_name.as_str())
}

#[test]
fn embeds_resolve_beside_the_declaring_file_and_ship_from_the_library() {
    let dir = TempDir::new().unwrap();
    let root = checkout(dir.path());
    let report = reads(&root, CachePolicy::Disabled);
    let lib = of(&report, &root, "src/lib.rs");

    let guide = at(&lib, LIB, "../README.md");
    assert_eq!((guide.fact.anchor, guide.fact.kind, guide.fact.path.as_str()), (ReadAnchor::DeclaringFile, ReadKind::Embed, "../README.md"));
    assert_eq!(guide.paths, ["pkg/README.md"]);
    assert!(!guide.directory_prefix);
    assert_eq!(guide.role, ReadRole::ShippedEmbed);
    assert_eq!(owner(guide), Some("GUIDE"));
    assert_eq!(guide.fact.span.start.line, line_of(LIB, "../README.md"));
    assert_eq!(guide.fact.span.end_byte - guide.fact.span.start_byte, "\"../README.md\"".len() as u32);
    assert_eq!(guide.targets.iter().map(|target| target.kind).collect::<Vec<_>>(), [CargoTargetKind::Lib]);

    let logo = at(&lib, LIB, "../assets/logo.png");
    assert_eq!((logo.fact.kind, logo.role, owner(logo)), (ReadKind::Embed, ReadRole::ShippedEmbed, Some("LOGO")));
    assert_eq!(logo.paths, ["pkg/assets/logo.png"]);

    // `concat!(env!("CARGO_MANIFEST_DIR"), "/…")` is under the manifest,
    // and an inline `#[cfg(test)]` module is test code.
    let schema = at(&lib, LIB, "/schemas/s.json");
    assert_eq!((schema.fact.anchor, schema.fact.kind), (ReadAnchor::ManifestRoot, ReadKind::Embed));
    assert_eq!(schema.paths, ["pkg/schemas/s.json"]);
    assert!(schema.fact.test_context);
    assert_eq!((schema.role, owner(schema)), (ReadRole::TestRead, Some("inline::SCHEMA")));

    // A read in shipped library code is not a test read.
    let defaults = at(&lib, LIB, "config/default.toml");
    assert_eq!((defaults.fact.anchor, defaults.fact.kind), (ReadAnchor::ManifestRoot, ReadKind::Read));
    assert_eq!(defaults.paths, ["pkg/config/default.toml"]);
    assert_eq!((defaults.role, owner(defaults)), (ReadRole::NonTestRead, Some("defaults")));
    assert_eq!(lib.len(), 4, "{lib:#?}");
}

#[test]
fn a_file_mounted_by_a_cfg_test_declaration_is_test_code() {
    let dir = TempDir::new().unwrap();
    let root = checkout(dir.path());
    let report = reads(&root, CachePolicy::Disabled);
    let unit = of(&report, &root, "src/tests.rs");
    let fixture = at(&unit, UNIT_TESTS, "tests/fixtures/unit.json");
    assert!(!fixture.fact.test_context, "nothing in the file gates it");
    assert_eq!(fixture.targets.len(), 1);
    assert!(fixture.targets[0].test_context && fixture.targets[0].kind == CargoTargetKind::Lib);
    assert_eq!((fixture.role, owner(fixture)), (ReadRole::TestRead, Some("fixture")));
    assert_eq!(fixture.paths, ["pkg/tests/fixtures/unit.json"]);
}

#[test]
fn manifest_joins_bindings_parent_hops_and_macro_arguments_resolve_under_the_package() {
    let dir = TempDir::new().unwrap();
    let root = checkout(dir.path());
    let report = reads(&root, CachePolicy::Disabled);
    let tests = of(&report, &root, "tests/reads.rs");

    let fixtures = at(&tests, INTEGRATION, "tests/fixtures");
    assert_eq!((fixtures.fact.anchor, fixtures.paths.as_slice()), (ReadAnchor::ManifestRoot, &["pkg/tests/fixtures".to_string()][..]));
    assert!(fixtures.directory_prefix, "a named subdirectory is read below");
    assert!(fixtures.matches("pkg/tests/fixtures/deep/x.json"));
    assert!(!fixtures.matches("pkg/tests/fixtures-old/x.json"), "whole components only");

    let input = at(&tests, INTEGRATION, "input.json");
    assert_eq!((input.fact.path.as_str(), input.paths.as_slice()), ("tests/fixtures/input.json", &["pkg/tests/fixtures/input.json".to_string()][..]));
    assert_eq!((input.role, owner(input)), (ReadRole::TestRead, Some("reads_package_files")));
    assert_eq!(input.targets[0].kind, CargoTargetKind::Test);

    let shared = at(&tests, INTEGRATION, "docs/shared.md");
    assert_eq!((shared.fact.path.as_str(), shared.paths.as_slice()), ("../docs/shared.md", &["docs/shared.md".to_string()][..]));

    // Inside `assert!(…)`, whose arguments the grammar leaves as tokens.
    let nested = at(&tests, INTEGRATION, "v1");
    assert_eq!(nested.paths, ["pkg/schemas/v1"]);
    assert_eq!(nested.fact.span.start.line, line_of(INTEGRATION, "v1"));
}

#[test]
fn repository_joins_follow_a_scoped_binding_and_listed_tables() {
    let dir = TempDir::new().unwrap();
    let root = checkout(dir.path());
    let report = reads(&root, CachePolicy::Disabled);
    let tests = of(&report, &root, "tests/reads.rs");

    let helper = at(&tests, INTEGRATION, "docs/helper.md");
    assert_eq!((helper.fact.anchor, helper.paths.as_slice()), (ReadAnchor::RepositoryRoot, &["docs/helper.md".to_string()][..]));
    let helper_owner = helper.owner.as_ref().unwrap();
    assert_eq!((helper_owner.qualified_name.as_str(), helper_owner.is_runnable_test), ("helper", false));
    assert_eq!(helper.role, ReadRole::TestRead, "the integration target is test code");

    let guide = at(&tests, INTEGRATION, "guide.md");
    assert_eq!((guide.fact.path.as_str(), guide.fact.kind), ("docs/guide.md", ReadKind::Read));
    assert!(guide.owner.as_ref().unwrap().is_runnable_test);
    let embedded = at(&tests, INTEGRATION, "../../docs/guide.md");
    assert_eq!((embedded.fact.kind, embedded.paths.as_slice()), (ReadKind::Embed, &["docs/guide.md".to_string()][..]));
    assert_eq!(embedded.role, ReadRole::TestRead);

    // A table of full paths, in a file that reads through a root, names
    // either a repository or a package path; one component is too coarse.
    let case = at(&tests, INTEGRATION, "docs/cases/a.md");
    assert_eq!(case.fact.anchor, ReadAnchor::Listed);
    assert_eq!(case.paths, ["docs/cases/a.md", "pkg/docs/cases/a.md"]);
    assert_eq!((case.role, owner(case)), (ReadRole::TestRead, Some("CASES")));
    at(&tests, INTEGRATION, "docs/cases/b.md");
    assert!(!tests.iter().any(|read| read.paths.iter().any(|path| path.ends_with("single.md"))), "{tests:#?}");
}

#[test]
fn scratch_dynamic_process_and_coarse_paths_are_not_reads() {
    let dir = TempDir::new().unwrap();
    let root = checkout(dir.path());
    let report = reads(&root, CachePolicy::Disabled);
    let tests = of(&report, &root, "tests/reads.rs");

    for omitted in ["SKILL.md", "docs/temp.md", "run.sh", "docs/arg.md", "docs/relative.md", "docs/x"] {
        assert!(
            !tests.iter().any(|read| read.paths.iter().any(|path| path.contains(omitted))),
            "{omitted} is not a read: {tests:#?}"
        );
    }
    // A top-level directory or one holding the package names no file read
    // below it.
    let coarse = at(&tests, INTEGRATION, "docs");
    assert!(!coarse.directory_prefix && !coarse.matches("docs/guide.md"));
    let home = at(&tests, INTEGRATION, "pkg");
    assert_eq!(home.paths, ["pkg"]);
    assert!(!home.directory_prefix && !home.matches("pkg/src/lib.rs"));
    assert_eq!(tests.len(), 11, "{:#?}", tests.iter().map(|read| &read.paths).collect::<Vec<_>>());
}

fn reads_query() -> SymbolQuery {
    SymbolQuery::new().capabilities([Capability::Declarations, Capability::Flags, Capability::InputReads])
}

#[test]
fn a_warm_analysis_rebases_the_same_facts_in_a_second_checkout() {
    let cache_dir = TempDir::new().unwrap();
    let cache = SymbolCache::open(cache_dir.path().join("cache.db"));
    let first = TempDir::new().unwrap();
    let second = TempDir::new().unwrap();
    let (one, two) = (checkout(first.path()), checkout(second.path()));

    let cold = reads(&one, CachePolicy::Use(&cache));
    // Every Rust source of the second checkout is served from the first
    // one's stored analyses, with the same anchor-relative facts.
    for file in ["src/lib.rs", "src/tests.rs", "tests/reads.rs"] {
        let path = file.split('/').fold(two.join("pkg"), |path, part| path.join(part));
        let cached = cache.query(SourceFile::read(&path).unwrap(), &reads_query()).unwrap();
        assert_eq!(cached.lookup, CacheLookup::Hit, "{file}");
        let facts: Vec<_> = of(&cold, &one, file).iter().map(|read| read.fact.clone()).collect();
        assert_eq!(cached.result.index.input_reads.as_ref(), Some(&facts), "{file}");
    }

    let warm = reads(&two, CachePolicy::Use(&cache));
    assert_eq!(warm.reads.len(), cold.reads.len());
    for (cold, warm) in cold.reads.iter().zip(&warm.reads) {
        assert_eq!((&cold.fact, &cold.paths, cold.role), (&warm.fact, &warm.paths, warm.role));
        assert!(cold.reader.starts_with(&one) && warm.reader.starts_with(&two));
        assert_eq!(cold.reader.strip_prefix(&one).unwrap(), warm.reader.strip_prefix(&two).unwrap());
    }
}

#[test]
fn an_input_reads_section_of_another_revision_is_recomputed() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("reads.rs");
    std::fs::write(&path, "const DOC: &str = include_str!(\"../docs/x.md\");\n").unwrap();
    let db = dir.path().join("cache.db");
    let cache = SymbolCache::open(db.clone());
    let query = SymbolQuery::new().capabilities([Capability::InputReads]);
    let lookup = |cache: &SymbolCache| cache.query(SourceFile::read(&path).unwrap(), &query).unwrap();

    let cold = lookup(&cache);
    assert_eq!(cold.lookup, CacheLookup::Miss(CacheMiss::Absent));
    assert_eq!(cold.result.index.input_reads.as_ref().map(Vec::len), Some(1));
    let mut entry = testing::read_entry(&db);
    assert_eq!(entry["input_reads"]["revision"], json!(1));
    entry["input_reads"]["revision"] = json!(0);
    testing::write_entry(&db, &entry);

    let stale = lookup(&SymbolCache::open(db.clone()));
    assert!(
        matches!(&stale.lookup, CacheLookup::Miss(CacheMiss::Malformed(reason)) if reason.contains("another revision")),
        "{:?}",
        stale.lookup
    );
    assert_eq!(stale.result.index.input_reads, cold.result.index.input_reads);
    assert_eq!(lookup(&SymbolCache::open(db)).lookup, CacheLookup::Hit, "rewritten");
}

#[test]
fn input_reads_are_empty_outside_rust_and_absent_unless_requested() {
    let dir = TempDir::new().unwrap();
    let python = dir.path().join("reads.py");
    std::fs::write(&python, "DOC = open('docs/x.md').read()\n").unwrap();
    let source = SourceFile::read(&python).unwrap();
    let index = source.clone().query(&SymbolQuery::new().capabilities([Capability::InputReads])).unwrap().index;
    assert_eq!(index.input_reads, Some(Vec::new()));
    assert_eq!(source.query(&SymbolQuery::new()).unwrap().index.input_reads, None);
    assert!(!SymbolQuery::complete_index().requires(Capability::InputReads));
}
