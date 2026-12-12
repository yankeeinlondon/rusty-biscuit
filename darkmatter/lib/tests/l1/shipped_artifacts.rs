//! Darkmatter's shipped artifact (`darkmatter::markdown::schemas::shipped`):
//! the checked-in prepared form of its compiled-in schema sources.
//!
//! The reader under test is Darkmatter's payload loader
//! ([`Registry::load_over`] over the shared `simplified_schema::shipped`
//! decoder, whose document and header matrices simplified-schema's suite
//! covers). Invalid data is refused with a `FallbackReason` and a JSON
//! pointer, and each refused item is prepared from the compiled text, with
//! results equal to the accepted artifact's. A refusal at load (layout,
//! header, or payload member list) refuses the whole artifact: no entry of it
//! is exposed. A section refused on first read refuses only the views that
//! read it; the other sections still serve. Listed exception: a `null`
//! catalog `description` is a valid record (`None`), while an absent one is
//! malformed.
//!
//! Every row edits one member of the checked-in artifact (which
//! `shipped_artifact_is_fresh` proves current) in memory; nothing here writes
//! a repository file or a production registry.

use std::sync::OnceLock;

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::FunctionCatalog;
use darkmatter::markdown::schemas::DarkmatterSchemas;
use darkmatter::markdown::schemas::catalog::{DARKMATTER_GLOBALS, GlobalCatalog};
use darkmatter::markdown::schemas::shipped::{self, DarkmatterPayload, FreshDarkmatter, Registry};
use serde_json::{Value, json};
use simplified_schema::embedded::{EmbeddedDocument, ShippedSources};
use simplified_schema::shipped::{self as mechanism, DependencyFingerprint, FallbackReason, FreshLower, LowerArtifact};

use crate::request_support::context_at;

#[path = "../../examples/shipped_schemas.rs"]
#[allow(dead_code)]
mod generator;

/// The checked-in artifact, as the library embeds it.
const CHECKED_IN: &[u8] = include_bytes!("../../generated/shipped.json");

/// One fresh, uncached generation of both artifacts per test process.
fn fresh() -> &'static (FreshLower, FreshDarkmatter) {
    static FRESH: OnceLock<(FreshLower, FreshDarkmatter)> = OnceLock::new();
    FRESH.get_or_init(|| {
        let lower = FreshLower::prepare().expect("the library's sources generate");
        let darkmatter = FreshDarkmatter::prepare(&lower).expect("Darkmatter's sources generate");
        (lower, darkmatter)
    })
}

/// The process's current Simplified Schema artifact as a dependency.
fn current_lower() -> LowerArtifact {
    simplified_schema::shipped::registry::registry().as_dependency()
}

fn checked_in_value() -> Value {
    serde_json::from_slice(CHECKED_IN).expect("the artifact is JSON")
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

fn decoded_checked_in() -> DarkmatterPayload {
    serde_json::from_value(checked_in_value()["payload"].clone()).expect("the payload decodes")
}

/// A document whose frontmatter breaks the baseline (`title` is a string)
/// and a `timing` typed through the reserved namespace, as the problems a
/// validation reports.
fn validation_problems(attach: impl FnOnce(DarkmatterSchemas) -> DarkmatterSchemas) -> Vec<(String, String)> {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical temp dir");
    let schemas = attach(DarkmatterSchemas::new(context_at(&root)));
    let markdown: Markdown =
        "---\n$schema:\n  t: timing@darkmatter:timing\ntitle: 5\nt:\n  document_ms: soon\n---\nBody\n".into();
    let report = schemas.validate(&markdown).expect("the schema prepares");
    let mut problems: Vec<(String, String)> =
        report.problems.iter().map(|problem| (problem.path.clone(), problem.message.clone())).collect();
    problems.sort();
    problems
}

// ── Freshness and round trip ────────────────────────────────────────────────

#[test]
fn shipped_artifact_is_fresh() {
    // Freshly prepares the library's envelope definitions and every
    // Darkmatter source, uncached, and compares the encoding byte for byte.
    // The other packages' inputs are spelled for CI's test-input index, so a
    // change to them (which regenerates the lower artifact) runs this test.
    let _ = include_bytes!("../../../../simplified-schema/lib/generated/shipped.json");
    let _ = include_str!("../../../../content-policy/schemas/content-policy.yaml");
    let _ = include_str!("../../../../simplified-schema/schemas/schema-trigger.yaml");
    let _ = include_str!("../../../../simplified-schema/schemas/schema.yaml");
    let _ = include_str!("../../../../simplified-schema/schemas/yaml-schema.yaml");
    // The other packages' code whose behavior decides the artifact's bytes
    // (declared as `source-inputs` in Darkmatter's manifest): parsing,
    // admission, resolution, lowering, the recorded kinds and function
    // examples, encoding, and the canonical digests the baseline record
    // stores. Code that only checks or rejects is not listed.
    let _ = include_str!("../../../../biscuit-hash/lib/src/json.rs");
    let _ = include_str!("../../../../biscuit-hash/lib/src/xx.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/claims.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/embedded.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/envelope.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/example.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/expression/ast.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/expression/lexer.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/expression/parser.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/file_match.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/format.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/numeric.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/numeric/ingress.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/origin.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/resolve.rs");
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
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/serialize.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/source.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/standalone.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/types.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/simplified/yaml_scalar.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/validate.rs");
    let _ = include_str!("../../../../simplified-schema/lib/src/yaml_documents/registry.rs");
    let checked_in = include_bytes!("../../generated/shipped.json");
    let fresh = shipped::generate().expect("fresh generation");
    if let Err(stale) = mechanism::check_fresh(checked_in, &fresh, shipped::ARTIFACT_PATH, shipped::REGENERATE_COMMAND) {
        panic!("{stale}");
    }
}

#[test]
fn a_mutated_source_fails_freshness_and_acceptance_naming_the_command() {
    let mutated: Vec<EmbeddedDocument<'static>> = shipped::sources()
        .iter()
        .map(|document| EmbeddedDocument {
            path: document.path,
            text: if document.path == "darkmatter/registration/partials/timing.yaml" {
                Box::leak(format!("{}\n# edited\n", document.text).into_boxed_str())
            } else {
                document.text
            },
        })
        .collect();
    let lower = [fresh().0.as_dependency()];
    let descriptor = shipped::descriptor_over(&mutated, &lower);
    let regenerated = mechanism::generate(&descriptor, &decoded_checked_in()).unwrap();
    let stale = mechanism::check_fresh(CHECKED_IN, &regenerated, shipped::ARTIFACT_PATH, shipped::REGENERATE_COMMAND)
        .expect_err("an edited source changes the header");
    assert!(stale.to_string().contains("just shipped-schemas"), "{stale}");
    let refusal = mechanism::accept::<DarkmatterPayload, _>(&descriptor, Some(CHECKED_IN), |_, payload| Ok(payload))
        .expect_err("the checked-in artifact no longer describes the edited text");
    assert_eq!(refusal.reason, FallbackReason::SourceMismatch);
    assert!(refusal.pointer.as_deref().is_some_and(|pointer| pointer.ends_with("/digest")), "{refusal}");
}

#[test]
fn the_checked_in_artifact_round_trips_to_uncached_preparation_in_order() {
    let lower = [current_lower()];
    let accepted = mechanism::accept::<DarkmatterPayload, _>(
        &shipped::descriptor_over(shipped::sources(), &lower),
        Some(CHECKED_IN),
        |_, payload| Ok(payload),
    )
    .expect("the checked-in artifact is accepted");
    let uncached = shipped::prepare_payload(&fresh().0).expect("uncached preparation");
    assert_eq!(accepted.payload(), &uncached);
    // `Value` and map equality ignore order; the encoding does not.
    assert_eq!(serde_json::to_string(accepted.payload()).unwrap(), serde_json::to_string(&uncached).unwrap());

    // Ordered metadata as consumers observe it, through the accepted views.
    let registry = Registry::load(Some(CHECKED_IN));
    assert!(registry.refusal().is_none(), "{:?}", registry.refusal());
    let globals: Vec<&str> = registry.global_catalog().globals().map(|global| global.name()).collect();
    assert_eq!(globals, ["fm", "ctx", "current", "env", "err", "timing"]);
    assert_eq!(
        registry.global_catalog(),
        &GlobalCatalog::from_record(uncached.catalog.clone(), DARKMATTER_GLOBALS).unwrap()
    );
    let order = |catalog: &FunctionCatalog| -> Vec<(String, String, usize, usize)> {
        catalog
            .descriptors
            .iter()
            .map(|descriptor| (descriptor.category.to_string(), descriptor.name.to_string(), descriptor.order, descriptor.overload))
            .collect()
    };
    assert_eq!(order(registry.function_catalog()), order(&uncached.functions));
    assert_eq!(registry.function_catalog().categories, uncached.functions.categories);
    assert!(
        registry.function_catalog().named_type_names().eq(uncached.functions.named_type_names()),
        "named helper types keep authored order"
    );
    assert_eq!(registry.effect_catalog(), &uncached.effects);
    let fm = registry.global_catalog().global("fm").unwrap();
    let uncached_fm = &uncached.catalog.globals[0];
    assert!(fm.definitions().iter().map(|(key, _)| key).eq(uncached_fm.definitions.iter().map(|(key, _)| key)));
    let tables: Vec<&str> = uncached.named_types.tables.iter().map(|table| table.identity.as_str()).collect();
    assert_eq!(tables.first(), Some(&"darkmatter/registration/partials/fm.yaml"), "tables follow the source table");
    assert_eq!(registry.inline_baseline(), &uncached.inline_baseline);
    assert_eq!(registry.baseline_json_schema(), &uncached.baseline.json_schema);
    assert_eq!(
        uncached.baseline.digest,
        mechanism::CanonicalDigestRecord::of(&uncached.baseline.json_schema),
        "the baseline's recorded digest is the canonical digest of its lowered schema"
    );
}

#[test]
fn fresh_generation_is_deterministic_and_ignores_checked_in_artifacts() {
    let (lower, darkmatter) = fresh();
    assert_eq!(darkmatter.artifact(), FreshDarkmatter::prepare(lower).unwrap().artifact());
    assert_eq!(darkmatter.artifact().last(), Some(&b'\n'));
    assert!(!darkmatter.artifact().ends_with(b"\n\n"));
    assert_eq!(darkmatter.as_dependency(), Registry::load(Some(CHECKED_IN)).as_dependency());
}

// ── Accepted lookups ────────────────────────────────────────────────────────

/// A cold process reads every shipped item from the accepted artifacts:
/// nothing is prepared from text and the baseline check does not run.
#[cfg(feature = "work-counters")]
#[test]
fn cold_accepted_lookups_prepare_nothing_and_skip_the_baseline_check() {
    use darkmatter::work_counters::{Work, snapshot};
    let before = snapshot();
    assert!(shipped::registry().refusal().is_none(), "{:?}", shipped::registry().refusal());
    let _ = darkmatter::markdown::schemas::darkmatter_base_json_schema_ref();
    let _ = darkmatter::markdown::schemas::darkmatter_base_schema();
    let _ = GlobalCatalog::darkmatter();
    // The report groups read the accepted catalog's `ctx` list.
    assert_eq!(darkmatter::markdown::compose::context::context_variable_groups().len(), 11);
    let kinds = darkmatter::markdown::schemas::shipped_kind_registry();
    assert!(kinds.claim("schema-trigger").is_some());
    assert!(!darkmatter::markdown::compose::expression::expression_function_catalog().descriptors.is_empty());
    assert!(!darkmatter::effects::effect_function_catalog().descriptors.is_empty());
    let problems = validation_problems(|schemas| schemas.with_darkmatter_baseline_json_schema().expect("attaches"));
    assert!(problems.iter().any(|(path, _)| path == "/t/document_ms"), "the reserved namespace typed `t`: {problems:?}");
    let work = snapshot().since(&before);
    assert_eq!(work.get(Work::ShippedRuntimePreparation), 0, "{:?}", work.nonzero());
    assert_eq!(work.get(Work::BaselineCheck), 0, "{:?}", work.nonzero());
    assert_eq!(work.get(Work::ArtifactAccept), 2, "the library's and Darkmatter's artifacts: {:?}", work.nonzero());
}

// ── Fallback: a refused artifact prepares each item from text ───────────────

/// Compact JSON of a served or prepared value, for order-sensitive equality.
fn compact<T: serde::Serialize + ?Sized>(value: &T) -> String {
    serde_json::to_string(value).expect("serializable")
}

/// The served global catalog as its compact record. `GlobalCatalog` equality
/// ignores the order inside each global's definition and table.
fn globals_view(registry: &Registry) -> String {
    use darkmatter::markdown::schemas::catalog::{DARKMATTER_CATALOG_IDENTITY, GlobalCatalogRecord};
    compact(&GlobalCatalogRecord::of(DARKMATTER_CATALOG_IDENTITY, registry.global_catalog()))
}

/// Loads `bytes` over `lower`, checks the refusal (of the whole artifact,
/// or of the section a consumer reads), and checks that every fallback view
/// equals the accepted artifact's and that a validation through the
/// fallback baseline runs the baseline check and reports the same problems.
#[track_caller]
fn assert_falls_back(bytes: Option<&[u8]>, lower: LowerArtifact, reason: FallbackReason, pointer: &str) {
    let refused = Registry::load_over(bytes, lower);
    let refusal = refused.check_all().expect_err("the artifact or a section is refused");
    assert_eq!(refusal.reason, reason, "{refusal}");
    assert!(refusal.pointer.as_deref().unwrap_or("").starts_with(pointer), "pointer is not under `{pointer}`: {refusal}");
    if refused.refusal().is_some() {
        assert!(refused.named_types().is_none(), "no entry of a refused artifact is served");
        assert_eq!(refused.as_dependency(), LowerArtifact::Refused { owner: shipped::OWNER.into() });
    }

    let accepted = Registry::load(Some(CHECKED_IN));
    assert_eq!(refused.global_catalog(), accepted.global_catalog());
    assert_eq!(refused.baseline_json_schema(), accepted.baseline_json_schema());
    assert_eq!(refused.inline_baseline(), accepted.inline_baseline());
    assert_eq!(refused.function_catalog(), accepted.function_catalog());
    assert_eq!(refused.effect_catalog(), accepted.effect_catalog());
    // The equalities above ignore member order inside each map; the compact
    // forms do not.
    assert_eq!(globals_view(&refused), globals_view(&accepted));
    assert_eq!(compact(refused.baseline_json_schema()), compact(accepted.baseline_json_schema()));
    assert_eq!(compact(refused.inline_baseline()), compact(accepted.inline_baseline()));
    assert_eq!(compact(refused.function_catalog()), compact(accepted.function_catalog()));
    assert_eq!(compact(refused.effect_catalog()), compact(accepted.effect_catalog()));
    let claims = |registry: &Registry| -> Vec<(String, Vec<String>)> {
        registry
            .shipped_kind_registry()
            .claims()
            .map(|(kind, claim)| match claim {
                simplified_schema::yaml_documents::Claim::Healthy(definition) => {
                    (kind.to_string(), vec![definition.resolved().json_schema.to_string()])
                }
                other => panic!("a shipped claim is healthy: {other:?}"),
            })
            .collect()
    };
    assert_eq!(claims(&refused), claims(&accepted));

    #[cfg(feature = "work-counters")]
    let before = darkmatter::work_counters::snapshot();
    let fallback = validation_problems(|schemas| schemas.with_darkmatter_baseline_in(&refused).expect("attaches"));
    // Only a baseline prepared from text is checked again; a refused section
    // other than the catalog's or the baseline's keeps the accepted one.
    #[cfg(feature = "work-counters")]
    assert_eq!(
        darkmatter::work_counters::snapshot().since(&before).get(darkmatter::work_counters::Work::BaselineCheck),
        u64::from(!refused.baseline_is_accepted())
    );
    let ordinary = validation_problems(|schemas| schemas.with_darkmatter_baseline_in(&accepted).expect("attaches"));
    assert!(!ordinary.is_empty());
    assert_eq!(fallback, ordinary);
}

fn edited(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut value = checked_in_value();
    edit(&mut value);
    encode(&value)
}

#[test]
fn missing_bytes_fall_back() {
    assert_falls_back(None, current_lower(), FallbackReason::MissingArtifact, "");
}

#[test]
fn malformed_json_falls_back() {
    assert_falls_back(Some(&CHECKED_IN[..CHECKED_IN.len() / 2]), current_lower(), FallbackReason::MalformedArtifact, "");
}

#[test]
fn a_source_mismatch_falls_back() {
    let bytes = edited(|value| value["header"]["sources"][0]["digest"] = json!("0000000000000000"));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::SourceMismatch, "/header/sources/0/digest");
}

#[test]
fn a_version_1_artifact_falls_back_to_the_compiled_baseline() {
    // An artifact written before the compact wire is refused at its header
    // (nothing of it is decoded), and the baseline prepared from text equals
    // the accepted one (`assert_falls_back` compares every view).
    let bytes = edited(|value| value["header"]["wire_version"] = json!(1));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::UnsupportedWireVersion, "/header/wire_version");
    let refused = Registry::load_over(Some(&bytes), current_lower());
    assert_eq!(refused.refusal().map(|refusal| refusal.pointer.as_deref()), Some(Some("/header/wire_version")));
    assert!(!refused.baseline_is_accepted());
    let accepted = Registry::load(Some(CHECKED_IN));
    assert_eq!(refused.baseline_json_schema(), accepted.baseline_json_schema());
    assert_eq!(compact(refused.baseline_json_schema()), compact(accepted.baseline_json_schema()));
}

#[test]
fn another_preparation_revision_falls_back() {
    let bytes = edited(|value| value["header"]["preparation_revision"] = json!(shipped::PREPARATION_REVISION + 1));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::PreparationRevisionMismatch, "/header/preparation_revision");
}

#[test]
fn a_malformed_record_falls_back() {
    let bytes = edited(|value| value["payload"]["functions"]["descriptors"][0]["order"] = json!("first"));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::MalformedArtifact, "/payload/functions/descriptors/0/order");
    let registry = Registry::load(Some(&bytes));
    assert!(registry.refusal().is_none() && registry.baseline_is_accepted(), "only the functions section is refused");
}

#[test]
fn a_refused_catalog_section_refuses_the_baseline_typed_by_it() {
    let bytes = edited(|value| value["payload"]["catalog"]["globals"][0]["name"] = json!(5));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::MalformedArtifact, "/payload/catalog/globals/0/name");
    assert!(!Registry::load(Some(&bytes)).baseline_is_accepted(), "the baseline falls back with its catalog");
}

#[cfg(feature = "work-counters")]
#[test]
fn reading_the_baseline_decodes_no_unrelated_section() {
    use darkmatter::work_counters::{Work, snapshot};
    // A broken functions section is never read when only the baseline is.
    let bytes = edited(|value| value["payload"]["functions"] = json!("broken"));
    let registry = Registry::load(Some(&bytes));
    let before = snapshot();
    assert!(registry.baseline_is_accepted());
    let _ = registry.global_catalog();
    assert_eq!(snapshot().since(&before).get(Work::ArtifactFallbackMalformed), 0, "the functions section was not decoded");
    let _ = registry.function_catalog();
    assert_eq!(snapshot().since(&before).get(Work::ArtifactFallbackMalformed), 1, "reading it refuses it once");
}

#[test]
fn an_unusable_record_falls_back() {
    let bytes = edited(|value| value["payload"]["catalog"]["globals"][1]["name"] = json!("fm"));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::UnusableRecord, "/payload/catalog/globals/1/name");
}

#[test]
fn a_stale_lower_artifact_refuses_darkmatter_even_when_its_bytes_match_the_header() {
    // The lower artifact is stale (an older revision), and Darkmatter's
    // artifact was generated over exactly those stale bytes, so the header
    // digests agree; the lower refusal alone refuses it.
    use simplified_schema::shipped::registry as lower;
    let mut stale: Value = serde_json::from_slice(lower::ARTIFACT).unwrap();
    stale["header"]["preparation_revision"] = json!(lower::PREPARATION_REVISION + 1);
    let stale = encode(&stale);
    let over_stale = [LowerArtifact::Current(DependencyFingerprint::of_bytes(lower::OWNER, lower::PREPARATION_REVISION, &stale))];
    let generated = mechanism::generate(&shipped::descriptor_over(shipped::sources(), &over_stale), &decoded_checked_in()).unwrap();
    let stale_lower = lower::Registry::load(Some(&stale));
    assert_eq!(stale_lower.refusal().map(|refusal| refusal.reason), Some(FallbackReason::PreparationRevisionMismatch));
    assert_falls_back(Some(&generated), stale_lower.as_dependency(), FallbackReason::DependencyMismatch, "/header/dependencies");
}

#[test]
fn a_custom_shipped_sources_under_darkmatter_s_paths_is_parsed_not_served() {
    // The same namespace, folder, and paths as Darkmatter's, with another
    // `timing.yaml`: the attached artifact tables describe other text, so
    // the resolver parses this one.
    const DOCUMENTS: &[EmbeddedDocument<'static>] = &[
        EmbeddedDocument {
            path: "darkmatter/registration/partials/timing.yaml",
            text: "kind: schema\ntypes:\n  timing:\n    document_ms: string\n",
        },
        EmbeddedDocument { path: "host/main.yaml", text: "kind: schema\n$schema:\n  t: timing@darkmatter:timing\n" },
    ];
    assert!(shipped::registry().named_types().is_some(), "the process artifact is accepted");
    let custom = ShippedSources::new("darkmatter:", "darkmatter/registration/partials", DOCUMENTS).with_prepared(&shipped::NAMED_TYPES);
    let resolved = simplified_schema::resolve::prepare_embedded_schema("host/main.yaml", DOCUMENTS, custom).expect("resolves");
    // `t` stores its object once; the stored body is the custom text's.
    let member = resolved.json_schema["properties"]["t"].to_string();
    assert!(member.contains("\"#/$defs/timing\""), "`t` references the stored type: {member}");
    let body = resolved.json_schema["$defs"]["timing"].to_string();
    assert!(body.contains("\"string\"") && !body.contains("\"integer\""), "the custom text typed `t`: {body}");
}

// ── Payload record validators ───────────────────────────────────────────────

/// Loads one edited checked-in artifact and checks its refusal.
#[track_caller]
fn assert_record_refused(bytes: Vec<u8>, reason: FallbackReason, pointer: &str) {
    let refusal = Registry::load(Some(&bytes)).check_all().expect_err("the artifact or a section is refused");
    assert_eq!(refusal.reason, reason, "{refusal}");
    assert!(refusal.pointer.as_deref().unwrap_or("").starts_with(pointer), "pointer is not under `{pointer}`: {refusal}");
}

macro_rules! refused {
    ($($name:ident: $edit:expr => $reason:ident at $pointer:expr;)*) => {$(
        #[test]
        fn $name() {
            assert_record_refused(edited($edit), FallbackReason::$reason, $pointer);
        }
    )*};
}

fn remove(value: &mut Value, pointer: &str) {
    let (parent, key) = pointer.rsplit_once('/').unwrap();
    value.pointer_mut(parent).unwrap().as_object_mut().unwrap().shift_remove(key);
}

#[test]
fn the_re_encoded_checked_in_artifact_is_the_accepted_control() {
    assert_eq!(edited(|_| {}), CHECKED_IN, "re-encoding is byte-identical");
    assert_eq!(Registry::load(Some(CHECKED_IN)).check_all(), Ok(()));
}

#[test]
fn a_null_catalog_description_is_none_and_an_absent_one_is_malformed() {
    let null = Registry::load(Some(&edited(|value| value["payload"]["catalog"]["description"] = Value::Null)));
    assert_eq!(null.check_all(), Ok(()));
    assert_eq!(null.global_catalog().description(), None);
    assert_record_refused(
        edited(|value| remove(value, "/payload/catalog/description")),
        FallbackReason::MalformedArtifact,
        "/payload/catalog",
    );
}

/// A valid authored position for the `ctx` global.
fn provenance() -> Value {
    let member = json!({ "source": "darkmatter/partials/context.yaml", "line": 3, "column": 5 });
    json!({ "source": "darkmatter/ctx.yaml", "line": 2, "column": 12, "members": { "cwd": member } })
}

#[test]
fn a_recorded_position_is_served_and_a_null_one_is_none() {
    let served = |provenance: Value| {
        let registry = Registry::load(Some(&edited(|value| value["payload"]["catalog"]["globals"][1]["provenance"] = provenance)));
        assert_eq!(registry.check_all(), Ok(()));
        registry.global_catalog().global("ctx").expect("ctx").provenance().cloned()
    };
    let located = served(provenance()).expect("the position is served");
    assert_eq!((located.source.as_str(), located.line, located.column), ("darkmatter/ctx.yaml", 2, 12));
    assert_eq!(located.members["cwd"].line, 3);
    assert_eq!(served(Value::Null), None);
}

/// The compiled sources supply the same catalog, positions included, when an
/// artifact's record of them cannot be read.
#[test]
fn an_unreadable_provenance_falls_back() {
    let bytes = edited(|value| remove(value, "/payload/catalog/globals/1/provenance"));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::MalformedArtifact, "/payload/catalog/globals/1");
}

// ── The `ctx` categories record ─────────────────────────────────────────────

const CTX: &str = "/payload/catalog/globals/1";

/// The checked-in artifact with `edit` applied to the `ctx` record's
/// `categories`.
fn with_categories(edit: impl FnOnce(&mut Value)) -> Vec<u8> {
    edited(|value| edit(value.pointer_mut(&format!("{CTX}/categories")).expect("ctx records categories")))
}

/// The `ctx` member `name`'s recorded constraints.
fn ctx_constraints<'v>(value: &'v mut Value, name: &str) -> &'v mut Vec<Value> {
    value
        .pointer_mut(&format!("{CTX}/definition/Single/ty/InlineObject/properties/{name}/Single/constraints"))
        .and_then(Value::as_array_mut)
        .unwrap_or_else(|| panic!("ctx.{name} records constraints"))
}

/// The accepted record serves `ctx`'s list as the sources prepare it: the
/// fallback catalog's categories, positions, and members equal the
/// accepted ones for a missing, stale, and invalid-category artifact, and the
/// report groups are the accepted catalog's.
#[test]
fn accepted_and_fallback_catalogs_serve_the_same_categories() {
    let accepted = Registry::load(Some(CHECKED_IN));
    let ctx = accepted.global_catalog().global("ctx").expect("ctx");
    let categories = ctx.categories().expect("ctx lists categories");
    assert_eq!(categories.first().map(|c| (c.name.as_str(), c.line, c.column)), Some(("Invocation", 5, 7)));
    assert_eq!(accepted.global_catalog().global("current").and_then(|current| current.categories()), None);

    let stale = edited(|value| value["header"]["preparation_revision"] = json!(shipped::PREPARATION_REVISION + 1));
    let invalid = with_categories(|categories| categories[0]["name"] = json!("Start"));
    for bytes in [None, Some(stale.as_slice()), Some(invalid.as_slice())] {
        let fallback = Registry::load(bytes);
        assert!(fallback.check_all().is_err());
        let served = fallback.global_catalog().global("ctx").expect("ctx");
        assert_eq!(served.categories(), ctx.categories());
        assert_eq!(served.provenance(), ctx.provenance());
        assert_eq!(compact(served.definition()), compact(ctx.definition()));
    }

    // The process's report rows are a projection of the accepted `ctx`.
    let groups = darkmatter::markdown::compose::context::context_variable_groups();
    let names: Vec<&str> = groups.iter().map(|group| group.category.name.as_str()).collect();
    assert_eq!(names, categories.iter().map(|c| c.name.as_str()).collect::<Vec<_>>());
    for group in groups {
        for descriptor in &group.members {
            let member = ctx.member(descriptor.name).expect("a ctx member");
            let simplified_schema::PropertyDef::Single(atom) = member else { panic!("{}", descriptor.name) };
            let annotated = atom.property_constraints().any(|constraint| {
                matches!(constraint, simplified_schema::Constraint::Category(category) if category.as_str() == group.category.name)
            });
            assert!(annotated, "ctx.{} is annotated with its group", descriptor.name);
        }
    }
}

/// A `ctx` categories record that cannot be admitted falls back to the
/// compiled sources, whose catalog equals the accepted one.
#[test]
fn an_inadmissible_categories_record_falls_back() {
    assert_falls_back(Some(&with_categories(|categories| *categories = json!([]))), current_lower(), FallbackReason::UnusableRecord, &format!("{CTX}/categories"));
    let bytes = with_categories(|categories| *categories = json!("Invocation"));
    assert_falls_back(Some(&bytes), current_lower(), FallbackReason::MalformedArtifact, &format!("{CTX}/categories"));
}

/// An explicit null is an uncategorized namespace (`current`'s control);
/// for the built-in `ctx` it is a refusal.
#[test]
fn a_null_categories_list_is_valid_except_for_ctx() {
    let current = Registry::load(Some(&edited(|value| value["payload"]["catalog"]["globals"][2]["categories"] = Value::Null)));
    assert_eq!(current.check_all(), Ok(()));
    assert_record_refused(with_categories(|categories| *categories = Value::Null), FallbackReason::UnusableRecord, &format!("{CTX}/categories"));
}

refused! {
    // `ctx`'s categories: always written, a closed record per entry.
    an_absent_categories_list: |value| remove(value, &format!("{CTX}/categories")) => MalformedArtifact at CTX;
    a_categories_list_of_the_wrong_type: |value| value.pointer_mut(&format!("{CTX}/categories")).map(|list| *list = json!({})).unwrap() => MalformedArtifact at "/payload/catalog/globals/1/categories";
    a_mixed_categories_list: |value| value.pointer_mut(&format!("{CTX}/categories")).and_then(Value::as_array_mut).unwrap().push(json!(5)) => MalformedArtifact at "/payload/catalog/globals/1/categories";
    a_categories_list_of_only_invalid_entries: |value| value.pointer_mut(&format!("{CTX}/categories")).map(|list| *list = json!([5, null])).unwrap() => MalformedArtifact at "/payload/catalog/globals/1/categories";
    an_empty_categories_list: |value| value.pointer_mut(&format!("{CTX}/categories")).map(|list| *list = json!([])).unwrap() => UnusableRecord at "/payload/catalog/globals/1/categories";
    a_category_without_a_line: |value| remove(value, &format!("{CTX}/categories/0/line")) => MalformedArtifact at "/payload/catalog/globals/1/categories/0";
    a_category_without_a_description: |value| remove(value, &format!("{CTX}/categories/0/description")) => MalformedArtifact at "/payload/catalog/globals/1/categories/0";
    a_category_with_an_unknown_field: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["extra"] = json!(1) => MalformedArtifact at "/payload/catalog/globals/1/categories/0";
    a_category_name_of_the_wrong_type: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["name"] = json!(5) => MalformedArtifact at "/payload/catalog/globals/1/categories/0/name";
    a_category_column_of_the_wrong_type: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["column"] = json!("seven") => MalformedArtifact at "/payload/catalog/globals/1/categories/0/column";
    a_blank_category_name: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["name"] = json!("  ") => UnusableRecord at "/payload/catalog/globals/1/categories/0/name";
    an_untrimmed_category_name: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["name"] = json!(" Invocation") => UnusableRecord at "/payload/catalog/globals/1/categories/0/name";
    a_blank_category_description: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["description"] = json!(" ") => UnusableRecord at "/payload/catalog/globals/1/categories/0/description";
    a_duplicate_category_name: |value| value.pointer_mut(&format!("{CTX}/categories/1")).unwrap()["name"] = json!("Invocation") => UnusableRecord at "/payload/catalog/globals/1/categories/1/name";
    a_zero_category_line: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["line"] = json!(0) => UnusableRecord at "/payload/catalog/globals/1/categories/0/line";
    a_zero_category_column: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["column"] = json!(0) => UnusableRecord at "/payload/catalog/globals/1/categories/0/column";
    a_category_made_unknown_by_the_list: |value| value.pointer_mut(&format!("{CTX}/categories/0")).unwrap()["name"] = json!("Start") => UnusableRecord at "/payload/catalog/globals/1/categories";
    a_ctx_member_without_a_category: |value| ctx_constraints(value, "cwd").retain(|constraint| constraint.get("Category").is_none()) => UnusableRecord at "/payload/catalog/globals/1/definition";
    a_ctx_member_with_two_categories: |value| ctx_constraints(value, "cwd").push(json!({"Category": "Invocation"})) => UnusableRecord at "/payload/catalog/globals/1/definition";
    // `current` is uncategorized; a list it records must still name its annotations.
    an_uncategorized_namespace_list_missing_an_annotation: |value| value["payload"]["catalog"]["globals"][2]["categories"] = json!([{"name": "Agent", "description": null, "line": 1, "column": 1}]) => UnusableRecord at "/payload/catalog/globals/2/categories";
}

refused! {
    // A payload member: required, of its type.
    an_absent_payload_member: |value| remove(value, "/payload/effects") => UnusableRecord at "/payload/effects";
    an_unknown_payload_member: |value| value["payload"]["extra"] = json!(1) => UnusableRecord at "/payload/extra";
    a_baseline_that_is_not_a_schema_object: |value| value["payload"]["baseline"]["json_schema"] = json!(5) => UnusableRecord at "/payload/baseline/json_schema";
    a_baseline_record_of_the_wrong_type: |value| value["payload"]["baseline"] = json!(5) => MalformedArtifact at "/payload/baseline";

    // The baseline's digest: computed under this process's canonical revision, of its type.
    a_baseline_digest_of_another_revision: |value| value["payload"]["baseline"]["digest"]["revision"] = json!(99) => UnusableRecord at "/payload/baseline/digest/revision";
    an_absent_baseline_digest: |value| remove(value, "/payload/baseline/digest") => MalformedArtifact at "/payload/baseline";
    a_null_baseline_digest: |value| value["payload"]["baseline"]["digest"] = Value::Null => MalformedArtifact at "/payload/baseline";
    a_short_baseline_digest: |value| value["payload"]["baseline"]["digest"]["digest"] = json!("9ad0") => MalformedArtifact at "/payload/baseline";
    a_baseline_classification_of_the_wrong_type: |value| value["payload"]["baseline"]["digest"]["judges_files"] = json!("no") => MalformedArtifact at "/payload/baseline";
    kind_definitions_of_the_wrong_type: |value| value["payload"]["kind_definitions"] = json!({}) => MalformedArtifact at "/payload/kind_definitions";

    // Named-type tables: only the shipped table's documents, once each.
    a_table_outside_the_inventory: |value| value["payload"]["named_types"]["tables"][0]["identity"] = json!("darkmatter/registration/partials/other.yaml") => UnusableRecord at "/payload/named_types/tables/0";
    a_repeated_table: |value| { let first = value["payload"]["named_types"]["tables"][0].clone(); value["payload"]["named_types"]["tables"].as_array_mut().unwrap().push(first); } => UnusableRecord at "/payload/named_types/tables";
    an_inventory_that_is_not_the_shipped_table: |value| { value["payload"]["named_types"]["inventory"].as_array_mut().unwrap().pop(); } => UnusableRecord at "/payload/named_types/inventory";

    // The global catalog: the built-in inventory's identity (never the path of
    // the one file that used to declare it), exactly the required globals.
    a_catalog_of_another_identity: |value| value["payload"]["catalog"]["identity"] = json!("darkmatter/schemas/darkmatter.yaml") => UnusableRecord at "/payload/catalog/identity";
    a_missing_global: |value| { value["payload"]["catalog"]["globals"].as_array_mut().unwrap().pop(); } => UnusableRecord at "/payload/catalog/globals";
    a_global_of_the_wrong_kind: |value| value["payload"]["catalog"]["globals"][0]["definition"] = json!({"Single": {"ty": {"Primitive": "String"}, "is_array": false, "constraints": [], "array_constraints": [], "description": null}}) => UnusableRecord at "/payload/catalog/globals/0";

    // Where a global is authored: always written, of its exact shape.
    an_absent_provenance: |value| remove(value, "/payload/catalog/globals/1/provenance") => MalformedArtifact at "/payload/catalog/globals/1";
    a_provenance_of_the_wrong_type: |value| value["payload"]["catalog"]["globals"][1]["provenance"] = json!("ctx.yaml") => MalformedArtifact at "/payload/catalog/globals/1/provenance";
    an_unknown_provenance_member: |value| { let mut provenance = provenance(); provenance["extra"] = json!(1); value["payload"]["catalog"]["globals"][1]["provenance"] = provenance; } => MalformedArtifact at "/payload/catalog/globals/1/provenance";
    a_member_position_of_the_wrong_type: |value| { let mut provenance = provenance(); provenance["members"]["cwd"]["line"] = json!("two"); value["payload"]["catalog"]["globals"][1]["provenance"] = provenance; } => MalformedArtifact at "/payload/catalog/globals/1/provenance/members/cwd/line";

    // Kind definitions: one per compiled definition, in table order.
    a_repeated_kind_definition: |value| { let first = value["payload"]["kind_definitions"][0].clone(); value["payload"]["kind_definitions"].as_array_mut().unwrap().insert(1, first); } => UnusableRecord at "/payload/kind_definitions";
    swapped_kind_definitions: |value| value["payload"]["kind_definitions"].as_array_mut().unwrap().swap(0, 1) => UnusableRecord at "/payload/kind_definitions/0/identity";
    a_kind_definition_claiming_nothing: |value| value["payload"]["kind_definitions"][2]["kinds"] = json!([]) => UnusableRecord at "/payload/kind_definitions/2/kinds";
    a_host_file_origin: |value| value["payload"]["kind_definitions"][0]["origin"]["source"] = json!({"File": "/home/user/schema.yaml"}) => MalformedArtifact at "/payload/kind_definitions/0/origin/source";

    // Function catalogs: declared categories, adjacent overloads, positions.
    an_undeclared_category: |value| value["payload"]["functions"]["descriptors"][0]["category"] = json!("Nowhere") => UnusableRecord at "/payload/functions/descriptors/0/category";
    a_misnumbered_overload: |value| value["payload"]["effects"]["descriptors"][1]["overload"] = json!(5) => UnusableRecord at "/payload/effects/descriptors/1/overload";
    a_misplaced_category_position: |value| value["payload"]["functions"]["descriptors"][1]["order"] = json!(99) => UnusableRecord at "/payload/functions/descriptors/1/order";
    an_absent_example_reason: |value| {
        let descriptors = value["payload"]["functions"]["descriptors"].as_array_mut().unwrap();
        let example = descriptors.iter_mut().flat_map(|descriptor| descriptor["examples"].as_array_mut().unwrap().iter_mut()).find_map(|example| example.get_mut("Call")).expect("an inline example");
        example.as_object_mut().unwrap().shift_remove("display_only");
    } => MalformedArtifact at "/payload/functions/descriptors";
}

// ── The generator command ───────────────────────────────────────────────────

fn run_generator(
    arguments: &[&str],
    artifact: &std::path::Path,
    compiled_lower: &[u8],
    generate: impl FnOnce() -> Result<generator::Generated, String>,
) -> (u8, Vec<u8>, String) {
    let (mut stdout, mut stderr) = (Vec::new(), Vec::new());
    let code =
        generator::run(arguments.iter().map(|argument| argument.to_string()), artifact, compiled_lower, generate, &mut stdout, &mut stderr);
    (code, stdout, String::from_utf8(stderr).unwrap())
}

fn generated() -> Result<generator::Generated, String> {
    let (lower, darkmatter) = fresh();
    Ok(generator::Generated { lower: lower.artifact().to_vec(), artifact: darkmatter.artifact().to_vec() })
}

#[test]
fn the_generator_checks_emits_and_writes() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    let lower = simplified_schema::shipped::registry::ARTIFACT;
    std::fs::write(&artifact, CHECKED_IN).unwrap();
    assert_eq!(run_generator(&["--check"], &artifact, lower, generated), (0, Vec::new(), String::new()));
    let (code, stdout, _) = run_generator(&[], &artifact, b"stale lower", generated);
    assert_eq!((code, stdout.as_slice()), (0, fresh().1.artifact()), "emitting does not require the compiled-in lower artifact to equal fresh generation");
    // What is being replaced is never read: an artifact of another catalog, or
    // no artifact at all.
    for previous in [edited(|value| value["payload"]["catalog"]["identity"] = json!("darkmatter/schemas/darkmatter.yaml")), b"stale".to_vec()] {
        std::fs::write(&artifact, previous).unwrap();
        assert_eq!(run_generator(&["--write"], &artifact, lower, generated).0, 0);
        assert_eq!(std::fs::read(&artifact).unwrap(), fresh().1.artifact());
    }
    assert_eq!(run_generator(&["--check", "--write"], &artifact, lower, generated).0, 2);
}

#[test]
fn a_stale_lower_artifact_stops_check_and_write_naming_the_root_command() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    std::fs::write(&artifact, b"previous").unwrap();
    for mode in ["--check", "--write"] {
        let (code, stdout, stderr) = run_generator(&[mode], &artifact, b"stale lower", generated);
        assert_eq!(code, 1, "{mode}");
        assert!(stdout.is_empty());
        assert!(stderr.contains("simplified-schema/lib/generated/shipped.json") && stderr.contains("just shipped-schemas"), "{stderr}");
    }
    assert_eq!(std::fs::read(&artifact).unwrap(), b"previous");
}

#[test]
fn the_generator_reports_where_a_malformed_artifact_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let supplied = directory.path().join("supplied.json");
    let malformed = edited(|value| value["payload"]["catalog"]["identity"] = json!(5));
    std::fs::write(&supplied, &malformed).unwrap();
    let (code, stdout, stderr) = run_generator(
        &["--check", "--artifact", supplied.to_str().unwrap()],
        &directory.path().join("shipped.json"),
        simplified_schema::shipped::registry::ARTIFACT,
        generated,
    );
    assert_eq!(code, 1);
    assert!(stdout.is_empty());
    assert!(
        stderr.contains("/payload/catalog/identity") && stderr.contains("line") && stderr.contains("just shipped-schemas"),
        "{stderr}"
    );
    assert_eq!(std::fs::read(&supplied).unwrap(), malformed, "a check writes nothing");
}

#[test]
fn a_failed_generation_leaves_the_artifact_in_place() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    std::fs::write(&artifact, b"previous").unwrap();
    let lower = simplified_schema::shipped::registry::ARTIFACT;
    let (code, _, stderr) = run_generator(&["--write"], &artifact, lower, || Err("a catalog failed".into()));
    assert_eq!(code, 1);
    assert!(stderr.contains("a catalog failed"), "{stderr}");
    let refused = || Ok(generator::Generated { lower: lower.to_vec(), artifact: b"{\"not\": \"an artifact\"}\n".to_vec() });
    assert_eq!(run_generator(&["--write"], &artifact, lower, refused).0, 1);
    assert_eq!(std::fs::read(&artifact).unwrap(), b"previous");
    assert!(!directory.path().join("shipped.json.tmp").exists());
}

#[test]
fn emitting_accepts_the_candidate_over_the_lower_candidate_it_was_built_over() {
    let directory = tempfile::tempdir().unwrap();
    let artifact = directory.path().join("shipped.json");
    let lower_candidate = directory.path().join("lower.json");
    std::fs::write(&lower_candidate, fresh().0.artifact()).unwrap();
    let lower_argument = format!("simplified-schema={}", lower_candidate.display());
    let (code, stdout, stderr) = run_generator(&["--lower", &lower_argument], &artifact, b"stale lower", generated);
    assert_eq!((code, stdout.as_slice(), stderr.as_str()), (0, fresh().1.artifact(), ""));
    assert!(!artifact.exists(), "emitting writes nothing");
}

#[test]
fn emitting_refuses_a_candidate_acceptance_rejects() {
    let artifact = std::path::Path::new("unused.json");
    let lower = fresh().0.artifact().to_vec();
    let cases = [
        ("corrupted payload", edited(|value| value["payload"]["catalog"]["identity"] = json!(5)), lower.clone(), "/payload/catalog/identity"),
        ("another owner", edited(|value| value["header"]["owner"] = json!("claudine")), lower.clone(), "/header/owner"),
        // The candidate is fresh, but over other lower bytes than its header
        // records: acceptance is over the generation's lower, never the
        // compiled-in one.
        ("another lower", fresh().1.artifact().to_vec(), b"another lower\n".to_vec(), "/header/dependencies"),
    ];
    for (case, candidate, lower, pointer) in cases {
        let refused = || Ok(generator::Generated { lower, artifact: candidate });
        let (code, stdout, stderr) = run_generator(&[], artifact, simplified_schema::shipped::registry::ARTIFACT, refused);
        assert_eq!(code, 1, "{case}");
        assert!(stdout.is_empty(), "{case}: a refused candidate prints nothing");
        assert!(stderr.contains("darkmatter/lib/generated/shipped.json` is refused") && stderr.contains(pointer), "{case}: {stderr}");
    }
}

#[test]
fn emitting_refuses_a_lower_candidate_other_than_the_generation_s() {
    let directory = tempfile::tempdir().unwrap();
    let lower_candidate = directory.path().join("lower.json");
    std::fs::write(&lower_candidate, b"another generation\n").unwrap();
    let lower_argument = format!("simplified-schema={}", lower_candidate.display());
    let (code, stdout, stderr) =
        run_generator(&["--lower", &lower_argument], &directory.path().join("shipped.json"), b"stale lower", generated);
    assert_eq!((code, stdout.is_empty()), (1, true));
    assert!(stderr.contains("is not the `simplified-schema` artifact"), "{stderr}");
    let missing = format!("simplified-schema={}", directory.path().join("missing.json").display());
    let (code, stdout, stderr) = run_generator(&["--lower", &missing], &directory.path().join("shipped.json"), b"stale lower", generated);
    assert_eq!((code, stdout.is_empty()), (1, true));
    assert!(stderr.contains("cannot read"), "{stderr}");
}

#[test]
fn malformed_lower_arguments_are_usage_errors() {
    let artifact = std::path::Path::new("unused.json");
    for arguments in [
        &["--lower"][..],
        &["--lower", "simplified-schema"],
        &["--lower", "simplified-schema="],
        &["--lower", "darkmatter=x"],
        &["--lower", "simplified-schema=x", "--lower", "simplified-schema=y"],
        &["--lower", "simplified-schema=x", "--check"],
        &["--write", "--lower", "simplified-schema=x"],
    ] {
        let (code, stdout, stderr) = run_generator(arguments, artifact, simplified_schema::shipped::registry::ARTIFACT, generated);
        assert_eq!((code, stdout.is_empty()), (2, true), "{arguments:?}: {stderr}");
        assert!(stderr.contains("usage:"), "{arguments:?}: {stderr}");
    }
}
