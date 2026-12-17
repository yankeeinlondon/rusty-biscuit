//! The runnable tests a blast-radius change reaches, through the public
//! `tree_hugger::blast_radius` API: test entry points, reference paths,
//! placements and selectors, file fallback, and the per-change coverage.
//! Each fixture is a scratch Git repository with a small Cargo package.

use std::num::NonZeroUsize;

use tree_hugger::{
    BlastEntry, BlastRadiusReport, DependentSearch, NameMatch, RunnerPlacement, SymbolBlast, TestDependent,
    TestDiscoveryStatus, TestPlacement, portable_relative,
};

use crate::resolution_support::{Repo, dependents, request, symbol};

pub(crate) const MANIFEST: &str = "[package]\nname = \"demo\"\nedition = \"2021\"\n";

/// `blast_radius` from the repository root to `depth`, name-only test paths
/// followed when `opt_in`.
pub(crate) fn run(repo: &Repo, depth: usize, opt_in: bool) -> BlastRadiusReport {
    let mut request = request(repo.path(), depth);
    request.dependents = DependentSearch::Search {
        depth: NonZeroUsize::new(depth).unwrap(),
        include_name_only: false,
        include_name_only_test_paths: opt_in,
    };
    tree_hugger::blast_radius(request).unwrap()
}

/// One test per line:
/// `selection @distance tier path#owner -> placement`, where placement is
/// the nextest filter, or `unplaced reason` with the target kind and name
/// when known.
pub(crate) fn tests(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    symbol(report, name).tests.as_ref().expect("tests were searched").iter().map(|test| line(report, test)).collect()
}

pub(crate) fn line(report: &BlastRadiusReport, test: &TestDependent) -> String {
    let tier = test.tier.map_or_else(|| "-".to_string(), |tier| format!("{tier:?}"));
    let placement = match &test.placement {
        TestPlacement::Placed(RunnerPlacement::Nextest(nextest)) => nextest.filter.clone().unwrap(),
        TestPlacement::Unplaced { reason, nextest } => {
            let target = nextest
                .as_ref()
                .and_then(|nextest| nextest.target.as_ref())
                .map(|target| format!(" {}:{}", target.kind.as_str(), target.name.as_deref().unwrap_or("?")))
                .unwrap_or_default();
            format!("unplaced {reason:?}{target}")
        }
    };
    format!(
        "{:?} @{} {tier} {}#{} -> {placement}",
        test.selection,
        test.distance,
        portable_relative(&test.file, &report.root),
        test.owner.qualified_name
    )
}

/// The witness of the test of `owner` at the given position as
/// `path#owner written@line`, steps from the change toward the test.
pub(crate) fn witness(report: &BlastRadiusReport, test: &TestDependent) -> Vec<String> {
    test.evidence
        .iter()
        .map(|step| {
            let owner = step.owner.as_ref().map_or("-", |owner| owner.qualified_name.as_str());
            let dangling = if step.dangling { " dangling" } else { "" };
            format!(
                "{}#{owner} {}@{}{dangling}",
                portable_relative(&step.file, &report.root),
                step.site.written,
                step.site.span.start.line
            )
        })
        .collect()
}

/// `(unfollowed, unexpanded, ownerless, unresolved)` of a change.
pub(crate) fn limits(symbol: &SymbolBlast) -> (usize, usize, usize, usize) {
    let coverage = &symbol.test_discovery;
    (
        coverage.name_only_helper_sites_unfollowed,
        coverage.unexpanded_helpers,
        coverage.ownerless_sites_without_tests,
        coverage.unresolved_placement_sites,
    )
}

const LIB: &str = "\
pub fn parse(x: u32) -> u32 {
    x + 1
}

pub fn helper() -> u32 {
    parse(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct() {
        assert_eq!(parse(1), 2);
    }

    #[test]
    fn via_helper() {
        assert_eq!(helper(), 2);
    }
}
";

fn library() -> Repo {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", LIB)]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    repo
}

#[test]
fn depth_one_selects_direct_tests_and_counts_the_unexpanded_helper() {
    let repo = library();
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#tests::direct -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::direct)",
    ]);
    let parse = symbol(&report, "parse");
    assert_eq!(parse.test_discovery.status, TestDiscoveryStatus::Searched);
    assert_eq!(parse.test_discovery.depth, Some(1));
    assert_eq!(limits(parse), (0, 1, 0, 0));
}

#[test]
fn depth_two_follows_the_helper_to_its_test() {
    let repo = library();
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#tests::direct -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::direct)",
        "ReferencePath @2 Established src/lib.rs#tests::via_helper -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::via_helper)",
    ]);
    let found = symbol(&report, "parse").tests.as_ref().unwrap();
    assert_eq!(witness(&report, &found[1]), ["src/lib.rs#helper parse@6", "src/lib.rs#tests::via_helper helper@20"]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
    let _ = (NameMatch::Exact, BlastEntry::Symbol);
}

/// The test list of `name` and every one of its witnesses, as
/// `line | step, step`.
fn witnessed(report: &BlastRadiusReport, name: &str) -> Vec<String> {
    symbol(report, name)
        .tests
        .as_ref()
        .expect("tests were searched")
        .iter()
        .map(|test| format!("{} | {}", line(report, test), witness(report, test).join(", ")))
        .collect()
}

/// `blast_radius` to depth 1 with the ordinary name-only listing set to
/// `include_name_only`; the test search follows proven edges only.
fn run_listing(repo: &Repo, include_name_only: bool) -> BlastRadiusReport {
    let mut request = request(repo.path(), 1);
    request.dependents = DependentSearch::Search {
        depth: NonZeroUsize::new(1).unwrap(),
        include_name_only,
        include_name_only_test_paths: false,
    };
    tree_hugger::blast_radius(request).unwrap()
}

fn placed(path: &str) -> String {
    format!("package(=demo) & kind(lib) & binary(=demo) & test(={path})")
}

#[test]
fn a_shared_helper_selects_every_test_using_it_for_every_change_reaching_it() {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", "\
pub fn parse(x: u32) -> u32 {
    x + 1
}

pub fn other(x: u32) -> u32 {
    x * 2
}

pub fn helper() -> u32 {
    parse(1) + other(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one() {
        assert_eq!(helper(), 4);
    }

    #[test]
    fn two() {
        assert_eq!(helper(), 4);
    }
}
")]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    repo.edit("src/lib.rs", "x * 2", "x * 3");
    let report = run(&repo, 2, false);
    for (name, site) in [("parse", "parse@10"), ("other", "other@10")] {
        assert_eq!(witnessed(&report, name), [
            format!("ReferencePath @2 Established src/lib.rs#tests::one -> {} | src/lib.rs#helper {site}, src/lib.rs#tests::one helper@19", placed("tests::one")),
            format!("ReferencePath @2 Established src/lib.rs#tests::two -> {} | src/lib.rs#helper {site}, src/lib.rs#tests::two helper@24", placed("tests::two")),
        ], "{name}");
        assert_eq!(limits(symbol(&report, name)), (0, 0, 0, 0), "{name}");
    }
}

const CYCLE: &str = "\
pub fn parse(x: u32) -> u32 {
    x + 1
}

pub fn ping(n: u32) -> u32 {
    if n == 0 { parse(n) } else { pong(n - 1) }
}

pub fn pong(n: u32) -> u32 {
    ping(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base() {
        assert_eq!(ping(0), 1);
    }

    #[test]
    fn calls_base() {
        base();
    }

    #[test]
    fn calls_pong() {
        assert_eq!(pong(1), 1);
    }
}
";

#[test]
fn mutual_recursion_stops_and_a_test_calling_a_test_is_reached() {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", CYCLE)]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    let expected = [
        format!("ReferencePath @2 Established src/lib.rs#tests::base -> {} | src/lib.rs#ping parse@6, src/lib.rs#tests::base ping@19", placed("tests::base")),
        format!(
            "ReferencePath @3 Established src/lib.rs#tests::calls_base -> {} | src/lib.rs#ping parse@6, src/lib.rs#tests::base ping@19, src/lib.rs#tests::calls_base base@24",
            placed("tests::calls_base")
        ),
        format!(
            "ReferencePath @3 Established src/lib.rs#tests::calls_pong -> {} | src/lib.rs#ping parse@6, src/lib.rs#pong ping@10, src/lib.rs#tests::calls_pong pong@29",
            placed("tests::calls_pong")
        ),
    ];
    for depth in [3, 6] {
        let report = run(&repo, depth, false);
        assert_eq!(witnessed(&report, "parse"), expected, "depth {depth}");
        // `pong` reaches `ping` again: an expanded state, never a boundary.
        assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0), "depth {depth}");
    }
    // At depth 2 the test `base` is selected, and `pong` is left unexpanded.
    let report = run(&repo, 2, false);
    assert_eq!(tests(&report, "parse"), [format!("ReferencePath @2 Established src/lib.rs#tests::base -> {}", placed("tests::base"))]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 1, 0, 0));
}

#[test]
fn repeated_references_in_one_test_select_it_once() {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", "\
pub fn parse(x: u32) -> u32 {
    x + 1
}

pub fn helper() -> u32 {
    parse(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn twice() {
        assert_eq!(helper() + helper(), 4);
        assert_eq!(parse(1) + parse(2), 5);
    }
}
")]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    let report = run(&repo, 2, false);
    assert_eq!(witnessed(&report, "parse"), [format!(
        "ReferencePath @1 Established src/lib.rs#tests::twice -> {} | src/lib.rs#tests::twice parse@16",
        placed("tests::twice")
    )]);
}

#[test]
fn equally_short_paths_keep_the_strongest_weakest_tier_and_its_witness() {
    // `helper_x` is reached from `parse` through a glob, a `Resolved` edge;
    // `helper_b`'s path is all `Established`. Its file sorts before and
    // after `src/lib.rs`, so either path can be found first.
    for module in ["a", "z"] {
        let lib = "\
pub mod MODULE;

pub fn parse(x: u32) -> u32 {
    x + 1
}

pub fn helper_b() -> u32 {
    parse(2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both() {
        assert_eq!(MODULE::helper_x() + helper_b(), 5);
    }
}
"
        .replace("MODULE", module);
        let other = format!("src/{module}.rs");
        let repo = Repo::committed(&[
            ("Cargo.toml", MANIFEST),
            ("src/lib.rs", &lib),
            (&other, "use crate::*;\n\npub fn helper_x() -> u32 {\n    parse(1)\n}\n"),
        ]);
        repo.edit("src/lib.rs", "x + 1", "x + 2");
        let report = run(&repo, 2, false);
        assert_eq!(dependents(&report, "parse"), [
            "Established src/lib.rs#helper_b — Call parse@8:5".to_string(),
            format!("Resolved {other}#helper_x — Call parse@4:5"),
            format!("Established @2 src/lib.rs#tests::both — Usage {module}::helper_x@17:23, Usage helper_b@17:36"),
        ]);
        assert_eq!(witnessed(&report, "parse"), [format!(
            "ReferencePath @2 Established src/lib.rs#tests::both -> {} | src/lib.rs#helper_b parse@8, src/lib.rs#tests::both helper_b@17",
            placed("tests::both")
        )], "{module}");
    }
}

const CHECKS: &str = "\
const _: u32 = crate::parse(0);

#[test]
fn precise() {
    assert_eq!(crate::helper(), 2);
}

#[test]
fn bystander() {
    assert!(true);
}
";

#[test]
fn a_longer_precise_path_wins_over_a_shorter_file_fallback() {
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "pub mod checks;\n\npub const fn parse(x: u32) -> u32 {\n    x + 1\n}\n\npub fn helper() -> u32 {\n    parse(1)\n}\n"),
        ("src/checks.rs", CHECKS),
    ]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    // The ownerless `const _` initializer selects both tests of its file.
    let report = run(&repo, 1, false);
    assert_eq!(witnessed(&report, "parse"), [
        format!("FileFallback @1 - src/checks.rs#precise -> {} | src/checks.rs#- crate::parse@1", placed("checks::precise")),
        format!("FileFallback @1 - src/checks.rs#bystander -> {} | src/checks.rs#- crate::parse@1", placed("checks::bystander")),
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 1, 0, 0));
    // One level deeper the reference path through `helper` replaces it.
    let report = run(&repo, 2, false);
    assert_eq!(witnessed(&report, "parse"), [
        format!("FileFallback @1 - src/checks.rs#bystander -> {} | src/checks.rs#- crate::parse@1", placed("checks::bystander")),
        format!(
            "ReferencePath @2 Resolved src/checks.rs#precise -> {} | src/lib.rs#helper parse@8, src/checks.rs#precise crate::helper@5",
            placed("checks::precise")
        ),
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
}

#[test]
fn an_ownerless_site_selects_the_tests_of_an_inline_test_module_in_its_file() {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", "\
pub const fn parse(x: u32) -> u32 {
    x + 1
}

pub fn helper() -> u32 {
    parse(1)
}

const _: u32 = parse(0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn precise() {
        assert_eq!(helper(), 2);
    }

    #[test]
    fn bystander() {
        assert!(true);
    }
}
")]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    let report = run(&repo, 2, false);
    assert!(dependents(&report, "parse").contains(&"Established src/lib.rs#[1:25] — Call parse@9:16".to_string()));
    assert_eq!(witnessed(&report, "parse"), [
        format!("FileFallback @1 - src/lib.rs#tests::bystander -> {} | src/lib.rs#- parse@9", placed("tests::bystander")),
        format!(
            "ReferencePath @2 Established src/lib.rs#tests::precise -> {} | src/lib.rs#helper parse@6, src/lib.rs#tests::precise helper@17",
            placed("tests::precise")
        ),
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
}

#[test]
fn an_added_or_modified_test_selects_itself_at_distance_zero() {
    let repo = library();
    repo.edit("src/lib.rs", "x + 2", "x + 1");
    repo.edit("src/lib.rs", "assert_eq!(parse(1), 2);", "assert_eq!(parse(2), 3);");
    repo.edit(
        "src/lib.rs",
        "    #[test]\n    fn via_helper",
        "    #[test]\n    fn added() {\n        assert!(true);\n    }\n\n    #[test]\n    fn via_helper",
    );
    let report = run(&repo, 1, false);
    for name in ["direct", "added"] {
        let path = format!("tests::{name}");
        assert_eq!(witnessed(&report, name), [format!("ChangedTest @0 - src/lib.rs#{path} -> {} | ", placed(&path))]);
        assert_eq!(limits(symbol(&report, name)), (0, 0, 0, 0), "{name}");
    }
}

#[test]
fn a_removed_test_never_selects_itself() {
    let repo = Repo::committed(&[("Cargo.toml", MANIFEST), ("src/lib.rs", "\
pub fn parse(x: u32) -> u32 {
    x + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gone() {
        assert_eq!(parse(1), 2);
    }

    #[test]
    fn caller() {
        gone();
    }
}
")]);
    repo.edit("src/lib.rs", "    #[test]\n    fn gone() {\n        assert_eq!(parse(1), 2);\n    }\n\n", "");
    let report = run(&repo, 2, false);
    assert_eq!(witnessed(&report, "gone"), [format!(
        "ReferencePath @1 Established src/lib.rs#tests::caller -> {} | src/lib.rs#tests::caller gone@11 dangling",
        placed("tests::caller")
    )]);
}

#[test]
fn a_removed_helper_is_followed_from_its_dangling_uses_through_current_helpers() {
    let repo = library();
    repo.edit("src/lib.rs", "pub fn parse(x: u32) -> u32 {\n    x + 2\n}\n\n", "");
    let report = run(&repo, 2, false);
    assert_eq!(dependents(&report, "parse"), [
        "Established dangling src/lib.rs#helper — Call parse@2:5",
        "Established dangling src/lib.rs#tests::direct — Usage parse@11:20",
        "Established @2 src/lib.rs#tests::via_helper — Usage helper@16:20",
    ]);
    // Only the first step, the surviving use of the removed declaration,
    // is dangling.
    assert_eq!(witnessed(&report, "parse"), [
        format!("ReferencePath @1 Established src/lib.rs#tests::direct -> {} | src/lib.rs#tests::direct parse@11 dangling", placed("tests::direct")),
        format!(
            "ReferencePath @2 Established src/lib.rs#tests::via_helper -> {} | src/lib.rs#helper parse@2 dangling, src/lib.rs#tests::via_helper helper@16",
            placed("tests::via_helper")
        ),
    ]);
}

/// `parse` has two candidate module files, so every use of it is
/// name-only (`ambiguous_module_route`).
fn name_only_package() -> Repo {
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "pub mod foo;\nmod caller;\n"),
        ("src/foo.rs", "pub fn parse() -> u8 {\n    1\n}\n"),
        ("src/foo/mod.rs", "pub fn parse() -> u8 {\n    3\n}\n"),
        (
            "src/caller.rs",
            "use crate::foo::parse;\n\npub fn helper() -> u8 {\n    parse()\n}\n\n#[test]\nfn direct() {\n    parse();\n}\n\n#[test]\nfn via() {\n    helper();\n}\n",
        ),
    ]);
    repo.edit("src/foo.rs", "1\n", "2\n");
    repo
}

const NAME_ONLY_DEPENDENTS: [&str; 2] = [
    "NameOnly src/caller.rs#helper — Call parse@4:5 (ambiguous_module_route)",
    "NameOnly src/caller.rs#direct — Call parse@9:5 (ambiguous_module_route)",
];

#[test]
fn a_direct_name_only_reference_selects_its_test_but_a_helper_is_not_followed_by_default() {
    let repo = name_only_package();
    let report = run(&repo, 2, false);
    assert_eq!(dependents(&report, "parse"), NAME_ONLY_DEPENDENTS);
    assert_eq!(witnessed(&report, "parse"), [format!(
        "ReferencePath @1 NameOnly src/caller.rs#direct -> {} | src/caller.rs#direct parse@9",
        placed("caller::direct")
    )]);
    assert_eq!(limits(symbol(&report, "parse")), (1, 0, 0, 0));
}

#[test]
fn the_opt_in_follows_a_name_only_helper_and_later_proven_edges_keep_the_path_name_only() {
    let repo = name_only_package();
    let report = run(&repo, 2, true);
    assert_eq!(witnessed(&report, "parse"), [
        format!("ReferencePath @1 NameOnly src/caller.rs#direct -> {} | src/caller.rs#direct parse@9", placed("caller::direct")),
        format!(
            "ReferencePath @2 NameOnly src/caller.rs#via -> {} | src/caller.rs#helper parse@4, src/caller.rs#via helper@14",
            placed("caller::via")
        ),
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 0));
    assert!(symbol(&report, "parse").test_discovery.include_name_only_test_paths);
}

#[test]
fn ordinary_dependents_are_identical_with_and_without_the_opt_in() {
    let repo = name_only_package();
    for depth in [1, 2] {
        let (off, on) = (run(&repo, depth, false), run(&repo, depth, true));
        assert_eq!(dependents(&off, "parse"), dependents(&on, "parse"), "depth {depth}");
        assert_eq!(
            format!("{:?}", symbol(&off, "parse").dependents),
            format!("{:?}", symbol(&on, "parse").dependents),
            "depth {depth}"
        );
        assert_eq!(format!("{:?}", off.coverage), format!("{:?}", on.coverage), "depth {depth}");
    }
    let repo = library();
    let (off, on) = (run(&repo, 1, false), run(&repo, 1, true));
    assert_eq!(format!("{:?}", symbol(&off, "parse").dependents), format!("{:?}", symbol(&on, "parse").dependents));
}

#[test]
fn the_five_file_name_only_listing_threshold_never_changes_the_tests() {
    let mut files = vec![
        ("Cargo.toml".to_string(), MANIFEST.to_string()),
        ("src/lib.rs".to_string(), "pub mod foo;\nmod c1;\nmod c2;\nmod c3;\nmod c4;\nmod c5;\nmod c6;\n".to_string()),
        ("src/foo.rs".to_string(), "pub fn parse() -> u8 {\n    1\n}\n".to_string()),
        ("src/foo/mod.rs".to_string(), "pub fn parse() -> u8 {\n    3\n}\n".to_string()),
    ];
    for n in 1..=6 {
        files.push((format!("src/c{n}.rs"), "use crate::foo::parse;\n\n#[test]\nfn check() {\n    parse();\n}\n".to_string()));
    }
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let repo = Repo::committed(&files);
    repo.edit("src/foo.rs", "1\n", "2\n");
    let expected: Vec<String> = (1..=6)
        .map(|n| format!("ReferencePath @1 NameOnly src/c{n}.rs#check -> {}", placed(&format!("c{n}::check"))))
        .collect();
    let (hidden, listed) = (run_listing(&repo, false), run_listing(&repo, true));
    // Six files of name-only evidence: the ordinary rows are hidden unless
    // listed explicitly.
    assert_eq!(dependents(&hidden, "parse"), Vec::<String>::new());
    assert_eq!(dependents(&listed, "parse").len(), 6);
    assert_eq!(tests(&hidden, "parse"), expected);
    assert_eq!(tests(&listed, "parse"), expected);
}

#[test]
fn an_unfollowed_name_only_helper_site_is_counted_beside_a_selected_test() {
    let repo = name_only_package();
    let report = run(&repo, 1, false);
    assert_eq!(tests(&report, "parse"), [format!("ReferencePath @1 NameOnly src/caller.rs#direct -> {}", placed("caller::direct"))]);
    assert_eq!(limits(symbol(&report, "parse")), (1, 0, 0, 0));
}

#[test]
fn with_the_opt_in_a_name_only_helper_at_the_bound_is_counted_as_unexpanded() {
    let repo = name_only_package();
    let report = run(&repo, 1, true);
    assert_eq!(tests(&report, "parse"), [format!("ReferencePath @1 NameOnly src/caller.rs#direct -> {}", placed("caller::direct"))]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 1, 0, 0));
}

#[test]
fn an_ownerless_site_in_a_file_without_tests_is_counted_beside_a_selected_test() {
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "pub mod table;\n\npub const fn parse(x: u32) -> u32 {\n    x + 1\n}\n\n#[test]\nfn direct() {\n    assert_eq!(parse(1), 2);\n}\n"),
        ("src/table.rs", "const _: u32 = crate::parse(0);\n"),
    ]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    let report = run(&repo, 1, false);
    assert!(dependents(&report, "parse").contains(&"Resolved src/table.rs#[1:2] — Call crate::parse@1:23".to_string()), "{:?}", dependents(&report, "parse"));
    assert_eq!(tests(&report, "parse"), [format!("ReferencePath @1 Established src/lib.rs#direct -> {}", placed("direct"))]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 1, 0));
}

#[test]
fn a_site_without_a_proven_placement_is_counted_beside_a_selected_test() {
    // `src/orphan.rs` is not in the module tree, so its use has no placement.
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "pub fn parse(x: u32) -> u32 {\n    x + 1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn direct() {\n        assert_eq!(super::parse(1), 2);\n    }\n}\n"),
        ("src/orphan.rs", "use crate::parse;\n\n#[test]\nfn orphan() {\n    parse(1);\n}\n"),
    ]);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    let report = run(&repo, 1, false);
    assert_eq!(dependents(&report, "parse"), [
        "Established src/lib.rs#tests::direct — Usage super::parse@9:27",
        "NameOnly src/orphan.rs#orphan — Call parse@5:5 (module_not_in_tree)",
    ]);
    assert_eq!(tests(&report, "parse"), [
        format!("ReferencePath @1 Established src/lib.rs#tests::direct -> {}", placed("tests::direct")),
        "ReferencePath @1 NameOnly src/orphan.rs#orphan -> unplaced NoCrateRoot".to_string(),
    ]);
    assert_eq!(limits(symbol(&report, "parse")), (0, 0, 0, 1));
}

#[test]
fn owners_carry_their_test_flags_and_a_test_selected_by_its_file_needs_no_matching_change() {
    let repo = library();
    // A declaration selector keeps only `parse`: the reached tests are not
    // changes, and are still found in the package.
    repo.edit("src/lib.rs", "assert_eq!(helper(), 2);", "assert_eq!(helper(), 3);");
    let mut selected = request(repo.path(), 2);
    selected.query = selected.query.name(tree_hugger::file::pattern::NamePattern::exact("parse"));
    selected.has_declaration_selectors = true;
    selected.dependents = DependentSearch::Search {
        depth: NonZeroUsize::new(2).unwrap(),
        include_name_only: false,
        include_name_only_test_paths: false,
    };
    let report = tree_hugger::blast_radius(selected).unwrap();
    assert_eq!(report.entries.len(), 1, "only `parse` is a selected change");
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#tests::direct -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::direct)",
        "ReferencePath @2 Established src/lib.rs#tests::via_helper -> package(=demo) & kind(lib) & binary(=demo) & test(=tests::via_helper)",
    ]);
    let found = symbol(&report, "parse").dependents.as_ref().unwrap();
    let flags: Vec<(String, bool, bool)> = found
        .dependents
        .iter()
        .filter_map(|dependent| dependent.owner.as_ref())
        .map(|owner| (owner.qualified_name.clone(), owner.is_test, owner.is_runnable_test))
        .collect();
    assert_eq!(flags, [
        ("helper".to_string(), false, false),
        ("tests::direct".to_string(), true, true),
        ("tests::via_helper".to_string(), true, true),
    ]);
    let step = &symbol(&report, "parse").tests.as_ref().unwrap()[1].evidence[0];
    let owner = step.owner.as_ref().unwrap();
    assert_eq!((owner.qualified_name.as_str(), owner.is_test, owner.is_runnable_test), ("helper", false, false));
}

#[test]
fn recovered_and_unreadable_sources_limit_the_test_search_without_failing_it() {
    let repo = Repo::committed(&[
        ("Cargo.toml", MANIFEST),
        ("src/lib.rs", "mod broken;\nmod lost;\n\npub fn parse() -> u32 {\n    1\n}\n\n#[test]\nfn direct() {\n    parse();\n}\n"),
        ("src/broken.rs", "pub fn uses() -> u32 {\n    crate::parse()\n}\n"),
        ("src/lost.rs", "pub fn other() {}\n"),
    ]);
    repo.edit("src/lib.rs", "    1\n", "    2\n");
    repo.edit("src/broken.rs", "crate::parse()\n}", "crate::parse(\n}");
    repo.unreadable("src/lost.rs");
    let report = run(&repo, 1, false);
    let coverage = report.coverage.test_search.as_ref().expect("the test search ran");
    let relative = |path: &std::path::Path| portable_relative(path, &report.root);
    assert_eq!(coverage.limited_files.iter().map(|file| relative(&file.path)).collect::<Vec<_>>(), ["src/broken.rs"]);
    assert_eq!(coverage.inaccessible.iter().map(|file| relative(&file.path)).collect::<Vec<_>>(), ["src/lost.rs"]);
    let parse = symbol(&report, "parse");
    assert_eq!(parse.test_discovery.status, TestDiscoveryStatus::Searched);
    // The direct test is still listed: its evidence is in the seed's own file.
    assert_eq!(tests(&report, "parse"), [
        "ReferencePath @1 Established src/lib.rs#direct -> package(=demo) & kind(lib) & binary(=demo) & test(=direct)",
    ]);
}

/// A package whose `src/lib.rs` declares `helper` (changed from `x + 1` to
/// `x + 2`) followed by `rest`.
fn helper_package(rest: &str, extra: &[(&str, &str)]) -> Repo {
    let lib = format!("pub fn helper(x: u32) -> u32 {{\n    x + 1\n}}\n{rest}");
    let mut files = vec![("Cargo.toml", MANIFEST), ("src/lib.rs", lib.as_str())];
    files.extend_from_slice(extra);
    let repo = Repo::committed(&files);
    repo.edit("src/lib.rs", "x + 1", "x + 2");
    repo
}

/// `helper_package` with an inline test module importing with `import` and
/// testing with `body`.
fn inline_tests(import: &str, body: &str) -> Repo {
    helper_package(&format!("\n#[cfg(test)]\nmod tests {{\n    {import}\n\n    #[test]\n    fn t() {{\n        {body}\n    }}\n}}\n"), &[])
}

/// Asserts the dependents and witnessed tests of the changed `helper` at
/// depth 3, with every discovery limit at zero.
#[track_caller]
fn assert_helper_reaches(repo: &Repo, dependent_rows: &[&str], test_rows: &[String]) {
    let report = run(repo, 3, false);
    assert_eq!(dependents(&report, "helper"), dependent_rows);
    assert_eq!(witnessed(&report, "helper"), test_rows);
    assert_eq!(limits(symbol(&report, "helper")), (0, 0, 0, 0));
}

/// `tests::t` selected at distance 1 from its use of `helper` written
/// `written` on line 11.
fn direct_t(written: &str) -> Vec<String> {
    vec![format!("ReferencePath @1 Established src/lib.rs#tests::t -> {} | src/lib.rs#tests::t {written}@11", placed("tests::t"))]
}

#[test]
fn a_same_file_named_import_from_super_selects_its_inline_test() {
    let repo = inline_tests("use super::helper;", "assert_eq!(helper(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage helper@11:20"], &direct_t("helper"));
}

#[test]
fn a_same_file_named_import_from_crate_selects_its_inline_test() {
    let repo = inline_tests("use crate::helper;", "assert_eq!(helper(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage helper@11:20"], &direct_t("helper"));
}

#[test]
fn a_same_file_renamed_import_selects_its_inline_test() {
    let repo = inline_tests("use super::helper as h;", "assert_eq!(h(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage h@11:20"], &direct_t("h"));
}

#[test]
fn a_same_file_grouped_import_selects_its_inline_test() {
    let repo = inline_tests("use super::{helper};", "assert_eq!(helper(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage helper@11:20"], &direct_t("helper"));
}

#[test]
fn a_same_file_named_import_in_a_test_helper_is_followed_to_its_test() {
    let repo = helper_package(
        "\n#[cfg(test)]\nmod tests {\n    use super::helper;\n\n    fn indirect() -> u32 {\n        helper(1)\n    }\n\n    #[test]\n    fn t() {\n        assert_eq!(indirect(), 2);\n    }\n}\n",
        &[],
    );
    assert_helper_reaches(
        &repo,
        &["Established src/lib.rs#tests::indirect — Call helper@10:9", "Established @2 src/lib.rs#tests::t — Usage indirect@15:20"],
        &[format!(
            "ReferencePath @2 Established src/lib.rs#tests::t -> {} | src/lib.rs#tests::indirect helper@10, src/lib.rs#tests::t indirect@15",
            placed("tests::t")
        )],
    );
}

#[test]
fn a_same_file_glob_import_selects_its_inline_test() {
    let repo = inline_tests("use super::*;", "assert_eq!(helper(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage helper@11:20"], &direct_t("helper"));
}

#[test]
fn a_qualified_call_from_an_inline_test_module_selects_its_test() {
    let repo = inline_tests("", "assert_eq!(super::helper(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage super::helper@11:27"], &direct_t("super::helper"));
}

#[test]
fn a_named_import_in_an_external_test_module_file_selects_its_test() {
    let repo = helper_package(
        "\n#[cfg(test)]\nmod tests;\n",
        &[("src/tests.rs", "use super::helper;\n\n#[test]\nfn t() {\n    assert_eq!(helper(1), 2);\n}\n")],
    );
    assert_helper_reaches(&repo, &["Resolved src/tests.rs#t — Usage helper@5:16"], &[format!(
        "ReferencePath @1 Resolved src/tests.rs#t -> {} | src/tests.rs#t helper@5",
        placed("tests::t")
    )]);
}

#[test]
fn a_same_file_imported_function_value_selects_its_inline_test() {
    let repo = inline_tests("use super::helper;", "let f = helper;\n        assert_eq!(f(1), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#tests::t — Usage helper@11:17"], &direct_t("helper"));
}

#[test]
fn a_same_file_imported_call_in_a_closure_selects_its_inline_test() {
    let repo = inline_tests("use super::helper;", "let c = || helper(1);\n        assert_eq!(c(), 2);");
    assert_helper_reaches(&repo, &["Established src/lib.rs#[11:11] — Call helper@11:20"], &direct_t("helper"));
}

#[test]
fn a_same_file_import_of_another_declaration_selects_no_test() {
    let repo = helper_package(
        "\npub mod other {\n    pub fn helper(x: u32) -> u32 {\n        x\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    use crate::other::helper;\n\n    #[test]\n    fn t() {\n        assert_eq!(helper(1), 1);\n    }\n}\n",
        &[],
    );
    assert_helper_reaches(&repo, &[], &[]);
}
