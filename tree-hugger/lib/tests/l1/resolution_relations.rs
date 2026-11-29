//! Written base clauses (`extends`, `implements`, conformances, mixins)
//! through `blast_radius`: a clause whose binding is proven keeps its
//! relation kind and the declaration whose clause it is as owner, whether
//! it names the base directly, through a local or forwarded alias, or
//! through a namespace; and the search reaches that owner's users at depth
//! two. One row per written site.

use tree_hugger::BlastRadiusReport;
use tree_hugger::cache::SymbolCache;
use tree_hugger::change::CachePolicy;

use crate::resolution_support::*;

const PACKAGE: (&str, &str) = ("package.json", "{\"name\": \"calc\"}\n");
const CLASS_TS: &str = "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n";
const CLASS_JS: &str = "export class Shape {\n  area() {\n    return 1;\n  }\n}\n";
const INTERFACE_TS: &str = "export interface Shape {\n  area(): number;\n}\n";
const BUILD_TS: &str = "import { Kid } from './kid';\n\nexport function build(): Kid {\n  return new Kid();\n}\n";
const BUILD_JS: &str = "import { Kid } from './kid';\n\nexport function build() {\n  return new Kid();\n}\n";
/// The users of `Kid` at distance two, in `build.ts` or `build.js`.
const BUILD_TS_ROW: &str = "Resolved @2 src/build.ts#build — Usage Kid@3:26, Call Kid@4:14";
const BUILD_JS_ROW: &str = "Resolved @2 src/build.js#build — Call Kid@4:14";

fn depth_two(repo: &Repo) -> BlastRadiusReport {
    tree_hugger::blast_radius(request(repo.path(), 2)).unwrap()
}

/// An ECMAScript package with the base in `src/api.{ext}`, `kid` written
/// as given, and `build` constructing `Kid`; the base's class is edited.
fn ecma(ext: &str, kid: &str, extra: &[(&str, &str)]) -> Repo {
    let (api, build) = if ext == "ts" { (CLASS_TS, BUILD_TS) } else { (CLASS_JS, BUILD_JS) };
    let api_path = format!("src/api.{ext}");
    let kid_path = format!("src/kid.{ext}");
    let build_path = format!("src/build.{ext}");
    let mut files = vec![PACKAGE, (api_path.as_str(), api), (kid_path.as_str(), kid), (build_path.as_str(), build)];
    files.extend_from_slice(extra);
    let repo = Repo::committed(&files);
    repo.edit(&api_path, "export class Shape {", "/** A shape. */\nexport class Shape {");
    repo
}

/// A TypeScript package whose `src/api.ts` declares the interface `Shape`,
/// implemented by `Kid` in `kid`.
fn implementing(kid: &str) -> Repo {
    Repo::committed(&[PACKAGE, ("src/api.ts", INTERFACE_TS), ("src/kid.ts", kid), ("src/build.ts", BUILD_TS)])
}

fn edit_interface(repo: &Repo) {
    repo.edit("src/api.ts", "export interface Shape {", "/** A shape. */\nexport interface Shape {");
}

const ALIASED_IMPLEMENTS: &str =
    "import { Shape as GeoShape } from './api';\n\nexport class Kid implements GeoShape {\n  area(): number {\n    return 1;\n  }\n}\n";

#[test]
fn ts_aliased_extends_keeps_its_relation_and_reaches_users_at_depth_two() {
    let repo = ecma("ts", "import { Shape as GeoShape } from './api';\n\nexport class Kid extends GeoShape {}\n", &[]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends GeoShape@3:26", BUILD_TS_ROW]);
}

#[test]
fn js_aliased_extends_keeps_its_relation_and_reaches_users_at_depth_two() {
    let repo = ecma("js", "import { Shape as GeoShape } from './api';\n\nexport class Kid extends GeoShape {}\n", &[]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.js#Kid — Extends GeoShape@3:26", BUILD_JS_ROW]);
}

#[test]
fn ts_barrel_alias_imported_under_a_second_alias_keeps_its_relation() {
    let repo = ecma("ts", "import { Figure as GeoShape } from './index';\n\nexport class Kid extends GeoShape {}\n", &[(
        "src/index.ts",
        "export { Shape as Figure } from './api';\n",
    )]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends GeoShape@3:26", BUILD_TS_ROW]);
}

#[test]
fn js_barrel_alias_imported_under_a_second_alias_keeps_its_relation() {
    let repo = ecma("js", "import { Figure as GeoShape } from './index';\n\nexport class Kid extends GeoShape {}\n", &[(
        "src/index.js",
        "export { Shape as Figure } from './api';\n",
    )]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.js#Kid — Extends GeoShape@3:26", BUILD_JS_ROW]);
}

#[test]
fn ts_aliased_implements_is_the_same_cold_warm_and_without_cache() {
    let repo = implementing(ALIASED_IMPLEMENTS);
    edit_interface(&repo);
    let expected = ["Resolved src/kid.ts#Kid — Implements GeoShape@3:29", BUILD_TS_ROW];
    assert_eq!(dependents(&depth_two(&repo), "Shape"), expected, "no cache");
    let db = tempfile::TempDir::new().unwrap();
    let cache = SymbolCache::open(db.path().join("cache.db"));
    for pass in ["cold", "warm"] {
        let mut cached = request(repo.path(), 2);
        cached.cache = CachePolicy::Use(&cache);
        assert_eq!(dependents(&tree_hugger::blast_radius(cached).unwrap(), "Shape"), expected, "{pass}");
    }
}

#[test]
fn ts_removed_aliased_interface_is_a_dangling_implements_owned_by_its_class() {
    let repo = implementing(ALIASED_IMPLEMENTS);
    repo.write("src/api.ts", "export const unrelated = 1;\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved dangling src/kid.ts#Kid — Implements GeoShape@3:29"]);
}

#[test]
fn js_namespace_qualified_extends_is_its_proven_member() {
    let repo = ecma("js", "import * as Geo from './api';\n\nexport class Kid extends Geo.Shape {}\n", &[]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.js#Kid — Extends Geo.Shape@3:30", BUILD_JS_ROW]);
}

#[test]
fn ts_namespace_qualified_extends_and_implements_are_their_proven_member() {
    let repo = ecma("ts", "import * as Geo from './api';\n\nexport class Kid extends Geo.Shape {}\n", &[]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends Geo.Shape@3:30", BUILD_TS_ROW]);

    let repo = implementing(
        "import * as Geo from './api';\n\nexport class Kid implements Geo.Shape {\n  area(): number {\n    return 1;\n  }\n}\n",
    );
    edit_interface(&repo);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Implements Geo.Shape@3:33", BUILD_TS_ROW]);
}

/// A receiver that is no namespace import, and a longer path, keep the
/// clause as name-only evidence with its limit.
#[test]
fn ts_unproven_qualified_clause_keeps_its_evidence_and_limit() {
    let repo = implementing(
        "declare const Geo: any;\n\nexport class Kid implements Geo.Shape {\n  area(): number {\n    return 1;\n  }\n}\n\nexport class Deep implements Geo.inner.Shape {\n  area(): number {\n    return 1;\n  }\n}\n",
    );
    edit_interface(&repo);
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "NameOnly src/kid.ts#Kid — Implements Geo.Shape@3:33 (unmodeled_scope_rule)",
        "NameOnly src/kid.ts#Deep — Implements Geo.inner.Shape@9:40 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn scala_aliased_mixin_keeps_its_relation_and_reaches_users_at_depth_two() {
    let repo = Repo::committed(&[
        ("geo/Geo.scala", "package demo.geo\n\ntrait Shape {\n  def area(): Int = 1\n}\n"),
        ("app/Kid.scala", "package demo.app\n\nimport demo.geo.{Shape => GeoShape}\n\ntrait Root\n\nclass Kid extends Root with GeoShape\n"),
        ("app/Build.scala", "package demo.app\n\nobject Build {\n  def build(): Kid = new Kid()\n}\n"),
    ]);
    repo.edit("geo/Geo.scala", "trait Shape {", "/** A shape. */\ntrait Shape {");
    assert_eq!(dependents(&depth_two(&repo), "demo.geo.Shape"), [
        "Resolved app/Kid.scala#[1:8] — Usage Shape@3:18",
        "Resolved app/Kid.scala#demo.app.Kid — Implements GeoShape@7:29",
        "Resolved @2 app/Build.scala#demo.app.Build.build — Usage Kid@4:16, Call Kid@4:26",
    ]);
}

#[test]
fn swift_conformance_to_a_protocol_of_another_file_keeps_its_relation() {
    let repo = Repo::committed(&[
        (
            "Package.swift",
            "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [.target(name: \"Geo\")]\n)\n",
        ),
        ("Sources/Geo/Shape.swift", "public protocol Shape {\n    func area() -> Int\n}\n"),
        ("Sources/Geo/Kid.swift", "public struct Kid: Shape {\n    public func area() -> Int { return 1 }\n}\n"),
        ("Sources/Geo/Build.swift", "public func build() -> Kid {\n    return Kid()\n}\n"),
    ]);
    repo.edit("Sources/Geo/Shape.swift", "public protocol Shape {", "/// A shape.\npublic protocol Shape {");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved Sources/Geo/Kid.swift#Kid — Implements Shape@1:20",
        "Resolved @2 Sources/Geo/Build.swift#build — Usage Kid@1:24, Call Kid@2:12",
    ]);
}

#[test]
fn ts_and_js_direct_extends_reach_users_at_depth_two() {
    let repo = ecma("ts", "import { Shape } from './api';\n\nexport class Kid extends Shape {}\n", &[]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends Shape@3:26", BUILD_TS_ROW]);
    let repo = ecma("js", "import { Shape } from './api';\n\nexport class Kid extends Shape {}\n", &[]);
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.js#Kid — Extends Shape@3:26", BUILD_JS_ROW]);
}

#[test]
fn python_aliased_base_keeps_its_relation() {
    let repo = Repo::committed(&[
        ("pyproject.toml", "[project]\nname = \"demo\"\n"),
        ("pkg/__init__.py", ""),
        ("pkg/api.py", "class Shape:\n    pass\n"),
        ("pkg/kid.py", "from .api import Shape as GeoShape\n\nclass Kid(GeoShape):\n    pass\n"),
        ("pkg/build.py", "from .kid import Kid\n\ndef build():\n    return Kid()\n"),
    ]);
    repo.edit("pkg/api.py", "class Shape:", "class Shape(object):");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved pkg/kid.py#[1:5] — Usage Shape@1:18",
        "Resolved pkg/kid.py#Kid — Extends GeoShape@3:11",
        "Resolved @2 pkg/build.py#build — Call Kid@4:12",
    ]);
}

#[test]
fn php_aliased_base_keeps_its_relation() {
    let repo = Repo::committed(&[
        ("composer.json", "{\"name\": \"demo/app\"}\n"),
        ("src/Geo/Shape.php", "<?php\nnamespace App\\Geo;\n\nclass Shape\n{\n}\n"),
        ("src/App/Kid.php", "<?php\nnamespace App\\App;\n\nuse App\\Geo\\Shape as GeoShape;\n\nclass Kid extends GeoShape\n{\n}\n"),
    ]);
    repo.edit("src/Geo/Shape.php", "class Shape\n", "final class Shape\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/App/Kid.php#[1:9] — Usage App\\Geo\\Shape@4:13",
        "Resolved src/App/Kid.php#App\\App\\Kid — Extends GeoShape@6:19",
    ]);
}

#[test]
fn csharp_aliased_interface_and_struct_bases_keep_their_relation_and_a_first_base_stays_unclassified() {
    let repo = Repo::committed(&[
        ("src/Geo/Shape.cs", "namespace Geo {\n    public interface IShape {\n        int Area();\n    }\n}\n"),
        (
            "src/App/Kid.cs",
            "using GeoShape = Geo.IShape;\n\nnamespace App {\n    public class Kid : object, GeoShape {\n        public int Area() { return 1; }\n    }\n\n    public struct Dot : GeoShape {\n        public int Area() { return 0; }\n    }\n\n    public class Solo : GeoShape {\n        public int Area() { return 2; }\n    }\n}\n",
        ),
    ]);
    repo.edit("src/Geo/Shape.cs", "public interface IShape {", "public interface IShape : System.IDisposable {");
    assert_eq!(dependents(&run(repo.path()), "IShape"), [
        "Resolved src/App/Kid.cs#[1:16] — Usage Geo.IShape@1:22",
        "Resolved src/App/Kid.cs#App.Kid — Implements GeoShape@4:32",
        "Resolved src/App/Kid.cs#App.Dot — Implements GeoShape@8:25",
        // An unclassified first base stays a usage (its record lists it in
        // `unclassified_bases`), owned by the class whose header writes it.
        "Resolved src/App/Kid.cs#App.Solo — Usage GeoShape@12:25",
    ]);
}

#[test]
fn java_direct_base_keeps_its_relation() {
    let repo = Repo::committed(&[
        ("pom.xml", "<project><artifactId>demo</artifactId></project>\n"),
        ("src/geo/api/Shape.java", "package geo.api;\n\npublic class Shape {\n}\n"),
        ("src/geo/app/Kid.java", "package geo.app;\n\nimport geo.api.Shape;\n\npublic class Kid extends Shape {\n}\n"),
    ]);
    repo.edit("src/geo/api/Shape.java", "public class Shape {", "public abstract class Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/geo/app/Kid.java#geo.app.Kid — Extends Shape@5:26",
    ]);
}

#[test]
fn cpp_qualified_base_keeps_its_relation() {
    let repo = Repo::committed(&[
        ("geo.hpp", "namespace geo {\nclass Shape {\npublic:\n    int w;\n};\n}\n"),
        ("kid.cpp", "#include \"geo.hpp\"\nclass Kid : public geo::Shape {};\n"),
    ]);
    repo.edit("geo.hpp", "class Shape {", "class alignas(8) Shape {");
    assert_eq!(dependents(&run(repo.path()), "geo::Shape"), ["Resolved kid.cpp#Kid — Extends geo::Shape@2:25"]);
}

#[test]
fn rust_written_supertrait_keeps_its_relation() {
    let repo = Repo::committed(&[
        ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("src/lib.rs", "pub mod api;\npub mod kid;\n"),
        ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u8;\n}\n"),
        ("src/kid.rs", "use crate::api::Shape as GeoShape;\n\npub trait Kid: GeoShape {}\n"),
    ]);
    repo.edit("src/api.rs", "pub trait Shape {", "pub trait Shape: Clone {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/kid.rs#Kid — Extends GeoShape@3:16",
    ]);
}

#[test]
fn go_embedded_interface_of_another_package_keeps_its_relation() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("geo/shape.go", "package geo\n\ntype Shape interface{ Area() int }\n"),
        ("app/kid.go", "package app\n\nimport geo \"example.com/demo/geo\"\n\ntype Kid interface {\n\tgeo.Shape\n}\n"),
        ("app/build.go", "package app\n\nfunc Build(k Kid) Kid { return k }\n"),
    ]);
    repo.edit("geo/shape.go", "type Shape interface{ Area() int }", "type Shape interface{ Area() int; Size() int }");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved app/kid.go#app.Kid — Extends geo.Shape@6:6",
        "Resolved @2 app/build.go#app.Build — Usage Kid@3:14, Usage Kid@3:19",
    ]);
}

const RUST_MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");

/// A Rust package whose `src/child.rs` implements the trait `Shape` of
/// `src/api.rs` for `Kid` in an `impl` block apart from `pub struct Kid;`,
/// naming the trait as `trait_name` after `import`; `build` returns `Kid`.
fn rust_detached_impl(import: &str, trait_name: &str) -> Repo {
    let child = format!("{import}\n\npub struct Kid;\n\nimpl {trait_name} for Kid {{\n    fn area(&self) -> u32 {{\n        1\n    }}\n}}\n");
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod build;\npub mod child;\n"),
        ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u32;\n}\n"),
        ("src/child.rs", child.as_str()),
        ("src/build.rs", "use crate::child::Kid;\n\npub fn build() -> Kid {\n    Kid\n}\n"),
    ]);
    repo.edit("src/api.rs", "pub trait Shape {", "/// A shape.\npub trait Shape {");
    repo
}

/// `Kid`'s implementation of `Shape` at depth one: the trait written in
/// the impl header.
const KID_IMPLEMENTS: &str = "Resolved src/child.rs#Kid — Implements Shape@5:6";

#[test]
fn rust_detached_impl_is_one_implements_at_the_written_trait_owned_by_its_self_type() {
    let repo = rust_detached_impl("use crate::api::Shape;", "Shape");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [KID_IMPLEMENTS]);
    let repo = rust_detached_impl("use crate::api::Shape as GeoShape;", "GeoShape");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/child.rs#Kid — Implements GeoShape@5:6"]);
}

#[test]
fn rust_impl_members_trait_is_the_same_one_site_and_stays_on_the_member_record() {
    let repo = rust_detached_impl("use crate::api::Shape;", "Shape");
    // Every dependent with every evidence site: no row for `Kid::area`.
    assert_eq!(dependents(&run(repo.path()), "Shape"), [KID_IMPLEMENTS]);
    // The member-level metadata is unchanged.
    let records = tree_hugger::TreeFile::new(repo.path().join("src/child.rs")).unwrap().symbol_records().unwrap();
    let area = records.iter().find(|record| record.identity.name == "area").expect("area");
    assert_eq!(area.relations.implements.iter().map(|target| target.name.as_str()).collect::<Vec<_>>(), ["Shape"]);

    // The type owns the clause even when its member is declared first.
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod child;\n"),
        ("src/api.rs", "pub trait Shape {\n    fn area(&self) -> u32;\n}\n"),
        ("src/child.rs", "use crate::api::Shape;\n\nimpl Shape for Kid {\n    fn area(&self) -> u32 {\n        1\n    }\n}\n\npub struct Kid;\n"),
    ]);
    repo.edit("src/api.rs", "pub trait Shape {", "/// A shape.\npub trait Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/child.rs#Kid — Implements Shape@3:6"]);
}

#[test]
fn rust_detached_impl_reaches_users_of_its_self_type_at_depth_two_from_the_real_site() {
    let repo = rust_detached_impl("use crate::api::Shape;", "Shape");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        KID_IMPLEMENTS,
        "Resolved @2 src/build.rs#build — Usage Kid@3:19, Usage Kid@4:5",
        // The impl header writes `Kid` too; outside any declaration.
        "Resolved @2 src/child.rs#[1:10] — Usage Kid@5:16",
    ]);
}

#[test]
fn rust_impl_of_a_trait_written_in_the_types_own_header_is_placed_at_the_impl() {
    // `Shape` in the tuple struct's header is a field type, not the clause:
    // a usage owned by `Held`.
    let repo = rust_detached_impl("use crate::api::Shape;\n\npub struct Held(pub Box<dyn Shape>);", "Shape");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape"), [
        "Resolved src/child.rs#Held — Usage Shape@3:29",
        "Resolved src/child.rs#Kid — Implements Shape@7:6",
    ]);
}

#[test]
fn rust_generic_type_with_two_impls_of_one_trait_is_one_site_per_impl() {
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod child;\n"),
        ("src/api.rs", "pub trait Shape {}\n"),
        ("src/child.rs", "use crate::api::Shape;\n\npub struct Kid<T>(T);\n\nimpl Shape for Kid<u8> {}\n\nimpl Shape for Kid<u16> {}\n"),
    ]);
    repo.edit("src/api.rs", "pub trait Shape {}", "/// A shape.\npub trait Shape {}");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/child.rs#Kid — Implements Shape@5:6, Implements Shape@7:6"]);
}

#[test]
fn swift_detached_extension_is_one_implements_at_the_extension_owned_by_its_type() {
    let repo = Repo::committed(&[
        (
            "Package.swift",
            "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [.target(name: \"Geo\")]\n)\n",
        ),
        ("Sources/Geo/Shape.swift", "public protocol Shape {\n    func area() -> Int\n}\n"),
        ("Sources/Geo/Kid.swift", "public struct Kid {}\n\nextension Kid: Shape {\n    public func area() -> Int { return 1 }\n}\n"),
    ]);
    repo.edit("Sources/Geo/Shape.swift", "public protocol Shape {", "/// A shape.\npublic protocol Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved Sources/Geo/Kid.swift#Kid — Implements Shape@3:16"]);
}
