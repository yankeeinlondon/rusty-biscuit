//! Claudine's shipped artifact (`claudine::composition::schema::shipped`):
//! the checked-in prepared form of its registered trigger payloads, host
//! catalog, and YAML kinds.
//!
//! The reader under test is Claudine's payload loader ([`Registry::load_over`]
//! over the shared `simplified_schema::shipped` decoder, whose document and
//! header matrices simplified-schema's suite covers). Invalid data is
//! refused with a `FallbackReason` and a JSON pointer, and a refused view
//! prepares from the compiled text with results equal to the accepted
//! artifact's. A refusal at load (layout, header, or payload member list)
//! refuses the whole artifact: no entry is served and every view falls back.
//! A section or pool refused on first read refuses only the views that read
//! it; the other views still serve. Listed exception: a `null` catalog
//! `description` is a valid record (`None`), while an absent one is
//! malformed.
//!
//! Every row edits the checked-in artifact (which `shipped_artifact_is_fresh`
//! proves current) in memory; nothing here writes a repository file or a
//! production registry. Every schema context is built inside a temporary
//! directory, never the process CWD.

use std::collections::HashMap;
use std::sync::OnceLock;

use biscuit_file::{FileResolutionContext, canonicalize_simplified};
use std::sync::Arc;

use claudine::composition::registration::{FileKind, PublishedFile, RegistrationInventory};
use claudine::composition::schema::bundle::{self, CLAUDINE_TRIGGER_FILES};
use claudine::composition::schema::shipped::{self, FreshClaudine, Registry};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context};
use darkmatter::markdown::schemas::catalog::GlobalCatalog;
use darkmatter::markdown::schemas::shipped::FreshDarkmatter;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};
use darkmatter::config::registration::RegisteredHosts;
use serde_json::{Value, json};
use simplified_schema::embedded::EmbeddedDocument;
use simplified_schema::shipped::{self as mechanism, DependencyFingerprint, Digest, FallbackReason, FreshLower, LowerArtifact};
use simplified_schema::simplified::{DefKey, DefinitionTable};

#[path = "../../examples/shipped_schemas.rs"]
#[allow(dead_code)]
mod generator;

/// The checked-in artifact, as the library embeds it.
const CHECKED_IN: &[u8] = include_bytes!("../../generated/shipped.json");

/// The checked-in lifecycle artifact the generator checks beside it.
const CHECKED_IN_LIFECYCLE: &[u8] = include_bytes!("../../generated/globals.lifecycle.json");

/// One fresh generation of all three artifacts per test process. The lower
/// artifacts are generated without a process cache; Claudine's payload
/// preparation reads the lower process registries.
fn fresh() -> &'static (FreshLower, FreshDarkmatter, FreshClaudine) {
    static FRESH: OnceLock<(FreshLower, FreshDarkmatter, FreshClaudine)> = OnceLock::new();
    FRESH.get_or_init(|| {
        let lower = FreshLower::prepare().expect("the library's sources generate");
        let darkmatter = FreshDarkmatter::prepare(&lower).expect("Darkmatter's sources generate");
        let claudine = FreshClaudine::prepare(&lower, &darkmatter).expect("Claudine's sources generate");
        (lower, darkmatter, claudine)
    })
}

/// The process's current lower artifacts as dependencies, in
/// [`Registry::load_over`] order.
fn current_lowers() -> [LowerArtifact; 2] {
    [
        simplified_schema::shipped::registry::registry().as_dependency(),
        darkmatter::markdown::schemas::shipped::registry().as_dependency(),
    ]
}

fn checked_in_value() -> Value {
    // Parsed once per test process: the artifact is 2.4 MB.
    static VALUE: OnceLock<Value> = OnceLock::new();
    VALUE.get_or_init(|| serde_json::from_slice(CHECKED_IN).expect("the artifact is JSON")).clone()
}

/// `value` in the artifact layout: the header pretty-printed, each payload
/// member compact on its own line.
fn encode(value: &Value) -> Vec<u8> {
    let mut text = format!("{{\n\"header\": {},\n\"payload\": {{\n", serde_json::to_string_pretty(&value["header"]).unwrap());
    let members: Vec<String> = value["payload"]
        .as_object()
        .expect("an object payload")
        .iter()
        .map(|(key, member)| format!("{}:{}", serde_json::to_string(key).unwrap(), serde_json::to_string(member).unwrap()))
        .collect();
    text.push_str(&members.join(",\n"));
    text.push_str("\n}\n}\n");
    text.into_bytes()
}

/// Compact JSON of a served or prepared value, for order-sensitive equality.
fn compact<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("serializable")
}

fn edited(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value = checked_in_value();
    edit(&mut value);
    encode(&value)
}

/// A resolution context inside a temporary directory, with a fixture home
/// and an empty environment: no disk schema root exists.
struct Bare {
    _dir: tempfile::TempDir,
    context: FileResolutionContext,
}

impl Bare {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let root = canonicalize_simplified(dir.path()).expect("canonical temp dir");
        std::fs::create_dir_all(root.join("work")).expect("work dir");
        std::fs::create_dir_all(root.join("home")).expect("home dir");
        let snapshot =
            RequestSnapshot::new(root.join("work")).with_home(Some(root.join("home"))).with_env(HashMap::new());
        let context = build_resolution_context(&snapshot).expect("fixture context");
        Self { _dir: dir, context }
    }

    /// The effective schema of an in-memory document holding `frontmatter`,
    /// with `hosts` as the only trigger source.
    fn effective(&self, hosts: Arc<RegisteredHosts>, frontmatter: &str) -> EffectiveSchema {
        let schemas = DarkmatterSchemas::new(self.context.clone())
            .with_registered_hosts(hosts)
            .with_trigger_discovery()
            .expect("no schema root exists");
        let markdown = Markdown::from(format!("---\n{frontmatter}\n---\nbody\n").as_str());
        schemas.effective_for(&markdown).expect("resolves").expect("a trigger applies")
    }
}

// ── Freshness and round trip ────────────────────────────────────────────────

#[test]
fn shipped_artifact_is_fresh() {
    // Freshly generates both lower artifacts and prepares every Claudine
    // source from text (through the lower process registries), and compares
    // the encoding byte for byte. The lower artifacts
    // are spelled for CI's test-input index, so regenerating either runs this
    // test.
    let _ = include_bytes!("../../../../simplified-schema/lib/generated/shipped.json");
    let _ = include_bytes!("../../../../darkmatter/lib/generated/shipped.json");
    // Every source the lower artifacts fingerprint: a lower text edit
    // changes Claudine's dependency digests even before it is regenerated.
    let _ = include_str!("../../../../content-policy/schemas/content-policy.yaml");
    let _ = include_str!("../../../../darkmatter/registration/ctx.yaml");
    let _ = include_str!("../../../../darkmatter/registration/current.yaml");
    let _ = include_str!("../../../../darkmatter/registration/env.yaml");
    let _ = include_str!("../../../../darkmatter/registration/err.yaml");
    let _ = include_str!("../../../../darkmatter/registration/fm.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/context-variables.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/error.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/fm.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/function-examples/as_line_separated.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/function-examples/as_ordered_list.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/function-examples/as_tsv.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/function-examples/as_unordered_list.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/functions.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/lifecycle.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/md-lifecycle.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/mutations.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/style.yaml");
    let _ = include_str!("../../../../darkmatter/registration/partials/timing.yaml");
    let _ = include_str!("../../../../darkmatter/registration/timing.yaml");
    let _ = include_str!("../../../../simplified-schema/schemas/schema-trigger.yaml");
    let _ = include_str!("../../../../simplified-schema/schemas/schema.yaml");
    let _ = include_str!("../../../../simplified-schema/schemas/yaml-schema.yaml");
    // The other packages' code whose behavior decides Claudine's bytes
    // (declared as `source-inputs` in Claudine's manifest): parsing,
    // admission, resolution, lowering, encoding, and the canonical digests
    // the trigger payload records store. Code that changes only Darkmatter's
    // artifact is not listed: its regenerated artifact, spelled above, runs
    // this test.
    let _ = include_str!("../../../../biscuit-hash/lib/src/json.rs");
    let _ = include_str!("../../../../biscuit-hash/lib/src/xx.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/config/registration.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/config/registration/bundle.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/config/registration/manifest.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/config/registration/namespaces.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/markdown/schemas/catalog.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/markdown/schemas/embedded.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/markdown/schemas/resolve.rs");
    let _ = include_str!("../../../../darkmatter/lib/src/markdown/schemas/shipped.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/embedded.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/envelope.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/file_match.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/format.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/numeric.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/numeric/ingress.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve/bundle.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve/graph.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve/presentation.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve/recursive.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve/recursive/substitute.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/shipped/mod.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/shipped/records.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/shipped/wire.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/shipped/wire_support.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/convert.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/definitions.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/grammar.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/mod.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/query.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/source.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/standalone.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/types.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/yaml_scalar.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/triggers/assemble.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/triggers/envelope.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/triggers/grammar.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/triggers/prepared.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/validate.rs");
    let checked_in = include_bytes!("../../generated/shipped.json");
    let fresh = shipped::generate().expect("fresh generation");
    if let Err(stale) = mechanism::check_fresh(checked_in, &fresh, shipped::ARTIFACT_PATH, shipped::REGENERATE_COMMAND) {
        panic!("{stale}");
    }
}

#[test]
fn the_checked_in_artifact_round_trips_to_fresh_preparation_in_order() {
    let prepared = shipped::prepare_payload(&fresh().0).expect("fresh preparation");
    let registry = Registry::load(Some(CHECKED_IN));
    assert_eq!(registry.check_all(), Ok(()));
    // Each served view equals the complete record it was pooled from.
    // `Value` and map equality ignore order; the compact encoding does not.
    for record in &prepared.registered {
        let served = registry.registered_payload(&record.path);
        let Some(expected) = &record.payload else {
            assert!(served.is_none(), "`{}` is matcher-only", record.path);
            continue;
        };
        let served = served.unwrap_or_else(|| panic!("`{}` is served", record.path));
        assert_eq!(compact(&*served.json_schema), compact(&expected.json_schema), "{}", record.path);
        assert_eq!(compact(&*served.definitions), compact(&expected.definitions), "{}", record.path);
        assert_eq!(root_keys(&served.json_schema), root_keys(&expected.json_schema), "{}", record.path);
        // Allocation order, and every generated key naming its own identity.
        assert_eq!(allocation(&served.definitions), allocation(&expected.definitions), "{}", record.path);
        for (key, definition) in expected.definitions.iter() {
            assert_eq!(served.definitions.key_for_json(&definition.json_key), Some(key), "{}: {}", record.path, definition.json_key);
        }
        // The root `$defs` is emitted in allocation order.
        let emitted: Vec<&String> = served.json_schema["$defs"].as_object().map(|defs| defs.keys().collect()).unwrap_or_default();
        let allocated: Vec<&String> = served.definitions.iter().map(|(_, definition)| &definition.json_key).collect();
        assert_eq!(emitted, allocated, "{}", record.path);
        assert_eq!(served.shape.as_deref(), expected.shape.as_ref(), "{}", record.path);
        assert_eq!(compact(&served.shape.as_deref()), compact(&expected.shape.as_ref()), "{}", record.path);
        assert_eq!(served.union_arms.as_deref(), expected.union_arms.as_deref(), "{}", record.path);
        assert_eq!(compact(&served.union_arms.as_deref()), compact(&expected.union_arms.as_deref()), "{}", record.path);
        assert_eq!(Some(expected.digest.digest().unwrap()), served.digest, "{}", record.path);
        // Provenance is served as native paths built from the portable segments.
        let default_files: simplified_schema::resolve::DefaultFiles =
            expected.default_files.iter().map(|entry| (entry.property.clone(), entry.file.split('/').collect())).collect();
        assert_eq!(served.default_files, default_files, "{}", record.path);
    }
    let kinds = registry.kinds();
    assert_eq!(kinds.len(), prepared.kind_definitions.len());
    for (served, expected) in kinds.iter().zip(&prepared.kind_definitions) {
        assert_eq!((&served.path, &served.kinds), (&expected.path, &expected.kinds));
        assert_eq!(compact(&*served.json_schema), compact(&expected.json_schema), "{}", expected.path);
        assert_eq!(root_keys(&served.json_schema), root_keys(&expected.json_schema), "{}", expected.path);
    }

    let globals: Vec<&str> = registry.globals().globals().map(|global| global.name()).collect();
    assert_eq!(globals, ["group", "loop", "seq"]);
    assert_eq!(
        registry.globals(),
        &GlobalCatalog::from_host_record(prepared.globals.clone(), claudine::composition::schema::globals::CLAUDINE_GLOBALS)
            .unwrap()
    );
    assert_eq!(globals_view(&registry), compact(&prepared.globals));
    let served = registry.registered().expect("the registered section is accepted");
    assert_eq!(served.len(), CLAUDINE_TRIGGER_FILES.len());
    let paths: Vec<&str> = prepared.registered.iter().map(|record| record.path.as_str()).collect();
    let expected: Vec<String> = CLAUDINE_TRIGGER_FILES.iter().map(|file| format!("schemas/{file}")).collect();
    assert_eq!(paths, expected, "records keep the inventory's trigger order");
}

/// The member names of a JSON object, in order.
fn root_keys(value: &Value) -> Vec<String> {
    value.as_object().expect("an object schema").keys().cloned().collect()
}

/// Every typed definition's identity and generated key, in allocation order.
fn allocation(table: &DefinitionTable) -> Vec<(DefKey, String)> {
    table.iter().map(|(key, definition)| (key.clone(), definition.json_key.clone())).collect()
}

/// Every value under a `name` member anywhere inside `value`.
fn members_named<'a>(value: &'a Value, name: &str, found: &mut Vec<&'a Value>) {
    match value {
        Value::Object(map) => {
            for (key, member) in map {
                if key == name {
                    found.push(member);
                }
                members_named(member, name, found);
            }
        }
        Value::Array(items) => items.iter().for_each(|item| members_named(item, name, found)),
        _ => {}
    }
}

/// The round-trip test's typed shape and arm comparisons need `compact`:
/// `SchemaShape` equality ignores property order, so a reordered shape or
/// arm compares equal and only its compact encoding differs.
#[test]
fn a_reordered_typed_shape_or_arm_fails_only_the_compact_comparison() {
    let registry = Registry::load(Some(CHECKED_IN));
    let swapped = |shape: &simplified_schema::simplified::SchemaShape| {
        assert!(shape.properties.len() >= 2, "two properties to swap: {shape:?}");
        let mut reordered = shape.clone();
        reordered.properties.swap_indices(0, 1);
        assert_eq!(&reordered, shape, "map equality ignores the swap");
        assert_ne!(compact(&reordered), compact(shape), "the compact encoding sees the swap");
    };

    let object = registry.registered_payload("schemas/composition.yaml").expect("the payload is served");
    swapped(object.shape.as_deref().expect("an object shape"));

    let union = registry.registered_payload("schemas/inline-composition.yaml").expect("the payload is served");
    let arms = union.union_arms.as_deref().expect("root-union arms");
    swapped(&arms[0]);
    let mut reordered = arms.to_vec();
    reordered[0].properties.swap_indices(0, 1);
    assert_eq!(reordered.as_slice(), arms, "arm-list equality ignores the swap");
    assert_ne!(compact(&reordered), compact(arms), "the compact arm list sees the swap");
}

#[test]
fn the_inline_composition_union_keeps_its_arms_and_recursive_definitions() {
    let registry = Registry::load(Some(CHECKED_IN));
    let served = registry.registered_payload("schemas/inline-composition.yaml").expect("the payload is served");
    assert!(served.shape.is_none(), "a root union records arms, not a shape");
    let arms = served.union_arms.as_deref().expect("two arms");
    assert_eq!(arms.len(), 2);
    let lowered = served.json_schema["anyOf"].as_array().expect("a root union");
    assert_eq!(lowered.len(), 2);
    for (arm, lowered) in arms.iter().zip(lowered) {
        for key in ["prompt", "sections"] {
            assert!(arm.properties.contains_key(key), "each arm declares `{key}`: {arm:?}");
            assert!(lowered["properties"].get(key).is_some(), "each lowered arm declares `{key}`");
        }
    }

    // `branch-stack` (a `then`/`else` body) and `item` reach each other:
    // every `$ref` they hold names a definition of the same root schema, and
    // `branch-stack` names `item`. A stack root is written inline at each
    // event, so it is no definition.
    let defs = served.json_schema["$defs"].as_object().expect("a restored `$defs`");
    for name in ["branch-stack", "item"] {
        let mut refs = Vec::new();
        members_named(&defs[name], "$ref", &mut refs);
        assert!(!refs.is_empty(), "`{name}` refers to other definitions");
        for target in refs {
            let target = target.as_str().and_then(|target| target.strip_prefix("#/$defs/")).expect("a local `$defs` reference");
            assert!(defs.contains_key(target), "`{name}` names `{target}`, which this schema defines");
        }
    }
    assert!(!defs.contains_key("stack"), "a stack root is inlined at its events");
    let mut stack_refs = Vec::new();
    members_named(&defs["branch-stack"], "$ref", &mut stack_refs);
    assert!(stack_refs.contains(&&json!("#/$defs/item")), "`branch-stack` recurses through `item`");

    // The typed table: the same two definitions, each `Ref` a key of the same table.
    let table = &served.definitions;
    for name in ["branch-stack", "item"] {
        let key = table.key_for_json(name).unwrap_or_else(|| panic!("`{name}` is allocated"));
        let body = serde_json::to_value(&table.get(key).expect("stored").body).unwrap();
        let mut refs = Vec::new();
        members_named(&body, "Ref", &mut refs);
        assert!(!refs.is_empty(), "`{name}` refers to other definitions");
        for target in refs {
            let target: DefKey = serde_json::from_value(target.clone()).expect("a definition key");
            assert!(table.get(&target).is_some(), "`{name}` names `{}`, which this table stores", target.name);
        }
    }
    let item = table.key_for_json("item").unwrap().clone();
    let stack_body = serde_json::to_value(&table.get(table.key_for_json("branch-stack").unwrap()).unwrap().body).unwrap();
    let mut refs = Vec::new();
    members_named(&stack_body, "Ref", &mut refs);
    assert!(refs.iter().any(|target| serde_json::from_value::<DefKey>((*target).clone()).unwrap() == item));
}

// ── Pool fixtures ───────────────────────────────────────────────────────────

/// The pool key of `pair`: the digest of its compact bytes, which are the
/// bytes [`encode`] writes for it.
fn digest_of(pair: &Value) -> String {
    Digest::of(compact(pair).as_bytes()).to_string()
}

/// Adds `pair` to `pool` under its own digest and returns that digest.
fn intern(value: &mut Value, pool: &str, pair: Value) -> String {
    let digest = digest_of(&pair);
    value["payload"][pool].as_object_mut().expect("a pool object").insert(digest.clone(), pair);
    digest
}

/// Replaces the entry `digest` of `pool` with `pair` under `pair`'s own
/// digest, so its fingerprint stays valid, and returns that digest.
fn rekey(value: &mut Value, pool: &str, digest: &str, pair: Value) -> String {
    value["payload"][pool].as_object_mut().expect("a pool object").shift_remove(digest).expect("the entry exists");
    intern(value, pool, pair)
}

/// The first entry of `pool`: its digest and pair.
fn first_entry(value: &Value, pool: &str) -> (String, Value) {
    let (digest, pair) = value["payload"][pool].as_object().expect("a pool object").iter().next().expect("a pool entry");
    (digest.clone(), pair.clone())
}

/// `pair` (a typed pool pair) with a body of its own: the same identity and
/// generated key, another description.
fn with_another_body(mut pair: Value) -> Value {
    let body = &mut pair[1]["body"];
    // A pooled body is a single atom or a union; edit its first atom either way.
    let atom = if body.get("Single").is_some() { &mut body["Single"] } else { &mut body["Union"][0] };
    atom["description"] = json!("a fixture body");
    pair
}

/// The JSON object `value` with its members in reverse order.
fn reversed(value: &Value) -> Value {
    Value::Object(value.as_object().expect("an object").iter().rev().map(|(key, member)| (key.clone(), member.clone())).collect())
}

/// The registered records holding a payload, by index.
fn payload_indices(value: &Value) -> Vec<usize> {
    let records = value["payload"]["registered"].as_array().unwrap();
    (0..records.len()).filter(|index| !records[*index]["payload"].is_null()).collect()
}

/// The first digest the list at `first` shares with the list at `second`,
/// and its position in `second`.
fn shared_digest(value: &Value, first: &str, second: &str) -> (String, usize) {
    let second = value.pointer(second).unwrap().as_array().unwrap();
    value.pointer(first).unwrap().as_array().unwrap().iter().find_map(|digest| {
        second.iter().position(|other| other == digest).map(|position| (digest.as_str().unwrap().to_string(), position))
    }).expect("both records name one pooled entry")
}

#[test]
fn records_sharing_an_identity_keep_their_own_bodies_and_member_orders() {
    let mut value = checked_in_value();
    let [first, second, absent, empty, ..] = payload_indices(&value)[..] else { panic!("four payload records") };
    let pool = |value: &Value, name: &str, digest: &str| value["payload"][name][digest].clone();
    let record = |index: usize| format!("/payload/registered/{index}/payload");

    // `second` names one identity with another body, and one `$defs` key
    // with the same body in another member order; `first` keeps both as
    // they were.
    let (typed_digest, typed_position) = shared_digest(&value, &format!("{}/definitions", record(first)), &format!("{}/definitions", record(second)));
    let variant_pair = with_another_body(pool(&value, "typed_definitions", &typed_digest));
    let variant = intern(&mut value, "typed_definitions", variant_pair);
    *value.pointer_mut(&format!("{}/definitions/{typed_position}", record(second))).unwrap() = json!(variant);

    let (json_digest, json_position) = shared_digest(&value, &format!("{}/json_schema/$defs", record(first)), &format!("{}/json_schema/$defs", record(second)));
    let original_pair = pool(&value, "json_schema_definitions", &json_digest);
    let reordered = json!([original_pair[0].clone(), reversed(&original_pair[1])]);
    assert_ne!(compact(&reordered), compact(&original_pair), "the body has members to reorder");
    let reordered_digest = intern(&mut value, "json_schema_definitions", reordered.clone());
    *value.pointer_mut(&format!("{}/json_schema/$defs/{json_position}", record(second))).unwrap() = json!(reordered_digest);

    // An absent root `$defs` and an empty typed list; an empty `$defs`; the
    // same for two kinds.
    value.pointer_mut(&format!("{}/json_schema", record(absent))).unwrap().as_object_mut().unwrap().shift_remove("$defs");
    *value.pointer_mut(&format!("{}/definitions", record(absent))).unwrap() = json!([]);
    *value.pointer_mut(&format!("{}/json_schema/$defs", record(empty))).unwrap() = json!([]);
    value["payload"]["kind_definitions"][0]["json_schema"].as_object_mut().unwrap().shift_remove("$defs");
    value["payload"]["kind_definitions"][1]["json_schema"]["$defs"] = json!([]);

    // Encoding, reading, and re-encoding the fixture are stable.
    let bytes = encode(&value);
    assert_eq!(encode(&serde_json::from_slice(&bytes).unwrap()), bytes);
    let registry = Registry::load(Some(&bytes));
    assert_eq!(registry.check_all(), Ok(()));
    let path = |index: usize| value["payload"]["registered"][index]["path"].as_str().unwrap().to_string();
    let served = |index: usize| registry.registered_payload(&path(index)).expect("served");
    let accepted = Registry::load(Some(CHECKED_IN));

    // `first` is unchanged; `second` holds its own copy in its own place.
    let (first_view, second_view) = (served(first), served(second));
    assert_eq!(compact(&*first_view.json_schema), compact(&*accepted.registered_payload(&path(first)).unwrap().json_schema));
    assert_eq!(compact(&*first_view.definitions), compact(&*accepted.registered_payload(&path(first)).unwrap().definitions));
    let typed_key: DefKey = serde_json::from_value(pool(&value, "typed_definitions", &typed_digest)[0].clone()).unwrap();
    let (first_body, second_body) = (first_view.definitions.get(&typed_key).unwrap(), second_view.definitions.get(&typed_key).unwrap());
    assert_eq!(compact(second_body), compact(&pool(&value, "typed_definitions", &variant)[1]));
    assert_ne!(first_body, second_body);
    assert_eq!(allocation(&second_view.definitions)[typed_position].0, typed_key, "the variant keeps its allocation position");
    let json_key = original_pair[0].as_str().unwrap();
    assert_eq!(compact(&first_view.json_schema["$defs"][json_key]), compact(&original_pair[1]));
    assert_eq!(compact(&second_view.json_schema["$defs"][json_key]), compact(&reordered[1]), "the member order is the record's own");
    let second_keys: Vec<&String> = second_view.json_schema["$defs"].as_object().unwrap().keys().collect();
    assert_eq!(second_keys[json_position], json_key, "the key keeps its position");

    // Absent stays absent, empty restores `{}`, and an empty list is an empty table.
    assert!(served(absent).json_schema.get("$defs").is_none());
    assert!(served(absent).definitions.is_empty());
    assert_eq!(served(empty).json_schema["$defs"], json!({}));
    assert!(registry.kinds()[0].json_schema.get("$defs").is_none());
    assert_eq!(registry.kinds()[1].json_schema["$defs"], json!({}));
    assert_eq!(compact(&registry.kinds()[2].json_schema["$defs"]), compact(&accepted.kinds()[2].json_schema["$defs"]));
}

/// The artifact with no record naming a pool entry: every registered
/// `definitions` is `[]`, and every root `$defs` alternately absent or `[]`.
fn without_pool_references(value: &mut Value) {
    for (position, index) in payload_indices(value).into_iter().enumerate() {
        let payload = &mut value["payload"]["registered"][index]["payload"];
        payload["definitions"] = json!([]);
        if position % 2 == 0 {
            payload["json_schema"].as_object_mut().unwrap().shift_remove("$defs");
        } else {
            payload["json_schema"]["$defs"] = json!([]);
        }
    }
    for (position, kind) in value["payload"]["kind_definitions"].as_array_mut().unwrap().iter_mut().enumerate() {
        kind["definitions"] = json!([]);
        if position % 2 == 0 {
            kind["json_schema"].as_object_mut().unwrap().shift_remove("$defs");
        } else {
            kind["json_schema"]["$defs"] = json!([]);
        }
    }
}

#[test]
fn views_naming_no_pool_entry_serve_without_reading_a_pool() {
    // Control: empty pools are accepted.
    let empty = edited(|value| {
        without_pool_references(value);
        value["payload"]["typed_definitions"] = json!({});
        value["payload"]["json_schema_definitions"] = json!({});
    });
    assert_eq!(Registry::load(Some(&empty)).check_all(), Ok(()));

    // Malformed pools: every view still serves, and only `check_all`, which
    // reads every section, refuses the first pool.
    let malformed = edited(|value| {
        without_pool_references(value);
        value["payload"]["typed_definitions"] = json!("not a pool");
        value["payload"]["json_schema_definitions"] = Value::Null;
    });
    let registry = Registry::load(Some(&malformed));
    #[cfg(feature = "work-counters")]
    let before = darkmatter::work_counters::snapshot();
    let registered = registry.registered().expect("served without either pool");
    assert_eq!(registered.len(), CLAUDINE_TRIGGER_FILES.len());
    for payload in registered.values().flatten() {
        assert!(payload.definitions.is_empty());
        assert!(payload.json_schema.get("$defs").is_none_or(|defs| defs == &json!({})));
    }
    let kinds: Vec<&str> = registry.kinds().iter().map(|kind| kind.path.as_str()).collect();
    let accepted = Registry::load(Some(CHECKED_IN));
    assert_eq!(kinds, accepted.kinds().iter().map(|kind| kind.path.as_str()).collect::<Vec<_>>());
    #[cfg(feature = "work-counters")]
    {
        use darkmatter::work_counters::Work;
        let work = darkmatter::work_counters::snapshot().since(&before);
        assert_eq!(work.get(Work::ShippedRuntimePreparation), 0, "{:?}", work.nonzero());
        assert_eq!(work.get(Work::ArtifactFallbackMalformed), 0, "no pool was read: {:?}", work.nonzero());
    }
    let refusal = registry.check_all().expect_err("the typed pool is malformed");
    assert_eq!(refusal.reason, FallbackReason::MalformedArtifact, "{refusal}");
    assert_eq!(refusal.pointer.as_deref(), Some("/payload/typed_definitions"), "{refusal}");
    assert!(registry.registered().is_some(), "a refused pool no view names leaves the views served");
}

#[test]
fn fresh_generation_is_deterministic() {
    let (lower, darkmatter, claudine) = fresh();
    assert_eq!(claudine.artifact(), FreshClaudine::prepare(lower, darkmatter).unwrap().artifact());
    assert_eq!(claudine.artifact().last(), Some(&b'\n'));
    assert!(!claudine.artifact().ends_with(b"\n\n"));
}

// ── Accepted lookups ────────────────────────────────────────────────────────

/// A cold process loads Claudine's compiled registration with the accepted
/// artifact's payloads and reads its host catalog from it: nothing is
/// prepared from text, and no payload merge or compile check runs.
#[cfg(feature = "work-counters")]
#[test]
fn cold_accepted_lookups_prepare_nothing() {
    use claudine::composition::schema::globals::claudine_globals;
    use darkmatter::work_counters::{Work, snapshot};
    let bare = Bare::new();
    let before = snapshot();
    assert!(shipped::registry().refusal().is_none(), "{:?}", shipped::registry().refusal());
    let effective = bare.effective(Arc::clone(bundle::claudine_hosts()), "start: []\nprompt: hello");
    // The inline payload is a root union, so the effective schema's
    // properties live in its arms; the origins name every declared key.
    for property in ["start", "prompt"] {
        assert!(bundle::is_claudine_owned(&effective, property), "the registered layer declares `{property}`");
    }
    assert_eq!(claudine_globals().globals().count(), 3);
    let sequence = shipped::formal_sequence_kind();
    assert_eq!(sequence.path, "schemas/formal-sequence-file.yaml");
    assert!(sequence.json_schema["$defs"].as_object().is_some_and(|defs| !defs.is_empty()), "its `$defs` is restored from the pool");
    let work = snapshot().since(&before);
    assert_eq!(work.get(Work::ShippedRuntimePreparation), 0, "{:?}", work.nonzero());
    assert_eq!(work.get(Work::PayloadMergeCheck), 0, "{:?}", work.nonzero());
    assert_eq!(work.get(Work::PayloadCompileCheck), 0, "{:?}", work.nonzero());
    assert_eq!(work.get(Work::ArtifactAccept), 3, "the library's, Darkmatter's, and Claudine's: {:?}", work.nonzero());
}

/// An edited inventory is not the one the artifact was prepared from: its
/// profile prepares every payload from its own text.
#[test]
fn a_custom_inventory_is_prepared_not_served() {
    const COMPOSITION: &str =
        "kind: schema-trigger\nname: composition\nmatch:\n    - custom_select: string(required)\n$schema:\n    custom_marker: number\n";
    assert!(shipped::registry().registered().is_some(), "the process artifact is accepted");
    let bare = Bare::new();
    #[cfg(feature = "work-counters")]
    let before = darkmatter::work_counters::snapshot();
    let inventory = RegistrationInventory::claudine().clone().with_member(PublishedFile::new(
        "schemas/composition.yaml",
        FileKind::Trigger,
        bundle::trigger_member("schemas/composition.yaml").and_then(|member| member.name),
        COMPOSITION.as_bytes(),
    ));
    let profile = bundle::profile_of(&inventory).expect("the edited inventory registers");
    let effective = bare.effective(bundle::hosts_of(profile), "custom_select: hello");
    let properties = &effective.json_schema["properties"];
    assert!(properties.get("custom_marker").is_some(), "the custom text applied: {properties}");
    assert!(properties.get("start").is_none(), "the shipped composition.yaml was not served");
    #[cfg(feature = "work-counters")]
    {
        use darkmatter::work_counters::Work;
        let work = darkmatter::work_counters::snapshot().since(&before);
        assert!(work.get(Work::PayloadCompileCheck) >= 1, "{:?}", work.nonzero());
    }
}

/// Generation prepares every owner's records from text and never consults
/// Claudine's own artifact. Claudine's trigger, namespace, and kind
/// preparation all run inside the inventory's bundle scope, whose resolver
/// has no uncached mode, so they read the lower registries (the library's
/// and Darkmatter's; trigger preparation also reads Darkmatter's catalog for
/// the names `md` owns). The counters are process-wide, so they bound the
/// aggregate: at most the two lower artifacts are decoded, each one accepted,
/// whichever preparation path read it first.
#[cfg(feature = "work-counters")]
#[test]
fn generation_consults_no_own_artifact_and_reads_only_the_lower_registries() {
    use darkmatter::work_counters::{Work, snapshot};
    let before = snapshot();
    let _ = fresh();
    let work = snapshot().since(&before);
    assert!(work.get(Work::ArtifactDecode) <= 2, "{:?}", work.nonzero());
    assert_eq!(work.get(Work::ArtifactDecode), work.get(Work::ArtifactAccept), "{:?}", work.nonzero());
    assert_eq!(work.get(Work::ArtifactGeneration), 3, "{:?}", work.nonzero());
}

// ── Fallback: a refused artifact prepares each item from text ───────────────

/// Loads `bytes` over `lower`, checks the refusal (of the whole artifact, or
/// of a section), and checks that the fallback views equal the accepted
/// artifact's.
#[track_caller]
fn assert_falls_back(bytes: Option<&[u8]>, lower: [LowerArtifact; 2], reason: FallbackReason, pointer: &str) {
    let refused = Registry::load_over(bytes, lower);
    let refusal = refused.check_all().expect_err("the artifact or a section is refused");
    assert_eq!(refusal.reason, reason, "{refusal}");
    assert!(refusal.pointer.as_deref().unwrap_or("").starts_with(pointer), "pointer is not under `{pointer}`: {refusal}");
    if refused.refusal().is_some() {
        assert!(refused.registered().is_none(), "no entry of a refused artifact is served");
    }
    let accepted = Registry::load(Some(CHECKED_IN));
    assert_eq!(refused.globals(), accepted.globals());
    assert_eq!(globals_view(&refused), globals_view(&accepted));
}

#[test]
fn a_pool_entry_of_the_wrong_shape_is_refused_where_it_is_written() {
    // A typed pool pair missing its definition is malformed at that entry,
    // with the parser's coordinates, and the registered view that names it
    // reports the pool's refusal unchanged; the kinds, which name it too,
    // prepare from text.
    let mut digest = String::new();
    let bytes = edited(|value| {
        let pool = value["payload"]["typed_definitions"].as_object_mut().unwrap();
        let (key, entry) = pool.iter_mut().next().unwrap();
        digest = key.clone();
        *entry = json!([entry[0].clone()]);
    });
    let registry = Registry::load(Some(&bytes));
    let refusal = registry.check_all().expect_err("the typed pool is refused");
    assert_eq!(refusal.reason, FallbackReason::MalformedArtifact, "{refusal}");
    assert_eq!(refusal.pointer.as_deref(), Some(format!("/payload/typed_definitions/{digest}").as_str()), "{refusal}");
    assert!(refusal.line.is_some() && refusal.column.is_some(), "{refusal}");
    assert!(registry.registered().is_none());
    assert_eq!(registry.kinds().len(), Registry::load(Some(CHECKED_IN)).kinds().len());
}

#[test]
fn missing_bytes_fall_back() {
    assert_falls_back(None, current_lowers(), FallbackReason::MissingArtifact, "");
}

#[test]
fn malformed_json_falls_back() {
    assert_falls_back(Some(&CHECKED_IN[..CHECKED_IN.len() / 2]), current_lowers(), FallbackReason::MalformedArtifact, "");
}

#[test]
fn a_source_mismatch_falls_back() {
    // The artifact describes an edited namespace member, not the compiled one.
    let mutated: Vec<EmbeddedDocument<'static>> = shipped::sources()
        .iter()
        .map(|document| EmbeddedDocument {
            path: document.path,
            text: if document.path == "claudine/registration/seq.yaml" {
                Box::leak(format!("{}\n# edited\n", document.text).into_boxed_str())
            } else {
                document.text
            },
        })
        .collect();
    let lowers = current_lowers();
    let bytes = mechanism::generate(&shipped::descriptor_over(&mutated, &lowers), &checked_in_value()["payload"]).unwrap();
    assert_falls_back(Some(&bytes), current_lowers(), FallbackReason::SourceMismatch, "/header/sources/");
}

#[test]
fn another_preparation_revision_falls_back() {
    let bytes = edited(|value| value["header"]["preparation_revision"] = json!(shipped::PREPARATION_REVISION + 1));
    assert_falls_back(Some(&bytes), current_lowers(), FallbackReason::PreparationRevisionMismatch, "/header/preparation_revision");
}

#[test]
fn a_malformed_record_falls_back() {
    let bytes = edited(|value| value["payload"]["globals"]["globals"][0]["name"] = json!(5));
    assert_falls_back(Some(&bytes), current_lowers(), FallbackReason::MalformedArtifact, "/payload/globals/globals/0/name");
    let registry = Registry::load(Some(&bytes));
    assert!(registry.refusal().is_none() && registry.registered().is_some(), "only the globals section is refused");
}

#[test]
fn a_refused_darkmatter_artifact_falls_back() {
    let [lower, _] = current_lowers();
    let refused = LowerArtifact::Refused { owner: darkmatter::markdown::schemas::shipped::OWNER.into() };
    assert_falls_back(Some(CHECKED_IN), [lower, refused], FallbackReason::DependencyMismatch, "/header/dependencies");
}

#[test]
fn a_changed_darkmatter_artifact_falls_back() {
    use darkmatter::markdown::schemas::shipped as darkmatter_shipped;
    let [lower, _] = current_lowers();
    let changed = LowerArtifact::Current(DependencyFingerprint::of_bytes(
        darkmatter_shipped::OWNER,
        darkmatter_shipped::PREPARATION_REVISION,
        b"another darkmatter artifact",
    ));
    assert_falls_back(Some(CHECKED_IN), [lower, changed], FallbackReason::DependencyMismatch, "/header/dependencies");
}

// ── Payload record validators ───────────────────────────────────────────────

#[track_caller]
fn assert_record_refused(bytes: Vec<u8>, reason: FallbackReason, pointer: &str) {
    let refusal = Registry::load(Some(&bytes)).check_all().expect_err("the artifact or a section is refused");
    assert_eq!(refusal.reason, reason, "{refusal}");
    assert!(refusal.pointer.as_deref().unwrap_or("").starts_with(pointer), "pointer is not under `{pointer}`: {refusal}");
}

#[test]
fn the_re_encoded_checked_in_artifact_is_the_accepted_control() {
    assert_eq!(edited(|_| {}), CHECKED_IN, "re-encoding is byte-identical");
    assert_eq!(Registry::load(Some(CHECKED_IN)).check_all(), Ok(()));
}

#[test]
fn a_record_for_another_trigger_is_refused() {
    let bytes = edited(|value| value["payload"]["registered"][0]["path"] = json!("schemas/missing.yaml"));
    assert_record_refused(bytes, FallbackReason::UnusableRecord, "/payload/registered/0/path");
}

#[test]
fn a_missing_trigger_record_is_refused() {
    let bytes = edited(|value| {
        value["payload"]["registered"].as_array_mut().unwrap().pop();
    });
    assert_record_refused(bytes, FallbackReason::UnusableRecord, "/payload/registered");
}

/// The index of the first registered trigger holding a payload record.
fn first_payload_index(value: &Value) -> usize {
    value["payload"]["registered"]
        .as_array()
        .unwrap()
        .iter()
        .position(|record| !record["payload"].is_null())
        .expect("the registration prepares a payload")
}

#[test]
fn a_payload_digest_of_another_revision_is_refused() {
    let mut index = 0;
    let bytes = edited(|value| {
        index = first_payload_index(value);
        value["payload"]["registered"][index]["payload"]["digest"]["revision"] = json!(99);
    });
    assert_record_refused(bytes, FallbackReason::UnusableRecord, &format!("/payload/registered/{index}/payload/digest/revision"));
}

#[test]
fn a_payload_with_both_a_shape_and_union_arms_is_refused() {
    let mut index = 0;
    let bytes = edited(|value| {
        index = first_payload_index(value);
        let payload = &mut value["payload"]["registered"][index]["payload"];
        if payload["shape"].is_null() {
            payload["shape"] = payload["union_arms"][0].clone();
        } else {
            payload["union_arms"] = json!([payload["shape"].clone()]);
        }
    });
    assert_record_refused(bytes, FallbackReason::UnusableRecord, &format!("/payload/registered/{index}/payload"));
}

#[test]
fn an_absent_payload_digest_is_malformed() {
    let bytes = edited(|value| {
        let index = first_payload_index(value);
        value["payload"]["registered"][index]["payload"].as_object_mut().unwrap().shift_remove("digest");
    });
    assert_record_refused(bytes, FallbackReason::MalformedArtifact, "/payload/registered");
}

#[test]
fn a_host_catalog_at_another_path_is_refused() {
    let bytes = edited(|value| value["payload"]["globals"]["identity"] = json!("claudine/other"));
    assert_record_refused(bytes, FallbackReason::UnusableRecord, "/payload/globals/identity");
}

#[test]
fn a_global_out_of_order_is_refused() {
    let bytes = edited(|value| value["payload"]["globals"]["globals"].as_array_mut().unwrap().swap(0, 1));
    assert_record_refused(bytes, FallbackReason::UnusableRecord, "/payload/globals/globals/0/name");
}

#[test]
fn a_null_catalog_description_is_none_and_an_absent_one_is_malformed() {
    let null = Registry::load(Some(&edited(|value| value["payload"]["globals"]["description"] = Value::Null)));
    assert_eq!(null.check_all(), Ok(()));
    assert_eq!(null.globals().description(), None);
    let absent = edited(|value| {
        value["payload"]["globals"].as_object_mut().unwrap().shift_remove("description");
    });
    assert_record_refused(absent, FallbackReason::MalformedArtifact, "/payload/globals");
}

// ── Pool and reference matrix ───────────────────────────────────────────────
//
// One edit of the checked-in artifact per row. Every row is refused with a
// reason and the pointer of what failed; a malformed row also carries the
// parser's coordinates. A view naming a refused pool reports the pool's
// refusal unchanged, so a pool row's pointer is the pool entry's even though
// `check_all` reaches it through the registered section first. Shape rows
// key their entry under the digest of its new bytes, so a fingerprint
// mismatch cannot mask the rule under test.

/// The checked-in artifact's text with the first `from` replaced by `to`: a
/// raw edit [`encode`] could not produce (duplicate keys, broken syntax).
fn raw_edited(from: &str, to: &str) -> Vec<u8> {
    let text = std::str::from_utf8(CHECKED_IN).unwrap();
    assert!(text.contains(from), "`{from}` is in the artifact");
    text.replacen(from, to, 1).into_bytes()
}

/// [`edited`], also returning the pointer the edit computes.
fn edited_at(edit: impl FnOnce(&mut Value) -> String) -> (Vec<u8>, String) {
    let mut value = checked_in_value();
    let pointer = edit(&mut value);
    (encode(&value), pointer)
}

/// Rekeys the first entry of `pool` to `make(pair)`, returning the new
/// entry's pointer.
fn first_entry_as(pool: &'static str, make: impl FnOnce(Value) -> Value) -> (Vec<u8>, String) {
    edited_at(|value| {
        let (digest, pair) = first_entry(value, pool);
        let digest = rekey(value, pool, &digest, make(pair));
        format!("/payload/{pool}/{digest}")
    })
}

/// Edits the first payload record's `payload` object, returning `at`
/// under it.
fn first_payload_as(at: &str, edit: impl FnOnce(&mut Value, &mut Value)) -> (Vec<u8>, String) {
    edited_at(|value| {
        let index = first_payload_index(value);
        let mut payload = value["payload"]["registered"][index]["payload"].take();
        edit(value, &mut payload);
        value["payload"]["registered"][index]["payload"] = payload;
        format!("/payload/registered/{index}/payload{at}")
    })
}

/// Appends to the first payload record's reference list at `list`
/// (`/definitions` or `/json_schema/$defs`) a reference to `make(pair)`,
/// interned in `pool`, where `pair` is the entry the list names first; a
/// `null` result appends a well-formed digest no entry has. Returns the
/// appended reference's pointer.
fn append_reference(list: &'static str, pool: &'static str, make: impl FnOnce(Value) -> Value) -> (Vec<u8>, String) {
    edited_at(|value| {
        let index = first_payload_index(value);
        let at = format!("/payload/registered/{index}/payload{list}");
        let first = value.pointer(&at).unwrap()[0].as_str().unwrap().to_string();
        let pair = make(value["payload"][pool][&first].clone());
        let digest = if pair.is_null() { "000000000000000f".to_string() } else { intern(value, pool, pair) };
        let references = value.pointer_mut(&at).unwrap().as_array_mut().unwrap();
        references.push(json!(digest));
        format!("{at}/{}", references.len() - 1)
    })
}

// The rows below that the fallback isolation tests also load: one per
// category the spec names (a missing reference, a mismatched pool key,
// malformed pool JSON) for each pool and each view that reads it.

fn typed_reference_to_no_entry() -> (Vec<u8>, String) {
    append_reference("/definitions", "typed_definitions", |_| Value::Null)
}

fn root_reference_to_no_entry() -> (Vec<u8>, String) {
    append_reference("/json_schema/$defs", "json_schema_definitions", |_| Value::Null)
}

fn kind_reference_to_no_entry() -> (Vec<u8>, String) {
    edited_at(|value| {
        let references = value["payload"]["kind_definitions"][0]["json_schema"]["$defs"].as_array_mut().unwrap();
        references.push(json!("000000000000000f"));
        format!("/payload/kind_definitions/0/json_schema/$defs/{}", references.len() - 1)
    })
}

/// The first typed pool entry with another body under its old digest.
fn typed_entry_under_another_digest() -> (Vec<u8>, String) {
    edited_at(|value| {
        let (digest, pair) = first_entry(value, "typed_definitions");
        value["payload"]["typed_definitions"][&digest] = with_another_body(pair);
        format!("/payload/typed_definitions/{digest}")
    })
}

/// The first lowered pool entry with another body under its old digest.
fn json_entry_under_another_digest() -> (Vec<u8>, String) {
    edited_at(|value| {
        let (digest, mut pair) = first_entry(value, "json_schema_definitions");
        assert!(pair[1].get("description").is_none(), "the edit adds a member");
        pair[1]["description"] = json!("a fixture body");
        value["payload"]["json_schema_definitions"][&digest] = pair;
        format!("/payload/json_schema_definitions/{digest}")
    })
}

/// The first entry of `pool` with `key` written a second time in its pair's
/// member at `index`: a repeated key inside the bytes the pair reader
/// decodes after the pool map is checked. Returns the nested pointer.
fn repeated_key_in_first_entry(pool: &str, index: usize, key: &str) -> (Vec<u8>, String) {
    let (digest, pair) = first_entry(&checked_in_value(), pool);
    let member = compact(&pair[index]);
    let value = pair[index].get(key).unwrap_or_else(|| panic!("the entry's member {index} has `{key}`"));
    let repeated = format!("{{{}:{},{}", compact(key), compact(value), &member[1..]);
    let written = format!("\"{digest}\":{}", compact(&pair));
    (raw_edited(&written, &written.replacen(&member, &repeated, 1)), format!("/payload/{pool}/{digest}/{index}/{key}"))
}

fn repeated_key_in_a_typed_identity() -> (Vec<u8>, String) {
    repeated_key_in_first_entry("typed_definitions", 0, "name")
}

/// The first lowered body's first key written twice. The key is read from
/// the body because a pooled body may be a union with no `type`.
fn repeated_key_in_a_lowered_body() -> (Vec<u8>, String) {
    let (_, pair) = first_entry(&checked_in_value(), "json_schema_definitions");
    let key = pair[1].as_object().and_then(|body| body.keys().next().cloned()).expect("the lowered body has a member");
    repeated_key_in_first_entry("json_schema_definitions", 1, &key)
}

/// `pool`'s object opened with a stray comma: invalid JSON inside one
/// payload member.
fn pool_that_is_not_json(pool: &str) -> (Vec<u8>, String) {
    (raw_edited(&format!("\"{pool}\":{{"), &format!("\"{pool}\":{{,")), format!("/payload/{pool}"))
}

#[track_caller]
fn assert_refused_at((bytes, pointer): (Vec<u8>, String), reason: FallbackReason, located: bool) {
    let registry = Registry::load(Some(&bytes));
    let refusal = registry.check_all().expect_err("refused");
    assert_eq!(refusal.reason, reason, "{refusal}");
    assert_eq!(refusal.pointer.as_deref(), Some(pointer.as_str()), "{refusal}");
    assert_eq!(refusal.line.is_some() && refusal.column.is_some(), located, "{refusal}");
    assert_eq!(registry.check_all(), Err(refusal), "a refusal is cached");
}

macro_rules! refusal_rows {
    ($($name:ident: $case:expr => $reason:ident, located: $located:literal;)*) => {$(
        #[test]
        fn $name() {
            assert_refused_at($case, FallbackReason::$reason, $located);
        }
    )*};
}

refusal_rows! {
    // A required pool section and its map.
    a_missing_typed_pool_section: edited_at(|value| {
        value["payload"].as_object_mut().unwrap().shift_remove("typed_definitions");
        "/payload/typed_definitions".into()
    }) => UnusableRecord, located: false;
    a_missing_json_pool_section: edited_at(|value| {
        value["payload"].as_object_mut().unwrap().shift_remove("json_schema_definitions");
        "/payload/json_schema_definitions".into()
    }) => UnusableRecord, located: false;
    a_null_typed_pool: edited_at(|value| {
        value["payload"]["typed_definitions"] = Value::Null;
        "/payload/typed_definitions".into()
    }) => MalformedArtifact, located: true;
    a_typed_pool_of_the_wrong_type: edited_at(|value| {
        value["payload"]["typed_definitions"] = json!([]);
        "/payload/typed_definitions".into()
    }) => MalformedArtifact, located: true;
    a_typed_pool_with_one_wrong_entry: first_entry_as("typed_definitions", |_| json!(5)) => MalformedArtifact, located: true;
    a_typed_pool_of_wrong_entries: edited_at(|value| {
        let digests: Vec<String> = value["payload"]["typed_definitions"].as_object().unwrap().keys().cloned().collect();
        let mut first = None;
        for (index, digest) in digests.iter().enumerate() {
            let digest = rekey(value, "typed_definitions", digest, json!(index));
            first.get_or_insert(digest);
        }
        // Rekeying moves each entry to the end, in the same relative order.
        format!("/payload/typed_definitions/{}", first.unwrap())
    }) => MalformedArtifact, located: true;
    a_typed_pool_key_that_is_not_a_digest: edited_at(|value| {
        let (_, pair) = first_entry(value, "typed_definitions");
        value["payload"]["typed_definitions"].as_object_mut().unwrap().insert("not-a-digest".into(), pair);
        "/payload/typed_definitions/not-a-digest".into()
    }) => MalformedArtifact, located: true;
    a_json_pool_pair_of_the_wrong_shape: first_entry_as("json_schema_definitions", |_| json!({ "key": "item" })) => MalformedArtifact, located: true;

    // One pool entry pair: both members required, each of its type.
    a_null_typed_pair: first_entry_as("typed_definitions", |_| Value::Null) => MalformedArtifact, located: true;
    a_typed_pair_whose_key_is_a_number: first_entry_as("typed_definitions", |pair| json!([5, pair[1]])) => MalformedArtifact, located: true;
    a_typed_pair_whose_definition_is_a_number: first_entry_as("typed_definitions", |pair| json!([pair[0], 5])) => MalformedArtifact, located: true;
    a_typed_pair_without_its_definition: first_entry_as("typed_definitions", |pair| json!([pair[0]])) => MalformedArtifact, located: true;
    a_typed_pair_with_a_third_member: first_entry_as("typed_definitions", |pair| json!([pair[0], pair[1], 1])) => MalformedArtifact, located: true;
    a_typed_atom_with_an_unknown_field: first_entry_as("typed_definitions", |mut pair| {
        pair[1]["body"]["Single"]["extra"] = json!(true);
        pair
    }) => MalformedArtifact, located: true;
    a_lowered_body_that_is_not_a_schema: edited_at(|value| {
        let (digest, pair) = first_entry(value, "json_schema_definitions");
        let digest = rekey(value, "json_schema_definitions", &digest, json!([pair[0], 3]));
        format!("/payload/json_schema_definitions/{digest}/1")
    }) => UnusableRecord, located: false;
    an_entry_under_another_digest: typed_entry_under_another_digest() => UnusableRecord, located: false;
    a_json_entry_under_another_digest: json_entry_under_another_digest() => UnusableRecord, located: false;
    a_repeated_pool_key: {
        let (digest, pair) = first_entry(&checked_in_value(), "typed_definitions");
        let entry = format!("\"typed_definitions\":{{\"{digest}\":{},", compact(&pair));
        (raw_edited("\"typed_definitions\":{", &entry), format!("/payload/typed_definitions/{digest}"))
    } => MalformedArtifact, located: true;
    a_repeated_key_in_a_typed_identity: repeated_key_in_a_typed_identity() => MalformedArtifact, located: true;
    a_repeated_key_in_a_lowered_body: repeated_key_in_a_lowered_body() => MalformedArtifact, located: true;
    a_pool_that_is_not_json:pool_that_is_not_json("typed_definitions") => MalformedArtifact, located: true;
    a_json_pool_that_is_not_json: pool_that_is_not_json("json_schema_definitions") => MalformedArtifact, located: true;

    // A registered record's ordered typed references.
    absent_typed_references: first_payload_as("", |_, payload| {
        payload.as_object_mut().unwrap().shift_remove("definitions");
    }) => MalformedArtifact, located: true;
    null_typed_references: first_payload_as("/definitions", |_, payload| payload["definitions"] = Value::Null) => MalformedArtifact, located: true;
    typed_references_of_the_wrong_type: first_payload_as("/definitions", |_, payload| payload["definitions"] = json!("item")) => MalformedArtifact, located: true;
    one_wrong_typed_reference: first_payload_as("/definitions/1", |_, payload| payload["definitions"][1] = json!(5)) => MalformedArtifact, located: true;
    only_wrong_typed_references: first_payload_as("/definitions/0", |_, payload| payload["definitions"] = json!([5, 6])) => MalformedArtifact, located: true;
    a_typed_reference_to_no_entry: typed_reference_to_no_entry() => UnusableRecord, located: false;
    two_typed_references_to_one_identity: append_reference("/definitions", "typed_definitions", with_another_body) => UnusableRecord, located: false;
    two_typed_references_to_one_generated_key: append_reference("/definitions", "typed_definitions", |mut pair| {
        pair[0]["name"] = json!("another-name");
        pair
    }) => UnusableRecord, located: false;

    // A root `$defs` reference list, of a registered record and of a kind.
    a_null_root_defs: first_payload_as("/json_schema/$defs", |_, payload| payload["json_schema"]["$defs"] = Value::Null) => UnusableRecord, located: false;
    a_root_defs_of_the_wrong_type: first_payload_as("/json_schema/$defs", |_, payload| payload["json_schema"]["$defs"] = json!("item")) => UnusableRecord, located: false;
    one_wrong_root_reference: first_payload_as("/json_schema/$defs/1", |_, payload| payload["json_schema"]["$defs"][1] = json!(5)) => UnusableRecord, located: false;
    only_wrong_root_references: first_payload_as("/json_schema/$defs/0", |_, payload| payload["json_schema"]["$defs"] = json!([5, "x"])) => UnusableRecord, located: false;
    a_root_reference_to_no_entry: root_reference_to_no_entry() => UnusableRecord, located: false;
    two_root_references_to_one_key: append_reference("/json_schema/$defs", "json_schema_definitions", |pair| {
        json!([pair[0], reversed(&pair[1])])
    }) => UnusableRecord, located: false;
    a_kind_reference_to_no_entry: kind_reference_to_no_entry() => UnusableRecord, located: false;

    // A trigger record's required, nullable fields.
    an_absent_trigger_payload: edited_at(|value| {
        value["payload"]["registered"][0].as_object_mut().unwrap().shift_remove("payload");
        "/payload/registered/0".into()
    }) => MalformedArtifact, located: true;
    an_absent_payload_shape: first_payload_as("", |_, payload| {
        payload.as_object_mut().unwrap().shift_remove("shape");
    }) => MalformedArtifact, located: true;
    absent_payload_union_arms: first_payload_as("", |_, payload| {
        payload.as_object_mut().unwrap().shift_remove("union_arms");
    }) => MalformedArtifact, located: true;
    an_unknown_trigger_record_field: edited_at(|value| {
        value["payload"]["registered"][0]["extra"] = json!(true);
        "/payload/registered/0/extra".into()
    }) => MalformedArtifact, located: true;
}

#[test]
fn a_null_trigger_payload_is_a_matcher_only_record() {
    let mut path = String::new();
    let bytes = edited(|value| {
        let index = first_payload_index(value);
        path = value["payload"]["registered"][index]["path"].as_str().unwrap().to_string();
        value["payload"]["registered"][index]["payload"] = Value::Null;
    });
    let registry = Registry::load(Some(&bytes));
    assert_eq!(registry.check_all(), Ok(()));
    assert!(registry.registered().unwrap().get(&path).is_some_and(Option::is_none), "`{path}` is served as matcher-only");
}

// ── Fallback isolation ──────────────────────────────────────────────────────

/// Every trigger's payload schema in `profile`, compact, by bundle path.
fn payload_schemas(profile: &darkmatter::config::registration::RegisteredHostProfile) -> Vec<(String, String)> {
    profile.triggers().iter().map(|trigger| (trigger.bundle_path.clone(), compact(&*trigger.payload.json_schema))).collect()
}

/// The served host catalog as its compact record. `GlobalCatalog` equality
/// ignores the order inside each global's definition and table.
fn globals_view(registry: &Registry) -> String {
    let identity = claudine::composition::schema::globals::HOST_CATALOG_IDENTITY;
    compact(&darkmatter::markdown::schemas::catalog::GlobalCatalogRecord::of(identity, registry.globals()))
}

/// Every kind view, compact.
fn kind_views(registry: &Registry) -> Vec<(String, Vec<String>, String)> {
    registry.kinds().iter().map(|kind| (kind.path.clone(), kind.kinds.clone(), compact(&*kind.json_schema))).collect()
}

/// The views a row leaves to preparation from text; every other view is
/// served.
#[derive(Clone, Copy)]
// Only the work counters tell a served view from a fallen-back one.
#[cfg_attr(not(feature = "work-counters"), allow(dead_code))]
struct FallsBack {
    triggers: bool,
    kinds: bool,
    globals: bool,
}

const NO_VIEW: FallsBack = FallsBack { triggers: false, kinds: false, globals: false };
const TRIGGERS: FallsBack = FallsBack { triggers: true, ..NO_VIEW };
const KINDS: FallsBack = FallsBack { kinds: true, ..NO_VIEW };
const TRIGGERS_AND_KINDS: FallsBack = FallsBack { triggers: true, kinds: true, ..NO_VIEW };
const EVERY_VIEW: FallsBack = FallsBack { triggers: true, kinds: true, globals: true };

/// Loads `bytes` and reads every view through its consumer's entry point
/// before anything forces the remaining sections: each view in `falls_back`
/// prepares from text and the others do no preparation, and every view
/// equals the accepted artifact's. Only then does [`Registry::check_all`]
/// report `reason` at `pointer` (`None`: the artifact is accepted).
#[track_caller]
fn assert_views((bytes, pointer): (Vec<u8>, String), falls_back: FallsBack, reason: Option<FallbackReason>) {
    // The accepted control, read before any counting.
    let inventory = RegistrationInventory::claudine_lists();
    let accepted_profile = bundle::claudine_profile();
    let accepted = Registry::load(Some(CHECKED_IN));
    let (accepted_kinds, accepted_globals) = (kind_views(&accepted), globals_view(&accepted));

    #[cfg(feature = "work-counters")]
    let loaded = darkmatter::work_counters::snapshot();
    let registry = Registry::load(Some(&bytes));

    // Each view's preparation is counted on its own: kinds and globals share
    // a counter.
    #[cfg(feature = "work-counters")]
    let before = darkmatter::work_counters::snapshot();
    let profile = bundle::profile_of_with(inventory, &|path| registry.registered_payload(path)).expect("the inventory registers");
    assert_eq!(payload_schemas(&profile), payload_schemas(accepted_profile));
    assert_eq!(registry.registered().is_none(), falls_back.triggers, "triggers fall back: {}", falls_back.triggers);
    #[cfg(feature = "work-counters")]
    {
        use darkmatter::work_counters::Work;
        let work = darkmatter::work_counters::snapshot().since(&before);
        for check in [Work::PayloadMergeCheck, Work::PayloadCompileCheck] {
            assert_eq!(work.get(check) > 0, falls_back.triggers, "{check:?}: {:?}", work.nonzero());
        }
        assert_eq!(work.get(Work::ShippedRuntimePreparation), 0, "{:?}", work.nonzero());
    }

    #[cfg(feature = "work-counters")]
    let before = darkmatter::work_counters::snapshot();
    assert_eq!(kind_views(&registry), accepted_kinds);
    #[cfg(feature = "work-counters")]
    {
        let work = darkmatter::work_counters::snapshot().since(&before);
        let prepared = work.get(darkmatter::work_counters::Work::ShippedRuntimePreparation);
        assert_eq!(prepared, u64::from(falls_back.kinds), "kinds: {:?}", work.nonzero());
    }

    #[cfg(feature = "work-counters")]
    let before = darkmatter::work_counters::snapshot();
    assert_eq!(globals_view(&registry), accepted_globals);
    #[cfg(feature = "work-counters")]
    {
        let work = darkmatter::work_counters::snapshot().since(&before);
        let prepared = work.get(darkmatter::work_counters::Work::ShippedRuntimePreparation);
        assert_eq!(prepared, u64::from(falls_back.globals), "globals: {:?}", work.nonzero());
    }

    // A second read serves each view's cached result.
    assert_eq!(registry.registered().is_none(), falls_back.triggers);
    assert_eq!(kind_views(&registry), accepted_kinds);
    assert_eq!(globals_view(&registry), accepted_globals);
    #[cfg(feature = "work-counters")]
    {
        use darkmatter::work_counters::Work;
        let work = darkmatter::work_counters::snapshot().since(&loaded);
        let fallbacks = [
            Work::ArtifactFallbackMissing,
            Work::ArtifactFallbackMalformed,
            Work::ArtifactFallbackWireVersion,
            Work::ArtifactFallbackRevision,
            Work::ArtifactFallbackSource,
            Work::ArtifactFallbackDependency,
            Work::ArtifactFallbackConfiguration,
            Work::ArtifactFallbackRecord,
        ];
        // A refused artifact counts once. A refused section counts once
        // however often it is read, and so does a refused pool the views
        // read for it.
        let pool_refused = ["/payload/typed_definitions", "/payload/json_schema_definitions"].iter().any(|pool| pointer.starts_with(pool));
        let expected = if registry.refusal().is_some() {
            1
        } else {
            [pool_refused, falls_back.triggers, falls_back.kinds, falls_back.globals].into_iter().map(u64::from).sum()
        };
        let counter = reason.map(|reason| match reason {
            FallbackReason::MalformedArtifact => Work::ArtifactFallbackMalformed,
            FallbackReason::UnusableRecord => Work::ArtifactFallbackRecord,
            FallbackReason::UnsupportedWireVersion => Work::ArtifactFallbackWireVersion,
            other => panic!("no row refuses with {other:?}"),
        });
        for fallback in fallbacks {
            let count = if Some(fallback) == counter { expected } else { 0 };
            assert_eq!(work.get(fallback), count, "{fallback:?}: {:?}", work.nonzero());
        }
    }

    match reason {
        Some(reason) => {
            let refusal = registry.check_all().expect_err("refused");
            assert_eq!((refusal.reason, refusal.pointer.as_deref()), (reason, Some(pointer.as_str())), "{refusal}");
        }
        None => assert_eq!(registry.check_all(), Ok(())),
    }
}

#[test]
fn the_accepted_artifact_serves_every_view() {
    assert_views((encode(&checked_in_value()), String::new()), NO_VIEW, None);
}

#[test]
fn a_typed_reference_to_no_entry_falls_back_for_triggers_alone() {
    assert_views(typed_reference_to_no_entry(), TRIGGERS, Some(FallbackReason::UnusableRecord));
}

#[test]
fn a_root_reference_to_no_entry_falls_back_for_triggers_alone() {
    assert_views(root_reference_to_no_entry(), TRIGGERS, Some(FallbackReason::UnusableRecord));
}

#[test]
fn a_kind_reference_to_no_entry_falls_back_for_kinds_alone() {
    assert_views(kind_reference_to_no_entry(), KINDS, Some(FallbackReason::UnusableRecord));
}

#[test]
fn a_typed_entry_under_another_digest_falls_back_for_triggers_and_kinds() {
    assert_views(typed_entry_under_another_digest(), TRIGGERS_AND_KINDS, Some(FallbackReason::UnusableRecord));
}

#[test]
fn a_json_entry_under_another_digest_falls_back_for_triggers_and_kinds() {
    assert_views(json_entry_under_another_digest(), TRIGGERS_AND_KINDS, Some(FallbackReason::UnusableRecord));
}

#[test]
fn a_typed_pool_that_is_not_json_falls_back_for_triggers_and_kinds() {
    assert_views(pool_that_is_not_json("typed_definitions"), TRIGGERS_AND_KINDS, Some(FallbackReason::MalformedArtifact));
}

#[test]
fn a_json_pool_that_is_not_json_falls_back_for_triggers_and_kinds() {
    assert_views(pool_that_is_not_json("json_schema_definitions"), TRIGGERS_AND_KINDS, Some(FallbackReason::MalformedArtifact));
}

#[test]
fn a_repeated_key_in_a_typed_entry_falls_back_for_triggers_and_kinds() {
    assert_views(repeated_key_in_a_typed_identity(), TRIGGERS_AND_KINDS, Some(FallbackReason::MalformedArtifact));
}

#[test]
fn a_repeated_key_in_a_lowered_entry_falls_back_for_triggers_and_kinds() {
    assert_views(repeated_key_in_a_lowered_body(), TRIGGERS_AND_KINDS, Some(FallbackReason::MalformedArtifact));
}

#[test]
fn a_refused_typed_pool_falls_back_for_triggers_and_kinds() {
    assert_views(first_entry_as("typed_definitions", |_| Value::Null), TRIGGERS_AND_KINDS, Some(FallbackReason::MalformedArtifact));
}

#[test]
fn a_refused_json_pool_falls_back_for_triggers_and_kinds() {
    let case = edited_at(|value| {
        let (digest, pair) = first_entry(value, "json_schema_definitions");
        let digest = rekey(value, "json_schema_definitions", &digest, json!([pair[0], 3]));
        format!("/payload/json_schema_definitions/{digest}/1")
    });
    assert_views(case, TRIGGERS_AND_KINDS, Some(FallbackReason::UnusableRecord));
}

#[test]
fn a_version_1_artifact_falls_back_for_every_view() {
    let bytes = edited(|value| value["header"]["wire_version"] = json!(1));
    assert_views((bytes, "/header/wire_version".into()), EVERY_VIEW, Some(FallbackReason::UnsupportedWireVersion));
}

// ── The generator command ───────────────────────────────────────────────────

fn compiled_lowers() -> generator::CompiledLowers<'static> {
    generator::CompiledLowers {
        lower: simplified_schema::shipped::registry::ARTIFACT,
        darkmatter: darkmatter::markdown::schemas::shipped::ARTIFACT,
    }
}

fn run_generator(
    arguments: &[&str],
    artifact: &std::path::Path,
    lowers: generator::CompiledLowers<'_>,
    generate: impl FnOnce() -> Result<generator::Generated, String>,
) -> (u8, Vec<u8>, String) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code = generator::run(arguments.iter().map(|argument| argument.to_string()), artifact, lowers, generate, &mut stdout, &mut stderr);
    (code, stdout, String::from_utf8(stderr).unwrap())
}

fn generated() -> Result<generator::Generated, String> {
    let (lower, darkmatter, claudine) = fresh();
    Ok(generator::Generated {
        lower: lower.artifact().to_vec(),
        darkmatter: darkmatter.artifact().to_vec(),
        artifact: claudine.artifact().to_vec(),
        lifecycle: CHECKED_IN_LIFECYCLE.to_vec(),
    })
}

#[test]
fn the_generator_checks_emits_and_writes() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    let lifecycle = directory.path().join("globals.lifecycle.json");
    std::fs::write(&artifact, CHECKED_IN).unwrap();
    std::fs::write(&lifecycle, CHECKED_IN_LIFECYCLE).unwrap();
    assert_eq!(run_generator(&["--check"], &artifact, compiled_lowers(), generated), (0, Vec::new(), String::new()));
    std::fs::write(&lifecycle, b"{}").unwrap();
    let (code, _, stderr) = run_generator(&["--check"], &artifact, compiled_lowers(), generated);
    assert_eq!(code, 1, "a stale lifecycle artifact fails the check");
    assert!(stderr.contains("globals.lifecycle.json` is stale") && stderr.contains("just shipped-schemas"), "{stderr}");
    let stale = generator::CompiledLowers { lower: b"stale lower", darkmatter: b"stale darkmatter" };
    let (code, stdout, _) = run_generator(&[], &artifact, stale, generated);
    assert_eq!((code, stdout.as_slice()), (0, fresh().2.artifact()), "emitting does not require the compiled-in lower artifacts to equal fresh generation");
    std::fs::write(&artifact, b"stale").unwrap();
    assert_eq!(run_generator(&["--write"], &artifact, compiled_lowers(), generated).0, 0);
    assert_eq!(std::fs::read(&artifact).unwrap(), fresh().2.artifact());
    assert_eq!(std::fs::read(&lifecycle).unwrap(), CHECKED_IN_LIFECYCLE, "writing replaces the lifecycle artifact too");
    assert_eq!(run_generator(&["--check", "--write"], &artifact, compiled_lowers(), generated).0, 2);
}

#[test]
fn a_stale_lower_artifact_stops_check_and_write_naming_the_root_command() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    std::fs::write(&artifact, b"previous").unwrap();
    let current = compiled_lowers();
    let stale_lowers = [
        ("simplified-schema/lib/generated/shipped.json", generator::CompiledLowers { lower: b"stale", ..current }),
        ("darkmatter/lib/generated/shipped.json", generator::CompiledLowers { darkmatter: b"stale", ..current }),
    ];
    for (stale_path, lowers) in stale_lowers {
        for mode in ["--check", "--write"] {
            let (code, stdout, stderr) = run_generator(&[mode], &artifact, lowers, generated);
            assert_eq!(code, 1, "{mode}");
            assert!(stdout.is_empty());
            assert!(stderr.contains(stale_path) && stderr.contains("just shipped-schemas"), "{stderr}");
        }
    }
    assert_eq!(std::fs::read(&artifact).unwrap(), b"previous");
}

#[test]
fn the_generator_reports_where_a_malformed_artifact_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let supplied = directory.path().join("supplied.json");
    let malformed = edited(|value| value["payload"]["globals"]["identity"] = json!(5));
    std::fs::write(&supplied, &malformed).unwrap();
    let (code, stdout, stderr) = run_generator(
        &["--check", "--artifact", supplied.to_str().unwrap()],
        &directory.path().join("shipped.json"),
        compiled_lowers(),
        generated,
    );
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("/payload/globals/identity") && stderr.contains("line") && stderr.contains("just shipped-schemas"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&supplied).unwrap(), malformed, "a check writes nothing");
}

#[test]
fn a_failed_generation_leaves_the_artifact_in_place() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    std::fs::write(&artifact, b"previous").unwrap();
    let (code, _, stderr) = run_generator(&["--write"], &artifact, compiled_lowers(), || Err("a payload failed".into()));
    assert_eq!(code, 1);
    assert!(stderr.contains("a payload failed"), "{stderr}");
    let lowers = compiled_lowers();
    let refused = || {
        Ok(generator::Generated {
            lower: lowers.lower.to_vec(),
            darkmatter: lowers.darkmatter.to_vec(),
            artifact: b"{\"not\": \"an artifact\"}\n".to_vec(),
            lifecycle: CHECKED_IN_LIFECYCLE.to_vec(),
        })
    };
    assert_eq!(run_generator(&["--write"], &artifact, lowers, refused).0, 1);
    assert_eq!(std::fs::read(&artifact).unwrap(), b"previous");
    assert!(!directory.path().join("shipped.json.tmp").exists());
}

/// `--lower <owner>=<path>` for each `(owner, bytes)`, each written under
/// `directory`.
fn lower_arguments(directory: &std::path::Path, lowers: &[(&str, &[u8])]) -> Vec<String> {
    let mut arguments = Vec::new();
    for (owner, bytes) in lowers {
        let path = directory.join(format!("{owner}.json"));
        std::fs::write(&path, bytes).unwrap();
        arguments.extend(["--lower".to_string(), format!("{owner}={}", path.display())]);
    }
    arguments
}

#[test]
fn emitting_accepts_the_candidate_over_the_lower_candidates_it_was_built_over() {
    let directory = tempfile::tempdir().unwrap();
    let (lower, darkmatter, claudine) = fresh();
    let arguments =
        lower_arguments(directory.path(), &[("simplified-schema", lower.artifact()), ("darkmatter", darkmatter.artifact())]);
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let stale = generator::CompiledLowers { lower: b"stale lower", darkmatter: b"stale darkmatter" };
    let artifact = directory.path().join("shipped.json");
    let (code, stdout, stderr) = run_generator(&arguments, &artifact, stale, generated);
    assert_eq!((code, stdout.as_slice(), stderr.as_str()), (0, claudine.artifact(), ""));
    assert!(!artifact.exists(), "emitting writes nothing");
}

#[test]
fn emitting_refuses_a_candidate_acceptance_rejects() {
    let artifact = std::path::Path::new("unused.json");
    let (lower, darkmatter, claudine) = fresh();
    let generation = |artifact: Vec<u8>, lower: &[u8], darkmatter: &[u8]| generator::Generated {
        lower: lower.to_vec(),
        darkmatter: darkmatter.to_vec(),
        artifact,
        lifecycle: CHECKED_IN_LIFECYCLE.to_vec(),
    };
    let cases = [
        (
            "corrupted payload",
            generation(edited(|value| value["payload"]["globals"]["identity"] = json!(5)), lower.artifact(), darkmatter.artifact()),
            "/payload/globals/identity",
        ),
        (
            "another owner",
            generation(edited(|value| value["header"]["owner"] = json!("darkmatter")), lower.artifact(), darkmatter.artifact()),
            "/header/owner",
        ),
        // A fresh candidate over other lower bytes than its header records:
        // acceptance is over the generation's lowers, never the compiled-in
        // ones.
        ("another lower", generation(claudine.artifact().to_vec(), b"another\n", darkmatter.artifact()), "/header/dependencies"),
        ("another darkmatter", generation(claudine.artifact().to_vec(), lower.artifact(), b"another\n"), "/header/dependencies"),
    ];
    for (case, generated, pointer) in cases {
        let (code, stdout, stderr) = run_generator(&[], artifact, compiled_lowers(), || Ok(generated));
        assert_eq!(code, 1, "{case}");
        assert!(stdout.is_empty(), "{case}: a refused candidate prints nothing");
        assert!(stderr.contains("claudine/lib/generated/shipped.json` is refused") && stderr.contains(pointer), "{case}: {stderr}");
    }
}

#[test]
fn staged_generation_refuses_a_stale_lifecycle_member_and_writes_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let candidate = directory.path().join("lifecycle.candidate.json");
    let output = candidate.to_str().unwrap();
    let artifact = directory.path().join("shipped.json");
    let mut stale: Value = serde_json::from_slice(CHECKED_IN_LIFECYCLE).unwrap();
    stale["catalog_hash"] = json!("0000000000000000");
    let stale = serde_json::to_vec_pretty(&stale).unwrap();
    for (case, lifecycle) in [("stale catalog hash", stale), ("not JSON", b"not json".to_vec())] {
        let generation = || {
            let mut generation = generated()?;
            generation.lifecycle = lifecycle.clone();
            Ok(generation)
        };
        let (code, stdout, stderr) = run_generator(&["--lifecycle-output", output], &artifact, compiled_lowers(), generation);
        assert_eq!(code, 1, "{case}: {stderr}");
        assert!(stdout.is_empty(), "{case}: a refused generation prints no candidate");
        assert!(!candidate.exists(), "{case}: no lifecycle candidate is written");
    }
    let (code, stdout, stderr) = run_generator(&["--lifecycle-output", output], &artifact, compiled_lowers(), generated);
    assert_eq!((code, stdout.as_slice(), stderr.as_str()), (0, fresh().2.artifact(), ""));
    assert_eq!(std::fs::read(&candidate).unwrap(), CHECKED_IN_LIFECYCLE);
    let (code, _, stderr) = run_generator(&["--check", "--lifecycle-output", output], &artifact, compiled_lowers(), generated);
    assert_eq!(code, 2, "{stderr}");
}

#[test]
fn emitting_refuses_a_lower_candidate_other_than_the_generation_s() {
    let (lower, darkmatter, _) = fresh();
    for (owner, lowers) in [
        ("simplified-schema", [("simplified-schema", &b"another\n"[..]), ("darkmatter", darkmatter.artifact())]),
        ("darkmatter", [("simplified-schema", lower.artifact()), ("darkmatter", &b"another\n"[..])]),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let arguments = lower_arguments(directory.path(), &lowers);
        let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
        let (code, stdout, stderr) = run_generator(&arguments, &directory.path().join("shipped.json"), compiled_lowers(), generated);
        assert_eq!((code, stdout.is_empty()), (1, true), "{owner}");
        assert!(stderr.contains(&format!("is not the `{owner}` artifact")), "{owner}: {stderr}");
    }
}

#[test]
fn malformed_lower_arguments_are_usage_errors() {
    let artifact = std::path::Path::new("unused.json");
    for arguments in [
        &["--lower"][..],
        &["--lower", "darkmatter"],
        &["--lower", "darkmatter="],
        &["--lower", "claudine=x"],
        &["--lower", "darkmatter=x", "--lower", "darkmatter=y"],
        &["--lower", "darkmatter=x", "--check"],
        &["--write", "--lower", "simplified-schema=x"],
    ] {
        let (code, stdout, stderr) = run_generator(arguments, artifact, compiled_lowers(), generated);
        assert_eq!((code, stdout.is_empty()), (2, true), "{arguments:?}: {stderr}");
        assert!(stderr.contains("usage:"), "{arguments:?}: {stderr}");
    }
}

#[test]
fn a_refused_pool_stops_every_mode_and_publishes_nothing() {
    let (digest, pair) = first_entry(&checked_in_value(), "typed_definitions");
    let repeated = raw_edited("\"typed_definitions\":{", &format!("\"typed_definitions\":{{\"{digest}\":{},", compact(&pair)));
    let mismatched = edited(|value| value["payload"]["typed_definitions"][&digest] = with_another_body(pair.clone()));
    let pointer = format!("/payload/typed_definitions/{digest}");
    let (lower, darkmatter, _) = fresh();
    for (case, candidate) in [("a repeated pool key", repeated), ("a digest mismatch", mismatched)] {
        let directory = tempfile::tempdir().unwrap();
        let artifact = directory.path().join("shipped.json");
        let lifecycle = directory.path().join("globals.lifecycle.json");
        let staged = directory.path().join("lifecycle.candidate.json");
        std::fs::write(&artifact, b"previous artifact").unwrap();
        std::fs::write(&lifecycle, b"previous lifecycle").unwrap();
        let generation = || {
            Ok(generator::Generated {
                lower: lower.artifact().to_vec(),
                darkmatter: darkmatter.artifact().to_vec(),
                artifact: candidate.clone(),
                lifecycle: CHECKED_IN_LIFECYCLE.to_vec(),
            })
        };

        // Emitting prints no bytes and stages no lifecycle candidate.
        let (code, stdout, stderr) =
            run_generator(&["--lifecycle-output", staged.to_str().unwrap()], &artifact, compiled_lowers(), generation);
        assert_eq!((code, stdout.is_empty()), (1, true), "{case}: {stderr}");
        assert!(stderr.contains(&pointer), "{case}: the pool's diagnostic is reported: {stderr}");
        assert!(!staged.exists(), "{case}: no lifecycle candidate is written");

        // Checking a supplied artifact names the pool entry.
        let supplied = directory.path().join("supplied.json");
        std::fs::write(&supplied, &candidate).unwrap();
        let (code, stdout, stderr) =
            run_generator(&["--check", "--artifact", supplied.to_str().unwrap()], &artifact, compiled_lowers(), generation);
        assert_eq!((code, stdout.is_empty()), (1, true), "{case}: {stderr}");
        assert!(stderr.contains(&pointer) && stderr.contains("just shipped-schemas"), "{case}: {stderr}");

        // Writing replaces neither file.
        let (code, _, stderr) = run_generator(&["--write"], &artifact, compiled_lowers(), generation);
        assert_eq!(code, 1, "{case}: {stderr}");
        assert!(stderr.contains(&pointer), "{case}: {stderr}");
        assert_eq!(std::fs::read(&artifact).unwrap(), b"previous artifact", "{case}");
        assert_eq!(std::fs::read(&lifecycle).unwrap(), b"previous lifecycle", "{case}");
        assert!(!directory.path().join("shipped.json.tmp").exists(), "{case}");
    }
}


// ── Pooled single-use definitions ───────────────────────────────────────────

/// The size cap of Claudine's artifact once every value-reachable structured
/// named type is stored once and every kind record is complete.
const ARTIFACT_CAP: usize = 1_400_000;

/// The artifact the pooled assertions read: the checked-in bytes, which
/// `shipped_artifact_is_fresh` requires to equal the fresh generation.
fn pooled_artifact() -> (&'static [u8], &'static Value) {
    static VALUE: OnceLock<Value> = OnceLock::new();
    (CHECKED_IN, VALUE.get_or_init(|| serde_json::from_slice(CHECKED_IN).expect("the artifact is JSON")))
}

/// The payload of the registered record `path`.
fn registered_record<'a>(artifact: &'a Value, path: &str) -> &'a Value {
    let record = artifact["payload"]["registered"]
        .as_array()
        .expect("registered records")
        .iter()
        .find(|record| record["path"] == json!(path))
        .unwrap_or_else(|| panic!("a record for `{path}`"));
    assert!(record["payload"].is_object(), "`{path}` has a payload");
    &record["payload"]
}

/// The typed definition of `record` declared as `name` in the bundle file
/// `file`: its pool digest and body, resolved through the record's own
/// ordered digest list.
fn typed_definition<'a>(artifact: &'a Value, record: &Value, file: &str, name: &str) -> (String, &'a Value) {
    let pool = &artifact["payload"]["typed_definitions"];
    record["definitions"]
        .as_array()
        .expect("a digest list")
        .iter()
        .map(|digest| digest.as_str().expect("a digest"))
        .find(|digest| {
            let key = &pool[*digest][0];
            key["name"] == json!(name) && key["namespace"]["BundleFile"] == json!(format!("<claudine>/schemas/{file}"))
        })
        .map(|digest| (digest.to_string(), &pool[digest][1]["body"]))
        .unwrap_or_else(|| panic!("`{name}` from `{file}` is stored"))
}

/// The JSON Schema definition of `record` stored under the `$defs` key
/// `key`: its pool digest and body.
fn json_definition<'a>(artifact: &'a Value, record: &Value, key: &str) -> (String, &'a Value) {
    let pool = &artifact["payload"]["json_schema_definitions"];
    record["json_schema"]["$defs"]
        .as_array()
        .expect("a digest list")
        .iter()
        .map(|digest| digest.as_str().expect("a digest"))
        .find(|digest| pool[*digest][0] == json!(key))
        .map(|digest| (digest.to_string(), &pool[digest][1]))
        .unwrap_or_else(|| panic!("`$defs/{key}` is stored"))
}

/// The definition name each typed union arm references, in order (`[]`
/// marking an array of the reference, `None` an arm that is no reference).
fn typed_arm_refs(body: &Value) -> Vec<Option<String>> {
    body["Union"]
        .as_array()
        .expect("a union body")
        .iter()
        .map(|arm| {
            let name = arm["ty"]["Ref"]["name"].as_str()?;
            Some(if arm["is_array"] == json!(true) { format!("{name}[]") } else { name.to_string() })
        })
        .collect()
}

/// The `$defs` key each JSON Schema `anyOf` arm references, in order, with
/// the same marking as [`typed_arm_refs`].
fn json_arm_refs(body: &Value) -> Vec<Option<String>> {
    let key = |schema: &Value| schema["$ref"].as_str().and_then(|pointer| pointer.strip_prefix("#/$defs/")).map(str::to_string);
    body["anyOf"]
        .as_array()
        .expect("an anyOf body")
        .iter()
        .map(|arm| if arm["type"] == json!("array") { key(&arm["items"]).map(|name| format!("{name}[]")) } else { key(arm) })
        .collect()
}

/// The checked-in artifact is within its size cap.
#[test]
fn the_artifact_is_within_its_size_cap() {
    let (bytes, _) = pooled_artifact();
    assert!(bytes.len() <= ARTIFACT_CAP, "{} bytes, over the {ARTIFACT_CAP}-byte cap", bytes.len());
}

/// `schemas/composition.yaml` and each root arm of
/// `schemas/inline-composition.yaml` use the lifecycle `loop` once. Each use
/// is a reference, typed and lowered, keeping the property's description and
/// isolated marker at the use, and every record names one pooled `loop`
/// body, typed and JSON alike.
#[test]
fn every_composition_record_references_one_pooled_loop_body() {
    let (_, artifact) = pooled_artifact();
    let mut typed_digests = Vec::new();
    let mut json_digests = Vec::new();
    for path in ["schemas/composition.yaml", "schemas/inline-composition.yaml"] {
        let record = registered_record(artifact, path);
        let (typed_shapes, json_shapes): (Vec<&Value>, Vec<&Value>) = match record["union_arms"].as_array() {
            Some(arms) => (arms.iter().collect(), record["json_schema"]["anyOf"].as_array().expect("lowered arms").iter().collect()),
            None => (vec![&record["shape"]], vec![&record["json_schema"]]),
        };
        assert_eq!(typed_shapes.len(), json_shapes.len(), "{path}");
        if path.contains("inline") {
            assert_eq!(typed_shapes.len(), 2, "{path}: the prompt and sections arms");
        }
        for (arm, (typed, lowered)) in typed_shapes.iter().zip(&json_shapes).enumerate() {
            let typed = &typed["properties"]["loop"]["Single"];
            assert_eq!(typed["ty"]["Ref"]["name"], json!("loop"), "{path} arm {arm}: {typed}");
            assert_eq!(typed["ty"]["Ref"]["namespace"]["BundleFile"], json!("<claudine>/schemas/lifecycle-events.yaml"), "{path} arm {arm}");
            assert!(typed["constraints"].as_array().is_some_and(|constraints| constraints.contains(&json!("Isolated"))), "{path} arm {arm}: {typed}");
            let description = typed["description"].as_str().expect("the use keeps its description");
            assert_eq!(
                lowered["properties"]["loop"],
                json!({
                    "anyOf": [{ "type": "null" }, { "$ref": "#/$defs/loop" }],
                    "description": description,
                    "x-darkmatter-isolated": true,
                }),
                "{path} arm {arm}"
            );
        }
        typed_digests.push(typed_definition(artifact, record, "lifecycle-events.yaml", "loop").0);
        json_digests.push(json_definition(artifact, record, "loop").0);
    }
    typed_digests.dedup();
    json_digests.dedup();
    assert_eq!(typed_digests.len(), 1, "one typed `loop` body: {typed_digests:?}");
    assert_eq!(json_digests.len(), 1, "one JSON `loop` body: {json_digests:?}");
}

/// Each lifecycle bundle (`bundle`, `initialize-bundle`, `cancelled-bundle`)
/// is stored once per record, and the event's flattened `item` and
/// `then`/`else` body (`branch-stack`) both reference it among their ordered
/// arms: a body is an array of `item`, then `item`'s arms through the
/// bundle, and admits no call. A stack root (`start`, `initialize`,
/// `cancelled`), written inline at each event, is the same arms plus one
/// call written as a string.
#[test]
fn each_lifecycle_bundle_is_referenced_by_its_item_and_stack() {
    let (_, artifact) = pooled_artifact();
    let records = artifact["payload"]["registered"].as_array().expect("registered records");
    let composition = registered_record(artifact, "schemas/composition.yaml");
    let mut checked = 0;
    for record in records.iter().map(|record| &record["payload"]).filter(|payload| payload.is_object()) {
        let reaches_items = record["json_schema"]["$defs"].as_array().is_some_and(|digests| {
            digests.iter().any(|digest| artifact["payload"]["json_schema_definitions"][digest.as_str().unwrap()][0] == json!("item"))
        });
        if !reaches_items {
            continue;
        }
        checked += 1;
        for (bundle, item, branch, event) in [
            ("bundle", "item", "branch-stack", "start"),
            ("initialize-bundle", "initialize-item", "initialize-branch-stack", "initialize"),
            ("cancelled-bundle", "cancelled-item", "cancelled-branch-stack", "cancelled"),
        ] {
            typed_definition(artifact, record, "action.yaml", bundle);
            json_definition(artifact, record, bundle);
            for (item_arms, branch_arms) in [
                (
                    typed_arm_refs(typed_definition(artifact, record, "lifecycle-events.yaml", item).1),
                    typed_arm_refs(typed_definition(artifact, record, "lifecycle-events.yaml", branch).1),
                ),
                (
                    json_arm_refs(json_definition(artifact, record, item).1),
                    json_arm_refs(json_definition(artifact, record, branch).1),
                ),
            ] {
                let through = item_arms
                    .iter()
                    .position(|arm| arm.as_deref() == Some(bundle))
                    .unwrap_or_else(|| panic!("`{item}` references `{bundle}`: {item_arms:?}"));
                let mut expected = vec![Some(format!("{item}[]"))];
                expected.extend_from_slice(&item_arms[..=through]);
                assert_eq!(branch_arms, expected, "`{branch}` flattens `{item}` through `{bundle}`, with no call arm");
            }
            if !std::ptr::eq(record, composition) {
                continue;
            }
            // The root: the body's arms, then the call.
            let typed_root = &record["shape"]["properties"][event]["Single"]["ty"];
            let json_root = &record["json_schema"]["properties"][event];
            let typed_branch = typed_definition(artifact, record, "lifecycle-events.yaml", branch).1;
            let json_branch = json_definition(artifact, record, branch).1;
            let mut expected = typed_arm_refs(typed_branch);
            expected.push(None);
            assert_eq!(typed_arm_refs(typed_root), expected, "typed `{event}` is the body's arms and a call");
            let call = typed_root["Union"].as_array().and_then(|arms| arms.last()).expect("a call arm");
            assert_eq!(call["ty"], json!({ "Primitive": "String" }), "typed `{event}` call arm: {call}");
            assert!(call["constraints"].as_array().is_some_and(|constraints| constraints.contains(&json!("NoCoerce"))));
            let mut expected = vec![None];
            expected.extend(json_arm_refs(json_branch));
            expected.push(None);
            assert_eq!(json_arm_refs(json_root), expected, "lowered `{event}` is null, the body's arms, and a call");
            let arms = json_root["anyOf"].as_array().expect("a lowered union");
            assert_eq!(arms[0], json!({ "type": "null" }), "lowered `{event}`");
            assert_eq!(arms.last().unwrap()["type"], json!("string"), "lowered `{event}` call arm");
            assert_eq!(arms.last().unwrap()["x-darkmatter-no-coerce"], json!(true), "lowered `{event}` call arm");
        }
    }
    assert!(checked >= 2, "the composition records reach the lifecycle items");
}
