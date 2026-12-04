//! Python package resolution through `blast_radius`.

use tree_hugger::change::ChangeKind;
use tree_hugger::{BlastEntry, BlastRadiusReport, portable_relative};

use crate::resolution_support::*;

const PYPROJECT: (&str, &str) = ("pyproject.toml", "[project]\nname = \"demo\"\n");
const MATH: &str = "class Point:\n    def norm(self):\n        return 1\n\n    def twice(self):\n        return self.norm()\n\ndef add(a, b):\n    return a + b\n";
const USE_ADD: &str = "from .math import add\n\ndef run():\n    return add(1, 2)\n";

/// A flat-layout package `pkg` holding `math.py`, plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![PYPROJECT, ("pkg/__init__.py", ""), ("pkg/math.py", MATH)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_add(repo: &Repo) {
    repo.edit("pkg/math.py", "return a + b", "return b + a");
}

fn remove_add(repo: &Repo) {
    repo.edit("pkg/math.py", "def add(a, b):\n    return a + b\n", "");
}

#[test]
fn resolution_python_relative_import_is_resolved() {
    let repo = package(&[("pkg/use.py", USE_ADD)]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved pkg/use.py#run — Call add@4:12"]);
    assert_eq!(route(&report, "add", "pkg/use.py", "run"), ["Import pkg/use.py:1"]);
}

#[test]
fn resolution_python_absolute_import_in_src_layout() {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("src/pkg/__init__.py", ""),
        ("src/pkg/math.py", MATH),
        ("src/pkg/use.py", "from pkg.math import add\n\ndef run():\n    return add(1, 2)\n"),
    ]);
    repo.edit("src/pkg/math.py", "return a + b", "return b + a");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved src/pkg/use.py#run — Call add@4:12"]);
}

#[test]
fn resolution_python_module_imports_qualify_from_the_package_root() {
    let repo = package(&[
        (
            "pkg/use.py",
            "import os\nimport pkg.math\nimport pkg.math as pm\n\ndef full():\n    return pkg.math.add(1, 2)\n\ndef aliased():\n    return pm.add(1, 2)\n\ndef outside():\n    return os.path.add(1, 2)\n",
        ),
        ("pkg/sub.py", "from . import math\n\ndef submodule():\n    return math.add(1, 2)\n"),
        (
            "pkg/guarded.py",
            "try:\n    from .math import add\nexcept ImportError:\n    add = None\n\ndef guarded():\n    return add(1, 2)\n",
        ),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "Resolved pkg/sub.py#submodule — Call math.add@4:17",
        "Resolved pkg/use.py#full — Call pkg.math.add@6:21",
        "Resolved pkg/use.py#aliased — Call pm.add@9:15",
        "NameOnly pkg/guarded.py#guarded — Call add@7:12 (conditional_declaration)",
    ]);
}

#[test]
fn resolution_python_aliases_and_shadowing() {
    let repo = package(&[
        (
            "pkg/use.py",
            "from .math import add\n\ndef shadowed(add):\n    return add(1, 2)\n\ndef local():\n    add = len\n    return add(1)\n\ndef kept():\n    return add(3, 4)\n\ndef comprehension(items):\n    return [add(item, 1) for item in items]\n",
        ),
        ("pkg/alias.py", "from .math import Point as P\n\ndef make():\n    return P()\n"),
    ]);
    edit_add(&repo);
    repo.edit("pkg/math.py", "class Point:", "class Point(object):");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "Resolved pkg/use.py#kept — Call add@11:12",
        "Resolved pkg/use.py#comprehension — Call add@14:13",
    ]);
    // The import names `Point`; the call through its alias `P` is proven by
    // the resolver even though the file-local lookup leaves it unbound.
    assert_eq!(dependents(&report, "Point"), [
        "Resolved pkg/alias.py#[1:5] — Usage Point@1:19",
        "Resolved pkg/alias.py#make — Call P@4:12",
    ]);
}

#[test]
fn resolution_python_wildcards_follow_only_a_literal_all() {
    let repo = package(&[
        ("pkg/api.py", "from .math import add\n__all__ = [\"add\"]\n"),
        ("pkg/computed.py", "from .math import add\n__all__ = [\"a\" + \"dd\"]\n"),
        ("pkg/use.py", "from .api import *\n\ndef run():\n    return add(1, 2)\n\ndef builtin():\n    return len([])\n"),
        ("pkg/other.py", "from .computed import *\n\ndef run():\n    return add(1, 2)\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "Resolved pkg/use.py#run — Call add@4:12",
        "NameOnly pkg/other.py#run — Call add@4:12 (unsupported_form)",
    ]);
    assert_eq!(route(&report, "add", "pkg/use.py", "run"), ["Glob pkg/use.py:1", "Reexport pkg/api.py:1"]);
}

#[test]
fn resolution_python_forwarding_through_init() {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("pkg/__init__.py", "from .math import add\nfrom .math import add as plus\n"),
        ("pkg/math.py", MATH),
        ("pkg/use.py", "from pkg import add, plus\n\ndef run():\n    return add(1, 2)\n\ndef other():\n    return plus(1, 2)\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    let found = dependents(&report, "add");
    assert!(found.contains(&"Resolved pkg/use.py#run — Call add@4:12".to_string()), "{found:#?}");
    assert!(found.contains(&"Resolved pkg/use.py#other — Call plus@7:12".to_string()), "{found:#?}");
    assert_eq!(route(&report, "add", "pkg/use.py", "run"), ["Import pkg/use.py:1", "Reexport pkg/__init__.py:1"]);
}

#[test]
fn resolution_python_members_from_written_types() {
    let repo = package(&[(
        "pkg/use.py",
        "from .math import Point\n\ndef typed(p: Point):\n    return p.norm()\n\ndef built():\n    q = Point()\n    return q.norm()\n\ndef annotated():\n    r: Point = make()\n    return r.norm()\n\ndef untyped(s):\n    return s.norm()\n\nclass Circle(Point):\n    pass\n\ndef inherited(c: Circle):\n    return c.norm()\n",
    )]);
    repo.edit("pkg/math.py", "return 1", "return 2");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point.norm"), [
        "Established pkg/math.py#Point.twice — Call self.norm@6:21",
        "Resolved pkg/use.py#typed — Call p.norm@4:14",
        "Resolved pkg/use.py#built — Call q.norm@8:14",
        "Resolved pkg/use.py#annotated — Call r.norm@12:14",
        "Resolved pkg/use.py#inherited — Call c.norm@21:14",
        "NameOnly pkg/use.py#untyped — Call s.norm@15:14 (unwritten_receiver_type)",
    ]);
}

#[test]
fn resolution_python_global_and_reassignment_are_unmodeled() {
    let repo = package(&[
        ("pkg/use.py", "from .math import add\n\ndef run():\n    global add\n    return add(1, 2)\n"),
        ("pkg/rebound.py", "from .math import add\n\nadd = len\n\ndef run():\n    return add(1)\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "NameOnly pkg/rebound.py#run — Call add@6:12 (unmodeled_scope_rule)",
        "NameOnly pkg/use.py#run — Usage add@4:12 (unmodeled_scope_rule), Call add@5:12 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn resolution_python_conflicting_roots_are_limited() {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("pkg/__init__.py", ""),
        ("pkg/math.py", MATH),
        ("src/pkg/__init__.py", ""),
        ("src/pkg/math.py", MATH),
        ("app.py", "from pkg.math import add\n\ndef main():\n    return add(1, 2)\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly app.py#main — Call add@4:12 (ambiguous_module_route)"]);
}

#[test]
fn resolution_python_dynamic_imports_are_limited() {
    let repo = package(&[(
        "pkg/use.py",
        "import importlib\nfrom .math import add\n\ndef run():\n    loaded = importlib.import_module(\"pkg.math\")\n    return loaded.add(1, 2) + add(3, 4)\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "NameOnly pkg/use.py#run — Call loaded.add@6:19 (dynamic_import), Call add@6:31 (dynamic_import)",
    ]);
}

#[test]
fn resolution_python_class_bases_resolve() {
    let repo = package(&[
        ("pkg/shapes.py", "from .math import Point\n\nclass Circle(Point):\n    pass\n"),
        ("pkg/local.py", "class Point:\n    pass\n\nclass Square(Point):\n    pass\n"),
        ("pkg/dotted.py", "from . import math\n\nclass Disc(math.Point):\n    pass\n"),
    ]);
    repo.edit("pkg/math.py", "class Point:", "class Point(object):");
    let report = run(repo.path());
    // A module-qualified base is looked up by its last segment.
    assert_eq!(dependents(&report, "Point"), [
        "Resolved pkg/dotted.py#Disc — Extends math.Point@3:17",
        "Resolved pkg/shapes.py#Circle — Extends Point@3:14",
    ]);
}

#[test]
fn resolution_python_removed_function_still_imported_is_dangling() {
    let repo = package(&[("pkg/use.py", USE_ADD)]);
    remove_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling pkg/use.py#run — Call add@4:12"]);
}

#[test]
fn resolution_python_deleted_declaring_module_is_dangling() {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("pkg/__init__.py", ""),
        ("pkg/ops.py", "def add(a, b):\n    return a + b\n"),
        ("pkg/use.py", "from .ops import add\n\ndef run():\n    return add(1, 2)\n"),
    ]);
    repo.remove("pkg/ops.py");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling pkg/use.py#run — Call add@4:12"]);
}

#[test]
fn resolution_python_edited_move_leaves_stale_imports_dangling() {
    let repo = package(&[("pkg/use.py", USE_ADD)]);
    remove_add(&repo);
    repo.write("pkg/ops.py", "def add(a, b):\n    return b + a\n");
    let report = run(repo.path());
    assert_eq!(changes(&report), ["Removed add", "Added add"]);
    assert_eq!(dependents_of(&report, ChangeKind::Removed), ["Resolved dangling pkg/use.py#run"]);
    assert!(dependents_of(&report, ChangeKind::Added).is_empty());
}

#[test]
fn resolution_python_removed_init_reexport_is_dangling() {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("pkg/__init__.py", "from .math import add\n"),
        ("pkg/math.py", MATH),
        ("pkg/use.py", "from pkg import add\n\ndef run():\n    return add(1, 2)\n"),
    ]);
    remove_add(&repo);
    repo.write("pkg/__init__.py", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling pkg/use.py#run — Call add@4:12"]);
    assert_eq!(route(&report, "add", "pkg/use.py", "run"), ["Import pkg/use.py:1", "Reexport pkg/__init__.py:1"]);
}

#[test]
fn resolution_python_surviving_replacement_is_not_dangling() {
    let repo = package(&[("pkg/use.py", USE_ADD)]);
    remove_add(&repo);
    repo.write("pkg/ops.py", "def add(a, b):\n    return a - b\n");
    repo.edit("pkg/math.py", "class Point:", "from .ops import add\n\nclass Point:");
    let report = run(repo.path());
    assert!(dependents_of(&report, ChangeKind::Removed).is_empty());
    assert_eq!(dependents_of(&report, ChangeKind::Added), ["Resolved pkg/use.py#run"]);
}

#[test]
fn resolution_python_new_module_is_not_dangling() {
    let repo = package(&[]);
    remove_add(&repo);
    repo.write("pkg/fresh.py", USE_ADD);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly pkg/fresh.py#run — Call add@4:12 (module_not_in_tree)"]);
}

/// `Tier[ dangling] path#owner` of every dependent of the changes of kind
/// `kind`, for reports holding two same-named changes.
fn dependents_of(report: &BlastRadiusReport, kind: ChangeKind) -> Vec<String> {
    report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.kind == kind => symbol.dependents.as_ref(),
            _ => None,
        })
        .flat_map(|found| &found.dependents)
        .map(|dependent| {
            let dangling = if dependent.dangling { " dangling" } else { "" };
            let owner = dependent.owner.as_ref().map_or("", |owner| owner.qualified_name.as_str());
            format!("{:?}{dangling} {}#{owner}", dependent.tier, portable_relative(&dependent.path, &report.root))
        })
        .collect()
}

/// `caller` reaches `gone` through the forwarding module `entry`; `api` is
/// then deleted.
fn forwarded() -> Repo {
    let repo = Repo::committed(&[
        PYPROJECT,
        ("pkg/__init__.py", ""),
        ("pkg/api.py", "def gone():\n    return 1\n"),
        ("pkg/entry.py", "from .api import gone\n"),
        ("pkg/caller.py", "from .entry import gone\n\ndef run():\n    return gone()\n"),
    ]);
    repo.remove("pkg/api.py");
    repo
}

#[test]
fn resolution_python_deleted_forwarder_route_is_dangling() {
    let repo = forwarded();
    repo.remove("pkg/entry.py");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["Resolved dangling pkg/caller.py#run — Call gone@4:12"]);
}

#[test]
fn resolution_python_unreadable_forwarder_proves_no_dangling_use() {
    let repo = forwarded();
    repo.unreadable("pkg/entry.py");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["NameOnly pkg/caller.py#run — Call gone@4:12 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["pkg/entry.py"]);
}

#[test]
fn resolution_python_unreadable_sibling_withholds_cross_file_targets() {
    let repo = package(&[("pkg/use.py", USE_ADD), ("pkg/other.py", "OTHER = 1\n")]);
    edit_add(&repo);
    repo.unreadable("pkg/other.py");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly pkg/use.py#run — Call add@4:12 (incomplete_sources)"]);
}
