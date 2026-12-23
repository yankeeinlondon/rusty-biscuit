//! Per-task provider selection over real preflight graphs, and how the review
//! screen's rows map back onto it.
//!
//! Each fixture is a sequence written to a temp directory, walked by the
//! library's preflight, collected into sites, and selected against a fake
//! installed-provider snapshot; nothing launches.

use std::cell::Cell;
use std::fs;
use std::io;
use std::path::Path;

use biscuit_tui::prelude::{ABORTED_KIND, CANCELLED_KIND};
use claudine::composition::{
    AgentResolutionState, CompositionError, EffectiveSelectionHints, InstalledProviderSnapshot,
    ModelResolutionReason, ProviderResolutionReason, ResolvedExecutionTarget, SequenceTaskProviderProblem,
};
use claudine::composition::sequence::preflight::TaskIdentity;
use claudine::invocation_context::DocumentEnvironment;
use claudine::model_catalog::ModelCatalogService;
use claudine::provider::Provider;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::super::providers::{self, SelectionInputs, TaskSelections, TaskTarget};
use super::*;

fn write(dir: &Path, name: &str, text: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, text).unwrap();
}

fn snapshot(installed: &[Provider]) -> InstalledProviderSnapshot {
    InstalledProviderSnapshot {
        runnable: installed.to_vec(),
        excluded: Default::default(),
        all_installed: installed.to_vec(),
        binary_paths: Default::default(),
    }
}

/// Select every site of the sequence `steps` (with `extra` frontmatter)
/// against `installed`, optionally under `--<provider>`.
#[allow(clippy::result_large_err)]
fn select_in(
    dir: &Path,
    steps: Value,
    extra: &str,
    installed: &[Provider],
    fallback: Option<Provider>,
) -> Result<TaskSelections, CompositionError> {
    select_with_model(dir, steps, extra, installed, fallback, None, &DocumentEnvironment::default())
}

/// [`select_in`] under `--model` `cli_model` and the captured `environment`.
#[allow(clippy::result_large_err)]
fn select_with_model(
    dir: &Path,
    steps: Value,
    extra: &str,
    installed: &[Provider],
    fallback: Option<Provider>,
    cli_model: Option<&str>,
    environment: &DocumentEnvironment,
) -> Result<TaskSelections, CompositionError> {
    let fallback = fallback.map_or_else(String::new, |provider| format!("default-values: {{agent: {}}}\n", provider.as_slug()));
    write(
        dir,
        "seq.yaml",
        &format!("{extra}{fallback}sequence: {}\n", serde_json::to_string(&steps).unwrap()),
    );
    let context = crate::request::test_context_at(dir);
    let path = dir.join("seq.yaml").display().to_string();
    let source = crate::commands::sequence::resolve_sequence_source(&path, &context).unwrap().document;
    let plan = claudine::composition::resolve_sequence_plan(&source, &context).unwrap().unwrap();
    let graph = claudine::composition::build_preflight_graph(&plan, &source, &context).unwrap();
    let root_hints = claudine::composition::parse_selection_hints_from_frontmatter(source.markdown.frontmatter()).unwrap();
    let sites = providers::collect_sites(&graph, &plan, &source.resolved_path, &root_hints, false);
    let snapshot = snapshot(installed);
    let catalog = ModelCatalogService::new();
    providers::select(
        sites,
        &SelectionInputs {
            snapshot: &snapshot,
            catalog: &catalog,
            cli_model,
            favorite: None,
            environment,
            silent: true,
        },
    )
}

fn identity(text: &str) -> TaskIdentity {
    // Identities are built only by preflight; find the one a test names.
    let mut parts = text.split('.');
    let root = parts.next().unwrap();
    let index: usize = root.trim_start_matches("tasks[").trim_end_matches(']').parse().unwrap();
    let mut identity = TaskIdentity::root(index);
    let rest: Vec<&str> = parts.collect();
    let mut position = 0;
    while position < rest.len() {
        match rest[position] {
            "group" => {
                let leg: usize = rest[position + 1].trim_start_matches("tasks[").trim_end_matches(']').parse().unwrap();
                identity = identity.group_leg(leg);
                position += 2;
            }
            child => {
                let index: usize = child.trim_start_matches("sequence[").trim_end_matches(']').parse().unwrap();
                identity = identity.sequence_child(index);
                position += 1;
            }
        }
    }
    identity
}

fn target<'a>(selections: &'a TaskSelections, at: &str) -> &'a TaskTarget {
    &selections.get(&identity(at)).unwrap_or_else(|| panic!("no site at {at}")).target
}

fn provider_of(target: &TaskTarget) -> Option<Provider> {
    target.planned().map(|target| target.provider)
}

const ALL: &[Provider] = &[Provider::Claude, Provider::Codex, Provider::OpenCode, Provider::Gemini];

// -- classification ----------------------------------------------------------

/// The report's sequence: no document `agent`, one task naming `codex`
/// through `with`, one running a prompt that declares `opencode`. Both are
/// their own provider, so nothing is missing and nothing gates the run.
#[test]
fn tasks_that_name_their_providers_need_no_document_agent() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    write(dir.path(), "review.md", "---\nagent: opencode\n---\n\nReview.\n");
    let selections = select_in(
        dir.path(),
        json!([
            { "name": "implement", "prompt": "plain.md", "with": { "agent": "codex" } },
            { "name": "review", "prompt": "review.md" },
            { "name": "lint", "shell": "true" }
        ]),
        "",
        ALL,
        None,
    )
    .unwrap();
    assert!(matches!(target(&selections, "tasks[0]"), TaskTarget::Own(t) if t.provider == Provider::Codex));
    assert!(matches!(target(&selections, "tasks[1]"), TaskTarget::Own(t) if t.provider == Provider::OpenCode));
    assert_eq!(selections.iter().count(), 2, "a shell task is no site");
    assert!(selections.first_unresolved().is_none());
    assert!(!needs_review(true, &selections));
}

#[test]
fn a_task_without_a_hint_reads_the_nearest_sequence_default() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    write(dir.path(), "nested/inner.yaml", "kind: sequence\ndefault-values: {agent: gemini}\nsequence:\n  - name: deep\n    prompt: ../plain.md\n");
    let selections = select_in(
        dir.path(),
        json!([
            { "name": "outer", "prompt": "plain.md" },
            { "name": "inner", "sequence": "nested/inner.yaml" }
        ]),
        "default-values: {agent: claude}\n",
        ALL,
        None,
    )
    .unwrap();
    assert_eq!(provider_of(target(&selections, "tasks[0]")), Some(Provider::Claude));
    assert_eq!(provider_of(target(&selections, "tasks[1].sequence[0]")), Some(Provider::Gemini));
}

#[test]
fn a_task_missing_a_provider_with_no_enclosing_agent_is_unresolved() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    let selections = select_in(dir.path(), json!([{ "name": "a", "prompt": "plain.md" }]), "", ALL, None).unwrap();
    assert!(matches!(
        target(&selections, "tasks[0]"),
        TaskTarget::Unresolved { state: AgentResolutionState::NoAgent, own_hint: false, .. }
    ));
    assert!(needs_review(true, &selections));
    assert!(!needs_review(false, &selections), "without a terminal the run fails instead");
}

#[test]
fn a_late_explicit_agent_defers_selection_over_a_defined_caller_agent() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    let selections = select_in(
        dir.path(),
        json!([
            { "name": "pick", "shell": "echo codex" },
            { "name": "run", "prompt": "plain.md", "with": { "agent": "{{ seq.outputs[0] }}" } }
        ]),
        "agent: claude\n",
        ALL,
        None,
    )
    .unwrap();
    assert!(matches!(target(&selections, "tasks[1]"), TaskTarget::AtLaunch(None)));
    assert!(selections.first_unresolved().is_none(), "a dynamic hint never gates the run");
}

#[test]
fn a_data_provider_fallback_yields_to_a_document_agent() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "review.md", "---\nagent: opencode\n---\n\nReview.\n");
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    let selections = select_in(
        dir.path(),
        json!([{ "name": "a", "prompt": "review.md" }, { "name": "b", "prompt": "plain.md" }]),
        "",
        ALL,
        Some(Provider::Gemini),
    )
    .unwrap();
    assert!(matches!(target(&selections, "tasks[0]"), TaskTarget::Own(t) if t.provider == Provider::OpenCode));
    assert!(matches!(target(&selections, "tasks[1]"), TaskTarget::Own(t) if t.provider == Provider::Gemini));
}

#[test]
fn list_hints_follow_the_canonical_installed_provider_rule() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    // One installed member: selected, never the uninstalled first entry.
    let selections = select_in(
        dir.path(),
        json!([{ "name": "a", "prompt": "plain.md", "with": { "agent": ["gemini", "codex"] } }]),
        "",
        &[Provider::Codex],
        None,
    )
    .unwrap();
    assert_eq!(provider_of(target(&selections, "tasks[0]")), Some(Provider::Codex));
    // Two installed: the task's own ambiguous list is reviewed as the task's.
    let selections = select_in(
        dir.path(),
        json!([{ "name": "a", "prompt": "plain.md", "with": { "agent": ["gemini", "codex"] } }]),
        "",
        &[Provider::Codex, Provider::Gemini],
        None,
    )
    .unwrap();
    assert!(matches!(target(&selections, "tasks[0]"), TaskTarget::Unresolved { own_hint: true, .. }));
}

// -- early failure -------------------------------------------------------------

fn selection_failure(error: CompositionError) -> (String, String, Vec<String>, SequenceTaskProviderProblem) {
    match error {
        CompositionError::SequenceTaskProviderSelection { task, property, containers, problem, .. } => {
            (task, property, containers.into_vec(), *problem)
        }
        other => panic!("expected a task provider selection failure, got {other:?}"),
    }
}

/// A task naming a provider that is not installed fails before any task
/// runs, even behind a `when:` that is false, naming the task, the property
/// that names it, and the enclosing group.
#[test]
fn an_uninstalled_provider_fails_preflight_even_behind_a_false_when() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    let error = select_in(
        dir.path(),
        json!([{ "name": "g", "group": { "name": "review", "tasks": [
            { "name": "late", "prompt": "plain.md", "when": "false", "with": { "agent": "gemini" } }
        ] } }]),
        "",
        &[Provider::Claude],
        None,
    )
    .unwrap_err();
    let (_, property, containers, problem) = selection_failure(error);
    assert_eq!(property, "tasks[0].group.tasks[0].with.agent");
    assert_eq!(containers, ["group `review`"]);
    assert!(matches!(
        problem,
        SequenceTaskProviderProblem::Unresolvable { state: AgentResolutionState::SingleNotInstalled { provider: Provider::Gemini }, .. }
    ));
}

#[test]
fn invalid_hint_shapes_fail_as_the_task() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    for (agent, expected) in [
        (json!("nope"), "unknown"),
        (json!(7), "type"),
        (json!(["codex", 7]), "type"),
        (json!([7]), "type"),
    ] {
        let error = select_in(
            dir.path(),
            json!([{ "name": "a", "prompt": "plain.md", "with": { "agent": agent.clone() } }]),
            "",
            ALL,
            None,
        )
        .unwrap_err();
        let (_, property, _, problem) = selection_failure(error);
        assert_eq!(property, "tasks[0].with.agent", "{agent}");
        match expected {
            "unknown" => assert!(
                matches!(problem, SequenceTaskProviderProblem::Unresolvable { state: AgentResolutionState::SingleInvalid { .. }, .. }),
                "{agent}: {problem:?}"
            ),
            _ => assert!(matches!(problem, SequenceTaskProviderProblem::WrongType { key: "agent", .. }), "{agent}: {problem:?}"),
        }
    }
}

#[test]
fn a_hint_reading_its_own_identity_fails_as_circular() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "self.md", "---\nagent: \"{{ env.AGENT }}\"\n---\n\nSelf.\n");
    let error = select_in(dir.path(), json!([{ "name": "a", "prompt": "self.md" }]), "", ALL, None).unwrap_err();
    let (_, property, _, problem) = selection_failure(error);
    assert_eq!(property, "agent");
    assert_eq!(problem, SequenceTaskProviderProblem::Circular("env.AGENT".into()));
}

#[test]
fn a_data_provider_fallback_leaves_a_circular_with_agent_visible() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "Plain.\n");
    let steps = json!([{ "name": "a", "prompt": "plain.md", "with": { "agent": "{{ ctx.agent }}" } }]);
    let error = select_in(dir.path(), steps, "", ALL, Some(Provider::Claude)).unwrap_err();
    let (_, property, _, problem) = selection_failure(error);
    assert!(property.ends_with("with.agent"), "{property}");
    assert_eq!(problem, SequenceTaskProviderProblem::Circular("ctx.agent".into()));
}

/// A circular `model` is irrelevant once `--model`, a provider-specific model
/// variable, or `MODEL` decides the model; a provider flag alone does not.
#[test]
fn a_higher_model_source_makes_a_circular_model_irrelevant() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "self.md", "---\nmodel: \"{{ env.MODEL }}\"\n---\n\nSelf.\n");
    let steps = || json!([{ "name": "a", "prompt": "self.md" }]);
    let none = DocumentEnvironment::default();
    let flag_only = select_with_model(dir.path(), steps(), "agent: claude\n", ALL, Some(Provider::Claude), None, &none);
    let (_, property, _, problem) = selection_failure(flag_only.unwrap_err());
    assert_eq!(property, "model");
    assert_eq!(problem, SequenceTaskProviderProblem::Circular("env.MODEL".into()));

    let deciding = [
        (Some("explicit-model"), DocumentEnvironment::default(), ModelResolutionReason::ExplicitCli),
        (None, DocumentEnvironment::from_iter([("MODEL", "explicit-model")]), ModelResolutionReason::GenericEnv),
        (
            None,
            DocumentEnvironment::from_iter([("CLAUDE_MODEL", "explicit-model")]),
            ModelResolutionReason::ProviderEnv("CLAUDE_MODEL"),
        ),
    ];
    for (cli_model, environment, reason) in deciding {
        let selections =
            select_with_model(dir.path(), steps(), "agent: claude\n", ALL, None, cli_model, &environment).unwrap();
        let target = target(&selections, "tasks[0]").planned().expect("the defined agent resolves");
        assert_eq!((target.provider, target.model.as_deref()), (Provider::Claude, Some("explicit-model")));
        assert_eq!(target.model_reason, reason);
    }
}

/// A failed or empty-list hint is not a mere selection input: the task's
/// prompt still evaluates it, so a provider flag does not excuse it.
#[test]
fn a_provider_flag_does_not_excuse_a_failed_or_empty_agent() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "Plain.\n");
    for (agent, expected) in [(json!("{{ no_such_function() }}"), "evaluation"), (json!([]), "empty")] {
        let steps = json!([{ "name": "a", "prompt": "plain.md", "with": { "agent": agent.clone() } }]);
        let error = select_in(dir.path(), steps, "", ALL, Some(Provider::Claude)).unwrap_err();
        let (_, property, _, problem) = selection_failure(error);
        assert_eq!(property, "tasks[0].with.agent", "{agent}");
        match expected {
            "evaluation" => assert!(matches!(problem, SequenceTaskProviderProblem::Evaluation(_)), "{problem:?}"),
            _ => assert_eq!(problem, SequenceTaskProviderProblem::EmptyAgentList),
        }
    }
}

// -- review ------------------------------------------------------------------

fn chosen(provider: Provider) -> ResolvedExecutionTarget {
    ResolvedExecutionTarget {
        provider,
        provider_reason: ProviderResolutionReason::SequenceReview,
        model: None,
        model_reason: ModelResolutionReason::SequenceReview,
    }
}

/// Own-provider tasks are read-only rows; only the missing task is editable,
/// and its choice is stored by identity as a fallback, so repeated names in
/// nested containers never share it.
#[test]
fn review_edits_only_missing_tasks_and_keys_choices_by_identity() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    write(dir.path(), "review.md", "---\nagent: opencode\n---\n\nReview.\n");
    let mut selections = select_in(
        dir.path(),
        json!([
            { "name": "same", "prompt": "plain.md" },
            { "name": "own", "prompt": "review.md" },
            { "name": "nest", "sequence": [{ "name": "same", "prompt": "plain.md" }] }
        ]),
        "",
        ALL,
        None,
    )
    .unwrap();
    let shown = Cell::new(Vec::new());
    let reviewed = review_selections(&mut selections, |drafts| {
        shown.set(drafts.iter().map(|d| (d.step_name.clone(), d.read_only.clone())).collect());
        Ok(vec![chosen(Provider::Codex), chosen(Provider::Gemini)])
    })
    .unwrap();
    assert!(reviewed);
    assert_eq!(
        shown.take(),
        [("same".to_string(), None), ("own".to_string(), Some("OpenCode".to_string())), ("same".to_string(), None)]
    );
    assert!(matches!(target(&selections, "tasks[0]"), TaskTarget::Fallback(t) if t.provider == Provider::Codex));
    assert!(matches!(target(&selections, "tasks[1]"), TaskTarget::Own(t) if t.provider == Provider::OpenCode));
    assert!(matches!(target(&selections, "tasks[2].sequence[0]"), TaskTarget::Fallback(t) if t.provider == Provider::Gemini));
}

#[test]
fn leaving_the_review_starts_nothing_and_a_wrong_row_count_is_an_error() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "plain.md", "---\ntitle: p\n---\n\nPlain.\n");
    let steps = json!([{ "name": "a", "prompt": "plain.md" }]);
    for kind in [ABORTED_KIND, CANCELLED_KIND] {
        let mut selections = select_in(dir.path(), steps.clone(), "", ALL, None).unwrap();
        assert!(!review_selections(&mut selections, |_| Err(io::Error::new(kind, "left"))).unwrap());
    }
    let mut selections = select_in(dir.path(), steps.clone(), "", ALL, None).unwrap();
    let error = review_selections(&mut selections, |_| Ok(Vec::new())).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(selections.first_unresolved().is_some(), "a failed review changes nothing");
    let mut selections = select_in(dir.path(), steps, "", ALL, None).unwrap();
    let error = review_selections(&mut selections, |_| Err(io::Error::other("tty gone"))).unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::Other);
}

/// A body step composes its sequence document, so the document's own hints
/// are the step's: an unusable `agent` there is the document's to review,
/// never a task failure.
#[test]
fn a_body_step_uses_the_sequence_documents_agent() {
    let dir = TempDir::new().unwrap();
    let selections = select_in(dir.path(), json!(["first", "second"]), "agent: codex\n", ALL, None).unwrap();
    assert_eq!(provider_of(target(&selections, "tasks[1]")), Some(Provider::Codex));
    let selections = select_in(dir.path(), json!(["first"]), "agent: nope\n", ALL, None).unwrap();
    assert!(matches!(
        target(&selections, "tasks[0]"),
        TaskTarget::Unresolved { state: AgentResolutionState::SingleInvalid { .. }, own_hint: false, .. }
    ));
    let _ = EffectiveSelectionHints::default();
}

/// A task whose own `agent` is `null` (in its document or its `with`) has no
/// provider of its own. A sequence default resolves the task. Without one,
/// the task enters review with an editable row.
#[test]
fn a_null_agent_hint_is_missing_a_provider_and_reviewable() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "empty.md", "---\nagent: null\n---\n\nEmpty.\n");
    write(dir.path(), "named.md", "---\nagent: gemini\n---\n\nNamed.\n");
    let steps = json!([
        { "name": "document", "prompt": "empty.md" },
        { "name": "with", "prompt": "named.md", "with": { "agent": null } }
    ]);
    let selections = select_in(dir.path(), steps.clone(), "default-values: {agent: claude}\n", ALL, None).unwrap();
    for at in ["tasks[0]", "tasks[1]"] {
        assert_eq!(provider_of(target(&selections, at)), Some(Provider::Claude), "{at}");
    }
    let mut selections = select_in(dir.path(), steps, "", ALL, None).unwrap();
    for at in ["tasks[0]", "tasks[1]"] {
        assert!(
            matches!(target(&selections, at), TaskTarget::Unresolved { state: AgentResolutionState::NoAgent, own_hint: false, .. }),
            "{at}: {:?}",
            target(&selections, at)
        );
    }
    let shown = Cell::new(Vec::new());
    review_selections(&mut selections, |drafts| {
        shown.set(drafts.iter().map(|d| d.read_only.clone()).collect());
        Ok(vec![chosen(Provider::Codex), chosen(Provider::Codex)])
    })
    .unwrap();
    assert_eq!(shown.take(), [None, None], "both rows are editable");
}

/// A task whose own `agent` is `[]` (in its document or its `with`) fails
/// selection at its source, even when the sequence supplies a default.
#[test]
fn an_empty_agent_list_fails_selection_where_it_was_written() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "empty.md", "---\nagent: []\n---\n\nEmpty.\n");
    write(dir.path(), "named.md", "---\nagent: gemini\n---\n\nNamed.\n");
    for (step, property) in [
        (json!({ "name": "document", "prompt": "empty.md" }), "agent"),
        (json!({ "name": "with", "prompt": "named.md", "with": { "agent": [] } }), "tasks[0].with.agent"),
    ] {
        for sequence_frontmatter in ["default-values: {agent: claude}\n", ""] {
            let error = select_in(dir.path(), json!([step.clone()]), sequence_frontmatter, ALL, None).unwrap_err();
            let (_, found, _, problem) = selection_failure(error);
            assert_eq!(found, property, "{step}");
            assert_eq!(problem, SequenceTaskProviderProblem::EmptyAgentList, "{step}");
        }
    }
}

// -- the pre-review message --------------------------------------------------

/// The root's own `agent` decides nothing for a referenced task whose call
/// masks it: the message describes that task's folded selection (no agent,
/// which needs no explanation), never the root's invalid `agent`.
#[test]
fn the_review_message_never_describes_a_root_agent_a_call_masked() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "sub/target.md", "---\ntitle: t\n---\n\nTarget.\n");
    write(dir.path(), "sub/rows.yaml", "- name: t\n  prompt: ./target.md\n  with: {agent: null}\n");
    let selections = select_in(dir.path(), json!("./sub/rows.yaml"), "agent: nope\n", ALL, None).unwrap();
    let unresolved = selections.first_unresolved().expect("the masked task is unresolved");
    assert!(matches!(unresolved.target, TaskTarget::Unresolved { state: AgentResolutionState::NoAgent, .. }));
    assert_eq!(review_message(&selections), None);
}

/// A nested document's own unusable `agent` is explained at that document,
/// even when the root's resolves.
#[test]
fn the_review_message_names_the_document_that_owns_the_unresolved_selection() {
    let dir = TempDir::new().unwrap();
    write(dir.path(), "nested/inner.yaml", "kind: sequence\nagent: nope\nsequence: [first]\n");
    let selections = select_in(
        dir.path(),
        json!([{ "name": "inner", "sequence": "nested/inner.yaml" }]),
        "agent: claude\n",
        ALL,
        None,
    )
    .unwrap();
    let message = review_message(&selections).expect("an invalid agent is explained");
    assert!(message.contains("nope"), "{message}");
    assert!(message.contains("nested/inner.yaml"), "{message}");
    assert!(!message.contains("seq.yaml"), "{message}");
}
