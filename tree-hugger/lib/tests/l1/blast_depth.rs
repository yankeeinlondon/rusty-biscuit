//! `blast_radius` beyond direct dependents: when the base package is
//! rebuilt from the pinned tree (only for a searched removal), and the
//! breadth-first walk `--depth` follows.

use std::collections::BTreeSet;

use tree_hugger::change::ChangeKind;
use tree_hugger::{DependentSearch, work_counters};

use crate::resolution_support::{Repo, dependents, request};

const CARGO: &str = "[package]\nname = \"demo\"\n";

fn two_files() -> Repo {
    Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod a;\npub mod b;\n"),
        ("src/a.rs", "pub fn keep() -> u8 {\n    1\n}\n\npub fn gone() -> u8 {\n    2\n}\n"),
        ("src/b.rs", "use crate::a::keep;\n\npub fn user() -> u8 {\n    keep()\n}\n"),
    ])
}

/// The base inventory is walked and read only when a removal is searched.
#[test]
fn the_base_package_is_read_only_for_a_searched_removal() {
    let repo = two_files();

    // A modification alone: no base inventory.
    repo.edit("src/a.rs", "    1\n", "    10\n");
    let before = work_counters();
    tree_hugger::blast_radius(request(repo.path(), 1)).unwrap();
    assert_eq!(work_counters().since(before).base_inventory_walks, 0, "no removal");

    // A removal, searched: one walk.
    repo.edit("src/a.rs", "pub fn gone() -> u8 {\n    2\n}\n", "");
    let before = work_counters();
    tree_hugger::blast_radius(request(repo.path(), 1)).unwrap();
    assert_eq!(work_counters().since(before).base_inventory_walks, 1, "searched removal");

    // The removal filtered out, or dependents not searched: no walk.
    let mut modified_only = request(repo.path(), 1);
    modified_only.changes = BTreeSet::from([ChangeKind::Modified]);
    let before = work_counters();
    tree_hugger::blast_radius(modified_only).unwrap();
    assert_eq!(work_counters().since(before).base_inventory_walks, 0, "removal filtered out");

    let mut skipped = request(repo.path(), 1);
    skipped.dependents = DependentSearch::Skip;
    let before = work_counters();
    tree_hugger::blast_radius(skipped).unwrap();
    let work = work_counters().since(before);
    assert_eq!(work.base_inventory_walks, 0, "dependents skipped");
}

/// The walk follows proven edges only, reports each owner once at its
/// shortest distance, and never expands the root again.
#[test]
fn depth_follows_proven_edges_breadth_first() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod a;\n"),
        (
            "src/a.rs",
            "pub fn root(n: u32) -> u32 {\n    if n == 0 { 0 } else { root(n - 1) }\n}\n\n\
             pub fn first() -> u32 {\n    root(1) + root(2)\n}\n\n\
             pub fn second() -> u32 {\n    first()\n}\n\n\
             pub fn third() -> u32 {\n    second() + first()\n}\n\n\
             pub fn ping() -> u32 {\n    pong() + root(3)\n}\n\n\
             pub fn pong() -> u32 {\n    ping()\n}\n",
        ),
    ]);
    repo.edit("src/a.rs", "pub fn root(n: u32) -> u32", "pub fn root(n: u32, _strict: bool) -> u32");

    let one = tree_hugger::blast_radius(request(repo.path(), 1)).unwrap();
    assert_eq!(
        dependents(&one, "root"),
        [
            "Established src/a.rs#root — Call root@2:28",
            "Established src/a.rs#first — Call root@6:5, Call root@6:15",
            "Established src/a.rs#ping — Call root@18:14",
        ]
    );

    let three = tree_hugger::blast_radius(request(repo.path(), 3)).unwrap();
    assert_eq!(
        dependents(&three, "root"),
        [
            "Established src/a.rs#root — Call root@2:28",
            "Established src/a.rs#first — Call root@6:5, Call root@6:15",
            "Established src/a.rs#ping — Call root@18:14",
            // `third` calls `first` directly: distance 2, not 3 through
            // `second`.
            "Established @2 src/a.rs#second — Call first@10:5",
            "Established @2 src/a.rs#third — Call first@14:16",
            // The cycle ends: `ping` is already at distance 1.
            "Established @2 src/a.rs#pong — Call ping@22:5",
        ]
    );
}

/// A deeper dependent's tier is the weakest edge on its path: `second`
/// calls `first` in its own file (an established edge), but `first` was
/// reached from another file, so `second` is resolved. Name-only evidence
/// is never followed: `guess` (two globs bind `root`) is listed, `after`
/// is not.
#[test]
fn depth_tiers_are_the_weakest_edge_on_the_path() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod a;\npub mod b;\npub mod c;\npub mod d;\n"),
        ("src/a.rs", "pub fn root() -> u8 {\n    1\n}\n"),
        (
            "src/b.rs",
            "use crate::a::root;\n\npub fn first() -> u8 {\n    root()\n}\n\n\
             pub fn second() -> u8 {\n    first()\n}\n",
        ),
        ("src/c.rs", "pub fn root() -> u8 {\n    2\n}\n"),
        (
            "src/d.rs",
            "use crate::a::*;\nuse crate::c::*;\n\npub fn guess() -> u8 {\n    root()\n}\n\n\
             pub fn after() -> u8 {\n    guess()\n}\n",
        ),
    ]);
    repo.edit("src/a.rs", "pub fn root() -> u8", "pub fn root(_strict: bool) -> u8");
    let report = tree_hugger::blast_radius(request(repo.path(), 3)).unwrap();
    assert_eq!(
        dependents(&report, "root"),
        [
            "Resolved src/b.rs#first — Call root@4:5",
            "NameOnly src/d.rs#guess — Call root@5:5 (ambiguous_binding)",
            "Resolved @2 src/b.rs#second — Call first@8:5",
        ]
    );
}

/// Among equally short paths the strongest tier wins (`both` is reached at
/// distance 2 through an established and a resolved edge); a shorter weaker
/// path beats a longer stronger one (`x`); a duplicate site is kept once;
/// and code without a declaration owner ends its path.
#[test]
fn depth_prefers_the_shortest_path_then_the_strongest_tier() {
    let repo = Repo::committed(&[
        ("Cargo.toml", CARGO),
        ("src/lib.rs", "pub mod a;\npub mod b;\n"),
        (
            "src/a.rs",
            "pub fn root() -> u8 {\n    1\n}\n\n\
             pub fn viaa() -> u8 {\n    root()\n}\n\n\
             pub fn both() -> u8 {\n    viaa() + crate::b::viab()\n}\n\n\
             pub fn x() -> u8 {\n    crate::b::viab() + both()\n}\n\n\
             pub fn holder() -> u8 {\n    let c = || viaa();\n    c()\n}\n",
        ),
        ("src/b.rs", "use crate::a::root;\n\npub fn viab() -> u8 {\n    root()\n}\n"),
    ]);
    repo.edit("src/a.rs", "pub fn root() -> u8", "pub fn root(_strict: bool) -> u8");
    let report = tree_hugger::blast_radius(request(repo.path(), 3)).unwrap();
    assert_eq!(
        dependents(&report, "root"),
        [
            "Established src/a.rs#viaa — Call root@6:5",
            "Resolved src/b.rs#viab — Call root@4:5",
            // Two distance-2 paths: through `viaa` (established) and `viab`
            // (resolved); the stronger wins, and each site is listed once.
            "Established @2 src/a.rs#both — Call viaa@10:5, Call crate::b::viab@10:24",
            // The closure's region is listed and not followed.
            "Established @2 src/a.rs#[18:18] — Call viaa@18:16",
            // Distance 2 through `viab` (resolved) beats distance 3 through
            // `both` (established).
            "Resolved @2 src/a.rs#x — Call crate::b::viab@14:15",
        ]
    );
}
