//! Sequence parity for authored lists (`2026-11-26-list-documents`, Phase 4
//! "Verify sequence parity"): one roster renders to the same complete rows
//! whether Claudine reads it as an inline Markdown `sequence:` list, as the
//! same list moved into a whole `kind: list` file, or Darkmatter's
//! `load_data` reads it as `kind: list` or as Claudine's registered
//! `kind: sequence` list kind. Rows are compared before any run state is
//! added: Claudine's step state without the run's `sequence_id`, with the
//! executable and options a step keeps put back as row values.
//!
//! The executable route keeps what only it owns: Claudine's reserved and
//! retired key refusals ahead of every template, a legacy `$state` reading
//! the run's `sequence_id`, task dispatch, the whole-file compatibility
//! route, lenient foreign rows, and passive recovery.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use claudine::composition::schema::bundle::claudine_hosts;
use claudine::composition::{
    CompositionError, ExecutableField, InputDiscoveryOptions, PreflightGraph, ResolvedCompositionSource, RootList,
    SequenceCheck, SequenceCheckRequest, SequencePlan, SequenceSource, SequenceSourceOptions,
    build_preflight_graph_after_discovery, check_sequence_tree, discover_sequence_inputs, is_yaml_source,
    launch_slot_session, load_yaml_document, resolve_composition_source_in_context, resolve_sequence_plan,
    resolve_sequence_plan_with,
};
use claudine::diagnostics::Diagnostic as _;
use claudine::invocation_context::InvocationContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{
    ComposeContext, ComposeFailure, ComposeOptions, ComposeRequest, RequestSnapshot, build_resolution_context,
};
use darkmatter::markdown::compose::shell_expansion::{
    ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionError,
};
use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
use darkmatter::markdown::schemas::slots::grants::{SlotGrantDecision, SlotGrantRequest};
use serde_json::{Map, Value, json};

/// A temporary repository whose `docs/` folder holds the documents.
struct Repo {
    _dir: tempfile::TempDir,
    docs: PathBuf,
    home: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir").join("repo");
        let git = root.join(".git");
        std::fs::create_dir_all(git.join("objects")).expect("git objects");
        std::fs::create_dir_all(git.join("refs/heads")).expect("git refs");
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("git HEAD");
        std::fs::write(git.join("config"), "[core]\nrepositoryformatversion = 0\nbare = false\n").expect("git config");
        let docs = root.join("docs");
        std::fs::create_dir_all(&docs).expect("docs dir");
        let home = root.parent().expect("temp root").join("home");
        std::fs::create_dir_all(&home).expect("home dir");
        Self { _dir: dir, docs, home }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.docs.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("parent dir");
        std::fs::write(&path, text).expect("write document");
        path
    }

    fn snapshot(&self) -> RequestSnapshot {
        RequestSnapshot::new(&self.docs).with_home(Some(self.home.clone()))
    }

    fn context(&self) -> FileResolutionContext {
        build_resolution_context(&self.snapshot()).expect("fixture context")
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
    fn try_plan(&self, path: &Path) -> Result<Option<SequencePlan>, CompositionError> {
        resolve_sequence_plan(&self.source(path), &self.context())
    }

    fn plan(&self, path: &Path) -> SequencePlan {
        self.try_plan(path)
            .unwrap_or_else(|error| panic!("{}: {error:?}", path.display()))
            .unwrap_or_else(|| panic!("{}: declares a sequence", path.display()))
    }

    /// What `{{ load_data('<reference>') }}` returns in a Markdown document
    /// `read.md` beside the others, with `frontmatter` and Claudine's
    /// registered hosts, as an `md` request with Claudine's registration
    /// composes it.
    fn load_data(&self, frontmatter: &str, reference: &str) -> Result<Value, Box<ComposeFailure>> {
        let document = self.write(
            "read.md",
            &format!("---\n{frontmatter}---\n{{{{ as_json([load_data('{reference}')]) }}}}\n"),
        );
        let options =
            ComposeOptions::new().with_source_file(&document).with_registered_hosts(Arc::clone(claudine_hosts()));
        let request = ComposeRequest::prepare(options, &self.snapshot()).expect("a request");
        let (composed, _) = Markdown::try_from(document.as_path()).expect("loads").compose_with_warnings(&request)?;
        let text = composed.content().trim().to_string();
        let wrapped: Value = serde_json::from_str(&text).unwrap_or_else(|error| panic!("{text:?}: {error}"));
        Ok(wrapped[0].clone())
    }

    fn rows_read(&self, frontmatter: &str, reference: &str) -> Vec<Value> {
        match self.load_data(frontmatter, reference) {
            Ok(Value::Array(rows)) => rows,
            Ok(other) => panic!("{reference}: not an array: {other}"),
            Err(failure) => panic!("{reference}: {}", failure.error),
        }
    }

    /// The dry run's recovering check of the document at `path`.
    fn check(&self, path: &Path) -> SequenceCheck {
        let source = self.source(path);
        let invocation = InvocationContext::capture(&self.snapshot()).expect("an invocation");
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

/// A plan's complete rows before run state: each step's state without the
/// run's `sequence_id`, with its executable and task options as row values.
fn plan_rows(plan: &SequencePlan) -> Vec<Value> {
    plan.steps
        .iter()
        .map(|step| {
            let Value::Object(mut row) = step.state.to_value() else { unreachable!("a step state is an object") };
            row.remove("sequence_id");
            if let Some(executable) = &step.executable {
                row.insert(executable.field.key().to_string(), executable.value.clone());
                row.extend(executable.options.clone());
            }
            Value::Object(row)
        })
        .collect()
}

/// The roster's declarations: ordered defaults (`file` reads the `slug`
/// filled before it), a default reading the caller's `team`, and a
/// `$state` every rendered row passes.
const DECLARATIONS: &str = "\
$state:
    slug: string(required)
    file: string(required)
template:
    slug: \"{{ kebab_case(name) }}\"
    file: \"{{ slug }}.md\"
    note: filled
    crew: \"{{ team }}\"
";

/// The roster's rows: string shorthand, an explicit `null` over a default,
/// a row authoring its own `slug`, and the names `[a, a-2, a]`.
const ROWS: &str = "    - Alpha One\n    - name: a\n      note: null\n    - name: a-2\n      slug: own\n    - a\n";

/// The rows every route must render, in order.
fn expected_rows() -> Vec<Value> {
    let row = |name: &str, id: &str, index: u64, slug: &str, note: Value| {
        json!({
            "name": name, "id": id, "index": index, "count": 4,
            "is_first": index == 1, "is_last": index == 4,
            "slug": slug, "file": format!("{slug}.md"), "note": note, "crew": "core",
        })
    };
    vec![
        row("Alpha One", "alpha-one", 1, "alpha-one", json!("filled")),
        row("a", "a", 2, "a", Value::Null),
        row("a-2", "a-2", 3, "own", json!("filled")),
        row("a", "a-3", 4, "a", json!("filled")),
    ]
}

fn list_file() -> String {
    format!("kind: list\n{DECLARATIONS}list:\n{ROWS}")
}

fn sequence_file() -> String {
    format!("kind: sequence\n{DECLARATIONS}sequence:\n{ROWS}")
}

/// The inline Markdown list and the same list moved into a whole `kind: list`
/// file render the same complete rows, given the same outer `team`.
#[test]
fn an_inline_list_and_the_same_list_moved_to_a_file_render_the_same_rows() {
    let repo = Repo::new();
    let inline = repo.write("inline.md", &format!("---\nteam: core\n{DECLARATIONS}sequence:\n{ROWS}---\nBody.\n"));
    repo.write("lists/roster.yaml", &list_file());
    let moved = repo.write("moved.md", "---\nteam: core\nsequence: ./lists/roster.yaml\n---\nBody.\n");

    let inline = plan_rows(&repo.plan(&inline));
    let moved = plan_rows(&repo.plan(&moved));

    assert_eq!(inline, expected_rows());
    assert_eq!(moved, inline);
}

/// `load_data` of the moved `kind: list` file returns the rows Claudine's
/// whole-list route renders.
#[test]
fn load_data_of_a_list_file_returns_the_rows_claudine_renders() {
    let repo = Repo::new();
    repo.write("lists/roster.yaml", &list_file());
    let moved = repo.write("moved.md", "---\nteam: core\nsequence: ./lists/roster.yaml\n---\nBody.\n");

    let read = repo.rows_read("team: core\n", "./lists/roster.yaml");

    assert_eq!(read, plan_rows(&repo.plan(&moved)));
    assert_eq!(read, expected_rows());
}

/// `load_data` of the same rows in a `kind: sequence` file, a list kind
/// Claudine registers, returns the inline route's rows: the outer `team`
/// is the caller's, and no run state is added.
#[test]
fn load_data_of_a_registered_sequence_returns_the_inline_routes_rows() {
    let repo = Repo::new();
    repo.write("lists/roster.yaml", &sequence_file());
    let inline = repo.write("inline.md", &format!("---\nteam: core\n{DECLARATIONS}sequence:\n{ROWS}---\nBody.\n"));

    let read = repo.rows_read("team: core\n", "./lists/roster.yaml");

    assert_eq!(read, plan_rows(&repo.plan(&inline)));
    assert!(read.iter().all(|row| row.get("sequence_id").is_none()), "a data read has no run token: {read:?}");
}

/// The control for the registered read: without Claudine's registration a
/// `kind: sequence` file is ordinary data, returned as written.
#[test]
fn without_the_registration_a_sequence_file_is_ordinary_data() {
    let repo = Repo::new();
    repo.write("lists/roster.yaml", &sequence_file());
    let document = repo.write("read.md", "---\nteam: core\n---\n{{ as_json([load_data('./lists/roster.yaml')]) }}\n");
    let options = ComposeOptions::new().with_source_file(&document);
    let request = ComposeRequest::prepare(options, &repo.snapshot()).expect("a request");
    let (composed, _) =
        Markdown::try_from(document.as_path()).expect("loads").compose_with_warnings(&request).expect("composes");
    let read: Value = serde_json::from_str(composed.content().trim()).expect("JSON");
    assert_eq!(read[0]["kind"], json!("sequence"), "{read}");
    assert_eq!(read[0]["sequence"][0], json!("Alpha One"), "{read}");
}

/// A template's `./other.yaml` names a sibling of the file that declares
/// it: moving the list into `lists/` moves where it resolves, and with the
/// same resolved inputs the rows are equal.
#[test]
fn a_moved_list_resolves_its_references_beside_the_list_file() {
    let template = "template:\n    origin: \"{{ load_data('./other.yaml').x }}\"\n";
    let rows = "    - one\n    - two\n";

    let before = Repo::new();
    before.write("other.yaml", "x: sibling\n");
    let inline = before.write("run.md", &format!("---\n{template}sequence:\n{rows}---\nBody.\n"));
    let inline = plan_rows(&before.plan(&inline));

    let after = Repo::new();
    after.write("other.yaml", "x: beside the caller\n");
    after.write("lists/other.yaml", "x: sibling\n");
    after.write("lists/roster.yaml", &format!("kind: list\n{template}list:\n{rows}"));
    let moved = after.write("run.md", "---\nsequence: ./lists/roster.yaml\n---\nBody.\n");
    let moved = plan_rows(&after.plan(&moved));

    assert_eq!(inline[0]["origin"], json!("sibling"));
    assert_eq!(moved, inline, "the moved list reads `lists/other.yaml`, never the caller's sibling");
    assert_eq!(after.rows_read("", "./lists/roster.yaml"), inline, "`load_data` resolves from the list file too");
}

/// A template whose evaluation fails on every row: a reported failure that
/// is not this template's proves no template ran.
const FAILING_TEMPLATE: &str = "template:\n    boom: \"{{ missing_fn() }}\"\n";

fn inline_root(declarations: &str, rows: &str) -> String {
    format!("---\n{declarations}sequence:\n{rows}---\nBody.\n")
}

/// A row authoring a generated key is refused on the executable route with
/// Claudine's code, before any template default is evaluated.
#[test]
fn a_row_authoring_a_generated_key_is_refused_before_templates_on_the_executable_route() {
    let repo = Repo::new();
    let root = repo.write("run.md", &inline_root(FAILING_TEMPLATE, "    - one\n    - name: two\n      id: mine\n"));

    let error = repo.try_plan(&root).expect_err("refused");

    assert!(
        matches!(&error, CompositionError::SequenceReservedStateKey { index: 1, key, .. } if key == "id"),
        "{error:?}"
    );
    assert!(!error.to_string().contains("missing_fn"), "a template ran: {error}");
}

/// A retired key in a row keeps Claudine's removed-grammar refusal and its
/// replacement hint on the executable route, before any template runs.
#[test]
fn a_row_authoring_a_retired_key_keeps_claudines_remedy() {
    let repo = Repo::new();
    let root = repo.write("run.md", &inline_root(FAILING_TEMPLATE, "    - name: one\n      setup: [x]\n"));

    let error = repo.try_plan(&root).expect_err("refused");

    assert!(
        matches!(&error, CompositionError::RemovedGrammar { removed, replacement, .. }
            if removed == "setup" && !replacement.is_empty()),
        "the retired key names its replacement: {error:?}"
    );
}

/// A template authoring the run's `sequence_id` or a `$schema` is refused
/// at its declaration on the executable route, before any row's defaults.
#[test]
fn a_template_authoring_a_reserved_key_is_refused_before_templates_run() {
    for key in ["sequence_id", "$schema"] {
        let repo = Repo::new();
        let declarations = format!("template:\n    {key}: \"x\"\n    boom: \"{{{{ missing_fn() }}}}\"\n");
        let root = repo.write("run.md", &inline_root(&declarations, "    - one\n"));

        let error = repo.try_plan(&root).expect_err("refused");

        assert!(
            matches!(&error, CompositionError::SequenceReservedTemplateKey { key: found, .. } if found == key),
            "{key}: {error:?}"
        );
        assert!(!error.to_string().contains("missing_fn"), "{key}: a template ran: {error}");
    }
}

/// The same generated key in a moved `kind: list` row is the shared
/// renderer's `dm.list.reserved_field`: Claudine runs the shared shape
/// checks on the whole file before any template, so a later row's key is
/// refused before an earlier row's default runs.
#[test]
fn a_generated_key_in_a_list_file_is_the_shared_reserved_field() {
    let repo = Repo::new();
    repo.write("lists/roster.yaml", &format!("kind: list\n{FAILING_TEMPLATE}list:\n    - one\n    - name: two\n      id: mine\n"));
    let root = repo.write("run.md", "---\nsequence: ./lists/roster.yaml\n---\nBody.\n");

    let error = repo.try_plan(&root).expect_err("refused");

    let list = ListError::find_in(&error).unwrap_or_else(|| panic!("a list error: {error:?}"));
    assert_eq!((list.code(), list.property(), list.key()), (ListErrorCode::ReservedField, "/list/1/id", Some("id")));
}

/// `load_data` renders row by row, so a registered `kind: sequence` row
/// authoring a generated key is refused before that row's own defaults
/// run, with the same shared code.
#[test]
fn a_generated_key_read_through_load_data_is_refused_before_its_rows_defaults() {
    let repo = Repo::new();
    repo.write("steps.yaml", &format!("kind: sequence\n{FAILING_TEMPLATE}sequence:\n    - name: one\n      id: mine\n"));

    let failure = repo.load_data("", "./steps.yaml").expect_err("refused");

    let read = ListError::find_in(&failure.error).unwrap_or_else(|| panic!("a list error: {}", failure.error));
    assert_eq!((read.code(), read.property(), read.key()), (ListErrorCode::ReservedField, "/sequence/0/id", Some("id")));
}

const LEGACY_STATE: &str = "$state:\n    sequence_id: string(required)\n";

/// A legacy `$state` requiring `sequence_id` passes on Claudine's route,
/// which supplies the run's token for validation only.
#[test]
fn a_legacy_state_requiring_the_sequence_id_passes_on_the_execution_route() {
    let repo = Repo::new();
    let path = repo.write("steps.yaml", &format!("kind: sequence\n{LEGACY_STATE}sequence:\n    - one\n    - two\n"));

    let plan = repo.plan(&path);

    assert_eq!(plan.steps.len(), 2);
    assert!(plan.steps.iter().all(|step| step.state.sequence_id == plan.sequence_id && !plan.sequence_id.is_empty()));
    assert!(plan.steps.iter().all(|step| !step.state.extra.contains_key("sequence_id")), "validation only");
}

/// The same file read as data has no run token: `dm.list.state` with the
/// typed `execution_only` reason, naming the key.
#[test]
fn a_legacy_state_requiring_the_sequence_id_is_execution_only_for_a_data_read() {
    let repo = Repo::new();
    repo.write("steps.yaml", &format!("kind: sequence\n{LEGACY_STATE}sequence:\n    - one\n    - two\n"));

    let failure = repo.load_data("", "./steps.yaml").expect_err("a data read has no run token");

    let list = ListError::find_in(&failure.error).unwrap_or_else(|| panic!("a list error: {}", failure.error));
    assert_eq!(list.code(), ListErrorCode::State);
    assert_eq!(list.reason(), Some(ListReason::ExecutionOnly));
    assert_eq!(list.key(), Some("sequence_id"));
    let detail = list.detail();
    assert_eq!(detail["reason"], json!("execution_only"), "{detail}");
    assert_eq!(detail["key"], json!("sequence_id"), "{detail}");
    assert!(detail["source"].as_str().is_some_and(|source| source.ends_with("steps.yaml")), "{detail}");
}

/// A closed `$state` declaring a row's name and generated fields, the usual
/// way to catch a misspelled row key. It declares no `sequence_id`.
const CLOSED_STATE: &str = "$state:\n    $constraints: { closed: true }\n    name: string\n    id: string\n    index: number\n    count: number\n    is_first: boolean\n    is_last: boolean\n";

/// A whole `kind: list` file is data Claudine shares with `load_data`: the
/// same closed `$state` judges the same row alike on both, and on the dry
/// run's recovering walk, because no run field enters its validation. The
/// runner attaches its token to the plan only after the rows are rendered.
#[test]
fn a_closed_list_state_validates_alike_for_load_data_and_a_sequence_reference() {
    let repo = Repo::new();
    repo.write("roster.yaml", &format!("kind: list\n{CLOSED_STATE}list:\n    - one\n"));
    let root = repo.write("run.md", "---\nsequence: ./roster.yaml\n---\nBody.\n");

    let read = repo.rows_read("", "./roster.yaml");
    let plan = repo.plan(&root);
    let check = repo.check(&root);

    let row = json!({"name": "one", "id": "one", "index": 1, "count": 1, "is_first": true, "is_last": true});
    assert_eq!(read, [row]);
    assert_eq!(plan_rows(&plan), read);
    assert!(!plan.sequence_id.is_empty() && plan.steps[0].state.sequence_id == plan.sequence_id);
    assert_eq!(check.list, RootList::Read, "{:?}", check.root_failures);
    let failures: Vec<_> = check.tasks.iter().flat_map(|task| task.failures.iter().map(|f| f.error.to_string())).collect();
    assert_eq!((check.tasks.len(), failures), (1, Vec::<String>::new()));
}

/// A data list's `$state` requiring `sequence_id` is refused alike by
/// `load_data` and a Claudine reference, as a missing field: neither
/// supplies a run field, and a built-in list has no execution-only keys.
#[test]
fn a_list_state_requiring_the_sequence_id_is_missing_on_both_readers() {
    let repo = Repo::new();
    repo.write("roster.yaml", &format!("kind: list\n{LEGACY_STATE}list:\n    - one\n"));
    let root = repo.write("run.md", "---\nsequence: ./roster.yaml\n---\nBody.\n");

    let read = repo.load_data("", "./roster.yaml").expect_err("a data read has no run token");
    let planned = repo.try_plan(&root).expect_err("a data list has no run token");

    let verdicts: Vec<_> = [ListError::find_in(&read.error), ListError::find_in(&planned)]
        .into_iter()
        .map(|list| {
            let list = list.unwrap_or_else(|| panic!("a list error: {} / {planned:?}", read.error));
            (list.code(), list.reason(), list.key().map(str::to_string))
        })
        .collect();
    assert_eq!(verdicts[0], (ListErrorCode::State, Some(ListReason::Missing), Some("sequence_id".to_string())));
    assert_eq!(verdicts[1], verdicts[0]);
}

/// The formal sequence routes keep the legacy `$state` view, which the
/// pre-list `StepState::to_value` also carried: a closed `$state` without
/// `sequence_id` reports it as an extra field on an unkinded inline YAML list,
/// a direct `kind: sequence` file, and a whole executable reference,
/// while one requiring it passes. Read as data, the same `kind: sequence`
/// file has no run field and validates.
#[test]
fn formal_sequence_routes_keep_the_legacy_sequence_id_view() {
    let rows = "sequence:\n    - one\n";
    for (label, state, closed) in [("closed", CLOSED_STATE, true), ("legacy", LEGACY_STATE, false)] {
        let repo = Repo::new();
        let inline = repo.write("inline.yaml", &format!("{state}{rows}"));
        let direct = repo.write("steps.yaml", &format!("kind: sequence\n{state}{rows}"));
        let referenced = repo.write("run.md", "---\nsequence: ./steps.yaml\n---\nBody.\n");

        for root in [&inline, &direct, &referenced] {
            let planned = repo.try_plan(root);
            if closed {
                let error = planned.expect_err("the run's `sequence_id` is an extra field");
                let list = ListError::find_in(&error).unwrap_or_else(|| panic!("{label} {}: {error:?}", root.display()));
                assert_eq!(list.code(), ListErrorCode::State, "{label} {}", root.display());
                assert!(list.to_string().contains("sequence_id"), "{label} {}: {list}", root.display());
            } else {
                assert!(planned.is_ok_and(|plan| plan.is_some()), "{label} {}", root.display());
            }
        }
        if closed {
            let row = json!({"name": "one", "id": "one", "index": 1, "count": 1, "is_first": true, "is_last": true});
            assert_eq!(repo.rows_read("", "./steps.yaml"), [row], "a data read supplies no run field");
        }
    }
}

/// Two checkouts, `A` (where the run is launched) and `B` (which holds the
/// list), each with a `values.yaml` naming it and a `state.yaml` of its own:
/// `A`'s requires a key no row or caller has, `B`'s every row meets.
fn two_checkouts() -> (Repo, Repo) {
    let (a, b) = (Repo::new(), Repo::new());
    for (repo, marker, state) in [
        (&a, "A", "$schema:\n    launch_only: string(required)\n"),
        (&b, "B", "$schema:\n    name: string\n"),
    ] {
        let root = repo.docs.parent().expect("repository root");
        std::fs::write(root.join("values.yaml"), format!("home: {marker}\n")).expect("values");
        std::fs::write(root.join("state.yaml"), state).expect("state");
    }
    b.write("values.yaml", "home: B docs\n");
    b.write("state.yaml", "$schema:\n    name: string\n");
    (a, b)
}

/// A run in `a` whose `sequence:` names `list` by its absolute path.
fn run_of(a: &Repo, list: &Path) -> PathBuf {
    let list = biscuit_file::to_forward_slash_string(list);
    a.write("run.md", &format!("---\nsequence: '{list}'\n---\nBody.\n"))
}

/// The `repo` field of every planned row, and the dry run's row failures.
fn planned_repos(a: &Repo, root: &Path) -> (Vec<Value>, Vec<String>) {
    let repos = plan_rows(&a.plan(root)).into_iter().map(|row| row["repo"].clone()).collect();
    let check = a.check(root);
    let failures = check.tasks.iter().flat_map(|task| task.failures.iter().map(|f| f.error.to_string())).collect();
    (repos, failures)
}

/// A whole built-in list in another checkout, referenced from a run in the
/// launch checkout, resolves its template's `^` read and its `^` `$state`
/// and `$schema` declarations in its own checkout, on the plan and the dry
/// run alike.
#[test]
fn a_referenced_list_in_another_checkout_resolves_its_caret_references_there() {
    let (a, b) = two_checkouts();
    let list = b.write(
        "roster.yaml",
        "kind: list\n$state: ^state.yaml\n$schema: ^state.yaml\ntemplate:\n    repo: \"{{ load_data('^values.yaml').home }}\"\nlist:\n    - one\n",
    );
    let root = run_of(&a, &list);
    assert_eq!(planned_repos(&a, &root), (vec![json!("B")], Vec::new()));
}

/// Its `./` template read and `./` `$state` are the list file's siblings.
#[test]
fn a_referenced_list_in_another_checkout_resolves_relative_references_beside_it() {
    let (a, b) = two_checkouts();
    let list = b.write(
        "roster.yaml",
        "kind: list\n$state: ./state.yaml\ntemplate:\n    repo: \"{{ load_data('./values.yaml').home }}\"\nlist:\n    - one\n",
    );
    let root = run_of(&a, &list);
    assert_eq!(planned_repos(&a, &root), (vec![json!("B docs")], Vec::new()));
}

/// Control: a whole executable `kind: sequence` file in another checkout
/// resolves the same references in its own checkout.
#[test]
fn a_referenced_sequence_in_another_checkout_resolves_its_references_there() {
    let (a, b) = two_checkouts();
    let sequence = b.write(
        "steps.yaml",
        "kind: sequence\n$state: ^state.yaml\ntemplate:\n    repo: \"{{ load_data('^values.yaml').home }}\"\nsequence:\n    - one\n",
    );
    let root = run_of(&a, &sequence);
    assert_eq!(plan_rows(&a.plan(&root)).into_iter().map(|row| row["repo"].clone()).collect::<Vec<_>>(), [json!("B")]);
}

/// A row's executable and options stay the step's dispatch on the execution
/// route, while a data read keeps them, nested `sequence:` included, as
/// ordinary row values: the complete rows are equal.
#[test]
fn executables_dispatch_on_the_run_and_stay_row_values_in_a_data_read() {
    let repo = Repo::new();
    repo.write("p.md", "Prompt.\n");
    let path = repo.write(
        "steps.yaml",
        "kind: sequence\ntemplate:\n    note: \"{{ name }}!\"\nsequence:\n    - name: write\n      prompt: ./p.md\n      with:\n          topic: x\n    - name: nest\n      sequence:\n          - name: inner\n            shell: echo inner\n    - name: run\n      shell: echo run\n",
    );

    let plan = repo.plan(&path);
    let dispatch: Vec<_> = plan
        .steps
        .iter()
        .map(|step| step.executable.as_ref().map(|executable| (executable.field, executable.options.clone())))
        .collect();
    assert_eq!(
        dispatch,
        [
            Some((ExecutableField::Prompt, Map::from_iter([("with".to_string(), json!({"topic": "x"}))]))),
            Some((ExecutableField::Sequence, Map::new())),
            Some((ExecutableField::Shell, Map::new())),
        ]
    );
    assert!(plan.steps.iter().all(|step| !step.state.extra.contains_key("prompt")), "dispatch is not state");

    let read = repo.rows_read("", "./steps.yaml");
    assert_eq!(read, plan_rows(&plan));
    assert_eq!(read[1]["sequence"], json!([{"name": "inner", "shell": "echo inner"}]), "a nested list is a value");
    assert_eq!(read[1]["note"], json!("nest!"));
}

/// A whole `kind: sequence` file named from a Markdown sequence keeps the
/// executable compatibility route: the plan the file has when run directly.
#[test]
fn a_named_whole_sequence_file_keeps_its_compatibility_route() {
    let repo = Repo::new();
    let steps = repo.write(
        "steps.yaml",
        "kind: sequence\ntemplate:\n    note: \"{{ name }}!\"\nsequence:\n    - one\n    - name: two\n      shell: echo two\n",
    );
    let root = repo.write("run.md", "---\nsequence: ./steps.yaml\n---\nBody.\n");

    let referenced = repo.plan(&root);
    let direct = repo.plan(&steps);

    assert!(matches!(referenced.source, SequenceSource::External { .. }), "{:?}", referenced.source);
    assert!(referenced.document_scope.is_some());
    assert_eq!(plan_rows(&referenced), plan_rows(&direct));
    assert_eq!(referenced.steps[1].executable.as_ref().map(|executable| executable.field), Some(ExecutableField::Shell));
}

/// An offset into the same file selects foreign data: the array as written,
/// no template filled.
#[test]
fn an_offset_into_a_sequence_file_stays_foreign_data() {
    let repo = Repo::new();
    repo.write(
        "steps.yaml",
        "kind: sequence\ntemplate:\n    note: \"{{ name }}!\"\nsequence:\n    - one\n    - name: two\n",
    );
    let root = repo.write("run.md", "---\nsequence: \"./steps.yaml -> sequence\"\n---\nBody.\n");

    let plan = repo.plan(&root);

    assert!(matches!(&plan.source, SequenceSource::DataFile { operator: None, .. }), "{:?}", plan.source);
    assert_eq!(plan.steps.iter().map(|step| step.name.as_str()).collect::<Vec<_>>(), ["one", "two"]);
    assert!(plan.steps.iter().all(|step| !step.state.extra.contains_key("note")), "no template is filled");
}

/// Foreign rows keep lenient normalization and never reach the renderer:
/// a number becomes a name, a nameless object gets its one-based ordinal.
/// An offset into a `kind: list` file selects its rows as written (the
/// renderer would refuse a number row and fill the template), and so does
/// an expression source.
#[test]
fn foreign_rows_keep_lenient_normalization() {
    let cases = [
        ("an offset into a list file", "\"./data.yaml -> list\""),
        ("an expression", "\"{{ load_data('./plain.yaml').list }}\""),
    ];
    for (label, source) in cases {
        let repo = Repo::new();
        let rows = "    - 7\n    - other: x\n    - name: three\n";
        repo.write("data.yaml", &format!("kind: list\ntemplate:\n    note: filled\nlist:\n{rows}"));
        repo.write("plain.yaml", &format!("list:\n{rows}"));
        let root = repo.write("run.md", &format!("---\nsequence: {source}\n---\nBody.\n"));

        let plan = repo.try_plan(&root).unwrap_or_else(|error| panic!("{label}: {error:?}")).expect("a plan");

        let names: Vec<_> = plan.steps.iter().map(|step| step.state.name.as_str()).collect();
        assert_eq!(names, ["7", "2", "three"], "{label}");
        assert_eq!(plan.steps[1].state.extra.get("other"), Some(&json!("x")), "{label}");
        assert!(plan.steps.iter().all(|step| !step.state.extra.contains_key("note")), "{label}: no template applied");
    }
}

/// The passive check renders the list recovering: a row failing its
/// `$state` and a `null` row are set aside at their authored positions,
/// and the kept rows are numbered compactly over the structurally valid
/// rows with their authored ordinals, for the inline and the moved list.
#[test]
fn passive_recovery_sets_bad_rows_aside_with_their_authored_location() {
    let declarations = "$state:\n    rank: number(required)\n";
    let rows = "    - name: a\n      rank: 1\n    - name: b\n    - name: c\n      rank: 3\n    - null\n    - name: e\n      rank: 5\n";
    let routes = [("inline", "run.md", "sequence", false), ("moved", "roster.yaml", "list", true)];
    for (label, file, property, moved) in routes {
        let repo = Repo::new();
        let root = if moved {
            repo.write("lists/roster.yaml", &format!("kind: list\n{declarations}list:\n{rows}"));
            repo.write("run.md", "---\nsequence: ./lists/roster.yaml\n---\nBody.\n")
        } else {
            repo.write("run.md", &inline_root(declarations, rows))
        };

        let check = repo.check(&root);

        assert_eq!(check.list, RootList::Read, "{label}");
        let rows: Vec<_> = check
            .tasks
            .iter()
            .map(|task| {
                let (file, property) = task.site.authored();
                let position = task.seq.as_ref().map(|seq| (seq["index"].clone(), seq["count"].clone()));
                let codes: Vec<_> = task.failures.iter().map(|failure| failure.error.code().to_string()).collect();
                (file.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string(), property.to_string(), position, codes)
            })
            .collect();
        let at = |ordinal: usize| format!("{property}[{ordinal}]");
        let kept = |index: u64| Some((json!(index), json!(4)));
        let bad_row = if moved { "dm.list.invalid_row" } else { "composition.failed" };
        assert_eq!(
            rows,
            [
                (file.to_string(), at(0), kept(1), vec![]),
                (file.to_string(), at(1), None, vec!["dm.list.state".to_string()]),
                (file.to_string(), at(2), kept(3), vec![]),
                (file.to_string(), at(3), None, vec![bad_row.to_string()]),
                (file.to_string(), at(4), kept(4), vec![]),
            ],
            "{label}"
        );
        for task in check.tasks.iter().filter(|task| !task.failures.is_empty()) {
            let site = task.failures[0].error.sequence_site().unwrap_or_else(|| panic!("{label}: a located failure"));
            assert!(site.file.as_deref().is_some_and(|path| path.ends_with(file)), "{label}: {site:?}");
            assert_eq!(site.property.as_deref(), Some(task.site.authored().1), "{label}");
        }
    }
}

/// A malformed field in a schema file a list's `$state` or `$schema` names
/// is located in that file, at the field and its proven position, keeping
/// the list's reference, on the referenced-list plan, the recovering dry
/// run, and a formal sequence's preparation; a malformed inline field is
/// located at that field; a missing file stays at the reference.
#[test]
fn a_list_declaration_failure_is_located_where_it_is_written() {
    let malformed = "$schema:\n    name: \"number(min(\"\n";
    let routes = [
        ("list $state", "lists/roster.yaml", "kind: list\n$state: ./state.yaml\nlist: [one]\n", "/$state"),
        ("list $schema", "lists/roster.yaml", "kind: list\n$schema: ./state.yaml\nlist: [one]\n", "/$schema"),
        ("formal $state", "lists/steps.yaml", "kind: sequence\n$state: ./state.yaml\nsequence: [one]\n", "/$state"),
    ];
    for (label, list, text, reference) in routes {
        let repo = Repo::new();
        let list = repo.write(list, text);
        let state = repo.write("lists/state.yaml", malformed);
        let root = repo.write("run.md", &format!("---\nsequence: ./{}\n---\nBody.\n", list.strip_prefix(&repo.docs).unwrap().display()));

        let planned = repo.try_plan(&root).expect_err("the declaration is refused");
        let check = repo.check(&root);
        assert_eq!(check.list, RootList::Unread, "{label}");
        let checked = &check.root_failures.last().unwrap_or_else(|| panic!("{label}: a root failure")).error;
        for error in [&planned, checked] {
            let failure = ListError::find_in(error).unwrap_or_else(|| panic!("{label}: {error:?}"));
            assert_eq!(failure.code(), ListErrorCode::InvalidDeclaration, "{label}");
            assert_eq!((failure.source_file(), failure.property()), (Some(state.as_path()), "/$schema/name"), "{label}");
            assert_eq!(failure.reference(), Some((list.as_path(), reference)), "{label}");
            let site = error.sequence_site().unwrap_or_else(|| panic!("{label}: a located failure"));
            assert_eq!(site.file.as_deref(), Some(state.as_path()), "{label}");
            assert_eq!(site.property.as_deref(), Some("$schema.name"), "{label}");
            assert_eq!(site.position, Some((2, 11)), "{label}");
        }
    }

    let repo = Repo::new();
    let list = repo.write("roster.yaml", "kind: list\n$state:\n    name: \"number(min(\"\nlist: [one]\n");
    let root = repo.write("run.md", "---\nsequence: ./roster.yaml\n---\nBody.\n");
    let error = repo.try_plan(&root).expect_err("the inline field is refused");
    let site = error.sequence_site().expect("a located failure");
    assert_eq!((site.file.as_deref(), site.property.as_deref()), (Some(list.as_path()), Some("$state.name")));

    repo.write("roster.yaml", "kind: list\n$state: ./absent.yaml\nlist: [one]\n");
    let error = repo.try_plan(&root).expect_err("the reference is unresolved");
    let failure = ListError::find_in(&error).expect("a list failure");
    assert_eq!((failure.property(), failure.reason(), failure.reference()), ("/$state", Some(ListReason::Unresolved), None));
}

/// A `$state` whose slot is pure, and a `$schema` whose slot is pure.
const PURE_SLOTS: &str = "$state:\n    name: \"enum({{ ['one'] }})\"\n$schema:\n    app: \"enum({{ ['WezTerm'] }})\"\n";

/// A referenced data list and the formal sequence routes run a pure schema
/// slot in their row state and list requirements, in the plan and the dry
/// run alike, as `load_data` does.
#[test]
fn a_pure_schema_slot_in_a_list_declaration_resolves_on_every_route() {
    let repo = Repo::new();
    let rows = "    - one\n";
    repo.write("roster.yaml", &format!("kind: list\n{PURE_SLOTS}list:\n{rows}"));
    let referenced = repo.write("run.md", "---\napp: WezTerm\nsequence: ./roster.yaml\n---\nBody.\n");
    let inline = repo.write("inline.md", &format!("---\napp: WezTerm\n{PURE_SLOTS}sequence:\n{rows}---\nBody.\n"));
    let direct = repo.write("steps.yaml", &format!("kind: sequence\napp: WezTerm\n{PURE_SLOTS}sequence:\n{rows}"));

    assert_eq!(repo.rows_read("app: WezTerm\n", "./roster.yaml")[0]["name"], json!("one"));
    for root in [&referenced, &inline, &direct] {
        assert_eq!(plan_rows(&repo.plan(root))[0]["name"], json!("one"), "{}", root.display());
        let check = repo.check(root);
        let failures: Vec<_> = check
            .root_failures
            .iter()
            .map(|f| f.error.to_string())
            .chain(check.tasks.iter().flat_map(|task| task.failures.iter().map(|f| f.error.to_string())))
            .collect();
        assert_eq!((check.list, check.tasks.len(), failures), (RootList::Read, 1, Vec::<String>::new()), "{}", root.display());
    }
}

/// A list's `$state` slot reading a file nothing granted: the plan reports
/// the slot's approval code, never an invalid declaration, and the dry run
/// defers the list instead of refusing it.
#[test]
fn an_ungranted_list_state_slot_needs_approval_and_a_dry_run_defers_it() {
    let repo = Repo::new();
    let root = ungranted_list_slot(&repo);

    let error = repo.try_plan(&root).expect_err("the slot's read needs approval");
    assert!(ListError::find_in(&error).is_none(), "not a list declaration failure: {error:?}");
    assert!(error.to_string().contains("names.json"), "{error}");
    assert_slot_approval_required(&error);

    let check = repo.check(&root);
    assert_eq!(check.list, RootList::Deferred, "{:?}", check.root_failures.iter().map(|f| f.error.to_string()).collect::<Vec<_>>());
    assert!(check.root_failures.iter().any(|failure| failure.error.deferral_reason().is_some()));
}

/// `run.md` referencing a roster whose `$state` slot reads `names.json`,
/// which neither the user nor the repository pre-approves (their defaults
/// would allow a JSON file beside the list), so `ask` decides the read.
fn ungranted_list_slot(repo: &Repo) -> PathBuf {
    let no_reads = "permissions:\n    file-read: []\n";
    std::fs::write(repo.home.join(".darkmatter.yaml"), no_reads).expect("user configuration");
    std::fs::write(repo.docs.parent().expect("repository root").join(".darkmatter.yaml"), no_reads).expect("repository configuration");
    repo.write("names.json", "[\"one\"]\n");
    repo.write("roster.yaml", "kind: list\n$state:\n    name: \"enum({{ load_data('./names.json') }})\"\nlist:\n    - one\n");
    repo.write("run.md", "---\nsequence: ./roster.yaml\n---\nBody.\n")
}

/// What a lifecycle `failure` handler reads for `error`: a document
/// `$schema` slot's refusal, with the slot's approval code and the grants
/// that would allow its read.
fn assert_slot_approval_required(error: &CompositionError) {
    use claudine::diagnostics::{DiagnosticSnapshot, DiagnosticSnapshotExt as _};
    let snapshot = DiagnosticSnapshot::select(error).expect("a registered diagnostic");
    assert_eq!(
        (snapshot.code.as_str(), &snapshot.detail["slot_code"]),
        ("composition.schema_slot_failed", &json!("dm.schema.slot_approval_required")),
        "{error:?}",
    );
    let CompositionError::SchemaSlotFailed { slots, .. } = error else { panic!("a slot refusal: {error:?}") };
    assert!(slots[0].grants_needed.as_ref().is_some_and(|grants| !grants.is_empty()), "{slots:?}");
}

/// Answers each slot read with its first choice (allow for this run) or
/// leaves it unanswered, counting what it was asked.
struct SlotAnswers {
    approve: bool,
    asked: std::sync::Mutex<usize>,
}

impl ShellApprovalHandler for SlotAnswers {
    fn approve(&self, _request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        Ok(ShellApprovalDecision::Deny)
    }

    fn approve_slot_reads(&self, requests: &[SlotGrantRequest]) -> Result<Vec<SlotGrantDecision>, ShellExpansionError> {
        *self.asked.lock().expect("asked") += requests.len();
        Ok(requests
            .iter()
            .map(|request| match (self.approve, request.choices.first()) {
                (true, Some(grant)) => SlotGrantDecision::from_grant(grant),
                _ => SlotGrantDecision::Unanswered,
            })
            .collect())
    }
}

/// A run's discovery, root plan, and graph walk with the run's slot
/// session answered by `handler`, as `claudine sequence` prepares them.
#[allow(clippy::result_large_err, reason = "the entry points' own result, read unchanged")]
fn launch_with(repo: &Repo, root: &Path, handler: Arc<SlotAnswers>) -> Result<(SequencePlan, PreflightGraph), CompositionError> {
    let source = repo.source(root);
    let invocation = InvocationContext::capture(&repo.snapshot()).expect("an invocation");
    let source_context = invocation.derive_source(&source.resolved_path).expect("a source context");
    let context = source_context.file_resolution_context().clone();
    let compose_context = invocation.capture_launch_context(
        &darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown),
    );
    let session = launch_slot_session(Some(&invocation), &context, Some(handler))?;
    let discovery = InputDiscoveryOptions::new(&context, &compose_context)
        .with_invocation(&invocation, &source_context)
        .with_slot_session(&session);
    let inventory = discover_sequence_inputs(&source, discovery)?;
    let options = SequenceSourceOptions::new(&context)
        .with_compose_context(&compose_context)
        .with_invocation(&invocation)
        .with_slot_session(&session);
    let plan = resolve_sequence_plan_with(&source, options)?.expect("declares a sequence");
    let graph = build_preflight_graph_after_discovery(
        &plan, &source, compose_context, &invocation, &source_context, None, &inventory,
    )?;
    Ok((plan, graph))
}

/// A launch whose approval handler allows the list slot's read is asked
/// once for the whole run (discovery, the plan, and the graph share the
/// session, which keeps it for nested rereads), and the list renders.
#[test]
fn a_launch_asks_once_about_a_list_slot_read_and_renders_the_list() {
    let repo = Repo::new();
    let root = ungranted_list_slot(&repo);
    let handler = Arc::new(SlotAnswers { approve: true, asked: std::sync::Mutex::new(0) });

    let (plan, graph) = launch_with(&repo, &root, Arc::clone(&handler)).expect("the approved read renders the list");

    assert_eq!(plan_rows(&plan)[0]["name"], json!("one"));
    assert_eq!(*handler.asked.lock().expect("asked"), 1);
    assert!(graph.slot_session().is_some(), "nested rereads keep the run's session");
}

/// A whole-value `{{ … }}` source whose `load_data` renders the list reads
/// through the run's slot session too: the read is asked about and the
/// list renders, never refused by a session that asks nothing.
#[test]
fn an_expression_source_list_read_asks_through_the_run_session() {
    let repo = Repo::new();
    ungranted_list_slot(&repo);
    let root = repo.write("run.md", "---\nsequence: \"{{ map(load_data('./roster.yaml'), row => row.name) }}\"\n---\nBody.\n");
    let handler = Arc::new(SlotAnswers { approve: true, asked: std::sync::Mutex::new(0) });

    let (plan, _) = launch_with(&repo, &root, Arc::clone(&handler)).expect("the approved read renders the list");

    assert_eq!(plan_rows(&plan)[0]["name"], json!("one"));
    assert_eq!(*handler.asked.lock().expect("asked"), 1);

    // Declined, the expression reports the slot's approval refusal, as a
    // referenced list does, never a generic expression failure.
    let handler = Arc::new(SlotAnswers { approve: false, asked: std::sync::Mutex::new(0) });
    let error = launch_with(&repo, &root, handler).expect_err("the read is not approved");
    assert_slot_approval_required(&error);
}

/// A launch whose handler does not allow the read reports the slot's
/// approval refusal, as a document `$schema` slot's is.
#[test]
fn a_declined_list_slot_read_reports_the_slot_approval_code() {
    let repo = Repo::new();
    let root = ungranted_list_slot(&repo);
    let handler = Arc::new(SlotAnswers { approve: false, asked: std::sync::Mutex::new(0) });

    let error = launch_with(&repo, &root, Arc::clone(&handler)).expect_err("the read is not approved");

    assert_slot_approval_required(&error);
    assert_eq!(*handler.asked.lock().expect("asked"), 1);
}

/// A referenced list whose `$schema` names a root-union file is refused as
/// its declaration at the reference, on the plan and the recovering dry run,
/// before the caller's values are checked (the caller here supplies neither
/// arm's key); the same requirement as one object is a requirement failure.
#[test]
fn a_referenced_list_requirement_union_is_refused_before_the_caller_check() {
    let repo = Repo::new();
    repo.write("union.yaml", "kind: schema\n$schema:\n    - topic: string(required)\n    - subject: string(required)\n");
    repo.write("object.yaml", "kind: schema\n$schema:\n    topic: string(required)\n");
    let list = repo.write("roster.yaml", "kind: list\n$schema: ./union.yaml\nlist: [one]\n");
    let root = repo.write("run.md", "---\nsequence: ./roster.yaml\n---\nBody.\n");

    let planned = repo.try_plan(&root).expect_err("the union is refused");
    let check = repo.check(&root);
    let checked = &check.root_failures.last().expect("a root failure").error;
    for error in [&planned, checked] {
        let failure = ListError::find_in(error).unwrap_or_else(|| panic!("{error:?}"));
        assert_eq!(
            (failure.code(), failure.source_file(), failure.property(), failure.reason()),
            (ListErrorCode::InvalidDeclaration, Some(list.as_path()), "/$schema", Some(ListReason::WrongType))
        );
    }

    repo.write("roster.yaml", "kind: list\n$schema: ./object.yaml\nlist: [one]\n");
    let error = repo.try_plan(&root).expect_err("the caller lacks `topic`");
    let failure = ListError::find_in(&error).unwrap_or_else(|| panic!("{error:?}"));
    assert_eq!((failure.code(), failure.key()), (ListErrorCode::Requirement, Some("topic")));
}
