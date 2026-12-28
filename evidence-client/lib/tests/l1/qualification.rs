//! L1: qualification.
//!
//! **Parity.** The frozen corpus (`tests/fixtures/qualification/`) replays
//! every recorded `local_evidence.{verify_cells, blocking_evidence,
//! _resolve, _observation_refusal}` and `observation_notes.{
//! merge_observations, retry_predecessor}` call through the public
//! resolver. R2 readers no longer scan annotated ancestors for notes, so the
//! harness emulates the Python's candidate set (the notes on every
//! environment ref for `base..head` plus the boundary, or the annotated
//! ancestors for an all-zero base) and hands those documents to
//! `qualification::decide`; the qualification decisions themselves are what
//! is compared. Report availability comes from the case's snapshot files and
//! recorded `report_probe` tape.
//!
//! **New behavior** (not parity) follows the replay: retries across
//! original collection groups, the plan policy the planner applied after
//! `verify_cells` (check covered by L1, dependent seams, companions), rule
//! 27's command proofs, and robustness of the plan fields qualification
//! validates.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;

use evidence_client::anchors::WORKFLOW_PATH;
use evidence_client::canonical::{Json, Object, canonical, load_strict, observation_identity};
use evidence_client::contracts::{
    ArtifactRef, CommandGroup, CommandObservation, CommandObservationBody, CommandRun, Companion,
    Invocation, Observation, ParsedCollection, ReportReference,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::qualification::{
    Availability, BlockingEvidence, BlockingKind, Candidate, CandidateDocument, CellState, CommandArtifacts,
    CommandCandidates, CommandPolicy, EvidenceReference, Plan, ProofFile, Retained, Source, VerificationRequest,
    VerificationResult, decide, decide_with, merge_observations, observation_refusal, resolve_command_proofs,
    retry_predecessor,
};
use evidence_client::{CellKey, EvidenceError, RepositoryContext, Scope};
use serde_json::Value;

use crate::common::{Commits, Corpus, FrozenRepository, ready};

const ZERO: &str = "0000000000000000000000000000000000000000";
const ENVIRONMENTS: [&str; 4] = ["ubuntu-latest", "windows-latest", "macos-latest", "wsl2-ubuntu"];

/// The frozen corpus, read under the policy it was recorded with.
fn corpus() -> Corpus {
    evidence_client::git_inputs::install_for_replay(crate::input_identity::POLICY_V1);
    Corpus::new(
        biscuit_test_harness::manifest_dir!()
            .parent()
            .expect("area directory")
            .join("tests/fixtures/qualification"),
    )
}

/// A serde value as the client's lossless JSON.
fn lossless(value: &Value) -> Json {
    load_strict(serde_json::to_string(value).expect("serializes").as_bytes(), usize::MAX).expect("loads")
}

fn tuple(value: &Value) -> &[Value] {
    value.get("$tuple").unwrap_or(value).as_array().expect("a tuple")
}

// ---------------------------------------------------------------------------
// The world one case saw: its repository and files
// ---------------------------------------------------------------------------

enum FileEntry {
    File(String),
    Directory,
}

struct World {
    repository: FrozenRepository,
    /// Absolute path to entry.
    files: BTreeMap<String, FileEntry>,
    /// `(absolute value, placeholder)`, longest value first.
    placeholders: Vec<(String, String)>,
    home: String,
    root: String,
}

/// `str(pathlib.PurePosixPath(text))`: repeated slashes collapse, `.`
/// components and a trailing slash go.
fn python_path(text: &str) -> String {
    let absolute = text.starts_with('/');
    let parts: Vec<&str> = text.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    let joined = parts.join("/");
    match (absolute, joined.is_empty()) {
        (true, _) => format!("/{joined}"),
        (false, true) => ".".to_owned(),
        (false, false) => joined,
    }
}

/// `a/b/../c` as the file system resolves it (the corpus has no symlinks).
fn lexical(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    format!("/{}", parts.join("/"))
}

impl World {
    fn new(corpus: &mut Corpus, case: &Value) -> Self {
        let repository = corpus.repository(case);
        let mut placeholders: Vec<(String, String)> = case["placeholders"]
            .as_object()
            .expect("placeholders")
            .iter()
            .filter(|(_, value)| value.as_str().is_some_and(|value| value.starts_with('/')))
            .map(|(name, value)| (value.as_str().expect("path").to_owned(), name.clone()))
            .collect();
        placeholders.sort_by_key(|(value, _)| std::cmp::Reverse(value.len()));
        let place = |name: &str| {
            case["placeholders"][name].as_str().map(str::to_owned).unwrap_or_default()
        };
        let mut files = BTreeMap::new();
        if let Some(file) = case["filesystem"]["file"].as_str() {
            let snapshot = crate::common::json(&corpus.root.join(file));
            for (path, entry) in snapshot["files"].as_object().expect("files") {
                let absolute = Self::expand(&placeholders, path);
                let entry = if entry.get("directory").is_some() {
                    FileEntry::Directory
                } else {
                    FileEntry::File(entry["sha256"].as_str().expect("sha256").to_owned())
                };
                files.insert(absolute, entry);
            }
        }
        Self {
            repository,
            files,
            home: place("<home>"),
            root: place("<root>"),
            placeholders,
        }
    }

    fn expand(placeholders: &[(String, String)], path: &str) -> String {
        for (value, name) in placeholders {
            if let Some(rest) = path.strip_prefix(name.as_str()) {
                return format!("{value}{rest}");
            }
        }
        path.to_owned()
    }

    /// Absolute values back to placeholders, as the case files spell them.
    fn unplace(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (value, name) in &self.placeholders {
            text = text.replace(value.as_str(), name);
        }
        text
    }

    fn expand_user(&self, path: &str) -> String {
        if path == "~" {
            return self.home.clone();
        }
        match path.strip_prefix("~/") {
            Some(rest) => format!("{}/{rest}", self.home),
            None => path.to_owned(),
        }
    }

    fn head_tree(&self) -> Option<ObjectId> {
        let head = self.repository.resolve("HEAD")?;
        ready(evidence_client::GitObjects::commit_tree(&self.repository, &head)).expect("reads")
    }

    fn worktree(&self, absolute: &str) -> Option<(bool, ObjectId)> {
        let relative = if absolute == self.root {
            ""
        } else {
            absolute.strip_prefix(&format!("{}/", self.root))?
        };
        self.repository.tree_path(&self.head_tree()?, relative)
    }

    fn is_dir(&self, absolute: &str) -> bool {
        let absolute = lexical(absolute);
        let inside = format!("{absolute}/");
        matches!(self.files.get(&absolute), Some(FileEntry::Directory))
            || self.files.keys().any(|path| path.starts_with(&inside))
            || self.worktree(&absolute).is_some_and(|(directory, _)| directory)
    }

    fn read(&self, corpus: &Corpus, absolute: &str) -> Option<Vec<u8>> {
        let absolute = lexical(absolute);
        match self.files.get(&absolute) {
            Some(FileEntry::File(sha256)) => return Some(corpus.blob(sha256)),
            Some(FileEntry::Directory) => return None,
            None => {}
        }
        let (directory, blob) = self.worktree(&absolute)?;
        if directory {
            return None;
        }
        ready(evidence_client::GitObjects::blob(&self.repository, &blob)).expect("reads")
    }

    /// A file named with placeholders, as an argument names it.
    fn read_placeholder(&self, corpus: &Corpus, path: &str) -> Option<Vec<u8>> {
        self.read(corpus, &Self::expand(&self.placeholders, path))
    }

    /// `candidate_commits`, newest first, from the boundary to `head`.
    fn candidate_commits(&self, boundary: &ObjectId, head: &ObjectId) -> Vec<ObjectId> {
        if boundary.0 == ZERO {
            return self.annotated_ancestors(head);
        }
        let upstream: BTreeSet<ObjectId> = self.repository.walk(boundary).into_iter().collect();
        let mut commits: Vec<ObjectId> =
            self.repository.walk(head).into_iter().filter(|commit| !upstream.contains(commit)).collect();
        if !commits.contains(head) {
            commits.insert(0, head.clone());
        }
        if !commits.contains(boundary) {
            commits.push(boundary.clone());
        }
        commits
    }

    fn annotated_ancestors(&self, head: &ObjectId) -> Vec<ObjectId> {
        let mut noted = BTreeSet::new();
        for environment in ENVIRONMENTS {
            if let Some(notes) = self.repository.notes(&format!("refs/notes/ci-local/{environment}")) {
                noted.extend(notes.into_keys());
            }
        }
        let mut commits: Vec<ObjectId> = noted
            .into_iter()
            .map(ObjectId)
            .filter(|commit| {
                commit == head
                    || ready(evidence_client::GitObjects::is_ancestor(&self.repository, commit, head))
                        .expect("walks")
                        == Some(true)
            })
            .take(500)
            .collect();
        if commits.is_empty() {
            return vec![head.clone()];
        }
        if !commits.contains(head) {
            commits.insert(0, head.clone());
        }
        commits
    }

    fn merge_base(&self, base: &ObjectId, head: &ObjectId) -> Option<ObjectId> {
        self.repository.parents(base)?;
        let upstream: BTreeSet<ObjectId> = self.repository.walk(base).into_iter().collect();
        let common: Vec<ObjectId> =
            self.repository.walk(head).into_iter().filter(|commit| upstream.contains(commit)).collect();
        common.first().cloned()
    }

    /// The Python's candidate set: every note on every environment ref for
    /// `commits`, environment-major, ranked by position.
    fn note_candidates(&self, commits: &[ObjectId]) -> Vec<Candidate> {
        let mut candidates = Vec::new();
        for environment in ENVIRONMENTS {
            let Some(notes) = self.repository.notes(&format!("refs/notes/ci-local/{environment}")) else {
                continue;
            };
            for (rank, commit) in commits.iter().enumerate() {
                let Some(blob) = notes.get(&commit.0) else {
                    continue;
                };
                let bytes = ready(evidence_client::GitObjects::blob(&self.repository, blob))
                    .expect("reads")
                    .expect("note blob");
                let text = String::from_utf8(bytes).expect("UTF-8 note").trim().to_owned();
                if text.is_empty() {
                    continue;
                }
                candidates.push(Candidate {
                    environment: environment.to_owned(),
                    commit: commit.clone(),
                    rank,
                    source: Source::Note,
                    document: CandidateDocument::Text(text),
                    found_for: Vec::new(),
                    proofs: BTreeMap::new(),
                });
            }
        }
        candidates
    }
}

/// Note-era availability: a `host-dir` report is checked byte for byte when
/// its directory is on this host and accepted otherwise; an `artifact`
/// report is the recorded probe's answer; a rig or seed proof is rechecked
/// from its report directory.
struct NoteAvailability<'a> {
    world: &'a World,
    corpus: &'a Corpus,
    /// `(observation, path, sha256)` to the recorded answer; `None` when the
    /// probe was defaulted.
    probe: Option<BTreeMap<(String, String, String), bool>>,
    unrecorded: Mutex<Vec<String>>,
}

impl NoteAvailability<'_> {
    fn host_directory(&self, observation: &Observation) -> Option<String> {
        let host = observation.producer().get("host")?.as_object()?;
        let directory = host.get("report_dir")?.as_str()?;
        Some(python_path(&self.world.expand_user(directory)))
    }

    fn file(&self, directory: &str, name: &str) -> Retained {
        let path = if name.starts_with('/') { name.to_owned() } else { format!("{directory}/{name}") };
        match self.world.read(self.corpus, &path) {
            Some(bytes) => Retained::Bytes(bytes),
            None => Retained::Unretained { holder: directory.to_owned() },
        }
    }
}

impl Availability for NoteAvailability<'_> {
    fn report(&self, observation: &Observation, report: &ReportReference) -> Retained {
        if report.store == "artifact" {
            let Some(probe) = &self.probe else {
                return Retained::Unretrievable;
            };
            let key = (observation.id().to_owned(), report.path.clone(), report.sha256.clone());
            return match probe.get(&key) {
                Some(true) => Retained::Verified,
                Some(false) => Retained::Unretrievable,
                None => {
                    self.unrecorded.lock().expect("lock").push(format!("{key:?}"));
                    Retained::Unretrievable
                }
            };
        }
        let Some(directory) = self.host_directory(observation) else {
            return Retained::Unretained { holder: "the report directory".to_owned() };
        };
        if !self.world.is_dir(&directory) {
            return Retained::Unchecked;
        }
        self.file(&directory, &report.path)
    }

    fn proof(&self, observation: &Observation, file: ProofFile) -> Retained {
        if !matches!(observation.producer_kind(), "rig" | "seed") {
            return Retained::Unchecked;
        }
        let Some(directory) = self.host_directory(observation).filter(|directory| directory != ".") else {
            return Retained::Unchecked;
        };
        if !self.world.is_dir(&directory) {
            return Retained::Unchecked;
        }
        self.file(&directory, &file.name(observation.package(), observation.gate()))
    }
}

fn probe_tape(corpus: &Corpus, argument: Option<&Value>) -> Option<BTreeMap<(String, String, String), bool>> {
    let argument = argument.filter(|argument| !argument.is_null())?;
    let mut tape = BTreeMap::new();
    for call in argument["tape"].as_array().expect("tape") {
        let arguments = call["args"].as_array().expect("args");
        let report = corpus.value(&arguments[0]);
        let observation = corpus.value(&arguments[1]);
        tape.insert(
            (
                observation["observation_id"].as_str().expect("id").to_owned(),
                report["path"].as_str().expect("path").to_owned(),
                report["sha256"].as_str().expect("sha256").to_owned(),
            ),
            call["result"].as_bool().expect("a boolean answer"),
        );
    }
    Some(tape)
}

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

/// `(accepted entries, rejections, blocked)` as canonical strings, with
/// placeholders restored, or the Rust error.
type Outcome = Result<(Vec<String>, Vec<String>, BTreeMap<String, String>), String>;

fn outcome(world: &World, result: Result<VerificationResult, EvidenceError>) -> Outcome {
    let result = result.map_err(|error| error.to_string())?;
    let accepted = result
        .accepted_evidence
        .iter()
        .map(|accepted| world.unplace(&canonical(&Json::Object(accepted.entry.clone()))))
        .collect();
    let rejections = result.rejections.iter().map(|rejection| world.unplace(rejection)).collect();
    let blocked = result
        .blocked
        .iter()
        .map(|(cell, why)| (format!("{}/{}/{}", cell.package, cell.environment, cell.gate), why.clone()))
        .collect();
    Ok((accepted, rejections, blocked))
}

fn expected_accepted(corpus: &Corpus, value: &Value) -> Vec<String> {
    corpus.value(value).as_array().expect("accepted").iter().map(|entry| canonical(&lossless(entry))).collect()
}

fn expected_strings(value: &Value) -> Vec<String> {
    value.as_array().expect("strings").iter().map(|item| item.as_str().expect("string").to_owned()).collect()
}

fn expected_blocked(value: &Value) -> BTreeMap<String, String> {
    let Some(pairs) = value.get("$map").and_then(Value::as_array) else {
        return BTreeMap::new();
    };
    pairs
        .iter()
        .map(|pair| {
            let key: Vec<String> = tuple(&pair[0]).iter().map(|part| part.as_str().expect("part").to_owned()).collect();
            (key.join("/"), pair[1].as_str().expect("why").to_owned())
        })
        .collect()
}

/// Python's JSON decoder words its errors differently; the frozen contract
/// is the code and the document named, not the decoder's sentence.
fn same_rejection(ours: &str, theirs: &str) -> bool {
    const MALFORMED: &str = " is not valid JSON (";
    match (ours.find(MALFORMED), theirs.find(MALFORMED)) {
        (Some(left), Some(right)) => ours[..left] == theirs[..right],
        _ => ours == theirs,
    }
}

fn same_rejections(ours: &[String], theirs: &[String]) -> bool {
    ours.len() == theirs.len() && ours.iter().zip(theirs).all(|(ours, theirs)| same_rejection(ours, theirs))
}

/// Replays one `verify_cells`, `_resolve`, or `blocking_evidence` case.
/// `Err` describes a difference.
fn replay_resolution(corpus: &mut Corpus, case: &Value) -> Result<(), String> {
    let entry_point = case["entry_point"].as_str().expect("entry point");
    let arguments = &case["arguments"];
    let world = World::new(corpus, case);
    let plan_result = match entry_point {
        "local_evidence.verify_cells" => {
            let path = arguments["plan_path"].as_str().expect("plan path");
            match world.read_placeholder(corpus, path) {
                Some(bytes) => Plan::from_bytes(&crate::common::plan_sample_bytes(&bytes), path).map_err(|error| error.to_string()),
                None => Err("the plan file is absent".to_owned()),
            }
        }
        _ => Plan::from_value(&lossless(&crate::common::plan_sample(corpus.value(&arguments["plan"]))), "plan").map_err(|error| error.to_string()),
    };
    let raised = case.get("raised");
    let expected = case.get("result").map(|result| corpus.value(result));
    let expected_parts = match entry_point {
        "local_evidence.blocking_evidence" => None,
        _ => expected.as_ref().map(|value| tuple(value).to_vec()),
    };
    let plan = match plan_result {
        Ok(plan) => plan,
        Err(error) => {
            let python = expected_parts
                .as_ref()
                .and_then(|parts| parts.get(1))
                .and_then(|rejections| rejections.as_array()?.first()?.as_str().map(str::to_owned))
                .unwrap_or_default();
            return if python.starts_with("malformed-receipt: the resolved plan is") {
                Ok(())
            } else {
                Err(format!("the plan was refused ({error}); Python read it"))
            };
        }
    };
    let head_spelling = arguments["head"].as_str().expect("head");
    let base_spelling = arguments.get("base").and_then(Value::as_str).unwrap_or(ZERO);
    let head = world.repository.resolve(head_spelling).filter(|head| world.repository.parents(head).is_some());
    let boundary = match (&head, base_spelling == ZERO) {
        (Some(_), true) => Some(ObjectId(ZERO.to_owned())),
        (Some(head), false) => world.repository.resolve(base_spelling).and_then(|base| world.merge_base(&base, head)),
        (None, _) => None,
    };
    let (Some(head), Some(boundary)) = (head, boundary) else {
        let unresolved = match entry_point {
            "local_evidence.blocking_evidence" => raised.is_some_and(|raised| {
                raised["message"].as_str().is_some_and(|message| message.contains("does not resolve here"))
            }),
            _ => expected_parts.as_ref().and_then(|parts| parts.get(1)).is_some_and(|rejections| {
                rejections[0] == "missing-receipt: the base/head pair does not resolve in this repository"
            }),
        };
        return if unresolved { Ok(()) } else { Err("the head or base does not resolve here".to_owned()) };
    };
    let commits = world.candidate_commits(&boundary, &head);
    let candidates = world.note_candidates(&commits);
    let availability = NoteAvailability {
        world: &world,
        corpus,
        probe: probe_tape(corpus, arguments.get("report_probe")),
        unrecorded: Mutex::new(Vec::new()),
    };
    let request = VerificationRequest::every_cell(context(), Scope::Main, head, plan).map_err(|error| error.to_string())?;
    let ours = outcome(&world, ready(decide(&request, &candidates, &world.repository, &availability)));
    let unrecorded = availability.unrecorded.lock().expect("lock").clone();
    if !unrecorded.is_empty() {
        return Err(format!("asked the probe about unrecorded references {unrecorded:?}"));
    }
    if let Some(raised) = raised {
        return Err(format!("Python raised {raised}; Rust answered {ours:?}"));
    }
    let parts = expected_parts.unwrap_or_default();
    let (accepted, rejections, blocked) = ours.map_err(|error| format!("Rust failed: {error}"))?;
    let differ = |what: &str, ours: &dyn std::fmt::Debug, theirs: &dyn std::fmt::Debug| {
        Err(format!("{what} differ:\n  rust:   {ours:?}\n  python: {theirs:?}"))
    };
    match entry_point {
        "local_evidence.blocking_evidence" => {
            let theirs = expected_blocked(expected.as_ref().expect("result"));
            if blocked != theirs {
                return differ("blocked cells", &blocked, &theirs);
            }
        }
        _ => {
            let theirs_accepted = expected_accepted(corpus, &parts[0]);
            if accepted != theirs_accepted {
                return differ("accepted cells", &accepted, &theirs_accepted);
            }
            let theirs_rejections = expected_strings(&parts[1]);
            if !same_rejections(&rejections, &theirs_rejections) {
                return differ("rejections", &rejections, &theirs_rejections);
            }
            if let Some(theirs_blocked) = parts.get(2) {
                let theirs_blocked = expected_blocked(theirs_blocked);
                if blocked != theirs_blocked {
                    return differ("blocked cells", &blocked, &theirs_blocked);
                }
            }
        }
    }
    Ok(())
}

/// Cases that cannot be replayed, by exact ID, with why. A chunk fails if a
/// listed case starts matching or an unlisted one stops.
const EXCLUDED: &[(&str, &str)] = &[];

const CHUNK: usize = 40;

fn replay_chunk(entry_point: &str, chunk: usize) {
    let mut corpus = corpus();
    let files = corpus.case_files(entry_point);
    let excluded: BTreeMap<&str, &str> = EXCLUDED.iter().copied().collect();
    let mut differences = Vec::new();
    for file in files.iter().skip(chunk * CHUNK).take(CHUNK) {
        let case = crate::common::json(&corpus.root.join(file));
        let id = case["id"].as_str().expect("id").to_owned();
        let replayed = replay_resolution(&mut corpus, &case);
        match (replayed, excluded.contains_key(id.as_str())) {
            (Ok(()), true) => differences.push(format!("{id}: now replays; remove it from EXCLUDED")),
            (Err(difference), false) => differences.push(format!("{id}: {difference}")),
            _ => {}
        }
    }
    assert!(differences.is_empty(), "{} case(s) differ:\n{}", differences.len(), differences.join("\n\n"));
}

macro_rules! chunks {
    ($entry_point:literal, $count:literal: $($name:ident = $chunk:literal),+ $(,)?) => {
        $(
            #[test]
            fn $name() {
                replay_chunk($entry_point, $chunk);
            }
        )+
        const _: () = assert!([$($chunk),+].len() == $count);
    };
}

chunks!("local_evidence.verify_cells", 10:
    verify_cells_replay_00 = 0, verify_cells_replay_01 = 1, verify_cells_replay_02 = 2,
    verify_cells_replay_03 = 3, verify_cells_replay_04 = 4, verify_cells_replay_05 = 5,
    verify_cells_replay_06 = 6, verify_cells_replay_07 = 7, verify_cells_replay_08 = 8,
    verify_cells_replay_09 = 9,
);
chunks!("local_evidence.blocking_evidence", 1: blocking_evidence_replay = 0);
chunks!("local_evidence._resolve", 1: resolve_replay = 0);

#[test]
fn every_replayed_entry_point_is_covered_by_its_chunks() {
    let corpus = corpus();
    for (entry_point, expected, chunks) in [
        ("local_evidence.verify_cells", 374, 10),
        ("local_evidence.blocking_evidence", 5, 1),
        ("local_evidence._resolve", 1, 1),
        ("local_evidence._observation_refusal", 4, 1),
        ("observation_notes.merge_observations", 115, 1),
        ("observation_notes.retry_predecessor", 4, 1),
    ] {
        let count = corpus.case_files(entry_point).len();
        assert_eq!(count, expected, "{entry_point} case count");
        // A one-chunk entry point replays every case in its single test.
        assert!(chunks == 1 || count <= chunks * CHUNK, "{entry_point} needs more chunks");
    }
    let ids: BTreeSet<String> = ["local_evidence.verify_cells", "local_evidence.blocking_evidence", "local_evidence._resolve"]
        .iter()
        .flat_map(|entry_point| corpus.cases(entry_point))
        .map(|case| case["id"].as_str().expect("id").to_owned())
        .collect();
    for (id, reason) in EXCLUDED {
        assert!(ids.contains(*id), "excluded case {id} ({reason}) is not in the corpus");
    }
}

#[test]
fn observation_refusal_replays() {
    let corpus = corpus();
    let cases = corpus.cases("local_evidence._observation_refusal");
    for case in &cases {
        let arguments = &case["arguments"];
        let plan = Plan::from_value(&lossless(&crate::common::plan_sample(corpus.value(&arguments["plan"]))), "plan").expect("plan");
        let key: Vec<&str> = tuple(&arguments["key"]).iter().map(|part| part.as_str().expect("part")).collect();
        let key = CellKey { package: key[0].into(), environment: key[1].into(), gate: key[2].into() };
        let (observation, (ours_id, recorded_id)) =
            observation_of(&corpus.value(&arguments["observation"]), &key.environment);
        let label = arguments["label"].as_str().expect("label");
        let ours = observation_refusal(&observation, &key, &plan, label).map(|why| why.replace(&ours_id, &recorded_id));
        assert_eq!(ours.as_deref(), case["result"].as_str(), "{}", case["id"]);
    }
}

/// A validated observation from its dictionary, through a one-member
/// collection (the public route to an `Observation`). The recorded calls
/// passed hand-built dictionaries whose IDs are not their content's
/// identity, so the observation is re-identified; the returned pair maps
/// the new ID prefix back to the recorded one.
fn observation_of(value: &Value, environment: &str) -> (Observation, (String, String)) {
    let recorded = lossless(value).as_object().expect("an observation").clone();
    let body = recorded.without("observation_id");
    let id = observation_identity(&body);
    let mut identified = Object::new();
    identified.insert("observation_id", Json::string(&id));
    for (key, value) in body.iter() {
        identified.insert(&key.to_string_lossy(), value.clone());
    }
    let mut collection = Object::new();
    collection
        .insert("schema_version", Json::uint(3))
        .insert("environment", Json::string(environment))
        .insert("head", Json::string(&"a".repeat(40)))
        .insert("tree", Json::string(&"b".repeat(40)))
        .insert("observations", Json::Array(vec![Json::Object(identified)]));
    let parsed = ParsedCollection::from_value(Json::Object(collection)).expect("a valid observation");
    let original = value["observation_id"].as_str().expect("an ID");
    (parsed.observations()[0].clone(), (id[..12].to_owned(), original[..12].to_owned()))
}

#[test]
fn merge_observations_replays() {
    let corpus = corpus();
    let cases = corpus.cases("observation_notes.merge_observations");
    let objects = |value: &Value| -> Vec<Object> {
        corpus.value(value).as_array().expect("list").iter().map(|item| lossless(item).as_object().expect("object").clone()).collect()
    };
    for case in &cases {
        let arguments = &case["arguments"];
        let ours = merge_observations(&objects(&arguments["existing"]), &objects(&arguments["new"]));
        match (ours, case.get("raised")) {
            (Err(message), Some(raised)) => assert_eq!(Some(message.as_str()), raised["message"].as_str(), "{}", case["id"]),
            (Ok(merged), None) => {
                let ours: Vec<String> = merged.into_iter().map(|object| canonical(&Json::Object(object))).collect();
                let theirs: Vec<String> = objects(&case["result"]).into_iter().map(|object| canonical(&Json::Object(object))).collect();
                assert_eq!(ours, theirs, "{}", case["id"]);
            }
            (ours, raised) => panic!("{}: rust {ours:?}, python raised {raised:?}", case["id"]),
        }
    }
}

#[test]
fn retry_predecessor_replays() {
    let mut corpus = corpus();
    for case in corpus.cases("observation_notes.retry_predecessor") {
        let arguments = &case["arguments"];
        let world = World::new(&mut corpus, &case);
        let environment = arguments["environment"].as_str().expect("environment");
        let commit = world.repository.resolve(arguments["commit"].as_str().expect("commit")).expect("commit");
        let note = world
            .repository
            .notes(&format!("refs/notes/ci-local/{environment}"))
            .and_then(|notes| notes.get(&commit.0).cloned());
        let ours = note.and_then(|blob| {
            let bytes = ready(evidence_client::GitObjects::blob(&world.repository, &blob)).expect("reads").expect("blob");
            let parsed = evidence_client::contracts::parse_collection(&bytes, 1 << 20).expect("a version-3 collection");
            retry_predecessor(parsed.observations(), arguments["package"].as_str().expect("package"), arguments["gate"].as_str().expect("gate"))
        });
        assert_eq!(ours.as_deref(), case["result"].as_str(), "{}", case["id"]);
    }
}

// ---------------------------------------------------------------------------
// New behavior (not parity)
// ---------------------------------------------------------------------------

/// A recorded `verify_cells` case as a starting point: its repository, its
/// candidates, and its plan as an editable value.
struct Scenario {
    corpus: Corpus,
    case: Value,
    world: World,
    head: ObjectId,
    plan: Value,
    candidates: Vec<Candidate>,
}

impl Scenario {
    fn of(id: &str) -> Self {
        let mut corpus = corpus();
        let file = corpus
            .case_files("local_evidence.verify_cells")
            .into_iter()
            .find(|file| file.ends_with(&format!("/{id}.json")))
            .unwrap_or_else(|| panic!("no case {id}"));
        let case = crate::common::json(&corpus.root.join(file));
        let world = World::new(&mut corpus, &case);
        let arguments = &case["arguments"];
        let head = world.repository.resolve(arguments["head"].as_str().expect("head")).expect("head");
        let base = world.repository.resolve(arguments["base"].as_str().expect("base")).expect("base");
        let boundary = world.merge_base(&base, &head).expect("a merge base");
        let candidates = world.note_candidates(&world.candidate_commits(&boundary, &head));
        let bytes = world.read_placeholder(&corpus, arguments["plan_path"].as_str().expect("plan")).expect("the plan");
        let plan = serde_json::from_slice(&bytes).expect("plan JSON");
        Self { corpus, case, world, head, plan, candidates }
    }

    fn decide(&self, plan: &Value, candidates: &[Candidate]) -> VerificationResult {
        let plan = Plan::from_value(&lossless(&crate::common::plan_sample(plan.clone())), "plan").expect("a valid plan");
        let request = VerificationRequest::every_cell(context(), Scope::Main, self.head.clone(), plan).expect("request");
        let availability = NoteAvailability {
            world: &self.world,
            corpus: &self.corpus,
            probe: probe_tape(&self.corpus, self.case["arguments"].get("report_probe")),
            unrecorded: Mutex::new(Vec::new()),
        };
        ready(decide(&request, candidates, &self.world.repository, &availability)).expect("decides")
    }
}

fn key(package: &str, environment: &str, gate: &str) -> CellKey {
    CellKey { package: package.into(), environment: environment.into(), gate: gate.into() }
}

fn decision<'a>(result: &'a VerificationResult, cell: &CellKey) -> &'a evidence_client::CellDecision {
    result.decisions.iter().find(|decision| &decision.cell == cell).unwrap_or_else(|| panic!("no decision for {cell:?}"))
}

fn codes(decision: &evidence_client::CellDecision) -> Vec<&str> {
    decision.reasons.iter().map(|reason| reason.split(':').next().unwrap_or_default()).collect()
}

/// A plan cell copied from `from` with `edit` applied.
fn add_cell(plan: &mut Value, from: usize, edit: impl FnOnce(&mut Value)) {
    let mut cell = plan["cells"][from].clone();
    edit(&mut cell);
    plan["cells"].as_array_mut().expect("cells").push(cell);
}

const AGREEING: &str = "DuplicateEvidenceTests.test_agreeing_duplicates_are_accepted_once-000";
const RETRY_PASSES: &str = "ObservationCollectionTests.test_a_retry_that_passes_supersedes_the_failure_it_names-000";

fn l1_index(plan: &Value, package: &str, environment: &str) -> usize {
    plan["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .position(|cell| cell["package"] == package && cell["environment"] == environment && cell["gate"] == "L1")
        .expect("the L1 cell")
}

#[test]
fn new_decisions_are_one_per_requested_cell_in_request_order() {
    let scenario = Scenario::of(AGREEING);
    let result = scenario.decide(&scenario.plan, &scenario.candidates);
    let planned: Vec<String> = scenario.plan["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .map(|cell| format!("{}/{}/{}", cell["package"], cell["environment"], cell["gate"]))
        .collect();
    let decided: Vec<String> = result
        .decisions
        .iter()
        .map(|decision| format!("{:?}/{:?}/{:?}", decision.cell.package, decision.cell.environment, decision.cell.gate))
        .collect();
    assert_eq!(decided, planned);
    let accepted = decision(&result, &key("alpha", "macos-latest", "L1"));
    assert_eq!(accepted.state, CellState::Accepted);
    assert!(accepted.evidence.is_some());
    assert!(!accepted.candidates.is_empty(), "an accepted cell names what it considered");
    assert_eq!(result.policy_digest, evidence_client::git_inputs::policy_digest());
}

#[test]
fn new_a_check_is_accepted_only_through_its_passing_l1() {
    let scenario = Scenario::of(AGREEING);
    let mut plan = scenario.plan.clone();
    let l1 = l1_index(&plan, "alpha", "macos-latest");
    add_cell(&mut plan, l1, |cell| {
        cell["gate"] = "check".into();
        cell["reusable"] = true.into();
    });
    add_cell(&mut plan, l1, |cell| {
        cell["gate"] = "check".into();
        cell["environment"] = "wsl2-ubuntu".into();
        cell["reusable"] = true.into();
    });
    let result = scenario.decide(&plan, &scenario.candidates);

    let check = decision(&result, &key("alpha", "macos-latest", "check"));
    assert_eq!(check.state, CellState::Accepted, "{check:?}");
    let evidence = check.evidence.as_ref().expect("the check-evidence entry");
    assert_eq!(evidence.get("covered_by").and_then(Json::as_str), Some("L1"));
    assert_eq!(evidence.get("gate").and_then(Json::as_str), Some("check"));

    let uncovered = decision(&result, &key("alpha", "wsl2-ubuntu", "check"));
    assert_eq!(uncovered.state, CellState::Missing);
    assert_eq!(codes(uncovered), ["check-not-covered"]);
}

#[test]
fn new_a_check_compiling_dependents_is_never_reused() {
    let scenario = Scenario::of(AGREEING);
    let mut plan = scenario.plan.clone();
    let l1 = l1_index(&plan, "alpha", "macos-latest");
    add_cell(&mut plan, l1, |cell| {
        cell["gate"] = "check".into();
        cell["reusable"] = false.into();
        cell["dependents"] = serde_json::json!(["beta"]);
    });
    let result = scenario.decide(&plan, &scenario.candidates);
    assert_eq!(decision(&result, &key("alpha", "macos-latest", "L1")).state, CellState::Accepted);
    let check = decision(&result, &key("alpha", "macos-latest", "check"));
    assert_eq!(check.state, CellState::Missing);
    assert_eq!(codes(check), ["not-reusable"]);
    assert!(check.evidence.is_none());
}

#[test]
fn new_a_cell_running_companion_suites_is_never_reused() {
    let scenario = Scenario::of(AGREEING);
    let mut plan = scenario.plan.clone();
    let l1 = l1_index(&plan, "alpha", "macos-latest");
    plan["cells"][l1]["companions"] = serde_json::json!([{"name": "alpha-browser"}]);
    plan["cells"][l1]["reusable"] = false.into();
    let result = scenario.decide(&plan, &scenario.candidates);
    let cell = decision(&result, &key("alpha", "macos-latest", "L1"));
    assert_eq!(cell.state, CellState::Missing);
    assert!(codes(cell).contains(&"not-reusable"), "{cell:?}");
    assert!(cell.evidence.is_none(), "passing evidence never covers a companion run");
    // The resolver's view is unchanged; only the decision refuses it.
    assert_eq!(result.accepted_evidence.len(), 1);
}

/// `collection` with one more observation, `template` changed by `edit` and
/// re-identified.
fn variant(template: &Value, edit: impl FnOnce(&mut Value)) -> Value {
    let mut observation = template.clone();
    edit(&mut observation);
    let object = lossless(&observation).as_object().expect("an observation").without("observation_id");
    observation["observation_id"] = observation_identity(&object).into();
    observation
}

#[test]
fn new_a_retry_supersedes_only_within_its_own_collection_group() {
    let scenario = Scenario::of(RETRY_PASSES);
    let accepted = scenario.decide(&scenario.plan, &scenario.candidates);
    let cell = key("alpha", "macos-latest", "L1");
    assert_eq!(decision(&accepted, &cell).state, CellState::Accepted, "control: the retry chain is one document");

    let original = scenario.candidates.iter().find(|candidate| candidate.environment == "macos-latest").expect("note");
    let CandidateDocument::Text(text) = &original.document else { panic!("a note") };
    let collection: Value = serde_json::from_str(text).expect("collection");
    let failure = collection["observations"]
        .as_array()
        .expect("observations")
        .iter()
        .find(|observation| observation["cell"]["outcome"] == "fail")
        .expect("the failure")
        .clone();
    // Another group on the same commit holds a failure of its own run. The
    // retry in the original group names only its own predecessor, so it
    // orders nothing in the other group.
    let other_failure = variant(&failure, |observation| {
        observation["producer"]["run_id"] = "another-run".into();
    });
    let mut other = collection.clone();
    other["observations"] = Value::Array(vec![other_failure]);
    let mut candidates = scenario.candidates.clone();
    candidates.push(Candidate {
        document: CandidateDocument::Value(lossless(&other)),
        ..original.clone()
    });
    let result = scenario.decide(&scenario.plan, &candidates);
    let decided = decision(&result, &cell);
    assert_eq!(decided.state, CellState::Rejected, "{decided:?}");
    assert!(codes(decided).contains(&"conflicting-evidence"), "{decided:?}");
}

/// How [`hosted_attempts`] decides `alpha/macos-latest/L1` from a failure
/// and a pass in separate collections of one commit, each produced by
/// `(kind, run ID, attempt)`.
fn hosted_attempts(failure: (&str, &str, u64), pass: (&str, &str, u64)) -> evidence_client::CellDecision {
    hosted_attempts_in(true, failure, pass)
}

/// [`hosted_attempts`], each attempt a record group when `recorded`, or a
/// note otherwise.
fn hosted_attempts_in(recorded: bool, failure: (&str, &str, u64), pass: (&str, &str, u64)) -> evidence_client::CellDecision {
    let scenario = Scenario::of(RETRY_PASSES);
    let original = scenario.candidates.iter().find(|candidate| candidate.environment == "macos-latest").expect("note");
    let CandidateDocument::Text(text) = &original.document else { panic!("a note") };
    let collection: Value = serde_json::from_str(text).expect("collection");
    let observations = collection["observations"].as_array().expect("observations");
    let of = |outcome: &str| observations.iter().find(|observation| observation["cell"]["outcome"] == outcome).expect("an observation").clone();
    let produced = |template: Value, (kind, run, attempt): (&str, &str, u64)| {
        variant(&template, |observation| {
            observation.as_object_mut().expect("observation").remove("retry_of");
            let host = observation["producer"]["host"].clone();
            observation["producer"] = serde_json::json!({
                "kind": kind, "workflow": evidence_client::hosted::WORKFLOW_PATH, "run_id": run, "attempt": attempt, "host": host,
            });
            // A hosted pass must cite its proof; this availability leaves
            // the cited bytes unchecked. A hook proves through its reports.
            if kind != "hook" {
                let digest = "a".repeat(64);
                observation["proof"] = serde_json::json!({
                    "nextest_version": "0.9.100", "target": "aarch64-apple-darwin",
                    "expected_listing_digest": digest, "completion_record_digest": digest,
                });
            }
        })
    };
    // Each attempt is its own record group, as hosted ingestion stores
    // them: no retry link joins them.
    let mut candidates: Vec<Candidate> = scenario.candidates.iter().filter(|candidate| candidate.environment != "macos-latest").cloned().collect();
    for observation in [produced(of("fail"), failure), produced(of("pass"), pass)] {
        let mut document = collection.clone();
        document["observations"] = Value::Array(vec![observation]);
        let index_key = format!("rb/cells/{}", candidates.len());
        candidates.push(Candidate {
            document: CandidateDocument::Value(lossless(&document)),
            source: if recorded { Source::Record { index_key, revision: "1".to_owned() } } else { Source::Note },
            ..original.clone()
        });
    }
    let result = scenario.decide(&scenario.plan, &candidates);
    decision(&result, &key("alpha", "macos-latest", "L1")).clone()
}

#[test]
fn new_a_later_hosted_attempt_of_the_same_run_supersedes_the_earlier_one() {
    let passed = hosted_attempts(("hosted", "900", 1), ("hosted", "900", 2));
    assert_eq!(passed.state, CellState::Accepted, "attempt 2's pass supersedes attempt 1's failure: {passed:?}");
    assert!(!codes(&passed).contains(&"conflicting-evidence"), "{passed:?}");

    let failed = hosted_attempts(("hosted", "900", 2), ("hosted", "900", 1));
    assert_eq!(failed.state, CellState::Rejected, "{failed:?}");
    assert!(codes(&failed).contains(&"failed-cell"), "attempt 2's failure supersedes attempt 1's pass: {failed:?}");
    assert!(!codes(&failed).contains(&"conflicting-evidence"), "{failed:?}");
}

#[test]
fn new_hosted_attempts_stay_unordered_across_runs_equal_attempts_and_other_producers() {
    for (failure, pass, why) in [
        (("hosted", "900", 1), ("hosted", "901", 2), "different runs of one commit"),
        (("hosted", "900", 2), ("hosted", "900", 2), "equal attempt numbers"),
        (("hook", "900", 1), ("hook", "900", 2), "a producer that is not a hosted run"),
        (("hosted", "900", 1), ("hook", "900", 2), "one side not a hosted run"),
    ] {
        let decided = hosted_attempts(failure, pass);
        assert_eq!(decided.state, CellState::Rejected, "{why}: {decided:?}");
        assert!(codes(&decided).contains(&"conflicting-evidence"), "{why}: {decided:?}");
    }
    // Notes keep the note era's order: its merge linked a re-run attempt by
    // `retry_of`, and one published before its predecessor stayed unordered.
    let noted = hosted_attempts_in(false, ("hosted", "900", 1), ("hosted", "900", 2));
    assert!(codes(&noted).contains(&"conflicting-evidence"), "{noted:?}");
}

/// `bool(cell.get("test_filter"))` is what narrows in the Python, so a filter
/// that is not valid Unicode (a lone surrogate escape, which the frozen
/// validator accepts) still narrows. Read as text it looked absent, and a
/// narrowed run stood in for the whole-tier cell.
#[test]
fn new_a_filter_that_is_not_unicode_still_narrows_and_covers_no_full_tier_cell() {
    const LONE: &str = "\"@@lone-surrogate@@\"";
    let scenario = Scenario::of(RETRY_PASSES);
    let cell = key("alpha", "macos-latest", "L1");
    assert_eq!(decision(&scenario.decide(&scenario.plan, &scenario.candidates), &cell).state, CellState::Accepted);

    let original = scenario.candidates.iter().find(|candidate| candidate.environment == "macos-latest").expect("note");
    let CandidateDocument::Text(text) = &original.document else { panic!("a note") };
    let mut collection: Value = serde_json::from_str(text).expect("collection");
    let render = |value: &Value| serde_json::to_string(value).expect("JSON").replace(LONE, r#""\ud800""#);
    // Re-identify every observation, carrying each retry link to the new ID
    // of the observation it names; a few passes settle a short chain.
    let observations = collection["observations"].as_array_mut().expect("observations");
    for observation in observations.iter_mut() {
        observation["cell"]["test_filter"] = LONE.trim_matches('"').into();
    }
    for _ in 0..observations.len() {
        let mut renamed = BTreeMap::new();
        for observation in observations.iter_mut() {
            let loaded = load_strict(render(observation).as_bytes(), 1 << 20).expect("strict JSON");
            let content = loaded.as_object().expect("an observation").without("observation_id");
            let id = observation_identity(&content);
            renamed.insert(observation["observation_id"].as_str().expect("id").to_owned(), id.clone());
            observation["observation_id"] = id.into();
        }
        for observation in observations.iter_mut() {
            if let Some(link) = observation.get("retry_of").and_then(Value::as_str).and_then(|link| renamed.get(link)) {
                observation["retry_of"] = link.clone().into();
            }
        }
    }
    observations.sort_by(|left, right| left["observation_id"].as_str().cmp(&right["observation_id"].as_str()));
    let mut candidates = scenario.candidates.clone();
    for candidate in &mut candidates {
        if candidate.environment == "macos-latest" {
            candidate.document = CandidateDocument::Text(render(&collection));
        }
    }
    let result = scenario.decide(&scenario.plan, &candidates);
    let decided = decision(&result, &cell);
    assert!(
        result.rejections.iter().all(|rejection| !rejection.starts_with("malformed")),
        "the edited collection is valid: {:?}",
        result.rejections
    );
    assert_ne!(decided.state, CellState::Accepted, "a narrowed run covers no full-tier cell: {decided:?}");
    assert!(result.accepted_evidence.iter().all(|accepted| accepted.cell != cell), "{:?}", result.accepted_evidence);
}

/// Every report reads as zero bytes.
struct EmptyReports;

impl Availability for EmptyReports {
    fn report(&self, _: &Observation, _: &ReportReference) -> Retained {
        Retained::Bytes(Vec::new())
    }

    fn proof(&self, _: &Observation, _: ProofFile) -> Retained {
        Retained::Unchecked
    }
}

/// `len(content) != report["bytes"]` refuses a count no file can have. Read
/// as zero, it matched an empty report whose digest is the empty digest.
#[test]
fn new_a_report_byte_count_past_u64_matches_no_bytes() {
    const HUGE: &str = "\"@@huge@@\"";
    let scenario = Scenario::of(RETRY_PASSES);
    let cell = key("alpha", "macos-latest", "L1");
    let original = scenario.candidates.iter().find(|candidate| candidate.environment == "macos-latest").expect("note");
    let CandidateDocument::Text(text) = &original.document else { panic!("a note") };
    let mut collection: Value = serde_json::from_str(text).expect("collection");
    let render = |value: &Value| serde_json::to_string(value).expect("JSON").replace(HUGE, "1180591620717411303424");
    let observations = collection["observations"].as_array_mut().expect("observations");
    let pass = observations.iter_mut().find(|observation| observation["cell"]["outcome"] == "pass").expect("the pass");
    for report in pass["reports"].as_array_mut().expect("reports") {
        report["bytes"] = HUGE.trim_matches('"').into();
        report["sha256"] = sha256("").into();
    }
    let loaded = load_strict(render(pass).as_bytes(), 1 << 20).expect("strict JSON");
    pass["observation_id"] = observation_identity(&loaded.as_object().expect("object").without("observation_id")).into();
    observations.sort_by(|left, right| left["observation_id"].as_str().cmp(&right["observation_id"].as_str()));
    let mut candidates = scenario.candidates.clone();
    for candidate in &mut candidates {
        if candidate.environment == "macos-latest" {
            candidate.document = CandidateDocument::Text(render(&collection));
        }
    }
    let plan = Plan::from_value(&lossless(&crate::common::plan_sample(scenario.plan.clone())), "plan").expect("a valid plan");
    let request = VerificationRequest::every_cell(context(), Scope::Main, scenario.head.clone(), plan).expect("request");
    let result = ready(decide(&request, &candidates, &scenario.world.repository, &EmptyReports)).expect("decides");
    let decided = decision(&result, &cell);
    assert_ne!(decided.state, CellState::Accepted, "{decided:?}");
    assert!(
        result.rejections.iter().any(|rejection| rejection.starts_with("observation-report-unavailable")),
        "{:?}",
        result.rejections
    );
}

// --- Rule 27: command proofs ----------------------------------------------

const REPOSITORY: u64 = 1_131_837_348;
const STATUS: &str = r#"{"package":"alpha","job":"check","environment":"ubuntu-latest","result":"success","dependents":["beta"]}"#;

fn commits() -> Commits {
    Commits(BTreeMap::from([
        ("b".repeat(40), ("c".repeat(40), Vec::new())),
        ("d".repeat(40), ("c".repeat(40), vec!["b".repeat(40)])),
    ]))
}

fn sha256(text: &str) -> String {
    evidence_client::canonical::identity(text)
}

fn completion_record() -> String {
    format!(
        r#"{{"schema_version":1,"package":"alpha","environment":"ubuntu-latest","gate":"check","complete":true,"head":"{}","run":"500","attempt":1,"reports":[]}}"#,
        "b".repeat(40)
    )
}

fn artifact(reference: &str, content: &str) -> ArtifactRef {
    ArtifactRef { reference: reference.to_owned(), sha256: sha256(content), bytes: content.len() as u64 }
}

fn command_body(outcome: &str) -> CommandObservationBody {
    CommandObservationBody {
        repository_id: REPOSITORY,
        environment: "ubuntu-latest".to_owned(),
        head: "b".repeat(40),
        tree: "c".repeat(40),
        run: CommandRun { workflow: WORKFLOW_PATH.to_owned(), run_id: "500".to_owned(), attempt: 1 },
        package: "alpha".to_owned(),
        gate: "check".to_owned(),
        gate_input_identity: "deadbeefcafe".to_owned(),
        invocation: Invocation {
            command: "just check".to_owned(),
            target_kinds: vec!["lib".to_owned(), "test".to_owned()],
            dependents: vec!["beta".to_owned()],
            companions: Vec::new(),
        },
        outcome: outcome.to_owned(),
        status: artifact("status-alpha-check-ubuntu-latest/status.json", STATUS),
        completion: Some(artifact("completion-alpha-check-ubuntu-latest/completion.json", &completion_record())),
        retry_of: None,
    }
}

fn command_plan(edit: impl FnOnce(&mut Value)) -> Plan {
    let mut plan = serde_json::json!({
        "packages": [{"package": "alpha", "check_args": "-p alpha"}],
        "cells": [
            {"package": "alpha", "environment": "ubuntu-latest", "gate": "check", "reusable": false,
             "target_kinds": ["test", "lib"], "dependents": ["beta"]},
            {"package": "alpha", "environment": "ubuntu-latest", "gate": "lint", "reusable": false},
            {"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true},
        ],
    });
    edit(&mut plan);
    Plan::from_value(&lossless(&crate::common::plan_sample(plan)), "plan").expect("a valid plan")
}

fn proven(observation: &CommandObservation) -> BTreeMap<String, CommandArtifacts> {
    BTreeMap::from([(
        observation.id().to_owned(),
        CommandArtifacts {
            status: Some(STATUS.as_bytes().to_vec()),
            completion: Some(completion_record().into_bytes()),
            ..CommandArtifacts::default()
        },
    )])
}

fn command_decision(
    plan: &Plan,
    head: &str,
    body: CommandObservationBody,
    artifacts: impl FnOnce(&CommandObservation) -> BTreeMap<String, CommandArtifacts>,
) -> evidence_client::qualification::CommandDecision {
    let observation = CommandObservation::new(body).expect("a valid command observation");
    let supplied = artifacts(&observation);
    let groups = [CommandGroup::new(vec![observation]).expect("a group")];
    let cell = key("alpha", "ubuntu-latest", "check");
    ready(resolve_command_proofs(plan, &ObjectId(head.repeat(40)), &cell, &groups, &supplied, &commits(), CommandPolicy::Release))
        .expect("resolves")
}

fn reason_codes(reasons: &[String]) -> Vec<&str> {
    reasons.iter().map(|reason| reason.split(':').next().unwrap_or_default()).collect()
}

#[test]
fn new_rule_27_a_fully_proven_dependent_check_is_ready() {
    let decided = command_decision(&command_plan(|_| {}), "b", command_body("pass"), proven);
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");
    assert!(decided.observation.is_some());
    assert!(decided.reasons.is_empty(), "{decided:?}");
}

#[test]
fn new_rule_27_a_pass_without_its_completion_record_cannot_satisfy_the_gate() {
    let decided = command_decision(&command_plan(|_| {}), "b", command_body("pass"), |observation| {
        let mut artifacts = proven(observation);
        artifacts.values_mut().for_each(|artifacts| artifacts.completion = None);
        artifacts
    });
    assert_eq!(decided.state, CellState::Rejected);
    assert_eq!(reason_codes(&decided.reasons), ["command-proof-missing"]);

    let tampered = command_decision(&command_plan(|_| {}), "b", command_body("pass"), |observation| {
        let mut artifacts = proven(observation);
        artifacts.values_mut().for_each(|artifacts| artifacts.status = Some(b"{}".to_vec()));
        artifacts
    });
    assert_eq!(reason_codes(&tampered.reasons), ["command-proof-missing"], "{tampered:?}");
}

#[test]
fn new_rule_27_a_missing_dependent_half_cannot_satisfy_the_gate() {
    let plan = command_plan(|plan| plan["cells"][0]["dependents"] = serde_json::json!(["beta", "gamma"]));
    let decided = command_decision(&plan, "b", command_body("pass"), proven);
    assert_eq!(decided.state, CellState::Rejected);
    assert_eq!(reason_codes(&decided.reasons), ["command-invocation-mismatch"]);
}

#[test]
fn new_rule_27_a_missing_companion_half_cannot_satisfy_the_gate() {
    let plan = command_plan(|plan| plan["cells"][0]["companions"] = serde_json::json!([{"name": "alpha-browser"}]));
    let decided = command_decision(&plan, "b", command_body("pass"), proven);
    assert_eq!(decided.state, CellState::Rejected);
    assert_eq!(reason_codes(&decided.reasons), ["command-invocation-mismatch"]);

    // The companion must be the plan's own record, not just its name.
    let companion = serde_json::json!({"name": "alpha-browser"});
    let plan = command_plan(|plan| plan["cells"][0]["companions"] = serde_json::json!([companion]));
    let mut body = command_body("pass");
    body.invocation.companions = vec![Companion { name: "alpha-browser".to_owned(), identity: "0".repeat(64) }];
    let decided = command_decision(&plan, "b", body, proven);
    assert_eq!(reason_codes(&decided.reasons), ["command-invocation-mismatch"]);
}

#[test]
fn new_rule_27_a_dependent_check_proves_only_the_exact_head() {
    // `d…` has the same tree as `b…`; a dependent check still needs `b…`
    // to be the admitted head.
    let decided = command_decision(&command_plan(|_| {}), "d", command_body("pass"), proven);
    assert_eq!(decided.state, CellState::Rejected);
    assert_eq!(reason_codes(&decided.reasons), ["gate-inputs-changed"]);
}

#[test]
fn new_rule_27_a_failure_stays_visible_and_blocks_readiness() {
    let decided = command_decision(&command_plan(|_| {}), "b", command_body("fail"), |_| BTreeMap::new());
    assert_eq!(decided.state, CellState::Rejected);
    assert_eq!(reason_codes(&decided.reasons), ["failed-cell"]);
}

/// `alpha/ubuntu-latest/check` decided from a failure and a fully proven
/// pass of one head, each its own command group, run by `(workflow, run ID,
/// attempt)`.
fn command_attempts(failure: (&str, &str, u64), pass: (&str, &str, u64)) -> evidence_client::qualification::CommandDecision {
    let attempt = |mut body: CommandObservationBody, (workflow, run, attempt): (&str, &str, u64)| {
        body.run = CommandRun { workflow: workflow.to_owned(), run_id: run.to_owned(), attempt };
        body
    };
    let failed = CommandObservation::new(attempt(command_body("fail"), failure)).expect("a valid failure");
    let completion = completion_record().replace(r#""run":"500","attempt":1"#, &format!(r#""run":"{}","attempt":{}"#, pass.1, pass.2));
    let mut body = attempt(command_body("pass"), pass);
    body.completion = Some(artifact("completion-alpha-check-ubuntu-latest/completion.json", &completion));
    let passed = CommandObservation::new(body).expect("a valid pass");
    let supplied = BTreeMap::from([(
        passed.id().to_owned(),
        CommandArtifacts { status: Some(STATUS.as_bytes().to_vec()), completion: Some(completion.into_bytes()), ..CommandArtifacts::default() },
    )]);
    let groups = [CommandGroup::new(vec![failed]).expect("a group"), CommandGroup::new(vec![passed]).expect("a group")];
    let cell = key("alpha", "ubuntu-latest", "check");
    ready(resolve_command_proofs(&command_plan(|_| {}), &ObjectId("b".repeat(40)), &cell, &groups, &supplied, &commits(), CommandPolicy::Release))
        .expect("resolves")
}

#[test]
fn new_a_later_attempt_of_the_same_hosted_run_supersedes_a_command_failure() {
    let decided = command_attempts((WORKFLOW_PATH, "500", 1), (WORKFLOW_PATH, "500", 2));
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");

    for (failure, pass, why) in [
        ((WORKFLOW_PATH, "500", 1), (WORKFLOW_PATH, "501", 2), "different runs"),
        ((WORKFLOW_PATH, "500", 1), (WORKFLOW_PATH, "500", 1), "equal attempts"),
        (("local:capture", "500", 1), ("local:capture", "500", 2), "a local capture, not a hosted run"),
    ] {
        let decided = command_attempts(failure, pass);
        assert_eq!(decided.state, CellState::Rejected, "{why}: {decided:?}");
        assert!(decided.conflict, "{why}: {decided:?}");
    }
}

#[test]
fn new_rule_27_proves_only_lint_and_check_cells_of_the_plan() {
    let plan = command_plan(|_| {});
    let groups: [CommandGroup; 0] = [];
    for cell in [key("alpha", "ubuntu-latest", "L1"), key("alpha", "macos-latest", "check")] {
        let error = ready(resolve_command_proofs(
            &plan,
            &ObjectId("b".repeat(40)),
            &cell,
            &groups,
            &BTreeMap::new(),
            &commits(),
            CommandPolicy::Release,
        ))
            .expect_err("refused");
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error:?}");
    }
    let none = ready(resolve_command_proofs(
        &plan,
        &ObjectId("b".repeat(40)),
        &key("alpha", "ubuntu-latest", "lint"),
        &groups,
        &BTreeMap::new(),
        &commits(),
        CommandPolicy::Release,
    ))
    .expect("resolves");
    assert_eq!(none.state, CellState::Missing);
}

#[test]
fn new_rule_27_command_evidence_never_makes_lint_or_a_dependent_check_reusable() {
    // Normal reuse has no command input at all: the readiness path above is
    // the only reader of command proofs.
    let plan = command_plan(|_| {});
    let request = VerificationRequest::every_cell(context(), Scope::Main, ObjectId("b".repeat(40)), plan).expect("request");
    let availability = NoteAvailabilityNone;
    let result = ready(decide(&request, &[], &commits(), &availability)).expect("decides");
    for gate in ["check", "lint"] {
        let decided = decision(&result, &key("alpha", "ubuntu-latest", gate));
        assert_eq!(decided.state, CellState::Missing);
        assert_eq!(codes(decided), ["not-reusable"], "{gate}");
    }
}

fn scheduled(
    plan: &Plan,
    body: CommandObservationBody,
    proof: Option<evidence_client::contracts::AttemptProof>,
    policy: CommandPolicy,
) -> evidence_client::qualification::CommandDecision {
    let status = if body.invocation.dependents.is_empty() { STATUS.replace(r#"["beta"]"#, "[]") } else { STATUS.to_owned() };
    let mut body = body;
    body.status = artifact("status-alpha-check-ubuntu-latest/status.json", &status);
    let observation = CommandObservation::new(body).expect("a valid command observation");
    let mut supplied = proven(&observation);
    supplied.values_mut().for_each(|artifacts| {
        artifacts.proof = proof.clone();
        artifacts.status = Some(status.clone().into_bytes());
    });
    let groups = [CommandGroup::new(vec![observation]).expect("a group")];
    let cell = key("alpha", "ubuntu-latest", "check");
    ready(resolve_command_proofs(plan, &ObjectId("b".repeat(40)), &cell, &groups, &supplied, &commits(), policy))
        .expect("resolves")
}

#[test]
fn scheduling_needs_a_qualifying_native_proof_and_release_keeps_exact_head_dependent_checks() {
    let target = key("alpha", "ubuntu-latest", "check");
    let independent = command_plan(|plan| {
        plan["cells"][0]["dependents"] = serde_json::json!([]);
        plan["environments"] = crate::execution::environments();
    });
    let body = || {
        let mut body = command_body("pass");
        body.invocation.dependents = Vec::new();
        body
    };
    let proof = crate::execution::command_proof(&target, &["lib", "test"]);

    let decided = scheduled(&independent, body(), Some(proof.clone()), CommandPolicy::Scheduling);
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");
    let decided = scheduled(&independent, body(), None, CommandPolicy::Scheduling);
    assert_eq!(reason_codes(&decided.reasons), ["execution-unproved"], "{decided:?}");
    let mut archived = proof.clone();
    archived.execution.mode = evidence_client::contracts::ExecutionMode::Archive;
    let decided = scheduled(&independent, body(), Some(archived), CommandPolicy::Scheduling);
    assert_eq!(reason_codes(&decided.reasons), ["execution-mode"], "{decided:?}");
    let mut narrower = proof.clone();
    narrower.coverage.selection = evidence_client::contracts::Selection::Command {
        argv: crate::execution::planned_argv(&target),
        target_kinds: vec!["lib".to_owned()],
    };
    let decided = scheduled(&independent, body(), Some(narrower), CommandPolicy::Scheduling);
    assert_eq!(reason_codes(&decided.reasons), ["execution-target-kinds"], "{decided:?}");
    let decided = scheduled(&independent, body(), None, CommandPolicy::Release);
    assert_eq!(decided.state, CellState::Accepted, "release readiness needs no attempt proof: {decided:?}");

    let dependents = command_plan(|plan| plan["environments"] = crate::execution::environments());
    let decided = scheduled(&dependents, command_body("pass"), Some(proof), CommandPolicy::Scheduling);
    assert_eq!(decided.state, CellState::Accepted, "the same tree has the same dependents: {decided:?}");
    let decided = scheduled(&dependents, command_body("pass"), None, CommandPolicy::Release);
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");
}

#[test]
fn a_command_proof_is_compared_with_its_planned_toolchain_profile_flags_and_linker() {
    let target = key("alpha", "ubuntu-latest", "check");
    let plan = command_plan(|plan| {
        plan["cells"][0]["dependents"] = serde_json::json!([]);
        plan["environments"] = crate::execution::environments();
        plan["rust_toolchain"] = serde_json::json!(crate::execution::TOOLCHAIN);
    });
    let body = || {
        let mut body = command_body("pass");
        body.invocation.dependents = Vec::new();
        body
    };
    let control = crate::execution::command_proof(&target, &["lib", "test"]);
    let decided = scheduled(&plan, body(), Some(control.clone()), CommandPolicy::Scheduling);
    assert_eq!(decided.state, CellState::Accepted, "{decided:?}");

    type Edit = fn(&mut evidence_client::contracts::AttemptProof);
    let cases: [(&str, Edit); 5] = [
        ("execution-toolchain", |proof| proof.execution.tools.rust = Some("1.90.0".to_owned())),
        // The test profile is the test cells' build, not `cargo check`'s.
        ("execution-build", |proof| proof.execution.build.as_mut().unwrap().profile = "test".to_owned()),
        ("execution-build", |proof| proof.execution.build.as_mut().unwrap().linker = "lld".to_owned()),
        ("execution-build", |proof| proof.execution.build.as_mut().unwrap().flags = vec!["-Copt-level=3".to_owned()]),
        ("execution-build", |proof| proof.execution.build.as_mut().unwrap().config_sha256 = "f".repeat(64)),
    ];
    for (code, edit) in cases {
        let mut proof = control.clone();
        edit(&mut proof);
        let decided = scheduled(&plan, body(), Some(proof), CommandPolicy::Scheduling);
        assert_eq!(reason_codes(&decided.reasons), [code], "{decided:?}");
    }
}

pub(crate) struct NoteAvailabilityNone;

impl Availability for NoteAvailabilityNone {
    fn report(&self, _: &Observation, _: &ReportReference) -> Retained {
        Retained::Unretrievable
    }
    fn proof(&self, _: &Observation, _: ProofFile) -> Retained {
        Retained::Unretrievable
    }
}

// ---------------------------------------------------------------------------
// Robustness of the validated plan and request fields
// ---------------------------------------------------------------------------

fn valid_plan() -> Value {
    serde_json::json!({
        "schema_version": 10,
        "packages": [{"package": "alpha", "input_paths": ["alpha/"]}],
        "cells": [{
            "package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true,
            "test_filter": "", "build": "alpha-build", "backends": [], "target_kinds": [], "dependents": [],
            "companions": [{"name": "alpha-browser"}],
        }],
        "builds": [{"key": "alpha-build", "identity": {"features": ""}}],
    })
}

fn refusal(plan: &Value) -> String {
    match Plan::from_value(&lossless(plan), "plan.json") {
        Err(EvidenceError::InvalidInput(message)) => message,
        other => panic!("expected an invalid plan, got {other:?}"),
    }
}

#[test]
fn robustness_every_validated_plan_field_is_refused_with_its_location() {
    Plan::from_value(&lossless(&valid_plan()), "plan.json").expect("the base plan is valid");
    type Edit = fn(&mut Value);
    let cases: &[(&str, Edit)] = &[
        ("(document)", |plan| *plan = serde_json::json!([])),
        ("/packages", |plan| plan["packages"] = serde_json::json!({})),
        ("/packages", |plan| plan["packages"] = Value::Null),
        ("/packages/0", |plan| plan["packages"][0] = serde_json::json!("alpha")),
        ("/packages/0/package", |plan| drop(plan["packages"][0].as_object_mut().unwrap().remove("package"))),
        ("/packages/0/package", |plan| plan["packages"][0]["package"] = 7.into()),
        ("/packages/0/input_paths", |plan| plan["packages"][0]["input_paths"] = Value::Null),
        ("/packages/0/input_paths", |plan| plan["packages"][0]["input_paths"] = "alpha/".into()),
        ("/packages/0/input_paths/0", |plan| plan["packages"][0]["input_paths"] = serde_json::json!([1])),
        ("/cells", |plan| drop(plan.as_object_mut().unwrap().remove("cells"))),
        ("/cells", |plan| plan["cells"] = Value::Null),
        ("/cells/0", |plan| plan["cells"][0] = Value::Null),
        ("/cells/0/package", |plan| drop(plan["cells"][0].as_object_mut().unwrap().remove("package"))),
        ("/cells/0/environment", |plan| plan["cells"][0]["environment"] = "linux".into()),
        ("/cells/0/environment", |plan| plan["cells"][0]["environment"] = Value::Null),
        ("/cells/0/gate", |plan| plan["cells"][0]["gate"] = "L9".into()),
        ("/cells/0/reusable", |plan| drop(plan["cells"][0].as_object_mut().unwrap().remove("reusable"))),
        ("/cells/0/reusable", |plan| plan["cells"][0]["reusable"] = "yes".into()),
        ("/cells/0/test_filter", |plan| plan["cells"][0]["test_filter"] = Value::Null),
        ("/cells/0/build", |plan| plan["cells"][0]["build"] = 5.into()),
        ("/cells/0/backends", |plan| plan["cells"][0]["backends"] = "tmux".into()),
        ("/cells/0/target_kinds/0", |plan| plan["cells"][0]["target_kinds"] = serde_json::json!([1])),
        ("/cells/0/dependents", |plan| plan["cells"][0]["dependents"] = Value::Null),
        ("/cells/0/companions", |plan| plan["cells"][0]["companions"] = serde_json::json!({})),
        ("/cells/0/companions/0", |plan| plan["cells"][0]["companions"] = serde_json::json!([1])),
        ("/cells/0/companions/0/name", |plan| plan["cells"][0]["companions"] = serde_json::json!([{}])),
        ("/cells/1", |plan| {
            let cell = plan["cells"][0].clone();
            plan["cells"].as_array_mut().unwrap().push(cell);
        }),
        ("/builds", |plan| plan["builds"] = Value::Null),
        ("/builds/0/key", |plan| drop(plan["builds"][0].as_object_mut().unwrap().remove("key"))),
        ("/builds/0/identity", |plan| drop(plan["builds"][0].as_object_mut().unwrap().remove("identity"))),
        ("/builds/0/identity", |plan| plan["builds"][0]["identity"] = "x".into()),
        ("/builds/0/identity/features", |plan| plan["builds"][0]["identity"]["features"] = 5.into()),
    ];
    for (pointer, edit) in cases {
        let mut plan = valid_plan();
        edit(&mut plan);
        let message = refusal(&plan);
        assert!(message.starts_with("plan.json: "), "{message}");
        assert!(message.contains(&format!("{pointer}: invalid-plan: ")), "{pointer}: {message}");
    }
}

#[test]
fn robustness_every_bad_member_is_reported_not_just_the_first() {
    let mut plan = valid_plan();
    plan["cells"][0]["gate"] = "L9".into();
    plan["packages"][0]["package"] = Value::Null;
    let message = refusal(&plan);
    assert!(message.contains("/cells/0/gate") && message.contains("/packages/0/package"), "{message}");
}

#[test]
fn robustness_closures_and_narrowing_read_as_documented() {
    let read = |edit: fn(&mut Value)| {
        let mut plan = valid_plan();
        edit(&mut plan);
        Plan::from_value(&lossless(&plan), "plan.json").expect("valid")
    };
    assert!(read(|_| {}).cell_inputs("alpha", "L1").is_some());
    let absent = read(|plan| drop(plan["packages"][0].as_object_mut().unwrap().remove("input_paths")));
    assert_eq!(absent.cell_inputs("alpha", "L1"), None, "an absent closure is exact tree only");
    let empty = read(|plan| plan["packages"][0]["input_paths"] = serde_json::json!([]));
    assert_eq!(empty.cell_inputs("alpha", "L1"), None, "an empty closure is exact tree only");
    let no_packages = read(|plan| drop(plan.as_object_mut().unwrap().remove("packages")));
    assert_eq!(no_packages.cell_inputs("alpha", "L1"), None);
    assert_eq!(read(|_| {}).cells()[0].test_filter, None, "an empty filter is not narrowed");
    let narrowed = read(|plan| plan["cells"][0]["test_filter"] = "test(x)".into());
    assert_eq!(narrowed.cells()[0].test_filter, Some(crate::common::test_input("test(x)")));
    // Fields qualification does not read are ignored, whatever they hold.
    read(|plan| plan["cells"][0]["selection_reason"] = Value::Null);
}

#[test]
fn robustness_plan_bytes_are_bounded_and_strictly_loaded() {
    let oversized = vec![b' '; evidence_client::qualification::PLAN_SIZE_LIMIT + 1];
    assert!(matches!(Plan::from_bytes(&oversized, "plan.json"), Err(EvidenceError::InvalidInput(_))));
    for bytes in [&b"{\"cells\": [], \"cells\": []}"[..], b"{\"cells\": []} trailing", b"", b"\xff"] {
        assert!(matches!(Plan::from_bytes(bytes, "plan.json"), Err(EvidenceError::InvalidInput(_))), "{bytes:?}");
    }
    Plan::from_bytes(br#"{"schema_version": 10, "cells": []}"#, "plan.json").expect("a minimal plan");
}

#[test]
fn robustness_every_validated_request_field_is_refused() {
    let plan = || Plan::from_value(&lossless(&valid_plan()), "plan.json").expect("valid");
    let cell = key("alpha", "ubuntu-latest", "L1");
    let head = ObjectId("b".repeat(40));
    let refused = |scope: Scope, head: ObjectId, cells: Vec<CellKey>| {
        let result = VerificationRequest::new(context(), scope, head, plan(), cells);
        assert!(matches!(result, Err(EvidenceError::InvalidInput(_))), "{result:?}");
    };
    refused(Scope::Main, ObjectId("B".repeat(40)), vec![cell.clone()]);
    refused(Scope::Main, ObjectId("b".repeat(39)), vec![cell.clone()]);
    refused(Scope::Branch { digest: "a".repeat(63) }, head.clone(), vec![cell.clone()]);
    refused(Scope::Branch { digest: "A".repeat(64) }, head.clone(), vec![cell.clone()]);
    refused(Scope::Main, head.clone(), vec![key("alpha", "macos-latest", "L1")]);
    refused(Scope::Main, head.clone(), vec![cell.clone(), cell.clone()]);
    let bytes = serde_json::to_vec(&valid_plan()).expect("bytes");
    let from_bytes = VerificationRequest::from_plan_bytes(context(), Scope::PullRequest(7), head.clone(), &bytes, "plan.json", vec![cell.clone()]);
    assert_eq!(from_bytes.expect("valid").cells(), [cell]);
    assert!(VerificationRequest::from_plan_bytes(context(), Scope::Main, head.clone(), b"[]", "plan.json", Vec::new()).is_err());

    let empty = VerificationRequest::new(context(), Scope::Main, head, plan(), Vec::new()).expect("an empty request is valid");
    let result = ready(decide(&empty, &[], &commits(), &NoteAvailabilityNone)).expect("decides");
    assert!(result.decisions.is_empty() && result.accepted_evidence.is_empty() && result.rejections.is_empty());
}

// ---------------------------------------------------------------------------
// Blocking evidence: the typed failure or conflict behind a blocker
// ---------------------------------------------------------------------------

const NEWER_FAILURE: &str = "ObservationCollectionTests.test_a_newer_failure_beats_an_older_pass_of_equivalent_inputs-000";
const UNLINKED_CONFLICT: &str = "ObservationCollectionTests.test_unlinked_disagreeing_observations_on_one_commit_conflict-000";
const LATER_PASS: &str = "ObservationCollectionTests.test_a_later_passing_commit_restores_reuse_over_an_older_failure-000";
const CHANGED_INPUTS: &str = "ObservationCollectionTests.test_a_changed_gate_input_on_the_boundary_is_refused-000";
const NOTES_REF: &str = "refs/notes/ci-local/macos-latest";

/// The note candidate on `environment` holding an observation with `outcome`,
/// its index, and its collection.
fn note_with(candidates: &[Candidate], environment: &str, outcome: &str) -> (usize, Value) {
    candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| candidate.environment == environment)
        .find_map(|(index, candidate)| {
            let CandidateDocument::Text(text) = &candidate.document else { return None };
            let collection: Value = serde_json::from_str(text).expect("collection");
            collection["observations"]
                .as_array()?
                .iter()
                .any(|observation| observation["cell"]["outcome"] == outcome)
                .then_some((index, collection))
        })
        .unwrap_or_else(|| panic!("no {outcome} note on {environment}"))
}

fn references(result: &VerificationResult, cell: &CellKey) -> Vec<(String, String)> {
    result.blocking_evidence[cell]
        .references
        .iter()
        .map(|reference| (reference.identifier.clone(), reference.source.clone()))
        .collect()
}

fn ids_of(collection: &Value) -> Vec<String> {
    collection["observations"]
        .as_array()
        .expect("observations")
        .iter()
        .map(|observation| observation["observation_id"].as_str().expect("id").to_owned())
        .collect()
}

#[test]
fn blocking_a_qualifying_failure_cites_every_failing_survivor_with_its_source() {
    let scenario = Scenario::of(NEWER_FAILURE);
    let cell = key("beta", "macos-latest", "L1");
    let (index, collection) = note_with(&scenario.candidates, "macos-latest", "fail");
    let failure = collection["observations"][0].clone();
    // A second failure of another run on the same commit: nothing orders the
    // two, so both survive.
    let other = variant(&failure, |observation| observation["cell"]["duration_s"] = 13.into());
    let mut document = collection.clone();
    document["observations"] = Value::Array(vec![other.clone()]);
    let index_key = "rb/main/beta/macos-latest/L1/tree-x.json";
    let mut candidates = scenario.candidates.clone();
    candidates.push(Candidate {
        document: CandidateDocument::Value(lossless(&document)),
        source: Source::Record { index_key: index_key.to_owned(), revision: "rev".to_owned() },
        ..scenario.candidates[index].clone()
    });

    let result = scenario.decide(&scenario.plan, &candidates);

    let blocking = &result.blocking_evidence[&cell];
    assert_eq!(blocking.kind, BlockingKind::Failure);
    assert_eq!(blocking.kind.as_str(), "failure");
    assert_eq!(Some(&blocking.reason), result.blocked.get(&cell));
    assert_eq!(Some(&blocking.reason), decision(&result, &cell).blocker.as_ref());
    let first = failure["observation_id"].as_str().expect("id").to_owned();
    let second = other["observation_id"].as_str().expect("id").to_owned();
    let mut expected = vec![(first.clone(), NOTES_REF.to_owned()), (second.clone(), format!("r2:{index_key}#{second}"))];
    expected.sort();
    assert_eq!(references(&result, &cell), expected, "same rank, so identifier order");
    assert_eq!(result.blocking_evidence.len(), 1, "{:?}", result.blocking_evidence);
}

#[test]
fn blocking_a_conflict_cites_passing_and_failing_survivors_in_survivor_order() {
    let scenario = Scenario::of(UNLINKED_CONFLICT);
    let cell = key("alpha", "macos-latest", "L1");
    let (_, collection) = note_with(&scenario.candidates, "macos-latest", "fail");

    let result = scenario.decide(&scenario.plan, &scenario.candidates);

    let blocking = &result.blocking_evidence[&cell];
    assert_eq!((blocking.kind, blocking.kind.as_str()), (BlockingKind::Conflict, "conflict"));
    assert_eq!(Some(&blocking.reason), result.blocked.get(&cell));
    let cited: Vec<String> = blocking.references.iter().map(|reference| reference.identifier.clone()).collect();
    assert_eq!(cited, decision(&result, &cell).candidates, "every candidate qualified and survived");
    let mut ids = ids_of(&collection);
    ids.sort();
    assert_eq!(cited, ids);
    let outcomes: BTreeSet<&str> = collection["observations"]
        .as_array()
        .expect("observations")
        .iter()
        .map(|observation| observation["cell"]["outcome"].as_str().expect("outcome"))
        .collect();
    assert_eq!(outcomes, BTreeSet::from(["fail", "pass"]));
    assert!(blocking.references.iter().all(|reference| reference.source == NOTES_REF));
}

#[test]
fn blocking_an_ordered_retry_or_a_descendant_pass_leaves_none() {
    for (id, package) in [(RETRY_PASSES, "alpha"), (LATER_PASS, "beta")] {
        let scenario = Scenario::of(id);
        let result = scenario.decide(&scenario.plan, &scenario.candidates);
        let cell = key(package, "macos-latest", "L1");
        assert_eq!(decision(&result, &cell).state, CellState::Accepted, "{id}");
        assert!(result.blocking_evidence.is_empty(), "{id}: {:?}", result.blocking_evidence);
    }
}

#[test]
fn blocking_a_failure_whose_gate_inputs_changed_leaves_none() {
    let scenario = Scenario::of(CHANGED_INPUTS);
    let cell = key("alpha", "macos-latest", "L1");
    let (index, mut collection) = note_with(&scenario.candidates, "macos-latest", "pass");
    let failed = variant(&collection["observations"][0], |observation| {
        let cell = &mut observation["cell"];
        cell["outcome"] = "fail".into();
        cell["exit_code"] = 100.into();
        cell["counts"]["failed"] = 1.into();
        cell["counts"]["passed"] = 3.into();
        cell["failed_tests"] = serde_json::json!(["suite::boom"]);
    });
    collection["observations"] = Value::Array(vec![failed]);
    let mut candidates = scenario.candidates.clone();
    candidates[index].document = CandidateDocument::Value(lossless(&collection));

    let result = scenario.decide(&scenario.plan, &candidates);

    let decided = decision(&result, &cell);
    assert!(codes(decided).contains(&"gate-inputs-changed"), "{decided:?}");
    assert!(!result.blocked.contains_key(&cell), "{:?}", result.blocked);
    assert!(result.blocking_evidence.is_empty(), "{:?}", result.blocking_evidence);
}

#[test]
fn blocking_a_narrowed_failure_never_blocks_the_whole_cell() {
    let scenario = Scenario::of(NEWER_FAILURE);
    let cell = key("beta", "macos-latest", "L1");
    let (index, mut collection) = note_with(&scenario.candidates, "macos-latest", "fail");
    let narrowed = variant(&collection["observations"][0], |observation| {
        observation["cell"]["test_filter"] = "test(beta::boom)".into();
    });
    collection["observations"] = Value::Array(vec![narrowed]);
    let mut candidates = scenario.candidates.clone();
    candidates[index].document = CandidateDocument::Value(lossless(&collection));

    let result = scenario.decide(&scenario.plan, &candidates);

    assert!(!result.blocked.contains_key(&cell), "{:?}", result.blocked);
    assert!(result.blocking_evidence.is_empty(), "{:?}", result.blocking_evidence);
}

#[test]
fn blocking_a_failed_l1_never_blocks_its_check() {
    let scenario = Scenario::of(NEWER_FAILURE);
    let mut plan = scenario.plan.clone();
    let l1 = l1_index(&plan, "beta", "macos-latest");
    add_cell(&mut plan, l1, |cell| {
        cell["gate"] = "check".into();
        cell["reusable"] = true.into();
    });
    let result = scenario.decide(&plan, &scenario.candidates);
    let l1 = key("beta", "macos-latest", "L1");
    let check = key("beta", "macos-latest", "check");
    assert_eq!(result.blocking_evidence[&l1].kind, BlockingKind::Failure);
    assert_ne!(decision(&result, &check).state, CellState::Accepted);
    assert!(!result.blocking_evidence.contains_key(&check), "{:?}", result.blocking_evidence);

    let mut dependents = scenario.plan.clone();
    let l1_row = l1_index(&dependents, "beta", "macos-latest");
    add_cell(&mut dependents, l1_row, |cell| {
        cell["gate"] = "check".into();
        cell["reusable"] = false.into();
        cell["dependents"] = serde_json::json!(["gamma"]);
    });
    let result = scenario.decide(&dependents, &scenario.candidates);
    assert!(!result.blocking_evidence.contains_key(&check), "{:?}", result.blocking_evidence);
}

#[test]
fn blocking_one_observation_in_two_documents_is_cited_once() {
    let scenario = Scenario::of(NEWER_FAILURE);
    let cell = key("beta", "macos-latest", "L1");
    let (index, collection) = note_with(&scenario.candidates, "macos-latest", "fail");
    let mut candidates = scenario.candidates.clone();
    candidates.push(Candidate {
        source: Source::Record { index_key: "rb/main/beta/macos-latest/L1/tree-x.json".to_owned(), revision: "rev".to_owned() },
        ..scenario.candidates[index].clone()
    });

    let result = scenario.decide(&scenario.plan, &candidates);

    assert_eq!(references(&result, &cell), [(ids_of(&collection)[0].clone(), NOTES_REF.to_owned())]);
}

#[test]
fn blocking_evidence_is_never_empty_and_unique_by_identifier_and_source() {
    let reference = |identifier: &str, source: &str| EvidenceReference { identifier: identifier.to_owned(), source: source.to_owned() };
    assert_eq!(BlockingEvidence::new(BlockingKind::Failure, "why".to_owned(), []), None);
    let built = BlockingEvidence::new(
        BlockingKind::Conflict,
        "why".to_owned(),
        [reference("b", "r2:k#b"), reference("a", "r2:k#a"), reference("b", "r2:k#b"), reference("b", "inbox:x@c#b")],
    )
    .expect("nonempty");
    assert_eq!(built.references, [reference("b", "r2:k#b"), reference("a", "r2:k#a"), reference("b", "inbox:x@c#b")]);
}

/// A reporting plan decides lint and check cells from command evidence; a
/// command failure or conflict cites the surviving command observations by
/// the locator each was read from.
#[test]
fn blocking_a_reporting_check_cites_its_own_command_survivors_never_its_l1() {
    let check = key("alpha", "ubuntu-latest", "check");
    let l1 = key("alpha", "ubuntu-latest", "L1");
    let plan = || {
        Plan::from_value(&lossless(&crate::execution::v11_plan_document(|_| {})), "plan.json").expect("a valid plan")
    };
    let git = || Commits(BTreeMap::from([(crate::execution::HEAD.to_owned(), (crate::execution::TREE.to_owned(), Vec::new()))]));
    let l1_failure = crate::execution::collection("ubuntu-latest", "fail", None);
    let l1_id = l1_failure["observations"][0]["observation_id"].as_str().expect("id").to_owned();
    let index_key = format!("rb/main/alpha/ubuntu-latest/L1/tree-{}.json", crate::execution::TREE);
    let candidate = Candidate {
        environment: "ubuntu-latest".to_owned(),
        commit: ObjectId(crate::execution::HEAD.to_owned()),
        rank: 0,
        source: Source::Record { index_key: index_key.clone(), revision: "rev".to_owned() },
        document: CandidateDocument::Value(lossless(&l1_failure)),
        found_for: Vec::new(),
        proofs: BTreeMap::new(),
    };
    let command = |outcome: &str, run: &str| {
        let mut body = command_body(outcome);
        body.invocation.dependents = Vec::new();
        body.status = artifact("status-alpha-check-ubuntu-latest/status.json", &STATUS.replace(r#"["beta"]"#, "[]"));
        body.run.run_id = run.to_owned();
        CommandObservation::new(body).expect("a valid command observation")
    };
    let decide_commands_located = |observations: Vec<CommandObservation>, located: bool, artifacts: BTreeMap<String, CommandArtifacts>| {
        let request = VerificationRequest::every_cell(context(), Scope::Main, ObjectId(crate::execution::HEAD.to_owned()), plan())
            .expect("request");
        let mut commands = CommandCandidates { artifacts, ..CommandCandidates::default() };
        for observation in &observations {
            if located {
                commands.locators.insert(
                    observation.id().to_owned(),
                    (format!("r2:rb/main/alpha/ubuntu-latest/check/x.json#{}", observation.id()), Some("rev".to_owned())),
                );
            }
        }
        commands.groups.insert(
            check.clone(),
            observations.into_iter().map(|observation| CommandGroup::new(vec![observation]).expect("a group")).collect(),
        );
        ready(decide_with(&request, std::slice::from_ref(&candidate), &commands, &git(), &crate::execution::Bytes))
            .expect("decides")
    };
    let decide_commands = |observations, located| decide_commands_located(observations, located, BTreeMap::new());
    let decide_commands_with = |observations, artifacts| decide_commands_located(observations, true, artifacts);

    let only_l1 = decide_commands(Vec::new(), true);
    assert_eq!(only_l1.blocking_evidence[&l1].kind, BlockingKind::Failure);
    assert_eq!(references(&only_l1, &l1), [(l1_id.clone(), format!("r2:{index_key}#{l1_id}"))]);
    assert!(!only_l1.blocking_evidence.contains_key(&check), "{:?}", only_l1.blocking_evidence);

    let failure = command("fail", "501");
    let failure_id = failure.id().to_owned();
    let failed = decide_commands(vec![failure.clone()], true);
    let blocking = &failed.blocking_evidence[&check];
    assert_eq!(blocking.kind, BlockingKind::Failure);
    assert_eq!(Some(&blocking.reason), failed.blocked.get(&check));
    assert_eq!(
        references(&failed, &check),
        [(failure_id.clone(), format!("r2:rb/main/alpha/ubuntu-latest/check/x.json#{failure_id}"))]
    );

    let pass = command("pass", "500");
    let mut expected = vec![pass.id().to_owned(), failure_id.clone()];
    expected.sort();
    let mut artifacts = proven(&pass);
    let status = STATUS.replace(r#"["beta"]"#, "[]");
    artifacts.values_mut().for_each(|supplied| {
        supplied.status = Some(status.clone().into_bytes());
        supplied.proof = Some(crate::execution::command_proof(&check, &["lib", "test"]));
    });
    let conflict = decide_commands_with(vec![pass, failure.clone()], artifacts);
    let blocking = &conflict.blocking_evidence[&check];
    assert_eq!(blocking.kind, BlockingKind::Conflict, "{:?}", decision(&conflict, &check));
    assert_eq!(Some(&blocking.reason), conflict.blocked.get(&check));
    let cited: Vec<&str> = blocking.references.iter().map(|reference| reference.identifier.as_str()).collect();
    assert_eq!(cited, expected);

    let unlocated = decide_commands(vec![failure], false);
    assert!(unlocated.blocked.contains_key(&check), "still blocked");
    assert!(!unlocated.blocking_evidence.contains_key(&check), "no source, so nothing to cite");
}
