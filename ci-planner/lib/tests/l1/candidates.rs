//! L1: the tests a pull request's shipped change reaches, as
//! [`candidate_selection`] reports them beside the plan. The workspace is
//! [`crate::test_code`]'s: `alpha` has every tier and `beta` consumes it.

use std::time::Duration;

use ci_planner::doc::{Json, Object, ObjectExt, canonical, identity};
use ci_planner::error::PlanError;
use ci_planner::host::Workspace as _;
use ci_planner::request::SelectRequest;
use ci_planner::selection::test_code::shipped::{CANDIDATE_BUDGET, candidate_selection};
use evidence_client::canonical::load_strict;
use evidence_client::plan_contract::canonical_plan;

use crate::context::HEAD;
use crate::selection::scope::{list, texts};
use crate::test_code::{Change, edited, long_suite, original, plan_of};

const LIB: &str = "alpha/lib/src/lib.rs";
const TIERS: [&str; 3] = ["L1", "L2", "browser"];

fn document_of(change: &Change, request: &SelectRequest, plan: &Object, budget: Duration) -> Object {
    let text = candidate_selection(request, plan, change.head.root(), change, budget);
    let value = load_strict(text.as_bytes(), text.len()).expect("strict JSON");
    assert_eq!(canonical(&value), text, "the document is its canonical text");
    value.as_object().expect("an object").clone()
}

fn document(change: &Change) -> Object {
    let request = change.request();
    let plan = plan_of(&change.select(&request));
    document_of(change, &request, &plan, CANDIDATE_BUDGET)
}

#[track_caller]
fn package<'d>(document: &'d Object, name: &str) -> &'d Object {
    let found = list(document, "packages").into_iter().find(|entry| entry.str_of("package") == Some(name));
    found.unwrap_or_else(|| panic!("{name} is not described: {}", canonical(&Json::Object(document.clone()))))
}

#[track_caller]
fn tier<'d>(document: &'d Object, gate: &str) -> &'d Object {
    list(package(document, "alpha"), "tiers").into_iter().find(|row| row.str_of("gate") == Some(gate)).expect(gate)
}

/// `match binary[ test]` of each selector in `member`.
fn selectors(row: &Object, member: &str) -> Vec<String> {
    let part = |selector: &Object, name: &str| selector.str_of(name).unwrap_or_default().to_owned();
    list(row, member)
        .iter()
        .map(|one| format!("{} {} {}", part(one, "match"), part(one, "binary_id"), part(one, "test")).trim_end().to_owned())
        .collect()
}

/// Every tier is proposed whole, for a reason holding `why`.
#[track_caller]
fn assert_whole(document: &Object, why: &str) {
    for gate in TIERS {
        let row = tier(document, gate);
        assert_eq!(row.bool_of("whole_tier"), Some(true), "{gate}: {:?}", texts(row, "reasons"));
        assert!(texts(row, "reasons").iter().any(|reason| reason.contains(why)), "{gate}: {:?}", texts(row, "reasons"));
        assert_eq!(selectors(row, "selection"), Vec::<String>::new());
    }
}

#[track_caller]
fn assert_unavailable(document: &Object, why: &str) {
    let entry = package(document, "alpha");
    assert!(entry.str_of("unavailable").is_some_and(|reason| reason.contains(why)), "{:?}", entry.str_of("unavailable"));
    assert!(!entry.contains("tiers"), "nothing is proposed for it");
}

#[test]
fn a_shipped_edit_names_the_tests_that_use_it() {
    let document = document(&Change::edit(LIB, "n * 2", "n + n"));
    let reached = ["exact alpha tests::doubles", "exact alpha::l1 cases::three", "exact alpha::l1 cases::two"];
    let row = tier(&document, "L1");
    assert_eq!(selectors(row, "candidates"), reached);
    assert_eq!(selectors(row, "selection"), reached, "the search accounts for the edit, so nothing is widened");
    assert_eq!(row.bool_of("whole_tier"), Some(false));
    assert_eq!(texts(row, "environments"), ["macos-latest", "ubuntu-latest"]);
    // A tier the edit does not reach is proposed empty rather than left out:
    // a failure there is what the comparison is for.
    for gate in ["L2", "browser"] {
        let row = tier(&document, gate);
        assert_eq!((selectors(row, "candidates").len(), selectors(row, "selection").len()), (0, 0));
        assert_eq!(row.bool_of("whole_tier"), Some(false));
    }
    // An environment that cannot host the tier has a planned cell too.
    assert_eq!(texts(tier(&document, "browser"), "environments"), ["macos-latest", "ubuntu-latest"]);
    let alpha = package(&document, "alpha");
    assert_eq!(texts(alpha, "binaries"), ["alpha", "alpha::browser", "alpha::l1", "alpha::level2"], "without the one CI never builds");
    assert_eq!(texts(alpha, "search_limits"), Vec::<String>::new());
    assert_eq!(list(&document, "packages").len(), 1, "an unchanged consumer is not described");
}

#[test]
fn the_document_names_its_plan_and_the_plan_does_not_name_it() {
    let change = Change::edit(LIB, "n * 2", "n + n");
    let request = change.request();
    let before = change.select(&request);
    let plan = plan_of(&before);
    let document = document_of(&change, &request, &plan, CANDIDATE_BUDGET);
    assert_eq!(document.str_of("kind"), Some("candidate-selection"));
    assert_eq!(document.get("schema_version").and_then(Json::as_u64), Some(1));
    assert_eq!(document.str_of("head"), Some(HEAD));
    let text = canonical_plan(&before.plan);
    assert_eq!(document.str_of("plan_sha256"), Some(identity(&text).as_str()));
    assert!(!text.contains("candidate"), "{text}");
    assert_eq!(canonical_plan(&change.select(&request).plan), text);
}

#[test]
fn an_edit_no_test_reaches_proposes_every_tier() {
    let grown = format!("{}\npub fn triple(n: u32) -> u32 {{\n    n * 3\n}}\n", original(LIB));
    let document = document(&Change::new(&[(LIB, Some(&grown))]));
    assert_whole(&document, "no test was found that uses `triple`");
    assert_eq!(selectors(tier(&document, "L1"), "candidates"), Vec::<String>::new());
}

#[test]
fn an_edit_outside_every_declaration_proposes_every_tier() {
    let document = document(&Change::new(&[(LIB, Some(&format!("use std::fmt as _;\n{}", original(LIB))))]));
    assert_whole(&document, "changed outside every function and type");
}

/// One edit nothing is found for widens the proposal, and the tests found for
/// the other one stay named.
#[test]
fn a_widened_proposal_keeps_the_tests_the_search_named() {
    let both = edited(LIB, "n * 2", "n + n") + "\npub fn triple(n: u32) -> u32 {\n    n * 3\n}\n";
    let document = document(&Change::new(&[(LIB, Some(&both))]));
    assert_whole(&document, "`triple`");
    assert_eq!(
        selectors(tier(&document, "L1"), "candidates"),
        ["exact alpha tests::doubles", "exact alpha::l1 cases::three", "exact alpha::l1 cases::two"]
    );
}

/// Shipped code is searched as test code is, so what an attribute may use is
/// as uncertain, and the tests the search did find stay named.
#[test]
fn a_shipped_function_an_attribute_names_proposes_every_tier() {
    let config = |attribute: &str| format!("{}\npub struct Config {{\n    #[{attribute}]\n    pub n: u32,\n}}\n", original(LIB));
    let reached = ["exact alpha tests::doubles", "exact alpha::l1 cases::three", "exact alpha::l1 cases::two"];
    for (attribute, whole) in [("serde(deserialize_with = \"double\")", true), ("serde(rename = \"double\")", false)] {
        let source = config(attribute);
        let document = document(&Change::over(&[(LIB, &source)], &[(LIB, Some(&source.replace("n * 2", "n + n")))]));
        if whole {
            assert_whole(&document, "the attribute or format string at alpha/lib/src/lib.rs:9 may use `double`");
        }
        let row = tier(&document, "L1");
        assert_eq!((row.bool_of("whole_tier"), selectors(row, "candidates")), (Some(whole), reached.map(str::to_owned).to_vec()), "{attribute}");
    }
}

/// The library's own test binary compiles the function and holds no test of
/// it, which is the outcome a changed test helper has there too.
#[test]
fn a_binary_that_compiles_the_edit_without_a_test_of_it_is_proposed() {
    let halved = format!("{}\npub fn half(n: u32) -> u32 {{\n    n / 2\n}}\n", original(LIB));
    let cases = format!("{}\n#[test]\nfn halves() {{\n    assert_eq!(alpha::half(4), 2);\n}}\n", original("alpha/lib/tests/l1/cases.rs"));
    let edit = halved.replace("n / 2", "n >> 1");
    let document = document(&Change::over(
        &[(LIB, &halved), ("alpha/lib/tests/l1/cases.rs", &cases)],
        &[(LIB, Some(&edit))],
    ));
    let row = tier(&document, "L1");
    assert_eq!(selectors(row, "candidates"), ["exact alpha::l1 cases::halves"]);
    assert_eq!(selectors(row, "selection"), ["binary alpha", "exact alpha::l1 cases::halves"]);
    // The document `ci-rollup`'s tests read is this one. Its plan digest and
    // head are the only parts a planner change may move.
    let fixture = include_str!("../../../../scripts/ci/fixtures/candidate-selection/candidate-selection.json");
    let mut fixture = load_strict(fixture.trim_end().as_bytes(), fixture.len()).unwrap().as_object().unwrap().clone();
    fixture.insert("plan_sha256", document.str_of("plan_sha256").unwrap());
    assert_eq!(canonical(&Json::Object(fixture)), canonical(&Json::Object(document)));
}

/// That binary is proposed in each tier a macro may give it a test of.
#[test]
fn a_binary_whose_tests_a_macro_writes_is_proposed_in_their_tier() {
    let halved = format!("{}\npub fn half(n: u32) -> u32 {{\n    n / 2\n}}\n", original(LIB));
    let cases = format!("{}\n#[test]\nfn halves() {{\n    assert_eq!(alpha::half(4), 2);\n}}\n", original("alpha/lib/tests/l1/cases.rs"));
    let tests = format!(
        "{}\nmacro_rules! rows {{\n    ($name:ident) => {{ #[test] fn $name() {{}} }};\n}}\nrows!(level2_draws);\n",
        original("alpha/lib/src/tests.rs")
    );
    let document = document(&Change::over(
        &[(LIB, &halved), ("alpha/lib/tests/l1/cases.rs", &cases), ("alpha/lib/src/tests.rs", &tests)],
        &[(LIB, Some(&halved.replace("n / 2", "n >> 1")))],
    ));
    assert_eq!(selectors(tier(&document, "L1"), "selection"), ["binary alpha", "exact alpha::l1 cases::halves"]);
    assert_eq!(tier(&document, "L2").bool_of("whole_tier"), Some(true));
    assert_eq!(tier(&document, "browser").bool_of("whole_tier"), Some(false));
}

#[test]
fn test_code_changed_beside_shipped_code_is_searched_by_its_own_rules() {
    let library = edited(LIB, "n * 2", "n + n");
    let draws = edited("alpha/lib/tests/level2/level2_terminal.rs", "true", "1 < 2");
    let document = document(&Change::new(&[(LIB, Some(&library)), ("alpha/lib/tests/level2/level2_terminal.rs", Some(&draws))]));
    assert_eq!(selectors(tier(&document, "L2"), "selection"), ["exact alpha::level2 level2_terminal::draws"]);
    assert_eq!(selectors(tier(&document, "L1"), "selection").len(), 3);
}

/// The report shows a bounded list of reasons, and a widening is the one a
/// reader needs.
#[test]
fn a_whole_tier_reason_is_never_among_the_ones_only_counted() {
    let functions = |operator: &str| (0..14).map(|n| format!("\npub fn used_{n:02}(n: u32) -> u32 {{\n    n {operator} {n}\n}}\n")).collect::<String>();
    let tests: String = (0..14).map(|n| format!("\n#[test]\nfn uses_{n:02}() {{\n    alpha::used_{n:02}(1);\n}}\n")).collect();
    let cases = format!("{}{tests}", original("alpha/lib/tests/l1/cases.rs"));
    let library = |operator: &str, more: &str| format!("{}{}{more}", original(LIB), functions(operator));
    let document = document(&Change::over(
        &[(LIB, &library("+", "")), ("alpha/lib/tests/l1/cases.rs", &cases)],
        &[(LIB, Some(&library("^", "\npub fn zebra(n: u32) -> u32 {\n    n * 3\n}\n")))],
    ));
    let row = tier(&document, "L1");
    let reasons = texts(row, "reasons");
    assert_eq!((row.bool_of("whole_tier"), reasons.len()), (Some(true), 13), "{reasons:?}");
    assert!(reasons[0].starts_with("the whole L1 tier: no test was found that uses `zebra`"), "{reasons:?}");
    assert!(reasons[12].ends_with(" more reason(s)"), "{reasons:?}");
}

#[test]
fn a_proposal_too_long_to_name_test_by_test_says_so() {
    let main = format!("mod long;\n{}", original("alpha/lib/tests/l1/main.rs"));
    let suite = long_suite("alpha::double(1)");
    let document = document(&Change::over(
        &[("alpha/lib/tests/l1/main.rs", &main), ("alpha/lib/tests/l1/long.rs", &suite)],
        &[(LIB, Some(&edited(LIB, "n * 2", "n + n")))],
    ));
    let row = tier(&document, "L1");
    assert_eq!(selectors(row, "selection"), ["binary alpha", "binary alpha::l1"]);
    assert!(selectors(row, "candidates").len() > 400, "the search's own answer keeps every test");
    assert_eq!(
        texts(row, "reasons")[0],
        "every L1 test of each selected binary: a 16384-byte filter cannot name the tests one by one"
    );
}

/// An embedded file and a manifest have no declaration to search from.
#[test]
fn a_shipped_change_that_is_not_rust_code_proposes_every_tier() {
    let library = format!("pub const TEXT: &str = include_str!(\"text.txt\");\n{}", original(LIB));
    let embedded = Change::over(&[(LIB, &library), ("alpha/lib/src/text.txt", "one\n")], &[("alpha/lib/src/text.txt", Some("two\n"))]);
    assert_whole(&document(&embedded), "alpha/lib/src/text.txt changed, and only Rust code is searched");

    let manifest = original("alpha/lib/Cargo.toml").replace("prompt-tests = []", "prompt-tests = []\nextra = []");
    let code = edited(LIB, "n * 2", "n + n");
    let both = Change::new(&[("alpha/lib/Cargo.toml", Some(&manifest)), (LIB, Some(&code))]);
    assert_whole(&document(&both), "alpha/lib/Cargo.toml changed, and only Rust code is searched");
}

#[test]
fn a_changed_document_widens_nothing() {
    let library = edited(LIB, "n * 2", "n + n");
    let document = document(&Change::new(&[(LIB, Some(&library)), ("scratch/readme.txt", Some("still nothing\n"))]));
    assert_eq!(tier(&document, "L1").bool_of("whole_tier"), Some(false));
}

#[test]
fn a_change_to_test_code_alone_describes_no_package() {
    let document = document(&Change::edit("alpha/lib/tests/l1/cases.rs", "alpha::double(3)", "alpha::double(1 + 2)"));
    assert_eq!(list(&document, "packages").len(), 0);
}

#[test]
fn an_analysis_that_cannot_be_made_says_so_for_each_package() {
    let mut change = Change::edit(LIB, "n * 2", "n + n");
    let request = change.request();
    let plan = plan_of(&change.select(&request));
    let within = |change: &Change, request: &SelectRequest, budget| document_of(change, request, &plan, budget);

    assert_unavailable(&within(&change, &request, Duration::ZERO), "ran out of time before alpha");

    let push = SelectRequest { event: Some("push".to_owned()), ..request.clone() };
    assert_unavailable(&within(&change, &push, CANDIDATE_BUDGET), "only the change of a pull request is searched");
    let full = SelectRequest { all: true, ..request.clone() };
    assert_unavailable(&within(&change, &full, CANDIDATE_BUDGET), "only the change of a pull request is searched");
    let partial = SelectRequest { files: Vec::new(), ..request.clone() };
    assert_unavailable(&within(&change, &partial, CANDIDATE_BUDGET), "alpha/lib/src/lib.rs differs from the base and is not in the change list");

    change.tree = Some(|| Ok(None));
    assert_unavailable(&within(&change, &request, CANDIDATE_BUDGET), "the base's files are not all available");
    change.tree = Some(|| Err(PlanError::runtime("the object store is gone")));
    assert_unavailable(&within(&change, &request, CANDIDATE_BUDGET), "the base's files cannot be read: the object store is gone");
}
