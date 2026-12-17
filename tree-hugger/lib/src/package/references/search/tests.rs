//! Level-private search rules: the per-language seed names a level looks
//! up and the candidate rule applied to stored and analyzed names.

use std::path::PathBuf;

use super::*;
use crate::SourceFile;

fn seed(language: ProgrammingLanguage, file: &str, name: &str, aliases: &[&str]) -> LevelSeed {
    LevelSeed {
        seed: ReferenceSeed {
            file: PathBuf::from(file),
            language,
            id: None,
            name: name.to_owned(),
            qualified_name: name.to_owned(),
            kind: SymbolKindV2::Function,
            scope: SymbolScope::Item,
            container_name: None,
        },
        aliases: aliases.iter().map(|alias| (*alias).to_owned()).collect(),
        target: Target::named(PathBuf::from(file), name.to_owned()),
    }
}

fn file(path: &str, language: ProgrammingLanguage, text: &str) -> InventoryFile {
    let source = SourceFile::from_historical_bytes(PathBuf::from(path), text.as_bytes().to_vec(), Some(language), |_| false)
        .expect("a UTF-8 source of a known language");
    InventoryFile { path: PathBuf::from(path), source }
}

const DECLARED: NameRoles = NameRoles { declared: true, exposed: false };
const EXPOSED: NameRoles = NameRoles { declared: false, exposed: true };
const BOTH: NameRoles = NameRoles { declared: true, exposed: true };

/// A level keeps one entry per inventory language with a compatible seed,
/// keyed by names normalized for that language, and requests their union
/// plus the module loader for an ECMAScript file.
#[test]
fn level_names_map_each_file_language_to_its_compatible_seeds() {
    use ProgrammingLanguage as L;
    let seeds = [
        seed(L::TypeScript, "src/api.ts", "parse", &["read"]),
        seed(L::Rust, "src/lib.rs", "r#type", &["type"]),
        seed(L::Rust, "src/other.rs", "type", &[]),
    ];
    let files = [
        file("src/use.js", L::JavaScript, "parse();\n"),
        file("src/main.rs", L::Rust, "fn main() {}\n"),
        file("src/more.rs", L::Rust, "fn more() {}\n"),
        file("tool.py", L::Python, "parse()\n"),
    ];
    let level = LevelNames::build(&files, &seeds);

    assert_eq!(level.requested, ["parse", "read", "require", "type"]);
    let mut languages: Vec<&str> = level.languages.keys().map(|language| language.name()).collect();
    languages.sort_unstable();
    assert_eq!(languages, [L::JavaScript.name(), L::Rust.name()], "no Python seed is compatible");

    let ecma = &level.languages[&L::JavaScript];
    assert_eq!(ecma.positions, [0], "a TypeScript seed reaches a JavaScript file");
    assert_eq!(ecma.names["parse"], [(0, DECLARED)]);
    assert_eq!(ecma.names["read"], [(0, EXPOSED)]);
    assert_eq!(ecma.spellings, BTreeSet::from(["parse".to_owned(), "read".to_owned()]));

    let rust = &level.languages[&L::Rust];
    assert_eq!(rust.positions, [1, 2]);
    assert_eq!(
        rust.names["type"],
        [(1, BOTH), (2, DECLARED)],
        "declared `r#type` and exposed `type` merge on one key; a same-named seed keeps its own position"
    );
    assert_eq!(rust.names.len(), 1);
    assert_eq!(rust.spellings, BTreeSet::from(["r#type".to_owned(), "type".to_owned()]));

    let none = LevelNames::build(&files[3..], &seeds);
    assert!(none.languages.is_empty() && none.requested.is_empty(), "no compatible file, no name to look up");
    let rust_only = LevelNames::build(&files[1..2], &seeds);
    assert_eq!(rust_only.requested, ["type"], "no ECMAScript file, no module loader");
}

/// A file's matched names are judged against its own language's seeds, so a
/// name another language contributed to the request proves nothing; a
/// module loader or dynamic `import()` admits a file whose text spells a
/// compatible seed, as authored.
#[test]
fn a_file_is_eligible_by_its_own_languages_names_or_the_loader_rule() {
    use ProgrammingLanguage as L;
    let seeds = [seed(L::TypeScript, "src/api.ts", "parse", &[]), seed(L::Rust, "src/lib.rs", "r#type", &[])];
    let plain = file("src/plain.js", L::JavaScript, "type();\n");
    let required = file("src/required.js", L::JavaScript, "const { read: parse } = require(\"./api\");\n");
    let unrelated = file("src/unrelated.js", L::JavaScript, "const { other } = require(\"./api\");\n");
    let dynamic = file("src/dynamic.js", L::JavaScript, "import(\"./api\").then((api) => api.parse());\n");
    let rust = file("src/main.rs", L::Rust, "fn main() { require(); parse(); }\n");
    let files = [plain, required, unrelated, dynamic, rust];
    let level = LevelNames::build(&files, &seeds);
    let ecma = &level.languages[&L::JavaScript];
    let rust_seeds = &level.languages[&L::Rust];
    let [plain, required, unrelated, dynamic, rust] = &files;

    assert!(level.requested.contains(&"type".to_owned()));
    assert!(!ecma.eligible(plain, ["type"]), "a Rust-only name does not make a JavaScript file eligible");
    assert!(ecma.eligible(plain, ["other", "parse"]));
    assert!(!ecma.eligible(plain, Vec::<String>::new()), "a trusted empty answer prunes the file");

    assert!(ecma.eligible(required, ["require"]), "the loader with the seed's spelling in the text");
    assert!(!ecma.eligible(required, Vec::<String>::new()), "the spelling alone is no loader signal");
    assert!(!ecma.eligible(unrelated, ["require"]), "the loader without a seed's spelling");
    assert!(ecma.eligible(dynamic, Vec::<String>::new()), "a dynamic import needs no indexed name");

    assert!(rust_seeds.eligible(rust, ["type"]), "the raw identifier's normalized key");
    assert!(!rust_seeds.eligible(rust, ["require", "parse"]), "neither the loader nor a TypeScript name applies to Rust");
}

/// A Rust crate in a fresh directory: `src/lib.rs` declares the modules of
/// `files` (each `src/<module>.rs`).
fn crate_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::TempDir::new().expect("a temporary directory");
    let modules: String = files.iter().map(|(module, _)| format!("pub mod {module};\n")).collect();
    std::fs::write(dir.path().join("Cargo.toml"), "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")
        .expect("write the manifest");
    std::fs::create_dir(dir.path().join("src")).expect("create src");
    std::fs::write(dir.path().join("src/lib.rs"), modules).expect("write the crate root");
    for (module, text) in files {
        std::fs::write(dir.path().join(format!("src/{module}.rs")), text).expect("write a module");
    }
    dir
}

fn inventory_of(dir: &Path) -> PackageInventory {
    let root = crate::file_identity(dir);
    let scope = super::super::inventory::PackageScope::discover(&root, &root).expect("a package scope");
    PackageInventory::capture(scope, HashMap::new()).expect("a captured inventory")
}

fn rust_family() -> BTreeSet<ResolverFamily> {
    BTreeSet::from([ResolverFamily::Rust])
}

/// The level seed of the modeled declaration `name` in the file at `path`,
/// as a request for a changed declaration builds it.
fn declared_seed(side: &Side<'_>, path: &Path, name: &str) -> LevelSeed {
    let analysis = side.models.get(path).expect("a modeled file");
    let analyzed = analysis.as_ref().as_ref().expect("an analyzed file");
    let record = analyzed.index.symbols.iter().find(|record| record.identity.name == name).expect("a declaration");
    let reference = ReferenceSeed {
        file: path.to_path_buf(),
        language: analyzed.index.language,
        id: Some(record.id.clone()),
        name: record.identity.name.clone(),
        qualified_name: record.identity.qualified_name.clone(),
        kind: record.kind,
        scope: record.scope,
        container_name: record.identity.container_name.clone(),
    };
    super::super::level_seed(side, &reference, None)
}

/// `(path, span, tier, owner)` of each site, in order.
type SiteKey = (PathBuf, TextSpan, Tier, Option<DependentOwner>);

fn site_keys(sites: &[RawSite]) -> Vec<SiteKey> {
    sites.iter().map(|site| (site.path.clone(), site.site.span.clone(), site.tier, site.owner.clone())).collect()
}

/// Runs one level over a fresh current side and returns its result with
/// the work the level alone did.
fn measured_level(
    inventory: &PackageInventory,
    cache: &crate::cache::SymbolCache,
    seeds: impl FnOnce(&Side<'_>) -> Vec<LevelSeed>,
) -> (Vec<LevelSeed>, LevelResult, crate::analysis::counters::WorkCounters) {
    let mut side = Side::build(inventory, CachePolicy::Use(cache), &rust_family());
    let seeds = seeds(&side);
    let before = crate::analysis::counters::work_counters();
    let result = search_level(&mut side, None, &seeds);
    let work = crate::analysis::counters::work_counters().since(before);
    (seeds, result, work)
}

/// Stores every inventory source's full analysis, so the cache holds its
/// occurrences and trusted name indexes.
fn prime(inventory: &PackageInventory, cache: &crate::cache::SymbolCache) {
    for file in &inventory.files {
        cache.query(file.source.clone(), &full_query()).expect("a primed analysis");
    }
}

/// The distinct analysis keys of the inventory's Rust sources.
fn rust_keys(inventory: &PackageInventory, cache: &crate::cache::SymbolCache) -> u64 {
    let keys: BTreeSet<String> = inventory
        .files
        .iter()
        .filter(|file| file.source.language() == ProgrammingLanguage::Rust)
        .map(|file| cache.key(&file.source).expect("an analysis key"))
        .collect();
    keys.len() as u64
}

const API: &str = "pub fn parse() -> u32 {\n    1\n}\n";
/// Both callers hold these bytes, so they share one analysis key.
const CALLER: &str = "use crate::api::parse as p;\n\npub fn run() -> u32 {\n    p()\n}\n";

fn absent(count: usize) -> Vec<LevelSeed> {
    (0..count).map(|at| seed(ProgrammingLanguage::Rust, "src/absent.rs", &format!("absent_{at:04}"), &[])).collect()
}

/// Seeds no file names cost the level no occurrence load, no name-index
/// key and no evidence entry; only the batched name statements grow, one
/// per batch of 768 names per index, never one per name.
#[test]
fn absent_seeds_add_no_work_beyond_name_batches() {
    let dir = crate_dir(&[("api", API), ("first", CALLER), ("second", CALLER)]);
    let db = tempfile::TempDir::new().expect("a database directory");
    let cache = crate::cache::SymbolCache::open(db.path().join("cache.db"));
    let inventory = inventory_of(dir.path());
    prime(&inventory, &cache);
    let root = crate::file_identity(dir.path());
    let api = root.join("src/api.rs");
    let callers = [root.join("src/first.rs"), root.join("src/second.rs")];

    let mut runs = Vec::new();
    for extra in [0, 16, 2_000] {
        let (seeds, result, work) = measured_level(&inventory, &cache, |side| {
            let mut seeds = vec![declared_seed(side, &api, "parse")];
            seeds.extend(absent(extra));
            seeds
        });
        assert_eq!(seeds.len(), extra + 1);
        assert!(result.sites[1..].iter().all(Vec::is_empty), "{extra} absent seeds: an absent seed has no site");
        runs.push((site_keys(&result.sites[0]), work));
    }

    let (control, work) = &runs[0];
    let paths: BTreeSet<&PathBuf> = control.iter().map(|(path, ..)| path).collect();
    assert_eq!(paths, callers.iter().collect(), "the control reaches both renamed-import callers: {control:?}");
    assert!(control.iter().all(|(_, _, tier, _)| *tier == Tier::Resolved), "{control:?}");
    assert!(work.package_evidence_index_entries > 0 && work.package_evidence_match_entries > 0, "{work:?}");
    assert_eq!(work.name_lookup_keys_checked, rust_keys(&inventory, &cache));
    for (sites, other) in &runs[1..] {
        assert_eq!(sites, control, "absent seeds change no control site");
        assert_eq!(other.name_index_fallbacks, 0, "{other:?}");
        assert_eq!(other.package_occurrence_loads, work.package_occurrence_loads);
        assert_eq!(other.name_lookup_keys_checked, work.name_lookup_keys_checked);
        assert_eq!(other.package_evidence_index_entries, work.package_evidence_index_entries);
        assert_eq!(other.package_evidence_match_entries, work.package_evidence_match_entries);
    }
    let statements: Vec<u64> = runs.iter().map(|(_, work)| work.name_match_queries).collect();
    assert_eq!(statements, [2, 2, 6], "two indexes, one key batch, then three name batches");
}

/// A level with no seed, or with no seed a file's language can refer to,
/// asks the cache nothing and loads no file.
#[test]
fn a_level_without_compatible_seeds_does_no_lookup_work() {
    let dir = crate_dir(&[("api", API), ("first", CALLER)]);
    let db = tempfile::TempDir::new().expect("a database directory");
    let cache = crate::cache::SymbolCache::open(db.path().join("cache.db"));
    let inventory = inventory_of(dir.path());
    prime(&inventory, &cache);

    for seeds in [Vec::new(), vec![seed(ProgrammingLanguage::Python, "tool.py", "parse", &[])]] {
        let count = seeds.len();
        let (_, result, work) = measured_level(&inventory, &cache, |_| seeds);
        assert_eq!(result.sites.len(), count);
        assert!(result.sites.iter().all(Vec::is_empty));
        assert_eq!(
            (work.name_lookup_keys_checked, work.name_match_queries, work.package_occurrence_loads),
            (0, 0, 0),
            "{count} seeds: {work:?}"
        );
    }
}

/// A name every stored index answers as unused prunes every file before
/// occurrence analysis: one trust check per distinct analysis, one
/// statement per index, and no evidence work.
#[test]
fn a_trusted_empty_answer_skips_occurrence_analysis() {
    let dir = crate_dir(&[("api", API), ("first", CALLER), ("second", CALLER)]);
    let db = tempfile::TempDir::new().expect("a database directory");
    let cache = crate::cache::SymbolCache::open(db.path().join("cache.db"));
    let inventory = inventory_of(dir.path());
    prime(&inventory, &cache);
    let distinct = rust_keys(&inventory, &cache);
    let rust_files = inventory.files.iter().filter(|file| file.source.language() == ProgrammingLanguage::Rust).count();
    assert!((distinct as usize) < rust_files, "the identical callers share one analysis key");

    let (_, result, work) = measured_level(&inventory, &cache, |_| absent(1));
    assert!(result.sites[0].is_empty());
    assert_eq!(work.name_lookup_keys_checked, distinct);
    assert_eq!(work.name_match_queries, 2);
    assert_eq!(work.name_index_fallbacks, 0);
    assert_eq!(work.package_occurrence_loads, 0);
    assert_eq!((work.package_evidence_index_entries, work.package_evidence_match_entries), (0, 0));
}

/// A use of a raw-identifier import renamed to itself is one evidence
/// name reached three ways (declared `r#type`, exposed `type`, and the
/// import's alias); the call is offered to the seed once, with all three.
#[test]
fn one_occurrence_is_offered_once_with_every_reach() {
    let dir = crate_dir(&[
        ("api", "pub fn r#type() -> u32 {\n    1\n}\n"),
        ("caller", "use crate::api::r#type as r#type;\n\npub fn run() -> u32 {\n    r#type()\n}\n"),
    ]);
    let inventory = inventory_of(dir.path());
    let mut side = Side::build(&inventory, CachePolicy::Disabled, &rust_family());
    let path = crate::file_identity(dir.path()).join("src/caller.rs");
    let file = inventory.files.iter().find(|file| file.path == path).expect("the caller");
    side.analyze_full(&[file]);
    let seeds = [seed(ProgrammingLanguage::Rust, "src/api.rs", "r#type", &["type"])];
    let level = LevelNames::build(&inventory.files, &seeds);
    let rust = &level.languages[&ProgrammingLanguage::Rust];

    let analysis = side.full.get(&path).cloned().expect("analyzed");
    let analyzed = analysis.as_ref().as_ref().expect("a clean analysis");
    let index = &analyzed.index;
    let site = UseSite { path: &file.path, source: &file.source, index };
    let records: HashMap<&SymbolId, &SymbolRecord> = index.symbols.iter().map(|record| (&record.id, record)).collect();
    let cx = FileCx {
        path: &file.path,
        site: &site,
        index,
        records: &records,
        resolver: side.resolver(ProgrammingLanguage::Rust),
        current: &side,
        base: None,
    };
    let evidence = FileEvidence::build(&cx);
    let mut visited = 0;
    let matched = evidence.matches(rust, &mut visited);

    let call = index
        .occurrences
        .iter()
        .position(|occurrence| occurrence.kind == OccurrenceKind::Call && occurrence.field_use.is_none())
        .expect("the ordinary call");
    let offered: Vec<&(usize, Reach)> = matched[&0].occurrences.iter().filter(|(ordinal, _)| *ordinal == call).collect();
    assert_eq!(offered.len(), 1, "{:?}", matched[&0].occurrences);
    assert_eq!(offered[0].1, Reach { declared: true, exposed: true, alias: true, bound: false });
    assert!(visited > 0);
}
