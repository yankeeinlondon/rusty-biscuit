//! L1: which cells one committed edit moves the identity of.
//!
//! A two-package workspace in which `beta` depends on `alpha` and both
//! packages' tests load one helper from `alpha/tests/`.
//! `scripts/ci/test_evidence_reuse.py::DelegatedIdentityTests` commits the
//! same edits to a real repository and asks the Git-note verifier.

use evidence_client::git_inputs::routes::Refinement;
use evidence_client::git_inputs::{CellInputs, InputIdentity, Unproved, gate_input_identity, refined_inputs};

use crate::common::files::Files;
use crate::common::ready;

const JUSTFILE: &str = "\
import 'just/devops.just'
import 'just/release.just'

tier := 'L1'
notice := 'done'

_test package='':
    cargo nextest run -p {{ package }}
    just _run_tier

_lint package='':
    cargo clippy -p {{ package }}

_test_l2:
    true

_test_browser:
    true

_expected_manifest:
    true

_ensure-native-libs:
    true

notify:
    echo {{ notice }}
";

const DEVOPS: &str = "\
# Run one tier.
_run_tier:
    echo {{ tier }}

pre-push:
    just ci-local
";

fn workspace() -> Files {
    let manifest = |name: &str, extra: &str| {
        format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n{extra}")
    };
    Files::new(&[
        ("Cargo.toml", "[workspace]\nmembers = [\"alpha\", \"beta\"]\n"),
        ("Cargo.lock", "version = 4\n"),
        ("alpha/Cargo.toml", &manifest("alpha", "")),
        (
            "alpha/src/lib.rs",
            "pub const LOGO: &[u8] = include_bytes!(\"../assets/logo.png\");\n#[cfg(test)]\nmod cases;\n",
        ),
        ("alpha/src/cases.rs", "#[test]\nfn one() {}\n"),
        ("alpha/assets/logo.png", "logo"),
        ("alpha/tests/api.rs", "#[path = \"support/helper.rs\"]\nmod helper;\n"),
        ("alpha/tests/support/helper.rs", "pub fn help() {}\n"),
        ("beta/Cargo.toml", &manifest("beta", "[dependencies]\nalpha = { path = \"../alpha\" }\n")),
        ("beta/src/lib.rs", ""),
        ("beta/tests/api.rs", "#[path = \"../../alpha/tests/support/helper.rs\"]\nmod helper;\n"),
        ("justfile", JUSTFILE),
        ("just/devops.just", DEVOPS),
        ("just/release.just", "publish:\n    cargo publish\n"),
    ])
}

const CELLS: [(&str, &str); 6] =
    [("alpha", "L1"), ("alpha", "L2"), ("alpha", "lint"), ("beta", "L1"), ("beta", "L2"), ("beta", "lint")];

fn inputs(package: &str, gate: &str) -> CellInputs {
    let paths: &[&str] = if package == "alpha" { &["alpha"] } else { &["alpha", "beta"] };
    CellInputs {
        package: package.to_owned(),
        gate: gate.to_owned(),
        paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        planned: None,
        whole_paths: Vec::new(),
    }
}

fn identity(files: &Files, inputs: &CellInputs) -> InputIdentity {
    let repository = files.repository();
    ready(gate_input_identity(&repository, &repository.commit(), inputs)).expect("in-memory reads")
}

fn proved(files: &Files, package: &str, gate: &str) -> String {
    match identity(files, &inputs(package, gate)) {
        InputIdentity::Proved(identity) => identity,
        InputIdentity::Unproved(why) => panic!("{package}/{gate}: {why}"),
    }
}

/// The cells whose identity `edited` moves, as `package/gate`.
fn moved(edited: &Files) -> Vec<String> {
    let before = workspace();
    CELLS
        .iter()
        .filter(|(package, gate)| proved(&before, package, gate) != proved(edited, package, gate))
        .map(|(package, gate)| format!("{package}/{gate}"))
        .collect()
}

const ALPHA: [&str; 3] = ["alpha/L1", "alpha/L2", "alpha/lint"];
const EVERY: [&str; 6] = ["alpha/L1", "alpha/L2", "alpha/lint", "beta/L1", "beta/L2", "beta/lint"];
const TESTS: [&str; 4] = ["alpha/L1", "alpha/L2", "beta/L1", "beta/L2"];

#[test]
fn a_dependencys_test_module_moves_only_its_owner() {
    assert_eq!(moved(&workspace().edit("alpha/src/cases.rs", "one", "two")), ALPHA);
}

#[test]
fn a_helper_both_packages_tests_load_moves_both() {
    assert_eq!(moved(&workspace().edit("alpha/tests/support/helper.rs", "help", "assist")), EVERY);
}

#[test]
fn an_embedded_image_moves_every_package_that_builds_it() {
    assert_eq!(moved(&workspace().with("alpha/assets/logo.png", "new")), EVERY);
}

#[test]
fn a_test_module_that_becomes_shipped_joins_its_dependents_inputs() {
    let shipped = workspace().edit("alpha/src/lib.rs", "#[cfg(test)]\nmod cases;", "mod cases;");
    let refinement = |files: &Files| {
        let repository = files.repository();
        ready(refined_inputs(&repository, &repository.commit(), "beta", &["alpha".into(), "beta".into()]))
            .expect("in-memory reads")
            .expect("every object is present")
            .expect("the workspace is readable")
    };
    let excluded = |files: &Files| refinement(files).exclusions;
    assert_eq!(excluded(&workspace()), ["alpha/src/cases.rs", "alpha/tests/api.rs"]);
    assert_eq!(excluded(&shipped), ["alpha/tests/api.rs"]);

    // The module's own bytes are the same on both sides, and an edit to them
    // now reaches `beta`.
    assert_ne!(
        proved(&shipped, "beta", "L1"),
        proved(&shipped.clone().edit("alpha/src/cases.rs", "one", "two"), "beta", "L1")
    );
}

#[test]
fn just_text_no_ci_recipe_executes_moves_nothing() {
    for edited in [
        workspace().edit("justfile", "notice := 'done'", "notice := 'finished'"),
        workspace().edit("justfile", "echo {{ notice }}", "say {{ notice }}"),
        workspace().edit("just/devops.just", "just ci-local", "just ci-local --l2"),
        workspace().edit("just/devops.just", "# Run one tier.", "# Run the tier."),
        workspace().edit("just/release.just", "cargo publish", "cargo publish --locked"),
    ] {
        assert_eq!(moved(&edited), [] as [&str; 0]);
    }
}

#[test]
fn just_text_the_test_gate_executes_moves_every_test_cell() {
    for (edit, edited) in [
        ("a variable a recipe reads", workspace().edit("justfile", "tier := 'L1'", "tier := 'L2'")),
        ("an attribute", workspace().edit("just/devops.just", "_run_tier:", "[no-exit-message]\n_run_tier:")),
        ("the body of _test", workspace().edit("justfile", "cargo nextest run", "cargo nextest run --release")),
        ("the body of a called recipe", workspace().edit("just/devops.just", "echo {{ tier }}", "echo all")),
    ] {
        assert_eq!(moved(&edited), TESTS, "{edit}");
    }
}

/// One path per test: what a process has read once it keeps, so a second path
/// would find the first one's objects.
#[track_caller]
fn assert_unproved_without(path: &str) {
    let files = workspace().with_missing_blob(path);
    for (package, gate) in CELLS {
        let found = identity(&files, &inputs(package, gate));
        assert!(matches!(found, InputIdentity::Unproved(Unproved::MissingObject(_))), "{package}/{gate}: {found:?}");
    }
}

#[test]
fn a_missing_source_file_leaves_the_identity_unproved() {
    assert_unproved_without("alpha/src/lib.rs");
}

#[test]
fn a_missing_manifest_leaves_the_identity_unproved() {
    assert_unproved_without("alpha/Cargo.toml");
}

#[test]
fn a_missing_just_file_leaves_the_identity_unproved() {
    assert_unproved_without("just/devops.just");
}

#[test]
fn a_plans_refined_inputs_are_compared_only_at_its_own_head() {
    let files = workspace();
    let head = files.repository().commit();
    let stated = |commit: &evidence_client::git_inputs::ObjectId, exclusions: &[&str]| {
        let refinement = Refinement {
            exclusions: exclusions.iter().map(|path| (*path).to_owned()).collect(),
            additions: Vec::new(),
        };
        identity(&files, &CellInputs { planned: Some((commit.clone(), refinement)), ..inputs("beta", "L1") })
    };
    let expected = InputIdentity::Proved(proved(&files, "beta", "L1"));
    assert_eq!(stated(&head, &["alpha/src/cases.rs", "alpha/tests/api.rs"]), expected);
    assert_eq!(stated(&head, &[]), InputIdentity::Unproved(Unproved::PlanDisagrees("beta".into())));
    let elsewhere = evidence_client::git_inputs::ObjectId("d".repeat(40));
    assert_eq!(stated(&elsewhere, &[]), expected);
}
