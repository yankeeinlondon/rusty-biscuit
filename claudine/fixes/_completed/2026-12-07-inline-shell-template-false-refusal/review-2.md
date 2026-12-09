---
$schema: feature-review.yaml
ready: true
findings: []
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-08T12:57:50-08:00
spec: 2026-12-07-inline-shell-template-false-refusal/spec.md
implemented: false
description: "A **fix** review of `2026-12-07-inline-shell-template-false-refusal/spec.md`"
fix: 2026-12-07-inline-shell-template-false-refusal/review-2.md
previous: 2026-12-07-inline-shell-template-false-refusal/review-1.md
---

# Review 2: Inline shell template false refusal

The fix is production ready. The previous documentation finding is verified
fixed across all nine required instances. No new finding or author decision
is needed.

## Previous Finding Verification

Review 1 contains one finding and no human rulings. Its repair changes
documentation only. The table below verifies every child row of its Finding
Ledger against the current files; the repair's completion flags were not
used as evidence.

| Finding ID and title | Required instances | Outcome | Verification evidence | What remains |
| --- | --- | --- | --- | --- |
| R1-F1 — Reread documentation incorrectly requires shape approval for every command | R1-F1.1 through R1-F1.9 | verified fixed | All nine instances checked below. A fresh CLI run with only an exact rule for the resolved inner command succeeds when the nested task is first. The same rule cannot approve the later task. | Nothing |
| R1-F1.1 — Reread approval sentence | `pre-flight-checks.md`, “The same type on every read” | verified fixed | The sentence requires an approval recorded before the first task, then explicitly distinguishes shape approval for later/late-value commands from exact approval for eligible first-task commands. The linked first/later-task heading exists. Both branches match the direct CLI probes. | Nothing |
| R1-F1.2 — Reread diagram | Mermaid decision in the same subsection | verified fixed | The decision now offers the recorded shape or a first-task command's exact text. Both outcomes match the prose and the CLI results. Diagram source inspected; rendered layout was not tested. | Nothing |
| R1-F1.3 — Changed-declaration refusal paragraph | Paragraph immediately after the diagram | verified fixed | A changed declaration is a refusal trigger specifically “for a command approved by its shape.” The example remains a later task. The declaration-edit runtime regression passes. | Nothing |
| R1-F1.4 — Sequence reread summary | `flow-control/sequences.md`, Phase 2 | verified fixed | It now refers to “the shape a command was approved by,” rather than assuming every command has shape approval. Its link points to the corrected canonical explanation. | Nothing |
| R1-F1.5 — Caller skill refusal summary | `docs/use-skills/use-claudine/sequences.md` | verified fixed | The summary includes added commands and changed command text or shape. Publishing to a temporary destination exits `0`; the published file retains this sentence, `shell/failed`, and the literal broad `{{ string }}` rule. | Nothing |
| R1-F1.6 — Canonical page sibling statements | First/later-task bullets, membership check, inner-command example, closed approval across rereads | verified fixed | Read each statement. First-task commands offer both modes; shape-only statements are scoped to later tasks or late values. The membership and closed-boundary statements do not exclude exact approval. | Nothing |
| R1-F1.7 — Sequence page sibling statements | Introduced commands/templates/prompt targets, Phase 2 opening, group example | verified fixed | No statement makes shape approval universal. The group's schema-edit example is a second root task and correctly requires shape approval. Group refusal and frozen-children regressions pass. | Nothing |
| R1-F1.8 — Repo skill and README | Reread and approval-mode explanations | verified fixed | The repo skill's shape statement describes consistent typing; its approval summary expressly allows exact or shape approval for known first-task values. The README's shape-only statement is limited to later tasks with placeholders. | Nothing |
| R1-F1.9 — Code and test comments | Nested verification/preparation, owner lookup, Darkmatter candidate authorization, new regression comments | verified fixed | Read the relevant comments and conditions. Claudine's nested verifier checks authored membership and candidate authorization. Darkmatter's `ShellCandidate::authorized_by` permits eligible resolved bytes or the recorded shape. Test comments describing shape-only execution concern later tasks. | Nothing |

The code paths supporting the repaired explanation are Claudine's
[approval recording](claudine/lib/src/composition/preflight.rs),
[nested verification](claudine/lib/src/composition/sequence/task/sequence.rs),
and Darkmatter's
[candidate authorization](darkmatter/lib/src/markdown/compose/shell_expansion/template/candidate.rs).

## Unblocked Findings

None.

## Blocked Findings

None.

## Spec Review and Verification

Reviewed the specification, plan, implementation log, runtime commit
`348525db7`, current documentation changes, and the previous review and repair
ledger. The review covered schema-owner transitions through whole YAML and
Markdown documents, inline containers, selected data rows, task/group files,
and catalog groups; owner restoration on nested preparation, deferred calls,
proxy targets, and lifecycle collection; schema reuse and dependency capture;
and the downstream reread authorization and group freshness decisions.

The implementation keeps the schema owner separate from the source of live
values. A walk prepares an owner's declaration once and records its schema
dependencies, while a fresh nested walk can observe an edited declaration.
The reread still requires authored membership and an already recorded
approval. No weakening of the closed approval boundary was found.

Every user-facing requirement here concerns command admission, file reads,
arguments, or execution order. L1 in-process tests and isolated subprocesses
are the appropriate level. The spec makes no terminal-rendering or keyboard
promise requiring L2 or L3.

| Spec acceptance criterion | Verification and strongest level | Result |
| --- | --- | --- |
| 1: unchanged two-file sequence runs | Built the worktree binary and ran a temporary copy of the reproduction with an isolated home. `--yolo` exits `0` and prints the inner command with the resolved absolute input path. The native-recorder CLI regression separately asserts first-then-inner invocation order. L1 subprocess. | Passed |
| 2: initial and reread candidates agree on the declared type and authorization | Ran all `shell_schema_owner_` regressions, including skipped predecessor, inline lifecycle, group, inline/extracted equivalence, schema reference beside its owner, selected data rows, standalone files, Markdown events, and root reference. Assertions compare `file` types, shapes, and authorization across the initial and nested walks. L1 library. | Passed |
| 3: native CLI regression and saved rules | Native-recorder tests assert the resolved path containing spaces arrives as one argument. Direct CLI probes also pass with a saved `file` rule and broad `string` rule; an exact-only rule for the later command fails before either task runs. Library coverage checks the broad rule records the declared `file` shape. The implementation log preserves representative failing baselines before the correction. L1 library and subprocess. | Passed |
| 4: source edits stay refused before container start | Runtime tests edit the command or declaration after task one, asserting `shell/failed`, `approval_closed`, no inner runner call, no start sentinel, and no output publication. Group schema-only edits, new child/event commands and templates, new prompt targets, frozen children, retries, and freshness controls also pass. L1 library. | Passed |
| 5: passive dry run and declared type | The library test asserts the dry-run candidate's `file` type. The recorder dry-run test proves nothing launches. The direct CLI probe exits `0` with `success`, zero errors, zero warnings, and two informational diagnostics. L1 library and subprocess. | Passed |
| 6: cause, baseline evidence, area test and lint gates | Inspected the logged scan-root mismatch, failing baselines, corrected results, and final `just test`/`just lint` evidence. Review 1's repair records 17,134 executed tests passing, 16 skipped, no Linux slow tests, and lint exit `0`. Focused review runs independently repeat the affected behavior below. | Satisfied |

### Commands run for this review

Three canonical slices ran in `claudine/`:

- `just test-slice 'test(/shell_schema_owner_/) | test(/group_freshness::/) | test(/referenced_owner_schema::/)'`: **32 passed**, including all 21 new regressions.
- A slice selecting `scaling_tests`, `nested_sequences`, and `harness::shell::tests`: **42 passed**, including frozen children, blacklist, exclusions, approval closure, and work counters.
- A slice selecting `task::tests::nested_source`, `preflight::tests::scope_site_conformance`, and `task::tests::group_preparation_contract`: **37 passed**, including parse reuse, guard scope, source-edit refusals, and retry rereads.

All **111 executed tests passed** on Linux; none reached five seconds.
The recipe's skipped counts describe tests outside each selected slice.
The second command also named three module paths that selected no tests;
the third command used their correct paths and executed them.

Additional checks:

- `just check-tier-coverage claudine` from the root: **zero stranded tests**.
  The recorder tests are declared in the consolidated CLI L1 target, and
  `test-fixtures` is enabled by its recipe and CI metadata. The library
  regression modules are declared and executed.
- `cargo build --locked --color=never -p claudine-cli --bin claudine --message-format=json-render-diagnostics`:
  **passed**. Direct probes used the executable named by the build artifact.
- Six isolated CLI probes: original layout under `--yolo`, typed rule,
  broad rule, later-task exact-only refusal, first-task exact-only success,
  and passive JSON dry run. **All matched the expected outcomes.**
- `just publish-skills <temporary destination>` in `claudine/`: **passed**.
  Inspected the resulting `use-claudine/sequences.md` for retained template
  examples and the repaired refusal summary.

The full area suite and lint were not repeated: the preceding repair ran
both after its documentation edits, and this review changes no source or
test behavior. No new issue justified another full run.

The Input Robustness Matrix does not apply. This fix selects an owning
document for an existing schema reader and tracks its dependencies; it adds
or changes no configuration parser, deserializer, or field validator.

### Reported slow tests

The following reports are carried from the implementation log and Review 1;
they were not measured again here and are not new readiness findings.

- **Windows:** the final CLI run reported 629 tests at or above five seconds
  (680 in Phase 2), with none in the library. The new
  `sequence_shell_templates::shell_schema_owner_saved_file` took **5.144 s
  in-package / 2.436 s alone**; its yolo and passive siblings took 3.0 s and
  2.0 s in-package. Other recorded package/alone pairs are
  `context_command::context_values_exits_zero_and_produces_stdout`
  (**5.220 / 2.610 s**),
  `argv_normalization::the_output_refusal_precedes_configuration_in_every_spelling_and_position`
  (**9.677 / 4.309 s**), and
  `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does`
  (**8.722 / 4.359 s**). The final run also records
  `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`
  at **15.7 s**, and
  `dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::start::unrelated`
  at **12.1 s**, with no isolated figures for those two. The recorded work
  measured tests alone but changed nothing; it was diagnosis rather than an
  optimization attempt. No second optimization attempt is recorded. Other
  names remain in the rig's `slow-tests.jsonl`.
- **WSL2:** the final CLI run reported **1,110** slow tests (1,119 in
  Phase 2), with none in the library. The same body-mode test took **18.3 s**
  in-package; the new saved-file test took **1.5 s**. Isolated measurements
  and optimization changes are not recorded. The rig's `slow-tests.jsonl`
  contains the remaining names. Shared process contention is a suspected
  cause, not proof of the cause for every test.
- **macOS:** Phase 2 measured
  `guarded_shell_values::a_false_task_guard_does_not_fail_the_late_value_barrier`
  at **5.014 s in-package / 3.033 s alone**, and
  `loop_break::breaks_from_finalize_and_the_gate_clean_up_exactly_once`
  at **5.098 / 2.922 s**. One repair split each test's scenarios while
  preserving assertions. The resulting tests took **2.3–2.5 s alone** on
  macOS and **1.4–1.6 s alone** on Linux. The final macOS package run reported
  no slow tests; individual post-split package times are not recorded. Its
  unrelated failure,
  `dry_run_launch_values::durations::a_step_warning_below_its_step_timeout_launches`,
  involved a provider exit `137` and passed three isolated reruns at about
  **1.3 s**. The cause of that kill remains unknown.

## Implementation Record

No additional statement in the implementation log was verified false during
this review, so no further correction was needed. Review 1's dated correction
of the Linux skip counts remains accurate. The spec was not edited, and
Review 1's `implemented` and `implemented-by` claims were preserved.

## Recurrence

No recurring finding or newly discovered sibling. R1-F1 is fully repaired;
there is no remaining defect to carry forward.
