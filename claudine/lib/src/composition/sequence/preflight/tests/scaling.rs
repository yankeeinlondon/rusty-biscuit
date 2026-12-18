//! Preflight work that must not grow with the number of other steps.
//!
//! The counted cases (`work-counters`) build one fixture shape at two or three
//! sizes and compare per-step work, while also asserting the graph the walk
//! produced, so a walk that skipped analysis cannot pass. The uncounted cases
//! pin the semantics the shared step view and the bounded scans must keep.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::providers::{HintState, LaunchDecision};
use super::*;
use crate::composition::sequence::preflight::runtime_fixture::load_sequence_fixture;
use crate::composition::sequence::resolve_sequence_plan;

/// Write `seq.yaml` with `extra` frontmatter lines above `sequence: steps`.
fn sequence_document(dir: &Path, extra: &str, steps: &[Value]) -> String {
    let path = dir.join("seq.yaml");
    fs::write(
        &path,
        format!("kind: sequence\n{extra}sequence: {}\n", serde_json::to_string(steps).unwrap()),
    )
    .unwrap();
    path.display().to_string()
}

fn graph(path: &str) -> PreflightGraph {
    let source = load_sequence_fixture(path).unwrap();
    let resolution = crate::test_support::context_for(&source.resolved_path);
    let plan = resolve_sequence_plan(&source, &resolution).unwrap().expect("a sequence");
    build_preflight_graph(&plan, &source, &resolution).unwrap()
}

fn task(graph: &PreflightGraph, step: usize) -> &PreflightTask {
    graph.steps[step].task.as_ref().expect("the step runs a task")
}

/// A6's shape: `steps` shell steps with ten holes each, every hole reading a
/// typed document value.
fn ten_hole_steps(dir: &Path, steps: usize) -> String {
    let holes: String = (0..10).map(|hole| format!(" {{{{ arg_{hole} }}}}")).collect();
    let schema: String = (0..10).map(|hole| format!("    arg_{hole}: string\n")).collect();
    let values: String = (0..10).map(|hole| format!("arg_{hole}: value-{hole}\n")).collect();
    let steps: Vec<Value> = (0..steps)
        .map(|index| json!({ "name": format!("step-{index}"), "shell": format!("echo step-{index}{holes}") }))
        .collect();
    sequence_document(dir, &format!("$schema:\n{schema}{values}"), &steps)
}

/// The first step's command runs as resolved bytes; every step's command is
/// a ten-hole template candidate.
#[cfg(feature = "work-counters")]
fn assert_ten_hole_graph(graph: &PreflightGraph, steps: usize) {
    assert_eq!(graph.steps.len(), steps);
    let values: String = (0..10).map(|hole| format!(" value-{hole}")).collect();
    assert_eq!(graph.shell_commands.len(), 1, "{:?}", graph.shell_commands);
    assert_eq!(graph.shell_commands[0].command, format!("echo step-0{values}"));
    assert_eq!(graph.template_candidates.len(), steps);
    for candidate in &graph.template_candidates {
        let template = candidate.template.as_ref().expect("a valid template");
        assert_eq!(template.placeholders().count(), 10, "{}", candidate.authored_command);
    }
}

#[cfg(feature = "work-counters")]
mod counted {
    use super::*;
    use crate::work_counters::{Work, WorkSnapshot, snapshot};

    /// The Claudine and Darkmatter work one preflight of `path` does.
    ///
    /// Claudine's compiled registration loads once per process, before
    /// counting: its load parses the embedded template payloads' slot
    /// expressions (the `blast-radius` member's), work no preflight repeats.
    fn work(path: &str) -> (PreflightGraph, WorkSnapshot, darkmatter::work_counters::WorkSnapshot) {
        crate::composition::schema::bundle::claudine_hosts();
        let claudine = snapshot();
        let darkmatter = darkmatter::work_counters::snapshot();
        let graph = graph(path);
        (graph, snapshot().since(&claudine), darkmatter::work_counters::snapshot().since(&darkmatter))
    }

    /// The spec's shell criterion: `steps × holes × 6` expression parses —
    /// one static parse per occurrence plus the evaluations that stay
    /// independent — at 10 and 100 steps with ten holes each.
    #[test]
    fn shell_preflight_parses_exactly_steps_times_holes_times_six_at_10_and_100_steps() {
        for steps in [10_u64, 100] {
            let dir = TempDir::new().unwrap();
            let (graph, _, darkmatter) = work(&ten_hole_steps(dir.path(), steps as usize));
            assert_ten_hole_graph(&graph, steps as usize);
            let parses = darkmatter.get(darkmatter::work_counters::Work::ExpressionParse);
            assert_eq!(parses, steps * 10 * 6, "parses for {steps} steps of ten holes");
        }
    }

    /// The formula is per occurrence, not per step: a step of three distinct
    /// holes costs `steps × 3 × 6`.
    #[test]
    fn the_parse_count_follows_the_hole_count() {
        let dir = TempDir::new().unwrap();
        let steps: Vec<Value> = (0..4)
            .map(|index| json!({ "name": format!("s{index}"), "shell": format!("echo s{index} {{{{ a }}}} {{{{ b }}}} {{{{ c }}}}") }))
            .collect();
        let path = sequence_document(dir.path(), "$schema:\n    a: string\n    b: string\n    c: string\na: x\nb: y\nc: z\n", &steps);
        let (graph, _, darkmatter) = work(&path);
        assert_eq!(graph.template_candidates.len(), 4);
        assert_eq!(darkmatter.get(darkmatter::work_counters::Work::ExpressionParse), 4 * 3 * 6);
    }

    /// What [`static_parses`] found in one command.
    struct StaticAnalysis {
        parses: u64,
        /// Each occurrence's text, the late roots it reads, and whether the
        /// site's scope proves it present.
        occurrences: Vec<(String, Vec<String>, bool)>,
        /// Each hole's timing, as `prepare_site` leaves it before approval;
        /// `None` when the command fails template grammar.
        timings: Option<Vec<String>>,
    }

    fn timing_label(timing: &HoleTiming) -> String {
        match timing {
            HoleTiming::ApprovalTime => "approval".to_string(),
            HoleTiming::Local => "local".to_string(),
            HoleTiming::Deferred { roots } => format!("deferred:{}", roots.join(",")),
            HoleTiming::Guarded { roots, .. } => format!("guarded:{}", roots.join(",")),
        }
    }

    /// Run the static analyses `prepare_site` runs over one command under a
    /// task guard `when` — every reader of the retained syntax, no
    /// evaluation — and report the parses they cost with what they found.
    /// The guard is parsed and its scope built before counting starts.
    fn static_parses(raw: &str, when: Option<&str>, derived: &HashSet<String>) -> StaticAnalysis {
        let guard = when.map(|when| TaskGuard::parse(when, "tasks[0].when".to_string()).expect("a parsable guard"));
        let declared = DeclaredTypes::for_schema(None)
            .with_host_globals(&SEQUENCE_HOST_GLOBALS)
            .with_global_catalog(claudine_globals());
        let types = site_types(&declared, guard.as_ref());
        let roots = sequence_deferred_roots();

        let before = darkmatter::work_counters::snapshot();
        let prepared = PreparedInterpolation::new(raw);
        let view = prepared.view(0..raw.len());
        let _ = approval_diagnostics_prepared(&prepared, LifecycleScope::SequenceShellApproval);
        let _ = shape::first_target_identity_root_prepared(&prepared);
        let timings = parse_authored_prepared(view.clone()).ok().map(|mut template| {
            template.project_types_prepared(view.clone(), &types);
            mark_late_holes(&mut template, &view, &roots, derived);
            for hole in template.placeholders_mut() {
                if let HoleTiming::Deferred { roots } = &hole.timing
                    && let Some(guard) = view
                        .placeholder_at(&hole.span)
                        .and_then(|occurrence| occurrence.expr())
                        .and_then(|expr| placeholder_guard_expr(expr, &types))
                {
                    hole.timing = HoleTiming::Guarded { guard, roots: roots.clone() };
                }
            }
            template.placeholders().map(|hole| timing_label(&hole.timing)).collect()
        });
        // The grammar-failure fallback's late reads, and the missing-value
        // guard lookup, over every occurrence.
        let occurrences = view
            .placeholders()
            .map(|occurrence| {
                let expr = occurrence.expr();
                let late = expr.and_then(|expr| roots.late_roots_of_expr(expr, derived)).unwrap_or_default();
                let proven = expr.and_then(|expr| placeholder_guard_expr(expr, &types)).is_some();
                (occurrence.text().to_string(), late, proven)
            })
            .collect();
        let parses = darkmatter::work_counters::snapshot()
            .since(&before)
            .get(darkmatter::work_counters::Work::ExpressionParse);
        StaticAnalysis { parses, occurrences, timings }
    }

    #[test]
    fn static_analysis_parses_each_occurrence_once() {
        let derived = HashSet::new();
        let late = |text: &str, proven: bool| (text.to_string(), vec!["seq".to_string()], proven);
        let early = |text: &str| (text.to_string(), Vec::new(), false);
        let labels = |labels: &[&str]| Some(labels.iter().map(ToString::to_string).collect::<Vec<_>>());
        let guard = Some("seq.outputs[0]");
        type Case<'c> = (&'c str, &'c str, Option<&'c str>, u64, Vec<(String, Vec<String>, bool)>, Option<Vec<String>>);
        let cases: Vec<Case<'_>> = vec![
            ("repeated text", "echo {{ a }} {{ a }} {{ a }}", None, 3, vec![early("a"), early("a"), early("a")], labels(&["approval"; 3])),
            (
                "deferred and guarded holes",
                "echo {{ seq.outputs[0] }} {{ seq.outputs[1] }} {{ a }}",
                guard,
                3,
                vec![late("seq.outputs[0]", true), late("seq.outputs[1]", false), early("a")],
                labels(&["guarded:seq", "deferred:seq", "approval"]),
            ),
            (
                "the same holes without the guard",
                "echo {{ seq.outputs[0] }} {{ seq.outputs[1] }} {{ a }}",
                None,
                3,
                vec![late("seq.outputs[0]", false), late("seq.outputs[1]", false), early("a")],
                labels(&["deferred:seq", "deferred:seq", "approval"]),
            ),
            ("failed grammar beside a late read", "echo {{ seq.outputs[0] }} > out", guard, 1, vec![late("seq.outputs[0]", true)], None),
            ("malformed beside valid", "echo {{ a + }} {{ b }}", None, 2, vec![early("a +"), early("b")], labels(&["approval", "approval"])),
            ("mixed malformed and late", "echo {{ seq.outputs[0] }} {{ b + }}", None, 2, vec![late("seq.outputs[0]", false), early("b +")], labels(&["deferred:seq", "approval"])),
            ("no placeholder", "echo plain", None, 0, vec![], labels(&[])),
            ("triple-brace literal only", "echo {{{ lit }}}", None, 0, vec![], None),
            ("data token only", "echo {{!data:x}}", None, 0, vec![], None),
        ];
        for (name, raw, when, parses, occurrences, timings) in cases {
            let analysis = static_parses(raw, when, &derived);
            assert_eq!(analysis.parses, parses, "{name}: {raw}");
            assert_eq!(analysis.occurrences, occurrences, "{name}: {raw}");
            assert_eq!(analysis.timings, timings, "{name}: {raw}");
        }
    }

    /// Per-step copies and scans of the step frontmatter: a count linear in
    /// the step count has equal increments over equal step increments, which a
    /// count that revisits the other steps' definitions does not.
    #[test]
    fn step_frontmatter_copies_scans_and_states_grow_linearly() {
        let kinds = [Work::PreflightStepFrontmatterNodes, Work::PreflightDeferredScanNodes, Work::EarlyBindingStateNodes];
        let mut counts = Vec::new();
        for steps in [10, 55, 100] {
            let dir = TempDir::new().unwrap();
            let (graph, claudine, _) = work(&ten_hole_steps(dir.path(), steps));
            assert_ten_hole_graph(&graph, steps);
            counts.push(kinds.map(|kind| claudine.get(kind)));
        }
        for (index, kind) in kinds.iter().enumerate() {
            let (small, middle, large) = (counts[0][index], counts[1][index], counts[2][index]);
            assert!(small > 0, "{kind:?} counted nothing");
            assert_eq!(middle - small, large - middle, "{kind:?}: {small} → {middle} → {large}");
        }
    }

    /// A `with` hint that reads an expression copies the hint and the keys it
    /// reads, never the step's other values; a literal one copies nothing.
    #[test]
    fn a_with_hint_copies_only_what_it_reads_at_any_sequence_size() {
        let mut per_task = Vec::new();
        for steps in [10, 100] {
            let dir = TempDir::new().unwrap();
            fs::write(dir.path().join("prompt.md"), "---\nmodel: m\n---\n\nDo the work.\n").unwrap();
            let prompts: Vec<Value> = (0..steps)
                .map(|index| json!({ "name": format!("task-{index}"), "prompt": "prompt.md", "with": { "agent": "{{ chosen }}" } }))
                .collect();
            let (graph, claudine, _) = work(&sequence_document(dir.path(), "chosen: codex\n", &prompts));
            for step in 0..steps {
                let prediction = task(&graph, step).provider.as_ref().expect("a prompt task predicts");
                assert!(
                    matches!(&prediction.agent, HintState::Static { value, .. } if value == "codex"),
                    "step {step}: {:?}", prediction.agent,
                );
            }
            let copied = claudine.get(Work::PredictionWithStateNodes);
            assert_eq!(copied % steps as u64, 0, "{copied} nodes for {steps} tasks");
            per_task.push(copied / steps as u64);

            let literal: Vec<Value> = (0..steps)
                .map(|index| json!({ "name": format!("task-{index}"), "prompt": "prompt.md", "with": { "agent": "codex" } }))
                .collect();
            let (graph, claudine, _) = work(&sequence_document(dir.path(), "", &literal));
            assert!(matches!(&task(&graph, steps - 1).provider.as_ref().unwrap().agent, HintState::Static { value, .. } if value == "codex"));
            assert_eq!(claudine.get(Work::PredictionWithStateNodes), 0);
        }
        // The hint and the one key it reads.
        assert_eq!(per_task, [2, 2]);
    }

    /// A container event's plain `set` command is fixed without materializing
    /// the step state.
    #[test]
    fn a_plain_shell_set_value_never_materializes_the_step_state() {
        let dir = TempDir::new().unwrap();
        let steps: Vec<Value> = (0..20)
            .map(|index| json!({ "name": format!("step-{index}"), "sequence": [], "success": [{ "set": { "v": format!("$(echo {index})") } }] }))
            .collect();
        let (graph, claudine, _) = work(&sequence_document(dir.path(), "", &steps));
        assert_eq!(claudine.get(Work::ShellValueStateNodes), 0);
        let commands: Vec<&str> = graph.shell_commands.iter().map(|command| command.command.as_str()).collect();
        assert_eq!(commands, (0..20).map(|index| format!("echo {index}")).collect::<Vec<_>>());
    }

    /// `steps` steps whose container `success` event assigns `value`: a
    /// nested sequence's own event, or the event of a group of one shell leg.
    fn assignment_steps(dir: &Path, steps: usize, group: bool, value: &str) -> String {
        let success = json!([{ "set": { "result": value } }]);
        let steps: Vec<Value> = (0..steps)
            .map(|index| match group {
                false => json!({ "name": format!("step-{index}"), "sequence": [], "success": success }),
                true => json!({ "name": format!("step-{index}"), "group": { "name": format!("g{index}"),
                    "tasks": [{ "name": "leg", "shell": format!("echo leg-{index}") }], "success": success } }),
            })
            .collect();
        sequence_document(dir, "flag: true\n", &steps)
    }

    /// A conditional assignment in an inline child shares its folded scope.
    /// Group events still clone the step view's owned overlay. Work grows
    /// linearly in both cases, and each branch stays in the approval inventory.
    #[test]
    fn a_conditional_shell_set_value_copies_bounded_state_per_step() {
        for group in [false, true] {
            let mut copied = Vec::new();
            let mut prepared = Vec::new();
            for steps in [10, 55, 100] {
                let dir = TempDir::new().unwrap();
                let path = assignment_steps(dir.path(), steps, group, "$( flag ? echo yes : echo no )");
                let (graph, claudine, _) = work(&path);
                assert_eq!(graph.steps.len(), steps);
                let commands: Vec<&str> = graph.shell_commands.iter().map(|command| command.command.as_str()).collect();
                let assignments: Vec<&str> = commands.iter().copied().filter(|command| !command.starts_with("echo leg-")).collect();
                assert_eq!(assignments, ["echo yes", "echo no"].repeat(steps), "group={group}");
                if group {
                    assert_eq!(commands.len() - assignments.len(), steps, "every leg's command is recorded");
                }
                copied.push(claudine.get(Work::ShellValueStateNodes));
                prepared.push(claudine.get(Work::PreflightStepFrontmatterNodes));
            }
            let [small, middle, large] = copied[..] else { unreachable!() };
            if group {
                assert!(small > 0, "group approval clones the step overlay");
                assert_eq!(middle - small, large - middle, "group shell state: {small} → {middle} → {large}");
            } else {
                assert_eq!(copied, [0, 0, 0], "inline child approval shares the prepared scope");
            }
            let [small, middle, large] = prepared[..] else { unreachable!() };
            assert_eq!(middle - small, large - middle, "prepared state, group={group}: {small} → {middle} → {large}");
        }
    }

    /// The plain controls of the conditional case: a fixed command is never
    /// given the step state at all.
    #[test]
    fn a_plain_shell_set_value_copies_no_state_in_a_sequence_or_group_event() {
        for group in [false, true] {
            for steps in [10, 100] {
                let dir = TempDir::new().unwrap();
                let (graph, claudine, _) = work(&assignment_steps(dir.path(), steps, group, "$(echo yes)"));
                assert_eq!(graph.steps.len(), steps);
                let assignments = graph.shell_commands.iter().filter(|command| command.command == "echo yes").count();
                assert_eq!(assignments, steps, "group={group}");
                assert_eq!(claudine.get(Work::ShellValueStateNodes), 0, "group={group}, {steps} steps");
            }
        }
    }

    /// Distinct prompt references are never compared with one another; a
    /// repeated reference at the same position is still recorded once.
    #[test]
    fn prompt_references_are_compared_only_with_possible_duplicates() {
        let dir = TempDir::new().unwrap();
        for index in 0..30 {
            fs::write(dir.path().join(format!("p{index}.md")), "---\nagent: codex\n---\n\nWork.\n").unwrap();
        }
        let mut steps: Vec<Value> = (0..30)
            .map(|index| json!({ "name": format!("task-{index}"), "prompt": format!("p{index}.md") }))
            .collect();
        steps.push(json!({ "name": "again", "prompt": "p29.md" }));
        let (graph, claudine, _) = work(&sequence_document(dir.path(), "", &steps));
        assert_eq!(graph.prompt_references.len(), 30, "the repeat of p29's `Later` reference is recorded once");
        // One comparison: the repeat with the earlier `Later` reference of p29.
        assert_eq!(claudine.get(Work::PromptReferenceCompare), 1);

        let mut repeated = steps.clone();
        repeated.push(json!({ "name": "third", "prompt": "p29.md" }));
        let (graph, _, _) = work(&sequence_document(dir.path(), "", &repeated));
        assert_eq!(graph.prompt_references.len(), 30, "every identical later reference is recorded once");
    }

    /// Each group checks its owner document for retired names once per walk,
    /// so a sequence of groups parses the same expressions per step at any
    /// size.
    #[test]
    fn groups_parse_the_same_expressions_per_step_at_10_and_100_steps() {
        let mut per_step = Vec::new();
        for steps in [10, 100] {
            let dir = TempDir::new().unwrap();
            let groups: Vec<Value> = (0..steps)
                .map(|index| json!({ "name": format!("step-{index}"), "group": { "name": format!("g{index}"), "tasks": [
                    { "name": "leg", "shell": format!("echo {index} {{{{ arg }}}}") }
                ] } }))
                .collect();
            let (graph, _, darkmatter) = work(&sequence_document(dir.path(), "arg: value\n", &groups));
            assert_eq!(graph.steps.len(), steps);
            assert_eq!(graph.shell_commands[0].command, "echo 0 value");
            let parses = darkmatter.get(darkmatter::work_counters::Work::ExpressionParse);
            assert_eq!(parses % steps as u64, 0, "{parses} parses for {steps} steps");
            per_step.push(parses / steps as u64);
        }
        assert_eq!(per_step[0], per_step[1], "parses per step at 10 and 100 steps");
    }
}

/// Every root step's approval-time state shares one seed: the steps' views
/// and the approvals that keep them own only their `seq` overlay.
#[test]
fn every_root_step_state_shares_the_preparation_seed() {
    let dir = TempDir::new().unwrap();
    let path = ten_hole_steps(dir.path(), 5);
    let source = load_sequence_fixture(&path).unwrap();
    let resolution = crate::test_support::context_for(&source.resolved_path);
    let plan = resolve_sequence_plan(&source, &resolution).unwrap().unwrap();
    let context = darkmatter::markdown::compose::ComposeContext::capture_for_content(dir.path(), "");
    let mut loader = Loader::new(&source, context, resolution);
    loader.walk_plan(&plan).unwrap();
    let seed = loader.step_seed.clone();
    assert!(seed.get("sequence").and_then(Value::as_array).is_some_and(|steps| steps.len() == 5));
    for index in 0..5 {
        loader.enter_step(&plan, index);
        let view = &loader.step_frontmatter;
        assert!(view.shares_base_with(&seed), "step {index}");
        assert_eq!(view.owned().map(|(key, _)| key.as_str()).collect::<Vec<_>>(), ["seq"], "step {index}");
        assert_eq!(view.get("seq").and_then(|seq| seq.get("index")), Some(&json!(index + 1)));
        // The authored definitions stay readable through the view.
        assert_eq!(view.get("sequence"), seed.get("sequence"));
        assert_eq!(view.get("arg_3"), Some(&json!("value-3")));
    }
}

/// A referenced sequence's operator reads the enclosing step's values
/// through the shared view.
#[test]
fn a_referenced_sequence_operator_reads_the_enclosing_document_values() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("items.yaml"), "data:\n  - color: blue\n    shell: echo blue\n  - color: green\n    shell: echo green\n").unwrap();
    let path = sequence_document(dir.path(), "prefix: say\n", &[
        json!({ "name": "nested", "sequence": "items.yaml -> data::template(prefix + '-' + color)" }),
    ]);
    let graph = graph(&path);
    let PreflightAction::Sequence(nested) = &task(&graph, 0).action else { panic!("a nested sequence") };
    let names: Vec<&str> = nested.plan.steps.iter().map(|step| step.name.as_str()).collect();
    assert_eq!(names, ["say-blue", "say-green"]);
}

/// A `with` hint that reaches a late root, a shell substitution, or the
/// provider's own identity through a document key keeps that class: the
/// bounded classification follows reads transitively.
#[test]
fn a_with_hint_keeps_its_class_through_document_keys() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("prompt.md"), "---\nmodel: m\n---\n\nWork.\n").unwrap();
    let cases = [
        ("pick: \"{{ hop }}\"\nhop: \"{{ seq.index }}\"\n", "late"),
        ("pick: \"{{ hop }}\"\nhop: \"$(echo codex)\"\n", "shell"),
        ("pick: \"{{ hop }}\"\nhop: \"{{ env.AGENT }}\"\n", "circular"),
        ("pick: codex\nhop: \"{{ seq.index }}\"\n", "static"),
    ];
    for (extra, class) in cases {
        let path = sequence_document(dir.path(), &format!("{extra}unrelated: \"{{{{ seq.index }}}}\"\n"), &[
            json!({ "name": "first", "shell": "echo first" }),
            json!({ "name": "run", "prompt": "prompt.md", "with": { "agent": "{{ pick }}" } }),
        ]);
        let graph = graph(&path);
        let agent = &task(&graph, 1).provider.as_ref().unwrap().agent;
        let matched = match class {
            "late" => matches!(agent, HintState::DecidedAtLaunch { reason: LaunchDecision::LateValue, .. }),
            "shell" => matches!(agent, HintState::DecidedAtLaunch { reason: LaunchDecision::ShellSubstitution, .. }),
            "circular" => matches!(agent, HintState::Circular { variable, .. } if variable == "env.AGENT"),
            _ => matches!(agent, HintState::Static { value, .. } if value == "codex"),
        };
        assert!(matched, "{class}: {agent:?}");
    }
}

/// [`overlay_derived`] agrees with a scan of the whole view, including when
/// the overlay changes what the seed derives.
#[test]
fn overlay_late_keys_match_a_whole_view_scan() {
    let object = |value: Value| value.as_object().cloned().unwrap();
    let full = |view: &SharedFrontmatter| derived_deferred_keys(view.iter(), &sequence_deferred_roots(), &HashSet::new());
    let cases = [
        // No shadowing, and no late overlay key: the overlay alone is scanned.
        (json!({ "a": "{{ seq.index }}", "b": "{{ a }}", "c": "plain", "d": "{{ fm.extra }}" }), json!({ "extra": "literal" })),
        // An overlay key that reads a late seed key is late.
        (json!({ "a": "{{ loop.count }}" }), json!({ "extra": "{{ a }}" })),
        // A late overlay key makes the seed key that reads it late.
        (json!({ "reads": "{{ fm.extra }}", "plain": 1 }), json!({ "extra": "{{ group.name }}" })),
        // A literal overlay value shadows a late seed key, and its readers.
        (json!({ "a": "{{ seq.index }}", "b": "{{ a }}" }), json!({ "a": "fixed" })),
    ];
    for (seed, overlay) in cases {
        let seed = SharedFrontmatter::from(object(seed));
        let overlay = object(overlay);
        let seed_derived = full(&seed);
        let mut view = seed.clone();
        view.extend(overlay.clone());
        assert_eq!(overlay_derived(&seed, &seed_derived, &overlay, &view), full(&view), "{overlay:?}");
    }
}
