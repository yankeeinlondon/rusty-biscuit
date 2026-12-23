//! A call action's outer verb that the passive check proves wrong reaches
//! Claudine's report and a lifecycle handler with the lifecycle call's facts
//! (`property` and `event`), while a call inside its operands keeps the
//! ordinary expression record.

use std::path::Path;

use darkmatter::markdown::Markdown;

use crate::composition::CompositionError;
use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
use crate::composition::lifecycle::{parse_lifecycle_config, reject_incompatible_calls};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};

const DOCUMENT: &str = "prompts/plan.md";

/// The rejection Claudine's preparation check returns for `text`.
fn rejected(text: &str) -> CompositionError {
    let markdown = Markdown::from(text);
    let frontmatter =
        serde_json::Value::Object(markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect());
    let path = Path::new(DOCUMENT);
    let config = parse_lifecycle_config(&frontmatter, path).expect("the lifecycle parses");
    let error = reject_incompatible_calls(&frontmatter, &config, path, Some(text), None).expect_err(text);
    assert!(matches!(error, CompositionError::LifecycleCallRejected { .. }), "{text}: {error:?}");
    error
}

#[test]
fn an_outer_verb_rejection_names_its_event_in_the_report_and_to_a_handler() {
    for (stacks, property, event) in [
        ("initialize:\n  - merge_frontmatter(spec, 5)\n", "initialize[0]", "initialize"),
        ("failure: merge_frontmatter(spec, 5)\n", "failure", "failure"),
        ("loop:\n  max: 2\n  until: 'true'\n  gate:\n    - merge_frontmatter(spec, 5)\n", "loop.gate[0]", "loop"),
    ] {
        let text = format!("---\nspec: ./review.md\n{stacks}---\nbody\n");
        let error = rejected(&text);

        let err = LifecycleErrorInfo::from_composition_error(&error).to_value();
        assert_eq!(err["code"], "expression/arguments/invalid-type", "{stacks}: {err:#}");
        assert_eq!((err["detail"]["event"].as_str(), err["detail"]["property"].as_str()), (Some(event), Some(property)), "{stacks}");
        assert!(err["detail"].get("mapping_options").is_none(), "{stacks}: {err:#}");

        let records = failure_diagnostics(&error, &ReportContext::default());
        let occurrence = records.iter().find_map(|record| record.event.occurrence()).expect("a classified record");
        assert_eq!(occurrence.facts().detail()["event"], event, "{stacks}");
        let location = occurrence.facts().location.as_ref().expect("located");
        assert_eq!(location.file, DOCUMENT, "{stacks}");
        let operand = text.find("5)").unwrap();
        assert_eq!(location.line.map(usize::from), Some(text[..operand].matches('\n').count() + 1), "{stacks}: on the operand's line");
        assert_eq!(
            error.user_event_occurrence().map(|occurrence| occurrence.facts().detail()["event"].clone()),
            Some(serde_json::json!(event)),
            "{stacks}"
        );
    }
}

#[test]
fn a_nested_call_rejection_keeps_the_expression_record() {
    let error = rejected("---\ninitialize:\n  - info(min('pear', 5))\n---\nbody\n");
    let err = LifecycleErrorInfo::from_composition_error(&error).to_value();
    assert_eq!((err["code"].as_str(), err["detail"]["name"].as_str()), (Some("expression/arguments/invalid-type"), Some("min")), "{err:#}");
    for absent in ["event", "mapping_options"] {
        assert!(err["detail"].get(absent).is_none(), "{absent}: {err:#}");
    }
}
