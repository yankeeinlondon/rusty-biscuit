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
message-to-agent: |-
    Phase 2 is complete: the lookup and freshness correction is in, and all
    21 `shell_schema_owner_` tests pass (the 18 from Phase 1 plus three I
    added). `just test` and `just lint` in `claudine/` were green on Linux.
    For Phase 3:
    (1) The names to use in docs and the skill: `Loader::shell_schema_owner`
    (the sequence document that types the walk's shell placeholders),
    `PreflightTask::shell_schema_owner` (restored by `restore_task_owner` on
    every reread), `Loader::owner_schema` (now takes no origin; one
    preparation per owner per walk in `owner_schemas`), and
    `prepare_owner_schema`, which records the schema files in the graph's
    captured sources so `PreflightGroup::sources` includes them.
    (2) I already corrected one sentence in `.claude/skills/claudine/SKILL.md`
    (near "seed_steps") that said `owner_schema` types none of a root
    reference's rows. The **Structured shell authorization** section is
    still yours to update.
    (3) Scope facts the docs should state, each pinned by a test: an inline
    list, an inline group, an inline container's events, and rows selected
    as data (`./rows.yaml -> rows`) are typed by the enclosing sequence
    document; a whole referenced sequence document (YAML or Markdown, also
    as a root `sequence:` reference) is typed by its own `$schema`; a
    `kind: task` file, a group file, and a catalog group are untyped
    (`string`).
    (4) A Markdown sequence document cannot author a `shell:` row; its
    commands live in its events. Use a YAML document for the docs example.
    (5) Read the "Cross-OS check" entry in the log's Phase 2 section before
    your own cross-OS run.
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
- Both Phase 2 plan tasks are checked off. Nothing is skipped or failing on
  Linux. Phase 3 (docs, the reproduction run, the final checkpoint) remains.
