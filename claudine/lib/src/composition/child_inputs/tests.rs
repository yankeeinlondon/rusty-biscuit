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

/// The spelling of a selected file outside any checkout: its absolute path,
/// with `/` separators on every platform.
fn spelled(path: &Path) -> Value {
    json!(biscuit_file::to_forward_slash_string(&path.components().collect::<PathBuf>()))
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
    assert_eq!(inputs["spec"], spelled(&fixture.root.join("router/spec.md")), "the required leaf is the router's file");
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

    assert_eq!(last.effective_frontmatter["spec"], spelled(&fixture.root.join("a/spec.md")));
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

/// The target of the null-setter cases: it authors `topic` and declares a
/// fallback for it; the sender holds a live `topic` too.
fn null_setter_layers(fixture: &Fixture, with: Option<&Map<String, Value>>, setters: Value) -> (ResolvedCompositionSource, CallerInputLayers) {
    let target = fixture.source("target.md", "---\ntopic: child\ndefault-values:\n  topic: fallback\n---\nBody.\n");
    let sender = fixture.sender("router", json!({ "topic": "parent" }));
    let call = fixture.written_in("router");
    let layers = build_child_inputs(&sender, CallInputs::task(with, &call), &fixture.invocation(Some(setters)));
    (target, layers)
}

#[test]
fn a_null_invocation_setter_masks_with_authored_and_inherited_values_and_leaves_the_fallback() {
    let fixture = Fixture::new();
    let with = object(json!({ "topic": "call" }));
    let (target, layers) = null_setter_layers(&fixture, Some(&with), json!({ "topic": null }));

    let prepared = fixture.prepare(&target, &layers);
    assert_eq!(prepared.effective_frontmatter["topic"], json!("fallback"));
    assert_eq!(layers.value_tiers.get("topic"), Some(&SourceTier::Invocation));
}

#[test]
fn a_null_invocation_setter_masks_the_childs_own_value_with_no_with() {
    let fixture = Fixture::new();
    let (target, layers) = null_setter_layers(&fixture, None, json!({ "topic": null }));

    assert_eq!(fixture.prepare(&target, &layers).effective_frontmatter["topic"], json!("fallback"));
}

#[test]
fn a_non_null_invocation_setter_still_outranks_with() {
    let fixture = Fixture::new();
    let with = object(json!({ "topic": "call" }));
    let (target, layers) = null_setter_layers(&fixture, Some(&with), json!({ "topic": "setter" }));

    assert_eq!(fixture.prepare(&target, &layers).effective_frontmatter["topic"], json!("setter"));
}

#[test]
fn a_null_with_value_without_a_setter_masks_and_leaves_the_fallback() {
    let fixture = Fixture::new();
    let with = object(json!({ "topic": null }));
    let (target, layers) = null_setter_layers(&fixture, Some(&with), json!({}));

    assert_eq!(fixture.prepare(&target, &layers).effective_frontmatter["topic"], json!("fallback"));
}

/// Layers a builder made carry the null setter at the invocation tier, so a
/// handoff that recovers the invocation from them clears the key again.
#[test]
fn a_null_setter_is_recovered_from_built_layers_and_clears_the_next_call() {
    let fixture = Fixture::new();
    let (target, mut layers) = null_setter_layers(&fixture, None, json!({ "topic": null }));
    layers.invocation = None;

    let recovered = InvocationInputLayers::from_layers(&layers);
    assert_eq!(recovered.overrides.values().get("topic"), Some(&Value::Null));

    let sender = fixture.sender("router", json!({ "topic": "parent" }));
    let with = object(json!({ "topic": "call" }));
    let call = fixture.written_in("router");
    let next = build_child_inputs(&sender, CallInputs::task(Some(&with), &call), &recovered);
    assert_eq!(fixture.prepare(&target, &next).effective_frontmatter["topic"], json!("fallback"));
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

    assert_eq!(prepared.effective_frontmatter["spec"], spelled(&fixture.root.join("writer/spec.md")));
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

#[test]
fn equal_values_from_two_senders_resolve_beside_each_sender() {
    let fixture = Fixture::new();
    for folder in ["one", "two", "tasks"] {
        fixture.write(&format!("{folder}/spec.md"), folder);
    }
    let target = fixture.source("tasks/target.md", "---\n$schema:\n  spec: file\n---\nBody.\n");
    for folder in ["one", "two"] {
        let call = fixture.written_in(folder);
        let sender = fixture.sender(folder, json!({ "spec": "./spec.md" }));
        let prepared = fixture.prepare(&target, &build_child_inputs(&sender, no_with(&call), &fixture.invocation(None)));
        assert_eq!(prepared.effective_frontmatter["spec"], spelled(&fixture.root.join(folder).join("spec.md")), "{folder}");
        assert_eq!(folder_of(&prepared, &["spec"]), fixture.root.join(folder), "{folder}");
    }
}

/// The router hands `tasks/target.md` a plain string. The leaf that target
/// includes is the first document whose schema reads it as a file.
fn target_including_a_file_typed_leaf(fixture: &Fixture, leaf_type: &str) -> ResolvedCompositionSource {
    fixture.write("leaf/leaf.md", &format!("---\n$schema:\n  spec: {leaf_type}\n  own: file\nown: ./spec.md\n---\n::file {{{{ spec }}}}\n\n::file {{{{ own }}}}\n"));
    fixture.source("tasks/target.md", "Target {{ spec }}.\n\n::file ../leaf/leaf.md\n")
}

#[test]
fn a_leaf_the_called_document_includes_reads_an_inherited_file_beside_the_caller() {
    let fixture = Fixture::new();
    for folder in ["router", "tasks", "leaf"] {
        fixture.write(&format!("{folder}/spec.md"), &format!("from-{folder}"));
    }
    let target = target_including_a_file_typed_leaf(&fixture, "file");
    let call = fixture.written_in("router");
    let sender = fixture.sender("router", json!({ "spec": "./spec.md" }));
    let prepared = fixture.prepare(&target, &build_child_inputs(&sender, no_with(&call), &fixture.invocation(None)));

    assert_eq!(prepared.effective_frontmatter["spec"], json!("./spec.md"), "untyped in the called document, it is carried as written");
    assert!(prepared.prompt.contains("Target ./spec.md."), "{}", prepared.prompt);
    assert!(prepared.prompt.contains("from-router"), "the leaf reads the caller's file: {}", prepared.prompt);
    assert!(prepared.prompt.contains("from-leaf"), "the leaf's own value resolves beside the leaf: {}", prepared.prompt);
    assert!(!prepared.prompt.contains("from-tasks"), "{}", prepared.prompt);
}

/// Asserts `detail` is the missing-file reference detail for `./absent.md`
/// looked up in the router's folder.
fn assert_missing_beside_the_router(fixture: &Fixture, detail: &Value) {
    assert_eq!(detail["reason"], json!("invalid_file_reference"), "{detail}");
    assert_eq!(detail["property"], json!("/spec"), "{detail}");
    assert_eq!(detail["reference"], json!("./absent.md"), "{detail}");
    assert_eq!(detail["failure"], json!("no-match"), "{detail}");
    let base = detail["resolution"]["base_dir"].as_str().unwrap_or_else(|| panic!("a base directory: {detail}"));
    assert_eq!(biscuit_file::canonicalize_simplified(Path::new(base)).unwrap(), fixture.root.join("router"), "{detail}");
}

/// The receiving document's own schema refuses the call; a leaf it includes
/// is skipped with the same typed record. Both name the router's folder, and
/// neither finds the decoy beside the document that read the value.
#[test]
fn a_missing_inherited_file_is_the_typed_reference_error_naming_the_callers_folder() {
    let fixture = Fixture::new();
    for folder in ["router", "tasks", "leaf"] {
        fixture.write(&format!("{folder}/spec.md"), &format!("from-{folder}"));
    }
    fixture.write("tasks/absent.md", "a decoy beside the called document");
    fixture.write("leaf/absent.md", "a decoy beside the leaf");
    let call = fixture.written_in("router");
    let prepare = |target: &ResolvedCompositionSource, spec: &str| {
        let layers = build_child_inputs(&fixture.sender("router", json!({ "spec": spec })), no_with(&call), &fixture.invocation(None));
        prepare_direct(target, layers.apply_to(PrepareOptions::new(fixture.context.clone())))
    };

    let direct = fixture.source("tasks/direct.md", "---\n$schema:\n  spec: file(eager)\n---\nBody.\n");
    let error = prepare(&direct, "./absent.md").expect_err("the caller's folder has no such file");
    let occurrence = error.user_event_occurrence().unwrap_or_else(|| panic!("a classified failure: {error:?}")).finished();
    assert_eq!(occurrence.facts().classification.as_str(), "parameters/missing-file");
    assert_missing_beside_the_router(&fixture, occurrence.facts().detail());
    prepare(&direct, "./spec.md").expect("the control: a file the caller's folder holds");

    let through_a_leaf = target_including_a_file_typed_leaf(&fixture, "file(eager)");
    let prepared = prepare(&through_a_leaf, "./absent.md").expect("a skipped inclusion is tolerated");
    let records = darkmatter::markdown::compose::report_diagnostics::warning_diagnostics(&prepared.warnings);
    let [record] = records.as_slice() else { panic!("one skipped inclusion: {records:?}") };
    let occurrence = record.event.occurrence().expect("a classified record");
    assert_eq!(occurrence.facts().classification.as_str(), "parameters/missing-file");
    assert_missing_beside_the_router(&fixture, occurrence.facts().detail());
    let control = prepare(&through_a_leaf, "./spec.md").expect("the control prepares");
    assert!(control.warnings.is_empty() && control.prompt.contains("from-router"), "{:?}\n{}", control.warnings, control.prompt);
}

/// Only `echo authored` is permitted and no handler can approve more, so the
/// audit fails if it scans the inherited command text.
#[test]
fn an_authored_leaf_is_interpolated_and_shell_scanned_while_inherited_text_stays_data() {
    let fixture = Fixture::new();
    let home = TempDir::new().expect("home");
    fixture.write("tasks/leaf.md", "leaf={{ note }}|{{ command }}\n");
    let target = fixture.source(
        "tasks/target.md",
        "---\nown: \"{{ 1 + 1 }}\"\nrun: \"$(echo authored)\"\nmap:\n  written: \"{{ 2 + 2 }}\"\n---\ntarget={{ own }}|{{ run }}|{{ map.written }}|{{ map.taken }}|{{ note }}|{{ command }}\n\n::file ./leaf.md\n",
    );
    let sender = fixture.sender("router", json!({
        "note": "{{ 1 + 1 }}", "command": "$(echo inherited)", "own": "$(echo shadowed)",
        "map": {"taken": "{{ 3 + 3 }}", "written": "$(echo shadowed)"},
    }));
    let call = fixture.written_in("router");
    let layers = build_child_inputs(&sender, no_with(&call), &fixture.invocation(None));
    let mut options = layers.apply_to(PrepareOptions::new(fixture.context.clone()));
    let approval = crate::harness::ShellApprovalOptions {
        permissions: crate::harness::shell::test_support::user_permissions(home.path(), &["exact echo authored"]),
        ..Default::default()
    };

    let approved = crate::composition::approve_document_shell(&target, &options, &approval, crate::composition::CompositionMode::ChainedDocument)
        .expect("the audit meets only the document's own command")
        .approved_commands;
    assert!(approved.contains_exact("echo authored"), "{approved:?}");
    for inherited in ["echo inherited", "echo shadowed"] {
        assert!(!approved.contains_exact(inherited), "{approved:?}");
    }

    options.pre_approved_commands = Some(approved);
    let prepared = prepare_direct(&target, options).expect("the child prepares");
    assert!(prepared.prompt.contains("target=2|authored|4|{{ 3 + 3 }}|{{ 1 + 1 }}|$(echo inherited)"), "{}", prepared.prompt);
    assert!(prepared.prompt.contains("leaf={{ 1 + 1 }}|$(echo inherited)"), "the included leaf reads them as data too: {}", prepared.prompt);
}

/// A sequence scope in `child/` the router in `router/` called: what the
/// scope received, and the snapshot its next call sends from, built from the
/// scope's state and its own `authored` frontmatter.
mod scope_snapshots {
    use super::*;

    const LEAF: &str = "---\n$schema:\n  inputs:\n    spec: file\n    notes: file\n  source-file: file\n  agent: string\n---\nBody.\n";

    fn fixture() -> Fixture {
        let fixture = Fixture::new();
        for folder in ["router", "child", "leaf"] {
            fixture.write(&format!("{folder}/spec.md"), folder);
            fixture.write(&format!("{folder}/notes.md"), folder);
        }
        fixture
    }

    /// The layers the router's call with `with` handed the scope, the
    /// router holding `router` and declaring `defaults` as its fallbacks.
    fn received(fixture: &Fixture, router: Value, with: Option<&Map<String, Value>>, defaults: Value) -> CallerInputLayers {
        let defaults: CallerInputRecords = object(defaults).into_iter()
            .map(|(key, value)| (key, CallerInputRecord::new(value, fixture.written_in("router"))))
            .collect();
        let sender = fixture.sender("router", router).with_local_defaults(defaults);
        let call = fixture.written_in("router");
        build_child_inputs(&sender, CallInputs::task(with, &call), &fixture.invocation(None))
    }

    /// The leaf prepared from the scope's snapshot over `state`.
    fn leaf(fixture: &Fixture, received: &CallerInputLayers, authored: Value, state: Value) -> PreparedComposition {
        let authored = object(authored);
        let snapshot = DocumentInputSnapshot::of_state(object(state), fixture.written_in("child"), Some(received), Some(&authored));
        let call = fixture.written_in("child");
        let layers = build_child_inputs(&snapshot, CallInputs::task(None, &call), &fixture.invocation(None));
        fixture.prepare(&fixture.source("leaf/leaf.md", LEAF), &layers)
    }

    fn file_of(fixture: &Fixture, prepared: &PreparedComposition, pointer: &str) -> String {
        let path = prepared.effective_frontmatter.pointer(pointer).and_then(Value::as_str).expect("a resolved path");
        fs::read_to_string(fixture.root.join("leaf").join(path)).expect("the resolved file")
    }

    #[test]
    fn a_leaf_the_scope_adds_to_an_inherited_mapping_leaves_the_inherited_leaf_its_supplier() {
        let fixture = fixture();
        let received = received(&fixture, json!({ "inputs": {"spec": "./spec.md"} }), None, json!({}));
        let prepared = leaf(
            &fixture, &received,
            json!({ "inputs": {"notes": "./notes.md"} }),
            json!({ "inputs": {"spec": "./spec.md", "notes": "./notes.md"} }),
        );
        assert_eq!(file_of(&fixture, &prepared, "/inputs/spec"), "router", "the router supplied the spec leaf");
        assert_eq!(file_of(&fixture, &prepared, "/inputs/notes"), "child", "the scope wrote the notes leaf");
    }

    #[test]
    fn a_scalar_the_scope_writes_equal_to_the_one_it_received_is_its_own() {
        let fixture = fixture();
        let received = received(&fixture, json!({ "source-file": "./spec.md" }), None, json!({}));
        let state = json!({ "source-file": "./spec.md" });
        let own = leaf(&fixture, &received, state.clone(), state.clone());
        assert_eq!(file_of(&fixture, &own, "/source-file"), "child");
        let left = leaf(&fixture, &received, json!({}), state);
        assert_eq!(file_of(&fixture, &left, "/source-file"), "router", "a value the scope did not write keeps its sender");
    }

    #[test]
    fn a_with_value_outranks_the_scopes_own_equal_value() {
        let fixture = fixture();
        let with = object(json!({ "source-file": "./spec.md" }));
        let received = received(&fixture, json!({}), Some(&with), json!({}));
        let state = json!({ "source-file": "./spec.md" });
        let prepared = leaf(&fixture, &received, state.clone(), state);
        assert_eq!(file_of(&fixture, &prepared, "/source-file"), "router", "the call's `with:` won the scope's own value");
        assert_eq!(folder_of(&prepared, &["source-file"]), fixture.root.join("router"));
    }

    #[test]
    fn a_received_fallback_the_scope_also_writes_is_live_and_one_it_only_took_stays_a_fallback() {
        let fixture = fixture();
        let received = received(&fixture, json!({}), None, json!({ "agent": "codex" }));
        let state = json!({ "agent": "codex" });
        let authored = leaf(&fixture, &received, state.clone(), state.clone());
        assert_eq!(tier(&authored, &["agent"]), Some(SourceTier::Inherited), "the scope wrote the value itself");
        let took = leaf(&fixture, &received, json!({}), state);
        assert_eq!(tier(&took, &["agent"]), Some(SourceTier::DataDefault), "a fallback the scope only took stays one");
    }

    #[test]
    fn the_scopes_own_default_values_entry_is_a_fallback_only_where_the_scope_left_the_key() {
        let fixture = fixture();
        let received = received(&fixture, json!({}), None, json!({}));
        let declared = json!({ "default-values": {"agent": "codex"} });
        let mut written = declared.clone();
        written["agent"] = json!("codex");
        let authored = leaf(&fixture, &received, written.clone(), written.clone());
        assert_eq!(tier(&authored, &["agent"]), Some(SourceTier::Inherited));
        let took = leaf(&fixture, &received, declared, written);
        assert_eq!(tier(&took, &["agent"]), Some(SourceTier::DataDefault));
    }
}
