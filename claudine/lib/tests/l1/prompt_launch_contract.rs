//! An agent prompt is judged at launch the same way in both composition
//! modes, `compose` and `inline-compose`: only an absent `required; eager`
//! property is collected there, a non-eager required property may stay absent
//! for the agent or a lifecycle writer to supply before the completion verdict,
//! and every supplied value is judged by its type. A `null` the document writes
//! for a non-eager required property is a placeholder; a `null` a caller
//! supplies is a value.
//!
//! Each fixture builds its context from a `RequestSnapshot` whose home holds
//! any schema trigger, so neither the checkout nor the process environment is
//! consulted.

use std::path::{Path, PathBuf};

use claudine::composition::{
    CompositionError, PrepareOptions, PreparedComposition, PropertyState, ResolvedCompositionSource, TriggerFindings,
    build_schema_status_report, pre_validate_schema, prepare_direct_with_schema, prepare_inline_with_schema,
    resolve_composition_source_in_context,
};
use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
use serde_json::{Value, json};

#[derive(Clone, Copy, Debug)]
enum Mode {
    Compose,
    Inline,
}

const MODES: [Mode; 2] = [Mode::Compose, Mode::Inline];

struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir");
        std::fs::create_dir_all(root.join("docs")).expect("docs dir");
        std::fs::create_dir_all(root.join("home")).expect("home dir");
        Self { _dir: dir, root }
    }

    fn write_trigger(&self, name: &str, text: &str) {
        let path = self.root.join("home/schemas").join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("schema root");
        std::fs::write(&path, text).expect("write trigger");
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join("docs").join(name);
        std::fs::write(&path, text).expect("write file");
        path
    }

    fn context(&self) -> biscuit_file::FileResolutionContext {
        build_resolution_context(&RequestSnapshot::new(self.root.join("docs")).with_home(Some(self.root.join("home"))))
            .expect("fixture context")
    }

    fn source(&self, document: &Path) -> ResolvedCompositionSource {
        resolve_composition_source_in_context(document.to_str().expect("UTF-8 path"), &self.context())
            .expect("the document resolves")
    }

    /// The prompt `frontmatter` and `body` prepared for launch in `mode`; an
    /// inline prompt also carries its `prompt:` instruction.
    #[allow(clippy::result_large_err, reason = "the public preparation's own result, returned unchanged")]
    fn launch(
        &self,
        mode: Mode,
        frontmatter: &str,
        body: &str,
        overrides: Option<Value>,
    ) -> Result<PreparedComposition, CompositionError> {
        let instruction = match mode {
            Mode::Compose => "",
            Mode::Inline => "prompt: Update the body.\n",
        };
        let document = self.write("prompt.md", &format!("---\n{frontmatter}{instruction}---\n{body}\n"));
        let options = PrepareOptions { set_overrides: overrides, ..PrepareOptions::new(self.context()) };
        match mode {
            Mode::Compose => prepare_direct_with_schema(&self.source(&document), options),
            Mode::Inline => prepare_inline_with_schema(&self.source(&document), options),
        }
    }

    /// The state the launch status report gives `name`.
    fn launch_state(&self, frontmatter: &str, name: &str) -> PropertyState {
        let document = self.write("status.md", &format!("---\n{frontmatter}---\nBody.\n"));
        let report = build_schema_status_report(&self.source(&document), None, None, &self.context(), &TriggerFindings::default())
            .expect("the report builds")
            .expect("a schema applies");
        report
            .required
            .iter()
            .chain(&report.optional)
            .find(|property| property.name == name)
            .unwrap_or_else(|| panic!("`{name}` is in the report: {report:?}"))
            .state
    }
}

#[track_caller]
fn missing(result: Result<PreparedComposition, CompositionError>, mode: Mode) -> Vec<String> {
    match result {
        Err(CompositionError::MissingProperties { missing, .. }) => missing.into_iter().map(|property| property.name).collect(),
        other => panic!("{mode:?}: expected MissingProperties, got {other:?}"),
    }
}

#[track_caller]
fn invalid(result: Result<PreparedComposition, CompositionError>, mode: Mode) -> Vec<String> {
    match result {
        Err(CompositionError::SchemaValidation { problems, .. }) => problems,
        other => panic!("{mode:?}: expected SchemaValidation, got {other:?}"),
    }
}

#[track_caller]
fn launched(result: Result<PreparedComposition, CompositionError>, mode: Mode) -> PreparedComposition {
    result.unwrap_or_else(|err| panic!("{mode:?}: the launch passes, got {err:?}"))
}

#[test]
fn prompt_launch_both_modes_collect_an_absent_required_eager_property() {
    let fixture = Fixture::new();
    let schema = "$schema:\n  topic: string(required; eager)\n";

    for mode in MODES {
        assert_eq!(missing(fixture.launch(mode, schema, "Body.", None), mode), ["topic"]);
        launched(fixture.launch(mode, schema, "Body.", Some(json!({ "topic": "auth" }))), mode);
    }
    assert_eq!(fixture.launch_state(schema, "topic"), PropertyState::Missing);
}

#[test]
fn prompt_launch_both_modes_defer_an_absent_required_non_eager_property() {
    let fixture = Fixture::new();
    let schema = "$schema:\n  topic: string(required)\n";

    for mode in MODES {
        let prepared = launched(fixture.launch(mode, schema, "Body.", None), mode);
        assert_eq!(prepared.effective_frontmatter.get("topic"), None, "{mode:?}: nothing is invented");
    }
    assert_eq!(fixture.launch_state(schema, "topic"), PropertyState::Deferred);
    let document = fixture.write("pre.md", &format!("---\n{schema}---\nBody.\n"));
    pre_validate_schema(&fixture.source(&document), None, None, &fixture.context(), &TriggerFindings::default())
        .expect("the launch verdict leaves it for the agent");
}

/// A requirement inherited from a schema trigger keeps the timing it declares.
#[test]
fn prompt_launch_a_trigger_requirement_keeps_its_declared_timing() {
    let fixture = Fixture::new();
    let gated = "gate: yes\n";
    let trigger = |constraints: &str| format!("kind: schema-trigger\nmatch:\n  gate: string(required)\n$schema:\n  count: number({constraints})\n");

    fixture.write_trigger("gate.yaml", &trigger("required"));
    for mode in MODES {
        launched(fixture.launch(mode, gated, "Body.", None), mode);
    }

    fixture.write_trigger("gate.yaml", &trigger("required; eager"));
    for mode in MODES {
        assert_eq!(missing(fixture.launch(mode, gated, "Body.", None), mode), ["count"]);
    }
}

#[test]
fn prompt_launch_a_supplied_invalid_required_value_is_rejected_in_both_modes() {
    let fixture = Fixture::new();
    let schema = "$schema:\n  count: number(required)\n";

    for mode in MODES {
        assert_eq!(invalid(fixture.launch(mode, &format!("{schema}count: many\n"), "Body.", None), mode), ["/count"]);
        assert_eq!(invalid(fixture.launch(mode, schema, "Body.", Some(json!({ "count": "many" }))), mode), ["/count"]);
    }
}

#[test]
fn prompt_launch_a_default_answers_an_absent_required_property_in_both_modes() {
    let fixture = Fixture::new();

    for mode in MODES {
        let prepared = launched(fixture.launch(mode, "$schema:\n  n: number(required; default(3))\n", "Body.", None), mode);
        assert_eq!(prepared.effective_frontmatter.get("n"), Some(&json!(3)), "{mode:?}");
    }
}

/// A raw JSON Schema has no `eager` to read, so its `required` keeps applying
/// at launch.
#[test]
fn prompt_launch_a_raw_json_schema_requirement_is_enforced_at_launch() {
    let fixture = Fixture::new();
    fixture.write(
        "shape.json",
        r#"{ "$schema": "https://json-schema.org/draft/2020-12/schema", "type": "object", "required": ["owner"], "properties": { "owner": { "type": "string" } } }"#,
    );

    for mode in MODES {
        let refused = fixture.launch(mode, "$schema: ./shape.json\n", "Body.", None);
        assert!(
            matches!(refused, Err(CompositionError::MissingProperties { .. } | CompositionError::SchemaValidation { .. })),
            "{mode:?}: the raw requirement is enforced: {refused:?}"
        );
        assert!(format!("{refused:?}").contains("owner"), "{mode:?}: {refused:?}");
        launched(fixture.launch(mode, "$schema: ./shape.json\nowner: ada\n", "Body.", None), mode);
    }
}

/// A requirement inside a supplied object is judged at the launch phase too.
#[test]
fn prompt_launch_a_nested_requirement_uses_the_launch_phase() {
    let fixture = Fixture::new();
    let schema = |field: &str| format!("$schema:\n  config: '{{ name: {field} }}(required)'\nconfig: {{}}\n");

    for mode in MODES {
        launched(fixture.launch(mode, &schema("string(required)"), "Body.", None), mode);
        assert_eq!(invalid(fixture.launch(mode, &schema("string(required; eager)"), "Body.", None), mode), ["/config"]);
    }
}

#[test]
fn prompt_launch_a_document_null_placeholder_waits_unless_eager() {
    let fixture = Fixture::new();
    let literal = "$schema:\n  owner: string(required)\nowner: null\n";
    let expression = "$schema:\n  spec: string\n  owner: string(required)\nowner: \"{{ spec ? spec : null }}\"\n";
    let eager = "$schema:\n  owner: string(required; eager)\nowner: null\n";

    for mode in MODES {
        for document in [literal, expression] {
            let prepared = launched(fixture.launch(mode, document, "Body.", None), mode);
            assert_eq!(prepared.effective_frontmatter.get("owner"), Some(&Value::Null), "{mode:?}: the placeholder is kept");
        }
        assert_eq!(missing(fixture.launch(mode, eager, "Body.", None), mode), ["owner"]);
        let supplied = fixture.launch(mode, "$schema:\n  owner: string(required)\n", "Body.", Some(json!({ "owner": null })));
        assert_eq!(invalid(supplied, mode), ["/owner"], "{mode:?}: a caller's null is a value of the wrong type");
    }
    assert_eq!(fixture.launch_state(literal, "owner"), PropertyState::Deferred);
}

/// A `::file` fragment is not the launched prompt: it keeps the read-time
/// contract, so its own `null` for a required property is judged by type and
/// its inclusion fails as it would without the launch policy. Only `compose`
/// sends a composed body; an inline prompt's body is the document the agent
/// edits.
#[test]
fn prompt_launch_a_transcluded_fragment_keeps_its_read_time_contract() {
    let fixture = Fixture::new();
    let child = |owner: &str| format!("---\n$schema:\n  owner: string(required)\nowner: {owner}\n---\nChild.\n");
    let failed_inclusion = |prepared: &PreparedComposition| {
        prepared.warnings.iter().find(|warning| warning.code.as_deref() == Some("dm.transclusion.failure")).map(|warning| format!("{warning:?}"))
    };

    let mode = Mode::Compose;
    fixture.write("child.md", &child("null"));
    let prepared = launched(fixture.launch(mode, "title: Parent\n", "Before\n\n::file ./child.md", None), mode);
    let failure = failed_inclusion(&prepared).unwrap_or_else(|| panic!("the fragment judges its null: {:?}", prepared.warnings));
    assert!(failure.contains("null is not of type"), "{failure}");

    fixture.write("child.md", &child("someone"));
    let prepared = launched(fixture.launch(mode, "title: Parent\n", "Before\n\n::file ./child.md", None), mode);
    assert_eq!(failed_inclusion(&prepared), None, "a typed fragment is included");
}
