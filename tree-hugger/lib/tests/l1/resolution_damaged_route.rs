//! A positive resolver answer is a proof only when no source it passed
//! through parsed with recovery: the damaged part of a forwarder may hold
//! the competing binding the recovered tree omits. These cases cover the
//! current, relation, field, historical and outgoing lookups, and the
//! controls whose routes stay proven.

use tree_hugger::change::CachePolicy;
use tree_hugger::package::references::{PackageInventory, PackageScope, PackageTargets, package_targets};
use tree_hugger::{file_identity, portable_relative};

use crate::resolution_support::*;

const PACKAGE: (&str, &str) = ("package.json", "{\"name\": \"calc\"}\n");
const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");

/// `src/use.<ext>` calls `gone` from `src/api.<ext>` through `src/entry`,
/// whose valid re-export is followed by `entry_tail`; `gone`'s body is
/// then edited.
fn ecma_call(ext: &str, entry_tail: &str) -> Repo {
    let entry = format!("export {{ gone }} from './api';\n{entry_tail}");
    let repo = Repo::committed(&[
        PACKAGE,
        (&format!("src/api.{ext}"), "export function gone() {\n  return 1;\n}\n"),
        (&format!("src/entry.{ext}"), &entry),
        (&format!("src/use.{ext}"), "import { gone } from './entry';\n\nexport function run() {\n  return gone();\n}\n"),
    ]);
    repo.edit(&format!("src/api.{ext}"), "return 1", "return 2");
    repo
}

/// The report uncached, then from a cold and a warm cache.
fn runs(repo: &Repo) -> Vec<tree_hugger::BlastRadiusReport> {
    let db = tempfile::TempDir::new().unwrap();
    let cache = tree_hugger::cache::SymbolCache::open(db.path().join("cache.db"));
    let mut reports = vec![run(repo.path())];
    for _ in 0..2 {
        let mut cached = request(repo.path(), 1);
        cached.cache = CachePolicy::Use(&cache);
        reports.push(tree_hugger::blast_radius(cached).unwrap());
    }
    reports
}

fn targets_of(repo: &Repo, relative: &str) -> PackageTargets {
    let root = file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap();
    package_targets(&inventory, &root.join(relative), CachePolicy::Disabled)
}

fn target_names(found: &PackageTargets) -> Vec<&str> {
    found.targets.iter().map(|(_, target)| target.qualified_name.as_str()).collect()
}

fn limited_paths(repo: &Repo, found: &PackageTargets) -> Vec<String> {
    let root = file_identity(repo.path());
    found.limited_files.iter().map(|file| portable_relative(&file.path, &root)).collect()
}

/// R2-F2.1 and R2-F2.6: a competing re-export the recovered tree dropped
/// leaves the call unproven in both directions, and the forwarder is a
/// reported limit.
#[test]
fn a_call_through_a_recovered_reexport_is_not_proven() {
    for ext in ["ts", "js"] {
        let repo = ecma_call(ext, "export { gone } from\n");
        for report in runs(&repo) {
            assert_eq!(dependents(&report, "gone"), [format!("NameOnly src/use.{ext}#run — Call gone@4:10 (incomplete_sources)")], "{ext}");
            assert_eq!(limited_files(&report), [format!("src/entry.{ext}")], "{ext}");
        }

        let found = targets_of(&repo, &format!("src/use.{ext}"));
        assert!(target_names(&found).is_empty(), "{ext}: {found:?}");
        assert_eq!(limited_paths(&repo, &found), [format!("src/entry.{ext}")], "{ext}");
    }
}

/// R2-F2.7: damage in a file the route never passes through leaves the
/// route proven, beside the separately reported limit.
#[test]
fn damage_off_the_route_leaves_the_call_proven() {
    for ext in ["ts", "js"] {
        let repo = ecma_call(ext, "");
        repo.write(&format!("src/other.{ext}"), "import { a, from './x';\nexport const z = 1;\n");
        let report = run(repo.path());
        assert_eq!(dependents(&report, "gone"), [format!("Resolved src/use.{ext}#run — Call gone@4:10")], "{ext}");
        assert_eq!(route(&report, "gone", &format!("src/use.{ext}"), "run"), [
            format!("Import src/use.{ext}:1"),
            format!("Reexport src/entry.{ext}:1"),
        ]);

        let found = targets_of(&repo, &format!("src/use.{ext}"));
        assert_eq!(target_names(&found), ["gone"], "{ext}");
        assert_eq!(limited_paths(&repo, &found), [format!("src/other.{ext}")], "{ext}");
    }
}

/// R2-F2.7: an unreadable forwarder proves no cross-file target.
#[test]
fn an_unreadable_forwarder_withholds_the_current_proof() {
    for ext in ["ts", "js"] {
        let repo = ecma_call(ext, "");
        repo.unreadable(&format!("src/entry.{ext}"));
        let report = run(repo.path());
        assert_eq!(dependents(&report, "gone"), [format!("NameOnly src/use.{ext}#run — Call gone@4:10 (incomplete_sources)")], "{ext}");
        assert_eq!(inaccessible(&report), [format!("src/entry.{ext}")]);
        assert!(target_names(&targets_of(&repo, &format!("src/use.{ext}"))).is_empty(), "{ext}");
    }
}

/// R2-F2.2.
#[test]
fn a_python_call_through_a_recovered_forwarder_is_not_proven() {
    let repo = Repo::committed(&[
        ("pyproject.toml", "[project]\nname = \"demo\"\n"),
        ("pkg/__init__.py", ""),
        ("pkg/api.py", "def gone():\n    return 1\n"),
        ("pkg/entry.py", "from .api import gone\nfrom .replacement import (gone,\n"),
        ("pkg/caller.py", "from .entry import gone\n\ndef run():\n    return gone()\n"),
    ]);
    repo.edit("pkg/api.py", "return 1", "return 2");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["NameOnly pkg/caller.py#run — Call gone@4:12 (incomplete_sources)"]);
    assert_eq!(limited_files(&report), ["pkg/entry.py"]);
    assert!(target_names(&targets_of(&repo, "pkg/caller.py")).is_empty());

    repo.write("pkg/entry.py", "from .api import gone\n");
    repo.write("pkg/other.py", "from .replacement import (gone,\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["Resolved pkg/caller.py#run — Call gone@4:12"], "damage off the route");
}

const SHAPE: &str = "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n";
const KID: &str = "import { Shape } from './entry';\n\nexport class Kid extends Shape {}\n";

/// R2-F2.3.
#[test]
fn a_relation_through_a_recovered_forwarder_is_not_proven() {
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/shape.ts", SHAPE),
        ("src/entry.ts", "export { Shape } from './shape';\nexport { Shape } from\n"),
        ("src/kid.ts", KID),
    ]);
    repo.edit("src/shape.ts", "export class Shape {", "export class Shape<T = number> {");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape"), ["NameOnly src/kid.ts#Kid — Extends Shape@3:26 (incomplete_sources)"]);

    repo.write("src/entry.ts", "export { Shape } from './shape';\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape"), ["Resolved src/kid.ts#Kid — Extends Shape@3:26"], "valid forwarder control");
}

/// R2-F2.5: the base's recovered forwarder proves no dangling relation,
/// while a valid one, and an off-route damaged file, still do.
#[test]
fn a_historical_route_through_a_recovered_forwarder_is_not_dangling() {
    let base = |entry: &str, other: Option<&str>| {
        let mut files = vec![PACKAGE, ("src/shape.ts", SHAPE), ("src/entry.ts", entry), ("src/kid.ts", KID)];
        if let Some(other) = other {
            files.push(("src/other.ts", other));
        }
        let repo = Repo::committed(&files);
        repo.remove("src/entry.ts");
        repo.remove("src/shape.ts");
        repo
    };
    let damaged = base("export { Shape } from './shape';\nexport { Shape } from\n", None);
    for report in runs(&damaged) {
        assert_eq!(dependents(&report, "Shape"), ["NameOnly src/kid.ts#Kid — Extends Shape@3:26 (incomplete_sources)"]);
    }

    let valid = base("export { Shape } from './shape';\n", Some("import { a, from './x';\n"));
    let found = dependents(&run(valid.path()), "Shape");
    assert_eq!(found, ["Resolved dangling src/kid.ts#Kid — Extends Shape@3:26"], "valid base route");
}

/// R2-F2.4: the receiver's type arrives through a forwarder whose damaged
/// part may re-export a different `P`.
#[test]
fn a_rust_field_whose_type_route_is_recovered_is_not_proven() {
    let repo = Repo::committed(&[
        CARGO,
        ("src/lib.rs", "pub mod point;\npub mod fwd;\nmod caller;\n"),
        ("src/point.rs", "pub struct P {\n    pub x: u8,\n}\n"),
        ("src/fwd.rs", "pub use crate::point::P;\n"),
        ("src/caller.rs", "use crate::fwd::P;\n\npub fn read(p: &P) -> u8 {\n    p.x\n}\n"),
    ]);
    repo.edit("src/point.rs", "pub x: u8", "pub x: u16");
    assert_eq!(dependents(&run(repo.path()), "x"), ["Resolved src/caller.rs#read — Usage p.x@4:7"], "valid forwarder control");

    repo.write("src/fwd.rs", "pub use crate::point::P;\npub use crate::replacement::{P,\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "x"), ["NameOnly src/caller.rs#read — Usage p.x@4:7 (incomplete_sources)"]);
    assert_eq!(limited_files(&report), ["src/fwd.rs"]);
}

/// A path's route names every module it passed through, so damage
/// elsewhere in the crate leaves it proven. A field or method found from a
/// receiver's written type records no hop (and an `impl` in any file may
/// add a competing method), so the same damage withholds those proofs.
#[test]
fn rust_damage_off_the_route_limits_only_unisolated_routes() {
    let repo = Repo::committed(&[
        CARGO,
        ("src/lib.rs", "pub mod point;\npub mod fwd;\npub mod other;\nmod caller;\n"),
        (
            "src/point.rs",
            "pub struct P {\n    pub x: u8,\n}\n\nimpl P {\n    pub fn norm(&self) -> u8 {\n        1\n    }\n}\n\npub fn make() -> u8 {\n    1\n}\n",
        ),
        ("src/fwd.rs", "pub use crate::point::{make, P};\n"),
        ("src/other.rs", "pub use crate::point::{P,\n"),
        ("src/caller.rs", "use crate::fwd::{make, P};\n\npub fn read(p: &P) -> u8 {\n    p.x + p.norm() + make()\n}\n"),
    ]);
    repo.edit("src/point.rs", "pub x: u8", "pub x: u16");
    repo.edit("src/point.rs", "        1\n", "        2\n");
    repo.edit("src/point.rs", "u8 {\n    1\n}", "u8 {\n    3\n}");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "make"), ["Resolved src/caller.rs#read — Call make@4:22"]);
    assert_eq!(route(&report, "make", "src/caller.rs", "read"), ["Import src/caller.rs:1", "Reexport src/fwd.rs:1"]);
    assert_eq!(dependents(&report, "x"), ["NameOnly src/caller.rs#read — Usage p.x@4:7 (incomplete_sources)"]);
    assert_eq!(dependents(&report, "norm"), ["NameOnly src/caller.rs#read — Call p.norm@4:13 (incomplete_sources)"]);
    assert_eq!(limited_files(&report), ["src/other.rs"]);

    repo.write("src/other.rs", "pub use crate::point::P;\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "x"), ["Resolved src/caller.rs#read — Usage p.x@4:7"], "undamaged control");
    assert_eq!(dependents(&report, "norm"), ["Resolved src/caller.rs#read — Call p.norm@4:13"], "undamaged control");
}
