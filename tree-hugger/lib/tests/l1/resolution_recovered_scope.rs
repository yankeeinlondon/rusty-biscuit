//! A resolver answer is no proof when the using file, the target's file or
//! a hop parsed with recovery anywhere, not only in its forwarding syntax:
//! an unfinished local can hide the shadow of an import, and an unfinished
//! duplicate can hide a competing declaration. These cases cover the
//! outgoing lookup per resolver family, the historical lookup behind
//! `dangling` (occurrences, relations and fields), and the controls whose
//! routes stay proven.

use tree_hugger::change::CachePolicy;
use tree_hugger::package::references::{PackageInventory, PackageScope, PackageTargets, package_targets};
use tree_hugger::{file_identity, portable_relative};

use crate::resolution_support::*;

const PACKAGE: (&str, &str) = ("package.json", "{\"name\": \"calc\"}\n");
const CARGO: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const GO_MOD: (&str, &str) = ("go.mod", "module example.com/demo\n\ngo 1.22\n");
const PYPROJECT: (&str, &str) = ("pyproject.toml", "[project]\nname = \"demo\"\n");

const API: &str = "export function gone() {\n  return 1;\n}\n";
const CALLER: &str = "import { gone } from './api';\n\nexport function run() {\n  return gone();\n}\n";
/// `CALLER` with an unfinished local `gone` after the call.
const SHADOWING: &str = "import { gone } from './api';\n\nexport function run() {\n  return gone();\n  const gone =\n}\n";

/// The outgoing targets of `relative`, and its limited files, uncached and
/// from a cold and a warm cache.
fn targets(repo: &Repo, relative: &str) -> Vec<(Vec<String>, Vec<String>)> {
    let root = file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap();
    let db = tempfile::TempDir::new().unwrap();
    let cache = tree_hugger::cache::SymbolCache::open(db.path().join("cache.db"));
    let policies = [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)];
    policies.into_iter().map(|policy| summary(&root, &package_targets(&inventory, &root.join(relative), policy))).collect()
}

fn summary(root: &std::path::Path, found: &PackageTargets) -> (Vec<String>, Vec<String>) {
    let names = found.targets.iter().map(|(_, target)| target.qualified_name.clone()).collect();
    let limited = found.limited_files.iter().map(|file| portable_relative(&file.path, root)).collect();
    (names, limited)
}

fn assert_targets(repo: &Repo, relative: &str, names: &[&str], limited: &[&str], label: &str) {
    for (found_names, found_limited) in targets(repo, relative) {
        assert_eq!(found_names, names, "{label}: targets");
        assert_eq!(found_limited, limited, "{label}: limited files");
    }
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

/// R3-F2.1: an unfinished local that would shadow the import leaves the
/// outgoing call unproven and the caller a limited file; the completed
/// shadow binds the call locally, and the clean caller proves the import.
#[test]
fn an_outgoing_call_from_a_recovered_scope_is_not_proven() {
    for ext in ["ts", "js"] {
        let caller = format!("src/use.{ext}");
        let repo = Repo::committed(&[PACKAGE, (&format!("src/api.{ext}"), API), (&caller, SHADOWING)]);
        assert_targets(&repo, &caller, &[], &[&caller], &format!("{ext} incomplete shadow"));

        repo.write(&caller, SHADOWING.replace("const gone =\n", "const gone = () => 0;\n"));
        assert_targets(&repo, &caller, &[], &[], &format!("{ext} completed shadow"));

        repo.write(&caller, CALLER);
        assert_targets(&repo, &caller, &["gone"], &[], &format!("{ext} clean caller"));
    }
}

/// R3-F2.2 (control): the incoming search already withholds the recovered
/// caller, at every depth, and keeps the clean caller's proof.
#[test]
fn an_incoming_call_from_a_recovered_scope_stays_withheld() {
    for ext in ["ts", "js"] {
        let caller = format!("src/use.{ext}");
        let api = format!("src/api.{ext}");
        let repo = Repo::committed(&[PACKAGE, (&api, API), (&caller, SHADOWING)]);
        repo.edit(&api, "return 1", "return 2");
        for report in runs(&repo) {
            assert!(dependents(&report, "gone").is_empty(), "{ext}: {:?}", dependents(&report, "gone"));
            assert_eq!(limited_files(&report), std::slice::from_ref(&caller), "{ext}");
        }
        let deep = tree_hugger::blast_radius(request(repo.path(), 3)).unwrap();
        assert!(dependents(&deep, "gone").is_empty(), "{ext} depth 3");

        repo.write(&caller, CALLER);
        assert_eq!(dependents(&run(repo.path()), "gone"), [format!("Resolved {caller}#run — Call gone@4:10")], "{ext} clean");
    }
}

type OutgoingCase = (&'static [(&'static str, &'static str)], &'static str, &'static str, &'static str, &'static str);

/// R3-F2.3: the same holds for the Python, Go and Rust resolvers when an
/// unfinished declaration follows an otherwise valid call.
#[test]
fn outgoing_calls_from_recovered_python_go_and_rust_callers_are_not_proven() {
    // (other files, caller, clean caller, unfinished tail, target)
    let cases: [OutgoingCase; 3] = [
        (
            &[PYPROJECT, ("pkg/__init__.py", ""), ("pkg/api.py", "def gone():\n    return 1\n")],
            "pkg/caller.py",
            "from .api import gone\n\ndef run():\n    return gone()\n",
            "\ndef writing(\n",
            "gone",
        ),
        (
            &[GO_MOD, ("geo/point.go", "package geo\n\nfunc Gone() int { return 1 }\n")],
            "app/use.go",
            "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int {\n\treturn geo.Gone()\n}\n",
            "\nfunc writing(\n",
            "geo.Gone",
        ),
        (
            &[CARGO, ("src/lib.rs", "pub mod api;\nmod caller;\n"), ("src/api.rs", "pub fn gone() -> u8 {\n    1\n}\n")],
            "src/caller.rs",
            "use crate::api::gone;\n\npub fn run() -> u8 {\n    gone()\n}\n",
            "\nfn writing(\n",
            "gone",
        ),
    ];
    for (files, caller, clean, tail, target) in cases {
        let mut all = files.to_vec();
        all.push((caller, clean));
        let repo = Repo::committed(&all);
        assert_targets(&repo, caller, &[target], &[], &format!("{caller} clean"));
        repo.write(caller, format!("{clean}{tail}"));
        assert_targets(&repo, caller, &[], &[caller], &format!("{caller} recovered"));
    }
}

/// R3-F2.4: a base caller that parsed with recovery proves no dangling
/// use of a removed declaration, though the working tree fixed it; the
/// clean base still does.
#[test]
fn a_recovered_base_caller_proves_no_dangling_call() {
    for (tail, expected) in [
        ("function writing(\n", "NameOnly src/use.ts#run — Call gone@4:10 (incomplete_sources)"),
        ("", "Resolved dangling src/use.ts#run — Call gone@4:10"),
    ] {
        let repo = Repo::committed(&[PACKAGE, ("src/api.ts", "export function gone() {\n  return 1;\n}\nexport const kept = 1;\n"), (
            "src/use.ts",
            &format!("{CALLER}{tail}"),
        )]);
        repo.write("src/api.ts", "export const kept = 1;\n");
        repo.write("src/use.ts", CALLER);
        for report in runs(&repo) {
            assert_eq!(removed_dependents(&report, "gone"), [expected], "base tail {tail:?}");
        }
    }
}

/// R3-F2.4, relation variant: the same base caller recovery withholds the
/// dangling `extends`.
#[test]
fn a_recovered_base_caller_proves_no_dangling_relation() {
    const KID: &str = "import { Shape } from './shape';\n\nexport class Kid extends Shape {}\n";
    for (tail, expected) in [
        ("function writing(\n", "NameOnly src/kid.ts#Kid — Extends Shape@3:26 (incomplete_sources)"),
        ("", "Resolved dangling src/kid.ts#Kid — Extends Shape@3:26"),
    ] {
        let repo = Repo::committed(&[PACKAGE, ("src/shape.ts", "export class Shape {}\n"), ("src/kid.ts", &format!("{KID}{tail}"))]);
        repo.remove("src/shape.ts");
        repo.write("src/kid.ts", KID);
        for report in runs(&repo) {
            assert_eq!(removed_dependents(&report, "Shape"), [expected], "base tail {tail:?}");
        }
    }
}

/// R3-F2.4, field variant: a Rust field read whose base caller parsed with
/// recovery is not dangling.
#[test]
fn a_recovered_base_caller_proves_no_dangling_field() {
    const READ: &str = "use crate::point::P;\n\npub fn read(p: &P) -> u8 {\n    p.x\n}\n";
    for (tail, expected) in [
        ("\nfn writing(\n", "NameOnly src/caller.rs#read — Usage p.x@4:7 (incomplete_sources)"),
        ("", "Resolved dangling src/caller.rs#read — Usage p.x@4:7"),
    ] {
        let repo = Repo::committed(&[
            CARGO,
            ("src/lib.rs", "pub mod point;\nmod caller;\n"),
            ("src/point.rs", "pub struct P {\n    pub x: u8,\n    pub y: u8,\n}\n"),
            ("src/caller.rs", &format!("{READ}{tail}")),
        ]);
        repo.write("src/point.rs", "pub struct P {\n    pub y: u8,\n}\n");
        repo.write("src/caller.rs", READ);
        for report in runs(&repo) {
            assert_eq!(removed_dependents(&report, "x"), [expected], "base tail {tail:?}");
        }
    }
}

/// R3-F2.5: an unfinished duplicate of the target in its own file may be
/// the declaration the call binds, so the outgoing lookup proves neither
/// and the target's file is a limited file.
#[test]
fn a_recovered_duplicate_target_supplies_no_outgoing_proof() {
    for ext in ["ts", "js"] {
        let caller = format!("src/use.{ext}");
        let api = format!("src/api.{ext}");
        let repo = Repo::committed(&[PACKAGE, (&api, &format!("{API}export function gone() {{\n")), (&caller, CALLER)]);
        assert_targets(&repo, &caller, &[], &[&api], &format!("{ext} recovered duplicate"));

        repo.write(&api, API);
        assert_targets(&repo, &caller, &["gone"], &[], &format!("{ext} single declaration"));
    }
}

/// R3-F2.6 (control): damage in a file on no route, in an ordinary scope
/// rather than forwarding syntax, leaves both directions proven. The file
/// is reported as a limited file, as forwarding damage is: it could limit
/// another lookup of the family.
#[test]
fn scope_damage_off_the_route_leaves_proofs() {
    for ext in ["ts", "js"] {
        let caller = format!("src/use.{ext}");
        let api = format!("src/api.{ext}");
        let other = format!("src/other.{ext}");
        let repo = Repo::committed(&[
            PACKAGE,
            (&api, API),
            (&caller, CALLER),
            (&other, "export function other() {\n  return 1;\n}\nfunction writing(\n"),
        ]);
        assert_targets(&repo, &caller, &["gone"], &[&other], &format!("{ext} outgoing"));
        repo.edit(&api, "return 1", "return 2");
        for report in runs(&repo) {
            assert_eq!(dependents(&report, "gone"), [format!("Resolved {caller}#run — Call gone@4:10")], "{ext} incoming");
        }
    }
}
