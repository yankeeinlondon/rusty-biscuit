---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
recurrence: false
reviewed-by: codex/gpt-6.1-sol
created: 2026-12-14T12:04:27-08:00
spec: 2026-12-05-compose-prompts-only-for-eager-required/spec.md
implemented: false
description: A **fix** review of `2026-12-05-compose-prompts-only-for-eager-required/spec.md`
fix: 2026-12-05-compose-prompts-only-for-eager-required/review-4.md
previous: 2026-12-05-compose-prompts-only-for-eager-required/review-3.md
---

# Review 4

The fix is **production ready** under the specification's readiness rules. R3-F1 is verified fixed across all 18 child rows in the previous repair ledger. No new findings or unresolved earlier findings remain. Seven retained tests crossed five seconds in a focused Linux run; they belong to the previously investigated dry-run group and are reported below without claiming that the full suite is under budget.

## Previous Finding Verification

Read review-3.md and its `Repair` ledger first, then checked review-1.md and review-2.md for earlier open findings and author rulings. There are no `Human rulings` sections or blocked decisions to carry forward. Earlier reviews closed all five review-1 findings and both review-2 findings; their original reproductions remain repaired in the current regression runs. R3-F1 was the only open finding entering this review.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R3-F1 — Dry runs report a certain completion error for a handoff an earlier conditional stop may bypass | R3-F1.1–R3-F1.18, including the repair's additional unprepared-schema case | **verified fixed** | Reran every placement test and the CLI reporting controls. Inspected both route folds, their consumers, and the unchanged exclusions. Two additional live fake-provider probes succeeded with exactly one plain-prompt launch. The complete child inventory appears below. | None. No partial repair or newly found sibling. |

The following verifies every child row. Tests in the Claudine library call the public checked-sequence API; the CLI tests run the actual binary with isolated documents and a compiled fake provider. A stated invariant identifies code that prevents the defect at a clean site.

| Required child | Verification evidence and result |
| --- | --- |
| R3-F1.1 — Root `start` call | `required_property_root_start_call_after_a_possible_stop_is_possible` passes for prep/proxy under both live and dry-run root facts: `summary`, warning, possible, nondecisive, no barrier refusal. |
| R3-F1.2 — Nested sequence `initialize` call | `required_property_nested_sequence_entry_call_after_a_possible_stop_is_possible` passes for both verbs and both inline and referenced containers, selecting `initialize`. |
| R3-F1.3 — Nested sequence `start` call | The same test checks `start` for both verbs and container representations, with the same possible warning. |
| R3-F1.4 — Explicit prompt `initialize` call | `required_property_prompt_entry_call_after_a_possible_stop_is_possible` passes for both verbs in `initialize`. |
| R3-F1.5 — Explicit prompt `start` call | The same test checks `start` for both verbs. |
| R3-F1.6 — Chained target `initialize` call | `required_property_chained_call_after_a_possible_stop_is_possible` passes for both verbs in the intermediate prompt's `initialize`; the intermediate prompt has no finding and the final target has one possible warning. |
| R3-F1.7 — Chained target `start` call | The same test checks `start` for both verbs, preserving uncertainty through the chain. |
| R3-F1.8 — Group-leg prompt `initialize` call | `required_property_group_leg_entry_call_after_a_possible_stop_is_possible` passes for both verbs in `initialize`. |
| R3-F1.9 — Group-leg prompt `start` call | The same test checks `start` for both verbs. |
| R3-F1.10 — Root reporting consumer | Both `required_property_dry_run_root_{prep,proxy}_after_a_possible_stop_is_a_warning` tests pass: exit 1, exactly one `output/required-property` row, `severity: warn`, detail `summary/missing/possible`, located in `needs.md`, with the root subject. |
| R3-F1.11 — Task/chain reporting consumer | `required_property_dry_run_task_call_after_a_possible_stop_is_a_warning` passes with the same grade and detail under task `first`. Invariant: `handoff_rows` publishes each already-graded finding from `CheckedTask::handoffs`; chain and group-leg findings use this same branch, and their public-API tests above assert the grade. |
| R3-F1.12 — Live barrier and execution | Two temporary tests copied the existing live sequence fixture and used `go: true`, `when: "fm.go == true"`, then prep/proxy. Both real CLI runs succeeded, delivered only `Plain.`, recorded one provider launch and `root success`, and never ran the target's blocked handler. Temporary probe code was removed. The library tests also assert no barrier refusal. |
| R3-F1.13 — Certainly stopped control | `required_property_certainly_reached_or_stopped_call_keeps_its_grade` drops the literal-true call entirely. The retained dry-run stopped-prep control exits without a completion error; the live stopped-prep control launches only the plain task and succeeds. |
| R3-F1.14 — Certainly reached controls | The same library control retains a certain error for literal false. `required_property_dry_run_entry_prep_target_is_judged` still exits 2 with a located certain error, and the live entry-prep barrier control refuses before any task launch. |
| R3-F1.15 — Ordinary prompt/direct consumers | Possible-initialization, guarded-task, masked-body, and direct dry-run controls pass. Invariant: the two repair edits affect followed handoff routes, leaving ordinary occurrence constructors intact; `decisive` remains a separate barrier decision. |
| R3-F1.16 — Excluded inventories and enabling gate | Guarded/tolerated-handoff and guarded-entry-prep tests pass. Invariant: `entry_handoffs` follows only top-level literal untolerated prompt calls, and `has_entry_handoff` only enables the walk; it cannot itself refuse. No expansion into group-container events or direct-command recursive previews was introduced. |
| R3-F1.17 — Task guards and container loops | `required_property_guarded_task_keeps_its_finding_but_is_not_decisive` passes. Inspected the `Reach` constructors in `step`, `task`, and nested-container handling: selection/loop uncertainty still weakens the sequence-wide barrier, without indiscriminately changing a task's finding about what happens when it is selected. |
| R3-F1.18 — Chained call after an unprepared schema | `required_property_call_after_a_target_with_an_unprepared_schema_is_possible` passes. Invariant: `handoff` sets the downstream start route to at most `Maybe` when the target declares a schema that could not be prepared; initialize calls retain their earlier position. |

In the Claudine library, [Walk::handoffs_in](claudine/lib/src/composition/sequence/preflight/completion.rs:615) now combines the incoming route with the call's reach. [Walk::handoff](claudine/lib/src/composition/sequence/preflight/completion.rs:648) also weakens the route after an unprepared target schema. [OccurrenceFacts::analyze](claudine/lib/src/composition/sequence/preflight/completion.rs:144) consumes those facts and grades an uncertain route as a possible warning. The Claudine CLI's [handoff_rows](claudine/cli/src/commands/document_check/inputs.rs:319) preserves that grade and typed detail. These changes repair the reported loss of information without adding another evaluator or changing live lifecycle execution.

### Earlier findings remain closed

These are regression checks of previously closed findings, not claims that their broad titles alone prove all possible inputs.

| Earlier finding | Outcome | Current evidence |
| --- | --- | --- |
| R1-F1 — Completion analysis prunes schema alternatives that start can still select | **verified fixed** | Shared discriminant-write and nullable-arm tests, fake-provider union transitions, dry-run, schema CLI, and DMLS controls pass. The analysis collects possibly written keys before selecting alternatives. |
| R1-F2 — Sequence proof ignores shell writers that run before a prompt is read | **verified fixed** | Earlier shell/root-hook writers, serial-group propagation, parallel isolation, root initialization rewrites, body-command controls, and `lifecycle_created_files` tests pass. Unknown effects prevent a decisive refusal. |
| R1-F3 — Inherited key presence overrides the winning document placeholder origin | **verified fixed** | Public launch/placeholder tests, both sequence modes, caller-null controls, origin-classifier tests, and caller-input agreement pass. Winning value provenance still determines document ownership. |
| R1-F4 — Required-property reports lose authored declaration locations | **verified fixed** | Live, sequence, dry-run, schema CLI, and published-host DMLS object/union/reference controls pass. Referenced declarations retain the document reference and related schema location. |
| R1-F5 — The sequence-wide barrier excludes nested bodies and root references | **verified fixed** | Nested body, root whole-file/selected-row, masked-hook, caller-input, handoff, and zero-launch refusal controls pass. Inspected the live barrier's occurrence gate and retry entry. |
| R2-F1 — Sequence proof refuses completion checks that initialization or an earlier stop bypasses | **verified fixed** | Initialization skip/proxy and uncertain-bypass tests pass across prompt, container, handoff, chain, and group placements. A live root whose initialization fell through retains its decisive check. The separate R3-F1 reporting sibling is now also fixed. |
| R2-F2 — Sequence prompt checks judge stale values from before initialization writes | **verified fixed** | Guarded, unguarded, and eager self-rewrite CLI tests pass, preserving the delivered initialized value and caller input. Existing-include and missing-include controls retain the documented read order. |

## Unblocked Findings

None.

## Blocked Findings

None. No decision requires a human-in-the-loop item, and no post-cycle human-review item meets the requested threshold.

## Recurrence

No new finding repeats an earlier defect class. R3-F1's prior recurrence is closed by this verification; it does not make this review's `recurrence` true.

## Verification and coverage

Read the specification, all three earlier reviews and repair inventories, implementation record, affected production paths, tests, topic documentation, and caller-skill summaries. Used the Claudine, Darkmatter, Rust, Rust testing, and Just skills. Execution was non-interactive and used isolated fixtures; no real provider network call or terminal/browser focus change was needed. No work was delegated.

| User-facing requirement | Verification level and evidence |
| --- | --- |
| Both prompt modes collect only absent required eager inputs; supplied values are validated | **L1**, public `prompt_launch_contract` tests and both eager-only PTY collection tests. This checks collection timing rather than a new physical-key or terminal-encoder contract. |
| Defaults, generated exemptions, nested requirements, lower schema layers, and raw JSON Schema preserve their contracts | **L1**, shared launch-layer tests, public preparation tests, and completion controls. |
| Document-authored null placeholders differ from caller nulls, including expressions and nullable union arms | **L1**, public launch and placeholder tests, origin-classifier tests, sequence compose/inline cases, and caller-input controls. |
| The body is composed before `start`; completion sees later live values, and inline sees accepted edits | **L1**, fake-provider runtime tests inspect delivered fallback text, subsequent values, accepted edits, and failure/success routing. |
| Early analysis respects writes, branches, removal, bypasses, recovery, and unresolved targets | **L1**, shared analysis tests, public sequence tests, and fake-provider sessions. The repaired uncertain-call cases now agree with the required warning grade. |
| Sequence-wide refusal precedes the first task; selected tasks, prior producers, groups, bodies, references, prep/proxy targets, and initialization reads agree | **L1**, checked-graph and real CLI tests assert refusal timing, launch counts, rewritten prompt contents, and event ownership. |
| Dry-run exit grades, one completion report per deferred concern, typed detail, and authored locations | **L1**, CLI JSON/stderr tests, including root/task reporting consumers and certain/possible/unreachable controls. |
| Inline exact-token mentions suppress advice without weakening completion | **L1**, shared token tests, fake-provider inline completion, schema CLI, and DMLS controls. |
| `md schema validate` uses the recognized Claudine run view, `--composed` enforces stored completion, and other documents keep existing behavior | **L1**, actual schema CLI runs, assignment and other-host controls, and output-contract conformance. |
| DMLS identifies registered prompts and exposes the code, detail, and declaration locations | **L1**, unpresented language-server sessions and shared registered user-event tests. |
| Shipped prompt input declarations and PR commit/abort/unattended branches preserve their timing | **L1** frozen PR behavior tests, plus source inspection of the migration inventory and the router's report creation before handoff. The existing computed phase/iteration and output-path declarations remain in place. |

L1 is appropriate for these document, schema, and execution contracts. No requirement adds terminal-emulator rendering, OS keyboard encoding, or browser behavior needing L2/L3 evidence. The reviewed test modules are included by declared test targets, the fixture feature is enabled by the canonical recipe, and the tier audit reports zero stranded tests for both areas.

Runs performed on Linux:

| Command / scope | Result |
| --- | --- |
| Claudine `just test-slice 'test(/preflight::required_property_tests::/)'` | 61 passed; none slow. |
| Claudine slice selecting `required_property_dry_run`, `required_property_runtime`, `required_property_sequence`, and `prompt_launch_contract` | 87 passed; none slow. |
| Darkmatter `just test-slice 'test(/^prompt_completion/) \| test(/^prompt_launch/) \| test(/required_property/) \| test(/^lifecycle_created_files/)'` | 153 passed; none slow. |
| Claudine retained `pr_dirty_frozen`, `sequence_initialize_include_preflight`, `sequence_child_inputs_agreement`, placeholder-origin, and both eager-only PTY controls | 32 passed; seven slow tests listed below. |
| Temporary live conditional-stop controls, one test each for prep and proxy | 2 passed, 2.766 / 2.737 seconds; probe code then removed. |
| `just check-tier-coverage claudine darkmatter` | Passed; zero stranded tests. |
| `git diff --check` | Passed. |

That is **335 selected test executions**. These focused runs verify the reviewed behavior; historical full-area and cross-OS counts in the implementation record are not presented as new evidence. Cross-OS proof remains outside this review's readiness decision.

### Input robustness matrix applicability

The change operates on already-parsed frontmatter, effective schemas, lifecycle nodes, and report records. It adds no configuration loader or deserializer, so the configuration-reader matrix does not apply. Inspected the changed paths for defaulted fields, absent/null conflation, silent element filtering, and discarded parse errors. Conservative analysis fallbacks leave separate grammar/schema diagnostics intact; the launch placeholder's origin rule has its own public-result tests. The warning-record output union is a writer contract and its CLI conformance test passes.

### Reported slow tests

No new slow-test finding is raised. The seven current threshold crossings below are retained caller-input tests in the already reported sequence/dry-run group. The implementation log records two shared investigations: locating default-plan compilation cost, then checking apparent duplicate compilation and finding that it builds a distinct launch projection. No third optimization attempt or full-package timing run was performed. A focused slice is not an alone or full-package measurement; missing historical per-test figures are stated as such.

All seven current cases use the `sequence_child_inputs_agreement::` module in `claudine-cli::l1` on **Linux**.

| Test suffix | Before / historical measurements | This review's slice time | Attempts and measurement limits |
| --- | --- | --- | --- |
| `a_document_authored_blacklisted_runner_outranks_an_inherited_approved_one` | Individual alone/package pair not recorded | **5.024 s** | Previously investigated shared group; no new alone/package pair. |
| `a_document_authored_target_outranks_an_inherited_missing_one` | Individual alone/package pair not recorded | **5.036 s** | Same. |
| `a_document_authored_runner_outranks_an_inherited_blacklisted_one` | Individual alone/package pair not recorded | **5.300 s** | Same. |
| `a_required_property_nothing_supplies_is_missing_on_both_runs` | Individual alone/package pair not recorded | **5.100 s** | Same. |
| `a_required_property_only_a_later_row_writes_is_deferred_to_its_turn` | Individual alone/package pair not recorded | **5.091 s** | Same. |
| `a_later_valid_write_reaches_the_document_over_the_authored_value` | Earlier package group 5.0–5.7 s; review-3 slice 5.414 s | **5.318 s** | Same; earlier range is a group measurement. |
| `a_dry_run_fires_no_lifecycle_event` | Review-3 slice 5.386 s; individual alone/package pair not recorded | **5.550 s** | Same. |

Previously reported cases remain reported even when this review did not remeasure them or its narrower selection stayed below five seconds:

| Test / group | OS | Earlier / latest reported evidence | Attempts and limits |
| --- | --- | --- | --- |
| `required_property_dry_run::required_property_dry_run_task_initialize_set_matches_the_live_refusal` | Linux | Alone 4.2–4.4 s, package 5.1 s; review-3 slice 5.069 s | Shared investigations above; under 5 s in this review's selected run. |
| `dry_run_launch_values::task_timeout::{literal_step_timeout, absent_timeout_launches, defaulted_timeout}` | Linux | Review-3 slice 5.005 / 5.418 / 5.444 s; earlier individual alone/package figures missing | Same shared cause; not remeasured here. |
| `sequence_child_inputs_agreement::an_inherited_target_resolves_beside_the_sequence` | Linux | Review-3 slice 5.434 s; earlier individual pair missing | Same shared cause; under 5 s in this selected run. |
| `dry_run_launch_values::task_timeout::{its_own_initialize_deleting_the_timeout_keeps_the_conflict, interpolated_timeout}` | Linux | Prior package 5.15 / 5.73 s; focused about 4.4 s; review-3 slice 4.648 / 4.591 s | Previously reported; not remeasured here. |
| `dry_run_body_mode::standalone_task_group_conflict_precedes_competing_group` | Linux | Alone 8.3 → 8.5 s; package 10.2 s, later package figure missing | Both default-plan investigations recorded; no third attempt. |
| `dry_run_task_turn_writes::a_child_of_a_task_file_sequence_reads_its_entry_events::success` | Linux | Alone 7.2 s, package 9.7 s; earlier alone and later package figures missing | Same two investigations. |
| `dry_run_body_mode::{selected_nested_body_defers_ordinary_inputs, empty_leg_name_cannot_register}` | Linux | First: alone 5.06 s / package 5.67 s. Second: alone 4.87 → 4.67 s / package 6.1 s / later module 5.28 s | Shared investigation and recorded passive-derivation optimization; later exact package pairs missing. |
| `shared_type_validation_baseline::shipped_routes::standalone_task` | Linux | Package 7.5 s; individual alone/later pair missing | Included in the recorded shared investigation. |
| DMLS `registered_error_codes::container_events::reads::task_file`, `claudine_task_guards::{task_guards_leave_data_when_untyped, task_guards_check_pid_arguments, task_guards_inline_sequence, task_guards_nested_lifecycle, task_guards_root_flow}`, `lifecycle_host_profile::resume_pacing::a_malformed_resume_delay_is_flagged_at_its_delay_key` | Linux | Reported startup group: alone 4.0–4.5 s, package 5.1–5.8 s; exact pairs not retained for every name | Pre-existing group; the PID test was split with assertions preserved. This review's Darkmatter slice has no slow cases. |
| Prior split required-property declaration, entry-prep, and union-transition cases | Linux / Windows | Review-2/3 record Linux predecessor 5.45 s, successors 0.9–1.2 s; Windows predecessors 6.8 / 8.8 / 5.26 s, reported split entry-prep 4.0–4.4 s and union-transition 2.5/2.7 s | Recorded split attempts; no Windows measurements here. |
| `required_property_dry_run::required_property_dry_run_earlier_shell_task_is_no_certain_error` | Windows | Prior package 7.9 s, focused 4.2 s | Previously reported; not remeasured here. |
| Remaining Claudine and cross-OS slow groups | Linux / Windows / WSL2 / macOS | Review-3 repair reports 454 slow Claudine tests in its full run; implementation's earlier cross-OS CLI counts were 2,342 / 2,150 / 120 | Historical group reports, not individually measured here. Missing names and before/after figures remain record limitations, not new findings. |

The previous repair also records splitting its root prep/proxy CLI test: the combined case took 4.57 s in its package run, and the split cases took 2.0–2.3 s. Neither new CLI case crossed five seconds in this review. Removed temporary probes from earlier reviews are historical measurements, not remaining tests.

## Implementation record corrections

Corrected three stale current statements in `implementation-log.md`: the conditional-stop report is now repaired; supporting-alternative diagnostic placement is already implemented; and `md schema validate` already supplies the reference line and related schema declaration. Added a dated **2026-12-14** note with the source and runtime verification. Earlier dated observations remain historical records. These corrections are neither findings nor human-review items.

The previous review now links to this one through `next`; its `implemented` and `implemented-by` claims remain unchanged. The specification was not edited. Temporary probe source changes were removed.
