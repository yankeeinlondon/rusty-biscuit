//! How often one `tree_hugger::blast_radius` run reads each current source
//! from disk: the comparison's capture reads every eligible changed source
//! of the scope once, and the package inventory takes those outcomes (bytes
//! or read failure) whether or not the comparison reported the file, reading
//! only the sources no comparison captured. Counted through
//! `work_counters` (`current_comparison_captures`, `inventory_source_reads`,
//! `base_source_reads`, `live_config_reads`, `manifest_reads`); nextest
//! runs each test in its own process.

use std::collections::{BTreeSet, HashMap};
use std::num::NonZeroUsize;
use std::path::Path;

use tempfile::TempDir;
use tree_hugger::cache::SymbolCache;
use tree_hugger::change::{CachePolicy, ChangeSideKind};
use tree_hugger::package::checkout::ChangedBase;
use tree_hugger::package::references::{CapturedSource, PackageInventory, PackageScope};
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{
    BlastEntry, BlastRadiusReport, BlastRadiusRequest, DependentSearch, SymbolQuery, SymbolScope, WorkCounters,
    portable_relative, work_counters,
};

const MAIN: &str = "refs/heads/main";

struct Repo {
    dir: TempDir,
}

impl Repo {
    fn committed(files: &[(&str, &[u8])]) -> Self {
        let dir = TempDir::new().unwrap();
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head(MAIN);
        git2::Repository::init_opts(dir.path(), &opts).unwrap();
        let repo = Self { dir };
        for (path, contents) in files {
            repo.write(path, contents);
        }
        let git = git2::Repository::open(repo.path()).unwrap();
        let mut index = git.index().unwrap();
        index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
        index.write().unwrap();
        let signature = git2::Signature::now("reads fixture", "fixture@example.com").unwrap();
        let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
        git.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &[]).unwrap();
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, contents: impl AsRef<[u8]>) {
        let full = self.path().join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }

    /// Stages `contents` at `relative`, then restores the committed bytes on
    /// disk: the path is changed in the index only.
    fn stage_then_restore(&self, relative: &str, contents: &str) {
        let committed = std::fs::read(self.path().join(relative)).unwrap();
        self.write(relative, contents);
        let git = git2::Repository::open(self.path()).unwrap();
        let mut index = git.index().unwrap();
        index.add_path(Path::new(relative)).unwrap();
        index.write().unwrap();
        self.write(relative, committed);
    }
}

const PACKAGE: &[u8] = b"{\"name\":\"demo\"}\n";
const API: &str = "export function api(value: number): number {\n  return value;\n}\n";

fn caller(n: u32) -> String {
    format!("import {{ api }} from './api';\n\nexport function use{n}() {{\n  return api({n});\n}}\n")
}

/// A TS API, three callers and one caller no change touches.
fn package() -> Repo {
    let callers: Vec<(String, String)> = (1..=4).map(|n| (format!("c{n}.ts"), caller(n))).collect();
    let mut files: Vec<(&str, &[u8])> = vec![("package.json", PACKAGE), ("api.ts", API.as_bytes())];
    files.extend(callers.iter().map(|(path, contents)| (path.as_str(), contents.as_bytes())));
    Repo::committed(&files)
}

/// The edited API; caller 1 staged then restored on disk, caller 2 given a
/// file-level comment, caller 3 edited significantly.
fn edited_package() -> Repo {
    let repo = package();
    repo.write("api.ts", API.replace("value: number)", "value: number, strict: boolean)"));
    repo.stage_then_restore("c1.ts", &caller(1).replace("api(1)", "api(10)"));
    repo.write("c2.ts", format!("// a note\n{}", caller(2)));
    repo.write("c3.ts", caller(3).replace("return api(3);", "const doubled = api(3) * 2;\n  return doubled;"));
    repo
}

fn request<'a>(start: &'a Path, cache: CachePolicy<'a>) -> BlastRadiusRequest<'a> {
    BlastRadiusRequest {
        start,
        base: ChangedBase::Omitted,
        selection: SourceSelection::default(),
        cache,
        query: SymbolQuery::new().scopes([SymbolScope::Item, SymbolScope::Member]),
        has_declaration_selectors: false,
        changes: BTreeSet::new(),
        classes: BTreeSet::new(),
        include_formatting: false,
        dependents: DependentSearch::Search { depth: NonZeroUsize::MIN, include_name_only: false },
    }
}

/// `request`'s report and the work it did.
fn counted(request: BlastRadiusRequest<'_>) -> (BlastRadiusReport, WorkCounters) {
    let before = work_counters();
    let report = tree_hugger::blast_radius(request).unwrap();
    (report, work_counters().since(before))
}

/// (comparison captures, inventory reads).
fn reads(work: &WorkCounters) -> (u64, u64) {
    (work.current_comparison_captures, work.inventory_source_reads)
}

fn names(report: &BlastRadiusReport) -> Vec<String> {
    report
        .entries
        .iter()
        .map(|entry| match entry {
            BlastEntry::Symbol(symbol) => format!("{:?} {}", symbol.change.kind, symbol.change.name),
            BlastEntry::FileLevel(file) => format!(
                "file-level {}",
                portable_relative(file.current_path.as_deref().or(file.base_path.as_deref()).unwrap(), &report.root)
            ),
        })
        .collect()
}

/// Each dependent of `name` as `tier path#owner`.
fn dependents(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    let found = report
        .entries
        .iter()
        .find_map(|entry| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.name == name => symbol.dependents.as_ref(),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no searched change named {name} in {:?}", names(report)));
    found
        .dependents
        .iter()
        .map(|dependent| {
            let owner = dependent.owner.as_ref().map_or("-", |owner| owner.qualified_name.as_str());
            format!("{:?} {}#{owner}", dependent.tier, portable_relative(&dependent.path, &report.root))
        })
        .collect()
}

fn relative(report: &BlastRadiusReport, paths: impl IntoIterator<Item = impl AsRef<Path>>) -> Vec<String> {
    paths.into_iter().map(|path| portable_relative(path.as_ref(), &report.root)).collect()
}

const ALL_CALLERS: [&str; 4] = [
    "Resolved c1.ts#use1",
    "Resolved c2.ts#use2",
    "Resolved c3.ts#use3",
    "Resolved c4.ts#use4",
];

/// R2-F6.1, R2-F6.2, R2-F6.5: the restored caller (empty comparison), the
/// commented caller (formatting filtered, or kept with
/// `include_formatting`) and the significant edit are each read once, by
/// the comparison; the inventory reads only the untouched caller. The
/// dependents are the same uncached, cold and warm.
#[test]
fn each_captured_caller_is_read_once_whatever_its_comparison_kept() {
    let repo = edited_package();
    let db = TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    let mut shapes = Vec::new();
    for (label, policy) in [("uncached", CachePolicy::Disabled), ("cold", CachePolicy::Use(&cache)), ("warm", CachePolicy::Use(&cache))] {
        for include_formatting in [false, true] {
            let mut request = request(repo.path(), policy);
            request.include_formatting = include_formatting;
            let (report, work) = counted(request);
            let expected_names: &[&str] = if include_formatting {
                &["Modified api", "file-level c2.ts", "Modified use3"]
            } else {
                &["Modified api", "Modified use3"]
            };
            assert_eq!(names(&report), expected_names, "{label}");
            assert_eq!(reads(&work), (4, 1), "{label}, formatting {include_formatting}: api, c1, c2, c3 then c4 alone");
            assert!(report.errors.is_empty(), "{label}: {:?}", report.errors);
            assert_eq!(report.coverage.files_searched, 5, "{label}");
            shapes.push((dependents(&report, "api"), report.coverage.clone()));
        }
    }
    assert_eq!(shapes[0].0, ALL_CALLERS);
    assert!(shapes.iter().all(|shape| *shape == shapes[0]), "{shapes:?}");
}

/// R2-F6.3: a file filter naming the API still captures the callers for
/// move pairing, and the inventory takes those bytes.
#[test]
fn a_file_filter_hands_the_unselected_callers_bytes_to_the_inventory() {
    let repo = edited_package();
    let mut filtered = request(repo.path(), CachePolicy::Disabled);
    filtered.selection.inputs = vec!["api.ts".to_string()];
    let (report, work) = counted(filtered);
    assert_eq!(names(&report), ["Modified api"]);
    assert_eq!(reads(&work), (4, 1));
    assert_eq!(dependents(&report, "api"), ALL_CALLERS);
}

/// R2-F6.4: a current side with recovered syntax, a base side that cannot
/// be read and a current side that is not UTF-8 all fail their comparison;
/// their captured current outcome is what the inventory uses, so none is
/// read again and the undecodable one is inaccessible with the comparison's
/// own message. A deleted caller has no current bytes and no inventory
/// entry.
#[test]
fn a_failed_comparison_hands_its_captured_current_outcome_to_the_inventory() {
    let latin1: &[u8] = b"// caf\xe9\nexport function use2() {\n  return 2;\n}\n";
    let callers: Vec<(String, String)> = (1..=5).map(|n| (format!("c{n}.ts"), caller(n))).collect();
    let mut files: Vec<(&str, &[u8])> = vec![("package.json", PACKAGE), ("api.ts", API.as_bytes())];
    files.extend(callers.iter().map(|(path, contents)| (path.as_str(), contents.as_bytes())));
    files.retain(|(path, _)| *path != "c2.ts");
    files.push(("c2.ts", latin1));
    let repo = Repo::committed(&files);
    repo.write("api.ts", API.replace("value: number)", "value: number, strict: boolean)"));
    repo.write("c1.ts", [b"// caf\xe9\n".as_slice(), caller(1).as_bytes()].concat());
    repo.write("c2.ts", caller(2));
    repo.write("c3.ts", caller(3).replace("export function use3() {", "export function use3( {"));
    std::fs::remove_file(repo.path().join("c5.ts")).unwrap();

    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(reads(&work), (4, 1), "api, c1, c2, c3 then c4 alone");
    let errors: Vec<(String, ChangeSideKind)> =
        report.errors.iter().map(|error| (portable_relative(&error.path, &report.root), error.side)).collect();
    assert_eq!(
        errors,
        [
            ("c1.ts".to_string(), ChangeSideKind::Current),
            ("c2.ts".to_string(), ChangeSideKind::Base),
            ("c3.ts".to_string(), ChangeSideKind::Current),
        ]
    );
    assert_eq!(relative(&report, report.coverage.inaccessible.iter().map(|file| &file.path)), ["c1.ts"]);
    assert_eq!(report.coverage.inaccessible[0].message, report.errors[0].message);
    assert_eq!(relative(&report, report.coverage.limited_files.iter().map(|file| &file.path)), ["c3.ts"]);
    assert_eq!(
        dependents(&report, "api"),
        ["NameOnly c2.ts#use2", "NameOnly c4.ts#use4"]
    );
}

/// A captured read failure is the file's inaccessible entry: the path is
/// not read again, whatever is on disk now.
#[test]
fn a_captured_read_failure_is_inaccessible_without_a_second_read() {
    let repo = package();
    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let failed = root.join("c1.ts");
    let captured = HashMap::from([(failed.clone(), CapturedSource::Unreadable("permission denied".to_string()))]);
    let before = work_counters();
    let inventory = PackageInventory::capture(scope, captured).unwrap();
    assert_eq!(work_counters().since(before).inventory_source_reads, 4, "api and c2..c4, not c1");
    assert_eq!(inventory.inaccessible.len(), 1);
    assert_eq!(inventory.inaccessible[0].path, failed);
    assert!(inventory.inaccessible[0].message.ends_with(": permission denied"), "{:?}", inventory.inaccessible[0]);
    assert!(inventory.files.iter().all(|file| file.path != failed));
}

/// R2-F6.5: a skipped search (`--no-dependents`, `--count`) never enters
/// the inventory.
#[test]
fn a_skipped_search_reads_no_package_source() {
    let repo = edited_package();
    let mut skipped = request(repo.path(), CachePolicy::Disabled);
    skipped.dependents = DependentSearch::Skip;
    let (report, work) = counted(skipped);
    assert_eq!(names(&report), ["Modified api", "Modified use3"]);
    assert_eq!(reads(&work), (4, 0));
    assert_eq!(work.base_inventory_walks, 0);
}

/// R2-F6.6: a source below a manifest added today is outside the parent's
/// scope, so neither the comparison nor the inventory reads it; its base
/// side, still in scope by the base tree, is the removal. With the nested
/// manifest committed too, its base blob is not read either.
#[test]
fn a_nested_package_source_is_never_read() {
    let child = "export function child(): number {\n  return 1;\n}\n";
    let repo = Repo::committed(&[
        ("package.json", PACKAGE),
        ("api.ts", API.as_bytes()),
        ("c4.ts", caller(4).as_bytes()),
        ("nested/child.ts", child.as_bytes()),
    ]);
    repo.write("api.ts", API.replace("value: number)", "value: number, strict: boolean)"));
    repo.write("nested/package.json", "{\"name\":\"nested\"}\n");
    repo.write("nested/child.ts", child.replace("return 1;", "return 2;"));
    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(names(&report), ["Modified api", "Removed child"]);
    assert_eq!(reads(&work), (1, 1), "api, then c4 alone");
    assert_eq!(dependents(&report, "api"), ["Resolved c4.ts#use4"]);

    let committed = Repo::committed(&[
        ("package.json", PACKAGE),
        ("api.ts", API.as_bytes()),
        ("c4.ts", caller(4).as_bytes()),
        ("nested/package.json", b"{\"name\":\"nested\"}\n"),
        ("nested/child.ts", child.as_bytes()),
    ]);
    committed.write("api.ts", API.replace("value: number)", "value: number, strict: boolean)"));
    committed.write("nested/child.ts", child.replace("return 1;", "return 2;"));
    let (report, work) = counted(request(committed.path(), CachePolicy::Disabled));
    assert_eq!(names(&report), ["Modified api"]);
    assert_eq!(reads(&work), (1, 1));
    assert_eq!(work.base_source_reads, 1, "the api blob alone");
}

/// Base blobs the comparison read are what the base inventory of a
/// searched removal uses: each is read once.
#[test]
fn a_searched_removal_reads_each_compared_base_blob_once() {
    let repo = package();
    repo.write("api.ts", "export function other(): number {\n  return 0;\n}\n");
    std::fs::remove_file(repo.path().join("c4.ts")).unwrap();
    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(names(&report), ["Added other", "Removed api", "Removed use4", "file-level c4.ts"]);
    assert_eq!(work.base_inventory_walks, 1);
    // api and c4 by the comparison, then c1..c3 and the `package.json`
    // configuration by the base inventory.
    assert_eq!(work.base_source_reads, 6);
    assert_eq!(reads(&work), (1, 3));
}

// ─── Files that are both a source and a manifest ────────────────────────
//
// `Package.swift` is a Swift source, a package marker and the Swift
// resolver's configuration; `setup.py` is a Python source and a marker.
// Each is read at most once per run: by the comparison when it changed,
// else by the inventory when a search needs it. Package discovery detects
// a presence-only marker by metadata, and the live configuration takes a
// listed source's bytes (`live_config_reads`, `manifest_reads`).

const GEO_MANIFEST: &str =
    "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Geo\",\n    targets: [.target(name: \"Geo\")]\n)\n";
const GEO_API: &str = "public func area() -> Int { return 1 }\n";
const GEO_CALLER: &str = "func run() -> Int { return area() }\n";

fn geo(manifest: &[u8]) -> Repo {
    Repo::committed(&[
        ("Package.swift", manifest),
        ("Sources/Geo/Api.swift", GEO_API.as_bytes()),
        ("Sources/Geo/Caller.swift", GEO_CALLER.as_bytes()),
    ])
}

fn edit_area(repo: &Repo) {
    repo.write("Sources/Geo/Api.swift", GEO_API.replace("return 1", "return 2"));
}

/// (comparison captures, inventory reads, live configuration reads,
/// discovery manifest reads).
fn all_reads(work: &WorkCounters) -> (u64, u64, u64, u64) {
    (work.current_comparison_captures, work.inventory_source_reads, work.live_config_reads, work.manifest_reads)
}

fn skipped(start: &Path) -> BlastRadiusRequest<'_> {
    let mut request = request(start, CachePolicy::Disabled);
    request.dependents = DependentSearch::Skip;
    request
}

/// Each configuration limit as `file: reason`.
fn config_limits(report: &BlastRadiusReport) -> Vec<String> {
    report
        .coverage
        .config_limits
        .iter()
        .map(|limit| format!("{}: {}", portable_relative(&limit.path, &report.root), limit.reason))
        .collect()
}

/// R3-F5.1: an edited `Package.swift` is read once, by the comparison; the
/// inventory and the resolver's configuration take those bytes, and
/// discovery reads no marker content. `--count` reads the same once.
#[test]
fn an_edited_swift_manifest_is_one_snapshot_for_comparison_inventory_and_config() {
    let repo = geo(GEO_MANIFEST.as_bytes());
    edit_area(&repo);
    repo.write("Package.swift", format!("{GEO_MANIFEST}// a note\n"));
    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(all_reads(&work), (2, 1, 0, 0), "Api and Package.swift compared, Caller by the inventory");
    assert_eq!(dependents(&report, "area"), ["Resolved Sources/Geo/Caller.swift#run"]);
    assert!(config_limits(&report).is_empty(), "{:?}", config_limits(&report));

    let (_, work) = counted(skipped(repo.path()));
    assert_eq!(all_reads(&work), (2, 0, 0, 0));
}

/// R3-F5.2: an unchanged `Package.swift` is read once by the inventory when
/// a search needs it, and not at all by a skipped search.
#[test]
fn an_unchanged_swift_manifest_is_read_once_when_the_search_needs_it() {
    let repo = geo(GEO_MANIFEST.as_bytes());
    edit_area(&repo);
    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(all_reads(&work), (1, 2, 0, 0), "Api compared, Caller and Package.swift by the inventory");
    assert_eq!(dependents(&report, "area"), ["Resolved Sources/Geo/Caller.swift#run"]);

    let (_, work) = counted(skipped(repo.path()));
    assert_eq!(all_reads(&work), (1, 0, 0, 0));
}

/// A `Package.swift` that is not UTF-8 is inaccessible as a source and,
/// through the same bytes, still the resolver's "is not UTF-8" limit:
/// whether the comparison read it (edited) or the inventory did
/// (unchanged).
#[test]
fn a_non_utf8_swift_manifest_reaches_the_configuration_limit_through_the_shared_bytes() {
    let latin1 = [GEO_MANIFEST.as_bytes(), b"// caf\xe9\n"].concat();
    for edited in [true, false] {
        let repo = if edited { geo(GEO_MANIFEST.as_bytes()) } else { geo(&latin1) };
        if edited {
            repo.write("Package.swift", &latin1);
        }
        edit_area(&repo);
        let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
        let expected = if edited { (2, 1, 0, 0) } else { (1, 2, 0, 0) };
        assert_eq!(all_reads(&work), expected, "edited {edited}");
        assert_eq!(config_limits(&report), ["Package.swift: is not UTF-8"], "edited {edited}");
        assert_eq!(relative(&report, report.coverage.inaccessible.iter().map(|file| &file.path)), ["Package.swift"]);
        assert_eq!(dependents(&report, "area"), ["NameOnly Sources/Geo/Caller.swift#run"], "edited {edited}");
    }
}

/// A `Package.swift` the source walk excludes is still configuration, read
/// once by itself.
#[test]
fn an_excluded_swift_manifest_is_read_once_as_configuration() {
    let repo = geo(GEO_MANIFEST.as_bytes());
    repo.write(".ignore", "Package.swift\n");
    edit_area(&repo);
    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(all_reads(&work), (1, 1, 1, 0), "Api compared, Caller by the inventory, the manifest as configuration");
    assert_eq!(report.coverage.files_searched, 2);
    assert_eq!(dependents(&report, "area"), ["Resolved Sources/Geo/Caller.swift#run"]);
}

const SETUP: &str = "from setuptools import setup\n\nsetup(name=\"demo\")\n";
const MATH: &str = "def add(a, b):\n    return a + b\n";
const USE_ADD: &str = "from .math import add\n\ndef run():\n    return add(1, 2)\n";

/// R3-F5.3: a `setup.py` package's discovery reads no marker content; an
/// edited `setup.py` is read once, by the comparison, and an unchanged one
/// once by the inventory when a search needs it.
#[test]
fn a_python_setup_marker_is_found_by_metadata_and_read_once_as_a_source() {
    for edited in [true, false] {
        let repo = Repo::committed(&[
            ("setup.py", SETUP.as_bytes()),
            ("pkg/__init__.py", b""),
            ("pkg/math.py", MATH.as_bytes()),
            ("pkg/use.py", USE_ADD.as_bytes()),
        ]);
        repo.write("pkg/math.py", MATH.replace("a + b", "b + a"));
        if edited {
            repo.write("setup.py", format!("# a note\n{SETUP}"));
        }
        let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
        let expected = if edited { (2, 2, 0, 0) } else { (1, 3, 0, 0) };
        assert_eq!(all_reads(&work), expected, "edited {edited}");
        assert_eq!(report.coverage.files_searched, 4, "edited {edited}");
        assert_eq!(dependents(&report, "add"), ["Resolved pkg/use.py#run"], "edited {edited}");

        let (_, work) = counted(skipped(repo.path()));
        let expected = if edited { (2, 0, 0, 0) } else { (1, 0, 0, 0) };
        assert_eq!(all_reads(&work), expected, "edited {edited}, skipped");
    }
}

/// R3-F5.4: the refs package search (both directions share it) discovers
/// the selected declaration's package and captures its inventory with the
/// declaring file's bytes. A Swift or Python marker is not read by
/// discovery, and `Package.swift` is read once, as a source that is also
/// the configuration.
#[test]
fn the_refs_package_search_reads_each_two_purpose_file_once() {
    let swift = geo(GEO_MANIFEST.as_bytes());
    let python = Repo::committed(&[
        ("setup.py", SETUP.as_bytes()),
        ("pkg/__init__.py", b""),
        ("pkg/math.py", MATH.as_bytes()),
        ("pkg/use.py", USE_ADD.as_bytes()),
    ]);
    for (repo, declaring, sources) in [(&swift, "Sources/Geo/Api.swift", 3), (&python, "pkg/math.py", 4)] {
        let root = tree_hugger::file_identity(repo.path());
        let path = root.join(declaring);
        let source = tree_hugger::SourceFile::read(&path).unwrap();
        let before = work_counters();
        let scope = PackageScope::discover(path.parent().unwrap(), &root).unwrap();
        let inventory = PackageInventory::capture(scope, HashMap::from([(path.clone(), source.into())])).unwrap();
        let work = work_counters().since(before);
        assert_eq!(inventory.scope.root, root, "{declaring}");
        assert_eq!(inventory.files.len(), sources, "{declaring}");
        assert_eq!(all_reads(&work), (0, sources as u64 - 1, 0, 0), "{declaring}");
    }
    let root = tree_hugger::file_identity(swift.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, HashMap::new()).unwrap();
    assert_eq!(inventory.config.get("Package.swift").unwrap().bytes, GEO_MANIFEST.as_bytes());
}

/// R3-F5.5: the base inventory of a searched removal reads `Package.swift`
/// once, as a source and its configuration, as the current side does.
#[test]
fn a_searched_swift_removal_reads_the_base_manifest_once() {
    let repo = geo(GEO_MANIFEST.as_bytes());
    repo.write("Sources/Geo/Api.swift", "public func other() -> Int { return 0 }\n");
    let (report, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(work.base_inventory_walks, 1);
    assert_eq!(work.base_source_reads, 3, "the Api blob by the comparison, then Caller and Package.swift");
    assert_eq!(all_reads(&work), (1, 2, 0, 0));
    assert_eq!(dependents(&report, "area"), ["Resolved Sources/Geo/Caller.swift#run"]);
    let BlastEntry::Symbol(area) = report.entries.iter().find(|entry| matches!(entry, BlastEntry::Symbol(symbol) if symbol.change.name == "area")).unwrap() else {
        unreachable!()
    };
    assert!(area.dependents.as_ref().unwrap().dependents.iter().all(|dependent| dependent.dangling));
}

/// R3-F5.5: in a Node package `package.json` is no source; discovery reads
/// it to rule out a workspace root and the configuration reads it once.
#[test]
fn a_node_manifest_is_read_by_discovery_and_once_as_configuration() {
    let repo = edited_package();
    let (_, work) = counted(request(repo.path(), CachePolicy::Disabled));
    assert_eq!(all_reads(&work), (4, 1, 1, 1));
}

/// A captured read failure of `Package.swift` is both its inaccessible
/// entry and its configuration limit: the configuration does not try again.
#[test]
fn a_captured_swift_manifest_read_failure_is_also_its_configuration_limit() {
    let repo = geo(GEO_MANIFEST.as_bytes());
    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let manifest = root.join("Package.swift");
    let captured = HashMap::from([(manifest.clone(), CapturedSource::Unreadable("permission denied".to_string()))]);
    let before = work_counters();
    let inventory = PackageInventory::capture(scope, captured).unwrap();
    assert_eq!(all_reads(&work_counters().since(before)), (0, 2, 0, 0), "Api and Caller alone");
    assert_eq!(inventory.inaccessible.iter().map(|file| &file.path).collect::<Vec<_>>(), [&manifest]);
    assert!(inventory.config.get("Package.swift").is_none());
    let limits: Vec<(&Path, &str)> =
        inventory.config.unreadable.iter().map(|limit| (limit.path.as_path(), limit.reason.as_str())).collect();
    assert_eq!(limits, [(manifest.as_path(), "cannot be read: permission denied")]);
}
