//! The passive completion analysis of an agent prompt
//! (`darkmatter::lifecycle::prompt_completion`): which required, non-`eager`
//! properties a prompt's completion check may refuse, judged from the
//! effective schema, the working values, and the parsed lifecycle alone, and
//! which registered host runs a document as a prompt.
//!
//! Each case is one document; every file is written into the test's own
//! temporary folder, and nothing the analysis reads is changed by it.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use biscuit_file::FileResolutionContext;
use darkmatter::findings::Severity;
use darkmatter::lifecycle::prompt_completion::{
    CompletionInputs, InvocationKnowledge, PromptMode, REQUIRED_PROPERTY_CODE, RecoveryAvailability,
    RequiredPropertyCertainty as Certainty, RequiredPropertyFinding, RequiredPropertyProblem as Problem, TargetFact,
    analyze_completion, analyze_completion_traced, mentions_property, registered_prompt_mode, validate_passive_prompt,
};
use darkmatter::lifecycle::registry::{CoreEvent, EventDescriptor, EventRegistry, OutcomePair, Position, Role, generic_view};
use darkmatter::lifecycle::{LifecycleConfig, LifecycleParseOptions, LifecycleSignal, UnknownVerbPolicy, parse_lifecycle_config_with};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::Availability;
use darkmatter::markdown::schemas::{DarkmatterSchemas, EffectiveSchema, frontmatter_as_json};
use serde_json::Value;
use simplified_schema::PositionMap;
use tempfile::TempDir;

use crate::host_fixtures::{Bundle, Fixture, MANIFEST_NAME};

// ── fixture ─────────────────────────────────────────────────────────────────

/// Claudine's event names: `start`, `blocked`, and the `success`/`failure`
/// outcome pair.
fn claudine_registry() -> EventRegistry {
    let mut registry = EventRegistry::new("claudine");
    registry.rename(CoreEvent::Composed, "start").expect("`start` is free");
    registry.rename(CoreEvent::Failed, "blocked").expect("`blocked` is free");
    for name in ["success", "failure"] {
        let view = generic_view(&format!("claudine.lifecycle.{name}"), Availability::Available);
        registry
            .register(EventDescriptor::new(name, Position::AfterComposition, Role::TerminalOutcome, view))
            .expect("the outcome events register");
    }
    registry.register_outcome_pair(OutcomePair::new("success", "failure")).expect("the pair registers");
    registry
}

/// One prompt document in its own folder: its effective schema, frontmatter
/// as JSON, and parsed lifecycle.
struct Prompt {
    _dir: TempDir,
    path: std::path::PathBuf,
    schema: EffectiveSchema,
    values: Value,
    lifecycle: LifecycleConfig,
}

impl Prompt {
    fn new(frontmatter: &str) -> Self {
        Self::with_files(frontmatter, &[])
    }

    /// The prompt beside the schema `files`, each `(name, text)`.
    fn with_files(frontmatter: &str, files: &[(&str, &str)]) -> Self {
        let dir = TempDir::new().expect("temp dir");
        for (name, text) in files {
            std::fs::write(dir.path().join(name), text).expect("write a schema file");
        }
        let path = dir.path().join("doc.md");
        std::fs::write(&path, format!("---\n{frontmatter}---\nBody.\n")).expect("write the prompt");
        let markdown = Markdown::try_from(path.as_path()).expect("the prompt loads");
        let schemas = DarkmatterSchemas::new(FileResolutionContext::from_snapshot(dir.path(), None, HashMap::new()));
        let schema = schemas.effective_for(&markdown).expect("the schema assembles").expect("a schema applies");
        let values = frontmatter_as_json(&markdown);
        let registry = claudine_registry();
        let options = LifecycleParseOptions {
            is_known_effect: &|_| false,
            authored: None,
            authored_values: None,
            unknown_verbs: UnknownVerbPolicy::Reject,
            registry: &registry,
        };
        let lifecycle = parse_lifecycle_config_with(&values, &path, &options).expect("the lifecycle parses");
        Self { _dir: dir, path, schema, values, lifecycle }
    }

    fn inputs(&self, mode: PromptMode, knowledge: InvocationKnowledge) -> CompletionInputs<'_> {
        CompletionInputs::new(&self.schema, &self.values, &self.lifecycle, mode, knowledge)
    }

    /// A direct `compose` attempt with this document's own values.
    fn run(&self) -> CompletionInputs<'_> {
        self.inputs(PromptMode::Compose, InvocationKnowledge::Run)
    }
}

/// A finding as `(property, problem, certainty, severity)`.
type Row = (String, Problem, Certainty, Severity);

fn rows(findings: &[RequiredPropertyFinding]) -> Vec<Row> {
    findings
        .iter()
        .map(|finding| (finding.property().to_string(), finding.detail.problem, finding.detail.certainty, finding.severity))
        .collect()
}

fn row(property: &str, problem: Problem, certainty: Certainty, severity: Severity) -> Row {
    (property.to_string(), problem, certainty, severity)
}

fn refused(property: &str) -> Vec<Row> {
    vec![row(property, Problem::Missing, Certainty::Certain, Severity::Error)]
}

fn possibly_missing(property: &str) -> Vec<Row> {
    vec![row(property, Problem::Missing, Certainty::Possible, Severity::Warning)]
}

const TICKET: &str = "$schema:\n  ticket: string(required)\n";

/// `rows` of a direct `compose` attempt over `TICKET` plus `rest`.
fn compose_rows(rest: &str) -> Vec<Row> {
    let prompt = Prompt::new(&format!("{TICKET}{rest}"));
    rows(&analyze_completion(prompt.run()))
}

// ── values and literal writers ──────────────────────────────────────────────

#[test]
fn prompt_completion_value_flow_table() {
    // (case, frontmatter after the schema, expected findings)
    let cases: Vec<(&str, &str, Vec<Row>)> = vec![
        ("guaranteed initial value", "ticket: T-1\n", vec![]),
        ("absent with no writer", "", refused("ticket")),
        ("literal writer in start", "start:\n  - set: { ticket: T-1 }\n", vec![]),
        (
            "both arms write a valid value",
            "start:\n  - when: urgent\n    then: [{ set: { ticket: T-1 } }]\n    else: [{ set: { ticket: T-2 } }]\n",
            vec![],
        ),
        (
            "a conditional writer",
            "start:\n  - when: urgent\n    then: [{ set: { ticket: T-1 } }]\n",
            possibly_missing("ticket"),
        ),
        ("a literal guard is folded", "start:\n  - when: 'false'\n    then: [{ set: { ticket: T-1 } }]\n", refused("ticket")),
        (
            "a late invalid replacement",
            "ticket: T-1\nstart:\n  - set: { ticket: 3 }\n",
            vec![row("ticket", Problem::Invalid, Certainty::Certain, Severity::Warning)],
        ),
        (
            "an expression writer",
            "start:\n  - set: { ticket: \"{{ ctx.today }}\" }\n",
            vec![row("ticket", Problem::Invalid, Certainty::Possible, Severity::Warning)],
        ),
        ("a literal guard stops before the writer", "start:\n  - when: 'true'\n    then: [stop]\n  - set: { ticket: T-1 }\n", refused("ticket")),
        (
            "a guarded stop before the writer",
            "start:\n  - when: urgent\n    then: [stop]\n  - set: { ticket: T-1 }\n",
            possibly_missing("ticket"),
        ),
        ("a supplied invalid value is the launch verdict's", "ticket: 3\n", vec![]),
        ("a default fills it", "", vec![]),
    ];
    for (case, rest, expected) in cases {
        let actual = if case == "a default fills it" {
            let prompt = Prompt::new("$schema:\n  ticket: string(required; default(T-0))\n");
            rows(&analyze_completion(prompt.run()))
        } else {
            compose_rows(rest)
        };
        assert_eq!(actual, expected, "{case}");
    }
}

#[test]
fn prompt_completion_nested_set_overlaps_its_top_level_property() {
    let schema = "$schema:\n  meta: \"{ owner: string(required) }(required)\"\n";
    let valid = Prompt::new(&format!("{schema}start:\n  - set: {{ meta.owner: ada }}\n"));
    let invalid = Prompt::new(&format!("{schema}meta: {{ owner: ada }}\nstart:\n  - set: {{ meta.owner: 3 }}\n"));
    let unrelated = Prompt::new(&format!("{schema}start:\n  - set: {{ other.owner: ada }}\n"));

    assert_eq!(rows(&analyze_completion(valid.run())), vec![], "the write creates a valid `meta`");
    assert_eq!(
        rows(&analyze_completion(invalid.run())),
        vec![row("meta", Problem::Invalid, Certainty::Certain, Severity::Warning)],
        "a nested write invalidates its top-level property"
    );
    assert_eq!(rows(&analyze_completion(unrelated.run())), refused("meta"), "another property's path writes nothing here");
}

// ── frontmatter mutations ───────────────────────────────────────────────────

#[test]
fn prompt_completion_mirrored_frontmatter_operations() {
    // (case, schema body, values and start, expected with the target proved
    // to be this document)
    let cases: Vec<(&str, &str, &str, Vec<Row>)> = vec![
        ("set_frontmatter", "  ticket: string(required)\n", "start:\n  - set_frontmatter: [doc.md, ticket, T-1]\n", vec![]),
        (
            "merge_frontmatter",
            "  ticket: string(required)\n",
            "start:\n  - merge_frontmatter: [doc.md, \"{{ { ticket: 'T-1' } }}\"]\n",
            vec![],
        ),
        ("delete_frontmatter", "  ticket: string(required)\n", "ticket: T-1\nstart:\n  - delete_frontmatter: [doc.md, ticket]\n", refused("ticket")),
        ("increment_frontmatter", "  count: number(required)\n", "start:\n  - increment_frontmatter: [doc.md, count]\n", vec![]),
        ("decrement_frontmatter", "  count: number(required)\n", "start:\n  - decrement_frontmatter: [doc.md, count]\n", vec![]),
        ("append_frontmatter", "  tags: \"string[](required)\"\n", "start:\n  - append_frontmatter: [doc.md, tags, alpha]\n", vec![]),
        ("prepend_frontmatter", "  tags: \"string[](required)\"\n", "start:\n  - prepend_frontmatter: [doc.md, tags, alpha]\n", vec![]),
        (
            "append to a value of the wrong type",
            "  tags: \"string[](required)\"\n",
            "start:\n  - set: { tags: 3 }\n  - append_frontmatter: [doc.md, tags, alpha]\n",
            vec![row("tags", Problem::Invalid, Certainty::Certain, Severity::Warning)],
        ),
    ];
    for (case, schema, rest, expected) in cases {
        let prompt = Prompt::new(&format!("$schema:\n{schema}{rest}"));
        let inputs = prompt.run().with_target("doc.md", TargetFact::ActiveDocument);
        assert_eq!(rows(&analyze_completion(inputs)), expected, "{case}");
    }
}

#[test]
fn prompt_completion_unproved_targets_and_keys_are_possible_writes() {
    let unrelated = Prompt::new(&format!("{TICKET}start:\n  - set_frontmatter: [other.md, ticket, T-1]\n"));
    let unresolved_target = Prompt::new(&format!("{TICKET}start:\n  - set_frontmatter: [\"{{{{ target }}}}\", ticket, T-1]\n"));
    let unresolved_key = Prompt::new(&format!("{TICKET}start:\n  - set_frontmatter: [doc.md, \"{{{{ name }}}}\", T-1]\n"));
    let delete_unproved = Prompt::new(&format!("{TICKET}ticket: T-1\nstart:\n  - delete_frontmatter: [doc.md, ticket]\n"));

    assert_eq!(
        rows(&analyze_completion(unrelated.run().with_target("other.md", TargetFact::OtherFile))),
        refused("ticket"),
        "a write to a file proved distinct supplies nothing"
    );
    assert_eq!(rows(&analyze_completion(unresolved_target.run())), possibly_missing("ticket"), "an unresolved target");
    assert_eq!(
        rows(&analyze_completion(unresolved_key.run().with_target("doc.md", TargetFact::ActiveDocument))),
        possibly_missing("ticket"),
        "an unresolved key"
    );
    assert_eq!(rows(&analyze_completion(delete_unproved.run())), possibly_missing("ticket"), "a possible delete");
}

// ── control flow and recovery ───────────────────────────────────────────────

#[test]
fn prompt_completion_handoffs_and_recovery_keep_a_refusal_possible() {
    let cases: Vec<(&str, &str, RecoveryAvailability, Vec<Row>)> = vec![
        (
            "a guarded proxy in start",
            "start:\n  - when: urgent\n    then: [{ proxy: ./other.md }]\n",
            RecoveryAvailability::ALL,
            possibly_missing("ticket"),
        ),
        ("a skip in initialize does not apply to a run", "initialize:\n  - skip: null\n", RecoveryAvailability::ALL, refused("ticket")),
        ("a failure retry rereads the document", "failure:\n  - retry: null\n", RecoveryAvailability::ALL, possibly_missing("ticket")),
        ("a spent retry repairs nothing", "failure:\n  - retry: null\n", RecoveryAvailability::NONE, refused("ticket")),
        ("a finalize proxy can replace it", "finalize:\n  - proxy: ./other.md\n", RecoveryAvailability::ALL, possibly_missing("ticket")),
        ("a statically skipped retry", "failure:\n  - when: 'false'\n    then: [{ retry: null }]\n", RecoveryAvailability::ALL, refused("ticket")),
        (
            "prep's private writes never return",
            "start:\n  - prep: { target: ./setup.md, with: { ticket: T-1 } }\n",
            RecoveryAvailability::ALL,
            refused("ticket"),
        ),
        ("a write in success arrives too late", "success:\n  - set: { ticket: T-1 }\n", RecoveryAvailability::ALL, refused("ticket")),
    ];
    for (case, rest, recovery, expected) in cases {
        let prompt = Prompt::new(&format!("{TICKET}{rest}"));
        assert_eq!(rows(&analyze_completion(prompt.run().with_recovery(recovery))), expected, "{case}");
    }
}

#[test]
fn prompt_completion_every_path_leaving_before_the_check_reports_nothing() {
    let prompt = Prompt::new(&format!("{TICKET}start:\n  - proxy: ./other.md\n"));
    assert_eq!(rows(&analyze_completion(prompt.run())), vec![]);
}

#[test]
fn prompt_completion_initialize_is_folded_only_for_a_passive_reader() {
    let prompt = Prompt::new(&format!("{TICKET}initialize:\n  - set: {{ ticket: T-1 }}\n"));
    let passive = analyze_completion(prompt.inputs(PromptMode::Compose, InvocationKnowledge::PassiveDocument));
    let run = analyze_completion(prompt.run());

    assert_eq!(rows(&passive), vec![], "the passive reader runs the initializer's write");
    assert_eq!(rows(&run), refused("ticket"), "a run's values are already past initialize");
}

#[test]
fn prompt_completion_masked_start_supplies_nothing() {
    let prompt = Prompt::new(&format!("{TICKET}start:\n  - set: {{ ticket: T-1 }}\n"));
    assert_eq!(rows(&analyze_completion(prompt.run().with_start(false))), refused("ticket"));
}

#[test]
fn prompt_completion_tolerated_failure_keeps_the_old_value() {
    let prompt = Prompt::new(&format!("{TICKET}start:\n  - set_frontmatter: [doc.md, ticket, T-1]\n    no_error: true\n"));
    let inputs = prompt.run().with_target("doc.md", TargetFact::ActiveDocument);
    assert_eq!(rows(&analyze_completion(inputs)), possibly_missing("ticket"));
}

// ── inputs the caller knows ─────────────────────────────────────────────────

#[test]
fn prompt_completion_pending_placeholder_and_passive_inputs() {
    let pending = Prompt::new(&format!("{TICKET}ticket: \"{{{{ spec }}}}\"\n"));
    let placeholder = Prompt::new(&format!("{TICKET}ticket: null\n"));
    let absent = Prompt::new(TICKET);

    assert_eq!(
        rows(&analyze_completion(pending.run().with_pending(["ticket".to_string()]))),
        vec![row("ticket", Problem::Missing, Certainty::Possible, Severity::Warning)],
        "a pending expression may resolve to nothing"
    );
    assert_eq!(
        rows(&analyze_completion(placeholder.run().with_placeholders(["ticket".to_string()]))),
        refused("ticket"),
        "a placeholder counts as absent"
    );
    assert_eq!(
        rows(&analyze_completion(absent.inputs(PromptMode::Compose, InvocationKnowledge::PassiveDocument))),
        possibly_missing("ticket"),
        "a passive reader cannot rule out a caller's value"
    );
}

#[test]
fn prompt_completion_authored_template_with_text_is_present_at_launch() {
    // The original failure: a coordinator's `research_dir:
    // "{{ctx.repo_root}}/…"` read before rendering was reported as possibly
    // missing, though it always renders a string the launch verdict judges.
    let interpolated = Prompt::new(&format!("{TICKET}ticket: \"{{{{ctx.repo_root}}}}/T-1\"\n"));
    let shell = Prompt::new(&format!("{TICKET}ticket: \"$(echo T-1)\"\n"));
    let whole = Prompt::new(&format!("{TICKET}ticket: \"{{{{ spec }}}}\"\n"));
    let deleted = Prompt::new(&format!("{TICKET}ticket: \"T-{{{{ spec }}}}\"\nstart:\n  - delete_frontmatter: [doc.md, ticket]\n"));
    let pending_literal = Prompt::new(&format!("{TICKET}ticket: T-1\n"));

    for (case, prompt) in [("template with text", &interpolated), ("whole-value shell", &shell)] {
        for knowledge in [InvocationKnowledge::Run, InvocationKnowledge::PassiveDocument] {
            let inputs = prompt.inputs(PromptMode::Compose, knowledge).with_pending(darkmatter::lifecycle::prompt_completion::pending_keys(&prompt.values));
            assert_eq!(rows(&analyze_completion(inputs)), vec![], "{case}, {knowledge:?}: the rendered value is present at launch");
        }
    }
    assert_eq!(
        rows(&analyze_completion(whole.run().with_pending(["ticket".to_string()]))),
        possibly_missing("ticket"),
        "a whole-value expression can still render null"
    );
    assert_eq!(
        rows(&analyze_completion(deleted.run().with_pending(["ticket".to_string()]).with_target("doc.md", TargetFact::ActiveDocument))),
        refused("ticket"),
        "a later delete still reaches the check"
    );
    assert_eq!(
        rows(&analyze_completion(pending_literal.run().with_pending(["ticket".to_string()]))),
        possibly_missing("ticket"),
        "a literal pending for another reason (an earlier writer) stays unknown"
    );
}

#[test]
fn prompt_completion_generated_and_produced_properties_are_exempt() {
    let generated = Prompt::new("$schema:\n  stamp: string(generated; required)\n");
    let stamped = Prompt::new("$schema:\n  hash: string(required)\nprompt: Review the page.\n");

    assert_eq!(rows(&analyze_completion(generated.run())), vec![], "a generated property has an unknown producer");
    assert_eq!(
        rows(&analyze_completion(
            stamped.inputs(PromptMode::Inline, InvocationKnowledge::Run).with_producers(["hash".to_string()])
        )),
        vec![],
        "a known producer supplies it"
    );
    assert_eq!(
        rows(&analyze_completion(stamped.inputs(PromptMode::Inline, InvocationKnowledge::Run))),
        possibly_missing("hash")
            .into_iter()
            .map(|(property, problem, _, severity)| (property, problem, Certainty::Certain, severity))
            .collect::<Vec<_>>(),
        "without its producer it is reported, as a warning inline"
    );
}

#[test]
fn prompt_completion_eager_and_optional_properties_are_not_analyzed() {
    let prompt = Prompt::new("$schema:\n  spec: string(required; eager)\n  note: string\n");
    assert_eq!(rows(&analyze_completion(prompt.run())), vec![]);
}

// ── inline prompts ──────────────────────────────────────────────────────────

#[test]
fn prompt_completion_inline_mention_suppresses_only_its_own_warning() {
    let prompt = Prompt::new(
        "$schema:\n  summary: string(required)\n  score: number(required)\n  id: string(required)\nprompt: \"Review the page and set `summary` with a release-id; provide notes.\"\n",
    );
    let authored = prompt.values["prompt"].as_str();
    let inline = analyze_completion(prompt.inputs(PromptMode::Inline, InvocationKnowledge::Run).with_prompt_text(authored));
    let no_text = analyze_completion(prompt.inputs(PromptMode::Inline, InvocationKnowledge::Run));

    let warn = |name: &str| row(name, Problem::Missing, Certainty::Certain, Severity::Warning);
    assert_eq!(rows(&inline), vec![warn("score"), warn("id")], "an inline finding is never an error");
    assert_eq!(rows(&no_text), vec![warn("summary"), warn("score"), warn("id")], "missing prompt text mentions nothing");
}

#[test]
fn prompt_completion_mention_is_an_exact_token() {
    let cases = [
        ("set `summary` now", "summary", true),
        ("set the release-id", "id", false),
        ("provide notes", "id", false),
        ("set release-id", "release-id", true),
        ("set group_id", "id", false),
        ("Summary please", "summary", false),
        ("id.", "id", true),
    ];
    for (text, name, expected) in cases {
        assert_eq!(mentions_property(text, name), expected, "{text:?} mentions {name:?}");
    }
}

// ── root unions ─────────────────────────────────────────────────────────────

const UNION: &str = "$schema:\n  - kind: literal(a)\n    ticket: string(required)\n  - kind: literal(b)\n    note: string\n";

#[test]
fn prompt_completion_union_findings_need_every_viable_arm() {
    let selected = Prompt::new(&format!("{UNION}kind: a\n"));
    let unknown = Prompt::new(&format!("{UNION}kind: \"{{{{ mode }}}}\"\n"));
    let both_demand = Prompt::new(
        "$schema:\n  - kind: literal(a)\n    ticket: string(required)\n  - kind: literal(b)\n    ticket: number(required)\nkind: \"{{ mode }}\"\n",
    );
    let disagree = Prompt::new(
        "$schema:\n  - kind: literal(a)\n    ticket: string(required)\n  - kind: literal(b)\n    ticket: number(required)\nkind: \"{{ mode }}\"\nstart:\n  - set: { ticket: T-1 }\n",
    );

    assert_eq!(rows(&analyze_completion(selected.run())), refused("ticket"), "the discriminant selects arm a");
    assert_eq!(
        rows(&analyze_completion(unknown.run().with_pending(["kind".to_string()]))),
        vec![],
        "a pending discriminant keeps arm b, which does not demand it"
    );
    assert_eq!(
        rows(&analyze_completion(both_demand.run().with_pending(["kind".to_string()]))),
        refused("ticket"),
        "both viable arms demand it"
    );
    assert_eq!(rows(&analyze_completion(disagree.run().with_pending(["kind".to_string()]))), vec![], "arm a accepts the write");
}

#[test]
fn prompt_completion_a_reachable_discriminant_write_keeps_every_arm() {
    // (case, values and lifecycle after the union schema)
    let writers: Vec<(&str, &str)> = vec![
        ("set", "kind: a\nstart:\n  - set: { kind: b }\n"),
        ("set_frontmatter on the active document", "kind: a\nstart:\n  - set_frontmatter: [doc.md, kind, b]\n"),
        ("merge_frontmatter of a literal", "kind: a\nstart:\n  - merge_frontmatter: [doc.md, \"{{ { kind: 'b' } }}\"]\n"),
        ("a write to an unknown key", "kind: a\nstart:\n  - set_frontmatter: [doc.md, \"{{ name }}\", b]\n"),
        ("a guarded writer", "kind: a\nstart:\n  - when: urgent\n    then: [{ set: { kind: b } }]\n"),
    ];
    for (case, rest) in writers {
        let prompt = Prompt::new(&format!("{UNION}{rest}"));
        let findings = analyze_completion(prompt.run().with_target("doc.md", TargetFact::ActiveDocument));
        assert!(
            findings.iter().all(|finding| finding.detail.certainty == Certainty::Possible),
            "{case}: arm b stays viable, so nothing is certain: {:?}",
            rows(&findings)
        );
        assert_eq!(rows(&findings), vec![], "{case}: arm b does not demand `ticket`");
    }

    let unrelated = Prompt::new(&format!("{UNION}kind: a\nstart:\n  - set: {{ note: hi }}\n"));
    assert_eq!(rows(&analyze_completion(unrelated.run())), refused("ticket"), "a write to another key keeps arm a alone");
    let other_file = Prompt::new(&format!("{UNION}kind: a\nstart:\n  - set_frontmatter: [other.md, kind, b]\n"));
    assert_eq!(
        rows(&analyze_completion(other_file.run().with_target("other.md", TargetFact::OtherFile))),
        refused("ticket"),
        "a write to a file proved distinct selects nothing here"
    );
    let masked = Prompt::new(&format!("{UNION}kind: a\nstart:\n  - set: {{ kind: b }}\n"));
    assert_eq!(rows(&analyze_completion(masked.run().with_start(false))), refused("ticket"), "a masked `start` writes nothing");
    let passive = Prompt::new(&format!("{UNION}kind: a\ninitialize:\n  - set: {{ kind: b }}\n"));
    assert_eq!(
        rows(&analyze_completion(passive.inputs(PromptMode::Compose, InvocationKnowledge::PassiveDocument))),
        vec![],
        "a passive reader follows `initialize` too"
    );
}

const NULLABLE_UNION: &str = "$schema:\n  - kind: literal(a)\n    owner: string(required)\n  - kind: literal(b)\n    owner: unknown(required)\n";

/// `rows` of a direct `compose` attempt whose placeholders are the ones the
/// launch view finds in the document's own frontmatter.
fn placeholder_rows(frontmatter: &str) -> Vec<Row> {
    let prompt = Prompt::new(frontmatter);
    let authored: BTreeSet<String> = prompt.values.as_object().expect("frontmatter").keys().cloned().collect();
    let placeholders = prompt.schema.prompt_launch_instance(&prompt.values, &authored).placeholders;
    assert!(placeholders.contains("owner"), "launch treats `owner: null` as a placeholder");
    rows(&analyze_completion(prompt.run().with_placeholders(placeholders)))
}

#[test]
fn prompt_completion_a_placeholder_is_valid_in_a_viable_arm_that_accepts_its_null() {
    assert_eq!(
        placeholder_rows(&format!("{NULLABLE_UNION}kind: a\nowner: null\nstart:\n  - set: {{ kind: b }}\n")),
        vec![],
        "the write keeps arm b, which accepts the null still in the frontmatter"
    );
    assert_eq!(
        placeholder_rows(&format!("{NULLABLE_UNION}kind: a\nowner: null\n")),
        refused("owner"),
        "without the write arm a alone demands a value"
    );
    assert_eq!(
        placeholder_rows("$schema:\n  owner: string(required)\nowner: null\n"),
        refused("owner"),
        "an object schema's placeholder stays absent"
    );
}

// ── bounded analysis and inertness ──────────────────────────────────────────

#[test]
fn prompt_completion_nested_branches_visit_each_node_once() {
    // Conditionals nest at most five deep; four such nests in a row have
    // 6^4 paths through them.
    let (depth, nests) = (5, 4);
    let mut nest = String::from("[{ set: { ticket: T-0 } }]");
    for level in 0..depth {
        nest = format!("[{{ when: flag{level}, then: {nest}, else: [{{ set: {{ ticket: T-{level} }} }}] }}]");
    }
    let nest = nest.trim_start_matches('[').trim_end_matches(']').to_string();
    let stack = vec![nest; nests].join(", ");
    let prompt = Prompt::new(&format!("{TICKET}start: [{stack}]\n"));
    let trace = analyze_completion_traced(prompt.run().with_recovery(RecoveryAvailability::NONE));

    // Each level is one conditional and one `else` action; the innermost
    // `then` adds one more.
    assert_eq!(trace.visited, nests * (2 * depth + 1), "one visit per node, never one per path");
    assert_eq!(rows(&trace.findings), vec![], "every path writes a valid value");
}

#[test]
fn prompt_completion_analysis_is_inert() {
    let prompt = Prompt::new(&format!("{TICKET}start:\n  - set_frontmatter: [doc.md, ticket, T-1]\n  - delete_frontmatter: [doc.md, ticket]\n"));
    let before_values = prompt.values.clone();
    let before_disk = std::fs::read_to_string(&prompt.path).expect("read the prompt");
    let entries = |dir: &Path| std::fs::read_dir(dir).expect("list").count();
    let before_entries = entries(prompt.path.parent().expect("a folder"));

    let findings = analyze_completion(prompt.run().with_target("doc.md", TargetFact::ActiveDocument));

    assert_eq!(rows(&findings), refused("ticket"));
    assert_eq!(prompt.values, before_values, "the working values are untouched");
    assert_eq!(std::fs::read_to_string(&prompt.path).expect("read the prompt"), before_disk, "nothing is written");
    assert_eq!(entries(prompt.path.parent().expect("a folder")), before_entries, "no file is created");
}

#[test]
fn prompt_completion_stacks_parse_into_their_slots() {
    let prompt = Prompt::new(&format!("{TICKET}start: [stop]\nfailure: [stop]\nfinalize: [stop]\n"));
    for signal in [LifecycleSignal::Start, LifecycleSignal::Failure, LifecycleSignal::Finalize] {
        assert_eq!(prompt.lifecycle.stack(signal).len(), 1, "{signal:?}");
    }
}

// ── the registered finding and the passive validator ────────────────────────

#[test]
fn prompt_completion_finding_converts_to_the_registered_diagnostic() {
    let prompt = Prompt::new(TICKET);
    let findings = analyze_completion(prompt.run());
    let diagnostic = findings[0].diagnostic(None);

    assert_eq!(diagnostic.code, REQUIRED_PROPERTY_CODE);
    assert_eq!(diagnostic.severity, Severity::Error);
    let detail = diagnostic.event.occurrence().expect("a classified event").facts().detail().clone();
    assert_eq!(detail, serde_json::json!({ "property": "ticket", "problem": "missing", "certainty": "certain" }));
    assert_eq!(
        findings[0].origin.as_ref().map(|origin| origin.kind),
        Some(simplified_schema::SchemaOriginKind::Document),
        "the declaration is attributed to its layer"
    );
}

/// Each authored shape a finding's declaration takes: the supporting
/// alternative, its frontmatter site, and the referenced file's declaration.
#[test]
fn prompt_completion_a_finding_carries_its_supporting_alternative_and_site() {
    const ARM_A: &str = "mode: literal(a)\nnote: string\n";
    const ARM_B: &str = "mode: literal(b)\nticket: string(required)\n";
    let union_file = "$schema:\n  - mode: literal(a)\n    note: string\n  - mode: literal(b)\n    ticket: string(required)\n";
    // (case, frontmatter, files, alternative, pointer, referenced (file, arm))
    type Case = (&'static str, String, Vec<(&'static str, String)>, Option<usize>, &'static str, Option<(&'static str, Option<usize>)>);
    let cases: [Case; 4] = [
        ("object", TICKET.to_string(), vec![], None, "/$schema/ticket", None),
        (
            "root union",
            "$schema:\n  - mode: literal(a)\n    note: string\n  - mode: literal(b)\n    ticket: string(required)\nmode: b\n".to_string(),
            vec![],
            Some(1),
            "/$schema/1/ticket",
            None,
        ),
        (
            "a union of references",
            "$schema: [./a.yaml, ./b.yaml]\nmode: b\n".to_string(),
            vec![("a.yaml", format!("$schema:\n{}", indent(ARM_A))), ("b.yaml", format!("$schema:\n{}", indent(ARM_B)))],
            Some(1),
            "/$schema/1",
            Some(("b.yaml", None)),
        ),
        (
            "a referenced root union",
            "$schema: ./union.yaml\nmode: b\n".to_string(),
            vec![("union.yaml", union_file.to_string())],
            Some(1),
            "/$schema",
            Some(("union.yaml", Some(1))),
        ),
    ];
    for (case, frontmatter, files, alternative, pointer, referenced) in cases {
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        let prompt = Prompt::with_files(&frontmatter, &files);
        let findings = analyze_completion(prompt.run());
        assert_eq!(rows(&findings), refused("ticket"), "{case}");
        let finding = &findings[0];
        assert_eq!(finding.alternative, alternative, "{case}: the supporting alternative");
        let site = finding.declaration.as_ref().unwrap_or_else(|| panic!("{case}: a declaration site"));
        assert_eq!(site.pointer(), pointer, "{case}: the frontmatter site");
        let found = site.referenced.as_ref().map(|declared| {
            (declared.file.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string(), declared.arm)
        });
        assert_eq!(found, referenced.map(|(file, arm)| (file.to_string(), arm)), "{case}: the referenced declaration");
        if let Some(declared) = &site.referenced {
            let text = std::fs::read_to_string(&declared.file).expect("the schema file reads");
            let span = declared.locate(&text).unwrap_or_else(|| panic!("{case}: the file declares it"));
            assert_eq!(&text[span], "ticket", "{case}: the declaration's key");
        }
    }
}

fn indent(text: &str) -> String {
    text.lines().map(|line| format!("  {line}\n")).collect()
}

#[test]
fn prompt_completion_passive_validator_reports_launch_and_completion_apart() {
    let prompt = Prompt::new(
        "$schema:\n  spec: string(required; eager)\n  ticket: string(required)\n  score: number\nscore: \"{{ total }}\"\n",
    );
    let authored: BTreeSet<String> = ["score".to_string()].into();
    let report = validate_passive_prompt(
        &prompt.schema,
        &prompt.values,
        &authored,
        &PositionMap::new(),
        &prompt.lifecycle,
        PromptMode::Compose,
    )
    .expect("the launch projection assembles");

    assert_eq!(report.caller_inputs, vec!["spec".to_string()], "a missing eager input is the caller's to supply");
    assert!(
        report.launch.report.problems.iter().all(|problem| problem.property.as_deref() != Some("ticket")),
        "a deferred absence is never a launch problem: {:#?}",
        report.launch.report.problems
    );
    assert!(
        report.launch.report.problems.iter().all(|problem| problem.instance_path.segments() != ["score"]),
        "a pending value is set aside"
    );
    assert_eq!(rows(&report.findings), possibly_missing("ticket"), "the completion concern is a warning");
}

// ── host selection ──────────────────────────────────────────────────────────

const COMPOSE_TRIGGER: &str = "kind: schema-trigger\nmatch:\n    start: \"unknown[](required)\"\n";
const INLINE_TRIGGER: &str = "kind: schema-trigger\nmatch:\n    prompt: string(required)\n";
const SEQUENCE_TRIGGER: &str = "kind: schema-trigger\nmatch:\n    sequence: \"unknown[](required)\"\n";

/// A host named `host` whose prompt and container triggers sit at Claudine's
/// bundle paths.
fn prompt_host(host: &str) -> Bundle {
    Bundle::acme_named(host)
        .with_file("schemas/composition.yaml", COMPOSE_TRIGGER)
        .with_file("schemas/inline-composition.yaml", INLINE_TRIGGER)
        .with_file("schemas/sequence-document.yaml", SEQUENCE_TRIGGER)
}

fn mode_of(fixture: &Fixture, references: &[&str], frontmatter: &str) -> Option<PromptMode> {
    let hosts = fixture.hosts(references);
    let (markdown, context) = fixture.document(&fixture.context(), "work/doc.md", &format!("---\n{frontmatter}---\nBody.\n"));
    let selected = hosts.identify(&frontmatter_as_json(&markdown), Some(&fixture.path("work/doc.md")), &context);
    registered_prompt_mode(&selected)
}

#[test]
fn prompt_completion_selection_reads_the_matched_prompt_trigger() {
    let fixture = Fixture::new();
    fixture.install_bundle("host", &prompt_host("claudine"));
    let host = format!("../host/{MANIFEST_NAME}");

    let cases = [
        ("compose", "start: [stop]\n", Some(PromptMode::Compose)),
        ("inline", "prompt: Review it.\n", Some(PromptMode::Inline)),
        ("inline over compose", "prompt: Review it.\nstart: [stop]\n", Some(PromptMode::Inline)),
        ("sequence container", "sequence: [a.md]\nstart: [stop]\n", None),
        ("ordinary Markdown", "title: Notes\n", None),
    ];
    for (case, frontmatter, expected) in cases {
        assert_eq!(mode_of(&fixture, &[&host], frontmatter), expected, "{case}");
    }
}

#[test]
fn prompt_completion_selection_ignores_other_and_ambiguous_hosts() {
    let fixture = Fixture::new();
    fixture.install_bundle("host", &prompt_host("acme"));
    let other = format!("../host/{MANIFEST_NAME}");
    assert_eq!(mode_of(&fixture, &[&other], "start: [stop]\n"), None, "another host at the same bundle paths");

    fixture.install_bundle("claudine", &prompt_host("claudine"));
    let claudine = format!("../claudine/{MANIFEST_NAME}");
    assert_eq!(mode_of(&fixture, &[&claudine], "start: [stop]\n"), Some(PromptMode::Compose), "the control");
    assert_eq!(mode_of(&fixture, &[&claudine, &other], "start: [stop]\n"), None, "two hosts identify it");
}
