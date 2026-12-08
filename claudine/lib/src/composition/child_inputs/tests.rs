//! The layers [`build_child_inputs`] returns, judged by what the receiving
//! document's ordinary preparation makes of them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords, SourceTier, ValuePathSegment};
use serde_json::{Map, Value, json};
use tempfile::TempDir;

use super::*;
use crate::composition::{PrepareOptions, ResolvedCompositionSource, prepare_direct};

/// A canonical folder with a `.git` marker: the request directory of every
/// preparation here, so no context reaches outside it.
struct Fixture {
    _temp: TempDir,
    root: PathBuf,
    context: FileResolutionContext,
}

impl Fixture {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        fs::create_dir_all(root.join(".git")).expect("git marker");
        let context = crate::test_support::context_at(&root);
        Self { _temp: temp, root, context }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join(name);
        fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        fs::write(&path, text).expect("write");
        path
    }

    fn source(&self, name: &str, text: &str) -> ResolvedCompositionSource {
        let path = self.write(name, text);
        ResolvedCompositionSource {
            original_ref: path.to_string_lossy().into_owned(),
            resolved_path: path,
            original_text: text.to_string(),
            markdown: text.to_string().into(),
        }
    }

    /// The context of a file in `folder`.
    fn written_in(&self, folder: &str) -> FileResolutionContext {
        self.context.for_source(self.root.join(folder).join("document.md"))
    }

    /// A sender in `folder` holding `values`, all its own.
    fn sender(&self, folder: &str, values: Value) -> DocumentInputSnapshot {
        DocumentInputSnapshot::new(object(values), self.written_in(folder))
    }

    fn invocation(&self, setters: Option<Value>) -> InvocationInputLayers {
        InvocationInputLayers::from_setters(setters.as_ref(), self.context.clone())
    }

    fn prepare(&self, source: &ResolvedCompositionSource, layers: &CallerInputLayers) -> PreparedComposition {
        prepare_direct(source, layers.apply_to(PrepareOptions::new(self.context.clone()))).expect("the child prepares")
    }

    /// Prepares `text` as the document `name`, with no caller.
    fn prepared(&self, name: &str, text: &str) -> PreparedComposition {
        let source = self.source(name, text);
        prepare_direct(&source, PrepareOptions::new(self.context.clone())).expect("the sender prepares")
    }
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().expect("an object").clone()
}

fn keys(path: &[&str]) -> Vec<ValuePathSegment> {
    path.iter().map(|key| ValuePathSegment::Key((*key).to_string())).collect()
}

fn tier(prepared: &PreparedComposition, path: &[&str]) -> Option<SourceTier> {
    prepared.value_winners.source_at(&keys(path)).map(|source| source.tier())
}

fn folder_of(prepared: &PreparedComposition, path: &[&str]) -> PathBuf {
    prepared.value_winners.source_at(&keys(path)).expect("a recorded winner").context().cwd().to_path_buf()
}

fn native(path: &Path) -> Value {
    json!(path.to_string_lossy())
}

fn no_with(context: &FileResolutionContext) -> CallInputs<'_> {
    CallInputs::lifecycle("proxy", None, context)
}

#[test]
fn a_target_with_no_frontmatter_inherits_the_routers_provider_model_and_topic() {
    let fixture = Fixture::new();
    let router = fixture.prepared(
        "router.md",
        "---\nagent: codex\nmodel: gpt-6.2-sol\ntopic: auth\n---\nRoute.\n",
    );
    let target = fixture.source("target.md", "Review {{ topic }}.\n");
    let call = fixture.written_in("");
    let sender = DocumentInputSnapshot::from_prepared(&router);

    let omitted = build_child_inputs(&sender, no_with(&call), &fixture.invocation(None));
    let empty = Map::new();
    let with_empty = build_child_inputs(&sender, CallInputs::lifecycle("proxy", Some(&empty), &call), &fixture.invocation(None));
    for layers in [omitted, with_empty] {
        let prepared = fixture.prepare(&target, &layers);
        assert_eq!(prepared.prompt.trim(), "Review auth.");
        assert_eq!(prepared.effective_frontmatter["agent"], json!("codex"));
        assert_eq!(prepared.effective_frontmatter["model"], json!("gpt-6.2-sol"));
        for key in ["agent", "model", "topic"] {
            assert_eq!(tier(&prepared, &[key]), Some(SourceTier::Inherited), "{key}");
        }
    }
    assert_eq!(fs::read_to_string(&target.resolved_path).unwrap(), "Review {{ topic }}.\n", "passing inputs writes no file");
}

#[test]
fn a_mixed_mapping_keeps_child_order_and_resolves_each_leaf_beside_its_writer() {
    let fixture = Fixture::new();
    for folder in ["router", "tasks"] {
        fixture.write(&format!("{folder}/spec.md"), folder);
        fixture.write(&format!("{folder}/notes.md"), folder);
    }
    let target = fixture.source(
        "tasks/target.md",
        "---\n$schema:\n  inputs:\n    notes: file\n    spec: file(required)\ninputs:\n  notes: ./notes.md\n---\nBody.\n",
    );
    let sender = fixture.sender("router", json!({ "inputs": {"spec": "./spec.md", "notes": "./spec.md"}, "extra": 1 }));
    let call = fixture.written_in("router");
    let layers = build_child_inputs(&sender, no_with(&call), &fixture.invocation(None));
    let prepared = fixture.prepare(&target, &layers);

    let inputs = prepared.effective_frontmatter["inputs"].as_object().expect("a mapping");
    assert_eq!(inputs.keys().collect::<Vec<_>>(), ["notes", "spec"], "the child's key first, then the inherited one");
    assert_eq!(inputs["spec"], native(&fixture.root.join("router/spec.md")), "the required leaf is the router's file");
    let notes = fixture.root.join("tasks").join(inputs["notes"].as_str().expect("a path"));
    assert_eq!(biscuit_file::canonicalize_simplified(&notes).unwrap(), fixture.root.join("tasks/notes.md"));
    let order: Vec<&str> = prepared.effective_frontmatter.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(order, ["$schema", "inputs", "extra"]);

    assert_eq!(tier(&prepared, &["inputs", "spec"]), Some(SourceTier::Inherited));
    assert_eq!(folder_of(&prepared, &["inputs", "spec"]), fixture.root.join("router"));
    assert_eq!(
        prepared.value_winners.source_at(&keys(&["inputs", "spec"])).unwrap().supplier().site(),
        darkmatter::markdown::compose::SupplySite::Parent,
    );
    assert_eq!(tier(&prepared, &["inputs", "notes"]), None, "the child's own leaf has no supplier");
}

#[test]
fn a_forwarded_value_keeps_its_first_supplier_after_two_calls() {
    let fixture = Fixture::new();
    for folder in ["a", "b", "c"] {
        fixture.write(&format!("{folder}/spec.md"), folder);
    }
    let first = fixture.sender("a", json!({ "spec": "./spec.md", "topic": "auth" }));
    let call_a = fixture.written_in("a");
    let middle_source = fixture.source("b/middle.md", "---\ntopic: billing\n---\nMiddle.\n");
    let middle = fixture.prepare(&middle_source, &build_child_inputs(&first, no_with(&call_a), &fixture.invocation(None)));
    assert_eq!(middle.effective_frontmatter["spec"], json!("./spec.md"), "an untyped string is carried as written");

    let call_b = fixture.written_in("b");
    let last_source = fixture.source("c/last.md", "---\n$schema:\n  spec: file\n---\n{{ topic }}\n");
    let layers = build_child_inputs(&DocumentInputSnapshot::from_prepared(&middle), no_with(&call_b), &fixture.invocation(None));
    let last = fixture.prepare(&last_source, &layers);

    assert_eq!(last.effective_frontmatter["spec"], native(&fixture.root.join("a/spec.md")));
    assert_eq!(folder_of(&last, &["spec"]), fixture.root.join("a"));
    assert_eq!(last.prompt.trim(), "billing", "the middle document sends the topic it authored");
    assert_eq!(folder_of(&last, &["topic"]), fixture.root.join("b"));
}

#[test]
fn inherited_text_is_data_and_a_with_value_replaces_the_whole_key() {
    let fixture = Fixture::new();
    let target = fixture.source(
        "target.md",
        "---\nmap:\n  kept: child\nagent: claude\n---\n{{ note }}|{{ command }}\n",
    );
    let sender = fixture.sender("router", json!({
        "note": "{{ 1 + 1 }}", "command": "$(echo ran)", "map": {"inherited": 1}, "agent": "gemini",
    }));
    let call = fixture.written_in("router");
    let with = object(json!({ "map": {"explicit": true}, "agent": "codex" }));
    let layers = build_child_inputs(&sender, CallInputs::task(Some(&with), &call), &fixture.invocation(None));
    let prepared = fixture.prepare(&target, &layers);

    assert_eq!(prepared.prompt.trim(), "{{ 1 + 1 }}|$(echo ran)");
    assert_eq!(prepared.effective_frontmatter["map"], json!({"explicit": true}), "neither side's mapping is merged in");
    assert_eq!(prepared.effective_frontmatter["agent"], json!("codex"));
    assert_eq!(tier(&prepared, &["agent"]), Some(SourceTier::Input));
    assert_eq!(tier(&prepared, &["map", "explicit"]), Some(SourceTier::Input));
    assert_eq!(
        prepared.value_winners.source_of("agent").unwrap().supplier(),
        &darkmatter::markdown::compose::Supplier::task_with("agent"),
    );
}

#[test]
fn an_invocation_setter_outranks_with_and_the_child_and_reaches_isolated_keys() {
    let fixture = Fixture::new();
    let target = fixture.source("target.md", "---\nmodel: child\n---\nBody.\n");
    let sender = fixture.sender("router", json!({ "model": "parent", "yolo": true }))
        .with_isolation(Arc::new(BTreeSet::from(["yolo".to_string()])));
    let call = fixture.written_in("router");
    let with = object(json!({ "model": null, "yolo": false }));
    let invocation = fixture.invocation(Some(json!({ "model": "gpt-6.2-sol" })));
    let prepared = fixture.prepare(&target, &build_child_inputs(&sender, CallInputs::task(Some(&with), &call), &invocation));

    assert_eq!(prepared.effective_frontmatter["model"], json!("gpt-6.2-sol"));
    assert_eq!(tier(&prepared, &["model"]), Some(SourceTier::Invocation));
    assert_eq!(prepared.effective_frontmatter["yolo"], json!(false), "`with:` may supply a key the sender isolates");
    assert_eq!(tier(&prepared, &["yolo"]), Some(SourceTier::Input));

    let inherited_only = fixture.prepare(&target, &build_child_inputs(&sender, no_with(&call), &fixture.invocation(None)));
    assert_eq!(inherited_only.effective_frontmatter["model"], json!("child"), "the child's value outranks the sender's");
    assert_eq!(inherited_only.effective_frontmatter.get("yolo"), None, "the sender's isolated key stays with it");
}

#[test]
fn an_explicit_null_clears_the_key_so_only_a_fallback_fills_it() {
    let fixture = Fixture::new();
    let sender = fixture.sender("router", json!({ "agent": "claude", "model": "opus" }));
    let call = fixture.written_in("router");
    let with = object(json!({ "agent": null, "model": null }));
    let defaults: CallerInputRecords =
        [("agent".to_string(), CallerInputRecord::new(json!("codex"), fixture.written_in("router")))].into();
    let layers = build_child_inputs(
        &sender, CallInputs::lifecycle("proxy", Some(&with), &call).with_defaults(&defaults), &fixture.invocation(None),
    );

    let authored = fixture.source("authored.md", "---\nagent: gemini\nmodel: flash\n---\nBody.\n");
    let prepared = fixture.prepare(&authored, &layers);
    assert_eq!(prepared.effective_frontmatter["agent"], json!("codex"), "the authored and inherited agents are both masked");
    assert_eq!(tier(&prepared, &["agent"]), Some(SourceTier::DataDefault));
    assert_eq!(prepared.effective_frontmatter["model"], Value::Null, "no fallback: the cleared model stays cleared");
}

#[test]
fn a_fallback_the_sender_took_stays_a_fallback_and_an_equal_authored_value_is_live() {
    let fixture = Fixture::new();
    let call = fixture.written_in("");
    let target = fixture.source("target.md", "---\ndefault-values:\n  agent: gemini\n  extra: local\n---\nBody.\n");

    let took = fixture.prepared("took.md", "---\ndefault-values:\n  agent: codex\n---\nBody.\n");
    assert_eq!(took.effective_frontmatter["agent"], json!("codex"));
    assert_eq!(tier(&took, &["agent"]), Some(SourceTier::DataDefault));
    let layers = build_child_inputs(&DocumentInputSnapshot::from_prepared(&took), no_with(&call), &fixture.invocation(None));
    assert!(!layers.inherited.as_ref().unwrap().values.contains_key("agent"), "a taken fallback is no live value");
    assert!(layers.data_defaults.contains_key("agent"));
    let prepared = fixture.prepare(&target, &layers);
    assert_eq!(prepared.effective_frontmatter["agent"], json!("codex"), "the sender's declaration is nearer than the target's");
    assert_eq!(tier(&prepared, &["agent"]), Some(SourceTier::DataDefault));
    assert_eq!(prepared.effective_frontmatter["extra"], json!("local"), "the target's own declaration still applies below");

    let authored = fixture.prepared("authored.md", "---\nagent: codex\ndefault-values:\n  agent: codex\n---\nBody.\n");
    let layers = build_child_inputs(&DocumentInputSnapshot::from_prepared(&authored), no_with(&call), &fixture.invocation(None));
    assert_eq!(layers.inherited.as_ref().unwrap().values.get("agent"), Some(&json!("codex")));
    assert_eq!(tier(&fixture.prepare(&target, &layers), &["agent"]), Some(SourceTier::Inherited));
}

#[test]
fn fallbacks_settle_nearest_first_and_the_senders_isolation_filters_them() {
    let fixture = Fixture::new();
    let records = |folder: &str, values: Value| -> CallerInputRecords {
        object(values).into_iter().map(|(key, value)| (key, CallerInputRecord::new(value, fixture.written_in(folder)))).collect()
    };
    let call_defaults = records("call", json!({ "a": "call", "guarded": "call", "skipped": null }));
    let sender = fixture.sender("router", json!({}))
        .with_local_defaults(records("local", json!({ "a": "local", "b": "local", "skipped": "local" })))
        .with_received_defaults(records("far", json!({ "a": "far", "b": "far", "c": "far" })))
        .with_isolation(Arc::new(BTreeSet::from(["guarded".to_string()])));
    let call = fixture.written_in("call");
    let layers = build_child_inputs(
        &sender, CallInputs::task(None, &call).with_defaults(&call_defaults), &fixture.invocation(None),
    );

    let taken: Vec<(&str, &Value)> =
        layers.data_defaults.iter().map(|(key, record)| (key.as_str(), record.raw())).collect();
    assert_eq!(
        taken,
        [("a", &json!("call")), ("b", &json!("local")), ("c", &json!("far")), ("skipped", &json!("local"))],
        "a null entry is no candidate and never erases a farther one; the isolated key is filtered at every scope",
    );
    assert_eq!(layers.data_defaults["c"].origin().cwd(), fixture.root.join("far"));
}

#[test]
fn a_runtime_write_is_live_state_from_its_writer_even_at_the_same_value() {
    let fixture = Fixture::new();
    for folder in ["router", "writer"] {
        fixture.write(&format!("{folder}/spec.md"), folder);
    }
    let target = fixture.source("tasks/target.md", "---\n$schema:\n  spec: file\n---\nBody.\n");
    let call = fixture.written_in("router");
    let sender = fixture.sender("router", json!({ "spec": "./spec.md" })).with_runtime_write(
        "spec",
        json!("./spec.md"),
        darkmatter::markdown::compose::Supplier::lifecycle_set(Some("initialize")),
        fixture.written_in("writer"),
    );
    let prepared = fixture.prepare(&target, &build_child_inputs(&sender, no_with(&call), &fixture.invocation(None)));

    assert_eq!(prepared.effective_frontmatter["spec"], native(&fixture.root.join("writer/spec.md")));
    assert_eq!(tier(&prepared, &["spec"]), Some(SourceTier::Inherited));
    assert_eq!(
        prepared.value_winners.source_of("spec").unwrap().supplier(),
        &darkmatter::markdown::compose::Supplier::lifecycle_set(Some("initialize")),
        "the writer's supplier is carried unchanged",
    );
}

#[test]
fn a_whole_yaml_sender_isolates_what_the_registered_sequence_contract_isolates() {
    let fixture = Fixture::new();
    let registered = darkmatter::markdown::schemas::isolated_keys_in_json(
        &crate::composition::schema::shipped::formal_sequence_kind().json_schema,
    );
    assert!(registered.contains("sequence"), "the registered contract keeps the declaration with its document");
    let markdown = fixture.prepared("plain.md", "---\ntopic: auth\n---\nBody.\n");
    let mut yaml = markdown.clone();
    yaml.resolved_path = fixture.root.join("jobs.yaml");
    yaml.effective_frontmatter = json!({ "topic": "auth", "sequence": ["./a.md"], "index": 3 });

    let call = fixture.written_in("");
    let layers = build_child_inputs(&DocumentInputSnapshot::from_prepared(&yaml), no_with(&call), &fixture.invocation(None));
    let inherited = &layers.inherited.as_ref().unwrap().values;
    assert_eq!(inherited.get("topic"), Some(&json!("auth")));
    assert_eq!(inherited.get("index"), Some(&json!(3)), "an ordinary property is never filtered by its spelling");
    assert!(!inherited.contains_key("sequence"));
    assert!(registered.is_subset(DocumentInputSnapshot::from_prepared(&yaml).isolated_keys()));
    assert!(markdown.isolated_keys.is_subset(DocumentInputSnapshot::from_prepared(&yaml).isolated_keys()), "the document's own layers still apply");
}

#[test]
fn a_child_schema_marker_admits_the_value_and_blocks_it_on_the_next_call() {
    let fixture = Fixture::new();
    let call = fixture.written_in("");
    let child_source = fixture.source("child.md", "---\n$schema:\n  rank: number(isolated)\n---\n{{ rank }}\n");
    let sender = fixture.sender("", json!({ "rank": 2, "topic": "auth" }));
    let child = fixture.prepare(&child_source, &build_child_inputs(&sender, no_with(&call), &fixture.invocation(None)));
    assert_eq!(child.prompt.trim(), "2", "the receiving document's own marker does not block the value");
    assert!(child.isolated_keys.contains("rank"));

    let next = build_child_inputs(&DocumentInputSnapshot::from_prepared(&child), no_with(&call), &fixture.invocation(None));
    let inherited = &next.inherited.as_ref().unwrap().values;
    assert!(!inherited.contains_key("rank"), "it blocks the value on its own outgoing call");
    assert_eq!(inherited.get("topic"), Some(&json!("auth")));
}

#[test]
fn a_wrong_typed_inherited_value_fails_the_receiving_schema_with_its_registered_error() {
    let fixture = Fixture::new();
    let target = fixture.source("target.md", "---\n$schema:\n  rank: number(required)\n---\nBody.\n");
    let call = fixture.written_in("router");
    let prepare = |values: Value| {
        let layers = build_child_inputs(&fixture.sender("router", values), no_with(&call), &fixture.invocation(None));
        prepare_direct(&target, layers.apply_to(PrepareOptions::new(fixture.context.clone())))
    };
    assert_eq!(prepare(json!({ "rank": 2 })).expect("an inherited value satisfies a required property").effective_frontmatter["rank"], json!(2));
    let error = prepare(json!({ "rank": {"not": "a number"} })).expect_err("the receiving schema judges the winner");
    let rendered = format!("{error:?}");
    for evidence in ["SchemaValidationFailed", "code: TypeMismatch", "operation: \"parent\"", "line: None"] {
        assert!(rendered.contains(evidence), "`{evidence}` in {rendered}");
    }
}

#[test]
fn debug_output_of_every_transport_names_keys_and_never_values() {
    let fixture = Fixture::new();
    let call = fixture.written_in("router");
    let with = object(json!({ "token": "SECRET-with" }));
    let defaults: CallerInputRecords =
        [("fallback".to_string(), CallerInputRecord::new(json!("SECRET-default"), call.clone()))].into();
    let sender = fixture.sender("router", json!({ "password": "SECRET-live" })).with_local_defaults(defaults.clone());
    let invocation = fixture.invocation(Some(json!({ "key": "SECRET-setter" })));
    let call_inputs = CallInputs::lifecycle("prep", Some(&with), &call).with_defaults(&defaults);
    let layers = build_child_inputs(&sender, call_inputs, &invocation);

    let rendered = format!("{sender:?}\n{call_inputs:?}\n{invocation:?}\n{layers:?}\n{:?}", layers.inherited);
    assert!(!rendered.contains("SECRET"), "{rendered}");
    for key in ["password", "token", "fallback", "key"] {
        assert!(rendered.contains(key), "`{key}` is named: {rendered}");
    }
}
