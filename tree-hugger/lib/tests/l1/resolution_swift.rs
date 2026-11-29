//! Swift package resolution through `blast_radius`.

use tree_hugger::package::references::ScopeKind;

use crate::resolution_support::*;

const MANIFEST: (&str, &str) = (
    "Package.swift",
    "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    dependencies: [.package(path: \"../Local\")],\n    targets: [.target(name: \"Geo\"), .target(name: \"App\", dependencies: [\"Geo\"])]\n)\n",
);
const POINT: &str = "public struct Point {\n    public var x: Int\n    public static let origin = Point(x: 0)\n    public func norm() -> Int { return x }\n    public init(x: Int) { self.x = x }\n}\n\npublic func add(_ a: Int, _ b: Int) -> Int { return a + b }\n";

/// A SwiftPM package whose `Geo` module holds `Point.swift`, plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![MANIFEST, ("Sources/Geo/Point.swift", POINT)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_add(repo: &Repo) {
    repo.edit("Sources/Geo/Point.swift", "return a + b", "return b + a");
}

#[test]
fn swift_same_module_call_is_resolved() {
    let repo = package(&[("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n")]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved Sources/Geo/Twice.swift#twice — Call add@1:38"]);
    assert!(route(&report, "add", "Sources/Geo/Twice.swift", "twice").is_empty());
}

#[test]
fn swift_module_and_selective_imports_are_resolved() {
    let repo = package(&[
        ("Sources/App/Use.swift", "import Geo\n\nfunc run() -> Int {\n    let a = add(1, 2)\n    return Geo.add(a, 4)\n}\n"),
        ("Sources/App/Only.swift", "import func Geo.add\n\nfunc only() -> Int { return add(1, 2) }\n"),
        ("Sources/App/Other.swift", "import struct Geo.Point\n\nfunc other() -> Int { return add(1, 2) }\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), [
        "Resolved Sources/App/Only.swift#only — Call add@3:29",
        "Resolved Sources/App/Use.swift#run — Call add@4:13, Call Geo.add@5:16",
    ]);
    assert_eq!(route(&report, "add", "Sources/App/Use.swift", "run"), ["Import Sources/App/Use.swift:1"]);
}

#[test]
fn swift_exported_import_forwards_its_module() {
    let repo = package(&[
        ("Sources/Api/Api.swift", "@_exported import Geo\n"),
        ("Sources/App/Use.swift", "import Api\n\nfunc viaApi() -> Int { return add(1, 2) }\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved Sources/App/Use.swift#viaApi — Call add@3:31"]);
    assert_eq!(route(&report, "add", "Sources/App/Use.swift", "viaApi"), [
        "Import Sources/App/Use.swift:1",
        "Reexport Sources/Api/Api.swift:1",
    ]);
}

#[test]
fn swift_shadowing_excludes_uses() {
    let repo = package(&[(
        "Sources/Geo/Shadow.swift",
        "func param(add: (Int, Int) -> Int) -> Int { return add(1, 2) }\n\nfunc later() -> Int {\n    let x = add(1, 2)\n    let add = { (a: Int, b: Int) in a }\n    return x + add(3, 4)\n}\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved Sources/Geo/Shadow.swift#later — Call add@4:13"]);
}

#[test]
fn swift_members_from_written_types() {
    let repo = package(&[(
        "Sources/App/Use.swift",
        "import Geo\n\nfunc typed(p: Point) -> Int { return p.x + p.norm() }\n\nfunc built() -> Int {\n    let q = Point(x: 1)\n    let o = Point.origin.x\n    return q.x\n}\n\nfunc untyped() -> Int {\n    let r = make()\n    return r.x\n}\n",
    )]);
    repo.edit("Sources/Geo/Point.swift", "public var x: Int", "public var x: Int64");
    repo.edit("Sources/Geo/Point.swift", "public static let origin = Point(x: 0)", "public static let origin = Point(x: 1)");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point.x"), [
        "Established Sources/Geo/Point.swift#Point.norm — Usage x@4:40",
        "Established Sources/Geo/Point.swift#Point.init — Usage self.x@5:32",
        "Resolved Sources/App/Use.swift#typed — Usage p.x@3:40",
        "Resolved Sources/App/Use.swift#built — Usage q.x@8:14",
        // A stored property's own type is not followed.
        "NameOnly Sources/App/Use.swift#built — Usage Point.origin.x@7:26 (unwritten_receiver_type)",
        "NameOnly Sources/App/Use.swift#untyped — Usage r.x@13:14 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "Point.origin"), ["Resolved Sources/App/Use.swift#built — Usage Point.origin@7:19"]);
}

#[test]
fn swift_member_limits() {
    let repo = package(&[
        (
            "Sources/Geo/Shapes.swift",
            "open class Shape {\n    open func area() -> Int { return 0 }\n    public final func sides() -> Int { return 0 }\n}\n\npublic protocol Sized { func area() -> Int; func sides() -> Int }\n\nextension Point { public func area() -> Int { return 1 } }\n",
        ),
        (
            "Sources/App/Use.swift",
            "import Geo\n\nfunc open(s: Shape) -> Int {\n    let a = s.area()\n    return s.sides()\n}\n\nfunc sized(z: Sized) -> Int { return z.area() }\n\nfunc extended(p: Point) -> Int { return p.area() }\n\nfunc generic<Shape: Sized>(g: Shape) -> Int { return g.area() }\n\nfunc escaped<`Shape`: Sized>(g: Shape) -> Int { return g.sides() }\n",
        ),
    ]);
    repo.edit("Sources/Geo/Shapes.swift", "open func area() -> Int { return 0 }", "open func area() -> Int { return 2 }");
    repo.edit("Sources/Geo/Shapes.swift", "public final func sides() -> Int { return 0 }", "public final func sides() -> Int { return 3 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Shape.area"), [
        "NameOnly Sources/App/Use.swift#open — Call s.area@4:15 (multiple_member_candidates)",
        "NameOnly Sources/App/Use.swift#sized — Call z.area@8:40 (multiple_member_candidates)",
        "NameOnly Sources/App/Use.swift#extended — Call p.area@10:43 (unsupported_form)",
        // The generic parameter hides the package class of the same name.
        "NameOnly Sources/App/Use.swift#generic — Call g.area@12:56 (unwritten_receiver_type)",
    ]);
    assert_eq!(dependents(&report, "Shape.sides"), [
        "Resolved Sources/App/Use.swift#open — Call s.sides@5:14",
        "NameOnly Sources/App/Use.swift#escaped — Call g.sides@14:58 (unwritten_receiver_type)",
    ]);
}

#[test]
fn swift_conditional_overloaded_and_unplaced_declarations_are_limited() {
    let repo = package(&[
        ("Sources/Geo/Linux.swift", "#if os(Linux)\npublic func sub(_ a: Int) -> Int { return a }\n#endif\n"),
        ("Sources/Geo/Over.swift", "public func mul(_ a: Int) -> Int { return a }\npublic func mul(_ a: Double) -> Double { return a }\n"),
        ("Sources/App/Use.swift", "import Geo\n\nfunc run() -> Int {\n    let a = sub(1)\n    return mul(a)\n}\n"),
        ("Scripts/Tool.swift", "func tool() -> Int { return sub(3) }\n"),
    ]);
    repo.edit("Sources/Geo/Linux.swift", "return a }", "return a + 0 }");
    repo.edit("Sources/Geo/Over.swift", "public func mul(_ a: Int) -> Int { return a }", "public func mul(_ a: Int) -> Int { return a * 1 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "sub"), [
        "NameOnly Scripts/Tool.swift#tool — Call sub@1:29 (module_not_in_tree)",
        "NameOnly Sources/App/Use.swift#run — Call sub@4:13 (conditional_declaration)",
    ]);
    assert_eq!(dependents(&report, "mul"), ["NameOnly Sources/App/Use.swift#run — Call mul@5:12 (ambiguous_binding)"]);
}

#[test]
fn swift_removed_declaration_is_dangling() {
    let repo = package(&[("Sources/App/Use.swift", "import Geo\n\nfunc run() -> Int { return add(1, 2) }\n")]);
    repo.edit("Sources/Geo/Point.swift", "public func add(_ a: Int, _ b: Int) -> Int { return a + b }\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling Sources/App/Use.swift#run — Call add@3:28"]);
}

#[test]
fn swift_custom_target_layout_disables_resolution() {
    let repo = package(&[("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n")]);
    repo.write(
        "Package.swift",
        "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(name: \"Demo\", targets: [.target(name: \"Geo\", path: \"Custom\")])\n",
    );
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly Sources/Geo/Twice.swift#twice — Call add@1:38 (unsupported_config)"]);
    assert_eq!(seed_limits(&report, "add"), ["resolver_config_limited"]);
    let limits: Vec<String> = report
        .coverage
        .config_limits
        .iter()
        .map(|limit| format!("{} {:?} {}", limit.pointer, limit.location.map(|at| (at.line, at.column)), limit.reason))
        .collect();
    assert_eq!(limits, ["path Some((4, 68)) sets a target's `path:`, a custom layout that is not supported"]);
}

#[test]
fn swift_unreadable_module_source_proves_no_dangling_use() {
    let repo = package(&[
        ("Sources/App/Use.swift", "import Geo\n\nfunc run() -> Int { return add(1, 2) }\n"),
        ("Sources/Geo/More.swift", "public func more() -> Int { return 1 }\n"),
    ]);
    repo.edit("Sources/Geo/Point.swift", "public func add(_ a: Int, _ b: Int) -> Int { return a + b }\n", "");
    repo.unreadable("Sources/Geo/More.swift");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly Sources/App/Use.swift#run — Call add@3:28 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["Sources/Geo/More.swift"]);
}

/// `Package.swift` with `targets` as written after `targets: [`.
fn manifest_with(targets: &str) -> String {
    format!("// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Demo\",\n    targets: [{targets}]\n)\n")
}

/// Each configuration limit as `pointer line:column reason`.
fn swift_config_limits(report: &tree_hugger::BlastRadiusReport) -> Vec<String> {
    report
        .coverage
        .config_limits
        .iter()
        .map(|limit| {
            let at = limit.location.map(|at| format!("{}:{}", at.line, at.column)).unwrap_or_default();
            format!("{} {at} {}", limit.pointer, limit.reason)
        })
        .collect()
}

/// Target arguments that change which files compile, each with the label
/// and position of the limit it must report.
const LIMITED_LAYOUTS: &[(&str, &str)] = &[
    (".target(name: \"Geo\", path: \"Custom\")", "path 6:36"),
    (".target(name: \"Geo\", path : \"Custom\")", "path 6:36"),
    (".target(name: \"Geo\", path\n        : \"Custom\")", "path 6:36"),
    (".target(name: \"Geo\", path /* layout */ : \"Custom\")", "path 6:36"),
    (".target(name: \"Geo\", path // layout\n: \"Custom\")", "path 6:36"),
    (".target(name: \"Geo\", `path`: \"Custom\")", "path 6:36"),
    (".target(name: \"Geo\", sources : [\"Custom.swift\"])", "sources 6:36"),
    (".target(name: \"Geo\", exclude: [\"Old.swift\"])", "exclude 6:36"),
    (".target(name: \"Geo\", resources: [.process(\"Assets\")])", "resources 6:36"),
    (".target(name: \"Geo\"), .executableTarget(\n  name: \"App\",\n  path:\"Tool\")", "path 8:3"),
    // Code after a multi-line string holding a quote is still read.
    (".target(name: \"Geo\", swiftSettings: [.define(\"\"\"\n a \" b\n\"\"\")], path: \"Custom\")", "path 8:8"),
    (".target(name: \"Geo\", swiftSettings: [.define(\"x\\(y ? \"a\" : \"b\")\")], path: \"Custom\")", "path 6:83"),
    ("/* outer /* nested */ still a comment */ .target(name: \"Geo\", path: \"Custom\")", "path 6:77"),
];
/// Targets whose layout words sit in comments, strings or other labels.
const CONVENTIONAL_LAYOUTS: &[&str] = &[
    ".target(name: \"Geo\")",
    ".target(name: \"Geo\", publicHeadersPath: \"include\", swiftSettings: [.define(\"path: x\")])",
    // The line comment ends before the list's `]`, so the manifest parses.
    ".target(name: \"Geo\" /* path: \"Custom\" */) // sources: []\n",
    ".target(name: \"Geo\", swiftSettings: [.define(#\"a \" path: \"b\"#)])",
    ".target(name: \"Geo\", dependencies: [.product(name: \"L\", package: \"Local\")])",
];
/// Spellings of a dependency's `.package(path:)`, each combined with every
/// conventional target.
const PATH_DEPENDENCIES: &[&str] = &[
    "dependencies: [.package(path: \"../Local\")],",
    "dependencies: [.package (path : \"../Local\")],",
    "dependencies: [.package(\n        path\n        : \"../Local\")],",
];
/// The most limited layouts one test checks; each builds and reports its
/// own package.
const LAYOUT_GROUP_SIZE: usize = 5;

/// The layout validator at the public result: every target argument that
/// changes which files compile limits proof however the label and its
/// colon are laid out (`limited` group `group` of [`LIMITED_LAYOUTS`]); the
/// same words in comments, strings, a dependency's `.package(path:)` or
/// another label do not (`conventional` target `index`, with every
/// dependency spelling).
fn check_layout_labels(limited: Option<usize>, conventional: Option<usize>) {
    for &(targets, at) in limited.into_iter().flat_map(|group| LIMITED_LAYOUTS.iter().skip(group * LAYOUT_GROUP_SIZE).take(LAYOUT_GROUP_SIZE)) {
        let repo = package(&[("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n")]);
        repo.write("Package.swift", manifest_with(targets));
        edit_add(&repo);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "add"), ["NameOnly Sources/Geo/Twice.swift#twice — Call add@1:38 (unsupported_config)"], "{targets}");
        let label = at.split(' ').next().unwrap();
        assert_eq!(
            swift_config_limits(&report),
            [format!("{at} sets a target's `{label}:`, a custom layout that is not supported")],
            "{targets}"
        );
    }
    for (targets, dependency) in conventional.into_iter().flat_map(|index| PATH_DEPENDENCIES.iter().map(move |dependency| (CONVENTIONAL_LAYOUTS[index], dependency))) {
        let repo = package(&[("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n")]);
        repo.write("Package.swift", manifest_with(targets).replace("    targets:", &format!("    {dependency}\n    targets:")));
        edit_add(&repo);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "add"), ["Resolved Sources/Geo/Twice.swift#twice — Call add@1:38"], "{targets} {dependency}");
        assert!(swift_config_limits(&report).is_empty(), "{targets} {dependency}");
    }
}

macro_rules! layout_label_tests {
    (limited { $($limited:ident => $group:literal),+ $(,)? } conventional { $($conventional:ident => $index:literal),+ $(,)? }) => {
        const LIMITED_GROUPS: &[usize] = &[$($group),+];
        const CONVENTIONAL_TESTS: &[usize] = &[$($index),+];
        $(#[test] fn $limited() { check_layout_labels(Some($group), None); })+
        $(#[test] fn $conventional() { check_layout_labels(None, Some($index)); })+
    };
}

layout_label_tests! {
    limited {
        swift_layout_labels_limit_proof_in_any_spelling_0 => 0,
        swift_layout_labels_limit_proof_in_any_spelling_1 => 1,
        swift_layout_labels_limit_proof_in_any_spelling_2 => 2,
    }
    conventional {
        swift_conventional_layout_words_keep_proof_0 => 0,
        swift_conventional_layout_words_keep_proof_1 => 1,
        swift_conventional_layout_words_keep_proof_2 => 2,
        swift_conventional_layout_words_keep_proof_3 => 3,
        swift_conventional_layout_words_keep_proof_4 => 4,
    }
}

#[test]
fn swift_layout_label_tests_cover_every_row() {
    assert_eq!(LIMITED_GROUPS, (0..LIMITED_LAYOUTS.len().div_ceil(LAYOUT_GROUP_SIZE)).collect::<Vec<_>>());
    assert_eq!(CONVENTIONAL_TESTS, (0..CONVENTIONAL_LAYOUTS.len()).collect::<Vec<_>>());
}

/// A manifest that is not UTF-8 is not a Swift source: it limits proof.
#[test]
fn swift_manifest_that_is_not_utf8_limits_proof() {
    let repo = package(&[("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n")]);
    repo.write("Package.swift", [manifest_with(".target(name: \"Geo\")").as_bytes(), b"// \xff\n"].concat());
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly Sources/Geo/Twice.swift#twice — Call add@1:38 (unsupported_config)"]);
    assert_eq!(swift_config_limits(&report), ["  is not UTF-8"]);
}

/// A manifest that parses only with syntax recovery has no readable target
/// list, so the conventional layout proves nothing: an unclosed target
/// list, and one with a stray token, each limit proof at the first error.
#[test]
fn swift_recovered_manifest_limits_proof() {
    for (manifest, at) in [
        (manifest_with(".target(name: \"Geo\")").replace("]\n)\n", "\n"), "4:22"),
        (manifest_with(".target(name: \"Geo\") }"), "6:36"),
    ] {
        let repo = package(&[("Sources/Geo/Twice.swift", "func twice(_ a: Int) -> Int { return add(a, a) }\n")]);
        repo.write("Package.swift", &manifest);
        edit_add(&repo);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "add"), ["NameOnly Sources/Geo/Twice.swift#twice — Call add@1:38 (unsupported_config)"], "{manifest}");
        assert_eq!(seed_limits(&report, "add"), ["resolver_config_limited"], "{manifest}");
        assert_eq!(swift_config_limits(&report), [format!(" {at} has a syntax error, so its target layout is not read")], "{manifest}");
    }
}

// ─── Package scope ──────────────────────────────────────────────────────
//
// `Package.swift` marks a package root for scope discovery, change capture
// and both inventories, exactly as the other package manifests do.

const GEO_MANIFEST: &str =
    "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Geo\",\n    targets: [.target(name: \"Geo\")]\n)\n";
const GEO_API: &str = "public func area() -> Int { return 1 }\n";
const GEO_CALLER: &str = "func run() -> Int { return area() }\n";
const RUN_CALLS_AREA: &str = "Resolved Sources/Geo/Caller.swift#run — Call area@1:28";

/// The Geo package's files under `prefix` (`""` or `"web/geo/"`).
fn geo_files(prefix: &str) -> Vec<(String, &'static str)> {
    vec![
        (format!("{prefix}Package.swift"), GEO_MANIFEST),
        (format!("{prefix}Sources/Geo/Api.swift"), GEO_API),
        (format!("{prefix}Sources/Geo/Caller.swift"), GEO_CALLER),
    ]
}

fn commit(files: &[(String, &str)]) -> Repo {
    let borrowed: Vec<(&str, &str)> = files.iter().map(|(path, contents)| (path.as_str(), *contents)).collect();
    Repo::committed(&borrowed)
}

/// Deletes the loose object `spec` (a `rev:path` expression) names. Git
/// writes objects read-only, which blocks deletion on Windows.
#[allow(clippy::permissions_set_readonly_false)]
fn delete_object(repo: &Repo, spec: &str) {
    let git = git2::Repository::open(repo.path()).unwrap();
    let hex = git.revparse_single(spec).unwrap().id().to_string();
    let path = git.path().join("objects").join(&hex[..2]).join(&hex[2..]);
    let mut permissions = std::fs::metadata(&path).expect("a loose object").permissions();
    permissions.set_readonly(false);
    std::fs::set_permissions(&path, permissions).unwrap();
    std::fs::remove_file(path).unwrap();
}

/// The scope's root relative to the checkout (`.` for the checkout root).
fn scope_root(report: &tree_hugger::BlastRadiusReport) -> String {
    let relative = tree_hugger::portable_relative(&report.scope.root, &report.root);
    if relative.is_empty() { ".".to_string() } else { relative }
}

#[test]
fn swift_package_is_the_scope_from_its_root() {
    let repo = commit(&geo_files(""));
    repo.edit("Sources/Geo/Api.swift", "return 1", "return 2");
    let report = run(repo.path());
    assert_eq!(report.scope.kind, ScopeKind::Package);
    assert_eq!(scope_root(&report), ".");
    assert_eq!(dependents(&report, "area"), [RUN_CALLS_AREA]);
}

#[test]
fn swift_package_is_the_scope_from_a_source_directory() {
    let repo = commit(&geo_files(""));
    repo.edit("Sources/Geo/Api.swift", "return 1", "return 2");
    let report = run(&repo.path().join("Sources/Geo"));
    assert_eq!(report.scope.kind, ScopeKind::Package);
    assert_eq!(scope_root(&report), ".");
    assert_eq!(dependents(&report, "area"), [RUN_CALLS_AREA]);
}

/// A Node package holding a Swift package.
fn geo_under_node() -> Repo {
    let mut files = vec![
        ("web/package.json".to_string(), "{\"name\": \"web\"}\n"),
        ("web/src/index.js".to_string(), "export function web() {}\n"),
    ];
    files.extend(geo_files("web/geo/"));
    commit(&files)
}

#[test]
fn swift_package_nested_in_a_node_package_is_outside_its_changes() {
    let repo = geo_under_node();
    repo.edit("web/geo/Sources/Geo/Api.swift", "return 1", "return 2");
    let report = run(&repo.path().join("web"));
    assert_eq!(scope_root(&report), "web");
    assert_eq!(changes(&report), Vec::<String>::new());
    let inner = run(&repo.path().join("web/geo/Sources/Geo"));
    assert_eq!(scope_root(&inner), "web/geo");
    assert_eq!(dependents(&inner, "area"), [RUN_CALLS_AREA.replace("Sources/", "web/geo/Sources/")]);
}

/// A deleted nested Swift package stays outside the parent's changes by
/// its base tree entry alone: its manifest blob is never needed.
#[test]
fn swift_package_removed_from_a_node_package_stays_outside_by_its_tree_entry() {
    let repo = geo_under_node();
    std::fs::remove_dir_all(repo.path().join("web/geo")).unwrap();
    let report = run(&repo.path().join("web"));
    assert_eq!(changes(&report), Vec::<String>::new());

    delete_object(&repo, "HEAD:web/geo/Package.swift");
    let report = run(&repo.path().join("web"));
    assert_eq!(changes(&report), Vec::<String>::new());
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}

/// The Geo package with a nested `Example` package under `Sources/Geo`
/// (its marker `marker`) declaring its own `area()`, then the outer
/// `area()` removed.
fn geo_with_nested_example(marker: (&str, &'static str)) -> Repo {
    let mut files = geo_files("");
    files.push((format!("Sources/Geo/Example/{}", marker.0), marker.1));
    files.push(("Sources/Geo/Example/Area.swift".to_string(), "public func area() -> Int { return 9 }\n"));
    let repo = commit(&files);
    repo.write("Sources/Geo/Api.swift", "");
    repo
}

const RUN_DANGLES: &str = "Resolved dangling Sources/Geo/Caller.swift#run — Call area@1:28";

/// The nested example is excluded from the current inventory, so it never
/// replaces the removed declaration, and (`deleted`: removed from disk, so
/// only the base tree holds it) from the base inventory, so the base use
/// stays unambiguous.
fn assert_nested_example_excluded(marker: (&str, &'static str), deleted: bool) {
    let repo = geo_with_nested_example(marker);
    if deleted {
        std::fs::remove_dir_all(repo.path().join("Sources/Geo/Example")).unwrap();
    }
    let report = run(repo.path());
    assert_eq!(changes(&report), ["Removed area"], "{} deleted={deleted}", marker.0);
    assert_eq!(dependents(&report, "area"), [RUN_DANGLES], "{} deleted={deleted}", marker.0);
}

#[test]
fn swift_nested_package_is_outside_the_current_inventory() {
    assert_nested_example_excluded(("Package.swift", GEO_MANIFEST), false);
}

#[test]
fn swift_nested_package_is_outside_the_base_inventory() {
    assert_nested_example_excluded(("Package.swift", GEO_MANIFEST), true);
}

/// Control: every other package marker already excluded the nested example.
#[test]
fn swift_nested_go_cargo_node_and_python_packages_are_outside_both_inventories() {
    for marker in [
        ("go.mod", "module example.com/example\n\ngo 1.22\n"),
        ("Cargo.toml", "[package]\nname = \"example\"\n"),
        ("package.json", "{\"name\": \"example\"}\n"),
        ("pyproject.toml", "[project]\nname = \"example\"\n"),
    ] {
        assert_nested_example_excluded(marker, false);
        assert_nested_example_excluded(marker, true);
    }
}

/// R4-F1.5: a recovered source of the module might declare the removed
/// function again, on either side.
#[test]
fn swift_recovered_module_source_proves_no_dangling_use() {
    assert_damage_withholds_dangling(
        || {
            package(&[
                ("Sources/App/Use.swift", "import Geo\n\nfunc run() -> Int { return add(1, 2) }\n"),
                ("Sources/Geo/More.swift", "public func more() -> Int { return 1 }\n"),
            ])
        },
        "Sources/Geo/More.swift",
        "\npublic func writing(\n",
        |repo| repo.edit("Sources/Geo/Point.swift", "public func add(_ a: Int, _ b: Int) -> Int { return a + b }\n", ""),
        "add",
        &["NameOnly Sources/App/Use.swift#run — Call add@3:28 (incomplete_sources)".to_string()],
    );
}

/// `extension Point` in `App`, which declares its own `Point`, places its
/// member by the extended name alone. That can only withhold a proof of
/// `Geo.Point.norm` (a member of either type may answer `p.norm()`), never
/// prove a use for the wrong type.
#[test]
fn swift_extension_of_a_same_named_type_never_proves_the_other_type() {
    let repo = package(&[
        ("Sources/App/Point.swift", "struct Point {}\n\nextension Point {\n    func norm() -> Int { return 2 }\n}\n"),
        ("Sources/App/Use.swift", "import Geo\n\nfunc run(p: Geo.Point) -> Int { return p.norm() }\n"),
    ]);
    repo.edit("Sources/Geo/Point.swift", "public func norm() -> Int { return x }", "public func norm() -> Int { return x + 0 }");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point.norm"), ["NameOnly Sources/App/Use.swift#run — Call p.norm@3:42 (multiple_member_candidates)"]);
}

#[test]
fn swift_value_parameter_does_not_shadow_its_written_type() {
    let repo = package(&[("Sources/App/Use.swift", "import Geo\n\nfunc read(Point: Point) -> Int { Point.norm() }\n")]);
    repo.edit("Sources/Geo/Point.swift", "return x", "return x + 1");
    assert_eq!(dependents(&run(repo.path()), "Point.norm"), [
        "Resolved Sources/App/Use.swift#read — Call Point.norm@3:40",
    ]);
}

#[test]
fn review7_scope_swift_sequence_conditions_failures_and_later_declarators() {
    use tree_hugger::package::references::Tier::{NameOnly, Resolved};
    let repo = package(&[
        ("Sources/Geo/ScopePoint.swift", r#"struct ScopePoint {
    var x: Int
    func items() -> [ScopeItem] { [] }
    func next() -> ScopeItem? { nil }
    func area() -> Int { 1 }
}
struct ScopeItem {
    var x: Int
    func next() -> ScopeItem? { nil }
    func area() -> Int { 2 }
}
"#),
        ("Sources/Geo/ScopeUser.swift", r#"func loop(p: ScopePoint) -> Int {
    for p in p.items() where p.x > 0 { return p.x }
    return p.x
}
func branch(p: ScopePoint) -> Int {
    if let p = p.next(), let q = p.next() { return p.x + q.x }
    else if let q = p.next() { return p.x + q.x }
    else { return p.x }
}
func guarded(p: ScopePoint) -> Int {
    guard let p = p.next(), let q = p.next() else { return p.x }
    return p.x + q.x
}
func conditionalLoop(p: ScopePoint) -> Int {
    while let p = p.next(), p.x > 0 { return p.x }
    return p.x
}
func bindings(p: ScopePoint) -> Int {
    let a = p.area(), p: ScopeItem = ScopeItem(x: 1), b = p.area()
    return p.area()
}
func cases(p: ScopePoint, e: Envelope) -> Int {
    if case let .contains(p) = e { return p.x }
    switch e {
    case let .contains(p) where p.x > 0: return p.x
    default: return p.x
    }
}
enum Envelope { case contains(ScopeItem) }
"#),
    ]);
    let model = "Sources/Geo/ScopePoint.swift";
    for (before, after) in [
        ("func items()", "/// Items.\n    func items()"),
        ("func next()", "/// Next.\n    func next()"),
        ("func area() -> Int { 1 }", "func area() -> Int { 3 }"),
        ("func area() -> Int { 2 }", "func area() -> Int { 4 }"),
        ("var x: Int", "/// Coordinate.\n    var x: Int"),
    ] {
        repo.edit(model, before, after);
    }
    let report = run(repo.path());
    let user = "Sources/Geo/ScopeUser.swift";
    let lines = |name, tier| scope_sites(&report, name, user).into_iter()
        .filter(|site| site.3 == tier).map(|site| site.0).collect::<Vec<_>>();
    assert_eq!(lines("ScopePoint.items", Resolved), [2]);
    assert_eq!(lines("ScopePoint.next", Resolved), [6, 7, 11, 15]);
    assert_eq!(lines("ScopePoint.next", NameOnly), [6, 11]);
    assert_eq!(lines("ScopePoint.x", Resolved), [3, 7, 8, 11, 16, 26]);
    assert_eq!(lines("ScopePoint.x", NameOnly), [2, 2, 6, 6, 7, 12, 12, 15, 15, 23, 25, 25]);
    assert_eq!(lines("ScopePoint.area", Resolved), [19]);
    assert_eq!(lines("ScopeItem.area", Resolved), [19, 20], "{:?}", dependents(&report, "ScopeItem.area"));
}
