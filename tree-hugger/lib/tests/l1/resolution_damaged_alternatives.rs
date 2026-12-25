//! A lookup proves "no target" or "this target" only when every source that
//! could change its answer parsed cleanly: a redirected forwarder, the
//! other branch of a wildcard barrel, or a sibling of a package or
//! namespace, not only the files of the route it returns. The package
//! model records each source's parse fact while it is built, so judging a
//! target, hop or consulted source loads no occurrence detail. These cases
//! cover the current and pinned-base lookups behind `dangling`, incoming,
//! outgoing and depth searches, relations and fields, the controls whose
//! proofs stand, and the occurrence work each judgment does.

use tree_hugger::cache::SymbolCache;
use tree_hugger::change::CachePolicy;
use tree_hugger::package::references::{PackageInventory, PackageScope, PackageTargets, package_targets};
use tree_hugger::{DependentSearch, SourceFile, SymbolQuery, WorkCounters, file_identity, portable_relative, work_counters};

use crate::resolution_support::*;

const PACKAGE: (&str, &str) = ("package.json", "{\"name\": \"calc\"}\n");
const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const PYPROJECT: (&str, &str) = ("pyproject.toml", "[project]\nname = \"demo\"\n");

const API: &str = "export function gone() {\n  return 1;\n}\nexport const kept = 1;\n";
const REPLACEMENT: &str = "export function other() {\n  return 1;\n}\n";
const USE: &str = "import { gone } from './entry';\n\nexport function run() {\n  return gone();\n}\n";
const TOP: &str = "import { run } from './use';\n\nexport function top() {\n  return run();\n}\n";
const NAMED: &str = "export { gone } from './api';\n";
const WILDCARD: &str = "export * from './api';\nexport * from './replacement';\n";
const UNFINISHED: &str = "function writing(\n";

/// `src/use.<ext>` calls `gone` through `src/entry.<ext>` (`entry`), beside
/// `src/replacement.<ext>` and a caller of `run` in `src/top.<ext>`.
fn ecma(ext: &str, entry: &str) -> Repo {
    Repo::committed(&[
        PACKAGE,
        (&format!("src/api.{ext}"), API),
        (&format!("src/entry.{ext}"), entry),
        (&format!("src/replacement.{ext}"), REPLACEMENT),
        (&format!("src/use.{ext}"), USE),
        (&format!("src/top.{ext}"), TOP),
    ])
}

fn damage(repo: &Repo, relative: &str) {
    repo.write(relative, format!("{}{UNFINISHED}", repo.read(relative)));
}

/// The report uncached, then from a cold and a warm cache, at `depth`.
fn runs(repo: &Repo, depth: usize) -> Vec<tree_hugger::BlastRadiusReport> {
    let db = tempfile::TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    let mut reports = vec![tree_hugger::blast_radius(request(repo.path(), depth)).unwrap()];
    for _ in 0..2 {
        let mut cached = request(repo.path(), depth);
        cached.cache = CachePolicy::Use(&cache);
        reports.push(tree_hugger::blast_radius(cached).unwrap());
    }
    reports
}

fn inventory(repo: &Repo) -> PackageInventory {
    let root = file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap()
}

/// The outgoing target names of `relative` and the limited files, uncached.
fn outgoing(repo: &Repo, relative: &str) -> (Vec<String>, Vec<String>) {
    let root = file_identity(repo.path());
    let found: PackageTargets = package_targets(&inventory(repo), &root.join(relative), CachePolicy::Disabled);
    (
        found.targets.iter().map(|(_, target)| target.qualified_name.clone()).collect(),
        found.limited_files.iter().map(|file| portable_relative(&file.path, &root)).collect(),
    )
}

fn call(tier: &str, ext: &str) -> String {
    match tier {
        "dangling" => format!("Resolved dangling src/use.{ext}#run — Call gone@4:10"),
        "limited" => format!("NameOnly src/use.{ext}#run — Call gone@4:10 (incomplete_sources)"),
        _ => format!("Resolved src/use.{ext}#run — Call gone@4:10"),
    }
}

/// R4-F1.1 (JS/TS): the forwarder is redirected to a module that ends with
/// an unfinished declaration; the recovered tree may have dropped `gone`.
/// Completing the module proves the use dangling again, and a replacement
/// that exports `gone` rules dangling out.
#[test]
fn a_redirect_to_a_recovered_module_proves_no_dangling_use() {
    for ext in ["ts", "js"] {
        let repo = ecma(ext, NAMED);
        repo.remove(&format!("src/api.{ext}"));
        repo.write(&format!("src/entry.{ext}"), "export { gone } from './replacement';\n");
        damage(&repo, &format!("src/replacement.{ext}"));
        for report in runs(&repo, 1) {
            assert_eq!(removed_dependents(&report, "gone"), [call("limited", ext)], "{ext}");
            assert_eq!(limited_files(&report), [format!("src/replacement.{ext}")], "{ext}");
        }

        repo.write(&format!("src/replacement.{ext}"), REPLACEMENT);
        assert_eq!(removed_dependents(&run(repo.path()), "gone"), [call("dangling", ext)], "{ext} completed");

        repo.write(&format!("src/replacement.{ext}"), format!("{REPLACEMENT}export function gone() {{\n  return 2;\n}}\n"));
        assert!(removed_dependents(&run(repo.path()), "gone").is_empty(), "{ext} replacement");
    }
}

/// R4-F1.1 (Python): `from .replacement import gone` in a recovered module.
#[test]
fn a_python_redirect_to_a_recovered_module_proves_no_dangling_use() {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("pkg/__init__.py", ""),
        ("pkg/api.py", "def gone():\n    return 1\n"),
        ("pkg/entry.py", "from .api import gone\n"),
        ("pkg/replacement.py", "def other():\n    return 1\n"),
        ("pkg/caller.py", "from .entry import gone\n\ndef run():\n    return gone()\n"),
    ]);
    repo.remove("pkg/api.py");
    repo.write("pkg/entry.py", "from .replacement import gone\n");
    repo.write("pkg/replacement.py", "def other():\n    return 1\n\ndef writing(\n");
    for report in runs(&repo, 1) {
        assert_eq!(dependents(&report, "gone"), ["NameOnly pkg/caller.py#run — Call gone@4:12 (incomplete_sources)"]);
        assert_eq!(limited_files(&report), ["pkg/replacement.py"]);
    }
    repo.write("pkg/replacement.py", "def other():\n    return 1\n");
    assert_eq!(dependents(&run(repo.path()), "gone"), ["Resolved dangling pkg/caller.py#run — Call gone@4:12"], "completed");
}

/// R4-F1.1 (Rust): `pub use crate::replacement::gone` into a recovered
/// module.
#[test]
fn a_rust_redirect_to_a_recovered_module_proves_no_dangling_use() {
    let repo = Repo::committed(&[
        CARGO,
        ("src/lib.rs", "pub mod api;\npub mod entry;\npub mod replacement;\nmod caller;\n"),
        ("src/api.rs", "pub fn gone() -> u8 {\n    1\n}\n"),
        ("src/entry.rs", "pub use crate::api::gone;\n"),
        ("src/replacement.rs", "pub fn other() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "use crate::entry::gone;\n\npub fn run() -> u8 {\n    gone()\n}\n"),
    ]);
    repo.remove("src/api.rs");
    repo.write("src/lib.rs", "pub mod entry;\npub mod replacement;\nmod caller;\n");
    repo.write("src/entry.rs", "pub use crate::replacement::gone;\n");
    repo.write("src/replacement.rs", "pub fn other() -> u8 {\n    1\n}\n\nfn writing(\n");
    for report in runs(&repo, 1) {
        assert_eq!(dependents(&report, "gone"), ["NameOnly src/caller.rs#run — Call gone@4:5 (incomplete_sources)"]);
        assert_eq!(limited_files(&report), ["src/replacement.rs"]);
    }
    repo.write("src/replacement.rs", "pub fn other() -> u8 {\n    1\n}\n");
    assert_eq!(dependents(&run(repo.path()), "gone"), ["Resolved dangling src/caller.rs#run — Call gone@4:5"], "completed");
}

/// R4-F1.2: the competing branch of a wildcard barrel parsed with recovery,
/// on disk or only in the base; a clean branch leaves the use dangling.
#[test]
fn a_recovered_wildcard_branch_proves_no_dangling_use() {
    for ext in ["ts", "js"] {
        let remove = |repo: &Repo| repo.write(&format!("src/api.{ext}"), "export const kept = 1;\n");
        assert_damage_withholds_dangling(
            || ecma(ext, WILDCARD),
            &format!("src/replacement.{ext}"),
            UNFINISHED,
            remove,
            "gone",
            &[call("limited", ext)],
        );
        let repo = ecma(ext, WILDCARD);
        remove(&repo);
        assert_eq!(dependents(&run(repo.path()), "gone"), [call("dangling", ext)], "{ext} clean branch");
    }
}

/// R4-F1.3: the kept, edited `gone` is reached through a wildcard barrel
/// whose other branch parsed with recovery. Neither the incoming nor the
/// outgoing search proves it, so depth stops at the first edge, and the
/// branch is a limited file. A clean branch proves both, and the caller of
/// `run` is reached at distance two.
#[test]
fn a_recovered_wildcard_branch_withholds_incoming_outgoing_and_depth() {
    for ext in ["ts", "js"] {
        let replacement = format!("src/replacement.{ext}");
        let repo = ecma(ext, WILDCARD);
        repo.edit(&format!("src/api.{ext}"), "return 1", "return 2");
        damage(&repo, &replacement);
        for report in runs(&repo, 2) {
            assert_eq!(dependents(&report, "gone"), [call("limited", ext)], "{ext}");
            assert_eq!(limited_files(&report), std::slice::from_ref(&replacement), "{ext}");
        }
        assert_eq!(outgoing(&repo, &format!("src/use.{ext}")), (Vec::new(), vec![replacement.clone()]), "{ext}");

        repo.write(&replacement, REPLACEMENT);
        for report in runs(&repo, 2) {
            assert_eq!(dependents(&report, "gone"), [
                call("resolved", ext),
                format!("Resolved @2 src/top.{ext}#top — Call run@4:10"),
            ]);
        }
        assert_eq!(outgoing(&repo, &format!("src/use.{ext}")), (vec!["gone".to_string()], Vec::new()), "{ext} clean");
    }
}

/// R4-F1.4: a relation and a field use through a forwarder redirected into
/// a recovered module.
#[test]
fn relations_and_fields_through_a_redirect_to_a_recovered_module_are_not_dangling() {
    let kid = "import { Shape } from './entry';\n\nexport class Kid extends Shape {}\n";
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/shape.ts", "export class Shape {}\n"),
        ("src/entry.ts", "export { Shape } from './shape';\n"),
        ("src/replacement.ts", "export class Other {}\n"),
        ("src/kid.ts", kid),
    ]);
    repo.remove("src/shape.ts");
    repo.write("src/entry.ts", "export { Shape } from './replacement';\n");
    repo.write("src/replacement.ts", format!("export class Other {{}}\n{UNFINISHED}"));
    for report in runs(&repo, 1) {
        assert_eq!(dependents(&report, "Shape"), ["NameOnly src/kid.ts#Kid — Extends Shape@3:26 (incomplete_sources)"]);
    }
    repo.write("src/replacement.ts", "export class Other {}\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved dangling src/kid.ts#Kid — Extends Shape@3:26"], "completed");

    let read = "use crate::fwd::P;\n\npub fn read(p: &P) -> u8 {\n    p.x\n}\n\npub fn call(p: &P) -> u8 {\n    p.area()\n}\n\npub fn chain(p: &P) -> u8 {\n    p.inner.x\n}\n";
    let repo = Repo::committed(&[
        CARGO,
        ("src/lib.rs", "pub mod point;\npub mod fwd;\npub mod replacement;\nmod caller;\n"),
        ("src/point.rs", "pub struct P {\n    pub x: u8,\n    pub inner: Box<P>,\n}\nimpl P {\n    pub fn area(&self) -> u8 { self.x }\n}\n"),
        ("src/fwd.rs", "pub use crate::point::P;\n"),
        ("src/replacement.rs", "pub struct Q;\n"),
        ("src/caller.rs", read),
    ]);
    repo.remove("src/point.rs");
    repo.write("src/lib.rs", "pub mod fwd;\npub mod replacement;\nmod caller;\n");
    repo.write("src/fwd.rs", "pub use crate::replacement::P;\n");
    repo.write("src/replacement.rs", "pub struct Q;\n\npub struct Writing {\n");
    for report in runs(&repo, 1) {
        assert_eq!(removed_dependents(&report, "x"), [
            "NameOnly src/caller.rs#read — Usage p.x@4:7 (incomplete_sources)",
            "NameOnly src/caller.rs#chain — Usage p.inner.x@12:13 (incomplete_sources)",
        ]);
        assert_eq!(removed_dependents(&report, "area"), ["NameOnly src/caller.rs#call — Call p.area@8:7 (incomplete_sources)"]);
        assert_eq!(limited_files(&report), ["src/replacement.rs"]);
    }
    repo.write("src/replacement.rs", "pub struct Q;\n");
    let report = run(repo.path());
    assert_eq!(removed_dependents(&report, "x"), [
        "Resolved dangling src/caller.rs#read — Usage p.x@4:7",
        "Resolved dangling src/caller.rs#chain — Usage p.inner.x@12:13",
    ]);
    assert_eq!(removed_dependents(&report, "area"), ["Resolved dangling src/caller.rs#call — Call p.area@8:7"]);
}

/// R4-F1.7 (control): a Lua forwarder with an unfinished local before its
/// return keeps its own limit on either side, and a Rust wildcard through
/// a missing module keeps `module_not_in_tree` beside a damaged branch.
#[test]
fn withheld_lua_and_rust_wildcard_proofs_keep_their_limits() {
    let lua = |fwd: &str| {
        Repo::committed(&[
            ("a/b.lua", "local M = {}\n\nfunction M.f()\n  return 1\nend\n\nreturn M\n"),
            ("a/fwd.lua", fwd),
            ("use.lua", "local b = require(\"a.fwd\")\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
        ])
    };
    let forwarder = "return require(\"a.b\")\n";
    let damaged = "local function writing(\nreturn require(\"a.b\")\n";
    let expected = ["NameOnly use.lua#run — Call b.f@4:12 (unsupported_form)"];
    let repo = lua(forwarder);
    repo.remove("a/b.lua");
    repo.write("a/fwd.lua", damaged);
    assert_eq!(dependents(&run(repo.path()), "M.f"), expected, "on disk");
    let repo = lua(damaged);
    repo.remove("a/b.lua");
    repo.write("a/fwd.lua", forwarder);
    assert_eq!(dependents(&run(repo.path()), "M.f"), expected, "in the base");

    let repo = Repo::committed(&[
        CARGO,
        ("src/lib.rs", "pub mod api;\npub mod entry;\npub mod replacement;\nmod caller;\n"),
        ("src/api.rs", "pub fn gone() -> u8 {\n    1\n}\n"),
        ("src/entry.rs", "pub use crate::api::*;\npub use crate::replacement::*;\n"),
        ("src/replacement.rs", "pub fn other() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "use crate::entry::gone;\n\npub fn run() -> u8 {\n    gone()\n}\n"),
    ]);
    repo.remove("src/api.rs");
    repo.write("src/replacement.rs", "pub fn other() -> u8 {\n    1\n}\n\nfn writing(\n");
    assert_eq!(dependents(&run(repo.path()), "gone"), ["NameOnly src/caller.rs#run — Call gone@4:5 (module_not_in_tree)"]);
}

/// R4-F1.8 (control): a named route that leaves the damaged module off its
/// path proves its target and, for a removal, its absence; a completed
/// competing wildcard export is ambiguous and ends depth traversal.
#[test]
fn a_named_route_around_damage_and_a_competing_export_keep_their_results_ts() {
    named_route_around_damage_and_a_competing_export("ts");
}

#[test]
fn a_named_route_around_damage_and_a_competing_export_keep_their_results_js() {
    named_route_around_damage_and_a_competing_export("js");
}

fn named_route_around_damage_and_a_competing_export(ext: &str) {
    let replacement = format!("src/replacement.{ext}");
    let repo = ecma(ext, NAMED);
    repo.edit(&format!("src/api.{ext}"), "return 1", "return 2");
    damage(&repo, &replacement);
    for report in runs(&repo, 2) {
        assert_eq!(dependents(&report, "gone"), [
            call("resolved", ext),
            format!("Resolved @2 src/top.{ext}#top — Call run@4:10"),
        ]);
        assert_eq!(limited_files(&report), std::slice::from_ref(&replacement), "{ext}");
    }
    assert_eq!(outgoing(&repo, &format!("src/use.{ext}")), (vec!["gone".to_string()], vec![replacement.clone()]));

    let repo = ecma(ext, NAMED);
    repo.write(&format!("src/api.{ext}"), "export const kept = 1;\n");
    damage(&repo, &replacement);
    for report in runs(&repo, 1) {
        assert_eq!(dependents(&report, "gone"), [call("dangling", ext)], "{ext} removal around the damage");
    }

    let repo = ecma(ext, WILDCARD);
    repo.write(&replacement, format!("{REPLACEMENT}export function gone() {{\n  return 3;\n}}\n"));
    repo.recommit();
    repo.edit(&format!("src/api.{ext}"), "return 1", "return 2");
    for report in runs(&repo, 2) {
        assert_eq!(dependents(&report, "gone"), [format!(
            "NameOnly src/use.{ext}#run — Call gone@4:10 (ambiguous_binding)"
        )]);
    }
}

/// The fixture for the occurrence-work cases: `src/use.ts` calls `gone`
/// through the named forwarder `src/entry.ts`; `src/other.ts` is off the
/// route; `src/api.ts` calls only `Math.abs`.
fn routed() -> Repo {
    Repo::committed(&[
        PACKAGE,
        ("src/api.ts", "export function gone() {\n  return Math.abs(1);\n}\n"),
        ("src/entry.ts", NAMED),
        ("src/use.ts", USE),
        ("src/other.ts", REPLACEMENT),
    ])
}

/// Stores the declarations of every source, as `hug functions` would.
fn declarations_only(repo: &Repo, cache: &SymbolCache) {
    for relative in ["src/api.ts", "src/entry.ts", "src/use.ts", "src/other.ts"] {
        if let Ok(source) = SourceFile::read(repo.path().join(relative)) {
            cache.query(source, &SymbolQuery::new()).unwrap();
        }
    }
}

fn counted<T>(work: impl FnOnce() -> T) -> (T, WorkCounters) {
    let before = work_counters();
    let found = work();
    (found, work_counters().since(before))
}

/// R4-F4.1 and R4-F4.4: the outgoing targets of `use.ts` load occurrence
/// detail for `use.ts` alone; judging the target and the forwarder reads
/// their parse fact from the package model. A path outside the inventory
/// loads nothing.
#[test]
fn outgoing_targets_load_occurrences_for_the_asked_file_only() {
    let repo = routed();
    let db = tempfile::TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    declarations_only(&repo, &cache);
    let root = file_identity(repo.path());
    let inventory = inventory(&repo);
    for policy in [CachePolicy::Use(&cache), CachePolicy::Disabled] {
        let (found, work) = counted(|| package_targets(&inventory, &root.join("src/use.ts"), policy));
        assert_eq!(found.targets.iter().map(|(_, target)| target.qualified_name.as_str()).collect::<Vec<_>>(), ["gone"]);
        assert_eq!(work.package_occurrence_loads, 1, "use.ts alone");
    }
    let (_, work) = counted(|| package_targets(&inventory, &root.join("src/missing.ts"), CachePolicy::Use(&cache)));
    assert_eq!(work.package_occurrence_loads, 0, "a path outside the inventory");
}

/// R4-F4.2 and R4-F4.4: a removal's pinned-base target and forwarder are
/// judged without loading their occurrences; only the current candidates
/// are loaded, and a changes-only run loads none.
#[test]
fn a_pinned_base_lookup_loads_no_base_occurrences() {
    let repo = routed();
    repo.remove("src/api.ts");
    let (report, work) = counted(|| tree_hugger::blast_radius(request(repo.path(), 1)).unwrap());
    assert_eq!(dependents(&report, "gone"), ["Resolved dangling src/use.ts#run — Call gone@4:10"]);
    // Uncached, every current source of the language is a candidate.
    assert_eq!(work.package_occurrence_loads, 3, "entry.ts, use.ts and other.ts");

    let mut skipped = request(repo.path(), 1);
    skipped.dependents = DependentSearch::Skip;
    let (_, work) = counted(|| tree_hugger::blast_radius(skipped).unwrap());
    assert_eq!(work.package_occurrence_loads, 0, "changes only");
}

/// R4-F4.3: with declaration-only entries, the cold incoming search
/// builds the name index of every source (each is loaded once); a warm
/// search then loads only the candidates the name index keeps, at either depth,
/// however the target and forwarder are judged.
#[test]
fn an_incoming_search_loads_occurrences_for_its_candidates_only() {
    let repo = routed();
    repo.edit("src/api.ts", "Math.abs(1)", "Math.abs(2)");
    let db = tempfile::TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    declarations_only(&repo, &cache);
    let searched = |depth: usize| {
        let mut cached = request(repo.path(), depth);
        cached.cache = CachePolicy::Use(&cache);
        counted(|| tree_hugger::blast_radius(cached).unwrap())
    };
    let (report, work) = searched(1);
    assert_eq!(dependents(&report, "gone"), ["Resolved src/use.ts#run — Call gone@4:10"]);
    assert_eq!((work.name_index_fallbacks, work.package_occurrence_loads), (4, 4), "cold: {work:?}");
    for depth in [1, 2] {
        let (report, work) = searched(depth);
        assert_eq!(dependents(&report, "gone"), ["Resolved src/use.ts#run — Call gone@4:10"], "depth {depth}");
        assert_eq!(work.name_index_fallbacks, 0, "depth {depth}");
        assert_eq!(work.package_occurrence_loads, WARM_LOADS[depth - 1], "depth {depth}: {work:?}");
    }
}

/// Warm loads at depth 1 and 2: `use.ts`, the only file that writes `gone`
/// (the second level searches `run`, which only `use.ts` declares, already
/// loaded). The pruned target and forwarder are judged by their parse fact.
const WARM_LOADS: [u64; 2] = [1, 1];

/// R4-F1.D1: a Python star import and a Rust glob re-export with a damaged
/// second branch withhold the dangling proof on either side. The Python
/// resolver already refuses a star import whose module it cannot read
/// completely (`unsupported_form`); the Rust glob is limited by the
/// recovered source of its family.
#[test]
fn recovered_python_and_rust_glob_branches_prove_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            Repo::committed(&[
                PYPROJECT,
                ("pkg/__init__.py", ""),
                ("pkg/api.py", "def gone():\n    return 1\n\ndef kept():\n    return 1\n"),
                ("pkg/entry.py", "from .api import *\nfrom .replacement import *\n"),
                ("pkg/replacement.py", "def other():\n    return 1\n"),
                ("pkg/caller.py", "from .entry import gone\n\ndef run():\n    return gone()\n"),
            ])
        },
        "pkg/replacement.py",
        "\ndef writing(\n",
        |repo| repo.write("pkg/api.py", "def kept():\n    return 1\n"),
        "gone",
        &["NameOnly pkg/caller.py#run — Call gone@4:12 (unsupported_form)".to_string()],
    );
    assert_damage_withholds_dangling(
        || {
            Repo::committed(&[
                CARGO,
                ("src/lib.rs", "pub mod api;\npub mod entry;\npub mod replacement;\nmod caller;\n"),
                ("src/api.rs", "pub fn gone() -> u8 {\n    1\n}\n\npub fn kept() -> u8 {\n    1\n}\n"),
                ("src/entry.rs", "pub use crate::api::*;\npub use crate::replacement::*;\n"),
                ("src/replacement.rs", "pub fn other() -> u8 {\n    1\n}\n"),
                ("src/caller.rs", "use crate::entry::gone;\n\npub fn run() -> u8 {\n    gone()\n}\n"),
            ])
        },
        "src/replacement.rs",
        "\nfn writing(\n",
        |repo| repo.write("src/api.rs", "pub fn kept() -> u8 {\n    1\n}\n"),
        "gone",
        &["NameOnly src/caller.rs#run — Call gone@4:5 (incomplete_sources)".to_string()],
    );
}
