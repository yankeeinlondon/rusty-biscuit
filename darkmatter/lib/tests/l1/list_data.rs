//! Authored lists read through `load_data` and public composition: rendered
//! rows (shorthand, ordered template defaults, generated fields) returned in
//! place of the literal YAML, one parse shared by callers with different
//! values, `dm.list.*` failures projected with their place in the list
//! source, `as` and destination-schema failures mapped back to the authored
//! row or template field, `try` recovery limited to row failures, pure
//! templates, guarded and deferred template reads, and the recursion limits.
//!
//! Every fixture lives in its own temporary directory and every request is
//! anchored there, so no test reads this repository or the process
//! directory.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use darkmatter::markdown::compose::expression::read_gate::ReadLocation;
use darkmatter::markdown::compose::expression::{DataLocation, Diagnostic, ExpressionError};
use darkmatter::markdown::compose::passive::{DeferralReason, DeferredConstruct};
use darkmatter::markdown::compose::remote::RemoteReadConfig;
use darkmatter::markdown::compose::report_diagnostics::error_diagnostics;
use darkmatter::markdown::compose::shell_expansion::{
    ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionOptions,
};
use darkmatter::markdown::compose::{
    CacheAccessMode, ComposeContext, ComposeFailure, ComposeOptions, ComposeReport, ComposeRequest, DataRuntime,
    RequestSnapshot, ShellExpansionError,
};
use darkmatter::markdown::lists::{ListError, ListErrorCode, MAX_ACTIVE_LISTS};
use darkmatter::markdown::schemas::slots::grants::{SlotGrantDecision, SlotGrantRequest};
use darkmatter::markdown::{Markdown, MarkdownError};
use serde_json::{Value, json};
use tempfile::TempDir;
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

// ── Fixtures ────────────────────────────────────────────────────────────────

type Composed = Result<(Markdown, ComposeReport), Box<ComposeFailure>>;

/// A canonical temporary folder: the spelling a list's resolved identity,
/// its trail, and the read set use.
struct Fixture {
    _temp: TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        Self { _temp: temp, root }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        std::fs::write(&path, text).expect("write fixture");
        path
    }

    /// The read-set and `data_location.file` spelling of `name`.
    fn entry(&self, name: &str) -> String {
        biscuit_file::to_forward_slash_string(&self.path(name))
    }

    /// Composes `text` as `name`, anchored at the fixture.
    fn compose_as(&self, name: &str, text: &str, options: ComposeOptions) -> Composed {
        let document = self.write(name, text);
        let request = crate::request_support::request(options.with_source_file(&document));
        Markdown::try_from(document.as_path()).expect("document loads").compose_with_warnings(&request)
    }

    fn compose(&self, text: &str) -> Composed {
        self.compose_as("doc.md", text, ComposeOptions::new())
    }

    /// The value `expression` returns in `doc.md` under `frontmatter`
    /// (`as_json` renders only a list, so the value is wrapped in one).
    fn value_with(&self, frontmatter: &str, expression: &str, options: ComposeOptions) -> Value {
        match self.compose_as("doc.md", &document(frontmatter, expression), options) {
            Ok((composed, _)) => unwrap_json(composed.content()),
            Err(failure) => panic!("{expression} failed: {}", failure.error),
        }
    }

    fn value(&self, expression: &str) -> Value {
        self.value_with("", expression, ComposeOptions::new())
    }

    fn failure_with(&self, frontmatter: &str, expression: &str) -> Box<ComposeFailure> {
        match self.compose(&document(frontmatter, expression)) {
            Ok((composed, _)) => panic!("{expression} composed: {}", composed.content()),
            Err(failure) => failure,
        }
    }

    fn failure(&self, expression: &str) -> Box<ComposeFailure> {
        self.failure_with("", expression)
    }
}

/// A document rendering `expression`'s value as JSON, under `frontmatter`
/// when it is not empty.
fn document(frontmatter: &str, expression: &str) -> String {
    let body = format!("{{{{ as_json([{expression}]) }}}}\n");
    if frontmatter.is_empty() { body } else { format!("---\n{frontmatter}\n---\n{body}") }
}

fn unwrap_json(content: &str) -> Value {
    let text = content.trim();
    let wrapped: Value = serde_json::from_str(text).unwrap_or_else(|error| panic!("{text:?} is not JSON: {error}"));
    wrapped[0].clone()
}

/// The one record a failure reports.
#[track_caller]
fn only_record(failure: &ComposeFailure) -> Diagnostic {
    let records = error_diagnostics(&failure.error);
    assert_eq!(records.len(), 1, "{records:#?}");
    records.into_iter().next().expect("one record")
}

/// The typed list failure in a composition failure's cause chain, as a
/// lifecycle `failure` event finds it.
#[track_caller]
fn list_failure(failure: &ComposeFailure) -> ListError {
    ListError::find_in(&failure.error).cloned().unwrap_or_else(|| panic!("no list failure in: {}", failure.error))
}

fn located(file: String, pointer: &str, line: Option<usize>, column: Option<usize>) -> DataLocation {
    DataLocation { file, pointer: Some(pointer.to_string()), line, column, byte_offset: None }
}

/// Every expression error in `failure`'s cause chain, callbacks unwrapped.
fn expression_errors(failure: &ComposeFailure) -> Vec<&ExpressionError> {
    let mut found = Vec::new();
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(&failure.error);
    while let Some(error) = current {
        let expression = error
            .downcast_ref::<ExpressionError>()
            .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
        if let Some(expression) = expression {
            found.push(expression.without_callbacks());
        }
        current = error.source();
    }
    found
}

/// The spec's roster, with `kebab_case` for the slug.
const ROSTER: &str = "\
kind: list
$state:
    name: string(required) -> name of the app
    url: url -> primary URL for the app
    os: enum(linux, macos, windows)[](required)
template:
    slug: \"{{ kebab_case(name) }}\"
    file: \"{{ slug }}.md\"
list:
    - name: Wezterm
      url: https://wezterm.org/
      os: [linux, macos, windows]
    - name: Ghostty
      os: [linux, macos]
";

// ── Rendered rows ───────────────────────────────────────────────────────────

/// The roster returns its rendered rows: authored fields, template defaults
/// in authored order, and the generated fields.
#[test]
fn the_roster_returns_its_rendered_rows() {
    let fixture = Fixture::new();
    fixture.write("terminal-roster.yaml", ROSTER);
    assert_eq!(
        fixture.value("load_data('./terminal-roster.yaml')"),
        json!([
            {
                "name": "Wezterm", "url": "https://wezterm.org/", "os": ["linux", "macos", "windows"],
                "slug": "wezterm", "file": "wezterm.md",
                "id": "wezterm", "index": 1, "count": 2, "is_first": true, "is_last": false
            },
            {
                "name": "Ghostty", "os": ["linux", "macos"],
                "slug": "ghostty", "file": "ghostty.md",
                "id": "ghostty", "index": 2, "count": 2, "is_first": false, "is_last": true
            }
        ])
    );
}

#[test]
fn a_string_row_is_shorthand_for_its_name() {
    let fixture = Fixture::new();
    fixture.write("agents.yaml", "kind: list\nlist: [claude, codex]\n");
    assert_eq!(
        fixture.value("load_data('./agents.yaml')"),
        json!([
            {"name": "claude", "id": "claude", "index": 1, "count": 2, "is_first": true, "is_last": false},
            {"name": "codex", "id": "codex", "index": 2, "count": 2, "is_first": false, "is_last": true}
        ])
    );
}

/// A `format: yaml` option makes any extension a YAML source, and so a list.
#[test]
fn a_yaml_format_override_renders_a_list_whatever_its_extension() {
    let fixture = Fixture::new();
    fixture.write("agents.txt", "kind: list\nlist: [claude]\n");
    assert_eq!(
        fixture.value("load_data('./agents.txt', null, {format: 'yaml'})"),
        json!([{"name": "claude", "id": "claude", "index": 1, "count": 1, "is_first": true, "is_last": true}])
    );
}

/// Only the string `kind: list` selects the renderer; every other mapping
/// is the literal data it holds.
#[test]
fn a_mapping_without_the_list_kind_is_literal_data() {
    let fixture = Fixture::new();
    for (name, kind) in [("none", ""), ("null", "kind: null\n"), ("number", "kind: 3\n"), ("unknown", "kind: roster\n")] {
        let file = format!("{name}.yaml");
        fixture.write(&file, &format!("{kind}list: [claude]\n"));
        let mut expected = serde_json::Map::new();
        if !kind.is_empty() {
            let parsed: Value = serde_yaml_ng::from_str(kind).expect("kind parses");
            expected.extend(parsed.as_object().expect("a mapping").clone());
        }
        expected.insert("list".into(), json!(["claude"]));
        assert_eq!(fixture.value(&format!("load_data('./{file}')")), Value::Object(expected), "{name}");
    }
}

/// A list renders for each call with that caller's values, from one parse
/// of the source the runtime holds.
#[test]
fn one_parse_serves_callers_with_different_values() {
    let fixture = Fixture::new();
    fixture.write("labels.yaml", "kind: list\ntemplate:\n    label: \"{{ owner }}/{{ name }}\"\nlist: [a, b]\n");
    let runtime = DataRuntime::new();
    let labels = "map(load_data('./labels.yaml'), row => row.label)";
    let first = fixture.value_with("owner: ada", labels, ComposeOptions::new().with_data_runtime(runtime.clone()));
    let second = fixture.value_with("owner: grace", labels, ComposeOptions::new().with_data_runtime(runtime.clone()));
    assert_eq!((first, second), (json!(["ada/a", "ada/b"]), json!(["grace/a", "grace/b"])));
    let stats = runtime.stats();
    assert_eq!((stats.reads, stats.parses), (1, 1), "{stats:?}");
}

/// A row field shadows the caller's field of the same name.
#[test]
fn a_row_field_shadows_the_callers_value() {
    let fixture = Fixture::new();
    fixture.write("labels.yaml", "kind: list\ntemplate:\n    label: \"{{ owner }}\"\nlist:\n    - a\n    - name: b\n      owner: row\n");
    let labels = "map(load_data('./labels.yaml'), row => row.label)";
    assert_eq!(fixture.value_with("owner: caller", labels, ComposeOptions::new()), json!(["caller", "row"]));
}

/// The read set names the list it rendered.
#[test]
fn the_read_set_names_the_list() {
    let fixture = Fixture::new();
    fixture.write("agents.yaml", "kind: list\nlist: [claude]\n");
    let (_, report) = fixture.compose(&document("", "load_data('./agents.yaml')")).expect("composes");
    assert_eq!(report.read_set, vec![fixture.entry("agents.yaml")]);
}

// ── Typed failures ──────────────────────────────────────────────────────────

#[test]
fn an_invalid_row_is_reported_at_its_place_in_the_list() {
    let fixture = Fixture::new();
    fixture.write("rows.yaml", "kind: list\nlist:\n    - a\n    - 3\n");
    let failure = fixture.failure("load_data('./rows.yaml')");
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.list.invalid_row", "{record:#?}");
    assert_eq!(record.data_location, Some(located(fixture.entry("rows.yaml"), "/list/1", Some(4), Some(7))));
    assert_eq!(record.notes, vec!["row 2 of the list".to_string()]);
    let source = record.source.as_ref().expect("the call site");
    assert_eq!((source.line, source.column), (Some(1), Some(1)), "{record:#?}");

    let error = list_failure(&failure);
    let snapshot = error.snapshot();
    assert_eq!(snapshot.code, "dm.list.invalid_row");
    assert_eq!(
        snapshot.detail,
        json!({
            "source": fixture.path("rows.yaml").to_string_lossy(),
            "property": "/list/1",
            "row": 2,
            "id": null,
            "key": null,
            "reason": "wrong_type"
        })
    );
}

#[test]
fn an_unmet_requirement_names_the_property_and_the_calling_document() {
    let fixture = Fixture::new();
    fixture.write("needs.yaml", "kind: list\n$schema:\n    topic: string(required)\nlist: []\n");
    let failure = fixture.failure("load_data('./needs.yaml')");
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.list.requirement", "{record:#?}");
    assert_eq!(record.data_location, Some(located(fixture.entry("needs.yaml"), "/$schema/topic", Some(3), Some(12))));

    let error = list_failure(&failure);
    assert_eq!(error.code(), ListErrorCode::Requirement);
    assert_eq!(error.document(), Some(fixture.path("doc.md").as_path()));
    assert_eq!(error.key(), Some("topic"));
    assert_eq!(error.snapshot().detail["reason"], "missing");

    let met = fixture.value_with("topic: lists", "load_data('./needs.yaml')", ComposeOptions::new());
    assert_eq!(met, json!([]), "the caller's value meets the requirement");
}

/// A malformed declaration fails even when the list has no rows.
#[test]
fn a_malformed_declaration_fails_an_empty_list() {
    let fixture = Fixture::new();
    fixture.write("empty.yaml", "kind: list\ntemplate: null\nlist: []\n");
    let failure = fixture.failure("load_data('./empty.yaml')");
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.list.invalid_declaration", "{record:#?}");
    assert_eq!(record.data_location, Some(located(fixture.entry("empty.yaml"), "/template", Some(2), Some(11))));
    assert_eq!(list_failure(&failure).snapshot().detail["reason"], "null");
}

// ── `as` and the destination schema ─────────────────────────────────────────

const RANKED: &str = "kind: list\nlist:\n    - name: a\n      rank: \"3\"\n";

/// An explicit `as` converts the rendered rows.
#[test]
fn an_explicit_as_converts_the_rendered_rows() {
    let fixture = Fixture::new();
    fixture.write("ranked.yaml", RANKED);
    let rows = fixture.value("load_data('./ranked.yaml', '{name: string, rank: number, <string>: unknown}[]')");
    assert_eq!(rows[0]["rank"], json!(3), "{rows}");
    assert_eq!(rows[0]["id"], json!("a"), "{rows}");
}

/// A mismatch keeps `dm.data.contract_mismatch` and points at the authored
/// row field that produced the value.
#[test]
fn an_as_mismatch_points_at_the_authored_row_field() {
    let fixture = Fixture::new();
    fixture.write("ranked.yaml", "kind: list\nlist:\n    - name: a\n      rank: high\n");
    let failure = fixture.failure("load_data('./ranked.yaml', '{name: string, rank: number, <string>: unknown}[]')");
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.data.contract_mismatch", "{record:#?}");
    assert_eq!(record.data_location, Some(located(fixture.entry("ranked.yaml"), "/list/0/rank", Some(4), Some(13))));
    assert_eq!(record.notes, vec!["rendered from row 1 of the list".to_string()]);
}

/// A destination schema failure on a template-produced value points at the
/// template default.
#[test]
fn a_destination_failure_points_at_the_template_default() {
    let fixture = Fixture::new();
    fixture.write("slugs.yaml", "kind: list\ntemplate:\n    slug: \"{{ kebab_case(name) }}\"\nlist: [Wezterm]\n");
    let doc = "---\n$schema:\n    apps: \"{ slug: number, <string>: unknown }[]\"\napps: \"{{ load_data('./slugs.yaml') }}\"\n---\nBody\n";
    let failure = fixture.compose(doc).expect_err("the slug is not a number");
    assert!(matches!(failure.error, MarkdownError::SchemaValidationFailed { .. }), "{}", failure.error);
    let record = only_record(&failure);
    assert!(record.code.starts_with("dm.schema."), "{record:#?}");
    assert_eq!(record.data_location, Some(located(fixture.entry("slugs.yaml"), "/template/slug", Some(3), Some(11))));
}

// ── `try` ───────────────────────────────────────────────────────────────────

/// `try` recovers a row failure and a row's state, never a declaration or
/// an unmet requirement.
#[test]
fn try_recovers_row_failures_only() {
    let fixture = Fixture::new();
    fixture.write("row.yaml", "kind: list\nlist: [a, 3]\n");
    fixture.write("state.yaml", "kind: list\n$state:\n    rank: number\nlist:\n    - name: a\n      rank: high\n");
    fixture.write("needs.yaml", "kind: list\n$schema:\n    topic: string(required)\nlist: [a]\n");
    fixture.write("declared.yaml", "kind: list\ntemplate: 3\nlist: [a]\n");
    for file in ["row", "state"] {
        assert_eq!(fixture.value(&format!("try(load_data('./{file}.yaml'), 'fallback')")), json!("fallback"), "{file}");
    }
    for (file, code) in [("needs", "dm.list.requirement"), ("declared", "dm.list.invalid_declaration")] {
        let failure = fixture.failure(&format!("try(load_data('./{file}.yaml'), 'fallback')"));
        assert_eq!(only_record(&failure).code, code, "{file}");
    }
}

// ── Remote YAML ─────────────────────────────────────────────────────────────

/// A YAML response is data whatever its `kind`: an allowed URL grants its
/// bytes, never a template run.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn remote_yaml_with_the_list_kind_is_literal_data() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/agents.yaml"))
        .respond_with(ResponseTemplate::new(200).set_body_string("kind: list\ntemplate:\n    x: \"{{ name }}\"\nlist: [claude]\n"))
        .mount(&server)
        .await;
    let url = format!("{}/agents.yaml", server.uri());
    let fixture = Fixture::new();
    let doc = fixture.write("doc.md", &document("", &format!("load_data('{url}')")));
    let composed = tokio::task::spawn_blocking(move || {
        let options = ComposeOptions::new()
            .with_source_file(&doc)
            .with_cache_access_mode(CacheAccessMode::Off)
            .with_remote_read_config(RemoteReadConfig { allowed_hosts: vec!["127.0.0.1".into()], ..Default::default() });
        let request = crate::request_support::request(options);
        Markdown::try_from(doc.as_path()).expect("document loads").compose_with_warnings(&request)
    })
    .await
    .expect("joined");
    let (composed, _) = composed.unwrap_or_else(|failure| panic!("{}", failure.error));
    assert_eq!(
        unwrap_json(composed.content()),
        json!({"kind": "list", "template": {"x": "{{ name }}"}, "list": ["claude"]})
    );
}

// ── Pure templates ──────────────────────────────────────────────────────────

/// Requires a list whose `page` default is `template` to fail with the
/// effectful call refused before its argument ran: `side.yaml`, which that
/// argument reads, and `page.md`, which the call would compose, stay unread.
fn effect_refused(template: &str) {
    let fixture = Fixture::new();
    fixture.write("side.yaml", "page.md\n");
    fixture.write("page.md", "Page.\n");
    fixture.write("pages.yaml", &format!("kind: list\ntemplate:\n    page: \"{template}\"\nlist: [a]\n"));
    let failure = fixture.failure("load_data('./pages.yaml')");
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.list.template_expression", "{template}: {record:#?}");
    assert_eq!(record.data_location.as_ref().and_then(|location| location.pointer.as_deref()), Some("/template/page"));
    let refused = expression_errors(&failure).into_iter().any(|error| {
        let cause = error.list_failure().and_then(|list| std::error::Error::source(&list.error));
        let cause = cause.and_then(|cause| cause.downcast_ref::<ExpressionError>()).map(ExpressionError::without_callbacks);
        matches!(cause, Some(ExpressionError::ContractViolation { function, .. }) if function == "as_markdown")
    });
    assert!(refused, "{template}: the effect was refused: {}", failure.error);
    assert!(failure.read_set.contains(&fixture.entry("pages.yaml")), "{:?}", failure.read_set);
    for unread in ["side.yaml", "page.md"] {
        assert!(!failure.read_set.contains(&fixture.entry(unread)), "{template}: {unread} was read: {:?}", failure.read_set);
    }
}

#[test]
fn a_template_may_not_call_an_effectful_function() {
    effect_refused("{{ as_markdown(load_data('./side.yaml')) }}");
}

#[test]
fn a_template_may_not_call_an_effectful_function_in_a_callback() {
    effect_refused("{{ map([1], n => as_markdown(load_data('./side.yaml'))) }}");
}

/// Shell approval is never asked for a list's shell template.
#[derive(Default)]
struct RecordingShell(Mutex<Vec<String>>);

impl ShellApprovalHandler for RecordingShell {
    fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        self.0.lock().expect("asked").push(request.raw_command);
        Ok(ShellApprovalDecision::AllowOnce)
    }
}

#[test]
fn a_shell_template_is_refused_without_running() {
    let fixture = Fixture::new();
    fixture.write("shell.yaml", "kind: list\ntemplate:\n    out: \"$(git --version)\"\nlist: [a]\n");
    let handler = Arc::new(RecordingShell::default());
    let options = ComposeOptions::new()
        .with_config_snapshot(crate::request_support::shell_config(&fixture.root, &[]))
        .with_shell(ShellExpansionOptions::default())
        .with_shell_working_directory(&fixture.root)
        .with_shell_approval_handler(handler.clone());
    let failure = fixture
        .compose_as("doc.md", &document("", "load_data('./shell.yaml')"), options)
        .expect_err("a shell template is refused");
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.list.template_shell", "{record:#?}");
    assert_eq!(record.data_location, Some(located(fixture.entry("shell.yaml"), "/template/out", Some(3), Some(10))));
    assert_eq!(*handler.0.lock().expect("asked"), Vec::<String>::new(), "no command was offered");
}

// ── Guarded reads and read sets ─────────────────────────────────────────────

/// A missing template read fails the list and still records the list and
/// the candidate it probed.
#[test]
fn a_failed_template_read_keeps_the_read_set() {
    let fixture = Fixture::new();
    fixture.write("reader.yaml", "kind: list\ntemplate:\n    data: \"{{ load_data('./absent.json') }}\"\nlist: [a]\n");
    let failure = fixture.failure("load_data('./reader.yaml')");
    assert_eq!(only_record(&failure).code, "dm.list.template_expression");
    assert!(failure.read_set.contains(&fixture.entry("reader.yaml")), "{:?}", failure.read_set);
    assert!(failure.read_set.contains(&fixture.entry("absent.json")), "{:?}", failure.read_set);
}

/// Leaves every slot read unanswered, keeping what it was asked.
#[derive(Default)]
struct UnansweredSlots(Mutex<Vec<SlotGrantRequest>>);

impl ShellApprovalHandler for UnansweredSlots {
    fn approve(&self, _request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        Ok(ShellApprovalDecision::Deny)
    }

    fn approve_slot_reads(&self, requests: &[SlotGrantRequest]) -> Result<Vec<SlotGrantDecision>, ShellExpansionError> {
        self.0.lock().expect("asked").extend(requests.iter().cloned());
        Ok(requests.iter().map(|_| SlotGrantDecision::Unanswered).collect())
    }
}

/// A schema slot granted the list may not read, through the list's
/// template, a file it was not granted.
#[test]
fn a_slot_list_template_cannot_read_beyond_its_grant() {
    assert_template_read_needs_approval("load_data('./secret.yaml')");
}

/// A collection callback around the ungranted read keeps the slot's approval
/// outcome instead of turning it into a template failure.
#[test]
fn a_callback_wrapped_template_read_keeps_the_slot_approval_outcome() {
    assert_template_read_needs_approval("map([name], n => load_data('./secret.yaml'))");
}

/// `try` publishes no fallback for a withheld read beneath a callback.
#[test]
fn a_recovered_callback_template_read_keeps_the_slot_approval_outcome() {
    assert_template_read_needs_approval("try(map([name], n => load_data('./secret.yaml')), '')");
}

/// Composes a document whose `$schema` slot reads a granted roster whose
/// `secret` template default evaluates `template` over the ungranted
/// `secret.yaml`.
fn assert_template_read_needs_approval(template: &str) {
    let fixture = Fixture::new();
    let home = TempDir::new().expect("temp home");
    crate::slot_support::write_user_permissions(home.path(), &["./roster.yaml"]);
    fixture.write("secret.yaml", "- hidden\n");
    fixture.write("roster.yaml", &format!("kind: list\ntemplate:\n    secret: \"{{{{ {template} }}}}\"\nlist: [a]\n"));
    let document = fixture.write(
        "slot.md",
        "---\n$schema:\n    count: \"string(min({{ length(load_data('./roster.yaml')) }}))\"\ncount: abc\n---\n\nBody.\n",
    );
    let runtime = DataRuntime::new();
    let handler = Arc::new(UnansweredSlots::default());
    let snapshot = RequestSnapshot::new(&fixture.root).with_home(Some(home.path().to_path_buf())).with_env(HashMap::new());
    let options = ComposeOptions::new()
        .with_source_file(&document)
        .with_data_runtime(runtime.clone())
        .with_shell_approval_handler(handler.clone());
    let request = ComposeRequest::prepare(options, &snapshot).expect("request");
    let failure = Markdown::try_from(document.as_path())
        .expect("document")
        .compose_with_warnings(&request)
        .expect_err("the ungranted read fails the slot");
    let codes: Vec<String> = error_diagnostics(&failure.error).into_iter().map(|record| record.code).collect();
    assert_eq!(codes, vec!["dm.schema.slot_approval_required".to_string()], "{}", failure.error);
    let asked: Vec<ReadLocation> = handler.0.lock().expect("asked").iter().map(|request| request.location.clone()).collect();
    assert_eq!(asked, vec![ReadLocation::Local(fixture.path("secret.yaml"))], "only the ungranted read was asked");
    let read_set = runtime.read_set();
    assert!(read_set.contains(&fixture.entry("roster.yaml")), "{read_set:?}");
    assert!(!read_set.contains(&fixture.entry("secret.yaml")), "the ungranted file was read: {read_set:?}");
}

/// In a dry run, a template read of a file the initializer creates defers
/// the whole call; `try` does not turn the deferral into its fallback.
#[test]
fn a_deferred_template_read_is_not_a_fallback() {
    assert_template_read_defers("load_data('gen/data.json')");
}

/// A collection callback around the deferred read keeps the deferral.
#[test]
fn a_callback_wrapped_deferred_template_read_is_not_a_fallback() {
    assert_template_read_defers("map([name], n => load_data('gen/data.json'))");
}

fn assert_template_read_defers(template: &str) {
    let fixture = Fixture::new();
    fixture.write("reader.yaml", &format!("kind: list\ntemplate:\n    data: \"{{{{ {template} }}}}\"\nlist: [a]\n"));
    let call = "{{ try(length(load_data('./reader.yaml')), 'fallback') }}";
    let text = format!("Rows {call}.\n");
    let path = fixture.write("doc.md", &text);
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&fixture.root, ""))
        .with_source_file(path.clone())
        .with_dry_run();
    let session = options.passive_session().cloned().expect("a dry run's session");
    let created = DeferralReason::CreatedAtLaunch { path: "gen/data.json".to_string() };
    session.defer_created(&fixture.path("gen/data.json"), created.clone());
    let composed = Markdown::try_from(path.as_path())
        .expect("document")
        .compose_with(&crate::request_support::request(options))
        .map(|(composed, _)| composed.content().to_string())
        .unwrap_or_else(|error| panic!("the dry run defers: {error}"));
    assert_eq!(composed.trim_end(), text.trim_end(), "the call stays as written");
    let outer = session.deferrals().into_iter().find(|deferral| deferral.authored == call);
    let outer = outer.unwrap_or_else(|| panic!("the call deferred: {:?}", session.deferrals()));
    assert_eq!((outer.construct, outer.reason), (DeferredConstruct::Interpolation, created));
}

// ── Recursion and budget ────────────────────────────────────────────────────

/// Writes `l1.yaml` … `l<count>.yaml`, each one's template loading the next.
fn chain(fixture: &Fixture, count: usize) {
    for index in 1..=count {
        let text = if index == count {
            "kind: list\nlist: [leaf]\n".to_string()
        } else {
            format!("kind: list\ntemplate:\n    next: \"{{{{ length(load_data('./l{}.yaml')) }}}}\"\nlist: [l{index}]\n", index + 1)
        };
        fixture.write(&format!("l{index}.yaml"), &text);
    }
}

#[test]
fn a_two_file_cycle_names_its_trail_and_template_field() {
    let fixture = Fixture::new();
    fixture.write("a.yaml", "kind: list\ntemplate:\n    next: \"{{ load_data('./b.yaml') }}\"\nlist: [x]\n");
    fixture.write("b.yaml", "kind: list\ntemplate:\n    back: \"{{ load_data('./a.yaml') }}\"\nlist: [y]\n");
    let failure = fixture.failure("try(load_data('./a.yaml'), 'fallback')");
    let error = list_failure(&failure);
    assert_eq!(error.code(), ListErrorCode::Cycle);
    assert_eq!(error.source_file(), Some(fixture.path("b.yaml").as_path()));
    assert_eq!((error.property(), error.key()), ("/template/back", Some("back")));
    assert_eq!(error.trail(), [fixture.path("a.yaml"), fixture.path("b.yaml"), fixture.path("a.yaml")]);
    let record = only_record(&failure);
    assert_eq!(record.code, "dm.list.cycle");
    assert_eq!(record.data_location.as_ref().map(|location| location.file.clone()), Some(fixture.entry("b.yaml")));
}

#[test]
fn eight_nested_lists_render() {
    let fixture = Fixture::new();
    chain(&fixture, MAX_ACTIVE_LISTS);
    let rows = fixture.value("load_data('./l1.yaml')");
    assert_eq!(rows[0]["next"], json!(1), "{rows}");
}

#[test]
fn a_ninth_nested_list_exceeds_the_depth_limit() {
    let fixture = Fixture::new();
    chain(&fixture, MAX_ACTIVE_LISTS + 1);
    let failure = fixture.failure("load_data('./l1.yaml')");
    let error = list_failure(&failure);
    assert_eq!(error.code(), ListErrorCode::Depth);
    assert_eq!(error.limit(), Some(8));
    assert_eq!(error.source_file(), Some(fixture.path("l8.yaml").as_path()));
    assert_eq!(error.property(), "/template/next");
    let trail: Vec<PathBuf> = (1..=9).map(|index| fixture.path(&format!("l{index}.yaml"))).collect();
    assert_eq!(error.trail(), trail.as_slice());
    assert_eq!(only_record(&failure).code, "dm.list.depth");
    assert_eq!(error.snapshot().detail["limit"], json!(8));
}

/// Nested renders and their rows share the caller's iteration budget: an
/// outer list (one visit, one per row) whose two rows each render a
/// two-row inner list (three visits each) spends nine.
#[test]
fn nested_lists_share_the_iteration_budget() {
    let fixture = Fixture::new();
    fixture.write("outer.yaml", "kind: list\ntemplate:\n    inner: \"{{ length(load_data('./inner.yaml')) }}\"\nlist: [x, y]\n");
    fixture.write("inner.yaml", "kind: list\nlist: [p, q]\n");
    let visits = |limit: u64| ComposeOptions::new().with_max_iteration_visits(std::num::NonZeroU64::new(limit).expect("nonzero"));
    let rows = fixture.value_with("", "load_data('./outer.yaml')", visits(9));
    assert_eq!((rows[0]["inner"].clone(), rows[1]["inner"].clone()), (json!(2), json!(2)));

    let failure = match fixture.compose_as("doc.md", &document("", "load_data('./outer.yaml')"), visits(8)) {
        Ok((composed, _)) => panic!("composed within eight visits: {}", composed.content()),
        Err(failure) => failure,
    };
    assert!(
        expression_errors(&failure).iter().any(|error| matches!(error, ExpressionError::IterationLimit(_))),
        "{}",
        failure.error
    );
}
