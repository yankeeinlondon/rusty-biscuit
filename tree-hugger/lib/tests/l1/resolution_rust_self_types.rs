//! Rust `impl` clauses whose self types or traits share a short name with
//! another declaration: each clause is attributed to the declaration its
//! own self-type path names, and its trait is bound at its own position.

use crate::resolution_support::*;

const MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const LIB: (&str, &str) = ("src/lib.rs", "pub mod api;\npub mod build;\npub mod holder;\n");
const API: (&str, &str) = ("src/api.rs", "pub trait Shape {}\n");
const BUILD: (&str, &str) = ("src/build.rs", "use crate::holder::other::Kid;\n\npub fn build() -> Kid {\n    Kid\n}\n");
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
fn probe() {
    let repo = package(HOLDER, &[]);
    eprintln!("F3.1 {:#?}", dependents(&run(repo.path()), "Shape"));
    eprintln!("F3.4 {:#?}", dependents(&tree_hugger::blast_radius(request(repo.path(), 2)).unwrap(), "Shape"));
    let repo = package("pub struct Kid;\npub mod other {\n    use crate::api::Shape;\n    pub struct Kid;\n    impl Shape for Kid {}\n}\nmod inner {\n    use crate::api::Shape;\n    impl Shape for super::Kid {}\n}\n", &[]);
    eprintln!("F3.2a {:#?}", dependents(&run(repo.path()), "Shape"));
    let repo = package("pub struct Kid;\npub mod other {\n    use crate::api::Shape;\n    pub struct Kid;\n    impl Shape for Kid {\n        fn f(&self) {}\n    }\n}\n", &[]);
    eprintln!("F3.2b {:#?}", dependents(&run(repo.path()), "Shape"));
    let repo = package("use crate::api::Shape;\npub struct Kid;\nmod inner {\n    use crate::alt::Shape;\n    impl Shape for super::Kid {}\n}\nimpl Shape for Kid {}\n", &[("src/lib.rs", "pub mod alt;\npub mod api;\npub mod build;\npub mod holder;\n"), ("src/alt.rs", "pub trait Shape {}\n")]);
    eprintln!("F3.3 {:#?}", dependents(&run(repo.path()), "Shape"));
    let repo = package(HOLDER, &[]);
    repo.remove("src/api.rs");
    eprintln!("F3.5 {:#?}", dependents(&run(repo.path()), "Shape"));
}
