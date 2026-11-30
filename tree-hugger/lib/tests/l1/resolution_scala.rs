//! Scala package resolution through `blast_radius`.

use crate::resolution_support::*;

const GEO: &str = "package demo.geo\n\nclass Point(val x: Int) {\n  val y: Int = 0\n  def norm(): Int = y\n  final def twice(): Int = 2\n}\n\nobject Point {\n  val origin: Point = new Point(0)\n  def make(): Point = origin\n}\n\ndef add(a: Int, b: Int): Int = a + b\n";

/// A source tree whose package `demo.geo` holds `geo/Geo.scala`, plus
/// `extra`.
fn tree(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![("geo/Geo.scala", GEO)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_add(repo: &Repo) {
    repo.edit("geo/Geo.scala", "= a + b", "= b + a");
}

#[test]
fn scala_same_package_call_is_resolved() {
    let repo = tree(&[("geo/More.scala", "package demo.geo\n\ndef twice(a: Int): Int = add(a, a)\n")]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved geo/More.scala#demo.geo.twice — Call add@3:26"]);
    assert_eq!(route(&report, "add", "geo/More.scala", "demo.geo.twice"), ["Module geo/Geo.scala:1"]);
}

#[test]
fn scala_named_renamed_and_qualified_uses_are_resolved() {
    let repo = tree(&[(
        "app/Use.scala",
        "package demo.app\n\nimport demo.geo.add\nimport demo.geo.{add => plus}\n\nobject Use {\n  def run(): Int = add(1, 2)\n  def renamed(): Int = plus(3, 4)\n  def qualified(): Int = demo.geo.add(5, 6)\n}\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "Resolved app/Use.scala#[1:11] — Usage add@4:18",
        "Resolved app/Use.scala#demo.app.Use.run — Call add@7:20",
        "Resolved app/Use.scala#demo.app.Use.renamed — Call plus@8:24",
        "Resolved app/Use.scala#demo.app.Use.qualified — Call demo.geo.add@9:35",
    ]);
    assert_eq!(route(&report, "add", "app/Use.scala", "demo.app.Use.run"), ["Import app/Use.scala:3"]);
    assert_eq!(route(&report, "add", "app/Use.scala", "demo.app.Use.renamed"), ["Import app/Use.scala:4"]);
}

#[test]
fn scala_wildcard_imports_resolve_only_when_unambiguous() {
    let repo = tree(&[
        ("app/Wild.scala", "package demo.app\n\nimport demo.geo._\n\nobject Wild {\n  def w(): Int = add(1, 2)\n}\n"),
        (
            "app/Mixed.scala",
            "package demo.app\n\nimport demo.geo.*\nimport scala.math._\n\nobject Mixed {\n  def m(): Int = add(1, 2)\n}\n",
        ),
        (
            "app/Hidden.scala",
            "package demo.app\n\nimport demo.geo.{add => _, _}\n\nobject Hidden {\n  def h(): Int = add(1, 2)\n}\n",
        ),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    // The hiding selector names `add`; the use it hides is excluded.
    assert_eq!(dependents(&report, "add"), [
        "Resolved app/Hidden.scala#[1:8] — Usage add@3:18",
        "Resolved app/Wild.scala#demo.app.Wild.w — Call add@6:18",
        "NameOnly app/Mixed.scala#demo.app.Mixed.m — Call add@7:18 (ambiguous_binding)",
    ]);
    assert_eq!(route(&report, "add", "app/Wild.scala", "demo.app.Wild.w"), ["Glob app/Wild.scala:3"]);
}

#[test]
fn scala_shadowing_excludes_uses() {
    let repo = tree(&[(
        "geo/Shadow.scala",
        "package demo.geo\n\nobject Shadow {\n  def param(add: Int): Int = add\n  def local(): Int = {\n    val add = 1\n    add\n  }\n  def kept(): Int = add(1, 2)\n}\n\nobject Member {\n  def add(a: Int, b: Int): Int = a\n  def inner(): Int = add(1, 2)\n}\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "demo.geo.add"), ["Resolved geo/Shadow.scala#demo.geo.Shadow.kept — Call add@9:21"]);
}

/// `geo/Api.scala` forwarding members of `Tools` through `Api`, plus
/// `extra`, used from `app/Use.scala`; every member's body is edited.
fn exports(extra: &str) -> Repo {
    let api = format!(
        "package demo.geo\n\nobject Tools {{\n  def helper(): Int = 1\n  def other(): Int = 2\n  def hidden(): Int = 3\n}}\n\nobject Api {{\n  export Tools.{{helper as h, hidden as _, *}}\n}}\n{extra}"
    );
    let repo = Repo::committed(&[
        ("geo/Geo.scala", GEO),
        ("geo/Api.scala", &api),
        (
            "app/Use.scala",
            "package demo.app\n\nimport demo.geo.{Api, Flat}\n\nobject Use {\n  def renamed(): Int = Api.h()\n  def wild(): Int = Api.other()\n  def excluded(): Int = Api.hidden()\n  def flat(): Int = Flat.other()\n}\n",
        ),
    ]);
    repo.edit("geo/Api.scala", "def helper(): Int = 1", "def helper(): Int = 10");
    repo.edit("geo/Api.scala", "def other(): Int = 2", "def other(): Int = 20");
    repo.edit("geo/Api.scala", "def hidden(): Int = 3", "def hidden(): Int = 30");
    repo
}

#[test]
fn scala_exports_forward_named_renamed_and_wildcard_members() {
    let report = run(exports("").path());
    // The export clause itself names `helper`.
    assert_eq!(dependents(&report, "helper"), [
        "Established geo/Api.scala#[1:12] — Usage helper@10:17",
        "Resolved app/Use.scala#demo.app.Use.renamed — Call Api.h@6:28",
    ]);
    assert_eq!(route(&report, "helper", "app/Use.scala", "demo.app.Use.renamed"), ["Import app/Use.scala:3"]);
    assert_eq!(dependents(&report, "other"), ["Resolved app/Use.scala#demo.app.Use.wild — Call Api.other@7:25"]);
    // The exclusion names `hidden`, so `Api.hidden()` reaches nothing.
    assert_eq!(dependents(&report, "hidden"), ["Established geo/Api.scala#[1:12] — Usage hidden@10:30"]);
    assert!(limited_files(&report).is_empty());
}

/// The grammar joins `export a.b, c.d` into one clause, which the
/// re-export report does not read. The model lacks that forwarding syntax,
/// and a Scala route does not name every source that decides it, so no
/// lookup of the family is proven beside it: neither a target nor an
/// absence.
#[test]
fn scala_an_unread_export_clause_withholds_every_proof() {
    let report = run(exports("\nobject Flat {\n  export Tools.helper, Tools.other\n}\n").path());
    // `Api.h` is spelled differently, so unproven it is no evidence at all.
    assert_eq!(dependents(&report, "helper"), [
        "NameOnly geo/Api.scala#[1:16] — Usage helper@10:17 (incomplete_sources), Usage helper@14:16 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "other"), [
        "NameOnly app/Use.scala#demo.app.Use.wild — Call Api.other@7:25 (incomplete_sources)",
        "NameOnly app/Use.scala#demo.app.Use.flat — Call Flat.other@9:26 (unsupported_form)",
        "NameOnly geo/Api.scala#[1:16] — Usage other@14:30 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "hidden"), [
        "NameOnly app/Use.scala#demo.app.Use.excluded — Call Api.hidden@8:29 (incomplete_sources)",
        "NameOnly geo/Api.scala#[1:16] — Usage hidden@10:30 (incomplete_sources)",
    ]);
    assert_eq!(limited_files(&report), ["geo/Api.scala"]);
}

#[test]
fn scala_members_from_written_types() {
    let repo = tree(&[(
        "app/Members.scala",
        "package demo.app\n\nimport demo.geo.Point\n\nobject Members {\n  def typed(p: Point): Int = p.y\n  def built(): Int = {\n    val q = new Point(1)\n    q.y\n  }\n  def annotated(): Int = {\n    val r: Point = Point.make()\n    r.norm() + r.twice()\n  }\n  def untyped(s: Any): Int = s.y\n  def stat(): Point = Point.origin\n}\n",
    )]);
    repo.edit("geo/Geo.scala", "val y: Int = 0", "val y: Int = 1");
    repo.edit("geo/Geo.scala", "def norm(): Int = y", "def norm(): Int = y + 0");
    repo.edit("geo/Geo.scala", "final def twice(): Int = 2", "final def twice(): Int = 3");
    repo.edit("geo/Geo.scala", "val origin: Point = new Point(0)", "val origin: Point = new Point(1)");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "y"), [
        "Established geo/Geo.scala#demo.geo.Point.norm — Usage y@5:21",
        "Resolved app/Members.scala#demo.app.Members.typed — Usage p.y@6:32",
        "Resolved app/Members.scala#demo.app.Members.built — Usage q.y@9:7",
        "NameOnly app/Members.scala#demo.app.Members.untyped — Usage s.y@15:32 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "norm"), [
        "NameOnly app/Members.scala#demo.app.Members.annotated — Call r.norm@13:7 (multiple_member_candidates)",
    ]);
    assert_eq!(dependents(&report, "twice"), ["Resolved app/Members.scala#demo.app.Members.annotated — Call r.twice@13:18"]);
    assert_eq!(dependents(&report, "origin"), [
        "Established geo/Geo.scala#demo.geo.Point.make — Usage origin@11:23",
        "Resolved app/Members.scala#demo.app.Members.stat — Usage Point.origin@16:29",
    ]);
}

#[test]
fn scala_extension_and_overload_limits() {
    let repo = tree(&[
        (
            "geo/Ext.scala",
            "package demo.geo\n\nextension (p: Point) def norm2: Int = 1\n\nobject Implicits {\n  implicit class Rich(p: Point) { def norm3: Int = 3 }\n}\n\nobject Over {\n  def f(a: Int): Int = a\n  def f(a: String): Int = 1\n}\n",
        ),
        (
            "app/Use.scala",
            "package demo.app\n\nimport demo.geo.{Point, Over}\n\nobject Use {\n  def ext(p: Point): Int = p.norm2\n  def over(): Int = Over.f(1)\n  def rich(p: Point): Int = p.norm3\n}\n",
        ),
    ]);
    repo.edit("geo/Ext.scala", "def norm2: Int = 1", "def norm2: Int = 2");
    repo.edit("geo/Ext.scala", "def f(a: Int): Int = a", "def f(a: Int): Int = a + 1");
    repo.edit("geo/Ext.scala", "def norm3: Int = 3", "def norm3: Int = 4");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "norm2"), ["NameOnly app/Use.scala#demo.app.Use.ext — Usage p.norm2@6:30 (unsupported_form)"]);
    assert_eq!(dependents(&report, "norm3"), ["NameOnly app/Use.scala#demo.app.Use.rich — Usage p.norm3@8:31 (unsupported_form)"]);
    let over = changes(&report).into_iter().find(|change| change.ends_with(".f")).expect("a changed overload");
    let name = over.split_whitespace().last().unwrap().to_string();
    assert_eq!(dependents(&report, &name), [
        "NameOnly app/Use.scala#demo.app.Use.over — Call Over.f@7:26 (multiple_member_candidates)",
    ]);
}

#[test]
fn scala_removed_declaration_is_dangling() {
    let repo = tree(&[
        ("geo/More.scala", "package demo.geo\n\ndef twice(a: Int): Int = add(a, a)\n"),
        ("app/Use.scala", "package demo.app\n\nimport demo.geo.add\n\nobject Use {\n  def run(): Int = add(1, 2)\n}\n"),
    ]);
    repo.edit("geo/Geo.scala", "def add(a: Int, b: Int): Int = a + b\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "Resolved dangling app/Use.scala#demo.app.Use.run — Call add@6:20",
        "Resolved dangling geo/More.scala#demo.geo.twice — Call add@3:26",
    ]);
}

#[test]
fn scala_unreadable_package_source_proves_no_dangling_use() {
    let repo = tree(&[
        ("app/Use.scala", "package demo.app\n\nimport demo.geo.add\n\nobject Use {\n  def run(): Int = add(1, 2)\n}\n"),
        ("geo/More.scala", "package demo.geo\n\ndef more(): Int = 1\n"),
    ]);
    repo.edit("geo/Geo.scala", "def add(a: Int, b: Int): Int = a + b\n", "");
    repo.unreadable("geo/More.scala");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly app/Use.scala#demo.app.Use.run — Call add@6:20 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["geo/More.scala"]);
}

/// R4-F1.5: a recovered source of the package might declare the removed
/// definition again, on either side.
#[test]
fn scala_recovered_package_source_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            tree(&[
                ("app/Use.scala", "package demo.app\n\nimport demo.geo.add\n\nobject Use {\n  def run(): Int = add(1, 2)\n}\n"),
                ("geo/More.scala", "package demo.geo\n\ndef more(): Int = 1\n"),
            ])
        },
        "geo/More.scala",
        "\ndef writing(\n",
        |repo| repo.edit("geo/Geo.scala", "def add(a: Int, b: Int): Int = a + b\n", ""),
        "add",
        &["NameOnly app/Use.scala#demo.app.Use.run — Call add@6:20 (incomplete_sources)".to_string()],
    );
}

#[test]
fn scala_value_parameter_does_not_shadow_its_written_type() {
    let repo = tree(&[("app/Use.scala", "package demo.app\n\nimport demo.geo.Point\n\ndef read(Point: Point): Int = Point.twice()\n")]);
    repo.edit("geo/Geo.scala", "final def twice(): Int = 2", "final def twice(): Int = 3");
    assert_eq!(dependents(&run(repo.path()), "demo.geo.Point.twice"), [
        "Resolved app/Use.scala#demo.app.read — Call Point.twice@5:37",
    ]);
}

#[test]
fn scala_method_type_parameters_shadow_outer_types_without_hiding_terms() {
    let repo = tree(&[("app/Use.scala", r#"package demo.app

import demo.geo.Point

trait Metric { def twice(): Int }
object Use {
  def generic[Point <: Metric](p: Point): Int = p.twice()
  def escaped[`Point` <: Metric](p: Point): Int = p.twice()
  def concrete(p: Point): Int = p.twice()
}
def Probe(): Int = 1
def run[Probe](): Int = Probe()
"#)]);
    repo.edit("geo/Geo.scala", "final def twice(): Int = 2", "final def twice(): Int = 3");
    repo.edit("app/Use.scala", "def Probe(): Int = 1", "def Probe(): Int = 2");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "demo.geo.Point.twice"), [
        "Resolved app/Use.scala#demo.app.Use.concrete — Call p.twice@9:35",
        "NameOnly app/Use.scala#demo.app.Use.generic — Call p.twice@7:51 (unwritten_receiver_type)",
        "NameOnly app/Use.scala#demo.app.Use.escaped — Call p.twice@8:53 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "Probe"), [
        "Established app/Use.scala#demo.app.run — Call Probe@12:25",
    ]);
}

fn assert_nested_import(outer_import: &str, inner_import: &str, expected: &str) {
    use std::collections::HashMap;
    use tree_hugger::change::CachePolicy;
    use tree_hugger::package::references::{PackageInventory, PackageScope, package_targets};

    let source = format!(r#"package demo.app
import demo.outer.{outer_import}
object Run {{
  def run(): Int = {{
    import demo.inner.{inner_import}
    val typed: Kid = new Kid()
    val made = new Kid()
    typed.area() + typed.x + made.area() + made.x
  }}
}}
"#);
    let kids = "class Kid {
  val x: Int = 0
  final def area(): Int = 1
}
";
    let repo = Repo::committed(&[
        ("outer/Kid.scala", &format!("package demo.outer
{kids}")),
        ("inner/Kid.scala", &format!("package demo.inner
{kids}")),
        ("app/Run.scala", &source),
    ]);
    for path in ["outer/Kid.scala", "inner/Kid.scala"] {
        repo.edit(path, " = 0", " = 8");
        repo.edit(path, " = 1", " = 9");
    }
    let report = run(repo.path());
    let other = if expected == "inner" { "outer" } else { "inner" };
    for (name, member, col1, col2) in [("area", "Call", 11, 35), ("x", "Usage", 26, 49)] {
        assert_eq!(dependents(&report, &format!("demo.{expected}.Kid.{name}")), [
            format!("Resolved app/Run.scala#demo.app.Run.run — {member} typed.{name}@8:{col1}, {member} made.{name}@8:{col2}"),
        ]);
        assert!(dependents(&report, &format!("demo.{other}.Kid.{name}")).is_empty());
    }
    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, HashMap::new()).unwrap();
    let targets = package_targets(&inventory, &root.join("app/Run.scala"), CachePolicy::Disabled);
    let found: Vec<_> = targets.targets.iter().filter(|(span, _)| (6..=8).contains(&span.start.line))
        .map(|(_, target)| target.qualified_name.clone()).collect();
    assert_eq!(found, ["Kid", "Kid", "Kid", "Kid.area", "Kid.x", "Kid.area", "Kid.x"].map(|name| format!("demo.{expected}.{name}")));
}

#[test]
fn r6_f1_scala_inner_named_import_wins_at_equal_rank() {
    assert_nested_import("Kid", "Kid", "inner");
}

#[test]
fn r6_f1_scala_inner_wildcard_wins_at_equal_rank() {
    assert_nested_import("*", "*", "inner");
}

#[test]
fn r6_f1_scala_inner_named_import_shadows_an_outer_wildcard() {
    assert_nested_import("*", "Kid", "inner");
}

#[test]
fn r6_f1_scala_outer_named_and_inner_wildcard_of_distinct_targets_are_ambiguous() {
    let repo = Repo::committed(&[
        ("outer/Kid.scala", "package demo.outer\nclass Kid { final def area(): Int = 1 }\n"),
        ("inner/Kid.scala", "package demo.inner\nclass Kid { final def area(): Int = 2 }\n"),
        ("Use.scala", "package demo.app\nimport demo.outer.Kid\nobject Use {\n  def run(): Int = {\n    import demo.inner.*\n    val k: Kid = new Kid()\n    k.area()\n  }\n}\n"),
    ]);
    repo.edit("outer/Kid.scala", "= 1", "= 3");
    repo.edit("inner/Kid.scala", "= 2", "= 4");
    let report = run(repo.path());
    for side in ["outer", "inner"] {
        assert_eq!(dependents(&report, &format!("demo.{side}.Kid.area")), [
            "NameOnly Use.scala#demo.app.Use.run — Call k.area@7:7 (ambiguous_binding)",
        ]);
    }
}

fn assert_missing_inner_wildcard(outer_import: &str) {
    let user = format!(r#"package demo.app
import demo.outer.{outer_import}
object Use {{
  def run(): Int = {{
    import demo.inner.*
    val k: Kid = new Kid()
    k.area()
  }}
}}
"#);
    let repo = Repo::committed(&[
        ("outer/Kid.scala", "package demo.outer\nclass Kid { final def area(): Int = 1 }\n"),
        ("inner/Other.scala", "package demo.inner\nclass Other { final def area(): Int = 2 }\n"),
        ("Use.scala", &user),
    ]);
    repo.edit("outer/Kid.scala", "= 1", "= 3");
    repo.edit("inner/Other.scala", "= 2", "= 4");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "demo.outer.Kid.area"), [
        "Resolved Use.scala#demo.app.Use.run — Call k.area@7:7",
    ]);
    assert!(dependents(&report, "demo.inner.Other.area").is_empty());
}

#[test]
fn r6_f1_scala_a_nearer_wildcard_without_the_name_allows_the_outer_import() {
    assert_missing_inner_wildcard("*");
    assert_missing_inner_wildcard("Kid");
}

#[test]
fn r6_f1_scala_same_scope_named_import_wins_over_the_wildcard() {
    let repo = Repo::committed(&[
        ("outer/Kid.scala", "package demo.outer\nclass Kid { final def area(): Int = 1 }\n"),
        ("inner/Kid.scala", "package demo.inner\nclass Kid { final def area(): Int = 2 }\n"),
        ("Use.scala", "package demo.app\nobject Use {\n  def run(): Int = {\n    import demo.outer.Kid\n    import demo.inner.*\n    val k: Kid = new Kid()\n    k.area()\n  }\n}\n"),
    ]);
    repo.edit("outer/Kid.scala", "= 1", "= 3");
    repo.edit("inner/Kid.scala", "= 2", "= 4");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "demo.outer.Kid.area"), [
        "Resolved Use.scala#demo.app.Use.run — Call k.area@7:7",
    ]);
    assert!(dependents(&report, "demo.inner.Kid.area").is_empty());
}

#[test]
fn r6_f1_scala_inner_term_import_does_not_shadow_an_outer_type_import() {
    let repo = Repo::committed(&[
        ("outer/Kid.scala", "package demo.outer\nclass Kid { final def area(): Int = 1 }\n"),
        ("inner/Kid.scala", "package demo.inner\ndef Kid(): Int = 2\n"),
        ("Use.scala", "package demo.app\nimport demo.outer.Kid\nobject Use {\n  def run(): Int = {\n    import demo.inner.Kid\n    val k: Kid = new Kid()\n    k.area() + Kid()\n  }\n}\n"),
    ]);
    repo.edit("outer/Kid.scala", "= 1", "= 3");
    repo.edit("inner/Kid.scala", "= 2", "= 4");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "demo.outer.Kid.area"), [
        "Resolved Use.scala#demo.app.Use.run — Call k.area@7:7",
    ]);
    assert_eq!(dependents(&report, "demo.inner.Kid"), [
        "Resolved Use.scala#demo.app.Use.run — Call Kid@7:16",
    ]);
}

#[test]
fn r6_f1_scala_forwarding_and_imports_resolve_their_authored_qualifiers() {
    let repo = Repo::committed(&[
        ("Local.scala", "package demo.app\nobject Tools { def action(): Int = 8 }\n"),
        ("Imported.scala", "package demo.inner\nobject Tools { def action(): Int = 16 }\n"),
        ("Use.scala", r#"package demo.app
object Facade {
  import demo.inner.Tools
  export Tools.{action as chosen}
}
object Absolute {
  import demo.inner.Tools
  export _root_.demo.app.Tools.{action as rootCall}
}
def run(): Int = Facade.chosen()
def root(): Int = Absolute.rootCall()
def direct(): Int = {
  import demo.inner.Tools
  import Tools.{action as invoke}
  invoke()
}
"#),
    ]);
    repo.edit("Local.scala", "= 8", "= 9");
    repo.edit("Imported.scala", "= 16", "= 17");
    let report = run(repo.path());
    let inner = dependents(&report, "demo.inner.Tools.action");
    assert_eq!(inner.iter().filter(|row| row.contains("Call ")).count(), 2, "{inner:#?}");
    assert!(inner.iter().any(|row| row.contains("Call Facade.chosen@10:25")), "{inner:#?}");
    assert!(inner.iter().any(|row| row.contains("Call invoke@15:3")), "{inner:#?}");
    assert!(inner.iter().any(|row| row.contains("Usage action@4:17")), "{inner:#?}");
    assert!(inner.iter().any(|row| row.contains("Usage action@14:17")), "{inner:#?}");
    assert!(inner.iter().all(|row| row.starts_with("Resolved ") && !row.contains("rootCall")), "{inner:#?}");
    let outer = dependents(&report, "demo.app.Tools.action");
    assert_eq!(outer.iter().filter(|row| row.contains("Call ")).count(), 1, "{outer:#?}");
    assert!(outer.iter().any(|row| row.contains("Call Absolute.rootCall@11:28")), "{outer:#?}");
    assert!(outer.iter().any(|row| row.contains("Usage action@8:33")), "{outer:#?}");
    assert!(outer.iter().all(|row| row.starts_with("Resolved ") && !row.contains("chosen") && !row.contains("invoke")), "{outer:#?}");
}

#[test]
fn r6_f1_scala_many_wildcards_keep_a_unique_lexical_qualifier() {
    const WILDCARDS: usize = 13;
    let imports: String = (0..WILDCARDS).map(|index| format!("import demo.a{index}.*\n")).collect();
    let user = format!("package demo.app\n{imports}def run(): Int = action()\n");
    let paths: Vec<_> = (0..WILDCARDS).map(|index| format!("A{index}.scala")).collect();
    let packages: Vec<_> = (0..WILDCARDS).map(|index| {
        let body = if index == 0 { "def action(): Int = 1\n" } else { "" };
        format!("package demo.a{index}\n{body}")
    }).collect();
    let mut files = vec![("Use.scala", user.as_str())];
    files.extend(paths.iter().zip(&packages).map(|(path, contents)| (path.as_str(), contents.as_str())));
    let repo = Repo::committed(&files);
    repo.edit("A0.scala", "= 1", "= 2");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "demo.a0.action"), [
        "Resolved Use.scala#demo.app.run — Call action@15:18",
    ]);
    assert_eq!(route(&report, "demo.a0.action", "Use.scala", "demo.app.run"), ["Glob Use.scala:2"]);
}

#[test]
fn review7_scope_scala_enumerators_bind_only_their_patterns_after_each_source() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = Repo::committed(&[
        ("build.sbt", "scalaVersion := \"3.4.0\"\n"),
        ("Model.scala", r#"package demo
final class Point {
  final def area(): Int = 1
  final def items(): List[Item] = Nil
}
final class Item { final def area(): Int = 2; final def items(): List[Item] = Nil }
"#),
        ("Caller.scala", r#"package demo
object Caller {
  def simple(p: Point): List[Int] =
    for (p <- p.items()) yield p.area()
  def renamed(p: Point): List[Int] =
    for (i <- p.items()) yield i.area()
  def guards(p: Point): List[Int] =
    for (p <- p.items(); if p.area() > 0; q = p.area()) yield p.area() + q
  def onlyPattern(p: Point): List[Int] =
    for (i <- p.items(); if p.area() > 0) yield p.area()
  def chained(p: Point): List[Int] =
    for (p <- p.items(); i <- p.items()) yield i.area()
}
"#),
    ]);
    repo.edit("Model.scala", "area(): Int = 1", "area(): Int = 3");
    repo.edit("Model.scala", "area(): Int = 2", "area(): Int = 4");
    repo.edit("Model.scala", "  final def items()", "  /** Items. */\n  final def items()");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "Caller.scala").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("demo.Point.items"), [(4, Resolved), (6, Resolved), (8, Resolved), (10, Resolved), (12, Resolved), (12, NameOnly)]);
    assert_eq!(lines("demo.Point.area"), [
        (4, NameOnly), (6, NameOnly), (8, NameOnly), (8, NameOnly), (8, NameOnly), (10, Resolved), (10, Resolved), (12, NameOnly),
    ]);
    assert_eq!(lines("demo.Item.area"), [(4, NameOnly), (6, NameOnly), (8, NameOnly), (8, NameOnly), (8, NameOnly), (12, NameOnly)]);
}
