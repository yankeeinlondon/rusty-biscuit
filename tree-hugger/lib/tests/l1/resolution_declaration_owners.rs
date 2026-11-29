//! A reference written inside a declaration that has no body of its own (a
//! field's type, an enum variant's payload, a property's type annotation,
//! a member-only `impl` header) through `blast_radius`: its dependent is the
//! innermost declaration that encloses it, never the file, and `--depth 2`
//! goes on to that declaration's users. A reference no declaration encloses
//! (an `impl` header) stays code without a declaration owner.

use tree_hugger::BlastRadiusReport;

use crate::resolution_support::*;

const RUST_MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const RUST_API: (&str, &str) = ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u32;\n}\n");

fn depth_two(repo: &Repo) -> BlastRadiusReport {
    tree_hugger::blast_radius(request(repo.path(), 2)).unwrap()
}

fn edit_rust_shape(repo: &Repo) {
    repo.edit("src/api.rs", "pub trait Shape {", "/// A shape.\npub trait Shape {");
}

/// A Rust package whose `src/holder.rs` is `holder` and `src/build.rs` is
/// `build`; the trait `Shape` of `src/api.rs` is edited.
fn rust(holder: &str, build: &str) -> Repo {
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod build;\npub mod holder;\n"),
        RUST_API,
        ("src/holder.rs", holder),
        ("src/build.rs", build),
    ]);
    edit_rust_shape(&repo);
    repo
}

#[test]
fn rust_tuple_struct_field_type_is_owned_by_its_struct_and_reaches_its_users() {
    let repo = rust(
        "use crate::api::Shape;\n\npub struct Held(pub Box<dyn Shape>);\n",
        "use crate::holder::Held;\n\npub fn keep(held: Held) -> Held {\n    held\n}\n",
    );
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/holder.rs#Held — Usage Shape@3:29"]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/holder.rs#Held — Usage Shape@3:29",
        "Resolved @2 src/build.rs#keep — Usage Held@3:19, Usage Held@3:28",
    ]);
}

#[test]
fn rust_named_field_type_is_owned_by_its_field() {
    let repo = rust(
        "use crate::api::Shape;\n\npub struct Named {\n    pub s: Box<dyn Shape>,\n}\n",
        "use crate::holder::Named;\n\npub fn area(named: &Named) -> u32 {\n    named.s.area()\n}\n",
    );
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/holder.rs#Named::s — Usage Shape@4:20"]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/holder.rs#Named::s — Usage Shape@4:20",
        "Resolved @2 src/build.rs#area — Usage named.s@4:11",
    ]);
}

#[test]
fn rust_enum_variant_payloads_are_owned_by_their_variant() {
    let repo = rust(
        "use crate::api::Shape;\n\npub enum Choice {\n    One(Box<dyn Shape>),\n    Two { s: Box<dyn Shape> },\n}\n",
        "use crate::holder::Choice;\n\npub fn is_one(choice: &Choice) -> bool {\n    if let Choice::One(_) = choice { true } else { false }\n}\n",
    );
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/holder.rs#Choice::One — Usage Shape@4:17",
        "Resolved src/holder.rs#Choice::Two::s — Usage Shape@5:22",
        "Resolved @2 src/build.rs#is_one — Usage Choice::One@4:20",
    ]);
}

/// `impl Shape for crate::holder::Kid` in a file that declares neither the
/// type nor the trait: the trait token is one `implements` site of the impl
/// header, which no declaration encloses.
#[test]
fn rust_member_only_impl_is_one_implements_site_of_its_header() {
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod holder;\npub mod shapes;\n"),
        RUST_API,
        ("src/holder.rs", "pub struct Kid;\n"),
        (
            "src/shapes.rs",
            "use crate::api::Shape;\n\nimpl Shape for crate::holder::Kid {\n    fn area(&self) -> u32 {\n        1\n    }\n}\n",
        ),
    ]);
    edit_rust_shape(&repo);
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/shapes.rs#[1:8] — Implements Shape@3:6"]);
    // Two members share the one site; an empty impl writes the same token.
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod holder;\npub mod shapes;\n"),
        RUST_API,
        ("src/holder.rs", "pub struct Kid;\npub struct Pal;\n"),
        (
            "src/shapes.rs",
            "use crate::api::Shape;\n\nimpl Shape for crate::holder::Kid {\n    fn area(&self) -> u32 {\n        1\n    }\n    fn side(&self) -> u32 {\n        area_of(self)\n    }\n}\n\nfn area_of(_: &dyn Shape) -> u32 {\n    1\n}\n",
        ),
    ]);
    edit_rust_shape(&repo);
    let report = run(repo.path());
    let rows = dependents(&report, "Shape");
    assert_eq!(rows, [
        "Resolved src/shapes.rs#[1:15] — Implements Shape@3:6",
        "Resolved src/shapes.rs#area_of — Usage Shape@12:20",
    ]);
}

/// A TypeScript package whose `src/api.ts` declares the interface `Shape`
/// (edited), with `src/holder.ts` as given and `make` constructing
/// `Holder`.
fn typescript(holder: &str) -> Repo {
    let repo = Repo::committed(&[
        ("package.json", "{\"name\": \"calc\"}\n"),
        ("src/api.ts", "export interface Shape {\n  area(): number;\n}\n"),
        ("src/holder.ts", holder),
        ("src/build.ts", "import { Holder } from './holder';\n\nexport function make(): Holder {\n  return new Holder();\n}\n"),
    ]);
    repo.edit("src/api.ts", "export interface Shape {", "/** A shape. */\nexport interface Shape {");
    repo
}

#[test]
fn ts_property_and_alias_types_are_owned_by_their_declaration() {
    let repo = typescript(
        "import { Shape } from './api';\n\nexport class Holder {\n  shape?: Shape;\n}\n\nexport interface Boxed {\n  shape: Shape;\n}\n\nexport type Maybe = Shape | null;\n",
    );
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/holder.ts#Holder.shape — Usage Shape@4:11",
        "Resolved src/holder.ts#Boxed.shape — Usage Shape@8:10",
        "Resolved src/holder.ts#Maybe — Usage Shape@11:21",
    ]);
}

#[test]
fn swift_associated_value_and_stored_property_types_are_owned_by_their_declaration() {
    let repo = Repo::committed(&[
        (
            "Package.swift",
            "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [.target(name: \"Geo\")]\n)\n",
        ),
        ("Sources/Geo/Shape.swift", "public protocol Shape {\n    func area() -> Int\n}\n"),
        (
            "Sources/Geo/Held.swift",
            "public enum Choice {\n    case one(Shape)\n}\n\npublic struct Held {\n    public let shape: Shape\n}\n",
        ),
        ("Sources/Geo/Keep.swift", "func keep(_ held: Held) -> Held {\n    return held\n}\n"),
    ]);
    repo.edit("Sources/Geo/Shape.swift", "public protocol Shape {", "/// A shape.\npublic protocol Shape {");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved Sources/Geo/Held.swift#Choice.one — Usage Shape@2:14",
        "Resolved Sources/Geo/Held.swift#Held.shape — Usage Shape@6:23",
    ]);
}

#[test]
fn rust_bodiless_trait_method_and_static_are_owned_by_their_declaration() {
    let repo = rust(
        "use crate::api::Shape;\n\npub trait Maker {\n    fn make(&self) -> Box<dyn Shape>;\n}\n\npub static NONE: Option<&dyn Shape> = None;\n",
        "pub fn unused() {}\n",
    );
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/holder.rs#Maker::make — Usage Shape@4:31",
        "Resolved src/holder.rs#NONE — Usage Shape@7:30",
    ]);
}
