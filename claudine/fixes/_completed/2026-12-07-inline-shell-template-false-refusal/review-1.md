---
$schema: feature-review.yaml
ready: false
findings:
    - id: R1-F1
      priority: low
      description: Reread documentation incorrectly requires shape approval for every command
      result: fixed
human-review: false
human-in-the-loop: null
has-blocked-findings: false
blocked: false
reviewed-by: codex/gpt-6.1-sol
recurrence: false
created: 2026-12-08T12:32:36-08:00
spec: 2026-12-07-inline-shell-template-false-refusal/spec.md
implemented: true
description: "A **fix** review of `2026-12-07-inline-shell-template-false-refusal/spec.md`"
fix: 2026-12-07-inline-shell-template-false-refusal/review-1.md
next: 2026-12-07-inline-shell-template-false-refusal/review-2.md
implemented-by: claude/opus
repaired-on: "2026-12-08T12:41:01-08:00"
---

# Review 1: Inline shell template false refusal

The runtime correction meets the acceptance criteria checked in this review.
The fix is not production ready because one new documentation passage
contradicts the approval behavior the spec preserves. Its repair needs only
a wording and diagram change. No finding needs an author decision.

## Findings

### R1-F1 — Reread documentation incorrectly requires shape approval for every command (low)

**Authority: spec.** The design requires refusal when there is “no recorded
approval for an eligible execution mode” and says to “Keep exact approvals
tied to the resolved text they covered.” The new
[reread explanation](claudine/docs/topics/pre-flight-checks.md#which-document-types-a-placeholder)
instead says, at line 879, “Each command it finds must have a shape that was
approved before the first task.” Its diagram at line 884 also makes shape
approval the only passing branch. A shape is the command's text together
with the types of its placeholders; it is one approval mode, not the only
one available to a first-position command.

**Reproduction:** use the spec's two-file example, remove the root's `first`
task so `nested` is first, and save only
`exact echo inner <absolute path of input.md>`. Run
`claudine sequence root.yaml input=input.md` without `--yolo`. The worktree
binary exits `0` and prints the resolved inner command's output. Both nested
container rereads succeed without a saved template rule. Reading the
[approval recording](claudine/lib/src/composition/preflight.rs#L435) confirms
that this case records exact bytes, not a template approval; the
[candidate check](darkmatter/lib/src/markdown/compose/shell_expansion/template/candidate.rs#L244)
accepts those bytes when the execution mode permits them.

**Smallest repair:** say that reread requires an already recorded approval
for an eligible mode, and change the diagram's decision to match. Explain
that later tasks and late-value templates require shape approval, while an
eligible first-position command can retain exact approval for its resolved
text. Keep the existing authored-text check and closed approval boundary.
Do not change execution or add another approval layer to match the prose.
The earlier first/later-position explanation and the caller skill already
preserve that distinction; the incorrect sentence and diagram are together
in this new subsection.

## Acceptance criteria and verification

All requirements concern file reads, command approval, argument passing, or
execution order. L1 in-process and subprocess tests are appropriate; none
requires terminal rendering or keyboard evidence at L2 or L3.

| Spec criterion | Evidence checked | Level and result |
| --- | --- | --- |
| 1: unchanged two-file reproduction runs | Built the worktree `claudine` binary and ran the exact reproduction from its `reproduction/` directory with an isolated home. Exit `0`, `first`, resolved absolute input path, and `2 succeeded, 0 failed`. Output comparison accounts for terminal line wrapping. | L1 subprocess: passed |
| 2: initial discovery and rereads agree | `shell_schema_owner_initial_and_reread_agree`, skipped predecessor, lifecycle shell, inline group, inline/extracted equivalence, schema reference beside its owner, data rows, task/group files, Markdown events, and root whole-document reference. The comparisons assert `file`, identical shapes, and authorization by the launch approval. | L1 library: passed |
| 3: CLI wiring, typed and broad rules, exact-only restriction for later tasks | Native recorder tests `shell_schema_owner_yolo` and `shell_schema_owner_saved_file` assert the first invocation, then the inner invocation with a path containing spaces as one argument. Library tests prove the broad `string` rule records `file`, and exact-only rules cannot approve the later template. The log records representative failures before correction. | L1 library and subprocess: passed |
| 4: edited commands and declarations remain refused | Runtime tests rewrite the referenced document after task one, then assert `shell/failed`, `approval_closed`, no runner invocation, no `start` sentinel, and no committed output. The group test separately rewrites an external schema file. Existing new-command, new-template, new-prompt, frozen-children, and retry regressions also passed. | L1 library: passed |
| 5: dry run is passive and uses the declared type | Library candidate assertion finds `file`. Native recorder dry run launches nothing. The exact reproduction's `--dry-run --json` exits `0` with `success`, zero errors, zero warnings, and two informational findings. | L1 library and subprocess: passed |
| 6: cause, before/after evidence, full checks | The implementation log identifies the former scan-root restriction, records failing baselines and corrected results, and records `just test --no-fail-fast` with 17,134 executed tests passing, 16 skipped, no Linux test at five seconds, and `just lint` clean. | Implementation evidence inspected; focused checks repeated below |

Review commands in `claudine/`:

- `just test-slice 'test(/shell_schema_owner_/) | test(/group_freshness::/) | test(/prepared_shell_values_tests::/) | test(/referenced_owner_schema::/)'`: 44 passed.
- A slice anchored to the library's `nested_source`, `scaling_tests`, `scope_site_conformance`, and `group_preparation_contract` modules: 51 passed. This included refusal before group start, retry rereads, and unchanged-file parse reuse.
- `just test-slice 'test(/^composition::sequence::task::tests::nested_sequences::/) | test(/^harness::shell::tests::/)'`: 28 passed, including frozen children, blacklist, exclusions, and closed approval checks.
- `just check-tier-coverage claudine` from the repository root: zero stranded tests. The new CLI file is declared by its consolidated L1 target; the library tests are compiled modules. All 21 new `shell_schema_owner_` tests executed.
- `cargo build --locked --color=never -p claudine-cli --bin claudine --message-format=json-render-diagnostics`: passed; direct probes used the executable named by its compiler artifact.

All 123 tests executed during review passed; none reached five seconds.
Three broader slice selections were refused by the recipe's 200-test limit
before executing tests and were replaced by the bounded selections above.
The full suite and lint were not repeated: their results are recorded in the
implementation log, and this review changes no runtime or test code.

The Input Robustness Matrix does not apply. This change selects the owning
document for an existing schema reader and records its dependencies; it adds
or changes no configuration parser, deserializer, or field validator.

## Implementation decisions (informational)

Two agents independently read the spec and implementation log in parallel.
The spec has no separate bounded-autonomy decision section. It explicitly
permits schema reuse where freshness allows and the cheapest boundary for
the broad-rule and exact-only tests. The following decisions need no human
approval or later reaffirmation:

- **Failing baseline phase:** leaving 14 regressions failing and unignored
  at the end of Phase 1 preserved the requested before/after evidence. The
  production correction landed in Phase 2 and all new regressions now pass.
- **Stronger assertions:** both container `start` sentinels, refused-command
  text, unchanged-source control, a decoy schema beside the root, and a
  group-source-change assertion protect the stated behavior without changing
  its contract.
- **Test access and layout:** the local permissions wrapper avoids widening
  an unrelated private fixture; a test-only candidate field exposes passive
  typing. Direct checker and fixture construction accommodate the two-file
  layout. Nested preparation reads placement from the frozen task, and the
  standalone shell leaf appropriately has no container reread.
- **Ownership representation:** a separate document owner, carried through
  the hidden public task field and restored on rereads, keeps schema typing
  independent of value origins. The plan prescribed this representation.
  Sharing a prepared schema once per owner per walk, including unsuccessful
  lookups, satisfies the prohibition on parsing once per shell site.
- **Dependency freshness:** schema bytes are captured while the schema is
  read. Missing captured bytes force another group preparation rather than
  recording a second live read that might disagree with the prepared schema.
  Passive checks use their shared file observation. This preserves the
  existing approval boundary.
- **Scope controls:** standalone task files, group files, and catalog groups
  retain `string` placeholders. Selected data rows retain the enclosing
  sequence's declaration. Whole-sequence root references use the referenced
  document's declaration. These implement the plan's boundaries; the added
  group-file, Markdown-event, and root-reference tests clarify them.
- **Fixture lifetime:** retaining the temporary directory until the recorded
  path has been checked fixes the test without weakening its assertion.
- **Documentation example:** declaring `string` in the root and `file` in
  the referenced document makes the governing declaration visible. This
  remains within the spec. Publishing the caller skill into a temporary
  destination verifies composition without replacing installed skills.
- **Slow-test splits:** splitting two multi-scenario CLI tests preserves all
  assertions and addresses their measured macOS duration. These are
  reversible test changes, not new product behavior.
- **Verification scope and remaining diagnostics:** earlier postponements
  of production changes, documentation, reproduction, and cross-OS checks
  were completed in later phases. The oversized dependent slice was replaced
  by the full area run. No required feature work remains deferred. Further
  Windows/WSL performance work and diagnosis of the unrelated macOS exit-137
  failure were left undone after the measurements reported below. Three
  isolated macOS passes establish that the failure did not reproduce alone;
  they do not establish why the process was killed.

The eight entries explicitly flagged in `decisions-for-review` are all
covered above. None requires an author ruling, and none warrants an
after-cycle human-review item.

### Reported slow tests

These are carried from the implementation log, not newly measured by this
review. Cross-OS evidence is not a readiness gate for this review.

- **Windows:** the final CLI package run reported 629 tests at or above five
  seconds, versus 680 in Phase 2; the library had none. The new
  `sequence_shell_templates::shell_schema_owner_saved_file` took 5.144 s in
  the final package run and 2.436 s alone. Its final package-run siblings
  `shell_schema_owner_yolo` and `shell_schema_owner_passive_cli` took 3.0 s
  and 2.0 s. Phase 2 measured five slow CLI tests alone at 2.6–4.4 s but
  changed nothing: this is diagnosis, not a completed optimization attempt.
  Named measurements include `context_command::context_values_exits_zero_and_produces_stdout`
  (5.220 s package, 2.610 s alone),
  `argv_normalization::the_output_refusal_precedes_configuration_in_every_spelling_and_position`
  (9.677 s, 4.309 s), and
  `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does`
  (8.722 s, 4.359 s). The final run also reports
  `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`
  at 15.7 s and
  `dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::start::unrelated`
  at 12.1 s; isolated figures are not recorded for these two. The log points
  to the rig's `slow-tests.jsonl` for the remaining names. No second
  optimization attempt is recorded.
- **WSL:** the final CLI run reported 1,110 slow tests, versus 1,119 in
  Phase 2; the library had none. The same body-mode test named above took
  18.3 s. The new saved-file test took 1.5 s in the package run. No isolated
  WSL measurements or optimization changes are recorded; the complete list
  remains in the rig's `slow-tests.jsonl`. Process contention is a suspected
  shared cause, not a demonstrated cause for every listed test.
- **macOS:** Phase 2 recorded
  `guarded_shell_values::a_false_task_guard_does_not_fail_the_late_value_barrier`
  at 5.014 s in-package and 3.033 s alone, and
  `loop_break::breaks_from_finalize_and_the_gate_clean_up_exactly_once`
  at 5.098 s and 2.922 s. One change split their scenarios, keeping all
  assertions; the resulting tests took 2.3–2.5 s alone on macOS and
  1.4–1.6 s on Linux. The final macOS package run reported no slow tests,
  though individual post-split package times are not recorded. That run had
  one unrelated failure,
  `dry_run_launch_values::durations::a_step_warning_below_its_step_timeout_launches`:
  its fake provider exited 137 before recording a launch. It passed three
  isolated reruns at about 1.3 s. The kill's cause remains unknown.

## Implementation record correction

The Phase 2 and Phase 3 closing sentences claimed no Linux tests were
skipped, while their full-suite summaries each reported 16 skips. Those two
sentences were corrected in place, with a dated explanation and verification
basis in the implementation log. This is a record correction, not a finding.
The spec was not edited.

There are no previous review findings to carry forward. R1-F1 is new and
unblocked; recurrence is false.

## Repair

> **started at:** 2026-12-08T12:41:01-08:00

### Finding Ledger

| ID      | Finding or required instance/consumer and expected result | Disposition | Verification evidence or blocker |
| ------- | --------------------------------------------------------- | ----------- | -------------------------------- |
| R1-F1   | Reread documentation incorrectly requires shape approval for every command. **Class:** text describing the container-start reread, or the closed approval boundary, that states or implies a shape approval is the only passing mode for every command, omitting that an eligible first-position command passes on its recorded exact approval. Sweep: case-insensitive grep for `reread\|re-read\|read again\|approval closed\|approval_closed\|approved before\|shape that was approved\|re-audit\|just-in-time\|approved shape\|nobody approved\|new shape` over the five changed doc and skill files (91 matching lines) and over `claudine/lib/src/composition` plus Darkmatter's `template/candidate.rs` (205 lines, 107 in comments) | fixed | Every child row is fixed or clean. Sweep result: 5 sites repaired (R1-F1.1 to R1-F1.5), 4 groups of sibling sites checked clean. No code or test changed, so the reviewer's reproduction (exact-only rule, `nested` first, exit `0`) still describes the build and now matches the page. `grep -rn "shape that was approved\|shape approved"` over `claudine/docs` (without `docs/research`), `claudine/README.md`, and the repo skill returns nothing |
| R1-F1.1 | `claudine/docs/topics/pre-flight-checks.md`, "The same type on every read" sentence: must require an approval already recorded for an eligible mode, not a shape for every command | fixed | The sentence now reads "Each command it finds must already be covered by an approval recorded before the first task", then says a later task's command and any late-value command is covered only by its shape, while a first-task command approved as its exact resolved text stays covered by that approval and needs no shape rule. It links the page's own `#the-first-task-and-later-tasks` heading (present at line 766). The authored-text check and "it never approves anything new" are unchanged |
| R1-F1.2 | Same subsection's Mermaid diagram: the decision must match the corrected sentence | fixed | Decision node relabeled "covered by an approval recorded before the first task: its shape, or a first-task command's exact text?"; same single decision and the same two outcomes. No Mermaid CLI is installed on this host and `md render` passes diagram source through unparsed, so the label was checked by reading: plain words and `<br/>` only, like the neighboring nodes |
| R1-F1.3 | Same subsection, "An unchanged document therefore always passes …" paragraph: its third refusal trigger ("the same text has a new shape") must be scoped to a command approved by its shape, since it follows from the corrected premise | fixed | Third trigger now reads "or, for a command approved by its shape, changes a declaration so that the same text has a new shape". The `inner` example is kept: `inner` is a later task, so its approval is a shape. Decision: scoped the clause instead of adding an exact-approval example, because a declaration edit cannot change resolved bytes that an exact approval covers, and the smallest change removes the implication |
| R1-F1.4 | `claudine/docs/topics/flow-control/sequences.md`, Phase 2 reread paragraph: "a command's approved shape" presumes every reread command has a shape approval; must name the shape as the one a command was approved by | fixed | "a command's approved shape" replaced by "the shape a command was approved by"; nothing else in the paragraph changed |
| R1-F1.5 | `claudine/docs/use-skills/use-claudine/sequences.md`: "adds a command or changes a command's shape" is narrower than the canonical page, which also refuses changed text; must agree with it, and the skill must still compose | fixed | Now "when the edit adds a command, or changes a command's text or shape", agreeing with the canonical page. `just publish-skills "$(mktemp -d)"` from `claudine/` exited `0` and the composed `use-claudine/sequences.md` carries the sentence with `{{ string }}` published intact. The installed copy under the home directory was not replaced; the author's next `just publish-skills` installs it |
| R1-F1.6 | `pre-flight-checks.md` sibling statements: first/later task bullets, the "prove membership" sentence, the later-task `inner` example and its rules, "Approval remains closed across rereads" | clean | Each statement either names both modes or is scoped to a later task: the first-task bullet offers "both exact and shape approval" and the later-task bullet says shape only; "prove membership in the upfront approval set before executing the current bytes or filling the current shape" names both; `inner` is introduced as "a later task, so it is approved by its shape"; "Approval remains closed across rereads, retries, and proxy handoffs" names no mode |
| R1-F1.7 | `sequences.md` sibling statements: "a command, template, or prompt document the reread introduces", the Phase 2 opening, the group example | clean | "a command, template, or prompt document the reread introduces is refused" covers both modes; the Phase 2 opening names no mode; in the group example `checks` is the second root task, so its shape-only approval and refusal are correct |
| R1-F1.8 | `.claude/skills/claudine/SKILL.md` and `claudine/README.md` statements about reread and shape approval | clean | Repo skill: "a reread projects the same shape the audit approved" describes how the owning schema is restored for typing, not what passes, and its approval summary says "First-task commands with known values support exact or shape approval". README: "Later sequence tasks with placeholders require shape approval" is scoped to later tasks. The repair subagent raised the first sentence again; it was already swept here and stays clean for the same reason |
| R1-F1.9 | Code comments on the reread path: `verify_nested_graph` and callers, `prepare_nested_sequence`, `owner_schema`, Darkmatter's candidate check, and the new regression tests' comments | clean | No comment claims shape-only approval for every command. `verify_nested_graph` has no doc comment and its messages distinguish "introduced a command" from "introduced a template"; the candidate check's comment says "its resolved bytes when it may run as resolved bytes, otherwise (or additionally) its shape"; `prepare_nested_sequence` speaks of "every executable command"; the remaining shape wording is scoped to later tasks or describes fixtures whose inner task is a later task |

> **inventory complete:** 10 rows

### Outcome

**Complete.** Elapsed: about 17 minutes (12:41 to 12:58 PST), most of it the
full test run.

Parent findings: 1 total = 1 fixed + 0 already fixed + 0 blocked +
0 unresolved + 0 disputed. No finding or child row is open.

The repair changes documentation only: no runtime code, test, or error
contract changed. None of the cross-OS criteria applies (no path, file-system,
process, or terminal change; no compared text; no OS-specific code; no package
changed), so verification stayed on Linux.

Final verification, run in `claudine/` after the last edit:

- `just test`: 17,134 tests run, 17,134 passed, 16 skipped, exit `0`. No test
  reached five seconds.
- `just lint`: exit `0`.
- `just publish-skills "$(mktemp -d)"`: exit `0`; the caller skill composes.
