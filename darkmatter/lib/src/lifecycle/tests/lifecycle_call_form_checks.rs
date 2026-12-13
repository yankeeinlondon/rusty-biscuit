//! Passive checks of actions written as calls: the outer verb bound against
//! its lifecycle signature and the calls inside its operands checked by the
//! ordinary expression rules, at the call scalar's own site, under the
//! guards that enclose it, through `md`'s public parse and call checks.

use std::path::{Path, PathBuf};

use serde_json::Value;
use tempfile::TempDir;

use super::super::md_host;
use super::super::source_map::AuthoredSegment;
use super::super::validate::{LifecycleSurfaceCalls, lifecycle_call_checks, reject_incompatible_calls};
use super::*;
use crate::markdown::Markdown;
use crate::markdown::compose::ComposeSource;
use crate::markdown::compose::expression::{ArgumentCategory, INCOMPATIBLE_CALL_CODE};
use crate::markdown::compose::report_diagnostics::error_diagnostics;
use crate::markdown::schemas::{DarkmatterSchemas, EffectiveSchema};

use ArgumentCategory::{Incompatible, NullableMatch};

const SCHEMA: &str = "$schema:\n  maybe: string\n  count: number\n  flag: boolean(required)\n";

/// One document on disk: its frontmatter as JSON, its `md` lifecycle, its
/// effective schema, and its authored text.
struct Document {
    _dir: TempDir,
    path: PathBuf,
    text: String,
    value: Value,
    config: LifecycleConfig,
    schema: EffectiveSchema,
}

impl Document {
    fn new(stacks: &str) -> Self {
        let dir = TempDir::new().unwrap();
        let frontmatter = format!("{SCHEMA}flag: true\n{stacks}");
        let text = format!("---\n{frontmatter}---\nBody\n");
        let path = dir.path().join("doc.md");
        std::fs::write(&path, &text).unwrap();
        let markdown = Markdown::try_from(path.as_path()).unwrap().with_source(ComposeSource::File(path.clone()));
        let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
        let schema = DarkmatterSchemas::new(context).effective_for(&markdown).unwrap().expect("an effective schema");
        let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(&frontmatter).unwrap();
        let value: Value = serde_json::to_value(yaml).unwrap();
        let config = md_host::parse_lifecycle(&value, &path, None).expect("the lifecycle parses");
        Self { _dir: dir, path, text, value, config, schema }
    }

    fn surfaces(&self) -> Vec<LifecycleSurfaceCalls> {
        lifecycle_call_checks(&self.value, &self.config, md_host::registry(), Some(&self.schema))
    }

    fn reject(&self) -> Result<Vec<crate::markdown::compose::ComposeWarning>, LifecycleError> {
        reject_incompatible_calls(&self.value, &self.config, &self.path, Some(&self.text), md_host::registry(), Some(&self.schema))
    }
}

/// `(property, category)` of every shown check, in walk order.
fn shown(surfaces: &[LifecycleSurfaceCalls]) -> Vec<(String, ArgumentCategory)> {
    surfaces
        .iter()
        .flat_map(|surface| surface.checks.iter().map(move |found| (surface.property.to_string(), found.check.category())))
        .collect()
}

#[test]
fn the_motivating_initializer_passes_every_passive_check_at_its_scalar() {
    let document = Document::new("spec: ./review.md\ninitialize:\n  - set_frontmatter(spec, 'open-rulings', [])\nfinalize: info('done')\n");

    let mut paths = Vec::new();
    walk_stack(document.config.stack(LifecycleSignal::Initialize), &mut |path, surface| {
        assert!(surface.is_expression(), "a call operand is an expression");
        paths.push((path.to_string(), surface.call.expect("a call operand").text().to_string()));
    });
    assert_eq!(
        paths,
        [
            ("initialize[0]".to_string(), "spec".to_string()),
            ("initialize[0]".to_string(), "'open-rulings'".to_string()),
            ("initialize[0]".to_string(), "[]".to_string()),
        ],
        "every operand is at the call scalar's path"
    );

    let surfaces = document.surfaces();
    let sites: Vec<(String, String, Vec<AuthoredSegment>)> =
        surfaces.iter().map(|surface| (surface.property.to_string(), surface.text.clone(), surface.location.clone())).collect();
    assert_eq!(
        sites,
        [
            (
                "initialize[0]".to_string(),
                "set_frontmatter(spec, 'open-rulings', [])".to_string(),
                vec![AuthoredSegment::Key("initialize".into()), AuthoredSegment::Index(0)],
            ),
            ("finalize".to_string(), "info('done')".to_string(), vec![AuthoredSegment::Key("finalize".into())]),
        ],
        "one surface per call, at its own scalar"
    );
    // `spec` has no declared type, so its operand is only unknown until the
    // event runs: shown to a strict reader, never refused or warned about.
    assert_eq!(shown(&surfaces), [("initialize[0]".to_string(), ArgumentCategory::Unknown)]);
    assert!(document.reject().expect("nothing is rejected").is_empty());
}

#[test]
fn a_nullable_operand_is_shown_only_where_no_guard_proves_it_present() {
    let document = Document::new(
        "composed:\n  - when: maybe\n    then:\n      - set_frontmatter(maybe, 'k', 1)\n    else:\n      - set_frontmatter(maybe, 'k', 2)\n  - set_frontmatter(maybe, 'k', 3)\n",
    );
    assert_eq!(
        shown(&document.surfaces()),
        [("composed[0].else[0]".to_string(), NullableMatch), ("composed[1]".to_string(), NullableMatch)]
    );
}

#[test]
fn a_call_and_its_mapping_type_a_nested_call_alike_under_their_guards() {
    let call = Document::new(
        "composed:\n  - when: count\n    then:\n      - info(min(count, 5))\n  - info(min(count, 5))\n",
    );
    let mapping = Document::new(
        "composed:\n  - when: count\n    then:\n      - info: \"{{ min(count, 5) }}\"\n  - info: \"{{ min(count, 5) }}\"\n",
    );
    assert_eq!(shown(&call.surfaces()), [("composed[1]".to_string(), NullableMatch)]);
    assert_eq!(shown(&mapping.surfaces()), [("composed[1].info.text".to_string(), NullableMatch)]);
}

#[test]
fn a_set_call_ends_the_guard_facts_a_mapping_set_ends() {
    for set in ["set('maybe', null)", "set:\n          maybe: null"] {
        let document = Document::new(&format!(
            "composed:\n  - when: maybe\n    then:\n      - set_frontmatter(maybe, 'k', 1)\n      - {set}\n      - set_frontmatter(maybe, 'k', 2)\n"
        ));
        assert_eq!(shown(&document.surfaces()), [("composed[0].then[2]".to_string(), NullableMatch)], "{set}");
    }
}

#[test]
fn an_invalid_nested_call_is_rejected_in_a_branch_that_never_runs() {
    for (branch, other) in [("then", "else"), ("else", "then")] {
        let document = Document::new(&format!(
            "composed:\n  - when: 1 == 2\n    {other}:\n      - info('ok')\n    {branch}:\n      - info(min('pear', 5))\n"
        ));
        let error = document.reject().expect_err("the nested call is rejected");
        let LifecycleError::LifecycleCallRejected { property, expression, .. } = &error else {
            panic!("expected a rejected call, got {error:?}");
        };
        assert_eq!((property.as_str(), expression.as_str()), (format!("composed[0].{branch}[0]").as_str(), "info(min('pear', 5))"));
        assert_eq!(error.rejected_call().expect("the nested call's check").function, "min");
    }
}

#[test]
fn a_value_known_only_when_the_event_runs_is_deferred() {
    let document = Document::new("failed:\n  - info(err.message)\n  - set_frontmatter(err.message, 'k', 1)\n");
    assert!(shown(&document.surfaces()).is_empty());
    assert!(document.reject().expect("nothing is proven wrong").is_empty());
}

#[test]
fn an_outer_verb_bound_against_its_signature_is_rejected_at_the_operand() {
    // (stack, the operand the caret is on)
    let cases = [
        ("composed:\n  - merge_frontmatter(spec, 5)\n", "5)"),
        ("composed:\n  - 'merge_frontmatter(spec, 5)'\n", "5)"),
        ("composed:\n  - \"merge_frontmatter(spec, 5)\"\n", "5)"),
        ("composed:\n  - |-\n    merge_frontmatter(spec, 5)\n", "5)"),
        ("composed: merge_frontmatter(spec, flag)\n", "flag)"),
        ("composed:\n  - |-\n    merge_frontmatter(\n      spec,\n      flag\n    )\n", "flag\n"),
    ];
    for (stacks, operand) in cases {
        let document = Document::new(&format!("spec: ./doc.md\n{stacks}"));
        let error = document.reject().expect_err(stacks);
        let check = error.rejected_call().expect("the outer verb's check");
        assert_eq!((check.function.as_str(), check.category()), ("merge_frontmatter", Incompatible), "{stacks}");
        let diagnostic = error.call_diagnostic().expect("a located record");
        assert_eq!(diagnostic.code, INCOMPATIBLE_CALL_CODE, "{stacks}");
        let offset = document.text.find(operand).expect("the operand is authored");
        let before = &document.text[..offset];
        let line = before.matches('\n').count() + 1;
        let column = before.len() - before.rfind('\n').map_or(0, |newline| newline + 1) + 1;
        let source = diagnostic.source.as_ref().expect("a source");
        assert_eq!((source.line, source.column), (Some(line), Some(column)), "{stacks}");

        let event = error_diagnostics(&error)
            .into_iter()
            .find_map(|record| record.user_event().map(|event| event.facts().classification.as_str().to_string()))
            .expect("a classified event");
        assert!(event.starts_with("expression/arguments/"), "{stacks}: {event}");
    }
}

#[test]
fn an_interpolation_span_inside_a_call_literal_is_refused() {
    let frontmatter = serde_json::json!({ "composed": ["info('Hi {{ name }}')"] });
    let error = md_host::parse_lifecycle(&frontmatter, Path::new("doc.md"), None).expect_err("a nested span");
    let LifecycleError::LifecycleNestedSpanInLiteral { property, literal, nested, .. } = &error else {
        panic!("expected a nested span, got {error:?}");
    };
    assert_eq!((property.as_str(), literal.as_str(), nested.as_str()), ("composed[0]", "'Hi {{ name }}'", "{{ name }}"));

    // Text that only looks like a span outside a literal is the expression's
    // own syntax error, never a nested span; plain text in a literal is data.
    let plain = serde_json::json!({ "composed": ["info('Hi there')"], "finalize": "info('{ not a span }')" });
    md_host::parse_lifecycle(&plain, Path::new("doc.md"), None).expect("literal data is not linted");
}

/// The classified event of a rejected lifecycle call, as a report shows it.
fn rejected_event(error: &LifecycleError) -> crate::user_events::catalog::EventOccurrence {
    error_diagnostics(error)
        .into_iter()
        .find_map(|record| record.event.occurrence().cloned())
        .expect("a classified event")
}

/// A call action's outer verb that the passive check proves wrong carries
/// the lifecycle call's facts, as the parser's own call refusals do: the
/// action's property and the event as authored, which a handler reads as
/// `err.detail.event`.
#[test]
fn lifecycle_call_form_outer_verb_rejection_names_its_event() {
    for (stacks, property) in [
        ("initialize:\n  - merge_frontmatter(spec, 5)\n", "initialize[0]"),
        ("initialize: \"merge_frontmatter(spec, 5)\"\n", "initialize"),
        ("composed:\n  - when: flag\n    then:\n      - merge_frontmatter(spec, flag)\n", "composed[0].then[0]"),
    ] {
        let document = Document::new(&format!("spec: ./doc.md\n{stacks}"));
        let error = document.reject().expect_err(stacks);
        let occurrence = rejected_event(&error);
        assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/invalid-type", "{stacks}");
        let detail = occurrence.facts().detail();
        let event = property.split(['[', '.']).next().unwrap();
        assert_eq!((detail["property"].as_str(), detail["event"].as_str()), (Some(property), Some(event)), "{stacks}");
        assert_eq!(detail["name"], "merge_frontmatter", "{stacks}");
        assert!(detail.get("mapping_options").is_none(), "{stacks}: {detail:#}");
        crate::user_events::producer_contracts::check_occurrence("darkmatter.lifecycle_call_check", &occurrence)
            .unwrap_or_else(|mismatch| panic!("{stacks}: {mismatch}"));
        let message = occurrence.finished().message().to_string();
        assert!(message.contains(&format!("`{event}`")), "{stacks}: the message names the event: {message}");
        let location = occurrence.facts().location.as_ref().expect("located");
        assert_eq!(location.file, biscuit_file::to_forward_slash_string(&document.path), "{stacks}");
        assert!(location.column.is_some(), "{stacks}: the caret is kept");
    }
}

/// A call inside a call action's operand keeps the ordinary expression
/// record: no lifecycle `event`, `property`, or `mapping_options`.
#[test]
fn lifecycle_call_form_nested_call_rejection_keeps_the_expression_record() {
    let document = Document::new("initialize:\n  - info(min('pear', 5))\n");
    let error = document.reject().expect_err("the nested call is rejected");
    let occurrence = rejected_event(&error);
    assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/invalid-type");
    let detail = occurrence.facts().detail();
    assert_eq!(detail["name"], "min");
    for absent in ["event", "property", "mapping_options"] {
        assert!(detail.get(absent).is_none(), "{absent}: {detail:#}");
    }
}

/// Should the passive binder ever find a surplus operand on an outer verb
/// whose mapping takes options a call cannot pass, the record names them as
/// the parser's own too-many refusal does.
#[test]
fn lifecycle_call_form_outer_verb_surplus_names_the_mapping_options() {
    use crate::markdown::compose::expression::{ArgumentType, check_call_with_registration};
    use simplified_schema::simplified::DefinitionTable;
    use serde_json::json;
    let arguments = [ArgumentType::Literal(json!("echo")), ArgumentType::Literal(json!(1))];
    let check = super::super::action_shape::inspect_call_registration("shell", |registration| {
        check_call_with_registration(registration, "shell", &arguments, 0..20, vec![6..12, 14..15], &DefinitionTable::default())
    })
    .expect("`shell` has positions");
    let finding = check.rejection_diagnostic().expect("a surplus operand is rejected");
    let mut diagnostic = finding.at(Some(PathBuf::from("doc.md")), Some((3, 5)));
    super::super::validate::classify_outer_verb_rejection(&mut diagnostic, &check, finding.argument, "start[0]", "start");
    let occurrence = diagnostic.event.occurrence().expect("classified");
    assert_eq!(occurrence.facts().classification.as_str(), "expression/arguments/too-many");
    let detail = occurrence.facts().detail();
    assert_eq!((detail["event"].as_str(), detail["property"].as_str()), (Some("start"), Some("start[0]")));
    assert_eq!(detail["mapping_options"], json!(["on_error"]));
    crate::user_events::producer_contracts::check_occurrence("darkmatter.lifecycle_call_check", occurrence)
        .unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let message = occurrence.finished().message().to_string();
    assert!(message.contains("- `on_error`"), "{message}");
}
