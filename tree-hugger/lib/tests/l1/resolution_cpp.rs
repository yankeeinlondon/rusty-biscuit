//! C++ package resolution through `blast_radius`: the C include proof in
//! C++ translation units, namespace paths, `using`, and members of written
//! classes.

use crate::resolution_support::*;

const POINT_H: &str = "#ifndef POINT_H\n#define POINT_H\nstruct Point { int x; int y; };\nstatic inline int origin(void) { return 0; }\n#endif\n";
const GEO_HPP: &str = "#ifndef GEO_HPP
#define GEO_HPP
#include \"point.h\"
namespace geo {
inline int area(int w) { return w * w; }
class Shape {
public:
    static int count() { return 0; }
    int size() const { return 1; }
    virtual int draw() { return 2; }
    int w;
};
class Circle : public Shape {
public:
    int radius() const { return 3; }
};
namespace inner { inline int deep() { return 4; } }
int linked(int x);
inline int over(int x) { return x; }
inline int over(double x) { return 1; }
}
#endif
";
const GEO_CPP: &str = "#include \"geo.hpp\"\nint geo::linked(int x) { return x; }\n";

/// A directory package holding `point.h`, `geo.hpp` and `geo.cpp`, plus
/// `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![("point.h", POINT_H), ("geo.hpp", GEO_HPP), ("geo.cpp", GEO_CPP)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_area(repo: &Repo) {
    repo.edit("geo.hpp", "return w * w;", "return w + w;");
}

/// Each evidence site of the seed as `Tier Kind written@line:column[ (limit)]`.
/// Every evidence site of the seed as `Tier site`, without owners.
fn evidence(report: &tree_hugger::BlastRadiusReport, name: &str) -> Vec<String> {
    dependents(report, name)
        .iter()
        .flat_map(|line| {
            let (head, sites) = line.split_once(" — ").expect("a dependent line");
            let tier = head.split(' ').next().unwrap_or_default().to_string();
            sites.split(", ").map(move |site| format!("{tier} {site}")).collect::<Vec<_>>()
        })
        .collect()
}

#[test]
fn cpp_qualified_namespace_paths_are_resolved() {
    let repo = package(&[(
        "use.cpp",
        "#include \"geo.hpp\"\nint direct() { return geo::area(1); }\nint nested() { return geo::inner::deep(); }\nint rooted() { return ::geo::area(2); }\nint outside() { return std::area(3); }\n",
    )]);
    edit_area(&repo);
    repo.edit("geo.hpp", "return 4;", "return 5;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::area"), [
        "Resolved use.cpp#direct — Call geo::area@2:28",
        "Resolved use.cpp#rooted — Call ::geo::area@4:30",
    ]);
    assert_eq!(route(&report, "geo::area", "use.cpp", "direct"), ["Import use.cpp:1"]);
    assert_eq!(dependents(&report, "geo::inner::deep"), ["Resolved use.cpp#nested — Call geo::inner::deep@3:35"]);
}

#[test]
fn cpp_using_declarations_and_directives() {
    let repo = package(&[
        ("named.cpp", "#include \"geo.hpp\"\nusing geo::area;\nint named() { return area(2); }\n"),
        (
            "directive.cpp",
            "#include \"geo.hpp\"\nusing namespace geo;\nint directive() { return area(3); }\nint hidden(int area) { return area; }\n",
        ),
        ("fwd.hpp", "#include \"geo.hpp\"\nusing geo::area;\n"),
        ("forwarded.cpp", "#include \"fwd.hpp\"\nint forwarded() { return area(4); }\n"),
        ("scoped.cpp", "#include \"geo.hpp\"\nnamespace app {\nusing geo::area;\nint scoped() { return area(5); }\n}\nint outer() { return area(6); }\n"),
        ("clash.cpp", "#include \"geo.hpp\"\nusing namespace geo;\nint area(int w);\nint clash() { return area(7); }\n"),
        ("cond.cpp", "#include \"geo.hpp\"\n#ifdef GEO\nusing geo::area;\n#endif\nint cond() { return area(8); }\n"),
    ]);
    edit_area(&repo);
    let report = run(repo.path());
    // Each named `using` statement reads `geo::area` itself.
    let found = dependents(&report, "geo::area");
    for using in ["Resolved named.cpp#[1:4] — Usage geo::area@2:12", "Resolved fwd.hpp#[1:3] — Usage geo::area@2:12"] {
        assert!(found.contains(&using.to_string()), "{found:#?}");
    }
    // A parameter hides the directive's name.
    assert!(!found.iter().any(|line| line.contains("#hidden")), "{found:#?}");
    let calls: Vec<&String> = found.iter().filter(|line| line.contains("— Call")).collect();
    assert_eq!(calls, [
        "Resolved directive.cpp#directive — Call area@3:26",
        "Resolved forwarded.cpp#forwarded — Call area@2:26",
        "Resolved named.cpp#named — Call area@3:22",
        "Resolved scoped.cpp#app::scoped — Call area@4:23",
        "NameOnly clash.cpp#clash — Call area@4:22 (ambiguous_binding)",
        "NameOnly cond.cpp#cond — Call area@5:21 (conditional_declaration)",
        "NameOnly scoped.cpp#outer — Call area@6:22 (unsupported_form)",
    ]);
    assert_eq!(route(&report, "geo::area", "named.cpp", "named"), ["Import named.cpp:2", "Import named.cpp:1"]);
    assert_eq!(route(&report, "geo::area", "directive.cpp", "directive"), ["Glob directive.cpp:2", "Import directive.cpp:1"]);
    assert_eq!(route(&report, "geo::area", "forwarded.cpp", "forwarded"), [
        "Import forwarded.cpp:1",
        "Reexport fwd.hpp:2",
        "Import fwd.hpp:1",
    ]);
}

#[test]
fn cpp_members_of_written_classes() {
    let repo = package(&[(
        "members.cpp",
        "#include \"geo.hpp\"
int counted() { return geo::Shape::count(); }
int value(geo::Shape s) { return s.size(); }
int pointer(geo::Shape *p) { return p->size(); }
int virtual_call(geo::Shape s) { return s.draw(); }
int inherited(geo::Circle c) { return c.size(); }
int deduced() { auto s = geo::Shape(); return s.size(); }
int field(geo::Shape s) { return s.w; }
",
    )]);
    repo.edit("geo.hpp", "return 0; }\n    int size", "return 9; }\n    int size");
    repo.edit("geo.hpp", "return 1; }\n    virtual", "return 8; }\n    virtual");
    repo.edit("geo.hpp", "return 2; }\n    int w;", "return 7; }\n    long w;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::Shape::count"), ["Resolved members.cpp#counted — Call geo::Shape::count@2:36"]);
    assert_eq!(dependents(&report, "geo::Shape::size"), [
        "Resolved members.cpp#value — Call s.size@3:36",
        "Resolved members.cpp#pointer — Call p->size@4:40",
        "NameOnly members.cpp#inherited — Call c.size@6:41 (unmodeled_scope_rule)",
        "NameOnly members.cpp#deduced — Call s.size@7:49 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "geo::Shape::draw"), [
        "NameOnly members.cpp#virtual_call — Call s.draw@5:43 (multiple_member_candidates)",
    ]);
    assert_eq!(evidence(&report, "geo::Shape::w"), ["Resolved Usage s.w@8:36"]);
    assert_eq!(field_accesses(&report, "geo::Shape::w"), ["s.w@8:36 Read"]);
    assert_eq!(field_accesses(&report, "geo::Shape::size")[0], "s.size@3:36 -", "a method call is no field use");
}

#[test]
fn cpp_overloads_adl_and_templates_are_limited() {
    let repo = package(&[
        ("over.cpp", "#include \"geo.hpp\"\nint over_call() { return geo::over(1); }\n"),
        ("adl.cpp", "#include \"geo.hpp\"\nstatic int area(int w) { return w; }\nint adl() { return area(1); }\n"),
        (
            "tpl.cpp",
            "#include \"geo.hpp\"\nusing namespace geo;\ntemplate <class T> int tpl(T t) { return area(t); }\nint plain() { return area(2); }\n",
        ),
    ]);
    edit_area(&repo);
    repo.edit("geo.hpp", "return x; }\ninline", "return -x; }\ninline");
    let report = run(repo.path());
    // `adl.cpp`'s own `area` is the ordinary lookup's binding, but
    // argument-dependent lookup could still add `geo::area`.
    assert_eq!(dependents(&report, "geo::area"), [
        "Resolved tpl.cpp#plain — Call area@4:22",
        "NameOnly adl.cpp#adl — Call area@3:20 (ambiguous_binding)",
        "NameOnly tpl.cpp#tpl — Call area@3:42 (unsupported_form)",
    ]);
    let over = dependents(&report, "over");
    assert_eq!(over, ["NameOnly over.cpp#over_call — Call geo::over@2:31 (multiple_member_candidates)"]);
}

#[test]
fn cpp_adl_alternative_limits_a_free_function() {
    let repo = package(&[("adl.cpp", "#include \"geo.hpp\"\nstatic int area(int w) { return w; }\nint adl() { return area(1); }\n")]);
    repo.edit("adl.cpp", "return w; }", "return -w; }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "area"), ["NameOnly adl.cpp#adl — Call area@3:20 (ambiguous_binding)"]);
}

#[test]
fn cpp_declaration_with_separate_definition_is_limited() {
    let repo = package(&[
        ("use.cpp", "#include \"geo.hpp\"\nint call() { return geo::linked(1); }\n"),
        ("out.cpp", "#include \"geo.hpp\"\nint geo::Shape::later() { return area(1); }\n"),
    ]);
    repo.edit("geo.hpp", "int linked(int x);", "int linked(long x);");
    edit_area(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::linked"), ["NameOnly use.cpp#call — Call geo::linked@2:26 (unsupported_form)"]);
    // A name read in an out-of-line member body may be a class member.
    let found = dependents(&report, "geo::area");
    assert!(found.iter().any(|line| line.ends_with("Call area@2:34 (unmodeled_scope_rule)")), "{found:#?}");
}

#[test]
fn cpp_namespace_alias_is_limited() {
    let repo = package(&[("alias.cpp", "#include \"geo.hpp\"\nnamespace g = geo;\nint aliased() { return g::area(1); }\n")]);
    edit_area(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::area"), ["NameOnly alias.cpp#aliased — Call g::area@3:27 (unsupported_form)"]);
}

#[test]
fn cpp_includes_a_c_header() {
    let repo = package(&[
        ("use.cpp", "#include \"point.h\"\nint start() { return origin(); }\nint px(struct Point p) { return p.x; }\n"),
        ("use.c", "#include \"point.h\"\nint begin(void) { return origin(); }\n"),
    ]);
    repo.edit("point.h", "return 0;", "return 1;");
    repo.edit("point.h", "int x;", "long x;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "origin"), [
        "Resolved use.c#begin — Call origin@2:26",
        "Resolved use.cpp#start — Call origin@2:22",
    ]);
    assert_eq!(evidence(&report, "Point.x"), ["Resolved Usage p.x@3:35"]);
}

#[test]
fn cpp_removed_member_is_dangling() {
    let repo = package(&[("members.cpp", "#include \"geo.hpp\"\nint value(geo::Shape s) { return s.size(); }\n")]);
    repo.edit("geo.hpp", "    int size() const { return 1; }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::Shape::size"), ["Resolved dangling members.cpp#value — Call s.size@2:36"]);
}

#[test]
fn cpp_written_base_class_is_resolved() {
    let repo = package(&[(
        "square.cpp",
        "#include \"geo.hpp\"\nclass Square : public geo::Shape {};\nnamespace geo {\nclass Disc : public Shape {};\n}\n",
    )]);
    repo.edit("geo.hpp", "class Shape {", "class alignas(8) Shape {");
    let report = run(repo.path());
    let found = evidence(&report, "geo::Shape");
    // A qualified base is a relation like an unqualified one.
    for site in ["Resolved Extends geo::Shape@2:28", "Resolved Extends Shape@4:21"] {
        assert!(found.contains(&site.to_string()), "{found:#?}");
    }
}

/// The C++ form of the unreadable intermediate header: a qualified call.
#[test]
fn cpp_unreadable_intermediate_header_proves_no_dangling_use() {
    let repo = Repo::committed(&[
        ("api.hpp", "namespace geo {\ninline int gone() { return 1; }\n}\n"),
        ("mid.hpp", "#include \"api.hpp\"\n"),
        ("main.cpp", "#include \"mid.hpp\"\n\nint run() {\n    return geo::gone();\n}\n"),
    ]);
    repo.remove("api.hpp");
    repo.unreadable("mid.hpp");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::gone"), ["NameOnly main.cpp#run — Call geo::gone@4:17 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["mid.hpp"]);
}

#[test]
fn cpp_deleted_intermediate_header_leaves_the_use_dangling() {
    let repo = Repo::committed(&[
        ("api.hpp", "namespace geo {\ninline int gone() { return 1; }\n}\n"),
        ("mid.hpp", "#include \"api.hpp\"\n"),
        ("main.cpp", "#include \"mid.hpp\"\n\nint run() {\n    return geo::gone();\n}\n"),
    ]);
    repo.remove("api.hpp");
    repo.remove("mid.hpp");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::gone"), ["Resolved dangling main.cpp#run — Call geo::gone@4:17"]);
}

#[test]
fn cpp_uppercase_aliases_keep_their_limit() {
    let repo = package(&[(
        "alias.cpp",
        "#include \"geo.hpp\"\nnamespace G = geo;\nusing S = geo::Shape;\nint aliased() { return G::area(1) + S::count(); }\nclass Sq : public G::Shape {};\n",
    )]);
    edit_area(&repo);
    repo.edit("geo.hpp", "return 0; }\n    int size", "return 9; }\n    int size");
    repo.edit("geo.hpp", "class Shape {", "class alignas(8) Shape {");
    let report = run(repo.path());
    assert_eq!(evidence(&report, "geo::area"), ["NameOnly Call G::area@4:27 (unsupported_form)"]);
    assert_eq!(evidence(&report, "geo::Shape::count"), ["NameOnly Call S::count@4:40 (unsupported_form)"]);
    assert_eq!(evidence(&report, "geo::Shape"), [
        "Established Extends Shape@13:23",
        "Resolved Usage geo::Shape@3:16",
        "NameOnly Extends G::Shape@5:22 (unsupported_form)",
    ]);
}

/// R4-F1.6, C++: the recovered intermediate header limits a qualified call.
#[test]
fn cpp_recovered_intermediate_header_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            Repo::committed(&[
                ("api.hpp", "namespace geo {\ninline int gone() { return 1; }\n}\n"),
                ("mid.hpp", "#include \"api.hpp\"\n"),
                ("main.cpp", "#include \"mid.hpp\"\n\nint run() {\n    return geo::gone();\n}\n"),
            ])
        },
        "mid.hpp",
        "int writing(\n",
        |repo| repo.remove("api.hpp"),
        "geo::gone",
        &["NameOnly main.cpp#run — Call geo::gone@4:17 (incomplete_sources)".to_string()],
    );
}

#[test]
fn r6_f1_cpp_block_using_limits_unqualified_lookup_only() {
    let repo = package(&[(
        "use.cpp",
        "#include \"geo.hpp\"\nint run() {\n    using namespace geo;\n    return area(2) + geo::area(3);\n}\n",
    )]);
    edit_area(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo::area"), [
        "Resolved use.cpp#run — Call geo::area@4:27",
        "NameOnly use.cpp#run — Call area@4:12 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn review7_scope_cpp_range_and_condition_initializers_have_separate_scopes() {
    use tree_hugger::package::references::Tier::Resolved;
    let repo = Repo::committed(&[
        ("model.hpp", r#"struct New {
    int items[1];
    explicit operator bool() const { return false; }
};
struct Old { New items[1]; };
"#),
        ("scope.cpp", r#"#include "model.hpp"
int run(Old p) {
    int count = 0;
    for (New& p : p.items) count += p.items[0];
    for (New& other : p.items) count += other.items[0];
    for (New p{1}; auto i : p.items) count += i;
    if (New p{1}; p.items[0]) count += p.items[0]; else count += p.items[0];
    if (New p{1}) count += p.items[0];
    while (New p{1}) count += p.items[0];
    switch (New p{1}; p.items[0]) { default: count += p.items[0]; }
    return count + sizeof(p.items);
}
"#),
    ]);
    repo.edit("model.hpp", "    int items[1];", "    /** New items. */\n    int items[1];");
    repo.edit("model.hpp", "New items[1];", "/** Old items. */\n    New items[1];");
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "scope.cpp").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("Old::items"), [(4, Resolved), (5, Resolved), (11, Resolved)]);
    assert_eq!(lines("New::items"), [
        (4, Resolved), (5, Resolved), (6, Resolved), (7, Resolved), (7, Resolved), (7, Resolved),
        (8, Resolved), (9, Resolved), (10, Resolved), (10, Resolved),
    ]);
}
