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
    assert_eq!(dependents(&report, "origin"), ["Resolved src/caller.rs#run — Usage crate::geo::origin@2:32"]);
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

/// A named import of a same-file declaration into an inline module is the
/// resolver's to judge: it proves the import of `parse`, and excludes one
/// of a same-named declaration elsewhere in the file.
#[test]
fn a_child_module_named_import_of_its_parent_is_established_in_the_same_file() {
    for (import, call) in [
        ("use super::parse;", "parse"),
        ("use crate::parse;", "parse"),
        ("use super::parse as p;", "p"),
        ("use super::{parse};", "parse"),
    ] {
        let repo = package(&[(
            "src/lib.rs",
            &format!("pub fn parse() -> u8 {{\n    1\n}}\n\n#[cfg(test)]\nmod tests {{\n    {import}\n\n    #[test]\n    fn parses() {{\n        {call}();\n    }}\n}}\n"),
        )]);
        repo.edit("src/lib.rs", "1\n", "2\n");
        let report = run(repo.path());
        assert_eq!(dependents(&report, "parse"), [format!("Established src/lib.rs#tests::parses — Call {call}@11:9")], "{import}");
        assert_eq!(route(&report, "parse", "src/lib.rs", "tests::parses"), ["Import src/lib.rs:7"], "{import}");
    }
    let repo = package(&[(
        "src/lib.rs",
        "pub fn parse() -> u8 {\n    1\n}\n\npub mod other {\n    pub fn parse() -> u8 {\n        0\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    use crate::other::parse;\n\n    #[test]\n    fn parses() {\n        parse();\n    }\n}\n",
    )]);
    repo.edit("src/lib.rs", "    1\n", "    2\n");
    assert!(dependents(&run(repo.path()), "parse").is_empty());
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
    // One site, at the trait the impl header writes, owned by the self type.
    assert_eq!(dependents(&report, "Shape"), ["Resolved src/square.rs#Square — Implements Shape@5:6"]);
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

#[test]
fn review9_macro_paths_capture_contextual_terminals_at_the_written_sites() {
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", r#"pub struct Value;
macro_rules! pass { ($e:expr) => { $e }; }
impl Value {
    pub fn default() -> Self { Self }
    pub fn union() -> Self { Self }
    pub fn gen() -> Self { Self }
    pub fn raw() -> Self { Self }
    pub fn build() -> Self { Self }
    pub fn same() -> (Self, Self) { (pass!(Self::default()), pass!(Self::build())) }
}
"#),
        ("src/caller.rs", r#"use crate::old::Value;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn plain() -> Value { Value::default() }
pub fn named() -> Value { pass!(Value::default()) }
pub fn nested() -> Vec<Value> { vec![Value::default()] }
pub fn escaped() -> Value { pass!(Value::r#default()) }
pub fn secondary() -> (Value, Value, Value) { (pass!(Value::union()), vec![Value::gen()].remove(0), pass!(Value::raw())) }
pub fn relay() -> Vec<Value> { nested() }
pub fn literal() -> &'static str { pass!("Value::default()") }
"#),
    ]);
    for name in ["default", "union", "gen", "raw", "build"] {
        let signature = format!("    pub fn {name}(");
        repo.edit("src/old.rs", &signature, &format!("    /// Edited.\n{signature}"));
    }
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&report, "Value::default"), [
        "Established src/old.rs#Value::same — Usage Self::default@14:50",
        "Resolved src/caller.rs#plain — Call Value::default@3:34",
        "Resolved src/caller.rs#named — Usage Value::default@4:40",
        "Resolved src/caller.rs#nested — Usage Value::default@5:45",
        "Resolved src/caller.rs#escaped — Usage Value::r#default@6:42",
        "Resolved @2 src/caller.rs#relay — Call nested@8:32",
    ]);
    assert_eq!(dependents(&report, "Value::union"), ["Resolved src/caller.rs#secondary — Usage Value::union@7:61"]);
    assert_eq!(dependents(&report, "Value::gen"), ["Resolved src/caller.rs#secondary — Usage Value::gen@7:83"]);
    assert_eq!(dependents(&report, "Value::raw"), ["Resolved src/caller.rs#secondary — Usage Value::raw@7:114"]);
    assert_eq!(dependents(&report, "Value::build"), ["Established src/old.rs#Value::same — Usage Self::build@14:74"]);
}

#[test]
fn review9_macro_paths_keep_contextual_segments_comments_and_lexical_scope() {
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", r#"pub mod default { pub fn create() -> u8 { 1 } }
pub mod union { pub fn create() -> u8 { 2 } }
pub mod gen { pub fn create() -> u8 { 3 } }
pub mod build { pub fn create() -> u8 { 4 } }
"#),
        ("src/caller.rs", r#"macro_rules! pass { ($e:expr) => { $e }; }
fn create() -> u8 { 0 }
pub fn defaults() -> u8 { pass!(crate::old::default::create()) }
pub fn unions() -> u8 { pass!(crate::old::r#union::create()) + pass!(crate::old::union /* between */ ::create()) }
pub fn gens() -> u8 { pass!(crate::old::gen::create()) }
pub fn builds() -> u8 { pass!(crate::old::build /* between */ ::create()) }
pub fn literal() -> &'static str { pass!("crate::old::default::create()") }
"#),
    ]);
    for number in [1, 2, 3, 4] {
        repo.edit("src/old.rs", &format!("-> u8 {{ {number} }}"), &format!("-> u8 {{ {number} + 1 }}"));
    }
    let report = run(repo.path());
    assert_eq!(dependents(&report, "default::create"), [
        "Resolved src/caller.rs#defaults — Usage crate::old::default::create@3:54",
    ]);
    assert_eq!(dependents(&report, "union::create"), [
        "Resolved src/caller.rs#unions — Usage crate::old::r#union::create@4:52, Usage crate::old::union /* between */ ::create@4:104",
    ]);
    assert_eq!(dependents(&report, "gen::create"), [
        "Resolved src/caller.rs#gens — Usage crate::old::gen::create@5:46",
    ]);
    assert_eq!(dependents(&report, "build::create"), [
        "Resolved src/caller.rs#builds — Usage crate::old::build /* between */ ::create@6:65",
    ]);
}

#[test]
fn review9_macro_bare_contextual_uses_require_identifier_syntax() {
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", "pub fn union() -> u8 { 1 }\npub const gen: u8 = 5;\n"),
        ("src/caller.rs", r#"use crate::old::{union, gen};
macro_rules! pass { ($e:expr) => { $e }; }
macro_rules! ignore_tokens { ($($t:tt)*) => { () }; }
pub fn call() -> u8 { pass!(union /* before arguments */ ()) }
pub fn value() -> u8 { pass!(gen) + pass!(gen + 1) }
pub fn item_tokens() { ignore_tokens!(union Placeholder { number: u8 }); }
macro_rules! union { () => { 0 }; }
pub fn nested_macro() -> u8 { pass!(union!()) }
"#),
    ]);
    repo.edit("src/old.rs", "{ 1 }", "{ 2 }");
    repo.edit("src/old.rs", "= 5;", "= 6;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "union"), ["Resolved src/caller.rs#call — Usage union@4:29"]);
    assert_eq!(dependents(&report, "gen"), ["Resolved src/caller.rs#value — Usage gen@5:30, Usage gen@5:43"]);
}

#[test]
fn review9_macro_paths_follow_pinned_missing_and_surviving_names_in_each_cache_mode() {
    use tree_hugger::cache::{CacheLookup, SymbolCache};
    use tree_hugger::change::CachePolicy;
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let source = r#"use crate::old::Value;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn plain() -> Value { Value::default() }
pub fn named() -> Value { pass!(Value::default()) }
pub fn escaped() -> Value { pass!(Value::r#default()) }
pub fn named_relay() -> Value { named() }
pub fn escaped_relay() -> Value { escaped() }
"#;
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", r#"pub struct Value;
impl Value { pub fn default() -> Self { Self } }

#[derive(Default)]
pub struct Other;
macro_rules! pass { ($e:expr) => { $e }; }
impl Other {
    pub fn default() -> Self { Self }
    pub fn same() -> Self { pass!(Self::default()) }
}
pub fn survivor_relay() -> Other { Other::same() }
"#),
        ("src/caller.rs", source),
    ]);
    repo.edit("src/old.rs", "impl Value { pub fn default() -> Self { Self } }", "");
    repo.edit("src/old.rs", "    pub fn default() -> Self { Self }\n", "");
    let cache_dir = tempfile::tempdir().unwrap();
    let cache = SymbolCache::open(cache_dir.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let report = tree_hugger::blast_radius(tree_hugger::BlastRadiusRequest {
            cache: policy,
            ..request(repo.path(), 2)
        }).unwrap();
        assert_eq!(dependents(&report, "Value::default"), [
            "Resolved dangling src/caller.rs#plain — Call Value::default@3:34",
            "Resolved dangling src/caller.rs#named — Usage Value::default@4:40",
            "Resolved dangling src/caller.rs#escaped — Usage Value::r#default@5:42",
            "Resolved @2 src/caller.rs#named_relay — Call named@6:33",
            "Resolved @2 src/caller.rs#escaped_relay — Call escaped@7:35",
        ]);
        assert_eq!(dependents(&report, "Other::default"), [
            "NameOnly src/old.rs#Other::same — Usage Self::default@8:41 (outside_scope)",
        ]);
    }
    let source = SourceFile::read(repo.path().join("src/caller.rs")).unwrap();
    let query = SymbolQuery::new().capabilities([
        Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Occurrences,
    ]);
    assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
}

#[test]
fn review10_macro_argument_bindings_limit_live_and_pinned_sites() {
    use tree_hugger::cache::{CacheLookup, SymbolCache};
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{EvidenceKind, ResolutionLimit};
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let old = r#"pub fn default() -> bool { true }
pub fn same(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default) if default()) }
pub fn same_relay(callback: Option<fn() -> bool>) -> bool { same(callback) }
"#;
    let caller = r#"use crate::old::*;
use std::{matches as check_pattern};
macro_rules! pass { ($e:expr) => { $e }; }
macro_rules! default { () => { true }; }
pub fn guarded(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default) if default()) }
pub fn guardless(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default)) }
pub fn binding() -> bool { pass!({ let r#default = || false; default() }) }
pub fn closure() -> bool { pass!((|default: fn() -> bool| default())(|| false)) }
pub fn anchored(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(default) if crate::old::default()) }
pub fn sibling_relay(callback: Option<fn() -> bool>) -> bool { guarded(callback) }
pub fn anchored_relay(callback: Option<fn() -> bool>) -> bool { anchored(callback) }
pub fn clean() -> bool { pass!(default()) }
pub fn outside() -> bool { let default = || false; pass!(default()) }
pub fn ordinary(callback: Option<fn() -> bool>) -> bool { match callback { Some(default) => default(), None => false } }
pub fn nested() -> bool { pass!(default!()) }
pub fn scrutinee() -> bool { matches!(Some(default()), Some(default)) }
pub fn alias(callback: Option<fn() -> bool>) -> bool { check_pattern!(Some(default()), Some(default)) || check_pattern!(callback, default) }
"#;
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", old),
        ("src/caller.rs", caller),
    ]);
    repo.edit("src/old.rs", "{ true }", "{ false }");

    for removed in [false, true] {
        if removed {
            repo.write("src/old.rs", old.lines().skip(1).collect::<Vec<_>>().join("\n"));
        }
        let cache_dir = tempfile::tempdir().unwrap();
        let cache = SymbolCache::open(cache_dir.path().join("cache.db"));
        for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
            let report = tree_hugger::blast_radius(tree_hugger::BlastRadiusRequest {
                cache: policy,
                ..request(repo.path(), 2)
            }).unwrap();
            let rows = &symbol(&report, "default").dependents.as_ref().unwrap().dependents;
            let mut proven = Vec::new();
            let mut limited = Vec::new();
            for row in rows {
                let owner = row.owner.as_ref().unwrap().name.as_str();
                for site in &row.evidence {
                    if row.tier == Tier::NameOnly {
                        assert_eq!(row.distance, 1);
                        assert!(!row.dangling);
                        assert_eq!(site.limit, Some(ResolutionLimit::UnmodeledScopeRule), "{owner}: {site:?}");
                        assert_eq!(site.kind, EvidenceKind::Usage, "{owner}");
                        limited.push((owner, site.written.as_str()));
                    } else {
                        assert_eq!(row.tier, Tier::Resolved);
                        assert_eq!(row.dangling, removed && row.distance == 1);
                        assert_eq!(site.kind, if row.distance == 1 { EvidenceKind::Usage } else { EvidenceKind::Call });
                        proven.push((owner, row.distance, site.written.as_str()));
                    }
                }
            }
            assert_eq!(proven, [
                ("anchored", 1, "crate::old::default"),
                ("clean", 1, "default"),
                ("scrutinee", 1, "default"),
                ("alias", 1, "default"),
                ("anchored_relay", 2, "anchored"),
            ]);
            assert_eq!(limited, [
                ("guarded", "default"), ("guarded", "default"), ("guardless", "default"),
                ("binding", "r#default"), ("binding", "default"),
                ("closure", "default"), ("closure", "default"), ("anchored", "default"),
                ("scrutinee", "default"), ("alias", "default"), ("alias", "default"),
                ("same", "default"), ("same", "default"),
            ]);
        }
        let source = SourceFile::read(repo.path().join("src/caller.rs")).unwrap();
        let query = SymbolQuery::new().capabilities([
            Capability::Declarations, Capability::Containment, Capability::Reexports, Capability::Occurrences,
        ]);
        assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
    }
}

#[test]
fn review10_macro_qualified_heads_follow_their_argument_scope() {
    let old = r#"pub fn build() -> u8 { 1 }
pub fn pick() -> u8 { 2 }
pub struct Outer;
impl Outer {
    pub fn make() -> u8 { 3 }
    pub fn read(&self) -> u8 { 4 }
    pub fn nested(&self) -> u16 {
        macro_rules! pass { ($e:expr) => { $e }; }
        pass!({
            struct Inner;
            impl Inner {
                fn make() -> u16 { 10 }
                fn read(&self) -> u16 { 11 }
                fn call(&self) -> u16 { Self::make() + self.read() }
            }
            Inner.call()
        })
    }
}
"#;
    let caller = r#"use crate::old as api;
use crate::old::build;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn alt() -> u16 { 20 }
pub fn pick() -> u16 { 21 }
pub fn from_module() -> u16 { pass!({ mod api { pub fn build() -> u16 { 22 } } api::build() }) }
pub fn from_import() -> u16 { pass!({ use crate::caller::alternate as api; api::build() }) }
mod alternate { pub fn build() -> u16 { super::alt() } }
pub fn anchored() -> u8 { pass!({ mod api { pub fn build() -> u16 { 23 } } crate::old::build() }) }
pub fn self_control() -> u8 { pass!({ let _unused = false; self::build() }) }
pub fn relative_roots() -> u16 {
    pass!({
        mod nested {
            fn build() -> u16 { 24 }
            pub fn call() -> u16 { self::build() + super::pick() + crate::old::pick() as u16 }
        }
        nested::call()
    })
}
pub fn from_extern() -> u16 { pass!({ extern crate self as api; api::build() }) }
pub fn pattern(callback: Option<fn() -> bool>) -> bool { matches!(callback, Some(build) if build()) }
pub fn value_namespace() -> u8 { pass!({ let api = 0; api::build() }) }
pub fn contains_template() -> u16 { pass!({ macro_rules! later { () => { crate::old::build() }; } 9 }) }
"#;
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller; pub use old::pick; pub fn build() -> u16 { 100 }"),
        ("src/old.rs", old),
        ("src/caller.rs", caller),
    ]);
    for value in 1..=4 {
        repo.edit("src/old.rs", &format!("{{ {value} }}"), &format!("{{ {value} + 1 }}"));
    }
    let report = run(repo.path());
    assert_eq!(dependents(&report, "build"), [
        "Resolved src/caller.rs#anchored — Usage crate::old::build@9:88",
        "Resolved src/caller.rs#self_control — Usage self::build@10:66",
        "Resolved src/caller.rs#value_namespace — Usage api::build@22:60",
        "NameOnly src/caller.rs#from_module — Usage build@6:56 (unmodeled_scope_rule), Usage api::build@6:85 (unmodeled_scope_rule)",
        "NameOnly src/caller.rs#from_import — Usage api::build@7:81 (unmodeled_scope_rule)",
        "NameOnly src/caller.rs#anchored — Usage build@9:52 (unmodeled_scope_rule)",
        "NameOnly src/caller.rs#relative_roots — Usage build@14:16 (unmodeled_scope_rule), Usage self::build@15:42 (unmodeled_scope_rule)",
        "NameOnly src/caller.rs#from_extern — Usage api::build@20:70 (unmodeled_scope_rule)",
        "NameOnly src/caller.rs#pattern — Usage build@21:82 (unmodeled_scope_rule), Usage build@21:92 (unmodeled_scope_rule)",
        "NameOnly src/caller.rs#contains_template — Usage crate::old::build@23:86 (unmodeled_scope_rule)",
    ]);
    assert_eq!(dependents(&report, "pick"), [
        "Resolved src/caller.rs#relative_roots — Usage crate::old::pick@15:80",
        "NameOnly src/caller.rs#relative_roots — Usage super::pick@15:59 (unmodeled_scope_rule)",
    ]);
    assert_eq!(dependents(&report, "Outer::make"), [
        "NameOnly src/old.rs#Outer::nested — Usage make@12:20 (unmodeled_scope_rule), Usage Self::make@14:47 (unmodeled_scope_rule)",
    ]);
    assert_eq!(dependents(&report, "Outer::read"), [
        "NameOnly src/old.rs#Outer::nested — Usage read@13:20 (unmodeled_scope_rule), Usage read@14:61 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn review10_macro_pinned_removal_keeps_compiling_macro_locals_limited() {
    let called = r#"pub fn check(callback: Option<fn() -> bool>) -> bool {
    matches!(callback, Some(default) if default())
}
pub fn relay(callback: Option<fn() -> bool>) -> bool { check(callback) }
"#;
    let old = format!("pub fn default() -> bool {{ true }}\n{called}");
    let caller = format!("use crate::old::*;\n{called}");
    let repo = package(&[
        ("src/lib.rs", "pub mod old; pub mod caller;"),
        ("src/old.rs", &old),
        ("src/caller.rs", &caller),
    ]);
    repo.write("src/old.rs", called);
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&report, "default"), [
        "NameOnly src/caller.rs#check — Usage default@3:29 (unmodeled_scope_rule), Usage default@3:41 (unmodeled_scope_rule)",
        "NameOnly src/old.rs#check — Usage default@2:29 (unmodeled_scope_rule), Usage default@2:41 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn review10_edition_legacy_paths_and_imports_bind_at_the_crate_root() {
    use tree_hugger::package::references::EvidenceKind::{Call, Usage};

    let root = "#[path = \"old.rs\"] pub mod api; pub mod user; pub mod glob; pub mod forward;\n";
    let caller = r#"mod api { pub fn pick() -> u16 { 16 } }
use api::pick;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn imported() -> u8 { pick() }
pub fn absolute() -> u8 { ::api::pick() }
pub fn in_macro() -> u8 { pass!(::api::pick()) }
pub fn preceded() -> bool { pass!(true && ::api::pick() > 0) }
pub fn relative() -> u16 { api::pick() }
pub fn explicit() -> u8 { crate::api::pick() }
pub fn relay() -> u8 { imported() }
pub fn block_named() -> u8 { use api::pick as local; local() }
pub fn block_glob() -> u8 { use api::*; pick() }
"#;
    let glob = "mod api { pub fn pick() -> u16 { 16 } }\nuse api::*;\npub fn module_glob() -> u8 { pick() }\n";
    let forward = r#"mod api { pub fn pick() -> u16 { 16 } }
pub use api::pick as exported;
pub fn forwarded() -> u8 { exported() }
"#;
    for edition in ["", "edition = \"2018\"\n"] {
        let manifest = format!("[package]\nname = \"demo\"\nversion = \"0.1.0\"\n{edition}");
        let local = |src: &str| src.replace("-> u8", "-> u16");
        let (user, glob, forward) = if edition.is_empty() {
            (caller.to_owned(), glob.to_owned(), forward.to_owned())
        } else {
            let user = local(caller).lines().filter(|line| {
                !["absolute", "in_macro", "preceded", "explicit"].iter().any(|name| line.starts_with(&format!("pub fn {name}")))
            }).collect::<Vec<_>>().join("\n")
                + "\npub fn explicit() -> u8 { crate::api::pick() }\n";
            (user, local(glob), local(forward))
        };
        let repo = Repo::committed(&[
            ("Cargo.toml", &manifest), ("src/lib.rs", root), ("src/old.rs", "pub fn pick() -> u8 { 8 }\n"),
            ("src/user.rs", &user), ("src/glob.rs", &glob), ("src/forward.rs", &forward),
        ]);
        for removed in [false, true] {
            repo.write("src/old.rs", if removed { "" } else { "pub fn pick() -> u8 { 9 }\n" });
            let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
            let rows = &symbol(&report, "pick").dependents.as_ref().unwrap().dependents;
            let got: Vec<_> = rows.iter().map(|row| {
                let site = &row.evidence[0];
                assert_eq!(row.evidence.len(), 1);
                assert_eq!(row.tier, Tier::Resolved, "{site:?}");
                (row.owner.as_ref().unwrap().name.as_str(), row.distance, row.dangling, site.kind, site.written.as_str())
            }).collect();
            let expected = if edition.is_empty() {
                vec![
                    ("forwarded", 1, removed, Call, "exported"), ("module_glob", 1, removed, Call, "pick"),
                    ("imported", 1, removed, Call, "pick"), ("absolute", 1, removed, Call, "::api::pick"),
                    ("in_macro", 1, removed, Usage, "::api::pick"), ("preceded", 1, removed, Usage, "::api::pick"),
                    ("explicit", 1, removed, Call, "crate::api::pick"), ("block_named", 1, removed, Call, "local"),
                    ("block_glob", 1, removed, Call, "pick"), ("relay", 2, false, Call, "imported"),
                ]
            } else {
                vec![("explicit", 1, removed, Call, "crate::api::pick")]
            };
            assert_eq!(got, expected, "{edition:?} removed={removed}");
        }
    }
}

#[test]
fn review10_edition_legacy_root_glob_braced_alias_and_visibility() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2015\"\n"),
        ("src/lib.rs", r#"pub fn pick() -> u8 { 8 }
mod glob {
    use *;
    pub fn opened() -> u8 { pick() }
}
mod braced {
    use ::{self as root};
    pub fn via_alias() -> u8 { root::pick() }
}
mod owner {
    pub(in owner) fn restricted() -> u8 { 8 }
    mod inner { pub fn allowed() -> u8 { crate::owner::restricted() } }
}
mod outside { pub fn rejected() -> u8 { crate::owner::restricted() } }
"#),
    ]);
    repo.edit("src/lib.rs", "pick() -> u8 { 8 }", "pick() -> u8 { 9 }");
    repo.edit("src/lib.rs", "restricted() -> u8 { 8 }", "restricted() -> u8 { 9 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "pick"), [
        "Established src/lib.rs#glob::opened — Call pick@4:29",
        "Established src/lib.rs#braced::via_alias — Call root::pick@8:38",
    ]);
    assert_eq!(dependents(&report, "owner::restricted"), [
        "Established src/lib.rs#owner::inner::allowed — Call crate::owner::restricted@12:56",
    ]);
}

#[test]
fn review10_edition_targets_use_their_own_editions_and_legacy_auto_defaults() {
    let manifest = r#"[package]
name = "demo"
version = "0.1.0"
edition = "2015"

[lib]
edition = "2018"

[[bin]]
name = "legacy"
path = "src/bin/legacy.rs"

[[bin]]
name = "modern"
path = "src/bin/modern.rs"
edition = "2021"
"#;
    let lib = r#"pub mod api { pub fn pick() -> u16 { 16 } }
pub mod user {
    mod api { pub fn pick() -> u8 { 8 } }
    use api::pick;
    pub fn library_local() -> u8 { pick() }
}
"#;
    let legacy = r#"extern crate demo as library;
use library::api::pick;
pub fn opted_in() -> u16 { pick() }
"#;
    let modern = r#"use demo::api::pick;
pub fn modern_import() -> u16 { pick() }
"#;
    let auto = "pub fn auto() -> u16 { demo::api::pick() }\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", manifest), ("src/lib.rs", lib), ("src/bin/legacy.rs", legacy),
        ("src/bin/modern.rs", modern), ("src/bin/auto.rs", auto),
    ]);
    repo.edit("src/lib.rs", "16 }", "17 }");
    for automatic in [false, true] {
        if automatic {
            repo.edit("Cargo.toml", "edition = \"2015\"", "edition = \"2015\"\nautobins = true");
        }
        let rows = dependents(&run(repo.path()), "api::pick");
        let expected = [
            if automatic { "Resolved src/bin/auto.rs#auto — Call demo::api::pick@1:35" }
            else { "NameOnly src/bin/auto.rs#auto — Call demo::api::pick@1:35 (module_not_in_tree)" },
            "Resolved src/bin/legacy.rs#opted_in — Call pick@3:28",
            "Resolved src/bin/modern.rs#modern_import — Call pick@2:33",
        ];
        assert_eq!(rows.len(), expected.len(), "{rows:?}");
        for row in expected {
            assert!(rows.iter().any(|found| found == row), "{row}: {rows:?}");
        }
    }
}

#[test]
fn review10_edition_distinct_targets_can_mount_the_same_source() {
    let manifest = r#"[package]
name = "demo"
version = "0.1.0"
edition = "2015"

[lib]
path = "src/lib.rs"

[[bin]]
name = "mixed"
path = "src/lib.rs"
edition = "2018"
"#;
    let repo = Repo::committed(&[
        ("Cargo.toml", manifest),
        ("src/lib.rs", "#[path = \"old.rs\"] pub mod api; pub mod user; fn main() {}"),
        ("src/old.rs", "pub fn pick() -> u8 { 8 }\n"),
        ("src/user.rs", r#"mod api { pub fn pick() -> u16 { 16 } }
use api::pick;
pub fn disputed() { let _ = pick(); }
pub fn unambiguous() { let _ = crate::api::pick(); }
"#),
    ]);
    repo.edit("src/old.rs", "8 }", "9 }");
    let rows = dependents(&run(repo.path()), "pick");
    assert_eq!(rows, [
        "Resolved src/user.rs#unambiguous — Call crate::api::pick@4:44",
        "NameOnly src/user.rs#disputed — Call pick@3:29 (ambiguous_module_route)",
    ]);
}

#[test]
fn review10_edition_ordinary_trait_and_value_paths_use_their_prelude() {
    let old = r#"pub trait TryFrom {}
pub trait TryInto {}
pub trait FromIterator {}
pub trait Future {}
pub trait IntoFuture {}
pub fn size_of() -> usize { 8 }
"#;
    let user = r#"use crate::old::*;
pub fn try_from<T: TryFrom>() {}
pub fn try_into<T: TryInto>() {}
pub fn from_iter<T: FromIterator>() {}
pub fn future<T: Future>() {}
pub fn into_future<T: IntoFuture>() {}
pub fn size() -> usize { size_of() }
use ::std::convert::TryFrom as Standard;
pub fn imported<T: Standard<u8>>() {}
pub fn written<T: ::std::convert::TryFrom<u8>>() {}
"#;
    for edition in ["2015", "2018", "2021", "2024"] {
        let manifest = format!("[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"{edition}\"\n");
        let repo = Repo::committed(&[
            ("Cargo.toml", &manifest), ("src/lib.rs", "pub mod old; pub mod user;\n"),
            ("src/old.rs", old), ("src/user.rs", user),
        ]);
        repo.write("src/old.rs", "");
        let report = run(repo.path());
        for (name, owner, since) in [
            ("TryFrom", "try_from", "2021"), ("TryInto", "try_into", "2021"),
            ("FromIterator", "from_iter", "2021"), ("Future", "future", "2024"),
            ("IntoFuture", "into_future", "2024"), ("size_of", "size", "2015"),
        ] {
            let rows = &symbol(&report, name).dependents.as_ref().unwrap().dependents;
            let site = &rows[0].evidence[0];
            assert_eq!(rows.len(), 1, "{edition} {name}: {rows:?}");
            assert_eq!(rows[0].owner.as_ref().unwrap().name, owner);
            assert_eq!(site.written, name);
            assert_eq!(rows[0].dangling, edition < since, "{edition} {name}: {rows:?}");
            assert_eq!(rows[0].tier, if edition < since { Tier::Resolved } else { Tier::NameOnly });
        }
    }
}

const TARGET_PICK: &str = "pub fn pick() -> u8 { 8 }\npub fn retained() {}\n";
const TARGET_FLAT: &str = "pub fn flat() -> u8 { demo::pick() }\nfn main() { flat(); }\n";
const TARGET_NEST: &str = "pub fn nest() -> u8 { demo::pick() }\nfn main() { nest(); }\n";
const TARGET_REAL: &str = "pub fn real() -> u8 { demo::pick() }\nfn main() { real(); }\n";

fn cargo_target_caller(file: &str, owner: &str, tier: &str, limit: &str, legacy: bool) -> String {
    let line = if legacy { 2 } else { 1 };
    format!("{tier} {file}#{owner} — Call demo::pick@{line}:29{limit}")
}

fn cargo_target_relay(file: &str, caller: &str, legacy: bool) -> String {
    let line = if legacy { 3 } else { 2 };
    format!("Resolved @2 {file}#main — Call {caller}@{line}:13")
}

fn assert_cargo_target_rows(repo: &Repo, mut expected: Vec<String>) {
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    let mut rows = dependents(&report, "pick");
    rows.sort();
    expected.sort();
    assert_eq!(rows, expected);
}

fn cargo_target_kind_edition_matrix(kind: &str, flag: &str, dir: &str) {
    let flat = format!("{dir}/probe.rs");
    let nested = format!("{dir}/probe/main.rs");
    let explicit = "tools/app.rs";
    for (old, setting) in [(false, ""), (true, ""), (true, "true"), (false, "false")] {
        for (conventional, owner, source) in [(&flat, "flat", TARGET_FLAT), (&nested, "nest", TARGET_NEST)] {
            let edition = if old { "2015" } else { "2021" };
            let flag = if setting.is_empty() { String::new() } else { format!("{flag} = {setting}\n") };
            let manifest = format!("[package]\nname = \"demo\"\nedition = \"{edition}\"\n{flag}\n[[{kind}]]\nname = \"probe\"\npath = \"tools/app.rs\"\n");
            let prefix = if old { "extern crate demo;\n" } else { "" };
            let repo = Repo::committed(&[
                ("Cargo.toml", &manifest),
                ("src/lib.rs", TARGET_PICK),
                (conventional, &format!("{prefix}{source}")),
                (explicit, &format!("{prefix}{TARGET_REAL}")),
            ]);
            repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
            assert_cargo_target_rows(&repo, vec![
                cargo_target_caller(conventional, owner, "NameOnly", " (module_not_in_tree)", old),
                cargo_target_caller(explicit, "real", "Resolved", "", old),
                cargo_target_relay(explicit, "real", old),
            ]);
        }
    }
}

/// Conventional discovery beside explicit targets of `kind`: ambiguous flat
/// and nested entries, a claim by path, and an explicit target's own edition.
fn cargo_target_kind_discovery(kind: &str, dir: &str) {
    let flat = format!("{dir}/probe.rs");
    let nested = format!("{dir}/probe/main.rs");
    let explicit = "tools/app.rs";
    let repo = package(&[("src/lib.rs", TARGET_PICK), (&flat, TARGET_FLAT), (&nested, TARGET_NEST)]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    let ambiguous = vec![
        cargo_target_caller(&flat, "flat", "NameOnly", " (ambiguous_module_route)", false),
        cargo_target_caller(&nested, "nest", "NameOnly", " (ambiguous_module_route)", false),
    ];
    assert_cargo_target_rows(&repo, ambiguous.clone());
    repo.write("Cargo.toml", format!("{CARGO}\n[[{kind}]]\nname = \"probe\"\n"));
    assert_cargo_target_rows(&repo, ambiguous);
    repo.write("Cargo.toml", format!("{CARGO}\n[[{kind}]]\nname = \"probe\"\n\n[[{kind}]]\nname = \"other\"\npath = \"{flat}\"\n"));
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller(&flat, "flat", "Resolved", "", false), cargo_target_relay(&flat, "flat", false),
        cargo_target_caller(&nested, "nest", "NameOnly", " (ambiguous_module_route)", false),
    ]);
    repo.remove(&nested);
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller(&flat, "flat", "Resolved", "", false), cargo_target_relay(&flat, "flat", false),
    ]);

    let repo = package(&[("src/lib.rs", TARGET_PICK), (&flat, TARGET_FLAT), (explicit, TARGET_REAL)]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    repo.write("Cargo.toml", format!("{CARGO}\n[[{kind}]]\nname = \"other\"\npath = \"tools/app.rs\"\n"));
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller(&flat, "flat", "Resolved", "", false), cargo_target_relay(&flat, "flat", false),
        cargo_target_caller(explicit, "real", "Resolved", "", false), cargo_target_relay(explicit, "real", false),
    ]);
    repo.write(&flat, format!("extern crate demo;\n{TARGET_FLAT}"));
    repo.write("Cargo.toml", format!("{CARGO}\n[[{kind}]]\nname = \"other\"\npath = \"./{flat}\"\nedition = \"2015\"\n"));
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller(&flat, "flat", "Resolved", "", true), cargo_target_relay(&flat, "flat", true),
        cargo_target_caller(explicit, "real", "NameOnly", " (module_not_in_tree)", false),
    ]);
    // A second mount at the package edition would disagree on this rooted path.
    let module = format!("{dir}/source/entry.rs");
    repo.write(&module, "pub fn chosen() -> u8 { 8 }");
    repo.write(&flat, "#[path = \"source/entry.rs\"] mod api;\npub fn flat() -> u8 { ::api::chosen() }\nfn main() {}");
    assert_eq!(dependents(&run(repo.path()), "chosen"), [
        format!("Resolved {flat}#flat — Call ::api::chosen@2:30"),
    ]);
}

#[test]
fn cargo_target_binaries() {
    cargo_target_kind_edition_matrix("bin", "autobins", "src/bin");
}

#[test]
fn cargo_target_binaries_discovery() {
    cargo_target_kind_discovery("bin", "src/bin");
}

#[test]
fn cargo_target_examples() {
    cargo_target_kind_edition_matrix("example", "autoexamples", "examples");
}

#[test]
fn cargo_target_examples_discovery() {
    cargo_target_kind_discovery("example", "examples");
}

#[test]
fn cargo_target_integration_tests() {
    cargo_target_kind_edition_matrix("test", "autotests", "tests");
}

#[test]
fn cargo_target_integration_tests_discovery() {
    cargo_target_kind_discovery("test", "tests");
}

#[test]
fn cargo_target_benchmarks() {
    cargo_target_kind_edition_matrix("bench", "autobenches", "benches");
}

#[test]
fn cargo_target_benchmarks_discovery() {
    cargo_target_kind_discovery("bench", "benches");
}

#[test]
fn cargo_target_legacy_empty_array_disables_discovery_for_each_kind() {
    let manifest = "[package]\nname = \"demo\"\nedition = \"2015\"\n";
    let caller = format!("extern crate demo;\n{TARGET_FLAT}");
    let conventional = ["src/bin/probe.rs", "examples/probe.rs", "tests/probe.rs", "benches/probe.rs"];
    let mut files = vec![("Cargo.toml", manifest), ("src/lib.rs", TARGET_PICK)];
    files.extend(conventional.into_iter().map(|path| (path, caller.as_str())));
    let repo = Repo::committed(&files);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    let included = |path| [
        cargo_target_caller(path, "flat", "Resolved", "", true),
        cargo_target_relay(path, "flat", true),
    ];
    assert_cargo_target_rows(&repo, conventional.into_iter().flat_map(included).collect());
    for (kind, excluded) in ["bin", "example", "test", "bench"].into_iter().zip(conventional) {
        repo.write("Cargo.toml", format!("{kind} = []\n{manifest}"));
        let mut expected = conventional.into_iter().filter(|path| *path != excluded).flat_map(included).collect::<Vec<_>>();
        expected.push(cargo_target_caller(excluded, "flat", "NameOnly", " (module_not_in_tree)", true));
        assert_cargo_target_rows(&repo, expected);
    }
}

#[test]
fn cargo_target_hidden_flat_and_directory_entries_are_never_inferred() {
    let mut files = vec![("src/lib.rs", TARGET_PICK)];
    let paths = [
        "src/bin/.flat.rs", "src/bin/.nest/main.rs", "examples/.flat.rs", "examples/.nest/main.rs",
        "tests/.flat.rs", "tests/.nest/main.rs", "benches/.flat.rs", "benches/.nest/main.rs",
    ];
    files.extend(paths.into_iter().map(|path| (path, TARGET_FLAT)));
    let repo = package(&files);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    assert_cargo_target_rows(&repo, paths.into_iter().map(|path| {
        cargo_target_caller(path, "flat", "NameOnly", " (module_not_in_tree)", false)
    }).collect());
}

#[test]
fn cargo_target_package_name_claims_main_and_an_unavailable_explicit_root_still_claims_its_name() {
    let repo = package(&[
        ("src/lib.rs", TARGET_PICK), ("src/main.rs", TARGET_FLAT), ("src/bin/demo.rs", TARGET_NEST),
        ("tools/app.rs", TARGET_REAL), ("tools/fixtures/app.rs", TARGET_REAL),
    ]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    let main = "src/main.rs";
    let bin = "src/bin/demo.rs";
    let both = |limit| vec![
        cargo_target_caller(main, "flat", "NameOnly", limit, false),
        cargo_target_caller(bin, "nest", "NameOnly", limit, false),
    ];
    let explicit = "tools/app.rs";
    let unselected_explicit = cargo_target_caller(explicit, "real", "NameOnly", " (module_not_in_tree)", false);
    let mut ambiguous = both(" (ambiguous_module_route)");
    ambiguous.push(unselected_explicit.clone());
    assert_cargo_target_rows(&repo, ambiguous.clone());
    repo.write("Cargo.toml", format!("{CARGO}\n[[bin]]\nname = \"demo\"\n"));
    assert_cargo_target_rows(&repo, ambiguous);
    for path in [explicit, "tools/fixtures/app.rs"] {
        repo.write("Cargo.toml", format!("{CARGO}\n[[bin]]\nname = \"demo\"\npath = \"{path}\"\n"));
        let mut expected = both(" (module_not_in_tree)");
        if path == explicit {
            expected.extend([cargo_target_caller(path, "real", "Resolved", "", false), cargo_target_relay(path, "real", false)]);
        } else {
            expected.push(unselected_explicit.clone());
        }
        assert_cargo_target_rows(&repo, expected);
    }
}

#[test]
fn cargo_target_claims_stay_within_the_target_kind() {
    let bin = "src/bin/probe.rs";
    let example = "tools/example.rs";
    let repo = package(&[("src/lib.rs", TARGET_PICK), (bin, TARGET_FLAT), (example, TARGET_REAL)]);
    repo.write("Cargo.toml", format!("{CARGO}\n[[example]]\nname = \"probe\"\npath = \"tools/example.rs\"\n"));
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller(bin, "flat", "Resolved", "", false), cargo_target_relay(bin, "flat", false),
        cargo_target_caller(example, "real", "Resolved", "", false), cargo_target_relay(example, "real", false),
    ]);
}

#[test]
fn cargo_target_library_uses_only_its_selected_path() {
    let root = "tools/library.rs";
    let bin = "src/bin/probe.rs";
    let repo = package(&[("src/lib.rs", TARGET_PICK), (root, "pub fn pick() -> u8 { 16 }"), (bin, TARGET_FLAT)]);
    repo.write("Cargo.toml", format!("{CARGO}\n[lib]\npath = \"tools/library.rs\"\n"));
    repo.edit(root, "{ 16 }", "{ 17 }");
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller(bin, "flat", "Resolved", "", false), cargo_target_relay(bin, "flat", false),
    ]);
    repo.write("Cargo.toml", CARGO.replace("edition = \"2021\"", "edition = \"2021\"\nautolib = false"));
    repo.write(root, "pub fn pick() -> u8 { 16 }");
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    assert_cargo_target_rows(&repo, vec![cargo_target_caller(bin, "flat", "NameOnly", " (module_not_in_tree)", false)]);
}

#[test]
fn cargo_target_suppressed_root_can_be_an_authored_module() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nedition = \"2021\"\n\n[[bin]]\nname = \"probe\"\npath = \"tools/app.rs\"\n"),
        ("tools/app.rs", "#[path = \"../src/bin/probe.rs\"] mod authored;\npub fn pick() -> u8 { 8 }\nfn main() {}"),
        ("src/bin/probe.rs", "pub fn run() -> u8 { crate::pick() }"),
    ]);
    repo.edit("tools/app.rs", "{ 8 }", "{ 9 }");
    assert_eq!(dependents(&run(repo.path()), "pick"), [
        "Resolved src/bin/probe.rs#run — Call crate::pick@1:29",
    ]);
}

#[test]
fn cargo_target_dangling_calls_require_current_and_pinned_placement() {
    let bin = "src/bin/probe.rs";
    let explicit = "tools/app.rs";
    let override_manifest = format!("{CARGO}\n[[bin]]\nname = \"probe\"\npath = \"tools/app.rs\"\n");
    for (base_override, current_override) in [(true, true), (false, true), (true, false), (false, false)] {
        let repo = Repo::committed(&[
            ("Cargo.toml", if base_override { &override_manifest } else { CARGO }),
            ("src/lib.rs", TARGET_PICK), (bin, TARGET_FLAT), (explicit, TARGET_REAL),
        ]);
        repo.write("Cargo.toml", if current_override { &override_manifest } else { CARGO });
        repo.write("src/lib.rs", "pub fn retained() {}\n");
        let mut expected = Vec::new();
        for (path, owner, on_both) in [
            (bin, "flat", !base_override && !current_override),
            (explicit, "real", base_override && current_override),
        ] {
            let (tier, limit) = if on_both { ("Resolved dangling", "") } else { ("NameOnly", " (module_not_in_tree)") };
            expected.push(cargo_target_caller(path, owner, tier, limit, false));
            if on_both {
                expected.push(cargo_target_relay(path, owner, false));
            }
        }
        assert_cargo_target_rows(&repo, expected);
    }
}

#[test]
fn cargo_target_duplicate_authored_names_are_checked_after_path_inference() {
    let explicit = "tools/app.rs";
    for (kind, dir) in [("bin", "src/bin"), ("example", "examples"), ("test", "tests"), ("bench", "benches")] {
        let flat = format!("{dir}/probe.rs");
        let nest = format!("{dir}/probe/main.rs");
        let repo = package(&[("src/lib.rs", TARGET_PICK), (explicit, TARGET_REAL)]);
        repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
        let declared = format!("{CARGO}\n[[{kind}]]\nname = \"probe\"\npath = \"{explicit}\"\n\n[[{kind}]]\nname = \"probe\"\n");
        let ambiguous = " (ambiguous_module_route)";
        let explicit_limited = cargo_target_caller(explicit, "real", "NameOnly", ambiguous, false);
        let explicit_resolved = || vec![
            cargo_target_caller(explicit, "real", "Resolved", "", false), cargo_target_relay(explicit, "real", false),
        ];
        let uninferable = || if kind == "bin" { vec![explicit_limited.clone()] } else { explicit_resolved() };
        repo.write("Cargo.toml", &declared);
        assert_cargo_target_rows(&repo, uninferable());
        repo.write(&flat, TARGET_FLAT);
        let flat_limited = cargo_target_caller(&flat, "flat", "NameOnly", ambiguous, false);
        assert_cargo_target_rows(&repo, vec![explicit_limited.clone(), flat_limited.clone()]);
        repo.write(&nest, TARGET_NEST);
        let nest_limited = cargo_target_caller(&nest, "nest", "NameOnly", ambiguous, false);
        let mut expected = uninferable();
        expected.extend([flat_limited.clone(), nest_limited]);
        assert_cargo_target_rows(&repo, expected);

        repo.remove(&nest);
        repo.write("Cargo.toml", format!("{declared}path = \"{flat}\"\n"));
        assert_cargo_target_rows(&repo, vec![explicit_limited, flat_limited]);
    }
}

#[test]
fn cargo_target_legacy_path_fallbacks_remain_selected() {
    let extern_use = format!("extern crate demo;\n{TARGET_FLAT}");
    let old = CARGO.replace("2021", "2015");
    let legacy = format!("{old}\nautobins = false\n\n[lib]\nname = \"demo\"\n\n[[bin]]\nname = \"probe\"\n\n[[bench]]\nname = \"bench\"\n");
    let bench_call = format!("extern crate demo;\n{TARGET_NEST}");
    let repo = Repo::committed(&[
        ("Cargo.toml", &legacy), ("src/demo.rs", TARGET_PICK), ("src/main.rs", &extern_use), ("src/bench.rs", &bench_call),
    ]);
    repo.edit("src/demo.rs", "{ 8 }", "{ 9 }");
    assert_cargo_target_rows(&repo, vec![
        cargo_target_caller("src/main.rs", "flat", "Resolved", "", true), cargo_target_relay("src/main.rs", "flat", true),
        cargo_target_caller("src/bench.rs", "nest", "Resolved", "", true), cargo_target_relay("src/bench.rs", "nest", true),
    ]);

    let repo = Repo::committed(&[
        ("Cargo.toml", &format!("{old}\n[[bin]]\nname = \"app\"\n")),
        ("src/app.rs", "pub mod old;\npub fn run() { old::pick(); }\nfn main() {}"),
        ("src/old.rs", "pub fn pick() { let _ = 8; }"),
    ]);
    repo.edit("src/old.rs", "8", "9");
    assert_eq!(dependents(&run(repo.path()), "pick"), ["Resolved src/app.rs#run — Call old::pick@2:21"]);
}

#[test]
fn cargo_target_competing_unreadable_source_still_counts_for_inference() {
    let flat = "src/bin/probe.rs";
    let nested = "src/bin/probe/main.rs";
    let repo = package(&[
        ("src/lib.rs", "pub fn library() {}"), (flat, "pub fn pick() { let _ = 8; }\npub fn run() { crate::pick(); }\nfn main() {}"),
        (nested, "fn main() {}"),
    ]);
    repo.edit(flat, "8", "9");
    assert_eq!(dependents(&run(repo.path()), "pick"), [
        "NameOnly src/bin/probe.rs#run — Call crate::pick@2:23 (ambiguous_module_route)",
    ]);
    repo.unreadable(nested);
    let report = run(repo.path());
    assert_eq!(inaccessible(&report), [nested]);
    assert_eq!(dependents(&report, "pick"), [
        "NameOnly src/bin/probe.rs#run — Call crate::pick@2:23 (ambiguous_module_route)",
    ]);
    repo.remove(nested);
    assert_eq!(dependents(&run(repo.path()), "pick"), ["Established src/bin/probe.rs#run — Call crate::pick@2:23"]);
}

#[test]
fn cargo_target_suppressed_impl_and_macro_facts_cannot_limit_other_crates() {
    let manifest = format!("{CARGO}\n[[bin]]\nname = \"probe\"\npath = \"tools/app.rs\"\n");
    let repo = Repo::committed(&[
        ("Cargo.toml", &manifest),
        ("src/lib.rs", "pub mod user;\npub struct Value;\nimpl Value { pub fn pick(&self) {} }\npub fn gone() {}\n"),
        ("src/user.rs", "pub fn run(v: crate::Value) { v.pick(); }\npub fn old_macro() { gone!(); }"),
        ("tools/app.rs", "fn main() {}"),
        ("src/bin/probe.rs", "impl core::ops::Deref for Unknown { type Target = Unknown; fn deref(&self) -> &Self { self } }\nmacro_rules! gone { () => {} }\nfn main() {}"),
    ]);
    repo.write("src/lib.rs", "pub mod user;\npub struct Value;\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Value::pick"), ["Resolved dangling src/user.rs#run — Call v.pick@1:33"]);
    assert!(dependents(&report, "gone").is_empty());
    repo.write("Cargo.toml", CARGO);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Value::pick"), ["NameOnly src/user.rs#run — Call v.pick@1:33 (unsupported_form)"]);
    assert_eq!(dependents(&report, "gone"), ["NameOnly src/user.rs#old_macro — Usage gone@2:22 (unsupported_form)"]);

    repo.write("src/bin/probe.rs", r#"struct Binary;
type Alias = Binary;
impl core::ops::Deref for Alias { type Target = (); fn deref(&self) -> &() { &() } }
macro_rules! gone { () => {} }
fn main() {}"#);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Value::pick"), ["Resolved dangling src/user.rs#run — Call v.pick@1:33"]);
    assert_eq!(dependents(&report, "gone"), ["NameOnly src/user.rs#old_macro — Usage gone@2:22 (unsupported_form)"]);
}

fn cargo_build_repo(setting: &str) -> Repo {
    Repo::committed(&[
        ("Cargo.toml", &format!("{CARGO}{setting}")),
        ("src/lib.rs", "pub fn library() {}"),
        ("build.rs", "mod old;\nfn main() { old::old_pick(); }"),
        ("old.rs", "pub fn old_pick() { let _ = 8; }\npub fn retained() {}\n"),
        ("tools/build.rs", "mod new;\nfn main() { new::new_pick(); }"),
        ("tools/new.rs", "pub fn new_pick() { let _ = 8; }\npub fn retained() {}\n"),
    ])
}

#[test]
fn cargo_build_selection_controls_live_and_pinned_module_placement() {
    cargo_build_selection_placement(&[
        ("", ""), ("build = true\n", "build = true\n"), ("build = false\n", "build = false\n"),
        ("build = \"./tools/build.rs\"\n", "build = \"./tools/build.rs\"\n"),
    ]);
}

#[test]
fn cargo_build_selection_changed_since_the_base_controls_live_and_pinned_module_placement() {
    cargo_build_selection_placement(&[
        ("", "build = false\n"), ("build = false\n", ""), ("", "build = \"tools/build.rs\"\n"),
        ("build = \"tools/build.rs\"\n", ""),
    ]);
}

/// Each `(base, current)` pair is the `package.build` line of the pinned and
/// the live manifest.
fn cargo_build_selection_placement(settings: &[(&str, &str)]) {
    for &(base, current) in settings {
        let repo = cargo_build_repo(base);
        repo.write("Cargo.toml", format!("{CARGO}{current}"));
        for removed in [false, true] {
            for file in ["old.rs", "tools/new.rs"] {
                let source = if removed {
                    "pub fn retained() {}\n".into()
                } else {
                    repo.read(file).replace("8", "9")
                };
                repo.write(file, source);
            }
            let report = run(repo.path());
            for (kind, file) in [("old", "build.rs"), ("new", "tools/build.rs")] {
                let selected = |setting| match setting {
                    "" | "build = true\n" => kind == "old",
                    "build = false\n" => false,
                    _ => kind == "new",
                };
                let (tier, limit) = if selected(current) && (!removed || selected(base)) {
                    (if removed { "Resolved dangling" } else { "Resolved" }, "")
                } else {
                    ("NameOnly", " (module_not_in_tree)")
                };
                let pick = format!("{kind}_pick");
                assert_eq!(dependents(&report, &pick), [
                    format!("{tier} {file}#main — Call {kind}::{pick}@2:18{limit}"),
                ], "base={base:?} current={current:?} removed={removed}");
            }
        }
    }
}

#[test]
fn cargo_build_invalid_or_unsupported_pinned_selection_cannot_prove_dangling() {
    for setting in ["build = 1\n", "build = {}\n", "build = \"\"\n", "build = []\n", "build = [\"tools/build.rs\"]\n"] {
        let repo = cargo_build_repo(setting);
        repo.write("Cargo.toml", CARGO);
        repo.write("old.rs", "pub fn retained() {}\n");
        let report = run(repo.path());
        assert_eq!(dependents(&report, "old_pick"), [
            "NameOnly build.rs#main — Call old::old_pick@2:18 (unsupported_config)",
        ]);
        let [limit] = &report.coverage.config_limits[..] else { panic!("{report:?}") };
        assert_eq!(portable_relative(&limit.path, &report.root), "Cargo.toml");
        assert_eq!(limit.pointer, "/package/build");
        assert_eq!(limit.location.unwrap().line, 5);
    }
}

#[test]
fn cargo_target_unmodeled_authored_routes_preserve_replacement_uncertainty() {
    let manifest = format!("{CARGO}\n[features]\nalt = []\n\n[[bin]]\nname = \"probe\"\npath = \"tools/app.rs\"\n");
    let conditional = "#[cfg_attr(feature = \"alt\", path = \"bin/probe.rs\")] mod variants;\n";
    let root = "pub mod user;\npub struct Value;\n";
    let repo = Repo::committed(&[
        ("Cargo.toml", &manifest),
        ("src/lib.rs", &format!("{conditional}{root}impl Value {{ pub fn pick(&self) {{}} }}\n")),
        ("src/user.rs", "pub fn run(v: crate::Value) { v.pick(); }"),
        ("src/variants.rs", ""),
        ("tools/app.rs", "fn main() {}"),
        ("src/bin/probe.rs", r#"pub struct Replacement;
impl Replacement { pub fn pick(&self) {} }
impl core::ops::Deref for crate::Value {
    type Target = Replacement;
    fn deref(&self) -> &Replacement { &Replacement }
}
"#),
    ]);
    for route in [conditional, "include!(\"bin/probe.rs\");\n"] {
        repo.write("src/lib.rs", format!("{route}{root}"));
        let report = run(repo.path());
        assert_eq!(removed_dependents(&report, "pick"), [
            "NameOnly src/user.rs#run — Call v.pick@1:33 (multiple_member_candidates)",
        ]);
    }
    repo.write("src/lib.rs", format!("mod variants;\n{root}"));
    let report = run(repo.path());
    assert_eq!(removed_dependents(&report, "pick"), ["Resolved dangling src/user.rs#run — Call v.pick@1:33"]);
}

#[test]
fn cargo_target_ignored_competitors_count_without_becoming_sources_in_either_snapshot() {
    let flat = "src/bin/probe.rs";
    let nested = "src/bin/probe/main.rs";
    let ignored = format!("{nested}\n");
    let expected_limited = || cargo_target_caller(flat, "flat", "NameOnly", " (ambiguous_module_route)", false);
    let expected_relay = || cargo_target_relay(flat, "flat", false);

    let repo = package(&[(".gitignore", &ignored), ("src/lib.rs", TARGET_PICK), (flat, TARGET_FLAT)]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    assert_cargo_target_rows(&repo, vec![cargo_target_caller(flat, "flat", "Resolved", "", false), expected_relay()]);
    repo.write(nested, TARGET_NEST);
    assert_cargo_target_rows(&repo, vec![expected_limited()]);
    repo.write("src/lib.rs", "pub fn retained() {}\n");
    assert_cargo_target_rows(&repo, vec![expected_limited()]);
    repo.remove(nested);
    assert_cargo_target_rows(&repo, vec![cargo_target_caller(flat, "flat", "Resolved dangling", "", false), expected_relay()]);

    let repo = package(&[("src/lib.rs", TARGET_PICK), (flat, TARGET_FLAT), (nested, TARGET_NEST)]);
    repo.write(".gitignore", &ignored);
    repo.recommit();
    repo.remove(nested);
    repo.write("src/lib.rs", "pub fn retained() {}\n");
    assert_cargo_target_rows(&repo, vec![expected_limited()]);
}

const SHARED_MODULE_ORDERS: [&str; 2] = [
    "pub mod right;\npub mod left;\n",
    "pub mod left;\npub mod right;\n",
];
const LEFT_MOUNT: &str = "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 8 }\n";
const RIGHT_MOUNT: &str = "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u8 { 9 }\n";

fn two_parent_module(root: &str, shared: &str, extra: &[(&str, &str)]) -> Repo {
    let mut files = vec![
        ("src/lib.rs", root),
        ("src/left.rs", LEFT_MOUNT),
        ("src/right.rs", RIGHT_MOUNT),
        ("src/shared.rs", shared),
    ];
    files.extend_from_slice(extra);
    package(&files)
}

fn shared_module_depth(repo: &Repo) -> tree_hugger::BlastRadiusReport {
    tree_hugger::blast_radius(request(repo.path(), 2)).unwrap()
}

#[test]
fn shared_module_relative_calls_are_limited_for_only_the_competing_targets() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "pub fn run() -> u8 { super::pick() }\npub fn relay() -> u8 { run() }\n",
        &[("src/unrelated.rs", "pub fn pick() -> u8 { 7 }\n")],
    );
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{root}pub mod unrelated;\n"));
        for (file, old) in [("left", "8"), ("right", "9"), ("unrelated", "7")] {
            let file_path = format!("src/{file}.rs");
            repo.edit(&file_path, &format!("{{ {old} }}"), "{ 10 }");
            let rows = dependents(&shared_module_depth(&repo), "pick");
            if file == "unrelated" {
                assert!(rows.is_empty(), "{root} {rows:?}");
            } else {
                assert_eq!(rows, [
                    "NameOnly src/shared.rs#run — Call super::pick@1:29 (ambiguous_module_route)",
                ], "{root} {file}");
            }
            repo.edit(&file_path, "{ 10 }", &format!("{{ {old} }}"));
        }
    }
}

#[test]
fn shared_module_named_imports_and_globs_are_limited() {
    let repo = two_parent_module(SHARED_MODULE_ORDERS[0], "", &[]);
    repo.edit("src/left.rs", "{ 8 }", "{ 10 }");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", root);
        for import in ["use super::pick;", "use super::*;"] {
            repo.write("src/shared.rs", format!("{import}\npub fn run() -> u8 {{ pick() }}\npub fn relay() -> u8 {{ run() }}\n"));
            assert_eq!(dependents(&shared_module_depth(&repo), "pick"), [
                "NameOnly src/shared.rs#run — Call pick@2:22 (ambiguous_module_route)",
            ], "{root} {import}");
        }
    }
}

#[test]
fn shared_module_reexport_alias_continues_to_require_proof() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "pub fn run() -> u8 { super::alias() }\npub fn relay() -> u8 { run() }\n",
        &[],
    );
    repo.write("src/left.rs", format!("{}pub use pick as alias;\n", LEFT_MOUNT.replace("{ 8 }", "{ 10 }")));
    repo.write("src/right.rs", format!("{RIGHT_MOUNT}pub use pick as alias;\n"));
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", root);
        assert!(dependents(&shared_module_depth(&repo), "pick").is_empty(), "{root}");
    }
    repo.write("src/lib.rs", "pub mod left;\n");
    let rows = dependents(&shared_module_depth(&repo), "pick");
    assert!(rows.iter().any(|row| row == "Resolved src/shared.rs#run — Call super::alias@1:29"), "{rows:?}");
    assert!(rows.iter().any(|row| row == "Resolved @2 src/shared.rs#relay — Call run@2:24"), "{rows:?}");
}

#[test]
fn shared_module_macro_argument_keeps_its_written_usage() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "macro_rules! pass { ($value:expr) => { $value }; }\npub fn run() -> u8 { pass!(super::pick()) }\npub fn relay() -> u8 { run() }\n",
        &[],
    );
    repo.edit("src/left.rs", "{ 8 }", "{ 10 }");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", root);
        assert_eq!(dependents(&shared_module_depth(&repo), "pick"), [
            "NameOnly src/shared.rs#run — Usage super::pick@2:35 (ambiguous_module_route)",
        ], "{root}");
    }
}

#[test]
fn shared_module_anchored_paths_and_one_mount_resolve() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "pub fn run() -> u8 { crate::left::pick() }\npub fn relay() -> u8 { run() }\n",
        &[],
    );
    repo.edit("src/left.rs", "{ 8 }", "{ 10 }");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", root);
        assert_eq!(dependents(&shared_module_depth(&repo), "pick"), [
            "Resolved src/shared.rs#run — Call crate::left::pick@1:35",
            "Resolved @2 src/shared.rs#relay — Call run@2:24",
        ], "{root}");
    }
    repo.write("src/lib.rs", "pub mod left;\n");
    repo.edit("src/shared.rs", "crate::left::pick", "super::pick");
    assert_eq!(dependents(&shared_module_depth(&repo), "pick"), [
        "Resolved src/shared.rs#run — Call super::pick@1:29",
        "Resolved @2 src/shared.rs#relay — Call run@2:24",
    ]);
}

#[test]
fn shared_module_cross_crate_relative_calls_stay_limited() {
    let manifest = "[package]\nname = \"demo\"\nedition = \"2021\"\nbuild = \"src/build.rs\"\n";
    let declaration = "#[path = \"shared.rs\"] pub mod child;\n";
    let left = format!("{declaration}pub fn pick() -> u8 {{ 8 }}\n");
    let right = format!("{declaration}pub fn pick() -> u8 {{ 9 }}\nfn main() {{}}\n");
    let repo = Repo::committed(&[
        ("Cargo.toml", manifest),
        ("src/lib.rs", &left),
        ("src/build.rs", &right),
        ("src/shared.rs", "pub fn run() -> u8 { super::pick() }\npub fn relay() -> u8 { run() }\n"),
    ]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 10 }");
    assert_eq!(dependents(&shared_module_depth(&repo), "pick"), [
        "NameOnly src/shared.rs#run — Call super::pick@1:29 (ambiguous_module_route)",
    ]);
}

#[test]
fn shared_module_both_explicit_paths_resolve_to_the_authored_declaration() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "pub fn run() -> u8 { super::pick() }\n",
        &[("src/entry.rs", "pub fn a() -> u8 { crate::left::child::run() }\npub fn b() -> u8 { crate::right::child::run() }\n")],
    );
    repo.edit("src/shared.rs", "super::pick()", "super::pick() + 1");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{root}pub mod entry;\n"));
        assert_eq!(dependents(&shared_module_depth(&repo), "run"), [
            "Resolved src/entry.rs#a — Call crate::left::child::run@1:40",
            "Resolved src/entry.rs#b — Call crate::right::child::run@2:41",
        ], "{root}");
    }
}

#[test]
fn shared_module_pinned_ambiguity_never_proves_a_dangling_call() {
    for root in SHARED_MODULE_ORDERS {
        let repo = two_parent_module(root, "pub fn run() -> u8 { super::pick() }\npub fn relay() -> u8 { run() }\n", &[]);
        repo.write("src/lib.rs", root.replace("pub mod left;", "#[cfg(any())] pub mod left;"));
        repo.write("src/left.rs", "#[path = \"shared.rs\"] pub mod child;\n");
        assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick"), [
            "NameOnly src/shared.rs#run — Call super::pick@1:29 (ambiguous_module_route)",
        ], "{root}");
    }
}

#[test]
fn shared_module_impl_members_are_indexed_for_both_parent_types() {
    let mount = "#[path = \"shared.rs\"] pub mod child;\npub struct Value;\n";
    let entry = "pub fn left(v: &crate::left::Value) -> u8 { v.app_member() }\n\
                 pub fn right(v: &crate::right::Value) -> u8 { v.app_member() }\n\
                 pub fn left_qualified(v: &crate::left::Value) -> u8 { crate::left::Value::app_member(v) }\n\
                 pub fn right_qualified(v: &crate::right::Value) -> u8 { crate::right::Value::app_member(v) }\n";
    let root = format!("{}pub mod entry;\n", SHARED_MODULE_ORDERS[0]);
    let repo = package(&[
        ("src/lib.rs", &root),
        ("src/left.rs", mount),
        ("src/right.rs", mount),
        ("src/shared.rs", "impl super::Value { pub fn app_member(&self) -> u8 { 8 } }\n"),
        ("src/entry.rs", entry),
    ]);
    repo.edit("src/shared.rs", "{ 8 }", "{ 10 }");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{root}pub mod entry;\n"));
        assert_eq!(dependents(&shared_module_depth(&repo), "app_member"), [
            "Resolved src/entry.rs#left — Call v.app_member@1:47",
            "Resolved src/entry.rs#right — Call v.app_member@2:49",
            "Resolved src/entry.rs#left_qualified — Call crate::left::Value::app_member@3:75",
            "Resolved src/entry.rs#right_qualified — Call crate::right::Value::app_member@4:78",
        ], "{root}");
    }
}

#[test]
fn shared_module_typed_uses_and_impl_roles_are_limited_without_losing_local_proof() {
    let left = r#"#[path = "shared.rs"] pub mod child;
pub struct Value { pub pick_field: u8 }
impl Value { pub fn pick_method(&self) -> u8 { self.pick_field as u8 } }
pub trait Shape {}
"#;
    let right = left.replace("self.pick_field as u8", "self.pick_field");
    let shared = "pub fn field(input: &super::Value) -> u16 { input.pick_field as u16 }\n\
                  pub fn method(input: &super::Value) -> u8 { input.pick_method() }\n\
                  pub fn relay(input: &super::Value) -> u16 { field(input) + method(input) as u16 }\n\
                  pub struct Child;\nimpl super::Shape for Child {}\n";
    let repo = package(&[
        ("src/lib.rs", SHARED_MODULE_ORDERS[0]),
        ("src/left.rs", left),
        ("src/right.rs", &right),
        ("src/shared.rs", shared),
    ]);
    repo.edit("src/left.rs", "pick_field: u8", "pick_field: u16");
    repo.edit("src/left.rs", "self.pick_field as u8", "self.pick_field as u8 + 1");
    repo.edit("src/left.rs", "trait Shape {}", "trait Shape: Sized {}");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", root);
        let report = shared_module_depth(&repo);
        assert_eq!(dependents(&report, "pick_field"), [
            "Established src/left.rs#Value::pick_method — Usage self.pick_field@3:53",
            "NameOnly src/shared.rs#field — Usage input.pick_field@1:51 (ambiguous_module_route)",
        ], "{root}");
        assert_eq!(dependents(&report, "pick_method"), [
            "NameOnly src/shared.rs#method — Call input.pick_method@2:51 (ambiguous_module_route)",
        ], "{root}");
        assert_eq!(dependents(&report, "Shape"), [
            "NameOnly src/shared.rs#Child — Implements super::Shape@5:13 (ambiguous_module_route)",
        ], "{root}");
        let field = symbol(&report, "pick_field").dependents.as_ref().unwrap();
        assert!(field.dependents.iter().all(|row|
            row.evidence[0].field_access == Some(tree_hugger::FieldAccess::Read)
        ));
    }
}

#[test]
fn shared_module_surviving_deref_rules_out_dangling_members() {
    let mount = r#"#[path = "shared.rs"] pub mod child;
pub struct Value;
"#;
    let right = format!("{}impl Value {{ pub fn pick_method(&self) -> u8 {{ 8 }} }}\n",
        mount.replace("Value;", "Value { pub pick_field: u8 }"));
    let shared = r#"impl core::ops::Deref for super::Value {
    type Target = crate::Target;
    fn deref(&self) -> &Self::Target { &crate::Target { pick_field: 5 } }
}
"#;
    let entry = "pub fn run(v: &crate::right::Value) -> u8 { v.pick_method() }\n\
                 pub fn relay(v: &crate::right::Value) -> u8 { run(v) }\n\
                 pub fn read(v: &crate::right::Value) -> u8 { v.pick_field }\n";
    for root in SHARED_MODULE_ORDERS {
        let root = format!("{root}pub mod entry;\npub struct Target {{ pub pick_field: u8 }}\nimpl Target {{ pub fn pick_method(&self) -> u8 {{ 3 }} }}\n");
        let repo = package(&[
            ("src/lib.rs", &root),
            ("src/left.rs", mount),
            ("src/right.rs", &right),
            ("src/shared.rs", shared),
            ("src/entry.rs", entry),
        ]);
        repo.write("src/right.rs", mount);
        let report = shared_module_depth(&repo);
        assert_eq!(removed_dependents(&report, "pick_method"), [
            "NameOnly src/entry.rs#run — Call v.pick_method@1:47 (unsupported_form)",
        ], "{root}");
        assert_eq!(removed_dependents(&report, "pick_field"), [
            "NameOnly src/entry.rs#read — Usage v.pick_field@3:48 (unsupported_form)",
        ], "{root}");
    }
}

#[test]
fn shared_module_external_cycles_limit_the_repeated_branch() {
    let repo = package(&[
        ("src/lib.rs", "pub mod host;\npub mod entry;\npub fn pick() -> u8 { 8 }\n"),
        ("src/host.rs", "#[path = \"shared.rs\"] pub mod child;\n"),
        ("src/shared.rs", "#[path = \"host.rs\"] pub mod again;\npub fn run() -> u8 { crate::pick() }\n"),
        ("src/entry.rs", "pub fn direct() -> u8 { crate::pick() }\npub fn cycle() -> u8 { crate::host::child::again::child::run() }\n"),
    ]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 10 }");
    repo.edit("src/shared.rs", "crate::pick()", "crate::pick() + 1");
    let report = shared_module_depth(&repo);
    assert_eq!(dependents(&report, "pick"), [
        "Resolved src/entry.rs#direct — Call crate::pick@1:32",
        "NameOnly src/shared.rs#run — Call crate::pick@2:29 (ambiguous_module_route)",
    ]);
    assert_eq!(dependents(&report, "run"), [
        "NameOnly src/entry.rs#cycle — Call crate::host::child::again::child::run@2:58 (ambiguous_module_route)",
    ]);
}

#[test]
fn shared_module_cycle_keeps_unmodeled_trait_defaults_in_play() {
    let cycle = "#[path = \"host.rs\"] pub mod again;\n";
    let shared = format!(
        "{cycle}pub struct Value;\nimpl Value {{ pub fn pick(&self) -> u8 {{ 8 }} }}\n"
    );
    let repo = package(&[
        ("src/lib.rs", "pub mod host;\npub mod entry;\npub struct Value;\npub trait Shape { fn pick(&self) -> u8 { 4 } }\n"),
        ("src/host.rs", "#[path = \"shared.rs\"] pub mod shared;\nimpl crate::Shape for super::Value {}\n"),
        ("src/shared.rs", &shared),
        ("src/entry.rs", "use crate::{host::shared::Value, Shape};\n\
            pub fn dot(v: &Value) -> u8 { v.pick() }\n\
            pub fn qualified(v: &Value) -> u8 { Value::pick(v) }\n\
            pub fn relay(v: &Value) -> u8 { dot(v) + qualified(v) }\n"),
        ("src/main.rs", "use demo::{host::shared::Value, Shape};\n\
            pub fn cross(v: &Value) -> u8 { v.pick() }\n\
            fn main() {}\n"),
    ]);
    repo.edit("src/shared.rs", "impl Value { pub fn pick(&self) -> u8 { 8 } }\n", "");

    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick"), [
        "NameOnly src/entry.rs#dot — Call v.pick@2:33 (ambiguous_module_route)",
        "NameOnly src/entry.rs#qualified — Call Value::pick@3:44 (ambiguous_module_route)",
        "NameOnly src/main.rs#cross — Call v.pick@2:35 (ambiguous_module_route)",
    ]);

    repo.edit("src/shared.rs", cycle, "");
    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick"), [
        "Resolved dangling src/entry.rs#dot — Call v.pick@2:33",
        "Resolved dangling src/entry.rs#qualified — Call Value::pick@3:44",
        "Resolved dangling src/main.rs#cross — Call v.pick@2:35",
        "Resolved @2 src/entry.rs#relay — Call dot@4:33, Call qualified@4:42",
    ]);
}

#[test]
fn shared_module_cycle_keeps_authored_deref_as_a_field_alternative() {
    let cycle = "#[path = \"host.rs\"] pub mod again;\n";
    let shared = format!("{cycle}pub struct Value {{ pub pick_field: u8 }}\n");
    let repo = package(&[
        ("src/lib.rs", "pub mod host;\npub mod entry;\npub struct Value;\npub struct Target { pub pick_field: u8 }\n\
            pub static TARGET: Target = Target { pick_field: 0 };\n"),
        ("src/host.rs", "#[path = \"shared.rs\"] pub mod shared;\n\
            impl core::ops::Deref for super::Value {\n\
                type Target = crate::Target;\n\
                fn deref(&self) -> &Self::Target { &crate::TARGET }\n\
            }\n"),
        ("src/shared.rs", &shared),
        ("src/entry.rs", "use crate::host::shared::Value;\n\
            pub fn read(v: &Value) -> u8 { v.pick_field }\n"),
    ]);
    repo.edit("src/shared.rs", "pub pick_field: u8", "");

    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick_field"), [
        "NameOnly src/entry.rs#read — Usage v.pick_field@2:34 (unsupported_form)",
    ]);

    repo.edit("src/shared.rs", cycle, "");
    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick_field"), [
        "Resolved dangling src/entry.rs#read — Usage v.pick_field@2:34",
    ]);
}

#[test]
fn shared_module_cut_paths_keep_unmodeled_trait_defaults_in_play() {
    let repo = package(&[
        ("src/lib.rs", "pub mod branch;\npub mod entry;\npub struct Value;\n\
            pub trait Shape { fn pick(&self) -> u8 { 4 } }\n\
            impl Value { pub fn pick(&self) -> u8 { 8 } }\n"),
        ("src/branch.rs", "impl crate::Shape for crate::Value {}\n"),
        ("src/branch/mod.rs", "pub struct Other;\n"),
        ("src/entry.rs", "use crate::{Shape, Value};\n\
            pub fn dot(v: &Value) -> u8 { v.pick() }\n\
            pub fn qualified(v: &Value) -> u8 { Value::pick(v) }\n"),
    ]);
    repo.edit("src/lib.rs", "impl Value { pub fn pick(&self) -> u8 { 8 } }\n", "");
    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick"), [
        "NameOnly src/entry.rs#dot — Call v.pick@2:33 (ambiguous_module_route)",
        "NameOnly src/entry.rs#qualified — Call Value::pick@3:44 (ambiguous_module_route)",
    ]);

    repo.remove("src/branch.rs");
    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick"), [
        "Resolved dangling src/entry.rs#dot — Call v.pick@2:33",
        "Resolved dangling src/entry.rs#qualified — Call Value::pick@3:44",
    ]);
}

#[test]
fn shared_module_nested_routes_and_distinct_type_identities_are_preserved() {
    let shared = "pub mod nested;\npub mod inline { pub fn scoped() -> u8 { super::super::pick() } pub struct Value; }\n";
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        shared,
        &[
            ("src/nested.rs", "pub fn external() -> u8 { super::super::pick() }\n"),
            ("src/entry.rs", "use crate::left::child::*;\nuse crate::right::child::*;\npub fn mixed() { let _ = inline::Value; }\n"),
        ],
    );
    repo.edit("src/left.rs", "{ 8 }", "{ 10 }");
    repo.edit("src/shared.rs", "pub struct Value;", "pub struct Value { pub new: u8 }");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{root}pub mod entry;\n"));
        let report = shared_module_depth(&repo);
        assert_eq!(dependents(&report, "pick"), [
            "NameOnly src/nested.rs#external — Call super::super::pick@1:41 (ambiguous_module_route)",
            "NameOnly src/shared.rs#inline::scoped — Call super::super::pick@2:56 (ambiguous_module_route)",
        ], "{root}");
        assert_eq!(dependents(&report, "Value"), [
            "NameOnly src/entry.rs#mixed — Usage inline::Value@3:34 (ambiguous_binding)",
        ], "{root}");
    }
}

#[test]
fn shared_module_mixed_definite_bindings_exclude_unrelated_targets() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "pub fn run() -> u8 { super::pick() }\npub fn relay() -> u8 { run() }\n",
        &[("src/unrelated.rs", "pub fn pick() -> u8 { 7 }\n")],
    );
    repo.write("src/left.rs", "#[path = \"shared.rs\"] pub mod child;\n");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{}pub mod unrelated;\n", root.replace("pub mod left;", "#[cfg(any())] pub mod left;")));
        repo.edit("src/unrelated.rs", "{ 7 }", "{ 10 }");
        let report = shared_module_depth(&repo);
        let unrelated = report.entries.iter().find_map(|entry| match entry {
            BlastEntry::Symbol(symbol) if symbol.change.kind == ChangeKind::Modified && symbol.change.name == "pick" => Some(symbol),
            _ => None,
        }).expect("the unrelated pick changed");
        assert!(unrelated.dependents.as_ref().unwrap().dependents.is_empty(), "{root}");
        assert_eq!(removed_dependents(&report, "pick"), [
            "NameOnly src/shared.rs#run — Call super::pick@1:29 (ambiguous_module_route)",
        ], "{root}");
        repo.edit("src/unrelated.rs", "{ 10 }", "{ 7 }");
    }
}

#[test]
fn shared_module_agreement_checks_every_forwarding_route() {
    let head = "pub mod right;\npub mod left;\npub fn pick() -> u8 { 8 }\n";
    let mount = "#[path = \"shared.rs\"] pub mod child;\npub use crate::pick;\n";
    let repo = package(&[
        ("src/lib.rs", head),
        ("src/left.rs", mount),
        ("src/right.rs", mount),
        ("src/shared.rs", "pub fn run() -> u8 { super::pick() }\n"),
    ]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 10 }");
    let expected = ["Resolved src/shared.rs#run — Call super::pick@1:29"];
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{root}pub fn pick() -> u8 {{ 10 }}\n"));
        let report = run(repo.path());
        assert_eq!(dependents(&report, "pick"), expected);
        assert_eq!(route(&report, "pick", "src/shared.rs", "run"), ["Reexport src/left.rs:2"]);
    }
    repo.write("src/unrelated.rs", "pub fn broken(\n");
    let report = run(repo.path());
    assert_eq!(limited_files(&report), ["src/unrelated.rs"]);
    assert_eq!(dependents(&report, "pick"), expected);

    repo.write("src/right.rs", format!("{mount}pub fn broken(\n"));
    let report = run(repo.path());
    assert_eq!(limited_files(&report), ["src/right.rs", "src/unrelated.rs"]);
    assert_eq!(dependents(&report, "pick"), [
        "NameOnly src/shared.rs#run — Call super::pick@1:29 (incomplete_sources)",
    ]);
}

#[test]
fn shared_module_enum_variant_globs_do_not_collapse_distinct_mounts() {
    let repo = two_parent_module(
        SHARED_MODULE_ORDERS[0],
        "pub enum Value { Pick = 8 }\n",
        &[("src/entry.rs", "use crate::left::child::Value::*;\nuse crate::right::child::Value::*;\n\
            pub fn left() -> impl Sized { crate::left::child::Value::Pick }\n\
            pub fn right() -> impl Sized { crate::right::child::Value::Pick }\n\
            pub fn mixed() -> impl Sized { Pick }\n")],
    );
    repo.edit("src/shared.rs", "= 8", "= 10");
    for root in SHARED_MODULE_ORDERS {
        repo.write("src/lib.rs", format!("{root}pub mod entry;\n"));
        assert_eq!(dependents(&run(repo.path()), "Pick"), [
            "Resolved src/entry.rs#left — Usage crate::left::child::Value::Pick@3:58",
            "Resolved src/entry.rs#right — Usage crate::right::child::Value::Pick@4:60",
            "NameOnly src/entry.rs#mixed — Usage Pick@5:32 (ambiguous_binding)",
        ], "{root}");
    }
}

#[test]
fn shared_module_expansion_budget_cannot_select_a_partial_graph() {
    let mut files = vec![("src/lib.rs".to_owned(), "pub mod level0;\npub fn pick() -> u8 { 8 }\n".to_owned())];
    for i in 0..13 {
        let next = i + 1;
        files.push((format!("src/level{i}.rs"), format!("#[path = \"level{next}.rs\"] pub mod left;\n#[path = \"level{next}.rs\"] pub mod right;\n")));
    }
    files.push(("src/level13.rs".to_owned(), "pub fn run() -> u8 { crate::pick() }\n".to_owned()));
    let sources: Vec<_> = files.iter().map(|(file, body)| (file.as_str(), body.as_str())).collect();
    let repo = package(&sources);
    repo.edit("src/lib.rs", "{ 8 }", "{ 10 }");
    assert_eq!(dependents(&shared_module_depth(&repo), "pick"), [
        "NameOnly src/level13.rs#run — Call crate::pick@1:29 (ambiguous_module_route)",
    ]);
}

#[test]
fn shared_module_historical_outside_binding_excludes_unrelated_removals() {
    let left = "#[path = \"shared.rs\"] pub mod child;\npub fn pick() -> u32 { 8 }\n";
    let right = left.replace("{ 8 }", "{ 9 }");
    let replacement = "#[path = \"shared.rs\"] pub mod child;\npub use std::process::id as pick;\n";
    for root in SHARED_MODULE_ORDERS {
        let root = format!("{root}pub mod unrelated;\n");
        let repo = package(&[
            ("src/lib.rs", &root),
            ("src/left.rs", left),
            ("src/right.rs", &right),
            ("src/unrelated.rs", "pub fn pick() -> u32 { 7 }\n"),
            ("src/shared.rs", "pub fn run() -> u32 { super::pick() }\n"),
        ]);
        repo.write("src/left.rs", replacement);
        repo.write("src/right.rs", replacement);
        repo.write("src/unrelated.rs", "");
        let report = shared_module_depth(&repo);
        let mut verified = 0;
        for entry in &report.entries {
            let BlastEntry::Symbol(symbol) = entry else { continue };
            if symbol.change.kind != ChangeKind::Removed || symbol.change.name != "pick" {
                continue;
            }
            verified += 1;
            let path = &symbol.change.base.as_ref().unwrap().path;
            let found = &symbol.dependents.as_ref().unwrap().dependents;
            if path.ends_with("unrelated.rs") {
                assert!(found.is_empty(), "{found:?}");
            } else {
                let [row] = found.as_slice() else { panic!("{found:?}") };
                assert!(row.path.ends_with("shared.rs"));
                assert_eq!(row.tier, Tier::NameOnly);
                assert!(!row.dangling);
                assert_eq!(row.distance, 1);
                let [site] = row.evidence.as_slice() else { panic!("{row:?}") };
                assert_eq!(site.written, "super::pick");
                assert_eq!(site.limit, Some(tree_hugger::package::references::ResolutionLimit::OutsideScope));
            }
        }
        assert_eq!(verified, 3);
    }
}

fn inline_path_rows(repo: &Repo, file: &str, name: &str) -> Vec<String> {
    let mut request = request(repo.path(), 2);
    request.selection.inputs.push(file.into());
    dependents(&tree_hugger::blast_radius(request).unwrap(), name)
}

fn assert_inline_path_directory(root: &str, host: &str, selected: &str, stale: &str, written: &str) {
    let repo = package(&[
        ("src/lib.rs", &format!("{root}\npub mod entry;\n")),
        ("src/host.rs", host),
        ("src/entry.rs", &format!("pub fn run() -> u8 {{ {written}() }}\npub fn relay() -> u8 {{ run() }}")),
        (selected, "pub fn pick() -> u8 { 8 }"),
        (stale, "pub fn pick() -> u8 { 7 }"),
    ]);
    repo.edit(selected, "{ 8 }", "{ 9 }");
    repo.edit(stale, "{ 7 }", "{ 10 }");
    let column = 22 + written.len() - "pick".len();
    assert_eq!(inline_path_rows(&repo, selected, "pick"), [
        format!("Resolved src/entry.rs#run — Call {written}@1:{column}"),
        "Resolved @2 src/entry.rs#relay — Call run@2:24".to_string(),
    ]);
    assert_eq!(inline_path_rows(&repo, stale, "pick"), Vec::<String>::new());
}

/// One test per row, so no test builds every row's repository.
macro_rules! path_cases {
    ($group:ident => $assert:ident { $($name:ident($($arg:expr),+ $(,)?);)+ }) => {
        mod $group {
            $(
                #[test]
                fn $name() {
                    super::$assert($($arg),+);
                }
            )+
        }
    };
}

path_cases! {
    inline_path_selects_the_authored_directory_at_each_nesting_level => assert_inline_path_directory {
        in_the_root("#[path = \"wiring\"] pub mod scope { pub mod inner; }", "",
            "src/wiring/inner.rs", "src/scope/inner.rs", "crate::scope::inner::pick");
        in_a_file("pub mod host;", "#[path = \"wiring\"] pub mod scope { pub mod inner; }",
            "src/wiring/inner.rs", "src/host/scope/inner.rs", "crate::host::scope::inner::pick");
        inside_an_inline_module("pub mod host;", "pub mod outer { #[path = \"wiring\"] pub mod scope { pub mod inner; } }",
            "src/host/outer/wiring/inner/mod.rs", "src/host/outer/scope/inner/mod.rs", "crate::host::outer::scope::inner::pick");
        at_two_levels("#[path = \"first\"] pub mod outer { #[path = \"second\"] pub mod scope { pub mod inner; } }", "",
            "src/first/second/inner.rs", "src/first/scope/inner.rs", "crate::outer::scope::inner::pick");
    }
}

#[test]
fn inline_path_anchors_a_child_literal_and_preserves_its_super_position() {
    let selected = "src/wiring/implementation.rs";
    let stale = "src/host/scope/implementation.rs";
    let child = "pub fn pick() -> u8 { 8 }\npub fn back() -> u8 { super::sentinel() }";
    let repo = package(&[
        ("src/lib.rs", "pub mod host;\npub mod entry;"),
        ("src/host.rs", "#[path = \"wiring\"] pub mod scope {\n    #[path = \"implementation.rs\"] pub mod inner;\n    pub fn sentinel() -> u8 { 5 }\n}"),
        ("src/entry.rs", "pub fn run() -> u8 { crate::host::scope::inner::pick() }"),
        (selected, child),
        (stale, child),
    ]);
    repo.edit(selected, "{ 8 }", "{ 9 }");
    repo.edit(stale, "{ 8 }", "{ 7 }");
    repo.edit("src/host.rs", "{ 5 }", "{ 6 }");
    assert_eq!(inline_path_rows(&repo, selected, "pick"), [
        "Resolved src/entry.rs#run — Call crate::host::scope::inner::pick@1:49",
    ]);
    assert_eq!(inline_path_rows(&repo, "src/host.rs", "sentinel"), [
        "Resolved src/wiring/implementation.rs#back — Call super::sentinel@2:30",
        "NameOnly src/host/scope/implementation.rs#back — Call super::sentinel@2:30 (module_not_in_tree)",
    ]);
    assert!(inline_path_rows(&repo, stale, "pick").is_empty());
}

mod inline_path_limits_conditional_children_and_keeps_the_inline_namespace {
    use super::*;

    fn check(outer: &str, inner: &str) {
        let library = format!(
            "{outer}\npub mod scope {{ {inner}\n    pub mod inner;\n    pub mod nested {{ pub mod deep; }}\n    pub fn own() -> u8 {{ 6 }}\n    pub fn inside() -> u8 {{ inner::pick() + nested::deep::item() }}\n}}\npub mod entry;"
        );
        let repo = package(&[
            ("src/lib.rs", &library),
            ("src/entry.rs", "pub fn out() -> u8 { crate::scope::inner::pick() }\n\
                pub fn own() -> u8 { crate::scope::own() }\n\
                pub fn relay() -> u8 { out() }"),
            ("src/wiring/inner.rs", "pub fn pick() -> u8 { 8 }"),
            ("src/scope/inner.rs", "pub fn pick() -> u8 { 7 }"),
            ("src/wiring/nested/deep.rs", "pub fn item() -> u8 { 8 }"),
            ("src/scope/nested/deep.rs", "pub fn item() -> u8 { 7 }"),
        ]);
        for (file, old) in [("src/wiring/inner.rs", "{ 8 }"), ("src/scope/inner.rs", "{ 7 }")] {
            repo.edit(file, old, "{ 9 }");
            assert_eq!(inline_path_rows(&repo, file, "pick"), [
                "NameOnly src/entry.rs#out — Call crate::scope::inner::pick@1:43 (conditional_declaration)",
                "NameOnly src/lib.rs#scope::inside — Call inner::pick@6:36 (conditional_declaration)",
            ], "{outer} {inner} {file}");
        }
        for (file, old) in [("src/wiring/nested/deep.rs", "{ 8 }"), ("src/scope/nested/deep.rs", "{ 7 }")] {
            repo.edit(file, old, "{ 9 }");
            assert_eq!(inline_path_rows(&repo, file, "item"), [
                "NameOnly src/lib.rs#scope::inside — Call nested::deep::item@6:59 (conditional_declaration)",
            ], "{outer} {inner} {file}");
        }
        repo.edit("src/lib.rs", "{ 6 }", "{ 10 }");
        assert_eq!(inline_path_rows(&repo, "src/lib.rs", "own"), [
            "Resolved src/entry.rs#own — Call crate::scope::own@2:36",
        ], "{outer} {inner}");
    }

    macro_rules! cases {
        ($($name:ident => ($outer:literal, $inner:literal)),+ $(,)?) => {
            $(
                #[test]
                fn $name() {
                    check($outer, $inner);
                }
            )+
        };
    }

    cases! {
        outer_attribute => ("#[cfg_attr(feature = \"alt\", path = \"wiring\")]", ""),
        inner_attribute => ("", "#![cfg_attr(feature = \"alt\", path = \"wiring\")]"),
        nested_attribute => ("#[cfg_attr(feature = \"alt\", cfg_attr(unix, path = \"wiring\"))]", ""),
        literal_fallback => ("#[cfg_attr(feature = \"alt\", path = \"wiring\")] #[path = \"scope\"]", ""),
        unsupported_path => ("#[path = concat!(\"wir\", \"ing\")]", ""),
    }
}

#[test]
fn inline_path_and_external_controls_distinguish_fixed_and_conditional_routes() {
    let repo = package(&[
        ("src/lib.rs", "pub mod scope { pub mod inner; }\npub mod entry;"),
        ("src/scope/inner.rs", "pub fn pick() -> u8 { 7 }"),
        ("src/wiring/inner.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/inner.rs", "pub fn pick() -> u8 { 6 }"),
        ("src/entry.rs", "pub fn run() -> u8 { crate::scope::inner::pick() }"),
    ]);
    let resolved = "Resolved src/entry.rs#run — Call crate::scope::inner::pick@1:43";
    for (path, old) in [("src/scope/inner.rs", "{ 7 }"), ("src/wiring/inner.rs", "{ 8 }"), ("src/inner.rs", "{ 6 }")] {
        repo.edit(path, old, "{ 9 }");
    }
    assert_eq!(inline_path_rows(&repo, "src/scope/inner.rs", "pick"), [resolved]);
    assert!(inline_path_rows(&repo, "src/wiring/inner.rs", "pick").is_empty());

    repo.write("src/lib.rs", "#[path = \"wiring/inner.rs\"] pub mod inner;\npub mod entry;");
    repo.write("src/entry.rs", "pub fn run() -> u8 { crate::inner::pick() }");
    assert_eq!(inline_path_rows(&repo, "src/wiring/inner.rs", "pick"), [
        "Resolved src/entry.rs#run — Call crate::inner::pick@1:36",
    ]);
    assert!(inline_path_rows(&repo, "src/inner.rs", "pick").is_empty());

    repo.write("src/lib.rs", "#[cfg_attr(feature = \"alt\", path = \"wiring/inner.rs\")] pub mod inner;\npub mod entry;");
    for path in ["src/inner.rs", "src/wiring/inner.rs"] {
        assert_eq!(inline_path_rows(&repo, path, "pick"), [
            "NameOnly src/entry.rs#run — Call crate::inner::pick@1:36 (conditional_declaration)",
        ], "{path}");
    }
}

/// A package whose `inner` module has a changed file in both directories an
/// inline `scope` could name.
fn inline_scope_with_two_candidates() -> Repo {
    let repo = package(&[
        ("src/lib.rs", "pub mod entry;\npub mod host;"),
        ("src/host.rs", "pub mod outer { pub mod scope { pub mod inner; } }"),
        ("src/entry.rs", "pub fn run() -> u8 { crate::host::outer::scope::inner::pick() }"),
        ("src/host/outer/wiring/inner.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/host/outer/scope/inner.rs", "pub fn pick() -> u8 { 7 }"),
    ]);
    for (path, old) in [("src/host/outer/wiring/inner.rs", "{ 8 }"), ("src/host/outer/scope/inner.rs", "{ 7 }")] {
        repo.edit(path, old, "{ 9 }");
    }
    repo
}

fn assert_inline_path_syntax(outer: &str, inner: &str) {
    let repo = inline_scope_with_two_candidates();
    repo.write("src/host.rs", format!("pub mod outer {{ {outer} pub mod scope {{ {inner} pub mod inner; }} }}"));
    assert_eq!(inline_path_rows(&repo, "src/host/outer/wiring/inner.rs", "pick"), [
        "Resolved src/entry.rs#run — Call crate::host::outer::scope::inner::pick@1:56",
    ]);
    assert!(inline_path_rows(&repo, "src/host/outer/scope/inner.rs", "pick").is_empty());
}

path_cases! {
    inline_path_reads_outer_and_inner_attributes_as_rust_syntax => assert_inline_path_syntax {
        comments_and_a_raw_string(r###"#[ /* comment */ path /* name */ = r##"wiring"## ]"###, "");
        escapes(r#"#[path = "w\x69r\u{69}ng"]"#, "");
        a_raw_identifier(r#"#[r#path = "wiring"]"#, "");
        an_inner_attribute("", "#![path = \"wiring\"]");
        outer_before_inner("#[path = \"wiring\"]", "#![path = \"scope\"]");
    }
}

#[test]
fn inline_path_ignores_a_feature_named_path() {
    let repo = inline_scope_with_two_candidates();
    repo.write("src/lib.rs", "#[cfg_attr(feature = \"path\", allow(dead_code))] pub mod host;\npub mod entry;");
    assert_eq!(inline_path_rows(&repo, "src/host/outer/scope/inner.rs", "pick"), [
        "Resolved src/entry.rs#run — Call crate::host::outer::scope::inner::pick@1:56",
    ]);
    assert!(inline_path_rows(&repo, "src/host/outer/wiring/inner.rs", "pick").is_empty());
}

#[test]
fn inline_path_honors_external_source_directory_ownership() {
    let repo = package(&[
        ("src/lib.rs", "pub mod host;\npub mod entry;"),
        ("src/host.rs", "#![path = \"ignored-as-a-directory\"]\npub mod scope { pub mod inner; }"),
        ("src/entry.rs", "pub fn run() -> u8 { crate::host::scope::inner::pick() }"),
        ("src/scope/inner.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/host/scope/inner.rs", "pub fn pick() -> u8 { 7 }"),
    ]);
    repo.edit("src/scope/inner.rs", "{ 8 }", "{ 9 }");
    repo.edit("src/host/scope/inner.rs", "{ 7 }", "{ 10 }");
    assert_eq!(inline_path_rows(&repo, "src/scope/inner.rs", "pick"), [
        "Resolved src/entry.rs#run — Call crate::host::scope::inner::pick@1:49",
    ]);
    assert!(inline_path_rows(&repo, "src/host/scope/inner.rs", "pick").is_empty());

    repo.write("src/host.rs", "#![cfg_attr(feature = \"alt\", path = \"ignored-as-a-directory\")]\npub mod scope { pub mod inner; }");
    for path in ["src/scope/inner.rs", "src/host/scope/inner.rs"] {
        assert_eq!(inline_path_rows(&repo, path, "pick"), [
            "NameOnly src/entry.rs#run — Call crate::host::scope::inner::pick@1:49 (conditional_declaration)",
        ], "{path}");
    }
}

#[test]
fn inline_path_proof_reaches_imports_macros_declared_receivers_and_trait_clauses() {
    let root = "#[path = \"wiring\"] pub mod scope { pub mod inner; }\npub mod entry;\npub mod facade;\npub mod client;";
    let entry = "use crate::scope::inner::pick as chosen;\n\
        use crate::scope::inner::*;\n\
        pub struct Wrapper;\n\
        pub fn direct() -> u8 { crate::scope::inner::pick() }\n\
        pub fn alias() -> u8 { chosen() }\n\
        pub fn glob() -> u8 { pick() }\n\
        pub fn forward() -> u8 { crate::facade::forwarded() }\n\
        pub fn within_macro() { std::dbg!(crate::scope::inner::pick()); }\n\
        pub fn read(v: &Value) -> u16 { u16::from(v.datum) }\n\
        impl Shape for Wrapper {}\n\
        pub fn relay() -> u8 { direct() + alias() + glob() + forward() }";
    let api = "pub fn pick() -> u8 { 8 }\npub struct Value { pub datum: u8 }\npub trait Shape {}";
    let repo = package(&[
        ("src/lib.rs", root),
        ("src/entry.rs", entry),
        ("src/facade.rs", "pub use crate::scope::inner::pick as forwarded;"),
        ("src/client.rs", "pub fn link(_: crate::entry::Wrapper) {}"),
        ("src/wiring/inner.rs", api),
        ("src/scope/inner.rs", api),
    ]);
    for path in ["src/wiring/inner.rs", "src/scope/inner.rs"] {
        repo.write(path, api.replace("{ 8 }", "{ 9 }").replace("datum: u8", "datum: u16").replace("Shape {}", "Shape: Sized {}"));
    }
    let mut request = request(repo.path(), 2);
    request.selection.inputs.push("src/wiring/inner.rs".into());
    let selected = tree_hugger::blast_radius(request).unwrap();
    let calls = dependents(&selected, "pick");
    assert_eq!(calls, [
        "Resolved src/entry.rs#direct — Call crate::scope::inner::pick@4:46",
        "Resolved src/entry.rs#alias — Call chosen@5:24",
        "Resolved src/entry.rs#glob — Call pick@6:23",
        "Resolved src/entry.rs#forward — Call crate::facade::forwarded@7:41",
        "Resolved src/entry.rs#within_macro — Usage crate::scope::inner::pick@8:56",
        "Resolved @2 src/entry.rs#relay — Call direct@11:24, Call alias@11:35, Call glob@11:45, Call forward@11:54",
    ], "{selected:?}");
    assert_eq!(route(&selected, "pick", "src/entry.rs", "forward"), ["Reexport src/facade.rs:1"]);
    assert_eq!(route(&selected, "pick", "src/entry.rs", "glob"), ["Glob src/entry.rs:2"]);
    assert_eq!(dependents(&selected, "datum"), ["Resolved src/entry.rs#read — Usage v.datum@9:45"]);
    let field = symbol(&selected, "datum").dependents.as_ref().unwrap();
    assert_eq!(field.dependents[0].evidence[0].field_access, Some(tree_hugger::FieldAccess::Read));
    assert_eq!(dependents(&selected, "Shape"), [
        "Resolved src/entry.rs#Wrapper — Implements Shape@10:6",
        "Resolved @2 src/client.rs#link — Usage crate::entry::Wrapper@1:30",
        "Resolved @2 src/entry.rs#[1:11] — Usage Wrapper@10:16",
    ]);
    for name in ["pick", "datum", "Shape"] {
        assert!(inline_path_rows(&repo, "src/scope/inner.rs", name).is_empty(), "{name}");
    }
}

#[test]
fn inline_path_pinned_lookup_excludes_stale_removals_and_surviving_replacements() {
    let library = "#[path = \"wiring\"] pub mod scope { pub mod inner; }\npub mod entry;";
    let repo = package(&[
        ("src/lib.rs", library),
        ("src/entry.rs", "use crate::scope::inner::pick as chosen;\n\
            pub fn direct() -> u8 { crate::scope::inner::pick() }\n\
            pub fn alias() -> u8 { chosen() }\n\
            pub fn relay() -> u8 { direct() + alias() }"),
        ("src/wiring/inner.rs", "pub fn pick() -> u8 { 8 }"),
        ("src/scope/inner.rs", "pub fn pick() -> u8 { 7 }"),
    ]);

    repo.write("src/scope/inner.rs", "");
    assert!(removed_dependents(&shared_module_depth(&repo), "pick").is_empty());

    repo.write("src/scope/inner.rs", "pub fn pick() -> u8 { 7 }");
    repo.remove("src/wiring/inner.rs");
    repo.edit("src/lib.rs", "\"wiring\"", "\"scope\"");
    assert!(removed_dependents(&shared_module_depth(&repo), "pick").is_empty());

    repo.write("src/lib.rs", library);
    repo.write("src/wiring/inner.rs", "");
    assert_eq!(removed_dependents(&shared_module_depth(&repo), "pick"), [
        "Resolved dangling src/entry.rs#direct — Call crate::scope::inner::pick@2:46",
        "Resolved dangling src/entry.rs#alias — Call chosen@3:24",
        "Resolved @2 src/entry.rs#relay — Call direct@4:24, Call alias@4:35",
    ]);
}

#[test]
fn inline_path_cut_branch_preserves_possible_authored_trait_default() {
    let repo = package(&[
        ("src/lib.rs", "#[cfg_attr(feature = \"alt\", path = \"wiring\")] pub mod scope { mod inner; }\n\
            pub mod entry;\n\
            pub struct Value;\n\
            pub trait Shape { fn pick(&self) -> u8 { 4 } }\n\
            impl Value { pub fn pick(&self) -> u8 { 8 } }"),
        ("src/scope/inner.rs", ""),
        ("src/wiring/inner.rs", "impl crate::Shape for crate::Value {}"),
        ("src/entry.rs", "use crate::{Shape, Value};\n\
            pub fn dot(v: &Value) -> u8 { v.pick() }\n\
            pub fn qualified(v: &Value) -> u8 { Value::pick(v) }\n\
            pub fn relay(v: &Value) -> u8 { dot(v) + qualified(v) }"),
    ]);
    repo.edit("src/lib.rs", "impl Value { pub fn pick(&self) -> u8 { 8 } }", "");
    let mut request = request(repo.path(), 2);
    request.selection.inputs.push("src/lib.rs".into());
    assert_eq!(removed_dependents(&tree_hugger::blast_radius(request).unwrap(), "pick"), [
        "NameOnly src/entry.rs#dot — Call v.pick@2:33 (ambiguous_module_route)",
        "NameOnly src/entry.rs#qualified — Call Value::pick@3:44 (ambiguous_module_route)",
    ]);
}

#[test]
fn inline_path_cut_branch_allows_another_placement_of_a_known_trait_impl() {
    let library = "#[path = \"wiring\"] pub mod known { mod inner; pub struct Value; }\n\
        #[cfg_attr(feature = \"alt\", path = \"wiring\")] pub mod scope {\n\
            mod inner; pub struct Value;\n\
            impl Value { pub fn pick(&self) -> u8 { 8 } }\n\
        }\npub mod entry;\npub trait Shape { fn pick(&self) -> u8 { 4 } }";
    let repo = package(&[
        ("src/lib.rs", library),
        ("src/scope/inner.rs", ""),
        ("src/wiring/inner.rs", "impl crate::Shape for super::Value {}"),
        ("src/entry.rs", "use crate::{scope::Value, Shape};\n\
            pub fn dot(v: &Value) -> u8 { v.pick() }\n\
            pub fn qualified(v: &Value) -> u8 { Value::pick(v) }\n\
            pub fn relay(v: &Value) -> u8 { dot(v) + qualified(v) }"),
    ]);
    repo.edit("src/lib.rs", "impl Value { pub fn pick(&self) -> u8 { 8 } }", "");
    let mut request = request(repo.path(), 2);
    request.selection.inputs.push("src/lib.rs".into());
    assert_eq!(removed_dependents(&tree_hugger::blast_radius(request).unwrap(), "pick"), [
        "NameOnly src/entry.rs#dot — Call v.pick@2:33 (ambiguous_module_route)",
        "NameOnly src/entry.rs#qualified — Call Value::pick@3:44 (ambiguous_module_route)",
    ]);
}

#[test]
fn inline_path_conditional_alternate_mount_limits_a_previously_definite_source_site() {
    let repo = package(&[
        ("src/lib.rs", "#[path = \"wiring\"] pub mod known { pub fn pick() -> u8 { 8 } mod inner; }\n\
            #[cfg_attr(feature = \"alt\", path = \"wiring\")] pub mod scope { pub fn pick() -> u8 { 7 } mod inner; }\n\
            mod entry;"),
        ("src/wiring/inner.rs", "mod nested;"),
        ("src/wiring/inner/nested.rs", "pub fn call() -> u8 { super::super::pick() }\npub fn relay() -> u8 { call() }"),
        ("src/scope/inner.rs", ""),
        ("src/entry.rs", "pub fn outside() -> u8 { crate::known::pick() }"),
    ]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    assert_eq!(inline_path_rows(&repo, "src/lib.rs", "known::pick"), [
        "Resolved src/entry.rs#outside — Call crate::known::pick@1:40",
        "NameOnly src/wiring/inner/nested.rs#call — Call super::super::pick@1:37 (ambiguous_module_route)",
    ]);
    repo.edit("src/lib.rs", "{ 7 }", "{ 10 }");
    assert_eq!(inline_path_rows(&repo, "src/lib.rs", "scope::pick"), [
        "NameOnly src/wiring/inner/nested.rs#call — Call super::super::pick@1:37 (ambiguous_module_route)",
    ]);
}

#[test]
fn inline_path_alternative_directory_expansion_is_bounded() {
    let declarations = (0..14).fold("mod leaf;".to_string(), |child, depth| {
        format!("#[cfg_attr(feature = \"alt{depth}\", path = \"alternate\")] mod layer{depth} {{ {child} }}")
    });
    let repo = package(&[
        ("src/lib.rs", &format!("mod entry;\npub fn pick() -> u8 {{ 8 }}\n{declarations}")),
        ("src/entry.rs", "pub fn run() -> u8 { crate::pick() }"),
    ]);
    repo.edit("src/lib.rs", "{ 8 }", "{ 9 }");
    assert_eq!(inline_path_rows(&repo, "src/lib.rs", "pick"), [
        "NameOnly src/entry.rs#run — Call crate::pick@1:29 (ambiguous_module_route)",
    ]);
}

const AVAILABILITY_FALLBACK: &str = "pub mod entry;
pub struct Value;
pub trait Fallback { fn pick(&self) -> u8; }
impl Fallback for Value { fn pick(&self) -> u8 { 1 } }
";

const AVAILABILITY_INHERENT: &str = "impl crate::Value { pub fn pick(&self) -> u8 { 2 } }";

const AVAILABILITY_CALLS: &str = "use crate::{Fallback, Value};
pub fn dot(v: &Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn relay(v: &Value) -> u8 { dot(v) + qualified(v) }
";

fn availability_rows(repo: &Repo, file: &str, name: &str) -> Vec<String> {
    let mut request = request(repo.path(), 2);
    request.selection.inputs.push(file.into());
    dependents(&tree_hugger::blast_radius(request).unwrap(), name)
}

const AVAILABILITY_LIMITED_CALLS: [&str; 2] = [
    "NameOnly src/entry.rs#dot — Call v.pick@2:33 (multiple_member_candidates)",
    "NameOnly src/entry.rs#qualified — Call Value::pick@3:44 (multiple_member_candidates)",
];

const AVAILABILITY_PROVEN_CALLS: [&str; 3] = [
    "Resolved src/entry.rs#dot — Call v.pick@2:33",
    "Resolved src/entry.rs#qualified — Call Value::pick@3:44",
    "Resolved @2 src/entry.rs#relay — Call dot@4:33, Call qualified@4:42",
];

#[test]
fn impl_availability_follows_module_gates_to_their_descendants() {
    for (root, path, inner) in [
        ("#[cfg(feature = \"alt\")] mod gated;", "src/gated.rs", ""),
        ("#[cfg(feature = \"alt\")] mod parent { mod gated; }", "src/parent/gated.rs", ""),
        ("#[cfg_attr(not(feature = \"alt\"), cfg(any()))] mod gated;", "src/gated.rs", ""),
        ("mod gated;", "src/gated.rs", "#![cfg(feature = \"alt\")]"),
        ("mod gated { #![cfg(feature = \"alt\")] mod nested; }", "src/gated/nested.rs", ""),
        ("mod gated { #![r#cfg_attr(not(feature = \"alt\"), r#cfg(any()))] mod nested; }",
            "src/gated/nested.rs", ""),
    ] {
        let repo = package(&[
            ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}{root}")),
            ("src/entry.rs", AVAILABILITY_CALLS),
            (path, &format!("{inner}\n{AVAILABILITY_INHERENT}")),
        ]);
        repo.edit(path, "{ 2 }", "{ 3 }");
        assert_eq!(availability_rows(&repo, path, "pick"), AVAILABILITY_LIMITED_CALLS, "{root} {inner}");
    }
}

#[test]
fn impl_availability_includes_the_enclosing_nonlocal_block() {
    for (before, after) in [
        ("#[cfg(feature = \"alt\")] fn supply() { ", " }"),
        ("#[cfg(feature = \"alt\")] const _: () = { ", " };"),
        ("fn supply() { #[cfg(feature = \"alt\")] { ", " } }"),
        ("fn supply() { #![cfg(feature = \"alt\")] ", " }"),
        ("fn supply() { match () { #[cfg(feature = \"alt\")] () => { ", " }, _ => () } }"),
        ("struct Outer; impl Outer { #[cfg(feature = \"alt\")] fn supply() { ", " } }"),
    ] {
        let repo = package(&[
            ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}mod extra;")),
            ("src/entry.rs", AVAILABILITY_CALLS),
            ("src/extra.rs", &format!("{before}{AVAILABILITY_INHERENT}{after}")),
        ]);
        repo.edit("src/extra.rs", "{ 2 }", "{ 3 }");
        assert_eq!(availability_rows(&repo, "src/extra.rs", "pick"), AVAILABILITY_LIMITED_CALLS, "{before}");
    }
}

mod impl_availability_distinguishes_gates_from_metadata_on_associated_items {
    use super::*;

    fn check(inherent: &str, limited: bool) {
        let repo = package(&[
            ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}mod extra;")),
            ("src/entry.rs", AVAILABILITY_CALLS),
            ("src/extra.rs", inherent),
        ]);
        repo.edit("src/extra.rs", "2 }", "3 }");
        let expected: &[&str] = if limited { &AVAILABILITY_LIMITED_CALLS } else { &AVAILABILITY_PROVEN_CALLS };
        assert_eq!(availability_rows(&repo, "src/extra.rs", "pick"), expected, "{inherent}");
    }

    macro_rules! cases {
        ($($name:ident => ($inherent:expr, $limited:literal)),+ $(,)?) => {
            $(
                #[test]
                fn $name() {
                    check($inherent, $limited);
                }
            )+
        };
    }

    cases! {
        direct_gate => (&format!("#[cfg(feature = \"alt\")] {AVAILABILITY_INHERENT}"), true),
        raw_gate => (&format!("#[r#cfg(feature = \"alt\")] {AVAILABILITY_INHERENT}"), true),
        raw_conditional_gate => (&format!("#[r#cfg_attr(not(feature = \"alt\"), r#cfg(any()))] {AVAILABILITY_INHERENT}"), true),
        inner_impl_gate => (&AVAILABILITY_INHERENT.replace("{ pub fn", "{ #![cfg(feature = \"alt\")] pub fn"), true),
        raw_member_gate => (&AVAILABILITY_INHERENT.replace("{ pub fn", "{ #[r#cfg(feature = \"alt\")] pub fn"), true),
        method_body_gate => (&AVAILABILITY_INHERENT.replace("{ 2 }", "{ #![cfg(feature = \"alt\")] 2 }"), true),
        impl_lint => (&format!("#[cfg_attr(feature = \"alt\", allow(dead_code))] {AVAILABILITY_INHERENT}"), false),
        member_lint => (&AVAILABILITY_INHERENT.replace("{ pub fn", "{ #[cfg_attr(feature = \"alt\", allow(dead_code))] pub fn"), false),
        inline_metadata => (&AVAILABILITY_INHERENT.replace("{ pub fn", "{ #[cfg_attr(feature = \"alt\", inline)] pub fn"), false),
        ungated => (AVAILABILITY_INHERENT, false),
    }
}

#[test]
fn impl_availability_child_inner_gate_keeps_a_wildcard_route_available() {
    let repo = package(&[
        ("src/lib.rs", "mod alternate; mod gated;\nuse alternate::*;\n\
            pub fn run() -> u8 { gated::pick() }\npub fn relay() -> u8 { run() }"),
        ("src/alternate.rs", "pub mod gated { pub fn pick() -> u8 { 1 } }"),
        ("src/gated.rs", "#![cfg(feature = \"alt\")]\npub fn pick() -> u8 { 2 }"),
    ]);
    for (file, old) in [("src/gated.rs", "{ 2 }"), ("src/alternate.rs", "{ 1 }")] {
        repo.edit(file, old, "{ 3 }");
        assert_eq!(availability_rows(&repo, file, "pick"), [
            "NameOnly src/lib.rs#run — Call gated::pick@3:29 (conditional_declaration)",
        ], "{file}");
    }
}

#[test]
fn impl_availability_preserves_method_sites_and_pinned_uncertainty() {
    let entry = format!("{AVAILABILITY_CALLS}impl Value {{ pub fn from_self(&self) -> u8 {{ self.pick() + Self::pick(self) }} }}");
    let repo = package(&[
        ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}#[cfg(feature = \"alt\")] mod gated;")),
        ("src/gated.rs", AVAILABILITY_INHERENT),
        ("src/entry.rs", &entry),
        ("src/main.rs", "use demo::{Fallback, Value};\npub fn binary(v: &Value) -> u8 { Value::pick(v) }\nfn main() {}"),
    ]);
    let expected = [
        AVAILABILITY_LIMITED_CALLS[0],
        AVAILABILITY_LIMITED_CALLS[1],
        "NameOnly src/entry.rs#Value::from_self — Call self.pick@5:51 (multiple_member_candidates), Call Self::pick@5:66 (multiple_member_candidates)",
        "NameOnly src/main.rs#binary — Call Value::pick@2:41 (multiple_member_candidates)",
    ];

    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), expected);

    repo.write("src/gated.rs", "");
    assert!(availability_rows(&repo, "src/gated.rs", "pick").is_empty());
    repo.edit("src/lib.rs", "impl Fallback for Value { fn pick(&self) -> u8 { 1 } }", "");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), expected);
}

#[test]
fn impl_availability_limits_constructor_receivers_but_keeps_the_written_initializer() {
    let root = "pub mod entry;
pub struct Value { pub datum: u8 }
pub struct Alternate { pub datum: u8 }
pub trait Fallback { fn make() -> Alternate { Alternate { datum: 1 } } }
impl Fallback for Value {}
";
    let entry = "use crate::{Fallback, Value};
pub fn read() -> u8 { let v = Value::make(); v.datum }
pub fn relay() -> u8 { read() }
";
    let inherent = "impl crate::Value { pub fn make() -> Self { Self { datum: 2 } } }";
    for (declaration, attribute, limited) in [
        ("#[cfg(feature = \"alt\")] mod gated;", "", true),
        ("mod gated;", "#[cfg(feature = \"alt\")]", true),
        ("mod gated;", "", false),
    ] {
        let repo = package(&[
            ("src/lib.rs", &format!("{root}{declaration}")),
            ("src/gated.rs", &format!("{attribute}\n{inherent}")),
            ("src/entry.rs", entry),
        ]);
        repo.edit("src/gated.rs", "datum: 2", "datum: 3");
        repo.edit("src/lib.rs", "Value { pub datum", "Value {\n    /// Changed.\n    pub datum");
        let constructor = availability_rows(&repo, "src/gated.rs", "make");
        let fields = availability_rows(&repo, "src/lib.rs", "Value::datum");
        if limited {
            assert_eq!(constructor, ["NameOnly src/entry.rs#read — Call Value::make@2:38 (conditional_declaration)"]);
            assert_eq!(fields, [
                "Resolved src/gated.rs#Value::make — Usage Self { datum@2:52",
                "NameOnly src/entry.rs#read — Usage v.datum@2:48 (conditional_declaration)",
            ]);
        } else {
            assert_eq!(constructor, [
                "Resolved src/entry.rs#read — Call Value::make@2:38",
                "Resolved @2 src/entry.rs#relay — Call read@3:24",
            ]);
            assert_eq!(fields, [
                "Resolved src/entry.rs#read — Usage v.datum@2:48",
                "Resolved src/gated.rs#Value::make — Usage Self { datum@2:52",
                "Resolved @2 src/entry.rs#relay — Call read@3:24",
            ]);
        }
    }
}

#[test]
fn impl_availability_repeated_mounts_keep_one_authored_member_and_prefer_a_definite_site() {
    let root = "#[path = \"shared.rs\"] mod direct;
#[cfg(any())] #[path = \"shared.rs\"] mod gated;
";
    let repo = package(&[
        ("src/lib.rs", &format!("pub mod entry;\npub struct Value;\n{root}")),
        ("src/shared.rs", AVAILABILITY_INHERENT),
        ("src/entry.rs", &AVAILABILITY_CALLS.replace("Fallback, ", "")),
    ]);
    repo.edit("src/shared.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/shared.rs", "pick"), AVAILABILITY_PROVEN_CALLS);

    let complementary = "#[cfg(feature = \"alt\")] #[path = \"shared.rs\"] mod direct;
#[cfg(not(feature = \"alt\"))] #[path = \"shared.rs\"] mod gated;
";
    repo.write("src/lib.rs", format!("pub mod entry;\npub struct Value;\n{complementary}"));
    assert_eq!(availability_rows(&repo, "src/shared.rs", "pick"), AVAILABILITY_PROVEN_CALLS);

    repo.write("src/entry.rs", AVAILABILITY_CALLS);
    repo.write("src/lib.rs", format!("{AVAILABILITY_FALLBACK}{root}"));
    assert_eq!(availability_rows(&repo, "src/shared.rs", "pick"), AVAILABILITY_PROVEN_CALLS);
}

#[test]
fn impl_availability_block_local_module_can_supply_a_nonlocal_member() {
    let repo = package(&[
        ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}mod extra;")),
        ("src/entry.rs", AVAILABILITY_CALLS),
        ("src/extra.rs", &format!("fn supply() {{ #[cfg(feature = \"alt\")] mod hidden {{ {AVAILABILITY_INHERENT} }} }}")),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), AVAILABILITY_LIMITED_CALLS);
}

#[test]
fn impl_availability_a_caller_inside_the_same_gate_keeps_the_definite_placement() {
    let repo = package(&[
        ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}#[cfg(feature = \"alt\")] mod gated;")),
        ("src/entry.rs", AVAILABILITY_CALLS),
        ("src/gated.rs", "mod nested;\npub mod use_inside;"),
        ("src/gated/nested.rs", AVAILABILITY_INHERENT),
        ("src/gated/use_inside.rs", AVAILABILITY_CALLS),
    ]);
    repo.edit("src/gated/nested.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated/nested.rs", "pick"), [
        "Resolved src/gated/use_inside.rs#dot — Call v.pick@2:33",
        "Resolved src/gated/use_inside.rs#qualified — Call Value::pick@3:44",
        AVAILABILITY_LIMITED_CALLS[0],
        AVAILABILITY_LIMITED_CALLS[1],
        "Resolved @2 src/gated/use_inside.rs#relay — Call dot@4:33, Call qualified@4:42",
    ]);

    repo.write("src/gated/nested.rs", format!("#![cfg(feature = \"nested\")]\n{AVAILABILITY_INHERENT}").replace("{ 2 }", "{ 3 }"));
    assert_eq!(availability_rows(&repo, "src/gated/nested.rs", "pick"), [
        AVAILABILITY_LIMITED_CALLS[0],
        AVAILABILITY_LIMITED_CALLS[1],
        "NameOnly src/gated/use_inside.rs#dot — Call v.pick@2:33 (multiple_member_candidates)",
        "NameOnly src/gated/use_inside.rs#qualified — Call Value::pick@3:44 (multiple_member_candidates)",
    ]);
}

#[test]
fn impl_availability_preserves_a_trait_receivers_precedence_and_qualified_inherent_proof() {
    let repo = package(&[
        ("src/lib.rs", "pub mod entry;
#[cfg(feature = \"alt\")] mod gated;
pub struct Value;
pub trait ByValue { fn pick(self) -> u8; }
impl Value { pub fn pick(&self) -> u8 { 1 } }
"),
        ("src/gated.rs", "impl crate::ByValue for crate::Value { fn pick(self) -> u8 { 2 } }"),
        ("src/entry.rs", "use crate::{ByValue, Value};
pub fn dot(v: Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn relay(v: Value) -> u8 { qualified(&v) }
"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 3 }");
    repo.edit("src/gated.rs", "{ 2 }", "{ 4 }");
    let dot = "NameOnly src/entry.rs#dot — Call v.pick@2:32 (multiple_member_candidates)";
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [dot]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::pick"), [
        "Resolved src/entry.rs#qualified — Call Value::pick@3:44",
        dot,
        "Resolved @2 src/entry.rs#relay — Call qualified@4:32",
    ]);
}

#[test]
fn impl_availability_a_gated_standard_trait_still_limits_a_removed_member() {
    let repo = package(&[
        ("src/lib.rs", "pub mod entry; #[cfg(feature = \"alt\")] mod gated;\npub struct Value;\nimpl Value { pub fn count(self) -> usize { 2 } }"),
        ("src/gated.rs", "impl Iterator for crate::Value { type Item = u8; fn next(&mut self) -> Option<u8> { None } }"),
        ("src/entry.rs", "use crate::Value;
pub fn dot(v: Value) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
pub fn relay(v: Value) -> usize { dot(v) }
"),
    ]);
    repo.edit("src/lib.rs", "impl Value { pub fn count(self) -> usize { 2 } }", "");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "NameOnly src/entry.rs#dot — Call v.count@2:35 (multiple_member_candidates)",
        "NameOnly src/entry.rs#qualified — Call Value::count@3:46 (multiple_member_candidates)",
    ]);
}

#[test]
fn impl_availability_a_gated_deref_still_limits_a_removed_field() {
    let repo = package(&[
        ("src/lib.rs", "pub mod entry;
#[cfg(feature = \"alt\")] mod gated;
pub struct Value { pub datum: u8 }
pub struct Replacement { pub datum: u8 }
"),
        ("src/gated.rs", "use crate::{Replacement, Value};
impl std::ops::Deref for Value {
    type Target = Replacement;
    fn deref(&self) -> &Self::Target { &Replacement { datum: 4 } }
}
"),
        ("src/entry.rs", "use crate::Value;
pub fn read(v: &Value) -> u8 { v.datum }
pub fn relay(v: &Value) -> u8 { read(v) }
"),
    ]);
    repo.edit("src/lib.rs", "Value { pub datum: u8 }", "Value {}");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::datum"), [
        "NameOnly src/entry.rs#read — Usage v.datum@2:34 (unsupported_form)",
    ]);
}

#[test]
fn impl_availability_a_caller_inside_the_same_block_keeps_the_definite_impl() {
    let repo = package(&[
        ("src/lib.rs", &format!("{AVAILABILITY_FALLBACK}mod extra;")),
        ("src/entry.rs", AVAILABILITY_CALLS),
        ("src/extra.rs", "use crate::{Fallback, Value};
#[cfg(feature = \"alt\")]
fn supply() {
    impl Value { pub fn pick(&self) -> u8 { 2 } }
    fn inside(v: &Value) -> u8 { v.pick() }
}
"),
    ]);
    repo.edit("src/extra.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/extra.rs", "pick"), [
        "Established src/extra.rs#supply::inside — Call v.pick@5:36",
        AVAILABILITY_LIMITED_CALLS[0],
        AVAILABILITY_LIMITED_CALLS[1],
    ]);
}

const CONDITIONAL_DEREF_ATTR: &str = "#[cfg(feature = \"alt\")]";
const CONDITIONAL_DEREF_MEMBERS: &str = r#"pub struct Inner { pub leaf: u8 }
impl Inner { pub fn measure(&self) -> u8 { self.leaf } }
pub struct Wrapper {
    pub target: target::Target,
    #[cfg(feature = "alt")]
    pub datum: u8,
    #[cfg(feature = "alt")]
    pub inner: Inner,
}
"#;
const CONDITIONAL_DEREF_IMPLS: &str = r#"impl core::ops::Deref for Wrapper {
    type Target = target::Target;
    fn deref(&self) -> &Self::Target { &self.target }
}
impl core::ops::DerefMut for Wrapper {
    fn deref_mut(&mut self) -> &mut Self::Target { &mut self.target }
}
"#;
const CONDITIONAL_DEREF_TARGET: &str = "pub struct Inner { pub leaf: u8 }
impl Inner { pub fn measure(&self) -> u8 { self.leaf } }
pub struct Target { pub datum: u8, pub inner: Inner }
pub struct Empty;
impl Target { pub fn pick(&self) -> u8 { 1 } }
pub fn make() -> Target { Target { datum: 1, inner: Inner { leaf: 2 } } }
";
const CONDITIONAL_DEREF_METHOD: &str = "impl crate::Wrapper { pub fn pick(&self) -> u8 { 2 } }";
const CONDITIONAL_DEREF_CALLS: &str = "pub fn dot(v: &Wrapper) -> u8 { v.pick() }
impl Wrapper { pub fn own(&self) -> u8 { self.pick() } }
pub fn read(v: &Wrapper) -> u8 { v.datum }
pub fn write(v: &mut Wrapper) { v.datum += 1 }
pub fn chain(v: &Wrapper) -> u8 { v.inner.leaf }
pub fn chained_call(v: &Wrapper) -> u8 { v.inner.measure() }
pub fn relay(v: &Wrapper) -> u8 { dot(v) + v.own() + read(v) + chain(v) + chained_call(v) }
";
const CONDITIONAL_DEREF_DOT: [&str; 2] = [
    "NameOnly src/entry.rs#dot — Call v.pick@2:35 (conditional_declaration)",
    "NameOnly src/entry.rs#Wrapper::own — Call self.pick@3:47 (conditional_declaration)",
];
const CONDITIONAL_DEREF_FIELD: [&str; 2] = [
    "NameOnly src/entry.rs#read — Usage v.datum@4:36 (conditional_declaration)",
    "NameOnly src/entry.rs#write — Usage v.datum@5:35 (conditional_declaration)",
];

fn aliased_deref_impls() -> String {
    format!("type Access = Wrapper;\n{}", CONDITIONAL_DEREF_IMPLS.replace("for Wrapper", "for Access"))
}

fn conditional_deref_repo() -> Repo {
    conditional_deref_repo_with(&aliased_deref_impls())
}

fn conditional_deref_repo_with(impls: &str) -> Repo {
    let manifest = format!("{CARGO}\n[features]\nalt = []\nextra = []\n");
    Repo::committed(&[
        ("Cargo.toml", &manifest),
        ("src/lib.rs", &format!("pub mod entry;\npub mod target;\n{CONDITIONAL_DEREF_ATTR} mod gated;\n{CONDITIONAL_DEREF_MEMBERS}{impls}")),
        ("src/gated.rs", CONDITIONAL_DEREF_METHOD),
        ("src/target.rs", CONDITIONAL_DEREF_TARGET),
        ("src/entry.rs", &format!("use crate::Wrapper;\n{CONDITIONAL_DEREF_CALLS}")),
    ])
}

#[test]
fn conditional_deref_limits_dot_calls_for_either_seed() {
    let repo = conditional_deref_repo();
    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), CONDITIONAL_DEREF_DOT);
    repo.edit("src/target.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/target.rs", "pick"), CONDITIONAL_DEREF_DOT);
}

#[test]
fn conditional_deref_limits_field_reads_and_writes_for_either_seed() {
    let repo = conditional_deref_repo();
    use tree_hugger::FieldAccess::{Initializer, Read, Write};
    for (file, name, expected, roles) in [
        ("src/lib.rs", "Wrapper::datum", CONDITIONAL_DEREF_FIELD.to_vec(), vec![Read, Write]),
        ("src/target.rs", "Target::datum", [
            &["Established src/target.rs#make — Usage Target { datum@6:36"][..], &CONDITIONAL_DEREF_FIELD,
        ].concat(), vec![Initializer, Read, Write]),
    ] {
        repo.edit(file, "pub datum: u8", "pub datum: core::primitive::u8");
        let mut request = request(repo.path(), 2);
        request.selection.inputs.push(file.into());
        let report = tree_hugger::blast_radius(request).unwrap();
        assert_eq!(dependents(&report, name), expected);
        let rows = &symbol(&report, name).dependents.as_ref().unwrap().dependents;
        for (row, access) in rows.iter().zip(roles) {
            assert_eq!(row.evidence.len(), 1);
            assert_eq!(row.evidence[0].field_access, Some(access));
            assert!(!row.dangling);
        }
    }
}

#[test]
fn conditional_deref_limits_terminal_fields_for_either_intermediate_type() {
    let repo = conditional_deref_repo();
    for (file, proven) in [
        ("src/lib.rs", &["Established src/lib.rs#Inner::measure — Usage self.leaf@5:49"][..]),
        ("src/target.rs", &[
            "Established src/target.rs#Inner::measure — Usage self.leaf@2:49",
            "Established src/target.rs#make — Usage Inner { leaf@6:61",
        ]),
    ] {
        repo.edit(file, "leaf: u8", "leaf: core::primitive::u8");
        assert_eq!(availability_rows(&repo, file, "Inner::leaf"), [
            proven, &["NameOnly src/entry.rs#chain — Usage v.inner.leaf@6:43 (conditional_declaration)"],
        ].concat());
    }
}

#[test]
fn conditional_deref_limits_chained_methods_for_either_intermediate_type() {
    let repo = conditional_deref_repo();
    for file in ["src/lib.rs", "src/target.rs"] {
        repo.edit(file, "{ self.leaf }", "{ self.leaf + 1 }");
        assert_eq!(availability_rows(&repo, file, "Inner::measure"), [
            "NameOnly src/entry.rs#chained_call — Call v.inner.measure@7:50 (conditional_declaration)",
        ]);
    }
}

#[test]
fn conditional_deref_limits_typed_and_self_members_in_the_same_file() {
    let impls = aliased_deref_impls();
    let repo = package(&[
        ("src/lib.rs", &format!("pub mod target;\n{CONDITIONAL_DEREF_MEMBERS}{impls}{CONDITIONAL_DEREF_ATTR} {CONDITIONAL_DEREF_METHOD}\n{CONDITIONAL_DEREF_CALLS}")),
        ("src/target.rs", CONDITIONAL_DEREF_TARGET),
    ]);
    repo.edit("src/lib.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::pick"), [
        "NameOnly src/lib.rs#dot — Call v.pick@20:35 (conditional_declaration)",
        "NameOnly src/lib.rs#Wrapper::own — Call self.pick@21:47 (conditional_declaration)",
    ]);
    repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
    let mut request = request(repo.path(), 2);
    request.selection.inputs.push("src/lib.rs".into());
    let report = tree_hugger::blast_radius(request).unwrap();
    assert_eq!(dependents(&report, "Wrapper::datum"), [
        "NameOnly src/lib.rs#read — Usage v.datum@22:36 (conditional_declaration)",
        "NameOnly src/lib.rs#write — Usage v.datum@23:35 (conditional_declaration)",
    ]);
    let rows = &symbol(&report, "Wrapper::datum").dependents.as_ref().unwrap().dependents;
    assert_eq!(rows[0].evidence[0].field_access, Some(tree_hugger::FieldAccess::Read));
    assert_eq!(rows[1].evidence[0].field_access, Some(tree_hugger::FieldAccess::Write));
}

#[test]
fn conditional_deref_pinned_calls_and_fields_stay_limited_after_both_routes_are_removed() {
    let repo = conditional_deref_repo();
    repo.write("src/gated.rs", "");
    repo.edit("src/lib.rs", "    pub datum: u8,\n    #[cfg(feature = \"alt\")]\n", "");
    let expect = |reason| {
        let with_reason = |rows: &[&str]| rows.iter().map(|row| row.replace("conditional_declaration", reason)).collect::<Vec<_>>();
        assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), with_reason(&CONDITIONAL_DEREF_DOT));
        assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::datum"), with_reason(&CONDITIONAL_DEREF_FIELD));
    };
    expect("unsupported_form");
    repo.edit("src/lib.rs", &aliased_deref_impls(), "");
    expect("conditional_declaration");
}

#[test]
fn conditional_deref_pinned_terminal_field_cannot_make_traversable_dangling_proof() {
    let repo = conditional_deref_repo();
    repo.edit("src/lib.rs", &aliased_deref_impls(), "");
    repo.edit("src/lib.rs", "pub leaf: u8", "");
    repo.edit("src/lib.rs", "impl Inner { pub fn measure(&self) -> u8 { self.leaf } }\n", "");
    repo.edit("src/lib.rs", "    #[cfg(feature = \"alt\")]\n    pub inner: Inner,", "    pub inner: target::Empty,");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Inner::leaf"), [
        "NameOnly src/entry.rs#chain — Usage v.inner.leaf@6:43 (conditional_declaration)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Inner::measure"), [
        "NameOnly src/entry.rs#chained_call — Call v.inner.measure@7:50 (conditional_declaration)",
    ]);
}

#[test]
fn conditional_deref_explicit_forms_and_a_shared_gate_keep_direct_proof() {
    let repo = conditional_deref_repo();
    let choices = r#"
use crate::{target, Inner, Wrapper};
pub fn inside(v: &Wrapper) -> u8 { v.pick() }
pub fn qualified(v: &Wrapper) -> u8 { Wrapper::pick(v) }
pub fn explicit(target: target::Target) -> Wrapper { Wrapper { target, datum: 1, inner: Inner { leaf: 2 } } }
pub fn pattern(v: &Wrapper) -> u8 { let Wrapper { datum, .. } = v; *datum }
"#;
    repo.write("src/gated.rs", format!("{}{choices}", CONDITIONAL_DEREF_METHOD.replace("{ 2 }", "{ 3 }")));
    repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "Established src/gated.rs#inside — Call v.pick@3:38",
        "Established src/gated.rs#qualified — Call Wrapper::pick@4:48",
        CONDITIONAL_DEREF_DOT[0],
        CONDITIONAL_DEREF_DOT[1],
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::datum"), [
        "Resolved src/gated.rs#explicit — Usage Wrapper { datum@5:72",
        "Resolved src/gated.rs#pattern — Usage Wrapper { datum@6:51",
        CONDITIONAL_DEREF_FIELD[0],
        CONDITIONAL_DEREF_FIELD[1],
    ]);
}

#[test]
fn conditional_deref_definite_direct_members_keep_proven_traversal() {
    let repo = conditional_deref_repo();
    repo.edit("src/lib.rs", &format!("{CONDITIONAL_DEREF_ATTR} mod gated;"), "mod gated;");
    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "Resolved src/entry.rs#dot — Call v.pick@2:35",
        "Resolved src/entry.rs#Wrapper::own — Call self.pick@3:47",
        "Resolved @2 src/entry.rs#relay — Call dot@8:35, Call v.own@8:46",
    ]);
}

#[test]
fn conditional_deref_a_removed_explicit_field_is_dangling_even_when_value_access_can_deref() {
    let repo = package(&[
        ("src/lib.rs", &format!("pub mod target;\n{}{}\
            pub fn explicit(target: target::Target) -> Wrapper {{ Wrapper {{ target, datum: 1, inner: Inner {{ leaf: 2 }} }} }}\n\
            pub fn pattern(v: &Wrapper) -> u8 {{ let Wrapper {{ datum, .. }} = v; *datum }}",
            CONDITIONAL_DEREF_MEMBERS.replace("    #[cfg(feature = \"alt\")]\n", ""), aliased_deref_impls())),
        ("src/target.rs", CONDITIONAL_DEREF_TARGET),
    ]);
    repo.edit("src/lib.rs", "    pub datum: u8,\n", "");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&report, "Wrapper::datum"), [
        "Established dangling src/lib.rs#explicit — Usage Wrapper { datum@16:72",
        "Established dangling src/lib.rs#pattern — Usage Wrapper { datum@17:51",
    ]);
    let rows = &symbol(&report, "Wrapper::datum").dependents.as_ref().unwrap().dependents;
    assert_eq!(rows[0].evidence[0].field_access, Some(tree_hugger::FieldAccess::Initializer));
    assert_eq!(rows[1].evidence[0].field_access, Some(tree_hugger::FieldAccess::Pattern));
}

#[test]
fn conditional_deref_ignores_an_unrelated_trait_method_with_the_same_name() {
    let repo = package(&[
        ("src/lib.rs", &format!("pub mod entry;\npub mod target;\n{CONDITIONAL_DEREF_ATTR} mod gated;\n{CONDITIONAL_DEREF_MEMBERS}\
            type Access = Wrapper;\ntrait Deref {{ fn deref(&self); }}\nimpl Deref for Access {{ fn deref(&self) {{}} }}\nimpl Access {{ fn deref(&self) {{}} fn deref_mut(&mut self) {{}} }}")),
        ("src/gated.rs", CONDITIONAL_DEREF_METHOD),
        ("src/target.rs", CONDITIONAL_DEREF_TARGET),
        ("src/entry.rs", &format!("use crate::Wrapper;\n{CONDITIONAL_DEREF_CALLS}")),
    ]);
    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "Resolved src/entry.rs#dot — Call v.pick@2:35",
        "Resolved src/entry.rs#Wrapper::own — Call self.pick@3:47",
        "Resolved @2 src/entry.rs#relay — Call dot@8:35, Call v.own@8:46",
    ]);
    repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::datum"), [
        "Resolved src/entry.rs#read — Usage v.datum@4:36",
        "Resolved src/entry.rs#write — Usage v.datum@5:35",
        "Resolved @2 src/entry.rs#relay — Call read@8:54",
    ]);
    repo.edit("src/lib.rs", "{ self.leaf }", "{ self.leaf + 1 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Inner::measure"), [
        "Resolved src/entry.rs#chained_call — Call v.inner.measure@7:50",
        "Resolved @2 src/entry.rs#relay — Call chained_call@8:75",
    ]);
    repo.write("src/gated.rs", "");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "Resolved dangling src/entry.rs#dot — Call v.pick@2:35",
        "Resolved dangling src/entry.rs#Wrapper::own — Call self.pick@3:47",
        "Resolved @2 src/entry.rs#relay — Call dot@8:35, Call v.own@8:46",
    ]);
}

#[test]
fn impl_self_alias_preserves_nominal_and_renamed_impl_headers() {
    for (aliases, owner) in [
        ("", "Wrapper"),
        ("use crate::Wrapper as Access;", "Access"),
        ("type First = Wrapper; type Access = First;", "Access"),
        ("mod types { pub type Access = crate::Wrapper; }", "types::Access"),
    ] {
        let impls = format!("{aliases}\n{}", CONDITIONAL_DEREF_IMPLS.replace("for Wrapper", &format!("for {owner}")));
        let repo = conditional_deref_repo_with(&impls);
        repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
        assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), CONDITIONAL_DEREF_DOT, "{owner}");
    }
}

#[test]
fn impl_self_alias_keeps_an_opaque_dereference_in_play() {
    for (aliases, owner) in [
        ("", "Wrapper"),
        ("type Access = Wrapper;", "Access"),
        ("mod types { pub type Access = crate::Wrapper; }", "types::Access"),
    ] {
        let impls = CONDITIONAL_DEREF_IMPLS
            .replace("core::ops::Deref", "platform::SmartAccess")
            .replace("for Wrapper", &format!("for {owner}"));
        let repo = conditional_deref_repo_with(&format!("{aliases}\n{impls}"));
        repo.write("Cargo.toml", format!("{CARGO}\n[features]\nalt = []\n\n[dependencies]\nplatform = {{ path = \"vendor/platform\" }}\n"));
        repo.write("vendor/platform/Cargo.toml", CARGO.replace("\"demo\"", "\"platform\""));
        repo.write("vendor/platform/src/lib.rs", "pub use core::ops::{Deref as SmartAccess, DerefMut as SmartAccessMut};");
        repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
        assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), CONDITIONAL_DEREF_DOT, "{owner}");
        repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
        assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::datum"), CONDITIONAL_DEREF_FIELD, "{owner}");
    }
}

#[test]
fn conditional_deref_repeated_intermediate_fields_do_not_prove_their_shared_type() {
    let repo = conditional_deref_repo();
    repo.edit("src/lib.rs", "    pub inner: Inner,", "    pub inner: Inner,\n    #[cfg(all(not(feature = \"alt\"), feature = \"extra\"))]\n    pub inner: Inner,");
    repo.edit("src/lib.rs", "{ self.leaf }", "{ self.leaf + 1 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Inner::measure"), [
        "NameOnly src/entry.rs#chained_call — Call v.inner.measure@7:50 (conditional_declaration)",
    ]);
}

#[test]
fn conditional_deref_limits_self_members_written_in_macro_arguments() {
    let repo = conditional_deref_repo();
    repo.write("src/entry.rs", r#"use crate::Wrapper;
macro_rules! expr { ($value:expr) => { $value } }
impl Wrapper {
    pub fn macro_call(&self) -> u8 { expr!(self.pick()) }
    pub fn macro_read(&self) -> u8 { expr!(self.datum) }
}
"#);
    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "NameOnly src/entry.rs#Wrapper::macro_call — Usage pick@4:49 (conditional_declaration)",
    ]);
    repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::datum"), [
        "NameOnly src/entry.rs#Wrapper::macro_read — Usage datum@5:49 (conditional_declaration)",
    ]);
}

#[test]
fn conditional_deref_preserves_the_proven_call_inside_its_gated_method() {
    let repo = conditional_deref_repo();
    repo.edit("src/lib.rs", "#[cfg(feature = \"alt\")] mod gated;", "mod gated;");
    repo.write("src/gated.rs", std::concat!(
        "impl crate::Wrapper {\n",
        "    #[cfg(feature = \"alt\")]\n",
        "    pub fn pick(&self, repeat: bool) -> u8 {\n",
        "        if repeat { self.pick(false) } else { 2 }\n",
        "    }\n",
        "}\n",
    ));
    repo.edit("src/target.rs", "pick(&self)", "pick(&self, _repeat: bool)");
    repo.write("src/entry.rs", "pub fn dot(v: &crate::Wrapper) -> u8 { v.pick(false) }");
    // Keep the method identity at the base and change only its body.
    repo.recommit();
    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "Established src/gated.rs#Wrapper::pick — Call self.pick@4:26",
        "NameOnly src/entry.rs#dot — Call v.pick@1:42 (conditional_declaration)",
    ]);
    repo.edit("src/target.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/target.rs", "pick"), [
        "NameOnly src/entry.rs#dot — Call v.pick@1:42 (conditional_declaration)",
    ]);
}

#[test]
fn impl_self_alias_keeps_blanket_standard_trait_receivers_in_play() {
    let repo = Repo::committed(&[
        ("Cargo.toml", &CARGO.replace("2021", "2024")),
        ("src/lib.rs", r#"pub mod entry;
pub struct Value;
type Alias = Value;
impl Value {
    pub fn into_future(&self) -> u8 { 1 }
    pub fn to_owned(&mut self) -> u8 { 2 }
    pub fn to_string(&mut self) -> u8 { 3 }
}
impl Clone for Alias { fn clone(&self) -> Self { Value } }
impl core::fmt::Display for Alias {
    fn fmt(&self, target: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { target.write_str("value") }
}
impl core::future::Future for Alias {
    type Output = u8;
    fn poll(self: core::pin::Pin<&mut Self>, _: &mut core::task::Context<'_>) -> core::task::Poll<u8> {
        core::task::Poll::Ready(2)
    }
}
"#),
        ("src/entry.rs", r#"use crate::Value;
pub fn dot(v: Value) -> impl core::future::Future<Output = u8> { v.into_future() }
pub fn qualified(v: &Value) -> u8 { Value::into_future(v) }
pub fn owned(mut v: Value) -> Value { v.to_owned() }
pub fn owned_qualified(v: &mut Value) -> u8 { Value::to_owned(v) }
pub fn string(mut v: Value) -> String { v.to_string() }
pub fn string_qualified(v: &mut Value) -> u8 { Value::to_string(v) }
"#),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    repo.edit("src/lib.rs", "{ 2 }", "{ 5 }");
    repo.edit("src/lib.rs", "{ 3 }", "{ 6 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::into_future"), [
        "Resolved src/entry.rs#qualified — Call Value::into_future@3:44",
        "NameOnly src/entry.rs#dot — Call v.into_future@2:68 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::to_owned"), [
        "Resolved src/entry.rs#owned_qualified — Call Value::to_owned@5:54",
        "NameOnly src/entry.rs#owned — Call v.to_owned@4:41 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::to_string"), [
        "Resolved src/entry.rs#string_qualified — Call Value::to_string@7:55",
        "NameOnly src/entry.rs#string — Call v.to_string@6:43 (multiple_member_candidates)",
    ]);
}

#[test]
fn impl_self_alias_can_supply_an_alternative_impl_of_the_selected_trait() {
    let repo = package(&[
        ("src/lib.rs", r#"pub mod entry;
#[cfg(feature = "alt")] mod gated;
#[cfg(not(feature = "alt"))] mod default;
pub struct Value;
mod picks { pub trait Picks { fn pick(&self) -> u8 { 1 } } }
pub use picks::Picks;
"#),
        ("src/default.rs", "type Alias = crate::Value;
impl crate::Picks for Alias {}"),
        ("src/gated.rs", "impl crate::Picks for crate::Value { fn pick(&self) -> u8 { 2 } }"),
        ("src/entry.rs", "use crate::{Picks, Value};
pub fn dot(v: &Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }"),
    ]);
    repo.edit("src/gated.rs", "{ 2 }", "{ 3 }");
    assert_eq!(availability_rows(&repo, "src/gated.rs", "pick"), [
        "NameOnly src/entry.rs#dot — Call v.pick@2:33 (conditional_declaration)",
        "NameOnly src/entry.rs#qualified — Call Value::pick@3:44 (conditional_declaration)",
    ]);
}

#[test]
fn impl_self_alias_fallbacks_are_visible_to_a_binary_from_its_library() {
    let repo = package(&[
        ("src/lib.rs", r#"pub struct Cursor(pub u8);
pub trait Picks { fn pick(self) -> u8 { 1 } }
type Alias = Cursor;
impl Picks for Alias {}
impl Iterator for Alias {
    type Item = ();
    fn next(&mut self) -> Option<()> {
        if self.0 == 0 { None } else { self.0 -= 1; Some(()) }
    }
}
impl Cursor {
    pub fn pick(&self) -> u8 { 2 }
    pub fn count(&self) -> usize { 20 }
}
"#),
        ("src/main.rs", r#"use demo::{Cursor, Picks};
fn default(v: Cursor) -> u8 { v.pick() }
fn count(v: Cursor) -> usize { v.count() }
fn qualified(v: &Cursor) -> (u8, usize) { (Cursor::pick(v), Cursor::count(v)) }
fn main() {}
"#),
    ]);
    repo.edit("src/lib.rs", "{ 2 }", "{ 4 }");
    repo.edit("src/lib.rs", "{ 20 }", "{ 21 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Cursor::pick"), [
        "Resolved src/main.rs#qualified — Call Cursor::pick@4:52",
        "NameOnly src/main.rs#default — Call v.pick@2:33 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Cursor::count"), [
        "Resolved src/main.rs#qualified — Call Cursor::count@4:69",
        "NameOnly src/main.rs#count — Call v.count@3:34 (multiple_member_candidates)",
    ]);
}

fn impl_self_alias_associated_repo(owner: &str) -> Repo {
    Repo::committed(&[
        ("Cargo.toml", &format!("{CARGO}\n[features]\nalt = []\n")),
        ("src/lib.rs", r#"pub mod entry;
#[cfg(feature = "alt")] mod gated;
pub struct Wrapper { pub datum: u8 }
pub struct Built { pub datum: u8 }
/// Supplies the fallback members.
pub trait Picks {
    fn pick(&self) -> u8;
    fn make() -> Self;
}
impl Picks for Wrapper {
    fn pick(&self) -> u8 { 1 }
    fn make() -> Self { Self { datum: 11 } }
}
"#),
        ("src/gated.rs", &format!(r#"type Alias = crate::Wrapper;
impl {owner} {{
    pub fn pick(&self) -> u8 {{ 2 }}
    pub fn make() -> crate::Built {{ crate::Built {{ datum: 21 }} }}
}}
"#)),
        ("src/entry.rs", r#"use crate::{Picks, Wrapper};
pub fn dot(v: &Wrapper) -> u8 { v.pick() }
pub fn qualified(v: &Wrapper) -> u8 { Wrapper::pick(v) }
impl Wrapper { pub fn own(&self) -> u8 { Self::pick(self) } }
pub fn field_read() -> u8 { let v = Wrapper::make(); v.datum }
pub fn relay(v: &Wrapper) -> u8 { dot(v) + qualified(v) + v.own() + field_read() }
"#),
    ])
}

#[test]
fn impl_self_alias_keeps_competing_inherent_and_trait_members_for_both_seeds() {
    for owner in ["Alias", "crate::Wrapper"] {
        let repo = impl_self_alias_associated_repo(owner);
        repo.edit("src/lib.rs", "{ 1 }", "{ 3 }");
        repo.edit("src/gated.rs", "{ 2 }", "{ 4 }");
        for file in ["src/lib.rs", "src/gated.rs"] {
            assert_eq!(availability_rows(&repo, file, "pick"), [
                "NameOnly src/entry.rs#dot — Call v.pick@2:35 (multiple_member_candidates)",
                "NameOnly src/entry.rs#qualified — Call Wrapper::pick@3:48 (multiple_member_candidates)",
                "NameOnly src/entry.rs#Wrapper::own — Call Self::pick@4:48 (multiple_member_candidates)",
            ], "{owner}, {file}");
        }
    }
}

#[test]
fn impl_self_alias_limits_constructor_result_and_preserves_direct_trait_clause() {
    for owner in ["Alias", "crate::Wrapper"] {
        let repo = impl_self_alias_associated_repo(owner);
        repo.edit("src/lib.rs", "datum: 11", "datum: 12");
        repo.edit("src/gated.rs", "datum: 21", "datum: 22");
        for file in ["src/lib.rs", "src/gated.rs"] {
            assert_eq!(availability_rows(&repo, file, "make"), [
                "NameOnly src/entry.rs#field_read — Call Wrapper::make@5:46 (multiple_member_candidates)",
            ], "{owner}, {file}");
        }
        repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
        assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::datum"), [
            "Established src/lib.rs#Wrapper::make — Usage Self { datum@12:32",
            "NameOnly src/entry.rs#field_read — Usage v.datum@5:56 (unwritten_receiver_type)",
        ], "{owner}");
        repo.edit("src/lib.rs", "Supplies the fallback members.", "Supplies default alternatives.");
        let mut clause_request = request(repo.path(), 1);
        clause_request.selection.inputs.push("src/lib.rs".into());
        let report = tree_hugger::blast_radius(clause_request).unwrap();
        assert_eq!(dependents(&report, "Picks"), [
            "Established src/lib.rs#Wrapper — Implements Picks@10:6",
        ], "{owner}");
    }
}

#[test]
fn impl_self_alias_keeps_authored_trait_members_and_defaults_as_candidates() {
    for (owner, authored) in [("Alias", true), ("Alias", false), ("crate::Wrapper", true), ("crate::Wrapper", false)] {
        let body = if authored { "fn pick(&self) -> u8 { 2 }" } else { "" };
        let repo = package(&[
            ("src/lib.rs", "pub mod entry; pub mod picks; mod supplied;\npub struct Wrapper;"),
            ("src/picks.rs", "pub trait Picks { fn pick(&self) -> u8 { 1 } }"),
            ("src/supplied.rs", &format!("type Alias = crate::Wrapper;\nimpl crate::picks::Picks for {owner} {{ {body} }}")),
            ("src/entry.rs", "use crate::{picks::Picks, Wrapper};
pub fn dot(v: &Wrapper) -> u8 { v.pick() }
pub fn qualified(v: &Wrapper) -> u8 { Wrapper::pick(v) }
pub fn relay(v: &Wrapper) -> u8 { dot(v) + qualified(v) }
"),
        ]);
        let file = if authored {
            repo.edit("src/supplied.rs", "{ 2 }", "{ 3 }");
            "src/supplied.rs"
        } else {
            repo.edit("src/picks.rs", "{ 1 }", "{ 4 }");
            "src/picks.rs"
        };
        let rows = availability_rows(&repo, file, "pick");
        if owner == "crate::Wrapper" && authored {
            assert_eq!(rows, [
                "Resolved src/entry.rs#dot — Call v.pick@2:35",
                "Resolved src/entry.rs#qualified — Call Wrapper::pick@3:48",
                "Resolved @2 src/entry.rs#relay — Call dot@4:35, Call qualified@4:44",
            ]);
        } else {
            assert_eq!(rows, [
                "NameOnly src/entry.rs#dot — Call v.pick@2:35 (multiple_member_candidates)",
                "NameOnly src/entry.rs#qualified — Call Wrapper::pick@3:48 (multiple_member_candidates)",
            ], "{owner}, authored={authored}");
        }
    }
}

#[test]
fn impl_self_alias_keeps_standard_trait_defaults_at_live_and_removed_member_sites() {
    let inherent = "impl Cursor { pub fn count(&self) -> usize { 20 } }";
    let caller = "use crate::Cursor;
pub fn dot(v: Cursor) -> usize { v.count() }
pub fn relay(v: Cursor) -> usize { dot(v) }
";
    let root = r#"pub mod entry;
pub struct Cursor(pub u8);
type Alias = Cursor;
impl Iterator for Alias {
    type Item = ();
    fn next(&mut self) -> Option<()> {
        if self.0 == 0 { None } else { self.0 -= 1; Some(()) }
    }
}
"#;
    let repo = package(&[
        ("src/lib.rs", &format!("{root}{inherent}")),
        ("src/entry.rs", &format!("{caller}pub fn qualified(v: &Cursor) -> usize {{ Cursor::count(v) }}")),
    ]);
    repo.edit("src/lib.rs", "{ 20 }", "{ 21 }");
    let dot = "NameOnly src/entry.rs#dot — Call v.count@2:36 (multiple_member_candidates)";
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "Resolved src/entry.rs#qualified — Call Cursor::count@4:49", dot,
    ]);
    repo.write("src/lib.rs", root);
    repo.write("src/entry.rs", caller);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [dot]);
}

#[test]
fn impl_self_alias_limits_a_qualified_call_outside_the_nominal_impl_gate() {
    let repo = Repo::committed(&[
        ("Cargo.toml", &format!("{CARGO}\n[features]\nalt = []\n")),
        ("src/lib.rs", r#"pub struct Wrapper;
type Alias = Wrapper;
#[cfg(feature = "alt")]
impl Wrapper {
    pub fn pick(&self) -> u8 { 1 }
    pub fn inside(&self) -> u8 { Self::pick(self) }
}
#[cfg(not(feature = "alt"))]
impl Alias { pub fn pick(&self) -> u8 { 2 } }
pub fn qualified(v: &Wrapper) -> u8 { Wrapper::pick(v) }
pub fn relay(v: &Wrapper) -> u8 { qualified(v) }
pub struct Other;
impl Other { pub fn pick(&self) -> u8 { 7 } }
pub fn pick() -> u8 { 8 }
"#),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 3 }");
    repo.edit("src/lib.rs", "{ 2 }", "{ 4 }");
    repo.edit("src/lib.rs", "{ 7 }", "{ 9 }");
    repo.edit("src/lib.rs", "{ 8 }", "{ 10 }");
    let outside = "NameOnly src/lib.rs#qualified — Call Wrapper::pick@10:48 (conditional_declaration)";
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::pick"), [
        "Established src/lib.rs#Wrapper::inside — Call Self::pick@6:40",
        outside,
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Alias::pick"), [outside]);
    assert!(availability_rows(&repo, "src/lib.rs", "Other::pick").is_empty());
    let report = run(repo.path());
    let free = report.entries.iter().find_map(|entry| match entry {
        BlastEntry::Symbol(symbol) if symbol.change.qualified_name == "pick" => symbol.dependents.as_ref(),
        _ => None,
    }).expect("a changed free function");
    assert!(free.dependents.is_empty());
}

#[test]
fn impl_self_alias_limits_a_qualified_call_outside_a_member_gate() {
    let repo = Repo::committed(&[
        ("Cargo.toml", &format!("{CARGO}\n[features]\nalt = []\n")),
        ("src/lib.rs", r#"pub struct Wrapper;
type Alias = Wrapper;
impl Wrapper {
    #[cfg(feature = "alt")]
    pub fn pick(&self, again: bool) -> u8 {
        if again { Self::pick(self, false) } else { 1 }
    }
    pub fn outside(&self) -> u8 { Self::pick(self, false) }
}
#[cfg(not(feature = "alt"))]
impl Alias { pub fn pick(&self, _: bool) -> u8 { 2 } }
"#),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 3 }");
    repo.edit("src/lib.rs", "{ 2 }", "{ 4 }");
    let outside = "NameOnly src/lib.rs#Wrapper::outside — Call Self::pick@8:41 (conditional_declaration)";
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Wrapper::pick"), [
        "Established src/lib.rs#Wrapper::pick — Call Self::pick@6:26",
        outside,
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Alias::pick"), [outside]);
}

const SAME_TRAIT_ROOT: &str = "mod other;
pub mod entry;
pub struct Value;
/// Method dispatch control.
pub trait Picks { fn pick(&self) -> u8 { 2 } }
impl Picks for Value { fn pick(&self) -> u8 { 1 } }
impl Value { pub fn own(&self) -> u8 { self.pick() } }
";
const SAME_TRAIT_CALLS: &str = "use crate::{Picks, Value};
pub fn dot(v: &&Value) -> u8 { v.pick() }
pub fn shallower(v: &Value) -> u8 { v.pick() }
pub fn qualified(v: &Value) -> u8 { Value::pick(v) }
pub fn relay(v: &&Value) -> u8 { dot(v) }
";
const SAME_TRAIT_ALIASED_IMPL: &str = "use crate::{Picks, Value};
type Alias<'a> = &'a Value;
impl Picks for Alias<'_> { fn pick(&self) -> u8 { 3 } }
";
const SAME_TRAIT_DIRECT_IMPL: &str = "use crate::{Picks, Value};
impl Picks for &Value { fn pick(&self) -> u8 { 3 } }
";
const SAME_TRAIT_LIMITED_DOT: &str = "NameOnly src/entry.rs#dot — Call v.pick@2:34 (multiple_member_candidates)";

fn earlier_same_trait_package(alternate: &str) -> Repo {
    package(&[("src/lib.rs", SAME_TRAIT_ROOT), ("src/other.rs", alternate), ("src/entry.rs", SAME_TRAIT_CALLS)])
}

fn check_earlier_same_trait_package(alternate: &str) {
    let repo = earlier_same_trait_package(alternate);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "Established src/lib.rs#Value::own — Call self.pick@7:45",
        "Resolved src/entry.rs#shallower — Call v.pick@3:39",
        "Resolved src/entry.rs#qualified — Call Value::pick@4:44",
        SAME_TRAIT_LIMITED_DOT,
    ]);
    if alternate.contains("{ 3 }") {
        repo.edit("src/other.rs", "{ 3 }", "{ 5 }");
        assert_eq!(availability_rows(&repo, "src/other.rs", "pick"), [SAME_TRAIT_LIMITED_DOT]);
    }
}

#[test]
fn earlier_same_trait_alias_is_possible_for_both_authored_seeds() {
    check_earlier_same_trait_package(SAME_TRAIT_ALIASED_IMPL);
}

#[test]
fn earlier_same_trait_direct_reference_is_possible_for_both_authored_seeds() {
    check_earlier_same_trait_package(SAME_TRAIT_DIRECT_IMPL);
}

#[test]
fn earlier_same_trait_import_renamed_reference_is_possible_for_both_authored_seeds() {
    check_earlier_same_trait_package("use crate::{Picks, Value as Alias};
impl Picks for &Alias { fn pick(&self) -> u8 { 3 } }");
}

#[test]
fn earlier_same_trait_omitted_package_method_keeps_its_default_possible() {
    check_earlier_same_trait_package("use crate::{Picks, Value};
impl Picks for &Value {}");
}

#[test]
fn earlier_same_trait_no_alternative_proves_the_dot_and_its_relay() {
    let repo = earlier_same_trait_package("");
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "Established src/lib.rs#Value::own — Call self.pick@7:45",
        "Resolved src/entry.rs#dot — Call v.pick@2:34",
        "Resolved src/entry.rs#shallower — Call v.pick@3:39",
        "Resolved src/entry.rs#qualified — Call Value::pick@4:44",
        "Resolved @2 src/entry.rs#relay — Call dot@5:34",
    ]);
}

const SAME_TRAIT_ITERATOR_ROOT: &str = "mod other;
pub mod entry;
pub struct Value;
impl Iterator for Value {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
    fn count(self) -> usize { 1 }
}
";
const SAME_TRAIT_ITERATOR_CALLS: &str = "use crate::Value;
pub fn dot(v: &Value) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
pub fn relay(v: &Value) -> usize { dot(v) }
";
const SAME_TRAIT_COUNT_DOT: &str = "NameOnly src/entry.rs#dot — Call v.count@2:36 (multiple_member_candidates)";

fn check_earlier_same_trait_iterator(header: &str, alias: &str) {
    let repo = package(&[
        ("src/lib.rs", SAME_TRAIT_ITERATOR_ROOT),
        ("src/entry.rs", SAME_TRAIT_ITERATOR_CALLS),
        ("src/other.rs", &format!("use crate::Value;\n{alias}
impl Iterator for {header} {{
    type Item = u8;
    fn next(&mut self) -> Option<u8> {{ None }}
}}
")),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "Resolved src/entry.rs#qualified — Call Value::count@3:46",
        SAME_TRAIT_COUNT_DOT,
    ]);
    repo.write("src/lib.rs", "mod other;
pub mod entry;
pub struct Value;
");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "Resolved dangling src/entry.rs#qualified — Call Value::count@3:46",
        SAME_TRAIT_COUNT_DOT,
    ]);
    repo.write("src/other.rs", "");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "Resolved dangling src/entry.rs#qualified — Call Value::count@3:46",
        SAME_TRAIT_COUNT_DOT,
    ]);
}

#[test]
fn earlier_same_trait_iterator_default_and_pinned_alias_route() {
    check_earlier_same_trait_iterator("Alias<'_>", "type Alias<'a> = &'a Value;");
}

#[test]
fn earlier_same_trait_iterator_default_and_pinned_direct_route() {
    check_earlier_same_trait_iterator("&Value", "");
}

#[test]
fn earlier_same_trait_authored_into_iterator_is_possible_for_both_seeds() {
    let repo = package(&[
        ("src/lib.rs", "mod other;
pub mod entry;
pub struct Value;
impl IntoIterator for Value {
    type Item = u8;
    type IntoIter = std::iter::Once<u8>;
    fn into_iter(self) -> Self::IntoIter { std::iter::once(1) }
}"),
        ("src/other.rs", "use crate::Value;
impl IntoIterator for &Value {
    type Item = u8;
    type IntoIter = std::iter::Once<u8>;
    fn into_iter(self) -> Self::IntoIter { std::iter::once(2) }
}"),
        ("src/entry.rs", "use crate::Value;
pub fn dot(v: &Value) -> impl Iterator<Item = u8> { v.into_iter() }
pub fn relay(v: &Value) -> impl Iterator<Item = u8> { dot(v) }
pub fn owned(v: Value) -> impl Iterator<Item = u8> { v.into_iter() }
pub fn qualified(v: Value) -> impl Iterator<Item = u8> { Value::into_iter(v) }
"),
    ]);
    repo.edit("src/lib.rs", "once(1)", "once(4)");
    repo.edit("src/other.rs", "once(2)", "once(5)");
    let dot = "NameOnly src/entry.rs#dot — Call v.into_iter@2:55 (multiple_member_candidates)";
    assert_eq!(availability_rows(&repo, "src/lib.rs", "into_iter"), [
        "Resolved src/entry.rs#owned — Call v.into_iter@4:56",
        "Resolved src/entry.rs#qualified — Call Value::into_iter@5:65",
        dot,
    ]);
    assert_eq!(availability_rows(&repo, "src/other.rs", "into_iter"), [dot]);
}

#[test]
fn earlier_same_trait_pinned_package_route_cannot_dangle_or_reach_relay() {
    let repo = earlier_same_trait_package(SAME_TRAIT_ALIASED_IMPL);
    repo.edit("src/lib.rs", "impl Picks for Value { fn pick(&self) -> u8 { 1 } }\n", "");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "Resolved dangling src/entry.rs#qualified — Call Value::pick@4:44",
        SAME_TRAIT_LIMITED_DOT,
        "NameOnly src/entry.rs#shallower — Call v.pick@3:39 (multiple_member_candidates)",
        "NameOnly src/lib.rs#Value::own — Call self.pick@6:45 (multiple_member_candidates)",
    ]);
    repo.write("src/other.rs", "");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "Established dangling src/lib.rs#Value::own — Call self.pick@6:45",
        "Resolved dangling src/entry.rs#shallower — Call v.pick@3:39",
        "Resolved dangling src/entry.rs#qualified — Call Value::pick@4:44",
        SAME_TRAIT_LIMITED_DOT,
    ]);
}

#[test]
fn earlier_same_trait_arguments_can_select_a_distinct_impl_for_the_same_receiver() {
    let repo = package(&[
        ("src/lib.rs", "mod other;
pub mod entry;
pub struct Value;
pub trait Picks<T> { fn pick(&self) -> T; }
impl Picks<u8> for Value { fn pick(&self) -> u8 { 1 } }
"),
        ("src/other.rs", "use crate::{Picks, Value};
type Alias = Value;
impl Picks<u16> for Alias { fn pick(&self) -> u16 { 2 } }
"),
        ("src/entry.rs", "use crate::{Picks, Value};
pub fn dot(v: &Value) -> u16 { v.pick() }
pub fn qualified(v: &Value) -> u16 { Value::pick(v) }
pub fn relay(v: &Value) -> u16 { dot(v) + qualified(v) }
"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    repo.edit("src/other.rs", "{ 2 }", "{ 5 }");
    for file in ["src/lib.rs", "src/other.rs"] {
        assert_eq!(availability_rows(&repo, file, "pick"), [
            "NameOnly src/entry.rs#dot — Call v.pick@2:34 (multiple_member_candidates)",
            "NameOnly src/entry.rs#qualified — Call Value::pick@3:45 (multiple_member_candidates)",
        ]);
    }
}

#[test]
fn earlier_same_trait_standard_default_can_use_distinct_trait_arguments() {
    let repo = package(&[
        ("src/lib.rs", "mod other;
pub mod entry;
pub struct Value;
impl PartialEq<u8> for Value {
    fn eq(&self, _: &u8) -> bool { true }
    fn ne(&self, _: &u8) -> bool { false }
}
"),
        ("src/other.rs", "use crate::Value;
type Alias = Value;
impl PartialEq<u16> for Alias {
    fn eq(&self, _: &u16) -> bool { false }
}
"),
        ("src/entry.rs", "use crate::Value;
pub fn qualified(v: &Value, other: &u16) -> bool { Value::ne(v, other) }
pub fn relay(v: &Value, other: &u16) -> bool { qualified(v, other) }
"),
    ]);
    repo.edit("src/lib.rs", "{ false }", "{ true }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "ne"), [
        "NameOnly src/entry.rs#qualified — Call Value::ne@2:59 (multiple_member_candidates)",
    ]);
}

#[test]
fn earlier_same_trait_mutable_wrapper_and_field_receivers_are_limited() {
    let repo = package(&[
        ("src/lib.rs", SAME_TRAIT_ROOT),
        ("src/other.rs", "use crate::{Picks, Value};
impl Picks for &mut Value { fn pick(&self) -> u8 { 3 } }
impl Picks for Box<Value> { fn pick(&self) -> u8 { 4 } }
"),
        ("src/entry.rs", "use crate::{Picks, Value};
pub struct Holder { pub value: Box<Value> }
pub fn mutable(v: &mut Value) -> u8 { v.pick() }
pub fn boxed(v: Box<Value>) -> u8 { v.pick() }
pub fn field(v: &Holder) -> u8 { v.value.pick() }
pub fn relay(v: &Holder) -> u8 { field(v) }
"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 5 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "Established src/lib.rs#Value::own — Call self.pick@7:45",
        "NameOnly src/entry.rs#mutable — Call v.pick@3:41 (multiple_member_candidates)",
        "NameOnly src/entry.rs#boxed — Call v.pick@4:39 (multiple_member_candidates)",
        "NameOnly src/entry.rs#field — Call v.value.pick@5:42 (multiple_member_candidates)",
    ]);
}

#[test]
fn earlier_same_trait_self_and_macro_self_keep_their_written_evidence() {
    let repo = package(&[
        ("src/lib.rs", r#"mod other;
pub struct Value;
pub trait Picks { fn pick(self) -> u8; }
impl Picks for Value { fn pick(self) -> u8 { 1 } }
macro_rules! expr { ($value:expr) => { $value }; }
impl Value {
    pub fn own(&self) -> u8 { self.pick() }
    pub fn macro_own(&self) -> u8 { expr!(self.pick()) }
}
"#),
        ("src/other.rs", "use crate::{Picks, Value};
impl Picks for &Value { fn pick(self) -> u8 { 3 } }"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "NameOnly src/lib.rs#Value::own — Call self.pick@7:36 (multiple_member_candidates)",
        "NameOnly src/lib.rs#Value::macro_own — Usage pick@8:48 (multiple_member_candidates)",
    ]);
}

#[test]
fn earlier_same_trait_caller_in_the_impl_file_and_companion_binary() {
    let repo = package(&[
        ("src/lib.rs", &format!("{SAME_TRAIT_ROOT}pub fn same(v: &&Value) -> u8 {{ v.pick() }}
pub fn relay(v: &&Value) -> u8 {{ same(v) }}
")),
        ("src/entry.rs", ""),
        ("src/other.rs", SAME_TRAIT_ALIASED_IMPL),
        ("src/main.rs", "use demo::{Picks, Value};
fn dot(v: &&Value) -> u8 { v.pick() }
fn relay(v: &&Value) -> u8 { dot(v) }
fn main() {}
"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "pick"), [
        "Established src/lib.rs#Value::own — Call self.pick@7:45",
        "NameOnly src/lib.rs#same — Call v.pick@8:35 (multiple_member_candidates)",
        "NameOnly src/main.rs#dot — Call v.pick@2:30 (multiple_member_candidates)",
    ]);
}

#[test]
fn earlier_same_trait_does_not_change_written_trait_clauses() {
    let repo = earlier_same_trait_package(SAME_TRAIT_ALIASED_IMPL);
    repo.edit("src/lib.rs", "Method dispatch control.", "Method receiver control.");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Picks"), [
        "Established src/lib.rs#Value — Implements Picks@6:6",
        "Resolved src/other.rs#[1:4] — Implements Picks@3:6",
    ]);
}

#[test]
fn earlier_same_trait_does_not_change_constructor_or_field_lookup() {
    let repo = package(&[
        ("src/lib.rs", "mod other;
pub mod entry;
pub struct Value { pub datum: u8 }
pub trait Makes { fn make() -> Self; }
impl Makes for Value { fn make() -> Self { Self { datum: 1 } } }
"),
        ("src/other.rs", "use crate::{Makes, Value};
type Wrapper = Box<Value>;
impl Makes for Wrapper { fn make() -> Self { Box::new(Value { datum: 2 }) } }
"),
        ("src/entry.rs", "use crate::{Makes, Value};
pub fn read() -> u8 { let v = Value::make(); v.datum }
pub fn write(v: &mut Value) { v.datum = 3; }
pub fn pattern(v: Value) -> u8 { let Value { datum } = v; datum }
"),
    ]);
    repo.edit("src/lib.rs", "datum: 1", "datum: 4");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "make"), [
        "Resolved src/entry.rs#read — Call Value::make@2:38",
    ]);
    repo.edit("src/lib.rs", "pub datum: u8", "pub datum: core::primitive::u8");
    let mut req = request(repo.path(), 1);
    req.selection.inputs.push("src/lib.rs".into());
    let report = tree_hugger::blast_radius(req).unwrap();
    assert_eq!(dependents(&report, "Value::datum"), [
        "Established src/lib.rs#Value::make — Usage Self { datum@5:51",
        "Resolved src/entry.rs#read — Usage v.datum@2:48",
        "Resolved src/entry.rs#write — Usage v.datum@3:33",
        "Resolved src/entry.rs#pattern — Usage Value { datum@4:46",
        "Resolved src/other.rs#Wrapper::make — Usage Value { datum@3:63",
    ]);
    let datum = symbol(&report, "Value::datum");
    let roles: Vec<_> = datum.dependents.as_ref().unwrap().dependents.iter()
        .flat_map(|row| row.evidence.iter().map(|site| site.field_access.unwrap()))
        .collect();
    use tree_hugger::shared::FieldAccess::{Initializer, Pattern, Read, Write};
    assert_eq!(roles, [Initializer, Read, Write, Pattern, Initializer]);
}

fn check_earlier_same_trait_partial_ord(alternate: &str, derive: &str, operand: &str, direct_column: u32) {
    let repo = package(&[
        ("src/lib.rs", &format!("mod other;
pub mod entry;
{derive}pub struct Value;
impl PartialEq<u8> for Value {{ fn eq(&self, _: &u8) -> bool {{ true }} }}
impl PartialOrd<u8> for Value {{
    fn partial_cmp(&self, _: &u8) -> Option<core::cmp::Ordering> {{ None }}
    fn lt(&self, _: &u8) -> bool {{ false }}
}}
")),
        ("src/other.rs", alternate),
        ("src/entry.rs", &format!("use crate::Value;
pub fn direct(v: &Value, other: &{operand}) -> bool {{ Value::lt(v, other) }}
pub fn dot(v: Value, other: &{operand}) -> bool {{ v.lt(other) }}
")),
    ]);
    repo.edit("src/lib.rs", "{ false }", "{ true }");
    let dot_column = direct_column - 9;
    let rows = if alternate.is_empty() && derive.is_empty() {
        [
            format!("Resolved src/entry.rs#direct — Call Value::lt@2:{direct_column}"),
            format!("Resolved src/entry.rs#dot — Call v.lt@3:{dot_column}"),
        ]
    } else {
        [
            format!("NameOnly src/entry.rs#direct — Call Value::lt@2:{direct_column} (multiple_member_candidates)"),
            format!("NameOnly src/entry.rs#dot — Call v.lt@3:{dot_column} (multiple_member_candidates)"),
        ]
    };
    assert_eq!(availability_rows(&repo, "src/lib.rs", "lt"), rows);
}

#[test]
fn earlier_same_trait_placed_standard_default_can_use_distinct_trait_arguments() {
    check_earlier_same_trait_partial_ord("use crate::Value;
impl PartialEq<u16> for Value { fn eq(&self, _: &u16) -> bool { false } }
impl PartialOrd<u16> for Value {
    fn partial_cmp(&self, _: &u16) -> Option<core::cmp::Ordering> { None }
}
", "", "u16", 56);
}

#[test]
fn earlier_same_trait_derived_standard_method_can_use_distinct_trait_arguments() {
    check_earlier_same_trait_partial_ord("", "#[derive(PartialEq, PartialOrd)]\n", "Value", 58);
}

#[test]
fn earlier_same_trait_single_placed_impl_does_not_compete_with_itself() {
    check_earlier_same_trait_partial_ord("", "", "u8", 55);
}

#[test]
fn earlier_same_trait_an_explicit_reference_alias_keeps_its_possible_impl() {
    let repo = earlier_same_trait_package(SAME_TRAIT_ALIASED_IMPL);
    repo.write("src/other.rs", SAME_TRAIT_ALIASED_IMPL.replace("type Alias", "pub type Alias").replace("{ 3 }", "{ 5 }"));
    repo.write("src/entry.rs", format!("{SAME_TRAIT_CALLS}pub fn named(v: &&Value) -> u8 {{ crate::other::Alias::pick(v) }}\n"));
    assert_eq!(availability_rows(&repo, "src/other.rs", "pick"), [
        SAME_TRAIT_LIMITED_DOT,
        "NameOnly src/entry.rs#named — Call crate::other::Alias::pick@6:55 (unsupported_form)",
    ]);
}

const STANDARD_ITERATOR_ROOT: &str = "pub mod entry;
#[derive(Clone, Copy)]
pub struct Value;
impl Iterator for Value {
    type Item = u8;
    fn next(&mut self) -> Option<u8> { None }
    fn count(self) -> usize { 1 }
    fn last(self) -> Option<u8> { Some(1) }
    fn size_hint(&self) -> (usize, Option<usize>) { (1, None) }
}
";

#[test]
fn standard_iterator_dispatch_ranks_wrappers_before_the_nominal_override() {
    let repo = package(&[
        ("src/lib.rs", &format!(r#"{STANDARD_ITERATOR_ROOT}
macro_rules! expr {{ ($value:expr) => {{ $value }}; }}
impl Value {{
    pub fn own(&mut self) -> usize {{ self.count() }}
    pub fn macro_own(&mut self) -> usize {{ expr!(self.count()) }}
    pub fn boxed_own(self: Box<Self>) -> usize {{ self.count() }}
}}
pub fn same(v: &mut Value) -> usize {{ v.count() }}
"#)),
        ("src/entry.rs", "use crate::Value;
pub struct Holder { pub iter: Box<Value> }
pub fn dot(v: &mut Value) -> usize { v.count() }
pub fn boxed(v: Box<Value>) -> usize { v.count() }
pub fn qualified_box(v: std::boxed::Box<Value>) -> usize { v.count() }
pub fn nested(v: &mut Box<Value>) -> usize { v.count() }
pub fn typed(v: Value) -> usize { let v: Box<Value> = Box::new(v); v.count() }
pub fn reborrow(v: &mut Value) -> usize { (&mut *v).count() }
pub fn field(holder: Holder) -> usize { holder.iter.count() }
pub fn owned(v: Value) -> usize { v.count() }
pub fn dereferenced(v: Box<Value>) -> usize { (*v).count() }
pub fn shared(v: &Value) -> usize { v.count() }
pub fn rc(v: std::rc::Rc<Value>) -> usize { v.count() }
pub fn arc(v: std::sync::Arc<Value>) -> usize { v.count() }
pub fn mixed(v: Box<std::rc::Rc<Value>>) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
pub fn wrapped(v: Box<Value>) -> usize { Box::count(v) }
pub fn wrapped_trait(v: &mut Value) -> usize { <&mut Value as Iterator>::count(v) }
pub fn next_borrow(v: &mut Value) -> Option<u8> { v.next() }
pub fn next_box(mut v: Box<Value>) -> Option<u8> { v.next() }
pub fn next_nested(v: &mut Box<Value>) -> Option<u8> { v.next() }
pub fn next_reborrow(mut v: &mut Value) -> Option<u8> { (&mut v).next() }
pub fn last_borrow(v: &mut Value) -> Option<u8> { v.last() }
pub fn last_box(v: Box<Value>) -> Option<u8> { v.last() }
pub fn last_owned(v: Value) -> Option<u8> { v.last() }
pub fn rc_box(v: std::rc::Rc<Box<Value>>) -> (usize, Option<usize>) { v.size_hint() }
pub fn box_rc(v: Box<std::rc::Rc<Value>>) -> (usize, Option<usize>) { v.size_hint() }
"),
        ("src/main.rs", "use demo::Value;
fn dot(v: &mut Value) -> usize { v.count() }
fn main() {}
"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    repo.edit("src/lib.rs", "{ None }", "{ Some(4) }");
    repo.edit("src/lib.rs", "{ Some(1) }", "{ Some(4) }");
    repo.edit("src/lib.rs", "(1, None)", "(2, None)");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "Resolved src/entry.rs#owned — Call v.count@10:37",
        "Resolved src/entry.rs#dereferenced — Call (*v).count@11:52",
        "Resolved src/entry.rs#shared — Call v.count@12:39",
        "Resolved src/entry.rs#rc — Call v.count@13:47",
        "Resolved src/entry.rs#arc — Call v.count@14:51",
        "Resolved src/entry.rs#mixed — Call v.count@15:55",
        "Resolved src/entry.rs#qualified — Call Value::count@16:46",
        "NameOnly src/entry.rs#dot — Call v.count@3:40 (multiple_member_candidates)",
        "NameOnly src/entry.rs#boxed — Call v.count@4:42 (multiple_member_candidates)",
        "NameOnly src/entry.rs#qualified_box — Call v.count@5:62 (multiple_member_candidates)",
        "NameOnly src/entry.rs#nested — Call v.count@6:48 (multiple_member_candidates)",
        "NameOnly src/entry.rs#typed — Call v.count@7:70 (multiple_member_candidates)",
        "NameOnly src/entry.rs#reborrow — Call (&mut *v).count@8:53 (multiple_member_candidates)",
        "NameOnly src/entry.rs#field — Call holder.iter.count@9:53 (multiple_member_candidates)",
        "NameOnly src/entry.rs#wrapped — Call Box::count@17:47 (outside_scope)",
        "NameOnly src/entry.rs#wrapped_trait — Call <&mut Value as Iterator>::count@18:74 (unsupported_form)",
        "NameOnly src/lib.rs#Value::own — Call self.count@14:43 (multiple_member_candidates)",
        "NameOnly src/lib.rs#Value::macro_own — Usage count@15:55 (multiple_member_candidates)",
        "NameOnly src/lib.rs#Value::boxed_own — Call self.count@16:55 (multiple_member_candidates)",
        "NameOnly src/lib.rs#same — Call v.count@18:41 (multiple_member_candidates)",
        "NameOnly src/main.rs#dot — Call v.count@2:36 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "next"), [
        "Resolved src/entry.rs#next_borrow — Call v.next@19:53",
        "NameOnly src/entry.rs#next_box — Call v.next@20:54 (multiple_member_candidates)",
        "NameOnly src/entry.rs#next_nested — Call v.next@21:58 (multiple_member_candidates)",
        "NameOnly src/entry.rs#next_reborrow — Call (&mut v).next@22:66 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "last"), [
        "Resolved src/entry.rs#last_owned — Call v.last@25:47",
        "NameOnly src/entry.rs#last_borrow — Call v.last@23:53 (multiple_member_candidates)",
        "NameOnly src/entry.rs#last_box — Call v.last@24:50 (multiple_member_candidates)",
    ]);

    assert_eq!(availability_rows(&repo, "src/lib.rs", "size_hint"), [
        "Resolved src/entry.rs#box_rc — Call v.size_hint@27:73",
        "NameOnly src/entry.rs#rc_box — Call v.size_hint@26:73 (multiple_member_candidates)",
    ]);

    repo.edit("src/entry.rs", "pub iter: Box<Value>", "pub iter: std::boxed::Box<Value>");
    assert_eq!(availability_rows(&repo, "src/entry.rs", "Holder::iter"), [
        "Established src/entry.rs#field — Usage holder.iter@9:48",
    ]);
}

#[test]
fn standard_iterator_removal_keeps_the_live_default_and_limits_pinned_dot_proof() {
    let repo = package(&[
        ("src/lib.rs", STANDARD_ITERATOR_ROOT),
        ("src/entry.rs", "use crate::Value;
pub fn dot(v: &mut Value) -> usize { v.count() }
pub fn qualified(v: Value) -> usize { Value::count(v) }
pub fn relay(v: &mut Value) -> usize { dot(v) }
"),
    ]);
    const DOT: &str = "NameOnly src/entry.rs#dot — Call v.count@2:40 (multiple_member_candidates)";
    repo.edit("src/lib.rs", "    fn count(self) -> usize { 1 }\n", "");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        DOT,
        "NameOnly src/entry.rs#qualified — Call Value::count@3:46 (multiple_member_candidates)",
    ]);
    repo.write("src/lib.rs", "pub mod entry;\n#[derive(Clone, Copy)]\npub struct Value;\n");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "count"), [
        "Resolved dangling src/entry.rs#qualified — Call Value::count@3:46",
        DOT,
    ]);
}

#[test]
fn standard_iterator_and_the_distinct_trait_are_both_possible_candidates() {
    let repo = package(&[
        ("src/lib.rs", &format!("pub mod alternate;\n{STANDARD_ITERATOR_ROOT}")),
        ("src/alternate.rs", "use crate::Value;
pub trait Counts { fn count(&self) -> usize; }
impl Counts for Value { fn count(&self) -> usize { 2 } }
"),
        ("src/entry.rs", "use crate::{alternate::Counts, Value};
pub fn dot(v: &mut Value) -> usize { v.count() }
"),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 4 }");
    repo.edit("src/alternate.rs", "{ 2 }", "{ 5 }");
    for file in ["src/lib.rs", "src/alternate.rs"] {
        assert_eq!(availability_rows(&repo, file, "count"), [
            "NameOnly src/entry.rs#dot — Call v.count@2:40 (multiple_member_candidates)",
        ]);
    }
}

#[test]
fn standard_iterator_wrappers_compete_even_with_other_prelude_traits_hidden() {
    let repo = package(&[("src/lib.rs", "#![no_implicit_prelude]
extern crate std;
pub struct Value(bool);
impl std::iter::Iterator for Value {
    type Item = u8;
    fn next(&mut self) -> std::option::Option<u8> { std::option::Option::None }
}
impl std::iter::DoubleEndedIterator for Value {
    fn next_back(&mut self) -> std::option::Option<u8> {
        let mut v: std::boxed::Box<Value> = std::boxed::Box::new(Value(false));
        v.rfind(|_| true)
    }
    fn rfind<P: std::ops::FnMut(&u8) -> bool>(&mut self, _: P) -> std::option::Option<u8> { std::option::Option::Some(1) }
}
impl std::iter::ExactSizeIterator for Value {
    fn len(&self) -> usize {
        if self.0 {
            let v: std::boxed::Box<Value> = std::boxed::Box::new(Value(false));
            let mut inner = Value(false);
            let borrowed: &mut Value = &mut inner;
            v.len() + borrowed.len()
        } else { 1 }
    }
}
")]);
    repo.edit("src/lib.rs", "Some(1)", "Some(4)");
    repo.edit("src/lib.rs", "else { 1 }", "else { 4 }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "rfind"), [
        "NameOnly src/lib.rs#Value::next_back — Call v.rfind@11:11 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "len"), [
        "NameOnly src/lib.rs#Value::len — Call v.len@21:15 (multiple_member_candidates), Call borrowed.len@21:32 (multiple_member_candidates)",
    ]);
}

#[test]
fn standard_iterator_wrapper_rank_also_applies_to_ordering() {
    let repo = package(&[
        ("src/lib.rs", "pub mod entry;
#[derive(PartialEq, Eq, PartialOrd)]
pub struct Value(u8);
impl Ord for Value {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering { self.0.cmp(&other.0) }
    fn min(self, _: Self) -> Self { Self(1) }
}
impl Value {
    pub fn max(self, _: Self) -> Self { Self(7) }
    pub fn clamp<'a>(&'a self, _: &Self, _: &Self) -> &'a Self { self }
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Derived(u8);
impl Derived {
    pub fn clamp(self, _: Self, _: Self) -> Self { Self(3) }
}
pub struct Plain;
impl Plain {
    pub fn min(&self) -> u8 { 1 }
}
"),
        ("src/entry.rs", "use crate::{Derived, Plain, Value};
pub fn boxed(v: Box<Value>, w: Box<Value>) -> Box<Value> { v.min(w) }
pub fn borrowed<'a>(v: &'a Value, w: &'a Value) -> &'a Value { v.min(w) }
pub fn mutable<'a>(v: &'a mut Value, w: &'a mut Value) -> &'a mut Value { v.min(w) }
pub fn rc(v: std::rc::Rc<Value>, w: std::rc::Rc<Value>) -> std::rc::Rc<Value> { v.min(w) }
pub fn arc(v: std::sync::Arc<Value>, w: std::sync::Arc<Value>) -> std::sync::Arc<Value> { v.min(w) }
pub fn owned(v: Value, w: Value) -> Value { v.min(w) }
pub fn inherent(v: Box<Value>, w: Box<Value>) -> Box<Value> { v.max(w) }
pub fn derived<'a>(v: &'a Derived, min: &'a Derived, max: &'a Derived) -> &'a Derived { v.clamp(min, max) }
pub fn plain(v: Box<Plain>) -> u8 { v.min() }
pub fn tied<'a>(v: &'a Value, min: &Value, max: &Value) -> &'a Value { v.clamp(min, max) }
"),
    ]);
    repo.edit("src/lib.rs", "Self(1)", "Self(4)");
    repo.edit("src/lib.rs", "Self(7)", "Self(8)");
    repo.edit("src/lib.rs", "Self(3)", "Self(9)");
    repo.edit("src/lib.rs", "u8 { 1 }", "u8 { 2 }");
    repo.edit("src/lib.rs", "&'a Self { self }", "&'a Self { let _ = self; self }");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::min"), [
        "Resolved src/entry.rs#owned — Call v.min@7:47",
        "NameOnly src/entry.rs#boxed — Call v.min@2:62 (multiple_member_candidates)",
        "NameOnly src/entry.rs#borrowed — Call v.min@3:66 (multiple_member_candidates)",
        "NameOnly src/entry.rs#mutable — Call v.min@4:77 (multiple_member_candidates)",
        "NameOnly src/entry.rs#rc — Call v.min@5:83 (multiple_member_candidates)",
        "NameOnly src/entry.rs#arc — Call v.min@6:93 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::max"), [
        "NameOnly src/entry.rs#inherent — Call v.max@8:65 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Derived::clamp"), [
        "NameOnly src/entry.rs#derived — Call v.clamp@9:91 (multiple_member_candidates)",
    ]);
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Value::clamp"), [
        "Resolved src/entry.rs#tied — Call v.clamp@11:74",
        "NameOnly src/entry.rs#derived — Call v.clamp@9:91 (multiple_member_candidates)",
    ]);
    repo.write("src/entry.rs", "use crate::Plain;\npub fn plain(v: Box<Plain>) -> u8 { v.min() }\n");
    assert_eq!(availability_rows(&repo, "src/lib.rs", "Plain::min"), [
        "Resolved src/entry.rs#plain — Call v.min@2:39",
    ]);
}
