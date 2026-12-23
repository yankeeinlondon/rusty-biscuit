//! F1/L1: the per-attempt admission check over a parsed prompt: which
//! attempts it refuses, which it only warns about, and the `err` a `blocked`
//! handler reads for a refusal.

use std::path::Path;

use darkmatter::findings::Severity;
use darkmatter::lifecycle::prompt_completion::{RecoveryAvailability, RequiredPropertyCertainty, RequiredPropertyProblem};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::DarkmatterSchemas;
use darkmatter::user_events::producer_contracts::check_occurrence;
use serde_json::{Value, json};

use super::{AdmissionVerdict, PromptAdmission};
use crate::composition::lifecycle::context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::composition::{CompositionError, CompositionMode, InlineClosurePlan, LaunchSchema, LifecycleConfig, SchemaUse};

const PATH: &str = "/prompts/prompt.md";

struct Fixture {
    launch: LaunchSchema,
    values: Value,
    lifecycle: LifecycleConfig,
}

/// `document`'s retained launch schema, its frontmatter as the working
/// values, and its parsed lifecycle.
fn fixture(document: &str) -> Fixture {
    let markdown: Markdown = document.to_string().into();
    let effective = DarkmatterSchemas::new(crate::test_support::context())
        .effective_for(&markdown)
        .expect("the fixture schema resolves")
        .expect("the fixture declares a schema");
    let values = Value::Object(markdown.frontmatter().as_map().clone().into_iter().collect());
    let lifecycle = crate::composition::lifecycle::parse_lifecycle_config(&values, Path::new(PATH))
        .expect("the fixture lifecycle parses");
    Fixture { launch: LaunchSchema { effective, schema_use: SchemaUse::Prompt, report: None, placeholders: Default::default() }, values, lifecycle }
}

fn check<'a>(fixture: &'a Fixture, mode: CompositionMode, adjust: impl FnOnce(PromptAdmission<'a>) -> PromptAdmission<'a>) -> AdmissionVerdict {
    adjust(PromptAdmission::new(Path::new(PATH), mode, Some(&fixture.launch), &fixture.values, Some(&fixture.lifecycle))).check()
}

fn refused_property(verdict: &AdmissionVerdict) -> Option<String> {
    match verdict.refusal.as_ref()? {
        CompositionError::RequiredProperty { finding, .. } => Some(finding.property().to_owned()),
        other => panic!("unexpected refusal: {other:?}"),
    }
}

const REPRODUCTION_SCHEMA: &str = "---\n$schema:\n    revision: string(required)\n";

#[test]
fn required_property_admission_refuses_a_certainly_missing_direct_property() {
    let fixture = fixture(&format!("{REPRODUCTION_SCHEMA}---\nBody\n"));
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    assert_eq!(refused_property(&verdict).as_deref(), Some("revision"));
    assert!(verdict.warnings.is_empty(), "{:?}", verdict.warnings);
}

#[test]
fn required_property_admission_passes_the_reproduction_whose_start_writes_the_value() {
    // The spec's reproduction: `start` supplies `revision` before completion.
    let fixture = fixture(&format!("{REPRODUCTION_SCHEMA}start:\n    - set:\n          revision: \"ready\"\n---\nBody\n"));
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    assert!(verdict.refusal.is_none(), "{:?}", verdict.refusal);
    assert!(verdict.warnings.is_empty(), "{:?}", verdict.warnings);
}

#[test]
fn required_property_admission_refuses_when_the_run_masks_the_writing_start() {
    // A sequence body step does not fire the document's `start`.
    let fixture = fixture(&format!("{REPRODUCTION_SCHEMA}start:\n    - set:\n          revision: \"ready\"\n---\nBody\n"));
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| {
        admission.with_start(false).with_recovery(RecoveryAvailability::NONE)
    });
    assert_eq!(refused_property(&verdict).as_deref(), Some("revision"));
}

#[test]
fn required_property_admission_warns_when_a_conditional_writer_may_not_run() {
    let fixture = fixture(&format!(
        "{REPRODUCTION_SCHEMA}start:\n    - when: \"ctx.env.CI == 'yes'\"\n      set:\n          revision: \"ready\"\n---\nBody\n"
    ));
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    assert!(verdict.refusal.is_none(), "{:?}", verdict.refusal);
    let [warning] = &verdict.warnings[..] else { panic!("{:?}", verdict.warnings) };
    assert_eq!((warning.property(), warning.severity), ("revision", Severity::Warning));
    assert_eq!(warning.detail.certainty, RequiredPropertyCertainty::Possible);
}

#[test]
fn required_property_admission_leaves_a_remaining_retry_to_recover() {
    // `failure` persists nothing here, but a retry still rereads the
    // document, so refusing now would take that route away.
    let document = format!("{REPRODUCTION_SCHEMA}failure:\n    - retry: {{ max_attempts: 2 }}\n---\nBody\n");
    let fixture = fixture(&document);
    let available = check(&fixture, CompositionMode::ChainedDocument, |admission| admission);
    assert!(available.refusal.is_none(), "{:?}", available.refusal);
    assert_eq!(available.warnings.len(), 1, "{:?}", available.warnings);
    let spent = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    assert_eq!(refused_property(&spent).as_deref(), Some("revision"));
}

#[test]
fn required_property_admission_refuses_a_document_authored_null_placeholder() {
    let mut fixture = fixture("---\n$schema:\n    owner: string(required)\nowner: null\n---\nBody\n");
    fixture.launch.placeholders.insert("owner".into());
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    assert_eq!(refused_property(&verdict).as_deref(), Some("owner"));
}

#[test]
fn required_property_admission_accepts_a_supplied_or_defaulted_value() {
    for document in [
        format!("{REPRODUCTION_SCHEMA}revision: \"r1\"\n---\nBody\n"),
        "---\n$schema:\n    revision: string(required; default('r0'))\n---\nBody\n".to_owned(),
        "---\n$schema:\n    revision: string(required; eager)\n---\nBody\n".to_owned(),
    ] {
        let fixture = fixture(&document);
        let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
        assert!(verdict.refusal.is_none() && verdict.warnings.is_empty(), "{document}: {verdict:?}");
    }
}

#[test]
fn required_property_admission_never_refuses_inline_and_honors_an_exact_mention() {
    let document = "---\n$schema:\n    summary: string(required)\n    score: number(required)\n    hash: string(required)\nprompt: \"Review the page and set `summary` in its frontmatter.\"\n---\nBody\n";
    let fixture = fixture(document);
    let plan = InlineClosurePlan {
        document_path: PATH.into(),
        original_document_text: document.to_owned(),
        original_hash: Markdown::from(document).compute_hash(
            darkmatter::markdown::hash::MdHashKind::Simple,
            &crate::composition::closure::inline_hash_options(),
        ),
    };
    let verdict = check(&fixture, CompositionMode::InlineFrontmatterPrompt, |admission| {
        admission.with_inline_plan(Some(&plan)).with_recovery(RecoveryAvailability::NONE)
    });
    assert!(verdict.refusal.is_none(), "{:?}", verdict.refusal);
    // `summary` is mentioned, `hash` is a closure stamp; only `score` warns.
    let warned: Vec<_> = verdict.warnings.iter().map(|finding| (finding.property(), finding.severity)).collect();
    assert_eq!(warned, [("score", Severity::Warning)]);
    // Without the guard's captured prompt there is no mention.
    let unmentioned = check(&fixture, CompositionMode::InlineFrontmatterPrompt, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    let warned: Vec<_> = unmentioned.warnings.iter().map(|finding| finding.property().to_owned()).collect();
    assert_eq!(warned, ["summary", "score"]);
}

#[test]
fn required_property_admission_ignores_a_container_schema() {
    let mut fixture = fixture(&format!("{REPRODUCTION_SCHEMA}---\nBody\n"));
    fixture.launch.schema_use = SchemaUse::Container;
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    assert!(verdict.refusal.is_none() && verdict.warnings.is_empty(), "{verdict:?}");
}

#[test]
fn required_property_refusal_reaches_a_blocked_handler_as_its_registered_code() {
    let fixture = fixture(&format!("{REPRODUCTION_SCHEMA}---\nBody\n"));
    let verdict = check(&fixture, CompositionMode::ChainedDocument, |admission| admission.with_recovery(RecoveryAvailability::NONE));
    let error = verdict.refusal.expect("a refusal");
    let err = LifecycleErrorInfo::from_composition_error(&error).to_value();
    assert_eq!(err["code"], "output/required-property", "{err:#}");
    assert_eq!(err["detail"], json!({"property": "revision", "problem": "missing", "certainty": "certain"}));
    // The report the run prints carries the same occurrence, proven
    // against the registered producer contract and worded by its template.
    let record = failure_diagnostics(&error, &ReportContext::default()).remove(0);
    let occurrence = record.event.occurrence().cloned().expect("a classified occurrence");
    check_occurrence("darkmatter.required_property", &occurrence).expect("the detail matches the registered contract");
    let event = occurrence.finished();
    assert_eq!(event.title(), "Required Prompt Property");
    assert!(event.message().contains("revision"), "{}", event.message());
    let CompositionError::RequiredProperty { finding, .. } = &error else { unreachable!() };
    assert_eq!((finding.detail.problem, finding.severity), (RequiredPropertyProblem::Missing, Severity::Error));
}
