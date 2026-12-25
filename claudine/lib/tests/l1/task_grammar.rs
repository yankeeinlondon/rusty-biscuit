//! The task grammar's public contract: the executable vocabulary, the
//! option table by executable and authored form, `default-values:` shape and
//! reservation, the plain-target reference check, and document classes.
//!
//! Every sequence here is a YAML `kind: sequence` file; a task appears as a
//! step, as a group leg, and as a standalone `kind: task` file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use biscuit_file::{FileResolutionContext, canonicalize_simplified};
use claudine::composition::sequence::{grammar, reserved};
use claudine::composition::{
    CompositionError, DocumentClass, ExecutableField, PreflightAction, PreflightGraph,
    ResolvedCompositionSource, build_preflight_graph_with_context, classify_document,
    load_yaml_document, resolve_sequence_plan,
};
use claudine::composition::sequence::preflight::{InputDiscoveryOptions, discover_sequence_inputs};
use claudine::diagnostics::Diagnostic;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeContext, RequestSnapshot, build_resolution_context};
use serde_json::{Value, json};

/// A temporary work folder with every target the matrix names.
struct Fixture {
    _dir: tempfile::TempDir,
    work: PathBuf,
    resolution: FileResolutionContext,
    compose: ComposeContext,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = canonicalize_simplified(dir.path()).unwrap();
        let (work, home) = (root.join("work"), root.join("home"));
        std::fs::create_dir_all(&work).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        let snapshot = RequestSnapshot::new(work.clone()).with_home(Some(home)).with_env(HashMap::new());
        let resolution = build_resolution_context(&snapshot).unwrap();
        let compose = ComposeContext::capture_for_content(&work, "");
        let fixture = Self { _dir: dir, work, resolution, compose };
        fixture.write("c.md", "Compose body.\n");
        fixture.write("i.md", "---\nprompt: Rewrite this.\n---\nInline body.\n");
        fixture.write("p.md", "Prompt body.\n");
        fixture.write("s.md", "---\nsequence:\n  - one\n---\nSequence body.\n");
        fixture.write("child.yaml", "kind: sequence\nsequence:\n  - name: inner\n    shell: \"true\"\n");
        fixture.write("data.yaml", "- one\n- two\n");
        fixture.write("notes.txt", "plain text\n");
        fixture.write("t.yaml", "kind: task\nshell: \"true\"\n");
        fixture
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.work.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }

    #[allow(clippy::result_large_err, reason = "the entry points' own error, returned unchanged")]
    fn preflight(&self, name: &str, text: &str) -> Result<(), CompositionError> {
        self.graph(name, text).map(drop)
    }

    #[allow(clippy::result_large_err, reason = "the entry points' own result, returned unchanged")]
    fn graph(&self, name: &str, text: &str) -> Result<PreflightGraph, CompositionError> {
        let source = self.source(name, text)?;
        let plan = resolve_sequence_plan(&source, &self.resolution)?.expect("a sequence");
        build_preflight_graph_with_context(&plan, &source, self.compose.clone(), &self.resolution)
    }

    #[allow(clippy::result_large_err, reason = "the loader's own error, returned unchanged")]
    fn source(&self, name: &str, text: &str) -> Result<ResolvedCompositionSource, CompositionError> {
        let path = self.write(name, text);
        Ok(ResolvedCompositionSource {
            original_ref: path.display().to_string(),
            resolved_path: path.clone(),
            original_text: text.to_string(),
            markdown: load_yaml_document(&path)?,
        })
    }
}

/// `{name: t, <executable>, <option>}` as one YAML flow mapping.
fn task(executable: &str, option: Option<(&str, &str)>) -> String {
    let mut fields = vec!["name: t".to_string()];
    if !executable.is_empty() {
        fields.push(executable.to_string());
    }
    if let Some((key, value)) = option {
        fields.push(format!("{key}: {value}"));
    }
    format!("{{ {} }}", fields.join(", "))
}

/// Where a task is written, and the property its option is located at.
#[derive(Clone, Copy, Debug)]
enum Placement {
    Step,
    Leg,
    TaskFile,
}

impl Placement {
    /// Pre-flight `task` written in this placement; the file and property
    /// its `option` is authored at.
    fn run(self, fixture: &Fixture, task: &str, option: &str) -> (Result<(), CompositionError>, String, String) {
        match self {
            Placement::Step => (
                fixture.preflight("seq.yaml", &format!("kind: sequence\nsequence:\n  - {task}\n")),
                "seq.yaml".into(),
                format!("sequence[0].{option}"),
            ),
            Placement::Leg => (
                fixture.preflight(
                    "seq.yaml",
                    &format!("kind: sequence\nsequence:\n  - name: g\n    group:\n      name: g\n      tasks:\n        - {task}\n"),
                ),
                "seq.yaml".into(),
                format!("sequence[0].group.tasks[0].{option}"),
            ),
            Placement::TaskFile => {
                // A task file is the task's own mapping, with its discriminator.
                let body = task.replacen("name: t", "kind: task", 1);
                fixture.write("file-task.yaml", &format!("{body}\n"));
                (
                    fixture.preflight("seq.yaml", "kind: sequence\nsequence:\n  - { name: ref, task: ./file-task.yaml }\n"),
                    "file-task.yaml".into(),
                    option.to_string(),
                )
            }
        }
    }
}

const PLACEMENTS: [Placement; 3] = [Placement::Step, Placement::Leg, Placement::TaskFile];

fn code(error: &CompositionError) -> &'static str {
    Diagnostic::code(error)
}

/// The error's located file name and property.
fn located(error: &CompositionError) -> (Option<String>, Option<String>) {
    let site = error.sequence_site().unwrap_or_else(|| panic!("a located sequence error: {error}"));
    let file = site.file.as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned());
    (file, site.property.clone())
}

#[test]
fn every_executable_key_round_trips_and_lists_in_reserved_order() {
    assert_eq!(ExecutableField::ALL.len(), 8);
    for field in ExecutableField::ALL {
        assert_eq!(ExecutableField::from_key(field.key()), Some(field), "{field:?}");
        assert!(reserved::is_executable_key(field.key()));
    }
    let keys: Vec<&str> = ExecutableField::ALL.iter().map(|field| field.key()).collect();
    assert_eq!(keys, reserved::EXECUTABLE_KEYS);
    assert_eq!(ExecutableField::from_key("inline_compose"), None);
    assert_eq!(ExecutableField::Compose.noun(), "compose file");
    assert_eq!(ExecutableField::InlineCompose.noun(), "inline-compose file");
    assert_eq!(ExecutableField::InlineCompose.construct().property, "inline-compose:");
}

/// One allowed control and one forbidden option per executable and form, in
/// every placement. The forbidden option is `composition.task_option_invalid`
/// located at the option itself.
#[test]
fn each_executable_and_form_takes_only_its_options() {
    // (executable, allowed option and value, forbidden option and value)
    type Case = (&'static str, (&'static str, &'static str), (&'static str, &'static str));
    let cases: &[Case] = &[
        ("compose: ./c.md", ("with", "{ a: 1 }"), ("timeout", "5s")),
        ("compose: ./c.md", ("default-values", "{ a: 1 }"), ("loop", "{ until: 'true' }")),
        ("inline-compose: ./i.md", ("with", "{ a: 1 }"), ("timeout", "5s")),
        ("prompt: ./p.md", ("default-values", "{ a: 1 }"), ("loop", "{ until: 'true' }")),
        ("sequence: ./child.yaml", ("with", "{ a: 1 }"), ("loop", "{ until: 'true' }")),
        ("sequence: ./child.yaml", ("when", "'true'"), ("operation", "review")),
        ("sequence: [{ name: in, shell: 'true' }]", ("loop", "{ until: 'true' }"), ("timeout", "5s")),
        ("shell: 'true'", ("timeout", "5s"), ("with", "{ a: 1 }")),
        ("side_effect: { append_line: [out.txt, x] }", ("when", "'true'"), ("default-values", "{ a: 1 }")),
        ("group: { name: inner, tasks: [{ name: l, shell: 'true' }] }", ("when", "'true'"), ("with", "{ a: 1 }")),
        ("task: ./t.yaml", ("when", "'true'"), ("with", "{ a: 1 }")),
        ("task: ./t.yaml", ("when", "'true'"), ("default-values", "{ a: 1 }")),
    ];
    let fixture = Fixture::new();
    for placement in PLACEMENTS {
        for &(executable, allowed, forbidden) in cases {
            let (control, ..) = placement.run(&fixture, &task(executable, Some(allowed)), allowed.0);
            control.unwrap_or_else(|error| panic!("{placement:?} `{executable}` takes `{}`: {error}", allowed.0));

            let (refused, file, property) = placement.run(&fixture, &task(executable, Some(forbidden)), forbidden.0);
            let error = refused.expect_err(&format!("{placement:?} `{executable}` refuses `{}`", forbidden.0));
            assert_eq!(code(&error), "composition.task_option_invalid", "{placement:?} `{executable}`: {error}");
            assert!(
                matches!(&error, CompositionError::SequenceTaskOptionInvalid { option, executable: Some(field), .. }
                    if option == forbidden.0 && executable.starts_with(field.key())),
                "{placement:?} `{executable}`: {error:?}",
            );
            assert_eq!(located(&error), (Some(file), Some(property)), "{placement:?} `{executable}`");
        }
    }
}

#[test]
fn group_composition_tasks_take_operation_and_flow() {
    let fixture = Fixture::new();
    fixture.write("auto.md", "---\nprompt: Rewrite this.\n---\nAnother inline body.\n");
    let graph = fixture.graph("seq.yaml", r#"kind: sequence
sequence:
  - name: work
    group:
      name: jobs
      operation: group-op
      flow: group-flow
      tasks:
        - { name: direct, compose: ./c.md, operation: direct-op }
        - { name: inline, inline-compose: ./i.md, flow: inline-flow }
        - { name: auto-compose, prompt: ./p.md }
        - { name: auto-inline, prompt: ./auto.md, operation: auto-op, flow: auto-flow }
        - { name: shell, shell: "true" }
        - { name: markdown-child, prompt: ./s.md }
        - { name: data-child, prompt: ./child.yaml }
"#).unwrap();
    let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else {
        panic!("expected the group");
    };
    let expected = [
        ("c.md", "direct-op", "group-flow"),
        ("i.md", "group-op", "inline-flow"),
        ("p.md", "group-op", "group-flow"),
        ("auto.md", "auto-op", "auto-flow"),
    ];
    assert_eq!(group.tasks.len(), 7);
    for (task, (file, operation, flow)) in group.tasks.iter().zip(expected) {
        let PreflightAction::Prompt { path, .. } = &task.action else {
            panic!("expected a composition task for {file}");
        };
        assert_eq!(path.file_name().unwrap(), file);
        assert_eq!(task.operation.as_deref(), Some(operation));
        assert_eq!(task.flow.as_deref(), Some(flow));
    }
    assert!(matches!(group.tasks[4].action, PreflightAction::Shell { .. }));
    for task in &group.tasks[5..] {
        assert!(matches!(task.action, PreflightAction::Sequence(_)));
    }
    for task in &group.tasks[4..] {
        assert_eq!((task.operation.as_deref(), task.flow.as_deref()), (None, None));
    }
}

#[test]
fn non_composition_tasks_refuse_operation_and_flow() {
    let fixture = Fixture::new();
    for (executable, field) in [
        ("shell: 'true'", ExecutableField::Shell),
        ("side_effect: { append_line: [out.txt, x] }", ExecutableField::SideEffect),
        ("group: { name: inner, tasks: [{ name: l, shell: 'true' }] }", ExecutableField::Group),
        ("task: ./t.yaml", ExecutableField::Task),
        ("sequence: [{ name: in, shell: 'true' }]", ExecutableField::Sequence),
        ("sequence: ./child.yaml", ExecutableField::Sequence),
        ("prompt: ./s.md", ExecutableField::Prompt),
        ("prompt: ./child.yaml", ExecutableField::Prompt),
    ] {
        let (control, ..) = Placement::Step.run(&fixture, &task(executable, None), "operation");
        control.unwrap_or_else(|error| panic!("{executable}: {error}"));
        for option in ["operation", "flow"] {
            let item = task(executable, Some((option, "review")));
            let text = format!("kind: sequence\nsequence:\n  - {item}\n");
            let source = fixture.source("seq.yaml", &text).unwrap();
            let discovery = discover_sequence_inputs(
                &source,
                InputDiscoveryOptions::new(&fixture.resolution, &fixture.compose),
            );
            let authored_property = format!("sequence[0].{option}");
            // A target-specific refusal happens during the graph walk, whose standalone
            // API labels the resolved root task as `tasks[0]`. Discovery names the authored row.
            let graph_property = if field == ExecutableField::Prompt {
                format!("tasks[0].{option}")
            } else {
                authored_property.clone()
            };
            for (error, property) in [
                (discovery.unwrap_err(), authored_property),
                (fixture.graph("seq.yaml", &text).unwrap_err(), graph_property),
            ] {
                assert_eq!(code(&error), "composition.task_option_invalid");
                assert!(matches!(
                    &error,
                    CompositionError::SequenceTaskOptionInvalid { option: found, executable: Some(found_field), .. }
                        if found == option && *found_field == field
                ), "{executable}: {error}");
                assert_eq!(located(&error), (Some("seq.yaml".into()), Some(property)));
            }
        }
    }
}

/// A step that runs the document body takes no task option at all.
#[test]
fn a_step_without_an_executable_takes_no_task_option() {
    let fixture = Fixture::new();
    for (option, value) in [("with", "{ a: 1 }"), ("default-values", "{ a: 1 }"), ("when", "'true'"), ("timeout", "5s"), ("flow", "x")] {
        let (refused, file, property) = Placement::Step.run(&fixture, &task("", Some((option, value))), option);
        let error = refused.unwrap_err();
        assert!(
            matches!(&error, CompositionError::SequenceTaskOptionInvalid { option: got, executable: None, .. } if got == option),
            "{option}: {error:?}",
        );
        assert_eq!(code(&error), "composition.task_option_invalid");
        assert_eq!(located(&error), (Some(file), Some(property)), "{option}");
    }
    // Ordinary step data stays data.
    let (control, ..) = Placement::Step.run(&fixture, &task("", Some(("topic", "parsing"))), "topic");
    let error = control.err().map(|error| code(&error));
    assert_ne!(error, Some("composition.task_option_invalid"));
}

/// Legality is judged before the option's value: a forbidden `with: 5` is a
/// misplaced option, an allowed one a bad mapping.
#[test]
fn a_forbidden_option_is_refused_before_its_value_is_judged() {
    let fixture = Fixture::new();
    for placement in PLACEMENTS {
        let (refused, ..) = placement.run(&fixture, &task("task: ./t.yaml", Some(("with", "5"))), "with");
        assert_eq!(code(&refused.unwrap_err()), "composition.task_option_invalid", "{placement:?}");
        let (shape, ..) = placement.run(&fixture, &task("prompt: ./p.md", Some(("with", "5"))), "with");
        let error = shape.unwrap_err();
        assert!(matches!(error, CompositionError::LifecycleWithNotMapping { .. }), "{placement:?}: {error:?}");
    }
}

#[test]
fn with_is_located_after_shape_validation_and_rejects_reserved_keys_in_preflight() {
    let fixture = Fixture::new();
    for placement in PLACEMENTS {
        for value in ["{}", "{ model: null }", "{ model: 'preferred' }"] {
            let (result, ..) = placement.run(&fixture, &task("prompt: ./p.md", Some(("with", value))), "with");
            result.unwrap();
        }
        for value in ["null", "[]", "''"] {
            let (result, file, property) = placement.run(&fixture, &task("prompt: ./p.md", Some(("with", value))), "with");
            let error = result.unwrap_err();
            assert!(matches!(&error, CompositionError::LifecycleWithNotMapping { source_path, .. }
                if source_path.ends_with(file)), "{error}");
            assert_eq!(error.detail()["property"], property, "{error}");
        }
        for key in ["index", "loop.count", "default-values.agent"] {
            let (result, file, property) = placement.run(
                &fixture, &task("prompt: ./p.md", Some(("with", &format!("{{ '{key}': null }}")))), "with",
            );
            let error = result.unwrap_err();
            assert!(matches!(&error, CompositionError::SequenceTaskWithReserved { key: actual, .. } if actual == key), "{error}");
            assert_eq!(code(&error), "composition.task_with_reserved");
            assert_eq!(located(&error), (Some(file), Some(format!("{property}.{key}"))));
        }
    }
}

/// A written `default-values:` must be a mapping. Entries may be null.
#[test]
fn default_values_must_be_a_mapping_of_unreserved_keys() {
    let fixture = Fixture::new();
    for placement in PLACEMENTS {
        for value in ["5", "[]", "text", "null", ""] {
            let (refused, file, property) = placement.run(&fixture, &task("compose: ./c.md", Some(("default-values", value))), "default-values");
            let error = refused.unwrap_err();
            assert_eq!(code(&error), "composition.default_values_invalid", "{placement:?} {value}: {error}");
            assert_eq!(located(&error), (Some(file), Some(property)), "{placement:?} {value}");
        }
        for value in [None, Some("{}"), Some("{ agent: null }")] {
            let (control, ..) = placement.run(
                &fixture, &task("compose: ./c.md", value.map(|value| ("default-values", value))), "default-values",
            );
            control.unwrap_or_else(|error| panic!("{placement:?} {value:?}: {error}"));
        }
        for key in ["seq", "index", "template", "default-values", "loop.count"] {
            let (refused, file, property) =
                placement.run(&fixture, &task("prompt: ./p.md", Some(("default-values", &format!("{{ '{key}': 1 }}")))), "default-values");
            let error = refused.unwrap_err();
            assert!(
                matches!(&error, CompositionError::SequenceDefaultValuesInvalid { key: Some(got), .. } if got == key),
                "{placement:?} {key}: {error:?}",
            );
            assert_eq!(located(&error), (Some(file), Some(format!("{property}.{key}"))), "{placement:?} {key}");
        }
    }
}

#[test]
fn formal_roots_and_inline_containers_use_the_same_default_values_validator() {
    let fixture = Fixture::new();
    for (declaration, suffix) in [("{}", None), ("null", Some("")), ("{ 'loop.count': 1 }", Some(".loop.count"))] {
        for (contents, property) in [
            (format!("kind: sequence\ndefault-values: {declaration}\nsequence: []\n"), "default-values"),
            (format!("kind: sequence\nsequence:\n  - {{ name: child, sequence: [], default-values: {declaration} }}\n"),
             "sequence[0].default-values"),
        ] {
            let result = fixture.preflight("seq.yaml", &contents);
            if let Some(suffix) = suffix {
                let error = result.unwrap_err();
                assert_eq!(code(&error), "composition.default_values_invalid", "{contents}: {error}");
                assert_eq!(located(&error), (Some("seq.yaml".into()), Some(format!("{property}{suffix}"))));
            } else {
                result.unwrap();
            }
        }
    }
}

/// `default-values` is a sequence declaration: no value route may write it,
/// through a dotted or indexed path either.
#[test]
fn default_values_is_a_reserved_declaration_write() {
    for (key, expected) in [
        ("default-values", Some("default-values")),
        ("default-values.agent", Some("default-values")),
        ("default-values[0]", Some("default-values")),
        ("default-valuesx", None),
        ("defaults", None),
    ] {
        assert_eq!(reserved::declaration_written_by(key), expected, "{key}");
    }
    assert!(reserved::SEQUENCE_DECLARATION_KEYS.contains(&"default-values"));
    assert!(reserved::is_reserved_state_key("default-values"));
    assert!(reserved::is_task_option_key("default-values"));
}

/// A `template:` cannot supply `default-values`, and a step cannot author
/// it as state beside no executable.
#[test]
fn a_template_cannot_supply_default_values() {
    let fixture = Fixture::new();
    let error = fixture
        .preflight("seq.yaml", "kind: sequence\ntemplate:\n  default-values: { a: 1 }\nsequence:\n  - { name: t, prompt: ./p.md }\n")
        .unwrap_err();
    assert!(matches!(error, CompositionError::SequenceReservedTemplateKey { ref key, .. } if key == "default-values"), "{error:?}");
}

#[test]
fn documents_classify_by_format_and_non_null_markers() {
    let dir = tempfile::tempdir().unwrap();
    // A Markdown target is classified from its loaded frontmatter.
    let class = |name: &str, text: Option<&str>| {
        let parsed = text.map(|text| {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            Markdown::try_from(path.as_path()).unwrap()
        });
        classify_document(Path::new(name), parsed.as_ref().map(Markdown::frontmatter))
    };
    assert_eq!(class("a.md", Some("body")), Some(DocumentClass::Compose));
    assert_eq!(class("a.md", Some("---\nprompt: go\n---\n")), Some(DocumentClass::InlineCompose));
    assert_eq!(class("a.md", Some("---\nsequence: [one]\n---\n")), Some(DocumentClass::ComposeSequence));
    assert_eq!(class("a.md", Some("---\nsequence: [one]\nprompt: go\n---\n")), Some(DocumentClass::InlineSequence));
    // `null` is absent; a malformed non-null marker still selects its class.
    assert_eq!(class("a.md", Some("---\nprompt: null\nsequence: null\n---\n")), Some(DocumentClass::Compose));
    assert_eq!(class("a.md", Some("---\nprompt: 5\n---\n")), Some(DocumentClass::InlineCompose));
    assert_eq!(class("a.md", Some("---\nsequence: 5\n---\n")), Some(DocumentClass::ComposeSequence));
    // `sections` does not select inline-compose yet.
    assert_eq!(class("a.md", Some("---\nsections: [intro]\n---\n")), Some(DocumentClass::Compose));
    // Markdown by case-insensitive extension; no frontmatter read is none.
    assert_eq!(class("A.MD", Some("---\nprompt: go\n---\n")), Some(DocumentClass::InlineCompose));
    assert_eq!(class("a.Markdown", None), Some(DocumentClass::Compose));
    for name in ["a.yaml", "a.YML", "a.json", "a.json5", "a.jsonl", "a.ndjson", "sequence"] {
        assert_eq!(class(name, None), Some(DocumentClass::DataSequence), "{name}");
    }
    for name in ["a.txt", "a.toml", "a.mdx"] {
        assert_eq!(class(name, None), None, "{name}");
    }
}

#[test]
fn a_plain_target_takes_no_suffix_and_keeps_literal_delimiters() {
    let origin = Path::new("/work/seq.yaml");
    let judge = |value: Value| grammar::plain_target(ExecutableField::Compose, &value, origin, "sequence[0].compose").map_err(Box::new);
    for accepted in [
        "./a.md",
        "  ./a.md  ",
        "./notes 'a->b'.md",
        "./\"x::y\".md",
        "{{ target }}",
        "./{{ pick(a, 'b->c') }}.md",
        "./{{ a::b }}.md",
    ] {
        judge(json!(accepted)).unwrap_or_else(|error| panic!("`{accepted}` is a plain target: {error}"));
    }
    for refused in [json!("./a.md -> rows"), json!("./a.md::map(a, b)"), json!("$( ls *.md )"), json!(""), json!("   "), json!(["./a.md"]), json!({ "file": "./a.md" }), json!(5)] {
        let error = judge(refused.clone()).expect_err(&format!("{refused} is not a plain target"));
        assert_eq!(code(&error), "composition.task_target_invalid", "{refused}");
        assert_eq!(located(&error), (Some("seq.yaml".into()), Some("sequence[0].compose".into())), "{refused}");
    }
    assert_eq!(judge(json!("  ./a.md ")).unwrap(), "./a.md");
}

/// An authored suffix is refused where it is written, on every prompt
/// executable; `sequence:` keeps its selection grammar.
#[test]
fn a_prompt_executable_target_with_a_suffix_is_refused_in_the_sequence() {
    let fixture = Fixture::new();
    for executable in ["compose", "inline-compose", "prompt"] {
        let error = fixture
            .preflight("seq.yaml", &format!("kind: sequence\nsequence:\n  - {{ name: t, {executable}: './c.md -> rows' }}\n"))
            .unwrap_err();
        assert_eq!(code(&error), "composition.task_target_invalid", "{executable}: {error}");
        assert_eq!(located(&error), (Some("seq.yaml".into()), Some(format!("sequence[0].{executable}"))));
    }
    fixture.write("rows.yaml", "rows:\n  - { name: r, shell: 'true' }\n");
    fixture.preflight("seq.yaml", "kind: sequence\nsequence:\n  - { name: t, sequence: './rows.yaml -> rows' }\n").unwrap();
}

/// An explicit `compose:`/`inline-compose:` runs only its own document
/// class; the refusal is `composition.operation_mismatch` at the executable.
#[test]
fn compose_and_inline_compose_require_their_document_class() {
    let fixture = Fixture::new();
    for (executable, target, class) in [
        ("compose", "./i.md", Some(DocumentClass::InlineCompose)),
        ("compose", "./s.md", Some(DocumentClass::ComposeSequence)),
        ("compose", "./data.yaml", Some(DocumentClass::DataSequence)),
        ("compose", "./notes.txt", None),
        ("inline-compose", "./c.md", Some(DocumentClass::Compose)),
        ("inline-compose", "./s.md", Some(DocumentClass::ComposeSequence)),
        ("inline-compose", "./child.yaml", Some(DocumentClass::DataSequence)),
    ] {
        let error = fixture
            .preflight("seq.yaml", &format!("kind: sequence\nsequence:\n  - {{ name: t, {executable}: {target} }}\n"))
            .expect_err(&format!("`{executable}: {target}` is refused"));
        assert_eq!(code(&error), "composition.operation_mismatch", "{executable} {target}: {error}");
        assert!(
            matches!(&error, CompositionError::SequenceOperationMismatch { executable: field, class: got, .. }
                if field.key() == executable && *got == class),
            "{executable} {target}: {error:?}",
        );
        // A real run's graph locates a root row as `tasks[i]`.
        assert_eq!(located(&error), (Some("seq.yaml".into()), Some(format!("tasks[0].{executable}"))));
        let detail = error.detail();
        assert_eq!(detail["executable"], executable);
        assert_eq!(detail["property"], format!("tasks[0].{executable}"));
    }
    for (executable, target) in [("compose", "./c.md"), ("inline-compose", "./i.md"), ("prompt", "./c.md"), ("prompt", "./i.md")] {
        fixture
            .preflight("seq.yaml", &format!("kind: sequence\nsequence:\n  - {{ name: t, {executable}: {target} }}\n"))
            .unwrap_or_else(|error| panic!("`{executable}: {target}` runs: {error}"));
    }
}

/// The class check holds for a group leg and a task file too.
#[test]
fn the_class_check_covers_legs_and_task_files() {
    let fixture = Fixture::new();
    for placement in [Placement::Leg, Placement::TaskFile] {
        let (refused, file, _) = placement.run(&fixture, &task("compose: ./i.md", None), "compose");
        let error = refused.unwrap_err();
        assert_eq!(code(&error), "composition.operation_mismatch", "{placement:?}: {error}");
        assert_eq!(located(&error).0, Some(file), "{placement:?}");
        let (control, ..) = placement.run(&fixture, &task("inline-compose: ./i.md", None), "inline-compose");
        control.unwrap_or_else(|error| panic!("{placement:?}: {error}"));
    }
}
