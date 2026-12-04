//! Go package resolution through `blast_radius`.

use crate::resolution_support::*;

const GO_MOD: (&str, &str) = ("go.mod", "module example.com/demo\n\ngo 1.22\n");
const POINT: &str = "package geo\n\ntype Point struct {\n\tX int\n\tY int\n}\n\nfunc (p Point) Norm() int { return p.X + p.Y }\n\nfunc Add(a, b int) int { return a + b }\n\nconst Max = 3\n\ntype Shape interface{ Area() int }\n\ntype ID int\n";

/// A module `example.com/demo` holding `geo/point.go`, plus `extra`.
fn module(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![GO_MOD, ("geo/point.go", POINT)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_add(repo: &Repo) {
    repo.edit("geo/point.go", "return a + b", "return b + a");
}

/// Each configuration limit as `file pointer line:column reason`.
fn report_config_limits(report: &tree_hugger::BlastRadiusReport) -> Vec<String> {
    report
        .coverage
        .config_limits
        .iter()
        .map(|limit| {
            let at = limit.location.map(|at| format!("{}:{}", at.line, at.column)).unwrap_or_default();
            format!("{} {} {at} {}", limit.path.file_name().unwrap().to_string_lossy(), limit.pointer, limit.reason)
        })
        .collect()
}

#[test]
fn go_same_package_call_is_resolved() {
    let repo = module(&[("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n")]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["Resolved geo/twice.go#geo.Twice — Call Add@3:32"]);
    assert_eq!(route(&report, "Add", "geo/twice.go", "geo.Twice"), ["Module geo/point.go:1"]);
}

#[test]
fn go_named_and_aliased_imports_are_resolved() {
    let repo = module(&[(
        "app/use.go",
        "package app\n\nimport (\n\t\"fmt\"\n\t\"example.com/demo/geo\"\n\tg \"example.com/demo/geo\"\n)\n\nfunc Run() int {\n\tfmt.Println(geo.Max)\n\treturn geo.Add(1, 2) + g.Add(3, 4)\n}\n",
    )]);
    edit_add(&repo);
    repo.edit("geo/point.go", "const Max = 3", "const Max = 4");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["Resolved app/use.go#app.Run — Call geo.Add@11:13, Call g.Add@11:27"]);
    assert_eq!(route(&report, "Add", "app/use.go", "app.Run"), ["Import app/use.go:5"]);
    // A package-qualified value is a file-local occurrence, not a field use.
    assert_eq!(dependents(&report, "Max"), ["Resolved app/use.go#app.Run — Usage geo.Max@10:18"]);
}

#[test]
fn go_shadowing_and_package_names_exclude_uses() {
    let repo = module(&[(
        "geo/other.go",
        "package geo\n\nfunc Param(Add func(int, int) int) int { return Add(1, 2) }\n\nfunc Later() int {\n\tx := Add(1, 2)\n\tAdd := func(a, b int) int { return a }\n\treturn x + Add(3, 4)\n}\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["Resolved geo/other.go#geo.Later — Call Add@6:7"]);
}

#[test]
fn go_exported_alias_preserves_identity() {
    let repo = module(&[
        ("api/api.go", "package api\n\nimport \"example.com/demo/geo\"\n\ntype Key = geo.ID\n\nvar Copy = geo.Max\n"),
        (
            "app/use.go",
            "package app\n\nimport \"example.com/demo/api\"\n\nfunc Make(k api.Key) api.Key { return k }\n\nfunc Read() int { return api.Copy }\n",
        ),
    ]);
    repo.edit("geo/point.go", "type ID int", "type ID int64");
    repo.edit("geo/point.go", "const Max = 3", "const Max = 4");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo.ID"), [
        // An alias's right-hand side is the alias declaration's.
        "Resolved api/api.go#api.Key — Usage geo.ID@5:16",
        "Resolved app/use.go#app.Make — Usage api.Key@5:17, Usage api.Key@5:26",
    ]);
    assert_eq!(route(&report, "geo.ID", "app/use.go", "app.Make"), ["Import app/use.go:3", "Reexport api/api.go:5"]);
    // A value copy is a declaration of its own: only its initializer reads
    // `Max`. A `var` record spans its name alone, so no declaration encloses
    // the initializer and it stays file-level code.
    assert_eq!(dependents(&report, "geo.Max"), ["Resolved api/api.go#[1:8] — Usage geo.Max@7:16"]);
}

#[test]
fn go_members_from_written_types() {
    let repo = module(&[(
        "app/use.go",
        "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Typed(p geo.Point) int { return p.X + p.Norm() }\n\nfunc Literal() int {\n\tq := &geo.Point{X: 1}\n\treturn q.X\n}\n\nfunc Declared() int {\n\tvar r geo.Point\n\treturn r.X\n}\n\nfunc Untyped() int {\n\ts := make()\n\treturn s.X\n}\n\nfunc make() geo.Point { return geo.Point{} }\n",
    )]);
    repo.edit("geo/point.go", "\tX int\n", "\tX int64\n");
    repo.edit("geo/point.go", "return p.X + p.Y", "return p.Y + p.X");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo.Point.X"), [
        "Established geo/point.go#geo.Point.Norm — Usage p.X@8:44",
        "Resolved app/use.go#app.Typed — Usage p.X@5:40",
        // A literal key is written with its struct: it is a field use.
        "Resolved app/use.go#app.Literal — Usage geo.Point{X@8:18, Usage q.X@9:11",
        "Resolved app/use.go#app.Declared — Usage r.X@14:11",
        "NameOnly app/use.go#app.Untyped — Usage s.X@19:11 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "geo.Point.Norm"), ["Resolved app/use.go#app.Typed — Call p.Norm@5:46"]);
}

#[test]
fn go_member_limits() {
    let repo = module(&[(
        "app/use.go",
        "package app\n\nimport \"example.com/demo/geo\"\n\ntype Circle struct {\n\tgeo.Point\n}\n\nfunc Embedded(c Circle) int { return c.Norm() }\n\nfunc Dispatch(s geo.Shape) int { return s.Norm() }\n",
    )]);
    repo.edit("geo/point.go", "return p.X + p.Y", "return p.Y + p.X");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "geo.Point.Norm"), [
        "NameOnly app/use.go#app.Embedded — Call c.Norm@9:40 (unsupported_form)",
        "NameOnly app/use.go#app.Dispatch — Call s.Norm@11:43 (multiple_member_candidates)",
    ]);
}

#[test]
fn go_limited_import_forms() {
    let repo = module(&[
        ("app/dot.go", "package app\n\nimport . \"example.com/demo/geo\"\n\nfunc Dot() int { return Add(1, 2) }\n"),
        (
            "app/outside.go",
            "package app\n\nimport og \"github.com/other/geo\"\n\nfunc Outside() int { return og.Add(1, 2) }\n",
        ),
        ("app/std.go", "package app\n\nimport \"math\"\n\nfunc Std() float64 { return math.Add(1, 2) }\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), [
        "NameOnly app/dot.go#app.Dot — Call Add@5:25 (unsupported_form)",
        "NameOnly app/outside.go#app.Outside — Call og.Add@5:32 (outside_scope)",
    ]);
}

#[test]
fn go_platform_and_build_tag_files_are_conditional() {
    let repo = module(&[
        ("geo/sub_linux.go", "package geo\n\nfunc Sub(a, b int) int { return a - b }\n"),
        ("geo/sub_other.go", "//go:build !linux\n\npackage geo\n\nfunc Sub(a, b int) int { return b - a }\n"),
        ("geo/use.go", "package geo\n\nfunc UseSub() int { return Sub(1, 2) }\n"),
    ]);
    repo.edit("geo/sub_linux.go", "return a - b", "return a - b - 0");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Sub"), ["NameOnly geo/use.go#geo.UseSub — Call Sub@3:28 (conditional_declaration)"]);
}

#[test]
fn go_replace_directive_limits_its_routes() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\nreplace example.com/demo/geo => ../fork/geo\n"),
        ("geo/point.go", POINT),
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["NameOnly app/use.go#app.Run — Call geo.Add@5:29 (unsupported_config)"]);
    assert!(report_config_limits(&report).is_empty());
}

#[test]
fn go_removed_declaration_is_dangling() {
    let repo = module(&[
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
        ("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n"),
    ]);
    repo.edit("geo/point.go", "func Add(a, b int) int { return a + b }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), [
        "Resolved dangling app/use.go#app.Run — Call geo.Add@5:29",
        "Resolved dangling geo/twice.go#geo.Twice — Call Add@3:32",
    ]);
}

#[test]
fn go_without_go_mod_resolves_only_its_directory() {
    let repo = Repo::committed(&[
        ("geo/point.go", POINT),
        ("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n"),
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), [
        "Resolved geo/twice.go#geo.Twice — Call Add@3:32",
        "NameOnly app/use.go#app.Run — Call geo.Add@5:29 (module_not_in_tree)",
    ]);
    assert!(report_config_limits(&report).is_empty());
}

#[test]
fn go_invalid_go_mod_disables_resolution() {
    for (manifest, limit) in [
        ("module example.com/demo\nmodule example.com/other\n", "go.mod module 2:1 go.mod repeats the `module` directive at 2:1"),
        (
            "module example.com/demo extra // note\n",
            "go.mod module 1:25 go.mod has a trailing token after a single-argument directive at 1:25",
        ),
    ] {
        let repo = Repo::committed(&[
            ("go.mod", manifest),
            ("geo/point.go", POINT),
            ("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n"),
        ]);
        edit_add(&repo);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "Add"), ["NameOnly geo/twice.go#geo.Twice — Call Add@3:32 (unsupported_config)"]);
        assert_eq!(seed_limits(&report, "Add"), ["resolver_config_limited"]);
        assert_eq!(report_config_limits(&report), [limit]);
    }
}

/// Another source of the package cannot be read: it might declare the
/// removed name again, so nothing is proven dangling.
#[test]
fn go_unreadable_package_source_proves_no_dangling_use() {
    let repo = module(&[
        ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
        ("geo/more.go", "package geo\n\nfunc More() int { return 1 }\n"),
    ]);
    repo.edit("geo/point.go", "func Add(a, b int) int { return a + b }\n", "");
    repo.unreadable("geo/more.go");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["NameOnly app/use.go#app.Run — Call geo.Add@5:29 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["geo/more.go"]);
}

/// Nor is a current target in another file proven beside it: the
/// unreadable source might hold a competing declaration.
#[test]
fn go_unreadable_package_source_withholds_cross_file_targets() {
    let repo = module(&[
        ("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n"),
        ("geo/more.go", "package geo\n\nfunc More() int { return 1 }\n"),
    ]);
    edit_add(&repo);
    repo.unreadable("geo/more.go");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["NameOnly geo/twice.go#geo.Twice — Call Add@3:32 (incomplete_sources)"]);
}

/// A package source whose declaration syntax parsed only with recovery
/// may hold the competing declaration being written (`const Add =`), and
/// a Go route does not name the package's other files, so a cross-file
/// target is not proven beside it.
#[test]
fn go_recovered_package_source_withholds_cross_file_targets() {
    let repo = module(&[
        ("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n"),
        ("geo/more.go", "package geo\n\nconst (\n\tAdd =\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["NameOnly geo/twice.go#geo.Twice — Call Add@3:32 (incomplete_sources)"]);
    assert_eq!(limited_files(&report), ["geo/more.go"]);
}

/// Every Go field-use form carries its role: a read, a write, an increment
/// and a compound write through a selector, and a struct literal's key. A
/// key of a named map type is a value read, never the field's evidence; a
/// package-qualified value and a method call are no field uses.
#[test]
fn go_field_uses_carry_their_role() {
    let repo = module(&[(
        "app/use.go",
        "package app\n\nimport \"example.com/demo/geo\"\n\ntype M map[string]int\n\nconst X = \"x\"\n\nfunc Write(p geo.Point) int {\n\tp.X = 1\n\tp.X++\n\tp.X += 2\n\treturn p.Norm() + geo.Max\n}\n\nfunc Keys() int {\n\tm := M{X: 1}\n\tq := geo.Point{X: 2}\n\treturn m[X] + q.X\n}\n",
    )]);
    repo.edit("geo/point.go", "\tX int\n", "\tX int64\n");
    repo.edit("geo/point.go", "const Max = 3", "const Max = 4");
    let report = run(repo.path());
    assert_eq!(field_accesses(&report, "geo.Point.X"), [
        "p.X@8:38 Read",
        "p.X@10:4 Write",
        "p.X@11:4 Write",
        "p.X@12:4 Write",
        "geo.Point{X@18:17 Initializer",
        "q.X@19:18 Read",
    ]);
    assert_eq!(dependents(&report, "geo.Max"), ["Resolved app/use.go#app.Write — Usage geo.Max@13:24"]);
    assert_eq!(field_accesses(&report, "geo.Max"), ["geo.Max@13:24 -"]);
}

const GEO_TWICE: (&str, &str) = ("geo/twice.go", "package geo\n\nfunc Twice(a int) int { return Add(a, a) }\n");
const APP_USE: (&str, &str) = ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n");

/// `go.mod` documents whose directives keep their shapes.
const VALID_GO_MODS: &[&str] = &[
        "module example.com/demo\n\ngo 1.22\n",
        "module \"example.com/demo\"\n\ngo 1.22\n",
        "// header\nmodule example.com/demo // the module\n\ngo 1.22 // version\n",
        "module example.com/demo\n\nrequire example.com/b v1.0.0 // indirect\n",
        "module example.com/demo\n\nrequire (\n\texample.com/b v1.0.0\n\t\"example.com/c\" v1.0.0\n)\n",
        "module example.com/demo\n\nreplace example.com/other => ../other\n",
        "module example.com/demo\n\nreplace (\n\texample.com/other v1.0.0 => example.com/fork v1.0.1\n)\n",
        "module example.com/demo\n\ngo 1.21.0\n\ntoolchain go1.22.1\n",
        "module example.com/demo\n\ngo 1.21rc1\n\ntoolchain default\n",
        "module example.com/demo\n\nrequire (\n\texample.com/b v0.0.0-20230101000000-abcdef123456\n\texample.com/c v2.0.0+incompatible\n)\n",
];
/// `go.mod` documents with one defect, each with the limit it must report.
const INVALID_GO_MODS: &[(&str, &str)] = &[
        ("go 1.22\n", "go.mod module  go.mod has no `module` directive"),
        ("module \"\"\n", "go.mod module 1:8 go.mod has an invalid module path at 1:8"),
        ("module example.com/demo\n\nreplace example.com/other\n", "go.mod replace 3:9 go.mod has a malformed `replace` entry at 3:9"),
        ("module example.com/demo\n\nrequire example.com/b\n", "go.mod require 3:9 go.mod has a malformed `require` entry at 3:9"),
        ("module example.com/demo\n\nrequire (\n\texample.com/b\n)\n", "go.mod require 4:2 go.mod has a malformed `require` entry at 4:2"),
        ("module example.com/demo\n\nreplace (\n\texample.com/other ../other\n)\n", "go.mod replace 4:2 go.mod has a malformed `replace` entry at 4:2"),
        ("module example.com/demo\n\ngo 1.22 extra\n", "go.mod go 3:9 go.mod has a trailing token after a single-argument directive at 3:9"),
        ("module example.com/demo\n\nrequire (\n", "go.mod require  go.mod has an unbalanced or unexpected directive block"),
        ("module example.com/demo\n\nrequire \"example.com/b v1.0.0\n", "go.mod  3:1 go.mod has a malformed token at 3:1"),
        ("module example.com/demo\n\ngo 1.22\ngo 1.23\n", "go.mod go 4:1 go.mod repeats the `go` directive at 4:1"),
        ("module example.com/demo\n\ntoolchain go1.22.1\ntoolchain go1.22.1\n", "go.mod toolchain 4:1 go.mod repeats the `toolchain` directive at 4:1"),
        ("module example.com/demo\n\ngo sometime\n", "go.mod go 3:4 go.mod has an invalid `go` version at 3:4"),
        ("module example.com/demo\n\ntoolchain stable\n", "go.mod toolchain 3:11 go.mod has an invalid `toolchain` version at 3:11"),
        ("module example.com/demo\n\nrequire example.com/dep banana\n", "go.mod require 3:25 go.mod has an invalid `require` version at 3:25"),
        ("module example.com/demo\n\nrequire (\n\texample.com/dep banana\n)\n", "go.mod require 4:18 go.mod has an invalid `require` version at 4:18"),
        (
            "module example.com/demo\n\nreplace example.com/other => example.com/fork\n",
            "go.mod replace 3:30 go.mod has a `replace` of a module path without a version at 3:30",
        ),
];
/// The most `go.mod` documents one test checks; each builds and reports its
/// own repository.
const GO_MOD_GROUP_SIZE: usize = 5;

/// The `go.mod` validator at the public result: a document whose
/// directives keep their shapes proves the import route (`valid` group);
/// absent, empty, wrong-shape, trailing, block and lexical defects each name
/// their line and column and prove nothing from configuration (`invalid`
/// group).
fn check_go_mod_directive_shapes(valid: Option<usize>, invalid: Option<usize>) {
    let group = |index: usize| index * GO_MOD_GROUP_SIZE;
    for &manifest in valid.into_iter().flat_map(|index| VALID_GO_MODS.iter().skip(group(index)).take(GO_MOD_GROUP_SIZE)) {
        let repo = Repo::committed(&[("go.mod", manifest), ("geo/point.go", POINT), APP_USE]);
        edit_add(&repo);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "Add"), ["Resolved app/use.go#app.Run — Call geo.Add@5:29"], "{manifest}");
        assert!(report_config_limits(&report).is_empty(), "{manifest}");
    }
    for &(manifest, limit) in invalid.into_iter().flat_map(|index| INVALID_GO_MODS.iter().skip(group(index)).take(GO_MOD_GROUP_SIZE)) {
        let repo = Repo::committed(&[("go.mod", manifest), ("geo/point.go", POINT), APP_USE]);
        edit_add(&repo);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "Add"), ["NameOnly app/use.go#app.Run — Call geo.Add@5:29 (unsupported_config)"], "{manifest}");
        assert_eq!(report_config_limits(&report), [limit], "{manifest}");
    }
}

macro_rules! go_mod_shape_tests {
    (valid { $($valid:ident => $vgroup:literal),+ $(,)? } invalid { $($invalid:ident => $igroup:literal),+ $(,)? }) => {
        const VALID_GROUPS: &[usize] = &[$($vgroup),+];
        const INVALID_GROUPS: &[usize] = &[$($igroup),+];
        $(#[test] fn $valid() { check_go_mod_directive_shapes(Some($vgroup), None); })+
        $(#[test] fn $invalid() { check_go_mod_directive_shapes(None, Some($igroup)); })+
    };
}

go_mod_shape_tests! {
    valid {
        go_mod_directive_shapes_prove_configuration_0 => 0,
        go_mod_directive_shapes_prove_configuration_1 => 1,
    }
    invalid {
        go_mod_directive_defects_limit_configuration_proof_0 => 0,
        go_mod_directive_defects_limit_configuration_proof_1 => 1,
        go_mod_directive_defects_limit_configuration_proof_2 => 2,
        go_mod_directive_defects_limit_configuration_proof_3 => 3,
    }
}

#[test]
fn go_mod_directive_shape_tests_cover_every_row() {
    assert_eq!(VALID_GROUPS, (0..VALID_GO_MODS.len().div_ceil(GO_MOD_GROUP_SIZE)).collect::<Vec<_>>());
    assert_eq!(INVALID_GROUPS, (0..INVALID_GO_MODS.len().div_ceil(GO_MOD_GROUP_SIZE)).collect::<Vec<_>>());
}

/// A workspace's `replace` limits exactly the routes it covers, with a
/// located limit; its `use` list alone redirects nothing.
#[test]
fn go_workspace_replace_limits_redirected_routes() {
    let repo = module(&[GEO_TWICE, APP_USE, ("go.work", "go 1.22\n\nuse .\n")]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), [
        "Resolved app/use.go#app.Run — Call geo.Add@5:29",
        "Resolved geo/twice.go#geo.Twice — Call Add@3:32",
    ]);
    assert!(report_config_limits(&report).is_empty());

    repo.write("go.work", "go 1.22\n\nuse .\n\nreplace example.com/demo/geo => ./other\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), [
        "Resolved geo/twice.go#geo.Twice — Call Add@3:32",
        "NameOnly app/use.go#app.Run — Call geo.Add@5:29 (unsupported_config)",
    ]);
    assert_eq!(report_config_limits(&report), [
        "go.work replace 5:9 replaces `example.com/demo/geo` for the workspace, a redirection that is not supported",
    ]);
}

/// Go uses the nearest `go.work` above the module too, up to the checkout.
#[test]
fn go_workspace_above_the_module_is_read() {
    let repo = Repo::committed(&[
        ("svc/go.mod", GO_MOD.1),
        ("svc/geo/point.go", POINT),
        ("svc/app/use.go", APP_USE.1),
        ("go.work", "go 1.22\n\nuse ./svc\n\nreplace example.com/demo/geo v1.0.0 => ../fork\n"),
    ]);
    repo.edit("svc/geo/point.go", "return a + b", "return b + a");
    let report = run(&repo.path().join("svc"));
    assert_eq!(dependents(&report, "Add"), ["NameOnly svc/app/use.go#app.Run — Call geo.Add@5:29 (unsupported_config)"]);
    assert_eq!(report_config_limits(&report), [
        "go.work replace 5:9 replaces `example.com/demo/geo` for the workspace, a redirection that is not supported",
    ]);
}

/// An invalid `go.work`, at the scope root or above it, disables the
/// resolver with its location.
#[test]
fn go_invalid_workspace_disables_resolution() {
    for (path, work, limit) in [
        ("go.work", "go 1.22\n\nreplace example.com/demo/geo\n", "go.work replace 3:9 go.work has a malformed `replace` entry at 3:9"),
        ("go.work", "go 1.22\nuse ./a ./b\n", "go.work use 2:9 go.work has a malformed `use` entry at 2:9"),
        ("go.work", "module example.com/demo\n", "go.work  1:1 go.work has an unknown directive at 1:1"),
        ("../go.work", "use (\n", "go.work use  go.work has an unbalanced or unexpected directive block"),
        ("go.work", "go 1.22\ngo 1.22\n\nuse .\n", "go.work go 2:1 go.work repeats the `go` directive at 2:1"),
        ("go.work", "toolchain go1.22.1\n\nuse .\ntoolchain go1.22.1\n", "go.work toolchain 4:1 go.work repeats the `toolchain` directive at 4:1"),
        ("go.work", "go sometime\n\nuse .\n", "go.work go 1:4 go.work has an invalid `go` version at 1:4"),
        ("../go.work", "toolchain stable\n\nuse ./svc\n", "go.work toolchain 1:11 go.work has an invalid `toolchain` version at 1:11"),
    ] {
        let repo = Repo::committed(&[
            ("svc/go.mod", GO_MOD.1),
            ("svc/geo/point.go", POINT),
            ("svc/geo/twice.go", GEO_TWICE.1),
            (&format!("svc/{path}").replace("svc/../", ""), work),
        ]);
        repo.edit("svc/geo/point.go", "return a + b", "return b + a");
        let report = run(&repo.path().join("svc"));
        assert_eq!(dependents(&report, "Add"), ["NameOnly svc/geo/twice.go#geo.Twice — Call Add@3:32 (unsupported_config)"], "{work}");
        assert_eq!(seed_limits(&report, "Add"), ["resolver_config_limited"], "{work}");
        assert_eq!(report_config_limits(&report), [limit], "{work}");
    }
}

/// The base side captures the same workspace, at the scope root or above
/// it: a removed declaration's uses are searched in the base, so a
/// committed `go.work` removed from the working tree still withholds the
/// dangling proof its `replace` covers.
#[test]
fn go_base_workspace_is_captured() {
    for (start, work) in [("", None), ("", Some("go.work")), ("svc", Some("go.work"))] {
        let prefix = if start.is_empty() { String::new() } else { format!("{start}/") };
        let mut files = vec![
            (format!("{prefix}go.mod"), GO_MOD.1),
            (format!("{prefix}geo/point.go"), POINT),
            (format!("{prefix}app/use.go"), APP_USE.1),
        ];
        files.extend(work.map(|path| (path.to_string(), "go 1.22\n\nreplace example.com/demo/geo => ./fork\n")));
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), *text)).collect();
        let repo = Repo::committed(&files);
        if let Some(path) = work {
            repo.remove(path);
        }
        repo.edit(&format!("{prefix}geo/point.go"), "func Add(a, b int) int { return a + b }\n", "");
        let report = run(&repo.path().join(start));
        let Some(_) = work else {
            assert_eq!(dependents(&report, "Add"), ["Resolved dangling app/use.go#app.Run — Call geo.Add@5:29"]);
            assert!(report_config_limits(&report).is_empty());
            continue;
        };
        assert_eq!(dependents(&report, "Add"), [format!("NameOnly {prefix}app/use.go#app.Run — Call geo.Add@5:29 (unsupported_config)")], "{start}");
        assert_eq!(report_config_limits(&report), [
            "go.work replace 3:9 replaces `example.com/demo/geo` for the workspace, a redirection that is not supported",
        ], "{start}");
        // Above the scope too, the base workspace is the checkout's.
        assert_eq!(report.coverage.config_limits[0].path, report.root.join("go.work"), "{start}");
    }
}

/// A base `go.mod` the shared loader rejects disables the base resolver
/// though the working tree repairs it: a removed declaration's uses are
/// searched in the base, so none is proven dangling.
#[test]
fn go_base_invalid_go_mod_withholds_dangling_proof() {
    let repo = Repo::committed(&[("go.mod", "module example.com/demo\n\ngo 1.22\ngo 1.22\n"), ("geo/point.go", POINT), APP_USE]);
    repo.write("go.mod", GO_MOD.1);
    repo.edit("geo/point.go", "func Add(a, b int) int { return a + b }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Add"), ["NameOnly app/use.go#app.Run — Call geo.Add@5:29 (unsupported_config)"]);
    assert_eq!(report_config_limits(&report), ["go.mod go 4:1 go.mod repeats the `go` directive at 4:1"]);
}

/// R4-F1.5: another source of the package that parsed with recovery might
/// declare the removed name again, whichever side holds the damage.
#[test]
fn go_recovered_package_source_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            module(&[
                ("app/use.go", "package app\n\nimport \"example.com/demo/geo\"\n\nfunc Run() int { return geo.Add(1, 2) }\n"),
                ("geo/more.go", "package geo\n\nfunc More() int { return 1 }\n"),
            ])
        },
        "geo/more.go",
        "\nfunc writing(\n",
        |repo| repo.edit("geo/point.go", "func Add(a, b int) int { return a + b }\n", ""),
        "Add",
        &["NameOnly app/use.go#app.Run — Call geo.Add@5:29 (incomplete_sources)".to_string()],
    );
}

#[test]
fn go_method_receiver_type_parameters_shadow_the_concrete_package_type() {
    let repo = module(&[("geo/holder.go", r#"package geo

type Holder[T interface{ Norm() int }] struct{}

func (h *Holder[Point]) Generic(p Point) int { return p.Norm() }
func Concrete(p Point) int { return p.Norm() }
"#)]);
    repo.edit("geo/point.go", "return p.X + p.Y", "return p.Y + p.X");
    assert_eq!(dependents(&run(repo.path()), "geo.Point.Norm"), [
        "Resolved geo/holder.go#geo.Concrete — Call p.Norm@6:39",
        "NameOnly geo/holder.go#geo.Holder.Generic — Call p.Norm@5:57 (unwritten_receiver_type)",
    ]);
}

#[test]
fn go_alias_type_parameters_do_not_resolve_as_concrete_receivers() {
    let repo = Repo::committed(&[
        ("go.mod", "module example.com/demo\n\ngo 1.24\n"),
        ("geo/point.go", POINT),
        ("geo/holder.go", r#"package geo

type Alias[Point any] = *Point
type Concrete = *Point
type Other struct{}
func (o *Other) Norm() int { return 0 }
func Generic(p Alias[Other]) int { return p.Norm() }
func Control(p Concrete) int { return p.Norm() }
"#),
    ]);
    repo.edit("geo/point.go", "return p.X + p.Y", "return p.Y + p.X");
    assert_eq!(dependents(&run(repo.path()), "geo.Point.Norm"), [
        "Resolved geo/holder.go#geo.Control — Call p.Norm@8:41",
        "NameOnly geo/holder.go#geo.Generic — Call p.Norm@7:45 (unwritten_receiver_type)",
    ]);
}

#[test]
fn go_value_parameter_does_not_shadow_its_written_type() {
    let repo = module(&[("geo/use.go", "package geo\n\nfunc Read(Point Point) int { return Point.Norm() }\n")]);
    repo.edit("geo/point.go", "return p.X + p.Y", "return p.Y + p.X");
    assert_eq!(dependents(&run(repo.path()), "geo.Point.Norm"), [
        "Resolved geo/use.go#geo.Read — Call Point.Norm@3:43",
    ]);
}

#[test]
fn review7_scope_go_ranges_grouped_specs_guards_and_assignments() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = Repo::committed(&[
        GO_MOD,
        ("model.go", r#"package demo
type Old struct {
    X int
    Payload any
}
func (p *Old) Area() int { return 1 }
func (p *Old) Items() []*Old { return nil }
"#),
        ("scope.go", r#"package demo
func Loop(p *Old) int {
    for _, p := range p.Items() { return p.Area() }
    return len(p.Items()) + p.Area()
}
func Group(p *Old) int {
    var (
        q *Old = p
        n = q.Area()
    )
    return n
}
func Guard(p *Old) int {
    switch p := p.Payload.(type) {
    case *Old: return p.X
    }
    return p.X
}
func Receive(p *Old, ch chan *Old) int {
    select {
    case p = <-ch: return p.Area()
    case p := <-ch: return p.Area()
    }
}
func Again(p *Old) int {
    p, ok := get()
    if ok { return p.Area() }
    return 0
}
func get() (*Old, bool) { return nil, false }
"#),
    ]);
    for before in ["    X int", "    Payload any", "func (p *Old) Area()", "func (p *Old) Items()"] {
        repo.edit("model.go", before, &format!("// Edit.\n{before}"));
    }
    let report = run(repo.path());
    let lines = |name| scope_sites(&report, name, "scope.go").into_iter().map(|site| (site.0, site.3)).collect::<Vec<_>>();
    assert_eq!(lines("demo.Old.Items"), [(3, Resolved), (4, Resolved)]);
    assert_eq!(lines("demo.Old.Area"), [(3, NameOnly), (4, Resolved), (9, Resolved), (21, Resolved), (22, NameOnly), (27, Resolved)]);
    assert_eq!(lines("demo.Old.Payload"), [(14, Resolved)]);
    assert_eq!(lines("demo.Old.X"), [(15, NameOnly), (17, Resolved)]);
}
