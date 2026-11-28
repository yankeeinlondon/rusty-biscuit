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
