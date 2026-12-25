//! Authored lists through the public `darkmatter::markdown::lists` surface:
//! a declaration's structural checks, preparation for one caller, and the
//! rendered rows (ordered template defaults, generated fields, `$state` on a
//! working copy, caller values and their shadowing, source provenance,
//! recovery) compared as whole arrays, plus the typed `dm.list.*` failures
//! each authoring mistake reports.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use darkmatter::markdown::compose::expression::{
    EvaluationLookup, ExpressionError, FmPath, ResolutionContext, fm_namespace_path,
};
use darkmatter::markdown::lists::{
    ListAuthority, ListCaller, ListDeclaration, ListError, ListErrorCode, ListFailure, ListKind, ListParts, ListReason,
    ListSource, MAX_ACTIVE_LISTS, OriginKind, PreparedList, RenderOptions, RenderedList, RowKeyPolicy,
    structural_findings,
};
use serde_json::{Map, Value, json};

/// A context anchored at `dir` from an explicit snapshot, never the process
/// directory or environment.
fn context(dir: &Path) -> ResolutionContext {
    ResolutionContext::new(biscuit_file::FileResolutionContext::from_snapshot(dir, None, HashMap::new()))
}

fn root(yaml: &str) -> Map<String, Value> {
    match serde_yaml_ng::from_str::<Value>(yaml).expect("fixture YAML parses") {
        Value::Object(map) => map,
        other => panic!("fixture is not a mapping: {other:?}"),
    }
}

#[allow(clippy::result_large_err)]
fn declare(path: &Path, yaml: &str) -> Result<ListDeclaration, ListError> {
    ListDeclaration::from_document(&root(yaml), path, &ListKind::Builtin)
}

fn prepare_and_render(declaration: ListDeclaration, caller: &ListCaller<'_>) -> Result<RenderedList, ListFailure> {
    PreparedList::prepare(declaration, caller)?.render(caller, &RenderOptions::default())
}

/// Renders the list `yaml` declares at `dir/list.yaml` for a standalone
/// caller.
fn render(dir: &Path, yaml: &str) -> Result<RenderedList, ListFailure> {
    let ctx = context(dir);
    let declaration = declare(&dir.join("list.yaml"), yaml).map_err(ListFailure::from)?;
    prepare_and_render(declaration, &ListCaller::standalone(&ctx))
}

fn rows(dir: &Path, yaml: &str) -> Value {
    render(dir, yaml).unwrap_or_else(|failure| panic!("the list renders: {failure:?}")).to_value()
}

fn list_error(failure: ListFailure) -> ListError {
    match failure {
        ListFailure::List(error) => *error,
        ListFailure::Expression(error) => panic!("expected a list failure, got the expression outcome {error:?}"),
    }
}

fn render_error(dir: &Path, yaml: &str) -> ListError {
    list_error(render(dir, yaml).expect_err("the list fails"))
}

/// The typed expression failure beneath a list error.
fn expression_cause(error: &ListError) -> &ExpressionError {
    std::error::Error::source(error)
        .and_then(|cause| cause.downcast_ref::<ExpressionError>())
        .unwrap_or_else(|| panic!("no expression cause beneath {error:?}"))
}

fn generated(id: &str, index: usize, count: usize) -> Value {
    json!({ "id": id, "index": index, "count": count, "is_first": index == 1, "is_last": index == count })
}

/// `row` with the generated fields appended.
fn with_generated(row: Value, id: &str, index: usize, count: usize) -> Value {
    let (Value::Object(mut row), Value::Object(fields)) = (row, generated(id, index, count)) else { unreachable!() };
    row.extend(fields);
    Value::Object(row)
}

/// A caller document: answers `fm`, `fm.<path>`, and bare `<path>` reads
/// against one frontmatter object.
struct Document(Value);

impl Document {
    fn walk(&self, path: &str) -> Option<Value> {
        path.split('.').try_fold(&self.0, |current, segment| current.get(segment)).cloned()
    }
}

impl EvaluationLookup for Document {
    fn get(&self, path: &str) -> Option<Value> {
        match fm_namespace_path(path) {
            Some(FmPath::Whole) => Some(self.0.clone()),
            Some(FmPath::Member(rest)) => self.walk(rest),
            None => self.walk(path),
        }
    }
}

// --- rendering ---------------------------------------------------------------

#[test]
fn the_roster_fills_defaults_in_template_order() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = r#"
kind: list
$state:
    name: string(required) -> name of the app
    url: url -> primary URL for the app
    os: enum(linux, macos, windows)[](required)
template:
    slug: "{{ kebab_case(name) }}"
    file: "{{ slug }}.md"
list:
    - name: Wezterm
      url: https://wezterm.org/
      os: [linux, macos, windows]
    - name: Ghostty
      os: [linux, macos]
    - name: Alacritty Terminal
      slug: alacritty
      os: [linux]
"#;
    assert_eq!(
        rows(dir.path(), yaml),
        json!([
            { "name": "Wezterm", "url": "https://wezterm.org/", "os": ["linux", "macos", "windows"],
              "slug": "wezterm", "file": "wezterm.md",
              "id": "wezterm", "index": 1, "count": 3, "is_first": true, "is_last": false },
            { "name": "Ghostty", "os": ["linux", "macos"],
              "slug": "ghostty", "file": "ghostty.md",
              "id": "ghostty", "index": 2, "count": 3, "is_first": false, "is_last": false },
            { "name": "Alacritty Terminal", "slug": "alacritty", "os": ["linux"],
              "file": "alacritty.md",
              "id": "alacritty-terminal", "index": 3, "count": 3, "is_first": false, "is_last": true },
        ])
    );
}

#[test]
fn a_default_naming_a_later_default_reads_it_unset_not_the_callers_value() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let caller_values = Document(json!({ "slug": "from-the-caller" }));
    let caller = ListCaller::new(&caller_values, &ctx);
    let declaration = declare(
        &dir.path().join("list.yaml"),
        r#"
kind: list
template:
    file: "{{ slug }}.md"
    whole: "{{ slug }}"
    slug: "{{ kebab_case(name) }}"
list: [Alpha Beta]
"#,
    )
    .unwrap();
    assert_eq!(
        prepare_and_render(declaration, &caller).unwrap().to_value(),
        json!([with_generated(
            json!({ "name": "Alpha Beta", "file": ".md", "whole": null, "slug": "alpha-beta" }),
            "alpha-beta",
            1,
            1
        )])
    );
}

#[test]
fn ids_take_the_first_free_suffix_and_fall_back_for_punctuation() {
    let dir = tempfile::tempdir().unwrap();
    let names = rows(dir.path(), "kind: list\nlist: [a, a-2, a, '!!!', '?', 'Ünïcode Näme', '日本 語', 'ΣΊΣΥΦΟΣ']\n");
    let ids: Vec<&str> = names.as_array().unwrap().iter().map(|row| row["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["a", "a-2", "a-3", "state", "state-2", "ünïcode-näme", "日本-語", "σίσυφοσ"]);
}

#[test]
fn generated_fields_are_typed_and_appended_after_authored_keys() {
    let dir = tempfile::tempdir().unwrap();
    let rendered = rows(dir.path(), "kind: list\nlist:\n  - one\n  - { name: two, note: kept }\n");
    assert_eq!(
        rendered,
        json!([
            { "name": "one", "id": "one", "index": 1, "count": 2, "is_first": true, "is_last": false },
            { "name": "two", "note": "kept", "id": "two", "index": 2, "count": 2, "is_first": false, "is_last": true },
        ])
    );
    let keys: Vec<&String> = rendered[1].as_object().unwrap().keys().collect();
    assert_eq!(keys, ["name", "note", "id", "index", "count", "is_first", "is_last"]);
}

#[test]
fn an_authored_field_overrides_its_default_and_explicit_null_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = r#"
kind: list
template:
    slug: "{{ kebab_case(name) }}"
    file: "{{ slug }}.md"
    tier: free
list:
    - { name: Kept Null, slug: null }
    - { name: Own Slug, slug: mine, tier: paid }
"#;
    assert_eq!(
        rows(dir.path(), yaml),
        json!([
            with_generated(json!({ "name": "Kept Null", "slug": null, "file": ".md", "tier": "free" }), "kept-null", 1, 2),
            with_generated(json!({ "name": "Own Slug", "slug": "mine", "tier": "paid", "file": "mine.md" }), "own-slug", 2, 2),
        ])
    );
}

#[test]
fn whole_expressions_keep_native_types_and_literals_are_copied_verbatim() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = r#"
kind: list
template:
    rank_copy: "{{ rank }}"
    os_copy: "{{ os }}"
    label: "rank={{ rank }}"
    number: 5
    flag: true
    nested: ["{{ rank }}", "$(echo hi)"]
    mapping: { inner: "{{ rank }}" }
list:
    - { name: a, rank: 3, os: [linux, macos] }
"#;
    assert_eq!(
        rows(dir.path(), yaml),
        json!([with_generated(
            json!({
                "name": "a", "rank": 3, "os": ["linux", "macos"],
                "rank_copy": 3, "os_copy": ["linux", "macos"], "label": "rank=3",
                "number": 5, "flag": true,
                "nested": ["{{ rank }}", "$(echo hi)"], "mapping": { "inner": "{{ rank }}" },
            }),
            "a",
            1,
            1
        )])
    );
}

#[test]
fn shell_looking_text_inside_a_longer_string_stays_text() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = "kind: list\ntemplate:\n    note: 'a $(echo hi)'\nlist: [a]\n";
    assert_eq!(rows(dir.path(), yaml), json!([with_generated(json!({ "name": "a", "note": "a $(echo hi)" }), "a", 1, 1)]));
}

#[test]
fn state_judges_a_working_copy_and_never_writes_back() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = r#"
kind: list
$state:
    rank: number
    tier: string(default(gold))
list:
    - { name: a, rank: "3" }
"#;
    assert_eq!(rows(dir.path(), yaml), json!([with_generated(json!({ "name": "a", "rank": "3" }), "a", 1, 1)]));

    let error = render_error(dir.path(), "kind: list\n$state:\n    rank: number\nlist:\n  - { name: a, rank: three }\n");
    assert_eq!(error.code(), ListErrorCode::State);
    assert_eq!(error.property(), "/list/0/rank");
    assert_eq!(error.row(), Some(1));
    assert_eq!(error.id(), Some("a"));
    assert_eq!(error.key(), Some("rank"));
    assert_eq!(error.source_file(), Some(dir.path().join("list.yaml").as_path()));
}

#[test]
fn an_open_state_admits_extra_keys_and_a_closed_one_refuses_them() {
    let dir = tempfile::tempdir().unwrap();
    let open = "kind: list\n$state:\n    name: string\nlist:\n  - { name: a, extra: 1 }\n";
    assert_eq!(rows(dir.path(), open), json!([with_generated(json!({ "name": "a", "extra": 1 }), "a", 1, 1)]));

    // A closed `$state` judges the generated fields too, so it declares them.
    let closed = |row: &str| {
        format!(
            "kind: list\n$state:\n    $constraints: {{ closed: true }}\n    name: string\n    id: string\n    index: number\n    count: number\n    is_first: boolean\n    is_last: boolean\nlist:\n  - {row}\n"
        )
    };
    assert_eq!(rows(dir.path(), &closed("{ name: a }")), json!([with_generated(json!({ "name": "a" }), "a", 1, 1)]));
    let error = render_error(dir.path(), &closed("{ name: a, extra: 1 }"));
    assert_eq!(error.code(), ListErrorCode::State);
    assert_eq!(error.row(), Some(1));
}

#[test]
fn an_empty_template_and_state_render_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(rows(dir.path(), "kind: list\ntemplate: {}\n$state: {}\nlist: []\n"), json!([]));
}

#[test]
fn a_template_may_supply_a_missing_name() {
    let dir = tempfile::tempdir().unwrap();
    let yaml = "kind: list\ntemplate:\n    name: \"{{ title }} task\"\nlist:\n  - { title: Build }\n";
    assert_eq!(rows(dir.path(), yaml), json!([with_generated(json!({ "title": "Build", "name": "Build task" }), "build-task", 1, 1)]));

    let error = render_error(dir.path(), "kind: list\ntemplate:\n    name: '{{ title }}'\nlist:\n  - { other: 1 }\n");
    assert_eq!(error.code(), ListErrorCode::InvalidName);
    assert_eq!(error.property(), "/template/name");
    assert_eq!(error.row(), Some(1));
}

// --- caller values -------------------------------------------------------------

#[test]
fn a_row_field_shadows_the_callers_field_whole() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let original = json!({ "config": { "theme": "dark" }, "team": "core" });
    let caller_values = Document(original.clone());
    let caller = ListCaller::new(&caller_values, &ctx);
    let yaml = r#"
kind: list
template:
    theme: "{{ config.theme }}"
    fm_theme: "{{ fm.config.theme }}"
    label: "theme={{ config.theme }}"
    whole_config: "{{ fm.config }}"
    team_copy: "{{ team }}"
    fm_team: "{{ fm.team }}"
list:
    - { name: shadowed, config: { color: blue } }
    - inherits
"#;
    let declaration = declare(&dir.path().join("list.yaml"), yaml).unwrap();
    assert_eq!(
        prepare_and_render(declaration, &caller).unwrap().to_value(),
        json!([
            with_generated(
                json!({
                    "name": "shadowed", "config": { "color": "blue" },
                    "theme": null, "fm_theme": null, "label": "theme=",
                    "whole_config": { "color": "blue" }, "team_copy": "core", "fm_team": "core",
                }),
                "shadowed",
                1,
                2
            ),
            with_generated(
                json!({
                    "name": "inherits",
                    "theme": "dark", "fm_theme": "dark", "label": "theme=dark",
                    "whole_config": { "theme": "dark" }, "team_copy": "core", "fm_team": "core",
                }),
                "inherits",
                2,
                2
            ),
        ])
    );
    assert_eq!(caller_values.0, original, "a successful render leaves the caller's values alone");

    let failing = declare(&dir.path().join("list.yaml"), "kind: list\n$state:\n    rank: number\nlist:\n  - { name: a, rank: x, team: other }\n")
        .unwrap();
    assert!(prepare_and_render(failing, &caller).is_err());
    assert_eq!(caller_values.0, original, "a failed render leaves the caller's values alone");
}

#[test]
fn a_bare_fm_read_sees_the_row_over_the_callers_values() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let caller_values = Document(json!({ "config": { "theme": "dark" }, "team": "core" }));
    let caller = ListCaller::new(&caller_values, &ctx);
    let declaration = declare(
        &dir.path().join("list.yaml"),
        "kind: list\ntemplate:\n    snapshot: '{{ fm }}'\nlist:\n  - { name: a, config: { color: blue } }\n",
    )
    .unwrap();
    let rendered = prepare_and_render(declaration, &caller).unwrap().to_value();
    assert_eq!(rendered[0]["snapshot"], json!({ "config": { "color": "blue" }, "team": "core", "name": "a" }));
}

#[test]
fn requirements_are_checked_before_any_row_even_on_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let yaml = "kind: list\n$schema:\n    research_prompt: string(required)\nlist: []\n";
    let path = dir.path().join("list.yaml");

    let caller = ListCaller::standalone(&ctx).with_document(dir.path().join("caller.md"));
    let error = list_error(prepare_and_render(declare(&path, yaml).unwrap(), &caller).unwrap_err());
    assert_eq!(error.code(), ListErrorCode::Requirement);
    assert_eq!(error.key(), Some("research_prompt"));
    assert_eq!(error.reason(), Some(ListReason::Missing));
    assert_eq!(error.property(), "/$schema/research_prompt");
    assert_eq!(error.document(), Some(dir.path().join("caller.md").as_path()));
    assert_eq!(error.source_file(), Some(path.as_path()));

    let supplied = Document(json!({ "research_prompt": "Compare them." }));
    let caller = ListCaller::new(&supplied, &ctx);
    assert_eq!(prepare_and_render(declare(&path, yaml).unwrap(), &caller).unwrap().to_value(), json!([]));

    let isolated = ListCaller::new(&supplied, &ctx).with_isolated(Arc::new(BTreeSet::from(["research_prompt".to_string()])));
    let error = list_error(prepare_and_render(declare(&path, yaml).unwrap(), &isolated).unwrap_err());
    assert_eq!((error.code(), error.key(), error.reason()), (ListErrorCode::Requirement, Some("research_prompt"), Some(ListReason::Missing)));
}

#[test]
fn an_isolated_caller_key_reads_unset_in_a_template() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let supplied = Document(json!({ "secret": "s3cret", "open": "visible" }));
    let caller = ListCaller::new(&supplied, &ctx).with_isolated(Arc::new(BTreeSet::from(["secret".to_string()])));
    let declaration = declare(
        &dir.path().join("list.yaml"),
        "kind: list\ntemplate:\n    secret_copy: '{{ secret }}'\n    fm_secret: '{{ fm.secret }}'\n    open_copy: '{{ open }}'\nlist: [a]\n",
    )
    .unwrap();
    assert_eq!(
        prepare_and_render(declaration, &caller).unwrap().to_value(),
        json!([with_generated(json!({ "name": "a", "secret_copy": null, "fm_secret": null, "open_copy": "visible" }), "a", 1, 1)])
    );
}

// --- provenance ---------------------------------------------------------------

#[test]
fn origins_name_the_authored_value_behind_each_field() {
    let dir = tempfile::tempdir().unwrap();
    let rendered = render(
        dir.path(),
        "kind: list\ntemplate:\n    slug: '{{ kebab_case(name) }}'\nlist:\n  - plain\n  - { name: b, meta: { x: 1 } }\n",
    )
    .unwrap();
    let origin = |row: usize, key: &str| {
        let origin = rendered.rows()[row].origin(key).unwrap_or_else(|| panic!("no origin for {key}"));
        (origin.kind, origin.pointer.as_str())
    };
    assert_eq!(origin(0, "name"), (OriginKind::Authored, "/list/0"));
    assert_eq!(origin(1, "name"), (OriginKind::Authored, "/list/1/name"));
    assert_eq!(origin(1, "slug"), (OriginKind::Template, "/template/slug"));
    assert_eq!(origin(1, "id"), (OriginKind::Generated, "/list/1"));
    assert_eq!(origin(0, "is_last"), (OriginKind::Generated, "/list/0"));
    assert_eq!(rendered.rows()[1].ordinal(), 1);

    let pointer = |row: usize, path: &[&str]| rendered.origin_pointer(row, &path.iter().map(ToString::to_string).collect::<Vec<_>>());
    assert_eq!(pointer(1, &["meta", "x"]).as_deref(), Some("/list/1/meta/x"));
    assert_eq!(pointer(0, &["name"]).as_deref(), Some("/list/0"));
    assert_eq!(pointer(1, &["slug", "deeper"]).as_deref(), Some("/template/slug"));
    assert_eq!(pointer(1, &["index"]).as_deref(), Some("/list/1"));
    assert_eq!(pointer(1, &[]).as_deref(), Some("/list/1"));
    assert_eq!(pointer(1, &["absent"]), None);
    assert_eq!(pointer(2, &[]), None);
}

#[test]
fn an_inline_list_and_the_same_list_in_another_file_render_the_same_rows() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let caller = ListCaller::standalone(&ctx);
    let declared = root(
        "kind: list\ntemplate:\n    file: '{{ kebab_case(name) }}.md'\n$state:\n    name: string(required)\nlist: [Alpha, { name: Beta, x: 1 }, Alpha]\n",
    );
    let inline = ListDeclaration::from_parts(ListParts {
        source: ListSource::new(dir.path().join("sequence.yaml"), "/sequence/1", "list"),
        policy: Arc::new(RowKeyPolicy::builtin()),
        rows: declared.get("list").cloned(),
        template: declared.get("template").cloned(),
        state: declared.get("$state").cloned(),
        requirements: None,
    })
    .unwrap();
    let moved = ListDeclaration::from_document(&declared, &dir.path().join("lists/nested/list.yaml"), &ListKind::Builtin).unwrap();

    let inline = prepare_and_render(inline, &caller).unwrap();
    let moved = prepare_and_render(moved, &caller).unwrap();
    assert_eq!(inline.to_value(), moved.to_value());
    assert_eq!(inline.to_value()[2]["id"], json!("alpha-2"));
    assert_eq!(inline.rows()[1].origin("x").unwrap().pointer, "/sequence/1/list/1/x");
    assert_eq!(moved.rows()[1].origin("x").unwrap().pointer, "/list/1/x");
}

// --- structure ----------------------------------------------------------------

/// The `(code, property, reason)` of `error`.
fn shape(error: &ListError) -> (ListErrorCode, &str, Option<ListReason>) {
    (error.code(), error.property(), error.reason())
}

#[test]
fn a_malformed_declaration_fails_on_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("list.yaml");
    let cases = [
        ("template: 3", ListErrorCode::InvalidDeclaration, "/template", ListReason::WrongType),
        ("template: null", ListErrorCode::InvalidDeclaration, "/template", ListReason::Null),
        ("$state: ''", ListErrorCode::InvalidDeclaration, "/$state", ListReason::Blank),
        ("$state: '   '", ListErrorCode::InvalidDeclaration, "/$state", ListReason::Blank),
        ("$state: []", ListErrorCode::InvalidDeclaration, "/$state", ListReason::Missing),
        ("$state: null", ListErrorCode::InvalidDeclaration, "/$state", ListReason::Null),
        ("$state: 3", ListErrorCode::InvalidDeclaration, "/$state", ListReason::WrongType),
        ("$state: [{}, 3]", ListErrorCode::InvalidDeclaration, "/$state/1", ListReason::WrongType),
        ("$state: [{}, '']", ListErrorCode::InvalidDeclaration, "/$state/1", ListReason::Blank),
        ("$schema: [{}]", ListErrorCode::InvalidDeclaration, "/$schema", ListReason::WrongType),
        ("template: { id: x }", ListErrorCode::ReservedField, "/template/id", ListReason::Generated),
        ("template: { is_last: null }", ListErrorCode::ReservedField, "/template/is_last", ListReason::Generated),
        ("loop: 3", ListErrorCode::InvalidRoot, "/loop", ListReason::UnknownKey),
    ];
    for (declaration, code, property, reason) in cases {
        let yaml = format!("kind: list\n{declaration}\nlist: []\n");
        let error = declare(&path, &yaml).expect_err(declaration);
        assert_eq!(shape(&error), (code, property, Some(reason)), "{declaration}");
        assert_eq!(error.row(), None, "{declaration}");
        assert_eq!(error.source_file(), Some(path.as_path()), "{declaration}");
        assert!(!error.is_recoverable(), "{declaration}");
        let findings = structural_findings(&root(&yaml), &path, &ListKind::Builtin);
        assert_eq!(findings, vec![error], "{declaration}");
    }
}

#[test]
fn a_missing_null_or_wrong_rows_property_is_an_invalid_root() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("list.yaml");
    for (yaml, reason) in [
        ("kind: list\n", ListReason::Missing),
        ("kind: list\nlist: null\n", ListReason::Null),
        ("kind: list\nlist: 3\n", ListReason::WrongType),
        ("kind: list\nlist: { name: a }\n", ListReason::WrongType),
    ] {
        let error = declare(&path, yaml).expect_err(yaml);
        assert_eq!(shape(&error), (ListErrorCode::InvalidRoot, "/list", Some(reason)), "{yaml}");
        assert_eq!(error.key(), Some("list"), "{yaml}");
    }
}

#[test]
fn a_bad_row_fails_at_render_with_its_row_and_pointer() {
    let dir = tempfile::tempdir().unwrap();
    let cases = [
        ("- null", ListErrorCode::InvalidRow, "/list/0", ListReason::Null),
        ("- 3", ListErrorCode::InvalidRow, "/list/0", ListReason::WrongType),
        ("- [a]", ListErrorCode::InvalidRow, "/list/0", ListReason::WrongType),
        ("- '  '", ListErrorCode::InvalidName, "/list/0", ListReason::Blank),
        ("- { title: x }", ListErrorCode::InvalidName, "/list/0/name", ListReason::Missing),
        ("- { name: 3 }", ListErrorCode::InvalidName, "/list/0/name", ListReason::WrongType),
        ("- { name: null }", ListErrorCode::InvalidName, "/list/0/name", ListReason::Null),
        ("- { name: '  ' }", ListErrorCode::InvalidName, "/list/0/name", ListReason::Blank),
        ("- { name: a, index: 4 }", ListErrorCode::ReservedField, "/list/0/index", ListReason::Generated),
        ("- { name: a, id: null }", ListErrorCode::ReservedField, "/list/0/id", ListReason::Generated),
    ];
    for (row, code, property, reason) in cases {
        let yaml = format!("kind: list\nlist:\n  {row}\n");
        // The declaration is fine; the row is judged when it is rendered.
        assert!(declare(&dir.path().join("list.yaml"), &yaml).is_ok(), "{row}");
        let error = render_error(dir.path(), &yaml);
        assert_eq!(shape(&error), (code, property, Some(reason)), "{row}");
        assert_eq!(error.row(), Some(1), "{row}");
        assert!(error.is_recoverable(), "{row}");
    }
}

#[test]
fn structural_findings_collects_every_failure_in_source_order() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("list.yaml");
    let yaml = r#"
kind: list
bogus: 1
template: { id: x, cmd: "$(date)" }
$state: ""
list:
    - null
    - { name: 3 }
    - fine
    - { title: no name }
"#;
    let findings = structural_findings(&root(yaml), &path, &ListKind::Builtin);
    let shapes: Vec<_> = findings.iter().map(|finding| (finding.code(), finding.property(), finding.row())).collect();
    assert_eq!(
        shapes,
        [
            (ListErrorCode::InvalidRoot, "/bogus", None),
            (ListErrorCode::ReservedField, "/template/id", None),
            (ListErrorCode::TemplateShell, "/template/cmd", None),
            (ListErrorCode::InvalidDeclaration, "/$state", None),
            (ListErrorCode::InvalidRow, "/list/0", Some(1)),
            (ListErrorCode::InvalidName, "/list/1/name", Some(2)),
            (ListErrorCode::InvalidName, "/list/3/name", Some(4)),
        ]
    );
    // The live path stops at the first.
    assert_eq!(declare(&path, yaml).unwrap_err(), findings[0]);

    // A template default for `name` silences the missing-name finding.
    let named = structural_findings(&root("kind: list\ntemplate: { name: x }\nlist: [{ title: t }]\n"), &path, &ListKind::Builtin);
    assert_eq!(named, Vec::<ListError>::new());
}

#[test]
fn a_registered_kind_reads_its_own_rows_property_and_ignores_schema_as_requirements() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let policy = RowKeyPolicy::from_rendering(&simplified_schema::member_envelope::ListRendering {
        rows_property: "sequence".to_string(),
        execution_keys: vec!["prompt".to_string()],
        reserved_keys: vec!["sequence_id".to_string()],
        execution_only_keys: vec![],
        reserved_template_keys: vec!["fail_fast".to_string()],
    });
    let kind = ListKind::Registered(Arc::new(policy));
    let path = dir.path().join("seq.yaml");
    let declared = root("kind: sequence\n$schema:\n    required_input: string(required)\nsequence: [a]\nother: kept\n");
    let declaration = ListDeclaration::from_document(&declared, &path, &kind).unwrap();
    assert!(declaration.requirements().is_none());
    let rendered = prepare_and_render(declaration, &ListCaller::standalone(&ctx)).unwrap();
    assert_eq!(rendered.to_value(), json!([with_generated(json!({ "name": "a" }), "a", 1, 1)]));
    assert_eq!(rendered.rows()[0].origin("name").unwrap().pointer, "/sequence/0");

    let reserved = root("sequence:\n  - { name: a, sequence_id: x }\n");
    let error = list_error(
        prepare_and_render(ListDeclaration::from_document(&reserved, &path, &kind).unwrap(), &ListCaller::standalone(&ctx))
            .unwrap_err(),
    );
    assert_eq!(shape(&error), (ListErrorCode::ReservedField, "/sequence/0/sequence_id", Some(ListReason::Reserved)));
    let template = root("template: { fail_fast: true }\nsequence: []\n");
    let error = ListDeclaration::from_document(&template, &path, &kind).unwrap_err();
    assert_eq!(shape(&error), (ListErrorCode::ReservedField, "/template/fail_fast", Some(ListReason::Reserved)));
}

// --- shell and effects ---------------------------------------------------------

#[test]
fn shell_expansion_in_a_template_default_is_refused_even_on_an_empty_list() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("list.yaml");
    for default in ["'$(echo hi)'", "'  $(x)'"] {
        let error = declare(&path, &format!("kind: list\ntemplate:\n    cmd: {default}\nlist: []\n")).expect_err(default);
        assert_eq!(shape(&error), (ListErrorCode::TemplateShell, "/template/cmd", Some(ListReason::Invalid)), "{default}");
        assert_eq!(error.key(), Some("cmd"));
    }
}

#[test]
fn an_effectful_function_in_a_template_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    for call in ["has_alias('ll')", "can_execute('ls')", "ping('localhost')"] {
        let yaml = format!("kind: list\ntemplate:\n    probe: \"{{{{ {call} }}}}\"\nlist: [a]\n");
        let error = render_error(dir.path(), &yaml);
        assert_eq!(error.code(), ListErrorCode::TemplateExpression, "{call}");
        assert_eq!(error.property(), "/template/probe", "{call}");
        assert_eq!((error.row(), error.key()), (Some(1), Some("probe")), "{call}");
        assert!(!error.is_recoverable(), "{call}");
        match expression_cause(&error) {
            ExpressionError::ContractViolation { message, .. } => {
                assert!(message.contains("a list template may not call a function with an effect"), "{call}: {message}");
            }
            other => panic!("{call}: {other:?}"),
        }
    }
}

// --- recovery -----------------------------------------------------------------

#[test]
fn a_recovering_render_sets_aside_bad_rows_and_numbers_the_rest() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let caller = ListCaller::standalone(&ctx);
    let declaration = declare(
        &dir.path().join("list.yaml"),
        "kind: list\n$state:\n    rank: number\nlist:\n  - a\n  - null\n  - b\n  - { name: c, rank: x }\n  - d\n",
    )
    .unwrap();
    let prepared = PreparedList::prepare(declaration, &caller).unwrap();
    let recovered = prepared.render_recovering(&caller, &RenderOptions::default()).unwrap();
    // `c` is numbered among the structurally valid rows before its state is judged.
    assert_eq!(
        recovered.list.to_value(),
        json!([
            with_generated(json!({ "name": "a" }), "a", 1, 4),
            with_generated(json!({ "name": "b" }), "b", 2, 4),
            with_generated(json!({ "name": "d" }), "d", 4, 4),
        ])
    );
    let ordinals: Vec<usize> = recovered.list.rows().iter().map(|row| row.ordinal()).collect();
    assert_eq!(ordinals, [0, 2, 4]);
    let failures: Vec<_> = recovered.failures.iter().map(|failure| (failure.code(), failure.row(), failure.id())).collect();
    assert_eq!(failures, [(ListErrorCode::InvalidRow, Some(2), None), (ListErrorCode::State, Some(4), Some("c"))]);

    let strict = prepared.render(&caller, &RenderOptions::default()).unwrap_err();
    assert_eq!(list_error(strict).code(), ListErrorCode::InvalidRow);
}

#[test]
fn a_template_failure_fails_a_recovering_render_whole() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let caller = ListCaller::standalone(&ctx);
    let declaration = declare(
        &dir.path().join("list.yaml"),
        "kind: list\ntemplate:\n    broken: '{{ no_such_function(name) }}'\nlist: [a, null]\n",
    )
    .unwrap();
    let prepared = PreparedList::prepare(declaration, &caller).unwrap();
    let error = list_error(prepared.render_recovering(&caller, &RenderOptions::default()).unwrap_err());
    assert_eq!((error.code(), error.row(), error.property()), (ListErrorCode::TemplateExpression, Some(1), "/template/broken"));
}

#[test]
fn validation_fields_reach_state_but_never_the_row() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = context(dir.path());
    let caller = ListCaller::standalone(&ctx);
    let declaration =
        declare(&dir.path().join("list.yaml"), "kind: list\n$state:\n    sequence_id: string(required)\nlist: [a]\n").unwrap();
    let prepared = PreparedList::prepare(declaration, &caller).unwrap();
    let error = list_error(prepared.render(&caller, &RenderOptions::default()).unwrap_err());
    assert_eq!((error.code(), error.key(), error.reason()), (ListErrorCode::State, Some("sequence_id"), Some(ListReason::Missing)));
    assert_eq!(error.property(), "/list/0");

    let options = RenderOptions::default().with_validation_fields(Map::from_iter([("sequence_id".to_string(), json!("run-1"))]));
    assert_eq!(
        prepared.render(&caller, &options).unwrap().to_value(),
        json!([with_generated(json!({ "name": "a" }), "a", 1, 1)])
    );
}

// --- nesting ------------------------------------------------------------------

#[test]
fn entering_an_active_list_is_a_cycle_naming_the_whole_trail() {
    let a = PathBuf::from("/lists/a.yaml");
    let b = PathBuf::from("/lists/b.yaml");
    let path = ListAuthority::default().enter(&a).unwrap().enter(&b).unwrap();
    assert_eq!(path.active(), [a.clone(), b.clone()]);
    assert!(path.is_rendering());
    let error = path.enter(&a).unwrap_err();
    assert_eq!(error.code(), ListErrorCode::Cycle);
    assert_eq!(error.trail(), [a.clone(), b, a.clone()]);
    assert_eq!(error.source_file(), Some(a.as_path()));
    assert!(!ListAuthority::default().is_rendering());
}

#[test]
fn the_ninth_distinct_list_is_too_deep() {
    let sources: Vec<PathBuf> = (1..=MAX_ACTIVE_LISTS + 1).map(|n| PathBuf::from(format!("/lists/{n}.yaml"))).collect();
    let mut authority = ListAuthority::default();
    for source in &sources[..MAX_ACTIVE_LISTS] {
        authority = authority.enter(source).unwrap();
    }
    let error = authority.enter(&sources[MAX_ACTIVE_LISTS]).unwrap_err();
    assert_eq!(error.code(), ListErrorCode::Depth);
    assert_eq!(error.limit(), Some(8));
    assert_eq!(error.trail(), sources.as_slice());
    assert_eq!(error.trail().last(), Some(&sources[MAX_ACTIVE_LISTS]));
}
