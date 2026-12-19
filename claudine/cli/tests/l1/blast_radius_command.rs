//! `claudine blast-radius` and `claudine blast-radius select-tests` through
//! the shipped binary: the JSON report is the library's report for the
//! launch checkout, the human report is plain when redirected and shows each
//! filter as data beside its launch directory, and every exit status (0 for
//! a report, 1 when none can be produced, 2 for unusable arguments).
//!
//! Each fixture is a one-package Cargo workspace committed with the `git`
//! CLI in the fixture workspace; the edit under test is left uncommitted and
//! compared with `--base head`. The report's own rules are the library's
//! (`darkmatter/lib/tests/l1/blast_radius_*.rs`).
//!
//! `parity::*` runs one fixture per state (no change, a removed export, a
//! changed file a test reads, a depth-truncated search) through `--json`
//! and through `blast_radius()` in an effectful composition, and requires
//! the same version 1 data from both. The plain human report is frozen as a
//! snapshot; its styled form is captured at L2
//! (`level2_blast_radius_capture.rs`).

use std::path::Path;

use darkmatter::blast_radius::{
    BlastRadiusOptions, BlastRadiusReport, BlastRadiusRequest, Bracket, InProcessProvider, Selector, blast_radius_with,
};
use serde_json::{Value, json};
use sniff::filesystem::git::ChangedBase;

use crate::common;
use common::CliProcessFixture;

const LIB: &str = "pub fn api(value: u32) -> u32 {\n    value + 1\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn api_works() {\n        assert_eq!(super::api(1), 2);\n    }\n}\n";

/// `api`'s body changed; `api_works` reaches it in one step.
const EDITED: &str = "pub fn api(value: u32) -> u32 {\n    value + 2 - 1\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn api_works() {\n        assert_eq!(super::api(1), 2);\n    }\n}\n";

struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run(mut command: assert_cmd::Command, args: &[&str]) -> Run {
    let output = command.arg("blast-radius").args(args).write_stdin("").output().expect("claudine runs");
    Run {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The fixture's own Tree Hugger database, so no host `TREE_HUGGER_DB` is
/// read or written.
fn command(fixture: &CliProcessFixture) -> assert_cmd::Command {
    let mut command = fixture.command();
    command.env("TREE_HUGGER_DB", fixture.workspace_path().join("tree-hugger.db"));
    command
}

fn git(root: &Path, args: &[&str]) {
    let status = common::helper_command("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=fixture", "-c", "user.email=fixture@example.com", "-c", "commit.gpgsign=false"])
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed in {}", root.display());
}

/// The fixture `cwd` as a committed workspace of package `kit` (area `kit`,
/// whose `justfile` runs the shared local tests) whose library is `lib`,
/// plus `extra` files, then with `edits` written over the commit.
fn workspace(prefix: &str, lib: &str, extra: &[(&str, &str)], edits: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(prefix);
    let root = fixture.cwd();
    let base = [
        ("Cargo.toml", "[workspace]\nmembers = [\"kit/lib\"]\nresolver = \"2\"\n"),
        ("kit/lib/Cargo.toml", "[package]\nname = \"kit\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("kit/lib/src/lib.rs", lib),
        ("kit/justfile", "test:\n    @just _test_local_all kit\n"),
    ];
    for (path, text) in base.iter().chain(extra) {
        common::write(&root.join(path), text);
    }
    git(root, &["init", "--quiet"]);
    git(root, &["add", "--all"]);
    git(root, &["commit", "--quiet", "--no-verify", "-m", "fixture"]);
    for (path, text) in edits {
        common::write(&root.join(path), text);
    }
    fixture
}

/// The workspace of [`LIB`] with `api` edited.
fn edited_workspace(prefix: &str) -> CliProcessFixture {
    workspace(prefix, LIB, &[], &[("kit/lib/src/lib.rs", EDITED)])
}

fn in_process(root: &Path) -> BlastRadiusReport {
    let request = BlastRadiusRequest {
        checkout: root.to_path_buf(),
        relative_roots_from: root.to_path_buf(),
        options: BlastRadiusOptions { base: ChangedBase::Head, document_roots: Some(Vec::new()), ..Default::default() },
    };
    blast_radius_with(&InProcessProvider::uncached(), &request).expect("the fixture has a report")
}

#[test]
fn json_is_the_one_version_1_report_of_the_checkout_containing_the_launch_directory() {
    let fixture = edited_workspace("blast-json");
    let nested = fixture.cwd().join("kit/lib/src");

    let mut child = fixture.command_builder().ambient_context(&nested).build();
    child.env("TREE_HUGGER_DB", fixture.workspace_path().join("tree-hugger.db"));
    let run = run(child, &["--base", "head", "--no-documents", "--json"]);

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    // `from_str` refuses anything after the one document.
    let report: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    assert!(run.stdout.ends_with("}\n"), "{:?}", run.stdout);
    assert_eq!(report["version"], 1);
    assert_eq!(report["base"]["requested"], "head");
    assert_eq!(report["changes"][0]["current"]["path"], "kit/lib/src/lib.rs");
    let expected = serde_json::to_value(in_process(fixture.cwd())).unwrap();
    assert_eq!(report, expected, "the command prints the library's report");
}

#[test]
fn the_redirected_human_report_is_plain_and_shows_each_filter_beside_its_launch_directory() {
    let fixture = edited_workspace("blast-human");
    let expected = in_process(fixture.cwd());
    let filter = expected
        .brackets
        .iter()
        .filter(|entry| entry.bracket == Bracket::ChangedSymbols)
        .flat_map(|entry| &entry.candidates)
        .find_map(|candidate| match &candidate.selector {
            Selector::Nextest(selector) => selector.filter.clone(),
            Selector::Unplaced { .. } => None,
        })
        .expect("fixture precondition: `api_works` is a bracket 1 candidate with a filter");

    let run = run(command(&fixture), &["--base", "head", "--no-documents"]);

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    assert!(!run.stdout.contains('\u{1b}'), "{}", run.stdout);
    let commit = expected.base.commit.as_deref().unwrap();
    assert!(run.stdout.contains(&format!("Blast radius against `head` at commit `{commit}`")), "{}", run.stdout);
    assert!(run.stdout.contains("`kit` (`kit/lib/Cargo.toml`, area `kit`)"), "{}", run.stdout);
    let line = run
        .stdout
        .lines()
        .find(|line| line.contains("`just test-slice` from `kit/`:"))
        .unwrap_or_else(|| panic!("no runnable line in:\n{}", run.stdout));
    assert!(line.contains(&filter), "{filter} in {line}");
    let bracket = |n: usize| run.stdout.find(&format!("Bracket {n}:")).unwrap_or_else(|| panic!("{}", run.stdout));
    assert!(bracket(1) < bracket(2) && bracket(2) < bracket(3), "{}", run.stdout);
}

#[rstest::rstest]
#[case::zero("0")]
#[case::negative("-1")]
#[case::not_a_number("x")]
fn a_depth_that_is_not_a_positive_integer_is_a_usage_error(#[case] depth: &str) {
    let fixture = CliProcessFixture::named("blast-depth");
    let run = run(command(&fixture), &["--depth", depth]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "{}", run.stdout);
}

#[test]
fn an_unresolved_base_is_the_registered_invalid_base_error() {
    let fixture = edited_workspace("blast-base");
    let run = run(command(&fixture), &["--base", "no-such-ref", "--json"]);
    assert_eq!(run.code, Some(1), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "{}", run.stdout);
    assert!(run.stderr.contains("blast-radius/invalid-base"), "{}", run.stderr);
}

/// Every document declares the changed file, so only the roots decide which
/// are reported. The launch directory is `kit`, so `./docs` is `kit/docs`
/// and the implicit `guides` starts at the checkout root.
#[test]
fn repeated_document_roots_replace_the_default_roots() {
    const DECLARES: &str = "---\nblast-radius:\n    - kit/lib/src/lib.rs\n---\n\n# Page\n";
    let pages = ["kit/docs/near.md", "guides/far.md", "docs/default.md", "README.md"].map(|path| (path, DECLARES));
    let fixture = workspace("blast-roots", LIB, &pages, &[("kit/lib/src/lib.rs", EDITED)]);
    let documents = |roots: &[&str]| {
        let mut child = fixture.command_builder().ambient_context(&fixture.cwd().join("kit")).build();
        child.env("TREE_HUGGER_DB", fixture.workspace_path().join("tree-hugger.db"));
        let run = run(child, &[&["--base", "head", "--json"][..], roots].concat());
        assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
        let report: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
        let mut paths: Vec<String> = report["documents"]
            .as_array()
            .expect("`documents` is a list")
            .iter()
            .map(|document| document["path"].as_str().expect("a document has a path").to_owned())
            .collect();
        paths.sort();
        paths
    };

    assert_eq!(documents(&["--document-root", "./docs", "--document-root", "guides"]), ["guides/far.md", "kit/docs/near.md"]);
    assert_eq!(documents(&[]), ["README.md", "docs/default.md", "kit/docs/near.md"], "control: the default roots");
}

#[test]
fn outside_a_checkout_there_is_no_report() {
    let fixture = CliProcessFixture::named("blast-outside");
    let run = run(command(&fixture), &["--base", "head"]);
    assert_eq!(run.code, Some(1), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "{}", run.stdout);
    assert!(run.stderr.contains("blast-radius/no-checkout"), "{}", run.stderr);
}

/// With no change there is nothing to list, so no `just` is needed: the
/// fixture `PATH` holds none.
#[test]
fn select_tests_prints_one_slice_plan() {
    let fixture = edited_workspace("blast-select");
    common::write(&fixture.cwd().join("kit/lib/src/lib.rs"), LIB);
    let mut child = fixture.command_builder().fake_only_path().build();
    child.env("TREE_HUGGER_DB", fixture.workspace_path().join("tree-hugger.db"));

    let run = run(child, &["select-tests", "--base", "head", "--no-documents"]);

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    let plan: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    assert_eq!((plan["version"].as_u64(), plan["limit"].as_u64()), (Some(1), Some(200)));
    assert_eq!((plan["total_reached"].as_u64(), plan["selected"].as_u64()), (Some(0), Some(0)));
}

/// A `kit` function that ships a text file, its own test, and an `app` test
/// that calls it.
#[cfg(feature = "test-fixtures")]
fn embedding_workspace(prefix: &str, edits: &[(&str, &str)]) -> CliProcessFixture {
    const KIT: &str = "pub fn render() -> &'static str {\n    include_str!(\"message.txt\")\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn renders() {\n        assert!(!super::render().is_empty());\n    }\n}\n";
    let extra = [
        ("Cargo.toml", "[workspace]\nmembers = [\"kit/lib\", \"app/lib\"]\nresolver = \"2\"\n"),
        ("kit/lib/src/message.txt", "one\n"),
        (
            "app/lib/Cargo.toml",
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\nkit = { path = \"../../kit/lib\" }\n",
        ),
        ("app/lib/src/lib.rs", "pub fn app() {}\n"),
        ("app/lib/tests/it.rs", "#[test]\nfn prints_the_message() {\n    assert!(!kit::render().is_empty());\n}\n"),
        ("app/justfile", "test:\n    @just _test_local_all app\n"),
    ];
    workspace(prefix, KIT, &extra, edits)
}

/// Installs a `just` that answers every listing request with nextest's
/// listing of both packages.
#[cfg(feature = "test-fixtures")]
fn install_listing_just(fixture: &CliProcessFixture) {
    let root = sniff::filesystem::git::repo_root(fixture.cwd()).unwrap().expect("the fixture is a checkout");
    // Nextest reports physical directories; macOS's temporary directory is a symlink.
    let root = biscuit_file::canonicalize_simplified(&root).unwrap();
    let suite = |package: &str, id: &str, kind: &str, binary: &str, test: &str| {
        json!({
            "package-name": package,
            "binary-id": id,
            "binary-name": binary,
            "kind": kind,
            "cwd": root.join(package).join("lib"),
            "status": "listed",
            "testcases": { test: { "ignored": false, "filter-match": { "status": "matches" } } },
        })
    };
    let listing = json!({ "rust-suites": {
        "kit": suite("kit", "kit", "lib", "kit", "tests::renders"),
        "app::it": suite("app", "app::it", "test", "it", "prints_the_message"),
    } });
    fixture.install_fixture_executable(&biscuit_test_harness::bin_exe!("claudine-fake-relay"), "just");
    let relay = json!({
        "program": biscuit_test_harness::bin_exe!("claudine-fake-echo"),
        "args": [],
        "stderr": fixture.workspace_path().join("just-stderr.txt"),
        "stdout": [listing.to_string()],
    });
    common::write(&fixture.bin_dir().join("just.relay.json"), &relay.to_string());
}

/// The plan's selected `binary::test` names and its absent selectors.
#[cfg(feature = "test-fixtures")]
fn selected_tests(fixture: &CliProcessFixture) -> (Vec<String>, Value) {
    install_listing_just(fixture);
    let mut child = fixture.command_builder().fake_only_path().build();
    child.env("TREE_HUGGER_DB", fixture.workspace_path().join("tree-hugger.db"));
    let run = run(child, &["select-tests", "--base", "head", "--no-documents"]);
    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    let plan: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    assert_eq!((&plan["unavailable"], &plan["listing_errors"]), (&json!([]), &json!([])), "{plan:#}");
    let mut selected: Vec<String> = plan["areas"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|area| area["filters"].as_array().into_iter().flatten().map(move |filter| (area, filter)))
        .flat_map(|(area, filter)| filter["cases"].as_array().into_iter().flatten().map(move |case| (area, case)))
        .map(|(area, case)| {
            format!("{} {} {}", area["launch_directory"].as_str().unwrap(), case["binary_id"].as_str().unwrap(), case["test"].as_str().unwrap())
        })
        .collect();
    selected.sort();
    (selected, plan["absent_selectors"].clone())
}

/// `app` is unchanged, so its test is in `app`'s changed-input run, not
/// among the tests of the changed symbols a slice is chosen from.
#[cfg(feature = "test-fixtures")]
#[test]
fn select_tests_looks_for_no_consumer_test_in_the_reading_package() {
    let fixture = embedding_workspace("blast-select-reader", &[("kit/lib/src/message.txt", "two\n")]);
    assert_eq!(selected_tests(&fixture), (vec!["kit kit tests::renders".to_owned()], json!([])));
}

#[cfg(feature = "test-fixtures")]
#[test]
fn select_tests_selects_a_changed_consumers_test_of_a_shipped_text() {
    let edits = [("kit/lib/src/message.txt", "two\n"), ("app/lib/src/lib.rs", "pub fn app() {}\n\npub fn more() {}\n")];
    let fixture = embedding_workspace("blast-select-consumer", &edits);
    let expected = vec!["app app::it prints_the_message".to_owned(), "kit kit tests::renders".to_owned()];
    assert_eq!(selected_tests(&fixture), (expected, json!([])));
}

/// Refused before the report: with no checkout and no `just`, any later
/// step would exit 1 or list nothing.
#[rstest::rstest]
#[case::zero("0")]
#[case::signed("+5")]
#[case::not_decimal("1e3")]
fn select_tests_refuses_an_unusable_budget_as_a_usage_error(#[case] limit: &str) {
    let fixture = CliProcessFixture::named("blast-limit");
    let mut child = fixture.command_builder().fake_only_path().build();
    child.env("BISCUIT_SLICE_MAX_TESTS", limit);

    let run = run(child, &["select-tests"]);

    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "{}", run.stdout);
    assert!(run.stderr.contains("BISCUIT_SLICE_MAX_TESTS"), "{}", run.stderr);
}

// ── Surface parity: the command and `blast_radius()` ─────────────────────────

/// The parity library: `api` is reached by `api_works` in one step and by
/// `helper_works` in two (through `helper`), and `extra` is exported.
const PARITY_LIB: &str = "pub fn api(value: u32) -> u32 {\n    value + 1\n}\n\n\
pub fn extra() -> u32 {\n    7\n}\n\n\
pub fn helper(value: u32) -> u32 {\n    api(value) * 2\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn api_works() {\n        assert_eq!(super::api(1), 2);\n    }\n\n\
    #[test]\n    fn helper_works() {\n        assert_eq!(super::helper(1), 4);\n    }\n}\n";

/// An integration test that reads a repository file at compile time.
const READER_TEST: &str = "#[test]\nfn reads_the_fixture() {\n    \
assert!(!include_str!(\"../fixtures/input.txt\").is_empty());\n}\n";

/// The committed document whose `report` is the expression's report, with
/// the same options the command is given.
fn parity_document(options: &str) -> String {
    format!("---\nreport: \"{{{{ blast_radius({{base: 'head'{options}}}) }}}}\"\n---\n\n# Report\n")
}

/// The report `blast_radius()` returns to an effectful composition of
/// `report.md` in the checkout root, launched there with the command's own
/// home and Tree Hugger database.
fn composed_report(fixture: &CliProcessFixture) -> Value {
    use darkmatter::markdown::Markdown;
    use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeRequest, RequestSnapshot};

    let root = fixture.cwd();
    let document = root.join("report.md");
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(root, ""))
        .with_source_file(document.clone());
    let database = biscuit_file::to_forward_slash_string(&fixture.workspace_path().join("tree-hugger.db"));
    let snapshot = RequestSnapshot::new(root)
        .with_home(Some(fixture.home().to_path_buf()))
        .with_env(std::collections::HashMap::from([("TREE_HUGGER_DB".to_owned(), database)]));
    let request = ComposeRequest::prepare(options, &snapshot).expect("the composition request prepares");
    let (composed, _) = Markdown::try_from(document.as_path())
        .expect("the document loads")
        .compose_with(&request)
        .unwrap_or_else(|error| panic!("the composition evaluates the report: {error}"));
    composed.frontmatter().as_map().get("report").cloned().expect("`report` is composed")
}

/// What distinguishes a parity state's report.
type Expectation = fn(&Value);

/// The command's `--json` report and the composition's for one fixture are
/// the same version 1 data, and show the state's distinguishing fact.
fn assert_parity(prefix: &str, edits: &[(&str, &str)], arguments: &[&str], options: &str, expect: Expectation) {
    let document = parity_document(options);
    let extra = [
        ("report.md", document.as_str()),
        ("kit/lib/tests/reads.rs", READER_TEST),
        ("kit/lib/fixtures/input.txt", "one\n"),
    ];
    let fixture = workspace(prefix, PARITY_LIB, &extra, edits);

    let run = run(command(&fixture), &[&["--base", "head", "--json"][..], arguments].concat());
    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    let printed: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    let composed = composed_report(&fixture);

    assert_eq!(printed["version"], 1);
    assert_eq!(printed, composed, "the command and `blast_radius()` report the same data");
    expect(&printed);
}

macro_rules! parity_states {
    ($($name:ident: $edits:expr, $arguments:expr, $options:expr, $expect:expr;)+) => {$(
        #[test]
        fn $name() {
            assert_parity(concat!("blast-parity-", stringify!($name)), $edits, $arguments, $options, $expect);
        }
    )+};
}

/// Every candidate of every bracket entry.
fn candidates(report: &Value) -> impl Iterator<Item = &Value> {
    report["brackets"].as_array().into_iter().flatten().flat_map(|entry| entry["candidates"].as_array().into_iter().flatten())
}

fn expect_no_change(report: &Value) {
    assert_eq!(report["changes"], json!([]), "{report:#}");
    assert_eq!(report["brackets"], json!([]), "{report:#}");
}

/// `extra` is removed, which changes `kit`'s shared interface.
fn expect_removed_export(report: &Value) {
    let removed = &report["changes"][0]["declarations"][0];
    assert_eq!((&removed["qualified_name"], &removed["change"], &removed["exported"]), (&json!("extra"), &json!("removed"), &json!(true)));
    let seam = report["brackets"]
        .as_array()
        .and_then(|entries| entries.iter().find(|entry| entry["bracket"] == 2))
        .map(|entry| &entry["seam"])
        .unwrap_or_else(|| panic!("no bracket 2 entry: {report:#}"));
    assert_eq!(seam["state"], "changed", "{report:#}");
    assert_eq!(seam["triggers"][0]["kind"], "exported_declaration", "{report:#}");
}

/// The integration test reading the changed fixture is a file-read
/// candidate with its read as evidence.
fn expect_fixture_reader(report: &Value) {
    let reader = candidates(report)
        .find(|candidate| candidate["selector"]["test_name"] == "reads_the_fixture")
        .unwrap_or_else(|| panic!("the reader is no candidate: {report:#}"));
    assert_eq!((&reader["proof"], &reader["distance"]), (&json!("file_read"), &Value::Null));
    assert_eq!(reader["evidence"][0]["kind"], "file_read", "{reader:#}");
}

/// At depth 1, `helper_works` (two steps from `api`) is left unseen and the
/// package's reference search says so.
fn expect_truncated_search(report: &Value) {
    let limited = json!({
        "stage": "references",
        "scope": { "kind": "package", "manifest": "kit/lib/Cargo.toml" },
        "status": "limited",
        "reason": "depth_truncated",
    });
    assert!(report["coverage"].as_array().is_some_and(|records| records.contains(&limited)), "{report:#}");
    assert!(candidates(report).any(|candidate| candidate["selector"]["test_name"] == "tests::api_works"), "{report:#}");
    assert!(candidates(report).all(|candidate| candidate["selector"]["test_name"] != "tests::helper_works"), "{report:#}");
}

mod parity {
    use super::*;

    parity_states! {
        empty_change: &[], &[], "", expect_no_change;
        removed_export: &[("kit/lib/src/lib.rs", &*PARITY_LIB.replace("pub fn extra() -> u32 {\n    7\n}\n\n", ""))], &[], "", expect_removed_export;
        known_fixture_read: &[("kit/lib/fixtures/input.txt", "two\n")], &[], "", expect_fixture_reader;
        incomplete_coverage: &[("kit/lib/src/lib.rs", &*PARITY_LIB.replace("value + 1", "value + 2 - 1"))], &["--depth", "1"], ", depth: 1", expect_truncated_search;
    }
}

/// The plain report a redirected stdout receives, frozen: a limited search
/// (depth 1 leaves `helper_works` unseen) and a typed finding (an authored
/// `blast-radius` entry naming a declaration `lib.rs` does not have). The
/// base commit and the checkout's location are the varying text.
#[test]
fn the_redirected_human_report_with_a_finding_and_a_limited_search() {
    let fixture = workspace(
        "blast-human-frozen",
        PARITY_LIB,
        &[("docs/kit.md", "---\nblast-radius:\n  - kit/lib/src/lib.rs#gone\n---\n# Kit\n")],
        &[("kit/lib/src/lib.rs", &PARITY_LIB.replace("value + 1", "value + 2 - 1"))],
    );

    let run = run(command(&fixture), &["--base", "head", "--depth", "1"]);

    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    let commit = in_process(fixture.cwd()).base.commit.expect("the fixture has a commit");
    let text = run.stdout.replace(&commit, "<commit>");
    insta::assert_snapshot!(text);
}
