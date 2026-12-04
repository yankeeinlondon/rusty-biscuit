//! Java package resolution through `blast_radius`.

use crate::resolution_support::*;

const POM: (&str, &str) = ("pom.xml", "<project><artifactId>demo</artifactId></project>\n");
const HELPER_PATH: &str = "src/geo/util/Helper.java";
const HELPER: &str = "package geo.util;\n\npublic final class Helper {\n    public static int twice(int x) {\n        return x * 2;\n    }\n\n    private static int secret() {\n        return 0;\n    }\n}\n";

/// A Maven package holding `geo.util.Helper`, plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![POM, (HELPER_PATH, HELPER)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_twice(repo: &Repo) {
    repo.edit(HELPER_PATH, "return x * 2;", "return x + x;");
}

#[test]
fn java_single_type_import_is_resolved() {
    let repo = package(&[(
        "src/geo/app/App.java",
        "package geo.app;\n\nimport geo.util.Helper;\n\nclass App {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved src/geo/app/App.java#geo.app.App.run — Call Helper.twice@7:23"]);
    assert_eq!(route(&report, "twice", "src/geo/app/App.java", "geo.app.App.run"), ["Import src/geo/app/App.java:3"]);
}

#[test]
fn java_same_package_and_qualified_types_are_resolved() {
    let repo = package(&[
        ("src/geo/util/Other.java", "package geo.util;\n\nclass Other {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n"),
        ("src/geo/app/Full.java", "package geo.app;\n\nclass Full {\n    int run() {\n        return geo.util.Helper.twice(1);\n    }\n}\n"),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "Resolved src/geo/app/Full.java#geo.app.Full.run — Call geo.util.Helper.twice@5:32",
        "Resolved src/geo/util/Other.java#geo.util.Other.run — Call Helper.twice@5:23",
    ]);
    assert_eq!(route(&report, "twice", "src/geo/util/Other.java", "geo.util.Other.run"), ["Module src/geo/util/Helper.java:1"]);
    assert!(route(&report, "twice", "src/geo/app/Full.java", "geo.app.Full.run").is_empty());
}

#[test]
fn java_single_static_import_is_resolved() {
    let repo = package(&[(
        "src/geo/app/App.java",
        "package geo.app;\n\nimport static geo.util.Helper.twice;\n\nclass App {\n    int run() {\n        return twice(1);\n    }\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved src/geo/app/App.java#geo.app.App.run — Call twice@7:16"]);
    assert_eq!(route(&report, "twice", "src/geo/app/App.java", "geo.app.App.run"), ["Import src/geo/app/App.java:3"]);
}

#[test]
fn java_shadowing_binds_the_nearer_declaration() {
    let repo = package(&[
        (
            "src/geo/app/Own.java",
            "package geo.app;\n\nimport static geo.util.Helper.twice;\n\nclass Own {\n    static int twice(int x) {\n        return x;\n    }\n\n    int run() {\n        return twice(1);\n    }\n}\n",
        ),
        (
            "src/geo/app/Nested.java",
            "package geo.app;\n\nimport geo.util.Helper;\n\nclass Nested {\n    static class Helper {\n        static int twice(int x) {\n            return x;\n        }\n    }\n\n    int run() {\n        return Helper.twice(1);\n    }\n}\n",
        ),
        (
            "src/geo/app/Kept.java",
            "package geo.app;\n\nimport geo.util.Helper;\n\nclass Kept {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n",
        ),
        (
            "src/geo/app/Local.java",
            "package geo.app;\n\nimport geo.util.Helper;\n\nclass Local {\n    int run(Object Helper) {\n        return Helper.twice(1);\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    // The class's own `twice`, the member type `Helper` and the parameter
    // `Helper` each hide the import; `Kept.java` still binds the seed.
    assert_eq!(dependents(&report, "geo.util.Helper.twice"), [
        "Resolved src/geo/app/Kept.java#geo.app.Kept.run — Call Helper.twice@7:23",
    ]);
}

#[test]
fn java_wildcard_imports_are_limited() {
    let repo = package(&[
        ("src/geo/app/Star.java", "package geo.app;\n\nimport geo.util.*;\n\nclass Star {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n"),
        (
            "src/geo/app/StaticStar.java",
            "package geo.app;\n\nimport static geo.util.Helper.*;\n\nclass StaticStar {\n    int run() {\n        return twice(1);\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "NameOnly src/geo/app/Star.java#geo.app.Star.run — Call Helper.twice@7:23 (unsupported_form)",
        "NameOnly src/geo/app/StaticStar.java#geo.app.StaticStar.run — Call twice@7:16 (unsupported_form)",
    ]);
}

#[test]
fn java_duplicate_types_are_ambiguous() {
    let repo = package(&[
        ("src/copy/geo/util/Helper.java", HELPER),
        ("src/geo/app/App.java", "package geo.app;\n\nimport geo.util.Helper;\n\nclass App {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n"),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "NameOnly src/geo/app/App.java#geo.app.App.run — Call Helper.twice@7:23 (ambiguous_binding)",
    ]);
}

#[test]
fn java_overloads_inheritance_and_visibility_are_limited() {
    let repo = package(&[
        (
            "src/geo/util/Many.java",
            "package geo.util;\n\npublic final class Many {\n    public static int twice(int x) {\n        return x;\n    }\n\n    public static int twice(long x) {\n        return 0;\n    }\n}\n",
        ),
        (
            "src/geo/app/App.java",
            "package geo.app;\n\nimport geo.util.Helper;\nimport geo.util.Many;\n\nclass App {\n    int run() {\n        return Many.twice(2) + Helper.secret();\n    }\n}\n",
        ),
        (
            "src/geo/app/Sub.java",
            "package geo.app;\n\nimport static geo.util.Helper.twice;\n\nclass Sub extends Base {\n    int run() {\n        return twice(1);\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    repo.edit(HELPER_PATH, "return 0;", "return 1;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "NameOnly src/geo/app/App.java#geo.app.App.run — Call Many.twice@8:21 (multiple_member_candidates)",
        // An inherited `twice` of `Base` would hide the static import.
        "NameOnly src/geo/app/Sub.java#geo.app.Sub.run — Call twice@7:16 (unmodeled_scope_rule)",
    ]);
    // A private member of another top-level class is not accessible.
    assert_eq!(dependents(&report, "secret"), [
        "NameOnly src/geo/app/App.java#geo.app.App.run — Call Helper.secret@8:39 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn java_removed_member_is_dangling() {
    let repo = package(&[(
        "src/geo/app/App.java",
        "package geo.app;\n\nimport geo.util.Helper;\n\nclass App {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n",
    )]);
    repo.edit(HELPER_PATH, "    public static int twice(int x) {\n        return x * 2;\n    }\n\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved dangling src/geo/app/App.java#geo.app.App.run — Call Helper.twice@7:23"]);
}

#[test]
fn java_members_resolve_from_written_types() {
    let repo = package(&[
        (
            "src/geo/shapes/Point.java",
            "package geo.shapes;\n\npublic final class Point {\n    public int norm() {\n        return 1;\n    }\n}\n",
        ),
        (
            "src/geo/shapes/Shape.java",
            "package geo.shapes;\n\npublic class Shape {\n    public int norm() {\n        return 2;\n    }\n\n    public final int fixed() {\n        return 3;\n    }\n}\n",
        ),
        (
            "src/geo/shapes/Bean.java",
            "package geo.shapes;\n\n@lombok.Data\npublic class Bean {\n}\n",
        ),
        (
            "src/geo/shapes/Use.java",
            "package geo.shapes;\n\nclass Use {\n    private Point origin;\n\n    int typed(Point p) {\n        return p.norm();\n    }\n\n    int field() {\n        return this.origin.norm();\n    }\n\n    int inferred() {\n        var q = new Point();\n        return q.norm();\n    }\n\n    int open(Shape s) {\n        return s.norm() + s.fixed();\n    }\n\n    int generated(Bean b) {\n        return b.norm();\n    }\n}\n",
        ),
    ]);
    repo.edit("src/geo/shapes/Point.java", "return 1;", "return 10;");
    repo.edit("src/geo/shapes/Shape.java", "return 3;", "return 30;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo.shapes.Point.norm"), [
        "Resolved src/geo/shapes/Use.java#geo.shapes.Use.typed — Call p.norm@7:18",
        "Resolved src/geo/shapes/Use.java#geo.shapes.Use.field — Call this.origin.norm@11:28",
        "NameOnly src/geo/shapes/Use.java#geo.shapes.Use.inferred — Call q.norm@16:18 (unwritten_receiver_type)",
        "NameOnly src/geo/shapes/Use.java#geo.shapes.Use.open — Call s.norm@20:18 (multiple_member_candidates)",
        "NameOnly src/geo/shapes/Use.java#geo.shapes.Use.generated — Call b.norm@24:18 (unsupported_form)",
    ]);
    assert_eq!(dependents(&report, "fixed"), ["Resolved src/geo/shapes/Use.java#geo.shapes.Use.open — Call s.fixed@20:29"]);
}

#[test]
fn java_module_declarations_are_limited() {
    let repo = package(&[
        ("src/module-info.java", "module geo {\n    requires transitive other.lib;\n    uses geo.util.Helper;\n}\n"),
        ("src/geo/app/App.java", "package geo.app;\n\nclass App {\n    geo.util.Helper helper;\n}\n"),
    ]);
    repo.edit(HELPER_PATH, "public final class Helper {", "public final class Helper implements java.io.Serializable {");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Helper"), [
        "Resolved src/geo/app/App.java#geo.app.App.helper — Usage geo.util.Helper@4:14",
        "NameOnly src/module-info.java#[1:5] — Usage geo.util.Helper@3:19 (unsupported_form)",
    ]);
}

#[test]
fn java_enum_case_labels_are_limited() {
    let repo = package(&[
        ("src/geo/util/Color.java", "package geo.util;\n\npublic enum Color {\n    RED,\n    GREEN\n}\n"),
        (
            "src/geo/app/Paint.java",
            "package geo.app;\n\nimport geo.util.Color;\n\nclass Paint {\n    int code(Color color) {\n        switch (color) {\n            case RED:\n                return 1;\n            default:\n                return Color.RED.ordinal();\n        }\n    }\n}\n",
        ),
    ]);
    repo.edit("src/geo/util/Color.java", "RED,", "RED(),");
    let report = run(repo.path());
    // A `case` label names a constant of the selector's type, which is not
    // written at the label.
    assert_eq!(dependents(&report, "RED"), [
        "Resolved src/geo/app/Paint.java#geo.app.Paint.code — Usage Color.RED@11:30",
        "NameOnly src/geo/app/Paint.java#geo.app.Paint.code — Usage RED@8:18 (unwritten_receiver_type)",
    ]);
}

#[test]
fn java_unreadable_package_source_proves_no_dangling_use() {
    let repo = package(&[
        (
            "src/geo/app/App.java",
            "package geo.app;\n\nimport geo.util.Helper;\n\nclass App {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n",
        ),
        ("src/geo/util/Extra.java", "package geo.util;\n\nclass Extra {\n}\n"),
    ]);
    repo.edit(HELPER_PATH, "    public static int twice(int x) {\n        return x * 2;\n    }\n\n", "");
    repo.unreadable("src/geo/util/Extra.java");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), [
        "NameOnly src/geo/app/App.java#geo.app.App.run — Call Helper.twice@7:23 (incomplete_sources)",
    ]);
    assert_eq!(inaccessible(&report), ["src/geo/util/Extra.java"]);
}

/// R4-F1.5: a recovered source of the package might declare the removed
/// member's class again, on either side.
#[test]
fn java_recovered_package_source_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            package(&[
                (
                    "src/geo/app/App.java",
                    "package geo.app;\n\nimport geo.util.Helper;\n\nclass App {\n    int run() {\n        return Helper.twice(1);\n    }\n}\n",
                ),
                ("src/geo/util/Extra.java", "package geo.util;\n\nclass Extra {\n}\n"),
            ])
        },
        "src/geo/util/Extra.java",
        "\nclass Writing {\n    int writing(\n",
        |repo| repo.edit(HELPER_PATH, "    public static int twice(int x) {\n        return x * 2;\n    }\n\n", ""),
        "twice",
        &["NameOnly src/geo/app/App.java#geo.app.App.run — Call Helper.twice@7:23 (incomplete_sources)".to_string()],
    );
}

#[test]
fn java_inner_type_shadows_an_outer_generic_in_a_receiver_annotation() {
    let repo = Repo::committed(&[POM, ("src/App.java", r#"class App<Kid> {
    interface Metric { int area(); }
    class Inner {
        final class Kid { int area() { return 1; } }
        int concrete(Kid k) { return k.area(); }
        <Kid extends Metric> int generic(Kid k) { return k.area(); }
    }
}
"#)]);
    repo.edit("src/App.java", "return 1;", "return 2;");
    assert_eq!(dependents(&run(repo.path()), "App.Inner.Kid.area"), [
        "Established src/App.java#App.Inner.concrete — Call k.area@5:40",
    ]);
}

#[test]
fn review7_scope_java_for_declarators_and_resource_bindings() {
    use tree_hugger::package::references::Tier::Resolved;
    let repo = package(&[
        ("Old.java", r#"final class Old {
    final New[] items() { return new New[0]; }
    final New fetch() { return new New(); }
}
"#),
        ("New.java", r#"final class New {
    int x;
    final New[] items() { return new New[0]; }
    final New fetch() { return new New(); }
}
"#),
        ("Resource.java", r#"final class Resource implements AutoCloseable {
    int x;
    Resource() {}
    Resource(int x) { this.x = x; }
    public void close() {}
}
"#),
        ("Boom.java", "final class Boom extends RuntimeException { int x; }"),
        ("Scope.java", r#"class Scope {
    Old p = new Old();
    int loops() {
        int sum = 0;
        for (New p : p.items()) { sum += p.x; }
        for (New other : p.items()) { sum += other.x; }
        for (New first = p.fetch(), p = first; p.items() != null; ) { sum += p.x; break; }
        return sum + p.items().length;
    }
    New adjacent() { New result = p.fetch(), p = new New(); return result; }
    int resources() {
        try (Resource p = new Resource(); Resource next = new Resource(p.x)) { return p.x; }
        catch (Exception failure) { return p.items().length; }
        finally { p.items(); }
    }
    int caught() {
        try { throw new Boom(); }
        catch (Boom p) { if (p.x != 0) return p.x; }
        return p.items().length;
    }
}
"#),
    ]);
    for path in ["Old.java", "New.java"] {
        repo.edit(path, "    final New[] items()", "    /** Items. */\n    final New[] items()");
        repo.edit(path, "    final New fetch()", "    /** Fetch. */\n    final New fetch()");
    }
    repo.edit("New.java", "    int x;", "    /** Coordinate. */\n    int x;");
    repo.edit("Resource.java", "    int x;", "    /** Coordinate. */\n    int x;");
    repo.edit("Boom.java", "int x;", "/** Coordinate. */\n    int x;");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "Scope.java").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("Old.items"), [(5, Resolved), (6, Resolved), (8, Resolved), (13, Resolved), (14, Resolved), (19, Resolved)]);
    assert_eq!(lines("New.items"), [(7, Resolved)]);
    assert_eq!(lines("Old.fetch"), [(7, Resolved), (10, Resolved)]);
    assert!(lines("New.fetch").is_empty());
    assert_eq!(lines("New.x"), [(5, Resolved), (6, Resolved), (7, Resolved)]);
    assert_eq!(lines("Boom.x"), [(18, Resolved), (18, Resolved)]);
    assert_eq!(lines("Resource.x"), [(12, Resolved), (12, Resolved)], "{:?}", dependents(&report, "Resource.x"));
}

#[test]
fn review7_scope_java_pattern_success_and_failure_are_separate() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = package(&[
        ("Old.java", "final class Old { final int area() { return 1; } }"),
        ("New.java", "final class New { final int area() { return 2; } }"),
        ("Scope.java", r#"class Scope {
    Old p = new Old();
    int branch(Object input) {
        if (input instanceof New p && p.area() > 0) return p.area();
        else return p.area();
    }
    int guard(Object input) {
        if (!(input instanceof New p)) { try { return 0; } finally {} }
        return p.area();
    }
    int arms(Object input) {
        return switch (input) {
            case New p when p.area() > 0 -> p.area();
            default -> p.area();
        };
    }
    int direct() { return p.area(); }
    int nestedBreak(Object input, boolean again) {
        while (!(input instanceof New p)) {
            while (again) { break; }
            input = new New();
        }
        return p.area();
    }
    int loopExit(Object input) {
        while (!(input instanceof New p)) { break /* Exit the outer loop. */; }
        return p.area();
    }
    int endless(Object input) {
        if (!(input instanceof New p)) { while (true) {} }
        return p.area();
    }
    int normal(Object input) {
        if (input instanceof New p) { while (ready()) {} }
        return p.area();
    }
    boolean ready() { return false; }
}
"#),
    ]);
    repo.edit("Old.java", "return 1", "return 3");
    repo.edit("New.java", "return 2", "return 4");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "Scope.java").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("Old.area"), [(4, NameOnly), (4, NameOnly), (5, Resolved), (9, NameOnly), (13, NameOnly), (13, NameOnly), (14, Resolved), (17, Resolved), (23, NameOnly), (27, Resolved), (31, NameOnly), (35, Resolved)]);
    assert_eq!(lines("New.area"), [(4, NameOnly), (4, NameOnly), (9, NameOnly), (13, NameOnly), (13, NameOnly), (23, NameOnly), (31, NameOnly)]);
}
