//! L1: committed-input identity against frozen Git output.
//!
//! The qualification corpus replays every recorded `gate_input_identity`,
//! `gate_global_inputs`, and `cell_input_paths` call through an in-memory
//! repository built from its frozen loose objects. Real temporary
//! repositories then pin the gix backend's listing to `git ls-tree` itself.

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use evidence_client::git_inputs::{
    CellInputs, GitObjects, GixObjects, InputIdentity, Listing, ObjectId, PackageClosure, Unproved,
    gate_global_inputs, gate_input_identity, identity_v1, install_for_replay, ls_tree, path_identity, policy, policy_digest,
};
use serde_json::Value;

use crate::common::{Corpus, ready};

fn string_list(value: &Value) -> Vec<String> {
    let items = value.get("$tuple").unwrap_or(value);
    items.as_array().expect("a list").iter().map(|item| item.as_str().expect("a string").to_owned()).collect()
}

/// The policy the corpus was recorded under.
pub const POLICY_V1: &[u8] = include_bytes!("../../../tests/fixtures/policy/gate-input-policy-v1.json");

/// `package`'s cell under `gate`, whose closure is `paths`.
fn cell(package: &str, gate: &str, paths: &[&str]) -> CellInputs {
    CellInputs {
        package: package.to_owned(),
        gate: gate.to_owned(),
        paths: paths.iter().map(|path| (*path).to_owned()).collect(),
        planned: None,
        whole_paths: Vec::new(),
    }
}

/// Definitions of the CI recipes a fixture's own Just files leave out: a
/// gate whose entry recipe is missing hashes every Just file whole.
const OTHER_CI_RECIPES: &str = "\n_test_l2:\n    true\n\n_test_browser:\n    true\n\n_expected_manifest:\n    true\n\n_ensure-native-libs:\n    true\n";

/// The hashed text of algorithm 2: its domain, then `lines`.
fn digest_of(lines: &[&str]) -> InputIdentity {
    let text = std::iter::once("gate-input/v2").chain(lines.iter().copied()).collect::<Vec<_>>().join("\n");
    InputIdentity::Proved(biscuit_hash::sha256_hash_bytes(text.as_bytes()))
}

const IDENTITY_CASES: usize = 278;

#[test]
fn every_frozen_gate_input_identity_is_reproduced() {
    install_for_replay(POLICY_V1);
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let mut corpus = Corpus::new(root);
    let cases = corpus.cases("local_evidence.gate_input_identity");
    assert_eq!(cases.len(), IDENTITY_CASES, "the corpus recorded {IDENTITY_CASES} identity cases");
    let mut failures = Vec::new();
    for case in &cases {
        let arguments = &case["arguments"];
        let repository = corpus.repository(case);
        let spelling = arguments["ref"].as_str().expect("ref");
        let commit = repository.resolve(spelling).unwrap_or_else(|| panic!("{}: cannot resolve {spelling}", case["id"]));
        let paths = string_list(&corpus.value(&arguments["paths"]));
        let gate = arguments["gate"].as_str();
        let identity = ready(identity_v1::gate_input_identity(&repository, &commit, &paths, gate)).expect("in-memory reads");
        let expected = InputIdentity::Proved(case["result"].as_str().expect("identity").to_owned());
        if identity != expected {
            failures.push(format!("{}: {identity:?} != {expected:?}", case["id"]));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

#[test]
fn every_frozen_gate_global_input_list_is_reproduced() {
    install_for_replay(POLICY_V1);
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let corpus = Corpus::new(root);
    let cases = corpus.cases("local_evidence.gate_global_inputs");
    assert_eq!(cases.len(), 24);
    for case in &cases {
        let gate = case["arguments"]["gate"].as_str().expect("gate");
        assert_eq!(gate_global_inputs(gate), string_list(&case["result"]), "{}", case["id"]);
    }
}

#[test]
fn every_frozen_cell_input_closure_is_reproduced() {
    install_for_replay(POLICY_V1);
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let corpus = Corpus::new(root);
    let cases = corpus.cases("local_evidence.cell_input_paths");
    assert_eq!(cases.len(), 88);
    let mut exact_tree_only = 0;
    for case in &cases {
        let arguments = &case["arguments"];
        let plan = corpus.value(&arguments["plan"]);
        let packages: Vec<PackageClosure> = plan["packages"]
            .as_array()
            .expect("packages")
            .iter()
            .map(|entry| PackageClosure {
                package: entry["package"].as_str().expect("package").to_owned(),
                input_paths: entry.get("input_paths").filter(|paths| !paths.is_null()).map(string_list),
                refinement: None,
                dependent_paths: Vec::new(),
                selected_test_reads: None,
            })
            .collect();
        let package = arguments["package"].as_str().expect("package");
        let gate = arguments["gate"].as_str().expect("gate");
        let expected = (!case["result"].is_null()).then(|| string_list(&case["result"]));
        exact_tree_only += usize::from(expected.is_none());
        assert_eq!(identity_v1::cell_input_paths(&packages, package, gate), expected, "{}", case["id"]);
    }
    assert_eq!(exact_tree_only, 1, "the corpus holds one undeclared closure");
}

#[test]
fn an_unavailable_object_leaves_the_identity_unproved() {
    let root = biscuit_test_harness::manifest_dir!().parent().expect("area directory").join("tests/fixtures/qualification");
    let mut corpus = Corpus::new(root);
    let case = corpus
        .cases("local_evidence.gate_input_identity")
        .into_iter()
        .find(|case| case["arguments"]["gate"] == "L1")
        .expect("an L1 identity case");
    let inputs = CellInputs { paths: string_list(&corpus.value(&case["arguments"]["paths"])), ..cell("any", "L1", &[]) };
    let mut repository = corpus.repository(&case);
    let commit = repository.resolve(case["arguments"]["ref"].as_str().expect("ref")).expect("commit");
    let tree = ready(repository.commit_tree(&commit)).expect("read").expect("root tree");

    let unknown = ObjectId("0".repeat(40));
    assert_eq!(
        ready(gate_input_identity(&repository, &unknown, &inputs)).expect("read"),
        InputIdentity::Unproved(Unproved::MissingObject(unknown)),
    );
    repository.objects.remove(&tree.0);
    assert_eq!(
        ready(gate_input_identity(&repository, &commit, &inputs)).expect("read"),
        InputIdentity::Unproved(Unproved::MissingObject(tree)),
        "a missing tree is never an empty listing",
    );
}

#[test]
fn the_policy_is_the_shared_file_and_its_digest_covers_its_bytes() {
    let embedded = evidence_client::git_inputs::POLICY_JSON;
    let on_disk = std::fs::read_to_string(
        biscuit_test_harness::manifest_dir!().parent().expect("area directory").parent().expect("repository root").join("scripts/ci/gate-input-policy.json"),
    )
    .expect("policy file");
    assert_eq!(embedded, on_disk);
    assert_eq!(policy_digest(), biscuit_hash::sha256_hash_bytes(on_disk.as_bytes()));
    let policy = policy();
    assert_eq!(policy.lockfile_path, "Cargo.lock");
    assert!(policy.ci_recipes_by_gate["test"].contains(&"_test".to_owned()));
    // Orchestration paths are selection-only: never a gate input.
    for gate in ["lint", "check", "L1", "L2", "browser"] {
        let inputs = gate_global_inputs(gate);
        assert!(inputs.contains(&"Cargo.lock".to_owned()), "{gate}");
        assert!(!inputs.iter().any(|path| policy.orchestration_paths.contains(path)), "{gate}");
        assert!(!inputs.contains(&".config/nextest.toml".to_owned()), "{gate}: it schedules tests, it does not change them");
    }
}

// ---------------------------------------------------------------------------
// Real repositories: gix against `git ls-tree`
// ---------------------------------------------------------------------------

/// A throwaway repository written by one `git fast-import` stream. Git runs
/// with no system or global configuration.
struct Fixture {
    _dir: tempfile::TempDir,
    path: PathBuf,
    marks: BTreeMap<String, ObjectId>,
}

impl Fixture {
    fn git(path: &Path) -> Command {
        let mut command = Command::new("git");
        command
            .current_dir(path)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", path.join("no-global-config"))
            .args(["-c", "core.quotePath=true"])
            // Git for Windows refuses names NTFS cannot hold (a backslash, a
            // quote) by default, and these repositories never check out.
            .args(["-c", "core.protectNTFS=false"]);
        command
    }

    /// `stream` is a fast-import stream whose commits carry marks.
    fn new(stream: &[u8]) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let path = dir.path().join("repo");
        std::fs::create_dir(&path).expect("repo dir");
        let status = Self::git(&path).args(["init", "-q"]).status().expect("git init");
        assert!(status.success(), "git init");
        let marks_file = path.join("marks");
        let mut child = Self::git(&path)
            .arg("fast-import")
            .arg("--quiet")
            .arg(format!("--export-marks={}", marks_file.display()))
            .stdin(Stdio::piped())
            .spawn()
            .expect("git fast-import");
        child.stdin.take().expect("stdin").write_all(stream).expect("stream");
        assert!(child.wait().expect("fast-import").success(), "fast-import");
        let marks = std::fs::read_to_string(&marks_file)
            .expect("marks")
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(mark, id)| (mark.to_owned(), ObjectId(id.to_owned())))
            .collect();
        Self { _dir: dir, path, marks }
    }

    fn commit(&self, mark: &str) -> ObjectId {
        self.marks[mark].clone()
    }

    /// `git ls-tree -r --full-tree <commit> -- <paths>`, as lines.
    fn ls_tree(&self, commit: &ObjectId, paths: &[&str]) -> Vec<String> {
        let output = Self::git(&self.path)
            .args(["ls-tree", "-r", "--full-tree", &commit.0, "--"])
            .args(paths)
            .output()
            .expect("git ls-tree");
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).expect("ls-tree prints quoted ASCII").lines().map(str::to_owned).collect()
    }

    fn objects(&self) -> GixObjects {
        GixObjects::open(&self.path).expect("open fixture")
    }
}

fn blob(mark: u32, content: &str) -> String {
    format!("blob\nmark :{mark}\ndata {}\n{content}\n", content.len())
}

fn commit(mark: u32, from: Option<u32>, changes: &[&str]) -> String {
    let from = from.map(|from| format!("from :{from}\n")).unwrap_or_default();
    format!(
        "commit refs/heads/main\nmark :{mark}\ncommitter Fixture <fixture@example.com> 0 +0000\ndata 1\nm\n{from}{}\n",
        changes.iter().map(|change| format!("{change}\n")).collect::<String>()
    )
}

fn lines(listing: Option<Listing>) -> Vec<String> {
    match listing {
        Some(Listing::Lines(lines)) => lines,
        other => panic!("expected lines, got {other:?}"),
    }
}

#[test]
fn the_gix_listing_is_byte_for_byte_git_ls_tree() {
    let stream = [
        blob(1, "text"),
        blob(2, "target"),
        commit(
            10,
            None,
            &[
                "M 100644 :1 plain.txt",
                "M 100755 :1 tool.sh",
                "M 120000 :2 link",
                "M 160000 1111111111111111111111111111111111111111 vendored",
                "M 100644 :1 \"dir/\\303\\251t\\303\\251.txt\"",
                "M 100644 :1 \"dir/tab\\there\"",
                "M 100644 :1 \"dir/quo\\\"te\"",
                "M 100644 :1 \"dir/back\\\\slash\"",
                "M 100644 :1 dir/nested/deep.rs",
                "M 100644 :1 dir.rs",
                "M 100644 :1 dirt",
            ],
        ),
    ]
    .concat();
    let fixture = Fixture::new(stream.as_bytes());
    let objects = fixture.objects();
    let head = fixture.commit(":10");

    let pathspec_sets: [&[&str]; 4] = [
        &["dir", "link", "plain.txt", "tool.sh", "vendored", "absent", "dir/nested/missing"],
        &["dir/", "vendored/", "plain.txt/"],
        &["./dir//nested", "dir/../tool.sh"],
        &["."],
    ];
    for paths in pathspec_sets {
        let ours = lines(ready(ls_tree(&objects, &head, paths)).expect("gix reads"));
        assert_eq!(ours, fixture.ls_tree(&head, paths), "pathspecs {paths:?}");
    }
    let everything = fixture.ls_tree(&head, &["."]);
    assert!(everything.iter().any(|line| line.ends_with("\t\"dir/\\303\\251t\\303\\251.txt\"")), "{everything:#?}");
    assert!(everything.iter().any(|line| line.starts_with("120000 blob ") && line.ends_with("\tlink")));
    assert!(everything.iter().any(|line| line.starts_with("160000 commit 1111")));
    // Git refuses a path outside the repository; so does the port.
    assert_eq!(ready(ls_tree(&objects, &head, &["../outside"])).expect("gix reads"), None);
}

#[test]
fn a_mode_change_moves_the_identity_and_ancestry_follows_history() {
    let stream = [
        blob(1, "#!/bin/sh"),
        commit(10, None, &["M 100644 :1 pkg/run.sh", "M 100644 :1 docs.md"]),
        commit(11, Some(10), &["M 100755 :1 pkg/run.sh"]),
        commit(12, Some(11), &["M 100644 :1 docs.md", "M 100644 :1 other.md"]),
    ]
    .concat();
    let fixture = Fixture::new(stream.as_bytes());
    let objects = fixture.objects();
    let (first, second, third) = (fixture.commit(":10"), fixture.commit(":11"), fixture.commit(":12"));
    let paths = vec!["pkg".to_owned(), "missing".to_owned()];
    let identity = |commit: &ObjectId| ready(path_identity(&objects, commit, &paths)).expect("gix reads");

    assert_eq!(
        lines(ready(ls_tree(&objects, &second, &["pkg", "missing"])).expect("gix reads")),
        fixture.ls_tree(&second, &["pkg", "missing"]),
    );
    let before = identity(&first);
    assert_ne!(before, identity(&second), "100644 -> 100755 is a different input");
    assert_eq!(identity(&second), identity(&third), "an unrelated file moves nothing");
    let listed = fixture.ls_tree(&first, &["pkg"]).join("\n");
    assert_eq!(before, digest_of(&[&listed]));

    assert_eq!(ready(objects.is_ancestor(&first, &third)).expect("walk"), Some(true));
    assert_eq!(ready(objects.is_ancestor(&third, &first)).expect("walk"), Some(false));
    assert_eq!(ready(objects.is_ancestor(&ObjectId("0".repeat(40)), &third)).expect("walk"), None);
}

#[test]
fn recipes_reached_through_a_just_module_enter_the_identity() {
    let justfile = "import 'just/devops.just'\n\nset shell := [\"bash\", \"-c\"]\n\n# a comment\npre-push:\n    just _unrelated\n\n_lint:\n    cargo clippy\n";
    let justfile = &format!("{justfile}{OTHER_CI_RECIPES}");
    let devops = "[private]\n_test package:\n    just _helper \"{{package}}\"\n\n_helper name: _dep\n    cargo nextest run -p {{name}}\n\n_dep:\n    echo dep\n\n_unrelated:\n    echo before\n";
    let devops_edited_unreached = devops.replace("echo before", "echo after");
    let devops_edited_reached = devops.replace("echo dep", "echo changed");
    let nested = "_test:\n    echo a nested file is not a module\n";
    let stream = [
        blob(1, justfile),
        blob(2, devops),
        blob(3, &devops_edited_unreached),
        blob(4, &devops_edited_reached),
        blob(5, nested),
        commit(10, None, &["M 100644 :1 justfile", "M 100644 :2 just/devops.just", "M 100644 :5 just/deeper/x.just"]),
        commit(11, Some(10), &["M 100644 :3 just/devops.just"]),
        commit(12, Some(11), &["M 100644 :4 just/devops.just"]),
    ]
    .concat();
    let fixture = Fixture::new(stream.as_bytes());
    let objects = fixture.objects();
    let identity = |mark: &str, gate: &str| {
        ready(gate_input_identity(&objects, &fixture.commit(mark), &cell("any", gate, &["Cargo.toml"]))).expect("gix reads")
    };

    // `_test`'s closure (via the `just _helper` call and the `_dep`
    // dependency) and the all-gates recipe; no comment, and no unreached one.
    let expected = digest_of(&[
        "just refined",
        "setting shell: set shell := [\"bash\", \"-c\"]",
        "recipe _dep: _dep:",
        "recipe _dep:     echo dep",
        "recipe _ensure-native-libs: _ensure-native-libs:",
        "recipe _ensure-native-libs:     true",
        "recipe _expected_manifest: _expected_manifest:",
        "recipe _expected_manifest:     true",
        "recipe _helper: _helper name: _dep",
        "recipe _helper:     cargo nextest run -p {{name}}",
        "recipe _test: _test package:",
        "recipe _test:     just _helper \"{{package}}\"",
        "recipe _test_browser: _test_browser:",
        "recipe _test_browser:     true",
        "recipe _test_l2: _test_l2:",
        "recipe _test_l2:     true",
    ]);
    assert_eq!(identity(":10", "L1"), expected);
    assert_eq!(identity(":10", "L1"), identity(":11", "L1"), "a recipe CI never reaches moves nothing");
    assert_ne!(identity(":11", "L1"), identity(":12", "L1"), "a reached recipe in a module moves the test gates");
    assert_eq!(identity(":11", "lint"), identity(":12", "lint"), "the lint closure does not reach it");
}

/// Which planner gates (`lint`, `check`, `test`) one Just edit moves. The
/// fixture has one recipe per CI gate, a helper `_test` reaches only through
/// a `just` call into a module, and two recipes CI never runs; each edit is
/// a child of the same base commit. These are the cases the retired Python
/// planner's `just_change_gates` was compared against.
#[test]
fn each_just_edit_moves_exactly_the_gates_whose_ci_recipes_reach_it() {
    let justfile = "import 'just/devops.just'\nset shell := ['bash', '-cu']\n\n# CI's test gate\n_test pkg *args='':\n    cargo nextest run -p {{ pkg }} -E \"$(just _tier_filter sanity)\" {{ args }}\n\n_lint pkg:\n    cargo fmt --check -p {{ pkg }}\n    cargo clippy -p {{ pkg }} -- -D warnings\n\npre-push:\n    just ci-local --l2\n";
    let justfile = &format!("{justfile}{OTHER_CI_RECIPES}");
    let devops = "_tier_filter tier:\n    echo 'test(/(^|::)level2_/)'\n\nnotify message:\n    echo {{ message }}\n";
    let cases: &[(&str, &str, String, &[&str])] = &[
        ("an unreached module recipe", "just/devops.just", devops.replace("echo {{ message }}", "say {{ message }}"), &[]),
        ("an unreached root recipe", "justfile", justfile.replace("just ci-local --l2", "just ci-local"), &[]),
        ("a helper the test gate calls", "just/devops.just", devops.replace("level2_", "browser_"), &["test"]),
        ("the lint recipe", "justfile", justfile.replace("-D warnings", "-W warnings"), &["lint"]),
        ("text outside every recipe", "justfile", justfile.replace("'bash', '-cu'", "'bash', '-eu'"), &["lint", "check", "test"]),
        ("a comment only", "justfile", justfile.replace("# CI's test gate", "# the L1 gate"), &[]),
    ];
    let mut stream = [blob(1, justfile), blob(2, devops), commit(10, None, &["M 100644 :1 justfile", "M 100644 :2 just/devops.just"])].concat();
    for (index, (_, path, text, _)) in cases.iter().enumerate() {
        let mark = 20 + u32::try_from(index).expect("few cases");
        stream.push_str(&blob(mark, text));
        stream.push_str(&commit(mark + 100, Some(10), &[&format!("M 100644 :{mark} {path}")]));
    }
    let fixture = Fixture::new(stream.as_bytes());
    let objects = fixture.objects();
    let identity = |mark: &str, gate: &str| {
        ready(gate_input_identity(&objects, &fixture.commit(mark), &cell("any", gate, &["Cargo.toml"]))).expect("gix reads")
    };

    for (index, (label, _, _, expected)) in cases.iter().enumerate() {
        let after = format!(":{}", 120 + index);
        let moved: std::collections::BTreeSet<&str> = ["lint", "check", "L1", "L2", "browser"]
            .into_iter()
            .filter(|gate| identity(":10", gate) != identity(&after, gate))
            .map(evidence_client::git_inputs::planner_gate_of)
            .collect();
        assert_eq!(moved, expected.iter().copied().collect(), "{label}");
    }
}

#[test]
fn a_pass_is_reused_across_docs_only_commits_and_merges_and_refused_when_an_input_moves() {
    use evidence_client::qualification::{Candidate, CandidateDocument, CommandCandidates, Plan, Source, decide_with};
    use evidence_client::{CellState, RepositoryContext, Scope, VerificationRequest};

    let justfile = "_test package:\n    cargo nextest run -p {{package}}\n";
    let stream = [
        blob(1, "[package]\nname = \"alpha\"\n"),
        blob(2, "pub fn alpha() {}"),
        blob(3, "pub fn dep() {}"),
        blob(4, "# lock v1"),
        blob(5, justfile),
        blob(6, "docs"),
        blob(7, "more docs"),
        blob(8, "[package]\nname = \"alpha\"\nedition = \"2024\"\n"),
        blob(9, "# lock v2"),
        blob(20, &justfile.replace("nextest run", "nextest run --no-capture")),
        blob(21, "pub fn dep() { todo!() }"),
        commit(10, None, &[
            "M 100644 :1 alpha/Cargo.toml", "M 100644 :2 alpha/src/lib.rs", "M 100644 :3 dep/src/lib.rs",
            "M 100644 :4 Cargo.lock", "M 100644 :5 justfile", "M 100644 :6 docs/guide.md",
        ]),
        commit(11, Some(10), &["M 100644 :7 docs/guide.md"]),
        commit(13, Some(10), &["M 100644 :7 docs/other.md"]),
        commit(12, Some(11), &["merge :13"]),
        commit(14, Some(10), &["M 100644 :8 alpha/Cargo.toml"]),
        commit(15, Some(10), &["M 100644 :9 Cargo.lock"]),
        commit(16, Some(10), &["M 100644 :20 justfile"]),
        commit(17, Some(10), &["M 100644 :21 dep/src/lib.rs"]),
    ]
    .concat();
    let fixture = Fixture::new(stream.as_bytes());
    let objects = fixture.objects();
    let parents = Fixture::git(&fixture.path).args(["rev-list", "--parents", "-n1", &fixture.commit(":12").0]).output().expect("git");
    assert_eq!(String::from_utf8_lossy(&parents.stdout).split_whitespace().count(), 3, ":12 is a merge");
    let tested = fixture.commit(":10");
    let tested_tree = ready(objects.commit_tree(&tested)).expect("gix reads").expect("a commit");
    let mut document = crate::execution::collection("ubuntu-latest", "pass", None);
    document["head"] = tested.0.clone().into();
    document["tree"] = tested_tree.0.clone().into();
    let candidate = Candidate {
        environment: "ubuntu-latest".to_owned(),
        commit: tested.clone(),
        rank: 0,
        source: Source::Record { index_key: "rb/main/alpha/ubuntu-latest/L1/fixture.json".into(), revision: "rev".into() },
        document: CandidateDocument::Value(
            evidence_client::canonical::load_strict(document.to_string().as_bytes(), usize::MAX).expect("loads"),
        ),
        found_for: Vec::new(),
        proofs: BTreeMap::new(),
    };
    let plan = serde_json::json!({
        "schema_version": 10,
        "packages": [{"package": "alpha", "input_paths": ["alpha/", "dep/"]}],
        "cells": [{"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true}],
    });
    let decide = |mark: &str| {
        let plan = Plan::from_bytes(plan.to_string().as_bytes(), "plan.json").expect("a valid plan");
        let request = VerificationRequest::every_cell(RepositoryContext::rusty_biscuit(), Scope::Main, fixture.commit(mark), plan)
            .expect("request");
        let result = ready(decide_with(
            &request, std::slice::from_ref(&candidate), &CommandCandidates::default(), &objects, &crate::execution::Bytes,
        ))
        .expect("decides");
        result.decisions.into_iter().next().expect("one decision")
    };
    for (mark, change) in [(":11", "a docs-only commit"), (":12", "a merge that preserves the inputs")] {
        let decision = decide(mark);
        assert_eq!(decision.state, CellState::Accepted, "{change}: {decision:?}");
    }
    for (mark, change) in [(":14", "manifest"), (":15", "lockfile"), (":16", "recipe"), (":17", "dependency")] {
        let decision = decide(mark);
        assert_ne!(decision.state, CellState::Accepted, "{change}");
        assert!(decision.reasons.iter().any(|reason| reason.starts_with("gate-inputs-changed: ")), "{change}: {decision:?}");
    }
}
