use super::*;
use crate::lifecycle::registry::generic_view;
use crate::markdown::schemas::catalog::{GlobalCatalog, GlobalRequirement};

const CATALOG_PATH: &str = "host/globals.yaml";
const ARTIFACT_PATH: &str = "host/globals.lifecycle.json";
const CATALOG_TEXT: &str = "kind: schema\ndescription: host\n$schema:\n    run:\n        count: \"number -> The pass.\"\n";

/// The `catalog_hash` of a one-namespace catalog whose file is
/// `CATALOG_TEXT`.
fn catalog_hash() -> String {
    let digests = std::collections::BTreeMap::from([(
        "schemas/run.yaml".to_string(),
        crate::config::registration::namespaces::member_digest(CATALOG_TEXT.as_bytes()),
    )]);
    crate::config::registration::namespaces::namespace_catalog_hash(&digests)
}

fn catalog() -> &'static GlobalCatalog {
    static CATALOG: std::sync::OnceLock<GlobalCatalog> = std::sync::OnceLock::new();
    CATALOG.get_or_init(|| {
        GlobalCatalog::from_documents(CATALOG_PATH, &[(CATALOG_PATH, CATALOG_TEXT)], &[GlobalRequirement::shape("run")])
            .expect("the test catalog loads")
    })
}

/// A host that renames `composed`, registers an outcome pair and an
/// iteration gate, declares a late global, and types it with its catalog.
fn host_registry() -> EventRegistry {
    let mut registry = EventRegistry::new("test");
    registry.rename(CoreEvent::Composed, "begin").unwrap();
    registry
        .declare_core_globals(CoreEvent::Composed, generic_view("test.begin", Availability::Unavailable(UnavailabilityReason::new("test.no-error").with_parameter("why", json!(1)))))
        .unwrap();
    for (name, position, role) in [
        ("won", Position::AfterComposition, Role::TerminalOutcome),
        ("lost", Position::AfterComposition, Role::TerminalOutcome),
        ("again", Position::AfterFinalize, Role::IterationGate),
    ] {
        registry
            .register(EventDescriptor::new(name, position, role, generic_view(&format!("test.{name}"), Availability::Available)))
            .unwrap();
    }
    registry.register_outcome_pair(OutcomePair::new("won", "lost").downgrade("won", "lost")).unwrap();
    registry.declare_host_global("run").unwrap();
    registry.register_global_catalog(catalog()).unwrap();
    registry.validate().unwrap();
    registry
}

fn options(registry: &EventRegistry) -> LifecycleParseOptions<'_> {
    LifecycleParseOptions {
        is_known_effect: &|name| name == "chime",
        authored: None,
        authored_values: None,
        unknown_verbs: UnknownVerbPolicy::IgnoreUnprovided((&["say"]).into()),
        registry,
    }
}

fn artifact(registry: &EventRegistry) -> String {
    lifecycle_artifact(&options(registry), &["chime", "unknown-one"], &catalog_hash())
}

fn load(text: &str) -> Result<HostLifecycleProfile, String> {
    HostLifecycleProfile::from_artifact_at(catalog(), &catalog_hash(), Path::new(ARTIFACT_PATH), FactsArtifact::Text(text))
}

#[test]
fn a_profile_round_trips_to_an_equal_registry_and_the_same_parse_options() {
    let registry = host_registry();
    let text = artifact(&registry);
    assert!(text.ends_with("}\n"));
    let profile = load(&text).expect("the artifact reads");
    assert_eq!(profile.registry().as_ref(), &registry);
    let rebuilt = profile.parse_options(None);
    assert_eq!(rebuilt.unknown_verbs, UnknownVerbPolicy::IgnoreUnprovided((&["say"]).into()));
    assert!((rebuilt.is_known_effect)("chime") && (rebuilt.is_known_effect)("Chime"));
    assert!(!(rebuilt.is_known_effect)("unknown-one"), "only accepted names are recorded");
    // Writing the rebuilt profile gives the same bytes.
    assert_eq!(lifecycle_artifact(&rebuilt, &["chime", "unknown-one"], &catalog_hash()), text);
}

#[test]
fn the_md_profile_round_trips() {
    let md = crate::lifecycle::md_host::parse_options(None);
    let text = lifecycle_artifact(&md, &[], &catalog_hash());
    let profile = load(&text).expect("the md artifact reads");
    assert_eq!(profile.registry().as_ref(), md.registry);
    assert_eq!(profile.parse_options(None).unknown_verbs, md.unknown_verbs);
}

/// Each problem is a reason naming the artifact; nothing is defaulted.
#[test]
fn an_absent_stale_or_lacking_artifact_is_refused_with_its_reason() {
    let text = artifact(&host_registry());
    let edit = |from: &str, to: &str| {
        assert!(text.contains(from), "{from}");
        text.replacen(from, to, 1)
    };
    let absent = HostLifecycleProfile::from_artifact_at(catalog(), &catalog_hash(), Path::new(ARTIFACT_PATH), FactsArtifact::Absent);
    let cases: Vec<(String, Result<HostLifecycleProfile, String>)> = vec![
        ("is absent".into(), absent),
        (
            "regenerate the artifact".into(),
            HostLifecycleProfile::from_artifact_at(catalog(), "0000", Path::new(ARTIFACT_PATH), FactsArtifact::Text(&text)),
        ),
        // A format 1 artifact (a catalog hashed by its bytes) is unknown, and
        // so is format 2, which had no `errors`.
        ("unknown `format_version` 1".into(), load(&edit("\"format_version\": 3", "\"format_version\": 1"))),
        ("unknown `format_version` 2".into(), load(&edit("\"format_version\": 3", "\"format_version\": 2"))),
        ("has no `errors` field".into(), load(&edit("\"errors\": [],", ""))),
        // With `global_catalog: true`, a bound global the catalog lacks.
        (
            "binds host global `walk` (`host_globals[0]`), which no namespace".into(),
            load(&edit("\"host_globals\": [\n    \"run\"\n  ]", "\"host_globals\": [\n    \"walk\"\n  ]")),
        ),
        // An outcome alternative whose event the artifact lacks.
        ("refuses".into(), load(&edit("\"name\": \"lost\"", "\"name\": \"dropped\""))),
        ("unknown field `extra`".into(), load(&edit("\"host\": \"test\"", "\"host\": \"test\", \"extra\": 1"))),
        ("duplicate key".into(), load(&edit("\"host\": \"test\"", "\"host\": \"test\", \"host\": \"x\""))),
        ("`global_catalog` a string".into(), load(&edit("\"global_catalog\": true", "\"global_catalog\": \"yes\""))),
        ("has no `effects` field".into(), load(&edit("\"effects\": [\n    \"chime\"\n  ],", ""))),
    ];
    for (needle, result) in cases {
        let reason = result.expect_err(&needle);
        assert!(reason.starts_with("the lifecycle artifact `host/globals.lifecycle.json`"), "{reason}");
        assert!(reason.contains(&needle), "{needle}: {reason}");
    }
}

/// Owned host-global names, an owned catalog, and an owned
/// `ignore_unprovided` list write exactly the bytes their static spellings
/// write, and the profile read back from them (which owns its data) writes
/// those bytes again.
#[test]
fn owned_globals_and_ignored_verbs_round_trip_with_unchanged_bytes() {
    let statics = artifact(&host_registry());
    let mut owned = EventRegistry::new("test");
    owned.rename(CoreEvent::Composed, "begin").unwrap();
    owned
        .declare_core_globals(CoreEvent::Composed, generic_view("test.begin", Availability::Unavailable(UnavailabilityReason::new("test.no-error").with_parameter("why", json!(1)))))
        .unwrap();
    for (name, position, role) in [
        ("won", Position::AfterComposition, Role::TerminalOutcome),
        ("lost", Position::AfterComposition, Role::TerminalOutcome),
        ("again", Position::AfterFinalize, Role::IterationGate),
    ] {
        owned
            .register(EventDescriptor::new(name, position, role, generic_view(&format!("test.{name}"), Availability::Available)))
            .unwrap();
    }
    owned.register_outcome_pair(OutcomePair::new("won", "lost").downgrade("won", "lost")).unwrap();
    owned.declare_host_global(String::from("run")).unwrap();
    owned.register_global_catalog(Arc::new(catalog().clone())).unwrap();
    owned.validate().unwrap();
    assert_eq!(owned, host_registry(), "owned and static registrations are equal");
    let options = LifecycleParseOptions {
        is_known_effect: &|name| name == "chime",
        authored: None,
        authored_values: None,
        unknown_verbs: UnknownVerbPolicy::IgnoreUnprovided(vec![String::from("say")].into()),
        registry: &owned,
    };
    let text = lifecycle_artifact(&options, &["chime", "unknown-one"], &catalog_hash());
    assert_eq!(text, statics);

    let profile = load(&text).expect("the artifact reads");
    let rebuilt = profile.parse_options(None);
    assert!(matches!(&rebuilt.unknown_verbs, UnknownVerbPolicy::IgnoreUnprovided(crate::lifecycle::VerbList::Shared(_))));
    assert!(rebuilt.unknown_verbs.ignores("say") && !rebuilt.unknown_verbs.ignores("shell"));
    assert_eq!(profile.registry().host_globals(), ["err", "timing", "run"]);
    assert_eq!(lifecycle_artifact(&rebuilt, &["chime", "unknown-one"], &catalog_hash()), statics);
}

/// The two owned collections, `host_globals` and
/// `unknown_verbs.ignore_unprovided`: absent, null, a wrong whole-field type,
/// a mixed list, and a wholly invalid list are refused naming the field or
/// element; an empty list is valid.
#[test]
fn owned_collection_fields_refuse_every_invalid_shape_and_admit_an_empty_list() {
    let text = artifact(&host_registry());
    let with = |edit: &dyn Fn(&mut serde_json::Map<String, Value>)| {
        let mut root: Value = serde_json::from_str(&text).unwrap();
        edit(root.as_object_mut().unwrap());
        load(&root.to_string())
    };
    let verbs = |list: Value| move |root: &mut serde_json::Map<String, Value>| {
        root.insert("unknown_verbs".to_string(), json!({ "ignore_unprovided": list.clone() }));
    };
    let globals = |list: Value| move |root: &mut serde_json::Map<String, Value>| {
        root.insert("host_globals".to_string(), list.clone());
    };
    let refused: Vec<(&str, Result<HostLifecycleProfile, String>)> = vec![
        ("has no `host_globals` field", with(&|root| drop(root.remove("host_globals")))),
        ("has `host_globals: null`", with(&globals(Value::Null))),
        ("`host_globals` a string instead of an array", with(&globals(json!("run")))),
        ("`host_globals[1]` a number instead of a string", with(&globals(json!(["run", 7])))),
        ("`host_globals[0]` a number instead of a string", with(&globals(json!([7])))),
        ("has no `unknown_verbs.ignore_unprovided` field", with(&|root| {
            root.insert("unknown_verbs".to_string(), json!({}));
        })),
        ("has `unknown_verbs.ignore_unprovided: null`", with(&verbs(Value::Null))),
        ("`unknown_verbs.ignore_unprovided` a string instead of an array", with(&verbs(json!("say")))),
        ("`unknown_verbs.ignore_unprovided[1]` a number", with(&verbs(json!(["say", 7])))),
        ("`unknown_verbs.ignore_unprovided[0]` a number", with(&verbs(json!([7])))),
    ];
    for (needle, result) in refused {
        let reason = result.expect_err(needle);
        assert!(reason.contains(needle), "{needle}: {reason}");
    }

    let empty_verbs = with(&verbs(json!([]))).expect("an empty verb list is valid");
    assert!(!empty_verbs.parse_options(None).unknown_verbs.ignores("say"));
    let empty_globals = with(&globals(json!([]))).expect("an empty host-global list is valid");
    assert_eq!(empty_globals.registry().host_globals(), ["err", "timing"]);
}

/// A profile read with a shared catalog holds that catalog itself (never a
/// copy) and releases it when dropped.
#[test]
fn a_profile_holds_the_shared_catalog_it_was_given_and_releases_it() {
    let shared = Arc::new(catalog().clone());
    let text = artifact(&host_registry());
    let profile = HostLifecycleProfile::from_artifact_at(Arc::clone(&shared), &catalog_hash(), Path::new(ARTIFACT_PATH), FactsArtifact::Text(&text))
        .expect("the artifact reads");
    match profile.registry().global_catalog_handle() {
        Some(CatalogHandle::Shared(held)) => assert!(Arc::ptr_eq(held, &shared)),
        other => panic!("the shared catalog: {other:?}"),
    }
    drop(profile);
    assert_eq!(Arc::strong_count(&shared), 1, "nothing else holds the catalog");
}

/// The published error codes round-trip sorted, each with its detail names
/// in the host's order; a host that publishes none reads as empty.
#[test]
fn error_codes_round_trip_sorted_with_their_detail() {
    let registry = host_registry();
    let errors: [(&str, &[&str]); 2] = [("test.second", &["b", "a"]), ("test.first", &[])];
    let text = lifecycle_artifact_with_errors(&options(&registry), &[], &catalog_hash(), &errors);
    assert!(text.find("test.first") < text.find("test.second"), "{text}");
    let profile = load(&text).expect("the artifact reads");
    let codes: Vec<(&str, Vec<&str>)> = profile
        .error_codes()
        .iter()
        .map(|(code, detail)| (code.as_str(), detail.iter().map(String::as_str).collect()))
        .collect();
    assert_eq!(codes, [("test.first", vec![]), ("test.second", vec!["b", "a"])]);
    assert!(load(&artifact(&registry)).expect("reads").error_codes().is_empty());
}

/// An `errors` entry the reader cannot trust refuses the whole profile, at
/// the entry's field.
#[test]
fn a_malformed_error_code_entry_is_refused_at_its_field() {
    let registry = host_registry();
    let errors: [(&str, &[&str]); 2] = [("test.first", &["a"]), ("test.second", &[])];
    let text = lifecycle_artifact_with_errors(&options(&registry), &[], &catalog_hash(), &errors);
    let mut root: Value = serde_json::from_str(&text).unwrap();
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut edited = root.clone();
        edit(&mut edited);
        serde_json::to_string_pretty(&edited).unwrap()
    };
    for (needle, edited) in [
        ("`errors` an object", with(&|root| root["errors"] = json!({}))),
        ("`errors[0]` has unknown field `description`", with(&|root| root["errors"][0]["description"] = json!("x"))),
        ("has no `errors[1].detail` field", with(&|root| { root["errors"][1].as_object_mut().unwrap().remove("detail"); })),
        ("`errors[0].detail[0]` a number", with(&|root| root["errors"][0]["detail"][0] = json!(7))),
        ("`errors[1].code` `test.first`", with(&|root| root["errors"][1]["code"] = json!("test.first"))),
    ] {
        let reason = load(&edited).expect_err(needle);
        assert!(reason.contains(needle), "{needle}: {reason}");
    }
    root["errors"] = json!([]);
    load(&serde_json::to_string_pretty(&root).unwrap()).expect("an empty list reads");
}

/// Every refusal carries the site the reader judged it at; the reason is
/// never read back for it, so a field name that reads like a path, or like
/// another reason, is still one field.
#[test]
fn a_refusal_carries_the_site_the_reader_judged_it_at() {
    let text = artifact(&host_registry());
    let root: Value = serde_json::from_str(&text).unwrap();
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut edited = root.clone();
        edit(&mut edited);
        serde_json::to_string_pretty(&edited).unwrap()
    };
    let without = |key: &'static str| with(&move |root| { root.as_object_mut().unwrap().remove(key); });
    let site = |text: &str, hash: &str| {
        HostLifecycleProfile::from_artifact_located(catalog(), hash, Path::new(ARTIFACT_PATH), FactsArtifact::Text(text))
            .expect_err("the artifact is refused")
            .1
    };
    let field = |segments: &[&str]| Some(ReasonSite::Field(segments.iter().map(|segment| (*segment).to_string()).collect()));
    let hash = catalog_hash();
    for (label, edited, expected) in [
        ("not an object", "[]".to_string(), field(&[])),
        ("an absent field is at the object lacking it", without("effects"), field(&[])),
        ("an absent nullable field", without("outcome_pair"), field(&[])),
        ("a null field is at the field", with(&|root| root["effects"] = Value::Null), field(&["effects"])),
        ("an absent nested field", with(&|root| { root["events"][1].as_object_mut().unwrap().remove("globals"); }), field(&["events", "1"])),
        ("a wrong type", with(&|root| root["events"][0]["name"] = json!(7)), field(&["events", "0", "name"])),
        ("an unknown field", with(&|root| root["extra"] = json!(1)), field(&["extra"])),
        ("an unknown field whose name reads like a path", with(&|root| root["a.b[0]"] = json!(1)), field(&["a.b[0]"])),
        (
            "an unknown field whose name reads like another reason",
            with(&|root| root["records catalog hash"] = json!(1)),
            field(&["records catalog hash"]),
        ),
        ("an unknown nested field", with(&|root| root["events"][1]["extra"] = json!(1)), field(&["events", "1", "extra"])),
        ("an unknown format", with(&|root| root["format_version"] = json!(99)), field(&["format_version"])),
        ("an unbound host global", with(&|root| root["host_globals"][0] = json!("walk")), field(&["host_globals", "0"])),
        ("a core event listed twice", with(&|root| { let first = root["events"][0].clone(); root["events"].as_array_mut().unwrap().push(first); }), field(&["events"])),
        ("a missing core event", with(&|root| { root["events"].as_array_mut().unwrap().remove(0); }), field(&["events"])),
        ("a refused registration", with(&|root| root["outcome_pair"]["succeeded"] = json!("dropped")), None),
        ("text that is not JSON", "{\n  \"host\": ".to_string(), Some(ReasonSite::Position(2, 10))),
    ] {
        assert_eq!(site(&edited, &hash), expected, "{label}");
    }
    assert_eq!(site(&text, "0000"), field(&["catalog_hash"]), "another catalog's hash");
}
