//! L1: which targets compile a file, and what that makes it to a package.

use std::collections::BTreeSet;
use std::time::Instant;

use evidence_client::git_inputs::GixObjects;
use evidence_client::git_inputs::routes::{Classification, GitTreeView, RouteIndex, TargetKind, join};

use crate::common::files::Files;
use crate::common::ready;
use crate::input_manifests::repository_root;

fn index(files: &Files) -> RouteIndex {
    let repository = files.repository();
    let view = repository.view();
    ready(RouteIndex::build(&view)).expect("in-memory reads").expect("every manifest is present")
}

/// A workspace whose one member `p` is in `p/`, with the given files there.
fn package(files: &[(&str, &str)]) -> Files {
    let tree = Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"p\"]\n"),
        ("p/Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
    ]);
    files.iter().fold(tree, |tree, (path, text)| tree.with(&format!("p/{path}"), text))
}

fn unknown(index: &RouteIndex, package: &str, path: &str) -> String {
    match index.classify(package, path) {
        Classification::Unknown(reason) => reason,
        known => panic!("{path} is {known:?}"),
    }
}

/// Every route to `path`, as `package kind target module [cfg]`.
fn routes(index: &RouteIndex, path: &str) -> Vec<String> {
    index
        .routes(path)
        .iter()
        .map(|route| {
            let target = &index.targets()[route.target];
            let requires = route.requires_test.as_deref().unwrap_or("-");
            format!("{} {:?} {} {:?} {requires}", target.package, target.kind, target.name, route.module)
        })
        .collect()
}

// ---------------------------------------------------------------------------
// This repository's examples, reduced to the lines that matter
// ---------------------------------------------------------------------------

#[test]
fn a_fixture_the_binary_embeds_is_shipped() {
    let index = index(&Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"biscuit-terminal/cli\"]\n"),
        (
            "biscuit-terminal/cli/Cargo.toml",
            "[package]\nname = \"biscuit-terminal-cli\"\nversion = \"0.1.0\"\nedition = \"2024\"\nautotests = false\n[[bin]]\nname = \"bt\"\npath = \"src/main.rs\"\n[[test]]\nname = \"l1\"\npath = \"tests/l1/main.rs\"\n",
        ),
        ("biscuit-terminal/cli/src/main.rs", "pub mod commands;\nfn main() {}\n"),
        ("biscuit-terminal/cli/src/commands/mod.rs", "pub mod image;\n"),
        (
            "biscuit-terminal/cli/src/commands/image.rs",
            "const IMAGE_EXAMPLE_BYTES: &[u8] = include_bytes!(\"../../tests/fixtures/tiny.png\");\n",
        ),
        ("biscuit-terminal/cli/tests/l1/main.rs", "const TINY: &[u8] = include_bytes!(\"../fixtures/tiny.png\");\n"),
        ("biscuit-terminal/cli/tests/fixtures/tiny.png", "not Rust"),
    ]));
    let image = "biscuit-terminal/cli/tests/fixtures/tiny.png";
    assert_eq!(index.classify("biscuit-terminal-cli", image), Classification::Shipped);
    assert_eq!(
        routes(&index, image),
        [
            "biscuit-terminal-cli Bin bt \"commands::image\" -",
            "biscuit-terminal-cli Test l1 \"\" -",
        ]
    );
}

#[test]
fn a_module_loaded_only_under_cfg_test_is_test_only() {
    let index = index(&Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"claudine/lib\"]\n"),
        ("claudine/lib/Cargo.toml", "[package]\nname = \"claudine\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        ("claudine/lib/src/lib.rs", "pub mod composition;\n"),
        ("claudine/lib/src/composition/mod.rs", "pub mod schema;\n"),
        ("claudine/lib/src/composition/schema/mod.rs", "pub fn load() {}\n\n#[cfg(test)]\nmod tests;\n"),
        ("claudine/lib/src/composition/schema/tests.rs", "use super::*;\nmod nested;\n"),
        ("claudine/lib/src/composition/schema/tests/nested.rs", ""),
    ]));
    let tests = "claudine/lib/src/composition/schema/tests.rs";
    assert_eq!(index.classify("claudine", tests), Classification::TestOnly);
    assert_eq!(routes(&index, tests), ["claudine Lib claudine \"composition::schema::tests\" test"]);
    // The condition reaches the modules below it.
    let nested = "claudine/lib/src/composition/schema/tests/nested.rs";
    assert_eq!(index.classify("claudine", nested), Classification::TestOnly);
    assert_eq!(index.classify("claudine", "claudine/lib/src/composition/schema/mod.rs"), Classification::Shipped);
}

#[test]
fn a_helper_two_packages_tests_load_is_test_only_for_both() {
    let manifest = |name: &str| {
        format!(
            "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\nautotests = false\n[[test]]\nname = \"l1\"\npath = \"tests/l1/main.rs\"\n"
        )
    };
    let index = index(&Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"biscuit-terminal/lib\", \"biscuit-visualized/src\", \"other\"]\n"),
        ("biscuit-terminal/lib/Cargo.toml", &manifest("biscuit-terminal")),
        ("biscuit-terminal/lib/src/lib.rs", ""),
        ("biscuit-terminal/lib/tests/l1/main.rs", "mod horizontal_rule_parity;\n"),
        ("biscuit-terminal/lib/tests/l1/horizontal_rule_parity.rs", "#[path = \"parity_helpers.rs\"]\nmod parity_helpers;\n"),
        ("biscuit-terminal/lib/tests/l1/parity_helpers.rs", ""),
        ("biscuit-visualized/src/Cargo.toml", &manifest("biscuit-visualized")),
        ("biscuit-visualized/src/src/lib.rs", ""),
        ("biscuit-visualized/src/tests/l1/main.rs", "mod mermaid_parity;\n"),
        (
            "biscuit-visualized/src/tests/l1/mermaid_parity.rs",
            "#[allow(clippy::duplicate_mod)]\n#[path = \"../../../../biscuit-terminal/lib/tests/l1/parity_helpers.rs\"]\nmod parity_helpers;\n",
        ),
        ("other/Cargo.toml", "[package]\nname = \"other\"\nversion = \"0.1.0\"\n"),
        ("other/src/lib.rs", ""),
    ]));
    let helpers = "biscuit-terminal/lib/tests/l1/parity_helpers.rs";
    assert_eq!(index.consumers(helpers), BTreeSet::from(["biscuit-terminal", "biscuit-visualized"]));
    assert_eq!(index.classify("biscuit-terminal", helpers), Classification::TestOnly);
    assert_eq!(index.classify("biscuit-visualized", helpers), Classification::TestOnly);
    assert_eq!(index.classify("other", helpers), Classification::NotCompiled);
}

// ---------------------------------------------------------------------------
// What makes a route a test route
// ---------------------------------------------------------------------------

#[test]
fn only_a_condition_that_implies_test_makes_a_module_test_only() {
    for (declaration, expected) in [
        ("#[cfg(test)] mod part;", Classification::TestOnly),
        ("#[cfg(all(test, unix))] mod part;", Classification::TestOnly),
        ("#[cfg(any(test, all(test, unix)))] mod part;", Classification::TestOnly),
        ("#[cfg(test)]\n#[allow(dead_code)]\npub(crate) mod part;", Classification::TestOnly),
        ("#[cfg(unix)] #[cfg(test)] mod part;", Classification::TestOnly),
        ("mod part;", Classification::Shipped),
        ("#[cfg(any(test, unix))] mod part;", Classification::Shipped),
        ("#[cfg(not(test))] mod part;", Classification::Shipped),
        ("#[cfg(feature = \"test\")] mod part;", Classification::Shipped),
        ("#[cfg_attr(test, allow(dead_code))] mod part;", Classification::Shipped),
        // The condition belongs to what it is written on, not to what follows.
        ("#[cfg(test)] use std::fmt;\nmod part;", Classification::Shipped),
        ("#[cfg(test)] mod inline {}\nmod part;", Classification::Shipped),
        ("#[cfg(test)] fn helper<A, B>(a: A, b: B) {}\nmod part;", Classification::Shipped),
        ("// #[cfg(test)]\nmod part;", Classification::Shipped),
        ("#[cfg(test)] mod part;\n#[cfg(not(test))] mod part;", Classification::Shipped),
    ] {
        let index = index(&package(&[("src/lib.rs", declaration), ("src/part.rs", "")]));
        assert_eq!(index.classify("p", "p/src/part.rs"), expected, "{declaration}");
    }
}

#[test]
fn a_file_that_requires_test_itself_is_test_only() {
    let index = index(&package(&[
        ("src/lib.rs", "mod part;\n"),
        ("src/part.rs", "//! Helpers.\n#![cfg(test)]\nmod below;\n"),
        ("src/part/below.rs", ""),
    ]));
    assert_eq!(index.classify("p", "p/src/part.rs"), Classification::TestOnly);
    assert_eq!(index.classify("p", "p/src/part/below.rs"), Classification::TestOnly);
}

#[test]
fn a_file_with_shipped_code_and_inline_tests_is_shipped() {
    let index = index(&package(&[
        ("src/lib.rs", "pub fn run() {}\n#[cfg(test)]\nmod tests {\n    const DATA: &str = include_str!(\"data.txt\");\n    mod cases;\n}\n"),
        ("src/data.txt", ""),
        ("src/tests/cases.rs", ""),
    ]));
    assert_eq!(index.classify("p", "p/src/lib.rs"), Classification::Shipped);
    assert_eq!(index.classify("p", "p/src/data.txt"), Classification::TestOnly);
    assert_eq!(index.classify("p", "p/src/tests/cases.rs"), Classification::TestOnly);
}

#[test]
fn every_target_kind_but_test_ships_what_it_loads() {
    for (root, expected) in [
        ("tests/user.rs", Classification::TestOnly),
        ("benches/user.rs", Classification::Shipped),
        ("examples/user.rs", Classification::Shipped),
        ("src/bin/user.rs", Classification::Shipped),
        ("src/lib.rs", Classification::Shipped),
        ("build.rs", Classification::Shipped),
    ] {
        let up = "../".repeat(root.matches('/').count());
        let index = index(&package(&[
            (root, &format!("const DATA: &str = include_str!(\"{up}fixtures/shared.txt\");\n")),
            ("tests/other.rs", "const DATA: &str = include_str!(\"../fixtures/shared.txt\");\n"),
            ("fixtures/shared.txt", ""),
        ]));
        assert_eq!(index.classify("p", "p/fixtures/shared.txt"), expected, "{root}");
    }
}

// ---------------------------------------------------------------------------
// Where a declaration looks for its file
// ---------------------------------------------------------------------------

#[test]
fn modules_are_found_where_rustc_looks_for_them() {
    for (what, files, path, module) in [
        ("beside the crate root", vec![("src/lib.rs", "mod a;"), ("src/a.rs", "")], "src/a.rs", "a"),
        ("a mod.rs", vec![("src/lib.rs", "mod a;"), ("src/a/mod.rs", "mod b;"), ("src/a/b.rs", "")], "src/a/b.rs", "a::b"),
        ("below a named file", vec![("src/lib.rs", "mod a;"), ("src/a.rs", "mod b;"), ("src/a/b.rs", "")], "src/a/b.rs", "a::b"),
        ("in an inline module", vec![("src/lib.rs", "mod a { mod b; }"), ("src/a/b.rs", "")], "src/a/b.rs", "a::b"),
        (
            "in an inline module of a named file",
            vec![("src/lib.rs", "mod a;"), ("src/a.rs", "mod b { mod c; }"), ("src/a/b/c.rs", "")],
            "src/a/b/c.rs",
            "a::b::c",
        ),
        (
            "a path in a named file",
            vec![("src/lib.rs", "mod a;"), ("src/a.rs", "#[path = \"x.rs\"] mod b;"), ("src/x.rs", "")],
            "src/x.rs",
            "a::b",
        ),
        (
            "a path in an inline module of a named file",
            vec![("src/lib.rs", "mod a;"), ("src/a.rs", "mod b { #[path = \"x.rs\"] mod c; }"), ("src/a/b/x.rs", "")],
            "src/a/b/x.rs",
            "a::b::c",
        ),
        (
            "an inline module with a path",
            vec![("src/lib.rs", "#[path = \"other\"] mod a { mod b; }"), ("src/other/b.rs", "")],
            "src/other/b.rs",
            "a::b",
        ),
        (
            "below a file loaded by path",
            vec![("src/lib.rs", "#[path = \"sub/x.rs\"] mod a;"), ("src/sub/x.rs", "mod b;"), ("src/sub/b.rs", "")],
            "src/sub/b.rs",
            "a::b",
        ),
        ("a raw identifier", vec![("src/lib.rs", "mod r#type;"), ("src/type.rs", "")], "src/type.rs", "type"),
        ("in a function", vec![("src/lib.rs", "fn f() { mod a { mod b; } }"), ("src/a/b.rs", "")], "src/a/b.rs", "a::b"),
        (
            "included source",
            vec![("src/lib.rs", "mod a { include!(\"sub/x.rs\"); }"), ("src/sub/x.rs", "mod b;"), ("src/sub/b.rs", "")],
            "src/sub/b.rs",
            "a::b",
        ),
        (
            "a macro-named inline module",
            vec![
                ("src/lib.rs", "macro_rules! m { ($n:ident) => { mod $n { const D: &str = include_str!(\"x.txt\"); } } }\nm!(a);"),
                ("src/x.txt", ""),
            ],
            "src/x.txt",
            "",
        ),
        (
            "the package directory",
            vec![
                ("src/lib.rs", "const D: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/\", \"x.txt\"),);"),
                ("data/x.txt", ""),
            ],
            "data/x.txt",
            "",
        ),
        (
            "a documentation attribute",
            vec![("src/lib.rs", "#![doc = include_str!(\"../README.md\")]"), ("README.md", "")],
            "README.md",
            "",
        ),
        (
            "a raw string among strings and comments that look like code",
            vec![
                (
                    "src/lib.rs",
                    "/* mod x; /* nested */ */ const S: &str = \"mod y;\"; const C: char = '\"'; fn f<'a>(_: &'a str) {}\nconst D: &[u8] = include_bytes!(r#\"d.bin\"#);",
                ),
                ("src/d.bin", ""),
            ],
            "src/d.bin",
            "",
        ),
    ] {
        let index = index(&package(&files));
        assert_eq!(index.incomplete_reason("p"), None, "{what}");
        assert_eq!(routes(&index, &format!("p/{path}")), [format!("p Lib p {module:?} -")], "{what}");
    }
}

#[test]
fn source_shared_across_packages_belongs_to_each_that_compiles_it() {
    let index = index(&package(&[("src/lib.rs", "#[path = \"../../shared/code.rs\"] mod code;"), ("tests/t.rs", "")])
        .with("shared/code.rs", "mod part;")
        .with("shared/part.rs", ""));
    assert_eq!(index.classify("p", "shared/part.rs"), Classification::Shipped);
    assert_eq!(index.classify("p", "shared/unused.rs"), Classification::NotCompiled);
}

// ---------------------------------------------------------------------------
// Routes that cannot be known
// ---------------------------------------------------------------------------

#[test]
fn what_cannot_be_followed_makes_the_target_incomplete() {
    for (source, expected) in [
        ("macro_rules! m { ($n:ident) => { mod $n; } }\nm!(a);", "a macro names a module"),
        ("macro_rules! m { () => { mod a; } }\nm!();", "a macro declares module `a`"),
        ("wrapper! { mod a; }", "a macro declares module `a`"),
        ("include!(concat!(env!(\"OUT_DIR\"), \"/generated.rs\"));", "`include!` has a computed path"),
        ("const D: &str = include_str!(NAME);", "`include_str!` has a computed path"),
        ("const D: &str = include_str!(\"/etc/hosts\");", "`include_str!` has a computed path"),
        ("const D: &str = include_str!(\"absent.txt\");", "`p/src/absent.txt`, which is not a file"),
        ("const D: &str = include_str!(\"../../../outside.txt\");", "outside the repository"),
        ("mod absent;", "module `absent` has no file"),
        ("mod twice;", "module `twice` has two files"),
        ("mod link;", "module `link` has no file"),
        ("#[path = \"link.rs\"] mod a;", "link.rs: a symlink"),
        ("#[cfg_attr(unix, path = \"a.rs\")] mod a;", "the path of module `a` is conditional"),
        ("#[path = \"lib.rs\"] mod again;", "a file that includes itself"),
        ("fn f() {", "unbalanced or unterminated source"),
        ("const S: &str = \"open;", "unbalanced or unterminated source"),
        ("#[macro_export] macro_rules! m { () => { include_str!(\"a.rs\") } }", "resolves where the macro is called"),
        ("macro_rules! m { () => { include_str!(\"a.rs\") } }\npub(crate) use m;", "resolves where the macro is called"),
        ("macro_rules! m { () => { include_str!(\"a.rs\") } }\nmod a;", "resolves where the macro is called"),
    ] {
        let files = package(&[
            ("src/lib.rs", source),
            ("src/a.rs", ""),
            ("src/twice.rs", ""),
            ("src/twice/mod.rs", ""),
            ("tests/t.rs", "mod helper;"),
            ("tests/helper.rs", ""),
        ])
        .with_symlink("p/src/link.rs", "a.rs");
        let index = index(&files);
        // The library could compile this too, so it is not known to be
        // test-only, although the only known route is a test's.
        let reason = unknown(&index, "p", "p/tests/helper.rs");
        assert!(reason.contains(expected), "{source}: {reason}");
        assert_eq!(index.classify("p", "p/src/lib.rs"), Classification::Shipped, "{source}");
    }
}

#[test]
fn an_incomplete_target_reaches_only_what_it_could_compile() {
    let index = index(&Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"p\", \"q\"]\n"),
        ("p/Cargo.toml", "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        ("p/src/lib.rs", "include!(concat!(env!(\"OUT_DIR\"), \"/generated.rs\"));"),
        ("q/Cargo.toml", "[package]\nname = \"q\"\nversion = \"0.1.0\"\nedition = \"2024\"\n"),
        ("q/src/lib.rs", "#[cfg(test)] mod tests;"),
        ("q/src/tests.rs", ""),
        ("q/notes.md", ""),
    ]));
    assert_eq!(unknown(&index, "p", "p/README.md"), "p/src/lib.rs:1: `include!` has a computed path");
    unknown(&index, "p", "q/src/tests.rs");
    assert_eq!(index.classify("p", "q/notes.md"), Classification::NotCompiled);
    assert_eq!(index.classify("q", "q/src/tests.rs"), Classification::TestOnly);
    // A directory whose name only starts the same is another directory.
    assert_eq!(index.classify("p", "p-other/README.md"), Classification::NotCompiled);
}

#[test]
fn an_obstacle_only_tests_compile_says_so() {
    let files = |source: &str| {
        let index = index(&package(&[("src/lib.rs", source), ("src/tests.rs", "const D: &str = include_str!(NAME);")]));
        index.targets()[0].incomplete.iter().map(|incomplete| incomplete.test_only).collect::<Vec<_>>()
    };
    assert_eq!(files("#[cfg(test)] mod tests;"), [true]);
    assert_eq!(files("mod tests;"), [false]);
    assert_eq!(files("#[cfg(test)] mod inner { const D: &str = include_str!(NAME); }"), [true]);
}

#[test]
fn a_file_the_repository_cannot_supply_is_incomplete_and_listed() {
    let files = package(&[("src/lib.rs", "mod gone;"), ("src/gone.rs", "// no object has these bytes\n")]);
    let index = index(&files.with_missing_blob("p/src/gone.rs"));
    assert_eq!(index.missing_objects().len(), 1);
    assert!(unknown(&index, "p", "p/README.md").contains("does not have this file's contents"));
}

#[test]
fn a_problem_in_a_manifest_makes_its_files_unknown() {
    let broken = package(&[("src/lib.rs", ""), ("tests/t.rs", "")]).with(
        "p/Cargo.toml",
        "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[features]\na = 1\n",
    );
    assert!(unknown(&index(&broken), "p", "p/tests/t.rs").contains("feature `a`"));
    let missing = package(&[("src/lib.rs", "")]).without("p/Cargo.toml");
    assert!(unknown(&index(&missing), "p", "p/src/lib.rs").contains("member `p`"));
    assert!(unknown(&index(&package(&[("src/lib.rs", "")])), "absent", "p/README.md").contains("not a workspace member"));
}

#[test]
fn a_test_target_no_tier_enables_is_marked() {
    let index = index(&package(&[("src/lib.rs", ""), ("tests/prompts.rs", "")]).with(
        "p/Cargo.toml",
        "[package]\nname = \"p\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[features]\nprompt-tests = []\n[[test]]\nname = \"prompts\"\nrequired-features = [\"prompt-tests\"]\n",
    ));
    let disabled: Vec<&str> =
        index.targets().iter().filter(|target| target.disabled_in_ci).map(|target| target.name.as_str()).collect();
    assert_eq!(disabled, ["prompts"]);
}

#[test]
fn paths_fold_without_leaving_the_repository() {
    for (directory, path, expected) in [
        ("a/b", "c.rs", Some("a/b/c.rs")),
        ("a/b", "./../c.rs", Some("a/c.rs")),
        ("", "a", Some("a")),
        ("a", "..", Some("")),
        ("a", "../..", None),
        ("a", "/c.rs", None),
    ] {
        assert_eq!(join(directory, path).as_deref(), expected, "{directory} {path}");
    }
}

// ---------------------------------------------------------------------------
// This repository
// ---------------------------------------------------------------------------

/// `just route-index REV…`: index each commit in one process, as a planner
/// comparing two commits does, and print what was found.
#[test]
#[ignore = "a developer report, run by `just route-index`"]
fn route_index_report() {
    let revisions = std::env::var("EVIDENCE_CLIENT_ROUTE_INDEX").expect("EVIDENCE_CLIENT_ROUTE_INDEX names commits");
    let git = GixObjects::open(&repository_root()).expect("this repository");
    let runtime = tokio::runtime::Builder::new_current_thread().build().expect("a runtime");
    let whole = Instant::now();
    for revision in revisions.split_whitespace() {
        let commit = git.resolve(revision).expect("a readable repository").expect("a full commit ID or a reference");
        let start = Instant::now();
        let index = runtime.block_on(async {
            let view = GitTreeView::open(&git, &commit).await.expect("Git answers").expect("a complete tree");
            RouteIndex::build(&view).await.expect("Git answers").expect("every manifest")
        });
        let elapsed = start.elapsed();
        let targets = index.targets();
        let packages: BTreeSet<&str> = targets.iter().map(|target| target.package.as_str()).collect();
        let incomplete: Vec<_> = targets.iter().filter(|target| !target.incomplete.is_empty()).collect();
        println!("{}", commit.0);
        println!(
            "  {} packages, {} targets ({} test), {} files, {} routes, {} missing objects",
            packages.len(),
            targets.len(),
            targets.iter().filter(|target| target.kind == TargetKind::Test).count(),
            index.files().count(),
            index.files().map(|file| index.routes(file).len()).sum::<usize>(),
            index.missing_objects().len(),
        );
        for target in targets.iter().filter(|target| target.disabled_in_ci) {
            println!("  not compiled in CI: {} {:?} {}", target.package, target.kind, target.name);
        }
        println!("  {} incomplete targets", incomplete.len());
        for target in incomplete {
            println!("    {} {:?} {}", target.package, target.kind, target.name);
            for reason in &target.incomplete {
                println!("      {reason}");
            }
        }
        println!("  indexed in {:.2} s", elapsed.as_secs_f64());
    }
    println!("total {:.2} s", whole.elapsed().as_secs_f64());
}
