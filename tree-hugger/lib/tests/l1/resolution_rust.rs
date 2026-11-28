//! Rust package resolution through `blast_radius`: crate roots, module
//! trees, imports, globs, type-qualified paths, macro token paths, member
//! access from written types, and dangling uses traced through the base.

use crate::resolution_support::*;
use tree_hugger::change::ChangeKind;
use tree_hugger::package::references::Tier;
use tree_hugger::{BlastEntry, portable_relative};

const CARGO: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// A committed package: `Cargo.toml` plus `files`.
fn package(files: &[(&str, &str)]) -> Repo {
    let mut all = vec![("Cargo.toml", CARGO)];
    all.extend_from_slice(files);
    Repo::committed(&all)
}

#[test]
fn a_direct_use_import_is_resolved() {
    let repo = package(&[
        ("src/lib.rs", "pub mod parse;\nmod caller;\n"),
        ("src/parse.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "use crate::parse::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/parse.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/caller.rs#run — Call parse@4:5"]);
    assert_eq!(route(&report, "parse", "src/caller.rs", "run"), ["Import src/caller.rs:1"]);
}

#[test]
fn an_aliased_import_is_resolved() {
    let repo = package(&[
        ("src/lib.rs", "pub mod text;\nmod caller;\n"),
        ("src/text.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "use crate::text::parse as p;\n\npub fn run() -> u8 {\n    p()\n}\n"),
    ]);
    repo.edit("src/text.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/caller.rs#run — Call p@4:5"]);
}

#[test]
fn a_pub_use_chain_is_followed_to_the_declaration() {
    let repo = package(&[
        ("src/lib.rs", "pub mod api;\nmod imp;\nmod caller;\n"),
        ("src/api.rs", "pub use crate::imp::parse;\n"),
        ("src/imp.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "use crate::api::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/imp.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/caller.rs#run — Call parse@4:5"]);
    assert_eq!(route(&report, "parse", "src/caller.rs", "run"), ["Import src/caller.rs:1", "Reexport src/api.rs:1"]);
}

#[test]
fn an_aliasing_reexport_is_searched_by_its_exposed_name() {
    let repo = package(&[
        ("src/lib.rs", "mod imp;\npub use imp::parse as read;\nmod caller;\n"),
        ("src/imp.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "pub fn run() -> u8 {\n    crate::read()\n}\n"),
    ]);
    repo.edit("src/imp.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/caller.rs#run — Call crate::read@2:12"]);
}

#[test]
fn cyclic_globs_terminate_and_resolve() {
    let repo = package(&[
        ("src/lib.rs", "mod child;\npub use child::*;\nmod caller;\n\npub fn parse() -> u8 {\n    1\n}\n"),
        ("src/child.rs", "use super::*;\n\npub fn helper() -> u8 {\n    parse()\n}\n"),
        ("src/caller.rs", "pub fn run() -> u8 {\n    crate::helper() + crate::missing()\n}\n"),
    ]);
    repo.edit("src/lib.rs", "1\n", "2\n");
    repo.edit("src/child.rs", "parse()", "parse() + 1");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/child.rs#helper — Call parse@4:5"]);
    assert_eq!(route(&report, "parse", "src/child.rs", "helper"), ["Glob src/child.rs:1"]);
    assert_eq!(dependents(&report, "helper"), ["Resolved src/caller.rs#run — Call crate::helper@2:12"]);
    assert_eq!(route(&report, "helper", "src/caller.rs", "run"), ["Glob src/lib.rs:2"]);
}

#[test]
fn a_keyword_glob_reaches_the_grandparent_module() {
    let repo = package(&[
        ("src/lib.rs", "pub mod a;\n"),
        ("src/a.rs", "pub mod b;\n\npub fn parse() -> u8 {\n    1\n}\n"),
        ("src/a/b.rs", "pub mod c;\n"),
        ("src/a/b/c.rs", "use super::super::*;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/a.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/a/b/c.rs#run — Call parse@4:5"]);
}

#[test]
fn two_globs_binding_one_name_differently_stay_name_only() {
    let repo = package(&[
        ("src/lib.rs", "mod a;\nmod b;\nmod caller;\n"),
        ("src/a.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/b.rs", "pub fn parse() -> u8 {\n    3\n}\n"),
        ("src/caller.rs", "use crate::a::*;\nuse crate::b::*;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/a.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["NameOnly src/caller.rs#run — Call parse@5:5 (ambiguous_binding)"]);
}

#[test]
fn a_local_shadowing_the_import_excludes_the_use() {
    let repo = package(&[
        ("src/lib.rs", "pub mod text;\nmod caller;\n"),
        ("src/text.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        (
            "src/caller.rs",
            "use crate::text::parse;\n\npub fn shadowed() -> u8 {\n    let parse = || 3;\n    parse()\n}\n\npub fn imported() -> u8 {\n    parse()\n}\n",
        ),
    ]);
    repo.edit("src/text.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/caller.rs#imported — Call parse@9:5"]);
}

#[test]
fn crate_and_repeated_super_paths_are_resolved() {
    let repo = package(&[
        ("src/lib.rs", "pub mod geo;\npub mod outer;\n"),
        ("src/geo.rs", "pub fn origin() -> u8 {\n    1\n}\n"),
        ("src/outer.rs", "pub mod inner;\n"),
        ("src/outer/inner.rs", "pub fn up() -> u8 {\n    super::super::geo::origin()\n}\n\npub fn full() -> u8 {\n    crate::geo::origin()\n}\n"),
    ]);
    repo.edit("src/geo.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "origin"),
        [
            "Resolved src/outer/inner.rs#up — Call super::super::geo::origin@2:24",
            "Resolved src/outer/inner.rs#full — Call crate::geo::origin@6:17",
        ]
    );
}

#[test]
fn type_qualified_paths_and_self_calls_reach_an_impl_in_another_file() {
    let repo = package(&[
        ("src/lib.rs", "pub mod geo;\nmod imp;\nmod other;\nmod caller;\n"),
        ("src/geo.rs", "pub struct Point;\n"),
        ("src/imp.rs", "use crate::geo::Point;\n\nimpl Point {\n    pub fn norm(&self) -> u8 {\n        1\n    }\n}\n"),
        ("src/other.rs", "impl crate::geo::Point {\n    pub fn twice(&self) -> u8 {\n        self.norm() + Self::norm(self)\n    }\n}\n"),
        ("src/caller.rs", "use crate::geo::Point;\n\npub fn run() -> u8 {\n    Point::norm(&Point)\n}\n"),
    ]);
    repo.edit("src/imp.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "Point::norm"),
        [
            "Resolved src/caller.rs#run — Call Point::norm@4:12",
            "Resolved src/other.rs#geo::Point::twice — Call self.norm@3:14, Call Self::norm@3:29",
        ]
    );
}

#[test]
fn several_trait_impls_of_one_member_name_stay_name_only() {
    let repo = package(&[
        ("src/lib.rs", "pub mod geo;\nmod caller;\n"),
        (
            "src/geo.rs",
            "pub struct Point;\n\nimpl From<u8> for Point {\n    fn from(_: u8) -> Self {\n        Point\n    }\n}\n\nimpl From<u16> for Point {\n    fn from(_: u16) -> Self {\n        Point\n    }\n}\n",
        ),
        ("src/caller.rs", "use crate::geo::Point;\n\npub fn run() -> Point {\n    Point::from(1u8)\n}\n"),
    ]);
    repo.edit("src/geo.rs", "fn from(_: u8) -> Self {\n        Point", "fn from(_: u8) -> Self {\n        Point {}");
    let report = run(repo.path());
    let found = dependents(&report, "from");
    assert!(found.iter().any(|line| line == "NameOnly src/caller.rs#run — Call Point::from@4:12 (multiple_member_candidates)"), "{found:?}");
}

#[test]
fn an_enum_variant_path_is_resolved() {
    let repo = package(&[
        ("src/lib.rs", "pub mod shape;\nmod caller;\n"),
        ("src/shape.rs", "pub enum Shape {\n    Circle,\n    Square,\n}\n"),
        ("src/caller.rs", "use crate::shape::Shape;\n\npub fn run() -> Shape {\n    Shape::Circle\n}\n"),
    ]);
    repo.edit("src/shape.rs", "Circle,", "Circle(u8),");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Circle"), ["Resolved src/caller.rs#run — Usage Shape::Circle@4:12"]);
}

#[test]
fn a_path_inside_a_macro_is_resolved_as_written() {
    let repo = package(&[
        ("src/lib.rs", "pub mod geo;\nmod caller;\n"),
        ("src/geo.rs", "pub fn origin() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "pub fn run() {\n    println!(\"{}\", crate::geo::origin());\n}\n"),
    ]);
    repo.edit("src/geo.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "origin"), ["Resolved src/caller.rs#run — Usage origin@2:32"]);
}

/// Every field-use form, in another file and in the declaring one: a read
/// and a write (`p.x`), a literal field and a shorthand initializer, and a
/// pattern field written with and without a binding. Each is one occurrence
/// of the field the package layer proves from the written type, with its
/// role; a shorthand's local is a separate value use.
#[test]
fn field_reads_literals_and_patterns_resolve_from_written_types() {
    let repo = package(&[
        ("src/lib.rs", "pub mod point;\nmod caller;\n"),
        (
            "src/point.rs",
            "pub struct P {\n    pub x: u8,\n    pub y: u8,\n}\n\nimpl P {\n    pub fn bump(&mut self) {\n        self.x += 1;\n    }\n}\n",
        ),
        (
            "src/caller.rs",
            "use crate::point::P;\n\npub fn read(p: &P) -> u8 {\n    p.x\n}\n\npub fn make() -> P {\n    let x = 1;\n    P { x, y: 2 }\n}\n\npub fn split(p: P) -> u8 {\n    let P { x, .. } = p;\n    x\n}\n\npub fn chained(p: Box<P>) -> u8 {\n    let q: P = P { x: 1, y: 2 };\n    p.x + q.y\n}\n\npub fn unwritten() -> u8 {\n    make().x\n}\n\npub fn write(p: &mut P) {\n    p.x = 3;\n    let P { x: renamed, .. } = P { x: 4, y: 5 };\n    let _ = renamed;\n}\n",
        ),
    ]);
    repo.edit("src/point.rs", "pub x: u8", "pub x: u16");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "P::x"),
        [
            "Established src/point.rs#P::bump — Usage self.x@8:14",
            "Resolved src/caller.rs#read — Usage p.x@4:7",
            "Resolved src/caller.rs#make — Usage P { x@9:9",
            "Resolved src/caller.rs#split — Usage P { x@13:13",
            "Resolved src/caller.rs#chained — Usage P { x@18:20, Usage p.x@19:7",
            "Resolved src/caller.rs#write — Usage p.x@27:7, Usage P { x@28:13, Usage P { x@28:36",
            "NameOnly src/caller.rs#unwritten — Usage make().x@23:12 (unwritten_receiver_type)",
        ]
    );
    assert_eq!(
        field_accesses(&report, "P::x"),
        [
            "self.x@8:14 Write",
            "p.x@4:7 Read",
            "P { x@9:9 Initializer",
            "P { x@13:13 Pattern",
            "P { x@18:20 Initializer",
            "p.x@19:7 Read",
            "p.x@27:7 Write",
            "P { x@28:13 Pattern",
            "P { x@28:36 Initializer",
            "make().x@23:12 Read",
        ]
    );
    // The shorthand's local `x` is a value use, never the field's.
    let locals = tree_hugger::TreeFile::new(repo.path().join("src/caller.rs")).expect("parse").reference_evidence().expect("evidence");
    let at_make: Vec<_> = locals.occurrences.iter().filter(|occurrence| occurrence.span.start.line == 9 && occurrence.target.name == "x").collect();
    assert_eq!(at_make.len(), 2, "{at_make:#?}");
    assert_eq!((at_make[0].field_use.is_none(), at_make[0].confidence), (true, tree_hugger::Confidence::Scoped));
    assert!(at_make[1].field_use.is_some());
}

#[test]
fn a_field_chain_follows_declared_field_types() {
    let repo = package(&[
        ("src/lib.rs", "pub mod shapes;\nmod caller;\n"),
        ("src/shapes.rs", "pub struct Point {\n    pub x: u8,\n}\n\npub struct Line {\n    pub start: Point,\n}\n"),
        (
            "src/caller.rs",
            "use crate::shapes::{Line, Point};\n\npub fn first(line: &Line) -> u8 {\n    line.start.x\n}\n\npub fn built() -> u8 {\n    let point = Point::new();\n    point.x\n}\n\nimpl Point {\n    pub fn new() -> Self {\n        Point { x: 0 }\n    }\n}\n",
        ),
    ]);
    repo.edit("src/shapes.rs", "pub x: u8", "pub x: u16");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "Point::x"),
        [
            "Resolved src/caller.rs#first — Usage line.start.x@4:16",
            "Resolved src/caller.rs#built — Usage point.x@9:11",
            "Resolved src/caller.rs#Point::new — Usage Point { x@14:17",
        ]
    );
}

#[test]
fn separate_crate_roots_see_the_library_by_its_crate_name() {
    let repo = package(&[
        ("src/lib.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/bin/tool.rs", "fn main() {\n    demo::parse();\n}\n"),
        ("tests/it.rs", "use demo::parse;\n\n#[test]\nfn it() {\n    parse();\n}\n"),
        ("examples/show.rs", "fn main() {\n    parse();\n}\n\nfn parse() {}\n"),
    ]);
    repo.edit("src/lib.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "parse"),
        ["Resolved src/bin/tool.rs#main — Call demo::parse@2:11", "Resolved tests/it.rs#it — Call parse@5:5"]
    );
}

#[test]
fn explicit_target_paths_are_crate_roots() {
    let repo = Repo::committed(&[
        (
            "Cargo.toml",
            "[package]\nname = \"my-demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\nautobins = false\n\n[lib]\npath = \"code/root.rs\"\n\n[[bin]]\nname = \"tool\"\npath = \"tools/tool.rs\"\n",
        ),
        ("code/root.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("tools/tool.rs", "fn main() {\n    my_demo::parse();\n}\n"),
        ("src/main.rs", "fn main() {\n    my_demo::parse();\n}\n"),
    ]);
    repo.edit("code/root.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "parse"),
        [
            "Resolved tools/tool.rs#main — Call my_demo::parse@2:14",
            "NameOnly src/main.rs#main — Call my_demo::parse@2:14 (module_not_in_tree)",
        ]
    );
}

#[test]
fn a_module_with_two_candidate_files_stays_name_only() {
    let repo = package(&[
        ("src/lib.rs", "pub mod foo;\nmod caller;\n"),
        ("src/foo.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/foo/mod.rs", "pub fn parse() -> u8 {\n    3\n}\n"),
        ("src/caller.rs", "use crate::foo::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/foo.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["NameOnly src/caller.rs#run — Call parse@4:5 (ambiguous_module_route)"]);
}

#[test]
fn conditional_twins_stay_name_only() {
    let repo = package(&[
        ("src/lib.rs", "pub mod sys;\nmod caller;\n"),
        ("src/sys.rs", "#[cfg(unix)]\npub fn parse() -> u8 {\n    1\n}\n\n#[cfg(not(unix))]\npub fn parse() -> u8 {\n    3\n}\n"),
        ("src/caller.rs", "use crate::sys::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/sys.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["NameOnly src/caller.rs#run — Call parse@4:5 (conditional_declaration)"]);
}

#[test]
fn a_standard_library_path_is_excluded() {
    let repo = package(&[
        ("src/lib.rs", "pub mod io;\nmod caller;\n"),
        ("src/io.rs", "pub fn read() -> u8 {\n    1\n}\n"),
        ("src/caller.rs", "pub fn std_read() {\n    let _ = std::fs::read(\"x\");\n}\n\npub fn own_read() -> u8 {\n    crate::io::read()\n}\n"),
    ]);
    repo.edit("src/io.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "read"), ["Resolved src/caller.rs#own_read — Call crate::io::read@6:16"]);
}

const DANGLING: &[(&str, &str)] = &[
    ("src/lib.rs", "pub mod text;\nmod caller;\n"),
    ("src/text.rs", "pub fn parse() -> u8 {\n    1\n}\n\npub fn other() -> u8 {\n    2\n}\n"),
    ("src/caller.rs", "use crate::text::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
];

#[test]
fn a_removed_declaration_still_imported_elsewhere_is_dangling() {
    let repo = package(DANGLING);
    repo.edit("src/text.rs", "pub fn parse() -> u8 {\n    1\n}\n\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved dangling src/caller.rs#run — Call parse@4:5"]);
}

#[test]
fn a_use_of_a_deleted_declaring_file_is_dangling() {
    let repo = package(DANGLING);
    repo.remove("src/text.rs");
    repo.write("src/lib.rs", "mod caller;\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved dangling src/caller.rs#run — Call parse@4:5"]);
}

#[test]
fn a_use_of_a_moved_and_edited_declaration_is_traced_through_the_base() {
    let repo = package(DANGLING);
    repo.remove("src/text.rs");
    repo.write("src/words.rs", "pub fn parse() -> u8 {\n    10\n}\n\npub fn other() -> u8 {\n    2\n}\n");
    repo.write("src/lib.rs", "pub mod words;\nmod caller;\n");
    let report = run(repo.path());
    // The edit keeps the move from pairing: the base `parse` is removed and
    // the moved one added.
    let parse = |kind: ChangeKind| {
        report
            .entries
            .iter()
            .find_map(|entry| match entry {
                BlastEntry::Symbol(symbol)
                    if symbol.change.kind == kind && symbol.change.qualified_name == "parse" =>
                {
                    symbol.dependents.as_ref()
                }
                _ => None,
            })
            .expect("a parse change")
    };
    let removed: Vec<(Tier, bool, String)> = parse(ChangeKind::Removed)
        .dependents
        .iter()
        .map(|dependent| (dependent.tier, dependent.dangling, portable_relative(&dependent.path, &report.root)))
        .collect();
    assert_eq!(removed, [(Tier::Resolved, true, "src/caller.rs".to_string())]);
    // The stale import binds nothing now, so the added `parse` has no
    // dependent.
    assert!(parse(ChangeKind::Added).dependents.is_empty());
}

#[test]
fn a_use_through_a_removed_reexport_is_dangling() {
    let repo = package(&[
        ("src/lib.rs", "pub mod api;\nmod imp;\nmod caller;\n"),
        ("src/api.rs", "pub use crate::imp::parse;\npub use crate::imp::other;\n"),
        ("src/imp.rs", "pub fn parse() -> u8 {\n    1\n}\n\npub fn other() -> u8 {\n    2\n}\n"),
        ("src/caller.rs", "use crate::api::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.edit("src/imp.rs", "pub fn parse() -> u8 {\n    1\n}\n\n", "");
    repo.edit("src/api.rs", "pub use crate::imp::parse;\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved dangling src/caller.rs#run — Call parse@4:5"]);
    assert_eq!(route(&report, "parse", "src/caller.rs", "run"), ["Import src/caller.rs:1", "Reexport src/api.rs:1"]);
}

#[test]
fn a_surviving_replacement_binding_rules_out_dangling() {
    let repo = package(&[
        ("src/lib.rs", "pub mod a;\npub mod b;\nmod caller;\n"),
        ("src/a.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/b.rs", "pub fn parse() -> u8 {\n    3\n}\n"),
        ("src/caller.rs", "use crate::a::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.write("src/a.rs", "pub use crate::b::parse;\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), Vec::<String>::new());
}

#[test]
fn a_use_in_a_module_the_base_lacked_is_not_dangling() {
    let repo = package(DANGLING);
    repo.edit("src/text.rs", "pub fn parse() -> u8 {\n    1\n}\n\n", "");
    repo.write("src/lib.rs", "pub mod text;\nmod caller;\nmod fresh;\n");
    repo.write("src/fresh.rs", "use crate::text::parse;\n\npub fn later() -> u8 {\n    parse()\n}\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "parse"),
        [
            "Resolved dangling src/caller.rs#run — Call parse@4:5",
            "NameOnly src/fresh.rs#later — Call parse@4:5 (module_not_in_tree)",
        ]
    );
}

#[test]
fn an_unusable_base_manifest_limits_the_dangling_check() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[[bin]]\nname = \"tool\"\npath = \"../outside.rs\"\n"),
        ("src/lib.rs", "pub mod parse;\nmod caller;\n"),
        ("src/parse.rs", "pub fn parse() -> u8 {\n    1\n}\n\npub fn other() -> u8 {\n    2\n}\n"),
        ("src/caller.rs", "use crate::parse::parse;\n\npub fn run() -> u8 {\n    parse()\n}\n"),
    ]);
    repo.write("Cargo.toml", CARGO);
    repo.edit("src/parse.rs", "pub fn parse() -> u8 {\n    1\n}\n\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["NameOnly src/caller.rs#run — Call parse@4:5 (unsupported_config)"]);
}

#[test]
fn a_child_module_glob_of_its_parent_is_established_in_the_same_file() {
    let repo = package(&[(
        "src/lib.rs",
        "pub fn parse() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    use super::*;\n\n    #[test]\n    fn parses() {\n        parse();\n    }\n}\n",
    )]);
    repo.edit("src/lib.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Established src/lib.rs#tests::parses — Call parse@11:9"]);
}

#[test]
fn a_block_scoped_import_and_a_typed_method_receiver_are_resolved() {
    let repo = package(&[
        ("src/lib.rs", "pub mod geo;\nmod caller;\n"),
        ("src/geo.rs", "pub struct Point;\n\nimpl Point {\n    pub fn norm(&self) -> u8 {\n        1\n    }\n}\n"),
        (
            "src/caller.rs",
            "pub fn run(p: &crate::geo::Point) -> u8 {\n    p.norm()\n}\n\npub fn scoped() -> u8 {\n    use crate::geo::Point;\n    let p = Point;\n    let q: &Point = &p;\n    q.norm() + p.norm()\n}\n",
        ),
    ]);
    repo.edit("src/geo.rs", "1\n", "2\n");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "Point::norm"),
        [
            "Resolved src/caller.rs#run — Call p.norm@2:7",
            "Resolved src/caller.rs#scoped — Call q.norm@9:7",
            "NameOnly src/caller.rs#scoped — Call p.norm@9:18 (unwritten_receiver_type)",
        ]
    );
}

#[test]
fn an_impl_of_a_trait_from_another_file_is_resolved() {
    let repo = package(&[
        ("src/lib.rs", "pub mod traits;\nmod square;\n"),
        ("src/traits.rs", "pub trait Shape {\n    fn area(&self) -> u8;\n}\n"),
        ("src/square.rs", "use crate::traits::Shape;\n\npub struct Square;\n\nimpl Shape for Square {\n    fn area(&self) -> u8 {\n        1\n    }\n}\n"),
    ]);
    repo.edit("src/traits.rs", "pub trait Shape {", "pub trait Shape: Clone {");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "Shape"),
        [
            "Resolved src/square.rs#[1:10] — Usage Shape@5:6",
            "Resolved src/square.rs#Square — Implements Shape@3:12",
            "Resolved src/square.rs#Square::area — Implements Shape@6:8",
        ]
    );
}

#[test]
fn a_reexport_of_a_function_named_like_its_module_keeps_the_module_path() {
    let repo = package(&[
        ("src/lib.rs", "pub mod run;\npub use run::{Options, run};\n"),
        ("src/run.rs", "pub struct Options;\n\npub fn run() {}\n"),
        ("tests/it.rs", "use demo::Options;\n\n#[test]\nfn it() {\n    let _ = Options;\n}\n"),
    ]);
    repo.edit("src/run.rs", "pub struct Options;", "/// Options.\npub struct Options;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Options"), ["Resolved tests/it.rs#it — Usage Options@5:13"]);
}

#[test]
fn a_glob_import_inside_a_body_is_followed() {
    let repo = package(&[
        ("src/lib.rs", "pub mod shape;\nmod caller;\n"),
        ("src/shape.rs", "pub enum Shape {\n    Circle,\n    Square,\n}\n"),
        ("src/caller.rs", "pub fn run() -> crate::shape::Shape {\n    use crate::shape::Shape::*;\n    Circle\n}\n"),
    ]);
    repo.edit("src/shape.rs", "Circle,", "Circle(u8),");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Circle"), ["Resolved src/caller.rs#run — Usage Circle@3:5"]);
    assert_eq!(route(&report, "Circle", "src/caller.rs", "run"), ["Glob src/caller.rs:2"]);
}

/// `crate::entry::gone()` through a forwarding module that cannot be read:
/// the module's placement is unknown, so nothing proves the use dangling.
#[test]
fn a_use_through_an_unreadable_forwarding_module_is_not_dangling() {
    let repo = package(&[
        ("src/lib.rs", "pub mod api;\npub mod entry;\nmod caller;\n"),
        ("src/api.rs", "pub fn gone() -> u8 {\n    1\n}\n"),
        ("src/entry.rs", "pub use crate::api::gone;\n"),
        ("src/caller.rs", "pub fn run() -> u8 {\n    crate::entry::gone()\n}\n"),
    ]);
    repo.write("src/api.rs", "");
    repo.unreadable("src/entry.rs");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["NameOnly src/caller.rs#run — Call crate::entry::gone@2:19 (module_not_in_tree)"]);
    assert_eq!(inaccessible(&report), ["src/entry.rs"]);
}

#[test]
fn an_uppercase_module_alias_or_type_alias_qualifier_is_resolved_or_limited() {
    let repo = package(&[
        ("src/lib.rs", "pub mod geo;\nmod caller;\n"),
        ("src/geo.rs", "pub struct Point;\n\nimpl Point {\n    pub fn norm(&self) -> u8 {\n        1\n    }\n}\n\npub fn parse() -> u8 {\n    1\n}\n"),
        (
            "src/caller.rs",
            "use crate::geo as Geo;\nuse crate::geo::Point;\n\ntype Other = Point;\n\npub fn run() -> u8 {\n    Geo::parse() + Other::norm(&Point) + Missing::parse()\n}\n",
        ),
    ]);
    repo.edit("src/geo.rs", "1\n    }", "2\n    }");
    repo.edit("src/geo.rs", "u8 {\n    1\n}", "u8 {\n    3\n}");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "parse"), ["Resolved src/caller.rs#run — Call Geo::parse@7:10"]);
    assert_eq!(dependents(&report, "Point::norm"), ["NameOnly src/caller.rs#run — Call Other::norm@7:27 (unsupported_form)"]);
}
