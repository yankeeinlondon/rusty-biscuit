//! The keys an effective schema marks `isolated`
//! (`EffectiveSchema::isolated_keys`, `DarkmatterSchemas::isolated_keys_for`):
//! the sticky union of the baseline's, every matched trigger's, and the
//! document schema's. A layer that redeclares a key without the marker never
//! un-isolates it, whichever way the merge discards the lower declaration:
//! the document replacing a trigger's property, a template trigger resolving
//! without the properties a higher layer redeclares, or a registered host's
//! checked layer keeping one of two declarations. Phase projections and
//! YAML-document schemas keep the set.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeSource, DataRuntime};
use darkmatter::markdown::schemas::slots::SlotSession;
use darkmatter::markdown::schemas::{DarkmatterSchemas, darkmatter_baseline_isolated_keys};

use crate::host_fixtures::*;

const TRIGGER: &str = "schemas/control.trigger.yaml";

/// A trigger matching `topic: sandbox`, declaring `payload` (an indented
/// `$schema` body).
fn trigger(payload: &str) -> String {
    format!("kind: schema-trigger\nmatch:\n  topic: literal(sandbox; required)\n$schema:\n{payload}")
}

fn keys(names: &[&str]) -> BTreeSet<String> {
    names.iter().map(|name| (*name).to_string()).collect()
}

/// A canonical temp folder whose `schemas/` holds discovered triggers.
struct Case {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl Case {
    fn new(files: &[(&str, &str)]) -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        let case = Self { _temp: temp, root };
        for (name, text) in files {
            let path = case.root.join(name);
            std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
            std::fs::write(path, text).expect("write");
        }
        case
    }

    fn schemas(&self) -> DarkmatterSchemas {
        let context = FileResolutionContext::new(&self.root).with_env(HashMap::new());
        DarkmatterSchemas::new(context).with_trigger_discovery().expect("triggers")
    }

    fn document(&self, frontmatter: &str) -> Markdown {
        let path = self.root.join("doc.md");
        std::fs::write(&path, format!("---\n{frontmatter}---\n\nBody.\n")).expect("write");
        Markdown::try_from(path.as_path()).expect("document").with_source(ComposeSource::File(path))
    }
}

#[test]
fn a_document_redeclaring_a_trigger_control_without_the_marker_keeps_it_isolated() {
    let case = Case::new(&[(TRIGGER, &trigger("    control: string(isolated)\n    shared: string\n"))]);
    let schemas = case.schemas();
    let markdown = case.document("topic: sandbox\n$schema:\n    control: string\n    own: number(isolated)\n");
    let effective = schemas.effective_for(&markdown).expect("assembles").expect("a schema applies");
    // The merge replaced the trigger's declaration with the document's.
    assert!(effective.json_schema["properties"]["control"].get("x-darkmatter-isolated").is_none());
    assert_eq!(*effective.isolated_keys(), keys(&["control", "own"]));
    assert_eq!(*schemas.isolated_keys_for(&markdown), keys(&["control", "own"]));

    // A phase projection keeps the set.
    let projected = effective
        .validate_for_phase(&serde_json::json!({ "topic": "sandbox" }), simplified_schema::SchemaPhase::Launch)
        .expect("projects");
    assert!(projected.valid, "{:?}", projected.problems);

    // Control: an unmatched document layers nothing isolated.
    let unmatched = case.document("topic: other\n");
    assert!(schemas.effective_for(&unmatched).expect("assembles").is_none());
    assert!(schemas.isolated_keys_for(&unmatched).is_empty(), "no layer, no baseline, no key");
}

#[test]
fn a_template_trigger_keeps_the_isolated_control_the_document_redeclares() {
    let case = Case::new(&[
        ("schemas/types.yaml", "kind: schema\ntypes:\n    Person:\n        name: string(required)\n"),
        (TRIGGER, &trigger("    control: string(isolated)\n    owner: \"{{ 'Person@./types.yaml' }}\"\n")),
    ]);
    let markdown = case.document("topic: sandbox\n$schema:\n    control: string\n");

    // Before any slot resolves, the set comes from the template.
    let pending = case.schemas();
    assert!(pending.effective_for(&markdown).is_err(), "the payload is pending without a session");
    assert_eq!(*pending.isolated_keys_for(&markdown), keys(&["control"]));

    // Resolved without the redeclared property, the trigger still isolates it.
    let session = SlotSession::new(DataRuntime::new()).with_run_grants([
        darkmatter::markdown::schemas::slots::grants::Grant {
            decision: darkmatter::markdown::schemas::slots::grants::GrantDecision::Allow,
            target: darkmatter::markdown::schemas::slots::grants::GrantTarget::File(case.root.join("schemas/types.yaml")),
            scope: darkmatter::markdown::schemas::slots::grants::GrantScope::Once,
        },
    ]);
    let resolved = case.schemas().with_slot_session(Arc::new(session));
    let effective = resolved.effective_for(&markdown).expect("resolves").expect("a schema applies");
    assert!(effective.json_schema["properties"]["control"].get("x-darkmatter-isolated").is_none());
    assert_eq!(*effective.isolated_keys(), keys(&["control"]));
}

#[test]
fn an_unresolvable_document_schema_still_isolates_the_trigger_controls() {
    let case = Case::new(&[(TRIGGER, &trigger("    control: string(isolated)\n"))]);
    let schemas = case.schemas();
    let markdown = case.document("topic: sandbox\n$schema: ./missing.yaml\n");
    assert!(schemas.effective_for(&markdown).is_err(), "the document schema does not resolve");
    assert_eq!(*schemas.isolated_keys_for(&markdown), keys(&["control"]));
}

#[test]
fn the_baseline_isolates_its_controls_and_a_baseline_only_document_shares_its_set() {
    let case = Case::new(&[]);
    let schemas = case.schemas().with_darkmatter_baseline_json_schema().expect("the baseline loads");
    let markdown = case.document("title: Notes\n");
    let effective = schemas.effective_for(&markdown).expect("assembles").expect("the baseline applies");
    assert_eq!(effective.isolated_keys(), darkmatter_baseline_isolated_keys().as_ref());
    assert!(Arc::ptr_eq(&effective.isolated_keys_shared(), darkmatter_baseline_isolated_keys()), "shared, not copied");
    assert!(Arc::ptr_eq(&schemas.isolated_keys_for(&markdown), darkmatter_baseline_isolated_keys()));

    let own = case.document("$schema:\n    title: string\n    secret: string(isolated)\n");
    let effective = schemas.effective_for(&own).expect("assembles").expect("a schema applies");
    let mut expected = darkmatter_baseline_isolated_keys().as_ref().clone();
    expected.insert("secret".to_string());
    assert_eq!(*effective.isolated_keys(), expected, "the baseline's keys, plus the document's");
    assert!(!effective.isolated_keys().contains("title"), "`title` stays inheritable");
}

const HOST: &str = "../host/darkmatter-host.yaml";

fn host_trigger(payload: &str) -> String {
    format!("kind: schema-trigger\nmatch:\n    team: string(required)\n$schema:\n{payload}")
}

#[test]
fn a_registered_host_keeps_the_isolation_of_the_declaration_its_checked_layer_drops() {
    let bundle = Bundle::acme()
        .with_file("schemas/a.yaml", &host_trigger("    agent: string(isolated)\n    plain: string\n"))
        .with_file("schemas/b.yaml", &host_trigger("    agent: enum(claude, codex; isolated)\n"));
    let fixture = Fixture::new();
    fixture.install_bundle("host", &bundle);
    let hosts = fixture.hosts(&[HOST]);
    assert!(hosts.diagnostics().is_empty(), "the bundle loads: {:#?}", hosts.diagnostics());
    let (markdown, context) = fixture.document(&fixture.context(), "work/doc.md", "---\nteam: core\n---\nBody.\n");
    let schemas = DarkmatterSchemas::new(context).with_registered_hosts(hosts);
    let effective = schemas.effective_for(&markdown).expect("the narrower declaration wins").expect("a schema applies");
    assert_eq!(*effective.isolated_keys(), keys(&["agent"]));
    assert_eq!(*schemas.isolated_keys_for(&markdown), keys(&["agent"]));
}
