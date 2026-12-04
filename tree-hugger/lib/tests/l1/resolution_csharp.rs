//! C# package resolution through `blast_radius`.

use crate::resolution_support::*;

const HELPER_PATH: &str = "src/Util/Helper.cs";
const HELPER: &str = "namespace Geo.Util {\n    public static class Helper {\n        public static int Twice(int x) {\n            return x * 2;\n        }\n    }\n}\n";

/// A directory package holding `Geo.Util.Helper`, plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![(HELPER_PATH, HELPER)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_twice(repo: &Repo) {
    repo.edit(HELPER_PATH, "return x * 2;", "return x + x;");
}

#[test]
fn csharp_using_namespace_is_resolved() {
    let repo = package(&[(
        "src/App/App.cs",
        "using Geo.Util;\n\nnamespace Geo.App;\n\npublic class App {\n    public int Run() {\n        return Helper.Twice(1);\n    }\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), ["Resolved src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@7:23"]);
    assert_eq!(route(&report, "Twice", "src/App/App.cs", "Geo.App.App.Run"), ["Glob src/App/App.cs:1"]);
}

#[test]
fn csharp_enclosing_and_qualified_namespaces_are_resolved() {
    let repo = package(&[
        (
            "src/Util/Other.cs",
            "namespace Geo.Util {\n    class Other {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
        (
            "src/Util/Deep.cs",
            "namespace Geo.Util.Deep {\n    class Deeper {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
        (
            "src/App/Full.cs",
            "namespace Geo.App {\n    class Full {\n        int Run() {\n            return Geo.Util.Helper.Twice(1) + global::Geo.Util.Helper.Twice(2);\n        }\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), [
        "Resolved src/App/Full.cs#Geo.App.Full.Run — Call Geo.Util.Helper.Twice@4:36, Call global::Geo.Util.Helper.Twice@4:71",
        "Resolved src/Util/Deep.cs#Geo.Util.Deep.Deeper.Run — Call Helper.Twice@4:27",
        "Resolved src/Util/Other.cs#Geo.Util.Other.Run — Call Helper.Twice@4:27",
    ]);
    assert_eq!(route(&report, "Twice", "src/Util/Other.cs", "Geo.Util.Other.Run"), ["Module src/Util/Helper.cs:1"]);
    assert!(route(&report, "Twice", "src/App/Full.cs", "Geo.App.Full.Run").is_empty());
}

#[test]
fn csharp_alias_and_using_static_are_resolved() {
    let repo = package(&[(
        "src/App/App.cs",
        "using H = Geo.Util.Helper;\nusing static Geo.Util.Helper;\n\nnamespace Geo.App {\n    class App {\n        int Aliased() {\n            return H.Twice(1);\n        }\n\n        int Imported() {\n            return Twice(2);\n        }\n    }\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), [
        "Resolved src/App/App.cs#Geo.App.App.Aliased — Call H.Twice@7:22",
        "Resolved src/App/App.cs#Geo.App.App.Imported — Call Twice@11:20",
    ]);
    assert_eq!(route(&report, "Twice", "src/App/App.cs", "Geo.App.App.Aliased"), ["Import src/App/App.cs:1"]);
    assert_eq!(route(&report, "Twice", "src/App/App.cs", "Geo.App.App.Imported"), ["Import src/App/App.cs:2"]);
}

#[test]
fn csharp_shadowing_binds_the_nearer_declaration() {
    let repo = package(&[
        (
            "src/App/Own.cs",
            "using static Geo.Util.Helper;\n\nnamespace Geo.App {\n    class Own {\n        static int Twice(int x) {\n            return x;\n        }\n\n        int Run() {\n            return Twice(1);\n        }\n    }\n}\n",
        ),
        (
            "src/App/Inner.cs",
            "using Geo.Util;\n\nnamespace Geo.App {\n    static class Helper {\n        public static int Twice(int x) {\n            return x;\n        }\n    }\n\n    class Inner {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
        (
            "src/App/Kept.cs",
            "using Geo.Util;\n\nnamespace Geo.Other {\n    class Kept {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
        (
            "src/App/Param.cs",
            "using Geo.Util;\n\nnamespace Geo.Other {\n    class Param {\n        int Run(object Helper) {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    // The class's own method, the namespace's own type and the parameter
    // each hide the using directive; `Kept.cs` still binds the seed.
    assert_eq!(dependents(&report, "Geo.Util.Helper.Twice"), [
        "Resolved src/App/Kept.cs#Geo.Other.Kept.Run — Call Helper.Twice@6:27",
    ]);
}

#[test]
fn csharp_conflicting_usings_are_ambiguous() {
    let repo = package(&[
        ("src/Other/Helper.cs", "namespace Geo.Other {\n    public static class Helper {\n        public static int Twice(int x) {\n            return x;\n        }\n    }\n}\n"),
        (
            "src/App/App.cs",
            "using Geo.Util;\nusing Geo.Other;\n\nnamespace Geo.App {\n    class App {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Geo.Util.Helper.Twice"), [
        "NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@7:27 (ambiguous_binding)",
    ]);
}

#[test]
fn csharp_global_and_project_usings_are_limited() {
    let repo = package(&[
        ("src/App/Globals.cs", "global using Geo.Util;\n"),
        (
            "src/App/App.cs",
            "namespace Geo.App {\n    class App {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), ["NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@4:27 (unsupported_form)"]);

    // Without a `global using`, a project-level using could still bring the
    // name in.
    repo.remove("src/App/Globals.cs");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), ["NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@4:27 (unsupported_config)"]);
}

#[test]
fn csharp_member_forms_outside_the_contract_are_limited() {
    let repo = Repo::committed(&[
        (
            "src/Util/Helper.cs",
            "namespace Geo.Util {\n    public static class Helper {\n        public static int Twice(int x) {\n            return x * 2;\n        }\n\n        public static int Twice(long x) {\n            return 0;\n        }\n\n        public static T Pick<T>(T x) {\n            return x;\n        }\n\n        public static int Ext(this Point p) {\n            return 1;\n        }\n    }\n\n    public partial class Part {\n        public static int Twice(int x) {\n            return x;\n        }\n    }\n\n    public sealed class Point {\n    }\n\n    #if DEBUG\n    public static class Debug {\n        public static int Twice(int x) {\n            return x;\n        }\n    }\n    #endif\n}\n",
        ),
        (
            "src/App/App.cs",
            "using Geo.Util;\n\nnamespace Geo.App {\n    class App {\n        int Run(Point p) {\n            return Helper.Twice(1) + Part.Twice(2) + Debug.Twice(3) + Helper.Pick(4) + p.Ext();\n        }\n    }\n}\n",
        ),
    ]);
    repo.edit("src/Util/Helper.cs", "return x * 2;", "return x + x;");
    repo.edit("src/Util/Helper.cs", "return x;\n        }\n\n        public static int Ext", "return default;\n        }\n\n        public static int Ext");
    repo.edit("src/Util/Helper.cs", "return 1;", "return 2;");
    let report = run(repo.path());
    // Overloads, a partial type and a conditional declaration.
    assert_eq!(dependents(&report, "Geo.Util.Helper.Twice"), [
        "NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@6:27 (multiple_member_candidates), Call Part.Twice@6:43 (unsupported_form), Call Debug.Twice@6:60 (conditional_declaration)",
    ]);
    // A generic method and an extension method.
    assert_eq!(seed_limits(&report, "Pick"), ["member_access_unresolved"]);
    assert_eq!(dependents(&report, "Pick"), ["NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Pick@6:78 (unsupported_form)"]);
    assert_eq!(dependents(&report, "Ext"), ["NameOnly src/App/App.cs#Geo.App.App.Run — Call p.Ext@6:90 (unsupported_form)"]);
}

#[test]
fn csharp_type_forwarding_leaves_the_package() {
    let repo = package(&[
        ("src/Properties/Forward.cs", "[assembly: System.Runtime.CompilerServices.TypeForwardedTo(typeof(Geo.Util.Helper))]\n"),
        (
            "src/App/App.cs",
            "using Geo.Util;\n\nnamespace Geo.App {\n    class App {\n        int Run() {\n            return Helper.Twice(1);\n        }\n    }\n}\n",
        ),
    ]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), ["NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@6:27 (outside_scope)"]);
}

#[test]
fn csharp_removed_member_is_dangling() {
    let repo = package(&[(
        "src/App/App.cs",
        "using Geo.Util;\n\nnamespace Geo.App;\n\npublic class App {\n    public int Run() {\n        return Helper.Twice(1);\n    }\n}\n",
    )]);
    repo.edit(HELPER_PATH, "        public static int Twice(int x) {\n            return x * 2;\n        }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), ["Resolved dangling src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@7:23"]);
}

#[test]
fn csharp_members_resolve_from_written_types() {
    let repo = Repo::committed(&[
        (
            "src/Shapes/Shape.cs",
            "namespace Geo.Shapes {\n    public class Shape {\n        public int Norm() {\n            return 1;\n        }\n\n        public virtual int Area() {\n            return 2;\n        }\n    }\n}\n",
        ),
        (
            "src/Shapes/Use.cs",
            "namespace Geo.Shapes {\n    class Use {\n        private Shape origin;\n\n        int Typed(Shape s) {\n            return s.Norm() + s.Area();\n        }\n\n        int Field() {\n            return this.origin.Norm();\n        }\n\n        int Inferred() {\n            var q = new Shape();\n            return q.Norm();\n        }\n    }\n}\n",
        ),
    ]);
    repo.edit("src/Shapes/Shape.cs", "return 1;", "return 10;");
    repo.edit("src/Shapes/Shape.cs", "return 2;", "return 20;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Norm"), [
        "Resolved src/Shapes/Use.cs#Geo.Shapes.Use.Typed — Call s.Norm@6:22",
        "Resolved src/Shapes/Use.cs#Geo.Shapes.Use.Field — Call this.origin.Norm@10:32",
        "NameOnly src/Shapes/Use.cs#Geo.Shapes.Use.Inferred — Call q.Norm@15:22 (unwritten_receiver_type)",
    ]);
    // A virtual method may be overridden by a subclass.
    assert_eq!(dependents(&report, "Area"), ["NameOnly src/Shapes/Use.cs#Geo.Shapes.Use.Typed — Call s.Area@6:33 (multiple_member_candidates)"]);
}

#[test]
fn csharp_alias_names_reach_the_type() {
    let repo = Repo::committed(&[
        ("src/Shapes/Point.cs", "namespace Geo.Shapes {\n    public sealed class Point {\n    }\n}\n"),
        (
            "src/App/App.cs",
            "using P = Geo.Shapes.Point;\n\nnamespace Geo.App {\n    class App {\n        object Make() {\n            return new P();\n        }\n    }\n}\n",
        ),
    ]);
    repo.edit("src/Shapes/Point.cs", "public sealed class Point", "public class Point");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point"), [
        "Resolved src/App/App.cs#[1:10] — Usage Geo.Shapes.Point@1:22",
        "Resolved src/App/App.cs#Geo.App.App.Make — Call P@6:24",
    ]);
    assert_eq!(route(&report, "Point", "src/App/App.cs", "Geo.App.App.Make"), ["Import src/App/App.cs:1"]);
}

#[test]
fn csharp_unreadable_namespace_source_proves_no_dangling_use() {
    let repo = package(&[
        (
            "src/App/App.cs",
            "using Geo.Util;\n\nnamespace Geo.App;\n\npublic class App {\n    public int Run() {\n        return Helper.Twice(1);\n    }\n}\n",
        ),
        ("src/Util/Extra.cs", "namespace Geo.Util {\n    public static class Extra {\n    }\n}\n"),
    ]);
    repo.edit(HELPER_PATH, "        public static int Twice(int x) {\n            return x * 2;\n        }\n", "");
    repo.unreadable("src/Util/Extra.cs");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Twice"), [
        "NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@7:23 (incomplete_sources)",
    ]);
    assert_eq!(inaccessible(&report), ["src/Util/Extra.cs"]);
}

#[test]
fn csharp_alias_qualifier_keeps_its_limit() {
    let repo = package(&[(
        "src/App/App.cs",
        "using G = Geo.Util;\n\nnamespace Geo.App {\n    class App {\n        int Run() {\n            return G::Helper.Twice(1);\n        }\n    }\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    // An alias qualifier (`G::`) is not followed, so its spelling is no
    // proof of another type.
    assert_eq!(dependents(&report, "Twice"), ["NameOnly src/App/App.cs#Geo.App.App.Run — Call G::Helper.Twice@6:30 (unsupported_form)"]);
}

/// R4-F1.5: a recovered source of the namespace might declare the removed
/// member's class again, on either side.
#[test]
fn csharp_recovered_namespace_source_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            package(&[
                (
                    "src/App/App.cs",
                    "using Geo.Util;\n\nnamespace Geo.App;\n\npublic class App {\n    public int Run() {\n        return Helper.Twice(1);\n    }\n}\n",
                ),
                ("src/Util/Extra.cs", "namespace Geo.Util {\n    public static class Extra {\n    }\n}\n"),
            ])
        },
        "src/Util/Extra.cs",
        "\nnamespace Geo.Util {\n    public static partial class Helper {\n        public static int Writing(\n",
        |repo| repo.edit(HELPER_PATH, "        public static int Twice(int x) {\n            return x * 2;\n        }\n", ""),
        "Twice",
        &["NameOnly src/App/App.cs#Geo.App.App.Run — Call Helper.Twice@7:23 (incomplete_sources)".to_string()],
    );
}

#[test]
fn csharp_method_generic_shadows_a_nested_type_in_its_annotation() {
    let repo = Repo::committed(&[("app.cs", r#"public interface Metric { int Area(); }
public sealed class App {
    public sealed class Kid { public int Area() { return 1; } }
    public int Generic<Kid>(Kid k) where Kid : Metric { return k.Area(); }
    public int Concrete<Kid>(App.Kid k) { return k.Area(); }
    public int Escaped<@Kid>(Kid k) where Kid : Metric { return k.Area(); }
}
"#)]);
    repo.edit("app.cs", "return 1;", "return 2;");
    let rows = dependents(&run(repo.path()), "App.Kid.Area");
    assert_eq!(rows, ["Established app.cs#App.Concrete — Call k.Area@5:52"]);
}

#[test]
fn csharp_inner_type_shadows_an_outer_generic_in_a_receiver_annotation() {
    let repo = Repo::committed(&[("app.cs", r#"public class App<Kid> {
    public class Inner {
        public sealed class Kid { public int Area() { return 1; } }
        public int Concrete(Kid k) { return k.Area(); }
    }
}
"#)]);
    repo.edit("app.cs", "return 1;", "return 2;");
    assert_eq!(dependents(&run(repo.path()), "App.Inner.Kid.Area"), [
        "Established app.cs#App.Inner.Concrete — Call k.Area@4:47",
    ]);
}

#[test]
fn review7_scope_csharp_foreach_and_nested_pattern_declarations() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = package(&[
        ("Old.cs", r#"public sealed class Old {
    public int X;
    public New[] Items() { return new New[0]; }
    public (New, int)[] Pairs() { return new (New, int)[0]; }
    public int Area() { return 1; }
}
"#),
        ("New.cs", r#"public sealed class New {
    public int X;
    public New[] Items() { return new New[0]; }
    public int Area() { return 2; }
}
"#),
        ("Scope.cs", r#"public class Scope {
    Old p = new Old();
    int Loop(object input) {
        foreach (New p in p.Items()) { return p.X; }
        foreach (New other in p.Items()) { return other.X; }
        foreach (var (p, q) in p.Pairs()) { return p.Area() + q; }
        foreach ((New p, int q) in p.Pairs()) { return p.Area() + q; }
        { if (input is New p) { return p.Items().Length + this.p.Items().Length; } }
        return p.Items().Length + p.Area();
    }
    int Arms(object input) => input switch {
        New p when p.Area() > 0 => p.Area(),
        _ => p.Area()
    };
    int ForeachOut(object input) {
        foreach (var q in Get(input, out New p)) { return p.Area() + q; }
        return p.Area();
    }
    int[] Get(object input, out New p) { p = new New(); return new int[0]; }
    int Tuple() { { var (p, q) = (new New(), 1); if (q == 0) return p.Area(); } return p.Area(); }
    int Catch(object input) {
        try { throw new System.Exception(); }
        catch (System.Exception) when (input is New p && p.Area() > 0) { return p.Area(); }
        catch (System.Exception) { return p.Area(); }
    }
    int While(object input) {
        while (input is New p && p.Area() > 0) { return p.Area(); }
        return p.Area();
    }
}
"#),
    ]);
    for path in ["Old.cs", "New.cs"] {
        repo.edit(path, "    public int X;", "    /// Coordinate.\n    public int X;");
        repo.edit(path, "    public New[] Items()", "    /// Items.\n    public New[] Items()");
        repo.edit(path, "    public int Area()", "    /// Area.\n    public int Area()");
    }
    repo.edit("Old.cs", "    public (New, int)[] Pairs()", "    /// Pairs.\n    public (New, int)[] Pairs()");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "Scope.cs").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("Old.Items"), [(4, Resolved), (5, Resolved), (8, Resolved), (9, Resolved)]);
    assert_eq!(lines("New.Items"), [(8, Resolved)]);
    assert_eq!(lines("New.X"), [(4, Resolved), (5, Resolved)]);
    assert!(lines("Old.X").is_empty());
    assert_eq!(lines("Pairs"), [(6, Resolved), (7, Resolved)]);
    assert_eq!(lines("Old.Area"), [(6, NameOnly), (9, Resolved), (13, Resolved), (17, Resolved), (20, NameOnly), (20, Resolved), (24, Resolved), (28, Resolved)]);
    assert_eq!(lines("New.Area"), [(6, NameOnly), (7, Resolved), (12, Resolved), (12, Resolved), (16, Resolved), (20, NameOnly), (23, Resolved), (23, Resolved), (27, Resolved), (27, Resolved)]);
}
