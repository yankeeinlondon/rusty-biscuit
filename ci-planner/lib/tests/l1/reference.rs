//! L1 tests: the frozen reference corpus replayed through the Rust planner.
//!
//! Each case in `ci-planner/tests/fixtures/reference/cases/` is replayed as
//! `harness.py` replayed it for the retired Python planner: the case's `argv` goes
//! through [`parse_legacy_argv`] (the parser the CLI uses), every checkout read
//! is answered from the case's `inputs`, and every tool call from its `tapes`
//! and `canned` answers. A read, listing, or stat the case did not record, an
//! untaped call, or an unused tape fails the case, as it failed the Python
//! replay. The exit class, the error text, the canonical plan, and the stdout
//! bytes are then compared with the frozen ones.
//!
//! The `ci-build key` tapes are the one exception to "every tape is used":
//! the Rust planner hashes build keys in-process, so those tapes are expected
//! unused, and [`build_key_tapes_match_planned_build_key`] checks each of
//! their answers against `biscuit_hash::planned_build_key` instead.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use ci_planner::PlanError;
use ci_planner::doc::{Json, Object, ObjectExt, compact, identity};
use ci_planner::host::{Entry, EntryKind, Output, Tools, Workspace};
use ci_planner::request::{ArgumentInputs, Request, Surface, parse_legacy_argv};
use evidence_client::canonical::load_strict;
use evidence_client::plan_contract::{EARLIER_PLAN_SCHEMA_VERSION, PolicyDate, canonical_plan};

const CASE_LIMIT: usize = 64 * 1024 * 1024;
const BUILD_KEY_ARGV: [&str; 2] = ["{ci-build}", "key"];

macro_rules! corpus {
    ($($test:ident => $name:literal),+ $(,)?) => {
        /// Every case a test below replays.
        const CASES: &[&str] = &[$($name),+];

        $(
            #[test]
            fn $test() {
                let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
                replay(&corpus, $name);
            }
        )+
    };
}

corpus! {
    a816f1447_unproven_push => "a816f1447-unproven-push",
    apply_hook_evidence => "apply-hook-evidence",
    dispatch_full => "dispatch-full",
    post_merge_certified_anchor => "post-merge-certified-anchor",
    post_merge_full_recovery => "post-merge-full-recovery",
    post_merge_reopened_cell => "post-merge-reopened-cell",
    pr_claudine_all_os => "pr-claudine-all-os",
    pr_darkmatter_ci => "pr-darkmatter-ci",
    pr_docs_hook => "pr-docs-hook",
    pr_feature_resolved => "pr-feature-resolved",
    push_tooling => "push-tooling",
    refuse_environment_without_all => "refuse-environment-without-all",
    refuse_malformed_anchors => "refuse-malformed-anchors",
    release_guard_error => "release-guard-error",
    release_guard_rejected => "release-guard-rejected",
    release_readiness => "release-readiness",
    seed_windows_wsl2 => "seed-windows-wsl2",
}

#[test]
fn every_corpus_case_has_a_replay_test() {
    let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let mut listed: Vec<String> = std::fs::read_dir(corpus.join("cases"))
        .expect("list the corpus cases")
        .map(|entry| entry.expect("read a corpus entry").file_name().to_string_lossy().into_owned())
        .collect();
    listed.sort();
    let mut declared: Vec<String> = CASES.iter().map(|name| (*name).to_owned()).collect();
    declared.sort();
    assert_eq!(declared, listed, "the corpus! list must name every directory under cases/");

    let manifest = load(&std::fs::read(corpus.join("manifest.json")).expect("read manifest.json"));
    let mut manifested: Vec<String> = member(&manifest, "cases")
        .as_array()
        .expect("manifest cases")
        .iter()
        .map(|entry| text(entry, "name").to_owned())
        .collect();
    manifested.sort();
    assert_eq!(declared, manifested, "manifest.json must name every case");
}

#[test]
fn build_key_tapes_match_planned_build_key() {
    let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let mut vectors = 0;
    for name in CASES {
        let case = load(&std::fs::read(corpus.join("cases").join(name).join("case.json")).expect("read case.json"));
        for tape in member(&case, "tapes").as_array().expect("tapes") {
            if !is_build_key_tape(tape) {
                continue;
            }
            let request = load(&blob(&corpus, text(tape, "stdin")));
            let answer = load(&blob(&corpus, text(tape, "stdout")));
            let materials = member(&request, "material").as_array().expect("material list");
            let keys = member(&answer, "keys").as_array().expect("key list");
            assert_eq!(materials.len(), keys.len(), "{name}: one key per material");
            for (material, key) in materials.iter().zip(keys) {
                let material = material.as_str().expect("material is text");
                assert_eq!(
                    biscuit_hash::planned_build_key(material),
                    key.as_str().expect("key is text"),
                    "{name}: ci-build key and planned_build_key disagree"
                );
                vectors += 1;
            }
        }
    }
    assert!(vectors > 0, "the corpus holds no build-key vectors");
}

#[test]
fn the_replay_answers_from_its_case_and_reports_everything_else() {
    let corpus = biscuit_test_harness::manifest_dir!().join("../tests/fixtures/reference");
    let case = load(&std::fs::read(corpus.join("cases/pr-docs-hook/case.json")).expect("read case.json"));
    let scratch = tempfile::tempdir().expect("create the replay root");
    let root = scratch.path().join("root");
    let replay = Replay::new(&corpus, &case, root.clone(), scratch.path().join("out"));

    let metadata = replay.cargo_metadata(&root).expect("the metadata tape");
    assert_eq!(metadata.status, 0);
    let metadata = load(&metadata.stdout);
    assert_eq!(text(&metadata, "workspace_root"), root.to_string_lossy());
    assert!(Workspace::read(&replay, "Cargo.toml").expect("read").is_some_and(|bytes| !bytes.is_empty()));
    assert_eq!(replay.kind(".github").expect("kind"), EntryKind::Dir);
    assert_eq!(replay.kind("no-such-top-level-entry").expect("kind"), EntryKind::Missing);
    assert!(replay.list(".").expect("list").is_some_and(|entries| entries.iter().any(|entry| entry.name == "Cargo.toml")));
    assert!(replay.harness_errors().is_empty(), "{:?}", replay.harness_errors());

    assert!(replay.cargo_metadata(&root).is_err(), "a tape answers once");
    assert!(replay.git(&root, &["rev-parse", "HEAD"], b"").is_err());
    assert_eq!(Workspace::read(&replay, "LICENSE").expect("read"), Some(Vec::new()));
    assert_eq!(replay.kind("never/recorded").expect("kind"), EntryKind::Missing);
    let errors = replay.harness_errors();
    assert_eq!(errors.len(), 4, "{errors:?}");
    assert!(errors[0].starts_with("untaped subprocess: [\"cargo\", \"metadata\""), "{errors:?}");
    assert!(errors[1].starts_with("untaped subprocess: [\"git\", \"rev-parse\""), "{errors:?}");
    assert_eq!(errors[2..], ["unrecorded read: LICENSE", "unrecorded stat: never/recorded"]);
}

#[test]
fn the_retired_suite_amendment_removes_only_the_retired_suites() {
    let frozen = br#"{"cells":[{"package":"repo-deps","contract":"a","companions":[{"name":"test_affected_scope.py"},{"name":"test_ci_local.py"}]},{"package":"sniff","contract":"b"}],"packages":[{"companion_suites":["test_build_key.py","test_schema.py"]}]}
"#;
    let actual = br#"{"cells":[{"package":"repo-deps","contract":"c","companions":[{"name":"test_ci_local.py"}]},{"package":"sniff","contract":"b"}],"packages":[{"companion_suites":["test_schema.py"]}]}
"#;
    let (frozen, actual) = comparable(frozen.to_vec(), actual.to_vec());
    assert_eq!(frozen, actual);
    assert_eq!(
        String::from_utf8(frozen).expect("text"),
        "{\"cells\":[{\"package\":\"repo-deps\",\"companions\":[{\"name\":\"test_ci_local.py\"}]},{\"package\":\"sniff\",\"contract\":\"b\"}],\"packages\":[{\"companion_suites\":[\"test_schema.py\"]}]}\n"
    );
    // A frozen document naming no retired suite is compared byte for byte.
    let untouched = br#"{"cells":[{"package":"repo-deps","contract":"a"}]}"#.to_vec();
    assert_eq!(comparable(untouched.clone(), b"other".to_vec()), (untouched, b"other".to_vec()));
    let manifest = b"companion-suites = [\n    \"distribution\",\n    \"test_affected_scope.py\",\n    \"test_build_key.py\",\n]\n".to_vec();
    assert_eq!(manifest_without_retired_suites(manifest), b"companion-suites = [\n    \"distribution\",\n]\n".to_vec());
}

#[test]
fn the_later_suite_amendment_claims_each_later_suite_once_and_strips_it_from_the_comparison() {
    let mut metadata = load(
        br#"{"packages":[{"name":"repo-deps","metadata":{"ci":{"tests":{"companion-suites":["test_schema.py","test_diff_scope.py"]}}}},{"name":"sniff","metadata":null}]}"#,
    );
    with_later_claims(&mut metadata);
    let claims = metadata.as_object().and_then(|root| root.array_of("packages")).and_then(|packages| packages[0].as_object())
        .and_then(|package| package.object_of("metadata")?.object_of("ci")?.object_of("tests")?.strings_of("companion-suites"))
        .expect("the claims");
    let claims: Vec<&str> = claims.iter().map(String::as_str).collect();
    assert_eq!(claims.iter().filter(|claim| **claim == "test_diff_scope.py").count(), 1);
    assert!(LATER_COMPANION_SUITES.iter().all(|suite| claims.contains(suite)), "{claims:?}");
    assert_eq!(claims[0], "test_schema.py");

    let frozen = br#"{"cells":[{"package":"repo-deps","contract":"a","companions":[{"name":"test_schema.py"}]}]}
"#;
    let actual = br#"{"cells":[{"package":"repo-deps","contract":"b","companions":[{"name":"test_diff_scope.py"},{"name":"test_schema.py"}]}]}
"#;
    let (frozen, actual) = comparable(frozen.to_vec(), actual.to_vec());
    assert_eq!(frozen, actual);
}

#[test]
fn a_difference_names_the_first_differing_pointer() {
    let frozen = br#"{"a":[1,{"b":"x"}],"c":true}"#;
    assert_eq!(difference(frozen, frozen, true), None);
    assert_eq!(
        difference(frozen, br#"{"a":[1,{"b":"y"}],"c":true}"#, true).as_deref(),
        Some(r#"/a/1/b: "y", expected "x""#)
    );
    assert_eq!(difference(frozen, br#"{"a":[1],"c":true}"#, true).as_deref(), Some("/a: 1 items, expected 2"));
    assert_eq!(
        difference(frozen, br#"{"c":true,"a":[1,{"b":"x"}]}"#, false).as_deref(),
        Some(r#"(document): member order ["c", "a"], expected ["a", "c"]"#)
    );
    assert!(difference(b"{\"a\":1.0}", b"{\"a\":1.00}", true).is_some_and(|found| found.starts_with("/a: ")));
}

// ---------------------------------------------------------------------------
// One replay
// ---------------------------------------------------------------------------

fn replay(corpus: &Path, name: &str) {
    let case_dir = corpus.join("cases").join(name);
    let case_bytes = std::fs::read(case_dir.join("case.json")).expect("read case.json");
    let case = load(&case_bytes);
    let scratch = tempfile::tempdir().expect("create the replay root");
    let base = scratch.path();
    let root = base.join("root");
    std::fs::create_dir(&root).expect("create the replay root");
    let replay = Replay::new(corpus, &case, root, base.join("out"));

    let argv: Vec<String> = member(&case, "argv")
        .as_array()
        .expect("argv")
        .iter()
        .map(|part| replay.unfold_path(part.as_str().expect("argv is text")))
        .collect();
    let today = PolicyDate::parse(text(&case, "policy_date")).expect("policy_date");
    let result = parse_legacy_argv(&argv, Surface::Legacy, today, &replay).and_then(|mut invocation| {
        frozen_default_generation(&mut invocation.request);
        let outcome = match &invocation.request {
            Request::Select(request) => ci_planner::select(request, &replay, &replay),
            Request::Apply(request) => ci_planner::apply_carried_evidence(request),
        }?;
        Ok((invocation, outcome))
    });

    let expected = member(&case, "expected").as_object().expect("expected");
    let expected_exit = expected.get("exit").and_then(Json::as_u64).expect("expected exit");
    let mut problems = Vec::new();
    match &result {
        Err(error) => {
            let exit = error.exit_code() as u64;
            if exit != expected_exit {
                problems.push(format!("exit {exit} ({}), expected {expected_exit}", replay.fold(&error.to_string())));
            } else if let (PlanError::Runtime(message), Some(Json::String(wanted))) = (error, expected.get("error")) {
                let wanted = wanted.to_string_lossy();
                let wanted = ["RuntimeError: ", "ValueError: "]
                    .iter()
                    .find_map(|prefix| wanted.strip_prefix(prefix))
                    .unwrap_or(&wanted);
                let actual = replay.fold(message);
                if actual != wanted {
                    problems.push(format!("error {actual:?}, expected {wanted:?}"));
                }
            }
        }
        Ok((invocation, outcome)) => {
            if expected_exit != 0 {
                problems.push(format!("exit 0, expected {expected_exit}"));
            } else {
                let frozen_plan = std::fs::read(case_dir.join("plan.json")).ok();
                match (&invocation.plan_out, frozen_plan) {
                    (Some(_), Some(frozen)) => {
                        let (frozen, actual) = comparable(frozen, canonical_plan(&outcome.plan).into_bytes());
                        if let Some(difference) = difference(&frozen, &actual, true) {
                            problems.push(format!("plan.json: {difference}"));
                        }
                    }
                    (None, None) => {}
                    (written, frozen) => problems.push(format!(
                        "plan written: {}, frozen plan present: {}",
                        written.is_some(),
                        frozen.is_some()
                    )),
                }
                let frozen = std::fs::read(case_dir.join("stdout.json")).expect("read stdout.json");
                let (frozen, printed) = comparable(frozen, format!("{}\n", compact(&outcome.stdout)).into_bytes());
                if let Some(difference) = difference(&frozen, &printed, false) {
                    problems.push(format!("stdout.json: {difference}"));
                }
            }
        }
    }
    problems.extend(replay.harness_errors());
    assert!(problems.is_empty(), "{name} differs from the reference:\n  {}", problems.join("\n  "));
}

/// A recorded case acting as the checkout, the tools, and the argument files.
struct Replay {
    blobs: PathBuf,
    repository: PathBuf,
    root: PathBuf,
    out: PathBuf,
    files: Object,
    listings: Object,
    stats: Object,
    argument_files: Object,
    environment: Object,
    canned: Object,
    tapes: Vec<Json>,
    used: Mutex<Vec<bool>>,
    errors: Mutex<Vec<String>>,
}

impl Replay {
    fn new(corpus: &Path, case: &Json, root: PathBuf, out: PathBuf) -> Self {
        let inputs = member(case, "inputs");
        let object = |value: &Json, key: &str| member(value, key).as_object().cloned().expect("an object");
        let tapes = member(case, "tapes").as_array().expect("tapes").to_vec();
        Self {
            blobs: corpus.join("blobs"),
            repository: corpus.join("../../../.."),
            root,
            out,
            files: object(inputs, "files"),
            listings: object(inputs, "listings"),
            stats: object(inputs, "stats"),
            argument_files: object(case, "argument_files"),
            environment: object(case, "environment"),
            canned: object(case, "canned"),
            used: Mutex::new(vec![false; tapes.len()]),
            tapes,
            errors: Mutex::new(Vec::new()),
        }
    }

    fn note(&self, problem: String) {
        self.errors.lock().expect("replay errors").push(problem);
    }

    fn blob(&self, digest: &str) -> Vec<u8> {
        std::fs::read(self.blobs.join(digest)).unwrap_or_else(|error| panic!("blob {digest}: {error}"))
    }

    fn root_text(&self) -> String {
        self.root.to_string_lossy().into_owned()
    }

    fn out_text(&self) -> String {
        self.out.to_string_lossy().into_owned()
    }

    /// A recorded argument with its placeholders replaced by the replay's
    /// directories.
    fn unfold_path(&self, text: &str) -> String {
        text.replace("{root}", &self.root_text()).replace("{out}", &self.out_text())
    }

    /// Recorded tool output with its placeholders replaced. The directories
    /// are JSON-escaped: the output that carries them is JSON (Cargo
    /// metadata, verifier answers), and a Windows path holds backslashes.
    fn unfold_output(&self, text: &str) -> String {
        let escaped = |path: &Path| {
            let quoted = compact(&Json::string(&path.to_string_lossy()));
            quoted[1..quoted.len() - 1].to_owned()
        };
        text.replace("{root}", &escaped(&self.root))
            .replace("{out}", &escaped(&self.out))
            .replace("{repo}", &escaped(&self.repository))
    }

    /// `Placeholders.fold`: the replay's directories back to placeholders,
    /// longest first.
    fn fold(&self, text: &str) -> String {
        let mut pairs = [(self.root_text(), "{root}"), (self.out_text(), "{out}")];
        pairs.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
        pairs
            .iter()
            .fold(text.to_owned(), |text, (path, name)| text.replace(path.as_str(), name))
    }

    /// What the case learned about `path`: `None` when it recorded nothing.
    fn known_kind(&self, path: &str) -> Option<EntryKind> {
        if self.files.contains(path) {
            return Some(EntryKind::File);
        }
        if let Some(kind) = self.stats.get(path).and_then(Json::as_str) {
            return Some(entry_kind(kind));
        }
        if path == "." || self.listings.contains(path) {
            return Some(EntryKind::Dir);
        }
        let (parent, name) = path.rsplit_once('/').unwrap_or((".", path));
        let entries = self.listings.get(parent)?.as_array()?;
        Some(
            entries
                .iter()
                .filter_map(Json::as_array)
                .find(|entry| entry.first().and_then(Json::as_str) == Some(name))
                .and_then(|entry| entry.get(1).and_then(Json::as_str))
                .map_or(EntryKind::Missing, entry_kind),
        )
    }

    fn answer(&self, argv: Vec<String>, cwd: &Path, stdin: &[u8]) -> ci_planner::error::Result<Output> {
        let argv: Vec<String> = argv.iter().map(|part| self.fold(part)).collect();
        let cwd = self.fold(&cwd.to_string_lossy());
        if let Some(rules) = self.canned.get(&argv[0]).and_then(Json::as_array) {
            for rule in rules {
                let prefix = member(rule, "argv_prefix").as_array().expect("argv_prefix");
                let matches = prefix.len() <= argv.len()
                    && prefix.iter().zip(&argv).all(|(want, part)| want.as_str() == Some(part.as_str()));
                if matches {
                    let stderr = rule.as_object().and_then(|rule| rule.get("stderr")).and_then(Json::as_str);
                    return Ok(Output {
                        status: status_of(rule),
                        stdout: self.unfold_output(text(rule, "stdout")).into_bytes(),
                        stderr: stderr.unwrap_or_default().as_bytes().to_vec(),
                    });
                }
            }
            self.note(format!("no canned answer for {argv:?}"));
            return Err(PlanError::runtime(format!("no canned answer for {argv:?}")));
        }
        let stdin_digest = std::str::from_utf8(stdin).map(identity).unwrap_or_default();
        let mut used = self.used.lock().expect("tape use");
        for (index, tape) in self.tapes.iter().enumerate() {
            let tape_argv: Vec<&str> = member(tape, "argv")
                .as_array()
                .expect("tape argv")
                .iter()
                .filter_map(Json::as_str)
                .collect();
            if used[index] || tape_argv != argv || text(tape, "cwd") != cwd || text(tape, "stdin") != stdin_digest {
                continue;
            }
            used[index] = true;
            let stdout = self.blob(text(tape, "stdout"));
            let stdout = if member(tape, "stdout_text").as_bool() == Some(true) {
                self.unfold_output(&String::from_utf8(stdout).expect("a text tape is UTF-8")).into_bytes()
            } else {
                stdout
            };
            return Ok(Output { status: status_of(tape), stdout, stderr: text(tape, "stderr").as_bytes().to_vec() });
        }
        drop(used);
        self.note(format!("untaped subprocess: {argv:?} in {cwd}"));
        Err(PlanError::runtime(format!("replay has no tape for {argv:?}")))
    }

    /// Every unrecorded access and untaped call, then every unused tape but
    /// the `ci-build key` ones.
    fn harness_errors(&self) -> Vec<String> {
        let mut errors = self.errors.lock().expect("replay errors").clone();
        let used = self.used.lock().expect("tape use");
        for (tape, used) in self.tapes.iter().zip(used.iter()) {
            if !used && !is_build_key_tape(tape) {
                errors.push(format!("unused tape: {}", compact(member(tape, "argv"))));
            }
        }
        errors
    }
}

/// The corpus was frozen while the planner's default generation was
/// [`EARLIER_PLAN_SCHEMA_VERSION`], so a selection that names none
/// replays under that generation: the frozen plans carry no maintenance
/// shape, so they are exactly what that generation still writes. A carried
/// plan already fixes its own generation, and an explicit
/// `--plan-generation` is replayed as given.
fn frozen_default_generation(request: &mut Request) {
    if let Request::Select(request) = request {
        request.plan_generation.get_or_insert(EARLIER_PLAN_SCHEMA_VERSION);
    }
}

/// Appended to every frozen `release-plz.toml`. The corpus was frozen before
/// `ci-planner-cli` joined the release allowlist, and the planner requires
/// the enabled set to equal the current allowlist exactly, so without it every
/// frozen configuration is refused. No case names the planner as a release
/// candidate, so the frozen plans do not move.
const RELEASE_ALLOWLIST_AMENDMENT: &str = "\n[[package]]\nname = \"ci-planner-cli\"\nrelease = true\n";

/// Companion suites the frozen `scripts/Cargo.toml` still declares that were
/// deleted since. The compiled suite registry no longer has
/// them, so the planner would refuse every frozen manifest. The replay strips
/// these names from the frozen manifest and metadata, and from the frozen plan
/// and stdout, where they appear only as `repo-deps`'s companion records; every
/// other byte of a case is still compared.
const RETIRED_COMPANION_SUITES: [&str; 7] = [
    "test_affected_scope.py",
    "test_build_key.py",
    "test_evidence_reuse.py",
    "test_hosted_observations.py",
    "test_local_evidence.py",
    "test_reuse_validation.py",
    "test_seed.py",
];

/// `repo-deps` companions registered after the earliest case was frozen.
/// Planning refuses a snapshot whose present owner leaves a registered
/// companion unclaimed, so the replay claims each one the frozen metadata
/// lacks, explicitly, and strips them from the plan and stdout it compares,
/// as it strips the retired suites. A newly registered `repo-deps` companion
/// joins this list.
const LATER_COMPANION_SUITES: [&str; 13] = [
    "test_artifact_binding.py",
    "test_artifact_dirs.py",
    "test_ci_planner_launcher.py",
    "test_companion_suites.py",
    "test_diff_scope.py",
    "test_evidence_cutover.py",
    "test_evidence_retirement.py",
    "test_open_entries.py",
    "test_permission_scope.py",
    "test_post_merge_report.py",
    "test_release_path.py",
    "test_setup_ci_planner.py",
    "test_start_list.py",
];

fn is_retired_suite(value: &Json) -> bool {
    let name = match value {
        Json::String(_) => value.as_str(),
        Json::Object(object) => object.get("name").and_then(Json::as_str),
        _ => None,
    };
    name.is_some_and(|name| RETIRED_COMPANION_SUITES.contains(&name) || LATER_COMPANION_SUITES.contains(&name))
}

/// The frozen `cargo metadata` with `repo-deps` claiming every
/// [`LATER_COMPANION_SUITES`] entry it does not already claim.
fn with_later_claims(metadata: &mut Json) {
    let packages = metadata.as_object_mut().and_then(|root| root.get_mut("packages")).and_then(Json::as_array_mut);
    for package in packages.into_iter().flatten() {
        let Some(package) = package.as_object_mut() else { continue };
        if package.get("name").and_then(Json::as_str) != Some("repo-deps") {
            continue;
        }
        let claims = package
            .get_mut("metadata")
            .and_then(Json::as_object_mut)
            .and_then(|metadata| metadata.get_mut("ci"))
            .and_then(Json::as_object_mut)
            .and_then(|ci| ci.get_mut("tests"))
            .and_then(Json::as_object_mut)
            .and_then(|tests| tests.get_mut("companion-suites"))
            .and_then(Json::as_array_mut)
            .expect("the frozen repo-deps metadata declares companion-suites");
        for suite in LATER_COMPANION_SUITES {
            if !claims.iter().any(|claim| claim.as_str() == Some(suite)) {
                claims.push(Json::from(suite));
            }
        }
    }
}

/// `value` with every retired suite (a name, or a record carrying that name)
/// removed from every array.
fn without_retired_suites(value: &mut Json) {
    match value {
        Json::Array(items) => {
            items.retain(|item| !is_retired_suite(item));
            items.iter_mut().for_each(without_retired_suites);
        }
        Json::Object(object) => object.iter_mut().for_each(|(_, member)| without_retired_suites(member)),
        _ => {}
    }
}

/// Every case was recorded before any compiled maintenance registration
/// existed, so its checkout held no registration record; the reference never
/// stat'ed one because it had none to ask about. The planner asks whether a
/// snapshot carries each record before judging that registration's
/// ownership, and for a frozen case the answer is `Missing`.
fn predates_registration(path: &str) -> Option<EntryKind> {
    ci_planner::maintenance::SUITES.iter().any(|suite| suite.record_path == path).then_some(EntryKind::Missing)
}

/// The frozen manifest text with each retired suite's list line removed.
fn manifest_without_retired_suites(bytes: Vec<u8>) -> Vec<u8> {
    let text = String::from_utf8(bytes).expect("a frozen manifest is UTF-8");
    text.split_inclusive('\n')
        .filter(|line| !RETIRED_COMPANION_SUITES.iter().any(|suite| line.trim() == format!("\"{suite}\",")))
        .collect::<String>()
        .into_bytes()
}

/// `repo-deps` is the one package that declared the retired suites, so its
/// cells' `contract` digests (which cover their companion records) cannot
/// survive the amendment; they are left out of the comparison on both sides.
fn without_retired_contracts(value: &mut Json) {
    match value {
        Json::Array(items) => items.iter_mut().for_each(without_retired_contracts),
        Json::Object(object) => {
            if object.get("package").and_then(Json::as_str) == Some("repo-deps") {
                object.remove("contract");
            }
            object.iter_mut().for_each(|(_, member)| without_retired_contracts(member));
        }
        _ => {}
    }
}

/// Whether a frozen document names a retired suite, so that it and the
/// actual document are compared amended.
fn names_retired_suite(frozen: &[u8]) -> bool {
    RETIRED_COMPANION_SUITES.iter().any(|suite| frozen.windows(suite.len()).any(|window| window == suite.as_bytes()))
}

/// A document with the retired suites and `repo-deps` contracts amended away,
/// keeping its trailing newline (or its absence).
fn amended(bytes: &[u8]) -> Vec<u8> {
    let (body, newline) = match bytes.strip_suffix(b"\n") {
        Some(body) => (body, "\n"),
        None => (bytes, ""),
    };
    let mut value = load(body);
    without_retired_suites(&mut value);
    without_retired_contracts(&mut value);
    format!("{}{newline}", compact(&value)).into_bytes()
}

/// `frozen` and `actual`, both amended when the frozen one names a retired
/// suite or the actual one a later suite, and both unchanged otherwise.
fn comparable(frozen: Vec<u8>, actual: Vec<u8>) -> (Vec<u8>, Vec<u8>) {
    if names_retired_suite(&frozen) || names_later_suite(&actual) {
        (amended(&frozen), amended(&actual))
    } else {
        (frozen, actual)
    }
}

/// Whether a document the planner wrote names a [`LATER_COMPANION_SUITES`]
/// entry.
fn names_later_suite(actual: &[u8]) -> bool {
    LATER_COMPANION_SUITES.iter().any(|suite| actual.windows(suite.len()).any(|window| window == suite.as_bytes()))
}

impl Workspace for Replay {
    fn root(&self) -> &Path {
        &self.root
    }

    fn read(&self, path: &str) -> ci_planner::error::Result<Option<Vec<u8>>> {
        if let Some(digest) = self.files.get(path).and_then(Json::as_str) {
            let mut bytes = self.blob(digest);
            if path == "release-plz.toml" {
                bytes.extend_from_slice(RELEASE_ALLOWLIST_AMENDMENT.as_bytes());
            }
            if path == "scripts/Cargo.toml" {
                bytes = manifest_without_retired_suites(bytes);
            }
            return Ok(Some(bytes));
        }
        match self.known_kind(path) {
            Some(EntryKind::File) => {
                self.note(format!("unrecorded read: {path}"));
                Ok(Some(Vec::new()))
            }
            Some(_) => Ok(None),
            None => {
                self.note(format!("unrecorded read: {path}"));
                Ok(None)
            }
        }
    }

    fn list(&self, path: &str) -> ci_planner::error::Result<Option<Vec<Entry>>> {
        if let Some(entries) = self.listings.get(path).and_then(Json::as_array) {
            let entries = entries
                .iter()
                .map(|entry| {
                    let entry = entry.as_array().expect("a listing entry");
                    let name = entry[0].as_str().expect("entry name").to_owned();
                    let kind = entry_kind(entry[1].as_str().expect("entry kind"));
                    // The corpus records a linked directory as `dir` and
                    // never lists it, because the reference's walks
                    // (`os.walk`, `Path.rglob`) do not follow links. A
                    // directory entry the case never listed is therefore one
                    // the reference's walk did not enter.
                    let child = if path == "." { name.clone() } else { format!("{path}/{name}") };
                    let link = kind == EntryKind::Dir && !self.listings.contains(&child);
                    Entry { name, kind, link }
                })
                .collect();
            return Ok(Some(entries));
        }
        match self.known_kind(path) {
            Some(EntryKind::Dir) | None => {
                self.note(format!("unrecorded listing: {path}"));
                Ok(None)
            }
            Some(_) => Ok(None),
        }
    }

    fn kind(&self, path: &str) -> ci_planner::error::Result<EntryKind> {
        Ok(self.known_kind(path).or_else(|| predates_registration(path)).unwrap_or_else(|| {
            self.note(format!("unrecorded stat: {path}"));
            EntryKind::Missing
        }))
    }

    fn read_external(&self, _path: &Path) -> ci_planner::error::Result<Option<Vec<u8>>> {
        // The Python replay ran with an empty `CARGO_HOME` and a sandbox
        // whose ancestors hold no Cargo configuration.
        Ok(None)
    }
}

impl Tools for Replay {
    fn cargo_metadata(&self, root: &Path) -> ci_planner::error::Result<Output> {
        let argv = ["cargo", "metadata", "--no-deps", "--offline", "--format-version", "1"];
        let mut output = self.answer(argv.map(str::to_owned).to_vec(), root, b"")?;
        if output.status == 0 {
            let mut metadata = load(&output.stdout);
            without_retired_suites(&mut metadata);
            with_later_claims(&mut metadata);
            output.stdout = compact(&metadata).into_bytes();
        }
        Ok(output)
    }

    fn git_name_status(&self, root: &Path, base: &str, head: &str) -> ci_planner::error::Result<Output> {
        let argv = ["git", "diff", "--name-status", "-z", base, head];
        self.answer(argv.map(str::to_owned).to_vec(), root, b"")
    }

    fn git(&self, root: &Path, args: &[&str], stdin: &[u8]) -> ci_planner::error::Result<Output> {
        let argv = std::iter::once("git").chain(args.iter().copied()).map(str::to_owned).collect();
        self.answer(argv, root, stdin)
    }

    fn run(&self, root: &Path, program: &str, args: &[String]) -> ci_planner::error::Result<Output> {
        let argv = std::iter::once(program.to_owned()).chain(args.iter().cloned()).collect();
        self.answer(argv, root, b"")
    }

    fn env(&self, name: &str) -> Option<String> {
        if let Some(value) = self.environment.get(name).and_then(Json::as_str) {
            return Some(value.to_owned());
        }
        let scratch = self.root.parent().unwrap_or(&self.root);
        match name {
            "PATH" => Some("/nonexistent".to_owned()),
            "HOME" => Some(scratch.join("home").to_string_lossy().into_owned()),
            "CARGO_HOME" => Some(scratch.join("cargo-home").to_string_lossy().into_owned()),
            _ => None,
        }
    }
}

impl ArgumentInputs for Replay {
    fn read(&self, path: &str) -> std::io::Result<Vec<u8>> {
        let out = self.out_text();
        let name = path
            .strip_prefix(&out)
            .and_then(|rest| rest.strip_prefix('/').or_else(|| rest.strip_prefix('\\')));
        match name.and_then(|name| self.argument_files.get(name)).and_then(Json::as_str) {
            Some(digest) => Ok(self.blob(digest)),
            None => {
                self.note(format!("unrecorded argument file: {}", self.fold(path)));
                Err(std::io::Error::from(std::io::ErrorKind::NotFound))
            }
        }
    }

    fn read_stdin(&self) -> std::io::Result<Vec<u8>> {
        self.note("unrecorded standard input".to_owned());
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    }

    fn prohibitions(&self, directory: &str, _today: PolicyDate) -> ci_planner::error::Result<Object> {
        self.note(format!("unrecorded constraint store: {}", self.fold(directory)));
        Err(PlanError::runtime("the corpus records no constraint store"))
    }
}

// ---------------------------------------------------------------------------
// Comparison
// ---------------------------------------------------------------------------

/// `None` when `actual` is byte-identical to `frozen`; otherwise the first
/// differing JSON pointer and both values there, or the first differing byte
/// when the documents are equal as JSON. `sorted` compares members by key
/// (canonical text), otherwise in document order.
fn difference(frozen: &[u8], actual: &[u8], sorted: bool) -> Option<String> {
    if frozen == actual {
        return None;
    }
    let trim = |bytes: &[u8]| bytes.strip_suffix(b"\n").unwrap_or(bytes).to_vec();
    match (load_strict(&trim(frozen), CASE_LIMIT), load_strict(&trim(actual), CASE_LIMIT)) {
        (Ok(want), Ok(got)) => Some(
            first_difference(&want, &got, String::new(), sorted)
                .unwrap_or_else(|| byte_difference(frozen, actual)),
        ),
        (Err(problem), _) => Some(format!("the frozen document does not load: {problem}")),
        (_, Err(_)) => Some(byte_difference(frozen, actual)),
    }
}

fn first_difference(want: &Json, got: &Json, pointer: String, sorted: bool) -> Option<String> {
    let at = |pointer: &str| if pointer.is_empty() { "(document)".to_owned() } else { pointer.to_owned() };
    match (want, got) {
        (Json::Object(want), Json::Object(got)) => {
            let names = |object: &Object| -> Vec<String> {
                let mut names: Vec<String> = object.keys().map(|key| key.to_string_lossy()).collect();
                if sorted {
                    names.sort();
                }
                names
            };
            let (want_names, got_names) = (names(want), names(got));
            for name in &want_names {
                let child = format!("{pointer}/{}", name.replace('~', "~0").replace('/', "~1"));
                match got.get(name) {
                    None => return Some(format!("{} is missing", at(&child))),
                    Some(value) => {
                        if let Some(found) = first_difference(want.get(name).expect("a listed member"), value, child, sorted) {
                            return Some(found);
                        }
                    }
                }
            }
            if let Some(extra) = got_names.iter().find(|name| !want.contains(name)) {
                return Some(format!("{pointer}/{extra} is unexpected"));
            }
            (want_names != got_names).then(|| {
                format!("{}: member order {:?}, expected {:?}", at(&pointer), got_names, want_names)
            })
        }
        (Json::Array(want), Json::Array(got)) => {
            for (index, (want, got)) in want.iter().zip(got).enumerate() {
                if let Some(found) = first_difference(want, got, format!("{pointer}/{index}"), sorted) {
                    return Some(found);
                }
            }
            (want.len() != got.len())
                .then(|| format!("{}: {} items, expected {}", at(&pointer), got.len(), want.len()))
        }
        (want, got) if want == got => None,
        (want, got) => Some(format!("{}: {}, expected {}", at(&pointer), excerpt(got), excerpt(want))),
    }
}

fn excerpt(value: &Json) -> String {
    let text = compact(value);
    match text.char_indices().nth(160) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

fn byte_difference(frozen: &[u8], actual: &[u8]) -> String {
    let offset = frozen.iter().zip(actual).take_while(|(want, got)| want == got).count();
    let window = |bytes: &[u8]| String::from_utf8_lossy(&bytes[offset.saturating_sub(40)..(offset + 40).min(bytes.len())]).into_owned();
    format!(
        "byte {offset} differs ({} bytes, expected {}): {:?}, expected {:?}",
        actual.len(),
        frozen.len(),
        window(actual),
        window(frozen)
    )
}

// ---------------------------------------------------------------------------
// Case access
// ---------------------------------------------------------------------------

fn load(bytes: &[u8]) -> Json {
    load_strict(bytes, CASE_LIMIT).unwrap_or_else(|problem| panic!("corpus document: {problem}"))
}

fn blob(corpus: &Path, digest: &str) -> Vec<u8> {
    std::fs::read(corpus.join("blobs").join(digest)).unwrap_or_else(|error| panic!("blob {digest}: {error}"))
}

fn member<'a>(value: &'a Json, key: &str) -> &'a Json {
    value
        .as_object()
        .and_then(|object| object.get(key))
        .unwrap_or_else(|| panic!("the corpus document lacks {key}"))
}

fn text<'a>(value: &'a Json, key: &str) -> &'a str {
    member(value, key).as_str().unwrap_or_else(|| panic!("{key} is not text"))
}

fn status_of(value: &Json) -> i32 {
    member(value, "returncode")
        .as_number()
        .and_then(|number| number.integer_text())
        .and_then(|digits| digits.parse().ok())
        .expect("returncode")
}

fn is_build_key_tape(tape: &Json) -> bool {
    member(tape, "argv")
        .as_array()
        .is_some_and(|argv| argv.len() == 2 && argv.iter().zip(BUILD_KEY_ARGV).all(|(part, want)| part.as_str() == Some(want)))
}

fn entry_kind(kind: &str) -> EntryKind {
    match kind {
        "file" => EntryKind::File,
        "dir" => EntryKind::Dir,
        "missing" => EntryKind::Missing,
        _ => EntryKind::Other,
    }
}
