//! Catalog behavior crosses authored Markdown, generated Rust, and runtime records.

use std::sync::Arc;

use chrono::{TimeZone, Utc};
use darkmatter::user_events::catalog::{ACTIVE_CLASSIFICATIONS, EventOccurrence, PreparedCatalog, embedded_catalog, embedded_sources};
use darkmatter::user_events::{Classification, EventDisposition, EventFacts, EventOrigin, EventSeverity};
use serde_json::json;

#[path = "../../src/user_events/inventory_check.rs"]
mod inventory_check;

fn facts(code: &str, detail: serde_json::Value) -> EventFacts {
    let mut facts = EventFacts::new(code.parse().unwrap(), detail, EventSeverity::Warn, Utc.with_ymd_and_hms(2026, 11, 30, 9, 34, 0).unwrap()).unwrap();
    facts.origin = Some(EventOrigin::Author);
    facts.disposition = Some(EventDisposition::Correctable);
    facts
}

#[test]
fn embedded_examples_and_active_classifications_are_verified() {
    let _inventory = include_str!("../../src/user_events/embedded_templates.rs");
    let catalog = embedded_catalog().unwrap();
    catalog.verify(ACTIVE_CLASSIFICATIONS).unwrap();
    assert_eq!(catalog.templates().len(), embedded_sources().len());
    assert!(std::ptr::eq(catalog, embedded_catalog().unwrap()));
}

/// The detail-only reading an editor takes agrees, for every active code,
/// with a catalog prepared from the sources alone, so an entry of the embedded
/// storage cannot vouch for itself.
#[test]
fn the_detail_only_reading_equals_each_prepared_templates_detail() {
    use darkmatter::user_events::catalog::embedded_detail;

    let catalog = PreparedCatalog::parse(embedded_sources().iter().copied()).unwrap();
    for code in ACTIVE_CLASSIFICATIONS {
        let classification = code.parse().unwrap();
        let template = catalog.select(classification).unwrap();
        let detail = embedded_detail(classification).unwrap().unwrap_or_else(|| panic!("{code} has a detail declaration"));
        assert_eq!(detail.prefix(), template.prefix(), "{code}");
        let declared: Vec<_> = template.detail_declaration().as_object().unwrap().keys()
            .filter(|name| !name.starts_with('$')).collect();
        assert_eq!(detail.field_names().iter().collect::<Vec<_>>(), declared, "{code}");
        assert!(!std::ptr::eq(detail.schema(), template.detail_schema()), "{code}: a supplied source keeps its own entry");
        // `Value` equality ignores mapping order; the serialized text does not.
        assert_eq!(detail.declaration().to_string(), template.detail_declaration().to_string(), "{code}");
        assert_eq!(detail.declaration(), template.detail_declaration(), "{code}");
        assert_eq!(
            detail.schema().to_json_schema().unwrap(),
            template.detail_schema().to_json_schema().unwrap(),
            "{code}"
        );
    }
}

#[test]
fn a_code_reads_the_declaration_of_its_longest_whole_segment_prefix() {
    use darkmatter::user_events::catalog::embedded_detail;

    for (code, prefix) in [
        ("agent/plan-capped", "agent/plan-capped"),
        ("agent/plan-capped/5-hour", "agent/plan-capped"),
        ("agent/plan-capped/weekly", "agent/plan-capped/weekly"),
    ] {
        assert_eq!(embedded_detail(code.parse().unwrap()).unwrap().unwrap().prefix(), prefix, "{code}");
    }
    // Registered but not shipped: absence is not an error.
    let catalog = embedded_catalog().unwrap();
    let unshipped = Classification::all().iter().copied().find(|code| catalog.select(*code).is_none())
        .expect("the registry holds a code with no template");
    assert!(embedded_detail(unshipped).unwrap().is_none());
}

/// Full preparation of the embedded templates agrees with preparation from
/// their sources, and lends the detail entry a detail-only lookup reads.
#[test]
fn embedded_templates_equal_their_sources_and_share_their_detail_entry() {
    use darkmatter::user_events::catalog::embedded_detail;

    let from_source = PreparedCatalog::parse(embedded_sources().iter().copied()).unwrap();
    let embedded = embedded_catalog().unwrap();
    assert_eq!(embedded.templates().len(), from_source.templates().len());
    for (template, expected) in embedded.templates().iter().zip(from_source.templates()) {
        let prefix = template.prefix();
        assert_eq!(prefix, expected.prefix());
        assert_eq!(template.severity(), expected.severity(), "{prefix}");
        assert_eq!(template.example(), expected.example(), "{prefix}");
        assert_eq!(template.facts_schema().to_json_schema().unwrap(), expected.facts_schema().to_json_schema().unwrap(), "{prefix}");
        assert_eq!(format!("{:?}", template.facts_shape()), format!("{:?}", expected.facts_shape()), "{prefix}");
        let detail = embedded_detail(prefix.parse().unwrap()).unwrap().unwrap();
        assert!(std::ptr::eq(detail.schema(), template.detail_schema()), "{prefix}");
        assert!(std::ptr::eq(detail.declaration(), template.detail_declaration()), "{prefix}");
    }
}

/// A line survives only in the location link: with every declared source
/// position set to line 7, no shipped message prints it.
#[test]
fn shipped_messages_print_no_source_line() {
    const LOADED_DATA: [&str; 9] = [
        "parameters/missing", "parameters/invalid-type", "parameters/invalid-value", "parameters/unknown", "parameters/removed",
        "parameters/malformed-path", "parameters/missing-file", "data/invalid-type", "data/malformed",
    ];
    let catalog = embedded_catalog().unwrap();
    let mut checked = Vec::new();
    for template in catalog.templates() {
        let mut variants = Vec::new();
        let mut facts = template.example().clone();
        if template.facts_schema().query("detail.data_location").unwrap().is_some() {
            facts["detail"]["data_location"] = json!({"file": "rows.yaml", "pointer": "/1", "line": 7});
            variants.push(facts.clone());
        }
        if template.prefix() == "data/malformed" {
            let detail = facts["detail"].as_object_mut().unwrap();
            detail.remove("parser_error");
            detail.extend(json!({"reason": "header_width", "format": "csv", "names": 2, "fields": 3, "line": 7}).as_object().unwrap().clone());
            variants.push(facts.clone());
        }
        if template.prefix() == "body/empty" {
            facts["detail"]["blocks"][0]["line"] = json!(7);
            variants.push(facts);
        }
        for facts in &variants {
            let prepared = template.render_value(facts).unwrap_or_else(|error| panic!("{}: {error}", template.prefix()));
            for text in [&prepared.title, &prepared.message] {
                assert!(!text.contains("line 7"), "{}: {text}", template.prefix());
                if LOADED_DATA.contains(&template.prefix()) || template.prefix() == "body/empty" {
                    assert!(!text.contains('7'), "{}: {text}", template.prefix());
                }
            }
        }
        if !variants.is_empty() { checked.push(template.prefix()); }
    }
    for prefix in LOADED_DATA.into_iter().chain(["body/empty"]) {
        assert!(checked.contains(&prefix), "{prefix} was not checked: {checked:?}");
    }
}

/// Every `line` a shipped detail declares, and every `column` beside one,
/// as a read path below `err.detail`.
fn declared_coordinates(shape: &simplified_schema::SchemaShape, path: &str, out: &mut Vec<String>) {
    use simplified_schema::{PropertyAtom, PropertyDef, TypeExpr};
    fn objects<'d>(atom: &'d PropertyAtom, out: &mut Vec<(&'d simplified_schema::SchemaShape, bool)>) {
        match &atom.ty {
            TypeExpr::InlineObject(shape) => out.push((shape, atom.is_array)),
            TypeExpr::Union(arms) => for arm in arms { objects(arm, out); },
            _ => {}
        }
    }
    for (name, definition) in &shape.properties {
        if name == "line" || (name == "column" && shape.properties.contains_key("line")) { out.push(format!("{path}.{name}")); }
        let mut nested = Vec::new();
        match definition {
            PropertyDef::Single(atom) => objects(atom, &mut nested),
            PropertyDef::Union(arms) => for arm in arms { objects(arm, &mut nested); },
        }
        for (shape, list) in nested {
            declared_coordinates(shape, &format!("{path}.{name}{}", if list { "[0]" } else { "" }), out);
        }
    }
}

/// The source coordinates a template's detail declares, as `err.detail.…` paths.
fn declared_source_coordinates(prefix: &str) -> Vec<String> {
    let catalog = embedded_catalog().unwrap();
    let template = catalog.templates().iter().find(|template| template.prefix() == prefix).unwrap();
    let mut paths = Vec::new();
    declared_coordinates(template.facts_shape(), "err", &mut paths);
    paths.retain(|path| path.starts_with("err.detail."));
    paths.sort();
    paths.dedup();
    paths
}

const COORDINATE_SHARDS: usize = 4;

fn refuses_every_declared_source_coordinate(shard: usize) {
    use darkmatter::user_events::template::PreparedTemplate;
    for (prefix, source) in embedded_sources().iter().enumerate().filter(|(index, _)| index % COORDINATE_SHARDS == shard).map(|(_, entry)| entry) {
        for path in declared_source_coordinates(prefix) {
            let error = PreparedTemplate::parse(prefix, &format!("{source}\n{{{{ {path} }}}}\n")).err()
                .unwrap_or_else(|| panic!("{prefix} may read {path}"));
            assert_eq!(error.classification.as_str(), "expression/not-allowed", "{prefix} {path}: {error}");
            assert_eq!(error.problem.as_ref().and_then(|problem| problem.subject.clone()), Some(path.replace("[0]", "[]")), "{prefix}: {error}");
        }
    }
}

// One test per shard of the shipped templates: together they parse every
// template once per declared coordinate, which is too slow for one test.
macro_rules! coordinate_shards {
    ($($name:ident: $shard:expr,)+) => {
        $(#[test] fn $name() { refuses_every_declared_source_coordinate($shard); })+
        const COORDINATE_SHARD_TESTS: &[usize] = &[$($shard),+];
    };
}
coordinate_shards! {
    the_catalog_check_refuses_a_shipped_template_that_reads_a_source_coordinate_shard_0: 0,
    the_catalog_check_refuses_a_shipped_template_that_reads_a_source_coordinate_shard_1: 1,
    the_catalog_check_refuses_a_shipped_template_that_reads_a_source_coordinate_shard_2: 2,
    the_catalog_check_refuses_a_shipped_template_that_reads_a_source_coordinate_shard_3: 3,
}

/// The shard tests cover every template, and the coordinates named here are
/// among those they refuse, so the corpus cannot regain one.
#[test]
fn the_coordinate_shards_cover_every_template_and_the_known_coordinates() {
    assert_eq!(COORDINATE_SHARD_TESTS, (0..COORDINATE_SHARDS).collect::<Vec<_>>());
    for (prefix, path) in [
        ("parameters/missing", "err.detail.data_location.line"), ("parameters/invalid-type", "err.detail.data_location.line"),
        ("parameters/invalid-value", "err.detail.data_location.line"), ("parameters/unknown", "err.detail.data_location.line"),
        ("parameters/removed", "err.detail.data_location.line"), ("parameters/malformed-path", "err.detail.data_location.line"),
        ("parameters/missing-file", "err.detail.data_location.line"), ("data/invalid-type", "err.detail.data_location.line"),
        ("data/malformed", "err.detail.data_location.line"), ("data/malformed", "err.detail.line"),
        ("body/empty", "err.detail.blocks[0].line"), ("list/missing", "err.detail.data_location.column"),
        ("parameters/missing", "err.detail.validation_problems[0].location.line"),
    ] {
        assert!(embedded_sources().iter().any(|(shipped, _)| *shipped == prefix), "{prefix} is not shipped");
        let declared = declared_source_coordinates(prefix);
        assert!(declared.iter().any(|declared| declared == path), "{prefix} {path} is not checked: {declared:?}");
    }
}

#[test]
fn the_catalog_refuses_a_changed_template_that_reads_a_source_coordinate() {
    let changed: Vec<(&str, String)> = embedded_sources().iter()
        .map(|(prefix, source)| (*prefix, if *prefix == "parameters/missing" { format!("{source}\n{{{{ err.detail.data_location.line }}}}\n") } else { source.to_string() }))
        .collect();
    let error = PreparedCatalog::parse(changed.iter().map(|(prefix, source)| (*prefix, source.as_str()))).err().unwrap();
    assert!(error.to_string().contains("parameters/missing") && error.to_string().contains("source line or column"), "{error}");
}

#[test]
fn event_templates_reject_undeclared_tool_context() {
    let catalog = embedded_catalog().unwrap();
    let mut accepting = Vec::new();
    for template in catalog.templates() {
        template.validate_facts(template.example()).unwrap();
        let mut example = template.example().clone();
        example["detail"]["context"] = json!("untyped tool context");
        if template.validate_facts(&example).is_ok() {
            accepting.push(template.prefix());
        }
    }
    assert!(accepting.is_empty(), "templates accepting untyped context: {accepting:?}");
}

#[test]
fn event_templates_require_closed_completion_problem_items() {
    let catalog = embedded_catalog().unwrap();
    let mut accepting = Vec::new();
    for template in catalog.templates() {
        let mut bad = template.example().clone();
        bad["detail"]["problems"] = json!(["untyped tool problem"]);
        if template.validate_facts(&bad).is_ok() {
            accepting.push(template.prefix());
        }
    }
    assert!(accepting.is_empty(), "templates accepting untyped problems: {accepting:?}");
    let completion = catalog.select("output/invalid-value".parse().unwrap()).unwrap();
    let mut example = completion.example().clone();
    example["detail"]["problems"] = json!([{
        "property": "/status", "kind": "missing", "reason": "missing_required"
    }]);
    completion.validate_facts(&example).unwrap();
    for invalid in [
        json!(null),
        json!({}),
        json!([{"property": "/status", "kind": "missing", "reason": "missing_required"}, null]),
        json!([{"property": "/status", "kind": "missing"}]),
        json!([{"property": "/status", "kind": "missing", "reason": "missing_required", "extra": true}]),
        // A generated sentence is not a fact the template accepts.
        json!([{"property": "/status", "kind": "missing", "reason": "missing_required", "message": "Status is required."}]),
    ] {
        example["detail"]["problems"] = invalid;
        assert!(completion.validate_facts(&example).is_err(), "{example}");
    }
    example["detail"]["problems"] = json!([]);
    completion.validate_facts(&example).unwrap();
}

#[test]
fn launch_setting_origins_admit_only_located_keys_or_named_suppliers() {
    let catalog = embedded_catalog().unwrap();
    for (code, field) in [
        ("agent/unsupported", "interactive_origin"),
        ("session/conflict", "interactive_origin"),
        ("session/conflict", "timeout_origin"),
        ("agent/missing", "provider_origin"),
    ] {
        let template = catalog.select(code.parse().unwrap()).unwrap();
        let mut facts = template.example().clone();
        for valid in [
            json!({"file":"doc.md","key":"interactive","line":3,"column":1}),
            json!({"supplier":"the command line"}),
        ] {
            facts["detail"][field] = valid;
            template.validate_facts(&facts).unwrap();
        }
        for invalid in [
            json!(null),
            json!("the command line"),
            json!({}),
            json!({"file":"doc.md","key":"interactive","line":0,"column":1}),
            json!({"file":"doc.md","key":"interactive","line":"3","column":1}),
            json!({"file":"doc.md","key":"interactive","line":3,"column":1,"supplier":"the command line"}),
            json!({"supplier":"the command line","line":1}),
            json!({"supplier":42}),
        ] {
            facts["detail"][field] = invalid;
            assert!(template.validate_facts(&facts).is_err(), "{code} {facts}");
        }
    }
}

#[test]
fn execution_coverage_keeps_future_detectors_inactive() {
    for code in ["system/cpu/high", "system/cpu/critical", "system/cpu/unstable", "system/storage/low", "system/storage/full", "condition/always-true", "loop/never-runs", "shell/allowlist/missing-file", "integration/not-approved", "integration/not-approved/non-interactive", "integration/not-approved/rejected"] {
        assert!(code.parse::<Classification>().is_ok(), "future code is registered: {code}");
        assert!(!ACTIVE_CLASSIFICATIONS.contains(&code), "no producer was added for {code}");
    }
    assert!(ACTIVE_CLASSIFICATIONS.contains(&"loop/never-ends"));
    assert!(ACTIVE_CLASSIFICATIONS.contains(&"integration/always-true"));
}

/// A constant-false guard is the one condition detector with a producer;
/// its `always-true` sibling stays reserved.
#[test]
fn condition_always_false_is_the_only_newly_active_condition_detector() {
    let conditions: Vec<_> = ACTIVE_CLASSIFICATIONS.iter().filter(|code| code.starts_with("condition/")).copied().collect();
    assert_eq!(conditions, ["condition/always-false", "condition/undefined-untyped"]);
    let template = embedded_catalog().unwrap().select("condition/always-false".parse().unwrap()).unwrap();
    assert_eq!(template.prefix(), "condition/always-false");
    let rendered = template.render(&facts("condition/always-false", json!({"directive": "block"}))).unwrap();
    assert_eq!(
        rendered.message,
        "The `block` condition is always false, so composition skips the inclusion or region it guards."
    );
    assert!(template.render(&facts("condition/always-false", json!({"directive": "shell"}))).is_err());
    assert!(template.render(&facts("condition/always-false", json!({}))).is_err());
}

#[test]
fn classification_schema_matches_the_committed_artifact() {
    assert_eq!(Classification::as_schema(), include_str!("../../../registration/partials/classification.yaml"));
}

#[test]
fn five_hour_gallery_child_inherits_and_weekly_overrides_the_parent_template() {
    let catalog = embedded_catalog().unwrap();
    let selected = catalog.select("agent/plan-capped/5-hour".parse().unwrap()).unwrap();
    assert_eq!(selected.prefix(), "agent/plan-capped");
    let inherited = selected.render(&facts("agent/plan-capped/5-hour", json!({"reason":"usage_capped", "provider":"example-provider"}))).unwrap();
    assert_eq!(inherited.title, "Agent Plan Limit Reached");
    assert!(inherited.message.contains("example-provider"));
    let weekly = catalog.select("agent/plan-capped/weekly".parse().unwrap()).unwrap();
    assert_eq!(weekly.prefix(), "agent/plan-capped/weekly");
    assert_eq!(weekly.render(&facts("agent/plan-capped/weekly", json!({"reason":"usage_capped", "provider":"example-provider"}))).unwrap().title, "Weekly Agent Allowance Reached");
    assert!(!embedded_sources().iter().any(|(prefix, _)| *prefix == "agent/plan-capped/5-hour"));
}

#[test]
fn deepest_template_wins_and_unknown_prefixes_do_not_match() {
    let parent = include_str!("../../../user-events/agent/plan-capped/event.md");
    let child = parent.replace("code: agent/plan-capped\n", "code: agent/plan-capped/weekly\n").replace("title: Agent Plan Limit Reached", "title: Weekly Allowance Reached");
    let catalog = PreparedCatalog::parse([("agent/plan-capped", parent), ("agent/plan-capped/weekly", child.as_str())]).unwrap();
    assert_eq!(catalog.select("agent/plan-capped/weekly".parse().unwrap()).unwrap().prefix(), "agent/plan-capped/weekly");
    assert_eq!(catalog.select("agent/plan-capped/5-hour".parse().unwrap()).unwrap().prefix(), "agent/plan-capped");
    assert!(catalog.select("agent/rate-limited".parse().unwrap()).is_none());
}

#[test]
fn catalog_rejects_duplicate_and_unregistered_paths() {
    let source = include_str!("../../../user-events/agent/plan-capped/event.md");
    let duplicate = PreparedCatalog::parse([("agent/plan-capped", source), ("agent/plan-capped", source)]).err().unwrap();
    assert!(duplicate.to_string().contains("duplicate template prefix"));
    let unknown = PreparedCatalog::parse([("agent/plan-capped/unknown", source)]).err().unwrap();
    assert!(unknown.to_string().contains("not a registered"));
}

#[test]
fn coverage_check_rejects_an_active_code_without_a_template() {
    let source = include_str!("../../../user-events/agent/plan-capped/event.md");
    let catalog = PreparedCatalog::parse([("agent/plan-capped", source)]).unwrap();
    let error = catalog.verify(&["interpolate/undefined-untyped"]).unwrap_err();
    assert_eq!(error.problems[0].classification.as_str(), "schema/malformed");
    assert!(error.to_string().contains("active classification has no message template"));
}

#[test]
fn child_preserves_inherited_detail_types_and_presence() {
    let parent = include_str!("../../../user-events/agent/plan-capped/event.md");
    let child = parent.replace("code: agent/plan-capped\n", "code: agent/plan-capped/weekly\n");
    for (from, to) in [("scope: string", "scope: number"), ("provider: string", "provider: string(required)")] {
        let changed = child.replace(from, to).replace("        scope: all\n", "");
        let error = PreparedCatalog::parse([("agent/plan-capped", parent), ("agent/plan-capped/weekly", changed.as_str())]).err().unwrap();
        assert!(!error.problems.is_empty(), "{from} -> {to}");
        assert!(error.to_string().contains("agent/plan-capped/weekly"));
        assert!(error.problems.iter().any(|problem| problem.classification.as_str() == "schema/conflict"
            && problem.problem.as_ref().is_some_and(|typed| typed.reason.as_str() == "inherited_contract_changed")), "{error}");
    }
}

#[test]
fn occurrence_clones_share_the_finished_message_and_observation() {
    let occurrence = EventOccurrence::new(facts("interpolate/undefined-untyped", json!({"name":"nmae", "suggestion":"name"}))).unwrap();
    let cloned = occurrence.clone();
    let event = occurrence.finished();
    assert!(Arc::ptr_eq(&event, &cloned.finished()));
    assert_eq!(event.title(), "Undefined Variable: nmae");
    assert_eq!(event.facts().at, occurrence.facts().at);
    assert!(event.message().contains("Did you mean") && event.message().contains("name"), "{}", event.message());
}

#[test]
fn missing_optional_fact_renders_without_inventing_a_value() {
    let occurrence = EventOccurrence::new(facts("interpolate/undefined-untyped", json!({"name":"nmae"}))).unwrap();
    let event = occurrence.finished();
    assert_eq!(event.title(), "Undefined Variable: nmae");
    assert!(!event.message().contains("or try"));
    assert_eq!(event.facts().detail(), &json!({"name":"nmae"}));
}

#[test]
fn preparation_failure_preserves_original_facts_and_severity() {
    let mut original = facts("interpolate/undefined-untyped", json!({"name":12, "authored":"kept"}));
    original.producer_severity = EventSeverity::Error;
    let event = EventOccurrence::new(original.clone()).unwrap().finished();
    assert_eq!(event.title(), "interpolate/undefined-untyped");
    assert_eq!(event.message(), "The message for this event could not be prepared.");
    assert_eq!(event.severity(), EventSeverity::Error);
    assert_eq!(event.facts(), &original);
}

#[test]
fn untemplated_classification_uses_an_independent_literal_fallback() {
    let original = facts("system/cpu/high", json!({}));
    let event = EventOccurrence::new(original.clone()).unwrap().finished();
    assert_eq!(event.title(), "system/cpu/high");
    assert_eq!(event.message(), "The message for this event could not be prepared.");
    assert_eq!(event.facts(), &original);
}

#[test]
fn immediate_cause_uses_its_own_template_and_has_no_nested_cause() {
    let deepest = EventOccurrence::new(facts("body/empty", json!({"reason":"authored_empty"}))).unwrap();
    let cause = EventOccurrence::new(facts("condition/undefined-untyped", json!({"name":"enabled","site":"condition"}))).unwrap().with_cause(deepest);
    let parent = EventOccurrence::new(facts("interpolate/undefined-untyped", json!({"name":"title","site":"interpolation"}))).unwrap().with_cause(cause);
    let serialized = serde_json::to_value(parent.finished().as_ref()).unwrap();
    assert_eq!(serialized["cause"]["title"], "Undefined Condition Variable: enabled");
    assert_eq!(serialized["cause"]["code"], "condition/undefined-untyped");
    assert!(serialized["cause"].get("cause").is_none());
}

fn inventory(prefixes: &[&str]) -> String {
    let mut text = "pub(super) const EMBEDDED_TEMPLATES: &[(&str, &str)] = &[\n".to_owned();
    for prefix in prefixes {
        text.push_str(&format!("    (\"{prefix}\", include_str!(\"../../../user-events/{prefix}/event.md\")),\n"));
    }
    text.push_str("];\n");
    text
}

fn asset(tree: &std::path::Path, prefix: &str) {
    let directory = tree.join(prefix);
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("event.md"), "template").unwrap();
}

#[test]
fn build_checker_accepts_matching_assets_and_watches_nested_directories() {
    let tree = tempfile::tempdir().unwrap();
    asset(tree.path(), "internal/bug");
    let watched = inventory_check::check(tree.path(), &inventory(&["internal/bug"])).unwrap();
    assert!(watched.contains(&tree.path().join("internal")));
    assert!(watched.contains(&tree.path().join("internal/bug/event.md")));
}

#[test]
fn build_checker_rejects_deleted_asset() {
    let tree = tempfile::tempdir().unwrap();
    let error = inventory_check::check(tree.path(), &inventory(&["internal/bug"])).unwrap_err();
    assert!(error.contains("missing [\"internal/bug\"]"));
    assert!(error.contains("just user-event-catalog --write"));
}

#[test]
fn build_checker_rejects_new_asset_missing_from_inventory() {
    let tree = tempfile::tempdir().unwrap();
    asset(tree.path(), "internal/bug");
    asset(tree.path(), "interpolate/undefined-untyped");
    let error = inventory_check::check(tree.path(), &inventory(&["internal/bug"])).unwrap_err();
    assert!(error.contains("unlisted [\"interpolate/undefined-untyped\"]"));
}

#[test]
fn build_checker_rejects_duplicate_unregistered_and_out_of_tree_entries() {
    let tree = tempfile::tempdir().unwrap();
    asset(tree.path(), "internal/bug");
    for text in [
        inventory(&["internal/bug", "internal/bug"]),
        inventory(&["internal/unknown"]),
        inventory(&["internal/bug"]).replace("../../../user-events/internal/bug/event.md", "../../../../../outside/event.md"),
    ] {
        assert!(inventory_check::check(tree.path(), &text).is_err(), "{text}");
    }
}

#[test]
fn build_checker_rejects_unregistered_and_invalid_case_asset_paths() {
    for prefix in ["internal/unknown", "internal/Bug"] {
        let tree = tempfile::tempdir().unwrap();
        asset(tree.path(), prefix);
        let error = inventory_check::check(tree.path(), &inventory(&["internal/bug"])).unwrap_err();
        assert!(error.contains("just user-event-catalog --write"), "{error}");
    }
}

#[cfg(unix)]
#[test]
fn build_checker_refuses_symlink_assets_and_directories() {
    use std::os::unix::fs::symlink;
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("event.md"), "outside").unwrap();
    let tree = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tree.path().join("internal/bug")).unwrap();
    symlink(outside.path().join("event.md"), tree.path().join("internal/bug/event.md")).unwrap();
    assert!(inventory_check::check(tree.path(), &inventory(&["internal/bug"])).unwrap_err().contains("symlinks"));
    let directory_tree = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(directory_tree.path().join("internal")).unwrap();
    symlink(outside.path(), directory_tree.path().join("internal/bug")).unwrap();
    assert!(inventory_check::check(directory_tree.path(), &inventory(&["internal/bug"])).unwrap_err().contains("symlinks"));
    let root_link = directory_tree.path().join("root-link");
    symlink(outside.path(), &root_link).unwrap();
    assert!(inventory_check::check(&root_link, &inventory(&["internal/bug"])).unwrap_err().contains("never symlinks"));
}

#[test]
fn generated_inventory_is_reproducible_from_the_embedded_sources() {
    let committed = include_str!("../../src/user_events/embedded_templates.rs");
    let mut expected = "// GENERATED by `just user-event-catalog --write`; do not edit by hand.\npub(super) const EMBEDDED_TEMPLATES: &[(&str, &str)] = &[\n".to_owned();
    for (prefix, _) in embedded_sources() {
        expected.push_str(&format!("    (\"{prefix}\", include_str!(\"../../../user-events/{prefix}/event.md\")),\n"));
    }
    expected.push_str("];\n");
    assert_eq!(committed, expected);
}

#[test]
fn example_must_select_its_own_deepest_template() {
    let source = include_str!("../../../user-events/agent/plan-capped/event.md");
    let child = source.replace("code: agent/plan-capped\n", "code: agent/plan-capped/weekly\n");
    let error = PreparedCatalog::parse([("agent/plan-capped", child.as_str()), ("agent/plan-capped/weekly", child.as_str())]).err().unwrap();
    assert!(error.to_string().contains("precise template"));
}

#[test]
fn child_can_add_facts_while_preserving_the_parent_contract() {
    let source = include_str!("../../../user-events/agent/plan-capped/event.md");
    let child = source.replace("code: agent/plan-capped\n", "code: agent/plan-capped/weekly\n")
        .replace("        scope: string", "        request_label: string\n        scope: string")
        + "\n{{ err.detail.request_label }}\n";
    let catalog = PreparedCatalog::parse([("agent/plan-capped", source), ("agent/plan-capped/weekly", child.as_str())]).unwrap();
    let selected = catalog.select("agent/plan-capped/weekly".parse().unwrap()).unwrap();
    let rendered = selected.render(&facts("agent/plan-capped/weekly", json!({"reason":"usage_capped", "provider":"example-provider", "request_label":"weekly"}))).unwrap();
    assert_eq!(rendered.title, "Agent Plan Limit Reached");
}

#[test]
fn producer_override_preserves_warning_text_and_severity() {
    let mut original = facts("interpolate/undefined-untyped", json!({"name":"nmae"}));
    original.severity_override = Some(EventSeverity::Error);
    let event = EventOccurrence::new(original.clone()).unwrap().finished();
    assert_eq!(event.severity(), EventSeverity::Error);
    assert_eq!(event.title(), "Undefined Variable: nmae");
    assert_eq!(event.facts(), &original);
}

#[test]
fn recovery_severity_keeps_observation_cause_and_evidence() {
    let cause = EventOccurrence::new(facts("body/empty", json!({"reason":"authored_empty"}))).unwrap();
    let occurrence = EventOccurrence::new(facts("schema/malformed", json!({"reason":"trigger_match"}))).unwrap()
        .with_cause(cause).with_evidence(darkmatter::findings::DiagnosticDisplay {
            notes: vec!["The trigger was skipped.".into()], ..Default::default()
        });
    let error = occurrence.finished();
    let warning = occurrence.with_severity(EventSeverity::Warn);
    let finished = warning.finished();
    assert_eq!(finished.severity(), EventSeverity::Warn);
    assert_eq!(error.severity(), EventSeverity::Error);
    assert_eq!(finished.facts().at, error.facts().at);
    let value = serde_json::to_value(finished.as_ref()).unwrap();
    assert_eq!(value["cause"]["code"], "body/empty");
    assert_eq!(value["cause"]["at"], value["at"]);
    assert_eq!(warning.evidence().notes, ["The trigger was skipped."]);
    assert!(Arc::ptr_eq(&finished, &warning.with_severity(EventSeverity::Warn).finished()));
}

#[test]
fn parent_message_can_read_the_independently_finished_cause_facts() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let parent = source.replace("example:\n", "example:\n    cause:\n        code: condition/undefined-untyped\n        origin: author\n        disposition: correctable\n        at: '2026-11-30T09:34:00Z'\n        detail: {name: enabled}\n");
    let parent = format!("{parent}\nCaused by {{{{ err.cause.code }}}}.\n");
    let condition = include_str!("../../../user-events/condition/undefined-untyped/event.md");
    let catalog = PreparedCatalog::parse([("interpolate/undefined-untyped", parent.as_str()), ("condition/undefined-untyped", condition)]).unwrap();
    let cause = catalog.finish(&facts("condition/undefined-untyped", json!({"name":"enabled"})), None).unwrap();
    let event = catalog.finish(&facts("interpolate/undefined-untyped", json!({"name":"title"})), Some(&cause.into())).unwrap();
    assert!(event.message().contains("Caused by condition/undefined-untyped."));
    assert_eq!(serde_json::to_value(event).unwrap()["cause"]["title"], "Undefined Condition Variable: enabled");
}

#[test]
fn template_expressions_see_the_finished_severity() {
    let source = include_str!("../../../user-events/internal/bug/event.md");
    let source = source.replace("title: 'Internal Error: {{ err.detail.invariant }}'", "title: 'Severity {{ err.severity }}'");
    let catalog = PreparedCatalog::parse([("internal/bug", source.as_str())]).unwrap();
    let original = facts("internal/bug", json!({"invariant":"classification_unavailable"}));
    let event = catalog.finish(&original, None).unwrap();
    assert_eq!(event.severity(), EventSeverity::Error);
    assert_eq!(event.title(), "Severity error");
    let mut overridden = original;
    overridden.severity_override = Some(EventSeverity::Debug);
    let event = catalog.finish(&overridden, None).unwrap();
    assert_eq!(event.severity(), EventSeverity::Debug);
    assert_eq!(event.title(), "Severity debug");
}

#[test]
fn cause_example_uses_its_own_detail_schema() {
    let source = include_str!("../../../user-events/interpolate/undefined-untyped/event.md");
    let parent = source.replace("example:\n", "example:\n    cause:\n        code: condition/undefined-untyped\n        origin: author\n        disposition: correctable\n        at: '2026-11-30T09:34:00Z'\n        detail: {name: 123}\n");
    let condition = include_str!("../../../user-events/condition/undefined-untyped/event.md");
    let error = PreparedCatalog::parse([("interpolate/undefined-untyped", parent.as_str()), ("condition/undefined-untyped", condition)]).err().expect("cause detail must use its own classification's schema");
    assert!(error.to_string().contains("example.cause.detail.name"));
}

#[test]
fn cause_example_uses_its_own_default_severity() {
    let source = include_str!("../../../user-events/internal/bug/event.md");
    let parent = source.replace("example:\n", "example:\n    cause:\n        code: condition/undefined-untyped\n        at: '2026-11-30T09:34:00Z'\n        detail: {name: enabled}\n");
    let condition = include_str!("../../../user-events/condition/undefined-untyped/event.md")
        .replace("severity: warn", "severity: info")
        .replace("    origin: author\n", "")
        .replace("    disposition: correctable\n", "");
    let catalog = PreparedCatalog::parse([("internal/bug", parent.as_str()), ("condition/undefined-untyped", condition.as_str())]).unwrap();
    assert_eq!(catalog.select("internal/bug".parse().unwrap()).unwrap().example()["cause"]["severity"], "info");
    catalog.verify(&["internal/bug", "condition/undefined-untyped"]).unwrap();
}

#[test]
fn passive_preparation_defers_pure_evaluation_failure_to_the_verifier() {
    let source = include_str!("../../../user-events/internal/bug/event.md");
    let source = format!("{source}\n{{{{ 1 / 0 }}}}\n");
    let catalog = PreparedCatalog::parse([("internal/bug", source.as_str())]).unwrap();
    let error = catalog.verify(&["internal/bug"]).unwrap_err();
    assert_eq!(error.problems.len(), 1);
    assert_eq!(error.problems[0].classification.as_str(), "expression/malformed");
    assert!(error.problems[0].path.starts_with("user-events/internal/bug/event.md:"));
}

#[test]
fn cause_example_without_its_own_template_is_a_located_refusal() {
    let source = include_str!("../../../user-events/internal/bug/event.md");
    let parent = source.replace("example:\n", "example:\n    cause:\n        code: body/empty\n        origin: author\n        disposition: correctable\n        at: '2026-11-30T09:34:00Z'\n        detail: {}\n");
    let error = PreparedCatalog::parse([("internal/bug", parent.as_str())]).err().unwrap();
    assert!(error.problems[0].path.ends_with(":example.cause.code"));
    assert!(error.problems[0].message.contains("no template"));
}

#[test]
fn an_invalid_cause_example_code_names_its_own_field() {
    let source = include_str!("../../../user-events/internal/bug/event.md");
    let condition = include_str!("../../../user-events/condition/undefined-untyped/event.md");
    let parse = |code: &str| {
        let cause = format!("example:\n    cause:\n{code}        origin: author\n        disposition: correctable\n        at: '2026-11-30T09:34:00Z'\n        detail: {{name: enabled}}\n");
        let parent = source.replace("example:\n", &cause);
        PreparedCatalog::parse([("internal/bug", parent.as_str()), ("condition/undefined-untyped", condition)]).map(|_| ())
    };
    parse("        code: condition/undefined-untyped\n").unwrap();
    for code in ["", "code: null", "code: 123", "code: [internal/bug]", "code: ''", "code: no/such-code"] {
        let error = parse(&if code.is_empty() { String::new() } else { format!("        {code}\n") }).unwrap_err();
        assert_eq!(error.problems.len(), 1, "{code}: {error}");
        assert_eq!(error.problems[0].path, "user-events/internal/bug/event.md:example.cause.code", "{code}: {error}");
    }
}

/// The cause's title and body are another template's text, so the failure
/// names the cause example, never an `example.cause.title` nobody wrote.
#[test]
fn a_cause_examples_failing_message_names_the_cause() {
    let source = include_str!("../../../user-events/internal/bug/event.md");
    let parent = source.replace("example:\n", "example:\n    cause:\n        code: condition/undefined-untyped\n        origin: author\n        disposition: correctable\n        at: '2026-11-30T09:34:00Z'\n        detail: {name: enabled}\n");
    let condition = include_str!("../../../user-events/condition/undefined-untyped/event.md");
    let title = condition.lines().find(|line| line.starts_with("title:")).unwrap();
    for (own, condition) in [("body", format!("{condition}\n{{{{ 1 / 0 }}}}\n")), ("title", condition.replacen(title, "title: 'Broken {{ 1 / 0 }}'", 1))] {
        let catalog = PreparedCatalog::parse([("internal/bug", parent.as_str()), ("condition/undefined-untyped", condition.as_str())]).unwrap();
        let error = catalog.verify(&[]).unwrap_err();
        let paths = error.problems.iter().map(|problem| problem.path.as_str()).collect::<Vec<_>>();
        assert_eq!(paths, [format!("user-events/condition/undefined-untyped/event.md:{own}"), "user-events/internal/bug/event.md:example.cause".into()], "{error}");
    }
}

#[test]
fn explicit_preparation_checks_the_supplied_cause_detail() {
    let cause = darkmatter::user_events::UserEvent::new(
        facts("condition/undefined-untyped", json!({"name":123})),
        Some(EventSeverity::Warn), "Unvalidated cause", "Message",
    ).unwrap().into();
    let error = embedded_catalog().unwrap().finish(
        &facts("interpolate/undefined-untyped", json!({"name":"title","site":"interpolation"})), Some(&cause),
    ).unwrap_err();
    assert_eq!(error.path, "cause.detail.name");
    assert_eq!(error.classification.as_str(), "schema/malformed");
}

#[test]
fn cold_runtime_templates_match_full_catalog_inheritance_and_cause_validation() {
    let cause = EventOccurrence::new(facts("shell/failed", json!({"command":"tool", "reason":"execution_failed"}))).unwrap();
    let events = [
        EventOccurrence::new(facts("interpolate/undefined-untyped", json!({"name":"nmae"}))).unwrap(),
        EventOccurrence::new(facts("agent/plan-capped/5-hour", json!({"reason":"usage_capped", "provider":"example"}))).unwrap(),
        EventOccurrence::new(facts("agent/plan-capped/weekly", json!({"reason":"usage_capped", "provider":"example"}))).unwrap(),
        EventOccurrence::new(facts("lifecycle/failed", json!({"action":"shell", "reason":"action_failed"}))).unwrap().with_cause(cause),
    ];
    let observed: Vec<_> = events.iter().map(EventOccurrence::finished).collect();
    let catalog = embedded_catalog().unwrap();
    for (occurrence, event) in events.iter().zip(observed) {
        let expected = catalog.finish(occurrence.facts(), event.cause.as_ref()).unwrap();
        assert_eq!(serde_json::to_value(event.as_ref()).unwrap(), serde_json::to_value(expected).unwrap());
        assert!(Arc::ptr_eq(&event, &occurrence.finished()));
    }
}

#[test]
fn terminal_delivery_is_shared_without_changing_passive_views_or_other_occurrences() {
    let captured = facts("schema/malformed", json!({"reason":"bad schema"}));
    let occurrence = EventOccurrence::new(captured.clone()).unwrap();
    let view = darkmatter::user_events::presentation::LogEntry::new(&occurrence, None);
    let before = serde_json::to_value(&view).unwrap();
    assert_eq!(view.plain(), view.plain());
    assert!(occurrence.claim_terminal_delivery(), "passive readers do not claim delivery");
    for clone in [occurrence.clone(), occurrence.clone().with_evidence(Default::default()),
        occurrence.pin_location(), occurrence.at_property("$schema"),
        occurrence.with_severity(EventSeverity::Error), occurrence.clone().with_cause(occurrence.clone())] {
        assert!(!clone.claim_terminal_delivery(), "refining an occurrence does not deliver it twice");
    }
    assert_eq!(serde_json::to_value(&view).unwrap(), before);
    assert_eq!(view.plain(), view.plain(), "rendering remains repeatable after delivery");
    assert!(EventOccurrence::new(captured).unwrap().claim_terminal_delivery(), "identical facts do not merge distinct observations");
}

#[test]
fn evidence_refinements_share_the_unfinished_message_cell() {
    let original = EventOccurrence::new(facts("interpolate/not-allowed", json!({"reason": "the value is unavailable"}))).unwrap();
    let mut evidence = darkmatter::findings::DiagnosticDisplay::default();
    evidence.notes.push("the original authored site".into());
    let refined = original.clone().with_evidence(evidence);
    let first = refined.finished();
    let second = original.finished();
    assert!(std::sync::Arc::ptr_eq(&first, &second));
    assert_eq!(serde_json::to_value(first.as_ref()).unwrap(), serde_json::to_value(second.as_ref()).unwrap());
}

#[test]
fn wrapper_detail_keeps_the_original_cause_observation_and_delivery_claim() {
    let cause = EventOccurrence::new(facts("body/empty", json!({"reason":"authored_empty"}))).unwrap();
    let occurrence = EventOccurrence::new(facts("lifecycle/failed", json!({"action":"error", "reason":"Authored refusal."}))).unwrap()
        .with_cause(cause).with_evidence(darkmatter::findings::DiagnosticDisplay {
            notes: vec!["Original evidence.".into()], ..Default::default()
        });
    let original = serde_json::to_value(occurrence.finished().as_ref()).unwrap();
    assert!(occurrence.claim_terminal_delivery());
    let wrapped = occurrence.with_detail_fields(json!({"command":"prep","target":"child.md"}).as_object().unwrap().clone());
    let finished = wrapped.finished();
    let observed = serde_json::to_value(finished.as_ref()).unwrap();
    for field in ["code", "at", "origin", "disposition", "message", "cause"] {
        assert_eq!(observed[field], original[field], "{field}");
    }
    assert_eq!(observed["detail"]["command"], "prep");
    assert_eq!(observed["detail"]["target"], "child.md");
    assert_eq!(wrapped.evidence().notes, ["Original evidence."]);
    assert!(!wrapped.claim_terminal_delivery());
    assert!(Arc::ptr_eq(&finished, &wrapped.finished()));
}

#[test]
fn enclosing_placement_keeps_original_related_sites_and_is_repeatable() {
    use darkmatter::findings::{Diagnostic, DiagnosticRelated, DiagnosticSource, Severity};
    let dir = tempfile::tempdir().unwrap();
    let origin = DiagnosticRelated { message: "provider: from `agent`".into(), source: DiagnosticSource::at(Some(dir.path().join("child.md")), 2, 1) };
    let caller = DiagnosticRelated { message: "prep requested here".into(), source: DiagnosticSource::at(Some(dir.path().join("parent.md")), 4, 3) };
    let mut child = Diagnostic::projected("composition.model_required", Severity::Error, "model missing", None);
    child.related.push(origin.clone());
    darkmatter::user_events::document::attach(&mut child, "agent/missing", json!({"reason":"model missing"}), true);
    let original = child.event.occurrence().unwrap().clone().with_cause(EventOccurrence::new(facts("body/empty", json!({"reason":"empty"}))).unwrap());
    let before = serde_json::to_value(original.finished().as_ref()).unwrap();
    assert!(original.claim_terminal_delivery());
    let mut host = Diagnostic::projected("composition.failed", Severity::Error, "prep failed", None);
    host.event = original.into();
    host.related.push(caller);
    darkmatter::user_events::document::refresh(&mut host);
    let first = host.user_event().unwrap();
    let value = serde_json::to_value(first.as_ref()).unwrap();
    assert_eq!(value["related"].as_array().unwrap().len(), 2, "{value:#}");
    assert_eq!(value["related"][0]["note"], origin.message);
    assert_eq!(value["related"][0]["line"], 2);
    assert_eq!(value["related"][1]["note"], "prep requested here");
    for field in ["at", "code", "cause", "message"] { assert_eq!(value[field], before[field], "{field}"); }
    assert!(!host.event.occurrence().unwrap().claim_terminal_delivery());
    darkmatter::user_events::document::refresh(&mut host);
    assert!(Arc::ptr_eq(&first, &host.user_event().unwrap()));
}

#[test]
fn every_template_refuses_an_unread_detail_declaration() {
    // One added declaration that no line reads must fail every shipped
    // template: none is exempt from declaration accounting.
    const DECLARATION: &str = "        $constraints: {closed: true}\n";
    for (prefix, source) in embedded_sources() {
        darkmatter::user_events::template::PreparedTemplate::parse(prefix, source).unwrap_or_else(|error| panic!("{prefix}: {error}"));
        let unread = source.replacen(DECLARATION, &format!("{DECLARATION}        unread_probe: string -> a fact no line reads\n"), 1);
        assert_ne!(&unread, source, "{prefix}: the edit must add a declaration");
        let error = darkmatter::user_events::template::PreparedTemplate::parse(prefix, &unread).err().unwrap_or_else(|| panic!("{prefix} accepted an unread declaration"));
        assert_eq!(error.classification.as_str(), "schema/not-allowed", "{prefix}: {error}");
        assert_eq!(error.problem.as_ref().map(|typed| (typed.reason.as_str(), typed.subject.as_deref())), Some(("unread_detail", Some("unread_probe"))), "{prefix}: {error}");
        assert!(error.offset > 0, "{prefix}: the refusal is located");
    }
    let strict = "---\ntitle: Resume refused\nseverity: error\n$schema:\n    detail:\n        $constraints: {closed: true}\n        reason: string(required)\n        certain: boolean\nexample:\n    code: lifecycle/not-allowed/resume\n    origin: author\n    disposition: correctable\n    at: '2026-11-30T09:34:00Z'\n    detail:\n        reason: resume_incompatible\n---\nRefused: {{ err.detail.reason }}.\n";
    let error = PreparedCatalog::parse([("lifecycle/not-allowed/resume", strict)]).err().unwrap();
    assert_eq!(error.problems.len(), 1, "{error}");
    let problem = &error.problems[0];
    assert_eq!(problem.classification.as_str(), "schema/not-allowed");
    assert_eq!(problem.problem.as_ref().map(|typed| (typed.reason.as_str(), typed.subject.as_deref())), Some(("unread_detail", Some("certain"))));
    let justified = strict.replacen("example:", "detail-usage:\n    certain: lifecycle\nexample:", 1);
    let catalog = PreparedCatalog::parse([("lifecycle/not-allowed/resume", justified.as_str())]).unwrap();
    catalog.verify(&["lifecycle/not-allowed/resume"]).unwrap();
}

/// What `host_profile::builtin_error_codes(host)` publishes, rebuilt here from
/// a catalog prepared from the embedded sources instead of the process-wide
/// cache: every active code with its declared non-`$` detail names in order;
/// `md` omits the event families only Claudine raises, and Claudine adds its
/// routine cancellation context.
fn source_built_error_codes(host: &str) -> std::collections::BTreeMap<String, Vec<String>> {
    const CLAUDINE_ONLY_FAMILIES: [&str; 7] = ["agent", "changes", "integration", "loop", "output", "sequence", "session"];
    if !matches!(host, "md" | "claudine") {
        return Default::default();
    }
    let catalog = PreparedCatalog::parse(embedded_sources().iter().copied()).unwrap();
    let mut codes: std::collections::BTreeMap<String, Vec<String>> = ACTIVE_CLASSIFICATIONS
        .iter()
        .filter(|code| host == "claudine" || !CLAUDINE_ONLY_FAMILIES.contains(&code.split('/').next().unwrap()))
        .map(|code| {
            let template = catalog.select(code.parse().unwrap()).unwrap_or_else(|| panic!("{code} selects a template"));
            let names = template.detail_declaration().as_object().unwrap_or_else(|| panic!("{code} declares a detail object"))
                .keys().filter(|name| !name.starts_with('$')).cloned().collect();
            ((*code).to_string(), names)
        })
        .collect();
    if host == "claudine" {
        codes.insert("composition.cancelled".to_string(), ["group", "leg", "cause"].map(str::to_string).to_vec());
    }
    codes
}

/// The built-in inventories equal the source-built expectation, code for code
/// and field for field; every family `md` omits has an active code, so the
/// exclusion is observable; any other host has no built-in inventory.
#[test]
fn builtin_error_codes_equal_the_uncached_source_catalog_for_each_host() {
    use darkmatter::lifecycle::host_profile::builtin_error_codes;

    let claudine = builtin_error_codes("claudine");
    assert_eq!(*claudine, source_built_error_codes("claudine"));
    assert_eq!(claudine["composition.cancelled"], ["group", "leg", "cause"]);
    let md = builtin_error_codes("md");
    assert_eq!(*md, source_built_error_codes("md"));
    assert!(!md.contains_key("composition.cancelled"));
    for family in ["agent", "changes", "integration", "loop", "output", "sequence", "session"] {
        assert!(claudine.keys().any(|code| code.starts_with(&format!("{family}/"))), "{family}");
        assert!(!md.keys().any(|code| code.starts_with(&format!("{family}/"))), "{family}");
    }
    for host in ["other", "relay", ""] {
        assert!(builtin_error_codes(host).is_empty(), "{host:?}");
    }
}

/// Each built-in host's inventory is one map for the process, and the hosts
/// that have none share one empty map.
#[test]
fn builtin_error_codes_are_one_map_per_host() {
    use darkmatter::lifecycle::host_profile::builtin_error_codes;

    for host in ["md", "claudine", "relay"] {
        assert!(std::ptr::eq(builtin_error_codes(host), builtin_error_codes(host)), "{host}");
    }
    assert!(!std::ptr::eq(builtin_error_codes("md"), builtin_error_codes("claudine")));
    assert!(!std::ptr::eq(builtin_error_codes("md"), builtin_error_codes("relay")));
    assert!(std::ptr::eq(builtin_error_codes("relay"), builtin_error_codes("")));
}

/// The `md` lifecycle artifact's `errors` section is the source-built `md`
/// inventory, sorted by code with each detail array in declaration order.
#[test]
fn the_md_lifecycle_artifact_publishes_the_source_built_inventory() {
    use darkmatter::lifecycle::host_profile::lifecycle_artifact;

    let artifact = lifecycle_artifact(&darkmatter::lifecycle::md_host::parse_options(None), &[], "pinned");
    let root: serde_json::Value = serde_json::from_str(&artifact).unwrap();
    let expected: Vec<serde_json::Value> = source_built_error_codes("md")
        .into_iter()
        .map(|(code, detail)| json!({ "code": code, "detail": detail }))
        .collect();
    assert_eq!(root["errors"], serde_json::Value::Array(expected));
}

/// The lifecycle call codes and their typed fields reach both built-in
/// hosts' inventories, so DMLS completes `err.code` and `err.detail` for
/// them in a `failure` handler.
#[test]
fn builtin_error_codes_export_the_lifecycle_call_form_codes_and_fields() {
    use darkmatter::lifecycle::host_profile::builtin_error_codes;

    for host in ["md", "claudine"] {
        let codes = builtin_error_codes(host);
        for (code, fields) in [
            ("lifecycle/invalid-value/call-shape", &["reason", "property", "event"][..]),
            ("lifecycle/invalid-value/set-destination", &["reason", "property", "event", "action", "certain"][..]),
            ("lifecycle/not-allowed/shell-call", &["reason", "property", "event", "action", "certain", "name"][..]),
            ("expression/arguments/too-many", &["event", "mapping_options"][..]),
            ("expression/arguments/missing", &["event"][..]),
            ("expression/arguments/invalid-type", &["event"][..]),
            ("expression/arguments/ambiguous", &["event"][..]),
            ("expression/malformed", &["event"][..]),
        ] {
            let exported = codes.get(code).unwrap_or_else(|| panic!("{host}: {code} is not exported"));
            for field in fields {
                assert!(exported.iter().any(|name| name == field), "{host}: {code} lacks `{field}`: {exported:?}");
            }
        }
        // A registered child keeps every field of its parent.
        for (child, parent) in [
            ("lifecycle/invalid-value/call-shape", "lifecycle/invalid-value"),
            ("lifecycle/invalid-value/set-destination", "lifecycle/invalid-value"),
            ("lifecycle/not-allowed/shell-call", "lifecycle/not-allowed"),
        ] {
            for field in &codes[parent] {
                assert!(codes[child].contains(field), "{host}: {child} drops `{field}` of {parent}");
            }
            let selector: darkmatter::user_events::ClassificationPrefix = parent.parse().unwrap();
            assert!(selector.matches(child.parse().unwrap()), "a handler selecting {parent} receives {child}");
        }
    }
}
