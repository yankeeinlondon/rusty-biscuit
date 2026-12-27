//! L1: whether a package's lint on another system stands for Linux's, over
//! workspaces in memory.

use ci_planner::host::SourceTree;
use ci_planner::selection::portability::{Portability, Verdict};
use evidence_client::git_inputs::routes::GitTreeView;

const MACOS: &str = "macos-latest";
const WINDOWS: &str = "windows-latest";

/// `app` uses `base`, and only its tests use `helper`; `helper`'s own tests
/// use `extra`.
const FILES: &[(&str, &str)] = &[
    ("Cargo.toml", "[workspace]\nmembers = [\"app\", \"base\", \"helper\", \"extra\"]\n"),
    (
        "app/Cargo.toml",
        "[package]\nname = \"app\"\nedition = \"2024\"\n\n[dependencies]\nbase = { path = \"../base\" }\nserde = \"1\"\n\n\
         [dev-dependencies]\nhelper = { path = \"../helper\" }\n",
    ),
    ("app/src/lib.rs", "#[cfg(feature = \"x\")]\npub mod x {}\n\n#[cfg(test)]\nmod tests;\n"),
    ("app/src/tests.rs", "#[test]\nfn passes() {}\n"),
    ("app/tests/api.rs", "#[test]\nfn works() {}\n"),
    ("base/Cargo.toml", "[package]\nname = \"base\"\nedition = \"2024\"\n"),
    ("base/src/lib.rs", "pub fn base() {}\n\n#[cfg(test)]\nmod tests;\n"),
    ("base/src/tests.rs", "\n"),
    (
        "helper/Cargo.toml",
        "[package]\nname = \"helper\"\nedition = \"2024\"\n\n[dev-dependencies]\nextra = { path = \"../extra\" }\n",
    ),
    ("helper/src/lib.rs", "pub fn help() {}\n"),
    ("extra/Cargo.toml", "[package]\nname = \"extra\"\nedition = \"2024\"\n"),
    ("extra/src/lib.rs", "pub fn extra() {}\n"),
];

/// The workspace above with `edits` in place of its files.
fn tree(edits: &[(&str, &str)]) -> SourceTree {
    let mut view = GitTreeView::of_files(FILES.iter().map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec())));
    view.overlay(edits.iter().map(|(path, text)| ((*path).to_owned(), Some(text.as_bytes().to_vec()))));
    SourceTree::index(view).expect("a tree in memory answers").expect("every file is supplied")
}

#[track_caller]
fn assert_eligible(edits: &[(&str, &str)], supplier: &str) {
    let tree = tree(edits);
    assert_eq!(Portability::new(&tree).verdict("app", supplier).expect("a verdict"), Verdict::Eligible);
}

#[track_caller]
fn assert_refused(edits: &[(&str, &str)], supplier: &str, reason: &str) {
    let tree = tree(edits);
    let verdict = Portability::new(&tree).verdict("app", supplier).expect("a verdict");
    assert_eq!(verdict, Verdict::Refused(reason.to_owned()));
}

/// `app`'s manifest with `more` after it.
fn app_manifest(more: &str) -> String {
    let (_, manifest) = FILES.iter().find(|(path, _)| *path == "app/Cargo.toml").expect("app's manifest");
    format!("{manifest}\n{more}")
}

#[test]
fn a_package_without_system_conditions_is_eligible_everywhere() {
    assert_eligible(&[], MACOS);
    assert_eligible(&[], WINDOWS);
}

#[test]
fn a_linux_condition_is_refused_by_file_line_and_predicate() {
    assert_refused(
        &[("app/src/lib.rs", "pub fn a() {}\n\n#[cfg(target_os = \"linux\")]\npub fn b() {}\n")],
        MACOS,
        "app/src/lib.rs:3: cfg(target_os = \"linux\") is true on Linux and false on macOS",
    );
    assert_refused(
        &[("app/src/lib.rs", "#[cfg(any(feature = \"x\", target_os = \"linux\"))]\npub fn b() {}\n")],
        WINDOWS,
        "app/src/lib.rs:1: cfg(any(feature = \"x\", target_os = \"linux\")) is true on Linux and undecided \
         (feature = \"x\") on Windows",
    );
}

#[test]
fn a_cfg_macro_counts_like_the_attribute() {
    assert_refused(
        &[("app/src/lib.rs", "pub fn a() -> bool {\n    cfg!(target_os = \"macos\")\n}\n")],
        MACOS,
        "app/src/lib.rs:2: cfg!(target_os = \"macos\") is false on Linux and true on macOS",
    );
}

#[test]
fn a_unix_condition_separates_only_windows() {
    let edits = [("app/src/lib.rs", "#[cfg(unix)]\npub fn a() {}\n#[cfg(not(unix))]\npub fn a() {}\n")];
    assert_eligible(&edits, MACOS);
    assert_refused(&edits, WINDOWS, "app/src/lib.rs:1: cfg(unix) is true on Linux and false on Windows");
}

#[test]
fn a_condition_only_a_test_target_has_counts() {
    assert_refused(
        &[("app/tests/api.rs", "#[cfg(target_arch = \"x86_64\")]\n#[test]\nfn works() {}\n")],
        MACOS,
        "app/tests/api.rs:1: cfg(target_arch = \"x86_64\") is true on Linux and false on macOS",
    );
    assert_refused(
        &[("app/src/tests.rs", "#![cfg_attr(target_env = \"gnu\", ignore)]\n")],
        WINDOWS,
        "app/src/tests.rs:1: cfg_attr(target_env = \"gnu\", ..) is true on Linux and false on Windows",
    );
}

#[test]
fn a_dependency_of_one_system_is_refused() {
    let manifest = app_manifest("[target.'cfg(target_os = \"linux\")'.dependencies]\nrustix = \"1\"\n");
    assert_refused(
        &[("app/Cargo.toml", &manifest)],
        MACOS,
        "app/Cargo.toml:12: [target.'cfg(target_os = \"linux\")'] is true on Linux and false on macOS (for `rustix`)",
    );
    let manifest = app_manifest("[target.x86_64-unknown-linux-gnu.dev-dependencies]\nrustix = \"1\"\n");
    assert_refused(
        &[("app/Cargo.toml", &manifest)],
        MACOS,
        "app/Cargo.toml:12: [target.'x86_64-unknown-linux-gnu'] is true on Linux and false on macOS (for `rustix`)",
    );
    let manifest = app_manifest("[target.'cfg(unix)'.dependencies]\nrustix = \"1\"\n");
    assert_eligible(&[("app/Cargo.toml", &manifest)], MACOS);
    // Neither system builds it, so its code does not count either.
    let manifest = app_manifest("[target.'cfg(windows)'.dependencies]\nextra = { path = \"../extra\" }\n");
    assert_eligible(
        &[("app/Cargo.toml", &manifest), ("extra/src/lib.rs", "#[cfg(target_os = \"linux\")]\npub fn extra() {}\n")],
        MACOS,
    );
}

#[test]
fn one_registry_dependency_with_other_features_per_system_is_refused() {
    let manifest = app_manifest("[target.'cfg(target_os = \"macos\")'.dependencies]\nserde = { version = \"1\", features = [\"rc\"] }\n");
    assert_refused(
        &[("app/Cargo.toml", &manifest)],
        MACOS,
        "app/Cargo.toml:12: [target.'cfg(target_os = \"macos\")'] is false on Linux and true on macOS (for `serde`)",
    );
}

#[test]
fn a_workspace_dependency_must_be_portable_as_well() {
    assert_refused(
        &[("base/src/lib.rs", "#[cfg(target_os = \"linux\")]\npub fn base() {}\n")],
        MACOS,
        "base (a workspace dependency): base/src/lib.rs:1: cfg(target_os = \"linux\") is true on Linux and false on macOS",
    );
    assert_refused(
        &[("helper/build.rs", "fn main() {}\n")],
        MACOS,
        "helper (a workspace dependency): helper/build.rs: a build script may generate different code on each system",
    );
}

#[test]
fn what_only_a_dependency_s_own_tests_use_does_not_count() {
    let linux = "#[cfg(target_os = \"linux\")]\npub fn only() {}\n";
    assert_eligible(&[("extra/src/lib.rs", linux), ("base/src/tests.rs", linux), ("base/tests/own.rs", linux)], MACOS);
}

#[test]
fn code_made_while_building_is_refused() {
    assert_refused(
        &[("app/build.rs", "fn main() {}\n")],
        MACOS,
        "app/build.rs: a build script may generate different code on each system",
    );
    assert_refused(
        &[("base/Cargo.toml", "[package]\nname = \"base\"\nedition = \"2024\"\n\n[lib]\nproc-macro = true\n")],
        MACOS,
        "base (a workspace dependency): base/src/lib.rs: a procedural macro may generate different code on each system",
    );
}

#[test]
fn a_condition_that_is_not_understood_is_refused() {
    assert_refused(
        &[("app/src/lib.rs", "#[cfg(all(windows, tokio_unstable))]\npub fn a() {}\n")],
        MACOS,
        "app/src/lib.rs:1: cfg(all(windows, tokio_unstable)) uses `tokio_unstable`, whose value is not known",
    );
    assert_refused(
        &[("app/src/lib.rs", "macro_rules! on {\n    ($os:meta) => { #[cfg($os)] mod a {} };\n}\n")],
        MACOS,
        "app/src/lib.rs:2: cfg($os) is a condition that cannot be read",
    );
}

#[test]
fn code_that_is_not_all_known_is_refused_but_embedded_text_is_not() {
    assert_refused(
        &[("app/src/lib.rs", "include!(concat!(env!(\"OUT_DIR\"), \"/table.rs\"));\n")],
        MACOS,
        "app/src/lib.rs:1: `include!` has a computed path, so its code is not all known",
    );
    assert_refused(
        &[("app/Cargo.toml", "[package]\nname = \"app\"\nedition = \"2024\"\n\n[dependencies]\nout = { path = \"../out\" }\n")],
        MACOS,
        "app/Cargo.toml: `out` at `out` is not a workspace member, so its code is not known",
    );
    assert_eligible(
        &[
            ("app/src/lib.rs", "pub const A: &str = include_str!(concat!(env!(\"X\"), \"/a.txt\"));\npub const B: &str = include_str!(\"b.md\");\n"),
            ("app/src/b.md", "it's (not Rust: #[cfg(target_os = \"linux\")]\n"),
        ],
        MACOS,
    );
}

#[test]
fn an_unknown_package_or_supplier_is_refused() {
    let tree = tree(&[]);
    let mut portability = Portability::new(&tree);
    let mut refusal = |package, supplier| match portability.verdict(package, supplier).expect("a verdict") {
        Verdict::Refused(reason) => reason,
        Verdict::Eligible => panic!("{package} on {supplier} is eligible"),
    };
    assert_eq!(refusal("other", MACOS), "`other` is not a workspace member");
    assert_eq!(refusal("app", "wsl2-ubuntu"), "`wsl2-ubuntu` does not supply lint for Linux");
    assert_eq!(refusal("app", "ubuntu-latest"), "`ubuntu-latest` does not supply lint for Linux");
}

#[test]
fn one_analysis_keeps_its_answers_apart_by_role_and_supplier() {
    let tree = tree(&[("base/src/tests.rs", "#[cfg(unix)]\nfn on_unix() {}\n")]);
    let mut portability = Portability::new(&tree);
    let mut eligible = |package, supplier| portability.verdict(package, supplier).expect("a verdict") == Verdict::Eligible;
    assert!(eligible("app", WINDOWS));
    assert!(!eligible("base", WINDOWS));
    assert!(eligible("base", MACOS));
    assert!(eligible("app", WINDOWS));
}
