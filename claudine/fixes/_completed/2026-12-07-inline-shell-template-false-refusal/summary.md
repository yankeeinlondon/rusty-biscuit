---
spec: "2026-12-07-inline-shell-template-false-refusal/spec.md"
created: "2026-12-08T13:03:00-08:00"
written-by: "claude/opus"
---

# Summary: Inline shell template false refusal

## What was built

A sequence no longer refuses an unchanged shell command as "first appeared
after sequence approval closed". Claudine now types a shell placeholder from
the `$schema` of the sequence document the command is written in, and it does
so identically in the upfront approval pass, the dry run, and the reread that
happens when a nested container starts. Before, only a pass that started in
the referenced file found its declaration; the other passes fell back to
`string`, so the approved shape and the reread shape differed.

What a user now has:

- The spec's two-file reproduction runs under `--yolo`: exit `0`, `first`,
  then `inner <absolute path of input.md>`.
- A typed rule (`template echo inner {{ file }}`) covers the inner command. A
  broad `{{ string }}` rule still covers it and records the `file` shape. An
  exact rule alone still cannot cover a later task.
- The reread still only refuses. A newly authored template, or unchanged text
  whose declaration was edited into an unapproved shape, fails with
  `shell/failed` and `err.detail.reason == 'approval_closed'` before the
  container's `start` event or any child runs.
- An inline group that uses a typed placeholder now counts the schema files
  that type it among its own files, so a schema-only edit makes it check
  again at its start.

Packages changed:

- `claudine` (library): the owner lookup and schema freshness in
  `composition/sequence/preflight/`, one line in `task/sequence.rs`, and 18
  new regressions.
- `claudine-cli`: three native-recorder regressions, one test stub, and two
  unrelated multi-scenario tests split in two.
- Documentation: `claudine/docs/topics/pre-flight-checks.md` (new subsection
  **Which document types a placeholder**), `flow-control/sequences.md`, the
  `use-claudine` caller skill, `claudine/README.md`, and the `claudine` and
  `os` repo skills.

The runtime and tests are committed as `348525db7`. The documentation, both
reviews, and the final log and plan edits are still uncommitted in the
worktree.

## Departures from the spec

None contradict the spec. Four things go beyond what it states, all recorded
in the implementation log's `decisions-for-review` and accepted by Review 1
without a ruling:

- **Root references are typed too.** A root whose `sequence:` names a whole
  sequence file now types that file's commands by that file's schema; they
  were `string` before. The spec only describes the nested case. A typed rule
  can now cover such a command and a broad rule still does.
- **Untyped files stay untyped.** A `kind: task` file, a group file, and a
  catalog group are typed by no document, so their placeholders remain
  `string`. The spec does not mention them; the plan chose this so a shared
  file does not get different approvals per caller.
- **Group schema freshness.** The spec's table lists the inline `group:`
  variant as "runs". The baseline showed the group leg was mistyped in the
  same way and ran only because a group start skips the reread while its
  files are unchanged. The fix types it correctly and adds the schema-file
  dependency described above.
- **The documentation example is not the reproduction verbatim.** The root
  declares `input` as `string` and only the referenced file declares `file`,
  so a reader can see which declaration decides the shape.

Two process departures from the plan, also in the log: Phase 1 ended with 14
tests failing on purpose (the plan's red baseline conflicts with the phase
rule that no phase ends red), and the policy tests use a local copy of a
permissions helper because the fixture the plan named is private to another
test module.

## The review/fix cycle

| Review | Reviewer | Findings | Repair |
| --- | --- | --- | --- |
| 1 | codex/gpt-6.1-sol | 1 low, 0 medium, 0 high. The new reread explanation in `pre-flight-checks.md`, and its diagram, said every command must have an approved *shape*. A first-task command approved by its exact resolved text also passes, which the spec explicitly preserves. | Documentation only. Five passages reworded across three files (the sentence, the diagram's decision, the refusal paragraph, the `sequences.md` summary, the caller skill's summary); four groups of sibling statements and the code comments swept and found correct. Full `just test` (17,134 passed, 16 skipped) and `just lint` rerun. |
| 2 | codex/gpt-6.1-sol | None. All nine instances verified fixed against the files and six direct CLI probes. | Not needed. |

Two reviews reached production ready. The author did not have to rule on
anything; the eight flagged implementation decisions were all accepted as
within the spec.

Review 1 also corrected the implementation log outside the findings: two
closing sentences said no Linux tests were skipped while the same sections
reported 16 skips.

## Lessons learned

1. **New documentation stated a rule more broadly than the case it was
   written for.** The whole fix concerns a *later* task, which can only be
   approved by its shape, and the new subsection generalized that to "each
   command". Every doc example had been run against the binary, but only
   examples of the later-task case, so nothing contradicted the sentence.
   This was the only finding and it cost a second review plus a ten-minute
   full suite run for a wording change. What worked was the reviewer running
   the one case the sentence excluded (the nested task first, an exact rule
   only). Prevention: when a doc change adds a sentence with "each", "every",
   or "must", run one example from each branch of the rule it summarizes, not
   only the branch the fix touched. That belongs in the shared implementation
   prompt's documentation step under `prompts/`, and the plan's documentation
   task should name the neighboring rule (here, first task versus later
   tasks) that the new text must stay consistent with.

2. **A closing statement in the log contradicted the numbers above it.** "No
   tests were skipped" was written from memory while the recorded run said 16
   skipped. It cost little, but a reviewer had to check test declarations to
   settle it. Prevention: the shared implementation prompt should have the
   closing state quote the run summary's counts rather than restate them.

3. **The plan and the phase rules disagreed, and the plan named a fixture it
   could not reach.** A red-baseline phase cannot also end green, and the
   `approve` fixture was private. Both were resolved sensibly and logged, but
   each became a decision a reviewer had to read. Prevention, in how plans
   are written: a plan with a failing-baseline phase should say outright that
   the phase ends red, and the planning prompt should check the visibility of
   every test helper it tells the implementer to reuse.

The implementation itself needed no rework: the spec's cause was confirmed
by the Phase 1 baseline before any production change, and no review finding
touched runtime code or tests.

## Follow-up work

None of this blocks closing the fix; none of it was caused by it.

- **Publish the caller skill.** The repair composed `use-claudine` into a
  temporary directory only. Run `just publish-skills` in `claudine/` to
  install the corrected copy.
- **Windows and WSL slow `claudine-cli` tests.** 629 tests on Windows and
  1,110 on WSL took five seconds or more in the full package run, across
  unrelated modules; the five measured alone took 2.6–4.4 s. Shared process
  load on the rigs is suspected, not proven. Only measurement was done. The
  full lists are in each rig's `slow-tests.jsonl`; the worst was
  `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`
  (15.7 s Windows, 18.3 s WSL).
- **One unexplained macOS failure.** `claudine-cli`'s
  `dry_run_launch_values::durations::a_step_warning_below_its_step_timeout_launches`
  failed once in the package run when its fake agent exited 137 before
  recording a launch. It passed three times alone. The cause of the kill is
  unknown.
- **`just cross-check` reports `pass` when no test ran.** A nextest filter
  containing parentheses breaks the remote shell, nothing runs, and the
  summary still prints `pass`. The trap is noted in
  `.claude/skills/os/build-hosts.md`; the recipe itself is unchanged and
  should fail when zero tests execute.
- **Post-split macOS timing.** The two split `claudine-cli` tests
  (`guarded_shell_values`, `loop_break`) were timed alone after the split
  (2.3–2.5 s); the final macOS package run reported no slow tests, but their
  individual in-package times were not recorded.
