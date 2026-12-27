//! L1: which packages a changed file affects, through [`ci_planner::select`],
//! whatever the event, the file's kind, or the include that names it. The
//! workspace is `test_code`'s; what a pull request may leave out of a test-only
//! change is tested there.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use ci_planner::doc::{Json, Object, ObjectExt};
use ci_planner::error::Result;
use ci_planner::host::{Output, Revision, SourceTree, Tools};
use ci_planner::request::SelectRequest;
use evidence_client::git_inputs::routes::GitTreeView;

use crate::context::{BASE, HEAD};
use crate::selection::scope::{cell, cell_keys, list, record, texts};
use crate::test_code::{Change, LINUX, MACOS, edited, gates, original, plan_of, reason, selected};

const LIBRARY: &str = "alpha/lib/src/lib.rs";
const SHARED: &str = "alpha/lib/tests/l1/shared.rs";
/// A file of `alpha` no fixture test names.
const IMAGE: &str = "alpha/lib/tests/fixtures/tiny.png";

/// The test file `alpha` and `beta` both compile, edited.
fn shared_helper() -> Change {
    Change::edit(SHARED, "    1\n", "    2 - 1\n")
}

/// As [`shared_helper`], with `beta` compiling the file into its library.
fn shared_source() -> Change {
    let library = format!("#[path = \"../../../{SHARED}\"]\npub mod shared;\n{}", original("beta/lib/src/lib.rs"));
    let edit = edited(SHARED, "    1\n", "    2 - 1\n");
    Change::over(&[("beta/lib/src/lib.rs", &library)], &[(SHARED, Some(&edit))])
}

/// `alpha`'s library starting with `text`.
fn library(text: &str) -> String {
    format!("{text}\n{}", original(LIBRARY))
}

/// A change of `path` alone, over a workspace with `extra`.
fn touched(path: &str, extra: &[(&str, &str)]) -> Change {
    Change::over(&[&[(path, "before\n")], extra].concat(), &[(path, Some("after\n"))])
}

fn on(change: &Change, event: &str) -> Object {
    plan_of(&change.select(&SelectRequest { event: Some(event.to_owned()), ..change.request() }))
}

fn packages(plan: &Object) -> BTreeSet<String> {
    cell_keys(plan).into_iter().map(|(package, _, _)| package).collect()
}

fn scheduled(plan: &Object) -> BTreeSet<String> {
    list(plan, "environments")
        .iter()
        .filter_map(|environment| environment.str_of("name").map(str::to_owned))
        .filter(|name| cell_keys(plan).iter().any(|(_, held, _)| held == name))
        .collect()
}

/// Ordinary work: Linux lint, the whole L1 on every scheduled environment
/// with its build, and no filter.
#[track_caller]
fn assert_whole(plan: &Object, package: &str) {
    assert!(gates(plan, package).contains(&"lint".to_owned()), "{package}: {:?}", cell_keys(plan));
    for environment in scheduled(plan) {
        assert_eq!(selected(plan, package, &environment, "L1"), ["whole"], "{package} on {environment}");
        let key = cell(plan, package, &environment, "L1").unwrap().str_of("build").expect("a build").to_owned();
        assert!(list(plan, "builds").iter().any(|build| build.str_of("key") == Some(&key)), "{package} on {environment}");
    }
    assert!(record(plan, package).is_some());
    assert!(texts(plan, "source_packages").contains(&package.to_owned()));
}

/// Everything `alpha` ships is checked: each of its tiers, and the compile
/// check of its example and of `beta`, which depends on it.
#[track_caller]
fn assert_shipped(plan: &Object, why: &str) {
    assert_whole(plan, "alpha");
    assert_eq!(gates(plan, "alpha"), ["lint", "check", "L1", "L2", "browser"]);
    assert_eq!(texts(cell(plan, "alpha", LINUX, "check").unwrap(), "dependents"), ["beta"]);
    assert_eq!(packages(plan), BTreeSet::from(["alpha".to_owned()]));
    assert!(reason(plan, "alpha").contains(why), "{}", reason(plan, "alpha"));
}

/// One L1 cell of `package` per scheduled environment, each running `tests`,
/// and nothing else at all.
#[track_caller]
fn assert_reader(plan: &Object, package: &str, tests: &[&str]) {
    let environments: Vec<&str> = list(plan, "environments").iter().filter_map(|entry| entry.str_of("name")).collect();
    assert!(environments.len() > 1);
    let cells: BTreeSet<_> = cell_keys(plan).into_iter().collect();
    assert_eq!(cells, environments.iter().map(|name| (package.to_owned(), (*name).to_owned(), "L1".to_owned())).collect());
    for environment in environments {
        assert_eq!(selected(plan, package, environment, "L1"), tests, "{environment}");
        assert_eq!(cell(plan, package, environment, "L1").unwrap().str_of("filter_kind"), Some("test-input"), "{environment}");
    }
    assert_eq!(texts(plan, "source_packages"), Vec::<String>::new());
}

/// Two trees and more named commits, for requests that ask Git what differs.
struct History {
    change: Change,
    /// The files of commits besides the two of `change`.
    earlier: BTreeMap<&'static str, Vec<(String, Vec<u8>)>>,
}

impl History {
    fn files_at(&self, commit: &str) -> BTreeMap<String, Vec<u8>> {
        match commit {
            HEAD => self.change.head.files.clone(),
            BASE => self.change.base.iter().cloned().collect(),
            other => self.earlier[other].iter().cloned().collect(),
        }
    }

    fn select(&self, request: &SelectRequest) -> Object {
        plan_of(&ci_planner::select(request, &self.change.head, self).expect("a plan"))
    }
}

impl Tools for History {
    fn cargo_metadata(&self, root: &Path) -> Result<Output> {
        self.change.cargo_metadata(root)
    }
    fn git_name_status(&self, _root: &Path, base: &str, head: &str) -> Result<Output> {
        let (base, head) = (self.files_at(base), self.files_at(head));
        let paths: BTreeSet<&String> = base.keys().chain(head.keys()).collect();
        let stdout: String = paths
            .into_iter()
            .filter_map(|path| match (base.get(path), head.get(path)) {
                (Some(before), Some(after)) => (before != after).then(|| format!("M\0{path}\0")),
                (None, _) => Some(format!("A\0{path}\0")),
                (_, None) => Some(format!("D\0{path}\0")),
            })
            .collect();
        Ok(Output { status: 0, stdout: stdout.into_bytes(), stderr: Vec::new() })
    }
    fn git(&self, _root: &Path, args: &[&str], _stdin: &[u8]) -> Result<Output> {
        assert_eq!(args[..2], ["merge-base", "--is-ancestor"], "nothing else runs Git");
        Ok(Output { status: 0, stdout: Vec::new(), stderr: Vec::new() })
    }
    /// The evidence client, which blocks no inherited cell.
    fn run(&self, _root: &Path, _program: &str, _args: &[String]) -> Result<Output> {
        let decision = r#"{"kind": "decision", "accepted": [], "rejections": [], "blocked": []}"#;
        Ok(Output { status: 0, stdout: decision.as_bytes().to_vec(), stderr: Vec::new() })
    }
    fn env(&self, name: &str) -> Option<String> {
        match name {
            "BISCUIT_CI_EVIDENCE_AUTHORITY" => Some("r2".to_owned()),
            "BISCUIT_EVIDENCE_CLIENT" => Some("/opt/evidence-client".to_owned()),
            _ => self.change.env(name),
        }
    }
    fn source_tree(&self, _root: &Path, revision: Revision<'_>) -> Result<Option<SourceTree>> {
        let (Revision::Commit(commit) | Revision::Checkout(commit)) = revision;
        SourceTree::index(GitTreeView::of_files(self.files_at(commit)))
    }
    fn files(&self, _root: &Path, revision: Revision<'_>) -> Result<Option<GitTreeView<'static>>> {
        let (Revision::Commit(commit) | Revision::Checkout(commit)) = revision;
        Ok(Some(GitTreeView::of_files(self.files_at(commit))))
    }
}

// ---------------------------------------------------------------------------
// A Rust file of another package, by event
// ---------------------------------------------------------------------------

#[test]
fn a_shared_test_file_keeps_both_packages_on_a_pull_request() {
    let plan = on(&shared_helper(), "pull_request");
    assert_eq!(packages(&plan), BTreeSet::from(["alpha".to_owned(), "beta".to_owned()]));
    for environment in [LINUX, MACOS] {
        assert_eq!(selected(&plan, "beta", environment, "L1"), ["binary beta::l1"], "{environment}");
    }
}

#[test]
fn a_shared_test_file_plans_both_packages_whole_on_a_push() {
    let plan = on(&shared_helper(), "push");
    assert_whole(&plan, "alpha");
    assert_whole(&plan, "beta");
    assert!(scheduled(&plan).len() > 2, "{:?}", scheduled(&plan));
    assert_eq!(reason(&plan, "alpha"), format!("source change in {SHARED}"));
    assert_eq!(reason(&plan, "beta"), format!("test code changed in {SHARED}, which beta compiles"));
}

#[test]
fn a_shared_test_file_plans_both_packages_whole_on_a_dispatch() {
    let plan = on(&shared_helper(), "workflow_dispatch");
    assert_whole(&plan, "alpha");
    assert_whole(&plan, "beta");
}

#[test]
fn a_full_run_selects_every_package_without_the_routes() {
    let mut change = shared_helper();
    let request = SelectRequest { all: true, event: Some("workflow_dispatch".to_owned()), ..change.request() };
    let control = plan_of(&change.select(&request));
    assert_eq!(reason(&control, "beta"), "explicit full-scope request");
    // Lint portability is stated only on pull requests, so nothing reads
    // the trees.
    change.tree = Some(|| panic!("a full run compares nothing"));
    let outcome = change.select(&request);
    assert_eq!((plan_of(&outcome), outcome.withheld), (control, None));
}

macro_rules! by_event {
    ($($name:ident: $change:ident on $event:literal;)*) => {$(
        #[test]
        fn $name() {
            let plan = on(&$change(), $event);
            assert_whole(&plan, "beta");
            assert!(reason(&plan, "beta").contains("which beta compiles outside its tests"), "{}", reason(&plan, "beta"));
        }
    )*};
}

by_event! {
    a_file_another_package_ships_selects_it_on_a_pull_request: shared_source on "pull_request";
    a_file_another_package_ships_selects_it_on_a_push: shared_source on "push";
    a_file_another_package_ships_selects_it_on_a_dispatch: shared_source on "workflow_dispatch";
}

/// `alpha`'s binary moved to `beta`, as Git reports a rename.
fn moved_binary(event: &str) -> Object {
    let (old, new) = ("alpha/lib/src/bin/moved.rs", "beta/lib/src/bin/moved.rs");
    let change = Change::over(&[(old, "fn main() {}\n")], &[(old, None), (new, Some("fn main() {}\n"))]);
    let request = SelectRequest {
        event: Some(event.to_owned()),
        files: vec![new.to_owned()],
        deleted: Vec::new(),
        renamed_from: vec![old.to_owned()],
        ..change.request()
    };
    plan_of(&change.select(&request))
}

macro_rules! renamed {
    ($($name:ident: $event:literal;)*) => {$(
        #[test]
        fn $name() {
            let plan = moved_binary($event);
            assert_whole(&plan, "alpha");
            assert_whole(&plan, "beta");
            assert_eq!(packages(&plan).len(), 2);
            assert_eq!(texts(record(&plan, "alpha").unwrap(), "targets").iter().filter(|kind| *kind == "bin").count(), 0, "alpha has no binary left");
        }
    )*};
}

renamed! {
    a_binary_moved_between_packages_selects_both_on_a_pull_request: "pull_request";
    a_binary_moved_between_packages_selects_both_on_a_push: "push";
    a_binary_moved_between_packages_selects_both_on_a_dispatch: "workflow_dispatch";
}

#[test]
fn a_rust_file_a_test_embeds_as_text_selects_that_package() {
    let extra = [("beta/lib/tests/text.rs", "#[test]\nfn reads() {\n    assert!(!include_str!(\"../../../alpha/lib/src/lib.rs\").is_empty());\n}\n")];
    let change = Change::over(&extra, &[(LIBRARY, Some(&library("// edited")))]);
    assert_whole(&on(&change, "push"), "beta");
    let plan = on(&change, "pull_request");
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["binary beta::text"], "the control");
}

/// The package states what its selected tests name, and nothing another test
/// names: the changed document, what it transcludes, and a file that is not
/// there, whose return would change the result too.
#[test]
fn a_package_states_what_its_selected_tests_read() {
    let tests = r#"
fn repo_root() -> std::path::PathBuf { todo!() }
#[test]
fn wording_holds() {
    let _ = repo_root().join("docs/guide.md");
    assert!(!repo_root().join("docs/retired.md").exists());
}
#[test]
fn unrelated() {
    let _ = repo_root().join("docs/other.md");
}
"#;
    let extra = [
        ("beta/lib/tests/text.rs", tests),
        ("docs/guide.md", "before\n"),
        ("docs/other.md", "other\n"),
        ("docs/part.md", "part\n"),
    ];
    let change = Change::over(&extra, &[("docs/guide.md", Some("after\n\n::file ./part.md\n"))]);
    let stated = |plan: &Object| record(plan, "beta").and_then(|beta| beta.strings_of("selected_test_reads"));

    let plan = on(&change, "pull_request");
    assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["exact beta::text wording_holds"]);
    assert_eq!(stated(&plan), Some(["docs/guide.md", "docs/part.md", "docs/retired.md"].map(str::to_owned).to_vec()));

    let whole = Change::over(&extra, &[("beta/lib/src/lib.rs", Some("pub fn changed() {}\n"))]);
    let plan = on(&whole, "pull_request");
    assert_whole(&plan, "beta");
    assert_eq!(stated(&plan), None, "a whole suite's identity is its closure's");
}

/// An edit of a package no other compiles selects it alone, on every event.
#[test]
fn a_file_one_package_compiles_selects_one() {
    let change = Change::edit("beta/lib/src/lib.rs", "alpha::double(2)", "alpha::double(1) * 2");
    for event in ["pull_request", "push", "workflow_dispatch"] {
        assert_eq!(packages(&on(&change, event)), BTreeSet::from(["beta".to_owned()]), "{event}");
    }
}

// ---------------------------------------------------------------------------
// The comparison a selection is made from
// ---------------------------------------------------------------------------

/// Each environment is compared with its own anchor: `beta` compiled a file
/// that changed since the one of Linux and Windows, and nothing since the
/// other's.
#[test]
fn each_anchor_selects_the_consumers_of_its_own_difference() {
    const OLDER: &str = "1111111111111111111111111111111111111111";
    const RECENT: &str = "2222222222222222222222222222222222222222";
    let change = shared_helper();
    let head: Vec<(String, Vec<u8>)> = change.head.files.clone().into_iter().collect();
    let history = History { earlier: BTreeMap::from([(OLDER, change.base.clone()), (RECENT, head)]), change };
    let environments = [LINUX, MACOS, "windows-latest", "wsl2-ubuntu"];
    let request = |anchor: fn(&str) -> &'static str, covered: &dyn Fn(&str) -> String| {
        let entries: Vec<String> = environments
            .iter()
            .map(|environment| {
                format!(
                    r#"{{"environment":"{environment}","mode":"incremental","anchor":"{at}","reason":"certified-ancestor","source":{{"kind":"nightly-certified","run_id":7,"head":"{at}"}},"covered_cells":{}}}"#,
                    covered(environment),
                    at = anchor(environment),
                )
            })
            .collect();
        SelectRequest {
            base: ci_planner::NULL_OID.to_owned(),
            event: Some("push".to_owned()),
            files: Vec::new(),
            anchors: Some(format!(r#"{{"schema_version":1,"anchors":[{}]}}"#, entries.join(",")).into_bytes()),
            ..history.change.request()
        }
    };
    // What every environment must prove, certified at each anchor.
    let owed = history.select(&request(|_| RECENT, &|_| "[]".to_owned()));
    let row = |plan: &Object, environment: &str| -> Object {
        list(plan, "coverage_anchors").into_iter().find(|row| row.str_of("environment") == Some(environment)).unwrap().clone()
    };
    let covered = |environment: &str| ci_planner::doc::canonical(row(&owed, environment).get("required_cells").unwrap());
    let plan = history.select(&request(|name| if name == LINUX || name == "windows-latest" { OLDER } else { RECENT }, &covered));
    let inherits = |environment: &str| list(&row(&plan, environment), "inherited_cells").iter().any(|cell| cell.str_of("package") == Some("beta"));
    for environment in [LINUX, "windows-latest"] {
        assert_eq!(selected(&plan, "beta", environment, "L1"), ["whole"], "{environment}");
        assert!(!inherits(environment), "{environment}: a changed consumer is not proven by the anchor");
    }
    assert_eq!(gates(&plan, "beta"), ["lint", "L1"]);
    for environment in [MACOS, "wsl2-ubuntu"] {
        assert_eq!(cell(&plan, "beta", environment, "L1"), None, "{environment}");
        assert!(inherits(environment), "{environment}: nothing changed since its anchor");
    }
}

/// What a pull request defers to the merge names the consumers too.
#[test]
fn deferred_requirements_name_the_consumers() {
    for (change, narrowed) in [(shared_helper(), true), (shared_source(), false)] {
        let plan = plan_of(&change.select(&SelectRequest { plan_generation: Some(15), ..change.request() }));
        for environment in ["windows-latest", "wsl2-ubuntu"] {
            let owed: Vec<bool> = list(&plan, "reporting_requirements")
                .iter()
                .filter(|row| row.str_of("package") == Some("beta") && row.str_of("environment") == Some(environment) && row.str_of("gate") == Some("L1"))
                .map(|row| row.object_of("coverage").unwrap().contains("test_filter"))
                .collect();
            assert_eq!(owed, [narrowed], "{environment}: what the pull request runs, once");
        }
        assert_eq!(cell(&plan, "beta", LINUX, "L1").unwrap().contains("test_filter"), narrowed);
    }
}

/// A release comparison that does not hold leaves the diff, and its
/// consumers, as they are.
#[test]
fn a_release_comparison_keeps_the_consumers() {
    let history = History { change: shared_helper(), earlier: BTreeMap::new() };
    let comparison = format!(r#"{{"schema_version": 1, "head": "{HEAD}", "outcome": "unavailable", "reason": "stale-base"}}"#);
    let plan = history.select(&SelectRequest {
        release_comparison: Some(comparison.into_bytes()),
        release_guard: Some("/opt/release-guard".to_owned()),
        ..history.change.request()
    });
    assert!(plan.contains("release_comparison"));
    assert_whole(&plan, "alpha");
    assert_whole(&plan, "beta");
}

#[test]
fn a_plan_that_cannot_state_reductions_keeps_the_consumers() {
    let change = shared_helper();
    let plan = plan_of(&change.select(&SelectRequest { plan_generation: Some(12), ..change.request() }));
    assert_eq!(plan.get("schema_version"), Some(&Json::from(12u64)));
    assert_whole(&plan, "alpha");
    assert_whole(&plan, "beta");
}

#[test]
fn a_change_without_a_base_keeps_the_consumers_the_head_shows() {
    let change = shared_helper();
    let outcome = change.select(&SelectRequest { base: ci_planner::NULL_OID.to_owned(), ..change.request() });
    assert_whole(&plan_of(&outcome), "beta");
    assert_eq!(outcome.withheld, None, "every host answers the same");
}

#[test]
fn an_incomplete_list_keeps_the_consumers_of_what_it_names() {
    let edit = edited(SHARED, "    1\n", "    2 - 1\n");
    let change = Change::new(&[(SHARED, Some(&edit)), ("scratch/readme.txt", Some("edited\n"))]);
    let outcome = change.select(&SelectRequest { files: vec![SHARED.to_owned()], ..change.request() });
    let plan = plan_of(&outcome);
    assert_whole(&plan, "alpha");
    assert_whole(&plan, "beta");
    assert!(outcome.diagnostics.iter().any(|line| line.contains("scratch/readme.txt differs from the base")), "{:?}", outcome.diagnostics);
    assert_eq!(outcome.withheld, None);
}

#[test]
fn a_search_out_of_time_keeps_every_consumer_and_shares_nothing() {
    let mut change = shared_helper();
    change.budget = Some(Duration::ZERO);
    let outcome = change.select(&change.request());
    assert_whole(&plan_of(&outcome), "alpha");
    assert_whole(&plan_of(&outcome), "beta");
    assert!(outcome.withheld.is_some());
}

#[test]
fn unavailable_files_fall_back_to_the_directory_owner_and_share_nothing() {
    let mut change = shared_helper();
    let answers: [fn() -> Result<Option<SourceTree>>; 2] =
        [|| Ok(None), || Err(ci_planner::PlanError::runtime("the pack is corrupt"))];
    for answer in answers {
        change.tree = Some(answer);
        for event in ["pull_request", "push", "workflow_dispatch"] {
            let outcome = change.select(&SelectRequest { event: Some(event.to_owned()), ..change.request() });
            let plan = plan_of(&outcome);
            assert_whole(&plan, "alpha");
            assert_eq!(record(&plan, "beta"), None, "{event}: nothing here knows of it");
            assert!(outcome.withheld.is_some(), "{event}");
            assert!(
                outcome.diagnostics.iter().any(|line| line.contains("not every package that compiles a changed file is known")),
                "{event}: {:?}",
                outcome.diagnostics
            );
        }
    }
}

#[test]
fn a_prompt_change_selects_nothing_even_where_code_embeds_it() {
    let lib = library("pub const PROMPT: &str = include_str!(\"../../../prompts/ask.md\");");
    let change = touched("prompts/ask.md", &[(LIBRARY, &lib)]);
    assert_eq!(cell_keys(&on(&change, "pull_request")), []);
    assert_eq!(cell_keys(&on(&change, "push")), []);
}

// ---------------------------------------------------------------------------
// A file that is not Rust, by the include that names it
// ---------------------------------------------------------------------------

const EMBED: &str = "pub const IMAGE: &[u8] = include_bytes!(\"../tests/fixtures/tiny.png\");\n";
const TEST_EMBED: &str = "#[test]\nfn draws_it() {\n    assert!(!include_bytes!(\"../fixtures/tiny.png\").is_empty());\n}\n";

/// Each shape on a pull request and on a push: neither names a Rust file, and
/// both plan `alpha` as if its library had changed.
macro_rules! shipped {
    ($($name:ident: $path:expr, [$($file:expr => $text:expr),+ $(,)?], $why:literal;)*) => {$(
        #[test]
        fn $name() {
            let texts: Vec<(&str, String)> = vec![$(($file, String::from($text))),+];
            let extra: Vec<(&str, &str)> = texts.iter().map(|(path, text)| (*path, text.as_str())).collect();
            let change = touched($path, &extra);
            for event in ["pull_request", "push"] {
                assert_shipped(&on(&change, event), $why);
            }
        }
    )*};
}

shipped! {
    an_image_the_library_embeds: IMAGE, [LIBRARY => library(EMBED)], "embedded file alpha/lib/tests/fixtures/tiny.png changed; alpha compiles it into shipped code";
    an_image_a_module_embeds: IMAGE, [LIBRARY => library("pub mod image;"), "alpha/lib/src/image.rs" => EMBED], "compiles it into shipped code";
    an_image_an_included_file_embeds: IMAGE, [LIBRARY => library("include!(\"image.rs\");"), "alpha/lib/src/image.rs" => EMBED], "compiles it into shipped code";
    an_image_a_unix_build_embeds: IMAGE,
        [LIBRARY => library("#[cfg(any(test, unix))]\nmod image;"), "alpha/lib/src/image.rs" => EMBED], "compiles it into shipped code";
    an_image_a_feature_named_for_tests_embeds: IMAGE,
        [LIBRARY => library("#[cfg(feature = \"test-fixtures\")]\npub mod image;"), "alpha/lib/src/image.rs" => EMBED], "compiles it into shipped code";
    an_image_every_build_but_a_test_embeds: IMAGE,
        [LIBRARY => library("#[cfg(not(test))]\npub mod image;"), "alpha/lib/src/image.rs" => EMBED], "compiles it into shipped code";
    an_image_embedded_under_cfg_attr: IMAGE,
        [LIBRARY => library(&format!("#[cfg_attr(test, allow(dead_code))]\n{EMBED}"))], "compiles it into shipped code";
    a_text_the_library_embeds: "alpha/lib/data/names.txt",
        [LIBRARY => library("pub const NAMES: &str = include_str!(\"../data/names.txt\");")], "compiles it into shipped code";
    a_text_an_included_file_embeds: "alpha/lib/data/names.txt",
        [LIBRARY => library("include!(\"names.rs\");"), "alpha/lib/src/names.rs" => "pub const NAMES: &str = include_str!(\"../data/names.txt\");\n"],
        "compiles it into shipped code";
    a_document_embedded_by_its_place_in_the_package: "alpha/lib/docs/variables.md",
        [LIBRARY => library("pub const DOC: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/docs/variables.md\"));")],
        "compiles it into shipped code";
    a_fixture_an_example_embeds: "alpha/lib/examples/demo.txt",
        ["alpha/lib/examples/demo.rs" => "fn main() {\n    println!(\"{}\", include_str!(\"demo.txt\"));\n}\n"], "compiles it into shipped code";
    a_fixture_a_benchmark_embeds: "alpha/lib/benches/table.csv",
        ["alpha/lib/benches/speed.rs" => "const TABLE: &str = include_str!(\"table.csv\");\nfn main() {}\n"], "compiles it into shipped code";
    a_text_a_build_script_embeds: "alpha/lib/data/table.txt",
        ["alpha/lib/build.rs" => "const TABLE: &str = include_str!(\"data/table.txt\");\nfn main() {}\n"], "compiles it into shipped code";
    a_file_only_the_end_of_whose_path_is_known: "alpha/lib/data/inventory.txt",
        [LIBRARY => library("pub const TABLE: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/inventory.txt\"));")], "alpha may compile it into shipped code";
}

#[test]
fn an_unrelated_document_selects_nothing() {
    for (case, include) in [
        ("a known ending", "include_str!(concat!(env!(\"OUT_DIR\"), \"/inventory.txt\"))"),
        ("no ending", "include_str!(env!(\"TABLE\"))"),
        ("source", "include!(concat!(env!(\"OUT_DIR\"), \"/table.rs\"))"),
    ] {
        let lib = library(&format!("pub const TABLE: &str = {include};"));
        let change = touched("alpha/lib/README.md", &[(LIBRARY, &lib)]);
        for event in ["pull_request", "push"] {
            let outcome = change.select(&SelectRequest { event: Some(event.to_owned()), ..change.request() });
            assert_eq!(cell_keys(&plan_of(&outcome)), [], "{case} on {event}");
            let said = outcome.diagnostics.iter().any(|line| line.starts_with("alpha: alpha/lib/README.md changed") && line.contains("cannot be followed"));
            assert_eq!(said, case != "a known ending", "{case}: {:?}", outcome.diagnostics);
        }
    }
}

/// The file that embeds it belongs to no package's directory, so only the
/// route at the base ties the change to `alpha`.
#[test]
fn an_embedded_file_deleted_with_its_embed_is_shipped() {
    let module = "scratch/image.inc";
    let lib = library("#[path = \"../../../scratch/image.inc\"]\nmod image;");
    let embed = format!("pub const IMAGE: &[u8] = include_bytes!(\"../{IMAGE}\");\n");
    let change = Change::over(&[(LIBRARY, &lib), (IMAGE, "before\n"), (module, &embed)], &[(IMAGE, None), (module, Some("\n"))]);
    for event in ["pull_request", "push"] {
        // Named alone, so the edit of the module does not select `alpha`.
        let request =
            SelectRequest { files: vec![IMAGE.to_owned()], event: Some(event.to_owned()), ..change.request() };
        assert_shipped(&plan_of(&change.select(&request)), "embedded file alpha/lib/tests/fixtures/tiny.png changed");
        assert_shipped(&on(&change, event), "compiles it into shipped code");
    }
}

#[test]
fn an_embedded_file_renamed_away_is_shipped() {
    let lib = library(EMBED);
    let after = library(&EMBED.replace("tiny.png", "small.png"));
    let new = "alpha/lib/tests/fixtures/small.png";
    let change = Change::over(&[(LIBRARY, &lib), (IMAGE, "image\n")], &[(LIBRARY, Some(&after)), (IMAGE, None), (new, Some("image\n"))]);
    for (label, files, renamed_from) in [("the old name", Vec::new(), vec![IMAGE.to_owned()]), ("the new name", vec![new.to_owned()], Vec::new())] {
        let request = SelectRequest { files, deleted: Vec::new(), renamed_from, event: Some("push".to_owned()), ..change.request() };
        let plan = plan_of(&change.select(&request));
        assert_eq!(gates(&plan, "alpha"), ["lint", "check", "L1", "L2", "browser"], "{label}");
    }
}

// ---------------------------------------------------------------------------
// A file only tests embed
// ---------------------------------------------------------------------------

macro_rules! read {
    ($($name:ident: $path:expr, $package:literal, [$($file:expr => $text:expr),+ $(,)?], $tests:expr;)*) => {$(
        #[test]
        fn $name() {
            let texts: Vec<(&str, String)> = vec![$(($file, String::from($text))),+];
            let extra: Vec<(&str, &str)> = texts.iter().map(|(path, text)| (*path, text.as_str())).collect();
            let change = touched($path, &extra);
            for event in ["pull_request", "push"] {
                assert_reader(&on(&change, event), $package, &$tests);
            }
        }
    )*};
}

fn l1_root(first: &str) -> String {
    format!("{first}\n{}", original("alpha/lib/tests/l1/main.rs"))
}

read! {
    an_image_a_unit_test_module_embeds_runs_its_reader: IMAGE, "alpha",
        [LIBRARY => library("#[cfg(test)]\nmod image;"), "alpha/lib/src/image.rs" => format!("{EMBED}\n#[test]\nfn is_there() {{\n    assert!(!IMAGE.is_empty());\n}}\n")],
        ["binary alpha"];
    an_embed_in_a_test_runs_that_test: IMAGE, "alpha",
        ["alpha/lib/tests/l1/main.rs" => l1_root("mod image;"), "alpha/lib/tests/l1/image.rs" => TEST_EMBED], ["exact alpha::l1 image::draws_it"];
    an_embed_in_an_included_test_file_runs_the_binary: IMAGE, "alpha",
        ["alpha/lib/tests/l1/main.rs" => l1_root("include!(\"image.inc\");"), "alpha/lib/tests/l1/image.inc" => TEST_EMBED], ["binary alpha::l1"];
    an_embed_in_a_test_binary_made_of_one_included_file: "alpha/lib/data/case.txt", "alpha",
        [
            "alpha/lib/tests/included.rs" => "include!(\"included.inc\");\n",
            "alpha/lib/tests/included.inc" => "#[test]\nfn reads() {\n    assert!(!include_str!(\"../data/case.txt\").is_empty());\n}\n",
            "alpha/lib/Cargo.toml" => format!("{}\n[[test]]\nname = \"included\"\npath = \"tests/included.rs\"\n", original("alpha/lib/Cargo.toml")),
        ],
        ["binary alpha::included"];
    a_test_embed_by_its_place_in_the_package: "alpha/lib/data/case.txt", "alpha",
        ["alpha/lib/tests/l1/shared.rs" => format!(
            "{}\n#[test]\nfn reads() {{\n    assert!(!include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/case.txt\")).is_empty());\n}}\n",
            original(SHARED)
        )],
        ["binary alpha::l1"];
    a_test_embed_seen_beside_one_that_is_not: "alpha/lib/data/case.txt", "alpha",
        [
            "alpha/lib/tests/l1/main.rs" => l1_root("include!(\"other.inc\");"),
            "alpha/lib/tests/l1/other.inc" => "#[test]\nfn other() {\n    assert!(!include_str!(\"../../data/case.txt\").is_empty());\n}\n",
            "alpha/lib/tests/l1/documents.rs" => "#[test]\nfn seen() {\n    assert!(!include_str!(\"../../data/case.txt\").is_empty());\n}\n",
        ],
        ["binary alpha::l1"];
    a_script_another_packages_test_embeds: "scratch/tool.py", "beta",
        ["beta/lib/tests/tool.rs" => "#[test]\nfn reads() {\n    assert!(!include_str!(\"../../../scratch/tool.py\").is_empty());\n}\n"], ["exact beta::tool reads"];
    a_text_whose_ending_a_test_macro_names: "beta/lib/samples/one.sample", "beta",
        ["beta/lib/tests/samples.rs" => "macro_rules! sample {\n    ($name:literal) => { include_str!(concat!(\"../samples/\", $name, \".sample\")) };\n}\n\n#[test]\nfn reads() {\n    assert!(!sample!(\"one\").is_empty());\n}\n"],
        ["binary beta::samples"];
}

#[test]
fn a_script_two_packages_compile_affects_both() {
    let embeds = "pub const TOOL: &str = include_str!(\"../../../alpha/lib/tool.sh\");\n";
    for (case, file, text) in [
        ("shipped", "beta/lib/src/lib.rs", format!("{embeds}{}", original("beta/lib/src/lib.rs"))),
        ("tested", "beta/lib/tests/tool.rs", format!("#[test]\nfn reads() {{\n    {embeds}    assert!(!TOOL.is_empty());\n}}\n")),
    ] {
        let change = touched("alpha/lib/tool.sh", &[(file, &text)]);
        for event in ["pull_request", "push"] {
            let plan = on(&change, event);
            assert_whole(&plan, "alpha");
            if case == "shipped" {
                assert_whole(&plan, "beta");
            } else {
                assert_eq!(selected(&plan, "beta", LINUX, "L1"), ["exact beta::tool reads"], "{event}");
                assert_eq!(gates(&plan, "beta"), ["L1"], "{event}");
            }
        }
    }
}

/// No cell for a target CI never builds, or for one whose tests are not L1's.
#[test]
fn an_embed_no_l1_test_can_read_selects_nothing() {
    for (case, file) in [("a disabled target", "alpha/lib/tests/prompts/main.rs"), ("a terminal test", "alpha/lib/tests/level2/level2_terminal.rs")] {
        let text = "#[test]\nfn draws() {\n    assert!(!include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/data/case.txt\")).is_empty());\n}\n";
        let change = touched("alpha/lib/data/case.txt", &[(file, text)]);
        assert_eq!(cell_keys(&on(&change, "push")), [], "{case}");
    }
}

/// Shipped work covers the package's readers: one L1 cell, and no filter.
#[test]
fn a_file_shipped_and_read_by_a_test_is_shipped() {
    let (lib, main) = (library("include!(\"image.rs\");"), l1_root("mod image;"));
    let extra = [(LIBRARY, lib.as_str()), ("alpha/lib/src/image.rs", EMBED), ("alpha/lib/tests/l1/main.rs", &main), ("alpha/lib/tests/l1/image.rs", TEST_EMBED)];
    assert_shipped(&on(&touched(IMAGE, &extra), "pull_request"), "compiles it into shipped code");
}

/// An embed joins test code the same pull request narrows.
#[test]
fn an_unseen_reader_joins_a_narrowed_package() {
    let main = l1_root("include!(\"image.inc\");");
    let terminal = edited("alpha/lib/tests/level2/level2_terminal.rs", "true", "1 < 2");
    let change = Change::over(
        &[("alpha/lib/tests/l1/main.rs", &main), ("alpha/lib/tests/l1/image.inc", TEST_EMBED), (IMAGE, "before\n")],
        &[(IMAGE, Some("after\n")), ("alpha/lib/tests/level2/level2_terminal.rs", Some(&terminal))],
    );
    let plan = on(&change, "pull_request");
    assert_eq!(gates(&plan, "alpha"), ["lint", "L1", "L2"]);
    for environment in [LINUX, MACOS] {
        assert_eq!(selected(&plan, "alpha", environment, "L1"), ["binary alpha::l1"], "{environment}");
    }
}

/// The scripts of a registration are not their directory owner's source, and
/// are still whatever compiles them.
#[test]
fn a_maintenance_script_another_package_embeds_still_selects_it() {
    let mut claims = crate::selection::scope::registered_companions("repo-deps");
    claims.push("sweep".to_owned());
    let manifest = format!(
        "[package]\nname = \"repo-deps\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[package.metadata.ci.tests]\ntiers = [\"L1\"]\nrequires-toolchain = true\ncompanion-suites = {}\n",
        crate::selection::scope::suite_list(&claims)
    );
    let consumer = format!("pub const SWEEP: &str = include_str!(\"../../../scripts/sweep.sh\");\n{}", original("beta/lib/src/lib.rs"));
    let mut extra: Vec<(&str, &str)> = ci_planner::maintenance::sweep::SWEEP.inputs().iter().map(|path| (*path, "# fixture\n")).collect();
    extra.extend([
        crate::selection::scope::DISTRIBUTION_RECIPE,
        ("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"alpha/lib\", \"beta/lib\", \"scripts\"]\n"),
        ("scripts/Cargo.toml", &manifest),
        ("scripts/src/lib.rs", "pub fn one() -> u32 {\n    1\n}\n"),
    ]);
    let edits = [("scripts/sweep.sh", Some("# another fixture\n"))];
    for event in ["pull_request", "push"] {
        let control = on(&Change::over(&extra, &edits), event);
        assert_eq!(record(&control, "beta"), None, "{event}");
        let mut embedded = extra.clone();
        embedded.push(("beta/lib/src/lib.rs", &consumer));
        let plan = on(&Change::over(&embedded, &edits), event);
        assert_eq!(gates(&plan, "beta"), ["lint", "L1"], "{event}");
        assert!(reason(&plan, "beta").contains("embedded file scripts/sweep.sh changed"), "{event}");
        // The owner keeps its registered checks alone.
        for gate in ["lint", "L1"] {
            assert_eq!(cell(&plan, "repo-deps", LINUX, gate).unwrap().bool_of("companions_only"), Some(true), "{event} {gate}");
        }
    }
}
