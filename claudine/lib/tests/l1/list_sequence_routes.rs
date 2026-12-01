//! How a sequence reads a `kind: list` document (plan Rule 15 of
//! `2026-11-26-list-documents`): a whole local YAML list referenced from a
//! Markdown sequence is rendered by Darkmatter's shared list renderer with
//! the invoking document's values; an offset or operator still reads it as
//! foreign data, and a whole `kind: sequence` reference keeps its formal
//! route. A list's failure keeps its shared `dm.list.*` code and detail,
//! through the error, its lifecycle snapshot, and Claudine's catalog.

use std::path::{Path, PathBuf};

use biscuit_file::FileResolutionContext;
use claudine::composition::{
    CompositionError, ResolvedCompositionSource, RootList, SequenceCheck, SequenceCheckRequest, SequencePlan,
    SequenceSource, check_sequence_tree, is_yaml_source, load_yaml_document, resolve_composition_source_in_context,
    resolve_sequence_plan,
};
use claudine::invocation_context::InvocationContext;
use claudine::diagnostics::{ClaudineDiagnostics, DiagnosticSnapshot, DiagnosticSnapshotExt};
use darkmatter::lifecycle::envelope::DiagnosticCatalog;
use darkmatter::markdown::compose::{ComposeContext, RequestSnapshot, build_resolution_context};
use darkmatter::markdown::lists::{ListError, ListErrorCode};
use serde_json::{Value, json};

/// A temporary repository whose `docs/` folder holds the documents.
struct Repo {
    _dir: tempfile::TempDir,
    docs: PathBuf,
    home: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = dir.path().join("repo");
        let git = root.join(".git");
        std::fs::create_dir_all(git.join("objects")).expect("git objects");
        std::fs::create_dir_all(git.join("refs/heads")).expect("git refs");
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("git HEAD");
        std::fs::write(git.join("config"), "[core]\nrepositoryformatversion = 0\nbare = false\n").expect("git config");
        let docs = root.join("docs");
        std::fs::create_dir_all(&docs).expect("docs dir");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).expect("home dir");
        Self { _dir: dir, docs, home }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.docs.join(name);
        std::fs::write(&path, text).expect("write document");
        path
    }

    fn context(&self) -> FileResolutionContext {
        build_resolution_context(&RequestSnapshot::new(&self.docs).with_home(Some(self.home.clone())))
            .expect("fixture context")
    }

    /// The document at `path` as a sequence run loads it; a YAML file is
    /// loaded as the CLI's `sequence` command loads it, root as frontmatter.
    fn source(&self, path: &Path) -> ResolvedCompositionSource {
        if is_yaml_source(path) {
            ResolvedCompositionSource {
                original_ref: path.display().to_string(),
                resolved_path: path.to_path_buf(),
                original_text: std::fs::read_to_string(path).expect("read YAML"),
                markdown: load_yaml_document(path).expect("a YAML mapping"),
            }
        } else {
            resolve_composition_source_in_context(path.to_str().expect("UTF-8 path"), &self.context())
                .expect("the document resolves")
        }
    }

    /// The plan of the document at `path`, run as a sequence.
    #[allow(clippy::result_large_err, reason = "the entry point's own result, read unchanged")]
    fn plan(&self, path: &Path) -> Result<Option<SequencePlan>, CompositionError> {
        resolve_sequence_plan(&self.source(path), &self.context())
    }

    /// The dry run's recovering check of the document at `path`.
    fn check(&self, path: &Path) -> SequenceCheck {
        let source = self.source(path);
        let snapshot = RequestSnapshot::new(&self.docs).with_home(Some(self.home.clone()));
        let invocation = InvocationContext::capture(&snapshot).expect("an invocation");
        let source_context = invocation.derive_source(&source.resolved_path).expect("a source context");
        check_sequence_tree(SequenceCheckRequest {
            source: &source,
            compose_context: ComposeContext::capture_for_content(&self.docs, &source.original_text),
            invocation: &invocation,
            source_context: &source_context,
            caller_layers: None,
            launch_dir: Some(&self.docs),
            session: None,
        })
    }
}

const ROSTER: &str = "\
kind: list
template:
    slug: \"{{ name }}-x\"
    file: \"{{ slug }}.md\"
    about: \"{{ topic }}\"
    titled: \"{{ fm.title != null }}\"
list:
    - Wezterm
    - name: Ghostty
      slug: ghost
";

fn root(sequence: &str) -> String {
    format!("---\ntitle: Root\ntopic: terminals\nsequence: {sequence}\n---\nBody.\n")
}

/// String shorthand, a default reading the default filled before it, the
/// caller's visible values, and the generated fields all come from the
/// shared renderer; the caller's isolated `title` never reaches the list.
#[test]
fn a_referenced_list_renders_its_rows_with_the_callers_values() {
    let repo = Repo::new();
    let roster = repo.write("roster.yaml", ROSTER);
    let invoking = repo.write("run.md", &root("./roster.yaml"));

    let plan = repo.plan(&invoking).expect("the list renders").expect("a plan");

    let canonical = biscuit_file::canonicalize_simplified(&roster).expect("roster exists");
    assert!(
        matches!(&plan.source, SequenceSource::DataFile { path, list, operator: None }
            if biscuit_file::canonicalize_simplified(path).ok().as_ref() == Some(&canonical) && list == "list"),
        "{:?}",
        plan.source
    );
    assert!(plan.document_scope.is_none(), "a list is data, never a document scope");
    let states: Vec<_> = plan.steps.iter().map(|step| &step.state).collect();
    assert_eq!(states.iter().map(|state| state.name.as_str()).collect::<Vec<_>>(), ["Wezterm", "Ghostty"]);
    assert_eq!(states.iter().map(|state| state.id.as_str()).collect::<Vec<_>>(), ["wezterm", "ghostty"]);
    assert_eq!(states.iter().map(|state| (state.index, state.count)).collect::<Vec<_>>(), [(1, 2), (2, 2)]);
    assert!(states[0].is_first && !states[0].is_last && states[1].is_last);
    assert_eq!(states[0].extra["slug"], json!("Wezterm-x"));
    assert_eq!(states[0].extra["file"], json!("Wezterm-x.md"));
    assert_eq!(states[1].extra["slug"], json!("ghost"));
    assert_eq!(states[1].extra["file"], json!("ghost.md"), "a later default reads the authored value");
    assert_eq!(states[0].extra["about"], json!("terminals"));
    assert_eq!(states[0].extra["titled"], json!(false), "the caller's isolated `title` is not inherited");
    for state in &states {
        assert_eq!(state.sequence_id, plan.sequence_id);
        assert!(!state.extra.keys().any(|key| matches!(key.as_str(), "id" | "index" | "count" | "is_first" | "is_last")));
    }
    assert!(plan.steps.iter().all(|step| step.executable.is_none()));
}

/// An offset reads a `kind: list` file as foreign data: the selected array
/// as written, no template filled.
#[test]
fn an_offset_reads_a_list_document_as_foreign_data() {
    let repo = Repo::new();
    repo.write("roster.yaml", ROSTER);
    let invoking = repo.write("run.md", &root("\"./roster.yaml -> list\""));

    let plan = repo.plan(&invoking).expect("the selection reads").expect("a plan");

    assert!(matches!(&plan.source, SequenceSource::DataFile { list, .. } if list == "list"), "{:?}", plan.source);
    assert_eq!(plan.steps[0].state.name, "Wezterm");
    assert!(plan.steps[0].state.extra.get("slug").is_none(), "no template is filled for a selection");
    assert_eq!(plan.steps[1].state.extra["slug"], json!("ghost"));
}

/// A whole `kind: sequence` reference keeps its formal route.
#[test]
fn a_whole_sequence_reference_keeps_its_formal_route() {
    let repo = Repo::new();
    repo.write("steps.yaml", "kind: sequence\ntemplate:\n    note: \"{{ name }}!\"\nsequence:\n    - one\n    - two\n");
    let invoking = repo.write("run.md", &root("./steps.yaml"));

    let plan = repo.plan(&invoking).expect("the sequence reads").expect("a plan");

    assert!(matches!(plan.source, SequenceSource::External { .. }), "{:?}", plan.source);
    assert!(plan.document_scope.is_some());
    assert_eq!(plan.steps[1].state.extra["note"], json!("two!"));
}

/// The failure of the referenced list `text`, read from a Markdown sequence.
fn list_failure(text: &str) -> (CompositionError, PathBuf, PathBuf) {
    let repo = Repo::new();
    let roster = repo.write("roster.yaml", text);
    let invoking = repo.write("run.md", &root("./roster.yaml"));
    let error = repo.plan(&invoking).expect_err("the list fails");
    // The repository is dropped with the error's paths still meaningful as
    // text, which is all the assertions read.
    (error, roster, invoking)
}

fn same_file(actual: &Path, expected: &Path) -> bool {
    actual.file_name() == expected.file_name()
}

/// Each invalid list fails with its typed `dm.list.*` error, located at the
/// list file and its authored pointer, and its lifecycle snapshot speaks
/// with the shared code and detail rather than a Claudine wrapper.
#[test]
fn an_invalid_list_reports_its_shared_list_error() {
    let cases: [(&str, &str, ListErrorCode, &str, Option<&str>); 3] = [
        (
            "an unknown root key (a stray `sequence:`)",
            "kind: list\nsequence: [a]\nlist: [a]\n",
            ListErrorCode::InvalidRoot,
            "/sequence",
            Some("sequence"),
        ),
        (
            "a generated key authored in a row",
            "kind: list\nlist:\n    - name: a\n      id: mine\n",
            ListErrorCode::ReservedField,
            "/list/0/id",
            Some("id"),
        ),
        (
            "a caller input the list requires",
            "kind: list\n$schema:\n    research_prompt: string(required)\nlist: [a]\n",
            ListErrorCode::Requirement,
            "",
            None,
        ),
    ];
    for (label, text, code, pointer, key) in cases {
        let (error, roster, invoking) = list_failure(text);

        assert!(matches!(error, CompositionError::SequenceList { .. }), "{label}: {error:?}");
        let list = ListError::find_in(&error).unwrap_or_else(|| panic!("{label}: the list error is reachable"));
        assert_eq!(list.code(), code, "{label}");
        assert!(list.source_file().is_some_and(|file| same_file(file, &roster)), "{label}: {:?}", list.source_file());
        if code == ListErrorCode::Requirement {
            assert!(list.property().contains("research_prompt") || list.key() == Some("research_prompt"), "{label}: {list:?}");
            assert!(list.document().is_some_and(|document| same_file(document, &invoking)), "{label}: {list:?}");
        } else {
            assert_eq!(list.property(), pointer, "{label}");
        }
        if let Some(key) = key {
            assert_eq!(list.key(), Some(key), "{label}");
        }
        assert!(
            error.sequence_site().and_then(|site| site.file.as_deref()).is_some_and(|file| same_file(file, &roster)),
            "{label}: the site names the list file"
        );

        let snapshot = DiagnosticSnapshot::select(&error).unwrap_or_else(|| panic!("{label}: a snapshot"));
        assert_eq!(snapshot.code, code.as_str(), "{label}");
        assert_eq!(snapshot.detail, list.detail(), "{label}");
        assert!(snapshot.detail["source"].as_str().is_some_and(|source| source.ends_with("roster.yaml")), "{label}");
        assert_eq!(claudine::diagnostics::as_diagnostic(&error).map(|known| known.code()), Some(code.as_str()), "{label}");
    }
}

/// A list's code is Claudine's catalog's to answer too: a failure that
/// reaches a boundary only as a code keeps its declared detail fields.
#[test]
fn a_list_code_has_a_snapshot_in_claudines_catalog() {
    let snapshot = ClaudineDiagnostics.snapshot_for_code("dm.list.state", "row 2 fails".into()).expect("a list code");
    assert_eq!(snapshot.code, "dm.list.state");
    for field in ["source", "property", "row", "id", "key", "reason"] {
        assert_eq!(snapshot.detail.get(field), Some(&Value::Null), "{field}");
    }
    assert!(ClaudineDiagnostics.snapshot_for_code("dm.list.nope", String::new()).is_none());
}

/// A YAML `kind: list` run directly is never a sequence document: a stray
/// `sequence:` is the list's own diagnostic, and a valid list declares no
/// steps of its own.
#[test]
fn a_list_run_directly_is_judged_as_a_list() {
    let repo = Repo::new();
    let stray = repo.write("stray.yaml", "kind: list\nsequence:\n    - a\nlist: [a]\n");
    let error = repo.plan(&stray).expect_err("a stray `sequence:` is refused");
    assert_eq!(ListError::find_in(&error).map(ListError::code), Some(ListErrorCode::InvalidRoot), "{error:?}");

    let valid = repo.write("valid.yaml", "kind: list\nlist: [a]\n");
    assert!(repo.plan(&valid).expect("a valid list is read").is_none());
}

/// A dry run of the same file agrees with the run, and reports every
/// structural finding at once, each at its list pointer, with no task.
#[test]
fn a_list_checked_directly_reports_every_list_finding() {
    let repo = Repo::new();
    let stray = repo.write("stray.yaml", "kind: list\nsequence: [a]\nlist:\n    - a\n    - name: b\n      id: x\n");

    let check = repo.check(&stray);

    assert_eq!(check.list, RootList::Unread);
    assert!(check.tasks.is_empty(), "a list has no tasks: {:?}", check.tasks);
    let found: Vec<_> = check
        .root_failures
        .iter()
        .map(|failure| ListError::find_in(&failure.error).map(|list| (list.code(), list.property().to_string())))
        .collect();
    assert_eq!(
        found,
        [
            Some((ListErrorCode::InvalidRoot, "/sequence".to_string())),
            Some((ListErrorCode::ReservedField, "/list/1/id".to_string())),
        ]
    );

    let valid = repo.write("valid.yaml", "kind: list\nlist: [a]\n");
    let check = repo.check(&valid);
    assert_eq!(check.root_failures.len(), 1);
    assert!(matches!(check.root_failures[0].error, CompositionError::SequenceUndefined { .. }));
}

/// The retired `kind: sequence` + `list:` form run directly gets the shared
/// list finding at `/list` (rename to `sequence:` or set `kind: list`), in
/// the run's plan and the dry run's check alike; the formal file and a
/// referenced file of that shape keep their own routes.
#[test]
fn the_retired_list_key_run_directly_advises_its_migration() {
    let repo = Repo::new();
    let retired = repo.write("roster.yaml", "kind: sequence\nlist: [WezTerm]\n");
    let finding = |error: &CompositionError| {
        let list = ListError::find_in(error).unwrap_or_else(|| panic!("a list finding: {error:?}"));
        assert!(list.to_string().contains("Rename `list:` to `sequence:`"), "{list}");
        (list.code(), list.property().to_string(), list.detail()["reason"].clone())
    };
    let expected = (ListErrorCode::InvalidRoot, "/list".to_string(), json!("wrong_rows_key"));

    let error = repo.plan(&retired).expect_err("the retired shape is refused");
    assert_eq!(finding(&error), expected);
    let hint = error.sequence_hint().unwrap_or_default();
    assert!(hint.contains("set `kind: list`"), "{hint}");

    let check = repo.check(&retired);
    let [failure] = check.root_failures.as_slice() else { panic!("one root failure: {:?}", check.root_failures) };
    assert_eq!(finding(&failure.error), expected);

    // Controls: no `list:` is still not a sequence document, and a
    // referenced file of the retired shape keeps its own refusal.
    let bare = repo.write("bare.yaml", "kind: sequence\ntitle: none\n");
    assert!(matches!(repo.plan(&bare), Err(CompositionError::SchemaValidation { .. }) | Ok(None)));
    let root = repo.write("root.md", &root("./roster.yaml"));
    let error = repo.plan(&root).expect_err("a referenced retired shape is refused");
    assert!(matches!(error, CompositionError::SequenceExternalWrongType { .. }), "{error:?}");
}
