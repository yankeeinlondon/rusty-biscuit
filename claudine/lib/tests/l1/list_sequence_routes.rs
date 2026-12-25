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
use claudine::diagnostics::{ClaudineDiagnostics, Diagnostic, DiagnosticSnapshot, DiagnosticSnapshotExt};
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
        let path = biscuit_file::canonicalize_simplified(dir.path()).expect("fixture directory");
        let root = path.join("repo");
        let git = root.join(".git");
        std::fs::create_dir_all(git.join("objects")).expect("git objects");
        std::fs::create_dir_all(git.join("refs/heads")).expect("git refs");
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("git HEAD");
        std::fs::write(git.join("config"), "[core]\nrepositoryformatversion = 0\nbare = false\n").expect("git config");
        let docs = root.join("docs");
        std::fs::create_dir_all(&docs).expect("docs dir");
        let home = path.join("home");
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
            session: None, completion: claudine::composition::CompletionCheck::Off, root_initialize_ran: true,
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

/// Dispatch is refused at the kind, even if reading the list as data would
/// reveal an independent structural problem.
#[test]
fn direct_list_dispatch_reports_its_kind_before_row_structure() {
    let repo = Repo::new();
    let stray = repo.write("stray.yaml", "kind: list\nsequence: [a]\nlist: [b]\n");
    let live = repo.plan(&stray).unwrap_err();
    let check = repo.check(&stray);
    assert_eq!(check.list, RootList::Unread);
    assert!(check.tasks.is_empty());
    assert_eq!(check.root_failures.len(), 1);
    let passive = &check.root_failures[0].error;
    assert_eq!(live.code(), "composition.list_not_runnable");
    assert_eq!(passive.code(), live.code());
    assert_eq!(passive.detail(), live.detail());
    assert_eq!(passive.sequence_site(), live.sequence_site());

    let owner = repo.write("run.md", &root("./stray.yaml"));
    let live = repo.plan(&owner).unwrap_err();
    let list = ListError::find_in(&live).expect("list validation on the data route");
    assert_eq!((list.code(), list.property()), (ListErrorCode::InvalidRoot, "/sequence"));
    let check = repo.check(&owner);
    assert!(check.tasks.is_empty());
    let passive = check.root_failures.iter()
        .find_map(|failure| ListError::find_in(&failure.error)).expect("same list validation in the dry run");
    assert_eq!(passive.detail(), list.detail());
    assert_eq!(passive.position(), list.position());
    assert_eq!(passive.reference(), list.reference());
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

#[test]
fn markdown_state_sources_keep_foreign_naming_and_reject_projected_actions() {
    let repo = Repo::new();
    let file = repo.write("rows.yaml", "kind: sequence\nsequence: [{ name: 12, value: true }, {value: false}]\n");
    let owner = repo.write("run.md", &root("./rows.yaml -> sequence"));
    let plan = repo.plan(&owner).expect("selected data is readable").unwrap();
    assert_eq!(plan.steps.iter().map(|step| step.name.as_str()).collect::<Vec<_>>(), ["12", "2"]);
    assert_eq!(plan.steps[1].state.extra["value"], false);
    assert!(plan.steps.iter().all(|step| step.executable.is_none()));

    let owner = repo.write("run.md", &root("./rows.yaml -> sequence::map(value, shell)"));
    let error = repo.plan(&owner).unwrap_err();
    assert_eq!(error.code(), "composition.markdown_row_action");
    assert_eq!(error.detail()["row"], 1);
    assert_eq!(error.detail()["name"], Value::Null);
    assert_eq!(error.detail()["property"], "shell");
    assert_eq!(error.sequence_site().and_then(|site| site.property.as_deref()), Some("sequence"));
    assert_eq!(error.sequence_related_site().and_then(|site| site.file.as_deref()), Some(biscuit_file::canonicalize_simplified(&file).unwrap().as_path()));

    let owner = repo.write("run.md", &root("[{name: 12}]"));
    assert!(matches!(repo.plan(&owner), Err(CompositionError::SequenceStepNameWrongType { .. })));
    let owner = repo.write("run.md", &root("[{name: '12'}]"));
    assert_eq!(repo.plan(&owner).unwrap().unwrap().steps[0].name, "12");
}

#[test]
fn markdown_state_keys_are_checked_before_template_values() {
    let repo = Repo::new();
    let owner = repo.write("run.md", "---\ntemplate: {shell: null, prompt: '{{ 1 / 0 }}'}\nsequence: []\n---\nReview.\n");
    let failure = repo.plan(&owner).unwrap_err();
    assert_eq!(failure.code(), "composition.markdown_row_action");
    assert_eq!(failure.detail()["property"], "shell");
    assert_eq!(failure.detail()["row"], Value::Null);

    let owner = repo.write("run.md", "---\nsequence:\n  - {name: invalid, shell: null, prompt: true}\n  - valid\n---\nReview {{ seq.name }}.\n");
    let checked = repo.check(&owner);
    let findings: Vec<_> = checked.tasks.iter().flat_map(|task| &task.failures).filter(|finding| finding.error.code() == "composition.markdown_row_action")
        .map(|finding| finding.error.detail()["property"].clone()).collect();
    assert_eq!(findings, [json!("shell"), json!("prompt")]);
}

#[test]
fn yaml_dispatch_refuses_a_whole_list_and_markdown_can_read_it() {
    let repo = Repo::new();
    let list = repo.write("rows.yaml", "kind: list\nlist: [draft]\n");
    let control = repo.write("run.md", &root("./rows.yaml"));
    assert_eq!(repo.plan(&control).unwrap().unwrap().steps[0].name, "draft");

    let direct = repo.plan(&list).unwrap_err();
    assert_eq!(direct.code(), "composition.list_not_runnable");
    assert_eq!(direct.detail()["property"], Value::Null);
    let yaml = repo.write("run.yaml", "sequence: ./rows.yaml\n");
    let nested = repo.plan(&yaml).unwrap_err();
    assert_eq!(nested.code(), "composition.list_not_runnable");
    assert_eq!(nested.detail()["property"], "sequence");
}

#[test]
fn markdown_compatibility_preserves_yaml_task_templates_without_an_owner_action() {
    let repo = Repo::new();
    for kind in ["kind: sequence\n", "kind: null\n", ""] {
        repo.write("tasks.yaml", &format!("{kind}template: {{ shell: 'echo done' }}\nsequence: [draft]\n"));
        let owner = repo.write("run.md", "---\nsequence: ./tasks.yaml\n---\n");
        let plan = repo.plan(&owner).unwrap().unwrap();
        assert_eq!(plan.steps[0].executable.as_ref().unwrap().value, "echo done");
    }
    let owner = repo.write("run.md", "---\nsequence: ./tasks.yaml -> sequence\n---\n");
    assert_eq!(repo.plan(&owner).unwrap_err().code(), "composition.markdown_sequence_without_action");
}


#[test]
fn markdown_sequence_calls_share_one_preflight_action() {
    use claudine::composition::{CompositionMode, PreflightAction, build_preflight_graph_with_invocation};

    let mut repo = Repo::new();
    repo.docs = repo._dir.path().join("detached");
    std::fs::create_dir(&repo.docs).expect("standalone sources");
    let child = repo.write("child.md", "---\nprompt: 'Review {{ seq.name }}.'\nsequence: [draft, final]\n---\n");
    let root = repo.write("run.yaml", "sequence:\n  - {name: prompt-call, prompt: ./child.md}\n  - {name: sequence-call, sequence: ./child.md}\n");
    let plan = repo.plan(&root).unwrap().unwrap();
    let source = repo.source(&root);
    let snapshot = RequestSnapshot::new(&repo.docs).with_home(Some(repo.home.clone()));
    let invocation = InvocationContext::capture(&snapshot).expect("an invocation");
    let source_context = invocation.derive_source(&source.resolved_path).expect("a source context");
    let context = ComposeContext::capture_for_content(&repo.docs, &source.original_text);
    let graph = build_preflight_graph_with_invocation(&plan, &source, context, &invocation, &source_context, None)
        .expect("both calls prepare");
    for step in &graph.steps {
        let PreflightAction::Sequence(sequence) = &step.task.as_ref().unwrap().action else {
            panic!("{} did not become a sequence", step.name);
        };
        assert_eq!(sequence.origin_path, biscuit_file::canonicalize_simplified(&child).unwrap());
        assert_eq!(sequence.markdown_action, Some(CompositionMode::InlineFrontmatterPrompt));
        assert_eq!(sequence.steps.iter().map(|step| step.name.as_str()).collect::<Vec<_>>(), ["draft", "final"]);
        assert!(sequence.steps.iter().all(|step| step.task.is_none()));
    }
    assert_eq!(graph.prompt_documents.len(), 1);
}

#[test]
fn yaml_dispatch_checks_the_resolved_list_kind_before_each_action_shape() {
    let repo = Repo::new();
    let list = repo.write("rows.yaml", "kind: list\nlist: [draft]\n");
    let context = repo.context();
    for (key, reference) in [
        ("prompt", "./rows.yaml"),
        ("sequence", "./rows.yaml"),
        ("task", "./rows.yaml"),
        ("group", "check@./rows.yaml"),
        ("compose", "./rows.yaml"),
        ("inline-compose", "./rows.yaml"),
    ] {
        let root = repo.write("run.yaml", &format!("sequence: [{{name: call, {key}: {reference}}}]\n"));
        let plan = repo.plan(&root).unwrap().unwrap();
        let error = claudine::composition::build_preflight_graph(&plan, &repo.source(&root), &context).unwrap_err();
        assert_eq!(error.code(), "composition.list_not_runnable", "{key}");
        assert_eq!(error.detail()["source"], biscuit_file::to_forward_slash_string(&list));
        assert_eq!(error.detail()["property"], format!("sequence[0].{key}"));
    }
}

#[test]
fn passive_inline_action_errors_share_one_authored_row() {
    let repo = Repo::new();
    let path = repo.write("run.md", "---\nsequence:\n  - name: broken\n    prompt: null\n    shell: []\n  - next\n---\nReview.\n");
    let live = repo.plan(&path).unwrap_err();
    let checked = repo.check(&path);
    assert_eq!(checked.tasks.len(), 2);
    let broken = &checked.tasks[0];
    assert!(broken.seq.is_none());
    assert!(broken.admission_failure.is_some());
    let errors: Vec<_> = broken.failures.iter().map(|failure| &failure.error).collect();
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[0].detail(), live.detail());
    assert_eq!(errors[0].sequence_site(), live.sequence_site());
    assert_eq!(errors[1].detail()["property"], "shell");
    assert_eq!(checked.tasks[1].site.identity.as_str(), "tasks[1]");
}

#[test]
fn passive_keeps_authored_findings_when_a_list_template_defers() {
    let repo = Repo::new();
    repo.write("rows.yaml", "kind: list\ntemplate:\n  value: '{{ has_alias() }}'\nlist:\n  - { name: first, shell: null }\n  - next\n");
    let path = repo.write("run.md", &root("./rows.yaml"));
    let live = repo.plan(&path).unwrap_err();
    let checked = repo.check(&path);
    assert!(checked.root_failures.iter().chain(checked.tasks.iter().flat_map(|task| &task.failures))
        .any(|failure| failure.error.code() == live.code() && failure.error.detail() == live.detail()));
}

#[test]
fn passive_root_expression_waits_for_initialize_set() {
    let repo = Repo::new();
    let path = repo.write("run.md", "---\nrows: [{ name: stale, shell: null }]\ninitialize:\n  - set: { rows: [fresh] }\nsequence: '{{ rows }}'\n---\nReview.\n");
    let checked = repo.check(&path);
    assert_eq!(checked.list, RootList::Deferred);
    assert!(checked.tasks.is_empty());
    assert!(checked.root_failures.iter().all(|failure| failure.error.code() != "composition.markdown_row_action"));
}

#[test]
fn passive_formal_list_preserves_template_and_row_refusals() {
    let repo = Repo::new();
    let source = repo.write(
        "rows.yaml", "kind: list\ntemplate: { shell: null, prompt: {} }\nlist: [{ name: draft, task: null }]\n",
    );
    let owner = repo.write("run.md", &root("./rows.yaml"));
    let live = repo.plan(&owner).unwrap_err();
    let checked = repo.check(&owner);
    assert!(checked.tasks.is_empty());
    let failures: Vec<_> = checked.root_failures.iter().filter(|failure| failure.error.code() == live.code()).collect();
    assert_eq!(failures.len(), 3);
    assert!(failures.iter().any(|failure| failure.error.detail() == live.detail()
        && failure.error.sequence_site() == live.sequence_site()));
    for failure in failures {
        assert_eq!(failure.error.detail()["source"], biscuit_file::to_forward_slash_string(&source));
        assert_eq!(failure.error.sequence_related_site(), live.sequence_related_site());
    }
}

#[test]
fn passive_initializer_file_reference_defers_without_writing() {
    let repo = Repo::new();
    let target = repo.docs.join("rows.jsonl");
    let owner = repo.write("run.md", "---\ninitialize:\n  - ensure_file: [./rows.jsonl, draft]\nsequence: ./rows.jsonl\n---\nReview.\n");
    let checked = repo.check(&owner);
    assert_eq!(checked.list, RootList::Deferred, "{checked:?}");
    assert!(checked.tasks.is_empty());
    assert!(checked.root_failures.iter().any(|failure| failure.pending.is_some() || failure.error.deferral_reason().is_some()));
    assert!(!target.exists());
}

#[test]
fn markdown_state_source_shape_matrix_uses_public_planning() {
    let repo = Repo::new();
    let owner = repo.docs.join("run.md");
    let resolve = |frontmatter: &str, body: &str| {
        repo.write("run.md", &format!("---\n{frontmatter}\n---\n{body}"));
        repo.plan(&owner).map_err(Box::new)
    };
    assert!(resolve("title: Ordinary", "Review.").unwrap().is_none());
    assert!(repo.check(&owner).root_failures.iter().any(|failure| failure.error.code() == "composition.sequence_undefined"));
    for source in ["null", "", "false", "1", "{name: draft}"] {
        let error = resolve(&format!("sequence: {source}"), "Review.").unwrap_err();
        assert!(matches!(*error, CompositionError::SequenceSourceShape { .. }), "{source}: {error}");
        assert_eq!(error.sequence_site().unwrap().property.as_deref(), Some("sequence"));
        assert!(repo.check(&owner).tasks.is_empty(), "{source}");
    }
    for source in ["[]", "'{{ null }}'", "'./rows.yaml -> list'", "./rows.yaml"] {
        repo.write("rows.yaml", "kind: list\nlist: []\n");
        assert!(resolve(&format!("sequence: {source}"), "Review.").unwrap().unwrap().steps.is_empty());
    }
    for rows in ["[draft, false]", "[false]", "[null]", "[{name: null}]"] {
        assert!(resolve(&format!("sequence: {rows}"), "Review.").is_err(), "{rows}");
    }
    for key in ["template", "$state"] {
        for invalid in ["null", "false"] {
            let error = resolve(&format!("{key}: {invalid}\nsequence: []"), "Review.").unwrap_err();
            assert!(matches!(&*error, CompositionError::SequenceDeclarationShape { property, .. } if property == key), "{error}");
        }
        assert!(resolve(&format!("{key}: {{}}\nsequence: []"), "Review.").unwrap().unwrap().steps.is_empty());
    }
    assert!(resolve("template: {with: {}, value: default}\nsequence: [{name: draft, value: null}]", "Review.").is_err());
    let plan = resolve("template: {value: default}\nsequence: [{name: draft, value: null}]", "Review.").unwrap().unwrap();
    assert!(plan.steps[0].state.extra["value"].is_null());
    assert_eq!(resolve("sequence: []\nprompt: null", "  \n").unwrap_err().code(), "composition.markdown_sequence_without_action");
    assert!(resolve("sequence: []\nprologue: ./intro.md", "").unwrap().unwrap().steps.is_empty());
    for declared in ["prompt: false", "prompt: ''"] {
        assert_ne!(
            resolve(&format!("sequence: [draft]\n{declared}"), "").err().map(|error| error.code()),
            Some("composition.markdown_sequence_without_action"),
        );
    }
}

#[test]
fn passive_shell_source_is_inert() {
    let repo = Repo::new();
    let owner = repo.write("run.md", &root("'$( echo draft > launched.txt )'"));
    let checked = repo.check(&owner);
    assert_eq!(checked.list, RootList::Command);
    assert!(checked.tasks.is_empty());
    assert!(!repo.docs.join("launched.txt").exists());
}

#[test]
fn passive_yaml_call_retains_the_markdown_rows_and_their_authored_ordinals() {
    let mut repo = Repo::new();
    repo.docs = biscuit_file::canonicalize_simplified(repo._dir.path()).unwrap().join("detached");
    std::fs::create_dir(&repo.docs).expect("standalone sources");
    let child = repo.write("child.md", "---\nsequence:\n  - {name: refused, shell: null}\n  - kept\n---\nReview {{ seq.name }}.\n");
    let owner = repo.write("run.yaml", "sequence: [{name: caller, prompt: ./child.md}]\n");
    let checked = repo.check(&owner);
    let refused = checked.tasks.iter().find(|task| task.site.name == "refused").unwrap_or_else(|| panic!("refused child row: {checked:#?}"));
    let kept = checked.tasks.iter().find(|task| task.site.name == "kept").expect("readable child row");
    assert_eq!(refused.site.identity.as_str(), "tasks[0].sequence[0]");
    assert_eq!(kept.site.identity.as_str(), "tasks[0].sequence[1]");
    assert!(refused.seq.is_none());
    assert_eq!(kept.seq.as_ref().unwrap()["name"], "kept");
    let live = repo.plan(&child).unwrap_err();
    assert_eq!(refused.failures[0].error.detail(), live.detail());
    assert_eq!(refused.failures[0].error.sequence_site(), live.sequence_site());
}

#[test]
fn caller_fold_clears_pins_before_using_task_and_owner_defaults() {
    let repo = Repo::new();
    repo.write("leaf.md", "---\nagent: gemini\nmodel: leaf\n---\nPrompt.\n");
    repo.write("child.yaml", concat!(
        "default-values: {agent: goose, model: child-default}\nsequence:\n",
        "  - name: leaf\n    prompt: ./leaf.md\n    with: {agent: null, model: null}\n",
        "    default-values: {model: 'task-default'}\n",
    ));
    let path = repo.write("run.yaml", concat!(
        "agent: codex\nmodel: root\ndefault-values: {agent: claude, model: outer}\nsequence:\n",
        "  - name: child\n    sequence: ./child.yaml\n    default-values: {agent: pi}\n",
    ));
    let check = repo.check(&path);
    let leaf = check.tasks.iter().find(|task| task.site.name == "leaf").expect("leaf is reachable");
    assert!(leaf.failures.is_empty(), "{leaf:?}");
    assert_eq!(leaf.provider.as_ref().unwrap().static_hints(), json!({
        "agent": "goose", "model": "task-default",
    }).as_object().unwrap().clone());
}

#[test]
fn agent_evidence_respects_order_and_parallel_sibling_scope() {
    use claudine::composition::sequence::preflight::providers::{AgentAdvisory, TaskProviderClass};

    let repo = Repo::new();
    repo.write("leaf.md", "Prompt.\n");
    repo.write("isolated.yaml", "$schema: {agent: 'string(isolated)'}\nsequence: [{name: isolated, prompt: ./leaf.md}]\n");
    let path = repo.write("run.yaml", concat!(
        "sequence:\n",
        "  - name: before\n    prompt: ./leaf.md\n",
        "  - name: write\n    when: 'false'\n    side_effect: {set: {agent: goose}}\n",
        "  - name: covered\n    prompt: ./leaf.md\n",
        "  - name: boundary\n    sequence: ./isolated.yaml\n",
        "  - name: clear\n    side_effect: {set: {agent: null}}\n",
        "  - name: parallel\n    group:\n      tasks:\n",
        "        - {name: sibling-write, side_effect: {set: {agent: goose}}}\n",
        "        - {name: uncovered, prompt: ./leaf.md}\n",
        "  - name: dynamic\n    prompt: '{{ seq.outputs[0].target }}'\n",
    ));
    let check = repo.check(&path);
    let task = |name| check.tasks.iter().find(|task| task.site.name == name).expect("task is reachable");
    assert_eq!(task("before").provider.as_ref().unwrap().class(), TaskProviderClass::Missing);
    assert_eq!(task("covered").agent_advisory, Some(AgentAdvisory::ConditionalSet));
    assert_eq!(task("covered").provider.as_ref().unwrap().class(), TaskProviderClass::DecidedAtLaunch);
    assert_eq!(task("isolated").provider.as_ref().unwrap().class(), TaskProviderClass::Missing);
    assert_eq!(task("uncovered").provider.as_ref().unwrap().class(), TaskProviderClass::Missing);
    assert_eq!(task("dynamic").agent_advisory, Some(AgentAdvisory::UnverifiableTarget));
    assert!(task("dynamic").deferred_target);
}
