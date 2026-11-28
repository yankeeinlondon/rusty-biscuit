//! Rust `impl` clauses whose self types or traits share a short name with
//! another declaration: each clause belongs to the declaration its own
//! self-type path names, and binds its trait from its own position, so
//! neither discovery order nor another impl's import decides it.

use crate::resolution_support::*;

const MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const LIB: (&str, &str) = ("src/lib.rs", "pub mod api;\npub mod build;\npub mod holder;\n");
const API: (&str, &str) = ("src/api.rs", "pub trait Shape {}\n");
const BUILD: (&str, &str) = ("src/build.rs", "use crate::holder::other::Kid;\n\npub fn build() -> Kid {\n    Kid\n}\n");
/// Two types named `Kid`, each implementing the trait in the parent module.
const HOLDER: &str = "use crate::api::Shape;\npub struct Kid;\npub mod other { pub struct Kid; }\nimpl Shape for other::Kid {}\nimpl Shape for Kid {}\n";

/// The package with `holder` as given and a doc-only edit of the trait.
fn package(holder: &str, extra: &[(&str, &str)]) -> Repo {
    let mut files = vec![MANIFEST, LIB, API, BUILD, ("src/holder.rs", holder)];
    files.extend_from_slice(extra);
    let repo = Repo::committed(&files);
    repo.edit("src/api.rs", "pub trait Shape {}", "/// A shape.\npub trait Shape {}");
    repo
}

#[test]
fn same_named_types_each_own_the_impl_their_self_type_path_names() {
    let repo = package(HOLDER, &[]);
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/holder.rs#Kid — Implements Shape@5:6",
        "Resolved src/holder.rs#other::Kid — Implements Shape@4:6",
    ]);
}

#[test]
fn impls_inside_inline_modules_belong_to_the_type_their_path_names() {
    // Empty impls: one beside its type, one naming the parent's type.
    let repo = package(
        "pub struct Kid;\npub mod other {\n    use crate::api::Shape;\n    pub struct Kid;\n    impl Shape for Kid {}\n}\nmod inner {\n    use crate::api::Shape;\n    impl Shape for super::Kid {}\n}\n",
        &[],
    );
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/holder.rs#Kid — Implements Shape@9:10",
        "Resolved src/holder.rs#other::Kid — Implements Shape@5:10",
    ]);

    // With members: the type owns the header, and each member keeps its
    // own `implements` metadata.
    let repo = package(
        "pub struct Kid;\npub mod other {\n    use crate::api::Shape;\n    pub struct Kid;\n    impl Shape for Kid {\n        fn f(&self) {}\n    }\n}\nmod inner {\n    use crate::api::Shape;\n    impl Shape for super::Kid {\n        fn g(&self) {}\n    }\n}\n",
        &[],
    );
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/holder.rs#Kid — Implements Shape@11:10",
        "Resolved src/holder.rs#other::Kid — Implements Shape@5:10",
    ]);
    let records = tree_hugger::TreeFile::new(repo.path().join("src/holder.rs")).unwrap().symbol_records().unwrap();
    for member in ["f", "g"] {
        let record = records.iter().find(|record| record.identity.name == member).expect(member);
        assert_eq!(record.relations.implements.iter().map(|target| target.name.as_str()).collect::<Vec<_>>(), ["Shape"], "{member}");
    }
}

#[test]
fn each_impl_binds_its_trait_from_its_own_position() {
    // The nested impl writes `Shape` after importing another trait of that
    // name; only the outer impl implements the changed trait.
    let repo = package(
        "use crate::api::Shape;\npub struct Kid;\nmod inner {\n    use crate::alt::Shape;\n    impl Shape for super::Kid {}\n}\nimpl Shape for Kid {}\n",
        &[("src/lib.rs", "pub mod alt;\npub mod api;\npub mod build;\npub mod holder;\n"), ("src/alt.rs", "pub trait Shape {}\n")],
    );
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/holder.rs#Kid — Implements Shape@7:6"]);
}

#[test]
fn equal_spellings_of_two_traits_of_the_same_file_are_bound_per_impl() {
    // Both traits are declared beside `Kid`, so the seed's own-file
    // relation is judged per clause, not by the one record entry.
    let holder = "pub mod a { pub trait Shape {} }\npub mod b { pub trait Shape {} }\npub struct Kid;\nmod x {\n    use super::a::Shape;\n    impl Shape for super::Kid {}\n}\nmod y {\n    use super::b::Shape;\n    impl Shape for super::Kid {}\n}\n";
    let repo = Repo::committed(&[MANIFEST, LIB, API, BUILD, ("src/holder.rs", holder)]);
    repo.edit("src/holder.rs", "pub mod b { pub trait Shape {} }", "pub mod b {\n    /// B's shape.\n    pub trait Shape {}\n}");
    assert_eq!(dependents(&run(repo.path()), "b::Shape"), ["Established src/holder.rs#Kid — Implements Shape@13:10"]);
}

#[test]
fn depth_two_reaches_the_users_of_the_type_the_impl_names() {
    let repo = package(HOLDER, &[]);
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&report, "Shape"), [
        "Resolved src/holder.rs#Kid — Implements Shape@5:6",
        "Resolved src/holder.rs#other::Kid — Implements Shape@4:6",
        "Resolved @2 src/build.rs#build — Usage Kid@3:19, Usage Kid@4:5",
        // The impl headers write both types outside any declaration.
        "Resolved @2 src/holder.rs#[1:6] — Usage other::Kid@4:23, Usage Kid@5:16",
    ]);
}

#[test]
fn a_deleted_trait_file_keeps_each_limited_relation_on_its_own_self_type() {
    let repo = package(HOLDER, &[]);
    repo.remove("src/api.rs");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "NameOnly src/holder.rs#Kid — Implements Shape@5:6 (module_not_in_tree)",
        "NameOnly src/holder.rs#other::Kid — Implements Shape@4:6 (module_not_in_tree)",
    ]);
}

#[test]
fn a_constructor_returning_a_same_named_type_of_another_module_does_not_type_its_value() {
    // `other::Kid::make` returns the outer `Kid`, so `k.area()` calls the
    // outer type's method: never proven to be `other::Kid::area`.
    let holder = "pub struct Kid;\nimpl Kid {\n    pub fn area(&self) -> u8 {\n        1\n    }\n}\npub mod other {\n    pub struct Kid;\n    impl Kid {\n        pub fn area(&self) -> u8 {\n            2\n        }\n    }\n}\nimpl other::Kid {\n    pub fn make() -> Kid {\n        Kid\n    }\n}\n";
    let user = "use crate::holder::other;\n\npub fn run() -> u8 {\n    let k = other::Kid::make();\n    k.area()\n}\n";
    let repo = Repo::committed(&[MANIFEST, ("src/lib.rs", "pub mod holder;\npub mod user;\n"), ("src/holder.rs", holder), ("src/user.rs", user)]);
    repo.edit("src/holder.rs", "            2\n", "            3\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "other::Kid::area"), ["NameOnly src/user.rs#run — Call k.area@5:7 (unwritten_receiver_type)"]);
}

#[test]
fn self_members_in_an_impl_of_a_same_named_type_are_that_types_members() {
    // `impl other::Kid` in the parent module, beside the parent's own `Kid`:
    // `self.area()` and `Self::area` are `other::Kid::area` alone.
    let holder = "pub struct Kid;\nimpl Kid {\n    pub fn area(&self) -> u8 {\n        1\n    }\n}\npub mod other {\n    pub struct Kid;\n    impl Kid {\n        pub fn area(&self) -> u8 {\n            2\n        }\n    }\n}\nimpl other::Kid {\n    pub fn twice(&self) -> u8 {\n        self.area() + Self::area(self)\n    }\n}\n";
    let repo = Repo::committed(&[MANIFEST, ("src/lib.rs", "pub mod holder;\n"), ("src/holder.rs", holder)]);
    repo.edit("src/holder.rs", "            2\n", "            3\n");
    repo.edit("src/holder.rs", "        1\n", "        4\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "other::Kid::area"), [
        "Established src/holder.rs#other::Kid::twice — Call self.area@17:14, Call Self::area@17:29",
    ]);
    assert_eq!(dependents(&report, "Kid::area"), Vec::<String>::new());
}

const GENERIC_HOLDER: &str = "pub struct Kid { pub x: u8 }\n\
pub struct Other { pub x: u8 }\n\
impl Kid { pub fn area(&self) -> u8 { 1 } }\n\
impl Other { pub fn area(&self) -> u8 { 2 } }\n";

fn receiver_package(holder: &str, user: &str) -> Repo {
    Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod holder;\npub mod user;\n"),
        ("src/holder.rs", holder),
        ("src/user.rs", user),
    ])
}

fn outgoing_names(repo: &Repo, relative: &str, line: u32) -> Vec<String> {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{PackageInventory, PackageScope, package_targets};

    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap();
    package_targets(&inventory, &root.join(relative), CachePolicy::Disabled)
        .targets
        .into_iter()
        .filter(|(span, _)| span.start.line == line)
        .map(|(_, target)| target.qualified_name)
        .collect()
}

fn edit_concrete_members(repo: &Repo) {
    repo.edit("src/holder.rs", "pub struct Kid { pub x: u8 }", "pub struct Kid { pub x: u16 }");
    repo.edit("src/holder.rs", "-> u8 { 1 }", "-> u8 { 3 }");
}

const GENERIC_CONSTRUCTOR: &str = "impl Kid { pub fn make<Kid: Default>() -> Kid { Kid::default() } }\n\
impl Default for Other { fn default() -> Self { Self { x: 0 } } }\n";
const GENERIC_CONSTRUCTOR_USER: &str = "use crate::holder::{Kid, Other};\n\
pub fn run() -> u8 {\n    let mut k = Kid::make::<Other>();\n    k.x = 5;\n    k.area() + k.x\n}\n";

#[test]
fn generic_constructor_return_does_not_establish_the_members_of_the_qualifier() {
    let repo = receiver_package(&format!("{GENERIC_HOLDER}{GENERIC_CONSTRUCTOR}"), GENERIC_CONSTRUCTOR_USER);
    edit_concrete_members(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Kid::area"), [
        "NameOnly src/user.rs#run — Call k.area@5:7 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "Kid::x"), [
        "NameOnly src/user.rs#run — Usage k.x@4:7 (unwritten_receiver_type), Usage k.x@5:18 (unwritten_receiver_type)",
    ]);
}

#[test]
fn generic_constructor_qualifier_stops_member_proof_and_depth() {
    let holder = format!("{GENERIC_HOLDER}impl Kid {{ pub fn make() -> Self {{ Self {{ x: 0 }} }} }}\n");
    let repo = receiver_package(&holder, r#"use crate::holder::{Kid, Other};
pub trait Factory: Sized { fn make() -> Self; fn area(&self) -> u8; }
pub fn run<Kid: Factory + std::ops::Deref<Target = Other>>() -> u8 {
    let k = Kid::make();
    k.area() + k.x
}
pub fn relay<Kid: Factory + std::ops::Deref<Target = Other>>() -> u8 { run::<Kid>() }
"#);
    edit_concrete_members(&repo);
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&report, "Kid::area"), [
        "NameOnly src/user.rs#run — Call k.area@5:7 (unwritten_receiver_type)",
    ]);
    let fields = dependents(&report, "Kid::x");
    assert_eq!(fields, [
        "Established src/holder.rs#Kid::make — Usage Self { x@5:43",
        "NameOnly src/user.rs#run — Usage k.x@5:18 (unwritten_receiver_type)",
    ]);
}

#[test]
fn generic_annotations_respect_the_binding_at_the_parameter_or_local() {
    let repo = receiver_package(GENERIC_HOLDER, r#"use crate::holder::{Kid, Other};
pub trait Metric { fn area(&self) -> u8; }
pub fn parameter<Kid: Metric>(k: Kid) -> u8 { k.area() }
pub fn local<Kid: Metric>(v: Kid) -> u8 { let k: Kid = v; k.area() }
pub fn pointer<Kid: Metric>(k: &Box<Kid>) -> u8 { k.area() }
pub fn direct_field<Kid: std::ops::Deref<Target = Other>>(k: Kid) -> u8 { k.x }
pub fn local_field<Kid: std::ops::Deref<Target = Other>>(v: Kid) -> u8 { let k: Kid = v; k.x }
pub fn qualified<Kid>(k: &Box<crate::holder::Kid>) -> u8 { k.area() }
"#);
    edit_concrete_members(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Kid::area"), [
        "Resolved src/user.rs#qualified — Call k.area@8:62",
        "NameOnly src/user.rs#parameter — Call k.area@3:49 (unsupported_form)",
        "NameOnly src/user.rs#local — Call k.area@4:61 (unsupported_form)",
        "NameOnly src/user.rs#pointer — Call k.area@5:53 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "Kid::x"), [
        "NameOnly src/user.rs#direct_field — Usage k.x@6:77 (unsupported_form)",
        "NameOnly src/user.rs#local_field — Usage k.x@7:92 (unsupported_form)",
    ]);
}

#[test]
fn generic_chain_uses_the_field_declarations_scope() {
    let holder = format!("{GENERIC_HOLDER}pub struct Holder<Kid> {{ pub child: Box<Kid> }}\n");
    let repo = receiver_package(&holder, "use crate::holder::{Holder, Other};\npub fn run(h: Holder<Other>) -> u8 { h.child.area() + h.child.x }\n");
    edit_concrete_members(&repo);
    repo.edit("src/holder.rs", "pub child: Box<Kid>", "/// Child.\n    pub child: Box<Kid>");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Kid::area"), [
        "NameOnly src/user.rs#run — Call h.child.area@2:46 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "Kid::x"), [
        "NameOnly src/user.rs#run — Usage h.child.x@2:63 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "Holder::child"), [
        "Resolved src/user.rs#run — Usage h.child@2:40, Usage h.child@2:57",
    ]);
    let names = outgoing_names(&repo, "src/user.rs", 2);
    assert_eq!(names.iter().filter(|name| name.contains("::")).map(String::as_str).collect::<Vec<_>>(),
        ["Holder::child", "Holder::child"]);
}

#[test]
fn generic_impl_self_has_no_concrete_members() {
    let holder = format!("{GENERIC_HOLDER}{}", r#"
pub trait Metric { fn area(&self) -> u8; }
pub trait Twice { fn twice(&self) -> u8; }
impl<Kid: Metric> Twice for Kid {
    fn twice(&self) -> u8 { self.area() + Self::area(self) }
}
"#);
    let repo = receiver_package(&holder, "");
    edit_concrete_members(&repo);
    let report = run(repo.path());
    let rows = dependents(&report, "Kid::area");
    assert_eq!(rows, [
        "NameOnly src/holder.rs#Kid::twice — Call self.area@9:34 (unsupported_form), Call Self::area@9:49 (unsupported_form)",
    ]);
    assert_eq!(outgoing_names(&repo, "src/holder.rs", 9), Vec::<String>::new());
}

#[test]
fn generic_impl_members_do_not_compete_with_the_concrete_type() {
    let holder = format!("{GENERIC_HOLDER}{}", r#"
pub trait Bound {}
pub trait Tagged { fn tag(&self) -> u8; }
impl<Kid: Bound> Tagged for Kid { fn tag(&self) -> u8 { 4 } }
impl Tagged for Kid { fn tag(&self) -> u8 { 5 } }
"#);
    let repo = receiver_package(&holder, "use crate::holder::{Kid, Tagged};\npub fn run(k: Kid) -> u8 { k.tag() }\n");
    repo.edit("src/holder.rs", "-> u8 { 5 }", "-> u8 { 6 }");
    assert_eq!(dependents(&run(repo.path()), "Kid::tag"), [
        "Resolved src/user.rs#run — Call k.tag@2:30",
    ]);
}

#[test]
fn removed_concrete_field_has_no_dangling_generic_receiver_across_cache_modes() {
    let repo = receiver_package(&format!("{GENERIC_HOLDER}{GENERIC_CONSTRUCTOR}"), GENERIC_CONSTRUCTOR_USER);
    repo.edit("src/holder.rs", "pub struct Kid { pub x: u8 }", "pub struct Kid;");
    let cache_dir = tempfile::TempDir::new().unwrap();
    let cache = tree_hugger::cache::SymbolCache::open(cache_dir.path().join("cache.db"));
    for policy in [tree_hugger::change::CachePolicy::Disabled, tree_hugger::change::CachePolicy::Use(&cache), tree_hugger::change::CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 1);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(removed_dependents(&report, "x"), [
            "NameOnly src/user.rs#run — Usage k.x@4:7 (unwritten_receiver_type), Usage k.x@5:18 (unwritten_receiver_type)",
        ]);
    }
}

#[test]
fn qualified_and_renamed_constructor_returns_keep_their_concrete_identity() {
    let holder = format!("{GENERIC_HOLDER}{}", r#"
use self::Kid as Alias;
impl Kid {
    pub fn own(x: u8) -> Self { Self { x } }
    pub fn qualified(x: u8) -> self::Kid { Kid { x } }
    pub fn renamed(x: u8) -> Alias { Kid { x } }
    pub fn different(x: u8) -> Other { Other { x } }
}
"#);
    let repo = receiver_package(&holder, r#"use crate::holder::Kid;
pub fn own() -> u8 { let k = Kid::own(0); k.area() }
pub fn qualified() -> u8 { let k = Kid::qualified(0); k.area() }
pub fn renamed() -> u8 { let k = Kid::renamed(0); k.area() }
pub fn different() -> u8 { let k = Kid::different(0); k.area() }
"#);
    repo.edit("src/holder.rs", "-> u8 { 1 }", "-> u8 { 3 }");
    assert_eq!(dependents(&run(repo.path()), "Kid::area"), [
        "Resolved src/user.rs#own — Call k.area@2:45",
        "Resolved src/user.rs#qualified — Call k.area@3:57",
        "Resolved src/user.rs#renamed — Call k.area@4:53",
        "NameOnly src/user.rs#different — Call k.area@5:57 (unwritten_receiver_type)",
    ]);
}

#[test]
fn a_nested_import_shadows_the_outer_generic_without_retyping_its_parameter() {
    let repo = receiver_package(GENERIC_HOLDER, r#"use crate::holder::Kid;
pub trait Metric { fn area(&self) -> u8; }
pub fn outer<Kid: Metric>(k: Kid) -> u8 {
    use crate::holder::Kid;
    fn nested(k: Kid) -> u8 { Kid::area(&k) + k.area() }
    let closure = || k.area();
    closure() + nested(crate::holder::Kid { x: 0 })
}
"#);
    repo.edit("src/holder.rs", "-> u8 { 1 }", "-> u8 { 3 }");
    let report = run(repo.path());
    let sites = symbol(&report, "Kid::area").dependents.as_ref().unwrap();
    assert_eq!(sites.dependents.iter().flat_map(|row| row.evidence.iter().map(|site| (row.tier, site.written.as_str()))).collect::<Vec<_>>(), [
        (tree_hugger::package::references::Tier::Resolved, "Kid::area"),
        (tree_hugger::package::references::Tier::Resolved, "k.area"),
        (tree_hugger::package::references::Tier::NameOnly, "k.area"),
    ]);
}

#[test]
fn a_raw_generic_shadows_an_ordinary_type_spelling() {
    let repo = receiver_package(GENERIC_HOLDER, r#"use crate::holder::Kid;
pub trait Metric { fn area(&self) -> u8; }
pub fn run<r#Kid: Metric>(k: Kid) -> u8 { Kid::area(&k) + k.area() }
"#);
    repo.edit("src/holder.rs", "-> u8 { 1 }", "-> u8 { 3 }");
    assert_eq!(dependents(&run(repo.path()), "Kid::area"), [
        "NameOnly src/user.rs#run — Call Kid::area@3:48 (unsupported_form), Call k.area@3:61 (unsupported_form)",
    ]);
}

#[test]
fn a_generic_named_box_is_not_a_standard_pointer() {
    let holder = format!("{GENERIC_HOLDER}pub struct Box<T>(pub T);\nimpl<T> Box<T> {{ pub fn area(&self) -> u8 {{ 4 }} }}\n");
    let repo = receiver_package(&holder, r#"use crate::holder::{Box, Kid};
pub trait Wrap { type Link; }
pub trait Metric { fn area(&self) -> u8; }
pub fn generic<Box: Wrap>(k: Box::Link) -> u8 where Box::Link: Metric { k.area() }
pub fn control<Box>(k: &std::boxed::Box<Kid>) -> u8 { k.area() }
pub fn custom(k: &Box<Kid>) -> u8 { k.area() }
"#);
    repo.edit("src/holder.rs", "-> u8 { 1 }", "-> u8 { 3 }");
    repo.edit("src/holder.rs", "-> u8 { 4 }", "-> u8 { 5 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Kid::area"), [
        "Resolved src/user.rs#control — Call k.area@5:57",
        "NameOnly src/user.rs#generic — Call k.area@4:75 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "Box::area"), [
        "Resolved src/user.rs#custom — Call k.area@6:39",
        "NameOnly src/user.rs#generic — Call k.area@4:75 (unsupported_form)",
    ]);
}

#[test]
fn a_base_constructor_reads_its_own_import_after_the_caller_repoints_it() {
    let holder = format!("{GENERIC_HOLDER}{}", r#"
use self::Kid as Returned;
impl Kid { fn make() -> Returned { Kid { x: 0 } } }
pub fn run() -> u8 { let k = Kid::make(); k.x }
"#);
    let repo = receiver_package(&holder, "");
    repo.edit("src/holder.rs", "pub struct Kid { pub x: u8 }", "pub struct Kid;");
    repo.edit("src/holder.rs", "use self::Kid as Returned;", "use self::Other as Returned;");
    repo.edit("src/holder.rs", "fn make() -> Returned { Kid { x: 0 } }", "fn make() -> Self { Kid }");
    let report = run(repo.path());
    assert_eq!(removed_dependents(&report, "x"), ["Established dangling src/holder.rs#run — Usage k.x@8:45"]);
}

#[test]
fn a_base_field_type_reads_its_own_import_after_the_caller_repoints_it() {
    let holder = format!("{GENERIC_HOLDER}{}", r#"
use self::Kid as Child;
struct Holder { child: Child }
fn run(h: Holder) -> u8 { h.child.x }
"#);
    let repo = receiver_package(&holder, "");
    repo.edit("src/holder.rs", "pub struct Kid { pub x: u8 }", "pub struct Kid;");
    repo.edit("src/holder.rs", "use self::Kid as Child;", "use self::Other as Child;");
    repo.edit("src/holder.rs", "child: Child", "child: Kid");
    assert_eq!(removed_dependents(&run(repo.path()), "x"), ["Established dangling src/holder.rs#run — Usage h.child.x@8:35"]);
}

#[test]
fn a_generic_type_name_leaves_the_value_namespace_available() {
    let repo = receiver_package(
        "pub struct Kid(pub u8);\n#[allow(non_snake_case)]\npub fn Area() -> u8 { 1 }\n",
        "use crate::holder::{Kid, Area};\npub fn run<Kid, Area>() -> u8 { Kid(1).0 + Area() }\n",
    );
    assert_eq!(outgoing_names(&repo, "src/user.rs", 2), ["Kid", "Area"]);
}

const BUILDER: (&str, &str) = ("src/build.rs", "use crate::holder::Kid;\n\npub fn build() -> Kid { Kid }\n");

#[test]
fn rust_impl_aliases_use_their_module_or_block_scope() {
    let holder = "use crate::api::Shape as Rel;\n\
pub struct Kid;\n\
use self::Kid as Alias;\n\
impl Rel<u8> for Alias {}\n\
mod inner {\n\
    use super::Kid as Alias;\n\
    use crate::api::Shape as Rel;\n\
    impl Rel<u16> for Alias { fn f(&self) {} }\n\
}\n\
fn register() {\n\
    use self::Kid as Alias;\n\
    use crate::api::Shape as Rel;\n\
    impl Rel<u32> for Alias {}\n\
}\n";
    let repo = Repo::committed(&[
        MANIFEST, LIB, BUILDER, ("src/api.rs", "pub trait Shape<T> { fn f(&self) {} }\n"),
        ("src/holder.rs", holder),
    ]);
    repo.edit("src/api.rs", "pub trait Shape<T>", "/// A shape.\npub trait Shape<T>");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/holder.rs#Kid — Implements Rel<u8>@4:6, Implements Rel<u16>@8:6, Implements Rel<u32>@13:6",
    ]);
    assert!(dependents(&report, "Shape").iter().any(|row| row.starts_with("Resolved @2 src/build.rs#build — ")));
}

#[test]
fn rust_impl_trait_instantiations_keep_their_own_text_with_or_without_cache() {
    use tree_hugger::{cache::SymbolCache, change::CachePolicy};

    let holder = "use crate::api::Shape;\n\
pub struct Kid;\n\
use self::Kid as Alias;\n\
impl Shape<u8> for Kid {}\n\
impl Shape<u16> for Kid {}\n\
impl Shape<u32> for Alias {}\n";
    let repo = Repo::committed(&[MANIFEST, LIB, ("src/api.rs", "pub trait Shape<T> {}\n"), ("src/holder.rs", holder)]);
    repo.edit("src/api.rs", "pub trait Shape<T>", "/// A shape.\npub trait Shape<T>");
    let dir = tempfile::TempDir::new().unwrap();
    let cache = SymbolCache::open(dir.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 1);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(dependents(&report, "Shape"), [
            "Resolved src/holder.rs#Kid — Implements Shape<u8>@4:6, Implements Shape<u16>@5:6, Implements Shape<u32>@6:6",
        ]);
    }
}

#[test]
fn rust_impl_polarity_and_generic_self_types_do_not_create_false_owners() {
    use tree_hugger::package::references::{EvidenceKind, Tier};

    let holder = "use crate::api::Shape;\n\
pub struct Kid;\n\
impl Shape<u8> for Kid {}\n\
impl<Kid: Clone> Shape<u16> for Kid {}\n\
#[cfg(any())]\n\
impl !Shape<u32> for Kid {}\n\
type Alias = Kid;\n\
impl Shape<u64> for Alias {}\n";
    let repo = Repo::committed(&[MANIFEST, LIB, ("src/api.rs", "pub trait Shape<T> {}\n"), ("src/holder.rs", holder)]);
    repo.edit("src/api.rs", "pub trait Shape<T>", "/// A shape.\npub trait Shape<T>");
    let report = run(repo.path());
    let rows = &symbol(&report, "Shape").dependents.as_ref().unwrap().dependents;
    let mut sites = rows.iter().flat_map(|row| {
        row.evidence.iter().map(|site| (site.span.start.line, row.tier, row.owner.as_ref().map(|o| o.qualified_name.as_str()), site.kind, site.written.as_str()))
    }).collect::<Vec<_>>();
    sites.sort_by_key(|site| site.0);
    assert_eq!(sites, [
        (3, Tier::Resolved, Some("Kid"), EvidenceKind::Implements, "Shape<u8>"),
        (4, Tier::Resolved, None, EvidenceKind::Implements, "Shape<u16>"),
        (6, Tier::Resolved, None, EvidenceKind::Usage, "Shape"),
        (8, Tier::Resolved, None, EvidenceKind::Implements, "Shape<u64>"),
    ]);
}

#[test]
fn rust_empty_impls_keep_the_relation_when_the_type_is_elsewhere() {
    let header = "impl crate::api::Shape for crate::holder::Kid {}\n";
    let repo = package("pub struct Kid;\n", &[
        ("src/lib.rs", "pub mod api;\npub mod holder;\npub mod placed;\n"),
        ("src/placed.rs", header),
        ("src/unplaced.rs", header),
    ]);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape"), [
        "Resolved src/placed.rs#[1:2] — Implements crate::api::Shape@1:18",
        "NameOnly src/unplaced.rs#[1:2] — Implements crate::api::Shape@1:18 (module_not_in_tree)",
    ]);
}

#[test]
fn rust_invalid_manifest_limits_proof_without_erasing_empty_impl_syntax() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[[bin]]\nname = \"tool\"\npath = \"../outside.rs\"\n"),
        ("src/lib.rs", "pub mod api;\npub mod holder;\npub mod placed;\n"),
        ("src/api.rs", "pub trait Shape {}\n"),
        ("src/holder.rs", "pub struct Kid;\n"),
        ("src/placed.rs", "impl crate::api::Shape for crate::holder::Kid {}\n"),
    ]);
    repo.write("Cargo.toml", MANIFEST.1);
    repo.write("src/api.rs", "pub trait Other {}\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape"), [
        "NameOnly src/placed.rs#[1:2] — Implements crate::api::Shape@1:18 (unsupported_config)",
    ]);
}

#[test]
fn rust_removed_trait_keeps_aliased_self_owner_for_both_dispositions() {
    let same_file = Repo::committed(&[MANIFEST, ("src/lib.rs",
        "pub trait Shape {}\npub struct Kid;\nuse self::Kid as Alias;\nimpl Shape for Alias {}\n")]);
    same_file.edit("src/lib.rs", "pub trait Shape {}\n", "");
    assert_eq!(dependents(&run(same_file.path()), "Shape"), [
        "Established dangling src/lib.rs#Kid — Implements Shape@3:6",
    ]);

    let deleted_file = package("pub struct Kid;\nuse self::Kid as Alias;\nimpl crate::api::Shape for Alias {}\n", &[]);
    deleted_file.remove("src/api.rs");
    assert_eq!(dependents(&run(deleted_file.path()), "Shape"), [
        "NameOnly src/holder.rs#Kid — Implements crate::api::Shape@3:18 (module_not_in_tree)",
    ]);
}

#[test]
fn rust_impl_traits_are_candidates_through_a_block_only_alias() {
    use tree_hugger::{cache::SymbolCache, change::CachePolicy};

    let holder = "pub struct Kid;\nfn register() {\n    use crate::api::Shape as Rel;\n    use self::Kid as Alias;\n    impl Rel for Alias {}\n}\n";
    let repo = package(holder, &[]);
    let dir = tempfile::TempDir::new().unwrap();
    let cache = SymbolCache::open(dir.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 1);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(dependents(&report, "Shape"), [
            "Resolved src/holder.rs#Kid — Implements Rel@5:10",
        ]);
    }
}

#[test]
fn rust_impl_resolution_uses_raw_identifier_identity_without_rewriting_evidence() {
    let holder = "use crate::api::Shape;\nuse crate::api::r#Shape as r#Alias;\npub struct r#Kid;\npub mod r#nested { pub struct Other; }\nimpl r#Shape<u8> for Kid {}\nimpl Alias<u16> for nested::Other {}\n";
    let repo = Repo::committed(&[MANIFEST, LIB, ("src/api.rs", "pub trait Shape<T> {}\n"), ("src/holder.rs", holder)]);
    repo.edit("src/api.rs", "pub trait Shape<T>", "/// A shape.\npub trait Shape<T>");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/holder.rs#r#Kid — Implements r#Shape<u8>@5:6",
        "Resolved src/holder.rs#r#nested::Other — Implements Alias<u16>@6:6",
    ]);
}

#[test]
fn rust_member_resolution_uses_raw_identifier_identity_through_the_module_and_receiver() {
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod r#data;\npub mod user;\n"),
        ("src/data.rs", "pub struct r#Point { pub r#x: u32 }\nimpl Point { pub fn r#area(&self) -> u32 { self.x } }\n"),
        ("src/user.rs", "use crate::data::r#Point as r#Alias;\npub fn call(r#p: Alias) -> u32 { p.area() + r#p.x as u32 }\n"),
    ]);
    repo.edit("src/data.rs", "pub r#x: u32", "pub r#x: u64");
    repo.edit("src/data.rs", "self.x }", "self.x as u32 + 1 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point::r#area"), [
        "Resolved src/user.rs#call — Call p.area@2:36",
    ]);
    assert_eq!(dependents(&report, "r#Point::r#x"), [
        "Established src/data.rs#Point::r#area — Usage self.x@2:49",
        "Resolved src/user.rs#call — Usage r#p.x@2:49",
    ]);
}

#[test]
fn rust_typed_receivers_accept_equivalent_unicode_name_spellings() {
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod concrete;\npub mod user;\n"),
        ("src/concrete.rs", "pub struct Café;\nimpl Café {\n    pub fn new() -> Cafe\u{301} { Café }\n    pub fn area(&self) -> u8 { 1 }\n}\npub struct Holder { pub child: Cafe\u{301} }\n"),
        ("src/user.rs", "use crate::concrete::{Café, Holder};\npub fn written(k: Cafe\u{301}) -> u8 { k.area() }\npub fn constructor() -> u8 { let k = Café::new(); k.area() }\npub fn chained(h: Holder) -> u8 { h.child.area() }\n"),
    ]);
    repo.edit("src/concrete.rs", "-> u8 { 1 }", "-> u8 { 2 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Café::area"), [
        "Resolved src/user.rs#written — Call k.area@2:37",
        "Resolved src/user.rs#constructor — Call k.area@3:54",
        "Resolved src/user.rs#chained — Call h.child.area@4:43",
    ]);
}

const NESTED_OUTER: &str = "pub struct Kid { pub x: u8 }
impl Kid {
    pub fn make() -> Self { Self { x: 0 } }
    pub fn area(&self) -> u8 { 1 }
}
pub trait Shape {}
";
const NESTED_INNER: &str = "pub struct Kid { pub x: u16 }
impl Kid {
    pub fn make() -> Self { Self { x: 0 } }
    pub fn area(&self) -> u16 { 2 }
}
pub trait Shape {}
pub struct Pick;
";

fn nested_imports_package(import: &str) -> Repo {
    let user = format!(r#"pub fn run() -> u16 {{
    use crate::outer::{{Kid, Shape}};
    {{
        {import}
        let mut typed: Kid = Kid {{ x: 1 }};
        let made = Kid::make();
        let Kid {{ x }} = made;
        typed.x = x;
        let boxed: std::boxed::Box<Kid> = Box::new(Kid {{ x: 4 }});
        struct Holder;
        impl Shape for Holder {{}}
        trait Probe {{ fn probe(&self) -> u16; }}
        impl Probe for Kid {{
            fn probe(&self) -> u16 {{ self.area() + Self::area(self) + self.x }}
        }}
        typed.area() + typed.x + made.area() + made.x + boxed.area() + boxed.x
    }}
}}
pub fn relay() {{ let _ = run(); }}
"#);
    Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;
"),
        ("src/outer.rs", NESTED_OUTER),
        ("src/inner.rs", NESTED_INNER),
        ("src/user.rs", &user),
    ])
}

fn nested_imports_sites<'a>(
    report: &'a tree_hugger::BlastRadiusReport,
    declaring: &str,
    name: &str,
) -> Vec<(&'a tree_hugger::package::references::Dependent, &'a tree_hugger::package::references::EvidenceSite)> {
    let seed = report.entries.iter().find_map(|entry| {
        let tree_hugger::BlastEntry::Symbol(seed) = entry else { return None };
        let side = seed.change.current.as_ref().or(seed.change.base.as_ref())?;
        (side.path.ends_with(declaring) && seed.change.qualified_name == name).then_some(seed)
    }).unwrap_or_else(|| panic!("no change for {declaring}#{name}: {:?}", changes(report)));
    seed.dependents.as_ref().unwrap().dependents.iter()
        .filter(|dependent| dependent.path.ends_with("src/user.rs"))
        .flat_map(|dependent| dependent.evidence.iter().map(move |site| (dependent, site)))
        .collect()
}

fn assert_nested_imports(import: &str) {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{EvidenceKind, Tier};
    use tree_hugger::shared::FieldAccess;

    let repo = nested_imports_package(import);
    for (path, width) in [("src/outer.rs", "u8"), ("src/inner.rs", "u16")] {
        repo.edit(path, &format!("pub x: {width}"), &format!("/// Coordinate.
    pub x: {width}"));
        repo.edit(path, "    pub fn make", "    /// Construct a kid.
    pub fn make");
        repo.edit(path, "    pub fn area", "    /// Measure a kid.
    pub fn area");
        repo.edit(path, "pub trait Shape", "/// Marker.
pub trait Shape");
    }
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut req = request(repo.path(), 1);
        req.cache = policy;
        let report = tree_hugger::blast_radius(req).unwrap();
        for (name, mut expected) in [
            ("Kid::area", vec![("boxed.area", None), ("made.area", None), ("Self::area", None), ("self.area", None), ("typed.area", None)]),
            ("Kid::make", vec![("Kid::make", None)]),
            ("Kid::x", vec![
                ("boxed.x", Some(FieldAccess::Read)), ("Kid { x", Some(FieldAccess::Initializer)),
                ("Kid { x", Some(FieldAccess::Initializer)), ("Kid { x", Some(FieldAccess::Pattern)), ("made.x", Some(FieldAccess::Read)),
                ("self.x", Some(FieldAccess::Read)), ("typed.x", Some(FieldAccess::Read)), ("typed.x", Some(FieldAccess::Write)),
            ]),
            ("Shape", vec![("Shape", None)]),
        ] {
            let rows = nested_imports_sites(&report, "src/inner.rs", name);
            let mut found: Vec<_> = rows.iter().filter(|(_, site)| site.kind != EvidenceKind::Usage || name != "Shape")
                .map(|(dependent, site)| {
                    assert_eq!(dependent.tier, Tier::Resolved, "{name}: {dependent:?}");
                    assert!(!dependent.dangling);
                    (site.written.as_str(), site.field_access)
                }).collect();
            found.sort_unstable_by_key(|(written, access)| (*written, *access));
            expected.sort_unstable_by_key(|(written, access)| (*written, *access));
            assert_eq!(found, expected, "{import}: {name}");
            let outer = nested_imports_sites(&report, "src/outer.rs", name);
            assert!(outer.iter().all(|(_, site)| name == "Shape" && site.kind == EvidenceKind::Usage), "{name}: {outer:?}");
        }
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

fn assert_nested_occurrences_cached(repo: &Repo, cache: &tree_hugger::cache::SymbolCache) {
    use tree_hugger::cache::CacheLookup;
    use tree_hugger::{Capability, SourceFile, SymbolQuery};

    let source = SourceFile::read(repo.path().join("src/user.rs")).unwrap();
    let query = SymbolQuery::new().capabilities([
        Capability::Declarations,
        Capability::Containment,
        Capability::Reexports,
        Capability::Occurrences,
    ]);
    assert_eq!(cache.query(source, &query).unwrap().lookup, CacheLookup::Hit);
}

#[test]
fn r6_f1_rust_inner_glob_selects_every_written_receiver_and_impl_path() {
    assert_nested_imports("use crate::inner::*;");
}

#[test]
fn r6_f1_rust_inner_named_import_selects_every_written_receiver_and_impl_path() {
    assert_nested_imports("use crate::inner::{Kid, Shape};");
}

#[test]
fn r6_f1_rust_replacement_excludes_removed_outer_members_and_their_depth_paths() {
    use tree_hugger::change::CachePolicy;

    let repo = nested_imports_package("use crate::inner::*;");
    repo.write("src/outer.rs", "pub struct Kid;
pub trait Shape {}
");
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut req = request(repo.path(), 2);
        req.cache = policy;
        let report = tree_hugger::blast_radius(req).unwrap();
        for name in ["Kid::area", "Kid::make", "Kid::x"] {
            assert!(nested_imports_sites(&report, "src/outer.rs", name).is_empty(),
                "{name}: {:?}", nested_imports_sites(&report, "src/outer.rs", name));
        }
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn r6_f1_rust_cross_file_impl_type_hidden_by_inner_glob_leaves_site_ownerless() {
    use tree_hugger::package::references::{EvidenceKind, Tier};

    let user = r#"use crate::inner::Shape;
pub struct Local;
pub fn run() {
    use self::Local as Pick;
    {
        use crate::inner::*;
        impl Shape for Pick {}
    }
}
"#;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod inner; pub mod user;
"),
        ("src/inner.rs", NESTED_INNER),
        ("src/user.rs", user),
    ]);
    repo.edit("src/inner.rs", "pub trait Shape", "/// Marker.
pub trait Shape");
    let report = run(repo.path());
    let rows = nested_imports_sites(&report, "src/inner.rs", "Shape");
    let clauses: Vec<_> = rows.iter().filter(|(_, site)| site.kind == EvidenceKind::Implements).collect();
    assert_eq!(clauses.len(), 1, "{rows:?}");
    let (dependent, site) = clauses[0];
    assert_eq!(dependent.tier, Tier::Resolved);
    assert!(dependent.owner.is_none(), "{dependent:?}");
    assert_eq!((site.written.as_str(), site.span.start.line), ("Shape", 7));
}

#[test]
fn r6_f1_rust_type_namespace_skips_value_only_bindings_and_keeps_scope_controls() {
    let repo = receiver_package(GENERIC_HOLDER, r#"use crate::holder::Kid;
pub fn function() -> u8 {
    fn Kid() -> u8 { 1 }
    let x: Kid = Kid { x: 2 };
    x.area() + Kid()
}
pub fn imported() -> u8 {
    use crate::user::local as Kid;
    let x: Kid = Kid { x: 2 };
    x.area() + Kid()
}
pub fn local() -> u8 { 1 }
pub fn named_first() -> u8 {
    use crate::holder::{Other as Kid, *};
    let x: Kid = Kid { x: 2 };
    x.area()
}
pub fn qualified() -> u8 {
    use crate::holder::Other as Kid;
    let x: crate::holder::Kid = crate::holder::Kid { x: 2 };
    x.area()
}
"#);
    edit_concrete_members(&repo);
    repo.edit("src/holder.rs", "-> u8 { 2 }", "-> u8 { 4 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Kid::area"), [
        "Resolved src/user.rs#function — Call x.area@5:7",
        "Resolved src/user.rs#imported — Call x.area@10:7",
        "Resolved src/user.rs#qualified — Call x.area@21:7",
    ]);
    assert_eq!(dependents(&report, "Other::area"), [
        "Resolved src/user.rs#named_first — Call x.area@16:7",
    ]);
}

#[test]
fn r6_f1_rust_block_local_type_keeps_its_unsupported_field_chain() {
    let repo = receiver_package(GENERIC_HOLDER, r#"use crate::holder::Kid;
pub fn run() -> u8 {
    struct Holder { child: Kid }
    let h: Holder = Holder { child: Kid { x: 0 } };
    h.child.area() + h.child.x
}
"#);
    edit_concrete_members(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Kid::area"), [
        "NameOnly src/user.rs#run — Call h.child.area@5:13 (unmodeled_scope_rule)",
    ]);
    assert_eq!(dependents(&report, "Kid::x"), [
        "Resolved src/user.rs#run — Usage Kid { x@4:43",
        "NameOnly src/user.rs#run — Usage h.child.x@5:30 (unmodeled_scope_rule)",
    ]);
}

fn assert_nested_import_alias(import: &str) {
    let user = format!(r#"use crate::outer as imported;
pub fn run() -> u16 {{
    use crate::inner as imported;
    {{
        {import}
        let k = Kid {{ x: 1 }};
        k.x
    }}
}}
"#);
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;
"),
        ("src/outer.rs", NESTED_OUTER),
        ("src/inner.rs", NESTED_INNER),
        ("src/user.rs", &user),
    ]);
    for (file, width) in [("src/outer.rs", "u8"), ("src/inner.rs", "u16")] {
        repo.edit(file, &format!("pub x: {width}"), &format!("/// Coordinate.
    pub x: {width}"));
    }
    let report = run(repo.path());
    assert!(nested_imports_sites(&report, "src/outer.rs", "Kid::x").is_empty());
    let rows = nested_imports_sites(&report, "src/inner.rs", "Kid::x");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|(dependent, _)| dependent.tier == tree_hugger::package::references::Tier::Resolved));
    assert_eq!(rows.iter().map(|(_, site)| site.written.as_str()).collect::<Vec<_>>(), ["Kid { x", "k.x"]);
}

#[test]
fn r6_f1_rust_named_import_resolves_its_head_in_its_own_block() {
    assert_nested_import_alias("use imported::Kid;");
}

#[test]
fn r6_f1_rust_glob_resolves_its_head_in_its_own_block() {
    assert_nested_import_alias("use imported::*;");
}

#[test]
fn r6_f1_rust_a_nested_glob_can_shadow_a_block_local_type() {
    let repo = receiver_package(GENERIC_HOLDER, r#"pub fn run() -> u8 {
    struct Kid;
    {
        use crate::holder::*;
        let k = Kid { x: 2 };
        k.area()
    }
}
"#);
    edit_concrete_members(&repo);
    assert_eq!(dependents(&run(repo.path()), "Kid::area"), [
        "Resolved src/user.rs#run — Call k.area@6:11",
    ]);
}

#[test]
fn r6_f1_rust_named_value_shadows_only_the_value_half_of_a_glob() {
    use tree_hugger::package::references::{PackageInventory, PackageScope, package_targets};
    use tree_hugger::change::CachePolicy;

    let repo = receiver_package(
        "pub struct Kid(pub u8);
impl Kid { pub fn area(&self) -> u8 { self.0 } }
",
        r#"use crate::holder::*;
use crate::action as Kid;
pub fn module_call(k: Kid) -> u8 { k.area() + Kid(1) }
pub fn block_call() -> u8 {
    use crate::holder::*;
    use crate::action as Kid;
    let k: Kid = crate::holder::Kid(2);
    k.area() + Kid(1)
}
"#,
    );
    repo.write("src/lib.rs", "pub mod holder; pub mod user;
pub fn action(n: u8) -> u8 { n }
");
    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap();
    let targets = package_targets(&inventory, &root.join("src/user.rs"), CachePolicy::Disabled);
    for line in [3, 8] {
        let found = targets.targets.iter().filter(|(span, _)| span.start.line == line)
            .map(|(_, target)| target.qualified_name.as_str()).collect::<Vec<_>>();
        assert!(found.ends_with(&["Kid::area", "action"]), "{line}: {found:?}");
        assert!(!found.contains(&"Kid") || line == 3, "{line}: {found:?}");
    }
}

#[test]
fn r6_f1_rust_recursive_block_imports_do_not_hide_qualified_controls() {
    let repo = receiver_package(GENERIC_HOLDER, r#"use crate::holder::Kid;
pub fn run() -> u8 {
    use A::Kid as B;
    use B::Kid as A;
    use A::*;
    let direct: crate::holder::Kid = crate::holder::Kid { x: 2 };
    let _ = A::area(&direct);
    direct.area()
}
"#);
    edit_concrete_members(&repo);
    assert_eq!(dependents(&run(repo.path()), "Kid::area"), [
        "Resolved src/user.rs#run — Call direct.area@8:12",
    ]);
}

#[test]
fn r6_f1_rust_a_bare_value_use_does_not_compete_with_the_type_namespace() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{PackageInventory, PackageScope, package_targets};

    let repo = receiver_package(
        "pub struct Kid { pub x: u8 }
",
        r#"use crate::holder::Kid;
pub fn run() -> u8 {
    use crate::action as Kid;
    let action = Kid;
    action(2)
}
"#,
    );
    repo.write("src/lib.rs", "pub mod holder; pub mod user;
pub fn action(n: u8) -> u8 { n }
");
    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap();
    let targets = package_targets(&inventory, &root.join("src/user.rs"), CachePolicy::Disabled);
    assert_eq!(targets.targets.iter().filter(|(span, _)| span.start.line == 4)
        .map(|(_, target)| target.qualified_name.as_str()).collect::<Vec<_>>(), ["action"]);
}

fn assert_glob_provided_import_head(import: &str, overlap: bool) {
    let user = format!(r#"pub fn run() -> u8 {{
    use crate::holder::*;
    {import}
    let k = Kid {{ x: 2 }};
    k.area()
}}
"#);
    let lib = if overlap {
        "pub mod holder; pub mod user;\npub mod imported { pub struct Kid { pub x: u8 } }\n"
    } else {
        "pub mod holder; pub mod user;\n"
    };
    let holder = "pub mod imported {\n    pub struct Kid { pub x: u8 }\n    impl Kid { pub fn area(&self) -> u8 { 1 } }\n}\n";
    let user = if overlap { format!("use crate::imported;\n{user}") } else { user };
    let repo = Repo::committed(&[MANIFEST, ("src/lib.rs", lib), ("src/holder.rs", holder), ("src/user.rs", &user)]);
    repo.edit("src/holder.rs", "-> u8 { 1 }", "-> u8 { 3 }");
    let report = run(repo.path());
    let expected = if overlap {
        "NameOnly src/user.rs#run — Call k.area@6:7 (ambiguous_binding)"
    } else {
        "Resolved src/user.rs#run — Call k.area@5:7"
    };
    assert_eq!(dependents(&report, "imported::Kid::area"), [expected]);
}

#[test]
fn r6_f1_rust_sibling_glob_can_supply_a_named_import_path() {
    assert_glob_provided_import_head("use imported::Kid;", false);
}

#[test]
fn r6_f1_rust_sibling_glob_can_supply_a_glob_import_path() {
    assert_glob_provided_import_head("use imported::*;", false);
}

#[test]
fn r6_f1_rust_qualifier_from_glob_cannot_shadow_a_distinct_outer_import() {
    assert_glob_provided_import_head("use imported::Kid;", true);
    assert_glob_provided_import_head("use imported::*;", true);
}

#[test]
fn r6_f1_rust_many_unqualified_block_globs_keep_the_single_target() {
    const GLOBS: usize = 13;
    let modules: String = (0..GLOBS).map(|index| format!("mod a{index};\n")).collect();
    let imports: String = (0..GLOBS).map(|index| format!("    use a{index}::*;\n")).collect();
    let lib = format!("{modules}pub fn run() -> u8 {{\n{imports}    action()\n}}\n");
    let paths: Vec<_> = (0..GLOBS).map(|index| format!("src/a{index}.rs")).collect();
    let mut files = vec![MANIFEST, ("src/lib.rs", lib.as_str())];
    files.extend(paths.iter().map(|path| (path.as_str(), if path == "src/a0.rs" { "pub fn action() -> u8 { 1 }\n" } else { "" })));
    let repo = Repo::committed(&files);
    repo.edit("src/a0.rs", "-> u8 { 1 }", "-> u8 { 3 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "action"), [
        "Resolved src/lib.rs#run — Call action@28:5",
    ]);
    assert_eq!(route(&report, "action", "src/lib.rs", "run"), ["Glob src/lib.rs:15"]);
}

fn conditional_imports_package(module_imports: &str, block_imports: &str) -> Repo {
    let user = format!(r#"{module_imports}
pub struct Local;
pub fn run() -> u8 {{
    {{
        {block_imports}
        let mut typed: Kid = Kid {{ x: 1 }};
        let made = Kid::make();
        let Kid {{ x }} = made;
        typed.x = x;
        let boxed: std::boxed::Box<Kid> = Box::new(Kid {{ x: 4 }});
        struct Holder;
        impl Shape for Holder {{}}
        trait Probe {{ fn probe(&self) -> u8; }}
        impl Probe for Kid {{
            fn probe(&self) -> u8 {{ self.area() + Self::area(self) + self.x }}
        }}
        impl crate::outer::Shape for Pick {{}}
        typed.area() + typed.x + made.area() + made.x + boxed.area() + boxed.x
    }}
}}
pub fn relay() {{ let _ = run(); }}
"#);
    Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;\n"),
        ("src/outer.rs", NESTED_OUTER),
        ("src/inner.rs", NESTED_INNER),
        ("src/user.rs", &user),
    ])
}

fn edit_conditional_import_targets(repo: &Repo) {
    for path in ["src/outer.rs", "src/inner.rs"] {
        repo.edit(path, "pub x:", "/// Coordinate.\n    pub x:");
        repo.edit(path, "    pub fn make", "    /// Construct a kid.\n    pub fn make");
        repo.edit(path, "    pub fn area", "    /// Measure a kid.\n    pub fn area");
        repo.edit(path, "pub trait Shape", "/// Marker.\npub trait Shape");
    }
}

fn assert_conditional_imports(module_imports: &str, block_imports: &str, limited: bool) {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{EvidenceKind, ResolutionLimit, Tier};
    use tree_hugger::shared::FieldAccess;

    let repo = conditional_imports_package(module_imports, block_imports);
    edit_conditional_import_targets(&repo);
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut req = request(repo.path(), 1);
        req.cache = policy;
        let report = tree_hugger::blast_radius(req).unwrap();
        for (name, mut expected) in [
            ("Kid::area", vec![("boxed.area", None), ("made.area", None), ("Self::area", None), ("self.area", None), ("typed.area", None)]),
            ("Kid::make", vec![("Kid::make", None)]),
            ("Kid::x", vec![
                ("boxed.x", Some(FieldAccess::Read)), ("Kid { x", Some(FieldAccess::Initializer)),
                ("Kid { x", Some(FieldAccess::Initializer)), ("Kid { x", Some(FieldAccess::Pattern)), ("made.x", Some(FieldAccess::Read)),
                ("self.x", Some(FieldAccess::Read)), ("typed.x", Some(FieldAccess::Read)), ("typed.x", Some(FieldAccess::Write)),
            ]),
            ("Shape", vec![("Shape", None)]),
        ] {
            expected.sort_unstable();
            for path in ["src/outer.rs", "src/inner.rs"] {
                let rows = nested_imports_sites(&report, path, name);
                let mut sites: Vec<_> = rows.iter()
                    .filter(|(_, site)| name != "Shape" || (site.kind == EvidenceKind::Implements && site.written == "Shape"))
                    .map(|(dependent, site)| {
                        assert!(!dependent.dangling);
                        if limited {
                            assert_eq!(dependent.tier, Tier::NameOnly, "{name}: {dependent:?}");
                            assert_eq!(site.limit, Some(ResolutionLimit::ConditionalDeclaration), "{name}: {site:?}");
                        } else {
                            assert_eq!(dependent.tier, Tier::Resolved, "{name}: {dependent:?}");
                            assert_eq!(site.limit, None);
                        }
                        assert_eq!(dependent.distance, 1);
                        (site.written.as_str(), site.field_access)
                    }).collect();
                sites.sort_unstable();
                if limited || path == "src/outer.rs" {
                    assert_eq!(sites, expected, "{name}: {path}");
                } else {
                    assert!(sites.is_empty(), "{name}: {path}: {sites:?}");
                }
            }
        }
        let outer = nested_imports_sites(&report, "src/outer.rs", "Shape");
        let qualified: Vec<_> = outer.iter().filter(|(_, site)| {
            site.kind == EvidenceKind::Implements && site.written == "crate::outer::Shape"
        }).collect();
        assert_eq!(qualified.len(), 1, "{outer:?}");
        let (dependent, site) = qualified[0];
        assert_eq!(dependent.tier, Tier::Resolved);
        assert_eq!(site.limit, None);
        let owner = dependent.owner.as_ref().map(|owner| owner.qualified_name.as_str());
        let self_type_competes = block_imports == GATED_INNER_GLOB;
        assert_eq!(owner, if self_type_competes { None } else { Some("Local") });
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

const OUTER_NAMED: &str = "use crate::outer::{Kid, Shape};\nuse self::Local as Pick;";
const OUTER_GLOB: &str = "use crate::outer::*;\nuse self::Local as Pick;";
const GATED_INNER_NAMED: &str = "#[cfg(any())] use crate::inner::{Kid, Shape};";
const GATED_INNER_GLOB: &str = "#[cfg(any())] use crate::inner::*;";
const LOCAL_PICK: &str = "use self::Local as Pick;";

#[test]
fn r6_f2_rust_nested_gated_named_import_preserves_outer_named_candidates() {
    assert_conditional_imports(OUTER_NAMED, GATED_INNER_NAMED, true);
}

#[test]
fn r6_f2_rust_nested_gated_glob_preserves_outer_named_candidates() {
    assert_conditional_imports(OUTER_NAMED, GATED_INNER_GLOB, true);
}

#[test]
fn r6_f2_rust_gated_named_import_preserves_its_module_wildcard_fallback() {
    assert_conditional_imports(&format!("{OUTER_GLOB}\n{GATED_INNER_NAMED}"), "", true);
}

#[test]
fn r6_f2_rust_gated_named_import_preserves_its_block_wildcard_fallback() {
    assert_conditional_imports(LOCAL_PICK, &format!("use crate::outer::*;\n{GATED_INNER_NAMED}"), true);
}

#[test]
fn r6_f2_rust_ungated_module_name_hides_a_gated_wildcard() {
    assert_conditional_imports(&format!("{OUTER_NAMED}\n{GATED_INNER_GLOB}"), "", false);
}

#[test]
fn r6_f2_rust_ungated_block_name_hides_a_gated_wildcard() {
    assert_conditional_imports("", &format!("{OUTER_NAMED}\n{GATED_INNER_GLOB}"), false);
}

#[test]
fn r6_f2_rust_removal_beneath_a_gated_glob_never_establishes_a_dangling_path() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{ResolutionLimit, Tier};
    use tree_hugger::shared::FieldAccess;

    let repo = conditional_imports_package(OUTER_NAMED, GATED_INNER_GLOB);
    repo.write("src/inner.rs", "pub struct Kid;\npub trait Shape {}\npub struct Pick;\n");
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut req = request(repo.path(), 2);
        req.cache = policy;
        let report = tree_hugger::blast_radius(req).unwrap();
        for (name, mut expected) in [
            ("Kid::area", vec![("boxed.area", None), ("made.area", None), ("Self::area", None), ("self.area", None), ("typed.area", None)]),
            ("Kid::make", vec![("Kid::make", None)]),
            ("Kid::x", vec![
                ("boxed.x", Some(FieldAccess::Read)), ("Kid { x", Some(FieldAccess::Initializer)),
                ("Kid { x", Some(FieldAccess::Initializer)), ("Kid { x", Some(FieldAccess::Pattern)), ("made.x", Some(FieldAccess::Read)),
                ("self.x", Some(FieldAccess::Read)), ("typed.x", Some(FieldAccess::Read)), ("typed.x", Some(FieldAccess::Write)),
            ]),
        ] {
            let rows = nested_imports_sites(&report, "src/inner.rs", name);
            let mut sites: Vec<_> = rows.iter().map(|(dependent, site)| {
                assert_eq!(dependent.tier, Tier::NameOnly, "{dependent:?}");
                assert_eq!(site.limit, Some(ResolutionLimit::ConditionalDeclaration));
                assert!(!dependent.dangling);
                assert_eq!(dependent.distance, 1);
                (site.written.as_str(), site.field_access)
            }).collect();
            sites.sort_unstable();
            expected.sort_unstable();
            assert_eq!(sites, expected, "{name}");
        }
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn r6_f2_rust_gated_standard_pointer_shadows_keep_the_standard_alternative() {
    use tree_hugger::package::references::ResolutionLimit::ConditionalDeclaration;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;\n"),
        ("src/outer.rs", "pub struct Kid { pub x: u8 }\n"),
        ("src/inner.rs", "pub struct Box<T> { pub x: u16, pub inner: T }\npub mod boxed { pub use super::Box; }\n"),
        ("src/user.rs", r#"use crate::outer::Kid;
#[cfg(any())] use crate::inner::Box;
#[cfg(any())] use crate::inner as std;
pub fn bare(k: Box<Kid>) -> u8 { k.x }
pub fn qualified(k: std::boxed::Box<Kid>) -> u8 { k.x }
pub fn absolute(k: ::std::boxed::Box<Kid>) -> u8 { k.x }
"#),
    ]);
    repo.edit("src/outer.rs", "pub x:", "/// Edit.\n    pub x:");
    repo.edit("src/inner.rs", "pub x:", "/// Edit.\n    pub x:");
    let findings = run(repo.path());
    for (path, name, expected) in [
        ("src/outer.rs", "Kid::x", vec![("k.x", None), ("k.x", Some(ConditionalDeclaration)), ("k.x", Some(ConditionalDeclaration))]),
        ("src/inner.rs", "Box::x", vec![("k.x", Some(ConditionalDeclaration)), ("k.x", Some(ConditionalDeclaration))]),
    ] {
        let mut observed: Vec<_> = nested_imports_sites(&findings, path, name).iter()
            .map(|(_, site)| (site.written.as_str(), site.limit)).collect();
        observed.sort_unstable();
        assert_eq!(observed, expected, "{path} {name}");
    }
}

#[test]
fn r6_f2_rust_gated_block_item_keeps_the_outer_type_as_a_candidate() {
    use tree_hugger::package::references::{ResolutionLimit, Tier};

    let repo = conditional_imports_package(OUTER_NAMED, "#[cfg(any())] struct Kid { x: u16 }");
    edit_conditional_import_targets(&repo);
    let report = run(repo.path());
    let outer = nested_imports_sites(&report, "src/outer.rs", "Kid::x");
    assert_eq!(outer.len(), 8);
    assert!(outer.iter().all(|(dependent, site)| {
        dependent.tier == Tier::NameOnly && site.limit == Some(ResolutionLimit::ConditionalDeclaration)
    }), "{outer:?}");
}

#[test]
fn r6_f2_rust_qualified_named_and_glob_routes_keep_the_endpoint_condition() {
    use tree_hugger::package::references::{ResolutionLimit, Tier};

    let repo = conditional_imports_package(
        "use self::Local as Pick;\nuse crate::outer::*;\nuse crate::gates::named::Kid;",
        "use crate::gates::glob::*;",
    );
    repo.edit("src/lib.rs", "pub mod user;", r#"pub mod user;
pub mod gates {
    #[cfg(all())] pub mod named { pub use crate::inner::Kid; }
    #[cfg(all())] pub use crate::inner as glob;
}
"#);
    edit_conditional_import_targets(&repo);
    let report = run(repo.path());
    // The block glob can hide the named type across scopes only while active.
    // The named module path can do the same to the module glob.
    for path in ["src/outer.rs", "src/inner.rs"] {
        let rows = nested_imports_sites(&report, path, "Kid::x");
        assert_eq!(rows.len(), 8, "{path}: {rows:?}");
        assert!(rows.iter().all(|(dependent, site)| {
            dependent.tier == Tier::NameOnly && site.limit == Some(ResolutionLimit::ConditionalDeclaration)
        }), "{path}: {rows:?}");
    }
}

#[test]
fn r6_f2_rust_unconditional_route_to_the_same_identity_supplies_the_proof() {
    use tree_hugger::package::references::{RouteKind, Tier};

    let repo = conditional_imports_package(
        "use self::Local as Pick;\nuse crate::outer::*;\n#[cfg(any())] use crate::outer::Kid;",
        "#[cfg(any())] use crate::outer::Kid;",
    );
    edit_conditional_import_targets(&repo);
    let report = run(repo.path());
    let rows = nested_imports_sites(&report, "src/outer.rs", "Kid::make");
    assert_eq!(rows.len(), 1);
    let (dependent, site) = rows[0];
    assert_eq!(dependent.tier, Tier::Resolved);
    assert_eq!(site.limit, None);
    assert_eq!(site.route.len(), 1);
    assert_eq!(site.route[0].kind, RouteKind::Glob);
    assert_eq!(site.route[0].span.start.line, 2);
    assert!(nested_imports_sites(&report, "src/inner.rs", "Kid::make").is_empty());
}

#[test]
fn r6_f2_rust_lone_gated_binding_preserves_the_existing_policy() {
    use tree_hugger::package::references::{ResolutionLimit, Tier};

    let repo = conditional_imports_package(
        "use self::Local as Pick;\n#[cfg(all())] use crate::outer::{Kid, Shape};",
        "",
    );
    edit_conditional_import_targets(&repo);
    let report = run(repo.path());
    let rows = nested_imports_sites(&report, "src/outer.rs", "Kid::make");
    assert_eq!(rows.len(), 1);
    let (dependent, site) = rows[0];
    assert_eq!(dependent.tier, Tier::Resolved);
    assert_eq!(site.limit, None::<ResolutionLimit>);
    assert!(nested_imports_sites(&report, "src/inner.rs", "Kid::make").is_empty());
}

#[test]
fn r6_f2_rust_a_conditional_constructor_return_keeps_its_coverage_reason() {
    let repo = receiver_package(
        r#"#[cfg(all())] use self::Kid as Returned;
#[cfg(any())] use self::Other as Returned;
pub struct Kid { pub x: u8 }
pub struct Other { pub x: u16 }
impl Kid {
    pub fn make() -> Returned { Self { x: 0 } }
}
"#,
        "use crate::holder::Kid;\npub fn run() -> u8 { let made = Kid::make(); made.x }\n",
    );
    repo.edit("src/holder.rs", "pub x: u8", "/// Edit.\n    pub x: u8");
    assert_eq!(dependents(&run(repo.path()), "Kid::x"), [
        "Established src/holder.rs#Kid::make — Usage Self { x@7:40",
        "NameOnly src/user.rs#run — Usage made.x@2:51 (conditional_declaration)",
    ]);
}

#[test]
fn r6_f2_rust_base_uncertainty_rules_out_a_dangling_field_when_current_lookup_misses() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{ResolutionLimit, Tier};

    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;\n"),
        ("src/outer.rs", "pub struct Kid { pub x: u8 }\n"),
        ("src/inner.rs", "pub struct Kid { pub x: u16 }\n"),
        ("src/user.rs", r#"use crate::outer::*;
#[cfg(any())] use crate::inner::Kid;
pub fn run(k: Kid) { let _ = k.x; }
pub fn relay(k: Kid) { run(k); }
"#),
    ]);
    repo.write("src/inner.rs", "");
    repo.write("src/outer.rs", "pub struct Kid {}\n");
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut req = request(repo.path(), 2);
        req.cache = policy;
        let report = tree_hugger::blast_radius(req).unwrap();
        let rows = nested_imports_sites(&report, "src/inner.rs", "Kid::x");
        assert_eq!(rows.len(), 1, "{rows:?}");
        let (dependent, site) = rows[0];
        assert_eq!(dependent.tier, Tier::NameOnly);
        assert_eq!(dependent.distance, 1);
        assert!(!dependent.dangling);
        assert_eq!(site.written, "k.x");
        assert_eq!(site.limit, Some(ResolutionLimit::ConditionalDeclaration));
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

const GATED_TYPED_BINDINGS_LIB: (&str, &str) = ("src/lib.rs", "pub mod outer; pub mod inner; pub mod user;\n");

fn gated_typed_binding_package(user: &str) -> Repo {
    let repo = Repo::committed(&[
        MANIFEST,
        GATED_TYPED_BINDINGS_LIB,
        ("src/outer.rs", "pub struct Kid { pub x: u8 }\n"),
        ("src/inner.rs", "pub struct Kid { pub x: u16 }\n"),
        ("src/user.rs", user),
    ]);
    repo.edit("src/outer.rs", "pub x:", "/// Edit.\n    pub x:");
    repo.edit("src/inner.rs", "pub x:", "/// Edit.\n    pub x:");
    repo
}

fn assert_gated_typed_binding(repo: &Repo, use_text: &str) {
    use tree_hugger::package::references::{ResolutionLimit, Tier};

    let report = run(repo.path());
    for path in ["src/outer.rs", "src/inner.rs"] {
        let rows = nested_imports_sites(&report, path, "Kid::x");
        let calls: Vec<_> = rows.iter()
            .filter(|(dependent, site)| dependent.owner.as_ref().is_some_and(|owner| owner.name == "run") && site.written == use_text)
            .collect();
        assert_eq!(calls.len(), 1, "{path}: {rows:?}");
        let (dependent, site) = calls[0];
        assert_eq!(dependent.tier, Tier::NameOnly, "{path}: {dependent:?}");
        assert_eq!(site.limit, Some(ResolutionLimit::ConditionalDeclaration));
    }
    let outer = nested_imports_sites(&report, "src/outer.rs", "Kid::x");
    let controls: Vec<_> = outer.iter().filter(|(dependent, site)| {
        dependent.owner.as_ref().is_some_and(|owner| owner.name == "control") && site.written == use_text
    }).collect();
    assert_eq!(controls.len(), 1, "{outer:?}");
    assert_eq!(controls[0].0.tier, Tier::Resolved);
    assert_eq!(controls[0].1.limit, None);
    let inner = nested_imports_sites(&report, "src/inner.rs", "Kid::x");
    assert!(inner.iter().all(|(dependent, site)| {
        dependent.owner.as_ref().is_none_or(|owner| owner.name != "control") || site.written != use_text
    }), "{inner:?}");
}

#[test]
fn r6_f2_rust_gated_typed_local_preserves_the_previous_binding() {
    let repo = gated_typed_binding_package(r#"use crate::{outer, inner};
pub fn run() -> u8 {
    let k: outer::Kid = outer::Kid { x: 1 };
    #[cfg(any())] let k: inner::Kid = inner::Kid { x: 1 };
    k.x
}
pub fn control() -> u8 {
    let k: outer::Kid = outer::Kid { x: 1 };
    #[cfg(any())] let k: outer::Kid = outer::Kid { x: 2 };
    k.x
}
"#);
    assert_gated_typed_binding(&repo, "k.x");
}

#[test]
fn r6_f2_rust_gated_typed_parameter_does_not_hide_a_same_named_alternative() {
    let repo = gated_typed_binding_package(r#"use crate::{outer, inner};
pub fn run(#[cfg(any())] k: inner::Kid, k: outer::Kid) -> u8 { k.x }
pub fn control(#[cfg(any())] k: outer::Kid, k: outer::Kid) -> u8 { k.x }
"#);
    assert_gated_typed_binding(&repo, "k.x");
}

#[test]
fn r6_f2_rust_gated_field_type_keeps_the_declared_chain_alternative() {
    let repo = gated_typed_binding_package(r#"use crate::{outer, inner};
pub struct Holder {
    #[cfg(any())] pub child: inner::Kid,
    #[cfg(not(any()))] pub child: outer::Kid,
}
pub struct Control {
    #[cfg(any())] pub child: outer::Kid,
    #[cfg(not(any()))] pub child: outer::Kid,
}
pub fn run(h: Holder) -> u8 { h.child.x }
pub fn control(h: Control) -> u8 { h.child.x }
"#);
    assert_gated_typed_binding(&repo, "h.child.x");
}

fn assert_no_implicit_box_or_std_alternative(lib: &str) {
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", lib),
        ("src/outer.rs", "pub struct Kid { pub x: u8 }\n"),
        ("src/inner.rs", "pub struct Box<T> { pub x: u16, pub inner: T }\npub mod boxed { pub use super::Box; }\n"),
        ("src/user.rs", r#"use crate::outer::Kid;
#[cfg(all())] use crate::inner::Box;
#[cfg(all())] use crate::inner as std;
pub fn bare(k: Box<Kid>) -> u16 { k.x }
pub fn qualified(k: std::boxed::Box<Kid>) -> u16 { k.x }
"#),
    ]);
    repo.edit("src/inner.rs", "pub x:", "/// Edit.\n    pub x:");
    assert_eq!(dependents(&run(repo.path()), "Box::x"), [
        "Resolved src/user.rs#bare — Usage k.x@4:37",
        "Resolved src/user.rs#qualified — Usage k.x@5:54",
    ]);
}

#[test]
fn r6_f2_rust_no_std_does_not_add_an_implicit_box_or_std_alternative() {
    assert_no_implicit_box_or_std_alternative("#![no_std]\npub mod outer; pub mod inner; pub mod user;\n");
}

#[test]
fn r6_f2_rust_no_implicit_prelude_does_not_add_an_implicit_box_or_std_alternative() {
    assert_no_implicit_box_or_std_alternative("pub mod outer; pub mod inner; #[no_implicit_prelude] pub mod user;\n");
}

#[test]
fn r6_f2_rust_competing_unmodeled_local_types_do_not_own_an_impl() {
    use tree_hugger::package::references::{EvidenceKind, Tier};

    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod user;\n"),
        ("src/outer.rs", "pub trait Shape {}\n"),
        ("src/user.rs", r#"pub fn run() {
    struct Kid;
    {
        #[cfg(any())] struct Kid;
        impl crate::outer::Shape for Kid {}
    }
}
pub fn control() {
    struct Kid;
    impl crate::outer::Shape for Kid {}
}
"#),
    ]);
    repo.edit("src/outer.rs", "pub trait Shape", "/// Edited.\npub trait Shape");
    let report = run(repo.path());
    let rows = nested_imports_sites(&report, "src/outer.rs", "Shape");
    assert_eq!(rows.iter().map(|(dependent, site)| {
        (dependent.tier, dependent.owner.as_ref().map(|owner| owner.qualified_name.as_str()), site.kind, site.span.start.line)
    }).collect::<Vec<_>>(), [
        (Tier::Resolved, None, EvidenceKind::Implements, 5),
        (Tier::Resolved, Some("control::Kid"), EvidenceKind::Implements, 10),
    ]);
}

#[test]
fn r6_f2_rust_local_cfg_does_not_exclude_a_package_fallback_from_blast_radius() {
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod outer; pub mod user;\n"),
        ("src/outer.rs", "pub fn action() -> u8 { 1 }\npub trait Shape {}\n"),
        ("src/user.rs", r#"use crate::outer::{Shape, action};
pub fn run() {
    #[cfg(any())] fn action() -> u16 { 2 }
    #[cfg(any())] trait Shape {}
    struct Holder;
    impl Shape for Holder {}
    action();
}
"#),
    ]);
    repo.edit("src/outer.rs", "{ 1 }", "{ 3 }");
    repo.edit("src/outer.rs", "pub trait Shape", "/// Edited.\npub trait Shape");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "action"), [
        "NameOnly src/user.rs#run — Call action@7:5 (conditional_declaration)",
    ]);
    assert_eq!(dependents(&report, "Shape"), [
        "NameOnly src/user.rs#run::Holder — Implements Shape@6:10 (conditional_declaration)",
    ]);
}

#[test]
fn r6_f2_rust_gated_qualifier_competes_with_the_implicit_package_library() {
    use tree_hugger::package::references::{ResolutionLimit, Tier};

    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub fn action() -> u8 { 1 }\n"),
        ("src/main.rs", r#"pub mod inner { pub fn action() -> u16 { 2 } }
#[cfg(any())] use crate::inner as demo;
pub fn run() -> u8 { demo::action() }
pub fn control() -> u8 { ::demo::action() }
fn main() { let _ = run() + control(); }
"#),
    ]);
    repo.edit("src/lib.rs", "{ 1 }", "{ 3 }");
    repo.edit("src/main.rs", "{ 2 }", "{ 4 }");
    let report = run(repo.path());
    for entry in &report.entries {
        let tree_hugger::BlastEntry::Symbol(symbol) = entry else { continue };
        let name = symbol.change.qualified_name.as_str();
        if !matches!(name, "action" | "inner::action") {
            continue;
        }
        let sites: Vec<_> = symbol.dependents.as_ref().unwrap().dependents.iter().flat_map(|dependent| {
            dependent.evidence.iter().map(|site| (dependent.tier, site.span.start.line, site.limit))
        }).collect();
        let conditional = (Tier::NameOnly, 3, Some(ResolutionLimit::ConditionalDeclaration));
        if name == "action" {
            assert_eq!(sites, [(Tier::Resolved, 4, None), conditional]);
        } else {
            assert_eq!(sites, [conditional]);
        }
    }
    assert_eq!(changes(&report).iter().filter(|entry| entry.contains("action")).count(), 2);
}

const SCOPE_OLD: &str = r#"pub struct Old { pub x: u8 }
impl Old {
    pub fn area(&self) -> u8 { self.x }
    pub fn next(self) -> Option<crate::new::New> { None }
    pub fn iter(self) -> [crate::new::New; 0] { [] }
}
pub fn start() -> u8 { 1 }
"#;
const SCOPE_NEW: &str = r#"pub struct New { pub x: u8 }
impl New {
    pub fn area(&self) -> u8 { self.x }
    pub fn make(x: u8) -> Self { Self { x } }
}
"#;
const SCOPE_CONVERT: &str = r#"use crate::{new::New, old::Old};
pub fn written(value: Old) -> u8 {
    let mut value: New = New { x: value.x + value.area() };
    value.x = 10;
    value.x + value.area()
}
pub fn literal(value: Old) -> u8 {
    let value = New { x: value.x + value.area() };
    value.x + value.area()
}
pub fn constructor(value: Old) -> u8 {
    let value = New::make(value.x + value.area());
    value.x + value.area()
}
"#;

fn scope_rust_package(user: &str) -> Repo {
    Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod old; pub mod new; pub mod user;"),
        ("src/old.rs", SCOPE_OLD),
        ("src/new.rs", SCOPE_NEW),
        ("src/user.rs", user),
    ])
}

#[test]
fn review7_scope_rust_initializers_and_following_uses_keep_their_own_sites() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::Tier::Resolved;
    use tree_hugger::shared::FieldAccess;

    let repo = scope_rust_package(SCOPE_CONVERT);
    for path in ["src/old.rs", "src/new.rs"] {
        repo.edit(path, "pub x: u8", "/// Field.\n    pub x: u8");
        repo.edit(path, "    pub fn area", "    /// Measure.\n    pub fn area");
    }
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut req = request(repo.path(), 1);
        req.cache = policy;
        let report = tree_hugger::blast_radius(req).unwrap();
        assert_eq!(scope_sites(&report, "Old::area", "src/user.rs"), [
            (3, 51, "value.area", Resolved), (8, 42, "value.area", Resolved), (12, 43, "value.area", Resolved),
        ]);
        assert_eq!(scope_sites(&report, "New::area", "src/user.rs"), [
            (5, 21, "value.area", Resolved), (9, 21, "value.area", Resolved), (13, 21, "value.area", Resolved),
        ]);
        assert_eq!(scope_sites(&report, "Old::x", "src/user.rs"), [
            (3, 40, "value.x", Resolved), (8, 31, "value.x", Resolved), (12, 33, "value.x", Resolved),
        ]);
        assert_eq!(scope_sites(&report, "New::x", "src/user.rs"), [
            (3, 32, "New { x", Resolved), (4, 11, "value.x", Resolved), (5, 11, "value.x", Resolved),
            (8, 23, "New { x", Resolved), (9, 11, "value.x", Resolved), (13, 11, "value.x", Resolved),
        ]);
        let mut accesses: Vec<_> = nested_imports_sites(&report, "src/new.rs", "New::x").iter()
            .map(|(_, site)| (site.span.start.line, site.field_access.unwrap())).collect();
        accesses.sort_unstable();
        assert_eq!(accesses, [
            (3, FieldAccess::Initializer), (4, FieldAccess::Write), (5, FieldAccess::Read),
            (8, FieldAccess::Initializer), (9, FieldAccess::Read), (13, FieldAccess::Read),
        ]);
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn review7_scope_rust_patterns_keep_prebinding_and_failure_receivers() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = scope_rust_package(r#"use crate::{new::New, old::Old};
pub fn let_else(value: Old) -> u8 {
    let Some(value) = value.next() else { return value.x; };
    value.x + value.area()
}
pub fn condition(value: Old) -> u8 {
    if let Some(value) = value.next() { value.x + value.area() } else { 0 }
}
pub fn fallback(value: Old, maybe: Option<New>) -> u8 {
    if let Some(value) = maybe { value.x + value.area() } else { value.x }
}
pub fn looped(value: Old, mut maybe: Option<New>) -> u8 {
    let mut sum = 0;
    while let Some(value) = maybe.take() { sum += value.x + value.area(); }
    for value in value.iter() { sum += value.x + value.area(); }
    sum
}
pub fn matched(value: Old, maybe: Option<New>) -> u8 {
    match maybe { Some(value) if value.area() > 0 => value.x, _ => value.x }
}
"#);
    for path in ["src/old.rs", "src/new.rs"] {
        repo.edit(path, "pub x: u8", "/// Field.\n    pub x: u8");
        repo.edit(path, "    pub fn area", "    /// Measure.\n    pub fn area");
    }
    for method in ["next", "iter"] {
        repo.edit("src/old.rs", &format!("    pub fn {method}"), &format!("    /// Edit.\n    pub fn {method}"));
    }
    let report = run(repo.path());
    assert_eq!(scope_sites(&report, "Old::next", "src/user.rs"), [
        (3, 29, "value.next", Resolved), (7, 32, "value.next", Resolved),
    ]);
    assert_eq!(scope_sites(&report, "Old::iter", "src/user.rs"), [(15, 24, "value.iter", Resolved)]);
    let fields = scope_sites(&report, "Old::x", "src/user.rs");
    assert_eq!(fields.iter().filter(|site| site.3 == Resolved).map(|site| (site.0, site.1)).collect::<Vec<_>>(), [
        (3, 56), (10, 71), (19, 73),
    ]);
    assert_eq!(fields.iter().filter(|site| site.3 == NameOnly).map(|site| site.0).collect::<Vec<_>>(), [4, 7, 10, 14, 15, 19]);
    for (name, expected) in [
        ("New::x", vec![4, 7, 10, 14, 15, 19]),
        ("Old::area", vec![4, 7, 10, 14, 15, 19]),
        ("New::area", vec![4, 7, 10, 14, 15, 19]),
    ] {
        let sites = scope_sites(&report, name, "src/user.rs");
        assert_eq!(sites.iter().map(|site| (site.0, site.3)).collect::<Vec<_>>(), expected.into_iter().map(|line| (line, NameOnly)).collect::<Vec<_>>());
    }
}

#[test]
fn review7_scope_rust_macro_arguments_bind_after_let_and_respect_item_boundaries() {
    use tree_hugger::package::references::Tier::Resolved;
    let repo = scope_rust_package(r#"use crate::old::start;
macro_rules! invoke { ($f:expr) => { $f() } }
pub fn same() -> u8 { let start: u8 = invoke!(start); start }
pub fn renamed() -> u8 { let output: u8 = invoke!(start); output }
pub fn nested() -> u8 {
    let start = 2;
    const RUN: fn() -> u8 = { macro_rules! argument { ($f:expr) => { $f }; } argument!(start) };
    RUN() + start
}
"#);
    repo.edit("src/old.rs", "{ 1 }", "{ 3 }");
    assert_eq!(scope_sites(&run(repo.path()), "start", "src/user.rs"), [
        (3, 46, "start", Resolved), (4, 51, "start", Resolved), (7, 87, "start", Resolved),
    ]);
}

#[test]
fn review7_scope_rust_typed_closures_and_successive_let_conditions() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = scope_rust_package(r#"use crate::{new::New, old::Old};
pub fn typed(value: Old) -> u8 {
    let f = |value: New| value.area();
    f(New { x: value.area() })
}
pub fn chained(value: Old, other: Option<New>) -> u8 {
    if let Some(value) = value.next() && value.area() > 0 && let Some(value) = other && value.area() > 1 {
        value.area()
    } else { value.area() }
}
pub fn looped(value: Old) {
    while let Some(value) = value.next() && value.area() > 0 { value.area(); }
}
"#);
    repo.edit("Cargo.toml", "2021", "2024");
    repo.recommit();
    for path in ["src/old.rs", "src/new.rs"] {
        repo.edit(path, "    pub fn area", "    /// Measure.\n    pub fn area");
    }
    repo.edit("src/old.rs", "    pub fn next", "    /// Obtain.\n    pub fn next");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "src/user.rs").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("Old::next"), [(7, Resolved), (12, Resolved)]);
    assert_eq!(lines("Old::area"), [
        (4, Resolved), (7, NameOnly), (7, NameOnly), (8, NameOnly), (9, Resolved), (12, NameOnly), (12, NameOnly),
    ]);
    assert_eq!(lines("New::area"), [
        (3, Resolved), (7, NameOnly), (7, NameOnly), (8, NameOnly), (12, NameOnly), (12, NameOnly),
    ]);
}

#[test]
fn review7_scope_rust_pattern_bodies_do_not_create_dangling_or_depth_edges() {
    use tree_hugger::package::references::{ResolutionLimit, Tier};
    let repo = scope_rust_package(r#"use crate::{new::New, old::Old};
pub fn branch(value: Old, other: Option<New>) -> u8 {
    if let Some(value) = other { value.area() } else { 0 }
}
pub fn looped(value: Old, mut other: Option<New>) {
    while let Some(value) = other.take() { value.area(); }
}
pub fn relay(value: Old, other: Option<New>) -> u8 { branch(value, other) }
"#);
    repo.edit("src/old.rs", "    pub fn area(&self) -> u8 { self.x }\n", "");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    let rows = &symbol(&report, "Old::area").dependents.as_ref().unwrap().dependents;
    assert_eq!(scope_sites(&report, "Old::area", "src/user.rs"), [
        (3, 40, "value.area", Tier::NameOnly), (6, 49, "value.area", Tier::NameOnly),
    ]);
    assert!(rows.iter().all(|row| row.distance == 1 && !row.dangling
        && row.evidence.iter().all(|site| site.limit == Some(ResolutionLimit::UnwrittenReceiverType))), "{rows:?}");
}

#[test]
fn review7_scope_rust_same_file_bindings_are_established_at_their_own_sites() {
    use tree_hugger::package::references::Tier::Established;
    let text = format!("pub mod old {{\n{SCOPE_OLD}}}\npub mod new {{\n{SCOPE_NEW}}}\n{SCOPE_CONVERT}");
    let repo = Repo::committed(&[MANIFEST, ("src/lib.rs", &text)]);
    for method in ["old", "new"] {
        let original = if method == "old" { SCOPE_OLD } else { SCOPE_NEW };
        repo.edit("src/lib.rs", original, &original.replace("    pub fn area", "    /// Measure.\n    pub fn area"));
    }
    let report = run(repo.path());
    let sites = |name| scope_sites(&report, name, "src/lib.rs").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(sites("old::Old::area"), [(22, Established), (27, Established), (31, Established)]);
    assert_eq!(sites("new::New::area"), [(24, Established), (28, Established), (32, Established)]);
}
