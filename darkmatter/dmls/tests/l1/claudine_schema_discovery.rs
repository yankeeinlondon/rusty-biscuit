//! DMLS applies Claudine's schemas through its host registration alone.
//!
//! A fixture repository holds package `claudine/lib` in package area
//! `claudine`, and registers Claudine's bundle (its trigger, library, and
//! namespace files and its lifecycle artifact, installed under the
//! repository's `.claudine/`, which is no schema root) in its
//! `.darkmatter.yaml`. A document in the repository that declares no
//! `$schema` is typed by the registered `composition.yaml`,
//! `inline-composition.yaml`, and `sequence-document.yaml` trigger payloads.
//! A document outside the repository is not: no registration applies there.
//! DMLS has no Claudine dependency, so nothing else could supply it.
//!
//! The same trigger payloads drive completion and hover: every editor request
//! below runs against a document with no `$schema`. The editor requests use
//! documents `composition.yaml` selects (`agent`): `inline-composition.yaml`'s
//! payload is a root union, and a registered root-union layer carries no
//! editor shape, so DMLS offers no completion or hover from it.

use crate::common;
use crate::host_fixtures::{Bundle, MANIFEST_NAME};

use std::path::{Path, PathBuf};

use biscuit_file::canonicalize_simplified;
use common::{LspFixture, LspWorkspace};
use darkmatter::markdown::compose::RequestSnapshot;
use simplified_schema::roots::SchemaRoots;
use dmls::context::RepositoryContexts;
use dmls::overlay::SchemaOutcome;
use dmls::{DmlsConfig, OverlayState};
use serde_json::{Value, json};

/// Claudine's registration members, copied byte for byte into the fixture;
/// `globals.lifecycle.json` is the bundle's lifecycle artifact.
const BUNDLE: [(&str, &str); 23] = [
    ("action.yaml", include_str!("../../../../claudine/registration/action.yaml")),
    ("composition.yaml", include_str!("../../../../claudine/registration/composition.yaml")),
    ("document.yaml", include_str!("../../../../claudine/registration/document.yaml")),
    ("group-catalog-document.yaml", include_str!("../../../../claudine/registration/group-catalog-document.yaml")),
    ("group-document.yaml", include_str!("../../../../claudine/registration/group-document.yaml")),
    ("inline-composition.yaml", include_str!("../../../../claudine/registration/inline-composition.yaml")),
    ("lifecycle-events.yaml", include_str!("../../../../claudine/registration/lifecycle-events.yaml")),
    ("linking.yaml", include_str!("../../../../claudine/registration/linking.yaml")),
    ("shared.yaml", include_str!("../../../../claudine/registration/shared.yaml")),
    ("content-policy.yaml", include_str!("../../../../claudine/registration/content-policy.yaml")),
    ("sequence.yaml", include_str!("../../../../claudine/registration/sequence.yaml")),
    ("markdown-sequence-state.yaml", include_str!("../../../../claudine/registration/markdown-sequence-state.yaml")),
    ("formal-sequence-file.yaml", include_str!("../../../../claudine/registration/formal-sequence-file.yaml")),
    ("sequence-document.yaml", include_str!("../../../../claudine/registration/sequence-document.yaml")),
    ("group.yaml", include_str!("../../../../claudine/registration/group.yaml")),
    ("loop.yaml", include_str!("../../../../claudine/registration/loop.yaml")),
    ("current.yaml", include_str!("../../../../claudine/registration/current.yaml")),
    ("seq.yaml", include_str!("../../../../claudine/registration/seq.yaml")),
    ("task-document.yaml", include_str!("../../../../claudine/registration/task-document.yaml")),
    ("task-file.yaml", include_str!("../../../../claudine/registration/task-file.yaml")),
    ("group-file.yaml", include_str!("../../../../claudine/registration/group-file.yaml")),
    ("group-catalog-file.yaml", include_str!("../../../../claudine/registration/group-catalog-file.yaml")),
    ("globals.lifecycle.json", include_str!("../../../../claudine/lib/generated/globals.lifecycle.json")),
];

/// The bundle path of the lifecycle artifact among [`BUNDLE`]'s files.
const LIFECYCLE: &str = "schemas/globals.lifecycle.json";

/// The eleven linking keys `linking.yaml` types.
const LINKING_KEYS: [&str; 11] = [
    "name",
    "allowed-tools",
    "tools",
    "skills",
    "license",
    "compatibility",
    "metadata",
    "user-invocable",
    "disable-model-invocation",
    "argument-hint",
    "max_turns",
];

pub(crate) fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

pub(crate) struct Fixture {
    root: PathBuf,
}

impl Fixture {
    /// A repository (a `.git` skeleton Git discovery accepts, without running
    /// `git`) that registers the bundle installed in its `.claudine/`, and an
    /// empty home. The installed files are private copies of a prepared
    /// bundle shared across test processes ([`prepared_bundle`]); the server
    /// still loads and verifies them from this repository.
    pub(crate) fn new(workspace: &Path) -> Self {
        Self::install(workspace, false, false)
    }

    /// [`Self::new`] with the format 4 bundle, whose manifest carries the
    /// `markdown-sequence-states` descriptor.
    pub(crate) fn with_sequence_states(workspace: &Path) -> Self {
        Self::install(workspace, true, false)
    }

    /// [`Self::new`] with the bundle written straight into this repository,
    /// for the tests that prove discovery and dependency paths from a bundle
    /// no other test prepared.
    fn install_fresh(workspace: &Path) -> Self {
        Self::install(workspace, false, true)
    }

    fn install(workspace: &Path, states: bool, fresh: bool) -> Self {
        let fixture = Self { root: canonicalize_simplified(workspace).unwrap() };
        let repo = fixture.repo();
        std::fs::create_dir_all(repo.join(".git/objects")).unwrap();
        std::fs::create_dir_all(repo.join(".git/refs/heads")).unwrap();
        write(&repo.join(".git/HEAD"), "ref: refs/heads/main\n");
        write(&repo.join(".git/config"), "[core]\n\trepositoryformatversion = 0\n\tbare = false\n");
        write(&repo.join("Cargo.toml"), "[workspace]\nmembers = [\"claudine/lib\"]\n");
        write(
            &repo.join("claudine/lib/Cargo.toml"),
            "[package]\nname = \"claudine\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
        );
        write(&repo.join("claudine/lib/src/lib.rs"), "");
        let installed = repo.join(".claudine");
        if fresh {
            write_bundle(&installed, states);
        } else {
            copy_tree(&prepared_bundle(states), &installed);
        }
        write(&repo.join(".darkmatter.yaml"), &format!("register:\n  - ./.claudine/{MANIFEST_NAME}\n"));
        std::fs::create_dir_all(fixture.home()).unwrap();
        fixture
    }

    pub(crate) fn repo(&self) -> PathBuf {
        self.root.join("repo")
    }

    /// The installed bundle's `schemas/` folder.
    fn bundle(&self) -> PathBuf {
        self.repo().join(".claudine/schemas")
    }

    /// Writes `text` to `outside/{name}`, beside the repository, where no
    /// registration applies, and returns its path.
    pub(crate) fn outside(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join("outside").join(name);
        write(&path, text);
        path
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    /// The server's snapshot: fixture home, no environment.
    pub(crate) fn snapshot(&self) -> RequestSnapshot {
        RequestSnapshot::new(&self.root).with_home(Some(self.home()))
    }

    /// Writes `text` to `claudine/lib/tasks/{name}` and returns its path.
    pub(crate) fn document(&self, name: &str, text: &str) -> PathBuf {
        let path = self.repo().join("claudine/lib/tasks").join(name);
        write(&path, text);
        path
    }
}

/// Claudine's bundle as the fixture installs it: format 4 with the sequence
/// states descriptor, format 3 without.
fn claudine_bundle(states: bool) -> Bundle {
    let mut bundle = Bundle {
        format_version: if states { 4 } else { 3 },
        host: "claudine".to_string(),
        version: "0.0.1".to_string(),
        files: Vec::new(),
        lifecycle: LIFECYCLE.to_string(),
        members: Default::default(),
    };
    for (name, text) in BUNDLE {
        let path = format!("schemas/{name}");
        bundle = if path == LIFECYCLE { bundle.with_member(&path, text) } else { bundle.with_file(&path, text) };
    }
    bundle
}

/// The manifest line format 4 appends: the `markdown-sequence-states`
/// descriptor. Format 3 has none.
fn sequence_states_descriptor(states: bool) -> Option<String> {
    if !states {
        return None;
    }
    let details = |names: &[(&str, &str, bool)]| names.iter().map(|(name, ty, optional)| {
        (name.to_string(), json!({"type": ty, "optional": optional}))
    }).collect::<serde_json::Map<_, _>>();
    let descriptor = json!({
        "action-keys": ["prompt", "task", "sequence", "group", "shell", "side_effect", "compose", "inline-compose"],
        "task-option-keys": ["with", "when"],
        "errors": {
            "sequence/not-allowed": details(&[("document", "string", true), ("source", "string", true), ("property", "string", true), ("row", "number", true), ("name", "string", true)]),
            "sequence/missing": details(&[("document", "string", false), ("property", "string", false)])
        }
    });
    Some(format!("markdown-sequence-states: {descriptor}\n"))
}

/// Every file of the installed bundle, by path relative to its folder: the
/// manifest (with the descriptor for format 4) first, then the members.
fn bundle_files(states: bool) -> Vec<(String, String)> {
    let mut files = claudine_bundle(states).files_with_manifest();
    if let Some(descriptor) = sequence_states_descriptor(states) {
        files[0].1.push_str(&descriptor);
    }
    files
}

fn write_bundle(dir: &Path, states: bool) {
    for (path, text) in bundle_files(states) {
        write(&dir.join(path), &text);
    }
}

/// Changes whenever what [`write_bundle`] lays out changes in a way the key's
/// other inputs do not show, so an old staged directory is never reused.
const STAGING_LAYOUT_VERSION: u64 = 1;

/// The staged bundle's identity: every input that decides its bytes, each
/// length-prefixed. The members' imports are relative to the copies and the
/// server supplies the resolution context, so no workspace, home, or absolute
/// path is an input.
fn bundle_key(states: bool) -> u64 {
    let bundle = claudine_bundle(states);
    let mut encoded = Vec::new();
    let mut field = |bytes: &[u8]| {
        encoded.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        encoded.extend_from_slice(bytes);
    };
    field(&STAGING_LAYOUT_VERSION.to_le_bytes());
    field(bundle.host.as_bytes());
    field(bundle.version.as_bytes());
    field(&bundle.format_version.to_le_bytes());
    field(bundle.lifecycle.as_bytes());
    for (name, text) in BUNDLE {
        field(name.as_bytes());
        field(text.as_bytes());
    }
    if let Some(descriptor) = sequence_states_descriptor(states) {
        field(descriptor.as_bytes());
    }
    biscuit_hash::xx_hash_bytes(&encoded)
}

/// The bundle for `states`, written once and shared read-only by every test
/// process: nextest runs each test in its own process, so an in-memory cache
/// would share nothing.
///
/// It lives beside the test binary under `dmls-claudine-bundle-fixtures`, so
/// cleaning the build removes it, and is keyed by [`bundle_key`]; a changed
/// input selects a new directory and old ones stay until that cleanup. The
/// first process takes the key's lock, builds in a temporary directory beside
/// the result, and renames it into place, so a directory at the key's path is
/// always complete. Tests copy from it and never write to it.
fn prepared_bundle(states: bool) -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let parent = exe.parent().unwrap().join("dmls-claudine-bundle-fixtures");
    let key = format!("{:016x}", bundle_key(states));
    let prepared = parent.join(&key);
    if prepared.is_dir() {
        return prepared;
    }
    std::fs::create_dir_all(&parent).unwrap();
    let lock = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(parent.join(format!("{key}.lock")))
        .unwrap();
    lock.lock().unwrap();
    // A process that held the lock first has published it.
    if prepared.is_dir() {
        return prepared;
    }
    let building = tempfile::tempdir_in(&parent).unwrap();
    write_bundle(building.path(), states);
    std::fs::rename(building.keep(), &prepared).unwrap();
    prepared
}

/// Copies every file under `from` to the same path under `to`, as new files
/// (never hard links), so a test's edits stay in its own repository.
fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), &target).unwrap();
        }
    }
}

pub(crate) fn initialize_params(folder: &Path) -> Value {
    json!({
        "processId": null,
        "clientInfo": { "name": "Neovim", "version": "0.11.0" },
        "capabilities": {
            "general": { "positionEncodings": ["utf-16"] },
            "textDocument": {}
        },
        "workspaceFolders": [
            { "uri": url::Url::from_directory_path(folder).unwrap().as_str(), "name": "repo" }
        ]
    })
}

pub(crate) fn uri_of(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

pub(crate) fn open(session: &LspFixture<'_>, uri: &str, text: &str) {
    session.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": { "uri": uri, "languageId": "markdown", "version": 1, "text": text }
        }),
    );
}

/// Schema diagnostics (`dm.schema.*`) as `(instance path, message)` pairs.
fn schema_diagnostics(diagnostics: &[Value]) -> Vec<(String, String)> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["code"].as_str().is_some_and(|code| crate::common::matches_event_prefix(code, "dm.schema.")))
        .map(|diagnostic| {
            (
                diagnostic["data"]["instance_path"].as_str().unwrap_or_default().to_string(),
                diagnostic["message"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

/// Opens each `(path, text)` in one session and returns each document's
/// schema diagnostics, in order.
fn session_diagnostics(workspace: &LspWorkspace, fixture: &Fixture, documents: &[(&Path, &str)]) -> Vec<Vec<(String, String)>> {
    let mut session = LspFixture::start_unpresented(workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    let found = documents
        .iter()
        .map(|(path, text)| {
            let uri = uri_of(path);
            if path.extension().is_some_and(|extension| extension == "yaml") {
                crate::yaml_document_session::open(&session, &uri, text);
            } else {
                open(&session, &uri, text);
            }
            schema_diagnostics(&session.wait_for_diagnostics(&uri))
        })
        .collect();
    session.shutdown();
    found
}

/// A misspelled long-form parameter under `start` is reported at the action's
/// path with the offending key, from the trigger alone; the same text outside
/// the repository, where no registration applies, is not.
#[test]
fn a_misspelled_long_form_key_is_reported_under_start_without_a_schema_pointer() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::install_fresh(workspace.path());
    let text = "---\nstart: [{say: {txet: hi}}]\n---\n\nBody\n";
    let inside = fixture.document("typo.md", text);
    let outside = fixture.outside("typo.md", text);

    let found = session_diagnostics(&workspace, &fixture, &[(&inside, text), (&outside, text)]);
    let (inside_found, outside_found) = (&found[0], &found[1]);
    assert!(
        inside_found.iter().any(|(path, message)| path.starts_with("/start/0/say") && message.contains("txet")),
        "expected a diagnostic at /start/0/say naming txet: {inside_found:?}"
    );
    assert!(inside_found.iter().all(|(path, _)| path.starts_with("/start/")), "{inside_found:?}");
    assert!(outside_found.is_empty(), "no Claudine trigger applies outside the repository: {outside_found:?}");
}

/// A lifecycle document using every stack shape and all eleven linking keys.
const VALID_LIFECYCLE_DOCUMENT: &str = concat!(
        "---\n",
        "model: sonnet\n",
        "start:\n",
        "  - say: starting\n",
        "  - say: { text: hello, no_error: true }\n",
        "  - when: \"{{ true }}\"\n",
        "    then:\n",
        "      - info: branch\n",
        "    else:\n",
        "      warn: other\n",
        "  - stop\n",
        "success:\n",
        "  notify: done\n",
        "  when: \"{{ true }}\"\n",
        "failure:\n",
        "  - error: broke\n",
        "loop:\n",
        "  max: 3\n",
        "  until: \"{{ true }}\"\n",
        "  gate:\n",
        "    - info: gate\n",
        "name: linked\n",
        "allowed-tools: Read Grep\n",
        "tools: [Read, Grep]\n",
        "skills: [rust]\n",
        "license: MIT\n",
        "compatibility: { claude: \">=1\" }\n",
        "metadata: { owner: someone }\n",
        "user-invocable: true\n",
        "disable-model-invocation: false\n",
        "argument-hint: \"[msg]\"\n",
        "max_turns: 5\n",
        "---\n\nBody\n",
);

/// Both the Markdown state trigger and the installed YAML sequence kind
/// accept open data on their rows without an authored schema.
#[test]
fn sequence_documents_use_the_state_trigger_or_the_yaml_kind() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let states = "---\nsequence: [{name: draft, color: blue}]\n---\nReview.\n";
    let kinds = include_str!("../../../../claudine/lib/tests/fixtures/sequence-schema/example-containers-kinds.yaml");
    let step_data = include_str!("../../../../claudine/lib/tests/fixtures/sequence-schema/step-data.yaml");
    let states_path = fixture.document("states.md", states);
    let kinds_path = fixture.document("kinds.yaml", kinds);
    let step_data_path = fixture.document("step-data.yaml", step_data);

    let found = session_diagnostics(
        &workspace,
        &fixture,
        &[(&states_path, states), (&kinds_path, kinds), (&step_data_path, step_data)],
    );
    assert!(found[0].is_empty(), "states: {:?}", found[0]);
    assert!(found[1].is_empty(), "kinds: {:?}", found[1]);
    assert!(found[2].is_empty(), "step data: {:?}", found[2]);
}

/// A group's removed `execution` key is reported at the group, and a
/// sequence document's root `fail_fast` at the root, each naming the key and
/// its replacement.
#[test]
fn removed_sequence_keys_are_reported_at_their_paths() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let execution = include_str!("../../../../claudine/lib/tests/fixtures/sequence-schema/group-execution.yaml");
    let fail_fast = include_str!("../../../../claudine/lib/tests/fixtures/sequence-schema/root-fail-fast.yaml");
    let execution_path = fixture.document("execution.yaml", execution);
    let fail_fast_path = fixture.document("fail-fast.yaml", fail_fast);

    let found = session_diagnostics(&workspace, &fixture, &[(&execution_path, execution), (&fail_fast_path, fail_fast)]);
    assert!(
        found[0].iter().any(|(path, message)| path == "/sequence/0/group" && message.contains("execution")),
        "expected a diagnostic at /sequence/0/group naming execution: {:?}",
        found[0]
    );
    assert!(
        found[1].iter().any(|(path, message)| path.is_empty()
            && message == "key `fail_fast` has been removed; set fail_fast on a group object"),
        "expected the root's removed `fail_fast`: {:?}",
        found[1]
    );
}

/// A native number or boolean `sequence` is reported at `/sequence`, never
/// read as a reference; a list and written reference text raise nothing.
#[test]
fn a_scalar_sequence_source_is_reported_at_sequence() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let texts = [
        "---\nsequence: 42\n---\n\nBody\n",
        "---\nsequence: true\n---\n\nBody\n",
        "---\nsequence: []\n---\n\nBody\n",
        "---\nsequence: ./steps.yaml\n---\n\nBody\n",
    ];
    let paths: Vec<PathBuf> = texts.iter().enumerate().map(|(index, text)| fixture.document(&format!("s{index}.md"), text)).collect();
    let documents: Vec<(&Path, &str)> = paths.iter().map(PathBuf::as_path).zip(texts).collect();

    let found = session_diagnostics(&workspace, &fixture, &documents);
    for (index, value) in ["42", "true"].into_iter().enumerate() {
        let paths: Vec<&str> = found[index].iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(paths, ["/sequence"], "`sequence: {value}`: {:?}", found[index]);
    }
    assert!(found[2].is_empty(), "list: {:?}", found[2]);
    assert!(found[3].is_empty(), "reference: {:?}", found[3]);
}

/// A native number or boolean inline `prompt` is reported at `/prompt`, as
/// Claudine's inline runtime refuses it; prompt text, quoted digits included,
/// raises nothing.
#[test]
fn a_scalar_inline_prompt_is_reported_at_prompt() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let texts = [
        "---\nprompt: 42\n---\n\nBody\n",
        "---\nprompt: true\n---\n\nBody\n",
        "---\nprompt: hi\n---\n\nBody\n",
        "---\nprompt: \"42\"\n---\n\nBody\n",
    ];
    let paths: Vec<PathBuf> = texts.iter().enumerate().map(|(index, text)| fixture.document(&format!("p{index}.md"), text)).collect();
    let documents: Vec<(&Path, &str)> = paths.iter().map(PathBuf::as_path).zip(texts).collect();

    let found = session_diagnostics(&workspace, &fixture, &documents);
    for (index, value) in ["42", "true"].into_iter().enumerate() {
        let paths: Vec<&str> = found[index].iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(paths, ["/prompt"], "`prompt: {value}`: {:?}", found[index]);
    }
    assert!(found[2].is_empty(), "text: {:?}", found[2]);
    assert!(found[3].is_empty(), "quoted digits: {:?}", found[3]);
}

/// A valid lifecycle stack and all eleven linking keys raise no schema
/// diagnostic, and a wrongly typed linking key is rejected.
#[test]
fn lifecycle_stacks_and_linking_keys_are_typed_by_the_discovered_trigger() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let valid = VALID_LIFECYCLE_DOCUMENT;
    let mistyped = "---\nmodel: sonnet\nmax_turns: many\n---\n\nBody\n";
    let valid_path = fixture.document("valid.md", valid);
    let mistyped_path = fixture.document("mistyped.md", mistyped);

    let found = session_diagnostics(&workspace, &fixture, &[(&valid_path, valid), (&mistyped_path, mistyped)]);
    assert!(found[0].is_empty(), "{:?}", found[0]);
    assert!(found[1].iter().any(|(path, _)| path == "/max_turns"), "linking keys are typed: {:?}", found[1]);
}

/// The payload that types a document in the repository is the registered
/// bundle: no schema root holds a Claudine file, the payload declares the
/// events and linking keys, and the installed files are the effective
/// schema's dependencies.
#[test]
fn the_effective_schema_in_the_repository_is_the_registered_bundle() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::install_fresh(workspace.path());
    let valid = VALID_LIFECYCLE_DOCUMENT;
    let valid_path = fixture.document("valid.md", valid);

    let contexts = RepositoryContexts::new(fixture.snapshot());
    let resolution = contexts.for_document(&valid_path);
    let roots = SchemaRoots::for_document(resolution.context().expect("dmls context")).expect("schema roots");
    for root in roots.searched() {
        assert!(
            !root.path.join("composition.yaml").exists(),
            "no {:?} schema root holds a Claudine file: {}",
            root.kind,
            root.path.display()
        );
    }

    let uri: lsp_types::Uri = uri_of(&valid_path).parse().unwrap();
    let overlay = OverlayState::default()
        .for_document(&uri, valid, &valid_path, &DmlsConfig::default(), &[fixture.repo()], &resolution)
        .expect("overlay");
    let SchemaOutcome::Ready(Some(bundle)) = &overlay.schema else {
        panic!("the trigger yields an effective schema");
    };
    let properties = bundle.effective.json_schema["properties"].as_object().expect("properties");
    for key in LINKING_KEYS.iter().chain(&["initialize", "start", "blocked", "success", "failure", "finalize", "loop"]) {
        assert!(properties.contains_key(*key), "{key} is declared by the payload");
    }
    let dependencies: Vec<PathBuf> =
        bundle.effective.dependencies().iter().map(|path| canonicalize_simplified(path).unwrap()).collect();
    for name in ["composition.yaml", "shared.yaml", "lifecycle-events.yaml", "action.yaml", "linking.yaml"] {
        assert!(dependencies.contains(&fixture.bundle().join(name)), "{name}: {dependencies:?}");
    }
    assert!(dependencies.iter().all(|path| path.starts_with(fixture.bundle())), "{dependencies:?}");
}

/// The shared bundle is complete, selected again on a repeat, separate per
/// format, and never written through a test's private copy.
#[test]
fn a_prepared_bundle_is_complete_shared_and_copied_privately() {
    let read = |path: PathBuf| std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let plain = prepared_bundle(false);
    assert_eq!(prepared_bundle(false), plain, "a repeat selects the same directory");
    for (path, text) in bundle_files(false) {
        assert_eq!(read(plain.join(&path)), text, "{path} is staged byte for byte");
    }

    let states = prepared_bundle(true);
    assert_ne!(bundle_key(true), bundle_key(false));
    assert_ne!(states, plain, "each format has its own directory");
    assert!(read(states.join(MANIFEST_NAME)).contains("markdown-sequence-states: "));
    assert!(!read(plain.join(MANIFEST_NAME)).contains("markdown-sequence-states"));

    let (first, second) = (LspWorkspace::new(), LspWorkspace::new());
    let (edited, other) = (Fixture::new(first.path()), Fixture::new(second.path()));
    write(&edited.bundle().join("composition.yaml"), "edited\n");
    let original = BUNDLE.iter().find(|(name, _)| *name == "composition.yaml").unwrap().1;
    assert_eq!(read(other.bundle().join("composition.yaml")), original, "the other copy is untouched");
    assert_eq!(read(plain.join("schemas/composition.yaml")), original, "the shared bundle is untouched");
}

/// DMLS reads Claudine's schemas from its registration only: no dependency table of its
/// manifest names the `claudine` crate or a path into the Claudine area.
#[test]
fn dmls_has_no_claudine_dependency() {
    let manifest: toml::Table = toml::from_str(include_str!("../../Cargo.toml")).expect("Cargo.toml");
    let mut tables: Vec<(&str, &toml::Table)> = Vec::new();
    for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
        if let Some(table) = manifest.get(section).and_then(|value| value.as_table()) {
            tables.push((section, table));
        }
    }
    for target in manifest.get("target").and_then(|value| value.as_table()).into_iter().flat_map(|t| t.values()) {
        for section in ["dependencies", "dev-dependencies", "build-dependencies"] {
            if let Some(table) = target.get(section).and_then(|value| value.as_table()) {
                tables.push((section, table));
            }
        }
    }
    assert!(tables.iter().any(|(_, table)| table.contains_key("darkmatter")), "the walk read real dependency tables");
    for (section, table) in tables {
        for (name, spec) in table {
            let package = spec.get("package").and_then(|value| value.as_str()).unwrap_or(name);
            let path = spec.get("path").and_then(|value| value.as_str()).unwrap_or_default();
            assert!(!package.starts_with("claudine"), "{section}.{name}");
            assert!(!path.contains("claudine"), "{section}.{name} = {path}");
        }
    }
}


/// One editor request against a document opened in an editor session.
#[derive(Clone, Copy)]
pub(crate) enum Ask {
    /// Completion labels just past the needle.
    Complete,
    /// Hover Markdown at the start of the needle (empty when there is none).
    Hover,
}

/// Opens each `(name, text, needle, ask)` under the Claudine package in one
/// session, answers it, closes it, and returns the answers in order.
/// Documents named with an `outside/` prefix are written outside the
/// repository, where no registration applies.
pub(crate) fn editor_answers(cases: &[(&str, &str, &str, Ask)]) -> Vec<Vec<String>> {
    let located: Vec<(&str, &str, usize, Ask)> = cases
        .iter()
        .map(|(name, text, needle, ask)| {
            let start = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in {text:?}"));
            let offset = match ask {
                Ask::Complete => start + needle.len(),
                Ask::Hover => start,
            };
            (*name, *text, offset, *ask)
        })
        .collect();
    editor_answers_at(&located)
}

/// [`editor_answers`] with each request at an explicit byte offset, for a
/// document whose request position no unique needle names.
pub(crate) fn editor_answers_at(cases: &[(&str, &str, usize, Ask)]) -> Vec<Vec<String>> {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    // A host's presentation changes hover text, and no completion label.
    let hovers = cases.iter().any(|(.., ask)| matches!(ask, Ask::Hover));
    let start = if hovers { LspFixture::start_with_snapshot } else { LspFixture::start_unpresented };
    let mut session = start(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    let answers = cases
        .iter()
        .map(|&(name, text, offset, ask)| {
            let path = match name.strip_prefix("outside/") {
                Some(outside) => fixture.outside(outside, text),
                None => fixture.document(name, text),
            };
            let uri = uri_of(&path);
            open(&session, &uri, text);
            session.wait_for_diagnostics(&uri);
            let method = match ask {
                Ask::Complete => "textDocument/completion",
                Ask::Hover => "textDocument/hover",
            };
            let before = &text[..offset];
            let line = before.matches('\n').count();
            let character = offset - before.rfind('\n').map_or(0, |index| index + 1);
            let result = session
                .request(
                    method,
                    json!({ "textDocument": { "uri": uri }, "position": { "line": line, "character": character } }),
                )
                .result
                .unwrap_or(Value::Null);
            session.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri } }));
            match ask {
                Ask::Complete => {
                    let items = result.as_array().or_else(|| result["items"].as_array()).cloned().unwrap_or_default();
                    items.iter().map(|item| item["label"].as_str().unwrap_or_default().to_string()).collect()
                }
                Ask::Hover => vec![result["contents"]["value"].as_str().unwrap_or_default().to_string()],
            }
        })
        .collect();
    session.shutdown();
    answers
}

pub(crate) fn has(labels: &[String], label: &str) -> bool {
    labels.iter().any(|candidate| candidate == label)
}

/// Top-level, nested-parameter, lifecycle-item, and loop keys complete from
/// the trigger payloads; the same top-level text outside the repository,
/// where no registration applies, offers none of them.
#[test]
fn trigger_payload_keys_complete_without_a_schema() {
    let found = editor_answers(&[
        ("keys.md", "---\nprompt: hi\nmod:\n---\n", "mod", Ask::Complete),
        ("nested.md", "---\nprompt: hi\nstart:\n  - say:\n      te: null\n---\n", "      te", Ask::Complete),
        ("item.md", "---\nprompt: hi\nstart:\n  - sa\n---\n", "  - sa", Ask::Complete),
        ("loop.md", "---\nprompt: hi\nloop:\n  ma: null\n---\n", "  ma", Ask::Complete),
        ("outside/keys.md", "---\nprompt: hi\nmod:\n---\n", "mod", Ask::Complete),
    ]);
    let [top, nested, item, loop_keys, outside] = &found[..] else { panic!("{found:?}") };

    let mut top_sorted = top.clone();
    top_sorted.sort();
    assert_eq!(top_sorted, ["mode", "model"], "the payload keys starting `mod`");
    assert_eq!(nested, &["text"], "the long-form parameter of `say`");
    assert!(has(item, "say"), "{item:?}");
    assert!(item.iter().all(|label| label.starts_with("sa")), "only the verbs starting `sa`: {item:?}");
    assert!(has(loop_keys, "max"), "{loop_keys:?}");
    assert!(!has(loop_keys, "mode") && !has(loop_keys, "model"), "no top-level keys inside `loop`: {loop_keys:?}");
    assert!(!has(outside, "mode") && !has(outside, "model"), "no Claudine trigger applies outside the repository: {outside:?}");
}

/// An empty lifecycle item offers the action keys and the bare verbs, and an
/// empty enum or boolean value offers exactly its candidates.
#[test]
fn trigger_payload_items_and_values_complete_without_a_schema() {
    let found = editor_answers(&[
        ("union.md", "---\nprompt: hi\nstart:\n  - \n---\n", "  - ", Ask::Complete),
        ("mode.md", "---\nprompt: hi\nmode: \n---\n", "mode: ", Ask::Complete),
        ("interactive.md", "---\nprompt: hi\ninteractive: \n---\n", "interactive: ", Ask::Complete),
    ]);
    let [union, mode, interactive] = &found[..] else { panic!("{found:?}") };

    for label in ["say", "notify", "shell", "set", "when", "stop", "skip", "retry"] {
        assert!(has(union, label), "`{label}` among the item's alternatives: {union:?}");
    }
    assert!(!has(union, "prompt") && !has(union, "mode"), "no top-level keys inside an item: {union:?}");
    assert_eq!(mode, &["append", "replace"]);
    assert_eq!(interactive, &["true", "false"]);
}

/// Hover describes trigger-declared top-level, lifecycle-parameter, loop, and
/// linking properties.
#[test]
fn trigger_payload_properties_hover_without_a_schema() {
    let found = editor_answers(&[
        ("mode.md", "---\nprompt: hi\nmode: append\n---\n", "mode", Ask::Hover),
        ("text.md", "---\nprompt: hi\nstart:\n  - say:\n      text: hi\n---\n", "text", Ask::Hover),
        ("max.md", "---\nprompt: hi\nloop:\n  max: 3\n---\n", "max", Ask::Hover),
        ("turns.md", "---\nprompt: hi\nmax_turns: 3\n---\n", "max_turns", Ask::Hover),
    ]);
    let hovers: Vec<&str> = found.iter().map(|answer| answer[0].as_str()).collect();
    let [mode, text, max, turns] = hovers[..] else { panic!("{hovers:?}") };

    for expected in ["**`mode`**", "Type: **enum**", "_append_, _replace_", "appends to or replaces the provider's own"] {
        assert!(mode.contains(expected), "`{expected}` in {mode:?}");
    }
    // The single-verb item matches the communication category, named by its verbs.
    for expected in ["**`text`**", "Type: **string**", "Required", "matches alternative", "`say`, `speak`, `effect`, `message`, `notify`"] {
        assert!(text.contains(expected), "`{expected}` in {text:?}");
    }
    assert!(!text.contains("`shell`"), "only the communication alternative is named: {text:?}");
    for expected in ["**`max`**", "Type: **number**", "the most iterations to run"] {
        assert!(max.contains(expected), "`{expected}` in {max:?}");
    }
    for expected in ["**`max_turns`**", "Type: **number**", "the most agent turns the resource may take"] {
        assert!(turns.contains(expected), "`{expected}` in {turns:?}");
    }
}

/// `yolo` hovers as the provider's permission request that passes to called
/// documents and approves no shell command.
#[test]
fn yolo_hovers_as_a_provider_request_separate_from_shell_approval() {
    let found = editor_answers(&[("yolo.md", "---\nprompt: hi\nyolo: true\n---\n", "yolo", Ask::Hover)]);
    let hover = &found[0][0];
    for expected in [
        "**`yolo`**",
        "Type: **boolean**",
        "provider's native permission bypass",
        "passes to called documents",
        "Shell commands require separate approval",
    ] {
        assert!(hover.contains(expected), "`{expected}` in {hover:?}");
    }
}

/// A `yolo` value no boolean coercion accepts keeps its located schema
/// diagnostic; `yolo: true` has none.
#[test]
fn a_non_boolean_yolo_is_reported_at_yolo() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let valid = "---\nprompt: hi\nyolo: true\n---\n\nBody\n";
    let scalar = "---\nprompt: hi\nyolo: maybe\n---\n\nBody\n";
    let list = "---\nprompt: hi\nyolo: [true]\n---\n\nBody\n";
    let paths = [fixture.document("yolo-valid.md", valid), fixture.document("yolo-maybe.md", scalar), fixture.document("yolo-list.md", list)];
    let found = session_diagnostics(&workspace, &fixture, &[(&paths[0], valid), (&paths[1], scalar), (&paths[2], list)]);
    let [valid, scalar, list] = &found[..] else { panic!("{found:?}") };
    assert!(valid.is_empty(), "{valid:?}");
    for found in [scalar, list] {
        assert!(!found.is_empty() && found.iter().all(|(path, _)| path == "/yolo"), "{found:?}");
    }
}

/// An authored `$schema` that redeclares a trigger property wins that property
/// in completion and hover; the trigger's other properties are still offered.
#[test]
fn an_authored_redeclaration_wins_over_the_trigger_per_property() {
    let schema = "$schema:\n  mode: 'enum(fast, slow) -> the authored mode'\n";
    let found = editor_answers(&[
        ("values.md", &format!("---\n{schema}prompt: hi\nmode: \n---\n"), "\nmode: ", Ask::Complete),
        ("hover.md", &format!("---\n{schema}prompt: hi\nmode: fast\n---\n"), "mode: fast", Ask::Hover),
        ("other.md", &format!("---\n{schema}prompt: hi\ninteractive: \n---\n"), "interactive: ", Ask::Complete),
        ("keys.md", &format!("---\n{schema}prompt: hi\nmod:\n---\n"), "\nmod", Ask::Complete),
    ]);
    let [values, hover, other, keys] = &found[..] else { panic!("{found:?}") };

    assert_eq!(values, &["fast", "slow"], "the authored enum, not the trigger's");
    let hover = &hover[0];
    assert!(hover.contains("the authored mode") && hover.contains("_fast_, _slow_"), "{hover:?}");
    assert!(!hover.contains("append"), "the trigger's definition is replaced: {hover:?}");
    assert_eq!(other, &["true", "false"], "a trigger property the author did not redeclare");
    assert!(has(keys, "model"), "trigger keys are still offered: {keys:?}");
}

/// An expression naming an unset property the trigger payload declares is
/// not undeclared, as compose judges it; an undeclared name still is.
#[test]
fn a_trigger_declared_property_is_not_an_undeclared_expression_root() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let text = "---\nprompt: hi\n---\n\n{{ max_turns }} and {{ nowhere_declared }}\n";
    let path = fixture.document("roots.md", text);
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    let uri = uri_of(&path);
    open(&session, &uri, text);
    let diagnostics = session.wait_for_diagnostics(&uri);
    session.shutdown();

    let undeclared: Vec<&str> = diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.expression.undeclared_property"))
        .map(|diagnostic| diagnostic["message"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(undeclared.len(), 1, "{undeclared:?}");
    assert!(undeclared[0].contains("nowhere_declared"), "{undeclared:?}");
}

/// Criterion 13, diagnostics: under Darkmatter's baseline (outside the
/// repository that registers Claudine) `composed` is typed with the md profile and `start` is not;
/// a verb only another host provides passes, and a misspelled long-form key of
/// an md verb does not. Under Claudine's trigger `start` is typed and
/// `composed` is an error; the hover that explains it names `start`
/// ([`renamed_events_hover_with_the_claudine_name`]).
#[test]
fn md_and_claudine_type_their_own_event_names() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let outside = |name: &str, text: &str| (fixture.outside(name, text), text.to_string());
    let md_typo = outside("md-typo.md", "---\ncomposed: [{info: {txet: hi}}]\n---\n\nBody\n");
    let md_say = outside("md-say.md", "---\ncomposed: [{say: hi}, {info: hi}]\n---\n\nBody\n");
    let md_start = outside("md-start.md", "---\nstart: [{info: {txet: hi}}]\n---\n\nBody\n");
    let claudine_text = "---\nprompt: hi\ncomposed: [{info: hi}]\nstart: [{info: {txet: hi}}]\n---\n\nBody\n";
    let claudine = fixture.document("renamed.md", claudine_text);

    let found = session_diagnostics(
        &workspace,
        &fixture,
        &[
            (&md_typo.0, &md_typo.1),
            (&md_say.0, &md_say.1),
            (&md_start.0, &md_start.1),
            (&claudine, claudine_text),
        ],
    );
    let [typo, say, start, renamed] = &found[..] else { panic!("{found:?}") };
    assert!(
        typo.iter().any(|(path, message)| path.starts_with("/composed/0") && message.contains("txet")),
        "a misspelled `info` key under `composed` is a schema error: {typo:?}"
    );
    assert!(say.is_empty(), "`say` is untyped under the baseline and `info: hi` is valid: {say:?}");
    assert!(start.is_empty(), "the baseline does not type `start`: {start:?}");
    assert!(
        renamed.iter().any(|(path, _)| path == "/composed"),
        "`composed` is an error under Claudine's schema: {renamed:?}"
    );
    assert!(
        renamed.iter().any(|(path, message)| path.starts_with("/start/0") && message.contains("txet")),
        "`start` is typed under Claudine's schema: {renamed:?}"
    );
}

/// Criterion 13, completion: an md stack item under the baseline offers the
/// md verbs (`info`) and never a verb only another host provides (`say`);
/// `start` offers neither, since the baseline does not type it.
#[test]
fn baseline_stack_items_complete_md_verbs_only() {
    let found = editor_answers(&[
        ("outside/composed.md", "---\ncomposed:\n  - \n---\n", "  - ", Ask::Complete),
        ("outside/start.md", "---\nstart:\n  - \n---\n", "  - ", Ask::Complete),
    ]);
    let [composed, start] = &found[..] else { panic!("{found:?}") };
    for label in ["info", "stdout", "shell", "set", "stop"] {
        assert!(has(composed, label), "`{label}` among `composed`'s alternatives: {composed:?}");
    }
    for label in ["say", "retry", "notify", "proxy"] {
        assert!(!has(composed, label), "`{label}` is not offered under the baseline: {composed:?}");
    }
    assert!(!has(start, "info") && !has(start, "say"), "`start` is untyped under the baseline: {start:?}");
}

/// Criterion 13, guidance: under Claudine's trigger, the declaration that
/// rejects `composed` (and `failed`) names the Claudine event to write
/// instead, and hover shows it.
#[test]
fn renamed_events_hover_with_the_claudine_name() {
    let found = editor_answers(&[
        ("composed.md", "---\nprompt: hi\ncomposed: [{info: hi}]\n---\n", "composed", Ask::Hover),
        ("failed.md", "---\nprompt: hi\nfailed: [{info: hi}]\n---\n", "failed", Ask::Hover),
    ]);
    let [composed, failed] = &found[..] else { panic!("{found:?}") };
    assert!(composed[0].contains("`start`"), "{composed:?}");
    assert!(failed[0].contains("`blocked`"), "{failed:?}");
}

/// An inline document (Claudine's root-union payload, `inline-composition.yaml`)
/// keeps the declarations the agent-only control (`composition.yaml`, an
/// object payload) gets: a key every arm shares hovers with its declaration
/// in either branch, both branch keys complete, and a written branch key
/// leaves that branch's declarations, so its hover is never the other arm's
/// `null`.
#[test]
fn a_registered_root_union_keeps_its_editor_declarations() {
    let found = editor_answers(&[
        ("control.md", "---\nagent: claude\n---\n", "agent", Ask::Hover),
        ("prompt.md", "---\nprompt: hi\nagent: claude\n---\n", "agent", Ask::Hover),
        ("sections.md", "---\nsections:\n  Intro: hi\nagent: claude\n---\n", "agent", Ask::Hover),
        ("prompt-key.md", "---\nprompt: hi\nagent: claude\n---\n", "prompt", Ask::Hover),
        ("sections-key.md", "---\nsections:\n  Intro: hi\n---\n", "sections", Ask::Hover),
        ("branch-keys.md", "---\nprompt: hi\nsec:\npro:\n---\n", "sec", Ask::Complete),
        ("other-branch.md", "---\nsections:\n  Intro: hi\npro:\n---\n", "pro", Ask::Complete),
        ("shared-keys.md", "---\nsections:\n  Intro: hi\nage:\n---\n", "age", Ask::Complete),
        ("shared-value.md", "---\nsections:\n  Intro: hi\nmode: \n---\n", "mode: ", Ask::Complete),
    ]);
    let [control, prompt, sections, prompt_key, sections_key, branch, other, shared, value] = &found[..] else {
        panic!("{found:?}")
    };

    assert!(control[0].contains("the agent (provider) to run"), "agent-only control: {control:?}");
    assert_eq!(prompt, control, "the shared declaration, as the object payload gives it");
    assert_eq!(sections, control, "the shared declaration in the `sections` branch");
    assert!(prompt_key[0].contains("the prompt sent to the agent"), "{prompt_key:?}");
    assert!(!prompt_key[0].contains("has no `prompt`"), "the written branch, not the other arm's null: {prompt_key:?}");
    assert!(sections_key[0].contains("each key is a heading"), "{sections_key:?}");
    assert!(!sections_key[0].contains("has no `sections`"), "{sections_key:?}");
    assert!(has(branch, "sections"), "{branch:?}");
    assert!(has(other, "prompt"), "{other:?}");
    assert!(has(shared, "agent"), "{shared:?}");
    assert_eq!(value, &["append", "replace"]);
}

#[test]
fn markdown_states_reports_authored_null_action_and_missing_action() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let text = "---\nsequence:\n  - name: draft\n    shell: null\n---\n";
    let uri = uri_of(&fixture.document("states.md", text));
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    open(&session, &uri, text);
    let diagnostics = session.wait_for_diagnostics(&uri);
    let action = diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/not-allowed")).expect("row action");
    assert_eq!(action["range"]["start"], json!({"line": 3, "character": 4}));
    assert_eq!(action["data"]["detail"]["row"], 1);
    assert_eq!(action["data"]["detail"]["property"], "shell");
    assert_eq!(action["data"]["detail"]["name"], "draft");
    let event = &action["data"]["user_event"];
    assert_eq!(event["code"], "sequence/not-allowed");
    assert_eq!(event["detail"]["certain"], false);
    assert_eq!(event["detail"]["row"], 1);
    assert_eq!(event["detail"]["reason"], "markdown_row_action");
    assert_eq!(event["location"]["line"], 4);
    assert!(!event["message"].as_str().unwrap().contains("could not be prepared"));
    assert!(event["message"].as_str().unwrap().contains("Row 1 (draft) of this Markdown sequence"), "{event:#}");
    crate::common::assert_claimed("dmls.sequence_states", action);
    let missing = diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/missing")).expect("missing action");
    assert_eq!(missing["range"]["start"], json!({"line": 1, "character": 0}));
    assert_eq!(missing["data"]["user_event"]["detail"]["reason"], "markdown_sequence_without_action");
    assert!(missing["data"]["user_event"]["message"].as_str().unwrap().contains("has nothing to run for its rows"), "{missing:#}");
    crate::common::assert_claimed("dmls.sequence_states", missing);
    let empty = "---\nprompt: null\nsequence: []\n---\n";
    let uri = uri_of(&fixture.document("empty.md", empty));
    open(&session, &uri, empty);
    let diagnostics = session.wait_for_diagnostics(&uri);
    let missing = diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/missing")).expect("empty list still needs an action");
    assert_eq!(missing["range"]["start"], json!({"line": 2, "character": 0}));
    assert_eq!(missing["data"]["detail"]["property"], "sequence");
    assert!(diagnostics.iter().all(|d| d["data"]["user_event"]["detail"]["reason"] != "markdown_row_action"));
    session.shutdown();
}

fn edit(session: &LspFixture<'_>, uri: &str, text: &str) {
    session.notify("textDocument/didChange", json!({
        "textDocument": { "uri": uri, "version": 2 },
        "contentChanges": [{ "text": text }]
    }));
}

fn editor_items(session: &mut LspFixture<'_>, uri: &str, text: &str, before_cursor: &str) -> Vec<Value> {
    let end = text.find(before_cursor).unwrap() + before_cursor.len();
    let before = &text[..end];
    let line = before.bytes().filter(|&byte| byte == b'\n').count();
    let character = before.rsplit('\n').next().unwrap().len();
    let response = session.request("textDocument/completion", json!({
        "textDocument": { "uri": uri }, "position": { "line": line, "character": character }
    }));
    let result = response.result.unwrap();
    result.get("items").unwrap_or(&result).as_array().unwrap().clone()
}

#[test]
fn markdown_states_observes_a_list_and_retires_stale_findings_after_an_unsaved_change() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let bad = "kind: list\nlist:\n  - name: draft\n    shell: null\n";
    let good = "kind: list\nlist:\n  - name: draft\n    heading: Review\n";
    let source_path = fixture.document("rows.yaml", bad);
    let source = uri_of(&source_path);
    let content = "---\nsequence: ./rows.yaml\n---\nReview {{ seq.name }}.\n";
    let owner = uri_of(&fixture.document("owner.md", content));
    let mut session = LspFixture::start_with_slot_options(&workspace, fixture.snapshot(), true, None, None);
    session.initialize(initialize_params(&fixture.repo()));
    session.notify("textDocument/didOpen", json!({
        "textDocument": { "uri": source, "version": 1, "languageId": "yaml", "text": bad }
    }));
    open(&session, &owner, content);
    session.release_slot_job();
    while !session.wait_for_slot_prepared() {
        session.release_slot_job();
    }
    session.flush_server();
    let referred = session.wait_for_diagnostics(&owner);
    let primary = session.wait_for_diagnostics(&source);
    let action = |diagnostics: &[Value]| diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/not-allowed")).cloned();
    let referred = action(&referred).expect("referral");
    let primary = action(&primary).expect("source");
    assert_eq!(referred["data"], primary["data"]);
    assert_eq!(referred["range"]["start"], json!({"line": 1, "character": 0}));
    assert_eq!(referred["relatedInformation"][0]["location"]["uri"], source);
    assert_eq!(primary["range"]["start"], json!({"line": 3, "character": 4}));
    assert_eq!(primary["relatedInformation"][0]["location"]["uri"], owner);

    edit(&session, &source, good);
    session.flush_server();
    assert!(action(&session.wait_for_diagnostics(&owner)).is_none(), "the old observation is withdrawn");
    session.release_slot_job();
    while !session.wait_for_slot_prepared() {
        session.release_slot_job();
    }
    session.flush_server();
    assert!(action(&session.wait_for_diagnostics(&owner)).is_none(), "the current buffer has no action");
    let items = editor_items(&mut session, &owner, content, "{{ seq.");
    assert!(items.iter().any(|item| item["label"] == "seq.heading"), "{items:?}");
    assert_eq!(std::fs::read_to_string(source_path).unwrap(), bad);
    session.shutdown();
}

#[test]
fn markdown_states_diagnostics_follow_yaml_dispatch_and_keep_selected_data_raw() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let list = fixture.document("rows.yaml", "kind: list\ntemplate: { shell: null }\nlist: [{name: draft}]\n");
    let yaml = "sequence: [{name: step, prompt: ./rows.yaml}]\n";
    let markdown = "---\nsequence: './rows.yaml -> list'\n---\nReview.\n";
    let yaml_owner = uri_of(&fixture.document("owner.yaml", yaml));
    let markdown_owner = uri_of(&fixture.document("owner.md", markdown));
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    session.notify("textDocument/didOpen", json!({
        "textDocument": { "uri": yaml_owner, "version": 1, "languageId": "yaml", "text": yaml }
    }));
    let diagnostics = session.wait_for_diagnostics(&yaml_owner);
    let finding = diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/not-allowed")).expect("list dispatch");
    assert_eq!(finding["data"]["detail"]["property"], "sequence[0].prompt");
    assert_eq!(finding["relatedInformation"][0]["location"]["uri"], uri_of(&list));
    assert_eq!(finding["data"]["user_event"]["detail"]["reason"], "list_not_runnable");
    assert!(finding["data"]["user_event"]["message"].as_str().unwrap().contains("cannot run as an executable"), "{finding:#}");
    crate::common::assert_claimed("dmls.sequence_states", finding);

    open(&session, &markdown_owner, markdown);
    while !session.wait_for_slot_prepared() {}
    session.flush_server();
    assert!(session.wait_for_diagnostics(&markdown_owner).iter().all(|d| !crate::common::matches_event_code(d, "sequence/not-allowed")));
    session.shutdown();
}

#[test]
fn markdown_states_completes_declared_template_and_observed_state_fields() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let markdown = "---\n$state: {heading: string}\ntemplate: {slug: ready}\nsequence:\n  - name: draft\n    color: blue\n  - name: final\n    placeholder: true\n---\nReview.\n";
    let uri = uri_of(&fixture.document("states.md", markdown));
    let yaml = "kind: sequence\nsequence:\n  - name: draft\n    shell: echo draft\n";
    let yaml_uri = uri_of(&fixture.document("tasks.yaml", yaml));
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    open(&session, &uri, markdown);
    let items = editor_items(&mut session, &uri, markdown, "name: final\n    ");
    for key in ["heading", "slug", "color"] {
        assert!(items.iter().any(|item| item["label"] == key), "{key}: {items:?}");
    }
    assert!(items.iter().all(|item| item["label"] != "shell"));
    session.notify("textDocument/didOpen", json!({
        "textDocument": { "uri": yaml_uri, "version": 1, "languageId": "yaml", "text": yaml }
    }));
    let items = editor_items(&mut session, &yaml_uri, yaml, "name: draft\n    ");
    assert!(items.iter().any(|item| item["label"] == "prompt"), "{items:?}");
    session.shutdown();
}

#[test]
fn markdown_states_types_lifecycle_detail_and_leaves_computed_rows_unavailable() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let content = "---\nsequence: '{{ runtime_rows }}'\nfailure:\n  - when: \"err.code == 'sequence/not-allowed'\"\n    then:\n      - warn: '{{ err.detail.row }} {{ err.detail.not_a_field }}'\n---\nReview.\n";
    let uri = uri_of(&fixture.document("computed.md", content));
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    open(&session, &uri, content);
    let diagnostics = session.wait_for_diagnostics(&uri);
    assert!(diagnostics.iter().any(|d| crate::common::matches_event_code(d, "expression/unknown")
        && d["data"]["user_event"]["detail"]["reason"] == "undeclared_event_member"
        && d["data"]["user_event"]["detail"]["name"] == "err.detail.not_a_field"), "{diagnostics:#?}");
    assert!(diagnostics.iter().all(|d| !crate::common::matches_event_code(d, "sequence/not-allowed")
        && d["data"]["user_event"]["detail"]["reason"] != "unknown_error_code"));
    let items = editor_items(&mut session, &uri, content, "err.detail.");
    let row = items.iter().find(|item| item["label"] == "err.detail.row").expect("typed row detail");
    assert!(row["detail"].as_str().unwrap().starts_with("number(integer) | null"), "{row}");
    let items = editor_items(&mut session, &uri, content, "'sequence/not-");
    assert!(items.iter().any(|item| item["label"] == "sequence/not-allowed"), "{items:?}");
    session.shutdown();
}

#[test]
fn markdown_states_projects_a_literal_map_action_at_the_operator() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let file = fixture.document("rows.yaml", "kind: list\nlist:\n  - name: draft\n    instruction: null\n");
    let source_line = "sequence: './rows.yaml -> list::map(instruction, shell)'";
    let content = format!("---\n{source_line}\n---\nReview.\n");
    let owner = fixture.document("projection.md", &content);
    let uri = uri_of(&owner);
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    open(&session, &uri, &content);
    while !session.wait_for_slot_prepared() {}
    session.flush_server();
    let diagnostics = session.wait_for_diagnostics(&uri);
    let finding = diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/not-allowed")).expect("projected action");
    assert_eq!(finding["range"]["start"], json!({"line": 1, "character": source_line.find("::").unwrap()}));
    assert_eq!(finding["data"]["detail"]["property"], "shell");
    assert_eq!(finding["data"]["detail"]["row"], 1);
    assert_eq!(finding["relatedInformation"][0]["location"]["uri"], uri_of(&file));
    assert_eq!(finding["relatedInformation"][0]["location"]["range"]["start"], json!({"line": 2, "character": 4}));
    session.shutdown();
}

#[test]
fn markdown_states_observes_all_authored_actions_without_evaluating_templates() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let rows = include_str!("../../../../claudine/cli/tests/fixtures/sequence-states/forbidden-actions.yaml");
    let source_path = fixture.document("rows.yaml", rows);
    let source = uri_of(&source_path);
    let content = "---\nagent: goose\nsequence: ./rows.yaml\ninitialize: [{append_line: [effects.log, initialized]}]\n---\nReview {{ seq.name }}.\n";
    let owner_path = fixture.document("run.md", content);
    let owner = uri_of(&owner_path);
    let mut session = LspFixture::start_with_slot_options(&workspace, fixture.snapshot(), true, None, None);
    session.initialize(initialize_params(&fixture.repo()));
    session.notify("textDocument/didOpen", json!({
        "textDocument": { "uri": source, "version": 1, "languageId": "yaml", "text": rows }
    }));
    open(&session, &owner, content);
    session.release_slot_job();
    while !session.wait_for_slot_prepared() {
        session.release_slot_job();
    }
    session.flush_server();

    let primary = session.wait_for_diagnostics(&source);
    let referred = session.wait_for_diagnostics(&owner);
    let matching = |records: Vec<Value>| records.into_iter()
        .filter(|record| crate::common::matches_event_code(record, "sequence/not-allowed"))
        .collect::<Vec<_>>();
    let primary = matching(primary);
    let referred = matching(referred);
    assert_eq!(primary.len(), 4, "{primary:#?}");
    assert_eq!(referred.len(), 4, "{referred:#?}");
    for (property, line, character, row, name) in [
        ("shell", 2, 2, Value::Null, Value::Null),
        ("prompt", 3, 2, Value::Null, Value::Null),
        ("task", 6, 4, json!(1), json!("draft")),
        ("group", 7, 4, json!(1), json!("draft")),
    ] {
        let action = primary.iter().find(|d| d["data"]["detail"]["property"] == property).unwrap();
        let reference = referred.iter().find(|d| d["data"]["detail"]["property"] == property).unwrap();
        assert_eq!(action["data"], reference["data"]);
        let event = &action["data"]["user_event"];
        assert_eq!(event["detail"]["certain"], false);
        assert_eq!(event["location"]["line"], line + 1);
        for (key, value) in [("row", &row), ("name", &name)] {
            if value.is_null() { assert!(event["detail"].get(key).is_none(), "unknown {key}: {event}"); }
            else { assert_eq!(&event["detail"][key], value); }
        }
        assert!(!event["message"].as_str().unwrap().contains("could not be prepared"));
        assert_eq!(action["data"]["detail"], json!({
            "document": owner_path.to_string_lossy().replace('\\', "/"),
            "source": source_path.to_string_lossy().replace('\\', "/"),
            "property": property, "row": row, "name": name,
        }));
        let primary_start = json!({"line": line, "character": character});
        let owner_start = json!({"line": 2, "character": 0});
        assert_eq!(action["range"]["start"], primary_start);
        assert_eq!(reference["range"]["start"], owner_start);
        let primary_location = &action["relatedInformation"][0]["location"];
        assert_eq!(primary_location["uri"], owner);
        assert_eq!(primary_location["range"]["start"], owner_start);
        let referred_location = &reference["relatedInformation"][0]["location"];
        assert_eq!(referred_location["uri"], source);
        assert_eq!(referred_location["range"]["start"], primary_start);
    }
    assert!(!owner_path.with_file_name("effects.log").exists());
    session.shutdown();
}

fn selected_states_missing_action(source: &str) {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    fixture.document("rows.yaml", "kind: list\nlist: [{name: draft, heading: Review}]\n");
    let content = format!("---\nsequence: '{source}'\n---\n");
    let uri = uri_of(&fixture.document("owner.md", &content));
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    open(&session, &uri, &content);
    if source == "./rows.yaml" {
        while !session.wait_for_slot_prepared() {}
        session.flush_server();
    }
    let diagnostics = session.wait_for_diagnostics(&uri);
    let missing = diagnostics.iter().find(|d| crate::common::matches_event_code(d, "sequence/missing"))
        .unwrap_or_else(|| panic!("missing action for {source}: {diagnostics:?}"));
    assert_eq!(missing["range"]["start"], json!({"line": 1, "character": 0}));
    assert_eq!(missing["data"]["detail"]["property"], "sequence");
    assert!(diagnostics.iter().all(|d| d["data"]["user_event"]["detail"]["reason"] != "list_not_runnable"));
    session.shutdown();
}

fn selected_states_observation(source: &str, expected_name: Value) {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    let bad = "kind: list\nlist:\n  - name: draft\n    heading: Review\n    shell: null\nother: [{name: ignored, task: ./ignored.yaml}]\n";
    let good = "kind: list\nlist:\n  - name: draft\n    heading: Review\nother: [{name: ignored, task: ./ignored.yaml}]\n";
    let source_path = fixture.document("rows.yaml", bad);
    let source_uri = uri_of(&source_path);
    let content = format!("---\nsequence: '{source}'\n---\nReview {{{{ seq.name }}}}.\n");
    let owner_path = fixture.document("owner.md", &content);
    let owner = uri_of(&owner_path);
    let mut session = LspFixture::start_with_slot_options(&workspace, fixture.snapshot(), true, None, None);
    session.initialize(initialize_params(&fixture.repo()));
    session.notify("textDocument/didOpen", json!({
        "textDocument": { "uri": source_uri, "version": 1, "languageId": "yaml", "text": bad }
    }));
    open(&session, &owner, &content);
    session.release_slot_job();
    while !session.wait_for_slot_prepared() {
        session.release_slot_job();
    }
    session.flush_server();
    let diagnostics = session.wait_for_diagnostics(&owner);
    let actions: Vec<_> = diagnostics.iter().filter(|d| crate::common::matches_event_code(d, "sequence/not-allowed")).collect();
    assert_eq!(actions.len(), 1, "selected rows only: {diagnostics:?}");
    let action = actions[0];
    assert_eq!(action["data"]["detail"], json!({
        "document": owner_path.to_string_lossy().replace('\\', "/"),
        "source": source_path.to_string_lossy().replace('\\', "/"),
        "property": "shell", "row": 1, "name": expected_name,
    }));
    assert_eq!(action["range"]["start"], json!({"line": 1, "character": 0}));
    assert_eq!(action["relatedInformation"][0]["location"]["uri"], source_uri);
    assert_eq!(action["relatedInformation"][0]["location"]["range"]["start"], json!({"line": 4, "character": 4}));
    assert!(diagnostics.iter().all(|d| d["data"]["user_event"]["detail"]["reason"] != "list_not_runnable"));

    edit(&session, &source_uri, good);
    session.flush_server();
    assert!(session.wait_for_diagnostics(&owner).iter().all(|d| !crate::common::matches_event_code(d, "sequence/not-allowed")));
    let items = editor_items(&mut session, &owner, &content, "{{ seq.");
    assert!(items.iter().all(|item| item["label"] != "seq.heading"), "stale fields are withdrawn: {items:?}");
    session.release_slot_job();
    while !session.wait_for_slot_prepared() {
        session.release_slot_job();
    }
    session.flush_server();
    let diagnostics = session.wait_for_diagnostics(&owner);
    assert!(diagnostics.iter().all(|d| !crate::common::matches_event_code(d, "sequence/not-allowed") && !crate::common::matches_event_code(d, "sequence/missing")));
    let items = editor_items(&mut session, &owner, &content, "{{ seq.");
    assert!(items.iter().any(|item| item["label"] == "seq.heading"), "observed field for {source}: {items:?}");
    assert!(items.iter().all(|item| item["label"] != "seq.shell" && item["label"] != "seq.task"));
    assert_eq!(std::fs::read_to_string(source_path).unwrap(), bad);
    session.shutdown();
}

macro_rules! selected_state_controls {
    ($($missing:ident, $observed:ident, $source:literal, $name:expr;)*) => {$(
        #[test]
        fn $missing() {
            selected_states_missing_action($source);
        }

        #[test]
        fn $observed() {
            selected_states_observation($source, $name);
        }
    )*};
}

selected_state_controls! {
    markdown_states_whole_list_missing_action, markdown_states_whole_list_observation,
        "./rows.yaml", json!("draft");
    markdown_states_offset_missing_action, markdown_states_offset_observation,
        "./rows.yaml -> list", json!("draft");
    markdown_states_map_missing_action, markdown_states_map_observation,
        "./rows.yaml -> list::map(name, label)", Value::Null;
    markdown_states_name_missing_action, markdown_states_name_observation,
        "./rows.yaml -> list::name(name)", json!("draft");
    markdown_states_template_missing_action, markdown_states_template_observation,
        "./rows.yaml -> list::template(name)", Value::Null;
    markdown_states_template_shell_marker_missing_action, markdown_states_template_shell_marker_observation,
        "./rows.yaml -> list::template(name + \"$(suffix)\")", Value::Null;
    markdown_states_template_expression_marker_missing_action, markdown_states_template_expression_marker_observation,
        "./rows.yaml -> list::template(name + \"{{ suffix }}\")", Value::Null;
    markdown_states_template_computed_name_missing_action, markdown_states_template_computed_name_observation,
        "./rows.yaml -> list::template(replace(name, name, runtime_suffix))", Value::Null;
}

fn unavailable_selected_states(source: &str) {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::with_sequence_states(workspace.path());
    fixture.document("rows.yaml", "kind: list\nlist: [{name: draft, heading: Review, shell: null}]\n");
    let content = format!("---\nsequence: '{source}'\n---\nReview {{{{ seq.name }}}}.\n");
    let uri = uri_of(&fixture.document("owner.md", &content));
    let mut session = LspFixture::start_unpresented(&workspace, fixture.snapshot());
    session.initialize(initialize_params(&fixture.repo()));
    open(&session, &uri, &content);
    session.flush_server();
    let diagnostics = session.wait_for_diagnostics(&uri);
    assert!(diagnostics.iter().all(|d| !crate::common::matches_event_code(d, "sequence/not-allowed") && !crate::common::matches_event_code(d, "sequence/missing")), "{source}: {diagnostics:?}");
    let items = editor_items(&mut session, &uri, &content, "{{ seq.");
    assert!(items.iter().all(|item| item["label"] != "seq.heading"), "unavailable rows for {source}: {items:?}");
    session.shutdown();
}

macro_rules! unavailable_selected_state_controls {
    ($($test:ident, $source:literal;)*) => {$(
        #[test]
        fn $test() {
            unavailable_selected_states($source);
        }
    )*};
}

unavailable_selected_state_controls! {
    markdown_states_template_empty_suffix_is_unavailable, "./rows.yaml -> list::template()";
    markdown_states_template_unclosed_suffix_is_unavailable, "./rows.yaml -> list::template(name";
    markdown_states_template_trailing_suffix_is_unavailable, "./rows.yaml -> list::template(name)::name(name)";
    markdown_states_template_computed_file_is_unavailable, "./{{ rows }}.yaml -> list::template(name)";
    markdown_states_template_computed_offset_is_unavailable, "./rows.yaml -> {{ selection }}::template(name)";
}

/// A document the registered `claudine` host runs as a prompt reports a
/// required, non-`eager` property's absence only as an
/// `output/required-property` warning at its `$schema` declaration, never as
/// a generic missing property; ordinary Markdown and a sequence container
/// keep the generic report.
mod required_property {
    use super::*;
    use crate::union_item_editor::position;

    const FINDING: &str = "output/required-property";
    const MISSING: &str = "parameters/missing";

    /// Opens each `(path, text)` in one session, with strict schema
    /// diagnostics when `strict`, and returns every diagnostic each published.
    fn published(workspace: &LspWorkspace, fixture: &Fixture, strict: bool, documents: &[(&Path, &str)]) -> Vec<Vec<Value>> {
        if strict {
            write(&fixture.repo().join(".dmls.toml"), "[schema]\nstrict = true\n");
        }
        let mut session = LspFixture::start_unpresented(workspace, fixture.snapshot());
        session.initialize(initialize_params(&fixture.repo()));
        let found = documents
            .iter()
            .map(|(path, text)| {
                let uri = uri_of(path);
                open(&session, &uri, text);
                session.wait_for_diagnostics(&uri)
            })
            .collect();
        session.shutdown();
        found
    }

    /// The diagnostics whose classified event is `code`.
    fn coded<'d>(diagnostics: &'d [Value], code: &str) -> Vec<&'d Value> {
        diagnostics.iter().filter(|diagnostic| diagnostic["data"]["user_event"]["code"] == code).collect()
    }

    /// The LSP range of the first `needle` in `text`.
    fn range_of(text: &str, needle: &str) -> Value {
        let at = text.find(needle).unwrap_or_else(|| panic!("`{needle}` in {text:?}"));
        json!({ "start": position(text, at), "end": position(text, at + needle.len()) })
    }

    /// Writes each `(name, text)` as a prompt document and returns the paths.
    fn documents(fixture: &Fixture, texts: &[(&str, &str)]) -> Vec<PathBuf> {
        texts.iter().map(|(name, text)| fixture.document(name, text)).collect()
    }

    fn pairs<'t>(paths: &'t [PathBuf], texts: &[(&str, &'t str)]) -> Vec<(&'t Path, &'t str)> {
        paths.iter().map(PathBuf::as_path).zip(texts.iter().map(|(_, text)| *text)).collect()
    }

    const DEFERRED: &str = "---\n$schema:\n  ticket: string(required)\nagent: claude\n---\n\nBody\n";

    /// The one finding is a warning at the declared key, with the
    /// registered message and typed detail, and strict mode adds no generic
    /// missing-property report beside it.
    #[test]
    fn required_property_compose_prompt_warns_once_at_the_declaration() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let texts = [("deferred.md", DEFERRED)];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, true, &pairs(&paths, &texts));

        let findings = coded(&found[0], FINDING);
        assert_eq!(findings.len(), 1, "{:#?}", found[0]);
        let finding = findings[0];
        assert_eq!(finding["severity"], 2, "a warning: {finding:#?}");
        assert_eq!(finding["code"], FINDING, "{finding:#?}");
        assert_eq!(finding["range"], range_of(DEFERRED, "ticket"), "{finding:#?}");
        let event = &finding["data"]["user_event"];
        assert_eq!(event["detail"]["property"], "ticket", "{event:#?}");
        assert_eq!(event["detail"]["problem"], "missing", "{event:#?}");
        assert_eq!(event["detail"]["certainty"], "possible", "{event:#?}");
        assert!(finding["message"].as_str().is_some_and(|message| message.contains("`ticket`")), "{finding:#?}");
        assert!(coded(&found[0], MISSING).is_empty(), "no generic missing report: {:#?}", found[0]);
    }

    /// A `start` writer or an authored value satisfies the property, and no
    /// generic report replaces the finding.
    #[test]
    fn required_property_is_quiet_when_satisfied() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let texts = [
            ("writer.md", "---\n$schema:\n  ticket: string(required)\nagent: claude\nstart:\n  - set: { ticket: T-1 }\n---\n\nBody\n"),
            ("value.md", "---\n$schema:\n  ticket: string(required)\nagent: claude\nticket: T-1\n---\n\nBody\n"),
        ];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, true, &pairs(&paths, &texts));

        for ((name, _), diagnostics) in texts.iter().zip(&found) {
            assert!(coded(diagnostics, FINDING).is_empty(), "{name}: {diagnostics:#?}");
            assert!(coded(diagnostics, MISSING).is_empty(), "{name}: {diagnostics:#?}");
        }
    }

    /// A `start` write to a union's discriminant keeps the arm it can select,
    /// so the other arm's requirement is not reported; without the write it
    /// is.
    #[test]
    fn required_property_keeps_an_arm_a_start_write_can_select() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let union = "---\n$schema:\n  - mode: literal(a)\n    revision: string(required)\n  - mode: literal(b)\n    note: string\nagent: claude\nmode: a\n";
        let written = format!("{union}start:\n  - set: {{ mode: b }}\n---\n\nBody\n");
        let unwritten = format!("{union}---\n\nBody\n");
        let texts = [("written.md", written.as_str()), ("unwritten.md", unwritten.as_str())];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, false, &pairs(&paths, &texts));

        assert!(coded(&found[0], FINDING).is_empty(), "arm b stays viable: {:#?}", found[0]);
        let control = coded(&found[1], FINDING);
        assert_eq!(control.len(), 1, "arm a alone demands `revision`: {:#?}", found[1]);
        assert_eq!(control[0]["data"]["user_event"]["detail"]["property"], "revision", "{:#?}", control[0]);
    }

    /// An absent `eager` input is the caller's to supply: one generic
    /// missing-property warning, never an error, and no completion finding.
    #[test]
    fn required_property_absent_eager_input_is_advisory() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let text = "---\n$schema:\n  spec: string(required; eager)\nagent: claude\n---\n\nBody\n";
        let texts = [("eager.md", text)];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, true, &pairs(&paths, &texts));

        let missing = coded(&found[0], MISSING);
        assert_eq!(missing.len(), 1, "{:#?}", found[0]);
        assert_eq!(missing[0]["severity"], 2, "advisory: {:#?}", missing[0]);
        assert!(missing[0]["message"].as_str().is_some_and(|message| message.contains("spec")), "{:#?}", missing[0]);
        assert!(coded(&found[0], FINDING).is_empty(), "{:#?}", found[0]);
    }

    /// An inline prompt whose authored `prompt` names the property exactly
    /// leaves it to the agent; one that does not is warned.
    #[test]
    fn required_property_inline_prompt_follows_its_exact_mention() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let mentioned = "---\n$schema:\n  ticket: string(required)\nprompt: Set the ticket from the page.\n---\n\nBody\n";
        let unmentioned = "---\n$schema:\n  ticket: string(required)\nprompt: Review the page; tickets are elsewhere.\n---\n\nBody\n";
        let texts = [("mentioned.md", mentioned), ("unmentioned.md", unmentioned)];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, false, &pairs(&paths, &texts));

        assert!(coded(&found[0], FINDING).is_empty(), "{:#?}", found[0]);
        let findings = coded(&found[1], FINDING);
        assert_eq!(findings.len(), 1, "{:#?}", found[1]);
        assert_eq!(findings[0]["severity"], 2, "{:#?}", findings[0]);
        assert_eq!(findings[0]["range"], range_of(unmentioned, "ticket"), "{:#?}", findings[0]);
    }

    /// A property declared in a referenced schema file is reported at the
    /// `$schema` reference and related to its key in that file.
    #[test]
    fn required_property_in_a_linked_schema_relates_its_declaration() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let schema = "$schema:\n  ticket: string(required)\n";
        let schema_path = fixture.document("ticket.schema.yaml", schema);
        let text = "---\n$schema: ./ticket.schema.yaml\nagent: claude\n---\n\nBody\n";
        let texts = [("linked.md", text)];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, true, &pairs(&paths, &texts));

        let findings = coded(&found[0], FINDING);
        assert_eq!(findings.len(), 1, "{:#?}", found[0]);
        assert_eq!(findings[0]["range"], range_of(text, "./ticket.schema.yaml"), "{:#?}", findings[0]);
        let related = findings[0]["relatedInformation"].as_array().expect("a related declaration");
        assert_eq!(related.len(), 1, "{related:#?}");
        let canonical = canonicalize_simplified(&schema_path).unwrap();
        assert_eq!(related[0]["location"]["uri"], uri_of(&canonical), "{related:#?}");
        assert_eq!(related[0]["location"]["range"], range_of(schema, "ticket"), "{related:#?}");
        assert!(coded(&found[0], MISSING).is_empty(), "{:#?}", found[0]);
    }

    /// The nth (0-based) occurrence of `needle` in `text` as an LSP range.
    fn nth_range_of(text: &str, needle: &str, nth: usize) -> Value {
        let at = text.match_indices(needle).nth(nth).unwrap_or_else(|| panic!("`{needle}` #{nth} in {text:?}")).0;
        json!({ "start": position(text, at), "end": position(text, at + needle.len()) })
    }

    /// Each `$schema` shape places the finding at the supporting
    /// declaration: the alternative's key in a root union (never the whole
    /// collection), the alternative's own reference in a sequence of
    /// references, and the reference to a file whose root is a union, each
    /// reference related to its key in that file.
    #[test]
    fn required_property_union_and_reference_shapes_locate_the_declaration() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let a = "$schema:\n  mode: literal(a)\n  note: string\n";
        let b = "$schema:\n  mode: literal(b)\n  ticket: string(required)\n";
        let union = "$schema:\n  - mode: literal(a)\n    note: string\n  - mode: literal(b)\n    ticket: string(required)\n";
        let b_path = fixture.document("b.yaml", b);
        fixture.document("a.yaml", a);
        let union_path = fixture.document("union.yaml", union);
        let root_union =
            "---\nagent: claude\n$schema:\n  - mode: literal(a)\n    ticket: string(required)\n  - mode: literal(b)\n    note: string\nmode: a\n---\n\nBody\n";
        let references = "---\nagent: claude\n$schema: [./a.yaml, ./b.yaml]\nmode: b\n---\n\nBody\n";
        let referenced_union = "---\nagent: claude\n$schema: ./union.yaml\nmode: b\n---\n\nBody\n";
        let texts = [("root-union.md", root_union), ("references.md", references), ("referenced-union.md", referenced_union)];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, false, &pairs(&paths, &texts));

        // (case, range, related (file, file text))
        let expected = [
            ("root union", nth_range_of(root_union, "ticket", 0), None),
            ("references", range_of(references, "./b.yaml"), Some((&b_path, b))),
            ("referenced union", range_of(referenced_union, "./union.yaml"), Some((&union_path, union))),
        ];
        for ((case, range, related), diagnostics) in expected.into_iter().zip(&found) {
            let findings = coded(diagnostics, FINDING);
            assert_eq!(findings.len(), 1, "{case}: {diagnostics:#?}");
            assert_eq!(findings[0]["range"], range, "{case}: {:#?}", findings[0]);
            match related {
                None => assert!(findings[0]["relatedInformation"].is_null(), "{case}: {:#?}", findings[0]),
                Some((file, file_text)) => {
                    let related = findings[0]["relatedInformation"].as_array().expect("a related declaration");
                    assert_eq!(related.len(), 1, "{case}: {related:#?}");
                    let canonical = canonicalize_simplified(file).unwrap();
                    assert_eq!(related[0]["location"]["uri"], uri_of(&canonical), "{case}: {related:#?}");
                    assert_eq!(related[0]["location"]["range"], range_of(file_text, "ticket"), "{case}: {related:#?}");
                }
            }
        }
    }

    /// Ordinary Markdown and a sequence container are no prompt: strict mode
    /// keeps their generic missing-property error and adds no finding.
    #[test]
    fn required_property_controls_keep_the_generic_report() {
        let workspace = LspWorkspace::new();
        let fixture = Fixture::new(workspace.path());
        let texts = [
            ("notes.md", "---\n$schema:\n  ticket: string(required)\ntitle: Notes\n---\n\nBody\n"),
            ("container.md", "---\n$schema:\n  ticket: string(required)\nsequence: []\n---\n\nBody\n"),
        ];
        let paths = documents(&fixture, &texts);

        let found = published(&workspace, &fixture, true, &pairs(&paths, &texts));

        for ((name, _), diagnostics) in texts.iter().zip(&found) {
            assert!(coded(diagnostics, FINDING).is_empty(), "{name}: {diagnostics:#?}");
            let missing = coded(diagnostics, MISSING);
            assert_eq!(missing.len(), 1, "{name}: {diagnostics:#?}");
            assert_eq!(missing[0]["severity"], 1, "{name}: an error: {:#?}", missing[0]);
        }
    }
}
