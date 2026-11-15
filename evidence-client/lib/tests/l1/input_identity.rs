//! L1: committed-input identity against frozen Git output.
//!
//! The qualification corpus replays every recorded `gate_input_identity`,
//! `gate_global_inputs`, and `cell_input_paths` call through an in-memory
//! repository built from its frozen loose objects. Real temporary
//! repositories then pin the gix backend's listing to `git ls-tree` itself.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::future::Future;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::{Command, Stdio};
use std::task::{Context, Poll, Waker};

use async_trait::async_trait;
use evidence_client::EvidenceError;
use evidence_client::git_inputs::{
    GitObjects, GixObjects, InputIdentity, Listing, LooseObject, ObjectId, ObjectKind, PackageClosure,
    RawTreeEntry, Unproved, cell_input_paths, gate_global_inputs, gate_input_identity, ls_tree,
    parse_commit, parse_loose, parse_tree, policy, policy_digest,
};
use serde_json::Value;

/// Both repositories answer synchronously, so one poll completes the future.
fn ready<F: Future>(future: F) -> F::Output {
    match pin!(future).as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("a synchronous repository suspended"),
    }
}

fn json(path: &Path) -> Value {
    let text = std::fs::read(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    serde_json::from_slice(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

// ---------------------------------------------------------------------------
// The frozen corpus
// ---------------------------------------------------------------------------

/// The corpus root, its manifest, and every case of one entry point.
struct Corpus {
    root: PathBuf,
    objects: HashMap<String, Option<LooseObject>>,
}

impl Corpus {
    fn new(root: PathBuf) -> Self {
        Self { root, objects: HashMap::new() }
    }

    fn cases(&self, entry_point: &str) -> Vec<Value> {
        let manifest = json(&self.root.join("manifest.json"));
        manifest["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .filter(|case| case["entry_point"] == entry_point)
            .map(|case| json(&self.root.join(case["file"].as_str().expect("file"))))
            .collect()
    }

    /// `{"$value": "values/…"}` read from its store; anything else as is.
    fn value(&self, value: &Value) -> Value {
        match value.get("$value").and_then(Value::as_str) {
            Some(path) => json(&self.root.join(path)),
            None => value.clone(),
        }
    }

    fn object(&mut self, id: &str) -> Option<LooseObject> {
        let root = &self.root;
        self.objects
            .entry(id.to_owned())
            .or_insert_with(|| {
                let bytes = std::fs::read(root.join("objects").join(id)).ok()?;
                Some(parse_loose(&bytes).unwrap_or_else(|| panic!("objects/{id} is not a loose object")))
            })
            .clone()
    }

    /// The repository a case's call saw: the test's objects, minus those that
    /// did not exist yet, with its refs.
    fn repository(&mut self, case: &Value) -> FrozenRepository {
        let graph = &case["graph"];
        let listed = json(&self.root.join(graph["objects"].as_str().expect("graph objects")));
        let absent: BTreeSet<&str> =
            graph["absent_objects"].as_array().expect("absent").iter().filter_map(Value::as_str).collect();
        let mut objects = HashMap::new();
        for id in listed["objects"].as_array().expect("objects").iter().filter_map(Value::as_str) {
            if !absent.contains(id)
                && let Some(object) = self.object(id)
            {
                objects.insert(id.to_owned(), object);
            }
        }
        let strings = |key: &str| -> BTreeMap<String, String> {
            graph[key]
                .as_object()
                .map(|map| map.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned())).collect())
                .unwrap_or_default()
        };
        FrozenRepository {
            objects,
            refs: strings("refs"),
            symrefs: strings("symrefs"),
            head: graph["head"].as_str().map(str::to_owned),
        }
    }
}

struct FrozenRepository {
    objects: HashMap<String, LooseObject>,
    refs: BTreeMap<String, String>,
    symrefs: BTreeMap<String, String>,
    head: Option<String>,
}

impl FrozenRepository {
    fn of_kind(&self, id: &ObjectId, kind: ObjectKind) -> Option<&[u8]> {
        self.objects.get(&id.0).filter(|object| object.kind == kind).map(|object| object.data.as_slice())
    }

    fn reference(&self, name: &str) -> Option<String> {
        if let Some(target) = self.symrefs.get(name) {
            return self.reference(target);
        }
        self.refs.get(name).cloned()
    }

    /// `rev-parse` for the spellings the suites pass: an object ID, `HEAD`,
    /// a full ref, a short branch, tag, or remote name, each with an optional
    /// `~N` first-parent suffix.
    fn resolve(&self, spelling: &str) -> Option<ObjectId> {
        let (base, steps) = match spelling.split_once('~') {
            Some((base, steps)) => (base, if steps.is_empty() { 1 } else { steps.parse().ok()? }),
            None => (spelling, 0),
        };
        let mut id = if base.len() == 40 && base.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            base.to_owned()
        } else if base == "HEAD" {
            let head = self.head.as_deref()?;
            match head.strip_prefix("ref: ") {
                Some(name) => self.reference(name)?,
                None => head.to_owned(),
            }
        } else {
            [String::new(), "refs/".into(), "refs/tags/".into(), "refs/heads/".into(), "refs/remotes/".into()]
                .iter()
                .find_map(|prefix| self.reference(&format!("{prefix}{base}")))?
        };
        for _ in 0..steps {
            let commit = parse_commit(self.of_kind(&ObjectId(id.clone()), ObjectKind::Commit)?)?;
            id = commit.parents.first()?.0.clone();
        }
        Some(ObjectId(id))
    }
}

#[async_trait]
impl GitObjects for FrozenRepository {
    async fn commit_tree(&self, commit: &ObjectId) -> Result<Option<ObjectId>, EvidenceError> {
        Ok(self.of_kind(commit, ObjectKind::Commit).and_then(parse_commit).map(|fields| fields.tree))
    }
    async fn tree(&self, tree: &ObjectId) -> Result<Option<Vec<RawTreeEntry>>, EvidenceError> {
        Ok(self.of_kind(tree, ObjectKind::Tree).map(|data| parse_tree(data).expect("frozen tree parses")))
    }
    async fn blob(&self, id: &ObjectId) -> Result<Option<Vec<u8>>, EvidenceError> {
        Ok(self.of_kind(id, ObjectKind::Blob).map(<[u8]>::to_vec))
    }
    async fn is_ancestor(&self, _: &ObjectId, _: &ObjectId) -> Result<Option<bool>, EvidenceError> {
        unreachable!("the identity never walks history")
    }
}

fn string_list(value: &Value) -> Vec<String> {
    let items = value.get("$tuple").unwrap_or(value);
    items.as_array().expect("a list").iter().map(|item| item.as_str().expect("a string").to_owned()).collect()
}

const IDENTITY_CASES: usize = 278;

#[test]
fn every_frozen_gate_input_identity_is_reproduced() {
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
        let identity = ready(gate_input_identity(&repository, &commit, &paths, gate)).expect("in-memory reads");
        let expected = InputIdentity::Proved(case["result"].as_str().expect("identity").to_owned());
        if identity != expected {
            failures.push(format!("{}: {identity:?} != {expected:?}", case["id"]));
        }
    }
    assert!(failures.is_empty(), "{} of {} cases differ:\n{}", failures.len(), cases.len(), failures.join("\n"));
}

#[test]
fn every_frozen_gate_global_input_list_is_reproduced() {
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
            })
            .collect();
        let package = arguments["package"].as_str().expect("package");
        let gate = arguments["gate"].as_str().expect("gate");
        let expected = (!case["result"].is_null()).then(|| string_list(&case["result"]));
        exact_tree_only += usize::from(expected.is_none());
        assert_eq!(cell_input_paths(&packages, package, gate), expected, "{}", case["id"]);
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
    let paths = string_list(&corpus.value(&case["arguments"]["paths"]));
    let mut repository = corpus.repository(&case);
    let commit = repository.resolve(case["arguments"]["ref"].as_str().expect("ref")).expect("commit");
    let tree = ready(repository.commit_tree(&commit)).expect("read").expect("root tree");

    let unknown = ObjectId("0".repeat(40));
    assert_eq!(
        ready(gate_input_identity(&repository, &unknown, &paths, Some("L1"))).expect("read"),
        InputIdentity::Unproved(Unproved::MissingObject(unknown)),
    );
    repository.objects.remove(&tree.0);
    assert_eq!(
        ready(gate_input_identity(&repository, &commit, &paths, Some("L1"))).expect("read"),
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
            .args(["-c", "core.quotePath=true"]);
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
    let identity = |commit: &ObjectId| ready(gate_input_identity(&objects, commit, &paths, None)).expect("gix reads");

    assert_eq!(
        lines(ready(ls_tree(&objects, &second, &["pkg", "missing"])).expect("gix reads")),
        fixture.ls_tree(&second, &["pkg", "missing"]),
    );
    let before = identity(&first);
    assert_ne!(before, identity(&second), "100644 -> 100755 is a different input");
    assert_eq!(identity(&second), identity(&third), "an unrelated file moves nothing");
    let listed = fixture.ls_tree(&first, &["pkg"]).join("\n");
    assert_eq!(before, InputIdentity::Proved(biscuit_hash::sha256_hash_bytes(listed.as_bytes())));

    assert_eq!(ready(objects.is_ancestor(&first, &third)).expect("walk"), Some(true));
    assert_eq!(ready(objects.is_ancestor(&third, &first)).expect("walk"), Some(false));
    assert_eq!(ready(objects.is_ancestor(&ObjectId("0".repeat(40)), &third)).expect("walk"), None);
}

#[test]
fn recipes_reached_through_a_just_module_enter_the_identity() {
    let justfile = "import 'just/devops.just'\n\nset shell := [\"bash\", \"-c\"]\n\n# a comment\npre-push:\n    just _unrelated\n";
    let devops = "[private]\n_test package:\n    just _helper {{package}}\n\n_helper name: _dep\n    cargo nextest run -p {{name}}\n\n_dep:\n    echo dep\n\n_unrelated:\n    echo before\n";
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
    let paths = vec!["Cargo.toml".to_owned()];
    let identity = |mark: &str, gate: &str| {
        ready(gate_input_identity(&objects, &fixture.commit(mark), &paths, Some(gate))).expect("gix reads")
    };

    // Module lines outside recipes first, in path order, then the closure of
    // `_test` (via the `just _helper` call and the `_dep` dependency) plus the
    // all-gates `_ensure-native-libs`, which nothing defines here.
    let expected_text = [
        "justfile: import 'just/devops.just'",
        "justfile: set shell := [\"bash\", \"-c\"]",
        "_dep: _dep:",
        "_dep: echo dep",
        "_helper: _helper name: _dep",
        "_helper: cargo nextest run -p {{name}}",
        "_test: [private]",
        "_test: _test package:",
        "_test: just _helper {{package}}",
    ]
    .join("\n");
    assert_eq!(identity(":10", "L1"), InputIdentity::Proved(biscuit_hash::sha256_hash_bytes(expected_text.as_bytes())));
    assert_eq!(identity(":10", "L1"), identity(":11", "L1"), "a recipe CI never reaches moves nothing");
    assert_ne!(identity(":11", "L1"), identity(":12", "L1"), "a reached recipe in a module moves the test gates");
    assert_eq!(identity(":11", "lint"), identity(":12", "lint"), "the lint closure does not reach it");
}
