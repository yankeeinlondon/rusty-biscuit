---
spec: "/home/build/wt/rusty-biscuit/feat-fix-sequence/claudine/fixes/2026-12-07-inline-shell-template-false-refusal/spec.md"
plan: "claudine/fixes/2026-12-07-inline-shell-template-false-refusal/plan.md"
implemented-by: "claude/opus"
started-phase: "1"
source_files_during_phase_1:
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/tests/group_freshness.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
docs_updated_during_phase_1: []
docs_created_during_phase_1: []
skills_files_updated_during_phase_1: []
source_files_during_phase_2:
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/loop_break.rs
docs_updated_during_phase_2: []
docs_created_during_phase_2: []
skills_files_updated_during_phase_2:
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/os/build-hosts.md
source_files_during_phase_3: []
docs_updated_during_phase_3:
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - claudine/README.md
docs_created_during_phase_3: []
skills_files_updated_during_phase_3:
    - .claude/skills/claudine/SKILL.md
packages:
    - claudine
    - claudine-cli
decisions-for-review:
    - |-
        Phase 1 ends with 14 new tests failing on purpose. The plan makes
        Phase 1 "write the regression tests and record that they fail", and
        puts the code correction in Phase 2. The phase instructions also say
        a phase may not finish with a failing test. Both cannot hold, so I
        followed the plan and left the tests failing and un-ignored.
        Alternatives: mark the tests `#[ignore]` until Phase 2 (the suite
        stays green, but a forgotten marker silently loses the coverage), or
        pull the Phase 2 correction into Phase 1 (green, but the recorded
        before-and-after evidence the spec asks for is lost). If the reviewer
        prefers another option nothing needs redoing once Phase 2 lands,
        because the tests are then expected to pass as written.
    - |-
        The tests assert more than the plan listed. The runtime refusal tests
        put a `start` sentinel on both the referenced document and its inline
        container and also check the refused command text; the plan asked for
        one sentinel. An extra control, `shell_schema_owner_unchanged_source_runs`,
        runs the unchanged reproduction in-process and expects success. The
        schema-file case adds a decoy schema beside the root that declares
        `string`, so a reference resolved from the wrong directory is
        visible. The group test also asserts that the group's recorded
        sources report a change after the schema edit. These are stricter
        than the plan; the alternative is the plan's minimum. Removing any of
        them is a deletion in the test files only.
    - |-
        The plan's "broad `string` rule" and "exact-only rule" checks are
        made in-process with a copy of the permissions helper, not the shared
        `approve` fixture the plan named, because that fixture is private to
        another test module. The alternative is to widen that fixture's
        visibility and reuse it; that would touch a file outside this
        phase's test files. Switching later means replacing one helper in
        `prepared_shell_values.rs`.
    - |-
        A group that uses a typed shell placeholder now lists its sequence
        document's schema files among the files whose change makes the group
        re-check itself at start. The plan says a schema file whose bytes
        were not captured while it was read is recorded as "unread", which
        makes such a group re-check on every start. I implemented that, and
        in a dry run I read the file through the dry run's shared file
        cache instead. In practice the bytes are always captured, so the
        "unread" case is a safety net. The alternative is to read the file
        from disk at that point in a live run too: one extra read, and the
        group keeps its fast path, but the bytes recorded could differ from
        the ones the schema was built from. Switching is a three-line change
        in `prepare_owner_schema`.
    - |-
        A group file (`group: ./legs.group.yaml`) and a named catalog group
        are treated like a `kind: task` file: commands in them are not typed
        by the sequence document that references them, so their placeholders
        are `string`. This is what the plan says and what the code did
        before. The alternative is to type them by the referencing document,
        which would let a typed `file` rule cover them, but then the same
        group file would get different approvals depending on who references
        it. I added a test that pins the plan's choice
        (`shell_schema_owner_group_file_falls_back_to_string`). Reversing it
        means removing two "clear the owner" blocks in the loader and
        changing that test and the task-file test.
    - |-
        A root document whose `sequence:` names another whole sequence file
        now types that file's commands by that file's own schema. Before,
        those commands were untyped (`string`). The plan implies this (it
        lists the root transition among the places ownership switches) but
        no Phase 1 test covered it, so I added
        `shell_schema_owner_root_reference_types_rows_by_the_referenced_document`.
        A saved broad `string` rule still covers such a command; a typed
        rule now can too. The alternative, keeping those rows untyped, would
        make a root reference behave differently from a nested one.
    - |-
        One Phase 1 test had a defect that only showed once the code was
        fixed: `shell_schema_owner_unchanged_source_runs` deleted its
        temporary directory before checking that the recorded path names the
        input file, so the check failed with "file not found". I changed the
        test helper to keep the directory until the test ends and left the
        assertion as written. The alternative was to compare the path text
        without touching the file system, which would weaken the check on
        operating systems that spell the same path two ways.
    - |-
        The documentation example is not the spec's reproduction verbatim.
        The plan asked for the two-file example with the referenced
        document's schema; the reproduction declares `input` as a file in
        both documents. In `pre-flight-checks.md` the root declares it as a
        plain string and only the referenced document declares a file, so a
        reader can see which of the two declarations decides the approved
        shape. I ran that variant against the built binary and it behaves as
        the page says. The alternative is the reproduction as written, which
        is shorter to cross-check against the spec but cannot show which
        document wins. Switching is a one-line change in the first code
        block of the new subsection.
source-code:
    - claudine/lib/src/composition/sequence/preflight/mod.rs
    - claudine/lib/src/composition/sequence/preflight/shape.rs
    - claudine/lib/src/composition/sequence/preflight/check.rs
    - claudine/lib/src/composition/sequence/preflight/runtime_fixture.rs
    - claudine/lib/src/composition/sequence/task/sequence.rs
    - claudine/lib/src/composition/sequence/preflight/tests/check_tree.rs
    - claudine/lib/src/composition/sequence/preflight/tests/prepared_shell_values.rs
    - claudine/lib/src/composition/sequence/task/tests/group_freshness.rs
    - claudine/lib/src/composition/sequence/task/tests/referenced_owner_schema.rs
    - claudine/cli/src/commands/wrap/sequence/task_run/tests.rs
    - claudine/cli/tests/l1/sequence_shell_templates.rs
    - claudine/cli/tests/l1/guarded_shell_values.rs
    - claudine/cli/tests/l1/loop_break.rs
documentation:
    - claudine/docs/topics/pre-flight-checks.md
    - claudine/docs/topics/flow-control/sequences.md
    - claudine/docs/use-skills/use-claudine/sequences.md
    - claudine/README.md
    - .claude/skills/claudine/SKILL.md
    - .claude/skills/os/build-hosts.md
completed-phase: 3
implemented: true
---

# Implementation Log for 2026-12-07-inline-shell-template-false-refusal (3 phases)

## Phase 1

Phase 1 adds the regression tests and records their failing baseline. It
changes no production behavior; the correction is Phase 2.

- Worktree HEAD at the start of the phase: `3b414a04ba67613a2ea4bd8f97c670951f7d2fcd`

### What was added

Four subagents wrote the tests in parallel, one per file set; no two edited
the same file. The only edit outside a test file is a `#[cfg(test)]
pub(super) template_candidates` field on `SequenceCheck`
(`preflight/check.rs`), filled at the end of `check_sequence_tree`, so the
dry-run test can read how the passive walk typed a placeholder. Non-test
builds are unchanged.

All tests are L1, named with the prefix `shell_schema_owner_`, and run in
0.6–1.3 s each. The boundary each crosses:

| Requirement (spec acceptance criterion) | Test | Boundary and rung |
| --- | --- | --- |
| 2: launch walk, outer reread, inner reread agree on `file` and one shape | `prepared_shell_values_tests::shell_schema_owner_initial_and_reread_agree` | library graph API, in-process, real temp files |
| 2: schema reference resolves beside the owner; guarded leaf | `…::shell_schema_owner_schema_file_resolves_beside_the_owner` | same |
| 2: skipped predecessor | `…::shell_schema_owner_skipped_predecessor_keeps_the_declared_type` | same |
| 2: inline lifecycle (`success`) shell | `…::shell_schema_owner_types_an_empty_containers_success_shell` | same |
| 2: group control | `…::shell_schema_owner_types_an_inline_group_leg` | same |
| 2: inline list equals extracted file | `…::shell_schema_owner_inline_and_extracted_lists_agree` | same |
| design: data rows use the owner's declaration | `…::shell_schema_owner_selected_rows_take_the_owners_type` | same |
| design: standalone `kind: task` stays untyped | `…::shell_schema_owner_standalone_task_file_falls_back_to_string` | same |
| 3: broad `string` rule covers and records `file` | `…::shell_schema_owner_broad_string_rule_records_the_file_shape` | `resolve_graph_shell_approvals`, in-process |
| 3: exact-only rules cannot cover the later task | `…::shell_schema_owner_exact_rules_never_cover_the_later_template` | same |
| 5: dry run uses the declared type | `check_tree_tests::shell_schema_owner_dry_run_uses_the_document_declaration` | `check_sequence_tree`, in-process |
| 1, 3: `--yolo` run, argument boundaries | `claudine-cli::l1 sequence_shell_templates::shell_schema_owner_yolo` | spawned CLI, native `argv-recorder` |
| 3: saved `file` rule without `--yolo` | `…::shell_schema_owner_saved_file` | same |
| 5: dry run succeeds, runs nothing | `…::shell_schema_owner_passive_cli` | same |
| 4: newly authored template refused | `task::tests::referenced_owner_schema::shell_schema_owner_new_template_is_refused` | task runtime, in-process, file rewritten mid-run |
| 4: unchanged text, declaration edit refused | `…::shell_schema_owner_changed_declaration_is_refused` | same |
| 1 (library level): unchanged source runs | `…::shell_schema_owner_unchanged_source_runs` | same |
| 4, plan rule 6: schema-only edit through a schema file refused for a group | `task::tests::group_freshness::shell_schema_owner_group_schema_edit_is_refused` | same |

The Input Robustness Matrix does not apply: the phase adds no parser,
loader, or field validator (plan rule 8).

### Confirmed cause

A temporary probe in the graph tests printed the placeholder type at each
pass, at HEAD `3b414a04b`:

| Layout | Launch walk | Reread of `nested` | Reread of the inline container |
| --- | --- | --- | --- |
| inline list (plain, skipped first, schema file, guarded) | `string` | `string` | `file`, not authorized |
| `success` shell of an empty inline container | `string` | `string` | `file`, not authorized |
| inline `group:` leg | `string` | `string` | `file`, not authorized |
| extracted whole sequence file | `string` | `string` | `string` |
| `./rows.yaml -> rows` | `string` | `string` | `string` |
| `kind: task` file | `string` | `string` | not a container |

This matches the spec's account: only the pass that starts in `nested.yaml`
finds its declaration. The group leg disagrees in the same way; the spec's
"runs" row for it holds only because a group start skips the reread while
its recorded sources are unchanged.

### Baseline

Each row was run alone with `just test-slice 'test(/::<name>$/)'` from
`claudine/`, at HEAD `3b414a04ba67613a2ea4bd8f97c670951f7d2fcd` plus this
phase's test edits, on Linux.

| Test | Result | Observed |
| --- | --- | --- |
| `shell_schema_owner_initial_and_reread_agree` | FAIL | `the launch walk must type input as file`: left `"string"`, right `"file"` (`prepared_shell_values.rs:502`) |
| `shell_schema_owner_dry_run_uses_the_document_declaration` | FAIL | hole typed left `"string"`, right `"file"` (`check_tree.rs:1569`); no root or task failures, candidate found at `sub/nested.yaml` `sequence[0].sequence[0].shell` |
| `shell_schema_owner_yolo` | FAIL | exit `Some(1)` not `Some(0)`; recorder held `[["first"]]`; stderr `shell/failed`, "first appeared after sequence approval closed" |
| `shell_schema_owner_saved_file` | FAIL | exit `Some(1)`; recorder empty; stderr `shell/not-approved/non-interactive` for `argv-recorder inner {{ input }}` in pre-flight |
| `shell_schema_owner_passive_cli` | PASS | `outcome: success`, 0 errors, 0 warnings, two `dm.check.not_checked` rows, recorder empty |
| `shell_schema_owner_group_schema_edit_is_refused` | FAIL | `the group's sources omit the schema file its template is typed by: ["root.yaml"]` (`group_freshness.rs:174`) |

All six match the plan's expected baseline. The other red tests:

- the six remaining graph tests fail at the same launch-walk assertion
  (`"string"` where `"file"` is expected), and
  `shell_schema_owner_broad_string_rule_records_the_file_shape` records
  `["echo inner {{ string }}"]` where `["echo inner {{ file }}"]` is expected
  (the rule itself is accepted today)
- `shell_schema_owner_unchanged_source_runs` is refused: "nested source
  introduced a template after sequence approval closed"
- `shell_schema_owner_changed_declaration_is_refused` reports `Succeeded`:
  today the `file` to `string` edit makes the inner reread agree with the
  approved fallback shape, so the command runs

Green today, for the intended reason:
`shell_schema_owner_standalone_task_file_falls_back_to_string`,
`shell_schema_owner_exact_rules_never_cover_the_later_template`,
`shell_schema_owner_new_template_is_refused` (refused by the outer reread,
before `nested`'s `start`), and `shell_schema_owner_passive_cli`.

Fixture soundness was checked for each red test by temporarily asserting the
baseline value (or declaring `string` in both files for the CLI tests) and
seeing the rest of the test pass, then restoring the assertion. Assertions
after the first failing one in each red test have not executed yet.

### Gates (Linux)

- `just test --no-fail-fast` in `claudine/`: 17129 run, 17115 passed,
  14 failed, 16 skipped, 627 s. The 14 failures are exactly the red tests
  above; no other test failed. No slow tests
  (`L1 run recorded: 17129 test(s), none at or above 5.0s`).
- `just lint` in `claudine/`: exit 0.
- `just check-tier-coverage claudine` (repository root): 0 stranded.
- Scope calculator over the working tree: `packages: [claudine,
  claudine-cli, test-toolkit, darkmatter]`, `change_class: package`, so the
  gates were run. The working tree also held plan and spec edits in other
  features and fixes made by another process during the phase; they are not
  part of this fix.

Test scope: bracket 1 is the 18 new tests (the one non-test edit is
`#[cfg(test)]`, so it has no dependents outside them). Bracket 2 is the full
`claudine` area run above. Bracket 3 was skipped: `hug blast-radius --base
HEAD --exported --exclude-tests --no-dependents` lists only test-module
declarations, no exported signature or type changed, and no existing test
needed a new expected value.

Cross-OS: this phase adds no OS-specific code and changes no path handling,
file-system access, or process spawning in production code, so the check is
left to the final phase. The new tests were run on Linux only; they use
temp-dir paths, `biscuit_file::canonicalize_simplified`, single-quoted YAML
paths, and the native recorder instead of `echo`.

### Departures from the plan

- The `approve` fixture in `preflight/tests.rs` is private to another
  module, so the policy tests use the same `user_permissions` /
  `write_shell_rules` helpers through a local wrapper.
- `prepare_nested_sequence` takes its placement from the frozen task, so no
  placement is passed separately; `prepare_nested_group` takes none.
- The dry-run test calls `check` directly on a temp dir, because
  `check_files` requires a root named `seq.yaml` and cannot create `sub/`.
- The CLI fixture builds `Sequence` directly, because `Sequence::new`
  hardcodes `seq.yaml`.
- The standalone-task control has no inner reread: its step is a shell leaf.
- Phase 1 ends with the 14 tests red by design (see `decisions-for-review`).

## Phase 2

Host: Linux, worktree HEAD `3b414a04b`. Phase 1's test edits were still
uncommitted when this phase started, so the working tree holds both phases.

### What changed

- **Ownership scope.** `Loader` has a `shell_schema_owner`, the canonical
  path of the sequence document whose `$schema` types the shell placeholders
  the walk is reading. Both constructors start it at the walk's source. It
  switches to a whole sequence document at three places (the root
  `sequence:` reference in `walk_plan_inner`, the whole-document branch of
  `load_sequence_with`, and `load_markdown_sequence`) and is cleared around
  a `kind: task` file and a group file or catalog entry. Every switch is
  restored before the function returns its result; `walk_plan_inner`'s step
  loop moved into `walk_root_steps` so the restore also runs on an error.
- **Provenance across rereads.** `PreflightTask` records the owner
  (`shell_schema_owner`, `#[doc(hidden)] pub`). `restore_task_owner` puts it
  back, so `prepare_nested_sequence`, `prepare_nested_group`, and
  `prepare_deferred_target` type a site as the launch walk did.
  `run_container_proxy` sets it to the target for an approved whole-document
  target. `RuntimeFixture::restore` sets and restores it around
  `collect_lifecycle_shell`.
- **One lookup.** `owner_schema` takes no origin and returns
  `Option<Arc<EffectiveSchema>>` from a walk-local `owner_schemas` map: one
  preparation per owner per walk, absent and failed ones included. Its
  source is the walk's own source, the parse the walk captured
  (`walked_document`, a direct key lookup that `entered_document` now
  shares), or `NestedSources::load` for an owner a reread restored without
  entering. A data document's view names the owner as its file so a relative
  `$schema` resolves beside it. The schema comes from the existing
  `load_authored_schema_types`. `prepare_site` and the guard path of
  `record_prompt_reference` are the two callers.
- **Freshness.** The lookup runs under
  `simplified_schema::resolve::buffers::recording`. Each schema file read,
  and each `EffectiveSchema::dependencies()` entry, is stored in the graph's
  `authored_sources` and appended to `capture_log` on every use, with the
  owner. A group therefore lists them in `PreflightGroup::sources` even when
  an earlier site prepared the declaration. `sources_unchanged` and
  `PreflightGroup::sources` are documented accordingly.
- **Comment drift.** The old `owner_schema` comment described the scan-root
  restriction; it is replaced. One sentence in the repo skill
  (`.claude/skills/claudine/SKILL.md`) said `owner_schema` types none of a
  root reference's rows; it now states the current rule.

### Confirmed cause

The old `owner_schema` returned a schema only when the command's file was
the file the walk started from and the walk had not entered another owner.
The launch walk and the reread of the referencing task start at the root
file, so they typed the inner placeholder `string`; the inline container's
own reread starts at the referenced file and typed it `file`. Phase 1's
tests showed exactly that split; after this phase each stage reports `file`.

### Requirement-to-test mapping

All in-process tests are F1 (real temporary files, in-process API); the
three CLI tests are F2 (spawned `claudine` with the native recorder). All
are L1.

| Behavior | Test |
| --- | --- |
| Launch walk, outer reread, inner reread record one `file` shape, covered by the launch approval | `shell_schema_owner_initial_and_reread_agree` |
| Owner's `$schema` file resolves beside the owner; guarded leaf uses the same declaration | `shell_schema_owner_schema_file_resolves_beside_the_owner` |
| Skipped predecessor changes nothing | `shell_schema_owner_skipped_predecessor_keeps_the_declared_type` |
| Inline container's `success` shell | `shell_schema_owner_types_an_empty_containers_success_shell` |
| Inline group leg, including the group's own reread | `shell_schema_owner_types_an_inline_group_leg` |
| Inline list and extracted whole file agree | `shell_schema_owner_inline_and_extracted_lists_agree` |
| Rows selected as data take the enclosing owner's type | `shell_schema_owner_selected_rows_take_the_owners_type` |
| `kind: task` file is untyped | `shell_schema_owner_standalone_task_file_falls_back_to_string` |
| Group file is untyped (added this phase) | `shell_schema_owner_group_file_falls_back_to_string` |
| Markdown sequence document types its event shell (added this phase) | `shell_schema_owner_markdown_document_types_its_event_shell` |
| Root `sequence:` reference types rows by the referenced document (added this phase) | `shell_schema_owner_root_reference_types_rows_by_the_referenced_document` |
| Broad `string` rule covers and records the `file` shape | `shell_schema_owner_broad_string_rule_records_the_file_shape` |
| Exact rules never cover the later template | `shell_schema_owner_exact_rules_never_cover_the_later_template` |
| Dry run uses the same declared type | `shell_schema_owner_dry_run_uses_the_document_declaration` |
| Unchanged source runs; new template refused; changed declaration refused (`shell/failed`, `approval_closed`, nothing dispatched) | `shell_schema_owner_unchanged_source_runs`, `…_new_template_is_refused`, `…_changed_declaration_is_refused` |
| Schema-only edit is a changed group source and is refused before `start` | `shell_schema_owner_group_schema_edit_is_refused` |
| CLI: `--yolo`, saved `file` rule, `--dry-run --json` | `shell_schema_owner_yolo`, `shell_schema_owner_saved_file`, `shell_schema_owner_passive_cli` |

The Input Robustness Matrix does not apply: the phase selects an existing
schema projection through existing loaders and changes no parser,
deserializer, or field validator (plan rule 8).

### Test fixes

- `shell_schema_owner_unchanged_source_runs` failed after the correction
  with `NotFound`: its helper dropped the fixture, and with it the temporary
  directory, before the test canonicalized the recorded path. The assertion
  had never executed before. The helper now keeps the fixture; the assertion
  is unchanged.
- Two fixtures of the tests added this phase were wrong on first writing
  and were corrected, not the code: a root `failure` shell cannot read
  `err.*` at approval, and a Markdown sequence cannot author a `shell:` row.

### Gates on Linux

- Regression slice `just test-slice 'test(/shell_schema_owner_/)'`: 17 of 18
  after the correction (the fixture defect above), then 18 of 18; with the
  three added tests, 21 of 21.
- Bracket 1 was skipped: `hug blast-radius --base HEAD --depth 2` in
  `claudine/lib` lists 552 dependents, over the 200 limit.
- Bracket 2: `just test --no-fail-fast` in `claudine/`: 17,129 run, 17,129
  passed, 16 skipped, none at or above 5 s (10 min 26 s). That run was built
  before the three added tests existed. They, and every test in the three
  edited test modules, then passed in
  `just test-slice 'test(/shell_schema_owner_/) | test(/prepared_shell_values_tests::/) | test(/referenced_owner_schema::/) | test(/group_freshness::/)'`
  (44 of 44). No production file changed after the full run. The plan's
  named modules (`group_freshness`, `scaling_tests`,
  `prepared_shell_values_tests`, `scope_site_conformance`,
  `sequence_containers`, `sequence_shell_templates`) were part of the full
  run.
- `just lint` in `claudine/`: clean, before and after the added tests.
- Bracket 3: `hug blast-radius --exported --exclude-tests --no-dependents`
  reports no signature change; its added list is test helpers only.
  `PreflightTask` gained a public field, and the only packages that depend
  on the `claudine` library (`claudine-cli`, `claudine-gen`) are in this
  area and ran in bracket 2. Nothing outside the area was run.
- No slow tests on Linux.

### Cross-OS check

The check applied: the phase compares canonical paths (the owner key) and
adds file reads (schema files captured for freshness). It adds no
`#[cfg(...)]` code. `just cross-check` ran `claudine`, then `claudine-cli`,
on the three rigs at once, each to completion. No fix round was needed on
any OS.

| OS (rig) | `claudine` | `claudine-cli` |
| --- | --- | --- |
| Windows (build-win) | 8,003 run, 0 failed, 0 slow | 7,551 run, 0 failed, 680 slow |
| WSL (build-wsl) | 8,102 run, 0 failed, 0 slow | 8,709 run, 0 failed, 1,119 slow |
| macOS (bolt) | 8,102 run, 0 failed, 0 slow | 8,708 run, 0 failed, 2 slow |

These runs used the tree before the two test splits below. After the
splits only the named tests were rerun, on macOS and Windows as listed.

`just cross-check` cannot pass a nextest filter that contains parentheses
(`-E 'test(=…)'`): the remote shell fails with a syntax error, no test
runs, and the summary still prints `pass`. Plain name filters work
(`just cross-check claudine-cli --os macos loop_break::a_break_from`).

### Slow tests

One list, by cause.

- **macOS, two tests that each ran two CLI scenarios** (not touched by the
  fix). Before, in the package run:
  `guarded_shell_values::a_false_task_guard_does_not_fail_the_late_value_barrier`
  5.014 s and
  `loop_break::breaks_from_finalize_and_the_gate_clean_up_exactly_once`
  5.098 s; alone 3.033 s and 2.922 s. Attempt 1: each test was split into
  one test per scenario with every assertion kept
  (`an_unguarded_member_fails_the_late_value_barrier`,
  `a_break_from_finalize_cleans_up_exactly_once`,
  `a_break_from_the_gate_cleans_up_exactly_once`). After, alone on macOS:
  2.3–2.5 s each; on Linux 1.4–1.6 s each. The macOS package-run time after
  the split was not measured (it needs another 23-minute run). No second
  attempt was made.
- **Windows, 680 `claudine-cli` tests at 5–10 s in the package run.** They
  span unrelated modules (`argv_normalization`, `authored_site_context`,
  `context_command`, `ctx_per_run`, …). Attempt 1 was a measurement: five
  of them alone on the rig took 2.6–4.4 s
  (`context_command::context_values_exits_zero_and_produces_stdout` 5.220 s
  in the run, 2.610 s alone;
  `argv_normalization::the_output_refusal_precedes_configuration_in_every_spelling_and_position`
  9.677 s, 4.309 s alone;
  `authored_site_context::a_dry_run_refused_body_command_shows_its_line_as_the_live_run_does`
  8.722 s, 4.359 s alone). They are slow only under the full run's process
  spawning on that rig, which was also serving the WSL run at the time.
  Nothing was changed; the full list is in the rig's `slow-tests.jsonl`.
- **WSL, 1,119 `claudine-cli` tests at 5–8 s in the package run**
  (`compose_schema_cli::…` and others). Same shape as Windows; not measured
  alone. Nothing was changed.

The `claudine` library had no slow test on any OS, and Linux had none in
either package.

### Final state

- After the two CLI test splits: `just test-slice 'test(/^guarded_shell_values::/) | test(/^loop_break::/)'`
  35 of 35 on Linux; `just lint` clean; `just check-tier-coverage claudine`
  reports no stranded test.
- Both Phase 2 plan tasks are checked off. Every executed Linux test passed;
  the full run reported 16 skipped tests. Phase 3 (docs, the reproduction run,
  the final checkpoint) remains.

## Phase 3

Phase 3 documents the rule and verifies the fix end to end. It changes no
source file: every edit is a `docs/` page, the README, a skill, or this
fix's plan and log.

- Worktree HEAD at the start of the phase: `0aa8f026bef84fd95e805ee739048980e989d6c9`
- Host: Linux

### Documentation

| File | Change |
| --- | --- |
| `claudine/docs/topics/pre-flight-checks.md` | New subsection **Which document types a placeholder** under *Sequence Execution*: the two-file example, the `template echo inner {{ file }}` rule and the broader `{{ string }}` rule that records the same `file` shape, a table of which `$schema` types a command by where it is written, the admission-only role of an inline `$schema`, and the reread that can only refuse (with a flow diagram and the `shell/failed` / `approval_closed` outcome). |
| `claudine/docs/topics/flow-control/sequences.md` | The paragraph under the frozen task graph example now says the reread types commands as the audit did, and that a group's own files include the schema files that type its placeholders, with a schema-only-edit example. |
| `claudine/README.md` | One sentence in the shell approval overview: placeholders are typed by the sequence document the command is written in. |
| `claudine/docs/use-skills/use-claudine/sequences.md` | The approval excerpt gains the owner rule, a fenced example, the untyped files, the refusal code, and a pointer to the canonical page. |
| `.claude/skills/claudine/SKILL.md` | **Structured shell authorization** gains a paragraph naming `Loader::shell_schema_owner`, `PreflightTask::shell_schema_owner`, `restore_task_owner`, `Loader::owner_schema` / `owner_schemas`, `prepare_owner_schema`, the scope boundaries, and the pinning tests. |

Each example in the docs was run against the worktree binary in a temp
directory before it was kept:

- root declares `input: string(required)`, `nested.yaml` declares
  `file(required)`, run with `input=notes.md --yolo`: exit 0, `first`, then
  `inner <absolute path of notes.md>`
- the same with an inline `$schema: {input: string(required)}` on the
  `inline` container: exit 0, same output (the inline declaration types no
  command)
- without `--yolo`, a user policy of `exact echo first` plus
  `template echo inner {{ file }}`: exit 0; with
  `template echo inner {{ string }}` instead: exit 0; with
  `exact echo inner notes.md` instead: exit 1 at pre-flight, naming
  `sequence[0].sequence[0].shell` in `nested.yaml`, before `first` runs

`just publish-skills <temp dir>` from `claudine/` composed the caller skill.
The published excerpt keeps `{{ input }}` and `{{ file }}` inside the fenced
blocks and prints the prose rule as `template echo inner {{ string }}` (it is
written with triple braces in the source, because prose in a composed skill
is interpolated). The recipe left no other change in the worktree.

Departure from the plan's wording: the docs example declares `input` as
`string` in the root and `file` in the referenced document, where the
reproduction declares `file` in both (see `decisions-for-review`).

### Exact reproduction

Built with `cargo build --locked --color=never -p claudine-cli --bin
claudine --message-format=json-render-diagnostics`; the compiler artifact
names `target/debug/claudine`. Run from `./reproduction/`:

- `claudine sequence root.yaml input=input.md --yolo`: exit `0`. Step 1
  prints `first`; step 2 prints `inner` followed by the absolute path of
  `reproduction/input.md`; the run ends "2 succeeded, 0 failed". Before the
  fix this run exited `1` at step 2 with "first appeared after sequence
  approval closed".
- the same with `--dry-run --json`: exit `0`, `"outcome": "success"`,
  `errors: 0`, `warnings: 0`, `info: 2`. The two findings are
  `dm.check.not_checked` ("a dry run runs no commands"), one for `first` and
  one whose trail is `nested` → `inline` → `inner`.

`echo` leaves no trace, so the independent evidence that a dry run executes
nothing is `shell_schema_owner_passive_cli`, whose native recorder stays
empty for the same two-file graph.

### Requirement-to-test mapping

No test was added or changed in this phase; it changed no behavior. The
mapping for the fix as a whole (all L1, named `shell_schema_owner_…`):

| Spec criterion | Tests |
| --- | --- |
| 1: the reproduction runs | `sequence_shell_templates::shell_schema_owner_yolo` (spawned CLI, native recorder), `referenced_owner_schema::shell_schema_owner_unchanged_source_runs`, and the worktree run above |
| 2: launch walk and both rereads agree on the declared type | `prepared_shell_values_tests::shell_schema_owner_initial_and_reread_agree`, `…_schema_file_resolves_beside_the_owner`, `…_skipped_predecessor_keeps_the_declared_type`, `…_types_an_empty_containers_success_shell`, `…_types_an_inline_group_leg`, `…_inline_and_extracted_lists_agree`, `…_root_reference_types_rows_by_the_referenced_document` |
| scope boundaries | `…_selected_rows_take_the_owners_type`, `…_standalone_task_file_falls_back_to_string`, `…_group_file_falls_back_to_string` |
| 3: saved rules | `sequence_shell_templates::shell_schema_owner_saved_file`, `…_broad_string_rule_records_the_file_shape`, `…_exact_rules_never_cover_the_later_template` |
| 4: the reread still refuses | `referenced_owner_schema::shell_schema_owner_new_template_is_refused`, `…_changed_declaration_is_refused`, `group_freshness::shell_schema_owner_group_schema_edit_is_refused` |
| 5: dry run | `check_tree_tests::shell_schema_owner_dry_run_uses_the_document_declaration`, `sequence_shell_templates::shell_schema_owner_passive_cli` |

The Input Robustness Matrix does not apply: the fix selects an existing
schema projection through existing loaders and adds no parser, loader, or
field validator.

### Gates on Linux

The scope calculator decided whether the gates could be skipped:

```sh
git status --porcelain --untracked-files=all | awk '{print $NF}' \
  | xargs python3 scripts/ci/affected_scope.py
```

It returned `"packages": ["darkmatter"]`, `"change_class": "package"`:
Darkmatter has tests that read the changed documents. The gates were
therefore run.

- Bracket 1 (tests that read what changed): no symbol changed, so the
  bracket is the eight Darkmatter tests the plan's narrowed cell names:
  `schema_roots::no_doc_or_skill_names_the_singular_schema_variable`,
  `trigger_spelling_guard::no_active_file_spells_a_renamed_trigger_form`,
  and `shipped_schema_corpus::shipped_markdown_inline_schemas_parse_passively`
  and `…::shipped_markdown_named_type_references_resolve`, each for
  `claudine_docs`, `claudine_fixes`, and `skills`. Run with
  `just test-slice` in `darkmatter/`: 8 run, 8 passed, none slow.
- Bracket 2: `just test --no-fail-fast` in `claudine/`: 17,134 run, 17,134
  passed, 16 skipped, 623 s. "L1 run recorded: 17134 test(s), none at or
  above 5.0s", so there is no slow test to report on Linux.
- `just lint` in `claudine/`: clean.
- Bracket 3 was skipped: this phase changed no source file, so no exported
  signature, type, or compared output changed.

### Final diff check

The phase's diff is five documentation and skill files plus this fix's plan
and log. It adds no policy exception and changes no value, task order, or
diagnostic. Earlier phases' edits are committed and untouched.

### Review notes carried from earlier phases

- **Group schema dependency edge.** A group that uses a typed placeholder
  now counts its sequence document's schema files among its own files, so a
  schema-only edit makes it prepare again at its start. Documented in
  `sequences.md`; pinned by `shell_schema_owner_group_schema_edit_is_refused`.
- **Data-list scope.** Rows selected as data are typed by the document that
  holds the `sequence:` key; a `$schema` in the data file checks rows only.
- **Standalone-task scope.** A `kind: task` file, a group file, and a
  catalog group are typed by no document; their placeholders are `string`.

All three are stated in the new docs table and listed in
`decisions-for-review` where a reviewer could reverse them.

### Cross-OS check

The check applies to the plan as a whole: Phase 2 compares canonical paths
(the owner key) and adds file reads (schema files captured for freshness),
and the new tests spawn the CLI. No phase adds `#[cfg(...)]` code. It ran
after every Linux gate above was green: `just cross-check claudine`, then
`just cross-check claudine-cli`, on the three rigs at once, each to
completion, against this phase's working tree.

| OS (rig) | `claudine` | `claudine-cli` |
| --- | --- | --- |
| Windows (build-win) | 8,003 run, 0 failed, 0 slow | 7,552 run, 0 failed, 629 slow |
| WSL (build-wsl) | 8,102 run, 0 failed, 0 slow | 8,711 run, 0 failed, 1,110 slow |
| macOS (bolt) | 8,102 run, 0 failed, 0 slow | 8,710 run, 1 failed, 0 slow |

All 21 `shell_schema_owner_` tests passed on every OS.

**The macOS failure** is
`dry_run_launch_values::durations::a_step_warning_below_its_step_timeout_launches`,
a test this fix does not touch. Its fake agent ended with exit code 137
(killed) before it recorded its launch, so the test counted 0 launches
where it expects 1; the test's own timeouts are 4 and 5 minutes, so it was
not a timeout. Rerun alone on the rig three times
(`just cross-check claudine-cli --os macos a_step_warning_below_its_step_timeout_launches`):
passed each time in 1.3 s. It is recorded as load-sensitive; nothing was
changed, no fix round was spent, and `os-failing` is not set. The cause of
the kill was not established.

### Slow tests

One list, by cause. Linux and macOS had none in either package, and the
`claudine` library had none on any OS.

- **Windows, 629 `claudine-cli` tests at or above 5 s in the package run;
  WSL, 1,110.** These are the same groups Phase 2 reported (680 and 1,119
  then): tests across unrelated modules that each spawn the CLI, slow only
  while the whole package runs on rigs that share one machine. The slowest
  were `dry_run_body_mode::selection_data_on_containers_points_to_the_child_prompt`
  (15.7 s on Windows, 18.3 s on WSL) and
  `dry_run_task_turn_writes::a_task_file_sequence_s_events_reach_the_following_sibling::start::unrelated`
  (12.1 s on Windows). Phase 2's attempt was a measurement of five of them
  alone (2.6–4.4 s). This phase added one measurement, below, and changed
  nothing; no second attempt was made, because the remaining cause is how
  much the rigs spawn at once, not any one test. The full lists are in each
  rig's `slow-tests.jsonl`.
- **One of this fix's tests is in the Windows group:**
  `sequence_shell_templates::shell_schema_owner_saved_file`, 5.144 s in the
  Windows package run and 2.436 s alone on the same rig (1.5 s on WSL and
  2.0 s on macOS in their package runs; about 1 s on Linux). It spawns the
  CLI once, which runs two recorder commands; there is nothing left to
  remove without dropping an assertion. Its siblings in the same run:
  `shell_schema_owner_yolo` 3.0 s, `shell_schema_owner_passive_cli` 2.0 s.

### Closing state

- All three Phase 3 plan tasks are checked off; the plan and this log carry
  `completed-phase: 3` and `implemented: true`, and the spec carries
  `implemented: true`.
- Every executed Linux test passed; the full run reported 16 skipped tests.
  In-flight specs and plans keep their existing wording; only the docs and
  skills listed above changed.
- The fix is implementation complete and ready for review.

### Record correction — 2026-12-08

Review 1 corrected the Phase 2 and Phase 3 closing statements that said no
Linux tests were skipped. Both phases' full-suite results above explicitly
report 16 skipped tests, and the source contains intentionally ignored
measurement and subprocess-helper tests. The accurate statement is that
every executed Linux test passed, with 16 skips reported by the full runs.
This correction comes from checking those recorded summaries against the
test declarations; it does not claim another full-suite run. All 21
`shell_schema_owner_` regressions executed and passed again during review.
