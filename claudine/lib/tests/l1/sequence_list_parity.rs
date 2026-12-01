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
    CompositionError, ExecutableField, ResolvedCompositionSource, RootList, SequenceCheck, SequenceCheckRequest,
    SequencePlan, SequenceSource, check_sequence_tree, is_yaml_source, load_yaml_document,
    resolve_composition_source_in_context, resolve_sequence_plan,
};
use claudine::diagnostics::Diagnostic as _;
use claudine::invocation_context::InvocationContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{
    ComposeContext, ComposeFailure, ComposeOptions, ComposeRequest, RequestSnapshot, build_resolution_context,
};
use darkmatter::markdown::lists::{ListError, ListErrorCode, ListReason};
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
            session: None,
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
