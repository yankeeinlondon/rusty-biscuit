//! Where a written base clause's evidence lands, through `blast_radius`:
//! the relation is anchored at the terminal name token of the clause it
//! was written in (`Shape` in `Geo.Shape<T>`), and identified by that
//! token, never by the first same-spelled token of the header. A generic
//! constraint or default that also names the type stays ordinary `usage`
//! evidence, a qualifier spelled like the type is not the relation, and a
//! relation and the occurrence at its token are one site.

use tree_hugger::BlastRadiusReport;

use crate::resolution_support::*;

const PACKAGE: (&str, &str) = ("package.json", "{\"name\": \"calc\"}\n");
const CLASS_TS: &str = "export class Shape {\n  area(): number {\n    return 1;\n  }\n}\n";
const GENERIC_CLASS_TS: &str = "export class Shape<T> {\n  area(): number {\n    return 1;\n  }\n}\n";
const CLASS_JS: &str = "export class Shape {\n  area() {\n    return 1;\n  }\n}\n";
const INTERFACE_TS: &str = "export interface Shape {\n  area(): number;\n}\n";
const BUILD_TS: &str = "import { Kid } from './kid';\n\nexport function build(): Kid {\n  return new Kid();\n}\n";
const BUILD_TS_ROW: &str = "Resolved @2 src/build.ts#build — Usage Kid@3:26, Call Kid@4:14";
const RUST_MANIFEST: (&str, &str) = ("Cargo.toml", "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
const SWIFT_MANIFEST: (&str, &str) = (
    "Package.swift",
    "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [.target(name: \"Geo\")]\n)\n",
);

fn depth_two(repo: &Repo) -> BlastRadiusReport {
    tree_hugger::blast_radius(request(repo.path(), 2)).unwrap()
}

/// A TypeScript or JavaScript package: `api` in `src/api.{ext}` (edited
/// at its first line), `kid` in `src/kid.{ext}`, and for TypeScript a
/// `build` constructing `Kid`.
fn ecma(ext: &str, api: &str, kid: &str) -> Repo {
    let api_path = format!("src/api.{ext}");
    let kid_path = format!("src/kid.{ext}");
    let mut files = vec![PACKAGE, (api_path.as_str(), api), (kid_path.as_str(), kid)];
    if ext == "ts" {
        files.push(("src/build.ts", BUILD_TS));
    }
    let repo = Repo::committed(&files);
    repo.edit(&api_path, "export ", "/** A shape. */\nexport ");
    repo
}

// R4-F2.1: a generic constraint that names the base is a usage; the
// relation is at the declared base.

#[test]
fn ts_constraint_naming_the_base_is_a_usage_and_the_extends_is_at_the_base() {
    let repo = ecma("ts", CLASS_TS, "import { Shape } from './api';\n\nexport class Kid<T extends Shape> extends Shape {}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/kid.ts#Kid — Usage Shape@3:28, Extends Shape@3:43",
        BUILD_TS_ROW,
    ]);
}

#[test]
fn ts_constraint_naming_the_interface_is_a_usage_and_the_implements_is_at_the_base() {
    let repo = ecma(
        "ts",
        INTERFACE_TS,
        "import { Shape } from './api';\n\nexport class Kid<T extends Shape> implements Shape {\n  area(): number {\n    return 1;\n  }\n}\n",
    );
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/kid.ts#Kid — Usage Shape@3:28, Implements Shape@3:46",
        BUILD_TS_ROW,
    ]);
}

#[test]
fn java_constraint_naming_the_base_is_a_usage_and_the_extends_is_at_the_base() {
    let repo = Repo::committed(&[
        ("pom.xml", "<project><artifactId>demo</artifactId></project>\n"),
        ("src/geo/api/Shape.java", "package geo.api;\n\npublic class Shape {\n}\n"),
        ("src/geo/app/Kid.java", "package geo.app;\n\nimport geo.api.Shape;\n\npublic class Kid<T extends Shape> extends Shape {\n}\n"),
    ]);
    repo.edit("src/geo/api/Shape.java", "public class Shape {", "public abstract class Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved src/geo/app/Kid.java#geo.app.Kid — Usage Shape@5:28, Extends Shape@5:43",
    ]);
}

#[test]
fn scala_upper_bound_naming_the_base_is_a_usage_and_the_extends_is_at_the_base() {
    let repo = Repo::committed(&[
        ("geo/Geo.scala", "package demo.geo\n\ntrait Shape {\n  def area(): Int = 1\n}\n"),
        ("app/Kid.scala", "package demo.app\n\nimport demo.geo.Shape\n\ntrait Kid[T <: Shape] extends Shape\n"),
    ]);
    repo.edit("geo/Geo.scala", "trait Shape {", "/** A shape. */\ntrait Shape {");
    assert_eq!(dependents(&run(repo.path()), "demo.geo.Shape"), [
        "Resolved app/Kid.scala#demo.app.Kid — Usage Shape@5:16, Extends Shape@5:31",
    ]);
}

/// A Rust package whose `src/kid.rs` is `kid`; `src/api.rs` declares
/// `api` and is edited at its first line.
fn rust(api: &str, kid: &str) -> Repo {
    let repo = Repo::committed(&[
        RUST_MANIFEST,
        ("src/lib.rs", "pub mod api;\npub mod build;\npub mod kid;\n"),
        ("src/api.rs", api),
        ("src/kid.rs", kid),
        ("src/build.rs", "use crate::kid::Kid;\n\npub fn build() -> Kid {\n    Kid\n}\n"),
    ]);
    repo.edit("src/api.rs", "pub trait", "/// A shape.\npub trait");
    repo
}

#[test]
fn rust_bound_naming_the_supertrait_is_a_usage_and_the_extends_is_at_the_supertrait() {
    let repo = rust("pub trait Shape {}\n", "use crate::api::Shape;\n\npub trait Kid<T: Shape>: Shape {}\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/kid.rs#Kid — Usage Shape@3:18, Extends Shape@3:26"]);
}

// R4-F2.2: one relation at each heritage clause.

#[test]
fn ts_extends_and_implements_of_one_class_are_one_relation_each() {
    let repo = ecma("ts", CLASS_TS, "import { Shape } from './api';\n\nexport class Kid extends Shape implements Shape {\n  area(): number {\n    return 1;\n  }\n}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/kid.ts#Kid — Extends Shape@3:26, Implements Shape@3:43",
        BUILD_TS_ROW,
    ]);
}

// R4-F2.3: an instantiated base is bound by the identifier it instantiates.

#[test]
fn ts_instantiated_base_is_bound_by_its_identifier() {
    let repo = ecma("ts", GENERIC_CLASS_TS, "import { Shape } from './api';\n\nexport class Kid extends Shape<string> {}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends Shape<string>@3:26", BUILD_TS_ROW]);
}

#[test]
fn ts_instantiated_namespace_member_base_is_bound_by_its_member() {
    let repo = ecma("ts", GENERIC_CLASS_TS, "import * as Geo from './api';\n\nexport class Kid<T> extends Geo.Shape<T> {}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends Geo.Shape<T>@3:33", BUILD_TS_ROW]);
}

#[test]
fn python_subscripted_base_is_bound_by_its_identifier() {
    let repo = Repo::committed(&[
        ("pyproject.toml", "[project]\nname = \"demo\"\n"),
        ("pkg/__init__.py", ""),
        ("pkg/api.py", "from typing import Generic, TypeVar\n\nT = TypeVar(\"T\")\n\nclass Shape(Generic[T]):\n    pass\n"),
        ("pkg/kid.py", "from .api import Shape\n\nclass Kid(Shape[int]):\n    pass\n"),
        ("pkg/build.py", "from .kid import Kid\n\ndef build():\n    return Kid()\n"),
    ]);
    repo.edit("pkg/api.py", "    pass", "    \"\"\"A shape.\"\"\"");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved pkg/kid.py#Kid — Extends Shape[int]@3:11",
        "Resolved @2 pkg/build.py#build — Call Kid@4:12",
    ]);
}

#[test]
fn go_instantiated_embed_is_bound_by_its_identifier() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("shape/shape.go", "package shape\n\ntype Shape[T any] interface{ Area() T }\n"),
        ("app/kid.go", "package app\n\nimport \"example.com/demo/shape\"\n\ntype Kid interface {\n\tshape.Shape[int]\n}\n"),
        ("app/build.go", "package app\n\nfunc Build(k Kid) Kid { return k }\n"),
    ]);
    repo.edit("shape/shape.go", "Area() T }", "Area() T; Size() int }");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved app/kid.go#app.Kid — Extends shape.Shape[int]@6:8",
        "Resolved @2 app/build.go#app.Build — Usage Kid@3:14, Usage Kid@3:19",
    ]);
}

#[test]
fn rust_supertrait_with_an_associated_type_binding_is_bound_by_its_identifier() {
    let repo = rust("pub trait Shape {\n    type Item;\n}\n", "use crate::api::Shape;\n\npub trait Kid: Shape<Item = u8> {}\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/kid.rs#Kid — Extends Shape<Item = u8>@3:16"]);
}

#[test]
fn rust_impl_of_an_instantiated_trait_keeps_its_self_type_owner_and_reaches_its_users() {
    let repo = rust(
        "pub trait Shape<T> {\n    fn area(&self) -> T;\n}\n",
        "use crate::api::Shape;\n\npub struct Kid;\n\nimpl Shape<u8> for Kid {\n    fn area(&self) -> u8 {\n        1\n    }\n}\n",
    );
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/kid.rs#Kid — Implements Shape<u8>@5:6",
        "Resolved @2 src/build.rs#build — Usage Kid@3:19, Usage Kid@4:5",
        "Resolved @2 src/kid.rs#[1:10] — Usage Kid@5:20",
    ]);
}

// R4-F2.4: a qualifier spelled like its target is not the relation.

#[test]
fn ts_namespace_spelled_like_its_member_puts_the_extends_at_the_member() {
    let repo = ecma("ts", CLASS_TS, "import * as Shape from './api';\n\nexport class Kid extends Shape.Shape {}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved src/kid.ts#Kid — Extends Shape.Shape@3:32", BUILD_TS_ROW]);
}

#[test]
fn js_namespace_spelled_like_its_member_puts_the_extends_at_the_member() {
    let repo = ecma("js", CLASS_JS, "import * as Shape from './api';\n\nexport class Kid extends Shape.Shape {}\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/kid.js#Kid — Extends Shape.Shape@3:32"]);
}

#[test]
fn java_package_spelled_like_its_class_puts_the_extends_at_the_class() {
    let repo = Repo::committed(&[
        ("pom.xml", "<project><artifactId>demo</artifactId></project>\n"),
        ("src/Shape/Shape.java", "package Shape;\n\npublic class Shape {\n}\n"),
        ("src/app/Kid.java", "package app;\n\npublic class Kid extends Shape.Shape {\n}\n"),
    ]);
    repo.edit("src/Shape/Shape.java", "public class Shape {", "public abstract class Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/app/Kid.java#app.Kid — Extends Shape.Shape@3:32"]);
}

#[test]
fn csharp_namespace_spelled_like_its_interface_puts_the_implements_at_the_interface() {
    let repo = Repo::committed(&[
        ("src/Shape/Shape.cs", "namespace Shape {\n    public interface Shape {\n        int Area();\n    }\n}\n"),
        ("src/App/Kid.cs", "namespace App {\n    public struct Kid : Shape.Shape {\n        public int Area() { return 1; }\n    }\n}\n"),
    ]);
    repo.edit("src/Shape/Shape.cs", "public interface Shape {", "public interface Shape : System.IDisposable {");
    assert_eq!(dependents(&run(repo.path()), "Shape.Shape"), ["Resolved src/App/Kid.cs#App.Kid — Implements Shape.Shape@2:31"]);
}

#[test]
fn cpp_namespace_spelled_like_its_class_puts_the_extends_at_the_class() {
    let repo = Repo::committed(&[
        ("geo.hpp", "namespace Shape {\nclass Shape {\npublic:\n    int w;\n};\n}\n"),
        ("kid.cpp", "#include \"geo.hpp\"\nclass Kid : public Shape::Shape {};\n"),
    ]);
    repo.edit("geo.hpp", "class Shape {", "class alignas(8) Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape::Shape"), ["Resolved kid.cpp#Kid — Extends Shape::Shape@2:27"]);
}

#[test]
fn python_module_spelled_like_its_class_puts_the_extends_at_the_class() {
    let repo = Repo::committed(&[
        ("pyproject.toml", "[project]\nname = \"demo\"\n"),
        ("pkg/__init__.py", ""),
        ("pkg/Shape.py", "class Shape:\n    pass\n"),
        ("pkg/kid.py", "from . import Shape\n\nclass Kid(Shape.Shape):\n    pass\n"),
    ]);
    repo.edit("pkg/Shape.py", "class Shape:", "class Shape(object):");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved pkg/kid.py#Kid — Extends Shape.Shape@3:17"]);
}

#[test]
fn php_namespace_spelled_like_its_class_puts_the_extends_at_the_class() {
    let repo = Repo::committed(&[
        ("composer.json", "{\"name\": \"demo/app\"}\n"),
        ("src/Shape/Shape.php", "<?php\nnamespace Shape;\n\nclass Shape\n{\n}\n"),
        ("src/App/Kid.php", "<?php\nnamespace App;\n\nclass Kid extends \\Shape\\Shape\n{\n}\n"),
    ]);
    repo.edit("src/Shape/Shape.php", "class Shape\n", "final class Shape\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/App/Kid.php#App\\Kid — Extends \\Shape\\Shape@4:26"]);
}

#[test]
fn rust_module_alias_spelled_like_its_trait_puts_the_extends_at_the_trait() {
    let repo = rust("pub trait Shape {}\n", "use crate::api as Shape;\n\npub trait Kid: Shape::Shape {}\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/kid.rs#Kid — Extends Shape::Shape@3:23"]);
}

// R4-F2.5: the written receiver and member of a clause, whatever lies
// between them.

#[test]
fn ts_commented_namespace_clauses_keep_their_relations() {
    let repo = ecma("ts", CLASS_TS, "import * as Geo from './api';\n\nexport class Kid extends Geo /* docs */ . Shape {}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/kid.ts#Kid — Extends Geo /* docs */ . Shape@3:43",
        BUILD_TS_ROW,
    ]);
    let repo = ecma(
        "ts",
        INTERFACE_TS,
        "import * as Geo from './api';\n\nexport class Kid implements Geo /* docs */ . Shape {\n  area(): number {\n    return 1;\n  }\n}\n",
    );
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved src/kid.ts#Kid — Implements Geo /* docs */ . Shape@3:46",
        BUILD_TS_ROW,
    ]);
}

#[test]
fn js_commented_namespace_extends_keeps_its_relation() {
    let repo = ecma("js", CLASS_JS, "import * as Geo from './api';\n\nexport class Kid extends Geo /* docs */ . Shape {}\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["Resolved src/kid.js#Kid — Extends Geo /* docs */ . Shape@3:43"]);
}

#[test]
fn go_package_alias_spelled_like_its_interface_keeps_the_embed() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\ngo 1.22\n"),
        ("shape/shape.go", "package shape\n\ntype Shape interface{ Area() int }\n"),
        ("app/kid.go", "package app\n\nimport Shape \"example.com/demo/shape\"\n\ntype Kid interface {\n\tShape.Shape\n}\n"),
        ("app/build.go", "package app\n\nfunc Build(k Kid) Kid { return k }\n"),
    ]);
    repo.edit("shape/shape.go", "type Shape interface{ Area() int }", "type Shape interface{ Area() int; Size() int }");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved app/kid.go#app.Kid — Extends Shape.Shape@6:8",
        "Resolved @2 app/build.go#app.Build — Usage Kid@3:14, Usage Kid@3:19",
    ]);
}

// R4-F2.6: a qualified Swift conformance is one site at its terminal name.

fn swift(kid: &str) -> Repo {
    let repo = Repo::committed(&[
        SWIFT_MANIFEST,
        ("Sources/Geo/Shape.swift", "public protocol Shape {\n    func area() -> Int\n}\n"),
        ("Sources/Geo/Kid.swift", kid),
        ("Sources/Geo/Build.swift", "public func build() -> Kid {\n    return Kid()\n}\n"),
    ]);
    repo.edit("Sources/Geo/Shape.swift", "public protocol Shape {", "/// A shape.\npublic protocol Shape {");
    repo
}

const SWIFT_BUILD_ROW: &str = "Resolved @2 Sources/Geo/Build.swift#build — Usage Kid@1:24, Call Kid@2:12";

#[test]
fn swift_module_qualified_conformance_is_one_site_at_its_terminal_name() {
    let repo = swift("public struct Kid: Geo.Shape {\n    public func area() -> Int { return 1 }\n}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved Sources/Geo/Kid.swift#Kid — Implements Geo.Shape@1:24", SWIFT_BUILD_ROW]);
}

#[test]
fn swift_plain_and_constrained_conformances_keep_their_sites() {
    let repo = swift("public struct Kid: Shape {\n    public func area() -> Int { return 1 }\n}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), ["Resolved Sources/Geo/Kid.swift#Kid — Implements Shape@1:20", SWIFT_BUILD_ROW]);
    let repo = swift("public struct Kid<T: Shape>: Shape {\n    public func area() -> Int { return 1 }\n}\n");
    assert_eq!(dependents(&depth_two(&repo), "Shape"), [
        "Resolved Sources/Geo/Kid.swift#Kid — Usage Shape@1:22, Implements Shape@1:30",
        SWIFT_BUILD_ROW,
    ]);
}

// R4-F2.7: an unsupported C++ template base keeps its limit as a relation;
// a template default stays a usage.

#[test]
fn cpp_template_base_is_a_limited_relation() {
    let repo = Repo::committed(&[
        ("geo.hpp", "template <class T>\nclass Shape {\npublic:\n    T w;\n};\n"),
        ("kid.cpp", "#include \"geo.hpp\"\nclass Kid : public Shape<int> {};\n"),
    ]);
    repo.edit("geo.hpp", "class Shape {", "class alignas(8) Shape {");
    assert_eq!(dependents(&run(repo.path()), "Shape"), ["NameOnly kid.cpp#Kid — Extends Shape<int>@2:20 (unsupported_form)"]);
}

#[test]
fn cpp_template_default_naming_the_base_is_a_usage_and_the_extends_is_at_the_base() {
    let repo = Repo::committed(&[
        ("geo.hpp", "class Shape {\npublic:\n    int w;\n};\n"),
        ("kid.cpp", "#include \"geo.hpp\"\ntemplate <class T = Shape>\nclass Kid : public Shape {};\n"),
    ]);
    repo.edit("geo.hpp", "class Shape {", "class alignas(8) Shape {");
    // The default is written before the class's own declaration.
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved kid.cpp#[1:4] — Usage Shape@2:21",
        "Resolved kid.cpp#Kid — Extends Shape@3:20",
    ]);
}

// R4-F2.8: a removed base keeps the historical clause's site.

#[test]
fn ts_removed_base_with_a_constraint_is_dangling_at_its_clause() {
    let repo = ecma("ts", CLASS_TS, "import { Shape } from './api';\n\nexport class Kid<T extends Shape> extends Shape {}\n");
    repo.write("src/api.ts", "export const unrelated = 1;\n");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Resolved dangling src/kid.ts#Kid — Usage Shape@3:28, Extends Shape@3:43",
    ]);
}

// R4-F2.9: adapters without type relations extract no clause.

#[test]
fn languages_without_type_relations_extract_no_clause() {
    let dir = tempfile::TempDir::new().unwrap();
    for (name, source) in [
        ("kid.c", "struct Shape { int w; };\nstruct Kid { struct Shape base; };\n"),
        ("kid.pl", "package Kid;\nuse parent 'Shape';\nour @ISA = ('Shape');\n1;\n"),
        ("kid.lua", "local Shape = {}\nlocal Kid = setmetatable({}, { __index = Shape })\nreturn Kid\n"),
        ("kid.sh", "Shape() { :; }\nKid() { Shape; }\n"),
        ("kid.zsh", "Shape() { :; }\nKid() { Shape; }\n"),
    ] {
        let path = dir.path().join(name);
        std::fs::write(&path, source).unwrap();
        let records = tree_hugger::TreeFile::new(&path).unwrap().symbol_records().unwrap();
        for record in &records {
            let relations = &record.relations;
            assert!(
                relations.extends.is_empty() && relations.implements.is_empty() && relations.unclassified_bases.is_empty(),
                "{name}: {} has {relations:?}",
                record.identity.name
            );
        }
    }
}



#[test]
fn rust_supertrait_evidence_keeps_its_written_argument_when_locally_bound() {
    let repo = Repo::committed(&[RUST_MANIFEST, ("src/lib.rs",
        "pub trait Shape<T> {}\npub trait Kid: Shape<u8> {}\n")]);
    repo.edit("src/lib.rs", "pub trait Shape", "/// A shape.\npub trait Shape");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Established src/lib.rs#Kid — Extends Shape<u8>@3:16",
    ]);
}

#[test]
fn ts_same_file_base_evidence_keeps_its_written_argument() {
    let repo = Repo::committed(&[("package.json", "{\"name\":\"calc\"}"), ("a.ts",
        "export class Shape<T> {}\nexport class Kid extends Shape<number> {}\n")]);
    repo.edit("a.ts", "export class Shape", "/** A shape. */\nexport class Shape");
    assert_eq!(dependents(&run(repo.path()), "Shape"), [
        "Established a.ts#Kid — Extends Shape<number>@3:26",
    ]);
}
