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
    pub fn next(&self) -> Option<crate::new::New> { None }
    pub fn iter(&self) -> [crate::new::New; 0] { [] }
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
            (3, 41, "value.x", Resolved), (8, 32, "value.x", Resolved), (12, 33, "value.x", Resolved),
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
        (3, 56), (10, 72), (19, 74),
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
    const RUN: fn() -> u8 = { use crate::old::start; macro_rules! argument { ($f:expr) => { $f }; } argument!(start) };
    RUN() + start
}
"#);
    repo.edit("src/old.rs", "{ 1 }", "{ 3 }");
    assert_eq!(scope_sites(&run(repo.path()), "start", "src/user.rs"), [
        (3, 47, "start", Resolved), (4, 51, "start", Resolved), (7, 111, "start", Resolved),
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
        (3, 40, "value.area", Tier::NameOnly), (6, 50, "value.area", Tier::NameOnly),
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
    assert_eq!(sites("old::Old::area"), [(21, Established), (26, Established), (30, Established)]);
    assert_eq!(sites("new::New::area"), [(23, Established), (27, Established), (31, Established)]);
}

#[test]
fn review7_scope_rust_file_local_lexical_intervals_are_preserved() {
    use tree_hugger::TreeFile;
    let repo = scope_rust_package(r#"fn start() -> u8 { 1 }
fn values() -> [fn() -> u8; 0] { [] }
fn ordinary() -> u8 {
    let start = start();
    start
}
fn looped() {
    for values in values() {
        values();
    }
}
"#);
    let file = TreeFile::new(repo.path().join("src/user.rs")).unwrap();
    let records = file.symbol_records().unwrap();
    let evidence = file.reference_evidence().unwrap();
    for (name, outside, inside) in [("start", 4, 5), ("values", 8, 9)] {
        let declared = &records.iter().find(|record| record.identity.name == name && record.kind == tree_hugger::SymbolKindV2::Function).unwrap().id;
        let use_at = |line| evidence.occurrences.iter()
            .find(|site| site.span.start.line == line && site.target.name == name)
            .unwrap_or_else(|| panic!("{name} at {line}: {:?}", evidence.occurrences));
        assert_eq!(use_at(outside).target.id.as_ref(), Some(declared));
        assert_ne!(use_at(inside).target.id.as_ref(), Some(declared));
    }
}

#[test]
fn review7_scope_rust_bare_value_patterns_do_not_create_macro_local_bindings() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = scope_rust_package(r#"use crate::old::{HOLD, start};
macro_rules! invoke { ($f:expr) => { $f }; }
pub fn matched(other: Option<u8>) -> u8 { if let Some(HOLD) = other { invoke!(HOLD) } else { 0 } }
pub fn direct() -> u8 { invoke!(HOLD) }
pub fn bound(other: Option<u8>) -> u8 { if let Some(start) = other { start + invoke!(start) } else { invoke!(start)() } }
mod conditional {
    #[cfg(any())] use crate::old::HOLD;
    pub fn gated(other: Option<u8>) -> u8 {
        if let Some(HOLD) = other { invoke!(HOLD) } else { 0 }
    }
}
"#);
    repo.edit("src/old.rs", "pub fn start", "pub const HOLD: u8 = 0;\npub fn start");
    repo.recommit();
    repo.edit("src/old.rs", "HOLD: u8 = 0", "HOLD: u8 = 1");
    repo.edit("src/old.rs", "{ 1 }", "{ 3 }");
    let report = run(repo.path());
    let constants = scope_sites(&report, "HOLD", "src/user.rs");
    assert_eq!(constants.iter().copied().filter(|site| site.0 <= 5).collect::<Vec<_>>(), [
        (3, 55, "HOLD", Resolved), (3, 79, "HOLD", Resolved), (4, 33, "HOLD", Resolved),
    ]);
    assert_eq!(constants.iter().copied().filter(|site| site.0 == 9).collect::<Vec<_>>(), [
        (9, 21, "HOLD", NameOnly), (9, 45, "HOLD", NameOnly),
    ]);
    assert_eq!(scope_sites(&report, "start", "src/user.rs"), [
        (5, 86, "start", NameOnly), (5, 110, "start", Resolved),
    ]);
}

#[test]
fn review7_scope_rust_replacement_pattern_binding_prevents_dangling() {
    use tree_hugger::package::references::{ResolutionLimit, Tier};
    let repo = scope_rust_package(r#"use crate::old::*;
macro_rules! invoke { ($f:expr) => { $f }; }
pub fn matched(other: Option<u8>) -> u8 { if let Some(HOLD) = other { invoke!(HOLD) } else { 0 } }
pub fn relay(other: Option<u8>) -> u8 { matched(other) }
"#);
    repo.edit("src/old.rs", "pub fn start", "pub const HOLD: u8 = 0;\npub fn start");
    repo.recommit();
    repo.edit("src/old.rs", "pub const HOLD: u8 = 0;\n", "");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(scope_sites(&report, "HOLD", "src/user.rs"), [(3, 79, "HOLD", Tier::NameOnly)]);
    let rows = &symbol(&report, "HOLD").dependents.as_ref().unwrap().dependents;
    assert!(rows.iter().all(|row| row.distance == 1 && !row.dangling
        && row.evidence.iter().all(|site| site.limit == Some(ResolutionLimit::UnmodeledScopeRule))), "{rows:?}");
}

const POINTER_MODEL: &str = r#"pub struct Old { pub start: u8 }
impl Old {
    pub fn area(&self) -> u8 { self.start }
    pub fn get_mut(&mut self) -> &mut Self { self }
    pub fn clone(&mut self) -> u8 { self.start }
    pub fn as_ref(&self) -> u8 { self.start }
}
"#;

fn pointer_package(model: &str, user: &str) -> Repo {
    Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod old; pub mod user; pub mod export;"),
        ("src/old.rs", model),
        ("src/user.rs", user),
        ("src/export.rs", "pub use std::ops::Range as Arc;\npub use std::rc::Rc as Shared;\n"),
    ])
}

fn edit_pointer_members(repo: &Repo, members: &[&str]) {
    for member in members {
        repo.edit("src/old.rs", member, &format!("/// Edit.\n    {member}"));
    }
}

type PointerSite = (u32, u32, Option<tree_hugger::package::references::ResolutionLimit>, Option<tree_hugger::shared::FieldAccess>);

fn pointer_sites(report: &tree_hugger::BlastRadiusReport, name: &str) -> Vec<PointerSite> {
    let mut found: Vec<_> = nested_imports_sites(report, "src/old.rs", name).iter().map(|(_, site)| {
        (site.span.start.line, site.span.start.column, site.limit, site.field_access)
    }).collect();
    found.sort_unstable();
    found
}

fn pointer_site(user: &str, line: u32, name: &str, limit: Option<tree_hugger::package::references::ResolutionLimit>, access: Option<tree_hugger::shared::FieldAccess>) -> PointerSite {
    let column = user.lines().nth(line as usize - 1).unwrap().rfind(name).unwrap() + 1;
    (line, column as u32, limit, access)
}

#[test]
fn review7_pointer_foreign_field_aliases_and_chains_are_limited_across_cache_modes() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    use tree_hugger::shared::FieldAccess::{Read, Write};

    let user = r#"use crate::{export, old::Old};
use std::ops::Range as Box;
pub struct Holder { pub wrapped: export::Arc<Old> }
pub fn first(value: Box<Old>) -> Old { value.start }
pub fn replace(value: &mut Box<Old>, new: Old) { value.start = new; }
pub fn chain(holder: Holder) -> Old { holder.wrapped.start }
pub fn local(a: export::Arc<Old>) -> Old { let wrapped: export::Arc<Old> = a; wrapped.start }
pub fn genuine(value: ::std::boxed::Box<Old>) -> u8 { value.start }
"#;
    let repo = pointer_package(POINTER_MODEL, user);
    edit_pointer_members(&repo, &["pub start:"]);
    repo.edit("src/user.rs", "pub wrapped:", "pub(crate) wrapped:");
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    let expected: Vec<_> = [(4, Read), (5, Write), (6, Read), (7, Read), (8, Read)].into_iter().map(|(line, access)| {
        pointer_site(user, line, "start", (line != 8).then_some(OutsideScope), Some(access))
    }).collect();
    for cache_policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut request = request(repo.path(), 1);
        request.cache = cache_policy;
        let report = tree_hugger::blast_radius(request).unwrap();
        assert_eq!(pointer_sites(&report, "Old::start"), expected);
        assert_eq!(scope_sites(&report, "Holder::wrapped", "src/user.rs"), [(6, pointer_site(user, 6, "wrapped", None, None).1, "holder.wrapped", tree_hugger::package::references::Tier::Established)]);
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn review7_pointer_conditional_identity_and_opaque_glob_compete_with_prelude_box() {
    use tree_hugger::package::references::ResolutionLimit::{ConditionalDeclaration, OutsideScope};
    use tree_hugger::shared::FieldAccess::Read;
    let user = r#"use crate::old::Old;
mod gated {
    use super::Old;
    #[cfg(any())] use std::ops::Range as Box;
    pub fn conditional(v: Box<Old>) -> u8 { v.start }
    pub fn absolute(v: ::std::boxed::Box<Old>) -> u8 { v.start }
}
mod outside {
    use super::Old;
    use foreign::*;
    pub fn range(v: Box<Old>) -> Old { v.start }
    pub fn absolute(v: ::std::boxed::Box<Old>) -> u8 { v.start }
}
mod identical {
    use super::Old;
    #[cfg(any())] use std::boxed::Box;
    pub fn same(v: Box<Old>) -> u8 { v.start }
}
"#;
    let repo = pointer_package(POINTER_MODEL, user);
    edit_pointer_members(&repo, &["pub start:"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Old::start"), [
        pointer_site(user, 5, "start", Some(ConditionalDeclaration), Some(Read)),
        pointer_site(user, 6, "start", None, Some(Read)),
        pointer_site(user, 11, "start", Some(OutsideScope), Some(Read)),
        pointer_site(user, 12, "start", None, Some(Read)),
        pointer_site(user, 17, "start", None, Some(Read)),
    ]);
}

#[test]
fn review7_pointer_genuine_named_exported_and_globbed_identities_keep_fields() {
    use tree_hugger::shared::FieldAccess::Read;
    let user = r#"use crate::old::Old;
use std::rc::Rc as Renamed;
use std::sync::*;
pub fn alias(v: Renamed<Old>) -> u8 { v.start }
pub fn reexport(v: crate::export::Shared<Old>) -> u8 { v.start }
pub fn glob(v: Arc<Old>) -> u8 { v.start }
pub fn direct(v: &Old) -> u8 { v.start }
pub fn block(v: ::std::rc::Rc<Old>) -> u8 {
    use std::rc as pointers;
    let v: pointers::Rc<Old> = v;
    v.start
}
"#;
    let repo = pointer_package(POINTER_MODEL, user);
    edit_pointer_members(&repo, &["pub start:"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Old::start"), [4, 5, 6, 7, 11].map(|line| pointer_site(user, line, "start", None, Some(Read))));
}

#[test]
fn review7_pointer_core_prelude_and_alloc_alias_keep_distinct_proven_fields() {
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "#![no_std]\nextern crate alloc as memory;\npub mod old; pub mod user; pub mod local;"),
        ("src/old.rs", "pub struct Old { pub start: u8 }"),
        ("src/local.rs", "pub struct Box<T> { pub start: T }"),
        ("src/user.rs", r#"use crate::{old::Old, local::*};
use core::prelude::v1::*;
use memory::boxed::Box as Heap;
pub fn local(v: Box<Old>) -> Old { v.start }
pub fn heap(v: Heap<Old>) -> u8 { v.start }
"#),
    ]);
    edit_pointer_members(&repo, &["pub start:"]);
    repo.edit("src/local.rs", "pub start:", "/// Stored value.\n    pub start:");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Old::start"), ["Resolved src/user.rs#heap — Usage v.start@5:37"]);
    assert_eq!(dependents(&report, "Box::start"), ["Resolved src/user.rs#local — Usage v.start@4:38"]);
}

#[test]
fn review7_pointer_builtin_layers_keep_only_proven_method_candidates() {
    use tree_hugger::package::references::ResolutionLimit::{MultipleMemberCandidates, UnsupportedForm};
    use tree_hugger::shared::FieldAccess::Read;
    let user = r#"use crate::old::Old;
use std::{rc::Rc, sync::Arc};
pub fn rc_clone(v: Rc<Old>) -> Rc<Old> { v.clone() }
pub fn arc_clone(v: Arc<Old>) -> Arc<Old> { v.clone() }
pub fn boxed_as_ref(v: Box<Old>) -> u8 { v.as_ref().start }
pub fn shared_copy(v: &Old) -> &Old { v.clone() }
pub fn explicit(v: &mut Old) -> u8 { (*v).clone() }
pub fn direct(v: &Old) -> u8 { v.area() + v.as_ref() }
pub fn field_rc(v: Rc<Old>) -> u8 { v.start }
pub fn field_arc(v: Arc<Old>) -> u8 { v.start }
pub fn ordinary_wrapper(v: &Box<Old>) -> u8 { v.area() }
"#;
    let repo = pointer_package(POINTER_MODEL, user);
    edit_pointer_members(&repo, &["pub start:", "pub fn area", "pub fn clone", "pub fn as_ref"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Old::clone"), [
        pointer_site(user, 3, "clone", Some(UnsupportedForm), None),
        pointer_site(user, 4, "clone", Some(UnsupportedForm), None),
        pointer_site(user, 6, "clone", Some(UnsupportedForm), None),
        pointer_site(user, 7, "clone", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "Old::as_ref"), [
        pointer_site(user, 5, "as_ref", Some(MultipleMemberCandidates), None),
        pointer_site(user, 8, "as_ref", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "Old::area"), [8, 11].map(|line| pointer_site(user, line, "area", None, None)));
    assert_eq!(pointer_sites(&report, "Old::start"), [
        pointer_site(user, 5, "start", Some(tree_hugger::package::references::ResolutionLimit::UnwrittenReceiverType), Some(Read)),
        pointer_site(user, 9, "start", None, Some(Read)),
        pointer_site(user, 10, "start", None, Some(Read)),
    ]);
}

#[test]
fn review7_pointer_nested_generics_raw_pointers_and_explicit_dereference_depth() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;
    use tree_hugger::shared::FieldAccess::Read;
    let model = "pub struct Old<T, U> { pub start: u8, pub args: (T, U) }\nimpl<T, U> Old<T, U> { pub fn clone(&self) -> u8 { self.start } }\n";
    let user = r#"use crate::old::Old;
use std::rc::Rc;
pub fn nested(v: Box<Rc<Old<u8, u16>>>) -> u8 { v.start }
pub fn raw(v: *const Old<u8, u16>) -> u8 { unsafe { (*v).start } }
pub fn ref_copy<'a>(v: &&'a Old<u8, u16>) -> &'a Old<u8, u16> { v.clone() }
pub fn one_deref(v: &Rc<Old<u8, u16>>) -> Rc<Old<u8, u16>> { (*v).clone() }
pub fn two_derefs(v: &Rc<Old<u8, u16>>) -> u8 { (**v).clone() }
pub fn explicit_borrow(v: &Old<u8, u16>) -> &Old<u8, u16> { (&v).clone() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub start:", "pub fn clone"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Old::start"), [3, 4].map(|line| pointer_site(user, line, "start", None, Some(Read))));
    assert_eq!(pointer_sites(&report, "Old::clone"), [5, 6, 7, 8].map(|line| {
        pointer_site(user, line, "clone", (line != 7).then_some(MultipleMemberCandidates), None)
    }));
}

#[test]
fn review7_pointer_typed_self_and_pointer_impl_keep_authored_layers() {
    use tree_hugger::package::references::{ResolutionLimit::MultipleMemberCandidates, Tier};
    let model = r#"pub struct Old { pub start: u8 }
impl Old {
    pub fn clone(&self) -> u8 { self.start }
    pub fn copy(self: std::rc::Rc<Self>) -> std::rc::Rc<Self> { self.clone() }
    pub fn consume(self: std::rc::Rc<Self>) -> u8 { self.start }
    pub fn within(self: std::rc::Rc<Self>) -> u8 { self.consume() }
}
pub trait Show { fn show(&self) -> u8; }
impl Show for std::rc::Rc<Old> {
    fn show(&self) -> u8 { self.start }
}
"#;
    let user = r#"use crate::old::Old;
use std::rc::Rc;
pub fn direct(v: &Old) -> u8 { v.clone() }
pub fn call(v: Rc<Old>) -> u8 { v.consume() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub start:", "pub fn clone", "pub fn consume"]);
    let report = run(repo.path());
    let compiled = repo.read("src/old.rs");
    let line_of = |text: &str| compiled.lines().position(|line| line.contains(text)).unwrap() as u32 + 1;
    let rows = |name| scope_sites(&report, name, "src/old.rs").into_iter().map(|(line, _, written, tier)| (line, written, tier)).collect::<Vec<_>>();
    assert_eq!(rows("Old::start"), [line_of("fn clone"), line_of("fn consume"), line_of("fn show(&self) -> u8 {")].map(|line| (line, "self.start", Tier::Established)));
    assert_eq!(rows("Old::clone"), [(line_of("fn copy"), "self.clone", Tier::NameOnly)]);
    assert_eq!(rows("Old::consume"), [(line_of("fn within"), "self.consume", Tier::Established)]);
    assert_eq!(pointer_sites(&report, "Old::clone"), [pointer_site(user, 3, "clone", None, None)]);
    assert_eq!(pointer_sites(&report, "Old::consume"), [pointer_site(user, 4, "consume", None, None)]);
    let clone = symbol(&report, "Old::clone").dependents.as_ref().unwrap();
    assert!(clone.dependents.iter().any(|row| row.evidence.iter().any(|site| site.limit == Some(MultipleMemberCandidates))));
}

#[test]
fn review7_pointer_custom_deref_preserves_only_own_members() {
    use tree_hugger::package::references::{ResolutionLimit::UnsupportedForm, Tier};
    let user = r#"use crate::old::Old;
use std::ops::Deref as Dereference;
pub struct UserPointer(Old);
impl Dereference for UserPointer {
    type Target = Old;
    fn deref(&self) -> &Old { &self.0 }
}
impl UserPointer { pub fn direct(&self) -> u8 { 1 } }
pub fn wrapped(v: UserPointer) -> u8 { v.area() }
pub fn own(v: UserPointer) -> u8 { v.direct() }
pub fn ordinary(v: &Old) -> u8 { v.area() }
"#;
    let repo = pointer_package(POINTER_MODEL, user);
    edit_pointer_members(&repo, &["pub fn area"]);
    repo.edit("src/user.rs", "pub fn direct(&self) -> u8 { 1 }", "pub fn direct(&self) -> u8 { 2 }");
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Old::area"), [
        pointer_site(user, 9, "area", Some(UnsupportedForm), None),
        pointer_site(user, 11, "area", None, None),
    ]);
    assert_eq!(scope_sites(&report, "UserPointer::direct", "src/user.rs"), [
        (10, pointer_site(user, 10, "direct", None, None).1, "v.direct", Tier::Established),
    ]);
}

#[test]
fn review7_pointer_wrapper_trait_and_reference_trait_compete_at_their_layers() {
    use tree_hugger::package::references::{ResolutionLimit::MultipleMemberCandidates, Tier};
    let model = r#"pub struct Old;
impl Old { pub fn tag(&self) -> u8 { 0 } }
pub trait Extension { fn tag(&self) -> u16 { 1 } }
mod hidden {
    pub trait Hidden { fn area(&self) -> u8; }
    impl Hidden for super::Old { fn area(&self) -> u8 { 2 } }
}
pub trait Visible { fn area(self) -> u16; }
"#;
    let user = r#"use crate::old::{Old, Extension, Visible};
use std::rc::Rc;
impl Extension for Rc<Old> {}
impl Visible for &Old { fn area(self) -> u16 { 3 } }
pub fn wrap(v: Rc<Old>) -> u16 { v.tag() }
pub fn reference(v: &Old) -> u16 { v.area() }
pub fn direct(v: &Old) -> u8 { v.tag() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn tag"]);
    repo.edit("src/old.rs", "fn area(&self) -> u8 { 2 }", "fn area(&self) -> u8 { 4 }");
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Old::tag"), [
        pointer_site(user, 5, "tag", Some(MultipleMemberCandidates), None),
        pointer_site(user, 7, "tag", None, None),
    ]);
    assert_eq!(scope_sites(&report, "Old::area", "src/user.rs"), [
        (6, pointer_site(user, 6, "area", None, None).1, "v.area", Tier::NameOnly),
    ]);
}

#[test]
fn review7_pointer_opaque_extension_imports_limit_only_fallback_method_lookup() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    let user = r#"use crate::old::Old;
use std::rc::Rc;
pub fn named(v: Rc<Old>) -> u16 { use foreign::Extension; v.area() }
pub fn anonymous(v: Rc<Old>) -> u16 { use foreign::Extension as _; v.area() }
pub fn glob(v: Rc<Old>) -> u16 { use foreign::*; v.area() }
pub fn forwarded(v: Rc<Old>) -> u16 { use crate::export::*; v.area() }
pub fn direct(v: &Old) -> u8 { use foreign::Extension as _; v.area() }
pub fn ordinary(v: Rc<Old>) -> u8 { v.area() }
"#;
    let repo = pointer_package(POINTER_MODEL, user);
    repo.write("src/export.rs", "pub use foreign::Extension;");
    repo.recommit();
    edit_pointer_members(&repo, &["pub fn area"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Old::area"), [3, 4, 5, 6, 7, 8].map(|line| {
        pointer_site(user, line, "area", (line <= 6).then_some(OutsideScope), None)
    }));
}

#[test]
fn review7_pointer_removed_package_methods_do_not_make_surviving_calls_dangle() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{ResolutionLimit::{MultipleMemberCandidates, OutsideScope}, Tier};
    let package_clone = "    pub fn clone(self: std::rc::Rc<Self>) -> std::rc::Rc<Self> { self }\n";
    let package_get_mut = "    pub fn get_mut(&mut self) -> &mut Self { self }\n";
    let model = format!("pub struct Old {{ pub start: u8 }}\nimpl Old {{\n{package_clone}{package_get_mut}}}\n");
    let user = r#"use crate::old::Old;
use std::{cell::RefCell as Box, rc::Rc};
pub fn first(value: &mut Box<Old>) -> u8 { value.get_mut().start }
pub fn relay(value: &mut Box<Old>) -> u8 { first(value) }
pub fn copy(value: Rc<Old>) -> Rc<Old> { value.clone() }
pub fn relay_copy(value: Rc<Old>) -> Rc<Old> { copy(value) }
"#;
    let repo = pointer_package(&model, user);
    edit_pointer_members(&repo, &["pub fn clone", "pub fn get_mut"]);
    let before = run(repo.path());
    assert_eq!(pointer_sites(&before, "Old::clone"), [pointer_site(user, 5, "clone", None, None)]);
    assert_eq!(pointer_sites(&before, "Old::get_mut"), [pointer_site(user, 3, "get_mut", Some(OutsideScope), None)]);
    repo.write("src/old.rs", model.replace(package_clone, "").replace(package_get_mut, ""));
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for cache_policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut request = request(repo.path(), 2);
        request.cache = cache_policy;
        let report = tree_hugger::blast_radius(request).unwrap();
        for (name, line, limit) in [("clone", 5, MultipleMemberCandidates), ("get_mut", 3, OutsideScope)] {
            let qualified = format!("Old::{name}");
            assert_eq!(pointer_sites(&report, &qualified), [pointer_site(user, line, name, Some(limit), None)]);
            let rows = &symbol(&report, &qualified).dependents.as_ref().unwrap().dependents;
            assert_eq!(rows.len(), 1, "{rows:?}");
            assert_eq!(rows[0].tier, Tier::NameOnly);
            assert_eq!(rows[0].distance, 1);
            assert!(!rows[0].dangling);
        }
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn review7_pointer_raw_borrow_expression_keeps_its_own_methods() {
    use tree_hugger::package::references::ResolutionLimit::UnsupportedForm;
    let model = "pub struct Old;\nimpl Old { pub fn is_null(&self) -> u8 { 1 } }\n";
    let user = r#"use crate::old::Old;
pub fn raw(v: Old) -> bool { (&raw const v).is_null() }
pub fn borrowed(v: Old) -> u8 { (&v).is_null() }
pub fn dereferenced(v: Old) -> u8 { unsafe { (*(&raw const v)).is_null() } }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn is_null"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Old::is_null"), [2, 3, 4].map(|line| {
        pointer_site(user, line, "is_null", (line == 2).then_some(UnsupportedForm), None)
    }));
}

#[test]
fn review7_pointer_qualified_standard_replacement_blocks_historical_dangling() {
    use tree_hugger::package::references::{ResolutionLimit::OutsideScope, Tier};
    let model = "pub struct Box(pub u8);\nimpl Box { pub fn new(value: u8) -> Self { Self(value) } }\n";
    let user = r#"use crate::old::*;
pub fn first(v: u8) { let _hold = Box::new(v); }
pub fn relay(v: u8) { first(v); }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn new"]);
    let before = run(repo.path());
    assert_eq!(pointer_sites(&before, "Box::new"), [pointer_site(user, 2, "new", None, None)]);
    repo.write("src/old.rs", "");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(pointer_sites(&report, "Box::new"), [pointer_site(user, 2, "new", Some(OutsideScope), None)]);
    let rows = &symbol(&report, "Box::new").dependents.as_ref().unwrap().dependents;
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].tier, Tier::NameOnly);
    assert_eq!(rows[0].distance, 1);
    assert!(!rows[0].dangling);
}

const REVIEW8_CURSOR_METHODS: &str = r#"    pub fn is_sorted(&self) -> u8 { self.start }
    pub fn count(&self) -> u8 { self.start }
"#;

const REVIEW8_CURSOR_CALLS: &str = r#"use crate::old::Cursor;
use std::{rc::Rc, sync::Arc};
pub struct Holder { pub cursor: Box<Cursor> }
pub fn boxed(value: Box<Cursor>) -> bool { value.is_sorted() }
pub fn borrowed(value: &mut Cursor) -> bool { value.is_sorted() }
pub fn counted(value: Cursor) -> usize { value.count() }
pub fn rc(value: Rc<Cursor>) -> bool { value.is_sorted() }
pub fn arc(value: Arc<Cursor>) -> bool { value.is_sorted() }
pub fn dereferenced(value: &Cursor) -> bool { (*value).is_sorted() }
pub fn typed(value: Box<Cursor>) -> bool { let local: Box<Cursor> = value; local.is_sorted() }
pub fn field(holder: Holder) -> bool { holder.cursor.is_sorted() }
pub fn literal() -> usize { let local = Cursor { start: 0 }; local.count() }
pub fn constructed() -> usize { let local = Cursor::new(); local.count() }
pub fn relay(value: Box<Cursor>) -> bool { boxed(value) }
"#;

const REVIEW8_CURSOR_CONTROLS: &str = r#"pub fn direct(value: &Cursor) -> u8 { value.is_sorted() }
pub fn qualified(value: Box<Cursor>) -> u8 { Cursor::is_sorted(&value) }
"#;

fn review8_cursor_model(methods: &str) -> String {
    format!(r#"#[derive(Clone, Copy)]
pub struct Cursor {{ pub start: u8 }}
macro_rules! pass {{ ($arg:expr) => {{ $arg }}; }}
impl Cursor {{
{methods}    pub fn new() -> Self {{ Self {{ start: 0 }} }}
    pub fn mutable(&mut self) -> bool {{ self.is_sorted() }}
    pub fn boxed(self: Box<Self>) -> bool {{ self.is_sorted() }}
    pub fn macro_site(self: Box<Self>) -> bool {{ pass!(self.is_sorted()) }}
}}
impl Iterator for Cursor {{
    type Item = u8;
    fn next(&mut self) -> Option<u8> {{ None }}
}}
"#)
}

#[test]
fn review8_dot_iterator_defaults_limit_all_earlier_receiver_forms() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{EvidenceKind, ResolutionLimit::MultipleMemberCandidates, Tier};

    let user = format!("{REVIEW8_CURSOR_CALLS}{REVIEW8_CURSOR_CONTROLS}");
    let repo = pointer_package(&review8_cursor_model(REVIEW8_CURSOR_METHODS), &user);
    edit_pointer_members(&repo, &["pub fn is_sorted", "pub fn count"]);
    repo.edit("src/user.rs", "pub cursor:", "pub(crate) cursor:");

    for removed in [false, true] {
        if removed {
            repo.write("src/old.rs", review8_cursor_model(""));
            repo.write("src/user.rs", REVIEW8_CURSOR_CALLS.replace("pub cursor:", "pub(crate) cursor:"));
        }
        let cache = tree_hugger::cache::SymbolCache::open(repo.path().join(format!("cache-{removed}.db")));
        for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
            let mut request = request(repo.path(), 2);
            request.cache = policy;
            let report = tree_hugger::blast_radius(request).unwrap();
            let expected = [4, 5, 7, 8, 9, 10, 11].into_iter().chain((!removed).then_some(15)).chain((!removed).then_some(16))
                .map(|line| pointer_site(&user, line, "is_sorted", (line < 15).then_some(MultipleMemberCandidates), None))
                .collect::<Vec<_>>();
            assert_eq!(pointer_sites(&report, "Cursor::is_sorted"), expected);
            assert_eq!(pointer_sites(&report, "Cursor::count"), [6, 12, 13].map(|line| {
                pointer_site(&user, line, "count", Some(MultipleMemberCandidates), None)
            }));
            let model = repo.read("src/old.rs");
            let line_of = |name| model.lines().position(|line| line.contains(name)).unwrap() as u32 + 1;
            let rows = symbol(&report, "Cursor::is_sorted").dependents.as_ref().unwrap();
            let self_sites: Vec<_> = rows.dependents.iter().filter(|row| row.path.ends_with("src/old.rs")).flat_map(|row| {
                row.evidence.iter().map(|site| (site.span.start.line, row.tier, site.kind, site.limit))
            }).collect();
            assert_eq!(self_sites, ["fn mutable", "fn boxed", "fn macro_site"].map(|name| (
                line_of(name), Tier::NameOnly,
                if name == "fn macro_site" { EvidenceKind::Usage } else { EvidenceKind::Call },
                Some(MultipleMemberCandidates),
            )));
            for name in ["Cursor::is_sorted", "Cursor::count"] {
                let rows = symbol(&report, name).dependents.as_ref().unwrap();
                assert!(rows.dependents.iter().all(|row| row.distance == 1 && !row.dangling), "unexpected deeper or dangling use: {rows:?}");
                for (row, site) in nested_imports_sites(&report, "src/old.rs", name) {
                    let expected = if !removed && name == "Cursor::is_sorted" && site.span.start.line >= 15 {
                        Tier::Resolved
                    } else {
                        Tier::NameOnly
                    };
                    assert_eq!(row.tier, expected, "{site:?}");
                }
            }
            assert_eq!(scope_sites(&report, "Holder::cursor", "src/user.rs"), [
                (11, pointer_site(&user, 11, "cursor", None, None).1, "holder.cursor", Tier::Established),
            ]);
        }
        assert_nested_occurrences_cached(&repo, &cache);
    }
}

#[test]
fn review8_dot_owned_extension_imports_do_not_hide_exact_inherent_receivers() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let model = r#"pub struct Value;
impl Value {
    pub fn rank(&self) -> u8 { 1 }
    pub fn take(self) -> u8 { 2 }
}
"#;
    let user = r#"use crate::old::Value;
pub fn named(v: Value) -> bool { use ext::Rank; v.rank() }
pub fn anonymous(v: Value) -> bool { use ext::Rank as _; v.rank() }
pub fn glob(v: Value) -> bool { use ext::*; v.rank() }
pub fn named_ref(v: &Value) -> u8 { use ext::Rank; v.rank() }
pub fn anonymous_ref(v: &Value) -> u8 { use ext::Rank as _; v.rank() }
pub fn glob_ref(v: &Value) -> u8 { use ext::*; v.rank() }
pub fn value(v: Value) -> u8 { use ext::*; v.take() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn rank", "pub fn take"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::rank"), [2, 3, 4, 5, 6, 7].map(|line| {
        pointer_site(user, line, "rank", (line <= 4).then_some(OutsideScope), None)
    }));
    assert_eq!(pointer_sites(&report, "Value::take"), [pointer_site(user, 8, "take", None, None)]);
}

#[test]
fn review8_dot_package_trait_defaults_follow_owned_and_borrowed_candidate_order() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Value;
pub trait Extension {
    fn rank(self) -> bool where Self: Sized { true }
    fn visit(&self) -> bool { true }
}
impl Extension for Value {}
impl Value {
    pub fn rank(&self) -> u8 { 1 }
    pub fn visit(&mut self) -> u8 { 2 }
}
"#;
    let user = r#"use crate::old::{Extension, Value};
pub fn owned(v: Value) -> bool { v.rank() }
pub fn borrowed(v: &Value) -> u8 { v.rank() }
pub fn shared_first(mut v: Value) -> bool { v.visit() }
pub fn exact_mut(v: &mut Value) -> u8 { v.visit() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn rank", "pub fn visit"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::rank"), [
        pointer_site(user, 2, "rank", Some(MultipleMemberCandidates), None),
        pointer_site(user, 3, "rank", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "Value::visit"), [
        pointer_site(user, 4, "visit", Some(MultipleMemberCandidates), None),
        pointer_site(user, 5, "visit", None, None),
    ]);
}

#[test]
fn review8_dot_blanket_and_reference_trait_defaults_limit_only_fallthrough() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Value;
pub trait Blanket {
    fn rank(self) -> bool where Self: Sized { true }
}
impl<T> Blanket for T {}
pub trait Reference {
    fn check(self) -> bool where Self: Sized { true }
}
impl Reference for &Value {}
impl Value {
    pub fn rank(&self) -> u8 { 1 }
    pub fn check(&mut self) -> u8 { 2 }
}
"#;
    let user = r#"use crate::old::{Blanket, Reference, Value};
pub fn owned(v: Value) -> bool { v.rank() }
pub fn borrowed(v: &Value) -> u8 { v.rank() }
pub fn shared_first(mut v: Value) -> bool { v.check() }
pub fn exact_mut(v: &mut Value) -> u8 { v.check() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn rank", "pub fn check"]);
    let report = run(repo.path());
    for (name, line) in [("rank", 2), ("check", 4)] {
        assert_eq!(pointer_sites(&report, &format!("Value::{name}")), [
            pointer_site(user, line, name, Some(MultipleMemberCandidates), None),
            pointer_site(user, line + 1, name, None, None),
        ]);
    }
}

#[test]
fn review8_dot_shared_standard_traits_compete_only_before_a_later_receiver() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"#[derive(Clone, PartialEq)]
pub struct Value;
#[cfg_attr(all(), derive(Clone))]
pub struct Conditional;
impl Value {
    pub fn clone(&mut self) -> u8 { 1 }
    pub fn to_owned(&mut self) -> u8 { 2 }
    pub fn ne(&mut self, _: &Self) -> u8 { 3 }
    pub fn as_ref(&mut self) -> u8 { 4 }
}
impl Conditional { pub fn clone(&mut self) -> u8 { 5 } }
"#;
    let user = r#"use crate::old::{Conditional, Value};
pub fn clone_owned(mut v: Value) -> Value { v.clone() }
pub fn clone_exact(v: &mut Value) -> u8 { v.clone() }
pub fn own_owned(mut v: Value) -> Value { v.to_owned() }
pub fn own_exact(v: &mut Value) -> u8 { v.to_owned() }
pub fn ne_owned(mut v: Value) -> bool { v.ne(&Value) }
pub fn ne_exact(v: &mut Value) -> u8 { v.ne(&Value) }
pub fn ref_owned(mut v: Value) { let _: &Value = v.as_ref(); }
pub fn ref_exact(v: &mut Value) -> u8 { v.as_ref() }
pub fn conditional_owned(mut v: Conditional) -> Conditional { v.clone() }
pub fn conditional_exact(v: &mut Conditional) -> u8 { v.clone() }
"#;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod old; pub mod user; mod standard_impl;"),
        ("src/old.rs", model),
        ("src/user.rs", user),
        ("src/standard_impl.rs", "use crate::old::Value; impl AsRef<Self> for Value { fn as_ref(&self) -> &Self { self } }"),
    ]);
    edit_pointer_members(&repo, &["pub fn clone", "pub fn to_owned", "pub fn ne", "pub fn as_ref"]);
    repo.edit("src/old.rs", "impl Conditional { pub fn clone", "impl Conditional {
    /// Updated.
    pub fn clone");
    let report = run(repo.path());
    for (name, line) in [("clone", 2), ("to_owned", 4), ("ne", 6), ("as_ref", 8)] {
        let qualified = format!("Value::{name}");
        let observed = pointer_sites(&report, &qualified);
        if name == "clone" {
            // The other receiver either has its own method or is limited by
            // its own derive; it never becomes a resolved edge to Value.
            assert_eq!(observed, [
                pointer_site(user, line, name, Some(MultipleMemberCandidates), None),
                pointer_site(user, line + 1, name, None, None),
                pointer_site(user, 10, name, Some(MultipleMemberCandidates), None),
            ], "{qualified}");
        } else {
            assert_eq!(observed, [
                pointer_site(user, line, name, Some(MultipleMemberCandidates), None),
                pointer_site(user, line + 1, name, None, None),
            ], "{qualified}");
        }
    }
    assert_eq!(pointer_sites(&report, "Conditional::clone"), [
        pointer_site(user, 2, "clone", Some(MultipleMemberCandidates), None),
        pointer_site(user, 10, "clone", Some(MultipleMemberCandidates), None),
        pointer_site(user, 11, "clone", None, None),
    ]);
}

#[test]
fn review8_dot_block_trait_impl_supplies_defaults_outside_its_block() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;
    let model = r#"pub struct Value;
impl Value { pub fn count(&self) -> u8 { 1 } }
const _: () = {
    use core::iter::Iterator as Iter;
    impl Iter for Value {
        type Item = u8;
        fn next(&mut self) -> Option<u8> { None }
    }
};
"#;
    let user = r#"use crate::old::Value;
pub fn owned(v: Value) -> usize { v.count() }
pub fn borrowed(v: &Value) -> u8 { v.count() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn count"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Value::count"), [
        pointer_site(user, 2, "count", Some(MultipleMemberCandidates), None),
        pointer_site(user, 3, "count", None, None),
    ]);
}

#[test]
fn review8_dot_gated_immediate_method_keeps_surviving_candidates() {
    use tree_hugger::package::references::ResolutionLimit::ConditionalDeclaration;
    let model = r#"#[derive(Clone)]
pub struct Token;
impl Token {
    #[cfg(any())]
    pub fn clone(&self) -> u8 { 1 }
    #[cfg(all())]
    pub fn marker(&self) -> u8 { 2 }
}
#[derive(Clone)]
pub struct Definite;
impl Definite { pub fn clone(&self) -> u8 { 3 } }
"#;
    let user = r#"use crate::old::{Definite, Token};
pub fn borrowed(v: &Token) -> Token { v.clone() }
pub fn definite(v: &Definite) -> u8 { v.clone() }
pub fn without_alternative(v: &Token) -> u8 { v.marker() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn clone", "pub fn marker"]);
    repo.edit("src/old.rs", "impl Definite { pub fn clone", "impl Definite {\n    /// Updated.\n    pub fn clone");
    let report = run(repo.path());
    let limited = pointer_site(user, 2, "clone", Some(ConditionalDeclaration), None);
    assert_eq!(pointer_sites(&report, "Token::clone"), [limited]);
    assert_eq!(pointer_sites(&report, "Definite::clone"), [limited, pointer_site(user, 3, "clone", None, None)]);
    assert_eq!(pointer_sites(&report, "Token::marker"), [pointer_site(user, 4, "marker", None, None)]);
}

#[test]
fn review8_dot_nested_conditional_derives_supply_earlier_receivers() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"#[cfg_attr(all(), doc = "derive(Clone)", cfg_attr(all(), derive(Clone)))]
pub struct Token;
impl Token {
    pub fn clone(&mut self) -> u8 { 1 }
}
#[cfg_attr(all(), doc = "derive(Clone)")]
pub struct DocOnly;
impl DocOnly {
    pub fn clone(&mut self) -> u8 { 2 }
}
"#;
    let user = r#"use crate::old::{DocOnly, Token};
pub fn owned(mut value: Token) -> Token { value.clone() }
pub fn immediate(value: &mut Token) -> u8 { value.clone() }
pub fn doc_only(mut value: DocOnly) -> u8 { value.clone() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn clone"]);
    repo.edit("src/old.rs", "    pub fn clone(&mut self) -> u8 { 2 }", "    /// Updated.\n    pub fn clone(&mut self) -> u8 { 2 }");
    let report = run(repo.path());
    let limited = pointer_site(user, 2, "clone", Some(MultipleMemberCandidates), None);
    assert_eq!(pointer_sites(&report, "Token::clone"), [limited, pointer_site(user, 3, "clone", None, None)]);
    assert_eq!(pointer_sites(&report, "DocOnly::clone"), [limited, pointer_site(user, 4, "clone", None, None)]);
}

const REVIEW8_BRIDGE_LOCAL: &str = "pub use crate::old::{Display, Range, min};\n";
const REVIEW8_BRIDGE_OUTSIDE: &str = "pub use std::{cmp::min, fmt::Display, ops::Range};\n";
const REVIEW8_BRIDGE_MODEL: &str = r#"pub fn min(a: u8, b: u8) -> u8 { if a < b { a } else { b } }
pub trait Display { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result; }
pub struct Range<T> { pub start: T, pub end: T }
"#;
const REVIEW8_BRIDGE_USER: &str = r#"use crate::bridge::{Display, Range, min};
macro_rules! call { ($f:ident) => { $f(1, 2) }; }
pub fn bare() -> u8 { min(1, 2) }
pub fn qualified() -> u8 { crate::bridge::min(1, 2) }
pub fn via_macro() -> u8 { call!(min) }
pub fn unrelated() -> u8 { std::cmp::min(1, 2) }
pub fn relay() -> u8 { bare() }
pub struct Item;
impl Display for Item {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "item") }
}
pub struct Holder { inner: Range<u8> }
pub fn read(v: Range<u8>) -> u8 { v.start }
pub fn chained(v: Holder) -> u8 { v.inner.start }
pub fn literal() -> Range<u8> { Range { start: 1, end: 2 } }
pub fn pattern(v: Range<u8>) -> u8 { let Range { start, .. } = v; start }
"#;

#[test]
fn review8_outside_reexports_keep_calls_relations_fields_and_depth_limited_across_cache_modes() {
    use tree_hugger::change::CachePolicy;

    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod old; pub mod bridge; pub mod user;"),
        ("src/old.rs", REVIEW8_BRIDGE_MODEL),
        ("src/bridge.rs", REVIEW8_BRIDGE_LOCAL),
        ("src/user.rs", REVIEW8_BRIDGE_USER),
    ]);
    edit_pointer_members(&repo, &["pub fn min", "pub trait Display", "pub start:"]);
    let local = run(repo.path());
    assert_eq!(dependents(&local, "min"), [
        "Resolved src/user.rs#bare — Call min@3:23",
        "Resolved src/user.rs#qualified — Call crate::bridge::min@4:43",
        "Resolved src/user.rs#via_macro — Usage min@5:34",
    ]);
    assert_eq!(dependents(&local, "Display"), ["Resolved src/user.rs#Item — Implements Display@9:6"]);
    assert_eq!(dependents(&local, "Range::start"), [
        "Resolved src/user.rs#read — Usage v.start@13:37",
        "Resolved src/user.rs#chained — Usage v.inner.start@14:43",
        "Resolved src/user.rs#literal — Usage Range { start@15:41",
        "Resolved src/user.rs#pattern — Usage Range { start@16:50",
    ]);

    repo.write("src/old.rs", "");
    repo.write("src/bridge.rs", REVIEW8_BRIDGE_OUTSIDE);
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = policy;
        let replaced = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(dependents(&replaced, "min"), [
            "NameOnly src/user.rs#bare — Call min@3:23 (outside_scope)",
            "NameOnly src/user.rs#qualified — Call crate::bridge::min@4:43 (outside_scope)",
            "NameOnly src/user.rs#via_macro — Usage min@5:34 (outside_scope)",
        ]);
        assert_eq!(dependents(&replaced, "Display"), ["NameOnly src/user.rs#Item — Implements Display@9:6 (outside_scope)"]);
        assert_eq!(dependents(&replaced, "Range::start"), [
            "NameOnly src/user.rs#read — Usage v.start@13:37 (outside_scope)",
            "NameOnly src/user.rs#chained — Usage v.inner.start@14:43 (outside_scope)",
            "NameOnly src/user.rs#literal — Usage Range { start@15:41 (outside_scope)",
            "NameOnly src/user.rs#pattern — Usage Range { start@16:50 (outside_scope)",
        ]);
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn review8_outside_std_prelude_types_limit_qualified_and_written_receiver_uses() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let user = r#"use crate::old::*;
pub fn string_new() { let _ = String::new(); }
pub fn vec_new() { let _: Vec<u8> = Vec::new(); }
pub fn string_len(v: &String) -> usize { v.len() }
pub fn vec_len(v: &Vec<u8>) -> usize { v.len() }
pub fn from_constructor() -> usize { let text = String::new(); text.len() }
pub fn relay(v: &String) -> usize { string_len(v) }
"#;
    let repo = pointer_package(r#"pub struct String;
impl String { pub fn new() -> Self { Self } pub fn len(&self) -> usize { 0 } }
pub struct Vec<T>(core::marker::PhantomData<T>);
impl<T> Vec<T> { pub fn new() -> Self { Self(core::marker::PhantomData) } pub fn len(&self) -> usize { 0 } }
"#, user);

    let expected: [(&str, &str, &[u32]); 4] = [
        ("String::new", "new", &[2, 6]),
        ("Vec::new", "new", &[3]),
        ("String::len", "len", &[4, 6]),
        ("Vec::len", "len", &[5]),
    ];
    for member in ["pub fn new", "pub fn len"] {
        let old = repo.read("src/old.rs");
        repo.write("src/old.rs", old.replace(member, &format!("\n/// Edit.\n{member}")));
    }
    let before = run(repo.path());
    for (seed, name, lines) in expected {
        assert_eq!(pointer_sites(&before, seed), lines.iter().map(|&line| pointer_site(user, line, name, None, None)).collect::<Vec<_>>());
    }
    repo.write("src/old.rs", "");
    let after = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    for (seed, name, lines) in expected {
        assert_eq!(pointer_sites(&after, seed), lines.iter().map(|&line| pointer_site(user, line, name, Some(OutsideScope), None)).collect::<Vec<_>>());
        assert!(dependents(&after, seed).iter().all(|line| line.starts_with("NameOnly ")));
    }
}

#[test]
fn review8_outside_core_prelude_variants_keep_calls_and_patterns_limited() {
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "#![no_std]\npub mod old; pub mod user;"),
        ("src/old.rs", r#"pub enum Option<T> { Some(T), None }
pub use self::Option::{Some, None};
impl<T> Option<T> {
    pub fn is_some(&self) -> bool { match self { Self::Some(_) => true, Self::None => false } }
}
"#),
        ("src/user.rs", r#"use crate::old::*;
pub fn build() -> Option<u8> { Some(1) }
pub fn bare(v: Option<u8>) -> bool { match v { Some(_) => true, None => false } }
pub fn qualified(v: Option<u8>) -> bool { match v { Option::Some(_) => true, Option::None => false } }
pub fn dot(v: &Option<u8>) -> bool { v.is_some() }
pub fn relay(v: &Option<u8>) -> bool { dot(v) }
"#),
    ]);
    repo.write("src/old.rs", "");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(dependents(&report, "Option::Some"), [
        "NameOnly src/user.rs#build — Call Some@2:32 (outside_scope)",
        "NameOnly src/user.rs#bare — Usage Some@3:48 (outside_scope)",
        "NameOnly src/user.rs#qualified — Usage Option::Some@4:61 (outside_scope)",
    ]);
    assert_eq!(dependents(&report, "Option::None"), [
        "NameOnly src/user.rs#bare — Usage None@3:65 (outside_scope)",
        "NameOnly src/user.rs#qualified — Usage Option::None@4:86 (outside_scope)",
    ]);
    assert_eq!(dependents(&report, "Option::is_some"), ["NameOnly src/user.rs#dot — Call v.is_some@5:40 (outside_scope)"]);
}

#[test]
fn review8_outside_conditional_import_keeps_implicit_types_and_values_in_their_namespaces() {
    use tree_hugger::package::references::ResolutionLimit::ConditionalDeclaration;
    let user = r#"#[cfg(any())]
use crate::old::{String, drop};
pub fn construct() { let _ = String::new(); }
pub fn len(v: &String) -> usize { v.len() }
pub fn explicit(v: &crate::old::String) -> usize { v.len() }
pub fn discard() { drop(1u8); }
pub fn discard_package() { crate::old::drop(1u8); }
"#;
    let repo = pointer_package(r#"pub struct String;
impl String {
    pub fn new() -> Self { Self }
    pub fn len(&self) -> usize { 0 }
}
pub fn drop<T>(_: T) {}
"#, user);
    edit_pointer_members(&repo, &["pub fn new", "pub fn len", "pub fn drop"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "String::new"), [pointer_site(user, 3, "new", Some(ConditionalDeclaration), None)]);
    assert_eq!(pointer_sites(&report, "String::len"), [
        pointer_site(user, 4, "len", Some(ConditionalDeclaration), None),
        pointer_site(user, 5, "len", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "drop"), [
        pointer_site(user, 6, "drop", Some(ConditionalDeclaration), None),
        pointer_site(user, 7, "drop", None, None),
    ]);
}

#[test]
fn review8_outside_value_wildcards_forward_unknown_and_partial_standard_exports() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    use tree_hugger::shared::FieldAccess::Read;

    let user = r#"use crate::bridge::*;
pub fn bare() -> u8 { min(1, 2) }
pub fn qualified() -> u8 { crate::bridge::min(1, 2) }
pub fn via_iter() -> Option<u8> { once(1).next() }
pub fn qualified_iter() -> Option<u8> { crate::bridge::once(1).next() }
pub fn relay() -> u8 { bare() }
pub mod pointers {
    use crate::widget::Widget;
    use std::{rc::*, sync::*};
    pub fn rc(value: Rc<Widget>) -> u8 { value.start }
    pub fn arc(value: Arc<Widget>) -> u8 { value.start }
    pub fn boxed(value: Box<Widget>) -> u8 { value.start }
}
"#;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "pub mod old; pub mod bridge; pub mod widget; pub mod user;"),
        ("src/bridge.rs", "pub use crate::old::*;"),
        ("src/old.rs", "pub fn min(a: u8, b: u8) -> u8 { core::cmp::min(a, b) }\npub fn once(v: u8) -> core::iter::Once<u8> { core::iter::once(v) }"),
        ("src/widget.rs", "pub struct Widget { pub start: u8 }"),
        ("src/user.rs", user),
    ]);
    edit_pointer_members(&repo, &["pub fn min", "pub fn once"]);
    repo.edit("src/widget.rs", "pub start:", "\n/// Stored value.\npub start:");
    let positive = run(repo.path());
    for (seed, sites) in [("min", [2, 3]), ("once", [4, 5])] {
        assert_eq!(pointer_sites(&positive, seed), sites.map(|line| pointer_site(user, line, seed, None, None)));
    }
    repo.write("src/old.rs", "");
    repo.write("src/bridge.rs", "pub use std::{cmp::*, iter::*};");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    for (seed, sites) in [("min", [2, 3]), ("once", [4, 5])] {
        assert_eq!(pointer_sites(&report, seed), sites.map(|line| pointer_site(user, line, seed, Some(OutsideScope), None)));
        assert_eq!(dependents(&report, seed).len(), 2, "no relay for {seed}");
    }
    assert_eq!(dependents(&report, "Widget::start").len(), 3);
    let mut pointer_fields: Vec<_> = nested_imports_sites(&report, "src/widget.rs", "Widget::start").into_iter().map(|(_, site)| {
        (site.span.start.line, site.span.start.column, site.limit, site.field_access)
    }).collect();
    pointer_fields.sort_unstable();
    assert_eq!(pointer_fields, [10, 11, 12].map(|line| pointer_site(user, line, "start", None, Some(Read))));
}

#[test]
fn review8_outside_core_prelude_value_survives_implicit_and_authored_globs() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    let model = "pub fn drop<T>(_: T) {}\n";
    let implicit = r#"use crate::old::*;
pub struct Data;
pub fn discard() { drop(Data); }
pub fn relay() { discard(); }
"#;
    let explicit = r#"use crate::old::*;
pub struct Data;
pub fn discard() { drop(Data); }
pub fn qualified() { crate::old::drop(Data); }
pub fn relay() { discard(); }
"#;
    for (root, user, replacement, sites) in [
        ("#![no_std]\npub mod old; pub mod user;", implicit, "", &[3][..]),
        ("#![no_implicit_prelude]\nextern crate core; pub mod old; pub mod user;", explicit, "pub use crate::core::prelude::v1::*;", &[3, 4][..]),
    ] {
        let repo = Repo::committed(&[MANIFEST, ("src/lib.rs", root), ("src/old.rs", model), ("src/user.rs", user)]);
        edit_pointer_members(&repo, &["pub fn drop"]);
        let proved = run(repo.path());
        assert_eq!(pointer_sites(&proved, "drop"), sites.iter().map(|&line| pointer_site(user, line, "drop", None, None)).collect::<Vec<_>>());
        repo.write("src/old.rs", replacement);
        let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
        assert_eq!(pointer_sites(&report, "drop"), sites.iter().map(|&line| pointer_site(user, line, "drop", Some(OutsideScope), None)).collect::<Vec<_>>());
        assert_eq!(dependents(&report, "drop").len(), sites.len(), "no relay");
    }
}

#[test]
fn review8_outside_qualified_associated_calls_keep_standard_and_scoped_extension_fallbacks() {
    use tree_hugger::package::references::ResolutionLimit::{MultipleMemberCandidates, OutsideScope};
    let model = r#"pub struct Cursor;
impl Iterator for Cursor { type Item = u8; fn next(&mut self) -> Option<u8> { None } }
impl Cursor {
    pub fn count(self) -> usize { 1 }
    pub fn own(self) -> usize { Self::count(self) }
}
pub struct Value;
impl Value { pub fn rank(self) -> bool { false } }
"#;
    let user = r#"use crate::old::{Cursor, Value};
macro_rules! pass { ($v:expr) => { $v }; }
pub fn path(v: Cursor) -> usize { Cursor::count(v) }
pub fn from_macro(v: Cursor) -> usize { pass!(Cursor::count(v)) }
pub fn scope(v: Value) -> bool { use ext::Rank as _; Value::rank(v) }
pub fn relay(v: Cursor) -> usize { path(v) }
pub fn relay_rank(v: Value) -> bool { scope(v) }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn count", "pub fn rank"]);
    let before = run(repo.path());
    assert_eq!(pointer_sites(&before, "Cursor::count"), [3, 4].map(|line| pointer_site(user, line, "count", None, None)));
    assert_eq!(pointer_sites(&before, "Value::rank"), [pointer_site(user, 5, "rank", None, None)]);
    assert!(dependents(&before, "Cursor::count").iter().any(|line| line.starts_with("Established src/old.rs#Cursor::own — Call Self::count")));
    repo.write("src/old.rs", model.replace("    pub fn count(self) -> usize { 1 }\n", "").replace("impl Value { pub fn rank(self) -> bool { false } }", ""));
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(pointer_sites(&report, "Cursor::count"), [3, 4].map(|line| pointer_site(user, line, "count", Some(MultipleMemberCandidates), None)));
    assert_eq!(pointer_sites(&report, "Value::rank"), [pointer_site(user, 5, "rank", Some(OutsideScope), None)]);
    let count = dependents(&report, "Cursor::count");
    assert_eq!(count.len(), 3, "{count:?}");
    assert!(count.iter().any(|line| line.starts_with("NameOnly src/old.rs#Cursor::own — Call Self::count")));
    assert!(count.iter().any(|line| line.starts_with("NameOnly src/user.rs#from_macro — Usage ")));
    assert_eq!(dependents(&report, "Value::rank").len(), 1);
}

#[test]
fn review8_outside_bare_crate_imports_keep_scoped_trait_competition() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    let user = r#"use crate::old::Value;
pub fn owned(v: Value) -> bool {
    use ext;
    use ext::Rank as _;
    v.rank()
}
pub fn direct(v: &Value) -> u8 {
    use ext;
    use ext::Rank as _;
    v.rank()
}
mod imported {
    use super::Value;
    use ext;
    use ext::Rank as _;
    pub fn owned(v: Value) -> bool { v.rank() }
}
"#;
    let repo = pointer_package("pub struct Value;\nimpl Value { pub fn rank(&self) -> u8 { 1 } }", user);
    edit_pointer_members(&repo, &["pub fn rank"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::rank"), [
        pointer_site(user, 5, "rank", Some(OutsideScope), None),
        pointer_site(user, 10, "rank", None, None),
        pointer_site(user, 16, "rank", Some(OutsideScope), None),
    ]);
}

#[test]
fn review8_outside_qualified_derived_default_and_blanket_conversions_survive_removal() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    let model = r#"#[derive(Default)]
pub struct Value;
impl Value {
    pub fn from(v: Self) -> Self { v }
    pub fn default() -> Self { Self }
    pub fn call(v: Self) -> Self { Self::from(v) }
}
"#;
    let user = r#"use crate::old::Value;
pub fn create() -> Value { Value::default() }
pub fn convert(v: Value) -> Value { Value::from(v) }
pub fn relay() -> Value { create() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn from", "pub fn default"]);
    let before = run(repo.path());
    for (seed, name, line) in [("Value::from", "from", 3), ("Value::default", "default", 2)] {
        assert_eq!(pointer_sites(&before, seed), [pointer_site(user, line, name, None, None)]);
    }
    repo.write("src/old.rs", model.replace("    pub fn from(v: Self) -> Self { v }\n", "").replace("    pub fn default() -> Self { Self }\n", ""));
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    for (seed, name, line) in [("Value::from", "from", 3), ("Value::default", "default", 2)] {
        assert_eq!(pointer_sites(&report, seed), [pointer_site(user, line, name, Some(OutsideScope), None)]);
        assert!(dependents(&report, seed).iter().all(|line| line.starts_with("NameOnly ")));
    }
    assert!(dependents(&report, "Value::from").iter().any(|line| line.starts_with("NameOnly src/old.rs#Value::call — Call Self::from")));
    assert_eq!(dependents(&report, "Value::default").len(), 1);
}

#[test]
fn review8_outside_constructor_locals_consider_the_gated_associated_binding() {
    use tree_hugger::package::references::ResolutionLimit::ConditionalDeclaration;
    use tree_hugger::shared::FieldAccess::Read;
    let user = r#"use crate::old::Value;
use ext::Build as _;
pub fn construct() -> u8 { let value = Value::new(); value.start }
pub fn direct(value: Value) -> u8 { value.start }
"#;
    let repo = pointer_package(r#"pub struct Value { pub start: u8 }
impl Value {
    #[cfg(any())]
    pub fn new() -> Self { Self { start: 0 } }
}
"#, user);
    edit_pointer_members(&repo, &["pub start:", "pub fn new"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::new"), [pointer_site(user, 3, "new", Some(ConditionalDeclaration), None)]);
    assert_eq!(pointer_sites(&report, "Value::start"), [
        pointer_site(user, 3, "start", Some(ConditionalDeclaration), Some(Read)),
        pointer_site(user, 4, "start", None, Some(Read)),
    ]);
}

#[test]
fn review8_outside_fallback_does_not_erase_a_missing_authored_package_alias() {
    let user = r#"use crate::old::Value as AtModule;
pub fn module(v: &AtModule) -> u8 { AtModule::read(v) }
pub fn block(v: &crate::old::Value) -> u8 {
    use crate::old::Value as InBlock;
    InBlock::read(v)
}
"#;
    let model = "pub struct Value;\nimpl Value { pub fn read(&self) -> u8 { 0 } }";
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn read"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Value::read"), [2, 5].map(|line| pointer_site(user, line, "read", None, None)));
    repo.write("src/old.rs", "");
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::read"), [2, 5].map(|line| pointer_site(user, line, "read", None, None)));
    let rows = dependents(&report, "Value::read");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| row.starts_with("Resolved dangling ")), "{rows:?}");
}

#[test]
fn review8_outside_authored_traits_supply_qualified_fallback_without_implicit_prelude() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;
    let model = r#"#[derive(crate::core::default::Default)]
pub struct Value;
impl Value {
    pub fn from(v: Self) -> Self { v }
    pub fn default() -> Self { Self }
}
"#;
    let user = r#"use crate::old::Value;
pub fn create() -> Value { use crate::core::default::Default as _; Value::default() }
pub fn convert(v: Value) -> Value { use crate::core::convert::From as _; Value::from(v) }
pub fn glob_default() -> Value { use crate::core::prelude::v1::*; Value::default() }
pub fn glob_from(v: Value) -> Value { use crate::core::prelude::v1::*; Value::from(v) }
"#;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "#![no_implicit_prelude]\nextern crate core; pub mod old; pub mod user;"),
        ("src/old.rs", model),
        ("src/user.rs", user),
    ]);
    edit_pointer_members(&repo, &["pub fn from", "pub fn default"]);
    let before = run(repo.path());
    let cases = [("Value::from", "from", [3, 5]), ("Value::default", "default", [2, 4])];
    for (seed, name, lines) in cases {
        assert_eq!(pointer_sites(&before, seed), lines.map(|line| pointer_site(user, line, name, None, None)));
    }
    repo.write("src/old.rs", "#[derive(crate::core::default::Default)]\npub struct Value;");
    let report = run(repo.path());
    for (seed, name, lines) in cases {
        assert_eq!(pointer_sites(&report, seed), lines.map(|line| pointer_site(user, line, name, Some(OutsideScope), None)));
        assert!(dependents(&report, seed).iter().all(|line| line.starts_with("NameOnly ")));
    }
}

#[test]
fn review9_scope_inherent_members_follow_the_callers_module_in_each_report() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let user = "use crate::old::Value;\npub fn dot(v: &Value) -> Value { v.clone() }\npub fn path(v: &Value) -> Value { Value::clone(v) }\npub fn visible(v: &Value) -> u8 { v.open() + Value::open(v) }\npub fn relay(v: &Value) -> Value { dot(v) }\n";
    let model = "#[derive(Clone)]\npub struct Value;\nimpl Value {\n    fn clone(&self) -> u8 { 1 }\n    pub fn inner(&self) -> u8 { self.clone() }\n    pub(super) fn open(&self) -> u8 { 2 }\n}\n";
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["fn clone", "pub(super) fn open"]);
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(dependents(&report, "Value::clone"), [
            "Established src/old.rs#Value::inner — Call self.clone@6:38",
            "NameOnly src/user.rs#dot — Call v.clone@2:36 (multiple_member_candidates)",
            "NameOnly src/user.rs#path — Call Value::clone@3:42 (multiple_member_candidates)",
        ]);
        assert_eq!(dependents(&report, "Value::open"), [
            "Resolved src/user.rs#visible — Call v.open@4:37, Call Value::open@4:53",
        ]);
    }
    assert_nested_occurrences_cached(&repo, &cache);
    std::fs::write(repo.path().join("src/old.rs"), model.replace("    fn clone(&self) -> u8 { 1 }\n", "")
        .replace("inner(&self) -> u8", "inner(&self) -> Self")).unwrap();
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(pointer_sites(&report, "Value::clone"), [2, 3].map(|line| {
            pointer_site(user, line, "clone", Some(MultipleMemberCandidates), None)
        }));
        assert!(dependents(&report, "Value::clone").iter().all(|row| row.starts_with("NameOnly")));
    }
}

#[test]
fn review9_scope_qualified_restrictions_follow_inline_modules() {
    let source = r#"pub mod one {
    pub mod api {
        #[derive(Clone)]
        pub struct Value;
        impl Value {
            pub(in crate::old::one) fn clone(&self) -> u8 { 1 }
        }
    }
    pub fn allowed(v: &api::Value) -> u8 { api::Value::clone(v) }
}
pub mod two {
    use super::one::api::Value;
    pub fn denied(v: &Value) -> Value { Value::clone(v) }
}
"#;
    let repo = pointer_package(source, "");
    edit_pointer_members(&repo, &["pub(in crate::old::one) fn clone"]);
    assert_eq!(dependents(&run(repo.path()), "one::api::Value::clone"), [
        "Established src/old.rs#one::allowed — Call api::Value::clone@10:56",
        "NameOnly src/old.rs#two::denied — Call Value::clone@14:48 (multiple_member_candidates)",
    ]);
}

#[test]
fn review9_scope_trait_members_require_the_implemented_trait_identity() {
    let source = r#"#[derive(Clone)]
pub struct Value;
impl crate::export::Local for Value {
    fn clone(&self) -> u8 { 1 }
    fn rank(&self) -> u8 { 2 }
    fn control(&self) -> u8 { Self::rank(self) + self.rank() }
}
"#;
    let user = r#"use crate::old::Value;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn dot(v: Value) -> Value { v.clone() }
pub fn path(v: &Value) -> Value { Value::clone(v) }
pub fn mac(v: &Value) -> Value { pass!(Value::clone(v)) }
pub fn explicit(v: &Value) -> u8 { use crate::export::Local as Alias; Alias::clone(v) }
pub fn curr(v: &Value) -> u8 { use crate::export::Local as Alias; v.rank() }
pub fn anonymous(v: &Value) -> u8 { use crate::export::Local as _; Value::rank(v) }
pub fn forwarded(v: &Value) -> u8 { use crate::export::forwarded::*; v.rank() }
pub fn unrelated(v: &Value) -> Value { use crate::export::other::Local; v.clone() }
pub fn peer_dot(v: &Value) { use crate::export::Local as _; let _ = v.clone(); }
pub fn peer_path(v: &Value) { use crate::export::Local as _; let _ = Value::clone(v); }
pub fn shadowed(v: &Value) -> u8 {
    use crate::export::Local as Alias;
    { struct Alias; v.rank() + Value::rank(v) }
}
"#;
    let repo = pointer_package(source, user);
    std::fs::write(repo.path().join("src/export.rs"), r#"pub trait Local {
    /// Edited.
    fn clone(&self) -> u8;
    fn rank(&self) -> u8;
    fn control(&self) -> u8;
}
pub mod forwarded { pub use super::Local as Exported; }
pub mod other { pub trait Local {} }
"#).unwrap();
    edit_pointer_members(&repo, &["fn clone(&self) -> u8 {", "fn rank(&self) -> u8 {"]);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Value::clone"), [
        "NameOnly src/user.rs#dot — Call v.clone@3:35 (multiple_member_candidates)",
        "NameOnly src/user.rs#path — Call Value::clone@4:42 (multiple_member_candidates)",
        "NameOnly src/user.rs#mac — Usage Value::clone@5:47 (multiple_member_candidates)",
        "NameOnly src/user.rs#unrelated — Call v.clone@10:75 (multiple_member_candidates)",
        "NameOnly src/user.rs#peer_dot — Call v.clone@11:71 (multiple_member_candidates)",
        "NameOnly src/user.rs#peer_path — Call Value::clone@12:77 (multiple_member_candidates)",
    ]);
    let rank_rows = dependents(&report, "Value::rank");
    assert_eq!(rank_rows.len(), 5, "{rank_rows:?}");
    for (tier, owner, evidence) in [
        ("Established", "Value::control", "Call Self::rank"),
        ("Resolved", "curr", "Call v.rank"),
        ("Resolved", "anonymous", "Call Value::rank"),
        ("Resolved", "forwarded", "Call v.rank"),
        ("Resolved", "shadowed", "Call v.rank"),
    ] {
        assert!(rank_rows.iter().any(|row| row.starts_with(tier) && row.contains(&format!("#{owner} — {evidence}"))), "{rank_rows:?}");
    }
    assert!(rank_rows[0].contains(", Call self.rank@"), "{rank_rows:?}");
    assert!(rank_rows.iter().any(|row| row.contains("#shadowed") && row.contains(", Call Value::rank@")), "{rank_rows:?}");
    let trait_rows = dependents(&report, "Local::clone");
    assert!(trait_rows.iter().any(|row| row.contains("#explicit") && row.starts_with("Resolved")), "{trait_rows:?}");
}

#[test]
fn review9_scope_inaccessible_constructors_cannot_type_a_local_field() {
    use tree_hugger::shared::FieldAccess::Read;

    let source = r#"pub struct Value { pub x: u8 }
pub struct Other { pub x: u8 }
pub trait Build { fn build() -> Other { Other { x: 2 } } }
impl Build for Value {}
impl Value {
    fn build() -> Self { Self { x: 1 } }
    pub fn inner() -> u8 { let v = Self::build(); v.x }
}
"#;
    let user = r#"use crate::old::{Build, Value};
pub fn external() -> u8 { let v = Value::build(); v.x }
pub fn written(v: Value) -> u8 { v.x }
pub fn relay() -> u8 { external() }
"#;
    let repo = pointer_package(source, user);
    edit_pointer_members(&repo, &["fn build() -> Self"]);
    repo.edit("src/old.rs", "Value { pub x: u8 }", "Value {\n/// Field.\npub x: u8 }");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    let sites = pointer_sites(&report, "Value::x");
    assert_eq!(sites.len(), 2, "{sites:?}");
    assert_eq!(sites[0], pointer_site(user, 2, "x", Some(tree_hugger::package::references::ResolutionLimit::UnwrittenReceiverType), Some(Read)));
    assert_eq!(sites[1], pointer_site(user, 3, "x", None, Some(Read)));
    assert!(dependents(&report, "Value::build").iter().all(|row| !row.starts_with("Resolved")));
    assert!(dependents(&report, "Value::x").iter().all(|row| !row.contains("#relay")));
}

#[test]
fn review9_scope_trait_defaults_compete_only_where_the_trait_is_visible() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Value;
pub trait Early { fn rank(self) -> u16 where Self: Sized { 2 } }
impl Early for Value {}
impl Value { pub fn rank(&self) -> u8 { 1 } }
"#;
    let user = r#"use crate::old::Value;
pub fn hidden(v: Value) -> u8 { v.rank() }
pub fn visible(v: Value) -> u16 { use crate::old::Early; v.rank() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn rank"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::rank"), [
        pointer_site(user, 2, "rank", None, None),
        pointer_site(user, 3, "rank", Some(MultipleMemberCandidates), None),
    ]);
}

#[test]
fn review9_scope_repeated_file_mounts_keep_independent_impl_visibility() {
    let binary = r#"#[path = "model.rs"] mod model;
fn main() {}
fn allowed(v: &model::Value) -> u8 { v.clone() }
fn denied(v: &demo::model::Value) -> demo::model::Value { v.clone() }
"#;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", "#[path = \"model.rs\"] pub mod model;"),
        ("src/main.rs", binary),
        ("src/model.rs", "#[derive(Clone)]\npub struct Value;\nimpl Value { pub(super) fn clone(&self) -> u8 { 1 } }"),
    ]);
    repo.edit("src/model.rs", "pub(super) fn clone", "/// Edited.\npub(super) fn clone");
    let allowed = binary.lines().nth(2).unwrap().find("clone").unwrap() + 1;
    let denied = binary.lines().nth(3).unwrap().find("clone").unwrap() + 1;
    assert_eq!(dependents(&run(repo.path()), "Value::clone"), [
        format!("Resolved src/main.rs#allowed — Call v.clone@3:{allowed}"),
        format!("NameOnly src/main.rs#denied — Call v.clone@4:{denied} (multiple_member_candidates)"),
    ]);
}

#[test]
fn review9_applicability_preserves_type_arguments_through_live_and_pinned_lookup() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::ResolutionLimit::{MultipleMemberCandidates, UnsupportedForm};

    let method = "impl Value<u8> {\n    pub fn clone(&self) -> u8 { self.x }\n}\n";
    let old = format!(r#"#[derive(Clone)]
pub struct Value<T> {{ pub x: T }}
{method}impl<T: Clone> Value<T> {{
    pub fn duplicate(&self) -> Self {{ self.clone() }}
    pub fn qualified(&self) -> Self {{ Self::clone(self) }}
}}
"#);
    let user = r#"use crate::old::Value;
macro_rules! pass { ($e:expr) => { $e }; }
pub fn dot(v: &Value<u16>) -> Value<u16> { v.clone() }
pub fn path(v: &Value<u16>) -> Value<u16> { Value::<u16>::clone(v) }
pub fn mac(v: &Value<u16>) -> Value<u16> { pass!(Value::<u16>::clone(v)) }
pub fn exact(v: &Value<u8>) -> u8 { v.clone() }
pub fn explicit(v: &Value<u8>) -> u8 { Value::<u8>::clone(v) }
pub fn relay(v: &Value<u16>) -> Value<u16> { dot(v) }
"#;
    let repo = pointer_package(&old, user);
    edit_pointer_members(&repo, &["pub fn clone"]);
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("cache.db"));
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(pointer_sites(&report, "Value::clone"), [(3, Some(MultipleMemberCandidates)), (4, Some(MultipleMemberCandidates)), (5, Some(UnsupportedForm)), (6, None), (7, None)].map(|(line, limit)| pointer_site(user, line, "clone", limit, None)));
        let rows = dependents(&report, "Value::clone");
        assert_eq!(rows.len(), 7, "{rows:?}");
        assert!(rows.iter().any(|row| row.starts_with("NameOnly src/old.rs#Value::duplicate")));
        assert!(rows.iter().any(|row| row.starts_with("NameOnly src/old.rs#Value::qualified")));
        assert!(rows.iter().all(|row| !row.contains("#relay")));
    }
    assert_nested_occurrences_cached(&repo, &cache);
    std::fs::write(repo.path().join("src/old.rs"), old.replace(method, "")).unwrap();
    std::fs::write(repo.path().join("src/user.rs"), user.replace("-> u8 {", "-> Value<u8> {")).unwrap();
    for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = policy;
        let report = tree_hugger::blast_radius(query).unwrap();
        let rows = dependents(&report, "Value::clone");
        assert_eq!(rows.len(), 7, "{rows:?}");
        assert!(rows.iter().all(|row| row.starts_with("NameOnly") && !row.contains("#relay")), "{rows:?}");
    }
}

#[test]
fn review9_applicability_distinguishes_const_instantiations() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"#[derive(Clone)]
pub struct Value<const N: usize>;
impl Value<4> { pub fn clone(&self) -> u8 { 1 } }
impl<const N: usize> Value<N> { pub fn common(&self) -> u8 { 2 } }
"#;
    let user = r#"use crate::old::Value;
pub fn wrong(v: &Value<8>) -> Value<8> { v.clone() }
pub fn wrong_path(v: &Value<8>) -> Value<8> { Value::<8>::clone(v) }
pub fn exact(v: &Value<4>) -> u8 { v.clone() }
pub fn exact_path(v: &Value<4>) -> u8 { Value::<0x4>::clone(v) }
pub fn common(v: &Value<8>) -> u8 { v.common() + Value::<8>::common(v) }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn clone", "pub fn common"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::clone"), [(2, Some(MultipleMemberCandidates)), (3, Some(MultipleMemberCandidates)), (4, None), (5, None)].map(|(line, limit)| pointer_site(user, line, "clone", limit, None)));
    let common = pointer_sites(&report, "Value::common");
    assert_eq!(common.len(), 2, "{common:?}");
    assert!(common.iter().all(|(_, _, limit, _)| limit.is_none()), "{common:?}");
}

#[test]
fn review9_applicability_withholds_unproven_inline_and_where_bounds() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"#[derive(Clone)]
pub struct Value<T>(T);
impl<T: Copy> Value<T> { pub fn clone(&self) -> u8 { 1 } }
impl<T> Value<T> where T: Copy { pub fn guarded(&self) -> u8 { 2 } }
impl<T> Value<T> { pub fn common(&self) -> u8 { 3 } }
"#;
    let user = r#"use crate::old::Value;
pub fn unsupported(v: &Value<String>) -> Value<String> { v.clone() }
pub fn unproven(v: &Value<u8>) -> u8 { v.clone() + Value::<u8>::guarded(v) }
pub fn common_dot(v: &Value<u8>) -> u8 { v.common() }
pub fn common_path(v: &Value<String>) -> u8 { Value::<String>::common(v) }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn clone", "pub fn guarded", "pub fn common"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::clone"), [2, 3].map(|line| pointer_site(user, line, "clone", Some(MultipleMemberCandidates), None)));
    assert_eq!(pointer_sites(&report, "Value::guarded"), [pointer_site(user, 3, "guarded", Some(MultipleMemberCandidates), None)]);
    assert_eq!(pointer_sites(&report, "Value::common"), [4, 5].map(|line| pointer_site(user, line, "common", None, None)));
}

#[test]
fn review9_applicability_qualifies_constructors_before_typing_their_results() {
    use tree_hugger::package::references::ResolutionLimit::UnwrittenReceiverType;
    use tree_hugger::shared::FieldAccess::Read;

    let model = r#"pub struct Value<T> { pub x: T }
pub struct Other { pub x: u16 }
pub trait Build { fn build() -> Other { Other { x: 2 } } }
impl Build for Value<u16> {}
pub trait Widened { fn mark(&self) -> u16 { 16 } }
impl Widened for Value<u16> {}
impl Value<u8> {
    pub fn build() -> Self { Self { x: 1 } }
    pub fn widen() -> Value<u16> { Value { x: 3 } }
    pub fn mark(&self) -> u8 { 4 }
}
"#;
    let user = r#"use crate::old::{Build, Value, Widened};
pub fn wrong() -> u16 { let v = Value::<u16>::build(); v.x }
pub fn right() -> u8 { let v = Value::<u8>::build(); v.x }
pub fn typed(v: Value<u16>) -> u16 { v.x }
pub fn widened() -> u16 { let v = Value::<u8>::widen(); v.x }
pub fn mark() -> u8 { let v = Value::<u8>::build(); v.mark() }
pub fn read_widened() -> u16 { let v = Value::<u8>::widen(); v.mark() }
pub fn relay() -> u16 { wrong() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn build", "pub fn mark"]);
    repo.edit("src/old.rs", "Value<T> { pub x: T }", "Value<T> {\n/// Field.\npub x: T }");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(pointer_sites(&report, "Value::x"), [
        pointer_site(user, 2, "x", Some(UnwrittenReceiverType), Some(Read)),
        pointer_site(user, 3, "x", None, Some(Read)),
        pointer_site(user, 4, "x", None, Some(Read)),
        pointer_site(user, 5, "x", None, Some(Read)),
        pointer_site(user, 6, "build", None, None),
        pointer_site(user, 7, "widen", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "Value::mark"), [
        pointer_site(user, 6, "mark", None, None),
        pointer_site(user, 7, "mark", Some(tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates), None),
    ]);
    assert!(dependents(&report, "Value::x").iter().all(|row| !row.contains("#relay")));
    assert!(dependents(&report, "Value::build").iter().all(|row| !row.contains("#wrong") || row.starts_with("NameOnly")));
}

#[test]
fn review9_applicability_uses_the_written_argument_binding_in_each_scope() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"#[derive(Clone)]
pub struct Arg;
#[derive(Clone)]
pub struct Value<T> { pub item: T }
pub struct Holder { pub value: Value<Arg> }
impl Value<Arg> { pub fn clone(&self) -> u8 { 1 } }
"#;
    let user = r#"use crate::old::{Arg as Alias, Holder, Value};
#[derive(Clone)]
pub struct Arg;
pub fn distinct(v: &Value<Arg>) -> Value<Arg> { v.clone() }
pub fn qualified(v: &Value<Alias>) -> u8 { Value::<Alias>::clone(v) }
pub fn wrapped(v: Box<Value<Alias>>) -> u8 { (*v).clone() }
pub fn field(h: &Holder) -> u8 { h.value.clone() }
pub fn literal() -> u8 { let v = Value::<Alias> { item: Alias }; v.clone() }
pub fn typed(v: Value<Alias>) -> u8 { let v: Value<Alias> = v; v.clone() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn clone"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::clone"), (4..=9).map(|line| {
        pointer_site(user, line, "clone", (line == 4).then_some(MultipleMemberCandidates), None)
    }).collect::<Vec<_>>());
}

#[test]
fn review9_applicability_keeps_the_constructor_return_in_its_own_crate() {
    let library = "extern crate self as demo;\npub mod model;\n";
    let model = r#"pub struct Value;
pub trait Mark { fn mark(&self) -> u16 { 16 } }
impl Mark for Value {}
"#;
    let binary = r#"mod model;
impl model::Value {
    fn mark(&self) -> u8 { 8 }
    pub fn build() -> demo::model::Value { demo::model::Value }
}
pub fn direct(v: &model::Value) -> u8 { v.mark() }
pub fn different() -> u16 {
    use demo::model::Mark;
    let v = model::Value::build();
    v.mark()
}
fn main() {}
"#;
    let repo = Repo::committed(&[MANIFEST, ("src/lib.rs", library), ("src/model.rs", model), ("src/main.rs", binary)]);
    repo.edit("src/main.rs", "    fn mark(", "    /// Updated.\n    fn mark(");
    let report = run(repo.path());
    let rows = dependents(&report, "model::Value::mark");
    assert_eq!(rows, [
        "Established src/main.rs#direct — Call v.mark@7:43",
        "NameOnly src/main.rs#different — Call v.mark@11:7 (unwritten_receiver_type)",
    ], "{rows:?}");
}

#[test]
fn review9_applicability_filters_package_and_standard_trait_fallthrough() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Value<T>(pub T);
pub trait Extension { fn mark(self) -> u8 where Self: Sized { 1 } }
impl Extension for Value<u8> {}
impl Iterator for Value<u8> {
    type Item = u8;
    fn next(&mut self) -> Option<Self::Item> { None }
}
impl<T> Value<T> {
    pub fn mark(&self) -> u16 { 2 }
    pub fn count(&self) -> u16 { 3 }
}
"#;
    let user = r#"use crate::old::{Extension, Value};
pub fn other(v: Value<u16>) -> u16 { v.mark() + v.count() }
pub fn package(v: Value<u8>) -> u8 { v.mark() }
pub fn standard(v: Value<u8>) -> usize { v.count() }
pub fn exact(v: &Value<u8>) -> u16 { v.mark() + v.count() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn mark", "pub fn count"]);
    let report = run(repo.path());
    for (name, contested) in [("mark", 3), ("count", 4)] {
        assert_eq!(pointer_sites(&report, &format!("Value::{name}")), [2, contested, 5].map(|line| {
            pointer_site(user, line, name, (line == contested).then_some(MultipleMemberCandidates), None)
        }));
    }
}

#[test]
fn review9_applicability_filters_custom_deref_for_pinned_method_and_field_misses() {
    use tree_hugger::package::references::ResolutionLimit::UnsupportedForm;
    use tree_hugger::shared::FieldAccess::Read;

    let model = r#"pub struct Target { pub x: u8 }
impl Target { pub fn work(&self) -> u8 { self.x } }
pub struct Value<T> { pub x: u8, pub target: Target, pub parameter: T }
impl<T> Value<T> { pub fn work(&self) -> u8 { self.x } }
impl std::ops::Deref for Value<u8> {
    type Target = Target;
    fn deref(&self) -> &Self::Target { &self.target }
}
"#;
    let user = r#"use crate::old::Value;
pub fn survives(v: &Value<u8>) -> u8 { v.work() + v.x }
pub fn lost(v: &Value<u16>) -> u8 { v.work() + v.x }
"#;
    let repo = pointer_package(model, user);
    repo.edit("src/old.rs", "pub struct Value<T> { pub x: u8,", "pub struct Value<T> {");
    repo.edit("src/old.rs", "impl<T> Value<T> { pub fn work(&self) -> u8 { self.x } }\n", "");
    let report = run(repo.path());
    for (name, access) in [("work", None), ("x", Some(Read))] {
        assert_eq!(pointer_sites(&report, &format!("Value::{name}")), [
            pointer_site(user, 2, name, Some(UnsupportedForm), access),
            pointer_site(user, 3, name, None, access),
        ]);
        let rows = dependents(&report, &format!("Value::{name}"));
        assert_eq!(rows.iter().filter(|row| row.contains("dangling") && row.contains("#lost")).count(), 1, "{rows:?}");
        assert!(rows.iter().all(|row| !(row.contains("dangling") && row.contains("#survives"))), "{rows:?}");
    }
}

#[test]
fn review9_applicability_keeps_implicit_sized_when_the_owner_relaxes_it() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Value<T: ?Sized>(pub T);
pub trait Pick { fn pick(&self) -> u16 { 16 } }
impl Pick for Value<str> {}
impl Pick for Value<[u8]> {}
impl<T> Value<T> { pub fn pick(&self) -> u8 { 8 } }
impl<T: ?Sized> Value<T> { pub fn open(&self) -> bool { true } }
impl<T> Value<T> where T: ?Sized { pub fn wide(&self) -> bool { true } }
"#;
    let user = r#"use crate::old::{Pick, Value};
pub fn text(v: &Value<str>) -> u16 { v.pick() }
pub fn slice(v: &Value<[u8]>) -> u16 { Value::<[u8]>::pick(v) }
pub fn known(v: &Value<u8>) -> u8 { v.pick() }
pub fn unknown<T>(v: &Value<T>) -> u8 { v.pick() }
pub fn relaxed(v: &Value<str>) -> bool { v.open() && Value::<str>::wide(v) }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn pick", "pub fn open", "pub fn wide"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::pick"), [2, 3, 4, 5].map(|line| {
        pointer_site(user, line, "pick", (line != 4).then_some(MultipleMemberCandidates), None)
    }));
    for method in ["open", "wide"] {
        assert_eq!(pointer_sites(&report, &format!("Value::{method}")), [pointer_site(user, 6, method, None, None)]);
    }
}

#[test]
fn review9_applicability_keeps_exact_impl_identity_for_live_and_pinned_seeds() {
    use std::{collections::HashMap, num::NonZeroUsize};
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{PackageInventory, PackageReferenceRequest, PackageScope, ReferenceSeed, ResolutionLimit, Tier, package_references};
    use tree_hugger::shared::{ProgrammingLanguage, SymbolKindV2, SymbolScope};

    let method = "impl<T> Value<T> { pub fn pick(&self) -> u8 { 8 } }\n";
    let model = format!(r#"pub struct Value<T: ?Sized>(pub T);
pub trait Pick {{ fn pick(&self) -> bool; }}
impl Pick for Value<str> {{ fn pick(&self) -> bool {{ true }} }}
{method}"#);
    let user = r#"use crate::old::{Pick, Value};
pub fn alternate(v: &Value<str>) -> bool { v.pick() }
pub fn selected(v: &Value<u8>) -> u8 { v.pick() }
"#;
    let repo = pointer_package(&model, user);
    let scope = PackageScope::discover(repo.path(), repo.path()).unwrap();
    let base = PackageInventory::capture(scope.clone(), HashMap::new()).unwrap();
    edit_pointer_members(&repo, &["pub fn pick"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Value::pick"), [pointer_site(user, 3, "pick", None, None)]);
    std::fs::write(repo.path().join("src/old.rs"), model.replace(method, "")).unwrap();
    let expected = ["Resolved dangling src/user.rs#selected — Call v.pick@3:42"];
    assert_eq!(dependents(&run(repo.path()), "Value::pick"), expected);

    let inventory = PackageInventory::capture(scope, HashMap::new()).unwrap();
    let path = base.files.iter().find(|file| file.path.ends_with("src/old.rs")).unwrap().path.clone();
    let seed = ReferenceSeed {
        file: path,
        language: ProgrammingLanguage::Rust,
        id: None,
        name: "pick".into(),
        qualified_name: "Value::pick".into(),
        kind: SymbolKindV2::Method,
        scope: SymbolScope::Member,
        container_name: Some("Value".into()),
    };
    let report = package_references(PackageReferenceRequest {
        inventory: &inventory, seeds: &[seed], cache: CachePolicy::Disabled, include_name_only: true,
        depth: NonZeroUsize::MIN, base: Some(&base),
    }).unwrap();
    let [row] = report.seeds[0].dependents.as_slice() else { panic!("{report:?}") };
    assert_eq!(row.owner.as_ref().unwrap().name, "selected");
    assert_eq!(row.tier, Tier::NameOnly);
    assert!(!row.dangling);
    assert_eq!(row.evidence[0].limit, Some(ResolutionLimit::MultipleMemberCandidates));
}

#[test]
fn review9_applicability_keeps_sized_positions_when_lifetime_arguments_are_elided() {
    let model = r#"pub struct Value<'a, T: ?Sized>(pub &'a T);
pub trait Pick { fn pick(&self) -> bool; }
impl Pick for Value<'_, str> { fn pick(&self) -> bool { true } }
impl<T> Value<'_, T> { pub fn pick(&self) -> u8 { 8 } }
"#;
    let user = r#"use crate::old::{Pick, Value};
pub fn alternate(v: &Value<'_, str>) -> bool { v.pick() }
pub fn selected(v: &Value<u8>) -> u8 { v.pick() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn pick"]);
    assert_eq!(pointer_sites(&run(repo.path()), "Value::pick"), [pointer_site(user, 3, "pick", None, None)]);
}

const AUTHORED_PRELUDE_ROOT: &str = r#"#![no_implicit_prelude]
extern crate core;
extern crate std;
pub mod old;
pub mod user;
pub mod bridge { pub use crate::std::prelude::rust_2021::*; }
"#;

const AUTHORED_PRELUDE_CONVERSION: &str = r#"pub struct Value { pub x: u8 }
pub struct Output;
impl crate::core::convert::From<Value> for Output {
    fn from(_: Value) -> Self { Self }
}
"#;

#[test]
fn review9_prelude_removal_preserves_authored_globs_and_true_missing_controls() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{EvidenceKind, ResolutionLimit::OutsideScope, Tier};
    use tree_hugger::shared::FieldAccess::Read;

    let user = r#"use crate::old::{Output, Value};
pub fn block(v: Value) -> Output { use crate::core::prelude::v1::*; v.into() }
pub fn qualified(v: Value) -> Output { use crate::core::prelude::v1::*; Value::into(v) }
pub fn named(v: Value) -> Output { use crate::core::convert::Into; v.into() }
pub fn anonymous(v: Value) -> Output { use crate::core::convert::Into as _; v.into() }
pub fn convert_glob(v: Value) -> Output { use crate::core::convert::*; v.into() }
pub fn missing(v: Value) -> Output { v.into() }
pub fn relay(v: Value) -> Output { block(v) }
pub fn missing_relay(v: Value) -> Output { missing(v) }
pub fn field(v: Value) -> u8 { use crate::core::prelude::v1::*; v.x }
pub mod module {
    use crate::old::{Output, Value};
    use crate::core::prelude::rust_2021::*;
    pub fn convert(v: Value) -> Output { v.into() }
}
pub mod forwarded {
    use crate::bridge::*;
    use crate::old::{Output, Value};
    pub fn convert(v: Value) -> Output { v.into() }
    pub fn qualified(v: Value) -> Output { Value::into(v) }
}
"#;
    let base = format!("{AUTHORED_PRELUDE_CONVERSION}{}", r#"macro_rules! pass { ($e:expr) => { $e }; }
impl Value {
    pub fn into(self) -> Output { Output }
    pub fn self_call(self) -> Output { use crate::core::prelude::v1::*; self.into() }
    pub fn self_macro(self) -> Output { use crate::core::prelude::v1::*; pass!(self.into()) }
}
pub fn self_relay(v: Value) -> Output { v.self_call() }
"#);
    let repo = Repo::committed(&[
        MANIFEST, ("src/lib.rs", AUTHORED_PRELUDE_ROOT), ("src/old.rs", &base), ("src/user.rs", user),
    ]);
    repo.write("src/old.rs", base.replace("    pub fn into(self) -> Output { Output }\n", "")
        .replace("pub x: u8", "\n    /// Edited.\n    pub x: u8"));
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("symbols.db"));
    for cache in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = cache;
        let report = tree_hugger::blast_radius(query).unwrap();
        let rows = &symbol(&report, "Value::into").dependents.as_ref().unwrap().dependents;
        assert_eq!(rows.len(), 12, "{rows:?}");
        let mut direct: Vec<_> = rows.iter().filter(|row| row.tier == Tier::NameOnly).flat_map(|row| {
            assert_eq!(row.distance, 1);
            assert!(!row.dangling);
            row.evidence.iter().map(|site| (row.owner.as_ref().unwrap().name.as_str(), site.kind, site.limit, site.span.start.line))
        }).collect();
        direct.sort_unstable();
        assert_eq!(direct, [
            ("anonymous", EvidenceKind::Call, Some(OutsideScope), 5),
            ("block", EvidenceKind::Call, Some(OutsideScope), 2),
            ("convert", EvidenceKind::Call, Some(OutsideScope), 14),
            ("convert", EvidenceKind::Call, Some(OutsideScope), 19),
            ("convert_glob", EvidenceKind::Call, Some(OutsideScope), 6),
            ("named", EvidenceKind::Call, Some(OutsideScope), 4),
            ("qualified", EvidenceKind::Call, Some(OutsideScope), 3),
            ("qualified", EvidenceKind::Call, Some(OutsideScope), 20),
            ("self_call", EvidenceKind::Call, Some(OutsideScope), 10),
            ("self_macro", EvidenceKind::Usage, Some(OutsideScope), 11),
        ]);
        let proved: Vec<_> = rows.iter().filter(|row| row.tier != Tier::NameOnly)
            .map(|row| (row.owner.as_ref().unwrap().name.as_str(), row.distance, row.dangling)).collect();
        assert_eq!(proved, [("missing", 1, true), ("missing_relay", 2, false)]);
        assert_eq!(pointer_sites(&report, "Value::x"), [pointer_site(user, 10, "x", None, Some(Read))]);
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn review9_prelude_live_order_distinguishes_owned_and_exact_receivers() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let user = r#"use crate::old::{Output, Value};
use crate::core::prelude::v1::*;
pub fn convert(v: Value) -> Output { v.into() }
pub fn exact(v: &Value) -> u8 { v.into() }
pub fn relay(v: Value) -> Output { convert(v) }
"#;
    let base = format!("{AUTHORED_PRELUDE_CONVERSION}impl Value {{ pub fn into(&self) -> u8 {{ self.x }} }}\n");
    let repo = Repo::committed(&[
        MANIFEST, ("src/lib.rs", AUTHORED_PRELUDE_ROOT), ("src/old.rs", &base), ("src/user.rs", user),
    ]);
    edit_pointer_members(&repo, &["pub fn into"]);
    let cache = tree_hugger::cache::SymbolCache::open(repo.path().join("symbols.db"));
    for cache in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = cache;
        let report = tree_hugger::blast_radius(query).unwrap();
        assert_eq!(dependents(&report, "Value::into"), [
            "Resolved src/user.rs#exact — Call v.into@4:35",
            "NameOnly src/user.rs#convert — Call v.into@3:40 (outside_scope)",
        ]);
        assert_eq!(pointer_sites(&report, "Value::into"), [
            pointer_site(user, 3, "into", Some(OutsideScope), None),
            pointer_site(user, 4, "into", None, None),
        ]);
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

#[test]
fn review9_prelude_fallible_conversion_respects_the_written_edition() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let model = r#"pub struct Value;
pub struct Output;
impl crate::core::convert::TryFrom<Value> for Output {
    type Error = ();
    fn try_from(_: Value) -> crate::core::result::Result<Self, ()> { crate::core::result::Result::Ok(Self) }
}
"#;
    let base = format!("{model}impl Value {{ pub fn try_into(self) -> crate::core::result::Result<Output, ()> {{ crate::core::result::Result::Ok(Output) }} }}");
    let user = r#"use crate::old::{Output, Value};
type Result = crate::core::result::Result<Output, ()>;
pub fn owned(v: Value) -> Result { use crate::core::prelude::rust_2021::*; v.try_into() }
pub fn qualified(v: Value) -> Result { use crate::core::prelude::rust_2021::*; Value::try_into(v) }
pub fn relay(v: Value) -> Result { owned(v) }
pub fn legacy(v: Value) -> Result { use crate::core::prelude::v1::*; v.try_into() }
pub fn legacy_qualified(v: Value) -> Result { use crate::core::prelude::v1::*; Value::try_into(v) }
pub fn forwarded(v: Value) -> Result { use crate::bridge::*; v.try_into() }
"#;
    let repo = Repo::committed(&[
        MANIFEST, ("src/lib.rs", AUTHORED_PRELUDE_ROOT), ("src/old.rs", &base), ("src/user.rs", user),
    ]);
    repo.write("src/old.rs", model);
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(pointer_sites(&report, "Value::try_into"), [
        pointer_site(user, 3, "try_into", Some(OutsideScope), None),
        pointer_site(user, 4, "try_into", Some(OutsideScope), None),
        pointer_site(user, 6, "try_into", None, None),
        pointer_site(user, 7, "try_into", None, None),
        pointer_site(user, 8, "try_into", Some(OutsideScope), None),
    ]);
    let rows = dependents(&report, "Value::try_into");
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(rows.iter().filter(|row| row.starts_with("Resolved dangling")).count(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| !row.contains("#relay")), "{rows:?}");
}

#[test]
fn review9_prelude_legacy_globs_leave_an_inherent_try_into_proven() {
    let user = r#"use crate::old::Value;
pub fn core_v1(v: Value) -> u8 { use crate::core::prelude::v1::*; v.try_into() }
pub fn std_2018(v: Value) -> u8 { use crate::std::prelude::rust_2018::*; v.try_into() }
"#;
    let repo = Repo::committed(&[
        MANIFEST,
        ("src/lib.rs", AUTHORED_PRELUDE_ROOT),
        ("src/old.rs", "pub struct Value;\nimpl Value { pub fn try_into(&self) -> u8 { 1 } }\n"),
        ("src/user.rs", user),
    ]);
    edit_pointer_members(&repo, &["pub fn try_into"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::try_into"), [
        pointer_site(user, 2, "try_into", None, None),
        pointer_site(user, 3, "try_into", None, None),
    ]);
    assert!(dependents(&report, "Value::try_into").iter().all(|row| row.starts_with("Resolved ")));
}

#[test]
fn review9_prelude_qualified_package_trait_can_compete_with_blanket_conversion() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let user = r#"use crate::old::{Local, Value};
pub fn unique(v: Value) -> u8 { Value::into(v) }
pub fn competing(v: Value) -> u8 { use crate::core::prelude::v1::*; Value::into(v) }
pub fn explicit(v: Value) -> u8 { use crate::core::prelude::v1::*; Local::into(v) }
"#;
    let repo = Repo::committed(&[
        MANIFEST, ("src/lib.rs", AUTHORED_PRELUDE_ROOT),
        ("src/old.rs", r#"pub struct Value;
pub trait Local { fn into(self) -> u8; }
impl Local for Value { fn into(self) -> u8 { 1 } }
"#),
        ("src/user.rs", user),
    ]);
    repo.edit("src/old.rs", "impl Local for Value { fn", "impl Local for Value {\n    /// Edited.\n    fn");
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::into"), [
        pointer_site(user, 2, "into", None, None),
        pointer_site(user, 3, "into", Some(OutsideScope), None),
    ]);
}

#[test]
fn review9_prelude_blanket_can_compete_with_an_impl_of_the_same_trait() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let user = r#"use crate::old::Value;
use crate::bridge::*;
pub fn package_dot(v: Value) -> u8 { v.into() }
pub fn blanket_dot(v: Value) -> Value { v.into() }
pub fn package_path(v: Value) -> u8 { Value::into(v) }
pub fn blanket_path(v: Value) -> Value { Value::into(v) }
"#;
    let repo = Repo::committed(&[
        MANIFEST, ("src/lib.rs", AUTHORED_PRELUDE_ROOT),
        ("src/old.rs", r#"pub struct Value;
impl crate::core::convert::Into<u8> for Value {
    fn into(self) -> u8 { 1 }
}
"#),
        ("src/user.rs", user),
    ]);
    repo.edit("src/old.rs", "    fn into", "    /// Edited.\n    fn into");
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::into"), [3, 4, 5, 6].map(|line| {
        pointer_site(user, line, "into", Some(OutsideScope), None)
    }));
    assert!(dependents(&report, "Value::into").iter().all(|row| row.starts_with("NameOnly ")));
}

#[test]
fn review9_prelude_only_the_2024_glob_supplies_into_future() {
    let model = r#"pub struct Value;
impl crate::core::future::IntoFuture for Value {
    type Output = u8;
    type IntoFuture = crate::core::future::Ready<u8>;
    fn into_future(self) -> Self::IntoFuture { crate::core::future::ready(1) }
}
"#;
    let base = format!("{model}impl Value {{ pub fn into_future(self) -> crate::core::future::Ready<u8> {{ crate::core::future::ready(2) }} }}");
    for (standard_crate, edition, broken) in [
        ("core", "v1", true),
        ("core", "rust_2021", true),
        ("std", "rust_2024", false),
    ] {
        let user = format!(r#"use crate::old::Value;
use crate::{standard_crate}::prelude::{edition}::*;
pub fn dot(v: Value) -> crate::core::future::Ready<u8> {{ v.into_future() }}
pub fn qualified(v: Value) -> crate::core::future::Ready<u8> {{ Value::into_future(v) }}
"#);
        let repo = Repo::committed(&[
            MANIFEST, ("src/lib.rs", AUTHORED_PRELUDE_ROOT), ("src/old.rs", &base), ("src/user.rs", &user),
        ]);
        repo.write("src/old.rs", model);
        let report = run(repo.path());
        let rows = dependents(&report, "Value::into_future");
        if broken {
            assert_eq!(pointer_sites(&report, "Value::into_future"), [
                pointer_site(&user, 3, "into_future", None, None),
                pointer_site(&user, 4, "into_future", None, None),
            ], "{edition}: {rows:?}");
            assert!(rows.iter().all(|row| row.starts_with("Resolved dangling ")), "{edition}: {rows:?}");
        } else {
            assert!(rows.is_empty(), "{edition}: {rows:?}");
        }
    }
}

#[test]
fn review10_defaults_specialize_const_impls_in_live_and_pinned_lookup() {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::EvidenceKind::Usage;

    let method = "impl Packet { pub fn decode(&self) -> u8 { 8 } }\n";
    let model = format!(r#"pub struct Packet<const N: usize = 16> {{ pub value: u8 }}
pub trait Codec {{ fn decode(&self) -> u16 {{ 16 }} }}
impl Codec for Packet<32> {{}}
{method}macro_rules! pass {{ ($e:expr) => {{ $e }}; }}
impl Packet<32> {{
    pub fn same_file(&self) -> u16 {{ Self::decode(self) }}
    pub fn macro_path(&self) -> u16 {{ pass!(Self::decode(self)) }}
}}
pub struct Holder {{ pub item: Packet<32> }}
pub struct DefaultHolder {{ pub item: Packet }}
"#);
    let user = r#"use crate::old::{Codec, DefaultHolder, Holder, Packet};
pub fn dot(p: &Packet<32>) -> u16 { p.decode() }
pub fn qualified(p: &Packet<32>) -> u16 { Packet::<32>::decode(p) }
pub fn relay(p: &Packet<32>) -> u16 { dot(p) }
pub fn defaulted(p: &Packet) -> u8 { p.decode() }
pub fn explicit(p: &Packet<16>) -> u8 { Packet::<16>::decode(p) }
pub fn local(p: Packet<32>) -> u16 { let p: Packet<32> = p; (&p).decode() }
pub fn wrapped(p: Box<Packet<32>>) -> u16 { p.decode() }
pub fn field(p: &Holder) -> u16 { p.item.decode() }
pub fn literal() -> u16 { let p = Packet::<32> { value: 0 }; p.decode() }
pub fn real_relay(p: &Packet) -> u8 { defaulted(p) }
pub fn inferred() -> u16 { let p = Packet { value: 0 }; let _: &Packet<32> = &p; p.decode() }
pub fn defaulted_field(p: &DefaultHolder) -> u8 { p.item.decode() }
pub fn defaulted_box(p: Box<Packet>) -> u8 { p.decode() }
"#;
    let repo = pointer_package(&model, user);
    edit_pointer_members(&repo, &["pub fn decode"]);
    for removed in [false, true] {
        if removed {
            repo.write("src/old.rs", model.replace(method, ""));
        }
        let db = if removed { "removed-cache.db" } else { "edited-cache.db" };
        let cache = tree_hugger::cache::SymbolCache::open(repo.path().join(db));
        for policy in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
            let mut query = request(repo.path(), 2);
            query.cache = policy;
            let report = tree_hugger::blast_radius(query).unwrap();
            let rows = &symbol(&report, "Packet::decode").dependents.as_ref().unwrap().dependents;
            assert_eq!(rows.len(), 14, "{:?}", dependents(&report, "Packet::decode"));
            for row in rows {
                use tree_hugger::package::references::Tier::{NameOnly, Resolved};
                let owner = row.owner.as_ref().unwrap();
                let (tier, distance, dangling) = match owner.name.as_str() {
                    "defaulted" | "explicit" | "defaulted_field" | "defaulted_box" => (Resolved, 1, removed),
                    "real_relay" => (Resolved, 2, false),
                    "dot" | "qualified" | "local" | "wrapped" | "field" | "literal" | "inferred" | "same_file" | "macro_path" => {
                        (NameOnly, 1, false)
                    }
                    other => panic!("unexpected dependent {other}"),
                };
                assert_eq!((row.tier, row.distance, row.dangling), (tier, distance, dangling), "{owner:?}");
                assert_eq!(row.evidence.len(), 1, "{owner:?}");
                if owner.name == "macro_path" {
                    assert_eq!(row.evidence[0].kind, Usage);
                    assert_eq!(row.evidence[0].written, "Self::decode");
                }
            }
        }
        assert_nested_occurrences_cached(&repo, &cache);
    }
}

#[test]
fn review10_defaults_resolve_trailing_arguments_in_the_declaration_scope() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Arg;
pub struct Value<T = Arg>(pub T);
pub trait Fallback { fn select(&self) -> u16 { 16 } }
impl Fallback for Value<u16> {}
impl Value { pub fn select(&self) -> u8 { 8 } }
pub struct Packet<T, const N: usize = 16>(pub T);
pub trait Width { fn read(&self) -> u16 { 16 } }
impl<T> Width for Packet<T, 32> {}
impl<T> Packet<T> { pub fn read(&self) -> u8 { 8 } }
"#;
    let user = r#"use crate::old::{Arg as DefaultArg, Fallback, Packet, Value, Width};
pub struct Arg;
pub fn mismatch(p: &Value<u16>) -> u16 { p.select() }
pub fn bad_path(p: &Value<u16>) -> u16 { Value::<u16>::select(p) }
pub fn defaulted(p: &Value) -> u8 { p.select() }
pub fn explicit(p: &Value<DefaultArg>) -> u8 { Value::<DefaultArg>::select(p) }
pub fn other_scope(p: &Value<Arg>) -> u16 { p.select() }
pub fn nondefault(p: &Packet<u8, 32>) -> u16 { p.read() }
pub fn matches(p: &Packet<u8>) -> u8 { p.read() }
pub fn partial(p: &Packet<u8>) -> u8 { Packet::<u8>::read(p) }
pub fn literal() -> u8 { let p = Packet::<u8> { 0: 1 }; p.read() }
impl Fallback for Value<Arg> {}
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn select", "pub fn read"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Value::select"), [
        pointer_site(user, 3, "select", Some(MultipleMemberCandidates), None),
        pointer_site(user, 4, "select", Some(MultipleMemberCandidates), None),
        pointer_site(user, 5, "select", None, None),
        pointer_site(user, 6, "select", None, None),
        pointer_site(user, 7, "select", Some(MultipleMemberCandidates), None),
    ]);
    assert_eq!(pointer_sites(&report, "Packet::read"), [
        pointer_site(user, 8, "read", Some(MultipleMemberCandidates), None),
        pointer_site(user, 9, "read", None, None),
        pointer_site(user, 10, "read", None, None),
        pointer_site(user, 11, "read", None, None),
    ]);
}

#[test]
fn review10_defaults_apply_to_constructors_and_their_written_return_types() {
    use tree_hugger::package::references::ResolutionLimit::{MultipleMemberCandidates, UnwrittenReceiverType};
    use tree_hugger::shared::FieldAccess::Read;

    let model = r#"pub struct Packet<const N: usize = 16> { pub field: u8 }
pub struct Other { pub field: u16 }
pub trait Codec {
    fn build() -> Other { Other { field: 32 } }
    fn decode(&self) -> u16 { 32 }
}
impl Codec for Packet<32> {}
impl Packet {
    pub fn build() -> Self { Self { field: 8 } }
    pub fn decode(&self) -> u8 { 8 }
}
impl Packet<32> { pub fn make() -> Packet { Packet { field: 8 } } }
"#;
    let user = r#"use crate::old::{Codec, Packet};
pub fn wrong() -> u16 { let p = Packet::<32>::build(); p.field }
pub fn right() -> u8 { let p = Packet::<16>::build(); p.field }
pub fn typed(p: Packet<32>) -> u8 { p.field }
pub fn written() -> u8 { let p = Packet::<32>::make(); (&p).decode() }
pub fn returned_self() -> u8 { let p = Packet::<16>::build(); p.decode() }
pub fn relay() -> u16 { wrong() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn build", "pub fn decode"]);
    repo.edit("src/old.rs", " { pub field: u8 }", " {\n/// Edit.\npub field: u8 }");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    assert_eq!(pointer_sites(&report, "Packet::build"), [
        pointer_site(user, 2, "build", Some(MultipleMemberCandidates), None),
        pointer_site(user, 3, "build", None, None),
        pointer_site(user, 6, "build", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "Packet::field"), [
        pointer_site(user, 2, "field", Some(UnwrittenReceiverType), Some(Read)),
        pointer_site(user, 3, "field", None, Some(Read)),
        pointer_site(user, 4, "field", None, Some(Read)),
        pointer_site(user, 5, "make", None, None),
        pointer_site(user, 6, "build", None, None),
    ]);
    assert_eq!(pointer_sites(&report, "Packet::decode"), [5, 6].map(|line| pointer_site(user, line, "decode", None, None)));
    for name in ["Packet::build", "Packet::field"] {
        assert!(dependents(&report, name).iter().all(|row| !row.contains("#relay")));
    }
}

#[test]
fn review10_defaults_filter_trait_competitors_for_other_instantiations() {
    let model = r#"pub struct Packet<const N: usize = 16>;
pub trait Codec { fn decode(&self) -> u16 { 16 } }
impl Codec for Packet {}
impl AsRef<()> for Packet { fn as_ref(&self) -> &() { &() } }
impl Packet<32> {
    pub fn decode(&mut self) -> u8 { 8 }
    pub fn as_ref(&mut self) -> u8 { 8 }
}
"#;
    let user = r#"use crate::old::{Codec, Packet};
pub fn dot(mut p: Packet<32>) -> u8 { p.decode() + p.as_ref() }
pub fn path(mut p: Packet<32>) -> u8 { Packet::<32>::decode(&mut p) + Packet::<32>::as_ref(&mut p) }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn decode", "pub fn as_ref"]);
    let report = run(repo.path());
    for name in ["decode", "as_ref"] {
        assert_eq!(pointer_sites(&report, &format!("Packet::{name}")), [
            pointer_site(user, 2, name, None, None),
            pointer_site(user, 3, name, None, None),
        ]);
    }
}

#[test]
fn review10_defaults_filter_custom_deref_during_pinned_member_lookup() {
    use tree_hugger::package::references::ResolutionLimit::UnsupportedForm;
    use tree_hugger::shared::FieldAccess::Read;

    let model = r#"pub struct Target { pub field: u8 }
impl Target { pub fn touch(&self) -> u8 { self.field } }
pub struct Packet<const N: usize = 16> { pub field: u8, pub target: Target }
impl<const N: usize> Packet<N> { pub fn touch(&self) -> u8 { self.field } }
impl std::ops::Deref for Packet {
    type Target = Target;
    fn deref(&self) -> &Self::Target { &self.target }
}
"#;
    let user = r#"use crate::old::Packet;
pub fn defaulted(p: &Packet) -> u8 { p.touch() + p.field }
pub fn explicit(p: &Packet<16>) -> u8 { p.touch() + p.field }
pub fn lost(p: &Packet<32>) -> u8 { p.touch() + p.field }
pub fn relay(p: &Packet<32>) -> u8 { lost(p) }
"#;
    let repo = pointer_package(model, user);
    repo.edit("src/old.rs", "{ pub field: u8, pub target:", "{ pub target:");
    repo.edit("src/old.rs", "impl<const N: usize> Packet<N> { pub fn touch(&self) -> u8 { self.field } }\n", "");
    let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
    for (name, access) in [("touch", None), ("field", Some(Read))] {
        let qualified = format!("Packet::{name}");
        assert_eq!(pointer_sites(&report, &qualified), [
            pointer_site(user, 2, name, Some(UnsupportedForm), access),
            pointer_site(user, 3, name, Some(UnsupportedForm), access),
            pointer_site(user, 4, name, None, access),
            pointer_site(user, 5, "lost", None, None),
        ]);
        let rows = dependents(&report, &qualified);
        assert_eq!(rows.len(), 4, "{rows:?}");
        assert!(rows.iter().any(|row| row.starts_with("Resolved dangling src/user.rs#lost")), "{rows:?}");
        assert!(rows.iter().any(|row| row.starts_with("Resolved @2 src/user.rs#relay")), "{rows:?}");
        assert!(rows.iter().filter(|row| row.starts_with("NameOnly")).count() == 2, "{rows:?}");
    }
}

#[test]
fn review10_defaults_come_from_each_side_of_a_pinned_comparison() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Packet<const N: usize = 16>;
pub trait Codec { fn decode(&self) -> u16 { 32 } }
impl Codec for Packet<32> {}
impl Packet { pub fn decode(&self) -> u8 { 16 } }
"#;
    let user = r#"use crate::old::{Codec, Packet};
pub fn omitted(p: &Packet) { let _ = p.decode(); }
pub fn explicit(p: &Packet<16>) { let _ = p.decode(); }
"#;
    let repo = pointer_package(model, user);
    repo.edit("src/old.rs", "usize = 16", "usize = 32");
    repo.edit("src/old.rs", "impl Packet { pub fn decode(&self) -> u8 { 16 } }\n", "");
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Packet::decode"), [
        pointer_site(user, 2, "decode", Some(MultipleMemberCandidates), None),
        pointer_site(user, 3, "decode", None, None),
    ]);
    let rows = dependents(&report, "Packet::decode");
    assert!(rows[0].starts_with("Resolved dangling src/user.rs#explicit"), "{rows:?}");
    assert!(rows[1].starts_with("NameOnly src/user.rs#omitted"), "{rows:?}");
}

#[test]
fn review10_defaults_leave_unmodeled_expressions_unknown() {
    use tree_hugger::package::references::ResolutionLimit::MultipleMemberCandidates;

    let model = r#"pub struct Packet<const N: usize = { 16 }>;
impl Packet { pub fn decode(&self) -> u8 { 16 } }
"#;
    let user = r#"use crate::old::Packet;
pub fn explicit(p: &Packet<16>) -> u8 { p.decode() }
pub fn omitted(p: &Packet) -> u8 { p.decode() }
"#;
    let repo = pointer_package(model, user);
    edit_pointer_members(&repo, &["pub fn decode"]);
    let report = run(repo.path());
    assert_eq!(pointer_sites(&report, "Packet::decode"), [2, 3].map(|line| {
        pointer_site(user, line, "decode", Some(MultipleMemberCandidates), None)
    }));
}

const REVIEW10_FALLIBLE_TRAIT: &str = r#"pub struct Value;
pub struct Output;
impl std::convert::TryFrom<Value> for Output {
    type Error = ();
    fn try_from(_: Value) -> Result<Self, ()> { Ok(Self) }
}
"#;
const REVIEW10_FALLIBLE_METHOD: &str = "impl Value { pub fn try_into(self) -> Result<Output, ()> { Ok(Output) } }\n";
const REVIEW10_FALLIBLE_CALLER: &str = r#"use crate::old::{Output, Value};
macro_rules! pass { ($e:expr) => { $e }; }
pub fn dot(v: Value) -> Result<Output, ()> { v.try_into() }
pub fn qualified(v: Value) -> Result<Output, ()> { Value::try_into(v) }
pub fn in_macro(v: Value) -> Result<Output, ()> { pass!(Value::try_into(v)) }
pub fn relay(v: Value) -> Result<Output, ()> { dot(v) }
"#;

fn check_edition_conversion(base: &str, current: &str, dangling: bool) {
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{EvidenceKind, Tier};

    let manifest = format!("[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"{base}\"\n");
    let model = format!("{REVIEW10_FALLIBLE_TRAIT}{REVIEW10_FALLIBLE_METHOD}");
    let repo = Repo::committed(&[
        ("Cargo.toml", &manifest), ("src/lib.rs", "pub mod old; pub mod user;\n"),
        ("src/old.rs", &model), ("src/user.rs", REVIEW10_FALLIBLE_CALLER),
    ]);
    repo.write("src/old.rs", REVIEW10_FALLIBLE_TRAIT);
    if current != base {
        repo.edit("Cargo.toml", base, current);
    }
    let cache_dir = tempfile::tempdir().unwrap();
    let cache = tree_hugger::cache::SymbolCache::open(cache_dir.path().join("symbols.db"));
    for cache in [CachePolicy::Disabled, CachePolicy::Use(&cache), CachePolicy::Use(&cache)] {
        let mut query = request(repo.path(), 2);
        query.cache = cache;
        let report = tree_hugger::blast_radius(query).unwrap();
        let rows = &symbol(&report, "Value::try_into").dependents.as_ref().unwrap().dependents;
        let got: Vec<_> = rows.iter().map(|row| {
            assert_eq!(row.evidence.len(), 1);
            (row.owner.as_ref().unwrap().name.as_str(), row.tier, row.distance, row.dangling, row.evidence[0].kind)
        }).collect();
        let tier = if dangling { Tier::Resolved } else { Tier::NameOnly };
        let mut expected = vec![
            ("dot", tier, 1, dangling, EvidenceKind::Call),
            ("qualified", tier, 1, dangling, EvidenceKind::Call),
            ("in_macro", tier, 1, dangling, EvidenceKind::Usage),
        ];
        if dangling {
            expected.push(("relay", Tier::Resolved, 2, false, EvidenceKind::Call));
        }
        assert_eq!(got, expected, "{base} -> {current}");
    }
    assert_nested_occurrences_cached(&repo, &cache);
}

macro_rules! edition_conversion_tests {
    ($($name:ident => ($base:literal, $current:literal, $dangling:literal)),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                check_edition_conversion($base, $current, $dangling);
            }
        )+

        #[test]
        fn review10_edition_conversion_checks_cover_the_transition_matrix() {
            assert_eq!([$(($base, $current)),+], [
                ("2015", "2015"), ("2018", "2018"), ("2021", "2021"), ("2024", "2024"),
                ("2018", "2021"), ("2021", "2018"),
            ]);
        }
    };
}

edition_conversion_tests! {
    review10_edition_implicit_try_into_2015 => ("2015", "2015", true),
    review10_edition_implicit_try_into_2018 => ("2018", "2018", true),
    review10_edition_implicit_try_into_2021 => ("2021", "2021", false),
    review10_edition_implicit_try_into_2024 => ("2024", "2024", false),
    review10_edition_implicit_try_into_legacy_to_modern => ("2018", "2021", false),
    review10_edition_implicit_try_into_modern_to_legacy => ("2021", "2018", true),
}

#[test]
fn review10_edition_implicit_into_future_uses_the_2024_boundary() {
    let traits = r#"pub struct Value;
impl std::future::IntoFuture for Value {
    type Output = u8;
    type IntoFuture = std::future::Ready<u8>;
    fn into_future(self) -> Self::IntoFuture { std::future::ready(1) }
}
"#;
    let model = format!("{traits}impl Value {{ pub fn into_future(self) -> std::future::Ready<u8> {{ std::future::ready(2) }} }}");
    let user = r#"use crate::old::Value;
pub fn dot(v: Value) -> std::future::Ready<u8> { v.into_future() }
pub fn qualified(v: Value) -> std::future::Ready<u8> { Value::into_future(v) }
"#;
    for edition in ["2021", "2024"] {
        let manifest = format!("[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"{edition}\"\n");
        let repo = Repo::committed(&[
            ("Cargo.toml", &manifest), ("src/lib.rs", "pub mod old; pub mod user;\n"),
            ("src/old.rs", &model), ("src/user.rs", user),
        ]);
        edit_pointer_members(&repo, &["pub fn into_future"]);
        let live = run(repo.path());
        let calls = dependents(&live, "Value::into_future");
        assert_eq!(calls.len(), 2, "{edition}: {calls:?}");
        assert!(calls.iter().all(|row| row.starts_with("Resolved ")), "{edition}: {calls:?}");
        repo.write("src/old.rs", traits);
        let report = run(repo.path());
        let rows = dependents(&report, "Value::into_future");
        if edition == "2021" {
            assert_eq!(rows.len(), 2, "{rows:?}");
            assert!(rows[0].starts_with("Resolved dangling src/user.rs#dot"), "{rows:?}");
            assert!(rows[1].starts_with("Resolved dangling src/user.rs#qualified"), "{rows:?}");
        } else {
            assert!(rows.is_empty(), "{rows:?}");
        }
    }
}

#[test]
fn review10_edition_workspace_inheritance_is_captured_on_each_side() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};

    let member = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition.workspace = true\n";
    let provider = "[workspace]\nmembers = [\"member\"]\n\n[workspace.package]\nedition = \"2018\"\n";
    let model = format!("{REVIEW10_FALLIBLE_TRAIT}{REVIEW10_FALLIBLE_METHOD}");
    let repo = Repo::committed(&[
        ("Cargo.toml", provider), ("member/Cargo.toml", member), ("member/src/lib.rs", "pub mod old; pub mod user;\n"),
        ("member/src/old.rs", &model), ("member/src/user.rs", REVIEW10_FALLIBLE_CALLER),
    ]);
    let root = repo.path().join("member");
    repo.write("member/src/old.rs", REVIEW10_FALLIBLE_TRAIT);
    for (workspace, tier, dangling, limited) in [
        (provider.to_string(), Resolved, true, false),
        (provider.replace("2018", "2021"), NameOnly, false, false),
        (provider.replace("edition = \"2018\"\n", ""), NameOnly, false, true),
    ] {
        repo.write("Cargo.toml", &workspace);
        let report = tree_hugger::blast_radius(request(&root, 2)).unwrap();
        let found = symbol(&report, "Value::try_into").dependents.as_ref().unwrap();
        assert_eq!(found.dependents.len(), if dangling { 4 } else { 3 }, "{report:?}");
        for (row, owner) in found.dependents.iter().zip(["dot", "qualified", "in_macro", "relay"]) {
            assert_eq!(row.owner.as_ref().unwrap().name, owner);
            assert_eq!(row.tier, tier);
            assert_eq!(row.dangling, dangling && owner != "relay", "{owner}");
        }
        assert_eq!(!report.coverage.config_limits.is_empty(), limited, "{report:?}");
        if limited {
            let limit = &report.coverage.config_limits[0];
            assert_eq!(limit.pointer, "/workspace/package/edition");
            assert!(limit.location.is_some());
        }
    }
}

#[test]
fn review10_edition_borrowed_try_into_uses_only_visible_conversion_traits() {
    let model = format!("{REVIEW10_FALLIBLE_TRAIT}impl Value {{ pub fn try_into(&self) -> u8 {{ 8 }} }}");
    let user = r#"use crate::old::Value;
pub fn borrowed(v: &mut Value) -> u8 { v.try_into() }
pub fn wrapped(v: Box<Value>) -> u8 { v.try_into() }
pub fn relay(v: &mut Value) -> u8 { borrowed(v) }
"#;
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2018\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;\n"), ("src/old.rs", &model), ("src/user.rs", user),
    ]);
    edit_pointer_members(&repo, &["pub fn try_into"]);
    for removed in [false, true] {
        if removed {
            repo.write("src/old.rs", REVIEW10_FALLIBLE_TRAIT);
        }
        let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
        assert_eq!(pointer_sites(&report, "Value::try_into"), [
            pointer_site(user, 2, "try_into", None, None),
            pointer_site(user, 3, "try_into", None, None),
            pointer_site(user, 4, "borrowed", None, None),
        ]);
        let rows = dependents(&report, "Value::try_into");
        assert_eq!(rows.iter().filter(|row| row.starts_with("Resolved dangling ")).count(), if removed { 2 } else { 0 });
        assert!(rows[2].starts_with("Resolved @2 src/user.rs#relay"), "{rows:?}");
    }
}

#[test]
fn review10_edition_explicit_absolute_preludes_work_without_implicit_lookup() {
    use tree_hugger::package::references::ResolutionLimit::OutsideScope;

    let model = format!("{REVIEW10_FALLIBLE_TRAIT}{REVIEW10_FALLIBLE_METHOD}").replace("std::", "::std::");
    let removed = REVIEW10_FALLIBLE_TRAIT.replace("std::", "::std::");
    let fixture = |prelude| format!("use ::std::prelude::{prelude}::*;\n{REVIEW10_FALLIBLE_CALLER}");
    for (authored, dangling) in [("rust_2018", true), ("rust_2021", false), ("rust_2024", false)] {
        let root = "#![no_implicit_prelude]\npub mod old; pub mod user;\n";
        let old = format!("use ::std::prelude::{authored}::*;\n{model}");
        let user = fixture(authored);
        let repo = Repo::committed(&[
            ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2018\"\n"),
            ("src/lib.rs", root), ("src/old.rs", &old), ("src/user.rs", &user),
        ]);
        repo.write("src/old.rs", format!("use ::std::prelude::{authored}::*;\n{removed}"));
        let report = tree_hugger::blast_radius(request(repo.path(), 2)).unwrap();
        let rows = dependents(&report, "Value::try_into");
        assert_eq!(rows.len(), if dangling { 4 } else { 3 }, "{authored}: {rows:?}");
        let limit = (!dangling).then_some(OutsideScope);
        let mut expected: Vec<_> = [4, 5, 6].map(|line| pointer_site(&user, line, "try_into", limit, None)).to_vec();
        if dangling {
            expected.push(pointer_site(&user, 7, "dot", None, None));
        }
        assert_eq!(pointer_sites(&report, "Value::try_into"), expected, "{authored}: {rows:?}");
        assert_eq!(rows.iter().filter(|row| row.starts_with("Resolved dangling")).count(), if dangling { 3 } else { 0 });
    }
}

#[test]
fn review10_edition_missing_pinned_workspace_value_stays_limited() {
    let member = r#"[package]
name = "demo"
version = "0.1.0"
edition.workspace = true
workspace = "../provider"
"#;
    let missing = "[workspace]\nmembers = [\"../member\"]\n\n[workspace.package]\n";
    let root_provider = "[workspace]\nmembers = []\n\n[workspace.package]\nedition = \"2024\"\n";
    let model = format!("{REVIEW10_FALLIBLE_TRAIT}{REVIEW10_FALLIBLE_METHOD}");
    let repo = Repo::committed(&[
        ("Cargo.toml", root_provider), ("provider/Cargo.toml", missing), ("member/Cargo.toml", member),
        ("member/src/lib.rs", "pub mod old; pub mod user;\n"), ("member/src/old.rs", &model),
        ("member/src/user.rs", REVIEW10_FALLIBLE_CALLER),
    ]);
    let root = repo.path().join("member");
    let known = format!("{missing}edition = \"2018\"\n");
    repo.write("provider/Cargo.toml", &known);
    repo.write("member/src/old.rs", REVIEW10_FALLIBLE_TRAIT);
    let report = tree_hugger::blast_radius(request(&root, 2)).unwrap();
    let rows = dependents(&report, "Value::try_into");
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows.iter().all(|row| row.starts_with("NameOnly ") && row.ends_with("(unsupported_config)")), "{rows:?}");
    assert_eq!(report.coverage.config_limits.len(), 1);
    let limit = &report.coverage.config_limits[0];
    assert_eq!(tree_hugger::portable_relative(&limit.path, &report.root), "provider/Cargo.toml");
    assert_eq!(limit.pointer, "/workspace/package/edition");
    assert!(limit.location.is_some());

    repo.write("member/src/old.rs", &model);
    repo.recommit();
    repo.write("member/src/old.rs", REVIEW10_FALLIBLE_TRAIT);
    let report = tree_hugger::blast_radius(request(&root, 2)).unwrap();
    let rows = dependents(&report, "Value::try_into");
    assert_eq!(rows.len(), 4, "{rows:?}");
    assert_eq!(rows.iter().filter(|row| row.starts_with("Resolved dangling ")).count(), 3);
    assert!(rows[3].starts_with("Resolved @2 member/src/user.rs#relay"), "{rows:?}");
    assert!(report.coverage.config_limits.is_empty());
}

#[test]
fn review10_edition_workspace_capture_stops_at_an_independent_checkout() {
    let member = r#"[package]
name = "demo"
version = "0.1.0"
edition.workspace = true
workspace = "../provider"
"#;
    let model = format!("{REVIEW10_FALLIBLE_TRAIT}{REVIEW10_FALLIBLE_METHOD}");
    let repo = Repo::committed(&[
        ("provider/Cargo.toml", "[workspace]\nmembers = [\"../member\"]\n\n[workspace.package]\nedition = \"2018\"\n"),
        ("member/Cargo.toml", member), ("member/src/lib.rs", "pub mod old; pub mod user;\n"),
        ("member/src/old.rs", &model), ("member/src/user.rs", REVIEW10_FALLIBLE_CALLER),
    ]);
    git2::Repository::init(repo.path().join("provider")).unwrap();
    let root = repo.path().join("member");
    repo.write("member/src/old.rs", REVIEW10_FALLIBLE_TRAIT);
    let report = tree_hugger::blast_radius(request(&root, 2)).unwrap();
    let rows = dependents(&report, "Value::try_into");
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows.iter().all(|row| row.starts_with("NameOnly ") && row.ends_with("(unsupported_config)")), "{rows:?}");
    assert_eq!(report.coverage.config_limits.len(), 1);
    let limit = &report.coverage.config_limits[0];
    assert_eq!(tree_hugger::portable_relative(&limit.path, &report.root), "provider/Cargo.toml");
    assert!(limit.reason.contains("workspace crosses the captured checkout boundary"), "{limit:?}");
}

#[test]
fn review10_edition_future_blanket_method_and_qualified_inherent_precedence() {
    let future = r#"pub struct Value;
impl std::future::Future for Value {
    type Output = u8;
    fn poll(self: std::pin::Pin<&mut Self>, _: &mut std::task::Context<'_>) -> std::task::Poll<u8> {
        std::task::Poll::Ready(8)
    }
}
"#;
    let base = format!("{future}impl Value {{ pub fn into_future(self) -> Self {{ self }} }}");
    let user = r#"use crate::old::Value;
pub fn dot(v: Value) -> Value { v.into_future() }
pub fn qualified(v: Value) -> Value { Value::into_future(v) }
"#;
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        ("src/lib.rs", "pub mod old; pub mod user;\n"), ("src/old.rs", &base), ("src/user.rs", user),
    ]);
    edit_pointer_members(&repo, &["pub fn into_future"]);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Value::into_future"), [
        "Resolved src/user.rs#dot — Call v.into_future@2:35",
        "Resolved src/user.rs#qualified — Call Value::into_future@3:46",
    ]);
    repo.write("src/old.rs", future);
    let report = run(repo.path());
    let rows = dependents(&report, "Value::into_future");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows.iter().all(|row| row.starts_with("NameOnly ") && row.ends_with("(multiple_member_candidates)")), "{rows:?}");
}
