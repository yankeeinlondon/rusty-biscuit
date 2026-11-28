//! C package resolution through `blast_radius`: textual includes, block
//! scopes, prototypes and fields through written tagged struct types.

use crate::resolution_support::*;

const POINT_H: &str =
    "#ifndef POINT_H\n#define POINT_H\nstruct Point { int x; int y; };\nstatic inline int origin(void) { return 0; }\n#endif\n";
const ADD_H: &str = "#ifndef ADD_H\n#define ADD_H\n#include \"geometry/point.h\"\nstruct Counter { int hits; struct Point origin; };\nint add(int a, int b);\nstatic inline int twice(int x) { return x + x; }\n#endif\n";
const ADD_C: &str = "#include \"add.h\"\nint add(int a, int b) { return a + b; }\nint again(void) { return add(1, 1); }\n";

/// A directory package holding `add.h`, `add.c` and `geometry/point.h`,
/// plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![("geometry/point.h", POINT_H), ("add.h", ADD_H), ("add.c", ADD_C)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

/// Each evidence site of the seed as `Tier Kind written@line:column[ (limit)]`,
/// in report order, without owners (`c_member_evidence_is_owned_by_its_function`
/// checks those).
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

/// The routes of every evidence site of the seed, in report order.
fn routes(report: &tree_hugger::BlastRadiusReport, name: &str) -> Vec<Vec<String>> {
    let found = symbol(report, name).dependents.as_ref().expect("dependents were searched");
    found
        .dependents
        .iter()
        .flat_map(|dependent| &dependent.evidence)
        .map(|site| {
            site.route
                .iter()
                .map(|step| format!("{:?} {}:{}", step.kind, tree_hugger::portable_relative(&step.path, &report.root), step.span.start.line))
                .collect()
        })
        .collect()
}

fn edit_twice(repo: &Repo) {
    repo.edit("add.h", "return x + x;", "return 2 * x;");
}

#[test]
fn c_quoted_include_call_is_resolved() {
    let repo = package(&[("main.c", "#include \"add.h\"\n\nint run(void) {\n    return twice(2);\n}\n")]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved main.c#run — Call twice@4:12"]);
    assert_eq!(route(&report, "twice", "main.c", "run"), ["Import main.c:1"]);
}

#[test]
fn c_recursive_include_is_followed() {
    let repo = package(&[("main.c", "#include \"add.h\"\n\nint start(void) {\n    return origin();\n}\n")]);
    repo.edit("geometry/point.h", "return 0;", "return 1;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "origin"), ["Resolved main.c#start — Call origin@4:12"]);
    assert_eq!(route(&report, "origin", "main.c", "start"), ["Import main.c:1", "Import add.h:3"]);
}

#[test]
fn c_block_scopes_shadow_header_names() {
    let repo = package(&[(
        "main.c",
        "#include \"add.h\"\n\nint param(int twice) {\n    return twice;\n}\n\nint block(void) {\n    { int twice = 1; return twice; }\n}\n\nint kept(void) {\n    return twice(3);\n}\n",
    )]);
    edit_twice(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved main.c#kept — Call twice@12:12"]);
}

#[test]
fn c_prototype_is_not_linked_to_its_definition() {
    let repo = package(&[("main.c", "#include \"add.h\"\n\nint sum(void) {\n    return add(1, 2);\n}\n")]);
    repo.edit("add.c", "return a + b;", "return b + a;");
    let report = run(repo.path());
    // The definition's own file sees the definition; the includer sees only
    // the header prototype, and linking it to `add.c` is not proven.
    assert_eq!(dependents(&report, "add"), [
        "Established add.c#again — Call add@3:26",
        "NameOnly main.c#sum — Call add@4:12 (unsupported_form)",
    ]);
}

#[test]
fn c_static_function_of_another_file_is_excluded() {
    let repo = Repo::committed(&[
        ("other.c", "static int helper(void) { return 1; }\nint user(void) { return helper(); }\n"),
        ("main.c", "int helper(void);\nint run(void) { return helper(); }\nint helper(void) { return 2; }\n"),
    ]);
    repo.edit("other.c", "return 1;", "return 3;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "helper"), ["Established other.c#user — Call helper@2:25"]);
}

#[test]
fn c_angle_and_include_path_headers_are_limited() {
    let util = "static inline int util(void) { return 1; }\n";
    let repo = Repo::committed(&[
        ("lib/util.h", util),
        ("angle.c", "#include <util.h>\nint a(void) { return util(); }\n"),
        ("flags.c", "#include \"util.h\"\nint b(void) { return util(); }\n"),
        ("relative.c", "#include \"lib/util.h\"\nint c(void) { return util(); }\n"),
        ("system.c", "#include <stdio.h>\nint d(void) { return util(); }\n"),
    ]);
    repo.edit("lib/util.h", "return 1;", "return 2;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "util"), [
        "Resolved relative.c#c — Call util@2:22",
        "NameOnly angle.c#a — Call util@2:22 (ambiguous_module_route)",
        "NameOnly flags.c#b — Call util@2:22 (ambiguous_module_route)",
    ]);
}

#[test]
fn c_conditional_computed_and_macro_routes_are_limited() {
    let repo = Repo::committed(&[
        ("util.h", "#ifndef UTIL_H\n#define UTIL_H\nstatic inline int util(void) { return 1; }\n#ifdef FAST\nstatic inline int fast(void) { return 1; }\n#endif\n#endif\n"),
        ("cond.c", "#ifdef USE_UTIL\n#include \"util.h\"\n#endif\nint a(void) { return util(); }\n"),
        ("computed.c", "#define HEADER \"util.h\"\n#include HEADER\nint b(void) { return util(); }\n"),
        ("macro.c", "#include \"util.h\"\n#define CALL(f) f()\nint c(void) { return CALL(util); }\nint d(void) { return fast(); }\n"),
        ("undef.c", "#include \"util.h\"\n#undef util\nint e(void) { return util(); }\n"),
    ]);
    repo.edit("util.h", "return 1; }\n#ifdef", "return 2; }\n#ifdef");
    repo.edit("util.h", "fast(void) { return 1; }", "fast(void) { return 2; }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "util"), [
        "NameOnly computed.c#b — Call util@3:22 (dynamic_import)",
        "NameOnly cond.c#a — Call util@4:22 (conditional_declaration)",
        "NameOnly macro.c#c — Usage util@3:27 (unsupported_form)",
        "NameOnly undef.c#e — Call util@3:22 (unmodeled_scope_rule)",
    ]);
    assert_eq!(dependents(&report, "fast"), ["NameOnly macro.c#d — Call fast@4:22 (conditional_declaration)"]);
}

#[test]
fn c_two_visible_definitions_are_ambiguous() {
    let repo = Repo::committed(&[
        ("a.h", "static inline int dup(void) { return 1; }\n"),
        ("b.h", "static inline int dup(void) { return 2; }\n"),
        ("main.c", "#include \"a.h\"\n#include \"b.h\"\nint run(void) { return dup(); }\n"),
    ]);
    repo.edit("a.h", "return 1;", "return 3;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "dup"), ["NameOnly main.c#run — Call dup@3:24 (ambiguous_binding)"]);
}

#[test]
fn c_removed_header_function_is_dangling() {
    let repo = package(&[("main.c", "#include \"add.h\"\n\nint run(void) {\n    return twice(2);\n}\n")]);
    repo.edit("add.h", "static inline int twice(int x) { return x + x; }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "twice"), ["Resolved dangling main.c#run — Call twice@4:12"]);
}

#[test]
fn c_fields_resolve_through_written_tagged_types() {
    let repo = package(&[(
        "fields.c",
        "#include \"add.h\"\n\
         int by_value(struct Point p) { return p.x; }\n\
         int by_pointer(struct Point *p) { return p->x; }\n\
         int by_deref(struct Point *p) { return (*p).x; }\n\
         int nested(struct Counter *c) { return c->origin.x; }\n\
         typedef struct Point Pt;\n\
         int aliased(Pt p) { return p.x; }\n\
         int cast(void *v) { return ((struct Point *)v)->x; }\n\
         int twice_pointed(struct Point **p) { return p->x; }\n\
         int mismatch(struct Point p) { return p->x; }\n",
    )]);
    repo.edit("geometry/point.h", "int x;", "long x;");
    let report = run(repo.path());
    assert_eq!(evidence(&report, "Point.x"), [
        "Resolved Usage p.x@2:41",
        "Resolved Usage p->x@3:45",
        "Resolved Usage (*p).x@4:45",
        "Resolved Usage c->origin.x@5:50",
        "NameOnly Usage p.x@7:30 (unsupported_form)",
        "NameOnly Usage ((struct Point *)v)->x@8:49 (unwritten_receiver_type)",
        "NameOnly Usage p->x@9:49 (unsupported_form)",
        "NameOnly Usage p->x@10:42 (unsupported_form)",
    ]);
    assert_eq!(seed_limits(&report, "Point.x"), ["member_access_unresolved"]);
    let routes = routes(&report, "Point.x");
    assert_eq!(routes[0], ["Import fields.c:1", "Import add.h:3"]);
}

/// A C function record's declaration span is its declarator; member
/// evidence in the body still belongs to the function.
#[test]
fn c_member_evidence_is_owned_by_its_function() {
    let repo = package(&[("fields.c", "#include \"add.h\"\nint by_value(struct Point p) {\n    return p.x;\n}\n")]);
    repo.edit("geometry/point.h", "int x;", "long x;");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point.x"), ["Resolved fields.c#by_value — Usage p.x@3:14"]);
}

#[test]
fn c_function_pointer_field_call_is_resolved() {
    let repo = Repo::committed(&[
        ("ops.h", "struct Ops { int (*cb)(void); };\n"),
        ("main.c", "#include \"ops.h\"\nint call(struct Ops *o) { return o->cb(); }\nint loose(void *o) { return cb(); }\n"),
    ]);
    repo.edit("ops.h", "int (*cb)(void);", "int (*cb)(int);");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Ops.cb"), ["Resolved main.c#call — Call o->cb@2:37"]);
    // A called field is a call, not a field use.
    assert_eq!(field_accesses(&report, "Ops.cb"), ["o->cb@2:37 -"]);
}

/// `main.c` reaches `gone` through `mid.h`; `api.h` is deleted and the
/// intermediate header cannot be read, so no include route is proven.
#[test]
fn c_unreadable_intermediate_header_proves_no_dangling_use() {
    let repo = Repo::committed(&[
        ("api.h", "static inline int gone(void) { return 1; }\n"),
        ("mid.h", "#include \"api.h\"\n"),
        ("main.c", "#include \"mid.h\"\n\nint run(void) {\n    return gone();\n}\n"),
    ]);
    repo.remove("api.h");
    repo.unreadable("mid.h");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["NameOnly main.c#run — Call gone@4:12 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["mid.h"]);
}

#[test]
fn c_deleted_intermediate_header_leaves_the_use_dangling() {
    let repo = Repo::committed(&[
        ("api.h", "static inline int gone(void) { return 1; }\n"),
        ("mid.h", "#include \"api.h\"\n"),
        ("main.c", "#include \"mid.h\"\n\nint run(void) {\n    return gone();\n}\n"),
    ]);
    repo.remove("api.h");
    repo.remove("mid.h");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "gone"), ["Resolved dangling main.c#run — Call gone@4:12"]);
}

/// Every C field-use form carries its role: a read, an assignment, an
/// increment and a compound assignment through `.`, `->` and `(*p).`, and
/// the inner field of a nested access, which is a read of `origin`.
#[test]
fn c_field_uses_carry_their_role() {
    let repo = package(&[(
        "fields.c",
        "#include \"add.h\"\n\
         void set(struct Point *p) { p->x = 1; p->x++; (*p).x += 2; }\n\
         int get(struct Point p) { return p.x; }\n\
         void reset(struct Counter *c) { c->origin.x = 0; }\n",
    )]);
    repo.edit("geometry/point.h", "int x;", "long x;");
    repo.edit("add.h", "struct Point origin;", "const struct Point origin;");
    let report = run(repo.path());
    assert_eq!(field_accesses(&report, "Point.x"), [
        "p->x@2:32 Write",
        "p->x@2:42 Write",
        "(*p).x@2:52 Write",
        "p.x@3:36 Read",
        "c->origin.x@4:43 Write",
    ]);
    assert_eq!(field_accesses(&report, "Counter.origin"), ["c->origin@4:36 Read"]);
}

/// R4-F1.6: the intermediate header keeps its include but parsed with
/// recovery; the current lookup's "no target" is no proof, and the base
/// route through it proves nothing either.
#[test]
fn c_recovered_intermediate_header_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            Repo::committed(&[
                ("api.h", "static inline int gone(void) { return 1; }\n"),
                ("mid.h", "#include \"api.h\"\n"),
                ("main.c", "#include \"mid.h\"\n\nint run(void) {\n    return gone();\n}\n"),
            ])
        },
        "mid.h",
        "int writing(\n",
        |repo| repo.remove("api.h"),
        "gone",
        &["NameOnly main.c#run — Call gone@4:12 (incomplete_sources)".to_string()],
    );
}
